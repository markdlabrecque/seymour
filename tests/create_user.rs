use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn it_creates_an_editor_who_can_sign_in(app: Application) -> laravel::Result<()> {
    app.command_args(["user:create", "--name", "Ada Lovelace", "--email", " Ada@Example.com "])
        .expects_password("Password", "analytical-engine")
        .await
        .assert_successful()
        .assert_error_output_contains("Editor ada@example.com created.");

    let user = User::query()
        .filter(User::email.eq("ada@example.com"))
        .first_or_fail()
        .await?;
    assert_eq!(user.name, "Ada Lovelace");

    app.post("/login")
        .form([("email", "ada@example.com"), ("password", "analytical-engine")])
        .await
        .assert_authenticated_as(&user);
    Ok(())
}

#[laravel::test]
async fn it_asks_for_missing_details(app: Application) -> laravel::Result<()> {
    app.command("user:create")
        .expects_question("Name", "Grace Hopper")
        .expects_question("Email address", "grace@example.com")
        .expects_password("Password", "compiler-first")
        .await
        .assert_successful();

    app.assert_database_has("users", json!({ "name": "Grace Hopper", "email": "grace@example.com" }))
        .await;
    Ok(())
}

#[laravel::test]
async fn it_refuses_a_taken_email_or_short_password(app: Application) -> laravel::Result<()> {
    create!(User::factory() { email: "taken@example.com" }).await?;

    app.command("user:create --name Someone --email taken@example.com")
        .expects_password("Password", "long-enough-password")
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("already been taken");

    app.command("user:create --name Someone --email new@example.com")
        .expects_password("Password", "short")
        .await
        .assert_exit_code(1);

    app.assert_database_missing("users", json!({ "email": "new@example.com" }))
        .await;
    Ok(())
}
