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
async fn the_sixth_sign_in_within_a_minute_is_refused_even_with_the_right_password(
    app: Application,
) -> laravel::Result<()> {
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
        .assert_invalid_messages(&[("email", "Too many login attempts")])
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
async fn a_successful_sign_in_clears_the_count(app: Application) -> laravel::Result<()> {
    editor().await?;

    for _ in 0..2 {
        for _ in 0..4 {
            app.post("/login")
                .from("/login")
                .form([("email", "editor@example.com"), ("password", "wrong")])
                .await
                .assert_invalid_messages(&[("email", "do not match")]);
        }

        app.post("/login")
            .form([("email", "editor@example.com"), ("password", "correct-horse")])
            .await
            .assert_redirect_to("/admin/articles")
            .assert_authenticated();
    }
    Ok(())
}

#[laravel::test]
async fn a_limited_account_does_not_lock_out_others(app: Application) -> laravel::Result<()> {
    editor().await?;
    let other = create!(User::factory() { email: "other@example.com", password: "battery-staple" }).await?;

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
        .assert_invalid_messages(&[("email", "Too many login attempts")])
        .assert_guest();

    app.post("/login")
        .form([("email", "other@example.com"), ("password", "battery-staple")])
        .await
        .assert_redirect_to("/admin/articles")
        .assert_authenticated_as(&other);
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
                { "label": "Settings", "href": "/admin/settings" },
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

// Issue #83: without the tick, sign-in lasts as long as the session, as it did before...
#[laravel::test]
async fn sign_in_is_remembered_only_when_asked(app: Application) -> laravel::Result<()> {
    editor().await?;
    let credentials = [("email", "editor@example.com"), ("password", "correct-horse")];

    let forgotten = app.post("/login").form(credentials).await;
    forgotten.assert_authenticated();
    app.get("/admin/articles")
        .with_cookies_from(&forgotten)
        .await
        .assert_ok();
    app.travel(3.hours());
    app.get("/admin/articles")
        .with_cookies_from(&forgotten)
        .await
        .assert_redirect_to("/login");

    // The login form's Inertia visit sends a ticked box as the string it holds.
    let remembered = app
        .post("/login")
        .json(json!({ "email": "editor@example.com", "password": "correct-horse", "remember": "1" }))
        .await;
    remembered.assert_authenticated();
    app.travel(3.hours());
    app.get("/admin/articles")
        .with_cookies_from(&remembered)
        .await
        .assert_ok();
    Ok(())
}

// Issue #83: a redirect would swap the sign-in page in over the form the editor is saving...
#[laravel::test]
async fn a_signed_out_inertia_write_is_refused_without_a_redirect(app: Application) {
    for path in ["/admin/articles/1", "/admin/pages/1", "/admin/tags/1"] {
        app.put(path)
            .header("x-inertia", "true")
            .json(json!({ "title": "Unsaved" }))
            .await
            .assert_status(401);
    }
    app.post("/admin/articles/1/publication")
        .header("x-inertia", "true")
        .await
        .assert_status(401);
    app.delete("/admin/articles/1/publication")
        .header("x-inertia", "true")
        .await
        .assert_status(401);
}

// Issue #83: only Inertia writes change; page views and plain requests still go to sign-in...
#[laravel::test]
async fn signed_out_page_views_and_plain_writes_still_go_to_sign_in(app: Application) {
    // An Inertia visit names the asset version of the page it came from, or gets 409.
    let page = app.get("/login").await.text();
    let version = page
        .split_once(r#""version":""#)
        .and_then(|(_, rest)| rest.split_once('"'))
        .map_or("", |(version, _)| version);

    app.get("/admin/articles")
        .header("x-inertia", "true")
        .header("x-inertia-version", version)
        .await
        .assert_redirect_to("/login");
    app.post("/admin/articles").await.assert_redirect_to("/login");
}
