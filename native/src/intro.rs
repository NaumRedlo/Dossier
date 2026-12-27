use std::time::{Duration, Instant};

use iced::widget::canvas::{self, Canvas, Frame, Geometry, Path, Stroke};
use iced::widget::{column, container, image, mouse_area, opaque, row, stack, text, Space};
use iced::{mouse, Background, Color, Element, Length, Point, Rectangle, Renderer, Size, Theme};

use crate::{theme, ui};

pub const DARK: f32 = 0.25;
pub const LOGO_IN: f32 = 0.8;
pub const SPIN_AFTER: f32 = 0.7;
pub const SPIN_IN: f32 = 0.5;
pub const LEAST: Duration = Duration::from_millis(1800);
pub const FIRST_RUN_LEAST: Duration = Duration::from_millis(4800);
pub const BACKGROUND_AFTER: Duration = Duration::from_secs(10);
pub const OUT: f32 = 0.7;
pub const LOGO: f32 = 2.2;
pub const SPINNER: f32 = 44.0;
pub const SPINNER_GAP: f32 = 48.0;
const ACTION_GAP: f32 = 24.0;
const ACTION_HEIGHT: f32 = theme::CONTROL_HEIGHT - 2.0;
const TRAIL: usize = 28;
const WORD_BOX_WIDTH: f32 = 172.0;
const HERO_MULTIPLIER: f32 = 1.72;

#[derive(Debug, Clone, Copy)]
pub struct Intro {
    pub born: Instant,
    pub now: Instant,
    pub leaving: Option<Instant>,
    pub cinematic: bool,
}

fn eased(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    1.0 - (1.0 - k).powi(3)
}

