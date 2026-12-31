//! Issue #61: editors schedule an article or page to go live at a future time.

use app::models::{Article, Page, Status, Tag, User};
use app::testing::opened_now;
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::Value;

fn paragraph(text: &str) -> Value {
    json!({ "type": "doc", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": text }] }] })
}

/// Schedules the entry at `member` to go live a day from now.
async fn schedule(app: &Application, user: &User, member: &str) {
    app.post(format!("{member}/publication"))
        .acting_as(user)
        .json(json!({ "publish_at": laravel::now().timestamp() + 24.hours() }))
        .await
        .assert_redirect_to(format!("{member}/edit"));
}

#[laravel::test]
async fn a_scheduled_article_appears_everywhere_once_its_time_arrives(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let scheduled = create!(Article::factory() { slug: "monday" }).await?;
    create!(Article::factory().published() { slug: "friday", related_article_id: Some(scheduled.id) }).await?;
    let tag = create!(Tag::factory() { name: "garden" }).await?;
    db::table("article_tag")
        .insert(db::values! { article_id: scheduled.id, tag_id: tag.id, position: 0 })
        .await?;
    schedule(&app, &user, &format!("/admin/articles/{}", scheduled.id)).await;

    app.get("/articles/monday").await.assert_not_found();
    app.get("/articles").await.assert_inertia().has_count("articles", 1);
    app.get("/articles?tag=garden")
        .await
        .assert_inertia()
        .has_count("articles", 0);
    app.get("/articles/friday")
        .await
        .assert_inertia()
        .equals("relatedArticle", Value::Null);

    app.travel(25.hours());

    app.get("/articles/monday")
        .await
        .assert_inertia()
        .component("Articles/Show");
    app.get("/articles").await.assert_inertia().has_count("articles", 2);
    app.get("/articles?tag=garden")
        .await
        .assert_inertia()
        .has_count("articles", 1);
    app.get("/articles/friday")
        .await
        .assert_inertia()
        .equals("relatedArticle.url", "/articles/monday");
    Ok(())
}

#[laravel::test]
async fn a_scheduled_page_joins_the_menu_once_its_time_arrives(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let page = create!(Page::factory() { title: "Events", slug: "events", show_in_nav: true }).await?;
    schedule(&app, &user, &format!("/admin/pages/{}", page.id)).await;

    app.get("/events").await.assert_not_found();
    app.get("/articles").await.assert_inertia().equals("siteNav", json!([]));

    app.travel(25.hours());

    app.get("/events").await.assert_inertia().component("Pages/Show");
    app.get("/articles")
        .await
        .assert_inertia()
        .equals("siteNav", json!([{ "label": "Events", "href": "/events" }]));
    Ok(())
}

#[laravel::test]
async fn the_admin_shows_scheduled_until_the_time_arrives(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let article = Article::factory().create().await?;
    let member = format!("/admin/articles/{}", article.id);
    schedule(&app, &user, &member).await;

    app.get(format!("{member}/edit"))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("entry.publication.status", "scheduled");

    app.travel(25.hours());

    app.get(format!("{member}/edit"))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("entry.publication.status", "published")
        .equals("entry.publication.canSchedule", false);
    Ok(())
}

#[laravel::test]
async fn a_past_time_is_refused(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let article = Article::factory().create().await?;

    app.post(format!("/admin/articles/{}/publication", article.id))
        .acting_as(&user)
        .json(json!({ "publish_at": "2026-01-01T09:00:00Z" }))
        .await
        .assert_invalid_messages(&[("publish_at", "Choose a time in the future.")]);

    let article = Article::find_or_fail(article.id).await?;
    assert_eq!(article.status, Status::Draft);
    assert_eq!(article.published_at, None);
    Ok(())
}

#[laravel::test]
async fn an_entry_that_has_been_live_cannot_be_scheduled(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let first_live: Timestamp = "2026-01-01T09:00:00Z".parse()?;
    let live = Page::factory().published().create().await?;
    let unpublished = create!(Page::factory() { published_at: Some(first_live) }).await?;

    for page in [live, unpublished] {
        app.post(format!("/admin/pages/{}/publication", page.id))
            .acting_as(&user)
            .json(json!({ "publish_at": "2099-01-01T09:00:00Z" }))
            .await
            .assert_invalid_messages(&[("publish_at", "never been live")]);

        let stored = Page::find_or_fail(page.id).await?;
        assert_eq!(stored.status, page.status);
        assert!(stored.published_at.is_some_and(|at| at <= laravel::now().timestamp()));
    }
    Ok(())
}

#[laravel::test]
async fn the_slug_stays_open_until_the_entry_is_live(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let article = create!(Article::factory() { slug: "before" }).await?;
    let member = format!("/admin/articles/{}", article.id);
    schedule(&app, &user, &member).await;

    app.put(&member)
        .acting_as(&user)
        .json(
            opened_now::<Article>(
                article.id,
                json!({ "title": "Title", "slug": "while-scheduled", "body": paragraph("Body") }),
            )
            .await?,
        )
        .await
        .assert_redirect();
    assert_eq!(Article::find_or_fail(article.id).await?.slug, "while-scheduled");

    app.travel(25.hours());

    app.put(&member)
        .acting_as(&user)
        .json(
            opened_now::<Article>(
                article.id,
                json!({ "title": "Title", "slug": "after", "body": paragraph("Body") }),
            )
            .await?,
        )
        .await
        .assert_invalid_messages(&[("slug", "can't change")]);
    Ok(())
}

#[laravel::test]
async fn cancelling_returns_a_draft_whose_slug_can_change(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let article = create!(Article::factory() { slug: "before" }).await?;
    let member = format!("/admin/articles/{}", article.id);
    schedule(&app, &user, &member).await;

    app.delete(format!("{member}/publication"))
        .acting_as(&user)
        .await
        .assert_redirect_to(format!("{member}/edit"));

    let cancelled = Article::find_or_fail(article.id).await?;
    assert_eq!(cancelled.status, Status::Draft);
    assert_eq!(cancelled.published_at, None);

    app.travel(25.hours());
    app.get("/articles/before").await.assert_not_found();

    app.put(&member)
        .acting_as(&user)
        .json(
            opened_now::<Article>(
                article.id,
                json!({ "title": "Title", "slug": "after", "body": paragraph("Body") }),
            )
            .await?,
        )
        .await
        .assert_redirect();
    assert_eq!(Article::find_or_fail(article.id).await?.slug, "after");
    Ok(())
}
