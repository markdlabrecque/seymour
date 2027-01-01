use std::future::{Future, ready};
use std::pin::Pin;

use laravel::db::{Condition, IntoExpr};
use laravel::model::{Column, CreateBuilder, UpdateBuilder};
use laravel::validation::{Rule, Rules};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::ContentType;
use super::schema::{FieldConfig, FieldSchema};

/// One editable column of a content type: its rules, how its input is cleaned and decoded, and
/// the checks that need the decoded value.
///
/// A field's [`Value`](Self::Value) is the model column's type, so a field can only be built
/// from a column that holds what it decodes.
#[diagnostic::on_unimplemented(
    message = "`{Self}` isn't a field of `{M}`",
    note = "a field's column must belong to the content type whose `fields()` adds it"
)]
pub trait Field<M: ContentType>: Send + Sync + 'static {
    /// The model column's Rust type, such as `String`, `Option<String>` or `RichText`.
    type Value: Serialize + DeserializeOwned + IntoExpr + Clone + Send + Sync + 'static;

    /// The settings the field's admin widget reads. Its [`FieldConfig::KIND`] picks the widget.
    type Config: FieldConfig;

    fn column(&self) -> Column<M, Self::Value>;

    fn label(&self) -> &'static str;

    /// Whether the input must hold a value. The pipeline adds the `required` rule for it.
    fn is_required(&self) -> bool;

    /// Whether the column is an `Option`, so `null` clears it.
    fn is_nullable(&self) -> bool {
        false
    }

    /// Whether the column's value must be unique in its table, which needs a unique index.
    fn is_unique(&self) -> bool {
        false
    }

    /// The value a new entry starts with, and the value a field that isn't required takes when
    /// the input leaves it out.
    fn initial(&self) -> Value;

    /// The widget's settings for a new entry, or for `entry` on the edit form. Everything here
    /// reaches the browser, so never put secrets or other rows in it.
    fn config(&self, entry: Option<&M>) -> Self::Config;

    /// The value the admin form edits, which is the column's own JSON unless a field says otherwise.
    ///
    /// # Errors
    ///
    /// Fails when the value can't be serialized.
    fn admin_value(&self, value: &Self::Value) -> serde_json::Result<Value> {
        serde_json::to_value(value)
    }

    /// The value a public page receives, which is the column's own JSON unless a field formats it.
    ///
    /// # Errors
    ///
    /// Fails when the value can't be serialized.
    fn public_value(&self, value: &Self::Value) -> serde_json::Result<Value> {
        serde_json::to_value(value)
    }

    /// Cleans the submitted value before the rules run, such as trimming or lowercasing.
    fn normalize(&self, _value: &mut Value) {}

    /// Rules on the field's own name, other than `required`. `entry` is `Some` on update.
    fn rules(&self, entry: Option<&M>) -> Vec<Rule>;

    /// Turns the submitted value into the column's value, once the rules have passed.
    ///
    /// # Errors
    ///
    /// Returns a [`FieldError`] when the value doesn't fit the column's type.
    fn decode(&self, value: Value) -> Result<Self::Value, FieldError>;

    /// Checks that need the decoded value or the stored entry, such as a blank document or a
    /// locked slug.
    ///
    /// # Errors
    ///
    /// Returns a [`FieldError`] when the value is not allowed.
    fn check(&self, _value: &Self::Value, _entry: Option<&M>) -> Result<(), FieldError> {
        Ok(())
    }

    /// What `value` means to a reader, used both to compare a live entry with its held edits and
    /// to show them. It must only read, never write.
    ///
    /// # Errors
    ///
    /// Fails when a query fails.
    fn shown(&self, value: Value) -> impl Future<Output = laravel::Result<Value>> + Send {
        ready(Ok(value))
    }

    /// Takes out of a submitted value whatever it names that has been deleted since, and names
    /// each one.
    fn prune(&self, _value: &mut Value) -> impl Future<Output = laravel::Result<Vec<String>>> + Send {
        ready(Ok(Vec::new()))
    }

    /// The entries whose value names media `media`, beside a media field's own column, which
    /// the media's list of entries finds by itself. `None` when the value never names media.
    fn uses_media(&self, _media: u64) -> Option<Condition> {
        None
    }

    /// Whether a submitted `value`, such as a held copy's, names media `media`.
    fn names_media(&self, _value: &Value, _media: u64) -> bool {
        false
    }
}

