use std::collections::{HashMap, HashSet};

use laravel::auth::Authenticated;
use laravel::db;
use laravel::head::Head;
use laravel::inertia::{self, Page, props};
use laravel::model::Model;
use laravel::prelude::*;
use laravel::routing::{Bound, Handler};
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::{Map, Value};

use super::{entry_held_edit, entry_versions};
use crate::content::search::{self, Segment};
use crate::content::{self, ContentType, ContentTypeProps, Fields, Publication, SCHEMA_VERSION, Saver, State};
use crate::models::{HeldEdit, User, VersionKind};
use crate::support::page_links;

const PER_PAGE: u64 = 50;

/// Registers a content type's admin routes under `/{M::ADMIN_PATH}`.
///
/// `index` is usually `index::<M>`. The admin home passes a concrete wrapper instead, because
/// `#[laravel::auth::page(home)]` can't mark a generic function.
#[track_caller]
pub fn routes<M, H, T>(route: &mut Router, index: H)
where
    M: ContentType,
    H: Handler<T>,
    T: 'static,
{
    let base = format!("/{}", M::ADMIN_PATH);
    let member = format!("{base}/{{{}}}", M::PARAMETER);
    let label = M::LABEL.to_lowercase();

    route.get(&base, index).with_head(Head::new().title(M::PLURAL));
    route
        .get(&format!("{base}/create"), create::<M>)
        .with_head(Head::new().title(format!("New {label}")));
    route.post(&base, store::<M>);
    route
        .get(&format!("{member}/edit"), edit::<M>)
        .with_head(Head::new().title(format!("Edit {label}")));
    route.put(&member, update::<M>);
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    id: u64,
    title: String,
    public_url: Option<String>,
    publication: Option<Publication>,
    /// Whether the entry has edits waiting to be published.
    held: bool,
    updated_at: Timestamp,
    /// The words around a search's match outside the title.
    extract: Option<Vec<Segment>>,
}

/// `q` searches titles, ignoring capitals, and the text of types that have it searched. `status` narrows a type that publishes.
#[laravel::query]
#[derive(Serialize)]
pub struct IndexQuery {
    #[validate(max_length(255))]
    q: Option<String>,
    status: Option<State>,
}

pub async fn index<M: ContentType + Model<Key = u64>>(Query(mut query): Query<IndexQuery>) -> laravel::Result<Page> {
    // Dropped here so that a blank search, or a status on a type without one, reaches neither the
    // page links nor the form.
    query.q = query.q.filter(|q| !q.is_empty());
    let statuses: Vec<State> = [State::Draft, State::Scheduled, State::Published]
        .into_iter()
        .filter(|state| M::status_is(*state).is_some())
        .collect();
    query.status = query.status.filter(|status| statuses.contains(status));

    let table = M::META.table;
    let mut found = M::admin_index();
    if let Some(q) = &query.q {
        let in_title = M::title_column().contains(q);
        found = if M::SEARCHES_TEXT {
            // Best match first: the title as typed, then by rank, then in the list's usual order.
            found
                .filter(in_title | search::matches(table, q))
                .unordered()
                .order_by(db::raw!("strpos(lower(title), lower({q})) > 0").desc())
                .order_by(db::raw!("ts_rank(search_document({table}, id, search), search_query({q}))").desc())
                .order_by(M::updated_at_column().desc())
                .order_by(db::raw!("id").desc())
        } else {
            found.filter(in_title)
        };
    }
    if let Some(status) = query.status.and_then(M::status_is) {
        found = found.filter(status);
    }

    let content_type = ContentTypeProps::of::<M>();
    let page = found.paginate(PER_PAGE).await?;
    let ids: Vec<u64> = page.items().iter().map(|entry| *M::META.key.get(entry)).collect();
    let held: HashSet<u64> = if ids.is_empty() {
        HashSet::new()
    } else {
        HeldEdit::query()
            .filter(HeldEdit::entry_type.eq(table.to_owned()))
            .filter(HeldEdit::entry_id.is_in(ids.clone()))
            .get()
            .await?
            .into_iter()
            .map(|held| held.entry_id)
            .collect()
    };
    let mut extracts = match &query.q {
        Some(q) if M::SEARCHES_TEXT => search::extracts(table, &ids, q).await?,
        _ => HashMap::new(),
    };
    let page = page
        .on_each_side(1)
        .with_path(content_type.admin_path.clone())
        .appends(&query)
        .map(|entry| Row {
            id: *M::META.key.get(&entry),
            title: entry.title().to_owned(),
            public_url: entry.public_url(),
            publication: entry.publication(),
            updated_at: entry.updated_at(),
            held: held.contains(M::META.key.get(&entry)),
            extract: extracts.remove(M::META.key.get(&entry)),
        });
    let links = page_links(&page)?;

    Ok(inertia::render(
        "Admin/Entries/Index",
        props! {
            menuPath => M::MENU.then(|| format!("{}/menu", content_type.admin_path)),
            contentType => content_type,
            entries => page.into_items(),
            links,
            statuses,
            searchesText => M::SEARCHES_TEXT,
            q => query.q,
            // `status` is the shared flash message, which this would replace.
            statusFilter => query.status,
        },
    ))
}

