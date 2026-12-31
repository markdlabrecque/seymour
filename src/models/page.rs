use laravel::db::{self, Builder, Condition};
use laravel::head::Head;
use laravel::model::{Changes, Column, Faker, HasMany, Hooks, IntoCreate, Relation as _, create, factory, model};
use laravel::time::Timestamp;

use crate::content::fields::{Boolean, HasImageTexts, ImageTexts, Referenceable, RichTextField, Slug, Text};
use crate::content::{ContentType, Fields, Publication, Publishable, State, Status};
use crate::models::PageImageText;
use crate::routes::web::RESERVED;
use crate::support::RichText;

#[model(hooks)]
pub struct Page {
    pub id: u64,
    pub title: String,
    pub slug: String,
    pub body: RichText,
    #[default]
    pub show_in_nav: bool,
    /// Whether `/` shows this page. A partial unique index allows one.
    #[default]
    pub is_front_page: bool,
    /// The place in the menu, lowest first. A sequence gives a page new to the menu the last
    /// place, so positions can have gaps.
    #[default]
    pub nav_position: i64,
    #[default]
    pub status: Status,
    /// When the page first went live, or will. Unpublishing a live page keeps it, so the slug
    /// stays locked.
    pub published_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub image_texts: HasMany<PageImageText>,
}

impl Page {
    /// The pages in the menu, drafts included, in menu order. The front page is left out: the
    /// site's name already links to it.
    pub fn in_menu() -> Builder<Self> {
        Self::query()
            .filter(Self::show_in_nav.eq(true))
            .filter(Self::is_front_page.eq(false))
            .order_by(Self::nav_position.asc())
            .order_by(Self::id.asc())
    }
}

impl Hooks for Page {
    /// A page that enters the menu goes last, as a new one does: one ticked again, or one that
    /// stops being the front page.
    async fn updating(&mut self, changes: &Changes<Self>) -> laravel::Result<()> {
        let entered = changes.has(Self::show_in_nav) || changes.has(Self::is_front_page);
        if entered && self.show_in_nav && !self.is_front_page {
            self.nav_position = db::query!("SELECT nextval('pages_nav_position_seq')")
                .scalar::<i64>()
                .await?
                .ok_or_else(|| laravel::Error::msg("the menu sequence gave no value"))?;
        }
        Ok(())
    }
}

impl HasImageTexts for Page {
    type Row = PageImageText;

    const ONE: &'static str = "a page";

    fn with_row_image(media: u64) -> Condition {
        Self::image_texts.exists_where(PageImageText::image_id.eq(Some(media)))
    }
}

impl ContentType for Page {
    const LABEL: &'static str = "Page";
    const PLURAL: &'static str = "Pages";
    const ADMIN_PATH: &'static str = "pages";
    const CREATED_MESSAGE: &'static str = "Draft saved.";
    const CREATE_LABEL: &'static str = "Save draft";
    const SEARCHES_TEXT: bool = true;
    const KEEPS_VERSIONS: bool = true;
    const MENU: bool = true;
    const SYSTEM_COLUMNS: &'static [&'static str] = &[
        "id",
        "nav_position",
        "status",
        "published_at",
        "created_at",
        "updated_at",
    ];

    fn fields() -> Fields<Self> {
        Fields::new()
            .add(Text::new(Self::title, "Title").max_length(255))
            .add(
                Slug::new(Self::slug, "Slug")
                    .from(Self::title)
                    .unique()
                    .example("about-us")
                    .reserved(RESERVED)
                    .locked_when(Self::was_published)
                    .locked_message("This page has been published, so its slug can't change.")
                    .hint("Lowercase letters, numbers and hyphens. It locks when the page is first published.")
                    .locked_hint("Locked: this page has been published, so its address may already be shared."),
            )
            .add(RichTextField::new(Self::body, "Body").not_blank("Write something in the body."))
            .add(Boolean::new(Self::show_in_nav, "Show in navigation"))
            .add(Boolean::new(Self::is_front_page, "Use as front page").only_one())
            .add_linked(ImageTexts::new("Images and text"))
    }

    fn query() -> Builder<Self> {
        Self::query()
    }

    fn admin_index() -> Builder<Self> {
        Self::query()
            .order_by(Self::updated_at.desc())
            .order_by(Self::id.desc())
    }

    fn title_column() -> Column<Self, String> {
        Self::title
    }

    fn status_is(state: State) -> Option<Condition> {
        Self::in_state(state)
    }

    fn title(&self) -> &str {
        &self.title
    }

    fn updated_at_column() -> Column<Self, Timestamp> {
        Self::updated_at
    }

    fn public_url(&self) -> Option<String> {
        Some(format!("/{}", self.slug))
    }

    fn preview_url(&self) -> Option<String> {
        Some(format!("/admin/pages/{}/preview", self.id))
    }

    fn publication(&self) -> Option<Publication> {
        Some(self.publication_state())
    }
}

impl Referenceable for Page {}

impl Publishable for Page {
    const SCHEDULABLE: bool = true;

    fn status_column() -> Column<Self, Status> {
        Self::status
    }

    fn published_at_column() -> Column<Self, Option<Timestamp>> {
        Self::published_at
    }
}

impl From<&Page> for Head {
    fn from(page: &Page) -> Self {
        Head::new()
            .title(&page.title)
            .description(page.body.excerpt(RichText::DESCRIPTION_CHARS))
    }
}

#[factory(Page)]
pub struct PageFactory;

impl PageFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Page> {
        create!(Page {
            title: fake.sentence(),
            slug: fake.unique().slug(),
            body: RichText::paragraph(fake.paragraph()),
        })
    }

    #[must_use]
    pub fn published(self) -> Self {
        self.state(|page, _| page.status(Status::Published).published_at(laravel::now()))
    }
}
