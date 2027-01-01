use laravel::auth::Auth;
use laravel::db::{self, Builder, col};
use laravel::head::{self, Head, OgImage};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::Value;

use crate::content::fields::{
    PublicImage, public_body_html, public_image_texts, public_images, published_tag_names, published_targets,
};
use crate::content::{Publishable, Status};
use crate::http::handlers::admin;
use crate::models::{Article, User};
use crate::support::{escape_like, page_links};

const PER_PAGE: u64 = 20;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    title: String,
    slug: String,
    published_at: Option<Timestamp>,
}

/// An article as a list shows it.
#[derive(Serialize)]
pub struct Row {
    #[serde(flatten)]
    article: Summary,
    summary: Option<String>,
    image: Option<PublicImage>,
}

impl From<Article> for Summary {
    fn from(article: Article) -> Self {
        Self {
            title: article.title,
            slug: article.slug,
            published_at: article.published_at,
        }
    }
}

fn newest_first(found: Builder<Article>) -> Builder<Article> {
    found
        .order_by(Article::published_at.desc())
        .order_by(Article::id.desc())
}

fn row(mut article: Article, image: Option<PublicImage>) -> Row {
    Row {
        summary: article.summary.take(),
        article: Summary::from(article),
        image,
    }
}

/// The articles `found` matches, newest first, as a list shows them.
pub async fn newest(found: Builder<Article>) -> laravel::Result<Vec<Row>> {
    let found = newest_first(found).get().await?;

    let images = public_images(&found, Article::image_id).await?;
    Ok(found
        .into_iter()
        .zip(images)
        .map(|(article, image)| row(article, image))
        .collect())
}

/// `tag` lists the published articles with that published tag, ignoring capitals.
#[laravel::query]
#[derive(Serialize)]
pub struct IndexQuery {
    #[validate(max_length(255))]
    tag: Option<String>,
}

pub async fn index(Query(query): Query<IndexQuery>) -> laravel::Result<Page> {
    let mut found = Article::published();
    if let Some(tag) = &query.tag {
        let tagged = db::table("article_tag")
            .select(["article_tag.article_id"])
            .join("tags", col("tags.id").eq(col("article_tag.tag_id")))
            .filter(col("tags.name").like(escape_like(tag)))
            .filter(col("tags.status").eq(Status::Published));
        found = found.filter(col("articles.id").is_in(tagged));
    }
    let page = newest_first(found)
        .paginate(PER_PAGE)
        .await?
        .on_each_side(1)
        .with_path("/articles")
        .appends(&query);

    let title = match &query.tag {
        Some(tag) => format!("Articles tagged “{tag}”"),
        None => "Articles".to_owned(),
    };
    // Each page of the list is canonical for itself, not a copy of page one.
    let mut head = Head::new().title(title);
    if page.current_page() > 1 {
        head = head.canonical_with_query(["tag", "page"]);
    }
    head::merge(head);

    let images = public_images(page.items(), Article::image_id).await?;
    let mut images = images.into_iter();
    let page = page.map(|article| row(article, images.next().flatten()));
    let links = page_links(&page)?;

    Ok(inertia::render(
        "Articles/Index",
        props! { articles => page.into_items(), links, tag => query.tag },
    ))
}

pub async fn show(auth: Auth<User>, Params(slug): Params<String>) -> laravel::Result<Page> {
    let article = Article::published()
        .filter(Article::slug.eq(slug))
        .first_or_fail()
        .await?;

    admin::share_edit_link(&auth, &article).await?;
    render(article).await
}

/// The article as visitors see it. It doesn't check the status; the caller decides who may see it.
pub async fn render(article: Article) -> laravel::Result<Page> {
    let tags = published_tag_names(&[article.id])
        .await?
        .remove(&article.id)
        .unwrap_or_default();
    let image_texts = serde_json::to_value(public_image_texts(&article).await?)?;

    draw(article, tags, image_texts).await
}

/// [`render`] with the tags and the rows given, for an article that isn't what is stored.
pub async fn draw(article: Article, tags: Vec<String>, image_texts: Value) -> laravel::Result<Page> {
    let related = published_targets::<_, Article>(std::slice::from_ref(&article), Article::related_article_id)
        .await?
        .pop()
        .flatten();
    let image = public_images(std::slice::from_ref(&article), Article::image_id)
        .await?
        .pop()
        .flatten();

    head::merge(&article);
    if let Some(image) = &image {
        let mut preview = OgImage::new(&image.url);
        if !image.alt.is_empty() {
            preview = preview.alt(&image.alt);
        }
        head::merge(Head::new().og_image(preview));
    }

    let body_html = public_body_html(&article.body).await?;

    Ok(inertia::render(
        "Articles/Show",
        props! {
            tags,
            bodyHtml => body_html,
            updatedOn => article.updated_on,
            relatedArticle => related,
            image,
            image_texts,
            article => Summary::from(article),
        },
    ))
}
