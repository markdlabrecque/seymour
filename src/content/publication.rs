use laravel::Enum;
use laravel::db::{Builder, Condition};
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

/// What an entry is right now, as the admin shows it. A scheduled entry is stored as
/// [`Status::Published`] with a `published_at` that hasn't arrived, so it goes live with no job.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Draft,
    Scheduled,
    Published,
}

/// Whether an entry is live, for content types that publish.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Publication {
    #[cfg_attr(test, ts(type = "PublicationStatus"))]
    pub status: State,
    // When the entry first went live, or will. Unpublishing a live entry keeps it.
    #[cfg_attr(test, ts(type = "string | null"))]
    pub published_at: Option<Timestamp>,
    pub can_schedule: bool,
}

/// A content type with a draft or published status and a first-published timestamp.
pub trait Publishable: ContentType {
    /// Whether editors can pick a future time for an entry to go live.
    const SCHEDULABLE: bool = false;

    /// Whether unpublishing tells the editor that the entry's address stays reserved.
    const RESERVES_ADDRESS: bool = true;

    fn status_column() -> Column<Self, Status>;

    fn published_at_column() -> Column<Self, Option<Timestamp>>;

    /// Whether the entry is live.
    fn is_published(&self) -> bool {
        *Self::status_column().get(self) == Status::Published && !self.goes_live_later()
    }

    fn is_scheduled(&self) -> bool {
        *Self::status_column().get(self) == Status::Published && self.goes_live_later()
    }

    /// Whether the entry has ever been live. Unpublishing keeps `published_at`, so a once-published
    /// entry keeps its slug locked.
    fn was_published(&self) -> bool {
        Self::published_at_column().get(self).is_some() && !self.goes_live_later()
    }

    fn goes_live_later(&self) -> bool {
        Self::published_at_column()
            .get(self)
            .is_some_and(|at| at > laravel::now().timestamp())
    }

    /// Only a never-live entry can be scheduled: a new time would overwrite when it was first
    /// published, and so unlock its slug.
    fn can_schedule(&self) -> bool {
        Self::SCHEDULABLE && !self.is_published() && !self.was_published()
    }

    fn publication_state(&self) -> Publication {
        let status = if self.is_published() {
            State::Published
        } else if self.is_scheduled() {
            State::Scheduled
        } else {
            State::Draft
        };

        Publication {
            status,
            published_at: *Self::published_at_column().get(self),
            can_schedule: self.can_schedule(),
        }
    }

    /// The live entries.
    fn published() -> Builder<Self> {
        <Self as ContentType>::query().filter(Self::is_live())
    }

    /// Matches the live entries, as [`is_published`](Self::is_published) does.
    #[must_use]
    fn is_live() -> Condition {
        let published_at = Self::published_at_column();

        Self::status_column().eq(Status::Published)
            & (published_at.is_null() | published_at.le(Some(laravel::now().timestamp())))
    }

    /// Matches the entries that [`publication_state`](Self::publication_state) puts in `state`, or
    /// `None` for a state this type's entries are never in.
    #[must_use]
    fn in_state(state: State) -> Option<Condition> {
        match state {
            State::Draft => Some(Self::status_column().eq(Status::Draft)),
            State::Published => Some(Self::is_live()),
            State::Scheduled => Self::SCHEDULABLE.then(|| {
                Self::status_column().eq(Status::Published)
                    & Self::published_at_column().gt(Some(laravel::now().timestamp()))
            }),
        }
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

    // Telling a past time from a future one needs the application's clock.
    #[laravel::test]
    async fn an_unpublished_entry_was_published_when_it_has_a_first_published_time() {
        let unpublished = article(Status::Draft, Some(Timestamp::UNIX_EPOCH));

        crate::testing::create()
            .scope(async || {
                assert!(unpublished.was_published());
                assert!(!unpublished.is_published());
            })
            .await;
    }

    #[test]
    fn a_never_published_entry_was_not_published() {
        assert!(!article(Status::Draft, None).was_published());
    }
}
