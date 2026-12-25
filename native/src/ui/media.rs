//! Shared CPU-side decoding and centre-cropping for iced artwork.
//! Call on the image worker, outside the widget view and draw paths.
use iced::widget::image::Handle;
use image::{imageops::FilterType, DynamicImage, ImageBuffer, Rgba, RgbaImage};

pub(crate) fn picture_limits() -> image::Limits {
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(16_384);
    limits.max_image_height = Some(16_384);
    limits.max_alloc = Some(128 * 1024 * 1024);
    limits
}

pub(crate) fn read_picture(
    input: impl std::io::BufRead + std::io::Seek,
) -> Option<DynamicImage> {
    let mut reader = image::ImageReader::new(input)
        .with_guessed_format()
        .ok()?;
    reader.limits(picture_limits());
    reader.decode().ok()
}

// Crop in source coordinates. Scaling a panorama to the target height first
// can allocate a huge intermediate image even for a tiny avatar.
pub(crate) fn cover_pixels(
    picture: DynamicImage,
    w: u32,
    h: u32,
    filter: FilterType,
) -> Option<DynamicImage> {
    let (sw, sh) = (picture.width(), picture.height());
    let (cw, ch) = cover_size(sw, sh, w, h)?;
    let cropped = if (cw, ch) == (sw, sh) {
        picture
    } else {
        picture.crop_imm((sw - cw) / 2, (sh - ch) / 2, cw, ch)
    };
    Some(cropped.resize_exact(w, h, filter))
}

fn cover_size(sw: u32, sh: u32, w: u32, h: u32) -> Option<(u32, u32)> {
    if sw == 0 || sh == 0 || w == 0 || h == 0 {
        return None;
    }
    let scale = (sw as f64 / w as f64).min(sh as f64 / h as f64);
    let cw = ((w as f64 * scale).round() as u32).clamp(1, sw);
    let ch = ((h as f64 * scale).round() as u32).clamp(1, sh);
    Some((cw, ch))
}

/// The shared RGBA handle is already decoded. Borrow just its visible region
/// so a panorama never needs a full-size clone or a scaled offscreen strip.
pub(crate) fn cover_rgba(handle: &Handle, w: u32, h: u32) -> Option<RgbaImage> {
    let picture = match handle {
        Handle::Rgba { width, height, pixels, .. } => {
            let (cw, ch) = cover_size(*width, *height, w, h)?;
            let source = ImageBuffer::<Rgba<u8>, _>::from_raw(*width, *height, &pixels[..])?;
            let crop = image::imageops::crop_imm(&source, (width - cw) / 2, (height - ch) / 2, cw, ch);
            return Some(image::imageops::resize(&*crop, w, h, FilterType::Triangle));
        }
        Handle::Bytes(_, bytes) => read_picture(std::io::Cursor::new(bytes))?,
        Handle::Path(_, path) => read_picture(std::io::BufReader::new(std::fs::File::open(path).ok()?))?,
    };
    Some(cover_pixels(picture, w, h, FilterType::Triangle)?.into_rgba8())
}

/// Only derived RGBA buffers belong here. Source handles have their own
/// lifetime in the library. A cache miss must not invalidate visible handles.
pub(crate) struct ImageCache<K> {
    entries: std::collections::HashMap<K, CachedImage>,
    most: usize,
    budget: usize,
    bytes: usize,
    clock: u64,
}

struct CachedImage {
    handle: Handle,
    bytes: usize,
    used: u64,
}

impl<K: Copy + Eq + std::hash::Hash> ImageCache<K> {
    pub(crate) fn new(most: usize, budget: usize) -> Self {
        Self { entries: Default::default(), most, budget, bytes: 0, clock: 0 }
    }

    pub(crate) fn get(&mut self, key: &K) -> Option<Handle> {
        let entry = self.entries.get_mut(key)?;
        self.clock += 1;
        entry.used = self.clock;
        Some(entry.handle.clone())
    }

