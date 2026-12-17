//! The default seeder fills an empty database with the same demo content every time, so two seeded
//! copies of the app look alike. All text is invented for this project and `demo-image.jpg` was
//! drawn for it, so a public demo site can show both. Nothing here needs the network.

use std::collections::HashMap;

use laravel::db::{self, seeder, values};
use laravel::model::{create, update};
use laravel::storage;
use laravel::time::Timestamp;
use serde_json::{Value, json};

use crate::content::fields::ImageTextRow;
use crate::jobs::make_variants::MakeVariants;
use crate::models::{Article, ArticleImageText, Media, Page, PageImageText, Status, Tag, User};
use crate::support::RichText;

const IMAGE: &[u8] = include_bytes!("demo-image.jpg");
/// Fixed, unlike an upload's random name, so seeding twice writes the same file.
const IMAGE_PATH: &str = "media/demo-mountains.jpg";

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    let epoch = at("2026-08-01T09:00:00Z")?;
    create!(User::factory() {
        name: "Test User",
        email: "test@example.com",
        email_verified_at: epoch,
        created_at: epoch,
        updated_at: epoch,
    })
    .await?;

    let image = demo_image().await?;

    let mut tags = Tags::default();

    let slow_week = create!(Article {
        title: "Notes from a slow week",
        slug: "notes-from-a-slow-week",
        summary: "A week with nothing much in it, and why that was the point.",
        body: body(&[
            p("Nothing much happened, and that was the point. The kettle went on early, the post came late, and the afternoon belonged to a half-finished crossword."),
            figure(image.id, "The kettle, on early again."),
            p("A slow week is easier to plan than it sounds."),
            list(&["Say no to one thing before Monday.", "Leave one evening empty.", "Finish something small."]),
        ])?,
        status: Status::Published,
        published_at: at("2026-09-14T09:00:00Z")?,
        created_at: at("2026-09-13T18:00:00Z")?,
        updated_at: at("2026-09-14T09:00:00Z")?,
    })
    .await?;

    image_texts::<ArticleImageText>(
        slow_week.id,
        &[
            (
                Some(image.id),
                "Tuesday's view from the kitchen, more or less.\nThe hills stayed where they were all week.",
            ),
            (None, "Wednesday was for soup, and nothing else worth a picture."),
        ],
    )
    .await?;

    let quiet_mornings = create!(Article {
        title: "A field guide to quiet mornings",
        slug: "a-field-guide-to-quiet-mornings",
        summary: "How a calm start is set up the night before, from the cleared table to the first light in the valley.",
        body: body(&[
            p("Quiet mornings do not happen by accident. They begin the night before, with a cleared table and a coat by the door."),
            h2("Before the light comes"),
            p("Stand at the window for a minute. Watch the street wake up without you, and notice which houses turn their lamps on first."),
            h2("When the light arrives"),
            p("The valley fills with colour a little at a time. Pour something warm and let it."),
        ])?,
        image_id: image.id,
        related_article_id: slow_week.id,
        updated_on: jiff_date(2026, 10, 20),
        status: Status::Published,
        published_at: at("2026-10-02T07:30:00Z")?,
        created_at: at("2026-10-01T20:00:00Z")?,
        updated_at: at("2026-10-20T08:00:00Z")?,
    })
    .await?;

    let loaves = create!(Article {
        title: "Three small loaves",
        slug: "three-small-loaves",
        summary: "What a Sunday of baking teaches about patience.",
        body: body(&[
            p("Bread teaches patience. A loaf made on a Sunday is better than one bought in a hurry on a Tuesday."),
            p("Keep the recipe short: flour, water, salt, time."),
        ])?,
        status: Status::Published,
        published_at: at("2026-11-05T16:45:00Z")?,
        created_at: at("2026-11-04T12:00:00Z")?,
        updated_at: at("2026-11-05T16:45:00Z")?,
    })
    .await?;

    let reading_list = create!(Article {
        title: "Winter reading list",
        slug: "winter-reading-list",
        summary: "Books for the dark months, still being chosen.",
        body: body(&[
            p("A first draft of the winter reading list. The shortlist is still changing, so it is not ready to share."),
            list(&["Something long and slow.", "Something short and sharp."]),
        ])?,
        created_at: at("2026-12-01T10:15:00Z")?,
        updated_at: at("2026-12-01T10:15:00Z")?,
    })
    .await?;

    tags.link(&slow_week, &["slow living", "winter"]).await?;
    tags.link(&quiet_mornings, &["slow living", "garden"]).await?;
    tags.link(&loaves, &["baking"]).await?;
    // Only a draft has this tag, so visitors find no list for it.
    tags.link(&reading_list, &["winter", "reading"]).await?;

    let about = create!(Page {
        title: "About",
        slug: "about",
        body: body(&[
            h2("A small demo site"),
            p("This site holds invented articles and pages. It exists to show what the content system can do."),
            p("Every article, date and image here was made up for the demo."),
        ])?,
        show_in_nav: true,
        status: Status::Published,
        published_at: at("2026-08-03T12:00:00Z")?,
        created_at: at("2026-08-02T12:00:00Z")?,
        updated_at: at("2026-08-03T12:00:00Z")?,
    })
    .await?;
    image_texts::<PageImageText>(
        about.id,
        &[
            (
                Some(image.id),
                "The hills in this drawing are not a real place.\nThey were drawn for the demo, so anyone may show them.",
            ),
            (None, "A row can also be text alone, or a picture alone."),
        ],
    )
    .await?;

    create!(Page {
        title: "Colophon",
        slug: "colophon",
        body: body(&[
            p("The pages use the system sans-serif font and are styled with Tailwind. The picture used in this demo is an original drawing."),
            json!({ "type": "paragraph", "content": [
                { "type": "text", "text": "The assets are built with " },
                { "type": "text", "text": "npm run build", "marks": [{ "type": "code" }] },
                { "type": "text", "text": ", " },
                { "type": "text", "text": "by hand", "marks": [{ "type": "strike" }] },
                { "type": "text", "text": " in CI." },
            ] }),
            json!({ "type": "horizontalRule" }),
            json!({ "type": "codeBlock", "attrs": { "language": "sh" }, "content": text(
                "npm ci\nnpm run build -- --mode production --outDir public/build --emptyOutDir --logLevel info --sourcemap false",
            ) }),
        ])?,
        status: Status::Published,
        published_at: at("2026-08-04T12:00:00Z")?,
        created_at: at("2026-08-04T10:00:00Z")?,
        updated_at: at("2026-08-04T12:00:00Z")?,
    })
    .await?;

    create!(Page {
        title: "Contact",
        slug: "contact",
        body: body(&[p(
            "A contact page is planned. Until it is ready, this draft stays out of sight."
        )])?,
        created_at: at("2026-12-02T09:30:00Z")?,
        updated_at: at("2026-12-02T09:30:00Z")?,
    })
    .await?;

    Ok(())
}

