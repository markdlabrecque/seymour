use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::content::Fields;
use crate::models::{Article, Status};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    id: u64,
    title: String,
    slug: String,
    status: Status,
    updated_at: Timestamp,
}

#[laravel::auth::page(home)]
pub async fn index() -> laravel::Result<Page> {
    let articles: Vec<Row> = Article::query()
        .order_by(Article::updated_at.desc())
        .order_by(Article::id.desc())
        .get()
        .await?
        .into_iter()
        .map(|article| Row {
            id: article.id,
            title: article.title,
            slug: article.slug,
            status: article.status,
            updated_at: article.updated_at,
        })
        .collect();

    Ok(inertia::render("Admin/Articles/Index", props! { articles }))
}

pub async fn create() -> Page {
    inertia::render("Admin/Articles/Create", props! {})
}

pub async fn store(request: Request) -> laravel::Result<Redirect> {
    let input = Fields::<Article>::validate(request.parse()?, None).await?;

    let article = input.create().await?;

    Ok(redirect!(edit, &article).with("status", "Draft saved."))
}

pub async fn edit(article: Article) -> Page {
    inertia::render("Admin/Articles/Edit", props! { article })
}

pub async fn update(mut article: Article, request: Request) -> laravel::Result<Redirect> {
    let input = Fields::<Article>::validate(request.parse()?, Some(&article)).await?;

    input.update(&mut article).await?;

    Ok(redirect!(edit, &article).with("status", "Changes saved."))
}
