use laravel::inertia::Page as InertiaPage;
use laravel::routing::Bound;

use crate::http::handlers::pages;
use crate::models::Page;

pub async fn show(Bound(page): Bound<Page>) -> laravel::Result<InertiaPage> {
    Box::pin(super::preview(page, super::Bar::Editor, async |page| {
        pages::render(&page).await
    }))
    .await
}
