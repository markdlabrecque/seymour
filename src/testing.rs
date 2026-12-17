use std::hash::{DefaultHasher, Hash, Hasher};

use laravel::Application;
use laravel::config::database::Source;
use laravel::foundation::ApplicationBuilder;
use laravel::model::Model;
use serde_json::Value;

use crate::content::{self, ContentType};

// Admin pages read the backup folder, and its default holds the developer's own backups.
const NO_BACKUPS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/target/no-backups");

/// Create a fresh application for tests, reading `.env.testing` or `.env` with the overrides below.
#[must_use]
pub fn create() -> Application {
    configure().create()
}

pub fn configure() -> ApplicationBuilder {
    crate::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("APP_NAME", "Seymour"),
            ("APP_DEBUG", "true"),
            ("APP_URL", "http://localhost"),
            ("BACKUP_DIR", NO_BACKUPS),
            ("BCRYPT_ROUNDS", "4"),
            ("BROADCAST_CONNECTION", "discard"),
            ("CACHE_STORE", "memory"),
            ("FEATURE_STORE", "memory"),
            ("INERTIA_SSR", "false"),
            ("MAIL_MAILER", "log"),
            ("OTEL_SDK_DISABLED", "true"),
            ("QUEUE_CONNECTION", "sync"),
            ("SEARCH_ENGINE", "database"),
            ("SESSION_DRIVER", "memory"),
            ("SMS_SENDER", "log"),
            ("WORKFLOW_STORE", "memory"),
        ])
        .with_config(|config, _| {
            let database = &mut config.database;
            if let Some(connection) = database.connections.get_mut(&database.default)
                && let Source::Url(url) = &mut connection.source
            {
                *url = checkout_database_url(url, env!("CARGO_MANIFEST_DIR"));
            }
        })
        .refresh_database()
}

/// `body` with the `updated_at` that an edit form opened on the entry just now would send.
///
/// # Errors
///
/// Fails when the entry can't be read or its time can't be serialized.
pub async fn opened_now<M: ContentType>(key: <M as Model>::Key, mut body: Value) -> laravel::Result<Value> {
    let entry = <M as ContentType>::query().find_or_fail(key).await?;
    body["updated_at"] = serde_json::to_value(content::version(&entry).await?)?;
    Ok(body)
}

/// Adds the checkout to the name of the database that `refresh_database` makes numbered copies of.
///
/// The framework marks a copy as in use with a lock file in `$TMPDIR`, so runs with different
/// temporary directories would otherwise take the same copy at the same time.
fn checkout_database_url(url: &str, checkout: &str) -> String {
    let mut hasher = DefaultHasher::new();
    checkout.hash(&mut hasher);
    let id = hasher.finish();

    match url.split_once('?') {
        Some((base, options)) => format!("{base}_{id:016x}?{options}"),
        None => format!("{url}_{id:016x}"),
    }
}

#[cfg(test)]
mod tests {
    use laravel::config::database::Source;

    use super::{checkout_database_url, configure};
    use crate::config::backups::Backups;

    // No test reads the developer's own backups unless it names a folder itself.
    #[test]
    fn the_test_application_looks_for_backups_inside_its_checkout() {
        let app = configure().create();
        let dir = app.config().section::<Backups>().dir.clone().unwrap_or_default();

        assert!(dir.starts_with(env!("CARGO_MANIFEST_DIR")), "{dir:?}");
    }

    // Test runs from two checkouts at the same time never use each other's databases.
    #[test]
    fn each_checkout_names_its_own_test_databases() {
        let url = "postgres://postgres:password@127.0.0.1:5433/laravel";
        let one = checkout_database_url(url, "/work/seymour-one");
        let two = checkout_database_url(url, "/work/seymour-two");

        assert_ne!(one, two);
        assert!(one.starts_with("postgres://postgres:password@127.0.0.1:5433/laravel_"));
    }

    #[test]
    fn the_test_application_adds_its_checkout_to_the_database_name() {
        let app = configure()
            .with_env("DATABASE_URL", "postgres://127.0.0.1/laravel?sslmode=disable")
            .create();
        let database = &app.config().database;

        let Source::Url(url) = &database.connections[&database.default].source else {
            unreachable!("DATABASE_URL sets a URL")
        };
        let (base, options) = url.split_once('?').unwrap_or((url, ""));
        assert!(base.starts_with("postgres://127.0.0.1/laravel_"), "{base}");
        assert_eq!(options, "sslmode=disable");
    }
}
