use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("preview_links", |table| {
            table.id();
            // The content type's table and the entry's key, as in `held_edits`.
            table.string("entry_type");
            table.big_integer("entry_id");
            // The held copy the link previews; none for a draft. No foreign key, so that publishing
            // the copy leaves the row to redirect from.
            table.big_integer("held_edit_id").nullable();
            table.string("token").unique();
            table.timestamps();

            table.index(["entry_type", "entry_id"]);
        })
        .await
}
