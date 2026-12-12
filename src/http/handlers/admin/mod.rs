use laravel::inertia::Page;
use serde::Serialize;

use crate::content::{ContentType, ContentTypeProps};
use crate::models::Article;

pub mod article_publication;
pub mod entries;

/// Where editors land after signing in: the article list.
#[laravel::auth::page(home)]
pub async fn home() -> laravel::Result<Page> {
    entries::index::<Article>().await
}

/// A link in the admin navigation.
#[derive(Serialize)]
pub struct NavLink {
    pub label: &'static str,
    pub href: String,
}

/// The admin navigation: one link per content type.
#[must_use]
pub fn nav() -> Vec<NavLink> {
    vec![link::<Article>()]
}

fn link<M: ContentType>() -> NavLink {
    NavLink {
        label: M::PLURAL,
        href: ContentTypeProps::of::<M>().admin_path,
    }
}