    pub(crate) fn remember(&mut self, key: K, handle: &Handle) {
        let Handle::Rgba { pixels, .. } = handle else { return };
        let bytes = pixels.len();
        if self.most == 0 || bytes > self.budget { return; }
        if let Some(previous) = self.entries.remove(&key) {
            self.bytes -= previous.bytes;
        }
        // Scan only on eviction. The three UI caches hold at most 512, 256
        // and 6 entries, and hot reads require just one hash lookup.
        while self.entries.len() >= self.most || self.bytes > self.budget - bytes {
            let Some((&oldest, _)) = self.entries.iter().min_by_key(|(_, entry)| entry.used) else { break };
            self.bytes -= self.entries.remove(&oldest).unwrap().bytes;
        }
        self.clock += 1;
        self.bytes += bytes;
        self.entries.insert(key, CachedImage { handle: handle.clone(), bytes, used: self.clock });
    }

    pub(crate) fn trim_to(&mut self, bytes: usize) {
        if self.bytes <= bytes { return; }
        let mut by_age: Vec<_> = self.entries.iter().map(|(&key, image)| (image.used, key)).collect();
        by_age.sort_unstable_by_key(|&(used, _)| used);
        for (_, key) in by_age {
            if self.bytes <= bytes { break; }
            self.bytes -= self.entries.remove(&key).unwrap().bytes;
        }
    }

    pub(crate) fn usage(&self) -> (usize, usize) {
        (self.entries.len(), self.bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eviction_respects_bytes_recency_replacements_and_both_limits() {
        let picture = |w| Handle::from_rgba(w, 1, vec![255; w as usize * 4]);
        let mut cache = ImageCache::new(3, 24);
        for k in 1..=3 { cache.remember(k, &picture(k)); }
        assert_eq!(cache.usage(), (3, 24));
        let keep = cache.get(&1).unwrap().id();
        cache.remember(4, &picture(4));
        assert_eq!(cache.usage(), (2, 20));
        assert_eq!(cache.get(&1).unwrap().id(), keep);
        assert!(cache.get(&2).is_none() && cache.get(&3).is_none());
        cache.remember(5, &picture(7));
        assert_eq!(cache.usage(), (2, 20));
        cache.remember(4, &picture(1));
        cache.remember(5, &picture(1));
        cache.remember(6, &picture(1));
        assert_eq!(cache.usage(), (3, 12));
        assert!(cache.get(&1).is_none());
    }

    #[test]
    fn inactive_cache_keeps_hot_images_and_can_grow_after_a_return() {
        let mut cache = ImageCache::new(4, 48);
        let art = Handle::from_rgba(3, 1, vec![128; 12]);
        for key in 0..4 { cache.remember(key, &art); }
        let visible = cache.get(&0).unwrap();
        cache.trim_to(24);
        assert_eq!(cache.usage(), (2, 24));
        assert!(cache.get(&3).is_some() && cache.get(&0).is_some());
        cache.trim_to(0);
        assert_eq!(cache.usage(), (0, 0));
        for key in 0..4 { cache.remember(key, &visible); }
        assert_eq!(cache.usage(), (4, 48));
    }

    #[test]
    fn borrowed_covers_match_decoded_covers_in_both_orientations() {
        for (sw, sh) in [(151, 19), (9, 149), (128, 72), (64, 36), (1, 1)] {
            let image = RgbaImage::from_fn(sw, sh, |x, y| Rgba([x as u8, y as u8, (x+y) as u8, 255]));
            let handle = Handle::from_rgba(sw, sh, image.clone().into_raw());
            let expected = cover_pixels(DynamicImage::ImageRgba8(image), 64, 36, FilterType::Triangle).unwrap();
            let actual = cover_rgba(&handle, 64, 36).unwrap();
            assert_eq!(actual, expected.into_rgba8());
            assert!(cover_rgba(&handle, 0, 10).is_none());
        }
    }

    #[test]
    fn only_the_visible_part_of_extreme_aspect_ratios_is_resampled() {
        assert_eq!(cover_size(16384, 2, 600, 336), Some((4, 2)));
        assert_eq!(cover_size(1, 16384, 600, 336), Some((1, 1)));
        assert!(cover_size(0, 1, 600, 336).is_none());
        assert!(cover_rgba(&Handle::from_bytes(vec![0, 1, 2]), 600, 336).is_none());
    }
}
