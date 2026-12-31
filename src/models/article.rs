use laravel::db::{Builder, Condition};
use laravel::head::{Head, OgType};
use laravel::model::{Column, Faker, HasMany, IntoCreate, Relation as _, create, factory, model};
use laravel::time::{Timestamp, civil};

use crate::content::fields::{
    Date, HasImageTexts, ImageTexts, MediaField, Reference, Referenceable, RichTextField, Slug, Tags, Text,
};
use crate::content::{ContentType, Fields, Publication, Publishable, State, Status};
use crate::models::ArticleImageText;
use crate::support::RichText;

#[model]
pub struct Article {
    pub id: u64,
    pub title: String,
    pub slug: String,
    /// What lists and link previews say the article is about.
    pub summary: Option<String>,
    pub body: RichText,
    pub related_article_id: Option<u64>,
    pub image_id: Option<u64>,
    #[default]
    pub status: Status,
    /// When the article first went live, or will. Unpublishing a live article keeps it, so the slug
    /// stays locked.
    pub published_at: Option<Timestamp>,
    /// The day an editor says the article was last revised, shown to readers. It is theirs to set,
    /// unlike `updated_at`, which moves on every save that changes the article.
    pub updated_on: Option<civil::Date>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub image_texts: HasMany<ArticleImageText>,
}

impl HasImageTexts for Article {
    type Row = ArticleImageText;

    const ONE: &'static str = "an article";

    fn with_row_image(media: u64) -> Condition {
        Self::image_texts.exists_where(ArticleImageText::image_id.eq(Some(media)))
    }
}

impl ContentType for Article {
    const LABEL: &'static str = "Article";
    const PLURAL: &'static str = "Articles";
    const ADMIN_PATH: &'static str = "articles";
    const CREATED_MESSAGE: &'static str = "Draft saved.";
    const CREATE_LABEL: &'static str = "Save draft";
    const SEARCHES_TEXT: bool = true;
    const KEEPS_VERSIONS: bool = true;
    const SYSTEM_COLUMNS: &'static [&'static str] = &["id", "status", "published_at", "created_at", "updated_at"];

    fn fields() -> Fields<Self> {
        Fields::new()
            .add(Text::new(Self::title, "Title").max_length(255))
            .add(
                Slug::new(Self::slug, "Slug")
                    .from(Self::title)
                    .unique()
                    .example("my-first-article")
                    .locked_when(Self::was_published)
                    .prefix("/articles/")
                    .locked_message("This article has been published, so its slug can't change.")
                    .hint("Lowercase letters, numbers and hyphens. It locks when the article is first published.")
                    .locked_hint("Locked: this article has been published, so its address may already be shared."),
            )
            .add(Text::optional(Self::summary, "Summary").max_length(300).multiline())
            .add(RichTextField::new(Self::body, "Body").not_blank("Write something in the body."))
            .add(Date::optional(Self::updated_on, "Updated"))
            .add(Reference::<Self, Self>::new(
                Self::related_article_id,
                "Related article",
            ))
            .add(MediaField::new(Self::image_id, "Image"))
            .add_linked(Tags::new("Tags"))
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
        Some(format!("/articles/{}", self.slug))
    }

    fn preview_url(&self) -> Option<String> {
        Some(format!("/admin/articles/{}/preview", self.id))
    }

    fn publication(&self) -> Option<Publication> {
        Some(self.publication_state())
    }
}

impl Referenceable for Article {}

impl Publishable for Article {
    const SCHEDULABLE: bool = true;

    fn status_column() -> Column<Self, Status> {
        Self::status
    }

    fn published_at_column() -> Column<Self, Option<Timestamp>> {
        Self::published_at
    }
}

/// The image is left to the handler, because its address takes a query.
impl From<&Article> for Head {
    fn from(article: &Article) -> Self {
        let description = article
            .summary
            .clone()
            .unwrap_or_else(|| article.body.excerpt(RichText::DESCRIPTION_CHARS));

        Head::new()
            .title(&article.title)
            .description(description)
            .og_type(OgType::Article)
    }
}

#[factory(Article)]
pub struct ArticleFactory;

impl ArticleFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Article> {
        create!(Article {
            title: fake.sentence(),
            slug: fake.unique().slug(),
            body: RichText::paragraph(fake.paragraph()),
        })
    }

    #[must_use]
    pub fn published(self) -> Self {
        self.state(|article, _| article.status(Status::Published).published_at(laravel::now()))
    }
}
