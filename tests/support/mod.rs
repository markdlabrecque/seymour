//! What the script tests share: a database of one test's own, on the server `DATABASE_URL` names.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::process::Command;

use laravel::config::database::Source;

pub const CHECKOUT: &str = env!("CARGO_MANIFEST_DIR");

/// A name no other test or checkout uses.
pub fn database_name(prefix: &str, test: &str) -> String {
    let mut hasher = DefaultHasher::new();
    CHECKOUT.hash(&mut hasher);
    format!("{prefix}_{:016x}_{test}", hasher.finish())
}

/// `DATABASE_URL` with `database` in place of the developer's.
pub fn database_url(database: &str) -> String {
    let app = app::configure().for_testing(CHECKOUT).create();
    let config = &app.config().database;
    let Source::Url(url) = &config.connections[&config.default].source else {
        unreachable!("DATABASE_URL sets a URL")
    };
    let url = url.split('?').next().unwrap_or(url);
    let (server, _) = url.rsplit_once('/').unwrap_or((url, ""));
    format!("{server}/{database}")
}

/// The container the scripts dump through: `SEYMOUR_DB_CONTAINER`, or compose's.
pub fn database_container() -> String {
    std::env::var("SEYMOUR_DB_CONTAINER").unwrap_or_else(|_| {
        let found = Command::new("docker")
            .args(["compose", "ps", "-q", "postgres"])
            .current_dir(CHECKOUT)
            .output()
            .map(|found| String::from_utf8_lossy(&found.stdout).trim().to_owned());
        found.unwrap_or_default()
    })
}

pub fn psql(database: &str, statement: &str) -> String {
    match try_psql(database, statement) {
        Ok(answer) => answer,
        Err(why) => unreachable!("{why}"),
    }
}

/// Never panics: in a `Drop` that a failed test is unwinding through, that would abort every test.
#[expect(
    clippy::print_stderr,
    reason = "a cleanup that failed has only the test's output to say so"
)]
pub fn drop_database(database: &str) {
    let statement = format!("drop database if exists {database} with (force)");
    if let Err(why) = try_psql("postgres", &statement) {
        eprintln!("could not drop the scratch database {database}: {why}");
    }
}

fn try_psql(database: &str, statement: &str) -> Result<String, String> {
    let answered = Command::new("docker")
        .args([
            "exec",
            &database_container(),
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
        .output()
        .map_err(|error| format!("docker is needed for these tests: {error}"))?;
    if !answered.status.success() {
        return Err(String::from_utf8_lossy(&answered.stderr).trim().to_owned());
    }
    Ok(String::from_utf8_lossy(&answered.stdout).trim().to_owned())
}
