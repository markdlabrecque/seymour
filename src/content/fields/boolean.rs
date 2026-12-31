use laravel::model::Column;
use laravel::validation::{self, Rule, RuleError, ValidationRule};
use serde::Serialize;
use serde_json::Value;

use crate::content::{ContentType, Field, FieldConfig, FieldError};

/// A yes or no choice, stored in a `bool` column. It starts as no.
pub struct Boolean<M> {
    column: Column<M, bool>,
    label: &'static str,
    only_one: bool,
}

impl<M> Boolean<M> {
    #[must_use]
    pub fn new(column: Column<M, bool>, label: &'static str) -> Self {
        Self {
            column,
            label,
            only_one: false,
        }
    }

    /// Refuses a yes while another entry has one, naming that entry. It needs a partial unique
    /// index on the column, which also stops two saves at once.
    #[must_use]
    pub fn only_one(mut self) -> Self {
        self.only_one = true;
        self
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

    fn rules(&self, entry: Option<&M>) -> Vec<Rule> {
        // The entry that already holds the yes has no rival to look for.
        if !self.only_one || entry.is_some_and(|entry| *self.column.get(entry)) {
            return Vec::new();
        }
        vec![Rule::custom(NoOtherYes(self.column))]
    }

    fn decode(&self, value: Value) -> Result<bool, FieldError> {
        serde_json::from_value(value).map_err(|_| FieldError::invalid(self.label))
    }
}

struct NoOtherYes<M>(Column<M, bool>);

impl<M: ContentType> ValidationRule for NoOtherYes<M> {
    async fn validate(&self, field: &validation::Field<'_>) -> Result<(), RuleError> {
        if field.value.and_then(laravel::validation::InputValue::as_bool) != Some(true) {
            return Ok(());
        }

        match <M as ContentType>::query().filter(self.0.eq(true)).first().await? {
            Some(holder) => Err(RuleError::invalid(format!(
                "“{}” already has this ticked. Untick it there first.",
                holder.title()
            ))),
            None => Ok(()),
        }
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
