//! The resized copies of an uploaded image, as docs/design/media.md §7 describes them.

use std::collections::BTreeMap;
use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{PngDecoder, PngEncoder};
use image::codecs::webp::{WebPDecoder, WebPEncoder};
use image::imageops::FilterType;
use image::{ColorType, DynamicImage, ImageDecoder, ImageEncoder, ImageError, ImageFormat, ImageReader, ImageResult};
use laravel::db::Json;
use laravel::model::update;
use laravel::queue::{Queueable, job};
use laravel::storage;
use laravel::task;

use crate::models::Media;

const WIDTHS: [u32; 3] = [320, 800, 1600];
/// The encoder's own default of 75 shows blocking in skies and gradients.
const JPEG_QUALITY: u8 = 85;

#[derive(Queueable)]
pub struct MakeVariants {
    pub media: Media,
}

#[job]
impl MakeVariants {
    /// # Errors
    ///
    /// When the original can't be read or decoded, or a copy or the row can't be written. No copy
    /// is kept, and pages go on using the original. Media deleted while the job runs keeps no copy
    /// either, without an error.
    pub async fn handle(self) -> laravel::Result<()> {
        let (id, path) = (self.media.id, self.media.path.clone());
        let written = write_copies(self.media).await;
        if let Err(error) = &written {
            tracing::error!(media = id, path, %error, "could not make the resized copies; the original stays in use");
        }
        written
    }
}

async fn write_copies(media: Media) -> laravel::Result<()> {
    let widths: Vec<u32> = WIDTHS.into_iter().filter(|&width| width < media.width).collect();
    // Resizing would drop a GIF's animation. `resized` turns away animated PNG and WebP files,
    // which only their contents tell apart from still ones.
    if media.mime == "image/gif" || widths.is_empty() {
        return Ok(());
    }

    let disk = storage::disk(&media.disk)?;
    let original = disk.get_with_limit(&media.path, media.size_bytes).await?;
    let copies = task::spawn_blocking(move || resized(&original, &widths)).await??;

    let variants: BTreeMap<u32, String> = copies
        .iter()
        .map(|&(width, _)| (width, variant_path(&media.path, width)))
        .collect();
    let saved = async {
        for (width, bytes) in copies {
            disk.put(&variants[&width], bytes).await?;
        }
        update!(Media::query().filter(Media::id.eq(media.id)) {
            variants: Json(variants.clone())
        })
        .await
    }
    .await;

    // The media can be deleted while its copies are made, which leaves no row to record them.
    if !matches!(saved, Ok(1..)) {
        // No row names these files, so nothing else would ever remove them.
        for path in variants.values() {
            if let Err(error) = disk.delete(path).await {
                tracing::error!(path, %error, "could not delete an unrecorded image copy");
            }
        }
    }
    saved.map(|_| ())
}

/// `media/name.jpg` at 320 pixels wide is `media/name-320.jpg`.
fn variant_path(original: &str, width: u32) -> String {
    match original.rsplit_once('.') {
        Some((stem, extension)) => format!("{stem}-{width}.{extension}"),
        None => format!("{original}-{width}"),
    }
}

/// Whether a PNG or WebP holds an animation, of which a resized copy would keep only one frame.
fn is_animated(original: &[u8]) -> ImageResult<bool> {
    match image::guess_format(original)? {
        ImageFormat::Png => PngDecoder::new(Cursor::new(original))?.is_apng(),
        ImageFormat::WebP => Ok(WebPDecoder::new(Cursor::new(original))?.has_animation()),
        _ => Ok(false),
    }
}

