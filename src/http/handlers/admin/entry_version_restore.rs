//! Bringing back an earlier version of an entry, as a new version of it.

use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::routing::Bound;
use laravel::validation::InvalidInput;
use serde_json::{Map, Value};

use super::entries;
use super::entry_versions::VersionParams;
use crate::content::{AnyField, Fields, Publishable};
use crate::models::User;

/// Registers a publishable content type's restore route under `/{M::ADMIN_PATH}`.
#[track_caller]
pub fn routes<M: Publishable>(route: &mut Router) {
    route.post(
        &format!("/{}/{{{}}}/versions/{{version}}/restore", M::ADMIN_PATH, M::PARAMETER),
        store::<M>,
    );
}

/// Saves the version again. When today's checks refuse it, nothing changes and the editor is sent
/// back with the field and the reason under `restore`.
pub async fn store<M: Publishable>(
    Bound(mut entry): Bound<M>,
    Params(params): Params<VersionParams>,
    Authenticated(user): Authenticated<User>,
    request: Request,
) -> laravel::Result<Redirect> {
    let (_, seen): (Map<String, Value>, _) = entries::form(&request)?;
    let restored = match Fields::<M>::restore(&mut entry, params.version, seen, user.id).await {
        Ok(restored) => restored,
        Err(error) => return Err(refusal::<M>(error)),
    };

    let mut message = "Version restored.".to_owned();
    if restored.held {
        message.push_str(" Visitors see it once you press Publish changes.");
    }
    if !restored.gone.is_empty() {
        message = format!(
            "{message} Left out, as it was deleted since: {}.",
            restored.gone.join(", ")
        );
    }
    if let Some(address) = restored.kept_address {
        message = format!("{message} The old address “{address}” is taken now, so it keeps its current one.");
    }

    Ok(redirect!(entries::edit::<M>, &entry).with("status", message))
}

/// Names each refused field by its label, under the one key the history's buttons show.
fn refusal<M: Publishable>(error: laravel::Error) -> laravel::Error {
    let Some(invalid) = error.downcast_ref::<InvalidInput>() else {
        return error;
    };
    let fields = M::fields();
    let mut refused = InvalidInput::new();
    for (path, messages) in invalid.errors() {
        if path == "updated_at" {
            for message in messages {
                refused.add("updated_at", message.clone());
            }
            continue;
        }
        let name = path.split('.').next().unwrap_or(path);
        let label = fields
            .iter()
            .find(|field| field.name() == name)
            .map_or(name, |field: &dyn AnyField<M>| field.label());
        for message in messages {
            refused.add("restore", format!("{label}: {message}"));
        }
    }
    refused.into()
}
