//! Issue #102: signed-in editors get a link from a public article or page to its edit form.

use app::models::{Article, Page, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn an_editor_gets_the_articles_edit_link(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let article = create!(Article::factory().published() { slug: "live" }).await?;

    app.get("/articles/live")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("editUrl", format!("/admin/articles/{}/edit", article.id));
    Ok(())
}

#[laravel::test]
async fn an_editor_gets_the_pages_edit_link(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let page = create!(Page::factory().published() { slug: "about" }).await?;

    app.get("/about")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("editUrl", format!("/admin/pages/{}/edit", page.id));
    Ok(())
}

#[laravel::test]
async fn an_editor_gets_the_front_pages_edit_link_only_when_there_is_one(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/").acting_as(&user).await.assert_inertia().missing("editUrl");

    let page = create!(Page::factory().published() { slug: "welcome", is_front_page: true }).await?;
    app.get("/")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("editUrl", format!("/admin/pages/{}/edit", page.id));
    Ok(())
}

#[laravel::test]
async fn visitors_get_no_admin_address(app: Application) -> laravel::Result<()> {
    create!(Article::factory().published() { slug: "live" }).await?;
    create!(Page::factory().published() { slug: "about" }).await?;
    create!(Page::factory().published() { slug: "welcome", is_front_page: true }).await?;

    for path in ["/articles/live", "/about", "/"] {
        let response = app.get(path).await;
        response.assert_dont_see("/admin/");
        response.assert_inertia().missing("editUrl");
    }
    Ok(())
}
