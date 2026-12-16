use laravel::inertia::Page;
use laravel::routing::Bound;

use crate::http::handlers::articles;
use crate::models::Article;

pub async fn show(Bound(article): Bound<Article>) -> laravel::Result<Page> {
    super::share_preview_props(&article)?;

    articles::render(article).await
}
