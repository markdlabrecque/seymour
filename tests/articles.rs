use app::models::{Article, Status};
use app::support::RichText;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_body_round_trips_through_the_database(_app: Application) -> laravel::Result<()> {
    let body = RichText::paragraph("Stored as jsonb.");
    let article = create!(Article::factory() { body: body.clone() }).await?;

    let stored = Article::find_or_fail(article.id).await?;

    assert_eq!(stored.body, body);
    assert_eq!(stored.status, Status::Draft);
    assert!(stored.published_at.is_none());
    Ok(())
}

#[laravel::test]
async fn visitors_can_read_a_published_article(app: Application) -> laravel::Result<()> {
    let body = RichText::paragraph("Hello <world>");
    let article = create!(Article::factory().published() { title: "Hello", slug: "hello", body }).await?;

    app.get(format!("/articles/{}", article.slug))
        .await
        .assert_inertia()
        .component("Articles/Show")
        .equals("article.title", "Hello")
        .equals("article.slug", "hello")
        .equals("bodyHtml", "<p>Hello &lt;world&gt;</p>");
    Ok(())
}

#[laravel::test]
async fn drafts_are_not_found(app: Application) -> laravel::Result<()> {
    let draft = Article::factory().create().await?;

    app.get(format!("/articles/{}", draft.slug)).await.assert_not_found();
    app.get("/articles/no-such-article").await.assert_not_found();
    Ok(())
}

#[laravel::test]
async fn the_index_lists_only_published_articles_newest_first(app: Application) -> laravel::Result<()> {
    let older =
        create!(Article::factory().published() { slug: "older", published_at: laravel::now() - 2.days() }).await?;
    let newer =
        create!(Article::factory().published() { slug: "newer", published_at: laravel::now() - 1.days() }).await?;
    Article::factory().create().await?;

    app.get("/articles")
        .await
        .assert_inertia()
        .component("Articles/Index")
        .has_count("articles", 2)
        .equals("articles.0.slug", newer.slug)
        .equals("articles.1.slug", older.slug);
    Ok(())
}
