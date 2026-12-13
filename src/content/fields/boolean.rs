use laravel::model::Column;
use laravel::validation::Rule;
use serde::Serialize;
use serde_json::Value;

use crate::content::{ContentType, Field, FieldConfig, FieldError};

/// A yes or no choice, stored in a `bool` column. It starts as no.
pub struct Boolean<M> {
    column: Column<M, bool>,
    label: &'static str,
}

impl<M> Boolean<M> {
    #[must_use]
    pub fn new(column: Column<M, bool>, label: &'static str) -> Self {
        Self { column, label }
    }
}

/// The `boolean` widget's settings: none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct BooleanConfig {}

impl FieldConfig for BooleanConfig {
    const KIND: &'static str = "boolean";
}

impl<M: ContentType> Field<M> for Boolean<M> {
    type Value = bool;
    type Config = BooleanConfig;

    fn column(&self) -> Column<M, bool> {
        self.column
    }

    fn label(&self) -> &'static str {
        self.label
    }

    fn is_required(&self) -> bool {
        false
    }

    fn initial(&self) -> Value {
        Value::from(false)
    }

    fn config(&self, _entry: Option<&M>) -> BooleanConfig {
        BooleanConfig {}
    }

    fn rules(&self, _entry: Option<&M>) -> Vec<Rule> {
        Vec::new()
    }

    fn decode(&self, value: Value) -> Result<bool, FieldError> {
        serde_json::from_value(value).map_err(|_| FieldError::invalid(self.label))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::models::Page;

    // Issue #18: `show_in_nav` saves true and false, so nothing else may pass for either.
    #[test]
    fn decode_accepts_only_true_and_false() {
        let field = Boolean::new(Page::show_in_nav, "Show in navigation");

        assert_eq!(Field::<Page>::decode(&field, json!(true)), Ok(true));
        assert_eq!(Field::<Page>::decode(&field, json!(false)), Ok(false));
        for other in [json!("true"), json!(1), Value::Null] {
            assert_eq!(
                Field::<Page>::decode(&field, other),
                Err(FieldError::new("The show in navigation field is invalid."))
            );
        }
    }
}
