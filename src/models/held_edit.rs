use laravel::db::Builder;
use laravel::model::{Model, model};
use laravel::time::Timestamp;
use serde_json::Value;

/// The one copy of a live entry's form that is waiting to be published. Saving it again replaces
/// it; [`EntryVersion`](super::EntryVersion) keeps each save.
#[model]
pub struct HeldEdit {
    pub id: u64,
    pub entry_type: String,
    pub entry_id: u64,
    /// Who saved it last.
    pub user_id: Option<u64>,
    /// The form's values by field name, rows and tags included.
    pub values: Value,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl HeldEdit {
    /// The held copy of the `M` with this key, of which there is at most one.
    pub fn of<M: Model>(entry_id: u64) -> Builder<Self> {
        Self::query()
            .filter(Self::entry_type.eq(M::META.table.to_owned()))
            .filter(Self::entry_id.eq(entry_id))
    }
}
