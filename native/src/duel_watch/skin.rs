use std::collections::{HashMap, HashSet};
use std::path::Path;

use dossier_render::elements::Element as Part;
use dossier_render::imported::Sprites;
use iced::widget::{canvas, image};
use iced::{Color, Point, Rectangle, Size};

struct Sprite {
    handle: image::Handle,
    width: f32,
    height: f32,
}

impl Sprite {
    fn new(map: &dossier_render::Pixmap, density: f32) -> Self {
        let mut pixels = Vec::with_capacity(map.data().len());
        for pixel in map.pixels() {
            let rgba = pixel.demultiply();
            pixels.extend_from_slice(&[rgba.red(), rgba.green(), rgba.blue(), rgba.alpha()]);
        }
        Self {
            handle: image::Handle::from_rgba(map.width(), map.height(), pixels),
            width: map.width() as f32 / density,
            height: map.height() as f32 / density,
        }
    }
}

#[derive(Default)]
pub(super) struct Skin {
    pub palette: Vec<Color>,
    pub border: Option<Color>,
    pub track: Option<Color>,
    images: HashMap<(Part, usize), Sprite>,
    hidden: HashSet<Part>,
    ball_frames: Vec<Sprite>,
    ball_fps: f64,
    digit_overlap: f32,
}

impl Skin {
    pub fn load(map: &dossier_beatmap::Beatmap, folder: Option<&Path>) -> Self {
        let base = dossier_render::Skin::with_combo_colours(map.combo_colours());
        let mut parts = vec![Part::HitCircle, Part::HitCircleOverlay, Part::SliderHead, Part::SliderHeadOverlay,
            Part::ApproachCircle, Part::SliderBall, Part::SliderFollowCircle, Part::Cursor, Part::CursorMiddle, Part::SliderScorePoint];
        parts.extend((0..10).map(Part::Digit));
        let sprites = folder.map(|path| Sprites::read(path, &parts));
        let ini = sprites.as_ref().map(Sprites::ini);
        let palette = ini.map(|ini| &ini.combo_colours).filter(|colours| !colours.is_empty()).cloned().unwrap_or(base.combo_colours);
        let mut skin = Self {
            palette: palette.iter().map(|c| Color::from_rgba(c.red(), c.green(), c.blue(), c.alpha())).collect(),
            border: ini.and_then(|i| i.slider_border).map(|c| Color::from_rgb(c.red(), c.green(), c.blue())),
            track: ini.and_then(|i| i.slider_track).map(|c| Color::from_rgb(c.red(), c.green(), c.blue())),
            ball_fps: ini.map_or(60.0, |i| if i.animation_framerate > 0.0 { f64::from(i.animation_framerate) } else { 60.0 }),
            digit_overlap: ini.map_or(-2.0, |i| i.hit_circle_overlap),
            ..Self::default()
        };
        let Some(sprites) = sprites else { return skin };
        let sprites = sprites.tint_for(&palette);
        for part in parts {
            if sprites.silenced(part) {
                skin.hidden.insert(part);
            }
            let count = if part.is_tinted() { palette.len().max(1) } else { 1 };
            for combo in 0..count {
                if let Some((map, density)) = sprites.coloured(part, combo) {
                    skin.images.insert((part, combo), Sprite::new(map, density));
                }
            }
        }
        if sprites.animated(Part::SliderBall) && !sprites.ini().slider_ball_tint {
            skin.ball_frames = (0..sprites.frame_count(Part::SliderBall))
                .filter_map(|n| sprites.frame(Part::SliderBall, n))
                .map(|(map, density)| Sprite::new(map, density))
                .collect();
        }
        skin
    }

    pub fn paint_number(&self, frame: &mut canvas::Frame, centre: Point, radius: f32, number: u32, opacity: f32) -> bool {
        let digits: Vec<_> = number.to_string().bytes().map(|digit| Part::Digit(digit - b'0')).collect();
        if digits.iter().any(|part| self.hidden.contains(part)) { return true; }
        let Some(sprites) = digits.iter().map(|part| self.images.get(&(*part, 0))).collect::<Option<Vec<_>>>() else { return false };
        let scale = radius / 64.0 * 0.8;
        let total = sprites.iter().map(|sprite| sprite.width.min(160.0)).sum::<f32>()
            - self.digit_overlap * (sprites.len().saturating_sub(1) as f32);
        let mut x = centre.x - total * scale / 2.0;
        for sprite in sprites {
            let size = Size::new(sprite.width * scale, sprite.height * scale);
            let corner = Point::new(x, centre.y - size.height / 2.0);
            frame.draw_image(Rectangle::new(corner, size), canvas::Image::new(sprite.handle.clone()).opacity(opacity));
            x += (sprite.width.min(160.0) - self.digit_overlap) * scale;
        }
        true
    }

    pub fn paint(&self, frame: &mut canvas::Frame, part: Part, centre: Point, scale: f32, combo: usize, opacity: f32, elapsed_ms: f64) -> bool {
        if self.hidden.contains(&part) { return true; }
        let combo = if part.is_tinted() { combo % self.palette.len().max(1) } else { 0 };
        let sprite = if part == Part::SliderBall && !self.ball_frames.is_empty() {
            self.ball_frames.get((elapsed_ms.max(0.0) * self.ball_fps / 1000.0) as usize % self.ball_frames.len())
        } else {
            self.images.get(&(part, combo))
        };
        let Some(sprite) = sprite else { return false };
        let size = Size::new(sprite.width * scale, sprite.height * scale);
        let corner = Point::new(centre.x - size.width / 2.0, centre.y - size.height / 2.0);
        frame.draw_image(Rectangle::new(corner, size), canvas::Image::new(sprite.handle.clone()).opacity(opacity));
        true
    }
}
