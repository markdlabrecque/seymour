//! Issue #59: `/` shows the page ticked "Use as front page" while it is published, then the newest
//! articles. A miss gets the error page.

use app::testing::opened_now;
use std::sync::{Arc, Mutex, PoisonError};

use app::models::{Article, Media, Page, Status, User};
use app::support::RichText;
use laravel::db;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::Value;

fn paragraph(text: &str) -> Value {
    json!({ "type": "doc", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": text }] }] })
}

fn form(title: &str, slug: &str, is_front_page: bool) -> Value {
    json!({ "title": title, "slug": slug, "body": paragraph("Words."), "is_front_page": is_front_page })
}

#[laravel::test]
async fn with_nothing_published_the_front_page_is_an_empty_list(app: Application) -> laravel::Result<()> {
    create!(Page::factory() { slug: "welcome", is_front_page: true }).await?;
    Article::factory().create().await?;

    app.get("/")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Home")
        .equals("page", Value::Null)
        .equals("articles", json!([]));
    Ok(())
}

#[laravel::test]
async fn the_front_page_lists_the_five_newest_published_articles(app: Application) -> laravel::Result<()> {
    for day in 1..=6 {
        let published_at: laravel::time::Timestamp = format!("2026-11-0{day}T09:00:00Z").parse()?;
        create!(Article::factory() {
            slug: format!("day-{day}"),
            status: Status::Published,
            published_at: published_at,
        })
        .await?;
    }
    let newer: laravel::time::Timestamp = "2026-12-01T09:00:00Z".parse()?;
    // Unpublishing keeps `published_at`.
    create!(Article::factory() { slug: "unpublished", published_at: newer }).await?;
    create!(Article::factory() { slug: "draft" }).await?;

    let response = app.get("/").await;

    let page = response.assert_inertia();
    page.has_count("articles", 5);
    for (index, day) in (2..=6).rev().enumerate() {
        page.equals(&format!("articles.{index}.slug"), format!("day-{day}"));
    }
    Ok(())
}

#[laravel::test]
async fn the_front_page_shows_the_chosen_page_only_while_it_is_published(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(Article::factory().published() { slug: "news" }).await?;
    let body = RichText::paragraph("Hello <there>");
    let page = create!(Page::factory() { title: "Welcome", slug: "welcome", body, is_front_page: true }).await?;
    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&user)
        .json(
            opened_now::<Page>(
                page.id,
                json!({
                    "title": "Welcome",
                    "slug": "welcome",
                    "body": paragraph("Hello <there>"),
                    "is_front_page": true,
                    "image_texts": [{ "image_id": null, "text": "Come in." }],
                }),
            )
            .await?,
        )
        .await
        .assert_redirect();
    let publication = format!("/admin/pages/{}/publication", page.id);

    app.get("/").await.assert_inertia().equals("page", Value::Null);

    app.post(&publication).acting_as(&user).await.assert_redirect();
    app.get("/")
        .await
        .assert_inertia()
        .equals("page.title", "Welcome")
        .equals("page.body", "<p>Hello &lt;there&gt;</p>")
        .equals("page.image_texts.0.text", "Come in.")
        .equals("articles.0.slug", "news");

    app.delete(&publication).acting_as(&user).await.assert_redirect();
    app.get("/")
        .await
        .assert_inertia()
        .equals("page", Value::Null)
        .equals("articles.0.slug", "news");
    Ok(())
}

#[laravel::test]
async fn a_scheduled_page_or_article_reaches_the_front_page_only_at_its_time(app: Application) -> laravel::Result<()> {
    let tomorrow = laravel::now().timestamp() + 24.hours();
    create!(Page::factory() {
        title: "Welcome",
        slug: "welcome",
        status: Status::Published,
        published_at: tomorrow,
        is_front_page: true,
    })
    .await?;
    create!(Article::factory() { slug: "news", status: Status::Published, published_at: tomorrow }).await?;

    app.get("/")
        .await
        .assert_inertia()
        .equals("page", Value::Null)
        .equals("articles", json!([]));

    app.travel(2.days());
    app.get("/")
        .await
        .assert_inertia()
        .equals("page.title", "Welcome")
        .equals("articles.0.slug", "news");
    Ok(())
}

#[laravel::test]
async fn the_chosen_page_leaves_the_menu_and_its_address_points_to_the_front(app: Application) -> laravel::Result<()> {
    create!(Page::factory().published() { title: "Welcome", slug: "welcome", show_in_nav: true, is_front_page: true })
        .await?;
    create!(Page::factory().published() { title: "About", slug: "about", show_in_nav: true }).await?;

    let chosen = app.get("/welcome").await;
    // The site's address as the framework writes it, which is what `/` resolves to.
    chosen.assert_head().link("canonical", &laravel::config().app.url);
    chosen
        .assert_inertia()
        .component("Pages/Show")
        .equals("siteNav", json!([{ "label": "About", "href": "/about" }]));

    let about = format!("{}/about", laravel::config().app.url);
    app.get("/about").await.assert_head().link("canonical", &about);
    Ok(())
}

#[laravel::test]
async fn a_second_front_page_is_refused_naming_the_current_one(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let current = create!(Page::factory() { title: "Welcome", slug: "welcome", is_front_page: true }).await?;
    let other = create!(Page::factory() { title: "About", slug: "about" }).await?;
    let message = "“Welcome” already has this ticked. Untick it there first.";

    app.post("/admin/pages")
        .acting_as(&user)
        .json(form("Third", "third", true))
        .await
        .assert_invalid_messages(&[("is_front_page", message)]);
    app.put(format!("/admin/pages/{}", other.id))
        .acting_as(&user)
        .json(opened_now::<Page>(other.id, form("About", "about", true)).await?)
        .await
        .assert_invalid_messages(&[("is_front_page", message)]);
    assert!(!Page::find_or_fail(other.id).await?.is_front_page);

    // Saving the current one again is no second tick, and unticking it frees the place.
    for (id, title, slug, ticked) in [
        (current.id, "Welcome", "welcome", true),
        (current.id, "Welcome", "welcome", false),
        (other.id, "About", "about", true),
    ] {
        app.put(format!("/admin/pages/{id}"))
            .acting_as(&user)
            .json(opened_now::<Page>(id, form(title, slug, ticked)).await?)
            .await
            .assert_redirect();
    }
    assert!(Page::find_or_fail(other.id).await?.is_front_page);
    Ok(())
}

// Two saves at once can both pass the field's rule, so the table refuses the second.
#[laravel::test]
async fn the_table_holds_one_front_page(_app: Application) -> laravel::Result<()> {
    create!(Page::factory() { slug: "first", is_front_page: true }).await?;

    let second = create!(Page::factory() { slug: "second", is_front_page: true }).await;

    assert!(second.is_err());
    Ok(())
}

#[laravel::test]
async fn a_miss_gets_the_error_page_without_loading_the_menu(app: Application) -> laravel::Result<()> {
    create!(Page::factory().published() { slug: "about", show_in_nav: true }).await?;
    let queries = Arc::new(Mutex::new(0));
    let seen = Arc::clone(&queries);
    db::listen(move |query| {
        if query.sql.contains("pages") {
            *seen.lock().unwrap_or_else(PoisonError::into_inner) += 1;
        }
    });

    app.get("/no-such-page")
        .await
        .assert_not_found()
        .assert_inertia()
        .component("Error")
        .equals("siteNav", Value::Null);

    // The look for the page itself, and nothing for the header.
    assert_eq!(*queries.lock().unwrap_or_else(PoisonError::into_inner), 1);
    Ok(())
}

/// Issue #60: the front page's rows are the article list's.
#[laravel::test]
async fn the_front_page_shows_each_summary_and_image(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let media = create!(Media::factory() { path: "media/sky.jpg" }).await?;
    create!(Article::factory().published() { summary: "A summary.", image_id: Some(media.id) }).await?;

    app.get("/")
        .await
        .assert_inertia()
        .equals("articles.0.summary", "A summary.")
        .equals(
            "articles.0.image.url",
            storage::disk("public")?.url("media/sky.jpg").await?,
        );
    Ok(())
}
