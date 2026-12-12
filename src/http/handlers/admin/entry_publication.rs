use laravel::model::UpdateBuilder;
use laravel::prelude::*;
use laravel::routing::Bound;

use super::entries;
use crate::content::{Publishable, Status};

/// Registers a publishable content type's publication routes under `/{M::ADMIN_PATH}`.
#[track_caller]
pub fn routes<M: Publishable>(route: &mut Router) {
    let member = format!("/{}/{{{}}}/publication", M::ADMIN_PATH, M::PARAMETER);

    route.post(&member, store::<M>);
    route.delete(&member, destroy::<M>);
}

pub async fn store<M: Publishable>(Bound(mut entry): Bound<M>) -> laravel::Result<Redirect> {
    let first_time = !entry.was_published();
    let mut update = UpdateBuilder::new(&mut entry).set(M::status_column(), Status::Published);

    if first_time {
        update = update.set(M::published_at_column(), Some(laravel::now()));
    }
    update.await?;

    Ok(redirect!(entries::edit::<M>, &entry).with("status", format!("{} published.", M::LABEL)))
}

pub async fn destroy<M: Publishable>(Bound(mut entry): Bound<M>) -> laravel::Result<Redirect> {
    UpdateBuilder::new(&mut entry)
        .set(M::status_column(), Status::Draft)
        .await?;

    Ok(redirect!(entries::edit::<M>, &entry).with(
        "status",
        format!("{} unpublished. Its address stays reserved.", M::LABEL),
    ))
}
