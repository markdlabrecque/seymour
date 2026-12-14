use laravel::db::IntoExpr;
use laravel::model::Column;
use laravel::validation::Rule;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::content::{ContentType, Field, FieldConfig, FieldError};
use crate::support::RichText;

/// A document from the rich-text editor, limited to the nodes and marks [`RichText`] allows.
pub struct RichTextField<M, V> {
    column: Column<M, V>,
    label: &'static str,
    blank_message: Option<&'static str>,
}

impl<M, V: RichTextColumn> RichTextField<M, V> {
    #[must_use]
    pub fn new(column: Column<M, V>, label: &'static str) -> Self {
        Self {
            column,
            label,
            blank_message: None,
        }
    }

    /// Rejects a document with no visible text, such as the editor's lone empty paragraph.
    #[must_use]
    pub fn not_blank(mut self, message: &'static str) -> Self {
        self.blank_message = Some(message);
        self
    }
}

/// The `richText` widget's settings: none, because every rich-text field allows the same formats.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct RichTextConfig {}

impl FieldConfig for RichTextConfig {
    const KIND: &'static str = "richText";
}

impl<M: ContentType, V: RichTextColumn> Field<M> for RichTextField<M, V> {
    type Value = V;
    type Config = RichTextConfig;

    fn column(&self) -> Column<M, V> {
        self.column
    }

    fn label(&self) -> &'static str {
        self.label
    }

    fn is_required(&self) -> bool {
        true
    }

    fn initial(&self) -> Value {
        json!({ "type": "doc", "content": [{ "type": "paragraph" }] })
    }

    fn config(&self, _entry: Option<&M>) -> RichTextConfig {
        RichTextConfig {}
    }

    fn public_value(&self, value: &V) -> serde_json::Result<Value> {
        Ok(Value::String(value.to_html()))
    }

    fn rules(&self, _entry: Option<&M>) -> Vec<Rule> {
        Vec::new()
    }

    fn decode(&self, value: Value) -> Result<V, FieldError> {
        serde_json::from_value(value).map_err(|_| FieldError::invalid(self.label))
    }

    fn check(&self, value: &V, _entry: Option<&M>) -> Result<(), FieldError> {
        match self.blank_message {
            Some(message) if value.is_blank() => Err(FieldError::new(message)),
            _ => Ok(()),
        }
    }
}

/// A column type that [`RichTextField`] can write.
#[diagnostic::on_unimplemented(
    message = "a RichTextField can't take a column of type `{Self}`",
    label = "`RichTextField::new` needs a `RichText` column",
    note = "store the document in a `jsonb` column whose model field is `RichText`"
)]
pub trait RichTextColumn: Serialize + DeserializeOwned + IntoExpr + Clone + Send + Sync + 'static {
    fn is_blank(&self) -> bool;

    /// The document as HTML that is safe to put on a page: every value in it is escaped.
    fn to_html(&self) -> String;
}

impl RichTextColumn for RichText {
    fn is_blank(&self) -> bool {
        Self::is_blank(self)
    }

    fn to_html(&self) -> String {
        Self::to_html(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Article;

    fn body() -> RichTextField<Article, RichText> {
        RichTextField::new(Article::body, "Body").not_blank("Write something.")
    }

    #[test]
    fn decode_accepts_an_allowed_document() {
        let value = json!({ "type": "doc", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "Hi" }] }] });

        assert_eq!(Field::<Article>::decode(&body(), value), Ok(RichText::paragraph("Hi")));
    }

    #[test]
    fn decode_rejects_what_rich_text_does_not_allow() {
        for value in [
            json!({ "type": "doc", "content": [{ "type": "image", "attrs": { "src": "/x.png" } }] }),
            json!("<p>Hello</p>"),
            Value::Null,
        ] {
            assert_eq!(
                Field::<Article>::decode(&body(), value),
                Err(FieldError::new("The body field is invalid."))
            );
        }
    }

    #[test]
    fn check_rejects_a_blank_document_when_asked() {
        let blank = RichText::Doc { content: Vec::new() };

        assert_eq!(
            Field::<Article>::check(&body(), &blank, None),
            Err(FieldError::new("Write something."))
        );
        assert_eq!(
            Field::<Article>::check(&body(), &RichText::paragraph("Hi"), None),
            Ok(())
        );

        let allows_blank = RichTextField::new(Article::body, "Body");
        assert_eq!(Field::<Article>::check(&allows_blank, &blank, None), Ok(()));
    }

    #[test]
    fn the_initial_document_decodes_and_is_blank() {
        let field = body();
        let initial = Field::<Article>::decode(&field, Field::<Article>::initial(&field));

        assert!(initial.is_ok_and(|document| document.is_blank()));
    }
}
