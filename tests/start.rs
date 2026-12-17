//! SEYM-66 ticket 4 (issue #81): scripts/start, run from a scratch checkout against a scratch
//! database. The server, worker, migrations and backup are real; `cargo`, `npm` and `node` are
//! stand-ins, so that no test builds the app a second time.

mod support;

use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime};

use support::{CHECKOUT, database_container, database_name, database_url, psql};

const NODE: &str = "26.14.0";
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// A checkout and database of one test's own, removed when it ends.
struct Site {
    database: String,
    /// Holds the checkout and, outside it, the backups.
    root: PathBuf,
    dir: PathBuf,
    port: u16,
}

/// scripts/start while it runs, as a terminal holds it: its own process group.
struct Started<'a> {
    site: &'a Site,
    script: Child,
}

impl Site {
    fn create(test: &str) -> laravel::Result<Self> {
        let database = database_name("seymour_st", test);
        let root = std::env::temp_dir().join(&database);
        let dir = root.join("site");
        let port = TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
        let site = Self {
            database,
            root,
            dir,
            port,
        };
        site.remove();
        psql("postgres", &format!("create database {}", site.database));

        for folder in [
            "scripts/lib",
            "resources/js",
            "public/build",
            "storage/app/public",
            "node_modules",
            "target/release",
            "bin",
        ] {
            fs::create_dir_all(site.dir.join(folder))?;
        }
        for script in ["start", "backup", "lib/backup.sh"] {
            let script = Path::new("scripts").join(script);
            fs::copy(Path::new(CHECKOUT).join(&script), site.dir.join(&script))?;
        }
        symlink(
            Path::new(CHECKOUT).join("resources/views"),
            site.dir.join("resources/views"),
        )?;
        symlink(env!("CARGO_BIN_EXE_seymour"), site.dir.join("target/release/seymour"))?;
        site.write(
            "package.json",
            &format!("{{\"devEngines\": {{\"runtime\": {{\"name\": \"node\",\n\"version\": \"{NODE}\"}}}}}}\n"),
        )?;
        for file in [
            "package-lock.json",
            "vite.config.ts",
            "tsconfig.json",
            "resources/js/app.tsx",
        ] {
            site.write(file, "")?;
        }
        site.write("node_modules/.package-lock.json", "")?;
        // APP_DEBUG is on, as in .env.example: the script has to turn it off.
        site.write(
            ".env",
            &format!(
                "APP_ENV=local\nAPP_DEBUG=true\nAPP_KEY=base64:{}=\nSERVER_PORT={port}\nSESSION_DRIVER=database\n\
                 CACHE_STORE=database\nQUEUE_CONNECTION=database\n",
                "A".repeat(43),
            ),
        )?;
        site.stand_in("cargo", "exit 0")?;
        site.stand_in("node", &format!("echo v{NODE}"))?;
        site.stand_in(
            "npm",
            "echo \"$*\" >>npm.log\necho '{\"resources/js/app.tsx\":{\"file\":\"app.js\",\"isEntry\":true}}' \
             >public/build/manifest.json",
        )?;
        Ok(site)
    }

    fn write(&self, file: &str, contents: &str) -> laravel::Result<()> {
        Ok(fs::write(self.dir.join(file), contents)?)
    }

    fn stand_in(&self, name: &str, body: &str) -> laravel::Result<()> {
        let path = self.dir.join("bin").join(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n"))?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755))?;
        Ok(())
    }

    fn command(&self) -> Command {
        let path = std::env::var("PATH").unwrap_or_default();
        let mut command = Command::new(self.dir.join("scripts/start"));
        command
            .env_clear()
            .env("PATH", format!("{}:{path}", self.dir.join("bin").display()))
            .env("HOME", &self.dir)
            .env("DATABASE_URL", database_url(&self.database))
            .env("SEYMOUR_DB_CONTAINER", database_container())
            .env("BACKUP_DIR", self.root.join("backups"))
            .process_group(0)
            .stdin(Stdio::null());
        command
    }

    /// Runs a start that is meant to give up, and returns what it said.
    fn refused(&self) -> laravel::Result<String> {
        // One that starts after all would otherwise run until someone stopped it.
        let mut started = self.spawn()?;
        let status = started.finished();
        let said = self.log();
        assert!(!status?.success(), "it started: {said}");
        Ok(said)
    }

    fn spawn(&self) -> laravel::Result<Started<'_>> {
        let log = fs::File::create(self.dir.join("start.log"))?;
        let script = self.command().stdout(log.try_clone()?).stderr(log).spawn()?;
        Ok(Started { site: self, script })
    }

