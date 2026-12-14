use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("articles", |table| {
            table.date("updated_on").nullable();
        })
        .await
}
