use laravel::db;
use laravel::time::Timestamp;
use laravel::validation::{InvalidInput, Rule, Rules, ValidationError, invalid};
use serde_json::{Map, Value};

use super::ContentType;
use super::field::{Assignment, Decoding, LinkedWrite};
use super::fields_list::Fields;

impl<M: ContentType> Fields<M> {
    /// Validates `input` and inserts it as a new entry.
    ///
    /// # Errors
    ///
    /// Returns the field errors as a validation failure, also when another save takes a unique
    /// value first, or the error of a failed write.
    pub async fn store(input: Map<String, Value>) -> laravel::Result<M> {
        let written = Self::validate(input.clone(), None).await?.create().await;
        match written {
            Err(error) if db::is_unique_violation(&error) => Err(Self::lost_race(input, None, error).await),
            written => written,
        }
    }

    /// Validates `input` and writes it over `entry`, which the editor's form loaded when it was
    /// last changed at `seen`.
    ///
    /// # Errors
    ///
    /// As [`store`](Self::store), and a validation failure on `updated_at` when the entry has
    /// changed since `seen`.
    pub async fn save(input: Map<String, Value>, entry: &mut M, seen: Timestamp) -> laravel::Result<()> {
        let decoded = Self::validate(input.clone(), Some(entry)).await?;
        match decoded.update(entry, seen).await {
            Err(error) if db::is_unique_violation(&error) => {
                // `entry` may hold the refused values, which would pass as already its own.
                let stored = M::query().find_or_fail(M::META.key.get(entry).clone()).await?;
                Err(Self::lost_race(input, Some(&stored), error).await)
            }
            written => written,
        }
    }

    /// The error for a write that a unique index refused: another save took the value between
    /// the check and the write. That save has committed, so checking again names the field.
    async fn lost_race(input: Map<String, Value>, entry: Option<&M>, error: laravel::Error) -> laravel::Error {
        match Self::validate(input, entry).await {
            Err(invalid) => invalid,
            Ok(_) => error,
        }
    }

    /// Cleans, validates, decodes and checks a submitted entry against `M`'s fields.
    ///
    /// Only the keys that `M::fields()` names are read. `entry` is the stored entry on update.
    /// Every field reports its errors at once, under its name or a path below it.
    ///
    /// # Errors
    ///
    /// Returns the field errors as a validation failure, or the error of a rule that couldn't run,
    /// such as a `unique` check while the database is down.
    pub async fn validate(mut input: Map<String, Value>, entry: Option<&M>) -> laravel::Result<Decoded<M>> {
        let fields = M::fields();
        fields.normalize(&mut input);

        let mut errors = match fields.rules(entry, &input).validate(&input).await {
            Ok(()) => InvalidInput::new(),
            Err(ValidationError::Invalid(errors)) => errors,
            Err(ValidationError::Failed(error)) => return Err(error),
        };

        let mut assignments = Vec::new();
        let mut links = Vec::new();
        for field in fields.iter() {
            let name = field.name();
            if has_error(&errors, name) {
                continue;
            }

            let value = input.remove(name).unwrap_or(Value::Null);
            match field.decode(value, entry) {
                Ok(Decoding::Column(assignment)) => assignments.push(assignment),
                Ok(Decoding::Linked(link)) => links.push(link),
                Err(error) => {
                    let path = error
                        .path
                        .map_or_else(|| name.to_owned(), |path| format!("{name}.{path}"));
                    errors.add(path, error.message);
                }
            }
        }

        if !errors.is_empty() {
            return Err(errors.into());
        }

        Ok(Decoded { assignments, links })
    }

    fn normalize(&self, input: &mut Map<String, Value>) {
        for field in self.iter() {
            if !field.is_required() {
                input.entry(field.name()).or_insert_with(|| field.initial());
            }
            if let Some(value) = input.get_mut(field.name()) {
                field.normalize(value);
            }
        }
    }

