use laravel::Enum;
use laravel::db::Builder;
use laravel::model::Column;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use super::ContentType;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Draft,
    Published,
}

/// Whether an entry is live, for content types that publish.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Publication {
    #[cfg_attr(test, ts(type = "PublicationStatus"))]
    pub status: Status,
    // When the entry was first published. Unpublishing keeps it.
    #[cfg_attr(test, ts(type = "string | null"))]
    pub published_at: Option<Timestamp>,
}

/// A content type with a draft or published status and a first-published timestamp.
pub trait Publishable: ContentType {
    fn status_column() -> Column<Self, Status>;

    fn published_at_column() -> Column<Self, Option<Timestamp>>;

    fn is_published(&self) -> bool {
        *Self::status_column().get(self) == Status::Published
    }

    /// Whether the entry was ever published. Unpublishing keeps `published_at`, so a once-published
    /// entry keeps its slug locked.
    fn was_published(&self) -> bool {
        Self::published_at_column().get(self).is_some()
    }

    /// The published entries.
    fn published() -> Builder<Self> {
        <Self as ContentType>::query().filter(Self::status_column().eq(Status::Published))
    }
}

#[cfg(test)]
mod tests {
    use laravel::model::__Connection;
    use laravel::time::Timestamp;

    use super::*;
    use crate::models::Article;
    use crate::support::RichText;

    fn article(status: Status, published_at: Option<Timestamp>) -> Article {
        Article {
            id: 1,
            title: "Hello".to_owned(),
            slug: "hello".to_owned(),
            summary: None,
            body: RichText::paragraph("Hi"),
            related_article_id: None,
            image_id: None,
            status,
            published_at,
            updated_on: None,
            created_at: Timestamp::UNIX_EPOCH,
            updated_at: Timestamp::UNIX_EPOCH,
            image_texts: laravel::model::HasMany::default(),
            __connection: __Connection::default(),
        }
    }

    #[test]
    fn an_unpublished_entry_was_published_when_it_has_a_first_published_time() {
        let unpublished = article(Status::Draft, Some(Timestamp::UNIX_EPOCH));

        assert!(unpublished.was_published());
        assert!(!unpublished.is_published());
    }

    #[test]
    fn a_never_published_entry_was_not_published() {
        assert!(!article(Status::Draft, None).was_published());
    }
}