    fn start(&self) -> laravel::Result<Started<'_>> {
        let started = self.spawn()?;
        started.wait_until("the site to run", || {
            self.log()
                .contains(&format!("Seymour is running at http://localhost:{}\n", self.port))
        });
        Ok(started)
    }

    fn log(&self) -> String {
        fs::read_to_string(self.dir.join("start.log")).unwrap_or_default()
    }

    fn built_pages(&self) -> usize {
        let log = fs::read_to_string(self.dir.join("npm.log")).unwrap_or_default();
        log.lines().filter(|line| line.contains("build")).count()
    }

    /// The finished backups, oldest first.
    fn backups(&self) -> Vec<PathBuf> {
        let entries = fs::read_dir(self.root.join("backups")).into_iter().flatten();
        let mut taken: Vec<PathBuf> = entries
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.join("checksums").is_file())
            .collect();
        taken.sort();
        taken
    }

    fn age_backups(&self) -> laravel::Result<()> {
        for backup in self.backups() {
            let checksums = fs::File::options().append(true).open(backup.join("checksums"))?;
            checksums.set_modified(SystemTime::now() - 2 * DAY)?;
        }
        Ok(())
    }

    /// The status line and body of a page.
    fn get(&self, path: &str) -> laravel::Result<String> {
        let mut stream = TcpStream::connect(("127.0.0.1", self.port))?;
        write!(
            stream,
            "GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"
        )?;
        let mut answer = String::new();
        stream.read_to_string(&mut answer)?;
        Ok(answer)
    }

    /// The server and worker processes of this site.
    fn processes(&self) -> Vec<String> {
        let found = Command::new("pgrep")
            .arg("-f")
            .arg(self.dir.join("target/release/seymour"))
            .output()
            .map(|found| String::from_utf8_lossy(&found.stdout).into_owned());
        found.unwrap_or_default().lines().map(str::to_owned).collect()
    }

    fn worker(&self) -> Option<String> {
        let found = Command::new("pgrep")
            .arg("-f")
            .arg(format!(
                "{} queue:work",
                self.dir.join("target/release/seymour").display()
            ))
            .output()
            .ok()?;
        String::from_utf8_lossy(&found.stdout).lines().next().map(str::to_owned)
    }

    fn remove(&self) {
        psql(
            "postgres",
            &format!("drop database if exists {} with (force)", self.database),
        );
        let _ = fs::remove_dir_all(&self.root);
    }
}

impl Drop for Site {
    fn drop(&mut self) {
        self.remove();
    }
}

impl Started<'_> {
    fn wait_until(&self, what: &str, mut happened: impl FnMut() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(40);
        while !happened() {
            assert!(
                Instant::now() < deadline,
                "waited too long for {what}:\n{}",
                self.site.log()
            );
            sleep(Duration::from_millis(100));
        }
    }

    fn finished(&mut self) -> laravel::Result<ExitStatus> {
        let deadline = Instant::now() + Duration::from_secs(40);
        loop {
            if let Some(status) = self.script.try_wait()? {
                return Ok(status);
            }
            assert!(Instant::now() < deadline, "it did not finish:\n{}", self.site.log());
            sleep(Duration::from_millis(100));
        }
    }

    /// What a terminal does on Ctrl+C.
    fn ctrl_c(mut self) -> laravel::Result<()> {
        Command::new("kill")
            .args(["-INT", "--", &format!("-{}", self.script.id())])
            .status()?;
        let status = self.finished()?;
        assert!(status.success(), "{}", self.site.log());
        assert_eq!(self.site.processes(), Vec::<String>::new(), "left running");
        assert!(TcpStream::connect(("127.0.0.1", self.site.port)).is_err());
        Ok(())
    }
}

impl Drop for Started<'_> {
    fn drop(&mut self) {
        if matches!(self.script.try_wait(), Ok(None)) {
            let _ = Command::new("kill")
                .args(["-TERM", "--", &format!("-{}", self.script.id())])
                .status();
            let _ = self.script.wait();
        }
    }
}

