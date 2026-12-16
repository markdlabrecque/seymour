use laravel::db::{self, Builder};
use laravel::model::Column;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::content::fields::Text;
use crate::content::{ContentType, Fields};

/// The longest a tag's name may be.
pub const MAX_NAME_LENGTH: usize = 50;

/// A label that articles share, such as `garden`. Editors rename it on the Tags screen, and every
/// article that links it shows the new name.
#[model]
pub struct Tag {
    pub id: u64,
    pub name: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl ContentType for Tag {
    const LABEL: &'static str = "Tag";
    const PLURAL: &'static str = "Tags";
    const ADMIN_PATH: &'static str = "tags";
    const SYSTEM_COLUMNS: &'static [&'static str] = &["id", "created_at", "updated_at"];

    fn fields() -> Fields<Self> {
        Fields::new().add(
            Text::new(Self::name, "Name")
                .max_length(MAX_NAME_LENGTH)
                .unique_ignoring_case(),
        )
    }

    fn query() -> Builder<Self> {
        Self::query()
    }

    fn admin_index() -> Builder<Self> {
        Self::query().order_by(db::raw!("lower(name)")).order_by(Self::id.asc())
    }

    fn title(&self) -> &str {
        &self.name
    }

    fn updated_at_column() -> Column<Self, Timestamp> {
        Self::updated_at
    }
}

#[factory(Tag)]
pub struct TagFactory;

impl TagFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Tag> {
        create!(Tag {
            name: fake.unique().word(),
        })
    }
}
