use laravel::inertia::Page as InertiaPage;
use laravel::routing::Bound;

use crate::http::handlers::pages;
use crate::models::Page;

pub async fn show(Bound(page): Bound<Page>) -> laravel::Result<InertiaPage> {
    super::share_preview_props(&page)?;

    pages::render(&page).await
}