/// A copy of `original` at each of `widths`, in its own format and turned as a browser shows it: by
/// its EXIF orientation, unless it is a WebP.
/// An animation gets none.
fn resized(original: &[u8], widths: &[u32]) -> ImageResult<Vec<(u32, Vec<u8>)>> {
    if is_animated(original)? {
        return Ok(Vec::new());
    }
    let reader = ImageReader::new(Cursor::new(original)).with_guessed_format()?;
    let format = reader.format();
    let mut decoder = reader.into_decoder()?;
    // The copies carry no EXIF, so the turn it asks for has to be in their pixels. Browsers ignore it
    // in a WebP, which older uploads still carry.
    let orientation = decoder.orientation()?;
    let profile = decoder.icc_profile()?;
    let mut image = DynamicImage::from_decoder(decoder)?;
    if format != Some(ImageFormat::WebP) {
        image.apply_orientation(orientation);
    }

    let color = image.color();
    // A CMYK file decodes to RGB, which its own profile would then miscolour.
    let space: &[u8] = if color.has_color() { b"RGB " } else { b"GRAY" };
    let profile = profile.filter(|profile| profile.get(16..20) == Some(space));
    if color.has_alpha() {
        image = premultiplied(image);
    }

    widths
        .iter()
        .map(|&width| {
            let scaled = u64::from(image.height()) * u64::from(width);
            let height = (scaled + u64::from(image.width()) / 2) / u64::from(image.width());
            let height = u32::try_from(height).unwrap_or(u32::MAX).max(1);
            let mut copy = image.resize_exact(width, height, FilterType::Lanczos3);
            if color.has_alpha() {
                copy = unpremultiplied(copy, color);
            }

            let mut bytes = Vec::new();
            match format {
                Some(ImageFormat::Jpeg) => {
                    let encoder = JpegEncoder::new_with_quality(&mut bytes, JPEG_QUALITY);
                    encode(&copy, encoder, profile.as_deref())?;
                }
                Some(ImageFormat::Png) => encode(&copy, PngEncoder::new(&mut bytes), profile.as_deref())?,
                Some(ImageFormat::WebP) => {
                    encode(&copy, WebPEncoder::new_lossless(&mut bytes), profile.as_deref())?;
                }
                other => copy.write_to(&mut Cursor::new(&mut bytes), other.unwrap_or(ImageFormat::Bmp))?,
            }
            Ok((width, bytes))
        })
        .collect()
}

fn encode(image: &DynamicImage, mut encoder: impl ImageEncoder, profile: Option<&[u8]>) -> ImageResult<()> {
    if let Some(profile) = profile {
        encoder
            .set_icc_profile(profile.to_vec())
            .map_err(ImageError::Unsupported)?;
    }
    image.write_with_encoder(encoder)
}

/// Resizing averages neighbours' colours, so a transparent pixel's colour has to count for nothing
/// or it fringes the edges next to it.
fn premultiplied(image: DynamicImage) -> DynamicImage {
    let mut pixels = image.into_rgba16();
    for pixel in pixels.pixels_mut() {
        let alpha = u32::from(pixel.0[3]);
        for channel in &mut pixel.0[..3] {
            let scaled = (u32::from(*channel) * alpha + u32::from(u16::MAX) / 2) / u32::from(u16::MAX);
            *channel = u16::try_from(scaled).unwrap_or(u16::MAX);
        }
    }
    DynamicImage::ImageRgba16(pixels)
}

/// Undoes [`premultiplied`] and returns to the colour type the original had.
fn unpremultiplied(image: DynamicImage, color: ColorType) -> DynamicImage {
    let mut pixels = image.into_rgba16();
    for pixel in pixels.pixels_mut() {
        let alpha = u32::from(pixel.0[3]);
        if alpha == 0 {
            continue;
        }
        for channel in &mut pixel.0[..3] {
            let scaled = (u32::from(*channel) * u32::from(u16::MAX) + alpha / 2) / alpha;
            // The resize filter can overshoot alpha, which leaves a colour above full.
            *channel = u16::try_from(scaled).unwrap_or(u16::MAX);
        }
    }

    let pixels = DynamicImage::ImageRgba16(pixels);
    match color {
        ColorType::La8 => DynamicImage::ImageLumaA8(pixels.into_luma_alpha8()),
        ColorType::Rgba8 => DynamicImage::ImageRgba8(pixels.into_rgba8()),
        ColorType::La16 => DynamicImage::ImageLumaA16(pixels.into_luma_alpha16()),
        _ => pixels,
    }
}
