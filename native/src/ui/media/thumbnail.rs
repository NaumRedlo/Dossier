//! Resize directly from a centred source rectangle. The image crate's full
//! floating-point intermediate can be much larger than the requested thumbnail.
use ::image::{DynamicImage, GenericImageView, RgbaImage};

pub(crate) fn buffer<T: Default + Clone>(len: usize) -> Option<Vec<T>> {
    let mut values = Vec::new();
    values.try_reserve_exact(len).ok()?;
    values.resize(len, T::default());
    Some(values)
}

// Hold this only during CPU work, never while fetching data or sending a message.
pub(crate) fn decode_guard() -> std::sync::MutexGuard<'static, ()> {
    static DECODING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    DECODING.lock().unwrap_or_else(|e| e.into_inner())
}

pub(super) fn decode(input: impl std::io::BufRead + std::io::Seek) -> Option<DynamicImage> {
    use ::image::{ColorType, ImageDecoder, ImageReader};
    let mut reader = ImageReader::new(input).with_guessed_format().ok()?;
    let mut limits = super::picture_limits();
    reader.limits(limits.clone());
    let mut decoder = reader.into_decoder().ok()?;
    let bytes = decoder.total_bytes();
    limits.reserve(bytes).ok()?;
    decoder.set_limits(limits).ok()?;
    let (w, h) = decoder.dimensions();
    let color = decoder.color_type();
    if !matches!(
        color,
        ColorType::Rgb8 | ColorType::Rgba8 | ColorType::L8 | ColorType::La8
    ) {
        return DynamicImage::from_decoder(decoder).ok();
    }
    let mut pixels = buffer(usize::try_from(bytes).ok()?)?;
    decoder.read_image(&mut pixels).ok()?;
    Some(match color {
        ColorType::Rgb8 => DynamicImage::ImageRgb8(::image::RgbImage::from_raw(w, h, pixels)?),
        ColorType::Rgba8 => DynamicImage::ImageRgba8(RgbaImage::from_raw(w, h, pixels)?),
        ColorType::L8 => DynamicImage::ImageLuma8(::image::GrayImage::from_raw(w, h, pixels)?),
        ColorType::La8 => {
            DynamicImage::ImageLumaA8(::image::GrayAlphaImage::from_raw(w, h, pixels)?)
        }
        _ => return None,
    })
}

fn weights(index: u32, length: u32, target: u32) -> impl Iterator<Item = (u32, f32)> {
    let scale = length as f32 / target as f32;
    let centre = (index as f32 + 0.5) * scale - 0.5;
    let radius = scale.max(1.0);
    let first = (centre - radius).ceil().max(0.0) as u32;
    let end = ((centre + radius).ceil() as u32).min(length);
    (first..end).map(move |i| (i, (1.0 - (i as f32 - centre).abs() / radius).max(0.0)))
}

pub(crate) fn fit(src: &DynamicImage, max_w: u32, max_h: u32) -> Option<RgbaImage> {
    let (sw, sh) = src.dimensions();
    if sw.min(sh).min(max_w).min(max_h) == 0 {
        return None;
    }
    let scale = (max_w as f64 / sw as f64)
        .min(max_h as f64 / sh as f64)
        .min(1.0);
    let w = ((sw as f64 * scale).round() as u32).max(1);
    let h = ((sh as f64 * scale).round() as u32).max(1);
    sample(src, w, h, sw, sh)
}

pub(crate) fn resize(
    src: &impl GenericImageView<Pixel = ::image::Rgba<u8>>,
    w: u32,
    h: u32,
) -> Option<RgbaImage> {
    let (sw, sh) = src.dimensions();
    let (cw, ch) = super::cover_size(sw, sh, w, h)?;
    sample(src, w, h, cw, ch)
}

pub(crate) fn empty(w: u32, h: u32) -> Option<RgbaImage> {
    if w.min(h) == 0 || w.max(h) > 16_384 || w * h > 32 * 1024 * 1024 {
        return None;
    }
    RgbaImage::from_raw(w, h, buffer((w * h * 4) as usize)?)
}

