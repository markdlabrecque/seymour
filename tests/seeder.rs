//! The default seeder gives the same demo content every time, so two seeded copies look alike
//! and screenshots of them can be compared.

use app::models::{Article, Media, User};
use app::seeders;
use laravel::storage;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_demo_articles_are_fixed_and_cover_every_public_feature(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    app.seed(seeders::database).await;

    app.get("/articles")
        .await
        .assert_inertia()
        .has_count("articles", 3)
        .equals("articles.0.slug", "three-small-loaves")
        .equals("articles.1.slug", "a-field-guide-to-quiet-mornings")
        .equals("articles.2.slug", "notes-from-a-slow-week")
        .equals("articles.2.publishedAt", "2026-09-14T09:00:00Z")
        // Issue #60: the demo articles have summaries.
        .equals("articles.0.summary", "What a Sunday of baking teaches about patience.");

    let disk = storage::disk("public")?;
    let original = disk.url("media/demo-mountains.jpg").await?;
    let small = disk.url("media/demo-mountains-320.jpg").await?;
    let medium = disk.url("media/demo-mountains-800.jpg").await?;
    app.get("/articles/a-field-guide-to-quiet-mornings")
        .await
        .assert_inertia()
        .equals("updatedOn", "2026-10-20")
        .equals("relatedArticle.title", "Notes from a slow week")
        .equals("image.url", original.as_str())
        .equals("image.srcset", format!("{small} 320w, {medium} 800w, {original} 1600w"));

    app.get("/articles/a-field-guide-to-quiet-mornings")
        .await
        .assert_inertia()
        .equals("tags", serde_json::json!(["slow living", "garden"]));
    app.get("/articles?tag=slow%20living")
        .await
        .assert_inertia()
        .has_count("articles", 2);
    // Only the draft has this tag.
    app.get("/articles?tag=reading")
        .await
        .assert_inertia()
        .has_count("articles", 0);

    // Issue #57: the demo content has an article with rows of images and text.
    app.get("/articles/notes-from-a-slow-week")
        .await
        .assert_inertia()
        .has_count("image_texts", 2)
        .equals("image_texts.0.image.url", original.as_str())
        .equals("image_texts.1.image", serde_json::Value::Null)
        // Issue #86: and an image between its paragraphs.
        .satisfies("bodyHtml", |html: String| {
            html.contains(&format!("<img src=\"{original}\""))
                && html.contains("<figcaption>The kettle, on early again.</figcaption>")
        });

    app.get("/articles/winter-reading-list").await.assert_not_found();
    assert_eq!(Article::query().count().await?, 4);
    assert_eq!(Media::query().count().await?, 1);
    Ok(())
}

#[laravel::test]
async fn the_demo_pages_show_one_in_the_navigation_and_keep_a_draft_hidden(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    app.seed(seeders::database).await;

    for path in ["/about", "/colophon"] {
        app.get(path)
            .await
            .assert_inertia()
            .equals("siteNav", serde_json::json!([{ "label": "About", "href": "/about" }]));
    }
    // Issue #54: the demo content has rows of images and text.
    let image = storage::disk("public")?.url("media/demo-mountains.jpg").await?;
    app.get("/about")
        .await
        .assert_inertia()
        .has_count("image_texts", 2)
        .equals("image_texts.0.image.url", image.as_str())
        .equals("image_texts.1.image", serde_json::Value::Null);
    // GH-103: the colophon shows code, a divider and a long line that scrolls on a phone.
    app.get("/colophon")
        .await
        .assert_inertia()
        .satisfies("body", |body: String| {
            body.contains("<pre><code class=\"language-sh\">") && body.contains("<hr>") && body.contains("<s>")
        });
    app.get("/contact").await.assert_not_found();
    Ok(())
}

#[laravel::test]
async fn the_test_account_is_kept(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    app.seed(seeders::database).await;

    let user = User::query().first_or_fail().await?;
    assert_eq!(user.email, "test@example.com");
    app.post("/login")
        .form([("email", "test@example.com"), ("password", "password")])
        .await
        .assert_redirect();
    Ok(())
}