/// A boxed future, so the object-safe [`AnyField`] can name async work.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// A field whose value lives in rows of other tables, such as the tags linked to an article.
///
/// It has no column, so it can't be written with the entry's row. The pipeline saves it after the
/// row, in the row's transaction, and the edit form loads it for the entry before it draws. A
/// linked field's admin value must come from [`load`](Self::load), never from the entry itself.
pub trait LinkedField<M: ContentType>: Send + Sync + 'static {
    type Config: FieldConfig;

    /// The input's key, such as `tags`. It is not a column of `M`.
    fn name(&self) -> &'static str;

    fn label(&self) -> &'static str;

    /// The value a new entry starts with, and the value the input takes when it leaves the field out.
    fn initial(&self) -> Value;

    /// The widget's settings. Everything here reaches the browser.
    fn config(&self, entry: Option<&M>) -> Self::Config;

    /// Cleans the submitted value before the rules run.
    fn normalize(&self, _value: &mut Value) {}

    fn rules(&self, entry: Option<&M>) -> Vec<Rule>;

    /// Adds rules at paths below the name, such as `image_texts.1.text`, for a value made of parts.
    fn rules_below(&self, rules: Rules, _value: &Value) -> Rules {
        rules
    }

    /// [`Field::shown`] for a linked value.
    ///
    /// # Errors
    ///
    /// Fails when a query fails.
    fn shown(&self, value: Value) -> impl Future<Output = laravel::Result<Value>> + Send {
        ready(Ok(value))
    }

    /// [`Field::prune`] for a linked value.
    fn prune(&self, _value: &mut Value) -> impl Future<Output = laravel::Result<Vec<String>>> + Send {
        ready(Ok(Vec::new()))
    }

    /// The condition for entries that use the media file `media` through this field.
    fn uses_media(&self, _media: u64) -> Option<Condition> {
        None
    }

    /// [`Field::names_media`] for a linked value.
    fn names_media(&self, _value: &Value, _media: u64) -> bool {
        false
    }

    /// Turns the submitted value into the write that saves it, once the rules have passed.
    ///
    /// # Errors
    ///
    /// Returns a [`FieldError`] when the value isn't the field's shape.
    fn decode(&self, value: Value) -> Result<Box<dyn LinkedWrite<M>>, FieldError>;

    /// The admin form's value for each of `entries`, in their order. A field loads them with one
    /// query however many entries there are.
    fn load(&self, entries: &[&M]) -> impl Future<Output = laravel::Result<Vec<Value>>> + Send;
}

/// A decoded linked value, ready to be saved once the entry's row exists.
pub trait LinkedWrite<M: ContentType>: Send + Sync {
    /// Saves the value for `entry`. It runs in the transaction that wrote the row, so an error
    /// undoes the row too.
    fn save<'a>(&'a self, entry: &'a M) -> BoxFuture<'a, laravel::Result<()>>;
}

/// What a field's decoded value becomes: a column of the entry's row, or a write after the row.
pub enum Decoding<M: ContentType> {
    Column(Box<dyn Assignment<M>>),
    Linked(Box<dyn LinkedWrite<M>>),
}

/// A field's message, at the field's name or at a path below it, such as `body.content.0`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldError {
    pub path: Option<String>,
    pub message: String,
}

impl FieldError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            path: None,
            message: message.into(),
        }
    }

    /// The framework's message for a value that doesn't fit the field's type.
    #[must_use]
    pub fn invalid(label: &str) -> Self {
        Self::new(format!("The {} field is invalid.", label.to_lowercase()))
    }

    #[must_use]
    pub fn at(mut self, path: impl Into<String>) -> Self {
        self.path = Some(path.into());
        self
    }
}

/// A field behind a pointer, so one list can hold fields of different value types.
///
/// Every `Field<M>` and [`LinkedField<M>`] becomes one when it is added to [`Fields`](super::Fields). The typed value never leaves the field: `decode` returns it
/// already bound to its column, ready to write.
pub trait AnyField<M: ContentType>: Send + Sync {
    fn name(&self) -> &'static str;
    fn kind(&self) -> &'static str;
    fn label(&self) -> &'static str;
    fn is_required(&self) -> bool;
    fn is_nullable(&self) -> bool;
    fn is_unique(&self) -> bool;
    fn initial(&self) -> Value;
    fn normalize(&self, value: &mut Value);
    fn rules(&self, entry: Option<&M>) -> Vec<Rule>;

    /// What the admin form needs to render the field. `entry` is `Some` on the edit form.
    ///
    /// # Errors
    ///
    /// Fails when the field's settings can't be serialized.
    fn schema(&self, entry: Option<&M>) -> serde_json::Result<FieldSchema<Value>>;

