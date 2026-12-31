use laravel::Enum;
use laravel::db::Builder;
use laravel::model::{Model, model};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// What kind of save kept a version.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum VersionKind {
    /// Created, saved as a draft or scheduled entry, or held edits saved into the draft.
    Saved,
    /// Edits to a live entry, held until they are published.
    Held,
    Published,
}

/// The edit form of an article or page as it stood right after one save. Nothing replaces or
/// prunes it.
#[model]
pub struct EntryVersion {
    pub id: u64,
    pub entry_type: String,
    pub entry_id: u64,
    /// Who saved; their current name is the one to show.
    pub user_id: Option<u64>,
    pub kind: VersionKind,
    /// The form's values by field name, rows and tags included.
    pub values: Value,
    pub created_at: Timestamp,
}

impl EntryVersion {
    /// The versions of the `M` with this key, oldest first.
    pub fn of<M: Model>(entry_id: u64) -> Builder<Self> {
        Self::query()
            .filter(Self::entry_type.eq(M::META.table.to_owned()))
            .filter(Self::entry_id.eq(entry_id))
            .order_by(Self::id.asc())
    }
}
