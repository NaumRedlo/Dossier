//! Scoped opacity (fade), surface-aware text contrast, color blending, and timing helpers.
use iced::widget::image;
use iced::{Color, Size};

use crate::theme;

thread_local! {
    static FADE: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
    static TEXT_SURFACE: std::cell::Cell<Color> = const { std::cell::Cell::new(theme::GROUND) };
}

pub(super) fn text_surface() -> Color {
    TEXT_SURFACE.with(|slot| slot.get())
}

pub fn on_surface<T>(surface: Color, build: impl FnOnce() -> T) -> T {
    struct Restore(Color);
    impl Drop for Restore {
        fn drop(&mut self) { TEXT_SURFACE.with(|slot| slot.set(self.0)); }
    }
    let _restore = Restore(TEXT_SURFACE.with(|slot| slot.replace(surface)));
    build()
}

fn text_colour(colour: Color) -> Color {
    TEXT_SURFACE.with(|slot| theme::secondary_on(colour, slot.get()))
}

pub fn scene_surface(handle: &image::Handle, size: Size) -> Color {
    type Key = (iced::advanced::image::Id, u32);
    thread_local! { static CACHE: std::cell::RefCell<Vec<(Key, Color)>> = const { std::cell::RefCell::new(Vec::new()) }; }
    let ratio = (size.width / size.height.max(1.0)).clamp(0.1, 10.0);
    let key = (handle.id(), (ratio * 256.0).round() as u32);
    CACHE.with(|cache| {
        if let Some((_, colour)) = cache.borrow().iter().find(|(seen, _)| *seen == key) { return *colour; }
        let decoded = match handle {
            image::Handle::Bytes(_, bytes) => ::image::load_from_memory(bytes).ok().map(|image| image.to_rgba8()),
            image::Handle::Path(_, path) => ::image::open(path).ok().map(|image| image.to_rgba8()),
            _ => None,
        };
        let raw = match handle {
            image::Handle::Rgba { width, height, pixels, .. } => Some((*width, *height, pixels.as_ref())),
            _ => decoded.as_ref().map(|image| (image.width(), image.height(), image.as_raw().as_slice())),
        };
        let colour = raw.filter(|(w, h, bytes)| *w > 0 && *h > 0 && bytes.len() as u64 >= u64::from(*w) * u64::from(*h) * 4).map(|(w, h, pixels)| {
            let cw = (h as f32 * ratio).min(w as f32);
            let ch = (w as f32 / ratio).min(h as f32);
            let mut samples = Vec::with_capacity(256);
            for y in 0..8 {
                for x in 0..32 {
                    let px = ((w as f32 - cw) * 0.5 + cw * (x as f32 + 0.5) / 32.0) as u32;
                    let py = ((h as f32 - ch) * 0.5 + ch * (0.5 + 0.5 * (y as f32 + 0.5) / 8.0)) as u32;
                    let i = ((py.min(h - 1) * w + px.min(w - 1)) * 4) as usize;
                    let ink = Color::from_rgb(pixels[i] as f32 / 255.0, pixels[i + 1] as f32 / 255.0, pixels[i + 2] as f32 / 255.0);
                    samples.push(mix(theme::GROUND, ink, pixels[i + 3] as f32 / 255.0));
                }
            }
            samples.sort_by(|a, b| theme::luminance(*a).total_cmp(&theme::luminance(*b)));
            mix(samples[243], theme::GROUND, 0.66)
        }).unwrap_or(theme::GROUND);
        let mut cache = cache.borrow_mut();
        if cache.len() >= 16 { cache.remove(0); }
        cache.push((key, colour));
        colour
    })
}

pub fn fading<T>(k: f32, build: impl FnOnce() -> T) -> T {
    struct RestoreFade(f32);
    impl Drop for RestoreFade {
        fn drop(&mut self) { FADE.with(|f| f.set(self.0)); }
    }
    let _restore = RestoreFade(FADE.with(|f| f.replace(f.get() * k.clamp(0.0, 1.0))));
    build()
}

pub fn fade() -> f32 {
    FADE.with(|f| f.get())
}

pub fn elapsed(last: &mut Option<std::time::Instant>, now: std::time::Instant) -> f32 {
    let Some(dt) = crate::motion::frame_seconds(*last, now) else { return 0.0 };
    *last = Some(now);
    dt
}

pub fn toward(value: f32, target: f32, per_sixtieth: f32, dt: f32) -> f32 {
    target + (value - target) * (1.0 - per_sixtieth).powf(dt * 60.0)
}

pub fn dim(colour: Color, k: f32) -> Color {
    Color { a: colour.a * k.clamp(0.0, 1.0), ..colour }
}

pub fn faded(colour: Color) -> Color {
    let colour = theme::live(text_colour(colour));
    Color {
        a: colour.a * fade(),
        ..colour
    }
}

pub fn keys_for(text: &str, mac: bool) -> String {
    if !mac {
        return text.to_owned();
    }
    text.replace("Ctrl Shift ", "⇧⌘").replace("Ctrl ", "⌘").replace("Delete", "⌫")
}

pub fn keys(text: &str) -> String {
    keys_for(text, cfg!(target_os = "macos"))
}