    /// The field's value in `entry`, as the admin form edits it.
    ///
    /// # Errors
    ///
    /// Fails when the value can't be serialized.
    fn admin_value(&self, entry: &M) -> serde_json::Result<Value>;

    /// The field's value in `entry`, as a public page receives it.
    ///
    /// # Errors
    ///
    /// Fails when the value can't be serialized.
    fn public_value(&self, entry: &M) -> serde_json::Result<Value>;

    /// Decodes and checks the value, returning it bound to the field's column.
    ///
    /// # Errors
    ///
    /// Returns the field's [`FieldError`] when decoding or a check fails.
    fn decode(&self, value: Value, entry: Option<&M>) -> Result<Decoding<M>, FieldError>;

    /// Puts an earlier version's value into `entry` in memory, with no rule or check run. A linked
    /// field has no place in the entry, so it only reports whether the value has its shape.
    ///
    /// # Errors
    ///
    /// Returns the field's [`FieldError`] when the value doesn't fit the field.
    fn place(&self, value: Value, entry: &mut M) -> Result<(), FieldError>;

    /// [`Field::prune`] or [`LinkedField::prune`].
    fn prune<'a>(&'a self, value: &'a mut Value) -> BoxFuture<'a, laravel::Result<Vec<String>>>;

    /// [`Field::shown`] or [`LinkedField::shown`].
    fn shown(&self, value: Value) -> BoxFuture<'_, laravel::Result<Value>>;

    /// A linked field's [`LinkedField::rules_below`].
    fn rules_below(&self, rules: Rules, _value: &Value) -> Rules {
        rules
    }

    /// The entries whose field value names media `media`: [`Field::uses_media`] or
    /// [`LinkedField::uses_media`].
    fn uses_media(&self, _media: u64) -> Option<Condition> {
        None
    }

    /// [`Field::names_media`] or [`LinkedField::names_media`].
    fn names_media(&self, _value: &Value, _media: u64) -> bool {
        false
    }

    /// Whether the field is a [`LinkedField`], which has no column.
    fn is_linked(&self) -> bool {
        false
    }

    /// For a linked field, its admin value for each of `entries`, loaded together. A column field
    /// has none: its value is in the entry.
    fn load<'a>(&'a self, _entries: &'a [&'a M]) -> Option<BoxFuture<'a, laravel::Result<Vec<Value>>>> {
        None
    }
}

/// A [`Field`] as an [`AnyField`]. Fields are added with [`Fields::add`](super::Fields::add).
pub(super) struct Columned<F>(pub F);

impl<M: ContentType, F: Field<M>> AnyField<M> for Columned<F> {
    fn name(&self) -> &'static str {
        self.0.column().name()
    }

    fn kind(&self) -> &'static str {
        F::Config::KIND
    }

    fn label(&self) -> &'static str {
        Field::label(&self.0)
    }

    fn is_required(&self) -> bool {
        Field::is_required(&self.0)
    }

    fn is_nullable(&self) -> bool {
        Field::is_nullable(&self.0)
    }

    fn is_unique(&self) -> bool {
        Field::is_unique(&self.0)
    }

    fn initial(&self) -> Value {
        Field::initial(&self.0)
    }

    fn normalize(&self, value: &mut Value) {
        Field::normalize(&self.0, value);
    }

    fn rules(&self, entry: Option<&M>) -> Vec<Rule> {
        Field::rules(&self.0, entry)
    }

    fn schema(&self, entry: Option<&M>) -> serde_json::Result<FieldSchema<Value>> {
        Ok(FieldSchema {
            name: self.0.column().name(),
            kind: F::Config::KIND,
            label: Field::label(&self.0),
            required: Field::is_required(&self.0),
            initial: Field::initial(&self.0),
            config: serde_json::to_value(self.0.config(entry))?,
        })
    }

    fn admin_value(&self, entry: &M) -> serde_json::Result<Value> {
        Field::admin_value(&self.0, self.0.column().get(entry))
    }

    fn public_value(&self, entry: &M) -> serde_json::Result<Value> {
        Field::public_value(&self.0, self.0.column().get(entry))
    }

    fn uses_media(&self, media: u64) -> Option<Condition> {
        Field::uses_media(&self.0, media)
    }

    fn names_media(&self, value: &Value, media: u64) -> bool {
        Field::names_media(&self.0, value, media)
    }

    fn prune<'a>(&'a self, value: &'a mut Value) -> BoxFuture<'a, laravel::Result<Vec<String>>> {
        Box::pin(Field::prune(&self.0, value))
    }

    fn shown(&self, value: Value) -> BoxFuture<'_, laravel::Result<Value>> {
        Box::pin(Field::shown(&self.0, value))
    }

    fn place(&self, value: Value, entry: &mut M) -> Result<(), FieldError> {
        *self.0.column().__get_mut(entry) = Field::decode(&self.0, value)?;
        Ok(())
    }

    fn decode(&self, value: Value, entry: Option<&M>) -> Result<Decoding<M>, FieldError> {
        let value = Field::decode(&self.0, value)?;
        self.0.check(&value, entry)?;

        Ok(Decoding::Column(Box::new(Assigned {
            column: self.0.column(),
            value,
        })))
    }
}

