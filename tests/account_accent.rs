//! Intent: SEYM-97, each editor chooses their own colour combination for the admin on their Account page.

use app::models::User;
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::Value;

async fn editor(email: &'static str) -> laravel::Result<User> {
    create!(User::factory() { email, password: "correct-horse" }).await
}

// `acting_as` hands every request the same in-memory user, so a saved choice is read back through a session.
async fn sign_in(app: &Application, email: &'static str) -> TestResponse {
    app.post("/login")
        .form([("email", email), ("password", "correct-horse")])
        .await
}

async fn choose(app: &Application, session: &TestResponse, accent: &'static str) {
    app.put("/admin/account/accent")
        .with_cookies_from(session)
        .form([("accent", accent)])
        .await
        .assert_redirect_to("/admin/account");
}

async fn shared_accent(app: &Application, session: &TestResponse, expected: impl Into<Value>) {
    app.get("/admin/articles")
        .with_cookies_from(session)
        .await
        .assert_inertia()
        .equals("auth.user.accent", expected.into());
}

#[laravel::test]
async fn an_editor_picks_a_combination_that_only_their_pages_use(app: Application) -> laravel::Result<()> {
    editor("mine@example.com").await?;
    editor("theirs@example.com").await?;
    let mine = sign_in(&app, "mine@example.com").await;
    let theirs = sign_in(&app, "theirs@example.com").await;

    shared_accent(&app, &mine, Value::Null).await;
    choose(&app, &mine, "dusk").await;

    shared_accent(&app, &mine, "dusk").await;
    shared_accent(&app, &theirs, Value::Null).await;
    Ok(())
}

#[laravel::test]
async fn choosing_default_clears_the_choice(app: Application) -> laravel::Result<()> {
    editor("editor@example.com").await?;
    let session = sign_in(&app, "editor@example.com").await;
    choose(&app, &session, "ember").await;
    shared_accent(&app, &session, "ember").await;

    choose(&app, &session, "default").await;

    shared_accent(&app, &session, Value::Null).await;
    Ok(())
}

#[laravel::test]
async fn an_unknown_combination_or_a_signed_out_visitor_changes_nothing(app: Application) -> laravel::Result<()> {
    editor("editor@example.com").await?;
    let session = sign_in(&app, "editor@example.com").await;
    choose(&app, &session, "dusk").await;

    app.put("/admin/account/accent")
        .with_cookies_from(&session)
        .from("/admin/account")
        .form([("accent", "#ff0000")])
        .await
        .assert_redirect_back_with_errors(&["accent"]);
    app.put("/admin/account/accent")
        .form([("accent", "ember")])
        .await
        .assert_redirect_to("/login");

    shared_accent(&app, &session, "dusk").await;
    Ok(())
}
