//! GH-107: opening a page asks no other host for a stylesheet, script or connection.

use app::models::User;
use laravel::testing::prelude::*;

/// The addresses the page's `<link>` and `<script>` tags send the browser to.
fn fetched(html: &str) -> Vec<&str> {
    html.split('<')
        .filter(|tag| tag.starts_with("link ") || tag.starts_with("script "))
        .filter_map(|tag| tag.split_once('>').map(|(attributes, _)| attributes))
        .filter_map(|attributes| {
            let (_, rest) = attributes
                .split_once(" href=\"")
                .or_else(|| attributes.split_once(" src=\""))?;
            rest.split_once('"').map(|(address, _)| address)
        })
        .collect()
}

fn assert_stays_on_the_site(html: &str) {
    let addresses = fetched(html);
    assert!(!addresses.is_empty(), "the page loads its own assets: {html}");
    // The canonical link names the page by its full address, built from `APP_URL`.
    let own = app::support::site_url("/");
    for address in addresses {
        assert!(
            (address.starts_with('/') && !address.starts_with("//"))
                || address == own.trim_end_matches('/')
                || address.starts_with(&own),
            "{address} is not on this site"
        );
    }
}

#[laravel::test]
async fn a_public_page_asks_no_other_host(app: Application) -> laravel::Result<()> {
    let response = app.get("/").await;
    response.assert_ok();
    assert_stays_on_the_site(&response.text());
    Ok(())
}

#[laravel::test]
async fn an_admin_page_asks_no_other_host(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let response = app.get("/admin/pages").acting_as(&user).await;
    response.assert_ok();
    assert_stays_on_the_site(&response.text());
    Ok(())
}
