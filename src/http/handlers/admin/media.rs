//! The media library, as docs/design/media.md §4 to §6 describe it.

use std::fs;
use std::io::{Cursor, Read};
use std::iter;
use std::path::Path;

use image::metadata::Orientation;
use image::{ImageDecoder, ImageFormat, ImageReader};
use laravel::db::{self, col};
use laravel::http::UploadedFile;
use laravel::inertia::{self, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::storage;
use laravel::task;
use laravel::time::Timestamp;
use laravel::validation::{Sometimes, invalid};
use serde::{Deserialize, Serialize};

use crate::jobs::make_variants::MakeVariants;
use crate::models::Media;
use crate::support::heic::{self, Refusal};
use crate::support::image_metadata::without_metadata;
use crate::support::page_links;

const DISK: &str = "public";
const DIRECTORY: &str = "media";
/// A small file can decode to a very large image, which would exhaust memory when it is resized.
const MAX_PIXELS: u64 = 40_000_000;
const PER_PAGE: u64 = 24;
const NOT_AN_IMAGE: &str = "The file must be a JPEG, PNG, GIF, WebP, BMP or HEIC image.";

#[laravel::input]
#[validate(authenticated)]
pub struct StoreMedia {
    // No `image` rule: it turns HEIC away. `prepared` reads every file and turns away the rest.
    #[validate(required, max_kilobytes(10240))]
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
    /// The original file.
    url: String,
    /// The smallest copy, or the original while there are no copies.
    preview_url: String,
    /// The copies with their widths, without the original, so that a browser never picks it while a
    /// copy exists. `None` when there are no copies.
    preview_srcset: Option<String>,
    mime: String,
    size_bytes: u64,
    width: u32,
    height: u32,
    alt: Option<String>,
    decorative: bool,
    original_name: Option<String>,
    created_at: Timestamp,
}

impl MediaItem {
    async fn of(media: Media) -> laravel::Result<Self> {
        let disk = storage::disk(&media.disk)?;
        let url = disk.url(&media.path).await?;
        let mut copies = Vec::with_capacity(media.variants.0.len());
        for (width, path) in &media.variants.0 {
            copies.push((disk.url(path).await?, width));
        }
        let preview_url = copies
            .first()
            .map_or_else(|| url.clone(), |(smallest, _)| smallest.clone());
        let preview_srcset = (!copies.is_empty()).then(|| {
            copies
                .iter()
                .map(|(copy, width)| format!("{copy} {width}w"))
                .collect::<Vec<_>>()
                .join(", ")
        });

        Ok(Self {
            id: media.id,
            url,
            preview_url,
            preview_srcset,
            mime: media.mime,
            size_bytes: media.size_bytes,
            width: media.width,
            height: media.height,
            alt: media.alt,
            decorative: media.decorative,
            original_name: media.original_name,
            created_at: media.created_at,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
pub enum MediaFilter {
    /// Images that need alt text: none given, and not marked decorative.
    #[serde(rename = "no-alt")]
    NoAlt,
}

/// `q` searches alt text and file names, ignoring capitals.
#[laravel::query]
#[derive(Serialize)]
pub struct MediaQuery {
    #[validate(max_length(255))]
    q: Option<String>,
    filter: Option<MediaFilter>,
}

/// One page of the library, as JSON for a picker.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LibraryPage {
    media: Vec<MediaItem>,
    current_page: u64,
    last_page: u64,
}

/// The Media page, or the same page of the library as JSON for a picker. Newest first.
pub async fn index(Query(mut query): Query<MediaQuery>, request: Request) -> laravel::Result<Response> {
    query.q = query.q.map(|q| q.trim().to_owned()).filter(|q| !q.is_empty());

    let mut found = Media::query()
        .order_by(Media::created_at.desc())
        .order_by(Media::id.desc());
    if let Some(q) = &query.q {
        found = found.filter(db::any([col("alt").contains(q), col("original_name").contains(q)]));
    }
    if query.filter == Some(MediaFilter::NoAlt) {
        found = found
            .filter(col("decorative").eq(false))
            .filter(db::any([col("alt").is_null(), col("alt").eq("")]));
    }

    let page = found
        .paginate(PER_PAGE)
        .await?
        .on_each_side(1)
        .with_path("/admin/media")
        .appends(&query);
    let links = page_links(&page)?;
    let current_page = page.current_page();
    let last_page = page.last_page();

    let mut media = Vec::new();
    for file in page.into_items() {
        media.push(MediaItem::of(file).await?);
    }

    if request.wants_json() {
        return Ok(Json(LibraryPage {
            media,
            current_page,
            last_page,
        })
        .into_response());
    }

    Ok(inertia::render(
        "Admin/Media/Index",
        props! { media, links, q => query.q, filter => query.filter },
    )
    .into_response())
}

/// One library file, for a picker that shows the image already chosen.
pub async fn show(media: Media) -> laravel::Result<Json<MediaItem>> {
    Ok(Json(MediaItem::of(media).await?))
}

pub async fn store(Valid(input): Valid<StoreMedia>) -> laravel::Result<(StatusCode, Json<MediaItem>)> {
    let upload = input.file.clone();
    let prepared = match task::spawn_blocking(move || prepared(upload.path())).await {
        Ok(prepared) => prepared,
        // A decoder that panics on a file has failed to read it.
        Err(error) if error.is_panic() => Err(Rejected::NotAnImage),
        Err(error) => return Err(error.into()),
    };
    let Prepared {
        mime,
        extension,
        width,
        height,
        bytes,
    } = match prepared {
        Ok(prepared) => prepared,
        Err(rejected) => invalid!(file => rejected.message()),
    };

    let original_name = base_name(input.file.client_name());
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
            original_name: original_name.clone(),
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
    mime: &'static str,
    extension: &'static str,
    /// As a browser shows the image: the EXIF orientation of a JPEG or PNG can turn it a quarter, while
    /// that of a WebP is ignored.
    width: u32,
    height: u32,
    /// The file without the metadata a phone or an editor wrote into it, such as where it was taken.
    bytes: Vec<u8>,
}

/// Why an upload is not kept.
enum Rejected {
    NotAnImage,
    TooManyPixels,
    Heic(Refusal),
}

impl Rejected {
    fn message(&self) -> &'static str {
        match self {
            Self::NotAnImage => NOT_AN_IMAGE,
            Self::TooManyPixels => "The image must be 40 million pixels or fewer.",
            Self::Heic(Refusal::Unreadable) => {
                "This HEIC file couldn’t be read. It may be damaged, or of a kind that isn’t supported."
            }
            Self::Heic(Refusal::ManyPictures) => {
                "This HEIC file holds more than one picture. Export the one you want as JPEG."
            }
            Self::Heic(Refusal::TooLarge) => "The image must be 50 million pixels or fewer.",
        }
    }
}

fn prepared(path: &Path) -> Result<Prepared, Rejected> {
    let mut start = [0; 12];
    // A file too short to fill `start` is too short to be a HEIF file.
    let read = fs::File::open(path).and_then(|mut file| file.read_exact(&mut start));
    if read.is_ok() && heic::is_heif(&start) {
        let original = fs::read(path).map_err(|_| Rejected::NotAnImage)?;
        let jpeg = heic::to_jpeg(&original).map_err(Rejected::Heic)?;
        return Ok(Prepared {
            mime: "image/jpeg",
            extension: "jpg",
            width: jpeg.width,
            height: jpeg.height,
            bytes: jpeg.bytes,
        });
    }

    let prepared = as_uploaded(path).ok_or(Rejected::NotAnImage)?;
    if u64::from(prepared.width) * u64::from(prepared.height) > MAX_PIXELS {
        return Err(Rejected::TooManyPixels);
    }
    Ok(prepared)
}

/// An image that browsers show, kept in its own format. `None` when it can't be read as one.
fn as_uploaded(path: &Path) -> Option<Prepared> {
    let original = fs::read(path).ok()?;
    let reader = ImageReader::new(Cursor::new(&original)).with_guessed_format().ok()?;
    let format = reader.format()?;
    let mut decoder = reader.into_decoder().ok()?;
    // Browsers don't apply EXIF orientation to WebP, so its turn is dropped with the rest of the metadata.
    let orientation = if format == ImageFormat::WebP {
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
        mime: format.to_mime_type(),
        extension: format.extensions_str().first()?,
        width,
        height,
        bytes: without_metadata(&original, orientation)?,
    })
}

/// The last part of the name the browser sent, trimmed to fit its column, or `None` when nothing is left.
fn base_name(client_name: &str) -> Option<String> {
    let name: String = client_name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .trim()
        .chars()
        .take(255)
        .collect();
    let name = name.trim_end().to_owned();

    (!name.is_empty()).then_some(name)
}
