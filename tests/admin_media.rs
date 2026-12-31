//! Issue #32: editors upload images to the media library and edit their alt text.

use std::fs;
use std::io::Cursor;
use std::path::Path;

use app::jobs::make_variants::MakeVariants;
use app::models::{Media, User};
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageReader};
use laravel::db;
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage::{self, FakeDisk};
use laravel::stream::TryStreamExt;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::Value;
use tokio::sync::Mutex;

/// A 64x36 photograph.
const SKY: &str = "tests/fixtures/sky.png";
/// The same 64x36 pixels as a JPEG whose EXIF orientation shows it turned a quarter.
const SKY_ON_ITS_SIDE: &str = "tests/fixtures/sky-rotated.jpg";
/// A 2000x1125 photograph with a JFIF header and a colour profile, and no other metadata.
const PHOTOGRAPH_WITH_A_PROFILE: &str = "tests/fixtures/sky-2000x1125.jpg";
/// Exactly 40 million pixels, in a few kilobytes.
const AT_THE_PIXEL_LIMIT: &str = "tests/fixtures/blank-8000x5000.png";
/// One row of pixels more.
const OVER_THE_PIXEL_LIMIT: &str = "tests/fixtures/blank-8000x5001.png";
/// 400x225 pixels as a WebP whose EXIF orientation asks for a quarter turn, which browsers ignore.
const WEBP_ON_ITS_SIDE: &str = "tests/fixtures/phone-gps-turned-400x225.webp";

// The `iphone-*.heic` photographs are real ones; tests/fixtures/README.md names their authors.
/// An iPhone 11 Pro's, stored on its side with a turn that stands it up as 3024x4032.
const IPHONE_PORTRAIT: &str = "tests/fixtures/iphone-portrait.heic";
/// An iPhone 12's, 4032x3024.
const IPHONE_LANDSCAPE: &str = "tests/fixtures/iphone-landscape.heic";
/// 48.8 million pixels, the size of an iPhone's largest photograph, in a few kilobytes.
const HEIC_OF_48_MEGAPIXELS: &str = "tests/fixtures/blank-8064x6048.heic";
/// Just over 50 million pixels.
const HEIC_OVER_THE_PIXEL_LIMIT: &str = "tests/fixtures/blank-10000x5001.heic";

/// Conversions take turns (`src/support/heic.rs`), and a request's time limit runs while it waits for
/// one. Each test that converts holds this, so that its requests never wait on another test's.
static CONVERTING: Mutex<()> = Mutex::const_new(());

/// What an upload that isn't a JPEG, PNG, GIF, WebP, BMP or HEIC image is told.
const NOT_AN_IMAGE: &str = "The file must be a JPEG, PNG, GIF, WebP, BMP or HEIC image.";
const UNREADABLE_HEIC: &str = "This HEIC file couldn’t be read.";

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
    app.get(format!("/admin/media/{}", media.id))
        .await
        .assert_redirect_to("/login");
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

/// Issue #46: browsers show a WebP unturned whatever its EXIF says, so it is measured, stored and copied that way.
#[laravel::test]
async fn a_webp_turned_by_exif_is_measured_stored_and_copied_as_browsers_show_it(
    app: Application,
) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let original = fs::read(WEBP_ON_ITS_SIDE)?;
    assert_eq!(decoded(&original)?.0, Orientation::Rotate90);

    upload(&app, Attachment::from_path(WEBP_ON_ITS_SIDE), &[])
        .await?
        .assert_created();

    let media = Media::query().first_or_fail().await?;
    assert_eq!(media.mime, "image/webp");
    assert_eq!((media.width, media.height), (400, 225));
    let (stored_turn, stored_pixels) = decoded(&disk.get(&media.path).await?)?;
    assert_eq!(stored_turn, Orientation::NoTransforms);
    assert!(stored_pixels == decoded(&original)?.1, "the WebP changed its pixels");

    app.job(MakeVariants { media: media.clone() }).await.assert_succeeded();
    let variants = Media::find_or_fail(media.id).await?.variants.0;
    assert_eq!(variants.keys().copied().collect::<Vec<_>>(), [320]);
    let copy = image::load_from_memory(&disk.get(&variants[&320]).await?)?;
    assert_eq!((copy.width(), copy.height()), (320, 180));
    Ok(())
}

/// The orientation a decoder reads from `bytes`, and the pixels it decodes before turning them.
fn decoded(bytes: &[u8]) -> laravel::Result<(Orientation, DynamicImage)> {
    let mut decoder = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()?
        .into_decoder()?;
    let orientation = decoder.orientation()?;
    Ok((orientation, DynamicImage::from_decoder(decoder)?))
}

