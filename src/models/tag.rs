use laravel::db::{self, Builder, Condition};
use laravel::model::Column;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::content::fields::Text;
use crate::content::{ContentType, Fields, Publication, Publishable, State, Status};

/// The longest a tag's name may be.
pub const MAX_NAME_LENGTH: usize = 50;

/// A label that articles share, such as `garden`. Editors rename it on the Tags screen, and every
/// article that links it shows the new name. An unpublished tag keeps its links, but visitors don't see
/// it.
#[model]
pub struct Tag {
    pub id: u64,
    pub name: String,
    #[default]
    pub status: Status,
    /// When the tag was first published. Unpublishing keeps it.
    #[default]
    pub published_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl ContentType for Tag {
    const LABEL: &'static str = "Tag";
    const PLURAL: &'static str = "Tags";
    const ADMIN_PATH: &'static str = "tags";
    const SYSTEM_COLUMNS: &'static [&'static str] = &["id", "status", "published_at", "created_at", "updated_at"];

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

    fn title_column() -> Column<Self, String> {
        Self::name
    }

    fn status_is(state: State) -> Option<Condition> {
        Self::in_state(state)
    }

    fn title(&self) -> &str {
        &self.name
    }

    fn updated_at_column() -> Column<Self, Timestamp> {
        Self::updated_at
    }

    fn publication(&self) -> Option<Publication> {
        Some(self.publication_state())
    }
}

impl Publishable for Tag {
    const RESERVES_ADDRESS: bool = false;

    fn status_column() -> Column<Self, Status> {
        Self::status
    }

    fn published_at_column() -> Column<Self, Option<Timestamp>> {
        Self::published_at
    }

    // A tag can't be scheduled. The database stamps a new tag, and its clock running ahead of the
    // app's must not read as a schedule.
    fn goes_live_later(&self) -> bool {
        false
    }

    // Nor does a query compare that stamp with the app's clock.
    fn is_live() -> Condition {
        Self::status.eq(Status::Published)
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
