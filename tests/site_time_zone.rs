//! GH-87: dates show their day in the site's own time zone, from `SITE_TIMEZONE`.

use app::models::{Article, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, civil};

fn new_york() -> Application {
    app::testing::configure()
        .with_env("SITE_TIMEZONE", "America/New_York")
        .create()
}

fn unset() -> Application {
    app::testing::configure().with_env("SITE_TIMEZONE", "").create()
}

/// 23:30 on November 5 in New York, already November 6 in UTC.
fn late_evening() -> laravel::Result<Timestamp> {
    Ok("2026-11-05T23:30:00-05:00".parse()?)
}

#[laravel::test(app = new_york)]
async fn every_page_shares_the_site_time_zone(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(Article::factory().published() { slug: "evening", published_at: late_evening()? }).await?;

    app.get("/")
        .await
        .assert_inertia()
        .equals("timeZone", "America/New_York");
    app.get("/articles")
        .await
        .assert_inertia()
        .equals("timeZone", "America/New_York");
    app.get("/articles/evening")
        .await
        .assert_inertia()
        .equals("timeZone", "America/New_York");
    app.get("/admin/articles")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("timeZone", "America/New_York");
    Ok(())
}

#[laravel::test(app = unset)]
async fn without_a_setting_the_site_uses_a_known_zone(app: Application) -> laravel::Result<()> {
    app.get("/")
        .await
        .assert_inertia()
        .satisfies("timeZone", |zone: String| {
            laravel::time::tz::TimeZone::get(&zone).is_ok()
        });
    Ok(())
}

#[laravel::test(app = new_york)]
async fn an_article_page_keeps_the_exact_moment_and_the_typed_date(app: Application) -> laravel::Result<()> {
    let updated_on: civil::Date = "2026-11-06".parse()?;
    create!(Article::factory().published() {
        slug: "evening",
        published_at: late_evening()?,
        updated_on: Some(updated_on),
    })
    .await?;

    app.get("/articles/evening")
        .await
        .assert_inertia()
        .equals("article.publishedAt", "2026-11-06T04:30:00Z")
        .equals("updatedOn", "2026-11-06");
    Ok(())
}

#[laravel::test(app = new_york)]
async fn the_feed_keeps_the_exact_utc_moment(app: Application) -> laravel::Result<()> {
    create!(Article::factory().published() { slug: "evening", published_at: late_evening()? }).await?;

    let feed = app.get("/feed.xml").await.text();

    assert!(feed.contains("<published>2026-11-06T04:30:00Z</published>"), "{feed}");
    Ok(())
}

#[laravel::test(app = new_york)]
async fn the_admin_list_carries_a_scheduled_entrys_go_live_moment(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let article = create!(Article::factory() { slug: "monday" }).await?;
    let goes_live = Timestamp::from_second(laravel::now().timestamp().as_second() + 24 * 60 * 60)?;
    app.post(format!("/admin/articles/{}/publication", article.id))
        .acting_as(&user)
        .json(json!({ "publish_at": goes_live }))
        .await
        .assert_redirect_to(format!("/admin/articles/{}/edit", article.id));

    app.get("/admin/articles")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("entries.0.publication.status", "scheduled")
        .equals("entries.0.publication.publishedAt", goes_live);
    Ok(())
}

#[test]
fn an_unknown_site_time_zone_stops_the_app_at_start() {
    let error = app::testing::configure()
        .with_env("SITE_TIMEZONE", "Mars/Base")
        .try_create()
        .err()
        .map(|error| error.to_string());

    assert!(
        error.as_deref().is_some_and(|message| message.contains(
            "`SITE_TIMEZONE` is set to `Mars/Base`, which is invalid: \"Mars/Base\" is not a known time zone (use an IANA name such as Europe/London)"
        )),
        "expected the app to refuse to start, got {error:?}"
    );
}
