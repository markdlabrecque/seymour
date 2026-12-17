//! Issue #108: editors choose the order of the pages in the public header.

#[path = "../database/migrations/2026_12_17_220000_add_nav_position_to_pages_table.rs"]
mod add_nav_position;

use app::models::{Page, User};
use app::testing::opened_now;
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

async fn menu_pages(titles: &[&str]) -> laravel::Result<Vec<Page>> {
    let mut pages = Vec::new();
    for title in titles {
        let slug = title.to_lowercase();
        pages.push(create!(Page::factory().published() { title: *title, slug, show_in_nav: true }).await?);
    }
    Ok(pages)
}

async fn site_nav(app: &Application) -> Vec<String> {
    let page = app.get("/articles").await.assert_inertia();
    let links = page.prop("siteNav").and_then(Value::as_array);
    links
        .into_iter()
        .flatten()
        .filter_map(|link| link["label"].as_str().map(str::to_owned))
        .collect()
}

async fn move_page(app: &Application, user: &User, page: &Page, direction: &str) {
    app.put(format!("/admin/pages/menu/{}", page.id))
        .acting_as(user)
        .json(json!({ "direction": direction }))
        .await
        .assert_redirect_to("/admin/pages/menu");
}

#[laravel::test]
async fn moving_the_last_page_to_the_top_reorders_the_header(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let pages = menu_pages(&["Alpha", "Bravo", "Charlie"]).await?;
    let charlie = &pages[2];

    move_page(&app, &user, charlie, "up").await;
    move_page(&app, &user, charlie, "up").await;

    assert_eq!(site_nav(&app).await, ["Charlie", "Alpha", "Bravo"]);
    // A move is no edit, so open edit forms don't see a conflict.
    for page in &pages {
        assert_eq!(Page::find_or_fail(page.id).await?.updated_at, page.updated_at);
    }
    Ok(())
}

#[laravel::test]
async fn moves_past_either_end_change_nothing(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let pages = menu_pages(&["Alpha", "Bravo"]).await?;

    // Checked after each move: two wrong swaps would cancel out.
    for (page, direction) in [(&pages[0], "up"), (&pages[1], "down")] {
        move_page(&app, &user, page, direction).await;
        assert_eq!(site_nav(&app).await, ["Alpha", "Bravo"], "after {direction}");
    }
    Ok(())
}

#[laravel::test]
async fn a_page_not_in_the_menu_cannot_move(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let hidden = create!(Page::factory() { slug: "hidden" }).await?;

    app.put(format!("/admin/pages/menu/{}", hidden.id))
        .acting_as(&user)
        .json(json!({ "direction": "up" }))
        .await
        .assert_not_found();
    app.put(format!("/admin/pages/menu/{}", hidden.id))
        .acting_as(&user)
        .json(json!({ "direction": "sideways" }))
        .await
        .assert_invalid(&["direction"]);
    Ok(())
}

#[laravel::test]
async fn the_upgrade_keeps_the_header_in_title_order(app: Application) -> laravel::Result<()> {
    db::query!("ALTER TABLE pages DROP COLUMN nav_position")
        .statement()
        .await?;
    // Made out of title order, as pages made over time are.
    let body = json!({ "type": "doc", "content": [] });
    let mut ids = Vec::new();
    for (n, title) in ["Visit", "Contact", "About", "About"].into_iter().enumerate() {
        let slug = format!("{}-{n}", title.to_lowercase());
        let id = db::query!(
            "INSERT INTO pages (title, slug, body, show_in_nav, status, published_at, created_at, updated_at)
             VALUES ({title}, {slug}, {body}, true, 'published', now(), now(), now()) RETURNING id"
        )
        .scalar::<i64>()
        .await?;
        ids.extend(id.and_then(|id| u64::try_from(id).ok()));
    }

    db::transaction(async |tx| add_nav_position::migrate(tx).await).await?;

    assert_eq!(site_nav(&app).await, ["About", "About", "Contact", "Visit"]);
    let menu: Vec<u64> = Page::in_menu().get().await?.iter().map(|page| page.id).collect();
    assert_eq!(menu, [ids[2], ids[3], ids[1], ids[0]]);

    create!(Page::factory().published() { title: "Blog", slug: "blog", show_in_nav: true }).await?;
    assert_eq!(site_nav(&app).await.last().map(String::as_str), Some("Blog"));
    Ok(())
}

#[laravel::test]
async fn a_page_shown_again_goes_last(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let pages = menu_pages(&["Alpha", "Bravo"]).await?;
    let form = |show_in_nav: bool| json!({ "title": "Alpha", "slug": "alpha", "body": { "type": "doc", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "Words." }] }] }, "show_in_nav": show_in_nav });
    let edit = format!("/admin/pages/{}/held-edit", pages[0].id);

    for (save, show_in_nav) in [true, false, true].into_iter().enumerate() {
        app.post(&edit)
            .acting_as(&user)
            .json(opened_now::<Page>(pages[0].id, form(show_in_nav)).await?)
            .await
            .assert_redirect();
        // The first save leaves the tick alone, so the page keeps its place.
        if save == 0 {
            assert_eq!(site_nav(&app).await, ["Alpha", "Bravo"]);
        }
    }
    menu_pages(&["Charlie"]).await?;

    assert_eq!(site_nav(&app).await, ["Bravo", "Alpha", "Charlie"]);
    Ok(())
}

// The front page is out of the menu, so losing that place brings it in as a new page.
#[laravel::test]
async fn a_page_that_stops_being_the_front_page_goes_last(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let home =
        create!(Page::factory().published() { title: "Home", slug: "home", show_in_nav: true, is_front_page: true })
            .await?;
    menu_pages(&["Alpha", "Bravo"]).await?;
    let form = json!({
        "title": "Home", "slug": "home", "show_in_nav": true, "is_front_page": false,
        "body": { "type": "doc", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "Words." }] }] },
    });

    app.post(format!("/admin/pages/{}/held-edit", home.id))
        .acting_as(&user)
        .json(opened_now::<Page>(home.id, form).await?)
        .await
        .assert_redirect();

    assert_eq!(site_nav(&app).await, ["Alpha", "Bravo", "Home"]);
    Ok(())
}

#[laravel::test]
async fn guests_cannot_change_the_order(app: Application) -> laravel::Result<()> {
    let pages = menu_pages(&["Alpha", "Bravo"]).await?;

    app.get("/admin/pages/menu").await.assert_redirect_to("/login");
    app.put(format!("/admin/pages/menu/{}", pages[1].id))
        .json(json!({ "direction": "up" }))
        .await
        .assert_unauthorized();

    assert_eq!(site_nav(&app).await, ["Alpha", "Bravo"]);
    Ok(())
}

#[laravel::test]
async fn the_menu_screen_lists_drafts_but_not_the_front_page(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    menu_pages(&["Alpha"]).await?;
    create!(Page::factory() { title: "Draft", slug: "draft", show_in_nav: true }).await?;
    create!(Page::factory().published() { title: "Home", slug: "home", show_in_nav: true, is_front_page: true })
        .await?;
    create!(Page::factory().published() { title: "Hidden", slug: "hidden" }).await?;

    app.get("/admin/pages/menu")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("Admin/Pages/Menu")
        .has_count("pages", 2)
        .equals("pages.0.title", "Alpha")
        .equals("pages.0.publication.status", "published")
        .equals("pages.1.title", "Draft")
        .equals("pages.1.publication.status", "draft")
        .has("pages.0.id")
        .missing("pages.0.slug");
    Ok(())
}
