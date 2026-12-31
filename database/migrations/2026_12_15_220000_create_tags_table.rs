use laravel::db::{self, Transaction};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("tags", |table| {
            table.id();
            table.string("name").length(50);
            table.timestamps();
        })
        .await?;

    // Tags are unique however their capitals differ. The schema builder has no expression indexes.
    db::query!(tx, "CREATE UNIQUE INDEX tags_name_lower_unique ON tags (lower(name))")
        .statement()
        .await?;

    Ok(())
}
