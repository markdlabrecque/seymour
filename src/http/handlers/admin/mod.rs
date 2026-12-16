use laravel::inertia;
use serde::Serialize;

use crate::content::{ContentType, ContentTypeProps};
use crate::models::{Article, Page, Tag};

pub mod article_tags;
pub mod entries;
pub mod entry_options;
pub mod entry_publication;
pub mod media;
pub mod media_entries;

/// Where editors land after signing in: the article list.
#[laravel::auth::page(home)]
pub async fn home() -> laravel::Result<inertia::Page> {
    entries::index::<Article>().await
}

/// A link in the admin navigation.
#[derive(Serialize)]
pub struct NavLink {
    pub label: &'static str,
    pub href: String,
}

/// The admin navigation: one link per content type, then the media library.
#[must_use]
pub fn nav() -> Vec<NavLink> {
    let media = NavLink {
        label: "Media",
        href: "/admin/media".to_owned(),
    };

    vec![link::<Article>(), link::<Page>(), link::<Tag>(), media]
}

fn link<M: ContentType>() -> NavLink {
    NavLink {
        label: M::PLURAL,
        href: ContentTypeProps::of::<M>().admin_path,
    }
}
