//! Issue #25: published pages marked "Show in navigation" are linked in the public header.

use std::sync::{Arc, Mutex, PoisonError};

use app::models::{Page, User};
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn public_pages_link_the_published_ticked_pages_in_menu_order(app: Application) -> laravel::Result<()> {
    create!(Page::factory().published() { title: "Contact", slug: "contact", show_in_nav: true }).await?;
    create!(Page::factory().published() { title: "About us", slug: "about", show_in_nav: true }).await?;
    create!(Page::factory() { title: "Draft", slug: "draft", show_in_nav: true }).await?;
    create!(Page::factory().published() { title: "Unticked", slug: "unticked" }).await?;
    // New pages go last, whatever their titles.
    let links = json!([
        { "label": "Contact", "href": "/contact" },
        { "label": "About us", "href": "/about" },
    ]);

    for path in ["/articles", "/about"] {
        app.get(path).await.assert_inertia().equals("siteNav", links.clone());
    }
    Ok(())
}

#[laravel::test]
async fn the_links_take_one_query(app: Application) -> laravel::Result<()> {
    for slug in ["about", "contact"] {
        create!(Page::factory().published() { slug, show_in_nav: true }).await?;
    }
    let queries = Arc::new(Mutex::new(0));
    let seen = Arc::clone(&queries);
    db::listen(move |query| {
        if query.sql.contains("pages") {
            *seen.lock().unwrap_or_else(PoisonError::into_inner) += 1;
        }
    });

    app.get("/articles").await.assert_ok();

    assert_eq!(*queries.lock().unwrap_or_else(PoisonError::into_inner), 1);
    Ok(())
}

#[laravel::test]
async fn admin_pages_get_no_site_navigation(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(Page::factory().published() { slug: "about", show_in_nav: true }).await?;

    for path in ["/admin/articles", "/admin/pages", "/admin/pages/create"] {
        app.get(path).acting_as(&user).await.assert_inertia().missing("siteNav");
    }
    Ok(())
}
