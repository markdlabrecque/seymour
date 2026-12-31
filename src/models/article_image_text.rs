use laravel::db::Builder;
use laravel::model::{Column, create, model};

use crate::content::fields::ImageTextRow;

/// One row of an article's images and text: an image from the media library, plain text, or both.
#[model]
pub struct ArticleImageText {
    pub id: u64,
    pub article_id: u64,
    pub image_id: Option<u64>,
    pub text: Option<String>,
    pub position: u64,
}

impl ImageTextRow for ArticleImageText {
    fn rows() -> Builder<Self> {
        Self::query()
    }

    fn entry_id_column() -> Column<Self, u64> {
        Self::article_id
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
        create!(ArticleImageText {
            article_id: entry_id,
            image_id: image_id,
            text: text,
            position: position,
        })
        .await?;
        Ok(())
    }
}
