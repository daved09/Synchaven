use image::RgbImage;

use super::*;

/// A noisy picture, so it doesn't compress to almost nothing
fn picture(width: u32, height: u32) -> DynamicImage {
    RgbImage::from_fn(width, height, |x, y| {
        let n = x.wrapping_mul(2_654_435_761).wrapping_add(y.wrapping_mul(40_503)).rotate_left(x % 31);
        image::Rgb([n.to_le_bytes()[0], n.to_le_bytes()[1], (x / 8).to_le_bytes()[0]])
    })
    .into()
}

fn url(img: &DynamicImage, format: ImageFormat) -> String {
    let mut out = Vec::new();
    img.write_to(&mut Cursor::new(&mut out), format).unwrap();
    format!("data:{};base64,{}", format.to_mime_type(), STANDARD.encode(out))
}

fn decode(url: &str) -> DynamicImage {
    image::load_from_memory(&STANDARD.decode(url.split_once(',').unwrap().1).unwrap()).unwrap()
}

#[test]
fn large_photos_are_scaled_down_once() {
    let small = scale_down(&url(&picture(1600, 800), ImageFormat::Png)).unwrap();
    assert!(small.starts_with("data:image/jpeg;base64,"));
    let img = decode(&small);
    assert_eq!((img.width(), img.height()), (720, 360));
    assert_eq!(scale_down(&small), None, "no further loss when saved again");
}

#[test]
fn transparency_is_kept() {
    let mut img = picture(1000, 1000).into_rgba8();
    img.pixels_mut().for_each(|p| p.0[3] = 0);
    let small = scale_down(&url(&img.into(), ImageFormat::Png)).unwrap();
    assert!(small.starts_with("data:image/png;base64,"));
    assert_eq!(decode(&small).into_rgba8().get_pixel(5, 5).0[3], 0);
}

#[test]
fn the_exif_orientation_is_applied() {
    let mut jpeg = Vec::new();
    picture(1600, 800).write_to(&mut Cursor::new(&mut jpeg), ImageFormat::Jpeg).unwrap();
    // APP1 segment with orientation 6 (rotate by 90°) right after the start marker
    let exif = b"\xff\xe1\x00\x22Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
    jpeg.splice(2..2, exif.iter().copied());
    let img = decode(&scale_down(&format!("data:image/jpeg;base64,{}", STANDARD.encode(jpeg))).unwrap());
    assert_eq!((img.width(), img.height()), (360, 720));
}

#[test]
fn other_photos_are_kept() {
    assert_eq!(scale_down(&url(&picture(300, 300), ImageFormat::Png)), None);
    assert_eq!(scale_down("https://example.org/a.jpg"), None);
    assert_eq!(scale_down("data:image/heic;base64,AAAAGGZ0eXBoZWlj"), None);
    assert_eq!(scale_down("data:image/png;base64,iVBORw0KGgo="), None);
}
