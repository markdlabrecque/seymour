//! A live entry's held edits: keep the sent values, publish the sent values, or discard the copy.

use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::routing::Bound;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde_json::{Map, Value};

use super::entries;
use crate::content::{Fields, Publishable};
use crate::models::User;

/// Registers a publishable content type's held-edit routes under `/{M::ADMIN_PATH}`.
#[track_caller]
pub fn routes<M: Publishable>(route: &mut Router) {
    let member = format!("/{}/{{{}}}/held-edit", M::ADMIN_PATH, M::PARAMETER);

    route.put(&member, update::<M>);
    route.post(&member, store::<M>);
    route.delete(&member, destroy::<M>);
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

    Ok(redirect!(entries::edit::<M>, &entry).with("status", "Edits held."))
}

/// Publishes the sent values, which replaces any held copy.
pub async fn store<M: Publishable>(Bound(mut entry): Bound<M>, request: Request) -> laravel::Result<Redirect> {
    live(&entry)?;
    let (input, seen) = entries::form(&request)?;
    Fields::<M>::save(input, &mut entry, seen).await?;

    Ok(redirect!(entries::edit::<M>, &entry).with("status", M::UPDATED_MESSAGE))
}

pub async fn destroy<M: Publishable>(Bound(mut entry): Bound<M>, request: Request) -> laravel::Result<Redirect> {
    live(&entry)?;
    let (_, seen): (Map<String, Value>, Timestamp) = entries::form(&request)?;
    Fields::<M>::discard(&mut entry, seen).await?;

    Ok(redirect!(entries::edit::<M>, &entry).with("status", "Held edits discarded."))
}

/// A draft or scheduled entry has nothing live to protect, so its saves go straight to it.
fn live<M: Publishable>(entry: &M) -> laravel::Result<()> {
    if !entry.is_published() {
        let message = format!("Only a live {} can hold edits.", M::LABEL.to_lowercase());
        invalid!(publication => message);
    }
    Ok(())
}
