use image::{DynamicImage, ImageBuffer, ImageFormat, Rgb, RgbImage, RgbaImage};
use serde::{Deserialize, Serialize};
use std::io::Cursor;
use std::path::Path;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    Png,
    Jpeg,
    WebP,
}

pub fn load_image(path: &Path) -> Result<RgbaImage, String> {
    let img = image::open(path).map_err(|e| format!("failed to load image: {e}"))?;
    Ok(img.to_rgba8())
}

pub fn encode_composite(
    rgba: &RgbaImage,
    format: ExportFormat,
    background: [u8; 4],
) -> Result<Vec<u8>, String> {
    let (w, h) = rgba.dimensions();
    let mut out: Vec<u8> = Vec::new();
    let encode = |dst: &mut Vec<u8>, dyn_img: DynamicImage, fmt: ImageFormat| -> Result<(), String> {
        let mut cursor = Cursor::new(dst);
        dyn_img
            .write_to(&mut cursor, fmt)
            .map_err(|e| format!("encode failed: {e}"))
    };
    match format {
        ExportFormat::Png => encode(&mut out, DynamicImage::from(rgba.clone()), ImageFormat::Png)?,
        ExportFormat::WebP => encode(&mut out, DynamicImage::from(rgba.clone()), ImageFormat::WebP)?,
        ExportFormat::Jpeg => {
            let (br, bg, bb) = (background[0], background[1], background[2]);
            let flattened: RgbImage = ImageBuffer::from_fn(w, h, |x, y| {
                let p = rgba.get_pixel(x, y);
                let a = p[3] as u32;
                let inv = 255 - a;
                Rgb([
                    ((p[0] as u32 * a + br as u32 * inv) / 255) as u8,
                    ((p[1] as u32 * a + bg as u32 * inv) / 255) as u8,
                    ((p[2] as u32 * a + bb as u32 * inv) / 255) as u8,
                ])
            });
            encode(&mut out, DynamicImage::from(flattened), ImageFormat::Jpeg)?
        }
    }
    Ok(out)
}

pub fn has_transparent_pixels(rgba_flat: &[u8]) -> bool {
    rgba_flat.chunks_exact(4).any(|px| px[3] < 255)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn solid(w: u32, h: u32, c: [u8; 4]) -> RgbaImage {
        ImageBuffer::from_pixel(w, h, Rgba(c))
    }

    #[test]
    fn png_roundtrip_preserves_pixels() {
        let mut img = solid(3, 3, [10, 20, 30, 255]);
        img.put_pixel(0, 0, Rgba([255, 0, 0, 128]));
        let bytes = encode_composite(&img, ExportFormat::Png, [255, 255, 255, 255]).unwrap();
        let decoded = image::load_from_memory_with_format(&bytes, ImageFormat::Png)
            .unwrap()
            .to_rgba8();
        assert_eq!(decoded.dimensions(), (3, 3));
        for y in 0..3 {
            for x in 0..3 {
                assert_eq!(img.get_pixel(x, y), decoded.get_pixel(x, y));
            }
        }
    }

    #[test]
    fn jpeg_flatten_yields_opaque() {
        let img = solid(2, 2, [0, 0, 0, 128]);
        let bytes = encode_composite(&img, ExportFormat::Jpeg, [255, 255, 255, 255]).unwrap();
        let decoded = image::load_from_memory_with_format(&bytes, ImageFormat::Jpeg)
            .unwrap()
            .to_rgba8();
        for y in 0..2 {
            for x in 0..2 {
                assert_eq!(decoded.get_pixel(x, y)[3], 255);
            }
        }
    }

    #[test]
    fn transparent_detection() {
        let opaque = solid(2, 2, [1, 2, 3, 255]);
        assert!(!has_transparent_pixels(opaque.as_raw()));
        let mut partial = opaque;
        partial.put_pixel(0, 0, Rgba([1, 2, 3, 254]));
        assert!(has_transparent_pixels(partial.as_raw()));
    }
}
