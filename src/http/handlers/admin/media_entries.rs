//! The entries that use a media file, which deleting it takes the image from.

use laravel::db::{self, Condition, col};
use laravel::model::Model;
use laravel::prelude::*;
use serde::Serialize;

use crate::content::fields::MediaConfig;
use crate::content::{ContentType, ContentTypeProps, FieldConfig};
use crate::models::{Article, Media, Page};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaEntry {
    /// The content type's name, such as `"Article"`.
    label: &'static str,
    title: String,
    edit_url: String,
}

pub async fn index(media: Media) -> laravel::Result<Json<Vec<MediaEntry>>> {
    let mut entries = using::<Article>(media.id).await?;
    entries.extend(using::<Page>(media.id).await?);

    Ok(Json(entries))
}

async fn using<M: ContentType + Model<Key = u64>>(media: u64) -> laravel::Result<Vec<MediaEntry>> {
    let fields = M::fields();
    let columns = fields
        .iter()
        .filter(|field| field.kind() == MediaConfig::KIND)
        .map(|field| col(field.name()).eq(media));
    let names_it: Vec<Condition> = columns
        .chain(fields.iter().filter_map(|field| field.uses_media(media)))
        .collect();
    // `db::any` of no conditions matches no rows, which is right for a type with no media field.
    let found = M::admin_index().filter(db::any(names_it)).get().await?;
    let admin_path = ContentTypeProps::of::<M>().admin_path;

    Ok(found
        .iter()
        .map(|entry| MediaEntry {
            label: M::LABEL,
            title: entry.title().to_owned(),
            edit_url: format!("{admin_path}/{}/edit", M::META.key.get(entry)),
        })
        .collect())
}
