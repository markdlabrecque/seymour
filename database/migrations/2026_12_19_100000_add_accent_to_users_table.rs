use laravel::db::Transaction;

/// An editor's colour combination for the admin, by name. Null means the design's own colours.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.string("accent").nullable();
        })
        .await
}
