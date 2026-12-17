use laravel::head::Head;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::routing::{Bound, Handler};
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::content::{ContentType, ContentTypeProps, Fields, Publication, SCHEMA_VERSION, State};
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
struct Row<K> {
    id: K,
    title: String,
    public_url: Option<String>,
    publication: Option<Publication>,
    updated_at: Timestamp,
}

/// `q` searches titles, ignoring capitals. `status` narrows a type that publishes.
#[laravel::query]
#[derive(Serialize)]
pub struct IndexQuery {
    #[validate(max_length(255))]
    q: Option<String>,
    status: Option<State>,
}

pub async fn index<M: ContentType>(Query(mut query): Query<IndexQuery>) -> laravel::Result<Page> {
    // Dropped here so that a blank search, or a status on a type without one, reaches neither the
    // page links nor the form.
    query.q = query.q.filter(|q| !q.is_empty());
    let statuses: Vec<State> = [State::Draft, State::Scheduled, State::Published]
        .into_iter()
        .filter(|state| M::status_is(*state).is_some())
        .collect();
    query.status = query.status.filter(|status| statuses.contains(status));

    let mut found = M::admin_index();
    if let Some(q) = &query.q {
        found = found.filter(M::title_column().contains(q));
    }
    if let Some(status) = query.status.and_then(M::status_is) {
        found = found.filter(status);
    }

    let content_type = ContentTypeProps::of::<M>();
    let page = found
        .paginate(PER_PAGE)
        .await?
        .on_each_side(1)
        .with_path(content_type.admin_path.clone())
        .appends(&query)
        .map(|entry| Row {
            id: M::META.key.get(&entry).clone(),
            title: entry.title().to_owned(),
            public_url: entry.public_url(),
            publication: entry.publication(),
            updated_at: entry.updated_at(),
        });
    let links = page_links(&page)?;

    Ok(inertia::render(
        "Admin/Entries/Index",
        props! {
            contentType => content_type,
            entries => page.into_items(),
            links,
            statuses,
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

pub async fn store<M: ContentType>(request: Request) -> laravel::Result<Redirect> {
    let entry = Fields::<M>::store(request.parse()?).await?;

    Ok(redirect!(edit::<M>, &entry).with("status", M::CREATED_MESSAGE))
}

pub async fn edit<M: ContentType>(Bound(entry): Bound<M>) -> laravel::Result<Page> {
    let fields = M::fields();
    let schema = fields.schema(Some(&entry))?;
    let entry = fields.entry(&entry).await?;

    Ok(inertia::render(
        "Admin/Entries/Edit",
        props! {
            contentType => ContentTypeProps::of::<M>(),
            schemaVersion => SCHEMA_VERSION,
            fields => schema,
            entry,
        },
    ))
}

pub async fn update<M: ContentType>(Bound(mut entry): Bound<M>, request: Request) -> laravel::Result<Redirect> {
    let mut input: Map<String, Value> = request.parse()?;
    let seen = input.remove("updated_at");
    let Some(seen) = seen.and_then(|seen| seen.as_str()?.parse::<Timestamp>().ok()) else {
        invalid!(updated_at => "This form is out of date. Reload the page, then try again.");
    };

    Fields::<M>::save(input, &mut entry, seen).await?;

    Ok(redirect!(edit::<M>, &entry).with("status", M::UPDATED_MESSAGE))
}
