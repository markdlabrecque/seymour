use laravel::inertia::{self, Page as InertiaPage, props};

use crate::content::Publishable;
use crate::http::handlers::{articles, pages};
use crate::models::{Article, Page};

const NEWEST: u64 = 5;

/// The front page: the page ticked "Use as front page" while it is published, then the newest
/// articles.
pub async fn show() -> laravel::Result<InertiaPage> {
    let front = Page::published().filter(Page::is_front_page.eq(true)).first().await?;
    let page = match front {
        Some(page) => Some(pages::public_props(&page).await?),
        None => None,
    };
    let articles = articles::newest(Article::published().limit(NEWEST)).await?;

    Ok(inertia::render("Home", props! { page, articles }))
}
