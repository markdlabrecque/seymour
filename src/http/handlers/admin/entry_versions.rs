//! An entry's history: the list of its versions, and what the per-type version pages share.

use laravel::db;
use laravel::head::Head;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::routing::Bound;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::edit_url;
use crate::content::{self, ContentType, ContentTypeProps, Fields, Past};
use crate::http::handlers::pages;
use crate::models::{EntryVersion, User, VersionKind};
use crate::support::page_links;

const PER_PAGE: u64 = 50;

/// Registers the history list of a content type that keeps versions, under `/{M::ADMIN_PATH}`.
#[track_caller]
pub fn routes<M: ContentType>(route: &mut Router) {
    route
        .get(&format!("/{}/{{{}}}/versions", M::ADMIN_PATH, M::PARAMETER), index::<M>)
        .with_head(Head::new().title(format!("{} history", M::LABEL)));
}

/// The address of `entry`'s history.
pub fn history_url<M: ContentType>(entry: &M) -> String {
    format!("/admin/{}/{}/versions", M::ADMIN_PATH, M::META.key.get(entry))
}

/// A version as the list shows it, without its values, which can be large.
#[derive(db::FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    id: u64,
    kind: VersionKind,
    saved_by: Option<String>,
    saved_at: Timestamp,
}

pub async fn index<M: ContentType>(Bound(entry): Bound<M>) -> laravel::Result<Page> {
    let history_url = history_url(&entry);
    let page = db::table("entry_versions")
        .left_join("users", db::col("users.id").eq(db::col("entry_versions.user_id")))
        .select([
            "entry_versions.id",
            "entry_versions.kind",
            "entry_versions.created_at as saved_at",
            "users.name as saved_by",
        ])
        .filter(db::col("entry_versions.entry_type").eq(M::META.table))
        .filter(db::col("entry_versions.entry_id").eq(*M::META.key.get(&entry)))
        .order_by(db::col("entry_versions.id").desc())
        .paginate::<Row>(PER_PAGE)
        .await?
        .on_each_side(1)
        .with_path(history_url.clone());
    let links = page_links(&page)?;

    Ok(inertia::render(
        "Admin/Entries/Versions",
        props! {
            contentType => ContentTypeProps::of::<M>(),
            entry => json!({ "id": M::META.key.get(&entry), "title": entry.title() }),
            editUrl => edit_url(&entry),
            updatedAt => content::version(&entry).await?,
            historyUrl => history_url,
            versions => page.into_items(),
            links,
        },
    ))
}

/// The version's own part of a version page's address.
#[derive(Deserialize)]
pub struct VersionParams {
    pub version: u64,
}

/// `entry` as its version `id` reads today, after sharing what a version page adds to the public
/// page: the bar that says which version it is, and the public header's links, which
/// `HandleInertiaRequests` leaves out of admin addresses.
pub(super) async fn open<M: ContentType>(entry: M, id: u64) -> laravel::Result<Past<M>> {
    let version = EntryVersion::of::<M>(*M::META.key.get(&entry))
        .filter(EntryVersion::id.eq(id))
        .first_or_fail()
        .await?;
    let saved_by = match version.user_id {
        Some(id) => User::find(id).await?.map(|user| user.name),
        None => None,
    };
    let Value::Object(values) = version.values else {
        return Err(laravel::Error::msg(format!("version {id} holds no form")));
    };

    let history_url = history_url(&entry);
    let updated_at = content::version(&entry).await?;
    let past = Fields::<M>::past(entry, values).await?;
    inertia::share(
        "preview",
        json!({
            "version": {
                "kind": version.kind,
                "savedBy": saved_by,
                "savedAt": version.created_at,
                "historyUrl": history_url,
                "restoreUrl": format!("{history_url}/{id}/restore"),
                "updatedAt": updated_at,
                "leftOut": past.gone,
            },
        }),
    )?;
    inertia::share("siteNav", inertia::lazy(pages::site_nav))?;
    Ok(past)
}
