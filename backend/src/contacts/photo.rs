//! Scales large contact photos down before they are stored: they are part of the vCard, which is read as a whole
//! even for lists.

use std::io::Cursor;

use base64::{Engine, engine::general_purpose::STANDARD};
use image::{DynamicImage, ImageDecoder, ImageEncoder, ImageFormat, ImageReader, codecs::jpeg::JpegEncoder};

use crate::vcard::{self, Card};

/// Longest side of a stored photo in pixels, and the size up to which it is kept as it is (both like in the
/// Android app's `ContactsSyncer`)
const MAX_SIDE: u32 = 720;
const MAX_BYTES: usize = 400_000;
/// Memory for one decoded photo (about 66 megapixels); larger ones are kept as they are
const MAX_DECODED: u64 = 200_000_000;

/// Scales the card's photo down if it is large. Returns whether the card changed.
pub async fn shrink(card: &mut Card) -> bool {
    let Some(url) = vcard::photo(card) else { return false };
    match shrink_url(url).await {
        Some(small) => vcard::set_photo(card, &small),
        None => false,
    }
}

/// The photo (a data: URL) scaled down; `None` to keep it: small enough, a web address, or not readable here
/// (e.g. HEIC). Saving a contact never fails because of this.
pub(super) async fn shrink_url(url: String) -> Option<String> {
    tokio::task::spawn_blocking(move || scale_down(&url)).await.ok().flatten()
}

fn scale_down(url: &str) -> Option<String> {
    let bytes = STANDARD.decode(url.strip_prefix("data:")?.split_once(";base64,")?.1).ok()?;
    let mut decoder = ImageReader::new(Cursor::new(&bytes)).with_guessed_format().ok()?.into_decoder().ok()?;
    let (width, height) = decoder.dimensions();
    if (width.max(height) <= MAX_SIDE && bytes.len() <= MAX_BYTES) || decoder.total_bytes() > MAX_DECODED {
        return None;
    }
    // Both would be lost by encoding again
    let orientation = decoder.orientation().ok()?;
    let profile = decoder.icc_profile().ok()?;

    let mut img = DynamicImage::from_decoder(decoder).ok()?;
    if width.max(height) > MAX_SIDE {
        img = img.thumbnail(MAX_SIDE, MAX_SIDE);
    }
    img.apply_orientation(orientation);
    let mut out = Vec::new();
    // JPEG has no transparency
    let mime = if img.color().has_alpha() {
        img.write_to(&mut Cursor::new(&mut out), ImageFormat::Png).ok()?;
        "image/png"
    } else {
        let mut encoder = JpegEncoder::new_with_quality(&mut out, 85);
        if let Some(profile) = profile {
            encoder.set_icc_profile(profile).ok()?;
        }
        DynamicImage::from(img.into_rgb8()).write_with_encoder(encoder).ok()?;
        "image/jpeg"
    };
    (out.len() < bytes.len()).then(|| format!("data:{mime};base64,{}", STANDARD.encode(out)))
}

#[cfg(test)]
#[path = "../../test/photo.rs"]
mod tests;
