//! Issue #20: a published page answers at `/{slug}`, from the web fallback.

use std::sync::{Arc, Mutex, PoisonError};

use app::models::{Page, User};
use app::support::RichText;
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

fn paragraph(text: &str) -> Value {
    json!({ "type": "doc", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": text }] }] })
}

#[laravel::test]
async fn visitors_can_read_a_published_page(app: Application) -> laravel::Result<()> {
    let body = RichText::paragraph("Hello <world>");
    create!(Page::factory().published() { title: "About us", slug: "about", body }).await?;
    let title = format!("About us · {}", laravel::config().app.name);

    for path in ["/about", "/about/"] {
        let response = app.get(path).await;
        response.assert_head().title(&title);
        response
            .assert_inertia()
            .component("Pages/Show")
            .equals("title", "About us")
            .equals("body", "<p>Hello &lt;world&gt;</p>");
    }
    Ok(())
}

#[laravel::test]
async fn drafts_unpublished_and_unknown_pages_are_not_found(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(Page::factory() { slug: "draft" }).await?;
    let gone = create!(Page::factory().published() { slug: "gone" }).await?;
    app.delete(format!("/admin/pages/{}/publication", gone.id))
        .acting_as(&user)
        .await
        .assert_redirect();

    for path in ["/draft", "/gone", "/no-such-page"] {
        app.get(path).await.assert_not_found();
    }
    Ok(())
}

#[laravel::test]
async fn paths_that_cannot_name_a_page_are_not_looked_up(app: Application) -> laravel::Result<()> {
    create!(Page::factory().published() { slug: "about" }).await?;
    let queries = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&queries);
    db::listen(move |query| {
        if query.sql.contains("pages") {
            seen.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(query.sql.clone());
        }
    });
    let looked_up = || queries.lock().unwrap_or_else(PoisonError::into_inner).len();

    for path in ["/a/b", "/about/team", "/about.txt", "/About", "/about//", "//about"] {
        app.get(path).await.assert_not_found();
        assert_eq!(looked_up(), 0, "{path}");
    }

    app.get("/about").await.assert_ok();
    // The page itself, then the header's links.
    assert_eq!(looked_up(), 2);
    Ok(())
}

#[laravel::test]
async fn routes_and_public_files_win_over_pages(app: Application) -> laravel::Result<()> {
    // The admin rejects these slugs, so only a factory can put such a page in the way...
    for slug in ["articles", "login", "up"] {
        create!(Page::factory().published() { slug }).await?;
    }

    app.get("/articles").await.assert_inertia().component("Articles/Index");
    app.get("/login").await.assert_inertia().component("Auth/Login");
    app.get("/up").await.assert_ok().assert_dont_see("Pages/Show");
    app.get("/favicon.ico").await.assert_ok();
    Ok(())
}

#[laravel::test]
async fn the_page_admin_links_to_the_public_page(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let page = create!(Page::factory().published() { slug: "about" }).await?;

    app.get(format!("/admin/pages/{}/edit", page.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("entry.publicUrl", "/about");
    app.get("/admin/pages")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("entries.0.publicUrl", "/about");
    Ok(())
}

#[laravel::test]
async fn page_options_offer_pages_by_title_with_their_address_and_status(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let about = create!(Page::factory().published() { title: "About the garden", slug: "about" }).await?;
    let plans = create!(Page::factory() { title: "Garden plans", slug: "plans" }).await?;
    create!(Page::factory() { title: "Contact", slug: "contact" }).await?;

    app.get("/admin/pages/options?q=garden")
        .header("Accept", "application/json")
        .acting_as(&user)
        .await
        .assert_exact_json(json!([
            { "id": about.id, "title": "About the garden", "kind": "Page", "status": "published", "url": "/about" },
            { "id": plans.id, "title": "Garden plans", "kind": "Page", "status": "draft", "url": "/plans" },
        ]));

    app.get("/admin/pages/options?q=").await.assert_redirect_to("/login");
    app.get("/admin/pages/options?q=")
        .header("Accept", "application/json")
        .await
        .assert_unauthorized();
    Ok(())
}

#[laravel::test]
async fn each_type_gives_its_own_slug_example(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    for (url, example) in [("/admin/pages", "about-us"), ("/admin/articles", "my-first-article")] {
        let message = format!("Use lowercase letters, numbers and single hyphens, like {example}.");

        app.post(url)
            .acting_as(&user)
            .json(json!({ "title": "Title", "slug": "not a slug", "body": paragraph("Body") }))
            .await
            .assert_invalid_messages(&[("slug", &message)]);
    }
    Ok(())
}
