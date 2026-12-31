//! SYM-140: an editor compares a live entry with its held edits and sees only what publishing
//! would change, without anything being stored.

use app::models::{Article, HeldEdit, Media, Page, Status, Tag, User};
use app::support::RichText;
use laravel::db;
use laravel::model::{Model, create};
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::Value;

fn paragraph(text: &str) -> Value {
    json!({ "type": "doc", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": text }] }] })
}

async fn live_article() -> laravel::Result<Article> {
    create!(Article::factory().published() {
        title: "Autumn list",
        slug: "reading-list",
        body: RichText::paragraph("Apples."),
    })
    .await
}

async fn hold<M: Model<Key = u64>>(id: u64, values: Value) -> laravel::Result<HeldEdit> {
    let now: laravel::time::Timestamp = laravel::now().into();
    create!(HeldEdit {
        entry_type: M::META.table.to_owned(),
        entry_id: id,
        user_id: None::<u64>,
        values: values,
        created_at: now,
        updated_at: now,
    })
    .await
}

async fn link_tags(article: &Article, tags: &[&Tag]) -> laravel::Result<()> {
    for (position, tag) in (0_u64..).zip(tags) {
        let (article_id, tag_id) = (article.id, tag.id);
        db::query!(
            "INSERT INTO article_tag (article_id, tag_id, position) VALUES ({article_id}, {tag_id}, {position})"
        )
        .insert()
        .await?;
    }
    Ok(())
}

fn changes_path(path: &str, id: u64) -> String {
    format!("/admin/{path}/{id}/held-edit")
}

#[laravel::test]
async fn only_fields_whose_meaning_changes_are_shown(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let garden = create!(Tag::factory() { name: "Garden", status: Status::Published }).await?;
    let article = live_article().await?;
    link_tags(&article, &[&garden]).await?;
    hold::<Article>(
        article.id,
        json!({ "title": "Winter list", "slug": "reading-list", "body": paragraph("Apples."), "summary": "", "tags": ["GARDEN"] }),
    )
    .await?;

    app.get(changes_path("articles", article.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("entry.title", "Autumn list")
        .equals(
            "editUrl",
            format!("/admin/articles/{}/edit", article.id),
        )
        .equals(
            "changes",
            json!([{ "name": "title", "label": "Title", "kind": "text", "live": "Autumn list", "held": "Winter list" }]),
        )
        .equals("leftOut", json!([]));
    Ok(())
}

#[laravel::test]
async fn images_entries_tags_and_rows_show_whole_in_form_order(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;
    let media = create!(Media::factory() { alt: "Pears on a sill" }).await?;
    let garden = create!(Tag::factory() { name: "Garden", status: Status::Published }).await?;
    let hidden = create!(Tag::factory() { name: "Hidden", status: Status::Draft }).await?;
    let related = create!(Article::factory() { title: "Quince jam" }).await?;
    let article = live_article().await?;
    link_tags(&article, &[&garden]).await?;
    hold::<Article>(
        article.id,
        json!({
            "body": paragraph("Quinces."),
            "related_article_id": related.id,
            "image_id": media.id,
            "tags": [{ "id": hidden.id, "name": "Hidden" }, { "id": garden.id, "name": "Garden" }, "Orchard"],
            "image_texts": [{ "image_id": media.id, "text": "Pears" }, { "image_id": null, "text": null }],
        }),
    )
    .await?;

    let response = app.get(changes_path("articles", article.id)).acting_as(&user).await;
    let page = response.assert_inertia();
    page.has_count("changes", 5)
        .equals("changes.0.name", "body")
        .equals("changes.0.live", "<p>Apples.</p>")
        .equals("changes.0.held", "<p>Quinces.</p>")
        .equals("changes.1.name", "related_article_id")
        .equals("changes.1.live", Value::Null)
        .equals("changes.1.held", json!({ "title": "Quince jam", "published": false }))
        .equals("changes.2.name", "image_id")
        .equals("changes.2.live", Value::Null)
        .equals("changes.2.held.alt", "Pears on a sill")
        .satisfies("changes.2.held.url", |url: String| url.ends_with(&media.path))
        .equals("changes.3.name", "tags")
        .equals("changes.3.live", json!([{ "name": "Garden", "published": true }]))
        .equals(
            "changes.3.held",
            json!([
                { "name": "Hidden", "published": false },
                { "name": "Garden", "published": true },
                { "name": "Orchard", "published": true },
            ]),
        )
        .equals("changes.4.name", "image_texts")
        .equals("changes.4.live", Value::Null)
        .has_count("changes.4.held", 1)
        .equals("changes.4.held.0.text", "Pears")
        .equals("changes.4.held.0.image.alt", "Pears on a sill");
    Ok(())
}

#[laravel::test]
async fn pages_and_tags_show_their_changes(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let page =
        create!(Page::factory().published() { title: "About", slug: "about", body: RichText::paragraph("Hello.") })
            .await?;
    hold::<Page>(
        page.id,
        json!({ "title": "About", "slug": "about", "body": paragraph("Hello."), "show_in_nav": true }),
    )
    .await?;
    app.get(changes_path("pages", page.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals(
            "changes",
            json!([{ "name": "show_in_nav", "label": "Show in navigation", "kind": "boolean", "live": false, "held": true }]),
        );

    let tag = create!(Tag::factory() { name: "orchard", status: Status::Published }).await?;
    hold::<Tag>(tag.id, json!({ "name": "orchards" })).await?;
    app.get(changes_path("tags", tag.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("changes.0.live", "orchard")
        .equals("changes.0.held", "orchards")
        .has_count("changes", 1);
    Ok(())
}

#[laravel::test]
async fn held_edits_equal_to_live_change_nothing(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let article = live_article().await?;
    hold::<Article>(
        article.id,
        json!({ "title": " Autumn list ", "slug": "Reading-List", "body": paragraph("Apples."), "tags": [], "image_texts": [] }),
    )
    .await?;

    app.get(changes_path("articles", article.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("changes", json!([]));
    Ok(())
}

#[laravel::test]
async fn held_edits_that_no_longer_pass_still_show(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let article = live_article().await?;
    hold::<Article>(article.id, json!({ "title": "" })).await?;

    app.get(changes_path("articles", article.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals(
            "changes",
            json!([{ "name": "title", "label": "Title", "kind": "text", "live": "Autumn list", "held": null }]),
        );
    Ok(())
}

#[laravel::test]
async fn media_deleted_since_is_left_out(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;
    let media = Media::factory().create().await?;
    let article = live_article().await?;
    hold::<Article>(article.id, json!({ "image_id": media.id })).await?;
    media.delete().await?;

    app.get(changes_path("articles", article.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("changes", json!([]))
        .equals("leftOut", json!(["image"]));
    Ok(())
}

#[laravel::test]
async fn viewing_stores_nothing(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let garden = create!(Tag::factory() { name: "Garden", status: Status::Published }).await?;
    let article = live_article().await?;
    link_tags(&article, &[&garden]).await?;
    let held = hold::<Article>(article.id, json!({ "tags": ["Brand new", "garden"] })).await?;

    app.get(changes_path("articles", article.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals(
            "changes.0.held",
            json!([{ "name": "Brand new", "published": true }, { "name": "Garden", "published": true }]),
        );

    app.assert_database_count("tags", 1).await;
    app.assert_database_count("article_tag", 1).await;
    app.assert_database_count("held_edits", 1).await;
    let after = HeldEdit::of::<Article>(article.id)
        .first()
        .await?
        .ok_or_else(|| laravel::Error::msg("the held copy went"))?;
    assert_eq!((after.updated_at, after.values), (held.updated_at, held.values));
    assert_eq!(Article::find_or_fail(article.id).await?.updated_at, article.updated_at);
    Ok(())
}

#[laravel::test]
async fn entries_without_held_edits_go_to_the_edit_page(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let live = live_article().await?;
    let draft = Article::factory().create().await?;
    hold::<Article>(draft.id, json!({ "title": "Stray" })).await?;

    for article in [&live, &draft] {
        app.get(changes_path("articles", article.id))
            .acting_as(&user)
            .await
            .assert_redirect_to(format!("/admin/articles/{}/edit", article.id));
    }
    Ok(())
}

#[laravel::test]
async fn guests_cannot_compare(app: Application) -> laravel::Result<()> {
    let article = live_article().await?;
    hold::<Article>(article.id, json!({ "title": "Winter list" })).await?;

    app.get(changes_path("articles", article.id))
        .await
        .assert_redirect_to("/login");
    Ok(())
}
