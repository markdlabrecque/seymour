//! The media table and model, as docs/design/media.md §11 P1 describes them.

use app::models::Media;
use laravel::db;
use laravel::model::{create, update};
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_media_table_has_the_designed_columns(_app: Application) -> laravel::Result<()> {
    let columns = db::default_connection()?.schema().columns("media").await?;

    let found: Vec<(&str, bool)> = columns
        .iter()
        .map(|column| (column.name.as_str(), column.nullable))
        .collect();

    assert_eq!(
        found,
        [
            ("id", false),
            ("disk", false),
            ("path", false),
            ("mime", false),
            ("size_bytes", false),
            ("width", false),
            ("height", false),
            ("alt", true),
            ("decorative", false),
            ("variants", false),
            ("created_at", true),
            ("updated_at", true),
            ("original_name", true),
        ]
    );
    Ok(())
}

#[laravel::test]
async fn new_media_is_not_decorative_and_has_no_variants(_app: Application) -> laravel::Result<()> {
    let media = create!(Media {
        disk: "public",
        path: "media/harbour.png",
        mime: "image/png",
        size_bytes: 68_u64,
        width: 1_u32,
        height: 1_u32,
    })
    .await?;

    assert_eq!(media.alt, None);
    assert_eq!(media.original_name, None);
    assert!(!media.decorative);
    assert!(media.variants.is_empty());
    Ok(())
}

#[laravel::test]
async fn alt_text_holds_500_characters_and_no_more(_app: Application) -> laravel::Result<()> {
    // Two bytes each, so a limit counted in bytes would refuse the first write.
    let longest = "é".repeat(500);
    let mut media = Media::factory().create().await?;

    update!(media { alt: longest.clone() }).await?;
    let too_long = update!(media {
        alt: format!("{longest}é")
    })
    .await;

    assert!(too_long.is_err());
    assert_eq!(Media::find_or_fail(media.id).await?.alt, Some(longest));
    Ok(())
}

#[laravel::test]
async fn the_factory_stores_separate_files(_app: Application) -> laravel::Result<()> {
    let media = Media::factory().count(2).create().await?;

    assert_ne!(media[0].path, media[1].path);
    for made in &media {
        assert_eq!(Media::find_or_fail(made.id).await?.path, made.path);
    }
    Ok(())
}
