use laravel::model::{create, model};
use laravel::time::Timestamp;

/// What editors set on the Settings screen. There is one row, with the id 1, once it is saved.
#[model]
pub struct SiteSettings {
    pub id: u64,
    pub name: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// The name visitors see, read once per request. Until editors save one it is `APP_NAME`, so an
/// upgraded site keeps its name.
#[laravel::once]
pub async fn site_name() -> laravel::Result<String> {
    let saved = SiteSettings::find(1).await?;
    Ok(saved.map_or_else(|| laravel::config().app.name.clone(), |settings| settings.name))
}

/// Saves the site's name in the one settings row, creating it the first time.
///
/// # Errors
///
/// Fails when the database can't be written.
pub async fn save_site_name(name: String) -> laravel::Result<()> {
    SiteSettings::update_or_create(SiteSettings::id.eq(1), create!(SiteSettings { name, .. })).await?;
    Ok(())
}
