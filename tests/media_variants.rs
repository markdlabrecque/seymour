//! Issue #34: each upload gets copies 320, 800 and 1600 pixels wide, never upscaled.

use std::collections::BTreeMap;
use std::fs;
use std::io::Cursor;
use std::path::Path;

use app::jobs::make_variants::MakeVariants;
use app::models::{Media, User};
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader};
use laravel::db;
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::queue;
use laravel::storage;
use laravel::stream::TryStreamExt;
use laravel::testing::prelude::*;

const PHOTOGRAPH: &str = "tests/fixtures/sky-2000x1125.jpg";
/// 1800x1000 pixels whose EXIF orientation shows them as 1000x1800.
const UPRIGHT_PHOTOGRAPH: &str = "tests/fixtures/sky-upright-1000x1800.jpg";
const AS_WIDE_AS_A_COPY: &str = "tests/fixtures/sky-800x450.png";
/// 400x225 pixels as a WebP whose EXIF orientation asks for a quarter turn, which browsers ignore.
const WEBP_ON_ITS_SIDE: &str = "tests/fixtures/phone-gps-turned-400x225.webp";

/// The row and file an upload of `fixture` leaves, at the size a browser shows it.
async fn uploaded(fixture: &str, mime: &str, width: u32, height: u32) -> laravel::Result<Media> {
    let bytes = fs::read(fixture)?;
    stored(fixture, bytes, mime, width, height).await
}

async fn stored(fixture: &str, bytes: Vec<u8>, mime: &str, width: u32, height: u32) -> laravel::Result<Media> {
    let extension = Path::new(fixture)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default();
    let path = format!("media/original.{extension}");
    let size_bytes = u64::try_from(bytes.len())?;
    storage::disk("public")?.put(&path, bytes).await?;

    create!(Media::factory() {
        path: path,
        mime: mime,
        width: width,
        height: height,
        size_bytes: size_bytes,
    })
    .await
}

async fn stored_files() -> laravel::Result<Vec<String>> {
    let mut files: Vec<String> = storage::disk("public")?.files("media").try_collect().await?;
    files.sort();
    Ok(files)
}

async fn variants(media: &Media) -> laravel::Result<BTreeMap<u32, String>> {
    Ok(Media::find_or_fail(media.id).await?.variants.0)
}

/// Runs the job and reads back each copy the row names, keyed by the width it names it under.
async fn copies(app: &Application, media: &Media) -> laravel::Result<BTreeMap<u32, (ImageFormat, DynamicImage)>> {
    app.job(MakeVariants { media: media.clone() }).await.assert_succeeded();

    let mut copies = BTreeMap::new();
    for (width, path) in variants(media).await? {
        let bytes = storage::disk("public")?.get(&path).await?;
        let reader = ImageReader::new(Cursor::new(&bytes)).with_guessed_format()?;
        let format = reader.format().unwrap_or(ImageFormat::Ico);
        copies.insert(width, (format, reader.decode()?));
    }
    Ok(copies)
}

fn sizes(copies: &BTreeMap<u32, (ImageFormat, DynamicImage)>) -> Vec<(u32, u32, u32)> {
    copies
        .iter()
        .map(|(&key, (_, image))| (key, image.width(), image.height()))
        .collect()
}

fn color_profile(bytes: &[u8]) -> laravel::Result<Option<Vec<u8>>> {
    let mut decoder = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()?
        .into_decoder()?;
    Ok(decoder.icc_profile()?)
}

