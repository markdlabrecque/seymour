use std::collections::HashMap;
use std::fmt::Write as _;

use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::content::Publishable;
use crate::content::fields::{PublicImage, public_images_by_id};
use crate::models::{Article, site_name};
use crate::support::{site_url, xml};

const ENTRIES: u64 = 20;

/// The Atom feed of the newest published articles.
pub async fn show() -> laravel::Result<Response> {
    let articles = Article::published()
        .order_by(Article::published_at.desc())
        .order_by(Article::id.desc())
        .limit(ENTRIES)
        .get()
        .await?;

    let base = site_url("");
    let ids = articles.iter().flat_map(|article| article.body.media_ids()).collect();
    let images: HashMap<u64, PublicImage> = public_images_by_id(ids)
        .await?
        .into_iter()
        .map(|(id, image)| (id, absolute(image)))
        .collect();
    let name = xml::escape(&site_name().await?);
    let home = xml::escape(&site_url("/"));
    let own = xml::escape(&site_url("/feed.xml"));
    // Atom requires a date even of an empty feed.
    let updated = articles
        .iter()
        .map(last_change)
        .max()
        .unwrap_or_else(|| laravel::now().timestamp());

    let mut feed = format!(
        concat!(
            r#"<?xml version="1.0" encoding="utf-8"?>"#,
            "\n",
            r#"<feed xmlns="http://www.w3.org/2005/Atom">"#,
            "<id>{home}</id><title>{name}</title><updated>{updated}</updated>",
            "<author><name>{name}</name></author>",
            r#"<link href="{home}"/><link rel="self" href="{own}"/>"#,
            "\n",
        ),
        home = home,
        name = name,
        updated = updated,
        own = own,
    );
    for article in &articles {
        let url = xml::escape(&site_url(&format!("/articles/{}", article.slug)));
        let _ = write!(
            feed,
            r#"<entry><id>{url}</id><title>{title}</title><link href="{url}"/>"#,
            title = xml::escape(&article.title),
        );
        if let Some(published) = article.published_at {
            let _ = write!(feed, "<published>{published}</published>");
        }
        let _ = writeln!(
            feed,
            r#"<updated>{updated}</updated><content type="html">{body}</content></entry>"#,
            updated = last_change(article),
            body = xml::escape(&article.body.to_html_from(&base, &images)),
        );
    }
    feed.push_str("</feed>\n");

    Ok(feed.with_header("content-type", "application/atom+xml; charset=utf-8"))
}

/// The image with URLs a feed reader can follow from outside the site.
fn absolute(image: PublicImage) -> PublicImage {
    let from_site = |url: &str| url.strip_prefix('/').map_or_else(|| url.to_owned(), |_| site_url(url));
    PublicImage {
        url: from_site(&image.url),
        srcset: image
            .srcset
            .map(|srcset| srcset.split(", ").map(from_site).collect::<Vec<_>>().join(", ")),
        ..image
    }
}

/// A scheduled article reaches readers at its publication time, after its last save.
fn last_change(article: &Article) -> Timestamp {
    article
        .published_at
        .map_or(article.updated_at, |live| live.max(article.updated_at))
}
