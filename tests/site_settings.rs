//! GH-110: editors set the site's name under Admin → Settings; until then it is `APP_NAME`.

use app::models::{Article, Page, SiteSettings, User};
use laravel::model::create;
use laravel::testing::prelude::*;

const NAME: &str = r#"Tom & "Jerry's" Café"#;
const NAME_XML: &str = "Tom &amp; &quot;Jerry&apos;s&quot; Café";

async fn editor() -> laravel::Result<User> {
    create!(User::factory() { email: "editor@example.com" }).await
}

#[laravel::test]
async fn guests_can_neither_open_nor_change_the_settings(app: Application) -> laravel::Result<()> {
    app.get("/admin/settings").await.assert_redirect_to("/login");
    app.put("/admin/settings")
        .form([("name", "Taken over")])
        .await
        .assert_redirect_to("/login");

    app.assert_database_count("site_settings", 0).await;
    Ok(())
}

#[laravel::test]
async fn until_a_name_is_saved_the_site_is_named_by_app_name(app: Application) -> laravel::Result<()> {
    let articles = app.get("/articles").await;
    articles
        .assert_head()
        .title("Articles · Seymour")
        .meta("og:site_name", "Seymour");
    articles.assert_inertia().equals("name", "Seymour");
    Ok(())
}

#[laravel::test]
async fn a_saved_name_shows_everywhere_as_typed(app: Application) -> laravel::Result<()> {
    let user = editor().await?;
    create!(Article::factory().published() { title: "Loaves", slug: "loaves" }).await?;
    app.get("/articles").await.assert_ok();

    app.put("/admin/settings")
        .acting_as(&user)
        .form([("name", NAME)])
        .await
        .assert_redirect_to("/admin/settings")
        .assert_session_has("status", "Settings saved.");

    let articles = app.get("/articles").await;
    articles
        .assert_head()
        .title(&format!("Articles · {NAME}"))
        .meta("og:site_name", NAME);
    articles.assert_inertia().equals("name", NAME);
    articles.assert_see(r#"type="application/atom+xml" title="Tom &amp; &quot;Jerry&#039;s&quot; Café""#);
    app.get("/articles/loaves")
        .await
        .assert_head()
        .meta("og:title", &format!("Loaves · {NAME}"));
    app.get("/").await.assert_head().title(NAME);
    app.get("/login").await.assert_inertia().equals("name", NAME);
    let settings = app.get("/admin/settings").acting_as(&user).await;
    settings.assert_head().title(&format!("Settings · {NAME}"));
    settings
        .assert_inertia()
        .component("Admin/Settings/Edit")
        .equals("name", NAME);

    let feed = app.get("/feed.xml").await.text();
    assert!(feed.contains(&format!("<title>{NAME_XML}</title>")), "{feed}");
    assert!(
        feed.contains(&format!("<author><name>{NAME_XML}</name></author>")),
        "{feed}"
    );
    Ok(())
}

// GH-110: the browser tab and the link preview show the saved name, on the home page too.
#[laravel::test]
async fn a_chosen_front_page_is_titled_by_the_saved_name(app: Application) -> laravel::Result<()> {
    let user = editor().await?;
    create!(Page::factory().published() { title: "Welcome", slug: "welcome", is_front_page: true }).await?;

    app.put("/admin/settings")
        .acting_as(&user)
        .form([("name", NAME)])
        .await
        .assert_redirect_to("/admin/settings");

    app.get("/")
        .await
        .assert_head()
        .title(NAME)
        .meta("og:title", NAME);
    Ok(())
}

#[laravel::test]
async fn the_name_is_required_and_at_most_sixty_characters(app: Application) -> laravel::Result<()> {
    let user = editor().await?;

    for name in [String::new(), "x".repeat(61)] {
        app.put("/admin/settings")
            .acting_as(&user)
            .from("/admin/settings")
            .form([("name", name)])
            .await
            .assert_redirect_back_with_errors(&["name"]);
    }
    app.assert_database_count("site_settings", 0).await;

    for name in ["y".repeat(60), "Seymour".to_owned()] {
        app.put("/admin/settings")
            .acting_as(&user)
            .form([("name", name)])
            .await
            .assert_redirect_to("/admin/settings");
    }
    app.assert_database_count("site_settings", 1).await;
    assert_eq!(
        SiteSettings::query().first().await?.map(|settings| settings.name),
        Some("Seymour".to_owned())
    );
    Ok(())
}

#[laravel::test]
async fn a_name_holding_the_title_placeholder_still_renders(app: Application) -> laravel::Result<()> {
    let user = editor().await?;
    app.put("/admin/settings")
        .acting_as(&user)
        .form([("name", "100%s")])
        .await
        .assert_redirect_to("/admin/settings");

    let articles = app.get("/articles").await;
    articles.assert_ok().assert_head().meta("og:site_name", "100%s");
    articles.assert_inertia().equals("name", "100%s");
    Ok(())
}