fn contains(bytes: &[u8], text: &str) -> bool {
    bytes.windows(text.len()).any(|window| window == text.as_bytes())
}

/// A phone writes where a photograph was taken into the file, and the public disk serves it to anyone
/// with its URL. Each fixture carries a location and camera details in the places its
/// format keeps them: EXIF, XMP, IPTC, comments, text chunks, and an image appended after the JPEG's end.
#[laravel::test]
async fn uploads_keep_no_location_or_camera_details_but_keep_their_turn_where_browsers_apply_it(
    app: Application,
) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let everything = [
        "Tofino",
        "SERIAL-4417",
        "SeymourPhone",
        "2026:07:04",
        "Taken at the cabin",
    ];
    for (fixture, size, turn, details) in [
        (
            "tests/fixtures/phone-gps-turned.jpg",
            (36, 64),
            Orientation::Rotate90,
            &everything[..],
        ),
        (
            "tests/fixtures/phone-gps-turned.png",
            (36, 64),
            Orientation::Rotate90,
            &everything[..],
        ),
        (
            "tests/fixtures/phone-gps-turned-400x225.webp",
            (400, 225),
            Orientation::NoTransforms,
            &everything[..4],
        ),
        (
            "tests/fixtures/phone-gps.gif",
            (64, 36),
            Orientation::NoTransforms,
            &["Tofino", "Taken at the cabin"][..],
        ),
    ] {
        let original = fs::read(fixture)?;
        for detail in details {
            assert!(contains(&original, detail), "{fixture} should carry {detail}");
        }

        let response = upload(&app, Attachment::from_path(fixture), &[]).await?;

        response.assert_created();
        let media = Media::query().order_by(Media::id.desc()).first_or_fail().await?;
        let stored = disk.get(&media.path).await?;
        for detail in details {
            assert!(!contains(&stored, detail), "{fixture} still carries {detail}");
        }
        assert_eq!(media.size_bytes, u64::try_from(stored.len())?, "{fixture}");
        assert_eq!((media.width, media.height), size, "{fixture}");
        let (stored_turn, stored_pixels) = decoded(&stored)?;
        assert_eq!(stored_turn, turn, "{fixture}");
        assert!(stored_pixels == decoded(&original)?.1, "{fixture} changed its pixels");
    }
    Ok(())
}