#[laravel::test]
async fn each_width_below_the_original_is_copied_beside_it(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let media = uploaded(PHOTOGRAPH, "image/jpeg", 2000, 1125).await?;

    let copies = copies(&app, &media).await?;

    assert_eq!(sizes(&copies), [(320, 320, 180), (800, 800, 450), (1600, 1600, 900)]);
    assert!(copies.values().all(|(format, _)| *format == ImageFormat::Jpeg));
    assert_eq!(
        variants(&media).await?.into_values().collect::<Vec<_>>(),
        [
            "media/original-320.jpg",
            "media/original-800.jpg",
            "media/original-1600.jpg"
        ]
    );
    let disk = storage::disk("public")?;
    assert_eq!(disk.get("media/original.jpg").await?, fs::read(PHOTOGRAPH)?);
    // Without the original's profile a browser would show a wide-gamut photograph in the wrong colours.
    let profile = color_profile(&fs::read(PHOTOGRAPH)?)?;
    assert!(profile.is_some());
    assert_eq!(color_profile(&disk.get("media/original-800.jpg").await?)?, profile);
    Ok(())
}

#[laravel::test]
async fn a_width_the_original_does_not_exceed_is_skipped(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let media = uploaded(AS_WIDE_AS_A_COPY, "image/png", 800, 450).await?;

    let copies = copies(&app, &media).await?;

    assert_eq!(sizes(&copies), [(320, 320, 180)]);
    assert_eq!(stored_files().await?, ["media/original-320.png", "media/original.png"]);
    Ok(())
}

#[laravel::test]
async fn a_photograph_turned_by_exif_is_copied_as_it_is_shown(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let media = uploaded(UPRIGHT_PHOTOGRAPH, "image/jpeg", 1000, 1800).await?;

    let copies = copies(&app, &media).await?;

    assert_eq!(sizes(&copies), [(320, 320, 576), (800, 800, 1440)]);
    Ok(())
}

/// Issue #46: a WebP stored before uploads dropped its EXIF orientation still carries it, and
/// browsers ignore it.
#[laravel::test]
async fn a_webp_turned_by_exif_is_copied_as_browsers_show_it(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let media = uploaded(WEBP_ON_ITS_SIDE, "image/webp", 400, 225).await?;
    let stored = storage::disk("public")?.get(&media.path).await?;
    let mut decoder = ImageReader::new(Cursor::new(&stored))
        .with_guessed_format()?
        .into_decoder()?;
    assert_eq!(
        decoder.orientation()?,
        Orientation::Rotate90,
        "the stored WebP lost its EXIF orientation"
    );

    let copies = copies(&app, &media).await?;

    assert_eq!(sizes(&copies), [(320, 320, 180)]);
    assert!(copies.values().all(|(format, _)| *format == ImageFormat::WebP));
    Ok(())
}

#[laravel::test]
async fn copies_keep_the_format_of_the_original(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    for (fixture, mime, format, height) in [
        ("tests/fixtures/sky-400x225.webp", "image/webp", ImageFormat::WebP, 225),
        ("tests/fixtures/sky-400x40.bmp", "image/bmp", ImageFormat::Bmp, 40),
    ] {
        let media = uploaded(fixture, mime, 400, height).await?;

        let copies = copies(&app, &media).await?;

        assert_eq!(copies.get(&320).map(|(found, _)| *found), Some(format), "{fixture}");
    }
    Ok(())
}

#[laravel::test]
async fn transparent_edges_keep_their_colour(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    // An orange disc on transparent black.
    let media = uploaded("tests/fixtures/disc-1000x1000.png", "image/png", 1000, 1000).await?;

    let copies = copies(&app, &media).await?;

    let small = copies
        .get(&320)
        .map_or_else(Default::default, |(_, image)| image.to_rgba8());
    assert_eq!(small.get_pixel(0, 0).0[3], 0);
    assert_eq!(small.get_pixel(160, 160).0, [220, 120, 40, 255]);
    let off_colour: Vec<_> = small
        .pixels()
        // Under this alpha the colour is rounded too coarsely to compare, and can't be seen.
        .filter(|pixel| (32..240).contains(&pixel.0[3]))
        .filter(|pixel| {
            pixel.0[..3]
                .iter()
                .zip([220, 120, 40])
                .any(|(&channel, disc)| channel.abs_diff(disc) > 4)
        })
        .collect();
    assert_eq!(off_colour, Vec::<&image::Rgba<u8>>::new());
    Ok(())
}