fn smooth(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

fn ease_in_out(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    if k < 0.5 { 4.0 * k * k * k } else { 1.0 - (-2.0 * k + 2.0).powi(3) * 0.5 }
}

fn eased_quint(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    1.0 - (1.0 - k).powi(5)
}

impl Intro {
    pub fn new(now: Instant) -> Intro {
        Intro { born: now, now, leaving: None, cinematic: false }
    }

    pub fn first_run(now: Instant) -> Intro {
        Intro { born: now, now, leaving: None, cinematic: true }
    }

    fn age(&self) -> f32 {
        self.now.saturating_duration_since(self.born).as_secs_f32()
    }

    fn out(&self) -> f32 {
        self.leaving.map_or(0.0, |at| (self.now.saturating_duration_since(at).as_secs_f32() / OUT).clamp(0.0, 1.0))
    }

    fn keep(&self) -> f32 {
        1.0 - eased(self.out() * 1.6)
    }

    pub fn logo(&self) -> f32 {
        eased((self.age() - DARK) / LOGO_IN) * self.keep()
    }

    pub fn spinner(&self) -> f32 {
        eased((self.age() - DARK - SPIN_AFTER) / SPIN_IN) * (1.0 - eased(self.out() * 2.0))
    }

    pub fn trace(&self) -> f32 {
        ease_in_out((self.age() - 0.25) / 1.50)
    }

    pub fn outline(&self) -> f32 {
        let t = self.age();
        let enter = eased((t - 0.25) / 0.16);
        let handoff = 1.0 - smooth((t - 1.95) / 0.85);
        enter * handoff * self.keep()
    }

    pub fn fill(&self) -> f32 {
        smooth((self.age() - 1.65) / 1.10) * self.keep()
    }

    pub fn shrink(&self) -> f32 {
        eased_quint((self.age() - 2.85) / 1.10)
    }

    pub fn divider(&self) -> f32 {
        eased((self.age() - 2.95) / 0.52) * self.keep()
    }

    pub fn word_slide(&self) -> f32 {
        eased_quint((self.age() - 3.00) / 1.00)
    }

    pub fn word_alpha(&self) -> f32 {
        eased((self.age() - 3.12) / 0.62) * self.keep()
    }

    pub fn veil(&self) -> f32 {
        1.0 - eased(((self.out() - 0.3) / 0.7).max(0.0))
    }

    pub fn may_leave(&self, ready: bool) -> bool {
        let age = self.now.saturating_duration_since(self.born);
        let least = if self.cinematic { FIRST_RUN_LEAST } else { LEAST };
        self.leaving.is_none() && ready && age >= least
    }

    pub fn can_background(&self) -> bool {
        self.leaving.is_none() && self.now.saturating_duration_since(self.born) >= BACKGROUND_AFTER
    }

    pub fn done(&self) -> bool {
        self.out() >= 1.0
    }

    pub fn view<'a, Message: Clone + 'a>(&self, swallow: Message, background: Option<(String, Message)>) -> Element<'a, Message> {
        if self.cinematic {
            return self.view_cinematic(swallow);
        }
        let veil = self.veil();
        let logo = self.logo();
        let spin = self.spinner();
        let ground = container(Space::new().width(Length::Fill).height(Length::Fill)).style(move |_| container::Style {
            background: Some(Background::Color(Color { a: veil, ..theme::ground() })),
            ..container::Style::default()
        });
        let mark = ui::fading(logo, || ui::brand_scaled(LOGO));
        let turning = Canvas::new(Spinner { seconds: self.age(), alpha: spin }).width(SPINNER).height(SPINNER);
        // Balance the reserved button slot so the logo and spinner stay put after 10 s.
        let action: Element<'a, Message> = match background {
            Some((label, msg)) => ui::quiet(label, Some(msg)),
            None => Space::new().height(ACTION_HEIGHT).into(),
        };
        let middle = column![
            Space::new().height(ACTION_GAP + ACTION_HEIGHT),
            mark,
            Space::new().height(SPINNER_GAP),
            turning,
            Space::new().height(ACTION_GAP),
            action,
        ].align_x(iced::Center);
        let middle = container(middle).center(Length::Fill);
        let layers = stack![ground, middle].width(Length::Fill).height(Length::Fill);
        if veil > 0.5 {
            opaque(mouse_area(layers).on_press(swallow).interaction(mouse::Interaction::Idle))
        } else {
            layers.into()
        }
    }

    fn view_cinematic<'a, Message: Clone + 'a>(&self, swallow: Message) -> Element<'a, Message> {
        let veil = self.veil();
        let trace = self.trace();
        let outline = self.outline();
        let fill = self.fill();
        let shrink = self.shrink();
        let divider_k = self.divider();
        let slide = self.word_slide();
        let word_alpha = self.word_alpha();
        let gap = 14.0 * LOGO;
        let final_emblem = ui::EMBLEM * LOGO;
        let hero_mult = HERO_MULTIPLIER - (HERO_MULTIPLIER - 1.0) * shrink;
        let emblem_side = final_emblem * hero_mult;
        let reveal_full = gap + 1.5 + gap + WORD_BOX_WIDTH;
        let divider_h = 22.0 * LOGO * divider_k;

        let ground = container(Space::new().width(Length::Fill).height(Length::Fill)).style(move |_| container::Style {
            background: Some(Background::Color(Color { a: veil, ..theme::ground() })),
            ..container::Style::default()
        });

        let emblem = Canvas::new(LogoReveal { trace, outline, fill })
            .width(emblem_side)
            .height(emblem_side);

        let word_panel = container(
            row![
                Space::new().width(gap),
                container(Space::new().width(1.5).height(divider_h.max(0.0))).style(move |t| {
                    let mut style = theme::rule_high(t);
                    style.background = Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.24 * divider_k)));
                    style
                }),
                Space::new().width(gap),
                container(
                    text("Dossier")
                        .font(theme::SANS_SEMI)
                        .size(20.0 * LOGO)
                        .wrapping(text::Wrapping::None)
                        .color(Color { a: word_alpha, ..theme::live(theme::INK) })
                )
                .width(WORD_BOX_WIDTH)
                .align_x(iced::alignment::Horizontal::Left)
                .align_y(iced::Center),
            ]
            .align_y(iced::Center),
        )
        .width(reveal_full)
        .height(final_emblem)
        .align_x(iced::alignment::Horizontal::Left)
        .align_y(iced::Center);

        let revealed = container(word_panel)
            .width((reveal_full * slide).max(0.0))
            .height(final_emblem)
            .align_x(iced::alignment::Horizontal::Right)
            .align_y(iced::Center)
            .clip(true);

        let lockup = row![emblem, revealed].align_y(iced::Center);
        let stage = container(lockup).center(Length::Fill);
        let layers = stack![ground, stage].width(Length::Fill).height(Length::Fill);
        if veil > 0.5 {
            opaque(mouse_area(layers).on_press(swallow).interaction(mouse::Interaction::Idle))
        } else {
            layers.into()
        }
    }
}

