//! Issue #24: an article can name one related article.

use app::testing::opened_now;
use std::sync::{Arc, Mutex};

use app::content::fields::published_targets;
use app::models::{Article, User};
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

fn input(article: &Article, related: Option<u64>) -> Value {
    json!({
        "title": article.title,
        "slug": article.slug,
        "body": article.body,
        "related_article_id": related,
    })
}

#[laravel::test]
async fn an_editor_can_set_and_clear_the_related_article(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let article = Article::factory().create().await?;
    let target = Article::factory().create().await?;
    let edit = format!("/admin/articles/{}/edit", article.id);

    app.put(format!("/admin/articles/{}", article.id))
        .acting_as(&user)
        .json(opened_now::<Article>(article.id, input(&article, Some(target.id))).await?)
        .await
        .assert_redirect_to(edit.clone());
    app.get(edit.clone())
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("entry.values.related_article_id", target.id);

    app.put(format!("/admin/articles/{}", article.id))
        .acting_as(&user)
        .json(opened_now::<Article>(article.id, input(&article, None)).await?)
        .await
        .assert_redirect_to(edit);
    assert_eq!(Article::find_or_fail(article.id).await?.related_article_id, None);
    Ok(())
}

#[laravel::test]
async fn an_unknown_article_or_the_article_itself_is_rejected(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let article = Article::factory().create().await?;

    for (related, message) in [
        (article.id + 1000, "selected related article is invalid"),
        (article.id, "Choose a different article"),
    ] {
        app.put(format!("/admin/articles/{}", article.id))
            .acting_as(&user)
            .json(opened_now::<Article>(article.id, input(&article, Some(related))).await?)
            .await
            .assert_unprocessable()
            .assert_invalid_messages(&[("related_article_id", message)]);
    }

    assert_eq!(Article::find_or_fail(article.id).await?.related_article_id, None);
    Ok(())
}

#[laravel::test]
async fn deleting_the_target_clears_the_reference(_app: Application) -> laravel::Result<()> {
    let target = Article::factory().create().await?;
    let article = create!(Article::factory() { related_article_id: Some(target.id) }).await?;

    target.delete().await?;

    assert_eq!(Article::find_or_fail(article.id).await?.related_article_id, None);
    Ok(())
}

#[laravel::test]
async fn guests_get_no_options(app: Application) -> laravel::Result<()> {
    Article::factory().create().await?;

    app.get("/admin/articles/options?q=").await.assert_redirect_to("/login");
    app.get("/admin/articles/options?q=")
        .header("Accept", "application/json")
        .await
        .assert_unauthorized();
    Ok(())
}

#[laravel::test]
async fn options_are_the_articles_whose_title_matches(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let spring = create!(Article::factory() { title: "Spring garden", slug: "spring-garden" }).await?;
    let winter = create!(Article::factory().published() { title: "Winter Garden", slug: "winter-garden" }).await?;
    create!(Article::factory() { title: "Field notebooks" }).await?;

    app.get("/admin/articles/options?q=garden")
        .header("Accept", "application/json")
        .acting_as(&user)
        .await
        .assert_exact_json(json!([
            {
                "id": spring.id,
                "title": "Spring garden",
                "kind": "Article",
                "status": "draft",
                "url": "/articles/spring-garden",
            },
            {
                "id": winter.id,
                "title": "Winter Garden",
                "kind": "Article",
                "status": "published",
                "url": "/articles/winter-garden",
            },
        ]));
    // A wildcard is searched for as the character it is...
    app.get("/admin/articles/options?q=%25")
        .header("Accept", "application/json")
        .acting_as(&user)
        .await
        .assert_exact_json(json!([]));
    app.get(format!("/admin/articles/options?id={}", winter.id))
        .header("Accept", "application/json")
        .acting_as(&user)
        .await
        .assert_exact_json(json!([{
            "id": winter.id,
            "title": "Winter Garden",
            "kind": "Article",
            "status": "published",
            "url": "/articles/winter-garden",
        }]));
    Ok(())
}

#[laravel::test]
async fn the_article_page_links_only_a_published_related_article(app: Application) -> laravel::Result<()> {
    let published = create!(Article::factory().published() { title: "Target", slug: "target" }).await?;
    let draft = create!(Article::factory() { title: "Secret", slug: "secret" }).await?;
    create!(Article::factory().published() { slug: "with-link", related_article_id: Some(published.id) }).await?;
    create!(Article::factory().published() { slug: "with-draft", related_article_id: Some(draft.id) }).await?;

    app.get("/articles/with-link")
        .await
        .assert_inertia()
        .equals("relatedArticle.title", "Target")
        .equals("relatedArticle.url", "/articles/target");
    app.get("/articles/with-draft")
        .await
        .assert_inertia()
        .equals("relatedArticle", Value::Null);
    Ok(())
}

#[laravel::test]
async fn three_articles_references_resolve_in_one_query(_app: Application) -> laravel::Result<()> {
    let mut articles = Vec::new();
    for slug in ["first", "second", "third"] {
        let target = create!(Article::factory().published() { slug: format!("{slug}-target") }).await?;
        articles.push(create!(Article::factory() { slug, related_article_id: Some(target.id) }).await?);
    }
    let queries = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&queries);
    db::listen(move |query| {
        if let Ok(mut log) = log.lock() {
            log.push(query.sql.clone());
        }
    });

    let links = published_targets::<_, Article>(&articles, Article::related_article_id).await?;

    let urls: Vec<_> = links.into_iter().map(|link| link.map(|link| link.url)).collect();
    assert_eq!(
        urls,
        [
            Some("/articles/first-target".to_owned()),
            Some("/articles/second-target".to_owned()),
            Some("/articles/third-target".to_owned()),
        ]
    );
    let queries = queries.lock().map_or_default(|log| log.clone());
    assert_eq!(queries.len(), 1, "{queries:#?}");
    Ok(())
}
