//! What a shared preview link shows: the draft or held edits it was made for, the public page once
//! that is live, and nothing otherwise.

use laravel::auth::Auth;
use laravel::inertia;
use laravel::model::Model;
use laravel::prelude::*;

use crate::content::{ContentType, Publishable};
use crate::http::handlers::{admin, articles, pages};
use crate::models::{Article, HeldEdit, Page, PreviewLink, User};

pub async fn show(auth: Auth<User>, Params(token): Params<String>) -> laravel::Result<Response> {
    let shown = resolve_token(&auth, token).await;
    if shown.is_err() {
        // The error page has no header, so a miss must not load the header's links.
        inertia::share("siteNav", inertia::null())?;
    }
    shown
}

async fn resolve_token(auth: &Auth<User>, token: String) -> laravel::Result<Response> {
    let link = PreviewLink::query()
        .filter(PreviewLink::token.eq(token))
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))?;

    match link.entry_type.as_str() {
        table if table == Article::META.table => resolve(auth, &link, articles::render).await,
        table if table == Page::META.table => resolve(auth, &link, async |page: Page| pages::render(&page).await).await,
        _ => Err(laravel::abort(404)),
    }
}

async fn resolve<M: Publishable, T: IntoResponse>(
    auth: &Auth<User>,
    link: &PreviewLink,
    render: impl AsyncFnOnce(M) -> laravel::Result<T>,
) -> laravel::Result<Response> {
    let entry = <M as ContentType>::query()
        .find(link.entry_id)
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    let live = entry.is_published();
    let held = HeldEdit::of::<M>(link.entry_id).first().await?.map(|held| held.id);

    let previews = match link.held_edit_id {
        None => !live,
        Some(_) if !live => return Err(laravel::abort(404)),
        // A discard deletes the link, so a held copy that has gone was published.
        Some(id) => held == Some(id),
    };
    if !previews {
        let url = entry.public_url().ok_or_else(|| laravel::abort(404))?;
        return Ok(Redirect::to(url).into_response());
    }

    let edit_url = auth.check().await?.then(|| admin::edit_url(&entry));
    let page = Box::pin(admin::preview(entry, admin::Bar::Shared { edit_url }, render)).await?;
    Ok(page.into_response())
}
