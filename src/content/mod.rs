//! Content types declared in code: a `#[model]` struct plus a list of typed fields that validate,
//! decode and write its editable columns.
//!
//! See `docs/design/field-adapter.md`.

mod field;
pub mod fields;
mod fields_list;
mod pipeline;
mod schema;

use laravel::model::Model;
use laravel::routing::RouteModel;
use serde::Serialize;

pub use self::field::{AnyField, Assignment, Field, FieldError};
pub use self::fields_list::Fields;
pub use self::pipeline::Decoded;
pub use self::schema::{EntryProps, FieldConfig, FieldSchema, SCHEMA_VERSION};

/// A model that editors manage through its [`fields`](Self::fields).
///
/// Only the fields' columns can be written from a request. Every other column is a system
/// column that the application sets itself.
pub trait ContentType: Model + RouteModel + Serialize {
    /// The columns that no field writes, such as the key, the publication state and the
    /// timestamps. `every_content_type_matches_its_table` checks that each model column is either
    /// a field's or listed here.
    const SYSTEM_COLUMNS: &'static [&'static str];

    fn fields() -> Fields<Self>;
}
