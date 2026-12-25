use std::cell::RefCell;

use iced::advanced::image::Id;
use iced::widget::image::Handle;
use crate::ui::media::{read_picture, ImageCache};

const MIB: usize = 1024 * 1024;
type CropKey = (Id, u32, u32, u32, bool);
type BackdropKey = (Id, u32, u32, u8, [u8; 3]);

thread_local! {
    static CROPS: RefCell<ImageCache<CropKey>> = RefCell::new(ImageCache::new(256, 64 * MIB));
    static CIRCLES: RefCell<ImageCache<Id>> = RefCell::new(ImageCache::new(512, 64 * MIB));
    static SUNK: RefCell<ImageCache<BackdropKey>> = RefCell::new(ImageCache::new(6, 24 * MIB));
}

// Keep enough warm artwork for a quick return. Releasing derived handles
// does not touch the originals, which are shared with the active view.
pub(crate) fn trim_inactive() {
    CROPS.with_borrow_mut(|cache| cache.trim_to(10 * MIB));
    CIRCLES.with_borrow_mut(|cache| cache.trim_to(8 * MIB));
    SUNK.with_borrow_mut(|cache| cache.trim_to(4 * MIB));
}

pub(crate) fn usage() -> [(&'static str, usize, usize); 3] {
    let named = |name, (count, bytes)| (name, count, bytes);
    [
        named("avatar_masks", CIRCLES.with_borrow(ImageCache::usage)),
        named("cropped_art", CROPS.with_borrow(ImageCache::usage)),
        named("shaded_art", SUNK.with_borrow(ImageCache::usage)),
    ]
}

pub fn region(source: (u32, u32), wide: f32, high: f32) -> (u32, u32, u32, u32) {
    let (width, height) = source;
    let target = wide / high;
    let have = width as f32 / height as f32;
    let (cut_wide, cut_high) = if target >= have {
        (width, ((width as f32 / target).round() as u32).clamp(1, height))
    } else {
        (((height as f32 * target).round() as u32).clamp(1, width), height)
    };
    ((width - cut_wide) / 2, (height - cut_high) / 2, cut_wide, cut_high)
}

pub fn coverage(x: f32, y: f32, wide: f32, high: f32, round: f32) -> f32 {
    let round = round.min(wide / 2.0).min(high / 2.0);
    let dx = (x - wide / 2.0).abs() - (wide / 2.0 - round);
    let dy = (y - high / 2.0).abs() - (high / 2.0 - round);
    let outside = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt();
    let inside = dx.max(dy).min(0.0);
    (0.5 - (outside + inside - round)).clamp(0.0, 1.0)
}

fn rounded(pixels: &mut [u8], width: u32, height: u32, wide: f32, high: f32, round: f32) {
    // Coverage is one everywhere except the corners and the half-pixel
    // antialiasing band. Skip the opaque centre of large feed images.
    let edge_x = ((round + 0.5) * width as f32 / wide).ceil() as u32;
    let edge_y = ((round + 0.5) * height as f32 / high).ceil() as u32;
    let rim_x = (0.5 * width as f32 / wide).ceil() as u32;
    for row in 0..height {
        let y = (row as f32 + 0.5) / height as f32 * high;
        let edge = if y.min(high - y) < 0.5 { width }
            else if row.min(height - 1 - row) < edge_y { edge_x }
            else { rim_x };
        for column in (0..edge.min(width)).chain(width.saturating_sub(edge).max(edge)..width) {
            let x = (column as f32 + 0.5) / width as f32 * wide;
            let seen = coverage(x, y, wide, high, round);
            if seen < 1.0 {
                let at = ((row * width + column) * 4 + 3) as usize;
                pixels[at] = (f32::from(pixels[at]) * seen).round() as u8;
            }
        }
    }
}

const CALM: f32 = 0.34;
const DEEPEST: f32 = 0.55;

pub fn luminance(pixels: &[u8]) -> f32 {
    let mut sum = 0.0f64;
    let mut seen = 0u32;
    for pixel in pixels.chunks_exact(4).step_by(7) {
        sum += f64::from(pixel[0]) * 0.2126 + f64::from(pixel[1]) * 0.7152 + f64::from(pixel[2]) * 0.0722;
        seen += 1;
    }
    if seen == 0 { 0.0 } else { (sum / f64::from(seen) / 255.0) as f32 }
}

pub fn calm(luminance: f32) -> f32 {
    if luminance <= CALM { 1.0 } else { (CALM / luminance).clamp(DEEPEST, 1.0) }
}

fn dim(pixels: &mut [u8]) {
    let k = calm(luminance(pixels));
    if k < 1.0 {
        let lut: [u8; 256] = std::array::from_fn(|c| (c as f32 * k).round() as u8);
        for pixel in pixels.chunks_exact_mut(4) {
            pixel[0] = lut[pixel[0] as usize];
            pixel[1] = lut[pixel[1] as usize];
            pixel[2] = lut[pixel[2] as usize];
        }
    }
}

const SUNK_LEVEL: f32 = 0.4;
const SUNK_SIDE: f32 = 0.08;
const SUNK_TOP: f32 = 0.16;

pub fn sink(pixels: &mut [u8], width: u32, height: u32, shade: f32, ground: [u8; 3]) {
    for row in 0..height {
        let down = (row as f32 + 0.5) / height.max(1) as f32;
        let fall = ((down - SUNK_LEVEL) / (1.0 - SUNK_LEVEL)).clamp(0.0, 1.0);
        let cover = if row + 1 == height { 1.0 } else { shade + (1.0 - shade) * fall * fall * (3.0 - 2.0 * fall) };
        let risen = (down / SUNK_TOP).clamp(0.0, 1.0);
        let cover = 1.0 - (1.0 - cover) * risen * risen * (3.0 - 2.0 * risen);
        let from = (row * width * 4) as usize;
        let edge = (width as f32 * SUNK_SIDE).max(1.0);
        for (column, pixel) in pixels[from..from + (width * 4) as usize].chunks_exact_mut(4).enumerate() {
            let near = (column.min((width as usize).saturating_sub(1 + column)) as f32 / edge).clamp(0.0, 1.0);
            let cover = 1.0 - (1.0 - cover) * near * near * (3.0 - 2.0 * near);
            for (channel, base) in pixel[..3].iter_mut().zip(ground) {
                *channel = (f32::from(*channel) * (1.0 - cover) + f32::from(base) * cover).round() as u8;
            }
            pixel[3] = 255;
        }
    }
}

pub fn tone(handle: &Handle) -> Option<[u8; 3]> {
    let Handle::Rgba { pixels, .. } = handle else {
        return None;
    };
    let step = (pixels.len() / 4 / 4096).max(1) * 4;
    let (mut sum, mut count) = ([0u64; 3], 0u64);
    for pixel in pixels.chunks_exact(4).step_by(step / 4) {
        for channel in 0..3 {
            sum[channel] += u64::from(pixel[channel]);
        }
        count += 1;
    }
    (count > 0).then(|| [(sum[0] / count) as u8, (sum[1] / count) as u8, (sum[2] / count) as u8])
}

pub fn sunk(handle: &Handle, wide: f32, high: f32, dim: u8, ground: [u8; 3]) -> Handle {
    let Handle::Rgba { id, width, height, pixels } = handle else {
        return handle.clone();
    };
    if wide < 1.0 || high < 1.0 {
        return handle.clone();
    }
    let key = (*id, (wide / 16.0).round() as u32, high.round() as u32, dim, ground);
    if let Some(kept) = SUNK.with_borrow_mut(|cache| cache.get(&key)) {
        return kept;
    }
    let (left, top, cut_wide, cut_high) = region((*width, *height), wide, high);
    let mut cut = Vec::with_capacity((cut_wide * cut_high * 4) as usize);
    for row in top..top + cut_high {
        let from = ((row * width + left) * 4) as usize;
        cut.extend_from_slice(&pixels[from..from + (cut_wide * 4) as usize]);
    }
    sink(&mut cut, cut_wide, cut_high, f32::from(dim.min(100)) / 100.0, ground);
    let made = Handle::from_rgba(cut_wide, cut_high, cut);
    SUNK.with_borrow_mut(|cache| cache.remember(key, &made));
    made
}

fn mask_circle(pixels: &mut [u8], side: u32) {
    let size = side as f32;
    let centre = size / 2.0;
    let feather = (size / 64.0).clamp(1.0, 6.0);
    // Leave transparent texels at the four poles even after minification.
    let radius = (centre - (size / 40.).max(0.5) - feather * 0.5).max(0.5);
    let edge = radius + feather * 0.5;
    // All four quadrants share the same coverage, but their original
    // alpha can differ. Stop at the opaque interior on each scan line.
    let side = side as usize;
    for y in 0..side.div_ceil(2) {
        let dy = y as f32 + 0.5 - centre;
        let other_y = side - 1 - y;
        for x in 0..side.div_ceil(2) {
            let dx = x as f32 + 0.5 - centre;
            let seen = ((edge - (dx * dx + dy * dy).sqrt()) / feather).clamp(0.0, 1.0);
            if seen >= 1.0 { break; }
            let other_x = side - 1 - x;
            let mut apply = |row: usize, col: usize| {
                let alpha = &mut pixels[(row * side + col) * 4 + 3];
                *alpha = (f32::from(*alpha) * seen).round() as u8;
            };
            apply(y, x);
            if x != other_x { apply(y, other_x); }
            if y != other_y {
                apply(other_y, x);
                if x != other_x { apply(other_y, other_x); }
            }
        }
    }
}

pub fn circle(handle: &Handle) -> Handle {
    let id = handle.id();
    if let Some(kept) = CIRCLES.with_borrow_mut(|cache| cache.get(&id)) {
        return kept;
    }
    let made = match handle {
        Handle::Rgba { width, height, pixels, .. } => masked_square(*width, *height, pixels),
        Handle::Bytes(_, bytes) => read_picture(std::io::Cursor::new(bytes)).and_then(masked_image),
        Handle::Path(_, path) => std::fs::File::open(path).ok()
            .and_then(|file| read_picture(std::io::BufReader::new(file)))
            .and_then(masked_image),
    };
    let Some(made) = made else { return handle.clone() };
    CIRCLES.with_borrow_mut(|cache| cache.remember(id, &made));
    made
}

fn masked_image(image: image::DynamicImage) -> Option<Handle> {
    let rgba = image.into_rgba8();
    masked_square(rgba.width(), rgba.height(), &rgba)
}

fn masked_square(width: u32, height: u32, pixels: &[u8]) -> Option<Handle> {
    let len = (width as usize).checked_mul(height as usize)?.checked_mul(4)?;
    if len == 0 || pixels.len() < len { return None; }
    let side = width.min(height);
    let left = (width - side) / 2;
    let top = (height - side) / 2;
    let mut out = Vec::with_capacity((side as usize) * (side as usize) * 4);
    for row in top..top + side {
        let from = (row as usize * width as usize + left as usize) * 4;
        out.extend_from_slice(&pixels[from..from + (side as usize) * 4]);
    }
    mask_circle(&mut out, side);
    Some(Handle::from_rgba(side, side, out))
}

pub fn fitted(handle: &Handle, wide: f32, high: f32, round: f32) -> Handle {
    cut(handle, wide, high, round, false)
}

pub fn shaded(handle: &Handle, wide: f32, high: f32, round: f32) -> Handle {
    cut(handle, wide, high, round, true)
}

fn cut(handle: &Handle, wide: f32, high: f32, round: f32, calmed: bool) -> Handle {
    let Handle::Rgba { id, width, height, pixels } = handle else {
        return handle.clone();
    };
    if wide < 1.0 || high < 1.0 {
        return handle.clone();
    }
    let key = (*id, (wide * 10.0).round() as u32, (high * 10.0).round() as u32,
        (round.max(0.0) * 10.0).round() as u32, calmed);
    if let Some(kept) = CROPS.with_borrow_mut(|cache| cache.get(&key)) {
        return kept;
    }
    let (left, top, cut_wide, cut_high) = region((*width, *height), wide, high);
    if cut_wide == *width && cut_high == *height && round <= 0.0 && !calmed {
        return handle.clone();
    }
    let made = {
        let mut cut = Vec::with_capacity((cut_wide * cut_high * 4) as usize);
        for row in top..top + cut_high {
            let from = ((row * width + left) * 4) as usize;
            cut.extend_from_slice(&pixels[from..from + (cut_wide * 4) as usize]);
        }
        if calmed {
            dim(&mut cut);
        }
        if round > 0.0 {
            rounded(&mut cut, cut_wide, cut_high, wide, high, round);
        }
        Handle::from_rgba(cut_wide, cut_high, cut)
    };
    CROPS.with_borrow_mut(|cache| cache.remember(key, &made));
    made
}

#[cfg(test)]
mod tests {
    #[test]
    fn skipping_the_interior_keeps_identical_rounded_edges() {
        for (width, height, wide, high, radius) in [(400, 200, 80., 40., 7.), (19, 17, 26., 20., 14.), (61, 43, 61., 43., 6.)] {
            let mut pixels = vec![255; (width * height * 4) as usize];
            rounded(&mut pixels, width, height, wide, high, radius);
            for row in 0..height {
                for column in 0..width {
                    let x = (column as f32 + 0.5) / width as f32 * wide;
                    let y = (row as f32 + 0.5) / height as f32 * high;
                    let expected = (255. * coverage(x, y, wide, high, radius)).round() as u8;
                    assert_eq!(pixels[((row * width + column) * 4 + 3) as usize], expected);
                }
            }
        }
    }

    #[test]
    fn the_tone_of_a_picture_is_its_average_colour() {
        let mut pixels = Vec::new();
        for at in 0..64 {
            pixels.extend_from_slice(if at % 2 == 0 { &[200, 100, 0, 255] } else { &[100, 100, 200, 255] });
        }
        assert_eq!(super::tone(&super::Handle::from_rgba(8, 8, pixels)), Some([150, 100, 100]));
        assert_eq!(super::tone(&super::Handle::from_path("nowhere.png")), None);
    }

    use super::*;

    #[test]
    fn a_sunk_picture_is_dimmed_at_the_top_and_ends_in_the_ground_colour() {
        let (width, height) = (400u32, 100u32);
        let mut pixels = vec![255u8; (width * height * 4) as usize];
        sink(&mut pixels, width, height, 0.6, [13, 5, 8]);
        let centre = ((25 * width + 200) * 4) as usize;
        assert_eq!(&pixels[centre..centre + 4], &[110, 105, 107, 255], "under the soft top edge the chosen share of the picture is kept");
        assert!(pixels[200 * 4] < 30, "the top edge rises out of the ground instead of being cut by the bar above");
        assert_eq!(&pixels[..4], &[13, 5, 8, 255], "the sides melt into the ground, no edge is cut");
        let middle = ((50 * width + 200) * 4) as usize;
        assert!(pixels[middle] < 110 && pixels[middle] > 13, "below the level line it goes down");
        let last = ((height - 1) * width * 4) as usize;
        assert_eq!(&pixels[last..last + 4], &[13, 5, 8, 255], "the last row is the ground itself, so no edge is left");
    }

    #[test]
    fn a_wider_target_keeps_the_whole_width_and_cuts_rows_from_both_ends() {
        assert_eq!(region((176, 100), 368.0, 150.0), (0, 14, 176, 72));
    }

    #[test]
    fn a_taller_target_keeps_the_whole_height_and_cuts_columns_from_both_sides() {
        assert_eq!(region((176, 100), 68.0, 92.0), (51, 0, 74, 100));
    }

    #[test]
    fn a_matching_shape_cuts_nothing() {
        assert_eq!(region((160, 90), 320.0, 180.0), (0, 0, 160, 90));
    }

    #[test]
    fn the_cut_takes_the_middle_pixels() {
        let (width, height) = (8u32, 4u32);
        let mut pixels = Vec::new();
        for _y in 0..height {
            for x in 0..width {
                pixels.extend_from_slice(&[x as u8, 0, 0, 255]);
            }
        }
        let handle = Handle::from_rgba(width, height, pixels);
        let cut = fitted(&handle, 4.0, 4.0, 0.0);
        let Handle::Rgba { width: cut_wide, height: cut_high, pixels, .. } = cut else { panic!("a raw handle") };
        assert_eq!((cut_wide, cut_high), (4, 4));
        assert_eq!(pixels[0], 2, "the first column kept is the third of eight");
        assert_eq!(pixels[(3 * 4) as usize], 5, "and the last is the sixth");
        let again = fitted(&handle, 4.0, 4.0, 0.0);
        assert_eq!(again.id(), cut_id(&handle), "the same cut is reused");
    }

    fn cut_id(handle: &Handle) -> Id {
        fitted(handle, 4.0, 4.0, 0.0).id()
    }

    #[test]
    fn a_handle_that_is_not_raw_pixels_is_left_alone() {
        let handle = Handle::from_bytes(vec![1u8, 2, 3]);
        assert_eq!(fitted(&handle, 10.0, 5.0, 4.0).id(), handle.id());
    }

    #[test]
    fn the_corners_fade_to_nothing_and_the_middle_stays_solid() {
        assert_eq!(coverage(50.0, 30.0, 100.0, 60.0, 12.0), 1.0);
        assert_eq!(coverage(12.0, 0.5, 100.0, 60.0, 12.0), 1.0, "the straight edge is whole");
        assert_eq!(coverage(0.2, 0.2, 100.0, 60.0, 12.0), 0.0, "the very corner is gone");
        let half = coverage(12.0 - 12.0 * std::f32::consts::FRAC_1_SQRT_2, 12.0 - 12.0 * std::f32::consts::FRAC_1_SQRT_2, 100.0, 60.0, 12.0);
        assert!((half - 0.5).abs() < 0.01, "the arc itself is half covered: {half}");
        assert_eq!(coverage(0.0, 30.0, 100.0, 60.0, 0.0), 0.5, "no rounding keeps square edges");
    }

    #[test]
    fn a_rounded_cut_has_transparent_corners_and_an_opaque_centre() {
        let (width, height) = (40u32, 20u32);
        let handle = Handle::from_rgba(width, height, vec![255u8; (width * height * 4) as usize]);
        let Handle::Rgba { width: cut_wide, height: cut_high, pixels, .. } = fitted(&handle, 80.0, 40.0, 10.0) else { panic!("a raw handle") };
        assert_eq!((cut_wide, cut_high), (width, height));
        let alpha = |x: u32, y: u32| pixels[((y * cut_wide + x) * 4 + 3) as usize];
        assert_eq!(alpha(0, 0), 0);
        assert_eq!(alpha(cut_wide - 1, cut_high - 1), 0);
        assert_eq!(alpha(20, 10), 255);
        assert_eq!(alpha(20, 0), 255);
        assert_eq!(alpha(0, 10), 255);
    }

    fn solid(level: u8) -> Handle {
        Handle::from_rgba(4, 4, [level, level, level, 255].repeat(16))
    }

    fn first_level(handle: &Handle) -> u8 {
        let Handle::Rgba { pixels, .. } = handle else { panic!("a raw handle") };
        pixels[0]
    }

    #[test]
    fn a_dark_cover_is_left_alone_and_a_bright_one_is_darkened_but_never_below_the_floor() {
        assert_eq!(first_level(&shaded(&solid(40), 4.0, 4.0, 0.0)), 40);
        let bright = first_level(&shaded(&solid(255), 4.0, 4.0, 0.0));
        assert_eq!(bright, (255.0 * DEEPEST).round() as u8, "the brightest is dimmed to the floor");
        let middle = first_level(&shaded(&solid(150), 4.0, 4.0, 0.0));
        assert!(middle < 150 && middle > (150.0 * DEEPEST) as u8, "a half-bright cover is dimmed a little: {middle}");
    }

    #[test]
    fn the_darker_a_cover_is_left_the_less_it_is_dimmed() {
        assert_eq!(calm(0.1), 1.0);
        assert_eq!(calm(CALM), 1.0);
        assert!(calm(0.5) > calm(0.8));
        assert_eq!(calm(1.0), DEEPEST);
    }

    #[test]
    fn a_dimmed_cut_and_a_plain_cut_are_kept_apart() {
        let handle = solid(250);
        assert_ne!(first_level(&fitted(&handle, 4.0, 4.0, 0.0)), first_level(&shaded(&handle, 4.0, 4.0, 0.0)));
    }

    #[test]
    fn mirrored_circle_mask_preserves_each_pixels_own_alpha() {
        for side in [1u32, 2, 3, 7, 16, 31, 64, 127, 256, 511] {
            let mut pixels: Vec<_> = (0..side * side * 4).map(|i| (i % 251) as u8).collect();
            let mut expected = pixels.clone();
            let size = side as f32;
            let feather = (size / 64.).clamp(1., 6.);
            let edge = (size / 2. - (size / 40.).max(0.5) - feather / 2.).max(0.5) + feather / 2.;
            for (i, pixel) in expected.chunks_exact_mut(4).enumerate() {
                let x = (i as u32 % side) as f32 + 0.5 - size / 2.;
                let y = (i as u32 / side) as f32 + 0.5 - size / 2.;
                let amount = ((edge - (x * x + y * y).sqrt()) / feather).clamp(0., 1.);
                pixel[3] = (f32::from(pixel[3]) * amount).round() as u8;
            }
            mask_circle(&mut pixels, side);
            assert!(pixels == expected, "mask changed for a {side}px avatar");
        }
    }

    #[test]
    fn frequently_used_handles_survive_a_stream_of_new_avatars_and_crops() {
        let avatar = solid(88);
        let id = circle(&avatar).id();
        let crop = fitted(&avatar, 4., 2., 0.).id();
        for i in 0..600 {
            let fresh = solid(i as u8);
            let _ = circle(&fresh);
            let _ = fitted(&fresh, 4., 2., 0.);
            assert_eq!(circle(&avatar).id(), id);
            assert_eq!(fitted(&avatar, 4., 2., 0.).id(), crop);
        }
    }

    #[test]
    fn a_circle_mask_is_symmetric_and_never_clips_at_its_poles() {
        let handle = Handle::from_rgba(24, 16, vec![255u8; 24 * 16 * 4]);
        let masked = circle(&handle);
        let Handle::Rgba { width, height, pixels, .. } = masked else { panic!("a raw handle") };
        assert_eq!((width, height), (16, 16), "non-square avatars are centre-cropped to a square");
        let alpha = |x: u32, y: u32| pixels[((y * width + x) * 4 + 3) as usize];
        assert_eq!(alpha(8, 8), 255, "centre is opaque");
        assert_eq!(alpha(0, 0), 0, "corners are transparent");
        assert_eq!(alpha(width - 1, height - 1), 0);
        // Outermost perimeter stays transparent so GPU quad edges never shave the 4 poles.
        assert_eq!(alpha(width / 2, 0), 0);
        assert_eq!(alpha(width / 2, height - 1), 0);
        assert_eq!(alpha(0, height / 2), 0);
        assert_eq!(alpha(width - 1, height / 2), 0);
        // Four-way symmetry around the centre.
        for y in 0..height {
            for x in 0..width {
                assert_eq!(alpha(x, y), alpha(width - 1 - x, y));
                assert_eq!(alpha(x, y), alpha(x, height - 1 - y));
                assert_eq!(alpha(x, y), alpha(y, x));
            }
        }
        assert_eq!(circle(&handle).id(), circle(&handle).id(), "masked handle is cached");
    }
}
