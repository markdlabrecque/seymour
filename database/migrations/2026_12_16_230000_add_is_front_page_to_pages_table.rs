use laravel::db::{self, Transaction};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("pages", |table| {
            table.boolean("is_front_page").default(false);
        })
        .await?;

    // At most one front page, even for two saves at once. The schema builder has no partial indexes.
    db::query!(
        tx,
        "CREATE UNIQUE INDEX pages_one_front_page ON pages (is_front_page) WHERE is_front_page"
    )
    .statement()
    .await?;

    Ok(())
}
