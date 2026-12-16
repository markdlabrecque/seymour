use std::future::Future;

use laravel::db::Condition;
use laravel::model::{Model, Relation as _, create};
use laravel::validation::{DatabaseRules, Rule, Rules};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::media::LIBRARY_URL;
use super::text::trim;
use crate::content::{BoxFuture, FieldConfig, FieldError, LinkedField, LinkedWrite};
use crate::models::{Media, Page, PageImageText};

/// The most rows one page may have.
const MAX_ROWS: usize = 30;
const MAX_TEXT: usize = 2000;

/// A page's rows of an image and plain text, in the order the editor put them in.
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

impl LinkedField<Page> for ImageTexts {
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

    fn config(&self, _entry: Option<&Page>) -> ImageTextConfig {
        ImageTextConfig {
            library_url: LIBRARY_URL.to_owned(),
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

    fn rules(&self, _entry: Option<&Page>) -> Vec<Rule> {
        vec![Rule::max_items(MAX_ROWS)]
    }

    fn rules_below(&self, mut rules: Rules, value: &Value) -> Rules {
        let name = self.name();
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
    fn decode(&self, value: Value) -> Result<Box<dyn LinkedWrite<Page>>, FieldError> {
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

    fn load(&self, pages: &[&Page]) -> impl Future<Output = laravel::Result<Vec<Value>>> + Send {
        let ids: Vec<u64> = pages.iter().map(|page| page.id).collect();

        async move {
            let rows = PageImageText::query()
                .filter(PageImageText::page_id.is_in(ids.clone()))
                .order_by(PageImageText::position.asc())
                .get()
                .await?;

            Ok(ids
                .iter()
                .map(|id| {
                    rows.iter()
                        .filter(|row| row.page_id == *id)
                        .map(|row| json!({ "image_id": row.image_id, "text": row.text }))
                        .collect()
                })
                .collect())
        }
    }

    fn uses_media(&self, media: u64) -> Option<Condition> {
        Some(Page::image_texts.exists_where(PageImageText::image_id.eq(Some(media))))
    }
}

struct Rows(Vec<Row>);

impl LinkedWrite<Page> for Rows {
    fn save<'a>(&'a self, page: &'a Page) -> BoxFuture<'a, laravel::Result<()>> {
        Box::pin(async move {
            // Two editors saving one page take turns, so their rows never mix.
            Page::query().lock_for_update().find_or_fail(page.id).await?;
            PageImageText::query()
                .filter(PageImageText::page_id.eq(page.id))
                .delete()
                .await?;
            for (position, row) in (0_u64..).zip(&self.0) {
                create!(PageImageText {
                    page_id: page.id,
                    image_id: row.image_id,
                    text: row.text.clone(),
                    position: position,
                })
                .await?;
            }
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Issue #54: a row's text is trimmed, keeping its line breaks, and blank text is no text.
    #[test]
    fn cleaning_trims_each_rows_text() {
        let mut value = json!([
            { "image_id": null, "text": "  first\nsecond \n" },
            { "image_id": 7, "text": "   " },
            "not a row",
        ]);

        ImageTexts::new("Images and text").normalize(&mut value);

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
