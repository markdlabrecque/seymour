use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn it_lists_editors_oldest_first(app: Application) -> laravel::Result<()> {
    create!(User::factory() {
        name: "Grace Hopper",
        email: "grace@example.com",
        created_at: laravel::now() - 1.days(),
    })
    .await?;
    create!(User::factory() {
        name: "Ada Lovelace",
        email: "ada@example.com",
        created_at: laravel::now() - 2.days(),
    })
    .await?;

    let result = app.command("user:list").await;
    result.assert_successful();
    assert_eq!(
        result.output(),
        "Ada Lovelace <ada@example.com>\nGrace Hopper <grace@example.com>\n"
    );
    Ok(())
}

#[laravel::test]
async fn it_prints_no_password_or_other_fields(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { name: "Ada Lovelace", email: "ada@example.com" }).await?;

    let result = app.command("user:list").await;
    result
        .assert_successful()
        .assert_output_missing("password")
        .assert_output_missing("$argon")
        .assert_output_missing("$2y");
    assert_eq!(result.output(), "Ada Lovelace <ada@example.com>\n");
    assert!(!result.output().contains(&user.id.to_string()));
    Ok(())
}

#[laravel::test]
async fn it_succeeds_with_no_editors(app: Application) -> laravel::Result<()> {
    app.command("user:list").await.assert_successful().assert_no_output();
    Ok(())
}
