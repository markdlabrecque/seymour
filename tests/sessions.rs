use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn editor() -> laravel::Result<User> {
    create!(User::factory() { email: "editor@example.com", password: "correct-horse" }).await
}

#[laravel::test]
async fn the_login_page_renders_for_guests(app: Application) {
    app.get("/login").await.assert_inertia().component("Auth/Login");
}

#[laravel::test]
async fn editors_can_sign_in(app: Application) -> laravel::Result<()> {
    let user = editor().await?;

    app.post("/login")
        .form([("email", "Editor@Example.com"), ("password", "correct-horse")])
        .await
        .assert_redirect_to("/admin/articles")
        .assert_authenticated_as(&user);
    Ok(())
}

#[laravel::test]
async fn a_wrong_password_is_rejected(app: Application) -> laravel::Result<()> {
    editor().await?;

    app.post("/login")
        .from("/login")
        .form([("email", "editor@example.com"), ("password", "wrong")])
        .await
        .assert_redirect_back_with_errors(&["email"])
        .assert_guest();
    Ok(())
}

#[laravel::test]
async fn sign_in_is_throttled_after_five_failures(app: Application) -> laravel::Result<()> {
    editor().await?;

    for _ in 0..5 {
        app.post("/login")
            .from("/login")
            .form([("email", "editor@example.com"), ("password", "wrong")])
            .await
            .assert_invalid_messages(&[("email", "do not match")]);
    }

    app.post("/login")
        .from("/login")
        .form([("email", "editor@example.com"), ("password", "correct-horse")])
        .await
        .assert_invalid_messages(&[("email", "Too many sign-in attempts")])
        .assert_guest();

    app.travel(2.minutes());

    app.post("/login")
        .form([("email", "editor@example.com"), ("password", "correct-horse")])
        .await
        .assert_redirect_to("/admin/articles")
        .assert_authenticated();
    Ok(())
}

#[laravel::test]
async fn signed_in_editors_skip_the_login_page(app: Application) -> laravel::Result<()> {
    let user = editor().await?;

    app.get("/login")
        .acting_as(&user)
        .await
        .assert_redirect_to("/admin/articles");
    Ok(())
}

#[laravel::test]
async fn guests_are_sent_from_the_admin_to_the_login_page(app: Application) {
    app.get("/admin/articles").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn editors_see_the_admin_with_their_name_shared(app: Application) -> laravel::Result<()> {
    let user = editor().await?;

    app.get("/admin/articles")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("Admin/Entries/Index")
        .equals("auth.user.email", "editor@example.com")
        .missing("auth.user.password")
        .equals(
            "adminNav",
            json!([
                { "label": "Articles", "href": "/admin/articles" },
                { "label": "Pages", "href": "/admin/pages" },
                { "label": "Tags", "href": "/admin/tags" },
                { "label": "Media", "href": "/admin/media" },
            ]),
        );
    Ok(())
}

#[laravel::test]
async fn editors_can_sign_out(app: Application) -> laravel::Result<()> {
    let user = editor().await?;

    app.post("/logout")
        .acting_as(&user)
        .await
        .assert_redirect_to("/login")
        .assert_guest();
    Ok(())
}
