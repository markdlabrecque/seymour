//! Issue #84: a save that meets another one half way. The rival holds an uncommitted change on its
//! own connection, so these need a database that really commits, one for each test.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

mod support;

use app::models::{Article, Page, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;
use support::{CHECKOUT, database_container, database_name, database_url, drop_database, psql};

const BODY: &str = r#"{"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"Words."}]}]}"#;

/// A migrated database of one test's own, dropped when it ends.
struct Scratch {
    database: String,
}

impl Scratch {
    fn create(test: &str) -> laravel::Result<Self> {
        let scratch = Self {
            database: database_name("seymour_er", test),
        };
        drop_database(&scratch.database);
        psql("postgres", &format!("create database {}", scratch.database));
        let migrated = Command::new(env!("CARGO_BIN_EXE_seymour"))
            .arg("migrate")
            .current_dir(CHECKOUT)
            .env("APP_ENV", "local")
            .env("DATABASE_URL", database_url(&scratch.database))
            .output()?;
        assert!(
            migrated.status.success(),
            "{}",
            String::from_utf8_lossy(&migrated.stderr)
        );
        Ok(scratch)
    }

    /// Not `app::testing`, which runs a test inside one transaction that no rival could see into.
    fn app(&self) -> Application {
        app::configure()
            .for_testing(CHECKOUT)
            .with_envs([
                ("APP_ENV", "testing"),
                ("BCRYPT_ROUNDS", "4"),
                ("CACHE_STORE", "memory"),
                ("SESSION_DRIVER", "memory"),
            ])
            .with_env("DATABASE_URL", database_url(&self.database))
            .create()
    }

    /// Makes `change` on a connection of its own, and commits it once another connection is
    /// waiting on it. The thread answers whether one ever did.
    fn rival(&self, change: &str) -> laravel::Result<JoinHandle<bool>> {
        let mut rival: Child = Command::new("docker")
            .args(["exec", "-i", &database_container(), "psql", "-U", "postgres", "-qAt"])
            .args(["-v", "ON_ERROR_STOP=1", "-d", &self.database])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let (Some(mut stdin), Some(stdout)) = (rival.stdin.take(), rival.stdout.take()) else {
            return Err(laravel::Error::msg("psql has no pipes"));
        };
        writeln!(stdin, "begin; {change};\n\\echo held")?;
        let mut held = String::new();
        BufReader::new(stdout).read_line(&mut held)?;
        assert_eq!(held.trim(), "held", "the rival's change failed");

        let database = self.database.clone();
        Ok(thread::spawn(move || {
            let waiting = "select count(*) from pg_stat_activity \
                           where datname = current_database() and wait_event_type = 'Lock'";
            let give_up = Instant::now() + Duration::from_secs(20);
            let mut seen = false;
            while !seen && Instant::now() < give_up {
                seen = psql(&database, waiting) != "0";
            }
            let committed = writeln!(stdin, "commit;").is_ok();
            drop(stdin);
            seen && committed && rival.wait().is_ok_and(|status| status.success())
        }))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        drop_database(&self.database);
    }
}

fn waited_for(rival: JoinHandle<bool>) -> bool {
    rival.join().unwrap_or_default()
}

fn page_insert(title: &str, slug: &str, front: bool) -> String {
    format!(
        "insert into pages (title, slug, body, show_in_nav, is_front_page, status, created_at, updated_at) \
         values ('{title}', '{slug}', '{BODY}', false, {front}, 'draft', now(), now())"
    )
}

fn page_form(slug: &str, front: bool, version: laravel::time::Timestamp) -> Value {
    json!({
        "title": "About", "slug": slug, "body": serde_json::from_str::<Value>(BODY).unwrap_or_default(),
        "is_front_page": front, "updated_at": version,
    })
}

#[laravel::test]
async fn two_front_page_ticks_at_once_answer_at_the_field(_app: Application) -> laravel::Result<()> {
    let scratch = Scratch::create("front")?;
    let app = scratch.app();
    app.scope(async || {
        let user = User::factory().create().await?;
        let page = create!(Page::factory() { title: "About", slug: "about" }).await?;
        let rival = scratch.rival(&page_insert("Welcome", "welcome", true))?;

        app.put(format!("/admin/pages/{}", page.id))
            .acting_as(&user)
            .json(page_form("about", true, page.updated_at))
            .await
            .assert_invalid_messages(&[(
                "is_front_page",
                "“Welcome” already has this ticked. Untick it there first.",
            )]);

        assert!(waited_for(rival), "the save never met the rival's");
        Ok(())
    })
    .await
}

#[laravel::test]
async fn two_saves_taking_one_address_at_once_answer_at_the_field(_app: Application) -> laravel::Result<()> {
    let scratch = Scratch::create("address")?;
    let app = scratch.app();
    app.scope(async || {
        let user = User::factory().create().await?;
        let page = create!(Page::factory() { title: "About", slug: "about" }).await?;

        let rival = scratch.rival(&page_insert("Visit", "visit", false))?;
        app.put(format!("/admin/pages/{}", page.id))
            .acting_as(&user)
            .json(page_form("visit", false, page.updated_at))
            .await
            .assert_invalid(&["slug"]);
        assert!(waited_for(rival), "the update never met the rival's");

        let rival = scratch.rival(&page_insert("Find us", "find-us", false))?;
        app.post("/admin/pages")
            .acting_as(&user)
            .json(json!({
                "title": "Find us", "slug": "find-us",
                "body": serde_json::from_str::<Value>(BODY)?,
            }))
            .await
            .assert_invalid(&["slug"]);
        assert!(waited_for(rival), "the create never met the rival's");

        assert_eq!(Page::find_or_fail(page.id).await?.slug, "about");
        Ok(())
    })
    .await
}

// Both saves started from the same copy, so checking the version without holding the row would
// let the second one through.
#[laravel::test]
async fn a_save_waits_for_one_in_progress_and_is_then_refused(_app: Application) -> laravel::Result<()> {
    let scratch = Scratch::create("locked")?;
    let app = scratch.app();
    app.scope(async || {
        let user = User::factory().create().await?;
        let article = create!(Article::factory() { title: "Autumn list", slug: "autumn-list" }).await?;
        let rival = scratch.rival(&format!(
            "update articles set title = 'Autumn reading', updated_at = updated_at + interval '1 second' \
             where id = {}",
            article.id
        ))?;

        app.put(format!("/admin/articles/{}", article.id))
            .acting_as(&user)
            .json(json!({
                "title": "Mine", "slug": "autumn-list", "body": article.body,
                "updated_at": article.updated_at,
            }))
            .await
            .assert_invalid(&["updated_at"]);

        assert!(waited_for(rival), "the save never waited for the rival's");
        assert_eq!(Article::find_or_fail(article.id).await?.title, "Autumn reading");
        Ok(())
    })
    .await
}

// Issue #108: a move that waited for another must swap with the page's neighbour as it is now.
#[laravel::test]
async fn two_menu_moves_at_once_leave_one_clear_order(_app: Application) -> laravel::Result<()> {
    let scratch = Scratch::create("menu")?;
    let app = scratch.app();
    app.scope(async || {
        let user = User::factory().create().await?;
        let mut pages = Vec::new();
        for slug in ["alpha", "bravo", "charlie"] {
            pages.push(create!(Page::factory() { title: slug, slug, show_in_nav: true }).await?);
        }
        let (bravo, charlie) = (&pages[1], &pages[2]);
        let rival = scratch.rival(&format!(
            "update pages set nav_position = case id when {} then {} else {} end where id in ({0}, {3})",
            charlie.id, bravo.nav_position, charlie.nav_position, bravo.id
        ))?;

        app.put(format!("/admin/pages/menu/{}", bravo.id))
            .acting_as(&user)
            .json(json!({ "direction": "up" }))
            .await
            .assert_redirect_to("/admin/pages/menu");

        assert!(waited_for(rival), "the move never waited for the rival's");
        let order: Vec<String> = Page::in_menu().get().await?.into_iter().map(|page| page.slug).collect();
        assert!(
            [["alpha", "bravo", "charlie"], ["bravo", "charlie", "alpha"]].contains(&[
                order[0].as_str(),
                order[1].as_str(),
                order[2].as_str()
            ]),
            "{order:?}"
        );
        Ok(())
    })
    .await
}