fn sample(
    src: &impl GenericImageView<Pixel = ::image::Rgba<u8>>,
    w: u32,
    h: u32,
    cw: u32,
    ch: u32,
) -> Option<RgbaImage> {
    let (sw, sh) = src.dimensions();
    if sw.max(sh) > 16_384 {
        return None;
    }
    let (left, top) = ((sw - cw) / 2, (sh - ch) / 2);
    let mut output = empty(w, h)?;
    let pixels = output.as_mut();
    if (cw, ch) == (w, h) {
        for (i, pixel) in pixels.chunks_exact_mut(4).enumerate() {
            pixel.copy_from_slice(&src.get_pixel(left + i as u32 % w, top + i as u32 / w).0);
        }
        return Some(output);
    }
    let mut row = buffer::<[f32; 4]>(cw as usize)?;
    for y in 0..h {
        row.fill([0.0; 4]);
        let mut vertical = 0.0;
        for (sy, weight) in weights(y, ch, h) {
            vertical += weight;
            for (sx, sum) in row.iter_mut().enumerate() {
                let p = src.get_pixel(left + sx as u32, top + sy).0;
                let alpha = p[3] as f32 * weight;
                for c in 0..3 {
                    sum[c] += p[c] as f32 * alpha;
                }
                sum[3] += alpha;
            }
        }
        for x in 0..w {
            let mut sum = [0.0; 4];
            let mut horizontal = 0.0;
            for (sx, weight) in weights(x, cw, w) {
                horizontal += weight;
                for c in 0..4 {
                    sum[c] += row[sx as usize][c] * weight;
                }
            }
            let at = ((y * w + x) * 4) as usize;
            if sum[3] > 0.0 {
                for c in 0..3 {
                    pixels[at + c] = (sum[c] / sum[3]).round() as u8;
                }
                pixels[at + 3] = (sum[3] / (horizontal * vertical)).round() as u8;
            }
        }
    }
    Some(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_thumbnail_handles_the_crash_dimensions_and_allocation_failure() {
        let src = DynamicImage::ImageRgb8(::image::RgbImage::from_pixel(
            2239,
            1272,
            ::image::Rgb([17, 95, 231]),
        ));
        let result = resize(&src, 176, 100).unwrap();
        assert_eq!(result.dimensions(), (176, 100));
        assert!(result.pixels().all(|p| p.0 == [17, 95, 231, 255]));
        assert!(buffer::<u8>(usize::MAX).is_none());
        assert!(resize(&src, u32::MAX, 100).is_none());
    }

    #[test]
    fn covers_decode_with_limits_before_resizing() {
        use ::image::ImageFormat;
        use std::io::Cursor;

        for format in [ImageFormat::Jpeg, ImageFormat::Png] {
            let mut file = Cursor::new(Vec::new());
            DynamicImage::new_rgb8(256, 144)
                .write_to(&mut file, format)
                .unwrap();
            file.set_position(0);
            let source = decode(file).unwrap();
            assert_eq!(resize(&source, 176, 100).unwrap().dimensions(), (176, 100));
        }
        let mut wide = Cursor::new(Vec::new());
        DynamicImage::new_rgb8(16_385, 1)
            .write_to(&mut wide, ImageFormat::Png)
            .unwrap();
        wide.set_position(0);
        assert!(decode(wide).is_none());
    }

    #[test]
    fn fitted_frost_keeps_the_aspect_ratio_and_limits_both_axes() {
        let portrait = DynamicImage::new_rgb8(640, 4096);
        assert_eq!(fit(&portrait, 640, 1280).unwrap().dimensions(), (200, 1280));
        let small = DynamicImage::new_rgb8(20, 10);
        assert_eq!(fit(&small, 640, 1280).unwrap().dimensions(), (20, 10));
        assert!(fit(&small, 0, 1280).is_none());
    }

    #[test]
    fn transparent_pixels_do_not_tint_the_cover() {
        let mut src = RgbaImage::from_pixel(2, 2, ::image::Rgba([255, 0, 0, 0]));
        src.put_pixel(0, 0, ::image::Rgba([0, 0, 255, 255]));
        let result = resize(&src, 1, 1).unwrap();
        assert_eq!(result.get_pixel(0, 0).0, [0, 0, 255, 64]);
    }
}
