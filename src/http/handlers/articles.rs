use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::content::Publishable;
use crate::content::fields::{public_images, published_targets};
use crate::models::Article;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    title: String,
    slug: String,
    published_at: Option<Timestamp>,
}

pub async fn index() -> laravel::Result<Page> {
    let articles: Vec<Summary> = Article::published()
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
    let article = Article::published()
        .filter(Article::slug.eq(slug))
        .first_or_fail()
        .await?;
    let related = published_targets::<_, Article>(std::slice::from_ref(&article), Article::related_article_id)
        .await?
        .pop()
        .flatten();
    let image = public_images(std::slice::from_ref(&article), Article::image_id)
        .await?
        .pop()
        .flatten();

    Ok(inertia::render(
        "Articles/Show",
        props! {
            bodyHtml => article.body.to_html(),
            updatedOn => article.updated_on,
            relatedArticle => related,
            image,
            article => Summary {
                title: article.title,
                slug: article.slug,
                published_at: article.published_at,
            },
        },
    ))
}
