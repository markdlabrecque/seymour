//! Full-text search over the words of articles and pages. What is indexed and how matches are
//! ranked and quoted is defined by the SQL functions of the `add_text_search` migration, as
//! changed by `search_words_in_tags`.

use std::collections::HashMap;

use laravel::db::{self, Condition};
use serde::Serialize;

/// A run of an extract, `marked` where it is a word that was searched for.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Segment {
    text: String,
    marked: bool,
}

impl Segment {
    #[must_use]
    pub fn unmarked(text: String) -> Self {
        Self { text, marked: false }
    }
}

/// Entries of `table` that hold every word of `terms`, in the entry itself or its rows.
#[must_use]
pub fn matches(table: &str, terms: &str) -> Condition {
    db::raw!("search_document({table}, id, search) @@ search_query({terms})").into()
}

/// What quotes the words around `terms` in each of `ids` that holds any of them outside its title.
///
/// # Errors
///
/// When the database can't be read.
pub async fn extracts(table: &str, ids: &[u64], terms: &str) -> laravel::Result<HashMap<u64, Vec<Segment>>> {
    let ids = ids.iter().map(|&id| i64::try_from(id)).collect::<Result<Vec<_>, _>>()?;
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let rows = db::query!(
        "select id, search_extract({table}, id, {terms}) as extract from unnest(array[{...ids}]::bigint[]) as id"
    )
    .select()
    .await?;

    let mut extracts = HashMap::new();
    for row in rows {
        if let Some(extract) = row.try_get::<Option<String>>("extract")? {
            extracts.insert(u64::try_from(row.try_get::<i64>("id")?)?, segments(&extract));
        }
    }

    Ok(extracts)
}

/// Splits an extract at the control characters around each matched word, so that the page draws
/// the marks itself and none of the text is ever read as HTML.
fn segments(extract: &str) -> Vec<Segment> {
    extract
        .split('\u{2}')
        .enumerate()
        .flat_map(|(index, piece)| match piece.split_once('\u{3}') {
            Some((marked, rest)) if index > 0 => [(marked, true), (rest, false)],
            _ => [(piece, false), ("", false)],
        })
        .filter(|(text, _)| !text.is_empty())
        .map(|(text, marked)| Segment {
            text: text.to_owned(),
            marked,
        })
        .collect()
}