#[laravel::test]
async fn an_animated_image_gets_no_copies(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    for (fixture, mime, height) in [
        ("tests/fixtures/sky-400x200.gif", "image/gif", 200),
        ("tests/fixtures/sky-400x225-animated.png", "image/png", 225),
        ("tests/fixtures/sky-400x225-animated.webp", "image/webp", 225),
    ] {
        let media = uploaded(fixture, mime, 400, height).await?;

        let copies = copies(&app, &media).await?;

        assert!(copies.is_empty(), "{fixture}");
    }

    assert_eq!(
        stored_files().await?,
        ["media/original.gif", "media/original.png", "media/original.webp"]
    );
    Ok(())
}

#[laravel::test]
async fn an_original_that_cannot_be_decoded_is_left_as_it_was(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let mut bytes = fs::read(AS_WIDE_AS_A_COPY)?;
    bytes.truncate(bytes.len() / 2);
    let media = stored(AS_WIDE_AS_A_COPY, bytes.clone(), "image/png", 800, 450).await?;

    app.job(MakeVariants { media: media.clone() }).await.assert_failed();

    assert_eq!(variants(&media).await?, BTreeMap::new());
    assert_eq!(stored_files().await?, ["media/original.png"]);
    assert_eq!(storage::disk("public")?.get("media/original.png").await?, bytes);
    Ok(())
}

#[laravel::test]
async fn copies_the_row_cannot_record_are_removed(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let media = uploaded(PHOTOGRAPH, "image/jpeg", 2000, 1125).await?;
    db::query!("ALTER TABLE media ADD CONSTRAINT refuse_variants CHECK (variants = '{{}}'::jsonb)")
        .statement()
        .await?;

    app.job(MakeVariants { media }).await.assert_failed();

    assert_eq!(stored_files().await?, ["media/original.jpg"]);
    Ok(())
}

#[laravel::test]
async fn an_upload_queues_its_copies(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let queue = queue::fake();
    let user = User::factory().create().await?;

    app.post("/admin/media")
        .acting_as(&user)
        .header("Accept", "application/json")
        .attach("file", Attachment::from_path(PHOTOGRAPH))
        .await
        .assert_created();

    let media = Media::query().first_or_fail().await?;
    queue.assert_pushed_where::<MakeVariants>(|job| job.media.id == media.id);
    assert_eq!(media.variants.0, BTreeMap::new());
    Ok(())
}

#[laravel::test]
async fn an_upload_stands_when_its_copies_fail(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;
    // Its header reads, so the upload accepts it; its pixels don't.
    let mut bytes = fs::read(AS_WIDE_AS_A_COPY)?;
    bytes.truncate(bytes.len() / 2);

    // Tests run queued jobs during the request, so the failure reaches the upload.
    app.post("/admin/media")
        .acting_as(&user)
        .header("Accept", "application/json")
        .attach("file", Attachment::from_data(bytes, "cut-short.png"))
        .await
        .assert_created();

    let media = Media::query().first_or_fail().await?;
    assert_eq!(media.variants.0, BTreeMap::new());
    assert_eq!(stored_files().await?, [media.path]);
    Ok(())
}

#[laravel::test]
async fn a_photo_the_browser_made_smaller_gets_its_copies(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    // The size the browser sends an 8064x6048 phone photo at (GH-100).
    let mut bytes = Vec::new();
    DynamicImage::new_rgb8(4096, 3072).write_to(&mut Cursor::new(&mut bytes), ImageFormat::Jpeg)?;
    let media = stored("shrunk.jpg", bytes, "image/jpeg", 4096, 3072).await?;

    let copies = copies(&app, &media).await?;

    assert_eq!(sizes(&copies), [(320, 320, 240), (800, 800, 600), (1600, 1600, 1200)]);
    Ok(())
}