/// A [`LinkedField`] as an [`AnyField`]. Fields are added with [`Fields::add_linked`](super::Fields::add_linked).
pub(super) struct Linked<F>(pub F);

impl<M: ContentType, F: LinkedField<M>> AnyField<M> for Linked<F> {
    fn name(&self) -> &'static str {
        self.0.name()
    }

    fn kind(&self) -> &'static str {
        F::Config::KIND
    }

    fn label(&self) -> &'static str {
        self.0.label()
    }

    fn is_required(&self) -> bool {
        false
    }

    fn is_nullable(&self) -> bool {
        false
    }

    fn is_unique(&self) -> bool {
        false
    }

    fn initial(&self) -> Value {
        self.0.initial()
    }

    fn normalize(&self, value: &mut Value) {
        self.0.normalize(value);
    }

    fn rules(&self, entry: Option<&M>) -> Vec<Rule> {
        self.0.rules(entry)
    }

    fn schema(&self, entry: Option<&M>) -> serde_json::Result<FieldSchema<Value>> {
        Ok(FieldSchema {
            name: self.0.name(),
            kind: F::Config::KIND,
            label: self.0.label(),
            required: false,
            initial: self.0.initial(),
            config: serde_json::to_value(self.0.config(entry))?,
        })
    }

    /// The initial value: the entry doesn't hold the field's value, [`load`](AnyField::load) does.
    fn admin_value(&self, _entry: &M) -> serde_json::Result<Value> {
        Ok(self.0.initial())
    }

    /// Nothing, so that [`Fields::public_values`](super::Fields::public_values) shows no links the
    /// public handler didn't choose to load.
    fn public_value(&self, _entry: &M) -> serde_json::Result<Value> {
        Ok(Value::Null)
    }

    fn place(&self, value: Value, _entry: &mut M) -> Result<(), FieldError> {
        self.0.decode(value).map(drop)
    }

    fn decode(&self, value: Value, _entry: Option<&M>) -> Result<Decoding<M>, FieldError> {
        self.0.decode(value).map(Decoding::Linked)
    }

    fn rules_below(&self, rules: Rules, value: &Value) -> Rules {
        self.0.rules_below(rules, value)
    }

    fn uses_media(&self, media: u64) -> Option<Condition> {
        self.0.uses_media(media)
    }

    fn names_media(&self, value: &Value, media: u64) -> bool {
        self.0.names_media(value, media)
    }

    fn prune<'a>(&'a self, value: &'a mut Value) -> BoxFuture<'a, laravel::Result<Vec<String>>> {
        Box::pin(self.0.prune(value))
    }

    fn shown(&self, value: Value) -> BoxFuture<'_, laravel::Result<Value>> {
        Box::pin(self.0.shown(value))
    }

    fn is_linked(&self) -> bool {
        true
    }

    fn load<'a>(&'a self, entries: &'a [&'a M]) -> Option<BoxFuture<'a, laravel::Result<Vec<Value>>>> {
        Some(Box::pin(self.0.load(entries)))
    }
}

/// A decoded value bound to its column, which writes itself into a create or an update.
pub trait Assignment<M: ContentType>: Send {
    fn create(self: Box<Self>, builder: CreateBuilder<M>) -> CreateBuilder<M>;
    fn update(self: Box<Self>, builder: UpdateBuilder<'_, M>) -> UpdateBuilder<'_, M>;
}

struct Assigned<M, V> {
    column: Column<M, V>,
    value: V,
}

impl<M, V> Assignment<M> for Assigned<M, V>
where
    M: ContentType,
    V: IntoExpr + Clone + Send + Sync + 'static,
{
    fn create(self: Box<Self>, builder: CreateBuilder<M>) -> CreateBuilder<M> {
        builder.set(self.column, self.value)
    }

    fn update(self: Box<Self>, builder: UpdateBuilder<'_, M>) -> UpdateBuilder<'_, M> {
        builder.set(self.column, self.value)
    }
}
