use laravel::head;
use laravel::inertia::{self, Page as InertiaPage};
use laravel::prelude::*;

use crate::content::fields::is_slug;
use crate::content::{ContentType, Publishable};
use crate::models::Page;

/// The web fallback, which answers `/{slug}` for a published page.
///
/// A `/{slug}` route would take every single-segment path, and `public/` files are served only
/// when no route matches, so this is a fallback: routes and files both come first.
pub async fn show(request: Request) -> laravel::Result<InertiaPage> {
    let slug = page_slug(request.path()).ok_or_else(|| laravel::abort(404))?;
    let page = Page::published()
        .filter(Page::slug.eq(slug.to_owned()))
        .first_or_fail()
        .await?;

    head::merge(&page);
    Ok(inertia::render("Pages/Show", Page::fields().public_values(&page)?))
}

/// The slug a path names, when it is a single segment. A fallback sees the path untrimmed, so one
/// trailing slash is dropped here, as routes drop it.
fn page_slug(path: &str) -> Option<&str> {
    let path = path.strip_prefix('/')?;
    let slug = path.strip_suffix('/').unwrap_or(path);

    is_slug(slug).then_some(slug)
}
