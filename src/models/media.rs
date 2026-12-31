use std::collections::BTreeMap;

use laravel::db::Json;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

/// One file in the media library. No entry owns it, so several can use it.
#[model]
pub struct Media {
    pub id: u64,
    pub disk: String,
    pub path: String,
    pub mime: String,
    pub size_bytes: u64,
    pub width: u32,
    pub height: u32,
    pub alt: Option<String>,
    /// The name of the file the editor uploaded, for finding it in the admin. Never part of a path,
    /// and never shown on public pages. Media uploaded before it was kept has none.
    #[default]
    pub original_name: Option<String>,
    /// The image adds nothing for someone who can't see it, so pages give it an empty alt.
    #[default]
    pub decorative: bool,
    /// Paths of the resized copies, keyed by their width in pixels.
    #[default]
    pub variants: Json<BTreeMap<u32, String>>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(Media)]
pub struct MediaFactory;

impl MediaFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Media> {
        create!(Media {
            disk: "public",
            path: format!("media/{}.jpg", fake.unique().slug()),
            mime: "image/jpeg",
            size_bytes: 245_760_u64,
            width: 1600_u32,
            height: 1200_u32,
            alt: fake.sentence(),
        })
    }
}
