//! Issue #131: editors preview a live entry's held edits before they go live, and the admin lists
//! mark the entries that have them.

use app::content::version;
use app::models::{Article, HeldEdit, Media, Page, Status, Tag, User};
use app::support::RichText;
use laravel::db;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::Value;

fn document(blocks: &[Value]) -> Value {
    json!({ "type": "doc", "content": blocks })
}

fn paragraph(text: &str) -> Value {
    json!({ "type": "paragraph", "content": [{ "type": "text", "text": text }] })
}

fn image(media: &Media) -> Value {
    json!({ "type": "image", "attrs": { "mediaId": media.id } })
}

async fn live_article(title: &str, slug: &str) -> laravel::Result<Article> {
    create!(Article::factory().published() {
        title: title,
        slug: slug,
        body: RichText::paragraph("Apples."),
    })
    .await
}

/// Holds `form` for the entry at `path`, as a form opened on it now would send it.
async fn hold<M: app::content::ContentType>(
    app: &Application,
    user: &User,
    path: String,
    entry: &M,
    mut form: Value,
) -> laravel::Result<()> {
    form["updated_at"] = serde_json::to_value(version(entry).await?)?;
    app.put(path).acting_as(user).json(form).await.assert_redirect();
    Ok(())
}

/// A held copy written straight to the table, for the media list.
async fn held_copy<M: laravel::model::Model>(entry_id: u64, values: Value) -> laravel::Result<HeldEdit> {
    let now: laravel::time::Timestamp = laravel::now().into();
    create!(HeldEdit {
        entry_type: M::META.table.to_owned(),
        entry_id: entry_id,
        user_id: None,
        values: values,
        created_at: now,
        updated_at: now,
    })
    .await
}

async fn tag_names() -> laravel::Result<Vec<String>> {
    let tags = Tag::query().order_by(Tag::id.asc()).get().await?;
    Ok(tags.into_iter().map(|tag| tag.name).collect())
}

