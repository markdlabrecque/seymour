use laravel::foundation::Inspiring;
use laravel::testing::prelude::*;

#[laravel::test]
async fn it_prints_an_inspiring_quote(app: Application) -> laravel::Result<()> {
    let result = app.command("inspire").await;
    result.assert_successful();

    let quote = result.output().trim();
    assert_ne!(quote, "");
    assert!(
        Inspiring::default().quotes().iter().any(|known| known == quote),
        "unexpected quote: {quote:?}"
    );
    Ok(())
}