#[laravel::test]
async fn a_photograph_with_only_a_colour_profile_is_stored_as_it_was(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;

    upload(&app, Attachment::from_path(PHOTOGRAPH_WITH_A_PROFILE), &[])
        .await?
        .assert_created();

    let media = Media::query().first_or_fail().await?;
    disk.assert_contents(&media.path, fs::read(PHOTOGRAPH_WITH_A_PROFILE)?)
        .await;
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
            .assert_invalid_messages(&[("file", NOT_AN_IMAGE)]);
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
        .assert_json_path("media.0.id", newer.id)
        .assert_json_path("media.1.id", older.id)
        .assert_json_path("currentPage", 1)
        .assert_json_path("lastPage", 1)
        .assert_json_path_where("media.0.url", |url: String| url.ends_with("/storage/media/newer.jpg"));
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

/// The ids on a page of the library as a picker reads it, with the number of its last page.
async fn library_page(app: &Application, user: &User, query: &str) -> (Vec<u64>, u64) {
    let json = app
        .get(format!("/admin/media?{query}"))
        .acting_as(user)
        .header("Accept", "application/json")
        .await
        .assert_ok()
        .json();
    let ids = json["media"].as_array().map_or_else(Vec::new, |items| {
        items.iter().filter_map(|item| item["id"].as_u64()).collect()
    });

    (ids, json["lastPage"].as_u64().unwrap_or_default())
}

/// Issue #85: the library comes 24 at a time, so the picker never loads every original.
#[laravel::test]
async fn sixty_one_images_make_three_pages_with_each_once_newest_first(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;
    let mut created = Vec::new();
    // Ages out of step with the ids, so that only the upload time can give the order.
    for step in 0..61_i64 {
        let minutes_ago = step * 7 % 61;
        let media = create!(Media::factory() { created_at: laravel::now() - minutes_ago.minutes() }).await?;
        created.push((minutes_ago, media.id));
    }
    created.sort_unstable();
    let newest_first: Vec<u64> = created.into_iter().map(|(_, id)| id).collect();

    let mut seen = Vec::new();
    for (page, count) in [(1, 24), (2, 24), (3, 13)] {
        let (ids, last_page) = library_page(&app, &user, &format!("page={page}")).await;
        assert_eq!(ids.len(), count, "page {page}");
        assert_eq!(last_page, 3);
        seen.extend(ids);

        app.get(format!("/admin/media?page={page}"))
            .acting_as(&user)
            .await
            .assert_inertia()
            .component("Admin/Media/Index")
            .has_count("media", count)
            .has_count("links", 5);
    }
    assert_eq!(seen, newest_first);
    Ok(())
}

/// Issue #85: the library shows the smallest copy, and never offers the original beside copies.
#[laravel::test]
async fn the_library_previews_the_smallest_copy(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;
    let without = create!(Media::factory() { path: "media/plain.jpg" }).await?;
    let with = create!(Media::factory() {
        path: "media/sky.jpg",
        variants: db::Json(
            [(1600, "media/sky-1600.jpg"), (320, "media/sky-320.jpg"), (800, "media/sky-800.jpg")]
                .map(|(width, path)| (width, path.to_owned()))
                .into(),
        ),
    })
    .await?;

    for (url, item) in [
        ("/admin/media".to_owned(), "media.0"),
        (format!("/admin/media/{}", with.id), ""),
    ] {
        let json = app
            .get(url)
            .acting_as(&user)
            .header("Accept", "application/json")
            .await
            .assert_ok()
            .json();
        let item = if item.is_empty() { &json } else { &json["media"][0] };
        assert_eq!(item["id"], with.id);
        let preview = item["previewUrl"].as_str().unwrap_or_default();
        assert!(preview.ends_with("/storage/media/sky-320.jpg"), "{preview}");
        assert!(
            item["url"]
                .as_str()
                .unwrap_or_default()
                .ends_with("/storage/media/sky.jpg")
        );
        let srcset = item["previewSrcset"].as_str().unwrap_or_default();
        assert!(srcset.contains("sky-320.jpg 320w"), "{srcset}");
        assert!(srcset.contains("sky-800.jpg 800w"), "{srcset}");
        assert!(srcset.contains("sky-1600.jpg 1600w"), "{srcset}");
        assert!(!srcset.contains("/media/sky.jpg"), "{srcset}");
    }

    app.get(format!("/admin/media/{}", without.id))
        .acting_as(&user)
        .header("Accept", "application/json")
        .await
        .assert_ok()
        .assert_json_path("id", without.id)
        .assert_json_path("previewSrcset", Value::Null)
        .assert_json_path("originalName", Value::Null)
        .assert_json_path_where("previewUrl", |url: String| url.ends_with("/storage/media/plain.jpg"));
    Ok(())
}

#[laravel::test]
async fn showing_media_that_does_not_exist_is_not_found(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/admin/media/999999")
        .acting_as(&user)
        .header("Accept", "application/json")
        .await
        .assert_not_found();
    Ok(())
}

/// Issue #85: `q` finds alt text and file names, ignoring capitals, and `%` and `_` match themselves.
#[laravel::test]
async fn the_library_searches_alt_text_and_file_names(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;
    let by_alt = create!(Media::factory() { alt: "Boats in the Harbour" }).await?;
    let by_name = create!(Media::factory() {
        alt: "Gulls",
        original_name: Some("HARBOUR-dawn.jpg".to_owned()),
    })
    .await?;
    let percent = create!(Media::factory() { alt: "Sale at 50% off" }).await?;
    let underscore = create!(Media::factory() {
        alt: "Plain",
        original_name: Some("IMG_2041.jpg".to_owned()),
    })
    .await?;
    create!(Media::factory() { alt: "Mountains", original_name: Some("peak.jpg".to_owned()) }).await?;

    assert_eq!(library_page(&app, &user, "q=harbour").await.0, [by_name.id, by_alt.id]);
    assert_eq!(library_page(&app, &user, "q=%25").await.0, [percent.id]);
    assert_eq!(library_page(&app, &user, "q=_").await.0, [underscore.id]);
    assert_eq!(library_page(&app, &user, "q=%20%20").await.0.len(), 5);

    app.get("/admin/media?q=%20Harbour%20")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("q", "Harbour")
        .equals("filter", Value::Null)
        .has_count("media", 2)
        .equals("media.0.originalName", "HARBOUR-dawn.jpg");
    // A search too long to be one is dropped, as a stale link's would be.
    assert_eq!(
        library_page(&app, &user, &format!("q={}", "a".repeat(256)))
            .await
            .0
            .len(),
        5
    );
    Ok(())
}

/// Issue #85: the filter lists the images still waiting for alt text.
#[laravel::test]
async fn the_library_lists_images_that_need_alt_text(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;
    let missing = create!(Media::factory() { alt: None::<String> }).await?;
    let blank = create!(Media::factory() { alt: "" }).await?;
    create!(Media::factory() { alt: None::<String>, decorative: true }).await?;
    create!(Media::factory() { alt: "Described" }).await?;

    assert_eq!(
        library_page(&app, &user, "filter=no-alt").await.0,
        [blank.id, missing.id]
    );
    app.get("/admin/media?filter=no-alt")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("filter", "no-alt")
        .has_count("media", 2);
    assert_eq!(library_page(&app, &user, "filter=other").await.0.len(), 4);
    Ok(())
}

/// Issue #85: the name the browser sent is kept to search by, without any folders it named.
#[laravel::test]
async fn an_upload_keeps_the_base_name_of_its_file(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;

    for (sent, kept) in [
        ("Holiday Photo.PNG", Some("Holiday Photo.PNG")),
        ("C:\\Users\\sam\\Pictures\\harbour.png", Some("harbour.png")),
        ("../../etc/sky.png", Some("sky.png")),
        ("folder/  ", None),
    ] {
        let response = upload(&app, Attachment::from_data(sky()?, sent), &[]).await?;

        response.assert_created().assert_json_path("originalName", kept);
        let media = Media::query().order_by(Media::id.desc()).first_or_fail().await?;
        assert_eq!(media.original_name.as_deref(), kept, "{sent}");
        assert!(
            !media.path.contains("harbour") && !media.path.contains("Holiday"),
            "{}",
            media.path
        );
    }
    Ok(())
}

/// The stored file and row of an upload that was accepted.
async fn kept(app: &Application, disk: &FakeDisk, path: &str) -> laravel::Result<(Media, Vec<u8>)> {
    upload(app, Attachment::from_path(path), &[]).await?.assert_created();
    let media = Media::query().order_by(Media::id.desc()).first_or_fail().await?;
    let stored = disk.get(&media.path).await?;
    Ok((media, stored.to_vec()))
}

/// Whether the pixel at `(x, y)` is within a few steps of `colour`, as JPEG's losses leave it.
fn assert_colour(picture: &image::RgbImage, (x, y): (u32, u32), colour: [u8; 3]) {
    let mut sums = [0_u32; 3];
    for dx in 0..24 {
        for dy in 0..24 {
            for (sum, value) in sums.iter_mut().zip(picture.get_pixel(x + dx, y + dy).0) {
                *sum += u32::from(value);
            }
        }
    }
    let mean = sums.map(|sum| (sum + 288) / 576);
    assert!(
        mean.iter()
            .zip(colour)
            .all(|(&found, expected)| found.abs_diff(expected.into()) <= 4),
        "at {x},{y}: {mean:?} is not {colour:?}"
    );
}

/// Issue #99: an iPhone's HEIC photograph is kept as an upright sRGB JPEG. The expected colours are
/// those libheif and `ImageMagick`'s colour management give for the same file.
#[laravel::test]
async fn an_iphone_photograph_is_kept_as_an_upright_jpeg_in_srgb(app: Application) -> laravel::Result<()> {
    let _turn = CONVERTING.lock().await;
    let disk = storage::fake("public")?;
    for (fixture, size, points) in [
        (
            IPHONE_PORTRAIT,
            (3024, 4032),
            &[
                ((514, 1693), [226, 212, 174]),
                ((2479, 1693), [98, 81, 73]),
                // Display P3's numbers here, read as sRGB, are 80, 56, 20.
                ((1152, 1728), [84, 55, 10]),
            ][..],
        ),
        (
            IPHONE_LANDSCAPE,
            (4032, 3024),
            &[((100, 2900), [110, 158, 92]), ((3908, 2900), [252, 209, 223])][..],
        ),
    ] {
        let (media, stored) = kept(&app, &disk, fixture).await?;

        assert_eq!(media.mime, "image/jpeg", "{fixture}");
        assert_eq!(Path::new(&media.path).extension(), Some("jpg".as_ref()), "{fixture}");
        assert_eq!((media.width, media.height), size, "{fixture}");
        assert_eq!(media.size_bytes, u64::try_from(stored.len())?, "{fixture}");
        assert_eq!(
            media.original_name.as_deref(),
            Path::new(fixture).file_name().and_then(|name| name.to_str())
        );
        assert_eq!(image::guess_format(&stored)?, image::ImageFormat::Jpeg, "{fixture}");
        let picture = image::load_from_memory(&stored)?.into_rgb8();
        assert_eq!(picture.dimensions(), size, "{fixture}");
        for &(at, colour) in points {
            assert_colour(&picture, at, colour);
        }
    }
    Ok(())
}

/// Issue #99: where and with what a photograph was taken stays out of the stored file, and so does
/// an orientation tag, which would turn the upright picture again.
#[laravel::test]
async fn a_converted_photograph_carries_nothing_but_its_picture(app: Application) -> laravel::Result<()> {
    let _turn = CONVERTING.lock().await;
    let disk = storage::fake("public")?;
    let original = fs::read(IPHONE_PORTRAIT)?;
    assert!(contains(&original, "Exif\0\0") && contains(&original, "iPhone 11 Pro"));

    let (_, stored) = kept(&app, &disk, IPHONE_PORTRAIT).await?;

    for detail in ["Exif", "iPhone", "Apple", "http://ns.adobe.com/xap", "2025:07:25"] {
        assert!(!contains(&stored, detail), "the JPEG carries {detail}");
    }
    Ok(())
}

/// Issue #99: a 48 megapixel photograph is accepted, and stored at most 4096 pixels on its longer side.
#[laravel::test]
async fn a_heic_of_48_megapixels_is_scaled_down_and_one_over_50_is_refused(app: Application) -> laravel::Result<()> {
    let _turn = CONVERTING.lock().await;
    let disk = storage::fake("public")?;

    upload(&app, Attachment::from_path(HEIC_OVER_THE_PIXEL_LIMIT), &[])
        .await?
        .assert_invalid_messages(&[("file", "50 million pixels")]);
    assert_nothing_was_stored(&app).await?;

    let (media, stored) = kept(&app, &disk, HEIC_OF_48_MEGAPIXELS).await?;
    assert_eq!((media.width, media.height), (4096, 3072));
    assert_eq!(image::load_from_memory(&stored)?.into_rgb8().dimensions(), (4096, 3072));
    Ok(())
}

/// Issue #99: a damaged, unsupported or multi-picture file gets a message, and the next upload works.
#[laravel::test]
async fn a_heic_that_cannot_be_kept_as_one_picture_is_refused_with_a_message(app: Application) -> laravel::Result<()> {
    let _turn = CONVERTING.lock().await;
    let disk = storage::fake("public")?;
    let photograph = fs::read(IPHONE_PORTRAIT)?;
    let cut = |length: usize| Attachment::from_data(photograph[..length].to_vec(), "IMG_0001.HEIC");

    for (file, message) in [
        (cut(photograph.len() / 2), UNREADABLE_HEIC),
        // Cut inside the header, before the pictures are listed.
        (cut(40), UNREADABLE_HEIC),
        // Contents decide, not the name or type the browser sends.
        (cut(40).mime("image/jpeg"), UNREADABLE_HEIC),
        (
            Attachment::from_path("tests/fixtures/two-pictures.heic"),
            "holds more than one picture",
        ),
    ] {
        upload(&app, file, &[])
            .await?
            .assert_invalid_messages(&[("file", message)]);
    }
    assert_nothing_was_stored(&app).await?;

    kept(&app, &disk, IPHONE_PORTRAIT).await?;
    Ok(())
}

/// Issue #99: HEIF files that aren't an iPhone's usual photograph. Transparency, which JPEG lacks,
/// becomes white, and 10 bits per colour become 8.
#[laravel::test]
async fn transparent_and_10_bit_heif_pictures_are_kept_as_jpeg(app: Application) -> laravel::Result<()> {
    let _turn = CONVERTING.lock().await;
    let disk = storage::fake("public")?;

    let (_, stored) = kept(&app, &disk, "tests/fixtures/half-transparent.heic").await?;
    let picture = image::load_from_memory(&stored)?.into_rgb8();
    // The left half is opaque red, the right half transparent.
    assert_colour(&picture, (2, 20), [255, 0, 0]);
    assert_colour(&picture, (38, 20), [255, 255, 255]);

    let (media, _) = kept(&app, &disk, "tests/fixtures/sky-400x225-10-bit.heic").await?;
    assert_eq!(
        (media.mime.as_str(), media.width, media.height),
        ("image/jpeg", 400, 225)
    );
    Ok(())
}
