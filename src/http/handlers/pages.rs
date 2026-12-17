use laravel::auth::Auth;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page as InertiaPage};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::content::fields::{is_slug, public_body_html, public_image_texts};
use crate::content::{ContentType, Publishable};
use crate::http::handlers::admin;
use crate::models::{Page, User};

/// The web fallback, which answers `/{slug}` for a published page.
///
/// A `/{slug}` route would take every single-segment path, and `public/` files are served only
/// when no route matches, so this is a fallback: routes and files both come first.
pub async fn show(auth: Auth<User>, request: Request) -> laravel::Result<InertiaPage> {
    let page = match published_page(request.path()).await {
        Ok(page) => page,
        Err(error) => {
            // The error page has no header, so a miss must not load the header's links.
            inertia::share("siteNav", inertia::null())?;
            return Err(error);
        }
    };

    // `/` shows the same content, so search engines are sent there.
    if page.is_front_page {
        head::merge(Head::new().canonical_url("/"));
    }

    admin::share_edit_link(&auth, &page).await?;
    render(&page).await
}

/// The page as visitors see it. It doesn't check the status; the caller decides who may see it.
pub async fn render(page: &Page) -> laravel::Result<InertiaPage> {
    head::merge(page);

    Ok(inertia::render("Pages/Show", public_props(page).await?))
}

/// The props that draw a page's content.
pub async fn public_props(page: &Page) -> laravel::Result<Map<String, Value>> {
    let mut values = Page::fields().public_values(page)?;
    values.insert(
        Page::body.name().to_owned(),
        Value::String(public_body_html(&page.body).await?),
    );
    values.insert(
        "image_texts".to_owned(),
        serde_json::to_value(public_image_texts(page).await?)?,
    );
    Ok(values)
}

async fn published_page(path: &str) -> laravel::Result<Page> {
    let slug = page_slug(path).ok_or_else(|| laravel::abort(404))?;

    Page::published()
        .filter(Page::slug.eq(slug.to_owned()))
        .first_or_fail()
        .await
}

/// A page linked in the public header.
#[derive(Serialize)]
pub struct SiteNavLink {
    label: String,
    href: String,
}

/// The published pages marked "Show in navigation", by title. The front page is left out: the
/// site's name already links to it.
pub async fn site_nav() -> laravel::Result<Vec<SiteNavLink>> {
    let pages = Page::published()
        .filter(Page::show_in_nav.eq(true))
        .filter(Page::is_front_page.eq(false))
        .order_by(Page::title.asc())
        .order_by(Page::id.asc())
        .get()
        .await?;

    Ok(pages
        .into_iter()
        .filter_map(|page| {
            let href = page.public_url()?;
            Some(SiteNavLink {
                label: page.title,
                href,
            })
        })
        .collect())
}

/// The slug a path names, when it is a single segment. A fallback sees the path untrimmed, so one
/// trailing slash is dropped here, as routes drop it.
fn page_slug(path: &str) -> Option<&str> {
    let path = path.strip_prefix('/')?;
    let slug = path.strip_suffix('/').unwrap_or(path);

    is_slug(slug).then_some(slug)
}
