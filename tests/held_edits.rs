//! Issue #109: the server holds edits to a live entry until they are published or discarded, and
//! visitors see nothing of them before that.
//! Issue #126: a save on a live entry is held, and the edit form opens on what is held.

use app::content::{Fields, version};
use app::models::{Article, HeldEdit, Media, Page, Status, Tag, User};
use app::support::RichText;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::Value;

const STALE: (&str, &str) = ("updated_at", "Someone saved this entry after you opened it.");

fn paragraph(text: &str) -> Value {
    json!({ "type": "paragraph", "content": [{ "type": "text", "text": text }] })
}

fn document(blocks: &[Value]) -> Value {
    json!({ "type": "doc", "content": blocks })
}

/// The edit the tests hold: a new title, body, tag list and rows.
fn revised(media: &Media, stored: &Tag) -> Value {
    json!({
        "title": "Winter list",
        "slug": "reading-list",
        "body": document(&[paragraph("Quinces.")]),
        "tags": [{ "id": stored.id, "name": stored.name }, "quince"],
        "image_texts": [{ "image_id": media.id, "text": "Pears on a sill" }],
    })
}

async fn live_article() -> laravel::Result<Article> {
    create!(Article::factory().published() {
        title: "Autumn list",
        slug: "reading-list",
        body: RichText::paragraph("Apples."),
    })
    .await
}

fn held_path(article: &Article) -> String {
    format!("/admin/articles/{}/held-edit", article.id)
}

/// `form` as a window opened on the article now would send it.
async fn opened(article: &Article, mut form: Value) -> laravel::Result<Value> {
    let article = Article::find_or_fail(article.id).await?;
    form["updated_at"] = serde_json::to_value(version(&article).await?)?;
    Ok(form)
}

async fn held_copy(article: &Article) -> laravel::Result<Option<HeldEdit>> {
    HeldEdit::of::<Article>(article.id).first().await
}

async fn public_pages(app: &Application) -> Vec<String> {
    let mut pages = Vec::new();
    for path in ["/articles/reading-list", "/articles", "/feed.xml", "/sitemap.xml"] {
        pages.push(app.get(path).await.assert_ok().text());
    }
    pages
}

async fn tag_names() -> laravel::Result<Vec<String>> {
    let tags = Tag::query().order_by(Tag::id.asc()).get().await?;
    Ok(tags.into_iter().map(|tag| tag.name).collect())
}

#[laravel::test]
async fn keeping_an_edit_leaves_what_visitors_see_alone(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;
    let media = Media::factory().create().await?;
    let tag = create!(Tag::factory() { name: "orchard" }).await?;
    let article = live_article().await?;
    let before = public_pages(&app).await;

    app.put(held_path(&article))
        .acting_as(&user)
        .json(opened(&article, revised(&media, &tag)).await?)
        .await
        .assert_redirect();

    assert_eq!(public_pages(&app).await, before);
    assert_eq!(Article::find_or_fail(article.id).await?.updated_at, article.updated_at);
    assert_eq!(tag_names().await?, ["orchard"]);
    app.assert_database_count("article_tag", 0).await;
    app.assert_database_count("article_image_texts", 0).await;
    let held = held_copy(&article)
        .await?
        .ok_or_else(|| laravel::Error::msg("nothing held"))?;
    assert_eq!(held.user_id, Some(user.id));
    assert_eq!(held.values["title"], "Winter list");
    assert_eq!(held.values["tags"][1], "quince");
    assert_eq!(held.values["image_texts"][0]["text"], "Pears on a sill");

    let mut again = revised(&media, &tag);
    again["title"] = json!("Spring list");
    app.put(held_path(&article))
        .acting_as(&user)
        .json(opened(&article, again).await?)
        .await
        .assert_redirect();
    app.assert_database_count("held_edits", 1).await;
    let held = held_copy(&article)
        .await?
        .ok_or_else(|| laravel::Error::msg("nothing held"))?;
    assert_eq!(held.values["title"], "Spring list");
    Ok(())
}

