//! Intent: SEYM-49 ticket 10, a console command for a forgotten password (issue #63).

use app::models::User;
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

async fn editor() -> laravel::Result<User> {
    create!(User::factory() { email: "editor@example.com", password: "correct-horse" }).await
}

async fn sign_in(app: &Application, password: &str) -> TestResponse {
    app.post("/login")
        .form([("email", "editor@example.com"), ("password", password)])
        .await
}

#[laravel::test]
async fn it_sets_a_new_password_and_signs_the_editor_out(app: Application) -> laravel::Result<()> {
    editor().await?;
    let signed_in = sign_in(&app, "correct-horse").await;

    app.command_args(["user:password", " Editor@Example.com "])
        .expects_password("New password", "battery-staple")
        .await
        .assert_successful()
        .assert_error_output_contains("Password changed for editor@example.com.")
        .assert_output_missing("battery-staple")
        .assert_error_output_missing("battery-staple");

    app.get("/admin/articles")
        .with_cookies_from(&signed_in)
        .await
        .assert_redirect_to("/login");
    sign_in(&app, "correct-horse").await.assert_guest();
    sign_in(&app, "battery-staple").await.assert_authenticated();
    Ok(())
}

#[laravel::test]
async fn it_refuses_an_unknown_email(app: Application) -> laravel::Result<()> {
    editor().await?;

    app.command("user:password nobody@example.com")
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("No editor has the email address nobody@example.com.");

    sign_in(&app, "correct-horse").await.assert_authenticated();
    Ok(())
}

#[laravel::test]
async fn it_refuses_a_short_password(app: Application) -> laravel::Result<()> {
    editor().await?;

    app.command("user:password editor@example.com")
        .expects_password("New password", "short")
        .await
        .assert_exit_code(1)
        .assert_error_output_missing("short");

    sign_in(&app, "correct-horse").await.assert_authenticated();
    Ok(())
}
