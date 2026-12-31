//! GH-106: the admin shows when `scripts/backup` last finished, read from a scratch `BACKUP_DIR`.

use std::fs;
use std::path::{Path, PathBuf};

use app::models::User;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::{Dates, Span, ZonedDateTime};
use serde_json::{Value, json};

/// A folder of the test's own, so tests running at once never share one.
fn scratch(test: &str) -> PathBuf {
    std::env::temp_dir().join(format!("seymour-backup-status-{test}-{}", std::process::id()))
}

macro_rules! scratch_app {
    ($($test:ident),*) => {$(
        fn $test() -> Application {
            let dir = scratch(stringify!($test)).to_string_lossy().into_owned();
            app::testing::configure().with_env("BACKUP_DIR", dir).create()
        }
    )*};
}

scratch_app!(
    recent, old, none, unfinished, unreadable, private, signed_out, cached, two_days
);

/// Empties the test's folder; the app reads it only when a page asks.
fn fresh(test: &str) -> laravel::Result<PathBuf> {
    let dir = scratch(test);
    remove(&dir)?;
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn remove(path: &Path) -> laravel::Result<()> {
    if path.is_dir() {
        fs::remove_dir_all(path)?;
    } else if path.exists() {
        fs::remove_file(path)?;
    }
    Ok(())
}

/// A finished backup made `ago`, as the script names it, and its time as the page shows it.
fn backup(dir: &Path, ago: Span) -> laravel::Result<String> {
    let made = laravel::now().minus(ago);
    let folder = dir.join(name(&made));
    fs::create_dir_all(&folder)?;
    fs::write(folder.join("checksums"), "")?;
    Ok(made.format("%Y-%m-%dT%H:%M:%SZ"))
}

fn name(made: &ZonedDateTime) -> String {
    made.format("%Y-%m-%dT%H-%M-%SZ")
}

fn state(state: &str, made_at: Option<&str>) -> Value {
    json!({ "state": state, "madeAt": made_at })
}

async fn account(app: &Application, editor: &User) -> TestResponse {
    app.get("/admin/account").acting_as(editor).await
}

#[laravel::test(app = recent)]
async fn a_recent_backup_shows_its_utc_time(app: Application) -> laravel::Result<()> {
    let dir = fresh("recent")?;
    let made_at = backup(&dir, 1.hour())?;
    let editor = User::factory().create().await?;

    account(&app, &editor)
        .await
        .assert_inertia()
        .component("Admin/Account/Edit")
        .equals("backup", state("recent", Some(&made_at)));

    remove(&dir)
}

#[laravel::test(app = old)]
async fn a_backup_over_two_days_old_is_old_on_every_admin_page(app: Application) -> laravel::Result<()> {
    let dir = fresh("old")?;
    let made_at = backup(&dir, 3.days())?;
    let editor = User::factory().create().await?;

    account(&app, &editor)
        .await
        .assert_inertia()
        .equals("backup", state("old", Some(&made_at)));
    app.get("/admin/articles")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("backup", state("old", Some(&made_at)));

    remove(&dir)
}

#[laravel::test(app = none)]
async fn an_empty_or_missing_folder_has_no_backup(app: Application) -> laravel::Result<()> {
    let dir = fresh("none")?;
    let editor = User::factory().create().await?;

    account(&app, &editor)
        .await
        .assert_inertia()
        .equals("backup", state("none", None));

    remove(&dir)?;
    app.travel(2.minutes());
    account(&app, &editor)
        .await
        .assert_inertia()
        .equals("backup", state("none", None));
    Ok(())
}

#[laravel::test(app = unfinished)]
async fn an_unfinished_backup_does_not_count(app: Application) -> laravel::Result<()> {
    let dir = fresh("unfinished")?;
    let editor = User::factory().create().await?;
    let unchecked = dir.join(name(&laravel::now()));
    fs::create_dir_all(&unchecked)?;
    fs::write(unchecked.join("database.dump"), "")?;

    account(&app, &editor)
        .await
        .assert_inertia()
        .equals("backup", state("none", None));

    let made_at = backup(&dir, 3.days())?;
    let partial = dir.join(format!(".partial-{}", name(&laravel::now().minus(1.minute()))));
    fs::create_dir_all(&partial)?;
    fs::write(partial.join("checksums"), "")?;
    app.travel(2.minutes());

    account(&app, &editor)
        .await
        .assert_inertia()
        .equals("backup", state("old", Some(&made_at)));

    remove(&dir)
}

#[laravel::test(app = unreadable)]
async fn a_folder_that_cannot_be_read_cannot_be_checked(app: Application) -> laravel::Result<()> {
    let path = scratch("unreadable");
    remove(&path)?;
    fs::write(&path, "not a folder")?;
    let editor = User::factory().create().await?;

    account(&app, &editor)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("backup", state("unknown", None));

    remove(&path)
}

#[laravel::test(app = private)]
async fn the_folder_path_is_never_sent(app: Application) -> laravel::Result<()> {
    let dir = fresh("private")?;
    backup(&dir, 1.hour())?;
    let editor = User::factory().create().await?;
    let leaf = dir
        .file_name()
        .map_or_default(|leaf| leaf.to_string_lossy().into_owned());

    let page = account(&app, &editor).await;

    page.assert_ok();
    assert_ne!(leaf, "");
    assert!(page.text().contains("madeAt"));
    assert!(!page.text().contains(&leaf));

    remove(&dir)
}

#[laravel::test(app = signed_out)]
async fn signed_out_visitors_and_public_pages_get_none_of_this(app: Application) -> laravel::Result<()> {
    let dir = fresh("signed_out")?;
    backup(&dir, 3.days())?;
    let editor = User::factory().create().await?;

    for page in ["/login", "/", "/articles"] {
        app.get(page).await.assert_inertia().missing("backup");
    }
    app.get("/admin/account").await.assert_redirect_to("/login");
    for page in ["/", "/articles"] {
        app.get(page)
            .acting_as(&editor)
            .await
            .assert_inertia()
            .missing("backup");
    }

    remove(&dir)
}

#[laravel::test(app = cached)]
async fn the_folder_is_read_at_most_once_a_minute(app: Application) -> laravel::Result<()> {
    let dir = fresh("cached")?;
    let editor = User::factory().create().await?;

    account(&app, &editor)
        .await
        .assert_inertia()
        .equals("backup", state("none", None));

    let made_at = backup(&dir, 0.minutes())?;
    account(&app, &editor)
        .await
        .assert_inertia()
        .equals("backup", state("none", None));

    app.travel(2.minutes());
    account(&app, &editor)
        .await
        .assert_inertia()
        .equals("backup", state("recent", Some(&made_at)));

    remove(&dir)
}

#[laravel::test(app = two_days)]
async fn a_backup_turns_old_once_two_days_pass(app: Application) -> laravel::Result<()> {
    let dir = fresh("two_days")?;
    let made_at = backup(&dir, 47.hours())?;
    let editor = User::factory().create().await?;

    account(&app, &editor)
        .await
        .assert_inertia()
        .equals("backup", state("recent", Some(&made_at)));

    app.travel(2.hours());
    account(&app, &editor)
        .await
        .assert_inertia()
        .equals("backup", state("old", Some(&made_at)));

    remove(&dir)
}
