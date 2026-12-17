//! Issue #84: an older editor window can't silently undo a newer save, and two saves at the same
//! moment answer with a field message, not a server error.

use app::models::{Article, Media, Page, Status, Tag, User};
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::Value;

fn paragraph(text: &str) -> Value {
    json!({ "type": "doc", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": text }] }] })
}

fn article_form(title: &str, summary: &str, tags: &Value) -> Value {
    json!({
        "title": title, "slug": "autumn-list", "summary": summary, "body": paragraph("Apples."),
        "tags": tags,
    })
}

/// The version an edit form opened now would hold.
async fn opened(app: &Application, user: &User, path: &str) -> Value {
    let page = app.get(format!("{path}/edit")).acting_as(user).await.assert_inertia();
    page.prop("entry.updatedAt").cloned().unwrap_or_default()
}

fn from(version: &Value, mut form: Value) -> Value {
    form["updated_at"] = version.clone();
    form
}

#[laravel::test]
async fn an_older_window_is_refused_and_the_newer_save_stays(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let article = create!(Article::factory() { title: "Autumn list", slug: "autumn-list" }).await?;
    let path = format!("/admin/articles/{}", article.id);
    let window_a = opened(&app, &user, &path).await;
    let window_b = opened(&app, &user, &path).await;

    app.put(&path)
        .acting_as(&user)
        .json(from(&window_a, article_form("Autumn reading", "", &json!([]))))
        .await
        .assert_redirect();
    app.put(&path)
        .acting_as(&user)
        .json(from(&window_b, article_form("Autumn list", "Six books.", &json!([]))))
        .await
        .assert_invalid_messages(&[("updated_at", "Someone saved this entry after you opened it.")]);

    let stored = Article::find_or_fail(article.id).await?;
    assert_eq!(stored.title, "Autumn reading");
    assert_eq!(stored.summary, None);
    Ok(())
}

// "Save mine anyway" sends the version the refusal showed, so a third save in between refuses again.
#[laravel::test]
async fn saving_anyway_stores_the_older_form_unless_the_entry_changed_again(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let article = create!(Article::factory() { title: "Autumn list", slug: "autumn-list" }).await?;
    let path = format!("/admin/articles/{}", article.id);
    let older = opened(&app, &user, &path).await;
    let save = async |version: &Value, title: &str| {
        app.put(&path)
            .acting_as(&user)
            .json(from(version, article_form(title, "", &json!([]))))
            .await
    };

    save(&older, "Second").await.assert_redirect();
    save(&older, "Mine").await.assert_invalid(&["updated_at"]);
    let shown = opened(&app, &user, &path).await;
    save(&shown, "Third").await.assert_redirect();
    save(&shown, "Mine").await.assert_invalid(&["updated_at"]);
    assert_eq!(Article::find_or_fail(article.id).await?.title, "Third");

    let shown = opened(&app, &user, &path).await;
    save(&shown, "Mine").await.assert_redirect();
    assert_eq!(Article::find_or_fail(article.id).await?.title, "Mine");
    Ok(())
}

#[laravel::test]
async fn one_window_saving_again_after_its_own_changes_is_never_refused(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let article = create!(Article::factory() { title: "Autumn list", slug: "autumn-list" }).await?;
    let path = format!("/admin/articles/{}", article.id);
    let publication = format!("{path}/publication");
    let save = async |title: &str| {
        let version = opened(&app, &user, &path).await;
        app.put(&path)
            .acting_as(&user)
            .json(from(&version, article_form(title, "", &json!([]))))
            .await
            .assert_redirect();
    };

    save("First").await;
    save("Second").await;
    app.post(&publication)
        .acting_as(&user)
        .json(json!({ "publish_at": "2999-01-01T00:00:00Z" }))
        .await
        .assert_redirect();
    save("Scheduled").await;
    app.delete(&publication).acting_as(&user).await.assert_redirect();
    save("Cancelled").await;
    app.post(&publication).acting_as(&user).await.assert_redirect();
    save("Published").await;
    app.delete(&publication).acting_as(&user).await.assert_redirect();
    save("Unpublished").await;

    let stored = Article::find_or_fail(article.id).await?;
    assert_eq!(stored.title, "Unpublished");
    assert_eq!(stored.status, Status::Draft);
    Ok(())
}

#[laravel::test]
async fn unpublishing_in_another_window_refuses_the_older_one(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let tag = create!(Tag::factory() { name: "orchard" }).await?;
    let path = format!("/admin/tags/{}", tag.id);
    let older = opened(&app, &user, &path).await;

    app.delete(format!("{path}/publication"))
        .acting_as(&user)
        .await
        .assert_redirect();
    app.put(&path)
        .acting_as(&user)
        .json(from(&older, json!({ "name": "orchards" })))
        .await
        .assert_invalid(&["updated_at"]);
    Ok(())
}

#[laravel::test]
async fn a_save_that_changed_only_tags_or_rows_counts_as_a_change(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;
    let media = Media::factory().create().await?;
    let article = create!(Article::factory() { title: "Autumn list", slug: "autumn-list" }).await?;
    let path = format!("/admin/articles/{}", article.id);
    let plain = article_form("Autumn list", "", &json!([]));
    let version = opened(&app, &user, &path).await;
    app.put(&path)
        .acting_as(&user)
        .json(from(&version, plain.clone()))
        .await
        .assert_redirect();

    let mut with_rows = plain.clone();
    with_rows["image_texts"] = json!([{ "image_id": media.id, "text": "Pears" }]);
    for changed in [article_form("Autumn list", "", &json!(["orchard"])), with_rows] {
        let older = opened(&app, &user, &path).await;
        app.put(&path)
            .acting_as(&user)
            .json(from(&older, changed))
            .await
            .assert_redirect();

        app.put(&path)
            .acting_as(&user)
            .json(from(&older, plain.clone()))
            .await
            .assert_invalid(&["updated_at"]);
    }
    Ok(())
}

#[laravel::test]
async fn a_save_that_names_no_version_is_refused(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let page = create!(Page::factory() { title: "About", slug: "about" }).await?;

    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&user)
        .json(json!({ "title": "Retitled", "slug": "about", "body": paragraph("Words.") }))
        .await
        .assert_invalid_messages(&[(
            "updated_at",
            "This form is out of date. Reload the page, then try again.",
        )]);

    assert_eq!(Page::find_or_fail(page.id).await?.title, "About");
    Ok(())
}
