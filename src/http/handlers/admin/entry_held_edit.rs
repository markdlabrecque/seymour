//! A live entry's held edits: see what they change, keep the sent values, publish the sent values,
//! or discard the copy.

use laravel::auth::Authenticated;
use laravel::head::Head;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::routing::Bound;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde_json::{Map, Value, json};

use super::{edit_url, entries};
use crate::content::{ContentTypeProps, Fields, Publishable, Saver};
use crate::models::{User, VersionKind};

/// What a save of a live entry answers: it is held, not published.
pub(super) const HELD_MESSAGE: &str = "Changes saved. Visitors see them once you press Publish changes.";

/// Registers a publishable content type's held-edit routes under `/{M::ADMIN_PATH}`.
#[track_caller]
pub fn routes<M: Publishable>(route: &mut Router) {
    let member = format!("/{}/{{{}}}/held-edit", M::ADMIN_PATH, M::PARAMETER);

    let label = M::LABEL.to_lowercase();

    route
        .get(&member, show::<M>)
        .with_head(Head::new().title(format!("Changes to {label}")));
    route.put(&member, update::<M>);
    route.post(&member, store::<M>);
    route.delete(&member, destroy::<M>);
}

/// What publishing the held copy would change. An entry without one goes to its edit page.
pub async fn show<M: Publishable>(Bound(entry): Bound<M>) -> laravel::Result<Response> {
    let changes = match Fields::<M>::changes(&entry).await? {
        Some(changes) if entry.is_published() => changes,
        _ => return Ok(redirect!(entries::edit::<M>, &entry).into_response()),
    };

    Ok(inertia::render(
        "Admin/Entries/Changes",
        props! {
            contentType => ContentTypeProps::of::<M>(),
            entry => json!({ "id": M::META.key.get(&entry), "title": entry.title() }),
            editUrl => edit_url(&entry),
            changes => changes.changes,
            leftOut => changes.gone,
        },
    )
    .into_response())
}

/// Holds the sent values without showing them to visitors.
pub async fn update<M: Publishable>(
    Bound(mut entry): Bound<M>,
    Authenticated(user): Authenticated<User>,
    request: Request,
) -> laravel::Result<Redirect> {
    live(&entry)?;
    let (input, seen) = entries::form(&request)?;
    Fields::<M>::keep(input, &mut entry, seen, user.id).await?;

    Ok(redirect!(entries::edit::<M>, &entry).with("status", HELD_MESSAGE))
}

/// Publishes the sent values, which replaces any held copy.
pub async fn store<M: Publishable>(
    Bound(mut entry): Bound<M>,
    Authenticated(user): Authenticated<User>,
    request: Request,
) -> laravel::Result<Redirect> {
    live(&entry)?;
    let (input, seen) = entries::form(&request)?;
    let saver = Saver {
        user_id: user.id,
        kind: VersionKind::Published,
    };
    Fields::<M>::save(input, &mut entry, seen, Some(&saver)).await?;

    Ok(redirect!(entries::edit::<M>, &entry).with("status", "Changes published."))
}

pub async fn destroy<M: Publishable>(Bound(mut entry): Bound<M>, request: Request) -> laravel::Result<Redirect> {
    live(&entry)?;
    let (_, seen): (Map<String, Value>, Timestamp) = entries::form(&request)?;
    Fields::<M>::discard(&mut entry, seen).await?;

    Ok(redirect!(entries::edit::<M>, &entry).with("status", "Edits discarded. The form shows what is live."))
}

/// A draft or scheduled entry has nothing live to protect, so its saves go straight to it.
fn live<M: Publishable>(entry: &M) -> laravel::Result<()> {
    if !entry.is_published() {
        let message = format!("Only a live {} can hold edits.", M::LABEL.to_lowercase());
        invalid!(publication => message);
    }
    Ok(())
}
