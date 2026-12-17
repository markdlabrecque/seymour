//! The entries that use a media file, which deleting it takes the image from.

use std::collections::HashSet;

use laravel::db::{self, Condition, col};
use laravel::model::Model;
use laravel::prelude::*;
use serde::Serialize;

use crate::content::fields::MediaConfig;
use crate::content::{ContentType, ContentTypeProps, FieldConfig};
use crate::models::{Article, HeldEdit, Media, Page};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaEntry {
    /// The content type's name, such as `"Article"`.
    label: &'static str,
    title: String,
    edit_url: String,
    /// Whether only the entry's held edits use it.
    held: bool,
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
    let live = M::admin_index().filter(db::any(names_it)).get().await?;
    let live_ids: HashSet<u64> = live.iter().map(|entry| *M::META.key.get(entry)).collect();

    // Held copies are few, one per live entry with edits waiting, so they are checked here.
    let held_ids: Vec<u64> = HeldEdit::query()
        .filter(HeldEdit::entry_type.eq(M::META.table.to_owned()))
        .get()
        .await?
        .into_iter()
        .filter(|held| !live_ids.contains(&held.entry_id))
        .filter(|held| {
            fields.iter().any(|field| {
                held.values
                    .get(field.name())
                    .is_some_and(|value| field.names_media(value, media))
            })
        })
        .map(|held| held.entry_id)
        .collect();
    let held = if held_ids.is_empty() {
        Vec::new()
    } else {
        M::admin_index()
            .filter(col(M::META.key.name()).is_in(held_ids))
            .get()
            .await?
    };

    let admin_path = ContentTypeProps::of::<M>().admin_path;
    let row = |entry: &M, held: bool| MediaEntry {
        label: M::LABEL,
        title: entry.title().to_owned(),
        edit_url: format!("{admin_path}/{}/edit", M::META.key.get(entry)),
        held,
    };

    Ok(live
        .iter()
        .map(|entry| row(entry, false))
        .chain(held.iter().map(|entry| row(entry, true)))
        .collect())
}
