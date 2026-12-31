//! Removes what a camera or an editor writes into an image beyond its pixels: EXIF (where a phone
//! records the location, the camera's serial number and the time), XMP, IPTC, comments and text.
//!
//! Each format keeps a fixed list of the parts that change how the image looks, and loses the rest,
//! so a kind of metadata no one listed here is removed too. The pixels are copied, never decoded and
//! encoded again, so nothing is lost from them. An image with nothing to remove comes back byte for
//! byte.

use image::metadata::Orientation;

/// `original` without its metadata, turned by `orientation` as before: the turn moves into a new
/// EXIF block that holds nothing else. JPEG, PNG, WebP and GIF lose their metadata; a BMP has none
/// and is returned as it is.
///
/// A file cut off partway keeps what arrived of the parts it would keep whole, since a browser shows
/// what it can of it. Returns `None` when the file's structure is damaged in a way that hides where
/// its metadata is.
#[must_use]
pub fn without_metadata(original: &[u8], orientation: Orientation) -> Option<Vec<u8>> {
    let exif = (orientation != Orientation::NoTransforms).then(|| orientation_exif(orientation));
    let exif = exif.as_deref();

    if original.starts_with(&[0xFF, 0xD8]) {
        jpeg(original, exif)
    } else if original.starts_with(PNG_SIGNATURE) {
        png(original, exif)
    } else if original.starts_with(b"RIFF") && original.get(8..12) == Some(b"WEBP") {
        webp(original, exif)
    } else if original.starts_with(b"GIF87a") || original.starts_with(b"GIF89a") {
        gif(original)
    } else {
        Some(original.to_vec())
    }
}

/// A big-endian TIFF header and one directory holding only the Orientation tag (0x0112, a SHORT).
fn orientation_exif(orientation: Orientation) -> Vec<u8> {
    let mut tiff = b"MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0".to_vec();
    // The value, padded to four bytes, then no further directory.
    tiff.extend_from_slice(&[orientation.to_exif(), 0, 0, 0, 0, 0, 0]);
    tiff
}

fn u16_be(bytes: &[u8], at: usize) -> Option<usize> {
    Some(usize::from(u16::from_be_bytes(bytes.get(at..at + 2)?.try_into().ok()?)))
}

fn u32_be(bytes: &[u8], at: usize) -> Option<usize> {
    usize::try_from(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?)).ok()
}

fn u32_le(bytes: &[u8], at: usize) -> Option<usize> {
    usize::try_from(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?)).ok()
}

/// Keeps every segment the decoder needs and, of the application segments, only JFIF, the colour
/// profile and Adobe's colour transform. Anything after the end of the first image goes too: phones
/// append more images there (a depth map, a gain map) that carry their own EXIF.
fn jpeg(original: &[u8], exif: Option<&[u8]>) -> Option<Vec<u8>> {
    const SOS: u8 = 0xDA;
    const EOI: u8 = 0xD9;

    let mut kept = Vec::with_capacity(original.len());
    kept.extend_from_slice(&original[..2]);
    let mut exif = exif;
    let mut at = 2;
    loop {
        // A marker may be padded with any number of 0xFF fill bytes.
        match original.get(at) {
            None => return Some(kept),
            Some(0xFF) => {}
            // Stray bytes between segments, which decoders skip too.
            Some(_) => {
                at += 1;
                continue;
            }
        }
        while original.get(at + 1) == Some(&0xFF) {
            at += 1;
        }
        let Some(&marker) = original.get(at + 1) else {
            return Some(kept);
        };
        if marker == EOI {
            kept.extend_from_slice(&[0xFF, EOI]);
            return Some(kept);
        }
        if (0xD0..=0xD7).contains(&marker) || marker == 0x01 {
            kept.extend_from_slice(&[0xFF, marker]);
            at += 2;
            continue;
        }

        let Some(length) = u16_be(original, at + 2) else {
            return Some(kept);
        };
        if length < 2 {
            return None;
        }
        let Some(segment) = original.get(at..at + 2 + length) else {
            if !(0xE0..=0xEF).contains(&marker) && marker != 0xFE {
                kept.extend_from_slice(&original[at..]);
            }
            return Some(kept);
        };
        let contents = &segment[4..];
        // Readers look for EXIF right after the SOI marker, or after a JFIF segment.
        if marker != 0xE0
            && let Some(tiff) = exif.take()
        {
            let length = u16::try_from(2 + EXIF_PREFIX.len() + tiff.len()).ok()?;
            kept.extend_from_slice(&[0xFF, 0xE1]);
            kept.extend_from_slice(&length.to_be_bytes());
            kept.extend_from_slice(EXIF_PREFIX);
            kept.extend_from_slice(tiff);
        }
        let keep = match marker {
            0xE0 => contents.starts_with(b"JFIF\0"),
            0xE2 => contents.starts_with(b"ICC_PROFILE\0"),
            0xEE => contents.starts_with(b"Adobe"),
            0xE1..=0xEF | 0xFE => false,
            _ => true,
        };
        if keep {
            kept.extend_from_slice(segment);
        }
        at += segment.len();

        if marker == SOS {
            // Compressed data runs to the next marker. In it, 0xFF is followed by 0x00, or by a
            // restart marker, which is part of the data.
            let data_end = original[at..]
                .windows(2)
                .position(|pair| pair[0] == 0xFF && pair[1] != 0x00 && !(0xD0..=0xD7).contains(&pair[1]))
                .map_or(original.len(), |offset| at + offset);
            kept.extend_from_slice(&original[at..data_end]);
            if data_end == original.len() {
                return Some(kept);
            }
            at = data_end;
        }
    }
}

