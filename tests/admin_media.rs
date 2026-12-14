//! Issue #32: editors upload images to the media library and edit their alt text.

use std::fs;
use std::path::Path;

use app::models::{Media, User};
use laravel::db;
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::stream::TryStreamExt;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::Value;

/// A 64x36 photograph.
const SKY: &str = "tests/fixtures/sky.png";
/// The same 64x36 pixels as a JPEG whose EXIF orientation shows it turned a quarter.
const SKY_ON_ITS_SIDE: &str = "tests/fixtures/sky-rotated.jpg";
/// Exactly 40 million pixels, in a few kilobytes.
const AT_THE_PIXEL_LIMIT: &str = "tests/fixtures/blank-8000x5000.png";
/// One row of pixels more.
const OVER_THE_PIXEL_LIMIT: &str = "tests/fixtures/blank-8000x5001.png";

fn sky() -> laravel::Result<Vec<u8>> {
    Ok(fs::read(SKY)?)
}

async fn upload(app: &Application, file: Attachment, fields: &[(&str, &str)]) -> laravel::Result<TestResponse> {
    let user = User::factory().create().await?;

    Ok(app
        .post("/admin/media")
        .acting_as(&user)
        .header("Accept", "application/json")
        .attach("file", file)
        .form(fields.to_vec())
        .await)
}

async fn stored_files() -> laravel::Result<Vec<String>> {
    storage::disk("public")?.files("media").try_collect().await
}

async fn assert_nothing_was_stored(app: &Application) -> laravel::Result<()> {
    app.assert_database_count("media", 0).await;
    assert_eq!(stored_files().await?, Vec::<String>::new());
    Ok(())
}

#[laravel::test]
async fn guests_cannot_reach_the_media_library(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let media = create!(Media::factory() { alt: "Kept" }).await?;

    app.get("/admin/media").await.assert_redirect_to("/login");
    app.post("/admin/media")
        .header("Accept", "application/json")
        .attach("file", Attachment::from_path(SKY))
        .await
        .assert_unauthorized();
    app.patch(format!("/admin/media/{}", media.id))
        .json(json!({ "alt": "Changed" }))
        .await
        .assert_unauthorized();

    app.assert_database_count("media", 1).await;
    assert_eq!(Media::find_or_fail(media.id).await?.alt.as_deref(), Some("Kept"));
    assert_eq!(stored_files().await?, Vec::<String>::new());
    Ok(())
}

#[laravel::test]
async fn an_uploaded_image_is_stored_and_described_by_its_row(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    // A name and type the browser got wrong: neither may reach the path or the row.
    let file = Attachment::from_data(sky()?, "../holiday.php").mime("text/x-php");

    let response = upload(&app, file, &[("alt", "  Clouds over the harbour  ")]).await?;

    response.assert_created();
    let media = Media::query().first_or_fail().await?;
    assert!(media.path.starts_with("media/"), "{}", media.path);
    assert_eq!(
        Path::new(&media.path).extension(),
        Some("png".as_ref()),
        "{}",
        media.path
    );
    assert!(!media.path.contains("holiday"), "{}", media.path);
    assert_eq!(media.disk, "public");
    assert_eq!(media.mime, "image/png");
    assert_eq!(media.size_bytes, u64::try_from(sky()?.len())?);
    assert_eq!((media.width, media.height), (64, 36));
    assert_eq!(media.alt.as_deref(), Some("Clouds over the harbour"));
    assert!(!media.decorative);
    disk.assert_contents(&media.path, sky()?).await;
    response
        .assert_json_path("id", media.id)
        .assert_json_path("width", 64)
        .assert_json_path("height", 36)
        .assert_json_path("alt", "Clouds over the harbour")
        .assert_json_path_where("url", |url: String| url.ends_with(&format!("/storage/{}", media.path)));
    Ok(())
}

#[laravel::test]
async fn a_photograph_turned_by_exif_is_measured_as_it_is_shown(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;

    upload(&app, Attachment::from_path(SKY_ON_ITS_SIDE), &[])
        .await?
        .assert_created();

    let media = Media::query().first_or_fail().await?;
    assert_eq!(media.mime, "image/jpeg");
    assert_eq!((media.width, media.height), (36, 64));
    Ok(())
}

#[laravel::test]
async fn alt_text_may_be_left_out_with_or_without_the_decorative_flag(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;

    upload(&app, Attachment::from_path(SKY), &[("alt", "")])
        .await?
        .assert_created();
    upload(&app, Attachment::from_path(SKY), &[("decorative", "1")])
        .await?
        .assert_created();
    upload(
        &app,
        Attachment::from_path(SKY),
        &[("alt", "Clouds"), ("decorative", "1")],
    )
    .await?
    .assert_created();

    let found: Vec<(Option<String>, bool)> = Media::query()
        .order_by(Media::id.asc())
        .get()
        .await?
        .into_iter()
        .map(|media| (media.alt, media.decorative))
        .collect();
    assert_eq!(found, [(None, false), (None, true), (None, true)]);
    Ok(())
}