#[laravel::test]
async fn publishing_shows_everything_sent_and_drops_the_copy(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;
    let media = Media::factory().create().await?;
    let tag = create!(Tag::factory() { name: "orchard", status: Status::Published }).await?;
    let article = live_article().await?;
    app.put(held_path(&article))
        .acting_as(&user)
        .json(opened(&article, revised(&media, &tag)).await?)
        .await
        .assert_redirect();

    app.post(held_path(&article))
        .acting_as(&user)
        .json(opened(&article, revised(&media, &tag)).await?)
        .await
        .assert_redirect_to(format!("/admin/articles/{}/edit", article.id))
        .assert_session_has("status", "Changes published.");

    app.get("/articles/reading-list")
        .await
        .assert_inertia()
        .equals("article.title", "Winter list")
        .equals("bodyHtml", "<p>Quinces.</p>");
    let feed = app.get("/feed.xml").await.text();
    assert!(feed.contains("Winter list") && feed.contains("Quinces."), "{feed}");
    assert!(app.get("/articles").await.text().contains("Winter list"));
    assert_eq!(tag_names().await?, ["orchard", "quince"]);
    app.assert_database_count("article_tag", 2).await;
    app.assert_database_has("article_image_texts", json!({ "text": "Pears on a sill" }))
        .await;
    assert!(Article::find_or_fail(article.id).await?.updated_at > article.updated_at);
    assert!(held_copy(&article).await?.is_none());
    Ok(())
}

#[laravel::test]
async fn a_failing_field_is_named_and_nothing_changes(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let article = live_article().await?;
    let kept = json!({ "title": "Winter list", "slug": "reading-list", "body": document(&[paragraph("Quinces.")]) });
    app.put(held_path(&article))
        .acting_as(&user)
        .json(opened(&article, kept.clone()).await?)
        .await
        .assert_redirect();
    let copy = held_copy(&article).await?.map(|held| held.values);
    let before = public_pages(&app).await;

    let mut blank = kept;
    blank["title"] = json!("");
    for request in [app.post(held_path(&article)), app.put(held_path(&article))] {
        request
            .acting_as(&user)
            .json(opened(&article, blank.clone()).await?)
            .await
            .assert_invalid(&["title"]);
    }

    assert_eq!(public_pages(&app).await, before);
    assert_eq!(Article::find_or_fail(article.id).await?.title, "Autumn list");
    assert_eq!(held_copy(&article).await?.map(|held| held.values), copy);
    Ok(())
}

#[laravel::test]
async fn discarding_removes_only_the_copy(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let article = live_article().await?;
    let form = json!({ "title": "Winter list", "slug": "reading-list", "body": document(&[paragraph("Quinces.")]) });
    app.put(held_path(&article))
        .acting_as(&user)
        .json(opened(&article, form).await?)
        .await
        .assert_redirect();

    app.delete(held_path(&article))
        .acting_as(&user)
        .json(opened(&article, json!({})).await?)
        .await
        .assert_redirect();

    assert!(held_copy(&article).await?.is_none());
    let stored = Article::find_or_fail(article.id).await?;
    assert_eq!(
        (stored.title.as_str(), stored.status),
        ("Autumn list", Status::Published)
    );
    assert_eq!(stored.updated_at, article.updated_at);
    Ok(())
}

#[laravel::test]
async fn an_older_window_is_refused_after_a_newer_one_keeps_or_publishes(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let form =
        |title: &str| json!({ "title": title, "slug": "reading-list", "body": document(&[paragraph("Quinces.")]) });

    let article = live_article().await?;
    let path = held_path(&article);
    let entry = format!("/admin/articles/{}", article.id);
    for newer in ["keep", "publish"] {
        let older = opened(&article, form("Older")).await?;
        let request = if newer == "keep" {
            app.put(&path)
        } else {
            app.post(&path)
        };
        request
            .acting_as(&user)
            .json(opened(&article, form(newer)).await?)
            .await
            .assert_redirect();
        let copy = held_copy(&article).await?.map(|held| held.values);
        let title = Article::find_or_fail(article.id).await?.title;

        // The last is the edit form's own save, which would overwrite the newer window too.
        for request in [app.put(&path), app.post(&path), app.delete(&path), app.put(&entry)] {
            request
                .acting_as(&user)
                .json(older.clone())
                .await
                .assert_invalid_messages(&[STALE]);
        }

        assert_eq!(held_copy(&article).await?.map(|held| held.values), copy);
        assert_eq!(Article::find_or_fail(article.id).await?.title, title);
    }
    Ok(())
}

