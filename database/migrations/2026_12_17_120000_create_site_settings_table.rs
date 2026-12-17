use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("site_settings", |table| {
            table.id();
            table.string("name").length(60);
            table.timestamps();
        })
        .await
}