struct LogoReveal {
    trace: f32,
    outline: f32,
    fill: f32,
}

impl<Message> canvas::Program<Message> for LogoReveal {
    type State = ();

    fn draw(&self, _: &(), renderer: &Renderer, _: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let side = bounds.width.min(bounds.height);
        let wt = theme::winter_t();

        let place = |fraction: f32| {
            let drawn = side * fraction;
            let corner = Point::new((bounds.width - drawn) * 0.5, (bounds.height - drawn) * 0.5);
            Rectangle::new(corner, Size::new(drawn, drawn))
        };

        if self.fill > 0.002 {
            if wt < 0.999 {
                frame.draw_image(place(0.86), canvas::Image::new(ui::letter_red()).filter_method(image::FilterMethod::Linear).opacity(self.fill * (1.0 - wt)));
            }
            if wt > 0.001 {
                frame.draw_image(place(0.92), canvas::Image::new(ui::letter_winter()).filter_method(image::FilterMethod::Linear).opacity(self.fill * wt));
            }
        }

        if self.outline > 0.002 && self.trace > 0.001 {
            let rect = place(0.86 + 0.06 * wt);
            let red_line = theme::mix_color(theme::ACCENT, Color::WHITE, 0.14);
            let winter_line = theme::mix_color(Color::from_rgb8(0x52, 0xe0, 0xdb), Color::WHITE, 0.28);
            let base = theme::mix_color(red_line, winter_line, wt);
            let colour = Color { a: self.outline, ..base };
            let width = (side * 0.016).clamp(1.6, 2.8);
            let stroke = Stroke::default()
                .with_width(width)
                .with_line_cap(canvas::LineCap::Round)
                .with_line_join(canvas::LineJoin::Round)
                .with_color(colour);
            let map = |p: (f32, f32)| Point::new(rect.x + p.0 * rect.width, rect.y + p.1 * rect.height);
            let closed = self.trace >= 0.999;
            for contour in ui::letter_contours() {
                let pts = &contour.points;
                if pts.len() < 2 || contour.perimeter <= 1e-6 {
                    continue;
                }
                let path = Path::new(|b| {
                    b.move_to(map(pts[0]));
                    if closed {
                        for &p in &pts[1..] {
                            b.line_to(map(p));
                        }
                        b.close();
                    } else {
                        let target = self.trace * contour.perimeter;
                        for k in 0..pts.len() {
                            let start_d = contour.lengths[k];
                            let end_d = contour.lengths[k + 1];
                            let next = pts[(k + 1) % pts.len()];
                            if end_d <= target {
                                b.line_to(map(next));
                            } else {
                                let seg = (end_d - start_d).max(1e-6);
                                let u = ((target - start_d) / seg).clamp(0.0, 1.0);
                                let a = pts[k];
                                b.line_to(map((a.0 + (next.0 - a.0) * u, a.1 + (next.1 - a.1) * u)));
                                break;
                            }
                        }
                    }
                });
                frame.stroke(&path, stroke);
            }
        }

        vec![frame.into_geometry()]
    }
}

pub struct Spinner {
    pub seconds: f32,
    pub alpha: f32,
}

impl<Message> canvas::Program<Message> for Spinner {
    type State = ();

    fn draw(&self, _: &(), renderer: &Renderer, _: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        vec![arc(renderer, bounds, self.seconds, self.alpha, 3.0)]
    }
}

pub fn arc(renderer: &Renderer, bounds: Rectangle, seconds: f32, alpha: f32, width: f32) -> Geometry {
    arc_colored(renderer, bounds, seconds, alpha, width, theme::accent())
}

