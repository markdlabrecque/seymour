use laravel::inertia;
use laravel::prelude::*;
use serde::Serialize;
use serde_json::json;

use crate::content::{ContentType, ContentTypeProps};
use crate::http::handlers::pages;
use crate::models::{Article, Page, Tag};

pub mod account;
pub mod article_preview;
pub mod article_tags;
pub mod entries;
pub mod entry_options;
pub mod entry_publication;
pub mod media;
pub mod media_entries;
pub mod page_preview;

/// Where editors land after signing in: the article list.
#[laravel::auth::page(home)]
pub async fn home(query: Query<entries::IndexQuery>) -> laravel::Result<inertia::Page> {
    entries::index::<Article>(query).await
}

/// What a preview adds to a public page: the bar's link back to the editor, and the public header's
/// links, which `HandleInertiaRequests` leaves out of admin addresses.
fn share_preview_props<M: ContentType>(entry: &M) -> laravel::Result<()> {
    let edit_url = format!("/admin/{}/{}/edit", M::ADMIN_PATH, M::META.key.get(entry));

    inertia::share("preview", json!({ "editUrl": edit_url }))?;
    inertia::share("siteNav", inertia::lazy(pages::site_nav))?;
    Ok(())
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
