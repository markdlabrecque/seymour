pub mod backups;
pub mod heic;
pub mod image_metadata;
pub mod pagination;
pub mod rich_text;
pub mod xml;

pub use pagination::page_links;
pub use rich_text::RichText;

/// A `like` pattern that matches `text` exactly: `%`, `_` and `\` lose their meaning, so on
/// PostgreSQL `like` becomes a comparison that ignores capitals.
#[must_use]
pub fn escape_like(text: &str) -> String {
    text.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")
}

/// The public address of `path`, built from `APP_URL` so that a request's `Host` header can't
/// change what a feed reader or search engine is told.
#[must_use]
pub fn site_url(path: &str) -> String {
    format!("{}{path}", laravel::config().app.url)
}
