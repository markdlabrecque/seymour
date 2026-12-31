use std::marker::PhantomData;

use laravel::db::{self, IntoExpr, col};
use laravel::model::{Column, Model};
use laravel::validation::{self, Rule, RuleError, ValidationRule};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::content::{ContentType, Field, FieldConfig, FieldError};
use crate::support::escape_like;

/// A line or block of plain text, stored in a `String` column, or an `Option<String>` column
/// with [`Text::optional`].
pub struct Text<M, V> {
    column: Column<M, V>,
    label: &'static str,
    max_length: Option<usize>,
    multiline: bool,
    unique_ignoring_case: bool,
}

impl<M, V: TextColumn> Text<M, V> {
    /// A text field that must not be blank.
    #[must_use]
    pub fn new(column: Column<M, V>, label: &'static str) -> Self
    where
        V: RequiredText,
    {
        Self {
            column,
            label,
            max_length: None,
            multiline: false,
            unique_ignoring_case: false,
        }
    }

    /// A text field that may be left blank, which stores `None`.
    #[must_use]
    pub fn optional(column: Column<M, V>, label: &'static str) -> Self
    where
        V: OptionalText,
    {
        Self {
            column,
            label,
            max_length: None,
            multiline: false,
            unique_ignoring_case: false,
        }
    }

    #[must_use]
    pub fn max_length(mut self, max: usize) -> Self {
        self.max_length = Some(max);
        self
    }

    /// Edits the value in a box of several lines rather than one.
    #[must_use]
    pub fn multiline(mut self) -> Self {
        self.multiline = true;
        self
    }

    /// Rejects a value that another row has, however its capitals differ. The table needs a unique
    /// index on `lower(column)`, so a race between two saves can't slip a duplicate through.
    #[must_use]
    pub fn unique_ignoring_case(mut self) -> Self {
        self.unique_ignoring_case = true;
        self
    }
}

/// The `text` widget's settings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct TextConfig {
    pub max_length: Option<usize>,
    pub multiline: bool,
}

impl FieldConfig for TextConfig {
    const KIND: &'static str = "text";
}

impl<M: ContentType, V: TextColumn> Field<M> for Text<M, V> {
    type Value = V;
    type Config = TextConfig;

    fn column(&self) -> Column<M, V> {
        self.column
    }

    fn label(&self) -> &'static str {
        self.label
    }

    fn is_required(&self) -> bool {
        !V::OPTIONAL
    }

    fn is_nullable(&self) -> bool {
        V::OPTIONAL
    }

    fn initial(&self) -> Value {
        if V::OPTIONAL { Value::Null } else { Value::from("") }
    }

    fn config(&self, _entry: Option<&M>) -> TextConfig {
        TextConfig {
            max_length: self.max_length,
            multiline: self.multiline,
        }
    }

    fn normalize(&self, value: &mut Value) {
        trim(value);
    }

    fn rules(&self, entry: Option<&M>) -> Vec<Rule> {
        let mut rules = vec![Rule::string()];
        rules.extend(self.max_length.map(Rule::max_length));
        if self.unique_ignoring_case {
            rules.push(Rule::custom(UniqueIgnoringCase::<M, V> {
                column: self.column.name(),
                ignored: entry.map(own_key),
                content_type: PhantomData,
                value: PhantomData,
            }));
        }
        rules
    }

    fn decode(&self, value: Value) -> Result<V, FieldError> {
        V::from_input(value).ok_or_else(|| FieldError::invalid(self.label))
    }
}

/// Fails when another row's column holds the value, ignoring capitals. `ignored` is the key of the
/// entry being edited, which may keep its own value.
struct UniqueIgnoringCase<M, V> {
    column: &'static str,
    ignored: Option<db::Value<'static>>,
    content_type: PhantomData<fn() -> M>,
    value: PhantomData<fn() -> V>,
}

impl<M: ContentType, V> ValidationRule for UniqueIgnoringCase<M, V> {
    async fn validate(&self, field: &validation::Field<'_>) -> Result<(), RuleError> {
        let Some(text) = field.value.and_then(|value| value.as_str()) else {
            return Ok(());
        };

        // A fully escaped `like` is an exact match that PostgreSQL compares without regard to case.
        let pattern = escape_like(text);
        let mut taken = M::query().filter(col(self.column).like(pattern));
        if let Some(key) = &self.ignored {
            taken = taken.filter(col(M::META.key.name()).ne(key.clone()));
        }

        if taken.exists().await? {
            return Err(field.reject("The :attribute has already been taken."));
        }
        Ok(())
    }
}