pub fn arc_colored(renderer: &Renderer, bounds: Rectangle, seconds: f32, alpha: f32, width: f32, color: Color) -> Geometry {
    let mut frame = Frame::new(renderer, bounds.size());
    if alpha <= 0.001 {
        return frame.into_geometry();
    }
    let centre = Point::new(bounds.width / 2.0, bounds.height / 2.0);
    let radius = bounds.width.min(bounds.height) / 2.0 - width;
    let tau = std::f32::consts::TAU;
    let turn = seconds * tau * 0.85;
    let sweep = tau * (0.22 + 0.42 * (0.5 - 0.5 * (seconds * std::f32::consts::PI * 0.9).cos()));
    for piece in 0..TRAIL {
        let from = piece as f32 / TRAIL as f32;
        let to = (piece + 1) as f32 / TRAIL as f32;
        let start = turn - sweep * (1.0 - from);
        let end = turn - sweep * (1.0 - to);
        let path = Path::new(|path| {
            path.arc(canvas::path::Arc { center: centre, radius, start_angle: iced::Radians(start), end_angle: iced::Radians(end) });
        });
        let shade = to.powf(1.6);
        let cap = if piece + 1 == TRAIL { canvas::LineCap::Round } else { canvas::LineCap::Butt };
        frame.stroke(&path, Stroke::default().with_width(width).with_line_cap(cap).with_color(Color { a: shade * alpha, ..color }));
    }
    frame.into_geometry()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_intro_starts_dark_shows_the_logo_then_the_circle_and_waits_for_the_library() {
        let born = Instant::now();
        let at = |seconds: f32| Intro { born, now: born + Duration::from_secs_f32(seconds), leaving: None, cinematic: false };
        assert_eq!(at(0.0).logo(), 0.0);
        assert_eq!(at(0.0).veil(), 1.0);
        assert!(at(0.6).logo() > 0.0 && at(0.6).spinner() == 0.0, "the logo comes before the circle");
        assert!(at(1.6).spinner() > 0.9);
        assert!(!at(1.0).may_leave(true), "too early even when ready");
        assert!(!at(3.0).may_leave(false), "waits for the library");
        assert!(at(3.0).may_leave(true));
        assert!(!at(9.9).can_background());
        assert!(at(10.).can_background());
        assert!(!at(10.5).may_leave(false));
        let leaving = |seconds: f32| Intro { born, now: born + Duration::from_secs_f32(3.0 + seconds), leaving: Some(born + Duration::from_secs(3)), cinematic: false };
        assert!(leaving(0.2).veil() > 0.99, "the logo leaves before the dark lifts");
        assert!(leaving(0.4).logo() < 0.1);
        assert!(!leaving(0.5).done());
        assert!(leaving(0.7).done() && leaving(0.7).veil() == 0.0);
    }

    #[test]
    fn first_run_intro_choreographs_trace_fill_and_wordmark_in_order() {
        let born = Instant::now();
        let at = |seconds: f32| Intro { born, now: born + Duration::from_secs_f32(seconds), leaving: None, cinematic: true };
        assert_eq!(at(0.0).trace(), 0.0);
        assert_eq!(at(0.0).outline(), 0.0);
        assert_eq!(at(0.0).fill(), 0.0);
        assert_eq!(at(0.0).word_slide(), 0.0);
        assert!(at(1.00).trace() > 0.4 && at(1.00).trace() < 0.6 && at(1.00).outline() > 0.9 && at(1.00).fill() == 0.0, "all segments trace before the fill");
        assert!(at(2.20).trace() == 1.0 && at(2.20).fill() > 0.4 && at(2.20).shrink() == 0.0 && at(2.20).word_slide() == 0.0, "the closed emblem fills before shrinking and sliding");
        assert!(at(3.40).fill() > 0.99 && at(3.40).shrink() > 0.3 && at(3.40).word_slide() > 0.2 && at(3.40).word_slide() < 0.99);
        assert!(at(4.20).word_slide() > 0.98 && !at(4.20).may_leave(true), "holds calmly on the assembled lockup");
        assert!(at(4.90).may_leave(true));
        let leaving = |seconds: f32| Intro { born, now: born + Duration::from_secs_f32(4.9 + seconds), leaving: Some(born + Duration::from_secs_f32(4.9)), cinematic: true };
        assert!(leaving(0.2).veil() > 0.99, "the lockup begins leaving before the dark veil lifts");
        assert!(leaving(0.4).word_alpha() < 0.1 && leaving(0.4).fill() < 0.1);
        assert!(leaving(0.75).done() && leaving(0.75).veil() == 0.0);
    }

    #[test]
    fn letter_contours_extract_all_eight_closed_segments_with_distinct_starts() {
        let contours = ui::letter_contours();
        assert_eq!(contours.len(), 8);
        for c in contours {
            assert!(c.points.len() >= 4);
            assert_eq!(c.lengths.len(), c.points.len() + 1);
            assert!(c.perimeter > 0.1);
        }
    }
}
