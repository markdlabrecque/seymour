use laravel::model::update;
use laravel::prelude::*;

use crate::http::handlers::admin::articles;
use crate::models::{Article, Status};

pub async fn store(mut article: Article) -> laravel::Result<Redirect> {
    if article.published_at.is_some() {
        update!(article {
            status: Status::Published
        })
        .await?;
    } else {
        update!(article {
            status: Status::Published,
            published_at: laravel::now()
        })
        .await?;
    }

    Ok(redirect!(articles::edit, &article).with("status", "Article published."))
}

pub async fn destroy(mut article: Article) -> laravel::Result<Redirect> {
    update!(article { status: Status::Draft }).await?;

    Ok(redirect!(articles::edit, &article).with("status", "Article unpublished. Its address stays reserved."))
}