#[laravel::test]
async fn unpublishing_puts_held_edits_into_the_draft(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;
    let media = Media::factory().create().await?;
    let tag = create!(Tag::factory() { name: "orchard" }).await?;
    let article = live_article().await?;
    let mut form = revised(&media, &tag);
    form["image_id"] = json!(media.id);
    form["body"] = document(&[
        paragraph("Quinces."),
        json!({ "type": "blockquote", "content": [{ "type": "image", "attrs": { "mediaId": media.id } }] }),
    ]);
    app.put(held_path(&article))
        .acting_as(&user)
        .json(opened(&article, form).await?)
        .await
        .assert_redirect();
    app.delete(format!("/admin/media/{}", media.id))
        .acting_as(&user)
        .await
        .assert_redirect();

    app.delete(format!("/admin/articles/{}/publication", article.id))
        .acting_as(&user)
        .await
        .assert_redirect()
        .assert_session_has(
            "status",
            "Article unpublished. Its address stays reserved. \
             Left out, as it was deleted: image in body, image, image in row 1.",
        );

    let draft = Article::find_or_fail(article.id).await?;
    assert_eq!((draft.title.as_str(), draft.status), ("Winter list", Status::Draft));
    assert_eq!(draft.image_id, None);
    // The quote held only the deleted image, so it goes too.
    assert_eq!(draft.body, RichText::paragraph("Quinces."));
    assert_eq!(tag_names().await?, ["orchard", "quince"]);
    app.assert_database_count("article_tag", 2).await;
    app.assert_database_has(
        "article_image_texts",
        json!({ "text": "Pears on a sill", "image_id": null }),
    )
    .await;
    assert!(held_copy(&article).await?.is_none());
    Ok(())
}

