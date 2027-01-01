//! Issue #139: an earlier version of an article or page can be restored, as a new version.

use app::models::{Article, EntryVersion, HeldEdit, Media, Page, Status, Tag, User, VersionKind};
use app::support::RichText;
use app::testing::opened_now;
use laravel::model::create;
use laravel::storage;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::Value;

const HELD: &str = "Version restored. Visitors see it once you press Publish changes.";

fn body(text: &str) -> Value {
    json!({ "type": "doc", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": text }] }] })
}

fn article_form(title: &str, media: &Media, tag: &Tag) -> Value {
    json!({
        "title": title,
        "slug": "reading-list",
        "summary": "Fruit to read about.",
        "body": body("Quinces."),
        "image_id": media.id,
        "tags": [{ "id": tag.id, "name": tag.name }, "quince"],
        "image_texts": [{ "image_id": media.id, "text": "Pears on a sill" }],
    })
}

fn bare_form(title: &str) -> Value {
    json!({ "title": title, "slug": "reading-list", "body": body("Apples.") })
}

fn page_form(title: &str, slug: &str) -> Value {
    json!({ "title": title, "slug": slug, "body": body("Hello.") })
}

async fn live_article() -> laravel::Result<Article> {
    create!(Article::factory().published() {
        title: "Autumn list",
        slug: "reading-list",
        body: RichText::paragraph("Apples."),
    })
    .await
}

async fn versions<M: laravel::model::Model>(id: u64) -> laravel::Result<Vec<EntryVersion>> {
    EntryVersion::of::<M>(id).get().await
}

async fn kinds<M: laravel::model::Model>(id: u64) -> laravel::Result<Vec<VersionKind>> {
    Ok(versions::<M>(id)
        .await?
        .into_iter()
        .map(|version| version.kind)
        .collect())
}

async fn version_id<M: laravel::model::Model>(id: u64, index: usize) -> laravel::Result<u64> {
    let all = versions::<M>(id).await?;
    all.get(index)
        .map(|version| version.id)
        .ok_or_else(|| laravel::Error::msg("no such version"))
}

async fn kept<M: app::content::ContentType>(entry: &M, values: Value) -> laravel::Result<u64> {
    let version = create!(EntryVersion {
        entry_type: M::META.table.to_owned(),
        entry_id: *M::META.key.get(entry),
        user_id: None,
        kind: VersionKind::Saved,
        values: values,
        created_at: laravel::now().timestamp(),
    })
    .await?;
    Ok(version.id)
}

async fn restore<M: app::content::ContentType>(
    app: &Application,
    user: Option<&User>,
    id: u64,
    version: u64,
) -> laravel::Result<TestResponse> {
    let request = app
        .post(format!("/admin/{}/{id}/versions/{version}/restore", M::ADMIN_PATH))
        .json(opened_now::<M>(id, json!({})).await?);
    Ok(match user {
        Some(user) => request.acting_as(user).await,
        None => request.await,
    })
}

#[laravel::test]
async fn restoring_a_draft_brings_back_the_whole_form_as_one_saved_version(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;
    let media = Media::factory().create().await?;
    let tag = create!(Tag::factory() { name: "orchard" }).await?;
    app.post("/admin/articles")
        .acting_as(&user)
        .json(article_form("Winter list", &media, &tag))
        .await
        .assert_redirect();
    let article = Article::query().first_or_fail().await?;
    app.put(format!("/admin/articles/{}", article.id))
        .acting_as(&user)
        .json(opened_now::<Article>(article.id, bare_form("Spring list")).await?)
        .await
        .assert_redirect();
    let first = versions::<Article>(article.id).await?.remove(0);

    restore::<Article>(&app, Some(&user), article.id, first.id)
        .await?
        .assert_redirect_to(format!("/admin/articles/{}/edit", article.id))
        .assert_session_has("status", "Version restored.");

    let restored = Article::find_or_fail(article.id).await?;
    assert_eq!(restored.title, "Winter list");
    assert_eq!(restored.summary.as_deref(), Some("Fruit to read about."));
    assert_eq!(restored.image_id, Some(media.id));
    assert_eq!(restored.status, Status::Draft);
    assert_eq!(kinds::<Article>(article.id).await?, [VersionKind::Saved; 3]);
    let last = versions::<Article>(article.id).await?.remove(2);
    assert_eq!(last.values, first.values);
    assert_eq!(last.user_id, Some(user.id));
    assert_eq!(last.values["tags"][1]["name"], "quince");
    assert_eq!(last.values["image_texts"][0]["text"], "Pears on a sill");
    Ok(())
}

#[laravel::test]
async fn a_scheduled_entry_keeps_its_schedule_and_the_newest_version_restores_too(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let at = laravel::now().timestamp() + 24.hours();
    let article = create!(Article::factory() {
        slug: "reading-list",
        status: Status::Published,
        published_at: Some(at),
    })
    .await?;
    for title in ["Soon", "Later"] {
        app.put(format!("/admin/articles/{}", article.id))
            .acting_as(&user)
            .json(opened_now::<Article>(article.id, bare_form(title)).await?)
            .await
            .assert_redirect();
    }

    let at = Article::find_or_fail(article.id).await?.published_at;
    let first = version_id::<Article>(article.id, 0).await?;
    restore::<Article>(&app, Some(&user), article.id, first)
        .await?
        .assert_redirect();
    let restored = Article::find_or_fail(article.id).await?;
    assert_eq!(restored.title, "Soon");
    assert_eq!((restored.status, restored.published_at), (Status::Published, at));

    let newest = version_id::<Article>(article.id, 2).await?;
    restore::<Article>(&app, Some(&user), article.id, newest)
        .await?
        .assert_redirect();
    assert_eq!(kinds::<Article>(article.id).await?, [VersionKind::Saved; 4]);
    assert_eq!(Article::find_or_fail(article.id).await?.title, "Soon");
    app.assert_database_count("held_edits", 0).await;
    Ok(())
}

#[laravel::test]
async fn a_live_entry_holds_the_restore_until_it_is_published(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;
    let media = Media::factory().create().await?;
    let tag = create!(Tag::factory() { name: "orchard" }).await?;
    let article = live_article().await?;
    for form in [article_form("Winter list", &media, &tag), bare_form("Spring list")] {
        app.put(format!("/admin/articles/{}", article.id))
            .acting_as(&user)
            .json(opened_now::<Article>(article.id, form).await?)
            .await
            .assert_redirect();
    }

    let first = version_id::<Article>(article.id, 0).await?;
    restore::<Article>(&app, Some(&user), article.id, first)
        .await?
        .assert_redirect_to(format!("/admin/articles/{}/edit", article.id))
        .assert_session_has("status", HELD);

    assert_eq!(kinds::<Article>(article.id).await?, [VersionKind::Held; 3]);
    app.assert_database_count("held_edits", 1).await;
    let held = HeldEdit::of::<Article>(article.id).first_or_fail().await?;
    assert_eq!(held.values["title"], "Winter list");
    assert_eq!(held.values["tags"][1], "quince");
    assert_eq!(Article::find_or_fail(article.id).await?.title, "Autumn list");
    app.get("/articles/reading-list")
        .await
        .assert_inertia()
        .equals("article.title", "Autumn list");

    app.post(format!("/admin/articles/{}/held-edit", article.id))
        .acting_as(&user)
        .json(opened_now::<Article>(article.id, held.values).await?)
        .await
        .assert_redirect();
    app.get("/articles/reading-list")
        .await
        .assert_inertia()
        .equals("article.title", "Winter list");
    app.assert_database_has("tags", json!({ "name": "quince" })).await;
    Ok(())
}

#[laravel::test]
async fn only_a_never_published_entry_gets_its_old_address_back_when_free(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let once_live = create!(Article::factory() {
        title: "Autumn list",
        slug: "reading-list",
        published_at: Some(Timestamp::UNIX_EPOCH),
    })
    .await?;
    let old = kept(
        &once_live,
        json!({ "title": "Old list", "slug": "old-list", "body": body("Pears.") }),
    )
    .await?;
    restore::<Article>(&app, Some(&user), once_live.id, old)
        .await?
        .assert_session_has("status", "Version restored.");
    let restored = Article::find_or_fail(once_live.id).await?;
    assert_eq!(
        (restored.title.as_str(), restored.slug.as_str()),
        ("Old list", "reading-list")
    );

    let page = create!(Page::factory() { title: "About", slug: "about" }).await?;
    let free = kept(&page, page_form("About us", "about-us")).await?;
    restore::<Page>(&app, Some(&user), page.id, free)
        .await?
        .assert_redirect();
    assert_eq!(Page::find_or_fail(page.id).await?.slug, "about-us");

    create!(Page::factory() { title: "Contact", slug: "contact" }).await?;
    for taken in ["contact", "admin"] {
        let version = kept(&page, page_form("Elsewhere", taken)).await?;
        restore::<Page>(&app, Some(&user), page.id, version)
            .await?
            .assert_session_has(
                "status",
                format!("Version restored. The old address “{taken}” is taken now, so it keeps its current one."),
            );
        let restored = Page::find_or_fail(page.id).await?;
        assert_eq!(
            (restored.title.as_str(), restored.slug.as_str()),
            ("Elsewhere", "about-us")
        );
    }
    Ok(())
}

#[laravel::test]
async fn a_restore_that_fails_todays_checks_changes_nothing(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(Page::factory().published() { title: "Home", slug: "home", is_front_page: true }).await?;
    let page = create!(Page::factory().published() { title: "About", slug: "about" }).await?;
    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&user)
        .json(opened_now::<Page>(page.id, page_form("About us", "about")).await?)
        .await
        .assert_redirect();
    let mut front = page_form("Welcome", "about");
    front["is_front_page"] = json!(true);
    let version = kept(&page, front).await?;
    let held = HeldEdit::of::<Page>(page.id).first_or_fail().await?;

    restore::<Page>(&app, Some(&user), page.id, version)
        .await?
        .assert_invalid_messages(&[("restore", "Use as front page: ")]);
    assert_eq!(HeldEdit::of::<Page>(page.id).first_or_fail().await?.values, held.values);
    assert_eq!(versions::<Page>(page.id).await?.len(), 2);

    // The body's only image has been deleted, which leaves it blank.
    let article = create!(Article::factory() { title: "Autumn list", slug: "reading-list" }).await?;
    let image = json!({ "type": "doc", "content": [{ "type": "image", "attrs": { "mediaId": 999_999 } }] });
    let version = kept(
        &article,
        json!({ "title": "Pictures", "slug": "reading-list", "body": image }),
    )
    .await?;
    restore::<Article>(&app, Some(&user), article.id, version)
        .await?
        .assert_invalid_messages(&[("restore", "Body: Write something")]);
    assert_eq!(Article::find_or_fail(article.id).await?.title, "Autumn list");
    assert_eq!(versions::<Article>(article.id).await?.len(), 1);
    Ok(())
}

#[laravel::test]
async fn deleted_images_and_tags_are_left_out_and_named(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;
    let media = Media::factory().create().await?;
    let tag = create!(Tag::factory() { name: "orchard" }).await?;
    app.post("/admin/articles")
        .acting_as(&user)
        .json(article_form("Winter list", &media, &tag))
        .await
        .assert_redirect();
    let draft = Article::query().first_or_fail().await?;
    let live = create!(Article::factory().published() { slug: "live-list" }).await?;
    let mut form = article_form("Winter list", &media, &tag);
    form["slug"] = json!("live-list");
    app.put(format!("/admin/articles/{}", live.id))
        .acting_as(&user)
        .json(opened_now::<Article>(live.id, form).await?)
        .await
        .assert_redirect();
    app.delete(format!("/admin/articles/{}/held-edit", live.id))
        .acting_as(&user)
        .json(opened_now::<Article>(live.id, json!({})).await?)
        .await
        .assert_redirect();

    app.delete(format!("/admin/media/{}", media.id))
        .acting_as(&user)
        .await
        .assert_redirect();
    Tag::find_or_fail(tag.id).await?.delete().await?;

    let left_out = "Left out, as it was deleted since: image, tag “orchard”, image in row 1.";
    for (article, said) in [(&draft, "Version restored."), (&live, HELD)] {
        let first = version_id::<Article>(article.id, 0).await?;
        restore::<Article>(&app, Some(&user), article.id, first)
            .await?
            .assert_session_has("status", format!("{said} {left_out}"));
        let values = versions::<Article>(article.id)
            .await?
            .pop()
            .map(|version| version.values);
        let values = values.unwrap_or_default();
        assert_eq!(values["title"], "Winter list");
        assert_eq!(values["image_id"], Value::Null);
        assert_eq!(values["tags"].as_array().map(Vec::len), Some(1));
        assert_eq!(values["image_texts"][0]["text"], "Pears on a sill");
    }
    Ok(())
}

#[laravel::test]
async fn a_restore_from_a_stale_page_is_refused(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let article = create!(Article::factory() { title: "Autumn list", slug: "reading-list" }).await?;
    let version = kept(&article, bare_form("Old list")).await?;
    let stale = content_version(&article)?;
    app.put(format!("/admin/articles/{}", article.id))
        .acting_as(&user)
        .json(opened_now::<Article>(article.id, bare_form("Winter list")).await?)
        .await
        .assert_redirect();

    app.post(format!("/admin/articles/{}/versions/{version}/restore", article.id))
        .acting_as(&user)
        .json(json!({ "updated_at": stale }))
        .await
        .assert_invalid(&["updated_at"]);
    assert_eq!(Article::find_or_fail(article.id).await?.title, "Winter list");
    Ok(())
}

fn content_version(article: &Article) -> laravel::Result<Value> {
    Ok(serde_json::to_value(article.updated_at)?)
}

#[laravel::test]
async fn a_page_restored_into_the_menu_goes_last(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let contact = create!(Page::factory().published() { title: "Contact", slug: "contact" }).await?;
    for title in ["Alpha", "Bravo"] {
        create!(Page::factory().published() { title: title, slug: title.to_lowercase(), show_in_nav: true }).await?;
    }
    let mut in_menu = page_form("Contact", "contact");
    in_menu["show_in_nav"] = json!(true);
    let version = kept(&contact, in_menu).await?;

    restore::<Page>(&app, Some(&user), contact.id, version)
        .await?
        .assert_redirect();
    let held = HeldEdit::of::<Page>(contact.id).first_or_fail().await?;
    app.post(format!("/admin/pages/{}/held-edit", contact.id))
        .acting_as(&user)
        .json(opened_now::<Page>(contact.id, held.values).await?)
        .await
        .assert_redirect();

    let page = app.get("/articles").await.assert_inertia();
    let nav: Vec<&str> = page
        .prop("siteNav")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|link| link["label"].as_str())
        .collect();
    assert_eq!(nav, ["Alpha", "Bravo", "Contact"]);
    Ok(())
}

#[laravel::test]
async fn another_entrys_version_is_not_found_and_guests_cannot_restore(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let article = create!(Article::factory() { title: "Autumn list", slug: "reading-list" }).await?;
    let other = create!(Article::factory() { slug: "other" }).await?;
    let others = kept(&other, bare_form("Not this one")).await?;
    let own = kept(&article, bare_form("Old list")).await?;

    restore::<Article>(&app, Some(&user), article.id, others)
        .await?
        .assert_not_found();
    restore::<Article>(&app, None, article.id, own)
        .await?
        .assert_unauthorized();

    assert_eq!(Article::find_or_fail(article.id).await?.title, "Autumn list");
    assert_eq!(versions::<Article>(article.id).await?.len(), 1);
    Ok(())
}
