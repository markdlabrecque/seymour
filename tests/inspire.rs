use laravel::testing::prelude::*;

#[laravel::test]
async fn it_prints_an_inspiring_quote(app: Application) -> laravel::Result<()> {
    let result = app.command("inspire").await;

    result.assert_successful();
    assert!(!result.output().trim().is_empty(), "expected an inspiring quote");
    Ok(())
}