#[laravel::test]
async fn the_overlaid_form_names_what_has_gone_since(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let tag = create!(Tag::factory() { name: "orchard" }).await?;
    let related = Article::factory().create().await?;
    let article = live_article().await?;
    app.put(held_path(&article))
        .acting_as(&user)
        .json(
            opened(
                &article,
                json!({
                    "title": "Winter list",
                    "slug": "reading-list",
                    "body": document(&[paragraph("Quinces.")]),
                    "related_article_id": related.id,
                    "tags": [{ "id": tag.id, "name": "orchard" }, "quince"],
                }),
            )
            .await?,
        )
        .await
        .assert_redirect();
    // Nothing in the admin deletes a tag or an article, so the rows are deleted directly.
    tag.delete().await?;
    related.delete().await?;

    let overlay = Fields::<Article>::with_held(&Article::find_or_fail(article.id).await?).await?;

    assert_eq!(overlay.gone, ["related article", "tag “orchard”"]);
    assert_eq!(overlay.values["title"], "Winter list");
    assert_eq!(overlay.values["related_article_id"], Value::Null);
    assert_eq!(overlay.values["tags"], json!(["quince"]));
    app.get(format!("/admin/articles/{}/edit", article.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("leftOut", json!(["related article", "tag “orchard”"]))
        .equals("entry.values.tags", json!(["quince"]));
    Ok(())
}

#[laravel::test]
async fn pages_and_tags_hold_edits_through_the_same_steps(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let page = create!(Page::factory().published() { title: "About", slug: "about" }).await?;
    let tag = create!(Tag::factory() { name: "orchard", status: Status::Published }).await?;
    let page_form = json!({ "title": "About us", "slug": "about", "body": document(&[paragraph("Hello.")]) });

    for (path, mut form, seen) in [
        (
            format!("/admin/pages/{}/held-edit", page.id),
            page_form,
            page.updated_at,
        ),
        (
            format!("/admin/tags/{}/held-edit", tag.id),
            json!({ "name": "orchards" }),
            tag.updated_at,
        ),
    ] {
        form["updated_at"] = serde_json::to_value(seen)?;
        app.put(&path)
            .acting_as(&user)
            .json(form.clone())
            .await
            .assert_redirect();

        // Holding moved neither entry's own version.
        let held = HeldEdit::query().first_or_fail().await?;
        match held.entry_type.as_str() {
            "pages" => assert_eq!(Page::find_or_fail(page.id).await?.updated_at, seen),
            _ => assert_eq!(Tag::find_or_fail(tag.id).await?.updated_at, seen),
        }
        form["updated_at"] = serde_json::to_value(held.updated_at)?;
        app.post(&path).acting_as(&user).json(form).await.assert_redirect();
        app.assert_database_count("held_edits", 0).await;
    }

    assert_eq!(Page::find_or_fail(page.id).await?.title, "About us");
    assert_eq!(Tag::find_or_fail(tag.id).await?.name, "orchards");
    Ok(())
}

#[laravel::test]
async fn only_live_entries_hold_edits_and_only_for_editors(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let draft = Article::factory().create().await?;
    let scheduled = create!(Article::factory().published() {
        published_at: Some("2999-01-01T00:00:00Z".parse::<Timestamp>()?),
    })
    .await?;
    let page = Page::factory().create().await?;
    let tag = create!(Tag::factory() { status: Status::Draft }).await?;
    let live = live_article().await?;

    for path in [
        held_path(&draft),
        held_path(&scheduled),
        format!("/admin/pages/{}/held-edit", page.id),
        format!("/admin/tags/{}/held-edit", tag.id),
    ] {
        for request in [app.put(&path), app.post(&path), app.delete(&path)] {
            request
                .acting_as(&user)
                .json(json!({}))
                .await
                .assert_invalid(&["publication"]);
        }
    }
    let path = held_path(&live);
    for request in [app.put(&path), app.post(&path), app.delete(&path)] {
        request.json(json!({})).await.assert_unauthorized();
    }

    app.assert_database_count("held_edits", 0).await;
    Ok(())
}

const HELD: &str = "Changes saved. Visitors see them once you press Publish changes.";

fn winter() -> Value {
    json!({ "title": "Winter list", "slug": "reading-list", "body": document(&[paragraph("Quinces.")]) })
}

#[laravel::test]
async fn saving_a_live_article_holds_it_and_the_form_reopens_with_it(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let article = live_article().await?;
    let path = format!("/admin/articles/{}", article.id);
    let before = public_pages(&app).await;

    app.put(&path)
        .acting_as(&user)
        .json(opened(&article, winter()).await?)
        .await
        .assert_redirect_to(format!("{path}/edit"))
        .assert_session_has("status", HELD);

    let after = public_pages(&app).await;
    assert_eq!(after, before);
    assert!(after.iter().all(|page| !page.contains("Winter list")));
    let stored = Article::find_or_fail(article.id).await?;
    assert_eq!(
        (stored.title.as_str(), stored.updated_at),
        ("Autumn list", article.updated_at)
    );
    app.get(format!("{path}/edit"))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("entry.values.title", "Winter list")
        .equals("held", true)
        .equals("leftOut", json!([]))
        .equals("entry.updatedAt", serde_json::to_value(version(&stored).await?)?);
    Ok(())
}

#[laravel::test]
async fn a_save_after_a_scheduled_article_went_live_is_held(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let article = create!(Article::factory() { title: "Autumn list", slug: "reading-list" }).await?;
    let path = format!("/admin/articles/{}", article.id);
    app.post(format!("{path}/publication"))
        .acting_as(&user)
        .json(json!({ "publish_at": laravel::now().timestamp() + 24.hours() }))
        .await
        .assert_redirect();
    let form = opened(&article, winter()).await?;

    app.travel(25.hours());
    app.put(&path)
        .acting_as(&user)
        .json(form)
        .await
        .assert_redirect()
        .assert_session_has("status", HELD);

    assert_eq!(Article::find_or_fail(article.id).await?.title, "Autumn list");
    let held = held_copy(&article)
        .await?
        .ok_or_else(|| laravel::Error::msg("nothing held"))?;
    assert_eq!(held.values["title"], "Winter list");
    Ok(())
}

#[laravel::test]
async fn guests_never_receive_a_held_value(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let article = live_article().await?;
    app.put(held_path(&article))
        .acting_as(&user)
        .json(opened(&article, winter()).await?)
        .await
        .assert_redirect();

    app.get(format!("/admin/articles/{}/edit", article.id))
        .await
        .assert_redirect_to("/login");
    for page in public_pages(&app).await {
        assert!(!page.contains("Winter list") && !page.contains("Quinces."), "{page}");
    }
    Ok(())
}
