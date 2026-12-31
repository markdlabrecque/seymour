//! Issue #18: editors create, list, edit and update pages at `/admin/pages`.

use app::models::{Page, Status, User};
use app::support::RichText;
use app::testing::opened_now;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

fn paragraph(text: &str) -> Value {
    json!({ "type": "doc", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": text }] }] })
}

#[laravel::test]
async fn guests_cannot_reach_the_page_admin(app: Application) -> laravel::Result<()> {
    let page = create!(Page::factory() { slug: "kept" }).await?;

    app.get("/admin/pages").await.assert_redirect_to("/login");
    app.get("/admin/pages/create").await.assert_redirect_to("/login");
    app.get(format!("/admin/pages/{}/edit", page.id))
        .await
        .assert_redirect_to("/login");
    app.post("/admin/pages")
        .json(json!({ "title": "x", "slug": "x", "body": paragraph("x") }))
        .await
        .assert_unauthorized();
    app.put(format!("/admin/pages/{}", page.id))
        .json(json!({ "title": "x", "slug": "x", "body": paragraph("x") }))
        .await
        .assert_unauthorized();

    app.assert_database_missing("pages", json!({ "slug": "x" })).await;
    Ok(())
}

#[laravel::test]
async fn the_index_lists_drafts_and_published_pages(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    Page::factory().create().await?;
    Page::factory().published().create().await?;

    app.get("/admin/pages")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("Admin/Entries/Index")
        .equals("contentType.adminPath", "/admin/pages")
        .has_count("entries", 2);
    Ok(())
}

#[laravel::test]
async fn editors_can_save_a_draft_page_and_update_it(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/admin/pages/create")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("Admin/Entries/Create")
        .has_count("fields", 6)
        .equals("fields.1.config.prefix", "/")
        .equals("fields.3.name", "show_in_nav")
        .equals("fields.3.kind", "boolean")
        .equals("fields.3.initial", false);

    let response = app
        .post("/admin/pages")
        .acting_as(&user)
        .json(json!({ "title": "About us", "slug": "About", "body": paragraph("Who we are."), "show_in_nav": true }))
        .await;

    let page = Page::query().filter(Page::slug.eq("about")).first_or_fail().await?;
    let edit = format!("/admin/pages/{}/edit", page.id);
    response.assert_redirect_to(&edit);
    assert_eq!(page.status, Status::Draft);
    assert_eq!(page.body, RichText::paragraph("Who we are."));
    assert!(page.show_in_nav);

    app.get(&edit)
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("Admin/Entries/Edit")
        .equals("entry.values.show_in_nav", true)
        .equals("entry.publication.status", "draft");

    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&user)
        .json(
            opened_now::<Page>(
                page.id,
                json!({ "title": "About", "slug": "about", "body": paragraph("New words."), "show_in_nav": false }),
            )
            .await?,
        )
        .await
        .assert_redirect_to(&edit);

    let page = Page::find_or_fail(page.id).await?;
    assert_eq!(page.title, "About");
    assert_eq!(page.body, RichText::paragraph("New words."));
    assert!(!page.show_in_nav);
    Ok(())
}

#[laravel::test]
async fn a_page_saved_without_show_in_nav_is_left_out_of_the_navigation(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/admin/pages")
        .acting_as(&user)
        .json(json!({ "title": "Contact", "slug": "contact", "body": paragraph("Write to us.") }))
        .await
        .assert_redirect();

    let page = Page::query().filter(Page::slug.eq("contact")).first_or_fail().await?;
    assert!(!page.show_in_nav);
    Ok(())
}

#[laravel::test]
async fn a_page_cannot_take_an_address_the_site_uses(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    for slug in ["admin", "Login"] {
        app.post("/admin/pages")
            .acting_as(&user)
            .json(json!({ "title": "Title", "slug": slug, "body": paragraph("Body") }))
            .await
            .assert_invalid_messages(&[("slug", "This address is used by the site. Choose another.")]);
    }

    app.assert_database_count("pages", 0).await;
    Ok(())
}

#[laravel::test]
async fn a_page_cannot_take_another_pages_slug(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(Page::factory() { slug: "theirs" }).await?;
    let page = create!(Page::factory() { slug: "mine" }).await?;

    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&user)
        .json(
            opened_now::<Page>(
                page.id,
                json!({ "title": "Title", "slug": "theirs", "body": paragraph("Body") }),
            )
            .await?,
        )
        .await
        .assert_invalid(&["slug"]);

    assert_eq!(Page::find_or_fail(page.id).await?.slug, "mine");
    Ok(())
}

#[laravel::test]
async fn only_the_page_index_links_to_the_menu_order(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/admin/pages")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("menuPath", "/admin/pages/menu");
    app.get("/admin/articles")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("menuPath", Value::Null);
    Ok(())
}
