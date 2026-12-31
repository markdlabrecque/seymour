use laravel::prelude::*;

use crate::support::site_url;

/// `robots.txt`: keeps crawlers out of the admin and names the sitemap.
pub async fn show() -> Response {
    // A bare `/admin` rule would also match a page such as `/administration`...
    format!(
        "User-agent: *\nDisallow: /admin$\nDisallow: /admin/\n\nSitemap: {}\n",
        site_url("/sitemap.xml")
    )
    .with_header("content-type", "text/plain; charset=utf-8")
}
