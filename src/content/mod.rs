//! Content types declared in code: a `#[model]` struct plus a list of typed fields that validate,
//! decode and write its editable columns.
//!
//! See `docs/design/field-adapter.md`.

mod field;
pub mod fields;
mod fields_list;
mod held;
mod pipeline;
mod publication;
mod schema;
pub mod search;
pub mod versions;

use laravel::db::{Builder, Condition};
use laravel::model::{Column, Model};
use laravel::routing::RouteModel;
use laravel::time::Timestamp;
use laravel::url::RouteParam;
use serde::Serialize;

pub use self::field::{AnyField, Assignment, BoxFuture, Decoding, Field, FieldError, LinkedField, LinkedWrite};
pub use self::fields_list::Fields;
pub use self::held::{Change, Changes, Overlay, version};
pub use self::pipeline::Decoded;
pub use self::publication::{Publication, Publishable, State, Status};
pub use self::schema::{ContentTypeProps, EntryProps, FieldConfig, FieldSchema, SCHEMA_VERSION};
pub use self::versions::{Past, Restored, Saver};

/// A model that editors manage through its [`fields`](Self::fields).
///
/// Only the fields' columns can be written from a request. Every other column is a system
/// column that the application sets itself.
pub trait ContentType: Model<Key = u64> + RouteModel + RouteParam + Serialize {
    /// The singular name editors see, such as `"Article"`.
    const LABEL: &'static str;
    const PLURAL: &'static str;
    /// The admin URL segment, such as `"articles"` for `/admin/articles`. Each type's is distinct.
    const ADMIN_PATH: &'static str;
    const CREATED_MESSAGE: &'static str = "Saved.";
    const UPDATED_MESSAGE: &'static str = "Changes saved.";
    /// The label of the button that saves a new entry.
    const CREATE_LABEL: &'static str = "Save";
    /// Whether the type has a Menu screen, at `/admin/{ADMIN_PATH}/menu`.
    const MENU: bool = false;

    /// The columns that no field writes, such as the key, the publication state and the
    /// timestamps. `every_content_type_matches_its_table` checks that each model column is either
    /// a field's or listed here.
    const SYSTEM_COLUMNS: &'static [&'static str];

    fn fields() -> Fields<Self>;

    /// The base query that generic code builds on.
    fn query() -> Builder<Self>;

    /// Whether the admin search also reads the entry's text, which takes the `search` column and
    /// an arm in each function of the `add_text_search` migration.
    const SEARCHES_TEXT: bool = false;

    /// Whether each save keeps a version of the edit form, in `entry_versions`.
    const KEEPS_VERSIONS: bool = false;

    /// Every entry, in the order the admin index lists them. The order is total, so that no entry
    /// repeats or goes missing between pages.
    fn admin_index() -> Builder<Self> {
        Self::query()
    }

    /// The column editors search by title.
    fn title_column() -> Column<Self, String>;

    /// Narrows the admin index to entries in `state`, or `None` for a state this type's entries
    /// are never in, which for a type that doesn't publish is every state.
    /// `content_types_that_publish_can_be_filtered` holds it to
    /// [`publication`](Self::publication).
    #[must_use]
    fn status_is(_state: State) -> Option<Condition> {
        None
    }

    fn title(&self) -> &str;

    /// When an editor last changed the entry. A save that changes only linked fields moves it too.
    fn updated_at_column() -> Column<Self, Timestamp>;

    fn updated_at(&self) -> Timestamp {
        *Self::updated_at_column().get(self)
    }

    /// Where visitors see the entry, such as `/articles/hello`. Admin links use it.
    fn public_url(&self) -> Option<String> {
        None
    }

    /// Where editors see the saved entry as visitors would, published or not.
    fn preview_url(&self) -> Option<String> {
        None
    }

    /// The entry's publication state, for types that publish.
    fn publication(&self) -> Option<Publication> {
        None
    }
}
