//! A version of an entry's edit form, kept with each save. See "History" in
//! `docs/design/field-adapter.md`.

use laravel::model::create;
use serde_json::Value;

use super::ContentType;
use super::fields_list::Fields;
use crate::models::{EntryVersion, VersionKind};

/// Who saved, and what kind of save it was.
pub struct Saver {
    pub user_id: u64,
    pub kind: VersionKind,
}

/// Keeps what `entry`'s edit form shows now, held values over its own. It has to run in the
/// transaction that wrote the save, so that neither is kept without the other.
///
/// # Errors
///
/// Fails when a query fails or a value can't be serialized.
pub async fn record<M: ContentType>(entry: &M, saver: &Saver) -> laravel::Result<()> {
    if !M::KEEPS_VERSIONS {
        return Ok(());
    }
    let values = Fields::<M>::with_held(entry).await?.values;
    create!(EntryVersion {
        entry_type: M::META.table.to_owned(),
        entry_id: *M::META.key.get(entry),
        user_id: Some(saver.user_id),
        kind: saver.kind,
        values: Value::Object(values),
        created_at: laravel::now().timestamp(),
    })
    .await?;
    Ok(())
}