pub fn mix(from: Color, to: Color, k: f32) -> Color {
    let k = k.clamp(0.0, 1.0);
    Color {
        r: from.r + (to.r - from.r) * k,
        g: from.g + (to.g - from.g) * k,
        b: from.b + (to.b - from.b) * k,
        a: from.a + (to.a - from.a) * k,
    }
}

#[cfg(test)]
mod adaptive_text {
    use super::*;
    use crate::theme::{ACCENT, FAINT};

    #[test]
    fn scene_crop_and_transparency_determine_text_contrast() {
        let dark = image::Handle::from_rgba(4, 4, [0, 0, 0, 255].repeat(16));
        let bright = image::Handle::from_rgba(4, 4, [255, 255, 255, 255].repeat(16));
        let transparent = image::Handle::from_rgba(4, 4, [255, 255, 255, 0].repeat(16));
        let size = Size::new(980.0, 720.0);
        let on_dark = on_surface(scene_surface(&dark, size), || faded(FAINT));
        let on_light = on_surface(scene_surface(&bright, size), || faded(FAINT));
        assert!(theme::luminance(on_light) > theme::luminance(on_dark));
        assert_eq!(scene_surface(&transparent, size), theme::GROUND);
        assert_eq!(faded(FAINT), FAINT, "surface scope restores the ordinary panel palette");
        let pixels = (0..400).flat_map(|i| if i % 100 < 25 || i % 100 >= 75 { [255, 255, 255, 255] } else { [0, 0, 0, 255] }).collect::<Vec<_>>();
        let sides = image::Handle::from_rgba(100, 4, pixels);
        assert!(theme::luminance(scene_surface(&sides, size)) < 0.01, "cover crop excludes bright offscreen borders");
    }

    #[test]
    fn surface_scopes_nest_without_affecting_status_colours_or_opacity() {
        on_surface(Color::WHITE, || {
            let outside = faded(FAINT);
            on_surface(theme::GROUND, || assert_eq!(faded(FAINT), FAINT));
            assert_eq!(faded(FAINT), outside);
            assert_eq!(faded(ACCENT), ACCENT);
            fading(0.25, || assert_eq!(faded(FAINT).a, 0.25));
        });
        assert_eq!(faded(FAINT), FAINT);
    }

    #[test]
    fn a_fade_inside_a_fade_multiplies() {
        fading(0.5, || {
            fading(0.5, || assert_eq!(fade(), 0.25));
            assert_eq!(fade(), 0.5);
        });
        assert_eq!(fade(), 1.0);
    }

    #[test]
    fn fading_restores_opacity_even_if_builder_panics() {
        let caught = std::panic::catch_unwind(|| {
            fading(0.2, || {
                assert_eq!(fade(), 0.2);
                panic!("boom inside fading");
            });
        });
        assert!(caught.is_err());
        assert_eq!(fade(), 1.0, "RAII guard must restore FADE on panic");
    }

    fn sources(dir: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).expect("a folder").flatten() {
            let path = entry.path();
            if path.is_dir() {
                sources(&path, found);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                found.push(path);
            }
        }
    }

    #[test]
    fn a_style_takes_its_fade_while_it_is_built() {
        const READS: [&str; 5] = ["fade()", "faded(", " fa(", "(fa(", "paint("];
        let mut files = Vec::new();
        sources(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut files);
        let mut late = Vec::new();
        for file in files {
            let said = std::fs::read_to_string(&file).expect("a source file");
            for (start, _) in said.match_indices(".style(") {
                let open = start + ".style(".len();
                if !said[open..].trim_start().starts_with(['|', 'm']) {
                    continue;
                }
                let mut depth = 1;
                let end = said[open..].char_indices().find_map(|(at, letter)| {
                    depth += match letter { '(' => 1, ')' => -1, _ => 0 };
                    (depth == 0).then_some(open + at)
                });
                let closure = &said[open..end.unwrap_or(said.len())];
                if closure.starts_with("move |") || closure.starts_with('|') {
                    if READS.iter().any(|read| closure.contains(read)) {
                        let line = said[..start].matches('\n').count() + 1;
                        late.push(format!("{}:{line}", file.display()));
                    }
                }
            }
        }
        assert!(late.is_empty(), "these styles run while drawing, when the page's fade is no longer known; read it before the closure: {late:#?}");
    }
}

#[cfg(test)]
mod easing {
    use super::toward;

    #[test]
    fn a_missed_frame_does_not_stretch_the_animation() {
        let start = std::time::Instant::now();
        let mut last = Some(start);
        let dt = super::elapsed(&mut last, start + std::time::Duration::from_millis(75));
        let steady = (0..9).fold(0., |v, _| toward(v, 1., 0.28, 1. / 120.));
        assert!((toward(0., 1., 0.28, dt) - steady).abs() < 1e-4);
    }

    #[test]
    fn easing_is_the_same_at_sixty_and_a_hundred_and_twenty_frames() {
        let at_sixty = (0..30).fold(0.0, |v, _| toward(v, 1.0, 0.28, 1.0 / 60.0));
        let at_twice = (0..60).fold(0.0, |v, _| toward(v, 1.0, 0.28, 1.0 / 120.0));
        assert!((at_sixty - at_twice).abs() < 1e-4, "{at_sixty} against {at_twice}");
        let one_frame = toward(0.0, 1.0, 0.28, 1.0 / 60.0);
        assert!((one_frame - 0.28).abs() < 1e-6, "at sixty frames it moves as it always did");
    }
}
