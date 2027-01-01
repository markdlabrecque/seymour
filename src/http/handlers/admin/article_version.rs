use laravel::inertia::Page;
use laravel::prelude::*;
use laravel::routing::Bound;
use serde_json::Value;

use super::entry_versions::{self, VersionParams};
use crate::content::fields::published_names;
use crate::http::handlers::articles;
use crate::models::Article;

pub async fn show(Bound(article): Bound<Article>, Params(params): Params<VersionParams>) -> laravel::Result<Page> {
    let mut past = entry_versions::open(article, params.version).await?;
    let tags = past.linked.get("tags").map_or_default(published_names);
    let rows = past
        .linked
        .remove("image_texts")
        .unwrap_or_else(|| Value::Array(Vec::new()));

    articles::draw(past.entry, tags, rows).await
}
