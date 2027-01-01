use laravel::inertia::Page;
use laravel::routing::Bound;

use crate::http::handlers::articles;
use crate::models::Article;

pub async fn show(Bound(article): Bound<Article>) -> laravel::Result<Page> {
    Box::pin(super::preview(article, super::Bar::Editor, articles::render)).await
}
