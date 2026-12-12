use super::paint::{draw_bar, draw_pill, pie, triangle};
use super::*;

const SCORE_SIZE: f64 = 0.050;

const SCORE_OF_FACE: f32 = 0.96;
const COMBO_OF_FACE: f32 = 1.28;

const HUD_SPACE: f64 = 768.0;
const ACCURACY_OF_SCORE: f32 = 0.6;
const COMBO_OF_SCORE: f32 = 1.28 / 0.96;

const PROGRESS_RADIUS: f64 = 16.5 / 768.0;

const PROGRESS_GAP: f64 = 18.0 / 768.0;

const PROGRESS_EDGE: f32 = 2.0 / 16.5;
const PROGRESS_FILL: f32 = 0.92;
const PROGRESS_DOT: f32 = 2.0 / 16.5;
const PROGRESS_INK: f32 = 153.0 / 255.0;
const PROGRESS_COMING: (u8, u8, u8) = (199, 255, 47);
const EDGE_MARGIN: f64 = 12.8 / 768.0;

const OUR_BAR_WIDTH: f32 = 0.325;

const FILL_OFFSET: (f32, f32) = (3.0 * 1.6, 10.0 * 1.6);
const NEW_FILL_OFFSET: (f32, f32) = (7.5 * 1.6, 7.8 * 1.6);
const NEW_MARK_Y: f32 = 10.625 * 1.6;
const BAR_TALLEST: f32 = 120.0;
const BAR_RISE: f32 = 20.0 * 1.6;
const BAR_HIDDEN_SCALE: f32 = 1.6;

use tiny_skia::{Color, Pixmap, PixmapPaint, Transform};

use crate::layout::Layout;
use crate::skin::with_alpha;
use crate::text::{Align, Label};

