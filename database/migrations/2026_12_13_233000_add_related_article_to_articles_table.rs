use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("articles", |table| {
            table
                .foreign_id("related_article_id")
                .nullable()
                .references("articles")
                .null_on_delete();
        })
        .await
}