const EXIF_PREFIX: &[u8] = b"Exif\0\0";
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// Keeps the critical chunks and the ancillary ones that change how the image looks, how large it is
/// shown, or how it animates. Text chunks go: editors write EXIF and XMP into them as well as words.
fn png(original: &[u8], exif: Option<&[u8]>) -> Option<Vec<u8>> {
    const SHOWN: [&[u8; 4]; 14] = [
        b"pHYs", b"tRNS", b"gAMA", b"cHRM", b"sRGB", b"iCCP", b"sBIT", b"bKGD", b"cICP", b"mDCV", b"cLLI", b"acTL",
        b"fcTL", b"fdAT",
    ];

    let mut kept = Vec::with_capacity(original.len());
    kept.extend_from_slice(PNG_SIGNATURE);
    let mut at = PNG_SIGNATURE.len();
    loop {
        let (Some(length), Some(kind)) = (u32_be(original, at), original.get(at + 4..at + 8)) else {
            return Some(kept);
        };
        let kind: &[u8; 4] = kind.try_into().ok()?;
        // A capital first letter marks a chunk that a decoder can't do without.
        let keep = kind[0].is_ascii_uppercase() || SHOWN.contains(&kind);
        let Some(chunk) = original.get(at..at.checked_add(12)?.checked_add(length)?) else {
            if keep {
                kept.extend_from_slice(&original[at..]);
            }
            return Some(kept);
        };
        if keep {
            kept.extend_from_slice(chunk);
        }
        at += chunk.len();

        if kind == b"IHDR"
            && let Some(tiff) = exif
        {
            let mut exif_chunk = Vec::with_capacity(12 + tiff.len());
            exif_chunk.extend_from_slice(&u32::try_from(tiff.len()).ok()?.to_be_bytes());
            exif_chunk.extend_from_slice(b"eXIf");
            exif_chunk.extend_from_slice(tiff);
            let crc = crc32fast::hash(&exif_chunk[4..]);
            exif_chunk.extend_from_slice(&crc.to_be_bytes());
            kept.extend_from_slice(&exif_chunk);
        }
        if kind == b"IEND" {
            return Some(kept);
        }
    }
}

