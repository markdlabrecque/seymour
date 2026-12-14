use laravel::model::{Column, Model};
use laravel::validation::{DatabaseRules, Rule};
use serde::Serialize;
use serde_json::Value;

use crate::content::{ContentType, Field, FieldConfig, FieldError};
use crate::models::Media;

/// An optional image from the media library, stored as its key in a foreign key column.
///
/// The column's foreign key sets it to `null` when the media is deleted.
pub struct MediaField<M> {
    column: Column<M, Option<u64>>,
    label: &'static str,
}

impl<M> MediaField<M> {
    #[must_use]
    pub fn new(column: Column<M, Option<u64>>, label: &'static str) -> Self {
        Self { column, label }
    }
}

/// The `media` widget's settings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct MediaConfig {
    /// Lists the library with `GET` and takes an upload with `POST`.
    pub library_url: String,
}

impl FieldConfig for MediaConfig {
    const KIND: &'static str = "media";
}

impl<M: ContentType> Field<M> for MediaField<M> {
    type Value = Option<u64>;
    type Config = MediaConfig;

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

    fn config(&self, _entry: Option<&M>) -> MediaConfig {
        MediaConfig {
            library_url: "/admin/media".to_owned(),
        }
    }

    /// Nothing: a public page needs the media row, which one field's value doesn't hold.
    fn public_value(&self, _value: &Option<u64>) -> serde_json::Result<Value> {
        Ok(Value::Null)
    }

    fn rules(&self, _entry: Option<&M>) -> Vec<Rule> {
        vec![Rule::exists_in::<u64>(Media::META.table, Media::META.key.name()).into()]
    }

    fn decode(&self, value: Value) -> Result<Option<u64>, FieldError> {
        serde_json::from_value(value).map_err(|_| FieldError::invalid(self.label))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::models::Article;

    fn image() -> MediaField<Article> {
        MediaField::new(Article::image_id, "Image")
    }

    // Issue #35: the image is optional and clearing it works.
    #[test]
    fn decode_reads_a_media_id_or_no_image() {
        assert_eq!(Field::<Article>::decode(&image(), json!(7)), Ok(Some(7)));
        assert_eq!(Field::<Article>::decode(&image(), Value::Null), Ok(None));
        for other in [json!("7"), json!(-1), json!(1.5)] {
            assert_eq!(
                Field::<Article>::decode(&image(), other),
                Err(FieldError::new("The image field is invalid."))
            );
        }
    }

    // Issue #35: public pages get nothing until they load the media row (phase P6), not a bare id.
    #[test]
    fn the_public_value_never_holds_the_id() -> serde_json::Result<()> {
        assert_eq!(Field::<Article>::public_value(&image(), &Some(7))?, Value::Null);
        Ok(())
    }
}