#[test]
fn one_command_backs_up_migrates_and_serves_and_ctrl_c_leaves_nothing_running() -> laravel::Result<()> {
    let site = Site::create("serves")?;
    let running = site.start()?;

    assert!(site.get("/")?.starts_with("HTTP/1.1 200"), "{}", site.log());
    let [before] = <[PathBuf; 1]>::try_from(site.backups()).unwrap_or_default();
    let tables = fs::read_to_string(before.join("rows.tsv"))?;
    assert!(
        !tables.contains("public.articles"),
        "backed up after migrating: {tables}"
    );

    let first = site.worker();
    assert!(first.is_some(), "no worker: {}", site.log());
    Command::new("kill").args(first.iter()).status()?;
    running.wait_until("a new worker", || site.worker().is_some_and(|now| Some(now) != first));
    assert!(
        site.log().contains("warning: the queue worker stopped; restarting it"),
        "{}",
        site.log()
    );

    site.age_backups()?;
    running.wait_until("the daily backup", || site.backups().len() == 2);

    psql(&site.database, "alter table articles rename to set_aside");
    let broken = site.get("/articles")?;
    assert!(broken.starts_with("HTTP/1.1 500"), "{broken}");
    assert!(!broken.contains("does not exist"), "debug was left on: {broken}");

    running.ctrl_c()
}

#[test]
fn a_later_start_backs_up_and_builds_only_when_due() -> laravel::Result<()> {
    let site = Site::create("later")?;
    site.start()?.ctrl_c()?;
    assert_eq!((site.backups().len(), site.built_pages()), (1, 1));

    site.start()?.ctrl_c()?;
    assert_eq!((site.backups().len(), site.built_pages()), (1, 1), "{}", site.log());

    site.age_backups()?;
    site.write("resources/js/app.tsx", "export default 'changed';\n")?;
    site.start()?.ctrl_c()?;
    assert_eq!((site.backups().len(), site.built_pages()), (2, 2), "{}", site.log());
    Ok(())
}

#[test]
fn a_server_that_stops_takes_the_worker_with_it() -> laravel::Result<()> {
    let site = Site::create("server")?;
    let mut running = site.start()?;
    let found = Command::new("pgrep")
        .arg("-f")
        .arg(format!("{} serve", site.dir.join("target/release/seymour").display()))
        .output()?;

    Command::new("kill")
        .arg(String::from_utf8_lossy(&found.stdout).trim())
        .status()?;

    assert!(!running.finished()?.success(), "{}", site.log());
    assert!(
        site.log()
            .contains("error: the server stopped; see the messages above\n"),
        "{}",
        site.log()
    );
    assert_eq!(site.processes(), Vec::<String>::new(), "left running");
    Ok(())
}

#[test]
fn a_running_vite_server_is_named_and_a_leftover_marker_is_removed() -> laravel::Result<()> {
    let site = Site::create("vite")?;
    let vite = TcpListener::bind("127.0.0.1:0")?;
    site.write("public/hot", &format!("http://{}", vite.local_addr()?))?;
    assert_eq!(
        site.refused()?,
        "error: the Vite dev server is running; stop npm run dev first\n"
    );

    // Pages would still ask the stopped dev server for their scripts.
    drop(vite);
    let running = site.start()?;
    assert!(!site.dir.join("public/hot").exists());
    running.ctrl_c()
}

#[test]
fn a_failed_backup_stops_before_the_database_is_changed() -> laravel::Result<()> {
    let site = Site::create("nobackup")?;
    // A folder that holds something else is never taken over for backups.
    fs::create_dir_all(site.root.join("backups"))?;
    fs::write(site.root.join("backups/holiday.txt"), "not a backup")?;

    let said = site.refused()?;

    assert!(
        said.ends_with("error: the backup failed, so nothing was changed and the site was not started\n"),
        "{said}"
    );
    let tables = psql(
        &site.database,
        "select count(*) from pg_tables where schemaname = 'public'",
    );
    assert_eq!(tables, "0");
    Ok(())
}

#[test]
fn each_thing_missing_gets_one_plain_message() -> laravel::Result<()> {
    let site = Site::create("missing")?;

    let taken = TcpListener::bind(("127.0.0.1", site.port))?;
    assert_eq!(
        site.refused()?,
        format!(
            "error: port {} is already in use; stop what is using it (is Seymour or npm run dev running?) \
             or set SERVER_PORT in .env\n",
            site.port
        )
    );
    drop(taken);

    site.stand_in("docker", "exit 1")?;
    assert_eq!(
        site.refused()?,
        "error: Docker is not running; start it, then run scripts/start again\n"
    );

    site.stand_in("node", "echo v24.1.0")?;
    assert_eq!(
        site.refused()?,
        "error: Seymour needs Node 26.14.0, and this is Node 24.1.0\n"
    );

    fs::remove_file(site.dir.join(".env"))?;
    assert_eq!(
        site.refused()?,
        "error: .env is missing; see \"Running Seymour\" in README.md\n"
    );
    // The stand-in docker would fail the database's own cleanup.
    fs::remove_file(site.dir.join("bin/docker"))?;
    Ok(())
}
