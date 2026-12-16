pub mod image_metadata;
pub mod rich_text;

pub use rich_text::RichText;

/// A `like` pattern that matches `text` exactly: `%`, `_` and `\` lose their meaning, so on
/// PostgreSQL `like` becomes a comparison that ignores capitals.
#[must_use]
pub fn escape_like(text: &str) -> String {
    text.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")
}
