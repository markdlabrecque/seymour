use laravel::db::seeder;
use laravel::model::create;

use crate::models::{Article, User};

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    create!(User::factory() {
        name: "Test User",
        email: "test@example.com",
    })
    .await?;

    Article::factory().published().count(3).create().await?;
    Article::factory().create().await?;

    Ok(())
}
