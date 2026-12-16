use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("article_image_texts", |table| {
            table.id();
            table.foreign_id("article_id").constrained().cascade_on_delete();
            // Deleting media clears it from the row, which keeps its text and place.
            table.foreign_id("image_id").nullable().references("media").null_on_delete();
            table.text("text").nullable();
            // The order the editor put the rows in.
            table.big_integer("position");

            table.unique(["article_id", "position"]);
            table.index("image_id");
        })
        .await
}
