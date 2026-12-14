use laravel::db::col;
use laravel::prelude::*;
use serde::Serialize;

use crate::content::fields::Referenceable;

const LIMIT: u64 = 20;

/// Registers the route a reference widget searches for targets of type `T`.
#[track_caller]
pub fn routes<T: Referenceable>(route: &mut Router) {
    route.get(&format!("/{}/options", T::ADMIN_PATH), index::<T>);
}

/// `q` searches titles. `id` asks for the one entry a form already holds.
#[laravel::query]
pub struct OptionsQuery {
    #[validate(max_length(255))]
    q: Option<String>,
    id: Option<u64>,
}

#[derive(Serialize)]
pub struct EntryOption {
    id: u64,
    title: String,
}

pub async fn index<T: Referenceable>(Query(query): Query<OptionsQuery>) -> laravel::Result<Json<Vec<EntryOption>>> {
    let mut found = T::query()
        .order_by(T::title_column().asc())
        .order_by(col(T::META.key.name()).asc())
        .limit(LIMIT);
    if let Some(id) = query.id {
        found = found.filter(col(T::META.key.name()).eq(id));
    }
    if let Some(q) = query.q {
        found = found.filter(T::title_column().contains(q));
    }

    let options = found
        .get()
        .await?
        .iter()
        .map(|entry| EntryOption {
            id: *T::META.key.get(entry),
            title: entry.title().to_owned(),
        })
        .collect();

    Ok(Json(options))
}
