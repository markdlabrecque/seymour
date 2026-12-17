use laravel::pagination::Paginator;
use serde::Serialize;
use serde_json::Value;

/// The `links` prop that the `Pagination` component draws: the paginator's previous, numbered and
/// next links, or none when a single page holds everything.
///
/// # Errors
///
/// Fails when the page can't be serialized.
pub fn page_links<T: Serialize>(page: &Paginator<T>) -> serde_json::Result<Value> {
    if page.current_page() == 1 && !page.has_more_pages() {
        return Ok(Value::Array(Vec::new()));
    }

    // The paginator builds its links only while it serializes.
    let mut json = serde_json::to_value(page)?;

    Ok(json["links"].take())
}
