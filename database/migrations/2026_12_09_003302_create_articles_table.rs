use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("articles", |table| {
            table.id();
            table.string("title");
            table.string("slug").unique();
            table.jsonb("body");
            table.string("status").default("draft").index();
            table.timestamp("published_at").nullable();
            table.timestamps();
        })
        .await
}
