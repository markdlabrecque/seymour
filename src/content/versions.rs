//! A version of an entry's edit form, kept with each save. See "History" in
//! `docs/design/field-adapter.md`.

use laravel::model::create;
use serde_json::{Map, Value};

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

/// An entry as one version of it reads today. It is only in memory, and must never be saved.
pub struct Past<M> {
    /// The entry with the version's values in its fields' columns. Its other columns are today's.
    pub entry: M,
    /// Each linked field's value as its `shown` gives it, by field name.
    pub linked: Map<String, Value>,
    /// What the version held that was left out: whatever it named that has been deleted since, and
    /// any field whose value no longer fits it.
    pub gone: Vec<String>,
}

impl<M: ContentType> Fields<M> {
    /// Draws `values`, which a version kept, over `entry`. Nothing is validated, so a version that
    /// a save would refuse today still shows, and nothing is written. A field the version has no
    /// value for is empty, and a value whose field has gone is ignored.
    ///
    /// # Errors
    ///
    /// Fails when a query fails.
    pub async fn past(mut entry: M, mut values: Map<String, Value>) -> laravel::Result<Past<M>> {
        let mut linked = Map::new();
        let mut gone = Vec::new();
        for field in M::fields().iter() {
            let mut value = values
                .remove(field.name())
                .filter(|value| !value.is_null())
                .unwrap_or_else(|| field.initial());
            if field.place(value.clone(), &mut entry).is_ok() {
                gone.extend(field.prune(&mut value).await?);
            } else {
                gone.push(field.label().to_lowercase());
                value = field.initial();
            }
            field
                .place(value.clone(), &mut entry)
                .map_err(|error| laravel::Error::msg(error.message))?;
            if field.is_linked() {
                linked.insert(field.name().to_owned(), field.shown(value).await?);
            }
        }
        Ok(Past { entry, linked, gone })
    }
}
