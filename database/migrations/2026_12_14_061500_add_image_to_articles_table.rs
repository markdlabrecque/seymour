use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("articles", |table| {
            table.foreign_id("image_id").nullable().references("media").null_on_delete();
        })
        .await
}
