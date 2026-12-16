use laravel::prelude::*;

use crate::content::fields::suggestions;

/// `q` finds tags whose name contains it, ignoring capitals.
#[laravel::query]
pub struct SuggestionsQuery {
    #[validate(max_length(255))]
    q: Option<String>,
}

/// The tag names an editor can pick from, the ones on the most articles first.
pub async fn index(Query(query): Query<SuggestionsQuery>) -> laravel::Result<Json<Vec<String>>> {
    let names = suggestions(query.q.as_deref().unwrap_or_default()).await?;

    Ok(Json(names))
}
