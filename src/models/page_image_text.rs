use laravel::db::Builder;
use laravel::model::{Column, create, model};

use crate::content::fields::ImageTextRow;

/// One row of a page's images and text: an image from the media library, plain text, or both.
#[model]
pub struct PageImageText {
    pub id: u64,
    pub page_id: u64,
    pub image_id: Option<u64>,
    pub text: Option<String>,
    pub position: u64,
}

impl ImageTextRow for PageImageText {
    fn rows() -> Builder<Self> {
        Self::query()
    }

    fn entry_id_column() -> Column<Self, u64> {
        Self::page_id
    }

    fn image_id_column() -> Column<Self, Option<u64>> {
        Self::image_id
    }

    fn text_column() -> Column<Self, Option<String>> {
        Self::text
    }

    fn position_column() -> Column<Self, u64> {
        Self::position
    }

    async fn insert(entry_id: u64, image_id: Option<u64>, text: Option<String>, position: u64) -> laravel::Result<()> {
        create!(PageImageText {
            page_id: entry_id,
            image_id: image_id,
            text: text,
            position: position,
        })
        .await?;
        Ok(())
    }
}
