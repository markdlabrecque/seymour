//! SYM-141: editors share a link at which anyone can read a draft, or a live entry's held edits,
//! without signing in.

#[path = "../database/migrations/2026_12_21_000100_reserve_preview_address.rs"]
mod reserve_preview_address;

use app::content::{ContentType, version};
use app::models::{Article, HeldEdit, Page, User};
use app::support::RichText;
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

fn document(text: &str) -> Value {
    json!({ "type": "doc", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": text }] }] })
}

fn form(title: &str) -> Value {
    json!({ "title": title, "slug": "reading-list", "body": document("Quinces.") })
}

async fn live_article() -> laravel::Result<Article> {
    create!(Article::factory().published() {
        title: "Autumn list",
        slug: "reading-list",
        body: RichText::paragraph("Apples."),
    })
    .await
}

async fn draft_article() -> laravel::Result<Article> {
    create!(Article::factory() { title: "Reading list", slug: "reading-list" }).await
}

fn member<M: ContentType>(id: u64) -> String {
    format!("/admin/{}/{id}", M::ADMIN_PATH)
}

/// Copies the entry's preview link as the editor's button does, and gives back its path.
async fn copy<M: ContentType>(app: &Application, user: &User, id: u64) -> String {
    let response = app
        .post(format!("{}/preview-link", member::<M>(id)))
        .acting_as(user)
        .json(json!({}))
        .await;
    let url = response.assert_ok().json()["url"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    assert!(url.starts_with("http"), "{url}");
    url.find("/preview/").map_or_default(|at| url[at..].to_owned())
}

/// Sends `form` to the article's held-edit address as a form opened on it now would, with `method`.
async fn held(app: &Application, user: &User, id: u64, method: &str, mut form: Value) -> laravel::Result<()> {
    let article = Article::find_or_fail(id).await?;
    form["updated_at"] = serde_json::to_value(version(&article).await?)?;
    let path = format!("{}/held-edit", member::<Article>(id));
    let request = match method {
        "put" => app.put(path),
        "post" => app.post(path),
        _ => app.delete(path),
    };
    request.acting_as(user).json(form).await.assert_redirect();
    Ok(())
}

#[laravel::test]
async fn a_guest_reads_a_draft_article_and_a_changed_link_shows_nothing(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let draft = draft_article().await?;
    let link = copy::<Article>(&app, &user, draft.id).await;
    assert_eq!(link.len(), "/preview/".len() + 40);

    let response = app.get(&link).await;
    response.assert_ok().assert_head().meta("robots", "none");
    response
        .assert_inertia()
        .component("Articles/Show")
        .equals("article.title", "Reading list")
        .equals("preview", json!({ "shared": true }))
        .missing("editUrl")
        .equals("adminNav", Value::Null)
        .equals("auth.user", Value::Null);
    assert!(!response.text().contains("/admin"), "{}", response.text());

    assert_eq!(copy::<Article>(&app, &user, draft.id).await, link);
    let last = if link.ends_with('a') { 'b' } else { 'a' };
    let changed = format!("{}{last}", &link[..link.len() - 1]);
    for wrong in [changed, format!("{link}a"), link[..link.len() - 1].to_owned()] {
        app.get(wrong).await.assert_not_found();
    }

    app.get(&link).acting_as(&user).await.assert_inertia().equals(
        "preview",
        json!({ "shared": true, "editUrl": format!("/admin/articles/{}/edit", draft.id) }),
    );
    Ok(())
}

#[laravel::test]
async fn a_guest_reads_a_draft_page(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let page = create!(Page::factory() { title: "Visiting", slug: "visiting" }).await?;
    let link = copy::<Page>(&app, &user, page.id).await;

    let response = app.get(&link).await;
    response.assert_head().meta("robots", "none");
    response
        .assert_inertia()
        .component("Pages/Show")
        .equals("title", "Visiting")
        .equals("preview", json!({ "shared": true }));
    assert!(!response.text().contains("/admin"));
    app.get("/visiting").await.assert_not_found();
    Ok(())
}

#[laravel::test]
async fn a_held_link_shows_the_latest_save_until_discarded(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let article = live_article().await?;
    held(&app, &user, article.id, "put", form("Winter list")).await?;
    let link = copy::<Article>(&app, &user, article.id).await;

    app.get(&link)
        .await
        .assert_inertia()
        .equals("article.title", "Winter list")
        .equals("preview", json!({ "shared": true, "held": true }));

    held(&app, &user, article.id, "put", form("Spring list")).await?;
    assert_eq!(copy::<Article>(&app, &user, article.id).await, link);
    app.get(&link)
        .await
        .assert_inertia()
        .equals("article.title", "Spring list");
    app.get("/articles/reading-list")
        .await
        .assert_inertia()
        .equals("article.title", "Autumn list");

    held(&app, &user, article.id, "delete", json!({})).await?;
    app.get(&link).await.assert_not_found();

    held(&app, &user, article.id, "put", form("Summer list")).await?;
    let next = copy::<Article>(&app, &user, article.id).await;
    assert_ne!(next, link);
    app.get(&link).await.assert_not_found();
    app.get(&next)
        .await
        .assert_inertia()
        .equals("article.title", "Summer list");
    Ok(())
}

#[laravel::test]
async fn publishing_held_edits_sends_their_link_to_the_public_page(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let article = live_article().await?;
    held(&app, &user, article.id, "put", form("Winter list")).await?;
    let link = copy::<Article>(&app, &user, article.id).await;

    held(&app, &user, article.id, "post", form("Winter list")).await?;
    app.get(&link).await.assert_redirect_to("/articles/reading-list");

    held(&app, &user, article.id, "put", form("Spring list")).await?;
    app.get(&link).await.assert_redirect_to("/articles/reading-list");
    Ok(())
}

#[laravel::test]
async fn publishing_a_draft_redirects_and_unpublishing_ends_the_link(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let draft = draft_article().await?;
    let link = copy::<Article>(&app, &user, draft.id).await;
    let publication = format!("{}/publication", member::<Article>(draft.id));

    app.post(&publication).acting_as(&user).await.assert_redirect();
    app.get(&link).await.assert_redirect_to("/articles/reading-list");

    app.delete(&publication).acting_as(&user).await.assert_redirect();
    app.get(&link).await.assert_not_found();
    let next = copy::<Article>(&app, &user, draft.id).await;
    assert_ne!(next, link);
    app.get(&next).await.assert_ok();
    Ok(())
}

#[laravel::test]
async fn a_scheduled_entry_counts_as_a_draft_until_it_goes_live(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let draft = draft_article().await?;
    let publication = format!("{}/publication", member::<Article>(draft.id));
    let schedule = json!({ "publish_at": laravel::now().timestamp() + 24.hours() });
    app.post(&publication)
        .acting_as(&user)
        .json(schedule.clone())
        .await
        .assert_redirect();
    let link = copy::<Article>(&app, &user, draft.id).await;
    app.get(&link)
        .await
        .assert_inertia()
        .equals("preview", json!({ "shared": true }));

    app.delete(&publication).acting_as(&user).await.assert_redirect();
    app.get(&link).await.assert_ok();

    app.post(&publication)
        .acting_as(&user)
        .json(schedule)
        .await
        .assert_redirect();
    assert_eq!(copy::<Article>(&app, &user, draft.id).await, link);
    let id = draft.id;
    db::query!("UPDATE articles SET published_at = now() - interval '1 hour' WHERE id = {id}")
        .statement()
        .await?;
    app.get(&link).await.assert_redirect_to("/articles/reading-list");
    Ok(())
}

#[laravel::test]
async fn content_that_no_longer_passes_or_a_deleted_entry_shows_nothing(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let article = live_article().await?;
    let now: laravel::time::Timestamp = laravel::now().into();
    create!(HeldEdit {
        entry_type: "articles".to_owned(),
        entry_id: article.id,
        user_id: None,
        values: json!({ "title": "" }),
        created_at: now,
        updated_at: now,
    })
    .await?;
    let link = copy::<Article>(&app, &user, article.id).await;
    app.get(&link).await.assert_not_found();

    let blank = create!(Article::factory() { title: "", slug: "blank" }).await?;
    let link = copy::<Article>(&app, &user, blank.id).await;
    app.get(&link).await.assert_not_found();

    let draft = create!(Article::factory() { slug: "gone" }).await?;
    let link = copy::<Article>(&app, &user, draft.id).await;
    let id = draft.id;
    db::query!("DELETE FROM articles WHERE id = {id}").statement().await?;
    app.get(&link).await.assert_not_found();
    Ok(())
}

#[laravel::test]
async fn only_editors_copy_and_only_what_is_unpublished(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let live = live_article().await?;
    app.post(format!("{}/preview-link", member::<Article>(live.id)))
        .acting_as(&user)
        .json(json!({}))
        .await
        .assert_status(422)
        .assert_invalid(&["preview"]);

    let draft = create!(Article::factory() { slug: "draft" }).await?;
    let response = app
        .post(format!("{}/preview-link", member::<Article>(draft.id)))
        .json(json!({}))
        .await;
    assert!(response.status().is_client_error());
    app.assert_database_count("preview_links", 0).await;

    assert!(!app.get("/robots.txt").await.assert_ok().text().contains("/preview"));
    Ok(())
}

#[laravel::test]
async fn the_migration_stops_at_a_page_that_has_the_address(_app: Application) -> laravel::Result<()> {
    let page = create!(Page::factory() { title: "Sneak peek", slug: "preview" }).await?;

    let stopped = db::transaction(async |tx| reserve_preview_address::migrate(tx).await).await;

    let Err(why) = stopped else {
        return Err(laravel::Error::msg("the migration went through"));
    };
    let why = why.to_string();
    assert!(why.contains(&format!("\"Sneak peek\" (id {})", page.id)), "{why}");
    Ok(())
}
