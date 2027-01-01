use laravel::inertia::Page as InertiaPage;
use laravel::prelude::*;
use laravel::routing::Bound;
use serde_json::Value;

use super::entry_versions::{self, VersionParams};
use crate::http::handlers::pages;
use crate::models::Page;

pub async fn show(Bound(page): Bound<Page>, Params(params): Params<VersionParams>) -> laravel::Result<InertiaPage> {
    let mut past = entry_versions::open(page, params.version).await?;
    let rows = past
        .linked
        .remove("image_texts")
        .unwrap_or_else(|| Value::Array(Vec::new()));

    pages::draw(&past.entry, rows).await
}
