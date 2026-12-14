use laravel::db::IntoExpr;
use laravel::model::Column;
use laravel::time::civil;
use laravel::validation::Rule;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::content::{ContentType, Field, FieldConfig, FieldError};

/// A calendar date without a time, stored in a `civil::Date` column, or an `Option<civil::Date>`
/// column with [`Date::optional`].
///
/// Input and output are ISO `YYYY-MM-DD`.
pub struct Date<M, V> {
    column: Column<M, V>,
    label: &'static str,
}

impl<M, V: DateColumn> Date<M, V> {
    /// A date that must be given.
    #[must_use]
    pub fn new(column: Column<M, V>, label: &'static str) -> Self
    where
        V: RequiredDate,
    {
        Self { column, label }
    }

    /// A date that may be left empty, which stores `None`.
    #[must_use]
    pub fn optional(column: Column<M, V>, label: &'static str) -> Self
    where
        V: OptionalDate,
    {
        Self { column, label }
    }
}

/// The `date` widget's settings: none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct DateConfig {}

impl FieldConfig for DateConfig {
    const KIND: &'static str = "date";
}

impl<M: ContentType, V: DateColumn> Field<M> for Date<M, V> {
    type Value = V;
    type Config = DateConfig;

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

    fn config(&self, _entry: Option<&M>) -> DateConfig {
        DateConfig {}
    }

    fn rules(&self, _entry: Option<&M>) -> Vec<Rule> {
        vec![Rule::date()]
    }

    fn decode(&self, value: Value) -> Result<V, FieldError> {
        V::from_input(value).ok_or_else(|| FieldError::invalid(self.label))
    }
}

/// A column type that [`Date`] can write: `civil::Date`, or `Option<civil::Date>` for an optional
/// field.
#[diagnostic::on_unimplemented(
    message = "a Date field can't take a column of type `{Self}`",
    label = "this column's type isn't `civil::Date` or `Option<civil::Date>`",
    note = "Date stores a calendar date without a time; use another field type for this column"
)]
pub trait DateColumn: Serialize + DeserializeOwned + IntoExpr + Clone + Send + Sync + 'static {
    const OPTIONAL: bool;

    /// The column's value for a submitted value, or `None` when the value isn't a date.
    fn from_input(value: Value) -> Option<Self>;
}

impl DateColumn for civil::Date {
    const OPTIONAL: bool = false;

    fn from_input(value: Value) -> Option<Self> {
        serde_json::from_value(value).ok()
    }
}

impl DateColumn for Option<civil::Date> {
    const OPTIONAL: bool = true;

    fn from_input(value: Value) -> Option<Self> {
        match value {
            // "" is how a form says an input is empty, so it means no date rather than a bad one.
            Value::String(text) if text.is_empty() => Some(None),
            value => serde_json::from_value(value).ok(),
        }
    }
}

/// A column type for [`Date::new`], which requires a date.
#[diagnostic::on_unimplemented(
    message = "a Date field can't take a column of type `{Self}`",
    label = "`Date::new` needs a `civil::Date` column",
    note = "for an `Option<civil::Date>` column, use `Date::optional`, which stores `None` for an empty value"
)]
pub trait RequiredDate: DateColumn {}

impl RequiredDate for civil::Date {}

/// A column type for [`Date::optional`], which stores `None` for an empty value.
#[diagnostic::on_unimplemented(
    message = "an optional Date field can't take a column of type `{Self}`",
    label = "`Date::optional` needs an `Option<civil::Date>` column",
    note = "for a `civil::Date` column, use `Date::new`, which requires a date"
)]
pub trait OptionalDate: DateColumn {}

impl OptionalDate for Option<civil::Date> {}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::models::Article;

    fn updated() -> Date<Article, Option<civil::Date>> {
        Date::optional(Article::updated_on, "Updated")
    }

    // Phase 7 ticket: decode accepts 2026-12-13 and rejects 2026-13-01 at the field.
    #[test]
    fn decode_accepts_a_real_date_and_rejects_an_impossible_one() {
        assert_eq!(
            Field::<Article>::decode(&updated(), json!("2026-12-13")),
            Ok(Some(civil::date(2026, 12, 13)))
        );
        assert_eq!(
            Field::<Article>::decode(&updated(), json!("2026-13-01")),
            Err(FieldError::new("The updated field is invalid."))
        );
    }

    // Phase 7 ticket: empty clears an optional date.
    #[test]
    fn decode_reads_an_empty_value_as_no_date() {
        for empty in [json!(""), Value::Null] {
            assert_eq!(Field::<Article>::decode(&updated(), empty), Ok(None));
        }
    }

    // Phase 7 goal: `Date::new` is for a date that must be given.
    #[test]
    fn a_required_date_has_no_empty_value() {
        for empty in [json!(""), Value::Null] {
            assert_eq!(<civil::Date as DateColumn>::from_input(empty), None);
        }
        assert_eq!(
            <civil::Date as DateColumn>::from_input(json!("2026-12-13")),
            Some(civil::date(2026, 12, 13))
        );
    }
}
