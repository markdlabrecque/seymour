use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::content::Status;
use crate::models::Article;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    title: String,
    slug: String,
    published_at: Option<Timestamp>,
}

pub async fn index() -> laravel::Result<Page> {
    let articles: Vec<Summary> = Article::query()
        .filter(Article::status.eq(Status::Published))
        .order_by(Article::published_at.desc())
        .order_by(Article::id.desc())
        .get()
        .await?
        .into_iter()
        .map(|article| Summary {
            title: article.title,
            slug: article.slug,
            published_at: article.published_at,
        })
        .collect();

    Ok(inertia::render("Articles/Index", props! { articles }))
}

pub async fn show(Params(slug): Params<String>) -> laravel::Result<Page> {
    let article = Article::query()
        .filter(Article::status.eq(Status::Published))
        .filter(Article::slug.eq(slug))
        .first_or_fail()
        .await?;

    Ok(inertia::render(
        "Articles/Show",
        props! {
            bodyHtml => article.body.to_html(),
            article => Summary {
                title: article.title,
                slug: article.slug,
                published_at: article.published_at,
            },
        },
    ))
}
