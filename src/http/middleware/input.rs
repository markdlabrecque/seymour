use laravel::http::{Next, middleware};
use laravel::prelude::*;
use serde_json::{Map, Value};

const PASSWORD_FIELDS: [&str; 3] = ["password", "password_confirmation", "current_password"];

/// Trims string input like the framework's `TrimStrings`, but leaves a rich-text `body` alone.
///
/// The spaces at the edges of a body's text runs separate differently formatted words, and
/// `TrimStrings::except` only matches fixed paths, which a document's runs don't have.
#[middleware]
pub async fn trim_strings(mut request: Request, next: Next) -> Response {
    request.transform_input(trim_input);

    next.run(request).await
}

fn trim_input(input: &mut Map<String, Value>) {
    for (key, value) in input.iter_mut() {
        let is_rich_text = key == "body" && value.is_object();

        if !is_rich_text && !PASSWORD_FIELDS.contains(&key.as_str()) {
            trim(value);
        }
    }
}

fn trim(value: &mut Value) {
    match value {
        Value::String(string) => {
            let trimmed = string.trim_matches(|c: char| c.is_whitespace() || c == '\0');
            if trimmed.len() != string.len() {
                *string = trimmed.to_owned();
            }
        }
        Value::Array(items) => items.iter_mut().for_each(trim),
        Value::Object(object) => object.values_mut().for_each(trim),
        _ => {}
    }
}
