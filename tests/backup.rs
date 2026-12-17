//! SEYM-66 ticket 3: scripts/backup and scripts/restore, run against a scratch database and site
//! folder. They dump through the compose database's container, or `SEYMOUR_DB_CONTAINER`.

use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use app::models::{Article, Media, User};
use laravel::config::database::Source;
use laravel::db::{self, Json};
use laravel::model::{create, update};
use laravel::storage;
use laravel::testing::prelude::*;

const CHECKOUT: &str = env!("CARGO_MANIFEST_DIR");
const PHOTOGRAPH: &str = "tests/fixtures/sky-800x450.png";
const PASSWORD: &str = "never-printed-4471";

/// A database and a site folder of one test's own, dropped when it ends.
struct Scratch {
    database: String,
    dir: PathBuf,
}

struct Run {
    ok: bool,
    output: String,
}

impl Scratch {
    fn named(test: &str) -> Self {
        let mut hasher = DefaultHasher::new();
        CHECKOUT.hash(&mut hasher);
        let database = format!("seymour_bt_{:016x}_{test}", hasher.finish());
        let dir = std::env::temp_dir().join(&database);
        Self { database, dir }
    }

    /// `DATABASE_URL` with the scratch database in place of the developer's.
    fn url(&self) -> String {
        let app = app::configure().for_testing(CHECKOUT).create();
        let database = &app.config().database;
        let Source::Url(url) = &database.connections[&database.default].source else {
            unreachable!("DATABASE_URL sets a URL")
        };
        let url = url.split('?').next().unwrap_or(url);
        let (server, _) = url.rsplit_once('/').unwrap_or((url, ""));
        format!("{server}/{}", self.database)
    }

    /// Not `app::testing`, whose numbered test databases roll back what a test writes, so a dump
    /// would never see it.
    fn app(&self) -> Application {
        app::configure()
            .for_testing(&self.dir)
            .with_env("DATABASE_URL", self.url())
            .create()
    }

    fn create(&self) -> laravel::Result<()> {
        self.drop_database();
        let _ = fs::remove_dir_all(&self.dir);
        fs::create_dir_all(self.dir.join("storage/app/public"))?;
        for shared in ["public", "resources"] {
            std::os::unix::fs::symlink(Path::new(CHECKOUT).join(shared), self.dir.join(shared))?;
        }
        psql("postgres", &format!("create database {}", self.database));

        let migrated = Command::new(env!("CARGO_BIN_EXE_seymour"))
            .arg("migrate")
            .current_dir(&self.dir)
            .env("APP_BASE_PATH", &self.dir)
            .env("APP_ENV", "local")
            .env("DATABASE_URL", self.url())
            .output()?;
        assert!(
            migrated.status.success(),
            "{}",
            String::from_utf8_lossy(&migrated.stderr)
        );
        Ok(())
    }

    fn drop_database(&self) {
        for suffix in ["", "_restoring", "_previous"] {
            let name = self.database.chars().take(50).collect::<String>();
            let database = if suffix.is_empty() {
                self.database.clone()
            } else {
                format!("{name}{suffix}")
            };
            psql("postgres", &format!("drop database if exists {database} with (force)"));
        }
    }

    fn backups(&self) -> PathBuf {
        self.dir.join("backups")
    }

    /// A script as an editor runs it, with every setting pointed into this folder.
    fn script(&self, name: &str) -> Command {
        let url = self.url();
        let (scheme, rest) = url.split_once("://").unwrap_or(("postgres", &url));
        let (_, server) = rest.rsplit_once('@').unwrap_or(("", rest));

        let mut command = Command::new(Path::new(CHECKOUT).join("scripts").join(name));
        command
            .env("APP_BASE_PATH", &self.dir)
            .env("DATABASE_URL", format!("{scheme}://postgres:{PASSWORD}@{server}"))
            .env("BACKUP_DIR", self.backups())
            .env("BACKUP_COPY_DIR", "");
        command
    }

    fn backup(&self) -> laravel::Result<Run> {
        run(self.script("backup"), "")
    }

