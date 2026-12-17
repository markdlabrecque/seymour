//! Issue #86: images from the media library inside an article's or page's body text.

use std::sync::{Arc, Mutex};

use app::content::fields::public_body_html;
use app::models::{Article, Media, Page, User};
use app::support::RichText;
use app::testing::opened_now;
use laravel::db;
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::Value;

const PHOTOGRAPH: &str = "tests/fixtures/sky-2000x1125.jpg";
const UNKNOWN_MEDIA: &str = "names an image that is not in the media library";

/// Uploads the photograph as an editor does, which also makes its resized copies.
async fn upload(app: &Application, alt: &str) -> laravel::Result<Media> {
    let user = User::factory().create().await?;
    app.post("/admin/media")
        .acting_as(&user)
        .header("Accept", "application/json")
        .attach("file", Attachment::from_path(PHOTOGRAPH))
        .form(vec![("alt", alt)])
        .await
        .assert_created();

    Media::query().order_by(Media::id.desc()).first_or_fail().await
}

fn image(media_id: u64, caption: Option<&str>) -> Value {
    match caption {
        Some(caption) => json!({ "type": "image", "attrs": { "mediaId": media_id, "caption": caption } }),
        None => json!({ "type": "image", "attrs": { "mediaId": media_id } }),
    }
}

fn paragraph(text: &str) -> Value {
    json!({ "type": "paragraph", "content": [{ "type": "text", "text": text }] })
}

fn doc(content: &[Value]) -> Value {
    json!({ "type": "doc", "content": content })
}

fn body(content: &[Value]) -> laravel::Result<RichText> {
    Ok(serde_json::from_value(doc(content))?)
}

/// The `<figure>` a body draws for the uploaded photograph. A reader outside the site gets
/// relative URLs from `site`.
async fn figure(media: &Media, alt: &str, caption: &str, site: Option<&str>) -> laravel::Result<String> {
    let url = storage::disk("public")?.url(&media.path).await?;
    let url = match site {
        Some(site) if url.starts_with('/') => format!("{site}{url}"),
        _ => url,
    };
    let (stem, sizes) = (url.trim_end_matches(".jpg"), RichText::IMAGE_SIZES);

    Ok(format!(
        "<figure><img src=\"{url}\" alt=\"{alt}\" width=\"2000\" height=\"1125\" \
         srcset=\"{stem}-320.jpg 320w, {stem}-800.jpg 800w, {stem}-1600.jpg 1600w, {url} 2000w\" \
         sizes=\"{sizes}\" loading=\"lazy\" decoding=\"async\"><figcaption>{caption}</figcaption></figure>"
    ))
}

#[laravel::test]
async fn an_image_between_paragraphs_is_saved_as_sent(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let media = Media::factory().create().await?;
    let sent = doc(&[
        paragraph("Before."),
        image(media.id, Some("The loaf, cut")),
        image(media.id, None),
        paragraph("After."),
    ]);

    app.post("/admin/articles")
        .acting_as(&user)
        .json(json!({ "title": "Bread", "slug": "bread", "body": sent }))
        .await
        .assert_redirect();

    let article = Article::query()
        .filter(Article::slug.eq("bread"))
        .first_or_fail()
        .await?;
    assert_eq!(serde_json::to_value(&article.body)?, sent);
    Ok(())
}

#[laravel::test]
async fn an_unknown_media_id_is_refused_at_the_field(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let media = Media::factory().create().await?;
    let quoted = json!({ "type": "blockquote", "content": [image(media.id + 1000, None)] });

    for content in [vec![image(media.id + 1000, None)], vec![image(media.id, None), quoted]] {
        app.post("/admin/articles")
            .acting_as(&user)
            .json(json!({ "title": "Bad", "slug": "bad", "body": doc(&content) }))
            .await
            .assert_unprocessable()
            .assert_invalid_messages(&[("body", UNKNOWN_MEDIA)]);
    }

    app.assert_database_missing("articles", json!({ "slug": "bad" })).await;
    Ok(())
}