    /// Each linked field's stored value for `entry`, in field order.
    async fn linked_values(&self, entry: &M) -> laravel::Result<Vec<Value>> {
        let mut values = Vec::new();
        for field in self.iter() {
            if let Some(loading) = field.load(&[entry]) {
                values.extend(loading.await?);
            }
        }
        Ok(values)
    }

    fn rules(&self, entry: Option<&M>, input: &Map<String, Value>) -> Rules {
        self.iter().fold(Rules::new(), |rules, field| {
            let name = field.name();
            let presence = field.is_required().then(Rule::required);
            let rules = rules
                .field(name, presence.into_iter().chain(field.rules(entry)).collect::<Vec<_>>())
                .label(name, field.label().to_lowercase());
            let rules = match input.get(name) {
                Some(value) => field.rules_below(rules, value),
                None => rules,
            };

            if field.is_nullable() {
                rules.nullable(name)
            } else {
                rules
            }
        })
    }
}

/// A submitted entry that passed every field, ready to write.
#[must_use = "a decoded entry does nothing until it's written"]
pub struct Decoded<M: ContentType> {
    assignments: Vec<Box<dyn Assignment<M>>>,
    links: Vec<Box<dyn LinkedWrite<M>>>,
}

impl<M: ContentType> Decoded<M> {
    /// Inserts the row, then saves the linked fields.
    ///
    /// # Errors
    ///
    /// Fails when the insert or a linked field's save fails. With linked fields, nothing is kept.
    pub async fn create(self) -> laravel::Result<M> {
        let Self { assignments, links } = self;
        let builder = assignments
            .into_iter()
            .fold(laravel::model::CreateBuilder::new(), |builder, assignment| {
                assignment.create(builder)
            });
        if links.is_empty() {
            return builder.await;
        }

        db::transaction(async |_| {
            let entry = builder.await?;
            save_links(&links, &entry).await?;
            Ok(entry)
        })
        .await
    }

    /// Updates `entry`'s row, then saves the linked fields, unless the row changed after `seen`.
    ///
    /// The row stays locked from that check until the write, so two saves from the same copy
    /// can't both pass it. `updated_at` moves when a column or a linked value changed, and stays
    /// when nothing did.
    ///
    /// # Errors
    ///
    /// Fails when the row changed after `seen`, or when the update or a linked field's save
    /// fails. The row then keeps its old values, though `entry` may hold the new ones in memory.
    pub async fn update(self, entry: &mut M, seen: Timestamp) -> laravel::Result<()> {
        let Self { assignments, links } = self;

        db::transaction(async |_| {
            let key = M::META.key.get(entry).clone();
            *entry = <M as ContentType>::query().lock_for_update().find_or_fail(key).await?;
            let edited_at = entry.updated_at();
            if edited_at != seen {
                invalid!(updated_at => "Someone saved this entry after you opened it.");
            }

            let fields = M::fields();
            let linked = if links.is_empty() {
                Vec::new()
            } else {
                fields.linked_values(&*entry).await?
            };

            assignments
                .into_iter()
                .fold(
                    laravel::model::UpdateBuilder::new(&mut *entry),
                    |builder, assignment| assignment.update(builder),
                )
                .await?;
            save_links(&links, &*entry).await?;

            // The framework moves `updated_at` only when a column of the row changed.
            if !links.is_empty() && entry.updated_at() == edited_at && fields.linked_values(&*entry).await? != linked {
                laravel::model::UpdateBuilder::new(&mut *entry)
                    .set(M::updated_at_column(), laravel::now())
                    .await?;
            }
            Ok(())
        })
        .await
    }
}

async fn save_links<M: ContentType>(links: &[Box<dyn LinkedWrite<M>>], entry: &M) -> laravel::Result<()> {
    for link in links {
        link.save(entry).await?;
    }
    Ok(())
}

fn has_error(errors: &InvalidInput, name: &str) -> bool {
    errors
        .errors()
        .keys()
        .any(|key| key == name || key.strip_prefix(name).is_some_and(|rest| rest.starts_with('.')))
}
