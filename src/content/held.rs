//! Edits to a live entry that are kept aside until an editor publishes or discards them.

use laravel::db;
use laravel::model::{create, update};
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::{Map, Value};

use super::fields_list::Fields;
use super::versions::{self, Saver};
use super::{AnyField, ContentType};
use crate::models::{HeldEdit, PreviewLink, VersionKind};

/// What a form opened on `entry` now is a copy of: the last change to the entry or to its held
/// copy. Every write to either names it, so an older form is refused.
///
/// # Errors
///
/// Fails when the query for the held copy fails.
pub async fn version<M: ContentType>(entry: &M) -> laravel::Result<Timestamp> {
    let held = HeldEdit::of::<M>(*M::META.key.get(entry)).first().await?;
    Ok(newest(entry, held.as_ref()))
}

/// Locks `entry`'s row, reading it again, and its held copy, then refuses a form opened before the
/// last change to either. The row's lock is what makes writes to one entry take turns, so this has
/// to run in the transaction that writes.
pub(super) async fn lock_as_seen<M: ContentType>(entry: &mut M, seen: Timestamp) -> laravel::Result<Option<HeldEdit>> {
    let key = *M::META.key.get(entry);
    *entry = <M as ContentType>::query().lock_for_update().find_or_fail(key).await?;
    let held = HeldEdit::of::<M>(key).lock_for_update().first().await?;
    if newest(entry, held.as_ref()) != seen {
        invalid!(updated_at => "Someone saved this entry after you opened it.");
    }
    Ok(held)
}

/// What a form value means, so that empty and missing compare equal.
async fn shown<M: ContentType>(field: &dyn AnyField<M>, value: Option<&Value>) -> laravel::Result<Value> {
    let mut value = value
        .filter(|value| !value.is_null())
        .cloned()
        .unwrap_or_else(|| field.initial());
    field.normalize(&mut value);
    let value = field.shown(value).await?;
    let empty = match &value {
        Value::String(text) => text.is_empty(),
        Value::Array(items) => items.is_empty(),
        Value::Object(map) => map.is_empty(),
        _ => false,
    };
    Ok(if empty { Value::Null } else { value })
}

fn newest<M: ContentType>(entry: &M, held: Option<&HeldEdit>) -> Timestamp {
    held.map_or_else(|| entry.updated_at(), |held| held.updated_at.max(entry.updated_at()))
}

/// The edit form's values with the held copy laid over them.
pub struct Overlay {
    pub values: Map<String, Value>,
    /// What the held copy named that has been deleted since, and so was left out.
    pub gone: Vec<String>,
    pub held: Option<HeldEdit>,
}

/// A field whose meaning publishing the held copy would change.
#[derive(Debug, Serialize)]
pub struct Change {
    pub name: &'static str,
    pub label: &'static str,
    pub kind: &'static str,
    pub live: Value,
    pub held: Value,
}

/// What publishing an entry's held copy would change, field by field in form order.
pub struct Changes {
    pub changes: Vec<Change>,
    /// What the held copy named that has been deleted since, and so was left out.
    pub gone: Vec<String>,
}

impl<M: ContentType> Fields<M> {
    /// What publishing `entry`'s held copy would change, or `None` when it has none. The held
    /// values are not validated, so a copy that no longer passes still shows. Nothing is written.
    ///
    /// # Errors
    ///
    /// Fails when a query fails or a value can't be serialized.
    pub async fn changes(entry: &M) -> laravel::Result<Option<Changes>> {
        let fields = M::fields();
        let live = fields.entry(entry).await?.values;
        let overlay = Self::overlay(entry, live.clone()).await?;
        if overlay.held.is_none() {
            return Ok(None);
        }
        let mut changes = Vec::new();
        for field in fields.iter() {
            let before = shown(field, live.get(field.name())).await?;
            let after = shown(field, overlay.values.get(field.name())).await?;
            if before != after {
                changes.push(Change {
                    name: field.name(),
                    label: field.label(),
                    kind: field.kind(),
                    live: before,
                    held: after,
                });
            }
        }
        Ok(Some(Changes {
            changes,
            gone: overlay.gone,
        }))
    }

    /// Validates `input` as [`save`](Self::save) does, then holds it for `entry` in place of any
    /// earlier copy, and keeps a version of the form for `user_id`. The entry and everything that hangs
    /// off it stay as they are.
    ///
    /// # Errors
    ///
    /// As [`save`](Self::save).
    pub async fn keep(
        mut input: Map<String, Value>,
        entry: &mut M,
        seen: Timestamp,
        user_id: u64,
    ) -> laravel::Result<()> {
        drop(Self::validate(input.clone(), Some(entry)).await?);
        let fields = M::fields();
        fields.normalize(&mut input);
        input.retain(|name, _| fields.iter().any(|field| field.name() == name));
        let values = Value::Object(input);

        db::transaction(async |_| {
            let now: Timestamp = laravel::now().into();
            match lock_as_seen(entry, seen).await? {
                Some(mut held) => {
                    update!(held {
                        values: values,
                        user_id: Some(user_id),
                        updated_at: now
                    })
                    .await?;
                }
                None => {
                    create!(HeldEdit {
                        entry_type: M::META.table.to_owned(),
                        entry_id: *M::META.key.get(entry),
                        user_id: Some(user_id),
                        values: values,
                        created_at: now,
                        updated_at: now,
                    })
                    .await?;
                }
            }
            versions::record(
                &*entry,
                &Saver {
                    user_id,
                    kind: VersionKind::Held,
                },
            )
            .await?;
            Ok(())
        })
        .await
    }

    /// Throws away `entry`'s held copy, if it has one, and ends the links that preview it.
    ///
    /// # Errors
    ///
    /// A validation failure on `updated_at` when the entry or its held copy has changed since
    /// `seen`, or the error of a failed query.
    pub async fn discard(entry: &mut M, seen: Timestamp) -> laravel::Result<()> {
        db::transaction(async |_| {
            if let Some(held) = lock_as_seen(entry, seen).await? {
                let held_id = held.id;
                held.delete().await?;
                PreviewLink::query()
                    .filter(PreviewLink::held_edit_id.eq(Some(held_id)))
                    .delete()
                    .await?;
            }
            Ok(())
        })
        .await
    }

    /// What the edit form of `entry` would hold with its held edits.
    ///
    /// # Errors
    ///
    /// Fails when a query fails or a value can't be serialized.
    pub async fn with_held(entry: &M) -> laravel::Result<Overlay> {
        Self::overlay(entry, M::fields().entry(entry).await?.values).await
    }

    /// Lays `entry`'s held copy, if it has one, over `values`, the form's values for the entry.
    ///
    /// # Errors
    ///
    /// Fails when a query fails or a value can't be serialized.
    pub async fn overlay(entry: &M, mut values: Map<String, Value>) -> laravel::Result<Overlay> {
        let mut gone = Vec::new();
        let held = HeldEdit::of::<M>(*M::META.key.get(entry)).first().await?;
        if let Some(held) = &held {
            for field in M::fields().iter() {
                let Some(mut value) = held.values.get(field.name()).cloned() else {
                    continue;
                };
                gone.extend(field.prune(&mut value).await?);
                values.insert(field.name().to_owned(), value);
            }
        }
        Ok(Overlay { values, gone, held })
    }
}
