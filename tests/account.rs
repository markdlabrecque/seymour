//! Intent: SEYM-49 ticket 10, editors change their own password (issue #63).

use app::models::User;
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

const OLD: &str = "correct-horse";
const NEW: &str = "battery-staple";

async fn editor() -> laravel::Result<User> {
    create!(User::factory() { email: "editor@example.com", password: OLD }).await
}

fn change(current: &'static str, new: &'static str) -> [(&'static str, &'static str); 3] {
    [
        ("current_password", current),
        ("password", new),
        ("password_confirmation", new),
    ]
}

async fn sign_in(app: &Application, password: &str) -> TestResponse {
    app.post("/login")
        .form([("email", "editor@example.com"), ("password", password)])
        .await
}

#[laravel::test]
async fn editors_reach_the_account_page(app: Application) -> laravel::Result<()> {
    let user = editor().await?;

    app.get("/admin/account")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("Admin/Account/Edit");

    app.get("/admin/account").await.assert_redirect_to("/login");
    app.put("/admin/account")
        .form(change(OLD, NEW))
        .await
        .assert_redirect_to("/login");
    Ok(())
}

#[laravel::test]
async fn a_change_keeps_this_device_signed_in_and_signs_out_the_others(app: Application) -> laravel::Result<()> {
    editor().await?;
    let here = sign_in(&app, OLD).await;
    let elsewhere = sign_in(&app, OLD).await;
    app.get("/admin/articles")
        .with_cookies_from(&elsewhere)
        .await
        .assert_ok();

    let changed = app
        .put("/admin/account")
        .with_cookies_from(&here)
        .form(change(OLD, NEW))
        .await;
    changed
        .assert_redirect_to("/admin/account")
        .assert_session_has("status", "Password changed. Your other devices are signed out.");

    app.get("/admin/articles").with_cookies_from(&changed).await.assert_ok();
    app.get("/admin/articles")
        .with_cookies_from(&elsewhere)
        .await
        .assert_redirect_to("/login");

    sign_in(&app, OLD).await.assert_guest();
    sign_in(&app, NEW).await.assert_authenticated();
    Ok(())
}

#[laravel::test]
async fn a_wrong_current_password_changes_nothing(app: Application) -> laravel::Result<()> {
    let user = editor().await?;

    app.put("/admin/account")
        .acting_as(&user)
        .from("/admin/account")
        .form(change("wrong-password", NEW))
        .await
        .assert_redirect_back_with_errors(&["current_password"])
        .assert_session_missing_input("current_password")
        .assert_session_missing_input("password")
        .assert_session_missing_input("password_confirmation");

    sign_in(&app, NEW).await.assert_guest();
    sign_in(&app, OLD).await.assert_authenticated();
    Ok(())
}

#[laravel::test]
async fn the_new_password_is_confirmed_and_follows_the_account_rule(app: Application) -> laravel::Result<()> {
    let user = editor().await?;

    app.put("/admin/account")
        .acting_as(&user)
        .from("/admin/account")
        .form(change(OLD, "short"))
        .await
        .assert_redirect_back_with_errors(&["password"]);
    app.put("/admin/account")
        .acting_as(&user)
        .from("/admin/account")
        .form([
            ("current_password", OLD),
            ("password", NEW),
            ("password_confirmation", "battery-stable"),
        ])
        .await
        .assert_redirect_back_with_errors(&["password"]);

    sign_in(&app, OLD).await.assert_authenticated();
    Ok(())
}

#[laravel::test]
async fn five_wrong_current_passwords_block_even_the_right_one_for_a_minute(app: Application) -> laravel::Result<()> {
    let user = editor().await?;

    for _ in 0..5 {
        app.put("/admin/account")
            .acting_as(&user)
            .from("/admin/account")
            .form(change("wrong-password", NEW))
            .await
            .assert_invalid_messages(&[("current_password", "incorrect")]);
    }

    app.put("/admin/account")
        .acting_as(&user)
        .from("/admin/account")
        .form(change(OLD, NEW))
        .await
        .assert_invalid_messages(&[("current_password", "Too many attempts")]);
    sign_in(&app, OLD).await.assert_authenticated();

    app.travel(2.minutes());

    app.put("/admin/account")
        .acting_as(&user)
        .form(change(OLD, NEW))
        .await
        .assert_redirect_to("/admin/account")
        .assert_session_missing("errors");
    Ok(())
}

#[laravel::test]
async fn a_right_current_password_does_not_count_toward_the_limit(app: Application) -> laravel::Result<()> {
    let user = editor().await?;

    for _ in 0..5 {
        app.put("/admin/account")
            .acting_as(&user)
            .from("/admin/account")
            .form(change(OLD, "short"))
            .await
            .assert_redirect_back_with_errors(&["password"]);
    }

    app.put("/admin/account")
        .acting_as(&user)
        .form(change(OLD, NEW))
        .await
        .assert_session_missing("errors");
    Ok(())
}