#[laravel::test]
async fn the_article_page_and_its_preview_draw_the_image_from_the_library(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;
    let media = upload(&app, "Evening \"sky\"").await?;
    let content = vec![
        paragraph("Before."),
        image(media.id, Some("Over the <harbour>")),
        paragraph("After."),
    ];
    let article = create!(Article::factory().published() { slug: "sky", summary: None, body: body(&content)? }).await?;
    let expected = format!(
        "<p>Before.</p>{}<p>After.</p>",
        figure(&media, "Evening &quot;sky&quot;", "Over the &lt;harbour&gt;", None).await?
    );

    let response = app.get("/articles/sky").await;
    response.assert_inertia().equals("bodyHtml", expected.as_str());
    // The caption leans on its image, so the description leaves it out.
    response.assert_head().meta("description", "Before. After.");
    app.get(format!("/admin/articles/{}/preview", article.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("bodyHtml", expected.as_str());
    Ok(())
}

#[laravel::test]
async fn an_image_whose_media_is_gone_draws_nothing(app: Application) -> laravel::Result<()> {
    let media = Media::factory().create().await?;
    let content = vec![image(media.id, Some("Gone")), paragraph("Still here.")];
    create!(Article::factory().published() { slug: "gone", body: body(&content)? }).await?;

    media.delete().await?;

    app.get("/articles/gone")
        .await
        .assert_inertia()
        .equals("bodyHtml", "<p>Still here.</p>");
    Ok(())
}

#[laravel::test]
async fn a_body_without_images_draws_as_before(app: Application) -> laravel::Result<()> {
    create!(Article::factory().published() { slug: "plain", body: RichText::paragraph("Hello <world>") }).await?;

    app.get("/articles/plain")
        .await
        .assert_inertia()
        .equals("bodyHtml", "<p>Hello &lt;world&gt;</p>");
    Ok(())
}

#[laravel::test]
async fn a_body_with_ten_images_loads_them_in_one_query(_app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let mut content = Vec::new();
    for _ in 0..10 {
        let media = Media::factory().create().await?;
        content.push(paragraph("Between."));
        content.push(image(media.id, None));
    }
    let body = body(&content)?;
    let queries = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&queries);
    db::listen(move |query| {
        if let Ok(mut log) = log.lock() {
            log.push(query.sql.clone());
        }
    });

    let html = public_body_html(&body).await?;
    assert_eq!(public_body_html(&RichText::paragraph("Hi")).await?, "<p>Hi</p>");

    assert_eq!(html.matches("<figure>").count(), 10);
    let queries = queries.lock().map_or_default(|log| log.clone());
    assert_eq!(queries.len(), 1, "a body without images runs none: {queries:#?}");
    Ok(())
}

#[laravel::test]
async fn the_feed_draws_the_image_with_absolute_addresses(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let media = upload(&app, "Evening sky").await?;
    let content = vec![image(media.id, Some("Harbour"))];
    create!(Article::factory().published() { slug: "sky", body: body(&content)? }).await?;
    let url = laravel::config().app.url.clone();
    let expected = figure(&media, "Evening sky", "Harbour", Some(&url)).await?;

    let response = app.get("/feed.xml").await;

    response.assert_ok();
    let escaped = expected
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;");
    assert!(response.text().contains(&escaped), "{}", response.text());
    assert!(escaped.contains(&format!("src=&quot;{url}/")));
    Ok(())
}

#[laravel::test]
async fn the_media_lists_entries_that_use_it_in_their_body(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let media = Media::factory().create().await?;
    let other = Media::factory().create().await?;
    let quoted = vec![json!({ "type": "blockquote", "content": [image(media.id, None)] })];
    let article = create!(Article::factory() { title: "Quoted image", body: body(&quoted)? }).await?;
    let page = create!(Page::factory() { title: "About", body: body(&[image(media.id, None)])? }).await?;
    create!(Article::factory() { title: "Other image", body: body(&[image(other.id, None)])? }).await?;
    // A number that only appears in text is not the image.
    create!(Article::factory() { title: "Text", body: RichText::paragraph(media.id.to_string()) }).await?;

    app.get(format!("/admin/media/{}/entries", media.id))
        .acting_as(&user)
        .header("Accept", "application/json")
        .await
        .assert_ok()
        .assert_exact_json(json!([
            {
                "label": "Article",
                "title": "Quoted image",
                "editUrl": format!("/admin/articles/{}/edit", article.id),
                "held": false,
            },
            {
                "label": "Page",
                "title": "About",
                "editUrl": format!("/admin/pages/{}/edit", page.id),
                "held": false,
            },
        ]));
    Ok(())
}

#[laravel::test]
async fn a_page_body_draws_its_image_and_refuses_an_unknown_one(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;
    let media = upload(&app, "Evening sky").await?;
    let content = vec![paragraph("Hello."), image(media.id, Some("Harbour"))];
    let page = create!(Page::factory().published() { slug: "about", body: body(&content)? }).await?;
    let expected = format!("<p>Hello.</p>{}", figure(&media, "Evening sky", "Harbour", None).await?);

    app.get("/about")
        .await
        .assert_inertia()
        .equals("body", expected.as_str());
    app.get(format!("/admin/pages/{}/preview", page.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("body", expected.as_str());

    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&user)
        .json(
            opened_now::<Page>(
                page.id,
                json!({ "title": "About", "slug": "about", "body": doc(&[image(media.id + 1000, None)]) }),
            )
            .await?,
        )
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("body", UNKNOWN_MEDIA)]);
    Ok(())
}
