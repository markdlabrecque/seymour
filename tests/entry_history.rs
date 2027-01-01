//! Issue #149: editors list an article's or page's versions and see each one drawn like the public
//! page, without anything being stored.

use app::content::ContentType;
use app::models::{Article, EntryVersion, HeldEdit, Media, Page, Status, Tag, User, VersionKind};
use app::support::RichText;
use app::testing::opened_now;
use laravel::db;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::Value;

fn paragraph(text: &str) -> Value {
    json!({ "type": "paragraph", "content": [{ "type": "text", "text": text }] })
}

fn document(blocks: &[Value]) -> Value {
    json!({ "type": "doc", "content": blocks })
}

fn image(media_id: u64) -> Value {
    json!({ "type": "image", "attrs": { "mediaId": media_id } })
}

async fn version<M: ContentType>(
    entry: &M,
    user: Option<&User>,
    kind: VersionKind,
    values: Value,
) -> laravel::Result<EntryVersion> {
    create!(EntryVersion {
        entry_type: M::META.table.to_owned(),
        entry_id: *M::META.key.get(entry),
        user_id: user.map(|user| user.id),
        kind: kind,
        values: values,
        created_at: laravel::now().timestamp(),
    })
    .await
}

async fn live_article() -> laravel::Result<Article> {
    create!(Article::factory().published() {
        title: "Autumn list",
        slug: "reading-list",
        body: RichText::paragraph("Apples."),
    })
    .await
}

/// Every row that viewing a version could have touched.
async fn stored() -> laravel::Result<String> {
    let rows = db::query!(
        "SELECT concat_ws('|', \
         (SELECT json_agg(t ORDER BY id) FROM articles t), (SELECT json_agg(t ORDER BY id) FROM pages t), \
         (SELECT json_agg(t ORDER BY id) FROM tags t), (SELECT json_agg(t) FROM article_tag t), \
         (SELECT json_agg(t ORDER BY id) FROM article_image_texts t), (SELECT json_agg(t ORDER BY id) FROM page_image_texts t), \
         (SELECT json_agg(t ORDER BY id) FROM held_edits t), (SELECT json_agg(t ORDER BY id) FROM entry_versions t)) AS stored"
    )
    .select()
    .await?;
    rows.first()
        .ok_or_else(|| laravel::Error::msg("no row"))?
        .try_get("stored")
}

