//! When `scripts/backup` last finished, read from its folder's names alone.

use std::path::{Path, PathBuf};
use std::{env, fs, io};

use laravel::cache;
use laravel::prelude::*;
use laravel::task;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::config::backups::Backups;

/// The newest finished backup, as the admin's shared `backup` prop: a state and its UTC time.
///
/// The folder's path is never part of it, and a folder that can't be read is `unknown`.
pub async fn status() -> Value {
    let newest = match cache::remember("backups:newest", 1.minute(), async || Ok(scan().await)).await {
        Ok(newest) => newest,
        Err(error) => {
            tracing::warn!(%error, "the cache could not hold the newest backup, so the folder is read directly");
            scan().await
        }
    };

    let old_before = laravel::now().minus(2.days()).timestamp();
    match newest {
        Newest::Made(made_at) if made_at < old_before => json!({ "state": "old", "madeAt": made_at }),
        Newest::Made(made_at) => json!({ "state": "recent", "madeAt": made_at }),
        Newest::None => json!({ "state": "none", "madeAt": null }),
        Newest::Unknown => json!({ "state": "unknown", "madeAt": null }),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Newest {
    Made(Timestamp),
    None,
    Unknown,
}

async fn scan() -> Newest {
    let Some(dir) = folder() else {
        tracing::warn!("HOME is not set, so the backup folder can't be found");
        return Newest::Unknown;
    };

    task::spawn_blocking(move || newest_in(&dir))
        .await
        .unwrap_or_else(|error| {
            tracing::warn!(%error, "reading the backup folder stopped");
            Newest::Unknown
        })
}

/// The folder `scripts/lib/backup.sh` resolves: a relative path is inside the checkout.
fn folder() -> Option<PathBuf> {
    let setting = laravel::config().section::<Backups>().dir.clone().unwrap_or_default();
    let home = || env::var_os("HOME").map(PathBuf::from);

    match setting.trim() {
        "" => Some(home()?.join("seymour-backups")),
        "~" => home(),
        path if path.starts_with("~/") => Some(home()?.join(&path[2..])),
        path if Path::new(path).is_absolute() => Some(PathBuf::from(path)),
        path => Some(laravel::config().app.base_path.join(path)),
    }
}

/// The newest folder named by its UTC time that holds a `checksums` file, which the script
/// writes last; `.partial-…` folders and folders without one are unfinished.
fn newest_in(dir: &Path) -> Newest {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        // The script makes the folder with its first backup.
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Newest::None,
        Err(error) => return unreadable(&error),
    };

    let mut newest = None;
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => return unreadable(&error),
        };
        let Some(made) = entry.file_name().to_str().and_then(made_at) else {
            continue;
        };
        if entry.path().join("checksums").is_file() && newest.is_none_or(|newest| made > newest) {
            newest = Some(made);
        }
    }

    newest.map_or(Newest::None, Newest::Made)
}

fn unreadable(error: &io::Error) -> Newest {
    tracing::warn!(%error, "the backup folder could not be read");
    Newest::Unknown
}

/// The time in a backup's name, `2026-01-31T18-00-00Z`, or `…Z-2` for a second one that second.
fn made_at(name: &str) -> Option<Timestamp> {
    let (stamp, suffix) = name.split_at_checked(20)?;
    let is_suffix = suffix.is_empty()
        || suffix
            .strip_prefix('-')
            .is_some_and(|number| !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit()));
    let (date, time) = stamp.strip_suffix('Z')?.split_once('T')?;
    let shaped = date.len() == 10
        && time.len() == 8
        && time.bytes().enumerate().all(|(at, byte)| match at {
            2 | 5 => byte == b'-',
            _ => byte.is_ascii_digit(),
        });
    if !is_suffix || !shaped {
        return None;
    }

    format!("{date}T{}Z", time.replace('-', ":")).parse().ok()
}

#[cfg(test)]
mod tests {
    use super::made_at;

    fn parsed(name: &str) -> Option<String> {
        made_at(name).map(|time| time.to_string())
    }

    #[test]
    fn a_backup_name_gives_its_utc_time() {
        assert_eq!(parsed("2026-01-31T18-00-00Z").as_deref(), Some("2026-01-31T18:00:00Z"));
        assert_eq!(
            parsed("2026-01-31T18-00-00Z-2").as_deref(),
            Some("2026-01-31T18:00:00Z")
        );
    }

    #[test]
    fn other_names_are_not_backups() {
        for name in [
            ".partial-2026-01-31T18-00-00Z",
            "files",
            ".seymour-backups",
            "2026-02-30T18-00-00Z",
            "2026-01-31T25-00-00Z",
            "2026-01-31T18:00:00Z",
            "2026-01-31T18-00-00Z-",
            "2026-01-31T18-00-00Z.old",
            "2026-01-31",
        ] {
            assert_eq!(parsed(name), None, "{name}");
        }
    }
}
