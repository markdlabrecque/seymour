use laravel::auth::Authenticated;
use laravel::db;
use laravel::model::UpdateBuilder;
use laravel::prelude::*;
use laravel::routing::Bound;
use laravel::time::Timestamp;
use laravel::validation::invalid;

use super::entries;
use crate::content::{self, ContentType, Fields, Publishable, Saver, Status, versions};
use crate::models::{PreviewLink, User, VersionKind};

/// Registers a publishable content type's publication routes under `/{M::ADMIN_PATH}`.
#[track_caller]
pub fn routes<M: Publishable>(route: &mut Router) {
    let member = format!("/{}/{{{}}}/publication", M::ADMIN_PATH, M::PARAMETER);

    route.post(&member, store::<M>);
    route.delete(&member, destroy::<M>);
}

#[laravel::input]
#[validate(authenticated)]
pub struct PublicationInput {
    /// When the entry should go live; now when left out.
    publish_at: Option<Timestamp>,
}

pub async fn store<M: Publishable>(
    Bound(mut entry): Bound<M>,
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<PublicationInput>,
) -> laravel::Result<Redirect> {
    let label = M::LABEL;
    if let Some(publish_at) = input.publish_at {
        if !entry.can_schedule() {
            let message = format!(
                "Only a {} that has never been live can be scheduled.",
                label.to_lowercase()
            );
            invalid!(publish_at => message);
        }
        if publish_at <= laravel::now().timestamp() {
            invalid!(publish_at => "Choose a time in the future.");
        }
    }

    db::transaction(async |_| {
        entry = <M as ContentType>::query()
            .lock_for_update()
            .find_or_fail(*M::META.key.get(&entry))
            .await?;
        // Publishing a live entry again, as a stale tab can, puts nothing new live.
        let goes_live = input.publish_at.is_none() && !entry.is_published();
        let first_time = !entry.was_published();
        let mut update = UpdateBuilder::new(&mut entry).set(M::status_column(), Status::Published);
        if first_time {
            let published_at = input.publish_at.unwrap_or_else(|| laravel::now().timestamp());
            update = update.set(M::published_at_column(), Some(published_at));
        }
        update.await?;
        if goes_live {
            let saver = Saver {
                user_id: user.id,
                kind: VersionKind::Published,
            };
            versions::record(&entry, &saver).await?;
        }
        Ok(())
    })
    .await?;

    let done = if input.publish_at.is_some() {
        "scheduled"
    } else {
        "published"
    };

    Ok(redirect!(entries::edit::<M>, &entry).with("status", format!("{label} {done}.")))
}

/// Unpublishes a live entry, or cancels the schedule of one that isn't live yet. Held edits go into
/// the draft, so nothing an editor wrote is left waiting on an entry that can't publish it.
pub async fn destroy<M: Publishable>(
    Bound(mut entry): Bound<M>,
    Authenticated(user): Authenticated<User>,
) -> laravel::Result<Redirect> {
    let (never_live, gone) = db::transaction(async |_| {
        // Locked first, so that no edit can be held between reading the copy and saving it.
        entry = <M as ContentType>::query()
            .lock_for_update()
            .find_or_fail(*M::META.key.get(&entry))
            .await?;
        let overlay = Fields::<M>::with_held(&entry).await?;
        if overlay.held.is_some() {
            let seen = content::version(&entry).await?;
            let saver = Saver {
                user_id: user.id,
                kind: VersionKind::Saved,
            };
            Fields::<M>::save(overlay.values, &mut entry, seen, Some(&saver)).await?;
        }

        let never_live = entry.goes_live_later();
        let mut update = UpdateBuilder::new(&mut entry).set(M::status_column(), Status::Draft);
        if never_live {
            update = update.set(M::published_at_column(), None::<Timestamp>);
        }
        update.await?;
        // A link made for this draft or these held edits must not show the next draft.
        if !never_live {
            PreviewLink::of::<M>(*M::META.key.get(&entry)).delete().await?;
        }
        Ok((never_live, overlay.gone))
    })
    .await?;

    let mut message = if never_live {
        format!("{} schedule cancelled.", M::LABEL)
    } else if M::RESERVES_ADDRESS {
        format!("{} unpublished. Its address stays reserved.", M::LABEL)
    } else {
        format!("{} unpublished.", M::LABEL)
    };
    if !gone.is_empty() {
        message = format!("{message} Left out, as it was deleted: {}.", gone.join(", "));
    }

    Ok(redirect!(entries::edit::<M>, &entry).with("status", message))
}
