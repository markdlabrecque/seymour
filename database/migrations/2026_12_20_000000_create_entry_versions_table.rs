use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // One row per save of an article or page: the edit form as it stood after the save. The values
    // name media, tags and entries without foreign keys, so a version stays intact when they are
    // deleted. Entries can't be deleted today; if that changes, their history goes with them.
    tx.schema()
        .create("entry_versions", |table| {
            table.id();
            table.string("entry_type");
            table.big_integer("entry_id");
            table.foreign_id("user_id").nullable().references("users").null_on_delete();
            table.string("kind");
            table.jsonb("values");
            table.timestamp("created_at");

            table.index(["entry_type", "entry_id", "id"]);
        })
        .await
}
