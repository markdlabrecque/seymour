use laravel::model::{CreateBuilder, UpdateBuilder};
use laravel::validation::{InvalidInput, Rule, Rules, ValidationError};
use serde_json::{Map, Value};

use super::ContentType;
use super::field::Assignment;
use super::fields_list::Fields;

impl<M: ContentType> Fields<M> {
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

        let mut errors = match fields.rules(entry).validate(&input).await {
            Ok(()) => InvalidInput::new(),
            Err(ValidationError::Invalid(errors)) => errors,
            Err(ValidationError::Failed(error)) => return Err(error),
        };

        let mut assignments = Vec::new();
        for field in fields.iter() {
            let name = field.name();
            if has_error(&errors, name) {
                continue;
            }

            let value = input.remove(name).unwrap_or(Value::Null);
            match field.decode(value, entry) {
                Ok(assignment) => assignments.push(assignment),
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

        Ok(Decoded { assignments })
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

    fn rules(&self, entry: Option<&M>) -> Rules {
        self.iter().fold(Rules::new(), |rules, field| {
            let name = field.name();
            let presence = field.is_required().then(Rule::required);
            let rules = rules
                .field(name, presence.into_iter().chain(field.rules(entry)).collect::<Vec<_>>())
                .label(name, field.label().to_lowercase());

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
}

impl<M: ContentType> Decoded<M> {
    /// A create that sets every field's column. Await it to insert the row.
    pub fn create(self) -> CreateBuilder<M> {
        self.assignments
            .into_iter()
            .fold(CreateBuilder::new(), |builder, assignment| assignment.create(builder))
    }

    /// An update of `entry` that sets every field's column. Await it to save the row.
    pub fn update(self, entry: &mut M) -> UpdateBuilder<'_, M> {
        self.assignments
            .into_iter()
            .fold(UpdateBuilder::new(entry), |builder, assignment| {
                assignment.update(builder)
            })
    }
}

fn has_error(errors: &InvalidInput, name: &str) -> bool {
    errors
        .errors()
        .keys()
        .any(|key| key == name || key.strip_prefix(name).is_some_and(|rest| rest.starts_with('.')))
}
