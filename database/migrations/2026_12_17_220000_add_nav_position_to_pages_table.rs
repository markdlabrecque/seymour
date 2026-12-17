use laravel::db::{self, Transaction};

/// Numbers the pages in today's header order, by title, so nothing moves on upgrade. The sequence
/// gives a new page the last place. The constraint is deferrable so that a swap in one statement
/// is checked at its end, not row by row.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(
        tx,
        "ALTER TABLE pages ADD COLUMN nav_position bigint;
        CREATE SEQUENCE pages_nav_position_seq OWNED BY pages.nav_position;
        UPDATE pages SET nav_position = ordered.n
            FROM (SELECT id, row_number() OVER (ORDER BY title, id) AS n FROM pages) ordered
            WHERE pages.id = ordered.id;
        SELECT setval('pages_nav_position_seq', COALESCE((SELECT max(nav_position) FROM pages), 0) + 1, false);
        ALTER TABLE pages ALTER COLUMN nav_position SET DEFAULT nextval('pages_nav_position_seq'),
            ALTER COLUMN nav_position SET NOT NULL;
        ALTER TABLE pages ADD CONSTRAINT pages_nav_position_unique UNIQUE (nav_position)
            DEFERRABLE INITIALLY IMMEDIATE;"
    )
    .unprepared()
    .await?;

    Ok(())
}
