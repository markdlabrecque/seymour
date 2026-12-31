//! Articles carry an optional summary, pages name and describe themselves in their head, and the
//! article list shows each article's summary and image (issue #60).

use app::testing::opened_now;
use std::sync::{Arc, Mutex};

use app::models::{Article, Media, Page, User};
use app::support::RichText;
use laravel::db;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

/// Longer than a description may be: its first 160 characters end with a whole word.
const LONG_BODY: &str = "Quiet mornings do not happen by accident. They begin the night before, with a \
    cleared table and a coat by the door, and a kettle already filled. Then everything else follows.";
const LONG_BODY_DESCRIPTION: &str = "Quiet mornings do not happen by accident. They begin the night before, with a \
    cleared table and a coat by the door, and a kettle already filled. Then everything";

fn input(article: &Article, summary: &str) -> Value {
    json!({
        "title": article.title,
        "slug": article.slug,
        "body": article.body,
        "summary": summary,
    })
}

#[laravel::test]
async fn an_editor_can_set_and_clear_the_summary(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let article = Article::factory().create().await?;
    let longest = "é".repeat(300);

    for (submitted, stored) in [(longest.as_str(), Some(longest.as_str())), ("   ", None)] {
        app.put(format!("/admin/articles/{}", article.id))
            .acting_as(&user)
            .json(opened_now::<Article>(article.id, input(&article, submitted)).await?)
            .await
            .assert_redirect();
        assert_eq!(Article::find_or_fail(article.id).await?.summary.as_deref(), stored);
    }
    Ok(())
}

#[laravel::test]
async fn a_summary_over_300_characters_is_refused_at_the_field(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let article = Article::factory().create().await?;

    app.put(format!("/admin/articles/{}", article.id))
        .acting_as(&user)
        .json(opened_now::<Article>(article.id, input(&article, &"a".repeat(301))).await?)
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("summary", "must not be greater than 300 characters")]);

    assert_eq!(Article::find_or_fail(article.id).await?.summary, None);
    Ok(())
}

#[laravel::test]
async fn an_article_names_and_describes_itself(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let media = create!(Media::factory() { path: "media/sky.jpg", alt: "Evening sky" }).await?;
    create!(Article::factory().published() {
        title: "Loaves",
        slug: "loaves",
        summary: "What a Sunday of baking teaches.",
        image_id: Some(media.id),
    })
    .await?;
    let url = storage::disk("public")?.url("media/sky.jpg").await?;

    app.get("/articles/loaves?utm_source=news")
        .await
        .assert_head()
        .title("Loaves · Seymour")
        .meta("description", "What a Sunday of baking teaches.")
        .meta("og:description", "What a Sunday of baking teaches.")
        .meta("og:type", "article")
        .meta("og:site_name", "Seymour")
        .meta("og:image", &url)
        .meta("og:image:alt", "Evening sky")
        .link("canonical", "http://localhost/articles/loaves");
    Ok(())
}

#[laravel::test]
async fn an_article_without_a_summary_is_described_by_its_body(app: Application) -> laravel::Result<()> {
    let body = RichText::paragraph(LONG_BODY);
    create!(Article::factory().published() { slug: "quiet", body }).await?;

    app.get("/articles/quiet")
        .await
        .assert_head()
        .meta("description", LONG_BODY_DESCRIPTION)
        .missing("og:image");
    Ok(())
}

#[laravel::test]
async fn a_page_is_described_by_its_body(app: Application) -> laravel::Result<()> {
    let body = RichText::paragraph(LONG_BODY);
    create!(Page::factory().published() { title: "Mornings", slug: "mornings", body }).await?;

    app.get("/mornings")
        .await
        .assert_head()
        .title("Mornings · Seymour")
        .meta("description", LONG_BODY_DESCRIPTION);
    Ok(())
}

#[laravel::test]
async fn each_article_list_has_its_own_title_and_address(app: Application) -> laravel::Result<()> {
    app.get("/articles?utm_source=news")
        .await
        .assert_head()
        .title("Articles · Seymour")
        .link("canonical", "http://localhost/articles");
    app.get("/articles?tag=winter&utm_source=news")
        .await
        .assert_head()
        .title("Articles tagged “winter” · Seymour")
        .link("canonical", "http://localhost/articles?tag=winter");
    Ok(())
}

#[laravel::test]
async fn the_list_shows_each_summary_and_image(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let media = create!(Media::factory() { path: "media/sky.jpg" }).await?;
    create!(Article::factory().published() {
        slug: "illustrated",
        summary: "A summary.",
        image_id: Some(media.id),
        published_at: laravel::now() - 1.days(),
    })
    .await?;
    create!(Article::factory().published() { slug: "bare", published_at: laravel::now() - 2.days() }).await?;

    app.get("/articles")
        .await
        .assert_inertia()
        .equals("articles.0.summary", "A summary.")
        .equals(
            "articles.0.image.url",
            storage::disk("public")?.url("media/sky.jpg").await?,
        )
        .equals("articles.1.summary", Value::Null)
        .equals("articles.1.image", Value::Null);
    Ok(())
}

#[laravel::test]
async fn the_list_loads_every_image_in_one_query(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    for slug in ["one", "two", "three"] {
        let media = create!(Media::factory() { path: format!("media/{slug}.jpg") }).await?;
        create!(Article::factory().published() { slug: slug, image_id: Some(media.id) }).await?;
    }
    let queries = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&queries);
    db::listen(move |query| {
        if let Ok(mut log) = log.lock() {
            log.push(query.sql.clone());
        }
    });

    app.get("/articles").await.assert_inertia().has_count("articles", 3);

    let queries = queries.lock().map_or_default(|log| log.clone());
    let media: Vec<_> = queries.iter().filter(|sql| sql.contains("\"media\"")).collect();
    assert_eq!(media.len(), 1, "{queries:#?}");
    Ok(())
}