/// Keeps the image, alpha, animation and colour profile chunks, and clears the flags in the
/// extended header that announced EXIF and XMP.
fn webp(original: &[u8], exif: Option<&[u8]>) -> Option<Vec<u8>> {
    const SHOWN: [&[u8; 4]; 7] = [b"VP8 ", b"VP8L", b"VP8X", b"ALPH", b"ANIM", b"ANMF", b"ICCP"];
    const XMP_FLAG: u8 = 0x04;
    const EXIF_FLAG: u8 = 0x08;

    let end = u32_le(original, 4)?.checked_add(8)?.max(12);
    let body = original.get(..end).unwrap_or(original);
    let mut kept = Vec::with_capacity(original.len());
    kept.extend_from_slice(&body[..12]);
    let mut extended = None;
    let mut at = 12;
    while let (Some(length), Some(kind)) = (u32_le(body, at + 4), body.get(at..at + 4)) {
        let kind: &[u8; 4] = kind.try_into().ok()?;
        let padded = length.checked_add(length % 2)?;
        let Some(chunk) = body.get(at..at.checked_add(8)?.checked_add(padded)?) else {
            if SHOWN.contains(&kind) {
                kept.extend_from_slice(&body[at..]);
            }
            break;
        };
        if SHOWN.contains(&kind) {
            if kind == b"VP8X" {
                extended = Some(kept.len());
            }
            kept.extend_from_slice(chunk);
        }
        at += chunk.len();
    }

    // Only the extended format can hold EXIF, so a simple file never has a turn to keep.
    if let Some(header) = extended {
        let flags = kept.get_mut(header + 8)?;
        *flags &= !(XMP_FLAG | EXIF_FLAG);
        if let Some(tiff) = exif {
            *flags |= EXIF_FLAG;
            kept.extend_from_slice(b"EXIF");
            kept.extend_from_slice(&u32::try_from(tiff.len()).ok()?.to_le_bytes());
            kept.extend_from_slice(tiff);
            if tiff.len() % 2 == 1 {
                kept.push(0);
            }
        }
    }

    let size = u32::try_from(kept.len() - 8).ok()?;
    kept[4..8].copy_from_slice(&size.to_le_bytes());
    Some(kept)
}

/// Keeps the images and the extensions that time and loop them, and drops comments and the
/// application blocks other than looping, which is where XMP goes.
fn gif(original: &[u8]) -> Option<Vec<u8>> {
    const COLOR_TABLE: u8 = 0x80;

    /// The length of a run of data sub-blocks starting at `at`, its zero-length end included.
    fn sub_blocks(bytes: &[u8], mut at: usize) -> Option<usize> {
        let start = at;
        loop {
            let size = usize::from(*bytes.get(at)?);
            bytes.get(at..=at + size)?;
            at += 1 + size;
            if size == 0 {
                return Some(at - start);
            }
        }
    }
    fn color_table(packed: u8) -> usize {
        if packed & COLOR_TABLE == 0 {
            0
        } else {
            3 << ((packed & 0x07) + 1)
        }
    }

    let screen = 13 + color_table(*original.get(10)?);
    let mut kept = Vec::with_capacity(original.len());
    kept.extend_from_slice(original.get(..screen)?);
    let mut at = screen;
    loop {
        let Some(&block) = original.get(at) else {
            return Some(kept);
        };
        match block {
            0x3B => {
                kept.push(0x3B);
                return Some(kept);
            }
            0x2C => {
                let image = original
                    .get(at + 9)
                    .map(|&packed| 10 + color_table(packed))
                    // The LZW code size comes before the image data's sub-blocks.
                    .and_then(|header| Some(header + 1 + sub_blocks(original, at + header + 1)?));
                let Some(length) = image else {
                    kept.extend_from_slice(&original[at..]);
                    return Some(kept);
                };
                kept.extend_from_slice(&original[at..at + length]);
                at += length;
            }
            0x21 => {
                let (Some(&label), Some(length)) = (original.get(at + 1), sub_blocks(original, at + 2)) else {
                    return Some(kept);
                };
                let length = 2 + length;
                let block = &original[at..at + length];
                let keep = match label {
                    0xF9 | 0x01 => true,
                    0xFF => matches!(block.get(3..14), Some(b"NETSCAPE2.0" | b"ANIMEXTS1.0")),
                    _ => false,
                };
                if keep {
                    kept.extend_from_slice(block);
                }
                at += length;
            }
            // Decoders stop at a block they don't know, so nothing after it is shown.
            _ => return Some(kept),
        }
    }
}