#[laravel::test]
async fn files_that_are_not_images_are_refused(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><script>alert(1)</script></svg>"#;
    let files = [
        Attachment::from_data("Meeting notes, not a picture.", "notes.png").mime("image/png"),
        Attachment::from_data(svg, "drawing.svg").mime("image/svg+xml"),
        // A PNG cut off inside its header still starts like a PNG.
        Attachment::from_data(sky()?[..20].to_vec(), "cut-off.png"),
    ];

    for file in files {
        upload(&app, file, &[])
            .await?
            .assert_invalid_messages(&[("file", "The file field must be an image.")]);
    }

    assert_nothing_was_stored(&app).await
}

#[laravel::test]
async fn a_file_over_10_megabytes_is_refused(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    // Bytes after a PNG's last chunk leave it a readable image, so only its size is at fault.
    let mut bytes = sky()?;
    bytes.resize(10_240 * 1024 + 1, 0);

    upload(&app, Attachment::from_data(bytes.clone(), "large.png"), &[])
        .await?
        .assert_invalid(&["file"]);
    assert_nothing_was_stored(&app).await?;

    bytes.truncate(10_240 * 1024);
    upload(&app, Attachment::from_data(bytes, "large.png"), &[])
        .await?
        .assert_created();
    Ok(())
}

#[laravel::test]
async fn an_image_over_40_million_pixels_is_refused(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;

    upload(&app, Attachment::from_path(OVER_THE_PIXEL_LIMIT), &[])
        .await?
        .assert_invalid_messages(&[("file", "40 million pixels")]);
    assert_nothing_was_stored(&app).await?;

    upload(&app, Attachment::from_path(AT_THE_PIXEL_LIMIT), &[])
        .await?
        .assert_created();
    Ok(())
}

#[laravel::test]
async fn alt_text_over_500_characters_is_refused(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;

    upload(&app, Attachment::from_path(SKY), &[("alt", &"é".repeat(501))])
        .await?
        .assert_invalid(&["alt"]);
    assert_nothing_was_stored(&app).await?;

    upload(&app, Attachment::from_path(SKY), &[("alt", &"é".repeat(500))])
        .await?
        .assert_created();
    Ok(())
}

#[laravel::test]
async fn the_file_is_deleted_when_its_row_cannot_be_inserted(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    db::query!("ALTER TABLE media ADD CONSTRAINT refuse_every_row CHECK (false)")
        .statement()
        .await?;

    upload(&app, Attachment::from_path(SKY), &[])
        .await?
        .assert_internal_server_error();

    assert_nothing_was_stored(&app).await
}

#[laravel::test]
async fn the_library_lists_newest_first_as_a_page_and_as_json(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;
    let older = create!(Media::factory() { path: "media/older.jpg" }).await?;
    let newer = create!(Media::factory() { path: "media/newer.jpg" }).await?;

    app.get("/admin/media")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("Admin/Media/Index")
        .has_count("media", 2)
        .equals("media.0.id", newer.id)
        .equals("media.1.id", older.id);
    app.get("/admin/media")
        .acting_as(&user)
        .header("Accept", "application/json")
        .await
        .assert_ok()
        .assert_json_path("0.id", newer.id)
        .assert_json_path("1.id", older.id)
        .assert_json_path_where("0.url", |url: String| url.ends_with("/storage/media/newer.jpg"));
    Ok(())
}

#[laravel::test]
async fn editors_change_alt_text_and_the_decorative_flag(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let media = create!(Media::factory() { alt: "Before" }).await?;
    let change = async |body: Value| {
        app.patch(format!("/admin/media/{}", media.id))
            .acting_as(&user)
            .json(body)
            .await
    };
    let stored = async || {
        Media::find_or_fail(media.id)
            .await
            .map(|found| (found.alt, found.decorative))
    };

    change(json!({ "alt": "  After  " }))
        .await
        .assert_ok()
        .assert_json_path("alt", "After");
    assert_eq!(stored().await?, (Some("After".to_owned()), false));

    change(json!({})).await.assert_ok();
    assert_eq!(stored().await?, (Some("After".to_owned()), false));

    change(json!({ "alt": "é".repeat(501) })).await.assert_invalid(&["alt"]);
    assert_eq!(stored().await?, (Some("After".to_owned()), false));

    change(json!({ "decorative": true })).await.assert_ok();
    assert_eq!(stored().await?, (None, true));

    change(json!({ "alt": "Ignored while decorative" })).await.assert_ok();
    assert_eq!(stored().await?, (None, true));

    change(json!({ "alt": "Described again", "decorative": false }))
        .await
        .assert_ok();
    assert_eq!(stored().await?, (Some("Described again".to_owned()), false));

    change(json!({ "alt": null })).await.assert_ok();
    assert_eq!(stored().await?, (None, false));
    Ok(())
}
