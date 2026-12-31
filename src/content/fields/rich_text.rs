use std::collections::HashSet;

use laravel::db::{self, AssertSqlSafe, Condition, IntoExpr, col};
use laravel::model::{Column, Model};
use laravel::validation::{self, InputNumber, InputValue, Rule, RuleError, ValidationRule};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::media::{LIBRARY_URL, deleted_media};
use super::public_images_by_id;
use super::reference::options_url;
use crate::content::{ContentType, Field, FieldConfig, FieldError};
use crate::models::{Article, Media, Page};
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

/// The `richText` widget's settings. Every rich-text field allows the same formats.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct RichTextConfig {
    /// Where the editor picks images from, as the media widget does.
    pub library_url: String,
    /// Where the link box searches entries by title, one options route per type.
    pub link_options_urls: Vec<String>,
}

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
        RichTextConfig {
            library_url: LIBRARY_URL.to_owned(),
            link_options_urls: vec![options_url::<Article>(), options_url::<Page>()],
        }
    }

    /// The HTML without images, which need media rows that one value doesn't hold. Public
    /// handlers call [`public_body_html`] instead.
    fn public_value(&self, value: &V) -> serde_json::Result<Value> {
        Ok(Value::String(value.to_html()))
    }

    fn rules(&self, _entry: Option<&M>) -> Vec<Rule> {
        vec![Rule::custom(KnownMedia)]
    }

    /// The public HTML, with its images, or nothing for a blank document.
    async fn shown(&self, value: Value) -> laravel::Result<Value> {
        match serde_json::from_value::<RichText>(value) {
            Ok(body) if !body.is_blank() => Ok(Value::String(public_body_html(&body.without_trailing_blanks()).await?)),
            _ => Ok(Value::Null),
        }
    }

    async fn prune(&self, value: &mut Value) -> laravel::Result<Vec<String>> {
        let body: V = serde_json::from_value(value.clone())?;
        let deleted = deleted_media(body.media_ids()).await?;
        if !drop_images(value, &deleted) {
            return Ok(Vec::new());
        }
        Ok(vec![format!("image in {}", self.label.to_lowercase())])
    }

    fn uses_media(&self, media: u64) -> Option<Condition> {
        // The column comes from code and the key is a number, so neither can carry SQL.
        let path = format!(r#"$.** ? (@.type == "image" && @.attrs.mediaId == {media})"#);
        let sql = format!(
            r#"jsonb_path_exists("{}"."{}", '{path}')"#,
            M::META.table,
            self.column.name()
        );

        Some(db::raw!(AssertSqlSafe(sql)).into())
    }

    fn names_media(&self, value: &Value, media: u64) -> bool {
        serde_json::from_value::<V>(value.clone()).is_ok_and(|body| body.media_ids().contains(&media))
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

/// Removes the image nodes showing `deleted` media, and any quote or list that this empties, which
/// the editor couldn't open. Returns whether it removed anything.
fn drop_images(node: &mut Value, deleted: &HashSet<u64>) -> bool {
    let Some(Value::Array(children)) = node.get_mut("content") else {
        return false;
    };
    let mut dropped = false;
    children.retain_mut(|child| {
        let shows_deleted = child["type"] == "image"
            && child["attrs"]["mediaId"]
                .as_u64()
                .is_some_and(|id| deleted.contains(&id));
        if shows_deleted {
            dropped = true;
            return false;
        }
        if !drop_images(child, deleted) {
            return true;
        }
        dropped = true;
        child["content"].as_array().is_some_and(|rest| !rest.is_empty())
    });
    dropped
}

/// Fails when the document names an image that isn't in the media library. It only reads the
/// image nodes' keys: anything else wrong with the document is the field's `decode` to report.
struct KnownMedia;

impl ValidationRule for KnownMedia {
    async fn validate(&self, field: &validation::Field<'_>) -> Result<(), RuleError> {
        let mut ids = Vec::new();
        if let Some(document) = field.value {
            collect_media_ids(document, &mut ids);
        }
        ids.sort_unstable();
        ids.dedup();
        if ids.is_empty() {
            return Ok(());
        }

        let wanted = ids.len();
        let found = Media::query()
            .filter(col(Media::META.key.name()).is_in(ids))
            .count()
            .await?;
        if usize::try_from(found).ok() != Some(wanted) {
            return Err(field.reject("The :attribute names an image that is not in the media library."));
        }
        Ok(())
    }
}

fn collect_media_ids(node: &InputValue, ids: &mut Vec<u64>) {
    if node.get("type").and_then(InputValue::as_str) == Some("image")
        && let Some(id) = node
            .get("attrs")
            .and_then(|attrs| attrs.get("mediaId"))
            .and_then(InputValue::as_number)
            .and_then(InputNumber::as_u64)
    {
        ids.push(id);
    }
    for child in node.get("content").and_then(InputValue::as_array).unwrap_or_default() {
        collect_media_ids(child, ids);
    }
}

/// The body as public HTML, drawing its images from the library with one query.
///
/// # Errors
///
/// Fails when the query for the media or a file's URL fails.
pub async fn public_body_html(body: &RichText) -> laravel::Result<String> {
    let images = public_images_by_id(body.media_ids()).await?;

    Ok(body.to_html_with(&images))
}

/// A column type that [`RichTextField`] can write.
#[diagnostic::on_unimplemented(
    message = "a RichTextField can't take a column of type `{Self}`",
    label = "`RichTextField::new` needs a `RichText` column",
    note = "store the document in a `jsonb` column whose model field is `RichText`"
)]
pub trait RichTextColumn: Serialize + DeserializeOwned + IntoExpr + Clone + Send + Sync + 'static {
    fn is_blank(&self) -> bool;

    /// The keys of the media that the document shows.
    fn media_ids(&self) -> Vec<u64>;

    /// The document as HTML that is safe to put on a page: every value in it is escaped.
    fn to_html(&self) -> String;
}

impl RichTextColumn for RichText {
    fn is_blank(&self) -> bool {
        Self::is_blank(self)
    }

    fn media_ids(&self) -> Vec<u64> {
        Self::media_ids(self)
    }

    fn to_html(&self) -> String {
        Self::to_html(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
