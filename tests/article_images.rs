//! An article can have one image from the media library (issue #35), which its public page shows
//! (issue #39).

use app::testing::opened_now;
use std::sync::{Arc, Mutex};

use app::content::fields::public_images;
use app::models::{Article, Media, User};
use laravel::db;
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::Value;

const PHOTOGRAPH: &str = "tests/fixtures/sky-2000x1125.jpg";

/// Uploads `fixture` as an editor does, which also makes its resized copies.
async fn upload(app: &Application, fixture: &str, fields: &[(&str, &str)]) -> laravel::Result<Media> {
    let user = User::factory().create().await?;
    app.post("/admin/media")
        .acting_as(&user)
        .header("Accept", "application/json")
        .attach("file", Attachment::from_path(fixture))
        .form(fields.to_vec())
        .await
        .assert_created();

    Media::query().order_by(Media::id.desc()).first_or_fail().await
}

fn input(article: &Article, image: Option<u64>) -> Value {
    json!({
        "title": article.title,
        "slug": article.slug,
        "body": article.body,
        "image_id": image,
    })
}

#[laravel::test]
async fn an_editor_can_set_and_clear_the_image(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let article = Article::factory().create().await?;
    let image = Media::factory().create().await?;
    let edit = format!("/admin/articles/{}/edit", article.id);

    app.put(format!("/admin/articles/{}", article.id))
        .acting_as(&user)
        .json(opened_now::<Article>(article.id, input(&article, Some(image.id))).await?)
        .await
        .assert_redirect_to(edit.clone());
    app.get(edit.clone())
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("entry.values.image_id", image.id);

    app.put(format!("/admin/articles/{}", article.id))
        .acting_as(&user)
        .json(opened_now::<Article>(article.id, input(&article, None)).await?)
        .await
        .assert_redirect_to(edit);
    assert_eq!(Article::find_or_fail(article.id).await?.image_id, None);
    Ok(())
}

#[laravel::test]
async fn an_unknown_media_id_is_rejected(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let article = Article::factory().create().await?;
    let image = Media::factory().create().await?;

    app.put(format!("/admin/articles/{}", article.id))
        .acting_as(&user)
        .json(opened_now::<Article>(article.id, input(&article, Some(image.id + 1000))).await?)
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("image_id", "selected image is invalid")]);

    assert_eq!(Article::find_or_fail(article.id).await?.image_id, None);
    Ok(())
}

#[laravel::test]
async fn deleting_the_media_clears_the_image(_app: Application) -> laravel::Result<()> {
    let image = Media::factory().create().await?;
    let article = create!(Article::factory() { image_id: Some(image.id) }).await?;

    image.delete().await?;

    assert_eq!(Article::find_or_fail(article.id).await?.image_id, None);
    Ok(())
}

#[laravel::test]
async fn the_article_page_shows_the_image_with_its_copies(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let media = upload(&app, PHOTOGRAPH, &[("alt", "Evening sky")]).await?;
    create!(Article::factory().published() { slug: "with-image", image_id: Some(media.id) }).await?;
    let url = storage::disk("public")?.url(&media.path).await?;
    let stem = url.trim_end_matches(".jpg");

    app.get("/articles/with-image").await.assert_inertia().equals(
        "image",
        json!({
            "url": url,
            "alt": "Evening sky",
            "width": 2000,
            "height": 1125,
            "srcset": format!("{stem}-320.jpg 320w, {stem}-800.jpg 800w, {stem}-1600.jpg 1600w, {url} 2000w"),
        }),
    );
    Ok(())
}

#[laravel::test]
async fn a_decorative_image_has_an_empty_alt(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let media = upload(&app, PHOTOGRAPH, &[("alt", "Evening sky"), ("decorative", "1")]).await?;
    create!(Article::factory().published() { slug: "decorated", image_id: Some(media.id) }).await?;

    app.get("/articles/decorated")
        .await
        .assert_inertia()
        .equals("image.alt", "");
    Ok(())
}

#[laravel::test]
async fn the_article_page_without_an_image_has_none(app: Application) -> laravel::Result<()> {
    create!(Article::factory().published() { slug: "plain" }).await?;

    app.get("/articles/plain")
        .await
        .assert_inertia()
        .equals("image", Value::Null);
    Ok(())
}

// Its copies would be stills, so a small screen given one would see the animation frozen.
#[laravel::test]
async fn an_animated_image_is_shown_without_a_srcset(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    for (slug, fixture) in [
        ("moving-gif", "tests/fixtures/sky-400x200.gif"),
        ("moving-png", "tests/fixtures/sky-400x225-animated.png"),
        ("moving-webp", "tests/fixtures/sky-400x225-animated.webp"),
    ] {
        let media = upload(&app, fixture, &[]).await?;
        create!(Article::factory().published() { slug: slug, image_id: Some(media.id) }).await?;

        app.get(format!("/articles/{slug}"))
            .await
            .assert_inertia()
            .equals("image.url", storage::disk("public")?.url(&media.path).await?)
            .equals("image.srcset", Value::Null);
    }
    Ok(())
}

#[laravel::test]
async fn several_articles_images_load_in_one_query(_app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let first = create!(Media::factory() { path: "media/first.jpg" }).await?;
    let second = create!(Media::factory() { path: "media/second.jpg" }).await?;
    let mut articles = Vec::new();
    for (slug, image_id) in [
        ("one", Some(second.id)),
        ("two", None),
        ("three", Some(first.id)),
        ("four", Some(second.id)),
    ] {
        articles.push(create!(Article::factory() { slug: slug, image_id: image_id }).await?);
    }
    let queries = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&queries);
    db::listen(move |query| {
        if let Ok(mut log) = log.lock() {
            log.push(query.sql.clone());
        }
    });

    let images = public_images(&articles, Article::image_id).await?;

    let disk = storage::disk("public")?;
    let (first, second) = (disk.url("media/first.jpg").await?, disk.url("media/second.jpg").await?);
    let urls: Vec<_> = images.into_iter().map(|image| image.map(|image| image.url)).collect();
    assert_eq!(urls, [Some(second.clone()), None, Some(first), Some(second)]);
    let queries = queries.lock().map_or_default(|log| log.clone());
    assert_eq!(queries.len(), 1, "{queries:#?}");
    Ok(())
}

/// Issue #85: the uploaded file's name helps editors find it, and stays in the admin.
#[laravel::test]
async fn the_uploaded_file_name_never_reaches_public_pages(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let image = create!(Media::factory() {
        alt: "Evening sky",
        original_name: Some("IMG_private-holiday-4417.jpg".to_owned()),
    })
    .await?;
    create!(Article::factory().published() { slug: "with-image", image_id: Some(image.id) }).await?;

    for path in ["/articles/with-image", "/articles", "/"] {
        let response = app.get(path).await;
        response.assert_ok();
        response.assert_dont_see("private-holiday-4417");
        response.assert_dont_see("originalName");
    }
    Ok(())
}
