//! A version of an entry's edit form, kept with each save. See "History" in
//! `docs/design/field-adapter.md`.

use laravel::model::create;
use laravel::time::Timestamp;
use laravel::validation::InvalidInput;
use serde_json::{Map, Value};

use super::fields_list::Fields;
use super::{ContentType, Publishable};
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

/// What a restore did beside bringing the version back.
pub struct Restored {
    /// What the version named that has been deleted since, and so was left out.
    pub gone: Vec<String>,
    /// The version's web address, when it is taken or reserved now, so the entry kept its own.
    pub kept_address: Option<String>,
    /// Whether it was held, because the entry is live.
    pub held: bool,
}

impl<M: Publishable> Fields<M> {
    /// Saves version `id` of `entry` again as a new version for `user_id`: held on a live entry,
    /// saved straight on any other. It is laid over the form as it is now, so a field added since
    /// keeps its value, and what was deleted since is left out. An entry that has been live keeps
    /// its address, and so does one whose old address is taken or reserved now.
    ///
    /// # Errors
    ///
    /// As [`save`](Self::save) when today's checks refuse the values, and not found when `entry`
    /// has no version `id`.
    pub async fn restore(entry: &mut M, id: u64, seen: Timestamp, user_id: u64) -> laravel::Result<Restored> {
        let version = EntryVersion::of::<M>(*M::META.key.get(entry))
            .filter(EntryVersion::id.eq(id))
            .first_or_fail()
            .await?;
        let current = Self::with_held(entry).await?.values;
        let mut input = current.clone();
        let mut gone = Vec::new();
        let fields = M::fields();
        for field in fields.iter() {
            let Some(mut value) = version.values.get(field.name()).cloned() else {
                continue;
            };
            gone.extend(field.prune(&mut value).await?);
            input.insert(field.name().to_owned(), value);
        }

        let mut kept_address = None;
        let locked = entry.was_published() || entry.is_published();
        for field in fields.iter().filter(|field| field.kind() == "slug") {
            let name = field.name();
            let now = current.get(name).cloned().unwrap_or(Value::Null);
            if input.get(name) == Some(&now) {
                continue;
            }
            if !locked {
                if !slug_refused(Self::validate(input.clone(), Some(entry)).await, name) {
                    continue;
                }
                kept_address = input.get(name).and_then(Value::as_str).map(str::to_owned);
            }
            input.insert(name.to_owned(), now);
        }

        let held = entry.is_published();
        if held {
            Self::keep(input, entry, seen, user_id).await?;
        } else {
            let saver = Saver {
                user_id,
                kind: VersionKind::Saved,
            };
            Self::save(input, entry, seen, Some(&saver)).await?;
        }
        Ok(Restored {
            gone,
            kept_address,
            held,
        })
    }
}

fn slug_refused<T>(validated: laravel::Result<T>, name: &str) -> bool {
    validated.is_err_and(|error| {
        error
            .downcast_ref::<InvalidInput>()
            .is_some_and(|invalid| invalid.errors().contains_key(name))
    })
}
