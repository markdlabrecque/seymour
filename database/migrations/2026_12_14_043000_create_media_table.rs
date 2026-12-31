use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("media", |table| {
            table.id();
            table.string("disk");
            table.string("path");
            table.string("mime");
            table.big_integer("size_bytes");
            table.integer("width");
            table.integer("height");
            table.string("alt").length(500).nullable();
            table.boolean("decorative").default(false);
            table.jsonb("variants").default("{}");
            table.timestamps();
        })
        .await
}
