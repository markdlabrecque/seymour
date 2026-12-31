//! HEIC and HEIF photographs, which an iPhone takes and few browsers show, turned into JPEG. See
//! docs/design/media.md §6.

use std::sync::{Mutex, PoisonError};

use heifer::{HeifFile, Options};
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, RgbImage};

/// Checked against the size the file declares, before anything is decoded. A 48 megapixel iPhone
/// photograph is 48.8 million.
const MAX_PIXELS: u64 = 50_000_000;
/// The longer side of the stored JPEG. The site never shows a photograph wider than 1,600 pixels.
const LONGEST_SIDE: u32 = 4096;
const JPEG_QUALITY: u8 = 90;
/// A large photograph takes a few hundred megabytes to decode, so uploads take turns. A lock held
/// by the blocking thread, not by the request, so that a request given up on doesn't let the next
/// decode start beside its own.
static DECODING: Mutex<()> = Mutex::new(());

/// The stored form of a HEIC or HEIF upload.
pub struct Jpeg {
    pub width: u32,
    pub height: u32,
    pub bytes: Vec<u8>,
}

/// Why a HEIC or HEIF file was turned away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Damaged, or a kind of HEIF the decoder doesn't support.
    Unreadable,
    /// A burst or a sequence, of which a JPEG would keep only one.
    ManyPictures,
    TooLarge,
}

/// Whether `bytes` start like a HEIF file that could hold HEVC pictures. AVIF, which names itself
/// `avif`, is not one.
#[must_use]
pub fn is_heif(bytes: &[u8]) -> bool {
    bytes.get(4..8) == Some(b"ftyp")
        && matches!(
            bytes.get(8..12),
            Some(b"heic" | b"heix" | b"heim" | b"heis" | b"hevc" | b"hevx" | b"hevm" | b"hevs" | b"mif1" | b"msf1")
        )
}

/// The main picture of `original` as an upright sRGB JPEG, scaled down to 4096 pixels on its longer side.
///
/// The JPEG is written from the pixels alone, so nothing else in the file reaches it: not where or
/// with what it was taken, and no orientation tag, since the decoder has already turned it.
///
/// Slow, and waits for any other conversion to finish: call it on a blocking thread.
///
/// # Errors
///
/// A [`Refusal`] when the file can't be kept as one picture.
pub fn to_jpeg(original: &[u8]) -> Result<Jpeg, Refusal> {
    let info = heifer::read_info(original).map_err(|_| Refusal::Unreadable)?;
    if info.has_sequence {
        return Err(Refusal::ManyPictures);
    }
    let file = HeifFile::parse(original).map_err(|_| Refusal::Unreadable)?;
    // Thumbnails, grid tiles, depth and gain maps are not top-level images.
    if file.top_level_image_ids().len() > 1 {
        return Err(Refusal::ManyPictures);
    }
    if u64::from(info.width) * u64::from(info.height) > MAX_PIXELS {
        return Err(Refusal::TooLarge);
    }

    // A panic in the decoder poisons the lock, which guards no data.
    let _turn = DECODING.lock().unwrap_or_else(PoisonError::into_inner);
    let options = Options::new().with_max_pixels(MAX_PIXELS);
    // Converts from the file's own colour space: an iPhone photograph is in Display P3, whose
    // numbers read as sRGB look dull.
    let decoded = heifer::decode_srgb_rgba8(original, &options).map_err(|_| Refusal::Unreadable)?;
    let pixels = on_white(decoded.width, decoded.height, decoded.data).ok_or(Refusal::Unreadable)?;

    let mut picture = DynamicImage::ImageRgb8(pixels);
    if picture.width().max(picture.height()) > LONGEST_SIDE {
        picture = picture.resize(LONGEST_SIDE, LONGEST_SIDE, FilterType::Lanczos3);
    }

    let mut bytes = Vec::new();
    picture
        .write_with_encoder(JpegEncoder::new_with_quality(&mut bytes, JPEG_QUALITY))
        .map_err(|_| Refusal::Unreadable)?;

    Ok(Jpeg {
        width: picture.width(),
        height: picture.height(),
        bytes,
    })
}

/// JPEG has no transparency, and the colour behind a transparent pixel is arbitrary, often black.
/// Rewrites the RGBA buffer as RGB where it is, because a second one of a large photograph is well
/// over a hundred megabytes.
fn on_white(width: u32, height: u32, mut data: Vec<u8>) -> Option<RgbImage> {
    let pixels = data.len() / 4;
    for pixel in 0..pixels {
        // Never ahead of what is still to be read: three bytes are written for every four.
        let [red, green, blue, alpha] = std::array::from_fn(|channel| data[pixel * 4 + channel]);
        let over = |colour: u8| {
            let blended = u16::from(colour) * u16::from(alpha) + 255 * u16::from(255 - alpha);
            u8::try_from((blended + 127) / 255).unwrap_or(u8::MAX)
        };
        data[pixel * 3..pixel * 3 + 3].copy_from_slice(&[over(red), over(green), over(blue)]);
    }
    data.truncate(pixels * 3);
    RgbImage::from_raw(width, height, data)
}
