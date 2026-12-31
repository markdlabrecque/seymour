use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("article_tag", |table| {
            table.foreign_id("article_id").constrained().cascade_on_delete();
            table.foreign_id("tag_id").constrained().cascade_on_delete();
            // The order the editor put the tags in.
            table.big_integer("position");

            table.unique(["article_id", "tag_id"]);
            table.index("tag_id");
        })
        .await
}
