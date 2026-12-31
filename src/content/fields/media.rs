use std::collections::{HashMap, HashSet};

use laravel::db::col;
use laravel::model::{Column, Model};
use laravel::storage;
use laravel::validation::{DatabaseRules, Rule};
use serde::Serialize;
use serde_json::Value;

use crate::content::{ContentType, Field, FieldConfig, FieldError};
use crate::models::Media;

/// Where the media widgets read the library and upload to it.
pub(super) const LIBRARY_URL: &str = "/admin/media";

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
            library_url: LIBRARY_URL.to_owned(),
        }
    }

    /// Nothing: a public page needs the media row, which one field's value doesn't hold. Public
    /// handlers call [`public_images`] instead.
    fn public_value(&self, _value: &Option<u64>) -> serde_json::Result<Value> {
        Ok(Value::Null)
    }

    fn rules(&self, _entry: Option<&M>) -> Vec<Rule> {
        vec![Rule::exists_in::<u64>(Media::META.table, Media::META.key.name()).into()]
    }

    fn decode(&self, value: Value) -> Result<Option<u64>, FieldError> {
        serde_json::from_value(value).map_err(|_| FieldError::invalid(self.label))
    }

    async fn shown(&self, value: Value) -> laravel::Result<Value> {
        let id = value.as_u64();
        let mut images = public_images_by_id(id.into_iter().collect()).await?;
        Ok(match id.and_then(|id| images.remove(&id)) {
            Some(image) => serde_json::to_value(image)?,
            None => Value::Null,
        })
    }

    async fn prune(&self, value: &mut Value) -> laravel::Result<Vec<String>> {
        let ids: Vec<u64> = value.as_u64().into_iter().collect();
        if deleted_media(ids).await?.is_empty() {
            return Ok(Vec::new());
        }
        *value = Value::Null;
        Ok(vec![self.label.to_lowercase()])
    }

    fn names_media(&self, value: &Value, media: u64) -> bool {
        value.as_u64() == Some(media)
    }
}

/// Those of `ids` that the library no longer has.
pub(super) async fn deleted_media(ids: Vec<u64>) -> laravel::Result<HashSet<u64>> {
    let mut deleted: HashSet<u64> = ids.iter().copied().collect();
    if !deleted.is_empty() {
        for media in Media::query()
            .filter(col(Media::META.key.name()).is_in(ids))
            .get()
            .await?
        {
            deleted.remove(&media.id);
        }
    }
    Ok(deleted)
}

/// An image as a public page shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PublicImage {
    /// The original file.
    pub url: String,
    /// Empty for a decorative image, and for one an editor gave no alt text.
    pub alt: String,
    pub width: u32,
    pub height: u32,
    /// The resized copies and the original, each with its width. `None` when there are no copies.
    pub srcset: Option<String>,
}

impl PublicImage {
    async fn of(media: &Media) -> laravel::Result<Self> {
        let disk = storage::disk(&media.disk)?;
        let url = disk.url(&media.path).await?;

        let mut candidates = Vec::new();
        for (width, path) in &media.variants.0 {
            candidates.push(format!("{} {width}w", disk.url(path).await?));
        }
        let srcset = (!candidates.is_empty()).then(|| {
            // A browser ignores `src` beside width descriptors, so the original has to be listed.
            candidates.push(format!("{url} {}w", media.width));
            candidates.join(", ")
        });

        Ok(Self {
            url,
            alt: media.alt.clone().filter(|_| !media.decorative).unwrap_or_default(),
            width: media.width,
            height: media.height,
            srcset,
        })
    }
}

/// The image for each entry's media in `column`, in the entries' order, with one query for the
/// whole slice.
///
/// # Errors
///
/// Fails when the query for the media or a file's URL fails.
pub async fn public_images<M: Model>(
    entries: &[M],
    column: Column<M, Option<u64>>,
) -> laravel::Result<Vec<Option<PublicImage>>> {
    let ids: Vec<u64> = entries.iter().filter_map(|entry| *column.get(entry)).collect();
    let images = public_images_by_id(ids).await?;

    Ok(entries
        .iter()
        .map(|entry| column.get(entry).and_then(|id| images.get(&id).cloned()))
        .collect())
}

/// The image of each media key that is in the library, with one query, or none for no keys.
///
/// # Errors
///
/// Fails when the query for the media or a file's URL fails.
pub async fn public_images_by_id(ids: Vec<u64>) -> laravel::Result<HashMap<u64, PublicImage>> {
    let mut images = HashMap::new();
    if ids.is_empty() {
        return Ok(images);
    }

    for media in Media::query()
        .filter(col(Media::META.key.name()).is_in(ids))
        .get()
        .await?
    {
        images.insert(media.id, PublicImage::of(&media).await?);
    }

    Ok(images)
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

    // Issue #35: a public page gets an image from the media row or nothing, never a bare id.
    #[test]
    fn the_public_value_never_holds_the_id() -> serde_json::Result<()> {
        assert_eq!(Field::<Article>::public_value(&image(), &Some(7))?, Value::Null);
        Ok(())
    }
}