pub async fn create<M: ContentType>() -> laravel::Result<Page> {
    let fields = M::fields().schema(None)?;

    Ok(inertia::render(
        "Admin/Entries/Create",
        props! { contentType => ContentTypeProps::of::<M>(), schemaVersion => SCHEMA_VERSION, fields },
    ))
}

pub async fn store<M: ContentType>(
    Authenticated(user): Authenticated<User>,
    request: Request,
) -> laravel::Result<Redirect> {
    let saver = Saver {
        user_id: user.id,
        kind: VersionKind::Saved,
    };
    let entry = Fields::<M>::store(request.parse()?, Some(&saver)).await?;

    Ok(redirect!(edit::<M>, &entry).with("status", M::CREATED_MESSAGE))
}

pub async fn edit<M: ContentType>(Bound(entry): Bound<M>) -> laravel::Result<Page> {
    let history_url = M::KEEPS_VERSIONS.then(|| entry_versions::history_url(&entry));
    let fields = M::fields();
    let schema = fields.schema(Some(&entry))?;
    let mut entry_props = fields.entry(&entry).await?;
    let overlay = Fields::<M>::overlay(&entry, entry_props.values).await?;
    entry_props.values = overlay.values;
    entry_props.updated_at = content::version(&entry).await?;

    Ok(inertia::render(
        "Admin/Entries/Edit",
        props! {
            contentType => ContentTypeProps::of::<M>(),
            schemaVersion => SCHEMA_VERSION,
            fields => schema,
            entry => entry_props,
            held => overlay.held.is_some(),
            leftOut => overlay.gone,
            historyUrl => history_url,
        },
    ))
}

pub async fn update<M: ContentType>(
    Bound(mut entry): Bound<M>,
    Authenticated(user): Authenticated<User>,
    request: Request,
) -> laravel::Result<Redirect> {
    let (input, seen) = form(&request)?;

    // The entry's state when the save arrives decides, not the button pressed: a save from a form
    // opened before a scheduled entry went live is held too.
    if entry
        .publication()
        .is_some_and(|publication| publication.status == State::Published)
    {
        Fields::<M>::keep(input, &mut entry, seen, user.id).await?;
        return Ok(redirect!(edit::<M>, &entry).with("status", entry_held_edit::HELD_MESSAGE));
    }
    let saver = Saver {
        user_id: user.id,
        kind: VersionKind::Saved,
    };
    Fields::<M>::save(input, &mut entry, seen, Some(&saver)).await?;

    Ok(redirect!(edit::<M>, &entry).with("status", M::UPDATED_MESSAGE))
}

/// A submitted form and the version of the entry it was opened on.
pub(super) fn form(request: &Request) -> laravel::Result<(Map<String, Value>, Timestamp)> {
    let mut input: Map<String, Value> = request.parse()?;
    let seen = input.remove("updated_at");
    let Some(seen) = seen.and_then(|seen| seen.as_str()?.parse::<Timestamp>().ok()) else {
        invalid!(updated_at => "This form is out of date. Reload the page, then try again.");
    };

    Ok((input, seen))
}
