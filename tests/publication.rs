use app::content::Publishable;
use app::models::Article;
use laravel::testing::prelude::*;

#[laravel::test]
async fn published_returns_only_published_entries(_app: Application) -> laravel::Result<()> {
    Article::factory().create().await?;
    let live = Article::factory().published().create().await?;

    let found = <Article as Publishable>::published().get().await?;

    assert_eq!(found.len(), 1);
    assert_eq!(found[0].id, live.id);
    Ok(())
}