#[laravel::test]
async fn an_article_preview_draws_the_held_edits_and_keeps_none_of_them(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;
    let media = Media::factory().create().await?;
    let url = storage::disk("public")?.url(&media.path).await?;
    let tag = create!(Tag::factory() { name: "orchard", status: Status::Published }).await?;
    let article = live_article("Autumn list", "reading-list").await?;
    let (article_id, tag_id) = (article.id, tag.id);
    db::query!("INSERT INTO article_tag (article_id, tag_id, position) VALUES ({article_id}, {tag_id}, 0)")
        .statement()
        .await?;
    let article = Article::find_or_fail(article.id).await?;
    hold(
        &app,
        &user,
        format!("/admin/articles/{}/held-edit", article.id),
        &article,
        json!({
            "title": "Winter list",
            "slug": "reading-list",
            "body": document(&[paragraph("Quinces."), image(&media)]),
            "tags": [{ "id": tag.id, "name": tag.name }, "quince"],
            "image_texts": [{ "image_id": media.id, "text": "Pears on a sill" }],
        }),
    )
    .await?;

    let public = app.get("/articles/reading-list").await.assert_ok().text();
    let tags = tag_names().await?;
    let held = HeldEdit::of::<Article>(article.id).first_or_fail().await?;

    app.get(format!("/admin/articles/{}/preview", article.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Articles/Show")
        .equals("article.title", "Winter list")
        .equals("tags", json!(["orchard", "quince"]))
        .satisfies::<String>("bodyHtml", |html| html.contains("Quinces.") && html.contains(&url))
        .equals("image_texts.0.text", "Pears on a sill")
        .equals("preview.held", true);

    assert_eq!(app.get("/articles/reading-list").await.assert_ok().text(), public);
    assert_eq!(tag_names().await?, tags);
    app.assert_database_count("article_tag", 1).await;
    app.assert_database_count("article_image_texts", 0).await;
    let after = Article::find_or_fail(article.id).await?;
    assert_eq!((after.title, after.updated_at), (article.title, article.updated_at));
    let kept = HeldEdit::of::<Article>(article.id).first_or_fail().await?;
    assert_eq!(
        (kept.id, kept.values, kept.updated_at),
        (held.id, held.values, held.updated_at)
    );
    Ok(())
}

#[laravel::test]
async fn a_page_preview_draws_the_held_edits_and_keeps_none_of_them(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;
    let media = Media::factory().create().await?;
    let page = create!(Page::factory().published() { title: "About", slug: "about", show_in_nav: true }).await?;
    hold(
        &app,
        &user,
        format!("/admin/pages/{}/held-edit", page.id),
        &page,
        json!({
            "title": "About us",
            "slug": "about",
            "show_in_nav": true,
            "body": document(&[paragraph("Hello.")]),
            "image_texts": [{ "image_id": media.id, "text": "The shop" }],
        }),
    )
    .await?;
    let public = app.get("/about").await.assert_ok().text();

    app.get(format!("/admin/pages/{}/preview", page.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Pages/Show")
        .equals("title", "About us")
        .equals("siteNav.0.label", "About us")
        .equals("image_texts.0.text", "The shop")
        .equals("preview.held", true);

    assert_eq!(app.get("/about").await.assert_ok().text(), public);
    let after = Page::find_or_fail(page.id).await?;
    assert_eq!((after.title, after.updated_at), (page.title, page.updated_at));
    app.assert_database_count("page_image_texts", 0).await;
    app.assert_database_count("held_edits", 1).await;
    Ok(())
}

#[laravel::test]
async fn an_entry_without_held_edits_is_previewed_and_listed_as_before(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let article = live_article("Autumn list", "reading-list").await?;

    app.get(format!("/admin/articles/{}/preview", article.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("article.title", "Autumn list")
        .equals(
            "preview",
            json!({ "editUrl": format!("/admin/articles/{}/edit", article.id) }),
        );
    app.get("/admin/articles")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("entries.0.held", false);
    Ok(())
}

#[laravel::test]
async fn the_list_marks_the_entries_with_held_edits(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let plain = live_article("Plain", "plain").await?;
    let edited = live_article("Edited", "edited").await?;
    // The index lists the entry edited last first.
    let id = plain.id;
    db::query!("UPDATE articles SET updated_at = now() - interval '1 day' WHERE id = {id}")
        .statement()
        .await?;
    held_copy::<Article>(edited.id, json!({ "title": "Edited again" })).await?;
    held_copy::<Page>(plain.id, json!({ "title": "Not an article" })).await?;

    app.get("/admin/articles")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("entries.0.id", edited.id)
        .equals("entries.0.held", true)
        .equals("entries.1.id", plain.id)
        .equals("entries.1.held", false);
    Ok(())
}

#[laravel::test]
async fn the_media_list_names_entries_that_use_an_image_only_in_held_edits(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let in_rows = Media::factory().create().await?;
    let in_body = Media::factory().create().await?;
    let live_use = Media::factory().create().await?;
    let article = live_article("Harbour walk", "harbour-walk").await?;
    let page = create!(Page::factory().published() { title: "About", slug: "about" }).await?;
    let both = create!(Article::factory().published() { title: "Lighthouse", image_id: Some(live_use.id) }).await?;
    held_copy::<Article>(
        article.id,
        json!({ "image_texts": [{ "image_id": in_rows.id, "text": "Boats" }] }),
    )
    .await?;
    held_copy::<Page>(page.id, json!({ "body": document(&[image(&in_body)]) })).await?;
    held_copy::<Article>(both.id, json!({ "image_id": live_use.id })).await?;

    for (media, expected) in [
        (
            &in_rows,
            json!([{ "label": "Article", "title": "Harbour walk", "editUrl": format!("/admin/articles/{}/edit", article.id), "held": true }]),
        ),
        (
            &in_body,
            json!([{ "label": "Page", "title": "About", "editUrl": format!("/admin/pages/{}/edit", page.id), "held": true }]),
        ),
        (
            &live_use,
            json!([{ "label": "Article", "title": "Lighthouse", "editUrl": format!("/admin/articles/{}/edit", both.id), "held": false }]),
        ),
    ] {
        app.get(format!("/admin/media/{}/entries", media.id))
            .acting_as(&user)
            .header("Accept", "application/json")
            .await
            .assert_ok()
            .assert_exact_json(expected);
    }
    Ok(())
}

#[laravel::test]
async fn guests_get_sign_in_not_a_preview(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let article = live_article("Autumn list", "reading-list").await?;
    hold(
        &app,
        &user,
        format!("/admin/articles/{}/held-edit", article.id),
        &article,
        json!({ "title": "Winter list", "slug": "reading-list", "body": document(&[paragraph("Quinces.")]) }),
    )
    .await?;

    let response = app.get(format!("/admin/articles/{}/preview", article.id)).await;
    response.assert_redirect_to("/login");
    assert!(!response.text().contains("Winter list"));
    Ok(())
}
