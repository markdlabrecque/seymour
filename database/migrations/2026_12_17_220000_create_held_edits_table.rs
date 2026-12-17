use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("held_edits", |table| {
            table.id();
            // The content type's table and the entry's key. One table serves every type, so no
            // foreign key can cover the pair.
            table.string("entry_type");
            table.big_integer("entry_id");
            table.foreign_id("user_id").nullable().references("users").null_on_delete();
            table.jsonb("values");
            table.timestamps();

            table.unique(["entry_type", "entry_id"]);
        })
        .await
}
