use std::collections::HashMap;

use laravel::db::{self, col};
use laravel::inertia::{self, Page as InertiaPage, props};
use laravel::model::Model;
use laravel::prelude::*;
use serde::Serialize;

use crate::content::Publishable;
use crate::content::search::{self, Segment};
use crate::models::{Article, Page};
use crate::support::{RichText, page_links};

const PER_PAGE: u64 = 20;

/// How many characters of a longer search are read.
const MAX_QUERY_CHARS: usize = 200;

#[laravel::query]
#[derive(Serialize)]
pub struct SearchQuery {
    q: Option<String>,
}

/// Which entry one row of the ranked list is.
#[derive(Serialize, db::FromRow)]
struct Found {
    kind: String,
    id: i64,
}

#[derive(Serialize)]
struct Hit {
    #[serde(rename = "type")]
    kind: &'static str,
    title: String,
    url: String,
    extract: Vec<Segment>,
}

/// The published articles and pages that match `q`, best first. Only the entries and their rows
/// are read, so an edit that is held and not published can't be found.
pub async fn show(Query(mut query): Query<SearchQuery>) -> laravel::Result<InertiaPage> {
    query.q = query.q.as_deref().and_then(terms);
    let Some(q) = &query.q else {
        return Ok(inertia::render(
            "Search",
            props! { q => query.q, results => Vec::<Hit>::new(), links => Vec::<()>::new() },
        ));
    };

    let page = db::union_all([matching::<Article>(q), matching::<Page>(q)])
        // The title as typed, then by rank, then the newest.
        .order_by(col("in_title").desc())
        .order_by(col("rank").desc())
        .order_by(col("published_at").desc())
        .order_by(col("kind"))
        .order_by(col("id").desc())
        .paginate::<Found>(PER_PAGE)
        .await?
        .on_each_side(1)
        .with_path("/search")
        .appends(&query);

    let found = page
        .items()
        .iter()
        .map(|row| Ok((row.kind.as_str(), u64::try_from(row.id)?)))
        .collect::<laravel::Result<Vec<_>>>()?;
    let links = page_links(&page)?;

    let mut articles = hits::<Article>(&found, q, "Article", |article| {
        article
            .summary
            .clone()
            .unwrap_or_else(|| article.body.excerpt(RichText::DESCRIPTION_CHARS))
    })
    .await?;
    let mut pages = hits::<Page>(&found, q, "Page", |page| page.body.excerpt(RichText::DESCRIPTION_CHARS)).await?;
    let results: Vec<Hit> = found
        .iter()
        .filter_map(|(kind, id)| {
            if *kind == Article::META.table {
                articles.remove(id)
            } else {
                pages.remove(id)
            }
        })
        .collect();

    Ok(inertia::render("Search", props! { q => query.q, results, links }))
}

/// What is searched for, or `None` for a search with nothing in it.
fn terms(q: &str) -> Option<String> {
    // PostgreSQL refuses a NUL in any text.
    let cut: String = q.chars().filter(|&c| c != '\0').take(MAX_QUERY_CHARS).collect();
    let cut = cut.trim();

    (!cut.is_empty()).then(|| cut.to_owned())
}

/// The live entries of one type that match `q`, with what orders them among both types. As in the
/// admin, part of a title matches too.
fn matching<M: Publishable + Model<Key = u64>>(q: &str) -> db::Builder {
    let table = M::META.table;

    db::table(table)
        .select((
            db::raw!("{table}::text").alias("kind"),
            col("id"),
            col("published_at"),
            db::raw!("strpos(lower(title), lower({q})) > 0").alias("in_title"),
            db::raw!("ts_rank(search_document({table}, id, search), plainto_tsquery(search_config(), {q}))")
                .alias("rank"),
        ))
        .filter(M::is_live())
        .filter(M::title_column().contains(q) | search::matches(table, q))
}

/// The results of one type among `found`, by id. `opening` stands in for the extract of an entry
/// that matches only in its title.
async fn hits<M: Publishable + Model<Key = u64>>(
    found: &[(&str, u64)],
    q: &str,
    kind: &'static str,
    opening: impl Fn(&M) -> String,
) -> laravel::Result<HashMap<u64, Hit>> {
    let ids: Vec<u64> = found
        .iter()
        .filter(|&&(table, _)| table == M::META.table)
        .map(|&(_, id)| id)
        .collect();
    if ids.is_empty() {
        return Ok(HashMap::new());
    }

    let mut extracts = search::extracts(M::META.table, &ids, q).await?;
    // Asked again for live entries only: one may have been unpublished since it matched.
    let entries = M::published().filter(col("id").is_in(ids)).get().await?;

    Ok(entries
        .into_iter()
        .filter_map(|entry| {
            let id = *M::META.key.get(&entry);
            let extract = extracts
                .remove(&id)
                .unwrap_or_else(|| vec![Segment::unmarked(opening(&entry))]);
            Some((
                id,
                Hit {
                    kind,
                    title: entry.title().to_owned(),
                    url: entry.public_url()?,
                    extract,
                },
            ))
        })
        .collect())
}
