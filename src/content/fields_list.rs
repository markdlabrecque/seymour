use serde_json::{Map, Value};

use super::ContentType;
use super::field::{AnyField, Columned, Field, Linked, LinkedField};

/// A content type's fields, in the order editors see them.
pub struct Fields<M: ContentType> {
    fields: Vec<Box<dyn AnyField<M>>>,
}

impl<M: ContentType> Fields<M> {
    #[must_use]
    pub fn new() -> Self {
        Self { fields: Vec::new() }
    }

    #[must_use]
    #[expect(
        clippy::should_implement_trait,
        reason = "`add` appends a field, the way the design and Nova-style builders read; it isn't arithmetic"
    )]
    pub fn add(mut self, field: impl Field<M>) -> Self {
        self.fields.push(Box::new(Columned(field)));
        self
    }

    /// Adds a field that lives in other tables, which is saved after the entry's row.
    #[must_use]
    pub fn add_linked(mut self, field: impl LinkedField<M>) -> Self {
        self.fields.push(Box::new(Linked(field)));
        self
    }

    pub fn iter(&self) -> impl Iterator<Item = &dyn AnyField<M>> {
        self.fields.iter().map(Box::as_ref)
    }

    /// Each field's value in `entry` as a public page receives it, keyed by field name.
    ///
    /// Every field is included, so a public page's handler must not use this for a type with a
    /// field visitors shouldn't see.
    ///
    /// # Errors
    ///
    /// Fails when a field's value can't be serialized.
    pub fn public_values(&self, entry: &M) -> serde_json::Result<Map<String, Value>> {
        self.iter()
            .map(|field| Ok((field.name().to_owned(), field.public_value(entry)?)))
            .collect()
    }
}

impl<M: ContentType> Default for Fields<M> {
    fn default() -> Self {
        Self::new()
    }
}