fn own_key<M: Model>(entry: &M) -> db::Value<'static> {
    let key = M::META.key.name();

    M::META
        .columns
        .iter()
        .find(|column| column.name == key)
        .map_or(db::Value::UnsignedInteger(None), |column| {
            (column.value)(entry).into_owned()
        })
}

/// A column type that [`Text`] can write: `String`, or `Option<String>` for an optional field.
#[diagnostic::on_unimplemented(
    message = "a Text field can't take a column of type `{Self}`",
    label = "this column's type isn't `String` or `Option<String>`",
    note = "Text stores plain text; use another field type for this column"
)]
pub trait TextColumn: Serialize + DeserializeOwned + IntoExpr + Clone + Send + Sync + 'static {
    const OPTIONAL: bool;

    /// The column's value for a submitted string, or `None` when the value isn't text.
    fn from_input(value: Value) -> Option<Self>;
}

impl TextColumn for String {
    const OPTIONAL: bool = false;

    fn from_input(value: Value) -> Option<Self> {
        match value {
            Value::String(text) => Some(text),
            _ => None,
        }
    }
}

impl TextColumn for Option<String> {
    const OPTIONAL: bool = true;

    fn from_input(value: Value) -> Option<Self> {
        match value {
            Value::Null => Some(None),
            Value::String(text) => Some((!text.is_empty()).then_some(text)),
            _ => None,
        }
    }
}

/// A column type for [`Text::new`], which requires a value.
#[diagnostic::on_unimplemented(
    message = "a Text field can't take a column of type `{Self}`",
    label = "`Text::new` needs a `String` column",
    note = "for an `Option<String>` column, use `Text::optional`, which stores `None` for a blank value"
)]
pub trait RequiredText: TextColumn {}

impl RequiredText for String {}

/// A column type for [`Text::optional`], which stores `None` for a blank value.
#[diagnostic::on_unimplemented(
    message = "an optional Text field can't take a column of type `{Self}`",
    label = "`Text::optional` needs an `Option<String>` column",
    note = "for a `String` column, use `Text::new`, which requires a value"
)]
pub trait OptionalText: TextColumn {}

impl OptionalText for Option<String> {}

/// Trims whitespace and NUL from the ends of a string, as the framework's `TrimStrings` does.
pub(super) fn trim(value: &mut Value) {
    if let Value::String(text) = value {
        let trimmed = text.trim_matches(|c: char| c.is_whitespace() || c == '\0');
        if trimmed.len() != text.len() {
            *text = trimmed.to_owned();
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::models::Article;

    #[test]
    fn normalize_trims_the_ends() {
        let field = Text::new(Article::title, "Title");
        let mut value = json!("  Hello world \0");

        Field::<Article>::normalize(&field, &mut value);

        assert_eq!(value, json!("Hello world"));
    }

    #[test]
    fn normalize_leaves_other_values_alone() {
        let field = Text::new(Article::title, "Title");
        let mut value = json!([" a "]);

        Field::<Article>::normalize(&field, &mut value);

        assert_eq!(value, json!([" a "]));
    }

    #[test]
    fn decode_accepts_only_text() {
        let field = Text::new(Article::title, "Title");

        assert_eq!(Field::<Article>::decode(&field, json!("Hello")), Ok("Hello".to_owned()));
        assert_eq!(
            Field::<Article>::decode(&field, json!(7)),
            Err(FieldError::new("The title field is invalid."))
        );
        assert!(Field::<Article>::decode(&field, Value::Null).is_err());
    }

    #[test]
    fn an_optional_value_stores_none_when_blank() {
        assert_eq!(<Option<String>>::from_input(Value::Null), Some(None));
        assert_eq!(<Option<String>>::from_input(json!("")), Some(None));
        assert_eq!(<Option<String>>::from_input(json!("x")), Some(Some("x".to_owned())));
        assert_eq!(<Option<String>>::from_input(json!(1)), None);
    }

    #[test]
    fn a_required_field_starts_empty_and_is_not_nullable() {
        let field = Text::new(Article::title, "Title").max_length(255);

        assert_eq!(Field::<Article>::initial(&field), json!(""));
        assert!(Field::<Article>::is_required(&field));
        assert!(!Field::<Article>::is_nullable(&field));
        assert_eq!(Field::<Article>::rules(&field, None).len(), 2);
    }

    #[test]
    fn the_max_length_reaches_the_widget() {
        assert_eq!(
            Field::<Article>::config(&Text::new(Article::title, "Title").max_length(120), None),
            TextConfig {
                max_length: Some(120),
                multiline: false
            }
        );
        assert_eq!(
            Field::<Article>::config(&Text::new(Article::title, "Title"), None),
            TextConfig {
                max_length: None,
                multiline: false
            }
        );
    }
}
