use laravel::Enum;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::support::RichText;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Draft,
    Published,
}

#[model]
pub struct Article {
    pub id: u64,
    pub title: String,
    pub slug: String,
    pub body: RichText,
    #[default]
    pub status: Status,
    /// When the article was first published. Unpublishing keeps it, so the slug stays locked.
    pub published_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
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
