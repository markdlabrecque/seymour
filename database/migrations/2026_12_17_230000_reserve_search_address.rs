use laravel::db::{self, Transaction};

/// The site now answers `/search` itself, which would hide a page at that address. A published
/// page's address is locked in the admin, so the message gives the statement that changes it.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    let taken = db::query!(tx, "select id, title from pages where slug = 'search'")
        .select()
        .await?;

    if let Some(page) = taken.first() {
        let id = page.try_get::<i64>("id")?;
        let title = page.try_get::<String>("title")?;
        return Err(laravel::Error::msg(format!(
            "The page \"{title}\" (id {id}) uses the address \"search\", which the site now needs. \
             Nothing was changed. Give the page another address and run the migrations again: \
             update pages set slug = 'new-address' where id = {id};"
        )));
    }

    Ok(())
}