    fn restore(&self, backup: &str) -> laravel::Result<Run> {
        let mut command = self.script("restore");
        command.arg(backup);
        run(command, "yes\n")
    }

    /// The finished backups, oldest first.
    fn taken(&self) -> laravel::Result<Vec<String>> {
        entries(&self.backups()).map(|names| names.into_iter().filter(|name| name.starts_with("20")).collect())
    }

    fn stored_files(&self) -> laravel::Result<Vec<String>> {
        entries(&self.backups().join("files"))
    }

    fn leftover_databases(&self) -> String {
        psql(
            "postgres",
            &format!(
                "select count(*) from pg_database where datname like '{}\\_%'",
                &self.database[..self.database.len().min(50)]
            ),
        )
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        self.drop_database();
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn entries(dir: &Path) -> laravel::Result<Vec<String>> {
    let mut names = Vec::new();
    for entry in fs::read_dir(dir)? {
        names.push(entry?.file_name().to_string_lossy().into_owned());
    }
    names.sort();
    Ok(names)
}

fn run(mut command: Command, input: &str) -> laravel::Result<Run> {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    if let Some(mut stdin) = child.stdin.take() {
        // A script that stops early never reads its answer.
        let _ = stdin.write_all(input.as_bytes());
    }
    let finished = child.wait_with_output()?;
    let output = format!(
        "{}{}",
        String::from_utf8_lossy(&finished.stdout),
        String::from_utf8_lossy(&finished.stderr)
    );
    assert!(!output.contains(PASSWORD), "the password was printed: {output}");
    Ok(Run {
        ok: finished.status.success(),
        output,
    })
}

fn psql(database: &str, statement: &str) -> String {
    let container = std::env::var("SEYMOUR_DB_CONTAINER").unwrap_or_else(|_| {
        let found = Command::new("docker")
            .args(["compose", "ps", "-q", "postgres"])
            .current_dir(CHECKOUT)
            .output()
            .map(|found| String::from_utf8_lossy(&found.stdout).trim().to_owned());
        found.unwrap_or_default()
    });
    let answered = Command::new("docker")
        .args([
            "exec",
            &container,
            "psql",
            "-U",
            "postgres",
            "-qAt",
            "-v",
            "ON_ERROR_STOP=1",
        ])
        .args([
            "-d",
            database,
            "-c",
            "set client_min_messages = warning",
            "-c",
            statement,
        ])
        .output();
    let Ok(answered) = answered else {
        unreachable!("docker is needed for these tests")
    };
    assert!(
        answered.status.success(),
        "{}",
        String::from_utf8_lossy(&answered.stderr)
    );
    String::from_utf8_lossy(&answered.stdout).trim().to_owned()
}

/// A published article with an uploaded photograph, as the admin leaves them.
async fn published_with_photograph() -> laravel::Result<(Article, Media)> {
    let disk = storage::disk("public")?;
    disk.put("media/sky.png", fs::read(PHOTOGRAPH)?).await?;
    disk.put("media/sky-320.png", fs::read(PHOTOGRAPH)?).await?;
    let media = create!(Media::factory() {
        path: "media/sky.png",
        mime: "image/png",
        variants: Json([(320, "media/sky-320.png".to_owned())].into()),
    })
    .await?;
    let article = create!(Article::factory().published() {
        title: "Harbour at dawn",
        slug: "harbour",
        image_id: Some(media.id),
    })
    .await?;
    Ok((article, media))
}

fn earlier_site() -> Application {
    Scratch::named("earlier").app()
}

#[laravel::test(app = earlier_site)]
async fn a_restore_brings_back_changed_writing_and_a_removed_image(app: Application) -> laravel::Result<()> {
    let site = Scratch::named("earlier");
    site.create()?;
    let (mut article, media) = published_with_photograph().await?;
    let user = User::factory().create().await?;

    let backup = site.backup()?;
    assert!(backup.ok, "{}", backup.output);
    let [taken] = <[String; 1]>::try_from(site.taken()?).unwrap_or_default();

    update!(article { title: "Ruined" }).await?;
    app.delete(format!("/admin/media/{}", media.id))
        .acting_as(&user)
        .await
        .assert_redirect();
    app.get("/storage/media/sky.png").await.assert_not_found();

    let restore = site.restore(&taken)?;
    assert!(restore.ok, "{}", restore.output);

    // The same running application, whose connections the swap cut: its first query fails, and
    // the framework connects again.
    app.get("/articles/harbour").await.assert_status(500);
    app.get("/articles/harbour")
        .await
        .assert_inertia()
        .equals("article.title", "Harbour at dawn");
    app.get("/storage/media/sky.png").await.assert_ok();
    app.get("/storage/media/sky-320.png").await.assert_ok();
    assert_eq!(Media::find_or_fail(media.id).await?.path, "media/sky.png");
    assert_eq!(Article::find_or_fail(article.id).await?.image_id, Some(media.id));
    // The state from before the restore is kept, and nothing half-done is left behind.
    assert_eq!(site.taken()?.len(), 2);
    assert_eq!(site.leftover_databases(), "0");
    assert_eq!(entries(&site.dir.join("storage"))?, ["app"]);
    Ok(())
}

fn refused_site() -> Application {
    Scratch::named("refused").app()
}

#[laravel::test(app = refused_site)]
async fn a_damaged_or_failing_restore_leaves_the_site_as_it_was(_app: Application) -> laravel::Result<()> {
    let site = Scratch::named("refused");
    site.create()?;
    let (mut article, _) = published_with_photograph().await?;
    assert!(site.backup()?.ok);
    let [taken] = <[String; 1]>::try_from(site.taken()?).unwrap_or_default();
    let backup = site.backups().join(&taken);
    update!(article { title: "Written since" }).await?;
    let current = async || -> laravel::Result<()> {
        // A swap that was undone still cut this application's connections.
        db::default_connection()?.disconnect();
        assert_eq!(Article::find_or_fail(article.id).await?.title, "Written since");
        assert!(storage::disk("public")?.exists("media/sky.png").await?);
        assert_eq!(site.leftover_databases(), "0");
        assert_eq!(entries(&site.dir.join("storage"))?, ["app"]);
        Ok(())
    };

    let dump = fs::read(backup.join("database.dump"))?;
    fs::write(backup.join("database.dump"), &dump[..dump.len() / 2])?;
    let refused = site.restore(&taken)?;
    assert!(!refused.ok && refused.output.contains("damaged"), "{}", refused.output);
    assert_eq!(site.taken()?.len(), 1, "nothing is done for a damaged backup");
    current().await?;
    fs::write(backup.join("database.dump"), dump)?;

    let stored = site.backups().join("files").join(&site.stored_files()?[0]);
    let image = fs::read(&stored)?;
    fs::write(&stored, "not the photograph")?;
    let refused = site.restore(&taken)?;
    assert!(!refused.ok && refused.output.contains("damaged"), "{}", refused.output);
    current().await?;
    fs::write(&stored, image)?;

    // Checksums that agree with a wrong count: only checking the restored database can see it.
    let rows = fs::read_to_string(backup.join("rows.tsv"))?;
    fs::write(
        backup.join("rows.tsv"),
        rows.replace("public.articles\t1", "public.articles\t2"),
    )?;
    let sums = Command::new("sha256sum")
        .args(["database.dump", "files.tsv", "rows.tsv", "missing.txt"])
        .current_dir(&backup)
        .output()?;
    fs::write(backup.join("checksums"), sums.stdout)?;
    let refused = site.restore(&taken)?;
    assert!(
        !refused.ok && refused.output.contains("has 1 rows instead of 2"),
        "{}",
        refused.output
    );
    current().await?;
    fs::write(backup.join("rows.tsv"), rows)?;
    let sums = Command::new("sha256sum")
        .args(["database.dump", "files.tsv", "rows.tsv", "missing.txt"])
        .current_dir(&backup)
        .output()?;
    fs::write(backup.join("checksums"), sums.stdout)?;

    // The images fail to move into place after the database has been swapped.
    let bin = site.dir.join("bin");
    fs::create_dir(&bin)?;
    fs::write(
        bin.join("mv"),
        "#!/bin/sh\ncase $1 in *.restoring/*) exit 1 ;; esac\nexec /bin/mv \"$@\"\n",
    )?;
    fs::set_permissions(bin.join("mv"), std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
    let mut command = site.script("restore");
    command.arg(&taken).env(
        "PATH",
        format!("{}:{}", bin.display(), std::env::var("PATH").unwrap_or_default()),
    );
    let refused = run(command, "yes\n")?;
    assert!(
        !refused.ok && refused.output.contains("the site is as it was"),
        "{}",
        refused.output
    );
    current().await?;

    // Saying anything but yes changes nothing either.
    let mut command = site.script("restore");
    command.arg(&taken);
    assert!(!run(command, "no\n")?.ok);
    current().await
}

fn kept_site() -> Application {
    Scratch::named("kept").app()
}

#[laravel::test(app = kept_site)]
async fn backups_share_images_keep_thirty_and_can_be_copied(_app: Application) -> laravel::Result<()> {
    let site = Scratch::named("kept");
    site.create()?;
    let (mut article, _) = published_with_photograph().await?;
    storage::disk("local")?.put("notes.txt", "private").await?;

    let drive = site.dir.join("drive");
    let copying = |site: &Scratch| {
        let mut command = site.script("backup");
        command.env("BACKUP_COPY_DIR", &drive);
        command
    };

    // The second folder is not there yet, as with an unplugged drive.
    let first = run(copying(&site), "")?;
    assert!(first.ok && first.output.contains("warning:"), "{}", first.output);
    assert!(!drive.exists());
    // Two images with the same bytes, and a private file.
    assert_eq!(site.stored_files()?.len(), 2);
    let [oldest] = <[String; 1]>::try_from(site.taken()?).unwrap_or_default();

    fs::create_dir(&drive)?;
    let second = run(copying(&site), "")?;
    assert!(second.ok && !second.output.contains("warning:"), "{}", second.output);
    assert_eq!(site.stored_files()?.len(), 2, "no image is stored twice");
    assert_eq!(entries(&drive.join("files"))?, site.stored_files()?);

    // Thirty more that are older than both, the oldest with a file that no other uses.
    let orphan = "0".repeat(64);
    fs::write(site.backups().join("files").join(&orphan), "an image since removed")?;
    for day in 1..=30 {
        let older = site.backups().join(format!("2020-01-{day:02}T00-00-00Z"));
        fs::create_dir(&older)?;
        for file in entries(&site.backups().join(&oldest))? {
            fs::copy(site.backups().join(&oldest).join(&file), older.join(&file))?;
        }
    }
    let files = site.backups().join("2020-01-01T00-00-00Z/files.tsv");
    let listed = fs::read_to_string(&files)?;
    fs::write(&files, format!("{listed}{orphan}\tpublic/media/gone.png\n"))?;

    assert!(site.backup()?.ok);
    let taken = site.taken()?;
    assert_eq!(taken.len(), 30);
    assert_eq!(taken[0], "2020-01-04T00-00-00Z");
    assert!(!site.stored_files()?.contains(&orphan));
    assert_eq!(site.stored_files()?.len(), 2);

    // The copy alone is enough to restore from.
    update!(article { title: "Ruined" }).await?;
    fs::remove_dir_all(site.backups())?;
    let [_, copied] = <[String; 2]>::try_from(
        entries(&drive)?
            .into_iter()
            .filter(|name| name.starts_with("20"))
            .collect::<Vec<_>>(),
    )
    .unwrap_or_default();
    let restored = site.restore(&drive.join(copied).to_string_lossy())?;
    assert!(restored.ok, "{}", restored.output);
    db::default_connection()?.disconnect();
    assert_eq!(Article::find_or_fail(article.id).await?.title, "Harbour at dawn");
    assert_eq!(storage::disk("local")?.get("notes.txt").await?, "private".as_bytes());
    Ok(())
}
