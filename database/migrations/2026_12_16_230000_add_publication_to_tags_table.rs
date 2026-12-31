use laravel::db::{self, Transaction};

/// Tags that existed before they could be unpublished were all shown, so they start published, first
/// published when they were made. The defaults cover every way a new tag is inserted.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("tags", |table| {
            table.string("status").default("published");
            table.timestamp("published_at").nullable().use_current();
        })
        .await?;

    db::query!(tx, "UPDATE tags SET published_at = created_at")
        .statement()
        .await?;

    Ok(())
}