impl Scene<'_> {
    #[allow(clippy::type_complexity)]

    fn hud_glyphs(
        &self,
        text: &str,
        height: f32,
        combo_face: bool,
    ) -> Option<(Vec<Option<(&tiny_skia::Pixmap, f32)>>, f32, f32)> {
        let sprites = self.skin.sprites.as_ref()?;
        let mut art = Vec::with_capacity(text.len());
        let (mut asked, mut answered) = (0usize, 0usize);
        for glyph in text.chars() {
            if glyph == ' ' {
                art.push(None);
                continue;
            }
            let element = if combo_face {
                crate::elements::Element::Combo(glyph)
            } else {
                crate::elements::Element::Score(glyph)
            };
            if sprites.silenced(element) {
                continue;
            }
            asked += 1;
            match sprites.coloured(element, 0) {
                Some(picture) => {
                    answered += 1;
                    art.push(Some(picture));
                }

                None => continue,
            }
        }

        if asked > 0 && answered == 0 {
            return None;
        }

        let tallest = art
            .iter()
            .flatten()
            .map(|(pixmap, per)| pixmap.height() as f32 / per)
            .fold(0.0f32, f32::max)
            .max(1.0);
        let scale = height / tallest;
        let overlap = if combo_face {
            sprites.ini().combo_overlap
        } else {
            sprites.ini().score_overlap
        };
        let width: f32 = art
            .iter()
            .map(|glyph| match glyph {
                Some((pixmap, per)) => pixmap.width() as f32 / per - overlap,

                None => height / scale / 3.0,
            })
            .sum::<f32>()
            + overlap;
        Some((art, scale, width * scale))
    }

    fn hud_face_height(&self, combo_face: bool) -> Option<f32> {
        let sprites = self.skin.sprites.as_ref()?;
        let tallest = ('0'..='9')
            .filter_map(|digit| {
                let element = if combo_face {
                    crate::elements::Element::Combo(digit)
                } else {
                    crate::elements::Element::Score(digit)
                };
                sprites
                    .coloured(element, 0)
                    .map(|(pixmap, per)| pixmap.height() as f32 / per)
            })
            .fold(0.0f32, f32::max);
        (tallest > 0.0).then_some(tallest)
    }

    pub(super) fn hud_text_width(&self, text: &str, height: f32) -> f32 {
        if let Some((_, _, width)) = self.hud_glyphs(text, height, false) {
            return width;
        }
        self.skin
            .font
            .as_ref()
            .map_or(0.0, |font| font.width(text, height))
    }

    pub(super) fn draw_hud_text(
        &self,
        pixmap: &mut Pixmap,
        text: &str,
        right_x: f32,
        baseline_y: f32,
        height: f32,
        align: Align,
        alpha: f32,
    ) -> bool {
        self.draw_hud_glyphs(
            pixmap, text, right_x, baseline_y, height, align, alpha, None, false, false,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_hud_text_in(
        &self,
        pixmap: &mut Pixmap,
        text: &str,
        right_x: f32,
        baseline_y: f32,
        height: f32,
        align: Align,
        alpha: f32,
        colour: tiny_skia::Color,
    ) -> bool {
        self.draw_hud_glyphs(
            pixmap,
            text,
            right_x,
            baseline_y,
            height,
            align,
            alpha,
            Some(colour),
            false,
            false,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_hud_glyphs(
        &self,
        pixmap: &mut Pixmap,
        text: &str,
        right_x: f32,
        baseline_y: f32,
        height: f32,
        align: Align,
        alpha: f32,
        tint: Option<tiny_skia::Color>,
        combo_face: bool,
        additive: bool,
    ) -> bool {
        let Some((art, scale, width)) = self.hud_glyphs(text, height, combo_face) else {
            return false;
        };
        if art.is_empty() {
            return true;
        }
        let overlap = self.skin.sprites.as_ref().map_or(0.0, |s| {
            if combo_face {
                s.ini().combo_overlap
            } else {
                s.ini().score_overlap
            }
        });
        let mut pen = match align {
            Align::Right => right_x - width,
            Align::Centre => right_x - width / 2.0,
            Align::Left => right_x,
        };
        for glyph in art {
            let Some((art_pixmap, per)) = glyph else {
                pen += height / 3.0;
                continue;
            };
            let each = scale / per;
            let drawn_height = art_pixmap.height() as f32 * each;
            let transform =
                Transform::from_translate(pen, baseline_y - drawn_height).pre_scale(each, each);

            let painted = tint.map(|colour| crate::imported::tinted(art_pixmap, colour));
            pixmap.draw_pixmap(
                0,
                0,
                painted.as_ref().unwrap_or(art_pixmap).as_ref(),
                &PixmapPaint {
                    opacity: alpha.clamp(0.0, 1.0),
                    quality: tiny_skia::FilterQuality::Bilinear,
                    blend_mode: if additive {
                        tiny_skia::BlendMode::Plus
                    } else {
                        tiny_skia::BlendMode::SourceOver
                    },
                },
                transform,
                None,
            );
            pen += (art_pixmap.width() as f32 / per - overlap) * scale;
        }
        true
    }

    fn draw_combo(
        &self,
        pixmap: &mut Pixmap,
        text: &str,
        (x, baseline): (f32, f32),
        size: f32,
        alpha: f32,
        additive: bool,
    ) {
        if alpha <= 0.01 || size <= 0.0 {
            return;
        }
        if self.draw_hud_glyphs(
            pixmap,
            text,
            x,
            baseline,
            size,
            Align::Left,
            alpha,
            None,
            true,
            additive,
        ) {
            return;
        }
        if additive {
            return;
        }
        let Some(font) = &self.skin.font else {
            return;
        };
        font.draw(
            pixmap,
            Label {
                text,
                x,
                y: baseline,
                size,
                colour: with_alpha(self.skin.hud, alpha),
                align: Align::Left,
            },
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_tally(
        &self,
        pixmap: &mut Pixmap,
        text: &str,
        right_edge: f32,
        baseline: f32,
        size: f32,
        colour: tiny_skia::Color,
        alpha: f32,
    ) {
        if alpha <= 0.01 || text.is_empty() {
            return;
        }
        if self.draw_hud_text_in(
            pixmap,
            text,
            right_edge,
            baseline,
            size,
            Align::Right,
            alpha,
            colour,
        ) {
            return;
        }
        let Some(font) = &self.skin.font else {
            return;
        };
        font.draw(
            pixmap,
            Label {
                text,
                x: right_edge,
                y: baseline,
                size,
                colour: with_alpha(colour, alpha),
                align: Align::Right,
            },
        );
    }

    pub(super) fn draw_hud(&self, pixmap: &mut Pixmap, time_ms: f64, layout: &Layout) {
        let (Some(font), Some(judge)) = (&self.skin.font, self.state.judge()) else {
            return;
        };

        let presence = 1.0;
        let score = judge.state_at(time_ms);
        let height = f64::from(layout.height);
        let margin = (height * EDGE_MARGIN) as f32;

        let to_screen = (height / HUD_SPACE) as f32;
        let score_size = self
            .hud_face_height(false)
            .map_or((height * SCORE_SIZE) as f32, |own| {
                own * SCORE_OF_FACE * to_screen
            });
        let accuracy_size = score_size * ACCURACY_OF_SCORE;

        let leads = if self.score_shown(time_ms).is_some() {
            score_size
        } else {
            accuracy_size
        };
        let mut top = self.top_band(layout) + font.digit_height(leads) / 2.0 - leads;
        if let Some(value) = self.score_shown(time_ms) {
            let text = value.to_string();
            let right = layout.width as f32 - margin;
            if !self.draw_hud_text(
                pixmap,
                &text,
                right,
                top + score_size,
                score_size,
                Align::Right,
                1.0,
            ) {
                font.draw(
                    pixmap,
                    Label {
                        text: &text,
                        x: right,
                        y: top + score_size,
                        size: score_size,
                        colour: self.skin.hud,
                        align: Align::Right,
                    },
                );
            }
            top += score_size * 1.15;
        }
        let accuracy = format!("{:.2}%", self.accuracy_shown(time_ms));
        let right = layout.width as f32 - margin;
        if !self.draw_hud_text(
            pixmap,
            &accuracy,
            right,
            top + accuracy_size,
            accuracy_size,
            Align::Right,
            1.0,
        ) {
            font.draw(
                pixmap,
                Label {
                    text: &accuracy,
                    x: right,
                    y: top + accuracy_size,
                    size: accuracy_size,
                    colour: self.skin.hud,
                    align: Align::Right,
                },
            );
        }

        let radius = (height * PROGRESS_RADIUS) as f32;
        let widest = self.hud_text_width("100.00%", accuracy_size);
        self.draw_progress(
            pixmap,
            time_ms,
            right - widest - (height * PROGRESS_GAP) as f32 - radius,
            top + accuracy_size - font.digit_height(accuracy_size) / 2.0,
            radius,
            1.0,
        );

        let combo_face = self
            .hud_face_height(true)
            .map_or(score_size * COMBO_OF_SCORE, |own| {
                own * COMBO_OF_FACE * to_screen
            });
        let bottom = layout.height as f32 - margin;
        let (shown, _) = self.combo_shown(time_ms);

        if let Some((popped, swell, ghost)) = self.combo_ghost(time_ms) {
            self.draw_combo(
                pixmap,
                &format!("{popped}x"),
                (margin, bottom),
                combo_face * swell,
                ghost,
                true,
            );
        }
        self.draw_combo(
            pixmap,
            &format!("{shown}x"),
            (margin, bottom),
            combo_face * self.combo_pop(time_ms),
            1.0,
            false,
        );

        let tally_size = (height * 0.030) as f32;
        let counts = score.counts;
        let tally = [
            (u32::from(counts.count_300), self.skin.verdict_300),
            (u32::from(counts.count_100), self.skin.verdict_100),
            (u32::from(counts.count_50), self.skin.verdict_50),
            (u32::from(counts.count_miss), self.skin.verdict_miss),
        ];
        let right_edge = layout.width as f32 - margin;
        let worn = self.draw_mods(pixmap, right_edge, top + accuracy_size + tally_size * 0.55, height, presence);
        let mut y = top + accuracy_size + tally_size * 1.6 + if worn > 0.0 { worn + tally_size * 0.35 } else { 0.0 };
        for (which, (value, colour)) in tally.into_iter().enumerate() {
            let text = format!("{value}");
            self.draw_tally(pixmap, &text, right_edge, y, tally_size, colour, presence);
            if let Some((before, share)) = self.tally_tick(which, time_ms) {
                let before = format!("{before}");
                let changed = digits_that_turned(&text, &before);
                let left = 1.0 - share;
                self.draw_tally(
                    pixmap,
                    &before[before.len() - changed..],
                    right_edge,
                    y - tally_size * TALLY_TICK_RISE * eased_out(share),
                    tally_size,
                    colour,
                    presence * TALLY_TICK_TRAIL * left * left,
                );
            }
            y += tally_size * 1.25;
        }

        self.draw_health(pixmap, time_ms, layout, presence);

        let spinning = self.spinner_grip(time_ms);
        if spinning < 1.0 {
            self.draw_error_bar(pixmap, time_ms, layout, presence * (1.0 - spinning));
        }
        if spinning > 0.0 {
            self.draw_spin_readout(pixmap, time_ms, layout, presence * spinning);
        }
    }

    pub(super) fn draw_signature(&self, pixmap: &mut Pixmap, time_ms: f64, layout: &Layout) {
        if self.skin.font.is_none() || self.signature.is_none() {
            return;
        }
        let height = f64::from(layout.height);
        let margin = (height * EDGE_MARGIN) as f32;
        let bottom = layout.height as f32 - margin;
        if let Some(mark) = crate::mark::emblem() {
            let kick = if self.kiai.iter().any(|&(from, to)| time_ms >= from && time_ms < to) {
                self.beat_kick(time_ms)
            } else {
                0.0
            };
            let lit = self.keys.struck(time_ms, self.state.playback_rate().max(0.001));
            let high = (height * MARK_SHARE) as f32;
            let scale = high / mark.height() as f32 * (1.0 + MARK_SWELL * kick);
            let (wide, tall) = (mark.width() as f32 * scale, mark.height() as f32 * scale);
            let rest_wide = mark.width() as f32 * high / mark.height() as f32;
            let centre = (layout.width as f32 - margin - rest_wide / 2.0, bottom - high / 2.0);
            pixmap.draw_pixmap(
                0,
                0,
                mark.as_ref(),
                &tiny_skia::PixmapPaint {
                    opacity: MARK_ALPHA + (1.0 - MARK_ALPHA) * lit,
                    quality: tiny_skia::FilterQuality::Bilinear,
                    ..Default::default()
                },
                Transform::from_scale(scale, scale).post_translate(centre.0 - wide / 2.0, centre.1 - tall / 2.0),
                None,
            );
        }
    }

    fn draw_mods(&self, pixmap: &mut Pixmap, right: f32, top: f32, height: f64, presence: f32) -> f32 {
        let (Some(font), Some(signature)) = (&self.skin.font, &self.signature) else {
            return 0.0;
        };
        let high = (height * MODS_SHARE).round().max(8.0) as u32;
        // All workers drawing this replay share the same scaled badges.
        let make_strip = || crate::mods::row_with(&signature.badges, high, &self.skin.mod_icons);
        let (cached_height, cached) = self.mod_strip.get_or_init(|| (high, make_strip()));
        let resized;
        let strip = if *cached_height == high {
            cached.as_ref()
        } else {
            resized = make_strip();
            resized.as_ref()
        };
        if let Some(strip) = strip {
            pixmap.draw_pixmap(
                0,
                0,
                strip.as_ref(),
                &tiny_skia::PixmapPaint {
                    opacity: 0.9 * presence,
                    quality: tiny_skia::FilterQuality::Bilinear,
                    ..Default::default()
                },
                Transform::from_translate(right - strip.width() as f32, top),
                None,
            );
            return strip.height() as f32;
        }
        if signature.mods.is_empty() {
            return 0.0;
        }
        let size = high as f32 * 1.1;
        font.draw(
            pixmap,
            Label {
                text: &signature.mods,
                x: right,
                y: top + size,
                size,
                colour: with_alpha(self.skin.hud, 0.80 * presence),
                align: Align::Right,
            },
        );
        size
    }

    pub(super) fn hud_presence(&self, time_ms: f64) -> f32 {
        break_hud_presence(&self.state.timeline().breaks, time_ms)
    }

    fn top_band(&self, layout: &Layout) -> f32 {
        layout.height as f32 * 0.042
    }

    fn draw_progress(
        &self,
        pixmap: &mut Pixmap,
        time_ms: f64,
        cx: f32,
        cy: f32,
        radius: f32,
        presence: f32,
    ) {
        let (from, to) = self.state.span_ms();
        if to <= from || radius <= 0.5 || presence <= 0.01 {
            return;
        }
        let first = self
            .state
            .timeline()
            .objects
            .first()
            .map_or(from, |object| object.start_ms);

        let (share, colour, widdershins) = if time_ms < first {
            let coming = ((first - time_ms) / (first - from).max(1.0)).clamp(0.0, 1.0) as f32;
            let (r, g, b) = PROGRESS_COMING;
            (coming, tiny_skia::Color::from_rgba8(r, g, b, 255), true)
        } else {
            let along = ((time_ms - first) / (to - first).max(1.0)).clamp(0.0, 1.0) as f32;
            (along, self.skin.hud, false)
        };

        let edge = (radius * PROGRESS_EDGE).max(1.0);
        crate::elements::ring(
            pixmap,
            cx,
            cy,
            radius - edge / 2.0,
            edge,
            self.skin.hud,
            presence,
        );
        pie(
            pixmap,
            cx,
            cy,
            radius * PROGRESS_FILL,
            share,
            with_alpha(colour, PROGRESS_INK * presence),
            widdershins,
        );
        crate::elements::dot(
            pixmap,
            cx,
            cy,
            (radius * PROGRESS_DOT).max(1.0),
            self.skin.hud,
            presence,
        );
    }

    fn draw_health(&self, pixmap: &mut Pixmap, time_ms: f64, layout: &Layout, presence: f32) {
        if self.cannot_die() {
            return;
        }
        let Some(real) = self.state.health_at(time_ms) else {
            return;
        };
        let health = self
            .health_show
            .as_ref()
            .map_or(real, |show| show.shown_at(time_ms));
        if self.draw_skin_health(pixmap, time_ms, health, presence, layout) {
            return;
        }

        let height = f64::from(layout.height);
        let margin = (height * EDGE_MARGIN) as f32;
        let width = layout.width as f32 * OUR_BAR_WIDTH;
        let thickness = (height * 0.018).max(5.0) as f32;
        let y = self.top_band(layout) - thickness / 2.0;
        draw_pill(
            pixmap,
            margin,
            y,
            width,
            thickness,
            with_alpha(self.skin.hud, 0.13 * presence),
        );

        let (colour, alpha) = if health < 0.33 {
            (self.skin.verdict_miss, 0.95)
        } else {
            (self.skin.hud, 0.62)
        };
        draw_pill(
            pixmap,
            margin,
            y,
            width * health,
            thickness,
            with_alpha(colour, alpha * presence),
        );
    }

    fn draw_skin_health(
        &self,
        pixmap: &mut Pixmap,
        time_ms: f64,
        health: f32,
        presence: f32,
        layout: &Layout,
    ) -> bool {
        use crate::elements::{Element, Health};
        let fill = Element::ScoreBarFill;
        let frame = Element::ScoreBarBackground;

        if ![fill, frame]
            .iter()
            .any(|&piece| self.skin_speaks_for(piece))
        {
            return false;
        }
        let Some(sprites) = &self.skin.sprites else {
            return false;
        };
        let alpha = presence.clamp(0.0, 1.0);
        let health = health.clamp(0.0, 1.0);
        let new_style = self.skin_speaks_for(Element::ScoreBarMarker);
        let rise = self.skin_pixels(layout, BAR_RISE) * (1.0 - alpha);
        let tint = new_style.then(|| super::health::tint_for(health));

        self.blit_bar(
            pixmap,
            frame,
            (0.0, -rise),
            self.bar_share(frame),
            (alpha, None),
            time_ms,
            layout,
        );

        let (fill_x, fill_y) = if new_style {
            NEW_FILL_OFFSET
        } else {
            FILL_OFFSET
        };
        let at = (
            self.skin_pixels(layout, fill_x),
            self.skin_pixels(layout, fill_y),
        );
        self.blit_bar(
            pixmap,
            fill,
            (at.0, at.1 - rise),
            health,
            (alpha, tint),
            time_ms,
            layout,
        );

        let Some(shape) = sprites.get(fill) else {
            return true;
        };
        let centre = (
            at.0 + self.skin_pixels(layout, shape.width()) * health,
            self.skin_pixels(layout, if new_style { NEW_MARK_Y } else { FILL_OFFSET.1 }),
        );
        let (mark, additive) = if new_style {
            (Element::ScoreBarMarker, health >= 0.5)
        } else {
            (Element::ScoreBarMark(Health::of(health)), false)
        };
        let show = self.health_show.as_ref();
        let bulge = show.map_or(1.0, |show| show.marker_scale(time_ms))
            * (1.0 + (BAR_HIDDEN_SCALE - 1.0) * (1.0 - alpha));
        if !(new_style && health < 0.2) && self.skin_speaks_for(mark) {
            self.blit_mark(pixmap, mark, centre, bulge, (alpha, tint, additive), layout);
        }

        if let Some(share) = show.and_then(|show| show.burst_at(time_ms)) {
            let base = if new_style {
                Element::ScoreBarMarker
            } else {
                Element::ScoreBarMark(Health::Fine)
            };
            let (grow, from) = if additive { (2.0, 0.5) } else { (1.6, 1.0) };
            let out = eased_out(share);
            self.blit_mark(
                pixmap,
                base,
                centre,
                1.0 + (grow - 1.0) * out,
                (alpha * from * (1.0 - out), None, additive),
                layout,
            );
        }
        true
    }

    fn bar_share(&self, element: crate::elements::Element) -> f32 {
        let Some(sprites) = &self.skin.sprites else {
            return 1.0;
        };
        let Some((art, _)) = sprites.coloured(element, 0) else {
            return 1.0;
        };
        let (wide, tall) = (art.width(), art.height());
        let opaque = |x: u32| {
            (0..tall).step_by(3).any(|y| {
                art.pixels()
                    .get((y * wide + x) as usize)
                    .is_some_and(|p| p.alpha() > 20)
            })
        };
        let least = (wide / 20).max(8);
        let (mut run, mut last) = (0u32, 0u32);
        for x in 0..wide {
            if opaque(x) {
                if run >= least && last > 0 {
                    return last as f32 / wide as f32;
                }
                run = 0;
                last = x + 1;
            } else {
                run += 1;
            }
        }
        1.0
    }

    #[allow(clippy::too_many_arguments)]
    fn blit_bar(
        &self,
        pixmap: &mut Pixmap,
        element: crate::elements::Element,
        (x, y): (f32, f32),
        share: f32,
        (alpha, tint): (f32, Option<tiny_skia::Color>),
        time_ms: f64,
        layout: &Layout,
    ) {
        let Some(sprites) = &self.skin.sprites else {
            return;
        };
        let count = sprites.frame_count(element);
        let picture = if count > 1 {
            let framerate = sprites.ini().animation_framerate;
            let delay = if framerate > 0.0 {
                1000.0 / f64::from(framerate)
            } else {
                1000.0 / count as f64
            };
            let clock = time_ms.max(0.0) / self.state.playback_rate().max(0.01);
            sprites.frame(element, (clock / delay) as usize)
        } else {
            sprites.coloured(element, 0)
        };
        let Some((art, per)) = picture else {
            return;
        };
        let share = share.clamp(0.0, 1.0);
        if share <= 0.0 || alpha <= 0.0 {
            return;
        }

        let scale = layout.height as f32 / 768.0 / per;
        let full = (art.width() as f32 * scale, art.height() as f32 * scale);
        let tallest = if element == crate::elements::Element::ScoreBarFill {
            self.skin_pixels(layout, BAR_TALLEST)
        } else {
            full.1
        };
        let visible = (full.0 * share).ceil().max(1.0) as u32;
        let Some(mut strip) = Pixmap::new(visible, full.1.min(tallest).ceil().max(1.0) as u32) else {
            return;
        };
        strip.draw_pixmap(
            0,
            0,
            art.as_ref(),
            &PixmapPaint {
                quality: tiny_skia::FilterQuality::Bilinear,
                ..Default::default()
            },
            Transform::from_scale(scale, scale),
            None,
        );
        let strip = match tint {
            Some(colour) => crate::imported::tinted(&strip, colour),
            None => strip,
        };
        pixmap.draw_pixmap(
            x as i32,
            y as i32,
            strip.as_ref(),
            &PixmapPaint {
                opacity: alpha,
                ..Default::default()
            },
            Transform::identity(),
            None,
        );
    }

    fn blit_mark(
        &self,
        pixmap: &mut Pixmap,
        element: crate::elements::Element,
        (x, y): (f32, f32),
        size: f32,
        (alpha, tint, additive): (f32, Option<tiny_skia::Color>, bool),
        layout: &Layout,
    ) {
        let Some(sprites) = &self.skin.sprites else {
            return;
        };
        let Some((art, per)) = sprites.coloured(element, 0) else {
            return;
        };
        if alpha <= 0.0 || size <= 0.0 {
            return;
        }
        let painted = tint.map(|colour| crate::imported::tinted(art, colour));
        let art = painted.as_ref().unwrap_or(art);
        let scale = layout.height as f32 / 768.0 / per * size;
        let (w, h) = (art.width() as f32 * scale, art.height() as f32 * scale);
        pixmap.draw_pixmap(
            0,
            0,
            art.as_ref(),
            &PixmapPaint {
                opacity: alpha.clamp(0.0, 1.0),
                quality: tiny_skia::FilterQuality::Bilinear,
                blend_mode: if additive {
                    tiny_skia::BlendMode::Plus
                } else {
                    tiny_skia::BlendMode::SourceOver
                },
            },
            Transform::from_translate(x - w / 2.0, y - h / 2.0).pre_scale(scale, scale),
            None,
        );
    }

    fn spinner_grip(&self, time_ms: f64) -> f32 {
        let mut grip: f32 = 0.0;
        for object in &self.state.timeline().objects {
            if !object.is_spinner() {
                continue;
            }

            let opening = ((time_ms - (object.start_ms - SPIN_SWAP_MS)) / SPIN_SWAP_MS) as f32;
            let closing = (((object.end_ms + SPIN_SWAP_MS) - time_ms) / SPIN_SWAP_MS) as f32;
            grip = grip.max(opening.clamp(0.0, 1.0).min(closing.clamp(0.0, 1.0)));
        }
        grip
    }

    fn draw_spin_readout(&self, pixmap: &mut Pixmap, time_ms: f64, layout: &Layout, presence: f32) {
        if self
            .skin
            .sprites
            .as_ref()
            .is_some_and(|s| s.silenced(crate::elements::Element::SpinnerRpm))
        {
            return;
        }
        let Some(font) = self.skin.font.as_ref() else {
            return;
        };

        let Some(object) = self
            .state
            .timeline()
            .objects
            .iter()
            .filter(|object| object.is_spinner())
            .min_by(|a, b| {
                let near = |o: &TimedObject| {
                    if time_ms < o.start_ms {
                        o.start_ms - time_ms
                    } else if time_ms > o.end_ms {
                        time_ms - o.end_ms
                    } else {
                        0.0
                    }
                };
                near(a).total_cmp(&near(b))
            })
        else {
            return;
        };
        let rpm = dossier_sim::spinner_rpm(
            self.state.cursor_track(),
            object.start_ms,
            time_ms.clamp(object.start_ms, object.end_ms),
            self.spins_by_itself(),
        );
        let height = f64::from(layout.height);
        let size = (height * SPIN_READOUT_SIZE) as f32;
        let baseline = (height * 0.962) as f32;
        let figure = format!("{rpm:.0}");

        if self.skin_speaks_for(crate::elements::Element::SpinnerRpm) {
            let sprite = self
                .skin
                .sprites
                .as_ref()
                .and_then(|s| s.coloured(crate::elements::Element::SpinnerRpm, 0));
            if let Some((art, per)) = sprite {
                let rise = f64::from(1.0 - presence.clamp(0.0, 1.0)) * SPIN_RPM_RISE;
                let scale = (layout.scale() * SPIN_SPRITE) as f32 / per;
                let (left, top) = layout.map(spin_place(SPIN_RPM_X, SPIN_RPM_Y + rise));

                pixmap.draw_pixmap(
                    0,
                    0,
                    art.as_ref(),
                    &PixmapPaint {
                        opacity: presence.clamp(0.0, 1.0),
                        quality: tiny_skia::FilterQuality::Bilinear,
                        ..Default::default()
                    },
                    Transform::from_translate(left, top).pre_scale(scale, scale),
                    None,
                );

                let glyph = self
                    .hud_face_height(false)
                    .map_or(SPIN_SPM_GLYPH, f64::from);
                let tall =
                    (layout.scale() * SPIN_SPRITE * SPIN_SPM_FACE * glyph) as f32;
                let (right, atop) = layout.map(spin_place(SPIN_SPM_X, SPIN_SPM_Y + rise));
                if !self.draw_hud_text(
                    pixmap,
                    &figure,
                    right,
                    atop + tall,
                    tall,
                    Align::Right,
                    presence,
                ) {
                    font.draw(
                        pixmap,
                        Label {
                            text: &figure,
                            x: right,
                            y: atop + tall,
                            size: tall,
                            colour: with_alpha(self.skin.spinner, presence),
                            align: Align::Right,
                        },
                    );
                }
                return;
            }
        }

        font.draw(
            pixmap,
            Label {
                text: &format!("RPM: {rpm:.0}"),
                x: layout.width as f32 * 0.5,
                y: baseline,
                size,
                colour: with_alpha(self.skin.spinner, presence),
                align: Align::Centre,
            },
        );
    }

    fn draw_error_bar(&self, pixmap: &mut Pixmap, time_ms: f64, layout: &Layout, presence: f32) {
        if !self.skin.error_bar {
            return;
        }
        let Some(judge) = self.state.judge() else {
            return;
        };
        let difficulty = self.state.difficulty();
        let (w300, w100, w50) = (
            difficulty.hit_window_300(),
            difficulty.hit_window_100(),
            difficulty.hit_window_50(),
        );
        if w50 <= 0.0 {
            return;
        }

        let scale = self.skin.meter_scale;
        let height = f64::from(layout.height);
        let per_ms = (height * ERROR_BAR_PX_PER_MS) as f32 * scale;
        let half = |window: f64| window as f32 * per_ms;
        let centre_x = layout.width as f32 * 0.5;
        let band = (height * 0.0045).max(2.0) as f32 * scale;
        let y = (height * 0.965) as f32 - band * 0.5;
        let colour = |hex: u32, alpha: f32| {
            with_alpha(
                Color::from_rgba8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255),
                alpha * presence,
            )
        };

        for (window, hex) in [(w50, ERROR_BAR_50), (w100, ERROR_BAR_100), (w300, ERROR_BAR_300)] {
            let w = half(window);
            draw_bar(pixmap, centre_x - w, y, w * 2.0, band, colour(hex, 0.85));
        }

        let errors: Vec<(f64, f64)> = judge.errors_ms().filter(|&(at, _)| at <= time_ms).collect();
        let mark_w = (height * 0.0025).max(1.0) as f32 * scale;
        for &(at, error) in errors.iter().rev().take_while(|(at, _)| time_ms - at < ERROR_BAR_MARK_MS) {
            let age = ((time_ms - at) / ERROR_BAR_MARK_MS) as f32;
            let offset = (error.clamp(-w50, w50) as f32) * per_ms;
            let hex = if error.abs() < w300 {
                ERROR_BAR_300
            } else if error.abs() < w100 {
                ERROR_BAR_100
            } else {
                ERROR_BAR_50
            };
            draw_bar(
                pixmap,
                centre_x + offset - mark_w * 0.5,
                y - band * 1.5,
                mark_w,
                band * 4.0,
                colour(hex, 0.75 * (1.0 - age)),
            );
        }

        draw_bar(
            pixmap,
            centre_x - mark_w * 0.5,
            y - band * 2.5,
            mark_w,
            band * 6.0,
            colour(0xffffff, 0.9),
        );

        if !errors.is_empty() {
            let mean = |upto: usize| {
                let shown = &errors[upto.saturating_sub(ERROR_BAR_AVERAGED)..upto];
                shown.iter().map(|(_, error)| *error).sum::<f64>() / shown.len().max(1) as f64
            };
            let last = errors.len();
            let now = mean(last);
            let was = if last > 1 { mean(last - 1) } else { 0.0 };
            let since = ((time_ms - errors[last - 1].0) / ERROR_BAR_ARROW_MS).clamp(0.0, 1.0);
            let eased = 1.0 - (1.0 - since).powi(5);
            let at = centre_x + ((was + (now - was) * eased).clamp(-w50, w50) as f32) * per_ms;
            let tip = y - band * 3.0;
            let side = band * 1.6;
            triangle(
                pixmap,
                [(at, tip), (at - side, tip - side * 1.3), (at + side, tip - side * 1.3)],
                colour(0xffffff, 0.9),
            );
        }

        if let Some(rate) = judge
            .unstable_rate(time_ms)
            .filter(|_| self.skin.unstable_rate)
        {
            let size = (height * ERROR_BAR_UR_SIZE) as f32 * scale;
            let baseline = y - band * 5.5 - size * ERROR_BAR_UR_GAP;

            let text = format!("{rate:.0}");

            if let Some(font) = self.skin.font.as_ref() {
                font.draw(
                    pixmap,
                    Label {
                        text: &text,
                        x: centre_x,
                        y: baseline,
                        size,
                        colour: with_alpha(self.skin.hud, 0.75 * presence),
                        align: Align::Centre,
                    },
                );
            }
        }
    }
}

pub(crate) fn break_hud_presence(breaks: &[(f64, f64)], time_ms: f64) -> f32 {
    let mut presence = 1.0f32;
    for &(from, to) in breaks {
        if to <= from || time_ms < from || time_ms > to {
            continue;
        }
        let fade = BREAK_HUD_FADE_MS.min((to - from) * 0.5);
        if fade <= 0.0 {
            return 0.0;
        }
        let into = ((time_ms - from) / fade).clamp(0.0, 1.0) as f32;
        let out_of = ((to - time_ms) / fade).clamp(0.0, 1.0) as f32;
        presence = presence.min(1.0 - into.min(out_of));
    }
    presence
}

fn digits_that_turned(now: &str, was: &str) -> usize {
    if now.len() != was.len() {
        return was.len();
    }
    now.bytes()
        .rev()
        .zip(was.bytes().rev())
        .take_while(|(one, other)| one != other)
        .count()
}

#[cfg(test)]
mod tests {
    use super::digits_that_turned;

    #[test]
    fn only_the_digits_that_moved_are_left_behind() {
        assert_eq!(digits_that_turned("429", "428"), 1);
        assert_eq!(digits_that_turned("260", "259"), 2);
        assert_eq!(digits_that_turned("200", "199"), 3);
        assert_eq!(digits_that_turned("10", "9"), 1);
        assert_eq!(digits_that_turned("7", "7"), 0);
    }
}
