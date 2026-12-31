use app::models::{Article, Status, Tag};
use app::support::RichText;
use laravel::db::{self, values};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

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

/// Publishes `count` articles a day apart, `article-1` the oldest, each tagged when `tag` is given.
async fn publish(count: u32, tag: Option<u64>) -> laravel::Result<()> {
    for number in 1..=count {
        let article = create!(Article::factory() {
            slug: format!("article-{number}"),
            status: Status::Published,
            published_at: Timestamp::UNIX_EPOCH + (24 * i64::from(number)).hours(),
        })
        .await?;
        if let Some(tag) = tag {
            db::table("article_tag")
                .insert(values! { article_id: article.id, tag_id: tag, position: 0 })
                .await?;
        }
    }
    Ok(())
}

// SEYM-49 ticket 7: 21 published articles give two pages, and drafts are never counted.
#[laravel::test]
async fn the_list_splits_after_twenty_published_articles(app: Application) -> laravel::Result<()> {
    publish(20, None).await?;
    create!(Article::factory() { slug: "draft" }).await?;

    app.get("/articles")
        .await
        .assert_inertia()
        .has_count("articles", 20)
        .equals("links", json!([]));

    create!(Article::factory().published() { slug: "newest" }).await?;

    // Newest first: `newest`, then article-20 down to article-2 on page one.
    app.get("/articles")
        .await
        .assert_inertia()
        .has_count("articles", 20)
        .equals("articles.0.slug", "newest")
        .equals("articles.1.slug", "article-20")
        .equals("articles.19.slug", "article-2")
        .equals("links.1.url", "/articles?page=1")
        .equals("links.1.active", true)
        .equals("links.2.url", "/articles?page=2")
        .equals("links.3.url", "/articles?page=2")
        .has_count("links", 4);

    app.get("/articles?page=2")
        .await
        .assert_inertia()
        .has_count("articles", 1)
        .equals("articles.0.slug", "article-1")
        .equals("links.2.active", true);
    Ok(())
}

// SEYM-49 ticket 7: page links keep the tag.
#[laravel::test]
async fn page_links_keep_the_tag(app: Application) -> laravel::Result<()> {
    let tag = create!(Tag { name: "slow cooking" }).await?;
    publish(21, Some(tag.id)).await?;
    create!(Article::factory().published() { slug: "untagged" }).await?;

    let next = "/articles?tag=slow%20cooking&page=2";
    app.get("/articles?tag=slow%20cooking")
        .await
        .assert_inertia()
        .has_count("articles", 20)
        .equals("links.2.url", next);

    // A later page is canonical for itself, tag and all.
    app.get(next)
        .await
        .assert_head()
        .link("canonical", "http://localhost/articles?tag=slow+cooking&page=2");

    app.get(next)
        .await
        .assert_inertia()
        .has_count("articles", 1)
        .equals("articles.0.slug", "article-1")
        .equals("tag", "slow cooking")
        .equals("links.1.url", "/articles?tag=slow%20cooking&page=1");
    Ok(())
}

// GH-103: code is drawn as text, so a script in it never runs.
#[laravel::test]
async fn code_strikethrough_and_dividers_are_drawn_with_code_escaped(app: Application) -> laravel::Result<()> {
    let body: RichText = serde_json::from_value(serde_json::json!({ "type": "doc", "content": [
        { "type": "paragraph", "content": [
            { "type": "text", "text": "<b>", "marks": [{ "type": "code" }] },
            { "type": "text", "text": "old", "marks": [{ "type": "strike" }] },
        ] },
        { "type": "horizontalRule" },
        { "type": "codeBlock", "attrs": { "language": "html" }, "content": [
            { "type": "text", "text": "<script>alert(1)</script>\n  done" },
        ] },
    ] }))?;
    create!(Article::factory().published() { slug: "code", body }).await?;

    app.get("/articles/code").await.assert_inertia().equals(
        "bodyHtml",
        concat!(
            "<p><code>&lt;b&gt;</code><s>old</s></p><hr>",
            "<pre><code class=\"language-html\">&lt;script&gt;alert(1)&lt;/script&gt;\n  done</code></pre>",
        ),
    );
    Ok(())
}
