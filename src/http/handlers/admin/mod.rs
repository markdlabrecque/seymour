use laravel::auth::Auth;
use laravel::db;
use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde::Serialize;
use serde_json::json;

use crate::content::{self, ContentType, ContentTypeProps, Fields};
use crate::http::handlers::pages;
use crate::models::{Article, Page, Tag, User};

pub mod account;
pub mod account_accent;
pub mod article_preview;
pub mod article_tags;
pub mod article_version;
pub mod entries;
pub mod entry_held_edit;
pub mod entry_options;
pub mod entry_preview_link;
pub mod entry_publication;
pub mod entry_version_restore;
pub mod entry_versions;
pub mod media;
pub mod media_entries;
pub mod page_menu;
pub mod page_preview;
pub mod page_version;
pub mod settings;

/// Where editors land after signing in: the article list.
#[laravel::auth::page(home)]
pub async fn home(query: Query<entries::IndexQuery>) -> laravel::Result<inertia::Page> {
    entries::index::<Article>(query).await
}

/// Who a preview's bar speaks to.
pub enum Bar {
    /// A signed-in editor at the admin preview.
    Editor,
    /// Anyone holding a shared link; `edit_url` only for a signed-in editor.
    Shared { edit_url: Option<String> },
}

/// Draws `entry`'s public page through `render`, with its held edits when it has them.
///
/// The held edits are saved as a publish would save them, in a transaction that is always rolled
/// back: the page is drawn from the same queries visitors get, and nothing of the save is kept.
/// A shared preview of content that no longer passes validation is not found.
pub(crate) async fn preview<M: ContentType, T>(
    mut entry: M,
    bar: Bar,
    render: impl AsyncFnOnce(M) -> laravel::Result<T>,
) -> laravel::Result<T> {
    let shared = matches!(bar, Bar::Shared { .. });
    let overlay = Fields::<M>::with_held(&entry).await?;
    if overlay.held.is_none() {
        if shared {
            not_found_when_invalid(Fields::<M>::validate(overlay.values, Some(&entry)).await)?;
        }
        share_preview_props(&entry, bar, false)?;
        return render(entry).await;
    }
    share_preview_props(&entry, bar, true)?;

    let mut transaction = db::begin().await?;
    let drawn = transaction
        .scope(async |_| {
            let seen = content::version(&entry).await?;
            let saved = Fields::<M>::save(overlay.values, &mut entry, seen, None).await;
            if shared {
                not_found_when_invalid(saved)?;
            } else {
                saved?;
            }
            // Read here because the lazy prop is worked out after the rollback, without the edits.
            inertia::share("siteNav", pages::site_nav().await?)?;
            render(entry).await
        })
        .await;
    transaction.rollback().await?;
    drawn
}

fn not_found_when_invalid<T>(result: laravel::Result<T>) -> laravel::Result<()> {
    match result {
        Err(error) if error.is::<InvalidInput>() => Err(laravel::abort(404)),
        Err(error) => Err(error),
        Ok(_) => Ok(()),
    }
}

/// What a preview adds to a public page: the bar's link back to the editor, whether it shows held
/// edits and whether it is a shared link, and the public header's links, which
/// `HandleInertiaRequests` leaves out of admin addresses.
fn share_preview_props<M: ContentType>(entry: &M, bar: Bar, held: bool) -> laravel::Result<()> {
    let mut preview = match bar {
        Bar::Editor => json!({ "editUrl": edit_url(entry) }),
        Bar::Shared { edit_url: None } => json!({ "shared": true }),
        Bar::Shared { edit_url: Some(url) } => json!({ "shared": true, "editUrl": url }),
    };
    if held {
        preview["held"] = json!(true);
    }
    inertia::share("preview", preview)?;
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
