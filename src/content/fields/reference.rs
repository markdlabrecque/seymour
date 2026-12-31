use std::collections::HashMap;
use std::marker::PhantomData;

use laravel::db::col;
use laravel::model::{Column, Model};
use laravel::validation::{DatabaseRules, Rule};
use serde::Serialize;
use serde_json::{Value, json};

use crate::content::{ContentType, Field, FieldConfig, FieldError, Publishable, State};

/// A content type that a [`Reference`] can point at.
pub trait Referenceable: ContentType + Model<Key = u64> {}

/// Where entries of type `T` are searched by title, as `admin::entry_options` registers it.
#[must_use]
pub fn options_url<T: ContentType>() -> String {
    format!("/admin/{}/options", T::ADMIN_PATH)
}

/// An optional link to another entry, stored as its key in a foreign key column.
///
/// The target type needs its options route, `admin::entry_options::routes::<T>`, which the
/// widget searches.
pub struct Reference<M, T> {
    column: Column<M, Option<u64>>,
    label: &'static str,
    target: PhantomData<fn() -> T>,
}

impl<M, T: Referenceable> Reference<M, T> {
    #[must_use]
    pub fn new(column: Column<M, Option<u64>>, label: &'static str) -> Self {
        Self {
            column,
            label,
            target: PhantomData,
        }
    }
}

/// The `reference` widget's settings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ReferenceConfig {
    pub options_url: String,
    /// The entry being edited, when it is of the target's type and so can't be picked.
    #[cfg_attr(test, ts(type = "number | null"))]
    pub excluded_id: Option<u64>,
}

impl FieldConfig for ReferenceConfig {
    const KIND: &'static str = "reference";
}

impl<M, T> Reference<M, T>
where
    M: ContentType + Model<Key = u64>,
    T: Referenceable,
{
    fn own_key(entry: Option<&M>) -> Option<u64> {
        entry
            .filter(|_| M::META.table == T::META.table)
            .map(|entry| *M::META.key.get(entry))
    }
}

impl<M, T> Field<M> for Reference<M, T>
where
    M: ContentType + Model<Key = u64>,
    T: Referenceable,
{
    type Value = Option<u64>;
    type Config = ReferenceConfig;

    fn column(&self) -> Column<M, Option<u64>> {
        self.column
    }

    fn label(&self) -> &'static str {
        self.label
    }

    fn is_required(&self) -> bool {
        false
    }

    fn is_nullable(&self) -> bool {
        true
    }

    fn initial(&self) -> Value {
        Value::Null
    }

    fn config(&self, entry: Option<&M>) -> ReferenceConfig {
        ReferenceConfig {
            options_url: options_url::<T>(),
            excluded_id: Self::own_key(entry),
        }
    }

    /// Nothing, so that [`Fields::public_values`](crate::content::Fields::public_values) never
    /// names an unpublished target. Public handlers call [`published_targets`] instead.
    fn public_value(&self, _value: &Option<u64>) -> serde_json::Result<Value> {
        Ok(Value::Null)
    }

    fn rules(&self, _entry: Option<&M>) -> Vec<Rule> {
        vec![Rule::exists_in::<u64>(T::META.table, T::META.key.name()).into()]
    }

    fn decode(&self, value: Value) -> Result<Option<u64>, FieldError> {
        serde_json::from_value(value).map_err(|_| FieldError::invalid(self.label))
    }

    /// The target's title, and whether it is published.
    async fn shown(&self, value: Value) -> laravel::Result<Value> {
        let Some(id) = value.as_u64() else {
            return Ok(Value::Null);
        };
        let target = <T as ContentType>::query()
            .filter(col(T::META.key.name()).eq(id))
            .first()
            .await?;
        Ok(target.map_or(Value::Null, |target| {
            let published = target
                .publication()
                .is_none_or(|publication| publication.status == State::Published);
            json!({ "title": target.title(), "published": published })
        }))
    }

    async fn prune(&self, value: &mut Value) -> laravel::Result<Vec<String>> {
        let Some(id) = value.as_u64() else {
            return Ok(Vec::new());
        };
        let target = <T as ContentType>::query().filter(col(T::META.key.name()).eq(id));
        if target.count().await? > 0 {
            return Ok(Vec::new());
        }
        *value = Value::Null;
        Ok(vec![self.label.to_lowercase()])
    }

    fn check(&self, value: &Option<u64>, entry: Option<&M>) -> Result<(), FieldError> {
        match Self::own_key(entry) {
            Some(key) if *value == Some(key) => Err(FieldError::new(format!(
                "Choose a different {}, not this one.",
                T::LABEL.to_lowercase()
            ))),
            _ => Ok(()),
        }
    }
}

/// A referenced entry as a public page links to it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Link {
    pub title: String,
    pub url: String,
}

/// The link for each entry's reference in `column`, in the entries' order, with one query for the
/// whole slice. Only published targets get one.
///
/// # Errors
///
/// Fails when the query for the targets fails.
pub async fn published_targets<M, T>(
    entries: &[M],
    column: Column<M, Option<u64>>,
) -> laravel::Result<Vec<Option<Link>>>
where
    M: Model,
    T: Referenceable + Publishable,
{
    let ids: Vec<u64> = entries.iter().filter_map(|entry| *column.get(entry)).collect();

    let mut links = HashMap::new();
    if !ids.is_empty() {
        for target in T::published().filter(col(T::META.key.name()).is_in(ids)).get().await? {
            if let Some(url) = target.public_url() {
                let title = target.title().to_owned();
                links.insert(*T::META.key.get(&target), Link { title, url });
            }
        }
    }

    Ok(entries
        .iter()
        .map(|entry| column.get(entry).and_then(|id| links.get(&id).cloned()))
        .collect())
}
