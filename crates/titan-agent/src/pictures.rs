//! Images the user attaches or sees in the conversation: what goes to the
//! daemon and the small version that is painted. Only the small one is kept
//! in memory: a screenshot of a large screen takes tens of megabytes once
//! decoded. Without a window, and meant for a background thread.

use std::borrow::Cow;
use std::io::Cursor;

use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, RgbaImage};
use titan_agent_core::images::{MAX_IMAGE_BYTES, format_of};

/// Largest size of the small version, in pixels.
pub const THUMB: (u32, u32) = (480, 320);

/// Why an image is not taken, for the user.
pub const UNREADABLE: &str = "no se puede leer la imagen";

/// An image ready to send, and its small version.
pub struct Picture<'a> {
    pub bytes: Cow<'a, [u8]>,
    /// In BGRA, as GPUI paints it.
    pub thumb: RgbaImage,
}

/// Decodes an image and makes its small version. One in a format that the
/// CLI do not take (a bitmap of the clipboard) becomes a PNG.
pub fn prepare(bytes: &[u8]) -> Result<Picture<'_>, String> {
    let picture = decode(bytes).ok_or(UNREADABLE)?;
    let bytes = if format_of(bytes).is_some() {
        Cow::Borrowed(bytes)
    } else {
        let mut png = Vec::new();
        picture
            .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
            .map_err(|_| UNREADABLE)?;
        Cow::Owned(png)
    };
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err(too_big());
    }
    let (width, height) = THUMB;
    let small = if picture.width() > width || picture.height() > height {
        picture.thumbnail(width, height)
    } else {
        picture
    };
    let mut thumb = small.into_rgba8();
    for pixel in thumb.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Ok(Picture { bytes, thumb })
}

pub fn too_big() -> String {
    format!("la imagen pasa de {} MB", MAX_IMAGE_BYTES / (1024 * 1024))
}

/// The image as it is meant to be seen: a photo says how it was held.
fn decode(bytes: &[u8]) -> Option<DynamicImage> {
    let mut decoder = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?
        .into_decoder()
        .ok()?;
    let orientation = decoder.orientation().ok()?;
    let mut picture = DynamicImage::from_decoder(decoder).ok()?;
    picture.apply_orientation(orientation);
    Some(picture)
}

/// Size on screen of an image of `width` by `height` in at most
/// `max_width` by `max_height`; never larger than it is.
pub fn fit(width: u32, height: u32, max_width: f32, max_height: f32) -> (f32, f32) {
    let (width, height) = (width.max(1) as f32, height.max(1) as f32);
    let scale = (max_width / width).min(max_height / height).min(1.);
    (width * scale, height * scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encoded(width: u32, height: u32, format: ImageFormat) -> Vec<u8> {
        let mut bytes = Vec::new();
        let red = image::RgbImage::from_pixel(width, height, image::Rgb([200, 10, 0]));
        DynamicImage::from(red)
            .write_to(&mut Cursor::new(&mut bytes), format)
            .unwrap();
        bytes
    }

    #[test]
    fn a_large_image_goes_as_it_is_and_is_painted_small() {
        let png = encoded(1920, 1080, ImageFormat::Png);
        let picture = prepare(&png).unwrap();
        assert_eq!(*picture.bytes, png);
        assert_eq!(picture.thumb.dimensions(), (480, 270));
        assert_eq!(picture.thumb.get_pixel(0, 0).0, [0, 10, 200, 255]);
        let small = encoded(20, 10, ImageFormat::Png);
        assert_eq!(prepare(&small).unwrap().thumb.dimensions(), (20, 10));
    }

    #[test]
    fn a_bitmap_becomes_a_png() {
        let bitmap = encoded(8, 8, ImageFormat::Bmp);
        assert_eq!(format_of(&prepare(&bitmap).unwrap().bytes), Some("png"));
    }

    #[test]
    fn what_is_not_an_image_is_refused() {
        for bytes in [&b""[..], b"hola", b"\x89PNG\r\n\x1a\ncut"] {
            assert_eq!(prepare(bytes).err().as_deref(), Some(UNREADABLE));
        }
    }

    #[test]
    fn it_fits_without_growing() {
        assert_eq!(fit(480, 240, 240., 200.), (240., 120.));
        assert_eq!(fit(30, 20, 240., 200.), (30., 20.));
    }
}
