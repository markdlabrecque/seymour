use app::models::{Article, Status, User};
use app::testing::opened_now;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

fn paragraph(text: &str) -> Value {
    json!({ "type": "doc", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": text }] }] })
}

#[laravel::test]
async fn guests_cannot_publish_or_unpublish(app: Application) -> laravel::Result<()> {
    let draft = Article::factory().create().await?;
    let published = Article::factory().published().create().await?;

    app.post(format!("/admin/articles/{}/publication", draft.id))
        .json(json!({}))
        .await
        .assert_unauthorized();
    app.delete(format!("/admin/articles/{}/publication", published.id))
        .json(json!({}))
        .await
        .assert_unauthorized();

    assert_eq!(Article::find_or_fail(draft.id).await?.status, Status::Draft);
    assert_eq!(Article::find_or_fail(published.id).await?.status, Status::Published);
    Ok(())
}

#[laravel::test]
async fn publishing_shows_the_article_and_unpublishing_hides_it(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let article = create!(Article::factory() { slug: "hello", body: app::support::RichText::paragraph("Hi") }).await?;
    let edit = format!("/admin/articles/{}/edit", article.id);
    let publication = format!("/admin/articles/{}/publication", article.id);

    app.get("/articles/hello").await.assert_not_found();

    app.post(&publication).acting_as(&user).await.assert_redirect_to(&edit);

    let published = Article::find_or_fail(article.id).await?;
    assert_eq!(published.status, Status::Published);
    let first_published_at = published
        .published_at
        .ok_or_else(|| laravel::Error::msg("not published"))?;
    app.get("/articles/hello")
        .await
        .assert_inertia()
        .component("Articles/Show")
        .equals("bodyHtml", "<p>Hi</p>");

    app.delete(&publication)
        .acting_as(&user)
        .await
        .assert_redirect_to(&edit);

    let unpublished = Article::find_or_fail(article.id).await?;
    assert_eq!(unpublished.status, Status::Draft);
    assert_eq!(unpublished.published_at, Some(first_published_at));
    app.get("/articles/hello").await.assert_not_found();
    app.get("/articles").await.assert_inertia().has_count("articles", 0);

    app.travel(1.days());
    app.post(&publication).acting_as(&user).await.assert_redirect_to(&edit);

    assert_eq!(
        Article::find_or_fail(article.id).await?.published_at,
        Some(first_published_at)
    );
    app.get("/articles/hello")
        .await
        .assert_inertia()
        .component("Articles/Show");
    Ok(())
}

#[laravel::test]
async fn the_slug_locks_once_published(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let article = create!(Article::factory().published() { slug: "fixed" }).await?;
    let url = format!("/admin/articles/{}", article.id);

    app.put(&url)
        .acting_as(&user)
        .json(
            opened_now::<Article>(
                article.id,
                json!({ "title": "Retitled", "slug": "moved", "body": paragraph("Body") }),
            )
            .await?,
        )
        .await
        .assert_invalid_messages(&[("slug", "can't change")]);

    app.delete(format!("{url}/publication"))
        .acting_as(&user)
        .await
        .assert_redirect();

    app.put(&url)
        .acting_as(&user)
        .json(
            opened_now::<Article>(
                article.id,
                json!({ "title": "Retitled", "slug": "moved", "body": paragraph("Body") }),
            )
            .await?,
        )
        .await
        .assert_invalid_messages(&[("slug", "can't change")]);

    app.put(&url)
        .acting_as(&user)
        .json(
            opened_now::<Article>(
                article.id,
                json!({ "title": "Retitled", "slug": "fixed", "body": paragraph("Body") }),
            )
            .await?,
        )
        .await
        .assert_redirect();

    let article = Article::find_or_fail(article.id).await?;
    assert_eq!(article.slug, "fixed");
    assert_eq!(article.title, "Retitled");
    Ok(())
}

#[laravel::test]
async fn a_never_published_draft_can_change_its_slug(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let article = create!(Article::factory() { slug: "before" }).await?;

    app.put(format!("/admin/articles/{}", article.id))
        .acting_as(&user)
        .json(
            opened_now::<Article>(
                article.id,
                json!({ "title": "Title", "slug": "after", "body": paragraph("Body") }),
            )
            .await?,
        )
        .await
        .assert_redirect();

    assert_eq!(Article::find_or_fail(article.id).await?.slug, "after");
    Ok(())
}
