use super::ContentType;
use super::field::{AnyField, Field};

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
        self.fields.push(Box::new(field));
        self
    }

    pub fn iter(&self) -> impl Iterator<Item = &dyn AnyField<M>> {
        self.fields.iter().map(Box::as_ref)
    }
}

impl<M: ContentType> Default for Fields<M> {
    fn default() -> Self {
        Self::new()
    }
}
