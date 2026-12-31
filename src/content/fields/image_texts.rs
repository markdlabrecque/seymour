use std::future::Future;

use laravel::db::{Builder, Condition};
use laravel::model::{Column, Model};
use laravel::validation::{DatabaseRules, Rule, Rules};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::media::{LIBRARY_URL, PublicImage, deleted_media, public_images, public_images_by_id};
use super::text::trim;
use crate::content::{BoxFuture, ContentType, FieldConfig, FieldError, LinkedField, LinkedWrite};
use crate::models::Media;

/// The most rows one entry may have.
const MAX_ROWS: usize = 30;
const MAX_TEXT: usize = 2000;

/// A content type that has rows of images and text, in a table of its own.
pub trait HasImageTexts: ContentType + Model<Key = u64> {
    type Row: ImageTextRow;

    /// The type as the editor's messages name it, such as `"a page"`.
    const ONE: &'static str;

    /// The condition for entries with a row that shows the media file `media`.
    fn with_row_image(media: u64) -> Condition;
}

/// One row in the table of a [`HasImageTexts`] type.
pub trait ImageTextRow: Model {
    /// Every row of every entry.
    fn rows() -> Builder<Self>;

    fn entry_id_column() -> Column<Self, u64>;
    fn image_id_column() -> Column<Self, Option<u64>>;
    fn text_column() -> Column<Self, Option<String>>;
    fn position_column() -> Column<Self, u64>;

    fn insert(
        entry_id: u64,
        image_id: Option<u64>,
        text: Option<String>,
        position: u64,
    ) -> impl Future<Output = laravel::Result<()>> + Send;
}

/// An entry's rows of an image and plain text, in the order the editor put them in.
///
/// The rows are in their own table, so that the image is a foreign key the database can clear
/// when the media is deleted.
pub struct ImageTexts {
    label: &'static str,
}

impl ImageTexts {
    #[must_use]
    pub fn new(label: &'static str) -> Self {
        Self { label }
    }
}

/// The `imageText` widget's settings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ImageTextConfig {
    /// Lists the library with `GET` and takes an upload with `POST`.
    pub library_url: String,
    /// What holds the rows, such as `"a page"`.
    pub holder: String,
    pub max_rows: usize,
    pub max_length: usize,
}

impl FieldConfig for ImageTextConfig {
    const KIND: &'static str = "imageText";
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    image_id: Option<u64>,
    text: Option<String>,
}

impl<M: HasImageTexts> LinkedField<M> for ImageTexts {
    type Config = ImageTextConfig;

    fn name(&self) -> &'static str {
        "image_texts"
    }

    fn label(&self) -> &'static str {
        self.label
    }

    fn initial(&self) -> Value {
        json!([])
    }

    fn config(&self, _entry: Option<&M>) -> ImageTextConfig {
        ImageTextConfig {
            library_url: LIBRARY_URL.to_owned(),
            holder: M::ONE.to_owned(),
            max_rows: MAX_ROWS,
            max_length: MAX_TEXT,
        }
    }

    fn normalize(&self, value: &mut Value) {
        let Value::Array(rows) = value else { return };
        for text in rows.iter_mut().filter_map(|row| row.get_mut("text")) {
            trim(text);
            if text.as_str() == Some("") {
                *text = Value::Null;
            }
        }
    }

    fn rules(&self, _entry: Option<&M>) -> Vec<Rule> {
        vec![Rule::max_items(MAX_ROWS)]
    }

    fn rules_below(&self, mut rules: Rules, value: &Value) -> Rules {
        let name = LinkedField::<M>::name(self);
        // Bounded, because each image costs a query and a longer list is refused anyway.
        for index in 0..value.as_array().map_or(0, Vec::len).min(MAX_ROWS) {
            let (image, text) = (format!("{name}.{index}.image_id"), format!("{name}.{index}.text"));
            rules = rules
                .field(
                    image.clone(),
                    [Rule::from(Rule::exists_in::<u64>(
                        Media::META.table,
                        Media::META.key.name(),
                    ))],
                )
                .label(image.clone(), "image")
                .nullable(image)
                .field(text.clone(), [Rule::string(), Rule::max_length(MAX_TEXT)])
                .label(text.clone(), "text")
                .nullable(text);
        }
        rules
    }

    /// Rows with neither an image nor text are dropped here rather than in `normalize`, so that
    /// an error's path still counts the rows the editor sent.
    fn decode(&self, value: Value) -> Result<Box<dyn LinkedWrite<M>>, FieldError> {
        let Value::Array(sent) = value else {
            return Err(FieldError::invalid(self.label));
        };
        let mut rows = Vec::new();
        for (index, row) in sent.into_iter().enumerate() {
            let row: Row =
                serde_json::from_value(row).map_err(|_| FieldError::invalid(self.label).at(index.to_string()))?;
            if row.image_id.is_some() || row.text.is_some() {
                rows.push(row);
            }
        }

        Ok(Box::new(Rows(rows)))
    }

    /// The rows with an image or text, each image as a public page shows it.
    async fn shown(&self, value: Value) -> laravel::Result<Value> {
        let Value::Array(rows) = value else {
            return Ok(value);
        };
        let image = |row: &Value| row.get("image_id").and_then(Value::as_u64);
        let text = |row: &Value| row.get("text").and_then(Value::as_str).map(str::to_owned);
        let images = public_images_by_id(rows.iter().filter_map(image).collect()).await?;
        let shown = rows
            .iter()
            .filter(|row| image(row).is_some() || text(row).is_some())
            .map(|row| json!({ "image": image(row).and_then(|id| images.get(&id)), "text": text(row) }))
            .collect();
        Ok(Value::Array(shown))
    }

    async fn prune(&self, value: &mut Value) -> laravel::Result<Vec<String>> {
        let Value::Array(rows) = value else {
            return Ok(Vec::new());
        };
        let image = |row: &Value| row.get("image_id").and_then(Value::as_u64);
        let deleted = deleted_media(rows.iter().filter_map(image).collect()).await?;
        let mut gone = Vec::new();
        for (number, row) in (1..).zip(rows) {
            if image(row).is_some_and(|id| deleted.contains(&id)) {
                row["image_id"] = Value::Null;
                gone.push(format!("image in row {number}"));
            }
        }
        Ok(gone)
    }

    fn load(&self, entries: &[&M]) -> impl Future<Output = laravel::Result<Vec<Value>>> + Send {
        let ids: Vec<u64> = entries.iter().map(|entry| *M::META.key.get(entry)).collect();

        async move {
            let rows = rows_of::<M>(ids.clone()).await?;
            let (entry_id, image_id, text) = (
                M::Row::entry_id_column(),
                M::Row::image_id_column(),
                M::Row::text_column(),
            );

            Ok(ids
                .iter()
                .map(|id| {
                    rows.iter()
                        .filter(|row| entry_id.get(row) == id)
                        .map(|row| json!({ "image_id": image_id.get(row), "text": text.get(row) }))
                        .collect()
                })
                .collect())
        }
    }

    fn uses_media(&self, media: u64) -> Option<Condition> {
        Some(M::with_row_image(media))
    }

    fn names_media(&self, value: &Value, media: u64) -> bool {
        let image = |row: &Value| row.get("image_id").and_then(Value::as_u64);
        value
            .as_array()
            .is_some_and(|rows| rows.iter().any(|row| image(row) == Some(media)))
    }
}

