//! The shared link to what an entry has unpublished, which anyone may open without signing in.

use laravel::prelude::*;
use laravel::routing::Bound;
use serde_json::{Value, json};

use crate::content::Publishable;
use crate::models::PreviewLink;

/// Registers a publishable content type's preview-link route under `/{M::ADMIN_PATH}`.
#[track_caller]
pub fn routes<M: Publishable>(route: &mut Router) {
    route.post(
        &format!("/{}/{{{}}}/preview-link", M::ADMIN_PATH, M::PARAMETER),
        store::<M>,
    );
}

/// The link to the entry's draft or held edits, made the first time it is asked for.
pub async fn store<M: Publishable>(Bound(entry): Bound<M>) -> laravel::Result<Json<Value>> {
    let link = PreviewLink::for_entry(&entry).await?;
    Ok(Json(json!({ "url": link.url() })))
}
