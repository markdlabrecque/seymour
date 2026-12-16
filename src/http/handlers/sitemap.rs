use std::fmt::Write as _;

use laravel::db::Builder;
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::content::Publishable;
use crate::models::{Article, Page};
use crate::support::{site_url, xml};

/// Every public address worth indexing: the front page, the article list, and each published
/// article and page. Tag lists are left out.
pub async fn show() -> laravel::Result<Response> {
    let mut sitemap = concat!(
        r#"<?xml version="1.0" encoding="utf-8"?>"#,
        "\n",
        r#"<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">"#,
        "\n",
    )
    .to_owned();
    add(&mut sitemap, "/", None);
    add(&mut sitemap, "/articles", None);
    add_published(&mut sitemap, Article::published()).await?;
    // The front page's content is already listed as `/`.
    add_published(&mut sitemap, Page::published().filter(Page::is_front_page.eq(false))).await?;
    sitemap.push_str("</urlset>\n");

    Ok(sitemap.with_header("content-type", "application/xml; charset=utf-8"))
}

async fn add_published<M: Publishable>(sitemap: &mut String, published: Builder<M>) -> laravel::Result<()> {
    for entry in published.order_by(M::published_at_column().asc()).get().await? {
        if let Some(path) = entry.public_url() {
            let saved = *M::updated_at_column().get(&entry);
            // A scheduled entry reaches readers at its publication time, after its last save.
            let changed = M::published_at_column()
                .get(&entry)
                .map_or(saved, |live| live.max(saved));
            add(sitemap, &path, Some(changed));
        }
    }
    Ok(())
}

fn add(sitemap: &mut String, path: &str, changed: Option<Timestamp>) {
    let _ = write!(sitemap, "<url><loc>{}</loc>", xml::escape(&site_url(path)));
    if let Some(changed) = changed {
        let _ = write!(sitemap, "<lastmod>{changed}</lastmod>");
    }
    sitemap.push_str("</url>\n");
}
