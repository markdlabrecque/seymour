//! Issue #138: every save of an article or page keeps a version of its edit form.

use app::models::{Article, EntryVersion, Media, Page, Status, Tag, User, VersionKind};
use app::support::RichText;
use app::testing::opened_now;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::Value;

fn body(text: &str) -> Value {
    json!({ "type": "doc", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": text }] }] })
}

/// An article's whole form: fields, an existing and a typed tag, an image and a row.
fn article_form(title: &str, media: &Media, tag: &Tag) -> Value {
    json!({
        "title": title,
        "slug": "reading-list",
        "body": body("Quinces."),
        "image_id": media.id,
        "tags": [{ "id": tag.id, "name": tag.name }, "quince"],
        "image_texts": [{ "image_id": media.id, "text": "Pears on a sill" }],
    })
}

fn page_form(title: &str) -> Value {
    json!({ "title": title, "slug": "about", "body": body("Hello.") })
}

async fn live_article() -> laravel::Result<Article> {
    create!(Article::factory().published() {
        title: "Autumn list",
        slug: "reading-list",
        body: RichText::paragraph("Apples."),
    })
    .await
}

async fn kinds<M: laravel::model::Model>(id: u64, user: &User) -> laravel::Result<Vec<VersionKind>> {
    let versions = EntryVersion::of::<M>(id).get().await?;
    assert!(versions.iter().all(|version| version.user_id == Some(user.id)));
    Ok(versions.into_iter().map(|version| version.kind).collect())
}

async fn last<M: laravel::model::Model>(id: u64) -> laravel::Result<Value> {
    let versions = EntryVersion::of::<M>(id).get().await?;
    let version = versions
        .into_iter()
        .last()
        .ok_or_else(|| laravel::Error::msg("no version"))?;
    Ok(version.values)
}

fn later() -> Timestamp {
    laravel::now().timestamp() + 24.hours()
}

#[laravel::test]
async fn creating_an_entry_keeps_one_saved_version_of_the_whole_form(app: Application) -> laravel::Result<()> {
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
    assert_eq!(kinds::<Article>(article.id, &user).await?, [VersionKind::Saved]);
    let values = last::<Article>(article.id).await?;
    let quince = Tag::query()
        .filter(Tag::name.eq("quince".to_owned()))
        .first_or_fail()
        .await?;
    assert_eq!(values["title"], "Winter list");
    assert_eq!(values["body"], body("Quinces."));
    assert_eq!(values["image_id"], media.id);
    assert_eq!(
        values["tags"],
        json!([{ "id": tag.id, "name": "orchard" }, { "id": quince.id, "name": "quince" }])
    );
    assert_eq!(values["image_texts"][0]["image_id"], media.id);
    assert_eq!(values["image_texts"][0]["text"], "Pears on a sill");

    app.post("/admin/pages")
        .acting_as(&user)
        .json(page_form("About"))
        .await
        .assert_redirect();
    let page = Page::query().first_or_fail().await?;
    assert_eq!(kinds::<Page>(page.id, &user).await?, [VersionKind::Saved]);
    assert_eq!(last::<Page>(page.id).await?["title"], "About");
    Ok(())
}

#[laravel::test]
async fn saving_a_draft_or_scheduled_entry_keeps_a_saved_version_even_unchanged(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let draft = create!(Page::factory() { title: "About", slug: "about" }).await?;
    for _ in 0..2 {
        app.put(format!("/admin/pages/{}", draft.id))
            .acting_as(&user)
            .json(opened_now::<Page>(draft.id, page_form("About")).await?)
            .await
            .assert_redirect();
    }
    assert_eq!(kinds::<Page>(draft.id, &user).await?, [VersionKind::Saved; 2]);

    let scheduled = create!(Article::factory() {
        slug: "reading-list",
        status: Status::Published,
        published_at: Some(later()),
    })
    .await?;
    let form = json!({ "title": "Soon", "slug": "reading-list", "body": body("Later.") });
    app.put(format!("/admin/articles/{}", scheduled.id))
        .acting_as(&user)
        .json(opened_now::<Article>(scheduled.id, form).await?)
        .await
        .assert_redirect();
    assert_eq!(kinds::<Article>(scheduled.id, &user).await?, [VersionKind::Saved]);
    assert_eq!(last::<Article>(scheduled.id).await?["title"], "Soon");
    Ok(())
}

#[laravel::test]
async fn held_saves_keep_the_held_values_and_publishing_them_keeps_a_published_version(
    app: Application,
) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;
    let media = Media::factory().create().await?;
    let tag = create!(Tag::factory() { name: "orchard" }).await?;
    let article = live_article().await?;
    let member = format!("/admin/articles/{}", article.id);

    app.put(&member)
        .acting_as(&user)
        .json(opened_now::<Article>(article.id, article_form("Winter list", &media, &tag)).await?)
        .await
        .assert_redirect();
    let values = last::<Article>(article.id).await?;
    assert_eq!(values["title"], "Winter list");
    assert_eq!(values["tags"], json!([{ "id": tag.id, "name": "orchard" }, "quince"]));
    assert_eq!(values["image_texts"][0]["text"], "Pears on a sill");

    app.put(format!("{member}/held-edit"))
        .acting_as(&user)
        .json(opened_now::<Article>(article.id, article_form("Spring list", &media, &tag)).await?)
        .await
        .assert_redirect();
    assert_eq!(last::<Article>(article.id).await?["title"], "Spring list");
    assert_eq!(Article::find_or_fail(article.id).await?.title, "Autumn list");

    app.post(format!("{member}/held-edit"))
        .acting_as(&user)
        .json(opened_now::<Article>(article.id, article_form("Summer list", &media, &tag)).await?)
        .await
        .assert_redirect();
    assert_eq!(
        kinds::<Article>(article.id, &user).await?,
        [VersionKind::Held, VersionKind::Held, VersionKind::Published]
    );
    let values = last::<Article>(article.id).await?;
    assert_eq!(values["title"], "Summer list");
    assert_eq!(values["tags"][1]["name"], "quince");
    assert!(values["tags"][1]["id"].is_u64());
    Ok(())
}

#[laravel::test]
async fn publishing_a_draft_or_scheduled_entry_now_keeps_a_published_version(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let draft = create!(Page::factory() { title: "About", slug: "about" }).await?;
    let scheduled = create!(Page::factory() {
        title: "Soon",
        slug: "soon",
        status: Status::Published,
        published_at: Some(later()),
    })
    .await?;

    for page in [&draft, &scheduled] {
        app.post(format!("/admin/pages/{}/publication", page.id))
            .acting_as(&user)
            .await
            .assert_redirect();
        assert_eq!(kinds::<Page>(page.id, &user).await?, [VersionKind::Published]);
        assert_eq!(last::<Page>(page.id).await?["title"], page.title.as_str());
    }
    Ok(())
}

#[laravel::test]
async fn unpublishing_with_held_edits_keeps_a_saved_version_of_them(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;
    let media = Media::factory().create().await?;
    let tag = create!(Tag::factory() { name: "orchard" }).await?;
    let article = live_article().await?;
    app.put(format!("/admin/articles/{}", article.id))
        .acting_as(&user)
        .json(opened_now::<Article>(article.id, article_form("Winter list", &media, &tag)).await?)
        .await
        .assert_redirect();

    app.delete(format!("/admin/articles/{}/publication", article.id))
        .acting_as(&user)
        .await
        .assert_redirect();

    assert_eq!(
        kinds::<Article>(article.id, &user).await?,
        [VersionKind::Held, VersionKind::Saved]
    );
    let values = last::<Article>(article.id).await?;
    assert_eq!(values["title"], "Winter list");
    assert_eq!(values["tags"][1]["name"], "quince");
    Ok(())
}

#[laravel::test]
async fn publication_changes_without_new_values_keep_no_version(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let live = live_article().await?;
    let draft = create!(Article::factory() { slug: "draft" }).await?;

    let publication = format!("/admin/articles/{}/publication", live.id);
    app.post(&publication).acting_as(&user).await.assert_redirect();
    app.delete(&publication).acting_as(&user).await.assert_redirect();

    let publication = format!("/admin/articles/{}/publication", draft.id);
    app.post(&publication)
        .acting_as(&user)
        .json(json!({ "publish_at": later() }))
        .await
        .assert_redirect();
    app.delete(&publication).acting_as(&user).await.assert_redirect();
    assert_eq!(Article::find_or_fail(draft.id).await?.status, Status::Draft);

    app.assert_database_count("entry_versions", 0).await;
    Ok(())
}

#[laravel::test]
async fn refused_saves_previews_and_other_actions_keep_no_version(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;
    let media = Media::factory().create().await?;
    let tag = create!(Tag::factory() { name: "orchard" }).await?;
    let article = live_article().await?;
    let member = format!("/admin/articles/{}", article.id);
    app.put(&member)
        .acting_as(&user)
        .json(opened_now::<Article>(article.id, article_form("Winter list", &media, &tag)).await?)
        .await
        .assert_redirect();
    app.assert_database_count("entry_versions", 1).await;

    app.get(format!("{member}/preview")).acting_as(&user).await.assert_ok();

    let blank = article_form("", &media, &tag);
    app.put(&member)
        .acting_as(&user)
        .json(opened_now::<Article>(article.id, blank).await?)
        .await
        .assert_invalid(&["title"]);
    let mut stale = article_form("Stale", &media, &tag);
    stale["updated_at"] = serde_json::to_value(article.updated_at)?;
    app.put(&member)
        .acting_as(&user)
        .json(stale)
        .await
        .assert_invalid(&["updated_at"]);

    app.delete(format!("{member}/held-edit"))
        .acting_as(&user)
        .json(opened_now::<Article>(article.id, json!({})).await?)
        .await
        .assert_redirect();

    let page = create!(Page::factory().published() { slug: "about", show_in_nav: true }).await?;
    create!(Page::factory().published() { slug: "contact", show_in_nav: true }).await?;
    app.put(format!("/admin/pages/menu/{}", page.id))
        .acting_as(&user)
        .json(json!({ "direction": "down" }))
        .await
        .assert_redirect();

    app.post("/admin/tags")
        .acting_as(&user)
        .json(json!({ "name": "summer" }))
        .await
        .assert_redirect();
    app.put(format!("/admin/tags/{}", tag.id))
        .acting_as(&user)
        .json(opened_now::<Tag>(tag.id, json!({ "name": "orchards" })).await?)
        .await
        .assert_redirect();

    app.assert_database_count("entry_versions", 1).await;
    Ok(())
}

#[laravel::test]
async fn a_version_stays_intact_when_what_it_names_is_deleted(app: Application) -> laravel::Result<()> {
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
    let before = last::<Article>(article.id).await?;

    app.delete(format!("/admin/media/{}", media.id))
        .acting_as(&user)
        .await
        .assert_redirect();
    Tag::find_or_fail(tag.id).await?.delete().await?;

    app.assert_database_missing("media", json!({ "id": media.id })).await;
    assert_eq!(last::<Article>(article.id).await?, before);
    assert_eq!(kinds::<Article>(article.id, &user).await?, [VersionKind::Saved]);
    Ok(())
}