/// Gives an entry its rows of images and text, in this order.
async fn image_texts<R: ImageTextRow>(entry_id: u64, rows: &[(Option<u64>, &str)]) -> laravel::Result<()> {
    for (position, (image_id, text)) in (0_u64..).zip(rows) {
        R::insert(entry_id, *image_id, Some((*text).to_owned()), position).await?;
    }
    Ok(())
}

/// The demo tags, each created the first time an article uses it.
#[derive(Default)]
struct Tags(HashMap<&'static str, Tag>);

impl Tags {
    /// Links `article` to the tags named `names`, in that order.
    async fn link(&mut self, article: &Article, names: &[&'static str]) -> laravel::Result<()> {
        for (position, name) in (0_u64..).zip(names) {
            if !self.0.contains_key(name) {
                let tag = create!(Tag {
                    name: *name,
                    status: Status::Published,
                    published_at: article.created_at,
                    created_at: article.created_at,
                    updated_at: article.created_at,
                })
                .await?;
                self.0.insert(name, tag);
            }
            db::table("article_tag")
                .insert(values! { article_id: article.id, tag_id: self.0[name].id, position: position })
                .await?;
        }
        Ok(())
    }
}

/// Stores the drawing on the public disk and makes its resized copies, as an upload does.
async fn demo_image() -> laravel::Result<Media> {
    let uploaded = at("2026-08-01T09:30:00Z")?;
    storage::disk("public")?.put(IMAGE_PATH, IMAGE.to_vec()).await?;
    let media = create!(Media {
        disk: "public",
        path: IMAGE_PATH,
        mime: "image/jpeg",
        size_bytes: u64::try_from(IMAGE.len())?,
        width: 1600_u32,
        height: 900_u32,
        alt: "Layered blue mountains under a pale sun in a peach sky",
        created_at: uploaded,
        updated_at: uploaded,
    })
    .await?;

    (MakeVariants { media: media.clone() }).handle().await?;
    // Recording the copies touched `updated_at`, which would differ on every seed.
    update!(Media::query().filter(Media::id.eq(media.id)) { updated_at: uploaded }).await?;
    Media::find_or_fail(media.id).await
}

fn at(moment: &str) -> laravel::Result<Timestamp> {
    Ok(moment.parse()?)
}

fn jiff_date(year: i16, month: i8, day: i8) -> laravel::time::civil::Date {
    laravel::time::civil::date(year, month, day)
}

fn body(blocks: &[Value]) -> laravel::Result<RichText> {
    Ok(serde_json::from_value(json!({ "type": "doc", "content": blocks }))?)
}

fn text(text: &str) -> Value {
    json!([{ "type": "text", "text": text }])
}

fn p(words: &str) -> Value {
    json!({ "type": "paragraph", "content": text(words) })
}

fn h2(words: &str) -> Value {
    json!({ "type": "heading", "attrs": { "level": 2 }, "content": text(words) })
}

fn list(items: &[&str]) -> Value {
    let items: Vec<Value> = items
        .iter()
        .map(|item| json!({ "type": "listItem", "content": [p(item)] }))
        .collect();
    json!({ "type": "bulletList", "content": items })
}

fn figure(media_id: u64, caption: &str) -> Value {
    json!({ "type": "image", "attrs": { "mediaId": media_id, "caption": caption } })
}