#[laravel::test]
async fn the_history_lists_versions_newest_first_with_who_and_kind(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { name: "Ada" }).await?;
    let article = live_article().await?;
    let other = create!(Article::factory() { slug: "other" }).await?;
    let first = version(&article, None, VersionKind::Saved, json!({ "title": "One" })).await?;
    let second = version(&article, Some(&user), VersionKind::Published, json!({ "title": "Two" })).await?;
    let third = version(&article, Some(&user), VersionKind::Held, json!({ "title": "Three" })).await?;
    version(&other, Some(&user), VersionKind::Saved, json!({})).await?;
    let history = format!("/admin/articles/{}/versions", article.id);

    app.get(format!("/admin/articles/{}/edit", article.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("historyUrl", history.as_str());

    let response = app.get(&history).acting_as(&user).await;
    response.assert_ok().assert_head().meta("robots", "none");
    response
        .assert_inertia()
        .component("Admin/Entries/Versions")
        .equals("entry.title", "Autumn list")
        .equals(
            "versions",
            json!([
                { "id": third.id, "kind": "held", "savedBy": "Ada", "savedAt": third.created_at },
                { "id": second.id, "kind": "published", "savedBy": "Ada", "savedAt": second.created_at },
                { "id": first.id, "kind": "saved", "savedBy": null, "savedAt": first.created_at },
            ]),
        )
        .equals("links", json!([]));
    Ok(())
}

#[laravel::test]
async fn the_history_splits_into_pages_of_fifty_and_can_be_empty(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let page = create!(Page::factory() { slug: "about" }).await?;
    let history = format!("/admin/pages/{}/versions", page.id);

    app.get(&history)
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("versions", json!([]));

    let oldest = version(&page, Some(&user), VersionKind::Saved, json!({})).await?;
    for _ in 0..50 {
        version(&page, Some(&user), VersionKind::Saved, json!({})).await?;
    }
    app.get(&history)
        .acting_as(&user)
        .await
        .assert_inertia()
        .satisfies::<Vec<Value>>("versions", |versions| versions.len() == 50);
    app.get(format!("{history}?page=2"))
        .acting_as(&user)
        .await
        .assert_inertia()
        .satisfies::<Vec<Value>>("versions", |versions| versions.len() == 1)
        .equals("versions.0.id", oldest.id);
    Ok(())
}

#[laravel::test]
async fn a_saved_version_shows_what_the_article_said_then(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = create!(User::factory() { name: "Ada" }).await?;
    let media = create!(Media::factory() { alt: "Pears" }).await?;
    let url = storage::disk("public")?.url(&media.path).await?;
    let orchard = create!(Tag::factory() { name: "orchard", status: Status::Published }).await?;
    let hidden = create!(Tag::factory() { name: "hidden", status: Status::Published }).await?;
    let related = create!(Article::factory().published() { title: "Old title", slug: "related" }).await?;
    let article = live_article().await?;
    let save = |title: &str, blocks: &[Value]| {
        json!({
            "title": title,
            "slug": "reading-list",
            "summary": "What we read",
            "body": document(blocks),
            "updated_on": "2026-10-01",
            "related_article_id": related.id,
            "image_id": media.id,
            "tags": [{ "id": orchard.id, "name": "orchard" }, { "id": hidden.id, "name": "hidden" }, "quince"],
            "image_texts": [{ "image_id": media.id, "text": "On a sill" }],
        })
    };
    for form in [
        save("Winter list", &[paragraph("Quinces."), image(media.id)]),
        save("Spring list", &[paragraph("Rhubarb.")]),
    ] {
        app.put(format!("/admin/articles/{}", article.id))
            .acting_as(&user)
            .json(opened_now::<Article>(article.id, form).await?)
            .await
            .assert_redirect();
    }
    // What the page takes from elsewhere follows the site as it is now.
    let (orchard_id, hidden_id, related_id, media_id) = (orchard.id, hidden.id, related.id, media.id);
    db::query!("UPDATE tags SET name = 'orchards' WHERE id = {orchard_id}")
        .statement()
        .await?;
    db::query!("UPDATE tags SET status = 'draft' WHERE id = {hidden_id}")
        .statement()
        .await?;
    db::query!("UPDATE articles SET title = 'New title' WHERE id = {related_id}")
        .statement()
        .await?;
    db::query!("UPDATE media SET alt = 'Green pears' WHERE id = {media_id}")
        .statement()
        .await?;
    create!(Page::factory().published() { title: "About", slug: "about", show_in_nav: true }).await?;
    let first = EntryVersion::of::<Article>(article.id).first_or_fail().await?;
    let before = stored().await?;

    let response = app
        .get(format!("/admin/articles/{}/versions/{}", article.id, first.id))
        .acting_as(&user)
        .await;
    response.assert_ok().assert_head().meta("robots", "none");
    response
        .assert_inertia()
        .component("Articles/Show")
        .equals("article.title", "Winter list")
        .equals("article.publishedAt", serde_json::to_value(article.published_at)?)
        .equals("updatedOn", "2026-10-01")
        .satisfies::<String>("bodyHtml", |html| html.contains("Quinces.") && html.contains(&url))
        .equals("tags", json!(["orchards", "quince"]))
        .equals("relatedArticle.title", "New title")
        .equals("image.alt", "Green pears")
        .equals("image_texts.0.image.alt", "Green pears")
        .equals("image_texts.0.text", "On a sill")
        .equals("siteNav.0.label", "About")
        .equals(
            "preview",
            json!({ "version": {
                "kind": "held",
                "savedBy": "Ada",
                "savedAt": first.created_at,
                "historyUrl": format!("/admin/articles/{}/versions", article.id),
                "restoreUrl": format!("/admin/articles/{}/versions/{}/restore", article.id, first.id),
                "updatedAt": app::content::version(&Article::find_or_fail(article.id).await?).await?,
                "leftOut": [],
            } }),
        );

    assert_eq!(stored().await?, before);
    app.assert_database_count("held_edits", 1).await;
    assert_eq!(
        HeldEdit::of::<Article>(article.id).first_or_fail().await?.values["title"],
        "Spring list"
    );
    Ok(())
}

#[laravel::test]
async fn a_version_leaves_out_and_names_what_was_deleted(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;
    let media = Media::factory().create().await?;
    let tag = create!(Tag::factory() { name: "orchard", status: Status::Published }).await?;
    let article = live_article().await?;
    let kept = version(
        &article,
        Some(&user),
        VersionKind::Published,
        json!({
            "title": "Winter list",
            "slug": "reading-list",
            "body": document(&[paragraph("Quinces."), image(media.id)]),
            "related_article_id": 999_999,
            "image_id": media.id,
            "tags": [{ "id": tag.id, "name": "orchard" }, "quince"],
            "image_texts": [{ "image_id": media.id, "text": "On a sill" }, { "image_id": media.id, "text": null }],
        }),
    )
    .await?;
    media.delete().await?;
    tag.delete().await?;
    let before = stored().await?;

    app.get(format!("/admin/articles/{}/versions/{}", article.id, kept.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("bodyHtml", "<p>Quinces.</p>")
        .equals("image", Value::Null)
        .equals("relatedArticle", Value::Null)
        .equals("tags", json!(["quince"]))
        .equals("image_texts", json!([{ "image": null, "text": "On a sill" }]))
        .equals(
            "preview.version.leftOut",
            json!([
                "image in body",
                "related article",
                "image",
                "tag “orchard”",
                "image in row 1",
                "image in row 2"
            ]),
        );
    assert_eq!(stored().await?, before);
    Ok(())
}

#[laravel::test]
async fn a_version_shows_even_when_a_save_would_refuse_it(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(Page::factory().published() { title: "Front", slug: "old-address", is_front_page: true }).await?;
    let page = create!(Page::factory().published() { title: "About", slug: "about" }).await?;
    let refused = version(
        &page,
        Some(&user),
        VersionKind::Saved,
        json!({
            "title": "About us",
            "slug": "old-address",
            "is_front_page": true,
            "body": document(&[paragraph("Hello.")]),
            "image_texts": [{ "image_id": null, "text": "The shop" }],
            "a_removed_field": "ignored",
        }),
    )
    .await?;
    // As when fields were added or made required since, or a value no longer fits its field.
    let sparse = version(
        &page,
        Some(&user),
        VersionKind::Saved,
        json!({ "title": null, "body": { "type": "doc", "content": [{ "type": "gone" }] } }),
    )
    .await?;
    let before = stored().await?;
    let path = |version: &EntryVersion| format!("/admin/pages/{}/versions/{}", page.id, version.id);

    app.get(path(&refused))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Pages/Show")
        .equals("title", "About us")
        .equals("body", "<p>Hello.</p>")
        .equals("image_texts", json!([{ "image": null, "text": "The shop" }]))
        .equals("preview.version.leftOut", json!([]));
    app.get(path(&sparse))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("title", "")
        .equals("image_texts", json!([]))
        .equals("preview.version.leftOut", json!(["body"]));
    assert_eq!(stored().await?, before);
    Ok(())
}

#[laravel::test]
async fn a_version_is_only_found_under_its_own_entry(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let article = live_article().await?;
    let other = create!(Article::factory() { slug: "other" }).await?;
    let kept = version(&other, Some(&user), VersionKind::Saved, json!({ "title": "Other" })).await?;

    for id in [kept.id.to_string(), "latest".to_owned()] {
        app.get(format!("/admin/articles/{}/versions/{id}", article.id))
            .acting_as(&user)
            .await
            .assert_not_found();
    }
    Ok(())
}

#[laravel::test]
async fn tags_have_no_history(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let tag = Tag::factory().create().await?;

    app.get(format!("/admin/tags/{}/edit", tag.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("historyUrl", Value::Null);
    app.get(format!("/admin/tags/{}/versions", tag.id))
        .acting_as(&user)
        .await
        .assert_not_found();
    Ok(())
}

#[laravel::test]
async fn guests_get_sign_in_not_the_history(app: Application) -> laravel::Result<()> {
    let article = live_article().await?;
    let kept = version(&article, None, VersionKind::Saved, json!({ "title": "Winter list" })).await?;
    let history = format!("/admin/articles/{}/versions", article.id);

    for path in [history.clone(), format!("{history}/{}", kept.id)] {
        let response = app.get(path).await;
        response.assert_redirect_to("/login");
        assert!(!response.text().contains("Winter list"));
    }
    Ok(())
}
