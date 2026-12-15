//! The media library, as docs/design/media.md §4 to §6 describe it.

use std::fs;
use std::io::Cursor;
use std::iter;
use std::path::Path;

use image::metadata::Orientation;
use image::{ImageDecoder, ImageFormat, ImageReader};
use laravel::db;
use laravel::http::UploadedFile;
use laravel::inertia::{self, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::storage;
use laravel::task;
use laravel::time::Timestamp;
use laravel::validation::{Sometimes, invalid};
use serde::Serialize;

use crate::jobs::make_variants::MakeVariants;
use crate::models::Media;
use crate::support::image_metadata::without_metadata;

const DISK: &str = "public";
const DIRECTORY: &str = "media";
/// A small file can decode to a very large image, which would exhaust memory when it is resized.
const MAX_PIXELS: u64 = 40_000_000;

#[laravel::input]
#[validate(authenticated)]
pub struct StoreMedia {
    #[validate(required, image, max_kilobytes(10240))]
    file: UploadedFile,
    #[validate(max_length(500))]
    alt: Option<String>,
    #[serde(default)]
    decorative: bool,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateMedia {
    #[validate(max_length(500))]
    alt: Sometimes<Option<String>>,
    decorative: Sometimes<bool>,
}

/// A library file as the Media page and the picker read it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaItem {
    id: u64,
    url: String,
    mime: String,
    size_bytes: u64,
    width: u32,
    height: u32,
    alt: Option<String>,
    decorative: bool,
    created_at: Timestamp,
}

impl MediaItem {
    async fn of(media: Media) -> laravel::Result<Self> {
        Ok(Self {
            id: media.id,
            url: storage::disk(&media.disk)?.url(&media.path).await?,
            mime: media.mime,
            size_bytes: media.size_bytes,
            width: media.width,
            height: media.height,
            alt: media.alt,
            decorative: media.decorative,
            created_at: media.created_at,
        })
    }
}

/// The Media page, or the same list as JSON for a picker.
pub async fn index(request: Request) -> laravel::Result<Response> {
    let found = Media::query()
        .order_by(Media::created_at.desc())
        .order_by(Media::id.desc())
        .get()
        .await?;

    let mut media = Vec::with_capacity(found.len());
    for file in found {
        media.push(MediaItem::of(file).await?);
    }

    if request.wants_json() {
        return Ok(Json(media).into_response());
    }

    Ok(inertia::render("Admin/Media/Index", props! { media }).into_response())
}

pub async fn store(Valid(input): Valid<StoreMedia>) -> laravel::Result<(StatusCode, Json<MediaItem>)> {
    let upload = input.file.clone();
    let prepared = task::spawn_blocking(move || prepared(upload.path())).await?;
    // The `image` rule only reads the first bytes, so a damaged file gets this far...
    let (Some(Prepared { width, height, bytes }), Some(mime), Some(extension)) =
        (prepared, input.file.content_type(), input.file.extension())
    else {
        invalid!(file => "The file field must be an image.");
    };
    if u64::from(width) * u64::from(height) > MAX_PIXELS {
        invalid!(file => "The image must be 40 million pixels or fewer.");
    }

    let path = format!("{DIRECTORY}/{}.{extension}", laravel::str::random(40));
    let size_bytes = u64::try_from(bytes.len())?;
    storage::disk(DISK)?.put(&path, bytes).await?;
    let inserted = db::transaction(async |_| {
        create!(Media {
            disk: DISK,
            path: path.clone(),
            mime,
            size_bytes,
            width,
            height,
            alt: input.alt.clone().filter(|_| !input.decorative),
            decorative: input.decorative,
        })
        .await
    })
    .await;

    let media = match inserted {
        Ok(media) => media,
        Err(error) => {
            if let Err(orphaned) = storage::disk(DISK)?.delete(&path).await {
                tracing::error!(path, error = %orphaned, "could not delete the file of a failed upload");
            }
            return Err(error);
        }
    };

    // Pages use the original until the copies exist, so the upload stands without them.
    if let Err(error) = (MakeVariants { media: media.clone() }).dispatch().await {
        tracing::error!(media = media.id, %error, "could not queue the resized copies");
    }

    Ok((StatusCode::CREATED, Json(MediaItem::of(media).await?)))
}

/// Changes the alt text and the decorative flag. A field the request leaves out keeps its value.
pub async fn update(mut media: Media, Valid(input): Valid<UpdateMedia>) -> laravel::Result<Json<MediaItem>> {
    let decorative = input.decorative.present().copied().unwrap_or(media.decorative);
    let alt = match input.alt {
        Sometimes::Present(alt) => alt,
        Sometimes::Missing => media.alt.clone(),
    };

    update!(media {
        alt: alt.filter(|_| !decorative),
        decorative,
    })
    .await?;

    Ok(Json(MediaItem::of(media).await?))
}

/// Deletes the media and its files. The foreign keys of the columns that name it set them to `null`.
pub async fn destroy(media: Media) -> laravel::Result<Redirect> {
    let disk = storage::disk(&media.disk)?;
    let deleted = db::transaction(async |_| {
        // Locked so that a resize job can't record copies after their paths are read here.
        let media = Media::query().lock_for_update().find_or_fail(media.id).await?;
        let deleted = media.clone();
        media.delete().await?;
        Ok(deleted)
    })
    .await?;

    // Only after the commit, so that a rolled back delete keeps its files. A missing file counts
    // as deleted.
    for path in iter::once(&deleted.path).chain(deleted.variants.0.values()) {
        if let Err(error) = disk.delete(path).await {
            tracing::error!(path, %error, "could not delete a file of deleted media");
        }
    }

    Ok(redirect!(index).with("status", "Image deleted."))
}

/// An upload as the public disk keeps it.
struct Prepared {
    /// As a browser shows the image: the EXIF orientation of a JPEG or PNG can turn it a quarter, while
    /// that of a WebP is ignored.
    width: u32,
    height: u32,
    /// The file without the metadata a phone or an editor wrote into it, such as where it was taken.
    bytes: Vec<u8>,
}

fn prepared(path: &Path) -> Option<Prepared> {
    let original = fs::read(path).ok()?;
    let reader = ImageReader::new(Cursor::new(&original)).with_guessed_format().ok()?;
    let format = reader.format();
    let mut decoder = reader.into_decoder().ok()?;
    // Browsers don't apply EXIF orientation to WebP, so its turn is dropped with the rest of the metadata.
    let orientation = if format == Some(ImageFormat::WebP) {
        Orientation::NoTransforms
    } else {
        decoder.orientation().ok()?
    };
    let (width, height) = decoder.dimensions();
    let (width, height) = match orientation {
        Orientation::Rotate90 | Orientation::Rotate270 | Orientation::Rotate90FlipH | Orientation::Rotate270FlipH => {
            (height, width)
        }
        _ => (width, height),
    };

    Some(Prepared {
        width,
        height,
        bytes: without_metadata(&original, orientation)?,
    })
}
