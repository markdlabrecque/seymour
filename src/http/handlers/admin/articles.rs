use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde::Serialize;

use crate::models::{Article, Status};
use crate::support::RichText;

#[laravel::input(fills = Article)]
#[validate(authenticated)]
pub struct StoreArticle {
    #[validate(required, max_length(255))]
    pub title: String,
    #[transform(lowercase)]
    #[validate(
        required,
        max_length(255),
        regex(r"\A[a-z0-9]+(?:-[a-z0-9]+)*\z")
            .message("Use lowercase letters, numbers and single hyphens, like my-first-article."),
        unique(Article::slug)
    )]
    pub slug: String,
    #[validate(required)]
    pub body: RichText,
}

#[laravel::input(fills = Article)]
#[validate(authenticated)]
pub struct UpdateArticle {
    #[validate(required, max_length(255))]
    pub title: String,
    #[transform(lowercase)]
    #[validate(
        required,
        max_length(255),
        regex(r"\A[a-z0-9]+(?:-[a-z0-9]+)*\z")
            .message("Use lowercase letters, numbers and single hyphens, like my-first-article."),
        unique(Article::slug, ignore = route("article"))
    )]
    pub slug: String,
    #[validate(required)]
    pub body: RichText,
}

const BLANK_BODY: &str = "Write something in the body.";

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

pub async fn store(Valid(input): Valid<StoreArticle>) -> laravel::Result<Redirect> {
    if input.body.is_blank() {
        invalid!(body => BLANK_BODY);
    }

    let article = create!(Article { ..input }).await?;

    Ok(redirect!(edit, &article).with("status", "Draft saved."))
}

pub async fn edit(article: Article) -> Page {
    inertia::render("Admin/Articles/Edit", props! { article })
}

pub async fn update(mut article: Article, Valid(input): Valid<UpdateArticle>) -> laravel::Result<Redirect> {
    if article.published_at.is_some() && input.slug != article.slug {
        invalid!(slug => "This article has been published, so its slug can't change.");
    }
    if input.body.is_blank() {
        invalid!(body => BLANK_BODY);
    }

    update!(article { ..input }).await?;

    Ok(redirect!(edit, &article).with("status", "Changes saved."))
}
