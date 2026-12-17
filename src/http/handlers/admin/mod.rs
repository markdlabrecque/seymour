use laravel::auth::Auth;
use laravel::inertia;
use laravel::prelude::*;
use serde::Serialize;
use serde_json::json;

use crate::content::{ContentType, ContentTypeProps};
use crate::http::handlers::pages;
use crate::models::{Article, Page, Tag, User};

pub mod account;
pub mod article_preview;
pub mod article_tags;
pub mod entries;
pub mod entry_held_edit;
pub mod entry_options;
pub mod entry_publication;
pub mod media;
pub mod media_entries;
pub mod page_menu;
pub mod page_preview;
pub mod settings;

/// Where editors land after signing in: the article list.
#[laravel::auth::page(home)]
pub async fn home(query: Query<entries::IndexQuery>) -> laravel::Result<inertia::Page> {
    entries::index::<Article>(query).await
}

/// What a preview adds to a public page: the bar's link back to the editor, and the public header's
/// links, which `HandleInertiaRequests` leaves out of admin addresses.
fn share_preview_props<M: ContentType>(entry: &M) -> laravel::Result<()> {
    inertia::share("preview", json!({ "editUrl": edit_url(entry) }))?;
    inertia::share("siteNav", inertia::lazy(pages::site_nav))?;
    Ok(())
}

/// The address of `entry`'s edit form.
pub fn edit_url<M: ContentType>(entry: &M) -> String {
    format!("/admin/{}/{}/edit", M::ADMIN_PATH, M::META.key.get(entry))
}

/// Shares `entry`'s edit address with signed-in editors; signed-out requests must never carry an
/// admin address.
pub async fn share_edit_link<M: ContentType>(auth: &Auth<User>, entry: &M) -> laravel::Result<()> {
    if auth.check().await? {
        inertia::share("editUrl", edit_url(entry))?;
    }
    Ok(())
}

/// A link in the admin navigation.
#[derive(Serialize)]
pub struct NavLink {
    pub label: &'static str,
    pub href: String,
}

/// The admin navigation: one link per content type, then the media library and the settings.
#[must_use]
pub fn nav() -> Vec<NavLink> {
    let media = NavLink {
        label: "Media",
        href: "/admin/media".to_owned(),
    };
    let settings = NavLink {
        label: "Settings",
        href: "/admin/settings".to_owned(),
    };

    vec![link::<Article>(), link::<Page>(), link::<Tag>(), media, settings]
}

fn link<M: ContentType>() -> NavLink {
    NavLink {
        label: M::PLURAL,
        href: ContentTypeProps::of::<M>().admin_path,
    }
}