/// The rows of the entries with these keys, in the editors' order.
async fn rows_of<M: HasImageTexts>(ids: Vec<u64>) -> laravel::Result<Vec<M::Row>> {
    let rows = M::Row::rows()
        .filter(M::Row::entry_id_column().is_in(ids))
        .order_by(M::Row::position_column().asc())
        .get()
        .await?;

    Ok(rows.into_iter().collect())
}

/// A row of an image and text as a public page shows it.
#[derive(Serialize)]
pub struct PublicImageText {
    image: Option<PublicImage>,
    text: Option<String>,
}

/// The entry's rows as visitors see them, from one query for the rows and one for their images.
///
/// # Errors
///
/// Fails when a query or an image's URL fails.
pub async fn public_image_texts<M: HasImageTexts>(entry: &M) -> laravel::Result<Vec<PublicImageText>> {
    let rows = rows_of::<M>(vec![*M::META.key.get(entry)]).await?;
    let images = public_images(&rows, M::Row::image_id_column()).await?;
    let text = M::Row::text_column();

    Ok(rows
        .iter()
        .zip(images)
        .map(|(row, image)| PublicImageText {
            image,
            text: text.get(row).clone(),
        })
        // Deleting media can leave a row with nothing in it until the next save.
        .filter(|row| row.image.is_some() || row.text.is_some())
        .collect())
}

struct Rows(Vec<Row>);

impl<M: HasImageTexts> LinkedWrite<M> for Rows {
    fn save<'a>(&'a self, entry: &'a M) -> BoxFuture<'a, laravel::Result<()>> {
        Box::pin(async move {
            let id = *M::META.key.get(entry);
            // Two editors saving one entry take turns, so their rows never mix.
            <M as ContentType>::query().lock_for_update().find_or_fail(id).await?;
            M::Row::rows().filter(M::Row::entry_id_column().eq(id)).delete().await?;
            for (position, row) in (0_u64..).zip(&self.0) {
                M::Row::insert(id, row.image_id, row.text.clone(), position).await?;
            }
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Page;

    // Issue #54: a row's text is trimmed, keeping its line breaks, and blank text is no text.
    #[test]
    fn cleaning_trims_each_rows_text() {
        let mut value = json!([
            { "image_id": null, "text": "  first\nsecond \n" },
            { "image_id": 7, "text": "   " },
            "not a row",
        ]);

        LinkedField::<Page>::normalize(&ImageTexts::new("Images and text"), &mut value);

        assert_eq!(
            value,
            json!([
                { "image_id": null, "text": "first\nsecond" },
                { "image_id": 7, "text": null },
                "not a row",
            ])
        );
    }
}
