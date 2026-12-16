use laravel::head::Head;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::routing::{Bound, Handler};
use laravel::time::Timestamp;
use serde::Serialize;

use crate::content::{ContentType, ContentTypeProps, Fields, Publication, SCHEMA_VERSION};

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
struct Row<'a, K> {
    id: &'a K,
    title: String,
    public_url: Option<String>,
    publication: Option<Publication>,
    updated_at: Timestamp,
}

pub async fn index<M: ContentType>() -> laravel::Result<Page> {
    let found = M::admin_index().get().await?;
    let entries: Vec<_> = found
        .iter()
        .map(|entry| Row {
            id: M::META.key.get(entry),
            title: entry.title().to_owned(),
            public_url: entry.public_url(),
            publication: entry.publication(),
            updated_at: entry.updated_at(),
        })
        .collect();

    Ok(inertia::render(
        "Admin/Entries/Index",
        props! { contentType => ContentTypeProps::of::<M>(), entries },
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
    let input = Fields::<M>::validate(request.parse()?, None).await?;

    let entry = input.create().await?;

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
    let input = Fields::<M>::validate(request.parse()?, Some(&entry)).await?;

    input.update(&mut entry).await?;

    Ok(redirect!(edit::<M>, &entry).with("status", M::UPDATED_MESSAGE))
}
