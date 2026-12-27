use std::borrow::Cow;

use iced::advanced::{layout, renderer, widget::{tree, Tree}, Clipboard, Layout, Shell, Widget};

use iced::widget::canvas::{self, Canvas, Frame, Geometry, Path, Stroke};
use crate::button::{self, button};
use iced::widget::{column, container, mouse_area, row, stack, text, Space};
use iced::{mouse, Background, Border, Color, Element, Length, Padding, Point, Rectangle, Renderer, Shadow, Theme, Vector};

use crate::chronicle::{self, card as slab};
use crate::community::{wire, Board, Person, Rarity, Title};
use crate::community_screen::{self as screen, Ground, Message};
use crate::glyphs::{glyph, Icon};
use crate::lanes::{self, Lane};
use crate::theme::{self, ACCENT, FAINT, INK, MUTED};
use crate::ui;

const DAY: i64 = 86_400;
const CORAL: Color = theme::ACCENT_LIGHT;
const AMBER: Color = Color::from_rgb(0.918, 0.651, 0.306);
const ROW_HIGH: f32 = 60.0;
const ROW_ROOMY: f32 = 620.0;
const ROW_MOD: f32 = 18.0;
const THUMB_WIDE: f32 = 68.0;
const THUMB_HIGH: f32 = 38.0;
const GREEN: Color = theme::HIT_100;
const LEFT: f32 = 300.0;
const RIGHT: f32 = 296.0;
const SIDE_MOST: f32 = 380.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Metric {
    #[default]
    Pp,
    Rank,
    CountryRank,
    Accuracy,
    Plays,
    Hours,
}

impl Metric {
    pub const ALL: [Metric; 6] = [Metric::Pp, Metric::Rank, Metric::CountryRank, Metric::Accuracy, Metric::Plays, Metric::Hours];

    fn is_rank(self) -> bool { matches!(self, Self::Rank | Self::CountryRank) }

    fn key(self) -> &'static str {
        match self {
            Metric::Pp => "board-pp",
            Metric::Rank => "metric-world",
            Metric::CountryRank => "metric-country",
            Metric::Accuracy => "board-accuracy",
            Metric::Plays => "board-plays",
            Metric::Hours => "board-hours",
        }
    }
}

const RANK_LEAP: f64 = 10.0;

struct Series {
    points: Vec<(i64, f64)>,
    lower_better: bool,
}

fn merge_country_rank_points(server: Vec<(i64, f64)>, samples: &[(i64, f64)], since: i64, now: i64) -> Vec<(i64, f64)> {
    let mut by_day: std::collections::BTreeMap<i64, (i64, f64)> = samples
        .iter()
        .copied()
        .filter(|(at, rank)| *at >= since && *at <= now && rank.is_finite() && *rank > 0.0)
        .map(|(at, rank)| (at.div_euclid(DAY), (at, rank)))
        .collect();
    for (at, rank) in server {
        by_day.insert(at.div_euclid(DAY), (at, rank));
    }
    by_day.into_values().collect()
}

fn series(ground: &Ground<'_>, whose: &Whose<'_>, metric: Metric, span: u32) -> Series {
    let card = &whose.card;
    let now = ground.now_unix;
    let since = now - i64::from(span) * DAY;
    if metric.is_rank() {
        let history = if metric == Metric::Rank { &card.rank_history } else { &card.country_rank_history };
        let count = history.len() as i64;
        let mut points: Vec<_> = history.iter().enumerate().map(|(at, value)| (now - (count - 1 - at as i64) * DAY, *value)).filter(|(at, value)| *at >= since && value.is_finite() && *value > 0.0).collect();
        let from_history = !points.is_empty();
        if !from_history {
            let weeks = whose.me.map(|me| me.history.as_slice()).unwrap_or_default();
            points = weeks
                .iter()
                .filter(|week| week.at >= since && week.at <= now)
                .filter_map(|week| {
                    let rank = if metric == Metric::Rank { week.rank } else { week.country_rank };
                    (rank > 0).then(|| (week.at, f64::from(rank)))
                })
                .collect();
            let rank = whose.current(metric);
            if metric == Metric::Rank && rank.is_finite() && rank > 0.0 && !points.is_empty() {
                if points.last().is_some_and(|(at, _)| at.div_euclid(DAY) == now.div_euclid(DAY)) { points.pop(); }
                points.push((now, rank));
            }
        }
        if metric == Metric::CountryRank {
            if !from_history && !card.country_rank_samples.is_empty() {
                points = merge_country_rank_points(points, &card.country_rank_samples, since, now);
            }
            if card.country_rank.is_finite() && card.country_rank > 0.0 {
                if points.last().is_some_and(|(at, _)| at.div_euclid(DAY) == now.div_euclid(DAY)) { points.pop(); }
                points.push((now, card.country_rank));
            }
        }
        return Series { points, lower_better: true };
    }
    let current = whose.current(metric);
    let weeks = whose.me.map(|me| me.history.as_slice()).unwrap_or_default();
    let mut points: Vec<(i64, f64)> = weeks
        .iter()
        .filter(|week| week.at >= since && week.at < now - DAY / 2)
        .map(|week| {
            let value = match metric {
                Metric::Pp => week.pp,
                Metric::Accuracy => week.accuracy,
                Metric::Plays => week.plays,
                _ => week.hours,
            };
            (week.at, value)
        })
        .filter(|(_, value)| *value > 0.0)
        .collect();
    if current > 0.0 {
        points.push((now, current));
    }
    Series { points, lower_better: false }
}

fn full(words: &crate::lang::Words, metric: Metric, value: f64) -> String {
    match metric {
        Metric::Pp => format!("{} PP", words.lang().group(value.round() as u64)),
        Metric::Rank | Metric::CountryRank => format!("#{}", words.lang().group(value.round() as u64)),
        Metric::Accuracy => words.percent(value),
        Metric::Plays => words.lang().group(value.round() as u64),
        Metric::Hours => format!("{} {}", words.lang().group(value.round() as u64), words.t("hours-short")),
    }
}

fn delta(words: &crate::lang::Words, metric: Metric, series: &Series) -> Option<(String, bool)> {
    let (first, last) = (series.points.first()?.1, series.points.last()?.1);
    let change = last - first;
    if change.abs() < 1e-6 || series.points.len() < 2 {
        return None;
    }
    if metric.is_rank() && first > last * RANK_LEAP {
        return None;
    }
    let better = if series.lower_better { change < 0.0 } else { change > 0.0 };
    let size = change.abs();
    let said = match metric {
        Metric::Pp => format!("{} PP", words.lang().group(size.round() as u64)),
        Metric::Rank | Metric::CountryRank => words.lang().group(size.round() as u64),
        Metric::Accuracy => screen::decimal(words, size as f32, 2) + "%",
        Metric::Plays => words.lang().group(size.round() as u64),
        Metric::Hours => format!("{} {}", words.lang().group(size.round() as u64), words.t("hours-short")),
    };
    let sign = if metric.is_rank() { "" } else if change > 0.0 { "+" } else { "−" };
    Some((format!("{sign}{said}"), better))
}

fn change<'a>(metric: Metric, said: String, better: bool) -> Element<'a, Message> {
    let colour = if better { GREEN } else { ACCENT };
    if !metric.is_rank() {
        return ui::mono_small(said, colour);
    }
    row![glyph(if better { Icon::Up } else { Icon::Down }, 10.0, colour), ui::mono_small(said, colour)].spacing(3).align_y(iced::Center).into()
}

fn date(words: &crate::lang::Words, at: i64, now: i64) -> String {
    words.day(at, now)
}

struct Chart<'a> {
    points: Vec<(f32, f32)>,
    tips: Vec<(i64, f64)>,
    words: &'a crate::lang::Words,
    metric: Metric,
    now: i64,
    marks: [String; 4],
    empty: String,
    alpha: f32,
    reveal: f32,
}

#[derive(Default)]
struct Hover {
    at: Option<usize>,
}

const FOOT: f32 = 22.0;
const EDGE: f32 = 6.0;

fn curve_part(a: Point, b: Point, c: Point, d: Point, t: f32) -> [Point; 3] {
    let mix = |from: Point, to: Point| from + (to - from) * t;
    let (ab, bc, cd) = (mix(a, b), mix(b, c), mix(c, d));
    let (abc, bcd) = (mix(ab, bc), mix(bc, cd));
    [ab, abc, mix(abc, bcd)]
}

fn smooth(points: &[Point], ground: Option<f32>, through: f32) -> Path {
    let n = points.len();
    let mut slopes = vec![0.0f32; n.saturating_sub(1)];
    for k in 0..n.saturating_sub(1) {
        let dx = points[k + 1].x - points[k].x;
        slopes[k] = if dx.abs() < 0.001 { 0.0 } else { (points[k + 1].y - points[k].y) / dx };
    }
    let mut tangents = vec![0.0f32; n];
    if n >= 2 {
        tangents[0] = slopes[0];
        tangents[n - 1] = slopes[n - 2];
    }
    for k in 1..n.saturating_sub(1) {
        tangents[k] = if slopes[k - 1] * slopes[k] <= 0.0 { 0.0 } else { (slopes[k - 1] + slopes[k]) / 2.0 };
    }
    for k in 0..n.saturating_sub(1) {
        if slopes[k] == 0.0 {
            tangents[k] = 0.0;
            tangents[k + 1] = 0.0;
            continue;
        }
        let a = tangents[k] / slopes[k];
        let b = tangents[k + 1] / slopes[k];
        let h = a * a + b * b;
        if h > 9.0 {
            let t = 3.0 / h.sqrt();
            tangents[k] = t * a * slopes[k];
            tangents[k + 1] = t * b * slopes[k];
        }
    }
    Path::new(|b| {
        match ground {
            Some(ground) => {
                b.move_to(Point::new(points[0].x, ground));
                b.line_to(points[0]);
            }
            None => b.move_to(points[0]),
        }
        let mut end = points[0];
        for k in 0..n.saturating_sub(1) {
            if points[k].x >= through { break; }
            let dx = (points[k + 1].x - points[k].x) / 3.0;
            let first = Point::new(points[k].x + dx, points[k].y + tangents[k] * dx);
            let second = Point::new(points[k + 1].x - dx, points[k + 1].y - tangents[k + 1] * dx);
            if points[k + 1].x <= through {
                b.bezier_curve_to(first, second, points[k + 1]);
                end = points[k + 1];
            } else {
                let t = ((through - points[k].x) / (points[k + 1].x - points[k].x)).clamp(0.0, 1.0);
                let [first, second, last] = curve_part(points[k], first, second, points[k + 1], t);
                b.bezier_curve_to(first, second, last);
                end = last;
                break;
            }
        }
        if let Some(ground) = ground {
            b.line_to(Point::new(end.x, ground));
            b.close();
        }
    })
}

impl Chart<'_> {
    fn plot(bounds: Rectangle) -> Rectangle {
        Rectangle { x: EDGE, y: 10.0, width: (bounds.width - EDGE * 2.0).max(1.0), height: (bounds.height - FOOT - 10.0).max(1.0) }
    }

    fn at(&self, plot: Rectangle, index: usize) -> Point {
        let (x, y) = self.points[index];
        Point::new(plot.x + x * plot.width, plot.y + y * plot.height)
    }

    fn visible_hover(&self, index: Option<usize>) -> Option<usize> {
        index.filter(|index| self.points.get(*index).is_some_and(|(x, _)| *x <= self.reveal) && *index < self.tips.len())
    }
}

impl canvas::Program<Message> for Chart<'_> {
    type State = Hover;

    fn update(&self, state: &mut Hover, event: &canvas::Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<canvas::Action<Message>> {
        if matches!(
            event,
            canvas::Event::Window(iced::window::Event::Unfocused)
                | canvas::Event::Mouse(mouse::Event::CursorLeft)
                | canvas::Event::Keyboard(iced::keyboard::Event::KeyPressed {
                    key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
                    ..
                })
        ) {
            return state.at.take().map(|_| canvas::Action::request_redraw());
        }
        if !matches!(event, canvas::Event::Mouse(_)) || self.points.len() < 2 {
            return None;
        }
        let plot = Self::plot(bounds);
        let next = cursor.position_in(bounds).filter(|at| at.x >= plot.x - 8.0).map(|at| {
            let share = ((at.x - plot.x) / plot.width).clamp(0.0, 1.0);
            self.points.iter().enumerate().min_by(|a, b| (a.1 .0 - share).abs().total_cmp(&(b.1 .0 - share).abs())).map_or(0, |(index, _)| index)
        });
        let next = self.visible_hover(next);
        if next != state.at {
            state.at = next;
            return Some(canvas::Action::request_redraw());
        }
        None
    }

    fn draw(&self, state: &Hover, renderer: &Renderer, _: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let k = self.alpha;
        let fade = |colour: Color| {
            let colour = theme::live(colour);
            Color { a: colour.a * k, ..colour }
        };
        let words = |content: String, position: Point, align: iced::widget::text::Alignment, colour: Color, size: f32| canvas::Text {
            content,
            position,
            color: fade(colour),
            size: size.into(),
            font: theme::MONO,
            align_x: align,
            align_y: iced::alignment::Vertical::Center,
            ..canvas::Text::default()
        };
        let plot = Self::plot(bounds);
        if self.points.len() < 2 {
            frame.fill_text(words(self.empty.clone(), Point::new(bounds.width / 2.0, bounds.height / 2.0), iced::widget::text::Alignment::Center, MUTED, 12.0));
            return vec![frame.into_geometry()];
        }
        for step in 0..4 {
            let y = plot.y + plot.height * step as f32 / 3.0;
            frame.stroke(&Path::line(Point::new(plot.x, y), Point::new(plot.x + plot.width, y)), Stroke::default().with_color(fade(Color::from_rgba(1.0, 1.0, 1.0, 0.012))).with_width(1.0));
        }
        let points: Vec<Point> = (0..self.points.len()).map(|index| self.at(plot, index)).collect();
        let ground = plot.y + plot.height;
        let shade = canvas::gradient::Linear::new(Point::new(0.0, plot.y), Point::new(0.0, ground))
            .add_stop(0.0, fade(theme::accent_alpha(0.26)))
            .add_stop(1.0, fade(theme::accent_alpha(0.02)));
        if self.reveal > 0.0 {
            let through = plot.x + plot.width * self.reveal;
            frame.fill(&smooth(&points, Some(ground), through), canvas::Fill { style: canvas::Style::Gradient(shade.into()), ..canvas::Fill::default() });
            let curve = smooth(&points, None, through);
            frame.stroke(&curve, Stroke::default().with_color(fade(ACCENT)).with_width(2.4).with_line_join(canvas::LineJoin::Round).with_line_cap(canvas::LineCap::Round));
        }
        for (step, mark) in self.marks.iter().enumerate() {
            let x = plot.x + plot.width * step as f32 / 3.0;
            let align = match step {
                0 => iced::widget::text::Alignment::Left,
                3 => iced::widget::text::Alignment::Right,
                _ => iced::widget::text::Alignment::Center,
            };
            frame.fill_text(words(mark.clone(), Point::new(x, ground + FOOT / 2.0 + 2.0), align, FAINT, 10.5));
        }
        match self.visible_hover(state.at) {
            Some(index) => {
                let point = points[index];
                frame.stroke(&Path::line(Point::new(point.x, plot.y), Point::new(point.x, ground)), Stroke::default().with_color(fade(Color::from_rgba(1.0, 1.0, 1.0, 0.06))).with_width(1.0));
                let wt = theme::winter_t();
                frame.fill(&Path::circle(point, 6.0), fade(theme::mix_color(Color::from_rgb(0.08, 0.03, 0.035), Color::from_rgb(0.03, 0.08, 0.10), wt)));
                frame.fill(&Path::circle(point, 4.0), fade(CORAL));
                let (at, raw) = self.tips[index];
                let value = full(self.words, self.metric, raw);
                let when = date(self.words, at, self.now);
                let wide = 12.0 + (value.chars().count().max(when.chars().count()) as f32) * 7.4;
                let left = (point.x - wide / 2.0).clamp(plot.x, (bounds.width - wide - 2.0).max(plot.x));
                let top = if point.y - 52.0 > 0.0 { point.y - 52.0 } else { point.y + 12.0 };
                let tip = Rectangle { x: left, y: top, width: wide, height: 40.0 };
                frame.fill(&Path::rounded_rectangle(tip.position(), tip.size(), 8.0.into()), fade(theme::mix_color(Color::from_rgb(0.118, 0.078, 0.094), Color::from_rgb(0.055, 0.115, 0.135), wt)));
                frame.stroke(&Path::rounded_rectangle(tip.position(), tip.size(), 8.0.into()), Stroke::default().with_color(fade(Color::from_rgba(1.0, 1.0, 1.0, 0.05))).with_width(1.0));
                frame.fill_text(canvas::Text {
                    content: value,
                    position: Point::new(left + 8.0, top + 13.0),
                    color: fade(INK),
                    size: 13.0.into(),
                    font: theme::SANS_SEMI,
                    align_y: iced::alignment::Vertical::Center,
                    ..canvas::Text::default()
                });
                frame.fill_text(words(when, Point::new(left + 8.0, top + 29.0), iced::widget::text::Alignment::Left, MUTED, 10.0));
            }
            None => {
                if self.reveal >= 1.0 {
                    frame.fill(&Path::circle(points[points.len() - 1], 4.5), fade(CORAL));
                }
            }
        }
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(&self, _: &Hover, bounds: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        if cursor.is_over(bounds) && self.points.len() > 1 {
            mouse::Interaction::Crosshair
        } else {
            mouse::Interaction::default()
        }
    }
}

struct Heat<'a> {
    height: f32,
    days: [u32; 91],
    first: i64,
    now: i64,
    words: &'a crate::lang::Words,
    less: String,
    more: String,
    alpha: f32,
}

const CELL_GAP: f32 = 4.0;

const CELL_MOST: f32 = 20.0;

fn heat_cell(wide: f32) -> f32 { ((wide - 2.0 * HEAT_PAD - 12.0 * CELL_GAP) / 13.0).clamp(1.0, CELL_MOST) }
fn heat_left(wide: f32) -> f32 { ((wide - 13.0 * heat_cell(wide) - 12.0 * CELL_GAP) / 2.0).max(HEAT_PAD) }
fn heat_height(wide: f32) -> f32 { 2.0 * HEAT_PAD + 7.0 * heat_cell(wide) + 6.0 * CELL_GAP + 40.0 }

impl Heat<'_> {
    fn tooltip(&self, index: usize) -> String {
        let at = self.first + index as i64 * DAY;
        let weekday = ((at / DAY) + 3).rem_euclid(7) as usize;
        let day = self.words.t(["weekday-mon", "weekday-tue", "weekday-wed", "weekday-thu", "weekday-fri", "weekday-sat", "weekday-sun"][weekday]);
        let plays = match self.days[index] {
            0 => self.words.t("no-plays"),
            n => self.words.n("plays-n", u64::from(n)),
        };
        format!("{day}, {}  {plays}", self.words.day(at, self.now))
    }

    fn cell_at(&self, bounds: Rectangle, at: Point) -> Option<usize> {
        let cell = heat_cell(bounds.width);
        let x = at.x - heat_left(bounds.width);
        let y = at.y - HEAT_PAD;
        if x < 0.0 || y < 0.0 { return None; }
        let column = (x / (cell + CELL_GAP)).floor() as usize;
        let line = (y / (cell + CELL_GAP)).floor() as usize;
        let index = column * 7 + line;
        (column < 13 && line < 7 && x % (cell + CELL_GAP) < cell && y % (cell + CELL_GAP) < cell && index < self.days.len()).then_some(index)
    }
}

fn heat_share(n: u32) -> f32 {
    match n {
        0 => 0.035,
        1..=5 => 0.14,
        6..=10 => 0.3,
        11..=15 => 0.55,
        _ => 0.95,
    }
}

// The 91 days and the legend are ordinary rounded rectangles. Use the
// renderer's quad batch so changing the panel opacity never tessellates them.
impl Widget<Message, Theme, Renderer> for Heat<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Hover>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Hover::default())
    }

    fn size(&self) -> iced::Size<Length> {
        iced::Size::new(Length::Fill, Length::Fixed(self.height))
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, Length::Fill, Length::Fixed(self.height))
    }

    fn update(
        &mut self, tree: &mut Tree, event: &iced::Event,
        layout: Layout<'_>, cursor: mouse::Cursor, _: &Renderer,
        _: &mut dyn Clipboard, shell: &mut Shell<'_, Message>, viewport: &Rectangle,
    ) {
        if !matches!(event, iced::Event::Mouse(_) | iced::Event::Window(iced::window::Event::RedrawRequested(_))) { return; }
        let bounds = layout.bounds();
        let state = tree.state.downcast_mut::<Hover>();
        let next = cursor.position_in(bounds).filter(|_| cursor.is_over(*viewport)).and_then(|at| self.cell_at(bounds, at));
        if next != state.at {
            state.at = next;
            if matches!(event, iced::Event::Mouse(_)) { shell.request_redraw(); }
        }
    }

    fn draw(
        &self, tree: &Tree, renderer: &mut Renderer, _: &Theme,
        _: &renderer::Style, layout: Layout<'_>, _: mouse::Cursor, viewport: &Rectangle,
    ) {
        use iced::advanced::{renderer::Quad, text::{Alignment, Renderer as _, Text}, Renderer as _};

        let bounds = layout.bounds();
        let Some(clip) = bounds.intersection(viewport) else { return };
        let k = self.alpha;
        if k <= 0.0 { return; }
        let hover = tree.state.downcast_ref::<Hover>().at;
        let cell = heat_cell(bounds.width);
        let left = bounds.x + heat_left(bounds.width);
        let accent = theme::accent_alpha(k);
        let mut square = |x, y, side, count, lit| {
            let bounds = Rectangle { x, y, width: side, height: side };
            if !bounds.intersects(&clip) { return; }
            let border = Border {
                radius: 3.0.into(),
                width: if lit { 1.0 } else { 0.0 },
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.5 * k),
            };
            renderer.fill_quad(Quad { bounds, border, snap: false, ..Quad::default() },
                Color { a: heat_share(count) * k, ..accent });
        };
        for (index, &n) in self.days.iter().enumerate() {
            let lit = hover == Some(index);
            let grow = if lit { 1.0 } else { 0.0 };
            let x = left + (index / 7) as f32 * (cell + CELL_GAP);
            let y = bounds.y + HEAT_PAD + (index % 7) as f32 * (cell + CELL_GAP);
            square(x - grow, y - grow, cell + 2.0 * grow, n, lit);
        }

        let foot = bounds.y + HEAT_PAD + 7.0 * cell + 6.0 * CELL_GAP + 10.0;
        if foot - 2.0 >= clip.y + clip.height { return; }
        let right = left + 13.0 * cell + 12.0 * CELL_GAP;
        let legend = right - 5.0 * 13.0 - 4.0 - self.more.chars().count() as f32 * 6.0;
        for (i, n) in [0, 3, 8, 13, 20].into_iter().enumerate() {
            square(legend + i as f32 * 13.0, foot + 17.0, 10.0, n, false);
        }
        // Finite text bounds survive the profile's animated transform on wgpu.
        let mut label = |content, position, font, size, align_x, colour| {
            renderer.fill_text(Text {
                content, font, size: iced::Pixels(size), bounds: bounds.size(),
                line_height: text::LineHeight::Relative(1.2), align_x, align_y: iced::alignment::Vertical::Center,
                shaping: text::Shaping::default(), wrapping: text::Wrapping::default(),
            }, position, Color { a: k, ..theme::live(colour) }, clip);
        };
        if let Some(index) = hover {
            label(self.tooltip(index), Point::new(left, foot + 6.0), theme::SANS, 12.0, Alignment::Default, MUTED);
        }
        label(self.more.clone(), Point::new(right, foot + 22.0), theme::MONO, 9.5, Alignment::Right, FAINT);
        label(self.less.clone(), Point::new(legend - 6.0, foot + 22.0), theme::MONO, 9.5, Alignment::Right, FAINT);
    }
}

fn caption<'a>(words: String) -> Element<'a, Message> {
    ui::section(words)
}

fn info_line<'a>(icon: Element<'a, Message>, label: String, value: Element<'a, Message>) -> Element<'a, Message> {
    container(row![container(icon).width(18.0).center_x(18.0), text(label).font(theme::SANS).size(12.5).color(ui::faded(MUTED)), container(value).width(Length::Fill).align_x(iced::alignment::Horizontal::Right)].spacing(10).align_y(iced::Center))
        .padding([6, 6])
        .into()
}

fn info_row<'a>(icon: Element<'a, Message>, label: String, value: String, colour: Color) -> Element<'a, Message> {
    container(
        row![
            container(icon).width(18.0).center_x(18.0),
            text(label).font(theme::SANS).size(12.5).color(ui::faded(MUTED)).width(Length::Fill),
            text(value).font(theme::SANS_SEMI).size(12.5).color(ui::faded(colour)),
        ]
        .spacing(10)
        .align_y(iced::Center),
    )
    .padding([6, 6])
    .into()
}

fn primary(_: &Theme, status: button::Status) -> button::Style {
    let lit = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: Some(Background::Color(if lit { theme::CONTROL_FILL_HOVER } else { theme::CONTROL_FILL })),
        text_color: Color::WHITE,
        border: Border { radius: 10.0.into(), ..Border::default() },
        shadow: if lit { Shadow { color: theme::accent_alpha(0.35), offset: Vector::new(0.0, 6.0), blur_radius: 18.0 } } else { Shadow::default() },
        snap: true,
    }
}

fn outline(_: &Theme, status: button::Status) -> button::Style {
    let lit = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: Some(Background::Color(if lit { theme::workspace::HOVER } else { theme::workspace::ITEM })),
        text_color: INK,
        border: Border { radius: 10.0.into(), ..Border::default() },
        shadow: Shadow::default(),
        snap: true,
    }
}

fn place_tile(_: &Theme, status: button::Status) -> button::Style {
    let lit = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: Some(Background::Color(if lit { Color::from_rgba(1.0, 1.0, 1.0, 0.03) } else { Color::TRANSPARENT })),
        text_color: INK,
        border: Border { radius: 10.0.into(), ..Border::default() },
        shadow: Shadow::default(),
        snap: true,
    }
}

fn numeric_date(at: i64) -> String {
    crate::clock::format_utc(at, "%d.%m.%Y")
}

fn years(words: &crate::lang::Words, joined: i64, now: i64) -> Option<String> {
    (joined > 0).then(|| {
        let days = ((now - joined) / DAY).max(0);
        match (days / 365, days / 30) {
            (0, 0) => words.t("under-a-month"),
            (0, months) => words.n("months", months.min(11) as u64),
            (years, _) => words.n("years", years as u64),
        }
    })
}

type CoverImage = iced::widget::image::Handle;
pub type CoverKey = (iced::advanced::image::Id, u32, u32, bool);

#[derive(Default, Clone)]
pub(crate) struct Backdrops {
    // Only a still gallery snapshot lacks an event loop to deliver the image.
    pub(crate) snapshot: bool,
    ready: std::cell::RefCell<Vec<(CoverKey, Option<CoverImage>)>>,
    pending: std::cell::RefCell<Vec<(CoverKey, CoverImage)>>,
    active: Option<CoverKey>,
}

impl Backdrops {
    fn picture(&self, handle: &CoverImage, wide: f32, round: f32) -> Option<CoverImage> {
        let winter = theme::winter();
        let key = (handle.id(), (wide / 2.).round().max(1.) as u32, round.to_bits(), winter);
        if let Some((_, picture)) = self.ready.borrow().iter().find(|(k, _)| *k == key) {
            return picture.clone();
        }
        if self.snapshot {
            let picture = backdrop_picture(handle, wide, round, winter);
            self.remember(key, picture.clone());
            return picture;
        }
        if self.active != Some(key) {
            let mut queue = self.pending.borrow_mut();
            if !queue.iter().any(|(k, _)| *k == key) {
                if queue.len() == 2 { queue.remove(0); }
                queue.push((key, handle.clone()));
            }
        }
        None
    }

    pub(crate) fn usage(&self) -> (usize, usize) {
        let ready = self.ready.borrow();
        let bytes = ready.iter().filter_map(|(_, item)| match item {
            Some(CoverImage::Rgba { pixels, .. }) => Some(pixels.len()),
            _ => None,
        }).sum();
        (ready.len(), bytes)
    }

    pub(crate) fn trim_inactive(&mut self) {
        let ready = self.ready.get_mut();
        ready.drain(..ready.len().saturating_sub(2));
    }

    pub(crate) fn prepare_profile(&self, handle: &CoverImage, width: f32) {
        if !self.snapshot {
            let _ = self.picture(handle, width, PROFILE_RADIUS);
        }
    }

    fn remember(&self, key: CoverKey, picture: Option<CoverImage>) {
        let mut ready = self.ready.borrow_mut();
        if ready.len() >= 8 { ready.remove(0); }
        ready.push((key, picture));
    }

    pub(crate) fn waiting(&self) -> bool {
        self.active.is_none() && !self.pending.borrow().is_empty()
    }

    pub(crate) fn next(&mut self) -> Option<impl FnOnce() -> (CoverKey, Option<CoverImage>) + Send + 'static> {
        if self.active.is_some() { return None; }
        let (key, handle) = self.pending.get_mut().pop()?;
        self.active = Some(key);
        Some(move || (key, backdrop_picture(&handle, key.1 as f32 * 2., f32::from_bits(key.2), key.3)))
    }

    pub(crate) fn finish(&mut self, key: CoverKey, picture: Option<CoverImage>) {
        if self.active == Some(key) {
            self.active = None;
            self.remember(key, picture);
        }
    }
}

fn backdrop_picture(handle: &CoverImage, wide: f32, round: f32, winter: bool) -> Option<CoverImage> {
    use iced::widget::image::Handle;
    let width = (wide / 2.).round().max(1.) as u32;
    let height = (width as f32 * BACKDROP_SHAPE).round().max(1.0) as u32;
    let filled = ui::media::cover_rgba(handle, width, height)?;
    let mut pixels = if round == 1.0 { image::imageops::blur(&filled, BACKDROP_SOFT) } else { filled };
    let base = theme::palette_at(if winter { 1.0 } else { 0.0 }).slab_solid;
    let count = (width * height).max(1) as f32;
    let bright = pixels.pixels().map(|p| 0.2126 * f32::from(p.0[0]) + 0.7152 * f32::from(p.0[1]) + 0.0722 * f32::from(p.0[2])).sum::<f32>() / count;
    let middle = (1.0 - BACKDROP_BRIGHT / bright.max(1.0)).clamp(BACKDROP_SHADE_LEAST, BACKDROP_SHADE_MOST);
    for (y, row) in pixels.rows_mut().enumerate() {
        let t = (y as f32 + 0.5) / height as f32;
        let fade = 1.0 - (1.0 - BACKDROP_FOOT) * { let u = t.clamp(0.0, 1.0); u * u * (3.0 - 2.0 * u) };
        for (x, pixel) in row.enumerate() {
            let fade = if round > 0.0 {
                fade
            } else {
                let across = (x as f32 + 0.5) / width as f32;
                let sides = (across.min(1.0 - across) / BACKDROP_SIDES).clamp(0.0, 1.0);
                fade * sides * sides * (3.0 - 2.0 * sides) * (t / BACKDROP_TOP).clamp(0.0, 1.0)
            };
            let art = pixel.0;
            let (cx, cy) = ((x as f32 + 0.5) / width as f32 * 2.0 - 1.0, t * 2.0 - 1.0);
            let far = (((cx * cx + cy * cy).sqrt() / std::f32::consts::SQRT_2 - 0.4) / 0.6).clamp(0.0, 1.0);
            let shade = middle + (1.0 - middle) * BACKDROP_EDGE * far * far * (3.0 - 2.0 * far);
            *pixel = image::Rgba([
                (art[0] as f32 * (1.0 - shade) + base.r * 255.0 * shade) as u8,
                (art[1] as f32 * (1.0 - shade) + base.g * 255.0 * shade) as u8,
                (art[2] as f32 * (1.0 - shade) + base.b * 255.0 * shade) as u8,
                (255.0 * fade).round() as u8,
            ]);
        }
    }
    Some(Handle::from_rgba(width, height, pixels.into_raw()))
}

const WINDOW_STEP: f32 = 320.0;
pub(crate) const PROFILE_RADIUS: f32 = 20.0;
const CARD_ROUND: f32 = theme::CARD_RADIUS;
const CARD_SHADE_TOP: f32 = 0.5;
const CARD_SHADE_MID: f32 = 0.9;
const CARD_SHADE_FOOT: f32 = 0.98;
const BACKDROP_SOFT: f32 = 6.0;
const BACKDROP_BRIGHT: f32 = 40.0;
const BACKDROP_SHADE_LEAST: f32 = 0.35;
const BACKDROP_SHADE_MOST: f32 = 0.88;
const BACKDROP_EDGE: f32 = 0.7;
const BACKDROP_SIDES: f32 = 0.06;
const BACKDROP_TOP: f32 = 0.05;
const BACKDROP_SHAPE: f32 = 0.56;
const BACKDROP_FOOT: f32 = 0.4;

pub fn cover_of<'a>(ground: &Ground<'a>, person: &crate::community::Person, card: &crate::community::wire::Card) -> Option<&'a iced::widget::image::Handle> {
    profile_cover(ground.pictures, ground.catalog, person, &card.cover_url)
}

pub(crate) fn profile_cover<'a>(
    pictures: screen::Shelf<'a>,
    catalog: &crate::community::Catalog,
    person: &crate::community::Person,
    cover_url: &str,
) -> Option<&'a CoverImage> {
    pictures.get(cover_url)
        .or_else(|| pictures.get(&person.cover))
        .or_else(|| catalog.me.as_ref().filter(|_| person.you).and_then(|me| pictures.get(&me.person.cover)))
}

pub(crate) fn window_backdrop(cache: &Backdrops, handle: &iced::widget::image::Handle, wide: f32) -> Option<iced::widget::image::Handle> {
    cache.picture(handle, (wide / WINDOW_STEP).ceil().max(1.0) * WINDOW_STEP, 1.0)
}

pub(crate) fn backdropped<'a>(cache: &Backdrops, cover: Option<&iced::widget::image::Handle>, wide: f32, round: f32, progress: f32, page: Element<'a, Message>) -> Element<'a, Message> {
    let Some(picture) = cover.and_then(|cover| cache.picture(cover, wide, round)) else {
        // Keep the page in the same child slot when an async cover arrives.
        // Otherwise iced recreates every lane and loses its scroll position.
        return stack![Space::new().width(Length::Fill).height(Length::Fill), page].into();
    };
    let back = iced::widget::image(picture)
        .width(Length::Fill)
        .height(Length::Fill)
        .content_fit(iced::ContentFit::Cover)
        .border_radius(round)
        .opacity(ui::fade());
    // Match the expanding frame while keeping text and charts at their final size.
    let scale = profile_scale(progress);
    stack![ui::grown(back, iced::Point::new(0.5, 0.5), 0.0, scale), page].into()
}

fn identity<'a>(ground: &Ground<'a>, whose: &Whose<'a>) -> Element<'a, Message> {
    let (you, card) = (whose.person, &whose.card);
    let w = ground.words;
    let side = 156.0;
    let online = you.you || ground.catalog.people.get(whose.at).is_some_and(|person| person.online);
    let face = chronicle::ring_in(ground, you, side, 1.0, 3.0, screen::online_ring(online));
    let banner = container(face).width(Length::Fill).height(196.0).center_x(Length::Fill).center_y(196.0).id("profile-cover");
    let mut heading = column![
        screen::with_mark(
            ground,
            you,
            container(ui::marquee(vec![ui::piece(you.name.clone(), theme::SANS_SEMI, 28.0, screen::name_colour(ground, you, INK))]).width(Length::Shrink)).max_width(210.0),
            24.0,
        ),
    ]
    .spacing(6)
    .align_x(iced::alignment::Horizontal::Center)
    .width(Length::Fill);
    if !card.handle.is_empty() {
        let handle_ink = theme::mix_color(Color::from_rgb(0.737, 0.588, 0.596), theme::muted(), theme::winter_t());
        heading = heading.push(text(card.handle.clone()).font(theme::SANS).size(14.0).color(ui::faded(handle_ink)));
    }
    let worn: Element<'a, Message> = if let Some((worn, title)) = screen::worn_sub_title(ground, you) {
        text(crate::billing::tier_name(&title.name, w))
            .font(theme::SANS_SEMI)
            .size(13.0)
            .wrapping(text::Wrapping::None)
            .color(ui::faded(crate::badge::title_colour(title.rank, worn.stage)))
            .into()
    } else if let Some(title) = ground.catalog.shown_title(you) {
        screen::title_chip_for(ground, you, title)
    } else {
        text(w.t("no-title")).font(theme::SANS).size(12.5).color(ui::faded(FAINT)).into()
    };
    heading = heading.push(worn);
    if card.level >= 1.0 {
        heading = heading.push(ui::mono_small(format!("{} {}", w.t("level-short"), card.level.floor() as u64), MUTED));
    }
    let country = screen::country_label(&card.country, &card.country_name, w.lang());
    let flag: Element<'a, Message> = match ground.flags.get(&card.country.to_ascii_lowercase()) {
        Some(handle) => iced::widget::svg(handle.clone()).width(16.0).height(11.0).opacity(ui::fade()).into(),
        None => Space::new().width(0.0).into(),
    };
    let place = row![flag, ui::marquee(vec![ui::piece(country, theme::SANS_SEMI, 12.5, INK)]).width(Length::Shrink)].spacing(7).align_y(iced::Center);
    let mut rows = column![info_line(glyph(Icon::Flag, 15.0, MUTED), w.t("info-country"), place.into())].spacing(0);
    if let Some(joined) = crate::news::unix_of(&card.join_date).or((you.joined > 0).then_some(you.joined)) {
        let mut said = format!("{} {}", w.t("info-since-from"), numeric_date(joined));
        if let Some(years) = years(w, joined, ground.now_unix) {
            said = format!("{said} ({years})");
        }
        rows = rows.push(info_row(glyph(Icon::Calendar, 15.0, MUTED), w.t("info-since"), said, INK));
    }
    if you.streak > 0 {
        rows = rows.push(info_row(glyph(Icon::Flame, 15.0, MUTED), w.t("streak"), w.n("streak-card", u64::from(you.streak)), CORAL));
    }
    if let Some(me) = whose.me {
        if me.duels[0] + me.duels[1] > 0 {
            rows = rows.push(info_row(glyph(Icon::Swords, 15.0, MUTED), w.t("info-duels"), format!("{} : {}", me.duels[0], me.duels[1]), INK));
        }
    }
    let profile = if card.osu_id > 0.0 { format!("https://osu.ppy.sh/users/{}", card.osu_id as u64) } else { crate::net::segment(&you.name).map(|name| format!("https://osu.ppy.sh/users/{name}")).unwrap_or_default() };
    let mut buttons = row![
        ui::hover(
            button(container(row![glyph(Icon::External, 14.0, Color::WHITE), text(w.t("open-osu")).font(theme::SANS_SEMI).size(13.0)].spacing(6).align_y(iced::Center)).center_x(Length::Fill))
                .padding([10, 0])
                .width(Length::Fill)
                .style(ui::button_faded(ui::calm(primary)))
                .on_press(Message::Open(profile)),
            ui::Glow::tile(10.0).edge(theme::mix_color(Color::from_rgba(1.0, 0.8, 0.8, 0.35), Color::from_rgba(0.75, 0.98, 0.98, 0.35), theme::winter_t())).shadow(theme::accent_alpha(0.25)),
        ),
    ]
    .spacing(8);
    if screen::COMPARE_OPEN {
        buttons = buttons.push(ui::hover(
            button(container(row![glyph(Icon::Compare, 14.0, INK), text(w.t("compare")).font(theme::SANS_SEMI).size(13.0)].spacing(6).align_y(iced::Center)).center_x(Length::Fill))
                .padding([10, 0])
                .width(Length::Fill)
                .style(ui::button_faded(ui::calm(outline)))
                .on_press(Message::CompareWith(whose.at)),
            ui::Glow::tile(10.0),
        ));
    }
    let buttons = match you.player.filter(|_| you.app && !you.you) {
        Some(player) => {
            let pending = ground.duels.mine.iter().find(|duel| duel.state == "INVITED" && duel.participants.iter().any(|person| person.player == player));
            let inside: Element<'a, Message> = match pending {
                Some(duel) => {
                    let left = crate::duels_screen::seconds_left(duel, ground.now_unix).map(crate::duels_screen::clock).unwrap_or_default();
                    row![text(left).font(theme::SANS_SEMI).size(13.0).color(ui::faded(theme::GRADE_S)), text(w.t("duels-challenge-waiting")).font(theme::SANS_SEMI).size(13.0)].spacing(6).align_y(iced::Center).into()
                }
                None => row![glyph(Icon::Swords, 14.0, INK), text(w.t("duels-challenge")).font(theme::SANS_SEMI).size(13.0)].spacing(6).align_y(iced::Center).into(),
            };
            let challenge = button(container(inside).center_x(Length::Fill)).padding([10, 0]).width(Length::Fill).style(ui::button_faded(ui::calm(outline)));
            let challenge = if pending.is_some() || ground.duels.acting { challenge } else { challenge.on_press(Message::Duels(crate::duels_screen::Message::Challenge(player))) };
            buttons.push(ui::hover(challenge, ui::Glow::tile(10.0)))
        }
        None => buttons,
    };
    let details = container(column![heading, rows, buttons].spacing(12)).padding(Padding { top: 0.0, right: 18.0, bottom: 18.0, left: 18.0 });
    let inside: Element<'a, Message> = slab(column![banner, details].spacing(6), 0).id("profile-identity").into();
    match cover_of(ground, you, card) {
        Some(cover) => ui::behind(inside, ui::veiled(cover.clone(), CARD_ROUND, theme::SLAB_SOLID, CARD_SHADE_TOP, CARD_SHADE_MID, CARD_SHADE_FOOT)),
        None => inside,
    }
}

fn standing<'a>(share: f32, colour: Color) -> Element<'a, Message> {
    let k = ui::fade();
    let filled = (share.clamp(0.0, 1.0) * 1000.0).round().max(1.0) as u16;
    let bar = row![
        container(Space::new().height(3.0)).width(Length::FillPortion(filled)).style(move |_| container::Style {
            background: Some(Background::Color(Color { a: colour.a * k, ..colour })),
            border: Border { radius: 2.0.into(), ..Border::default() },
            ..container::Style::default()
        }),
        Space::new().width(Length::FillPortion(1000u16.saturating_sub(filled).max(1))).height(3.0),
    ];
    container(bar)
        .width(Length::Fill)
        .style(move |_| container::Style { background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.04 * k))), border: Border { radius: 2.0.into(), ..Border::default() }, ..container::Style::default() })
        .into()
}

fn shift<'a>(by: i32) -> Element<'a, Message> {
    if by == 0 {
        return Space::new().width(0.0).height(0.0).into();
    }
    let (icon, colour) = if by > 0 { (Icon::Up, GREEN) } else { (Icon::Down, ACCENT) };
    row![glyph(icon, 10.0, colour), text(by.unsigned_abs().to_string()).font(theme::MONO_BOLD).size(10.5).wrapping(text::Wrapping::None).color(ui::faded(colour))].spacing(1).align_y(iced::Center).into()
}

fn places<'a>(ground: &Ground<'a>, whose: &Whose<'a>, t: f32) -> Element<'a, Message> {
    let f = ui::tally(t, 0.15);
    let w = ground.words;
    let catalog = ground.catalog;
    let you = whose.at;
    let mut tiles: Vec<Element<'a, Message>> = Vec::new();
    for board in Board::ALL {
        let (place, many) = catalog.group_position_on(board, you).unwrap_or((0, 0));
        let moved = catalog.people[you].moved[board.index()];
        let colour = match place {
            1 => theme::GRADE_S,
            2 => Color::from_rgb8(200, 204, 220),
            3 => Color::from_rgb8(205, 127, 50),
            _ => INK,
        };
        let share = if many > 1 && place > 0 { 1.0 - (place - 1) as f32 / (many - 1) as f32 } else { 1.0 };
        tiles.push(ui::hover(
            button(
                column![
                    container(ui::label(w.t(board.short_key()), FAINT)).width(Length::Fill).clip(true),
                    row![text(format!("#{}", ((place as f64 * f).round() as usize).max(1))).font(theme::SANS_SEMI).size(22.0).wrapping(text::Wrapping::None).color(ui::faded(colour)), shift(moved)].spacing(6).align_y(iced::Center),
                    standing(share, if place <= 3 { colour } else { theme::accent() }),
                ]
                .spacing(6),
            )
            .padding([10, 12])
            .width(Length::FillPortion(1))
            .style(ui::button_faded(ui::calm(place_tile)))
            .on_press(Message::Board(board)),
            ui::Glow::tile(10.0),
        ));
    }
    let mut grid = column![].spacing(6);
    let mut tiles = tiles.into_iter();
    for _ in 0..2 {
        let mut line = row![].spacing(6);
        for _ in 0..3 {
            if let Some(tile) = tiles.next() {
                line = line.push(tile);
            }
        }
        grid = grid.push(line);
    }
    slab(column![caption(w.t("place-head")), grid].spacing(10), [14, 16]).into()
}

fn metric_style(on: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let lit = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(Background::Color(if on { theme::accent_alpha(0.1) } else if lit { theme::workspace::TILE_HOVER } else { theme::workspace::TILE })),
            text_color: INK,
            border: crate::theme::edge(if on { theme::accent_alpha(0.55) } else { Color::TRANSPARENT }, 1.0, 12.0),
            shadow: if on { Shadow { color: theme::accent_alpha(0.07), offset: Vector::ZERO, blur_radius: 8.0 } } else { Shadow::default() },
            snap: true,
        }
    }
}

fn metrics<'a>(ground: &Ground<'a>, whose: &Whose<'a>, room: f32, t: f32) -> Element<'a, Message> {
    let w = ground.words;
    let per_row = if room < 820.0 { 3 } else { 6 };
    let mut tiles = column![].spacing(8);
    let mut line = row![].spacing(8);
    for (index, metric) in Metric::ALL.into_iter().enumerate() {
        let f = ui::tally(t, 0.05 * index as f32);
        let current = whose.current(metric);
        let value = if current > 0.0 { full(w, metric, (current * f).max(if metric.is_rank() { 1.0 } else { 0.0 })).replace(" PP", "") } else { "—".to_owned() };
        let change = delta(w, metric, &series(ground, whose, metric, 90));
        let mut under = column![ui::label(w.t(metric.key()), FAINT)].spacing(1);
        if let Some((said, better)) = change {
            under = under.push(self::change(metric, said, better));
        }
        line = line.push(container(ui::hover(
            button(container(column![text(value).font(theme::SANS_SEMI).size(20.0).wrapping(text::Wrapping::None).color(ui::faded(if metric == Metric::Pp { CORAL } else { INK })), under].spacing(3)).width(Length::Fill).clip(true))
                .padding([12, 14])
                .width(Length::FillPortion(1))
                .style(ui::button_faded(ui::calm(metric_style(ground.metric == metric))))
                .on_press(Message::Metric(metric)),
            ui::Glow::tile(12.0),
        )).width(Length::FillPortion(1)).id(iced::widget::Id::from(format!("dossier-metric-{index}"))));
        if (index + 1) % per_row == 0 {
            tiles = tiles.push(line);
            line = row![].spacing(8);
        }
    }
    tiles.into()
}

fn segment(on: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| button::Style {
        background: Some(Background::Color(if !on && matches!(status, button::Status::Hovered) { Color::from_rgba(1.0, 1.0, 1.0, 0.012) } else { Color::TRANSPARENT })),
        text_color: if on { INK } else { FAINT },
        border: Border { radius: 6.0.into(), ..Border::default() },
        shadow: Shadow::default(),
        snap: true,
    }
}

fn chart<'a>(ground: &Ground<'a>, whose: &Whose<'a>, t: f32) -> Element<'a, Message> {
    let w = ground.words;
    let metric = ground.metric;
    let data = series(ground, whose, metric, ground.span);
    let (lo, hi) = data.points.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), (_, v)| (lo.min(*v), hi.max(*v)));
    let spread = (hi - lo).max(match metric {
        Metric::Accuracy => 0.05,
        _ => 1.0,
    });
    let lo = lo - spread * 0.12;
    let spread = spread * 1.24;
    let (first, last) = (data.points.first().map_or(0, |p| p.0), data.points.last().map_or(1, |p| p.0));
    let length = ((last - first) as f64).max(1.0);
    let points = data
        .points
        .iter()
        .map(|(at, value)| {
            let x = ((at - first) as f64 / length) as f32;
            let ratio = ((value - lo) / spread) as f32;
            (x, if data.lower_better { ratio } else { 1.0 - ratio })
        })
        .collect();
    let marks: [String; 4] = std::array::from_fn(|step| {
        if step == 3 {
            w.t("day-today").to_lowercase()
        } else {
            let at = first + ((last - first) as f64 * step as f64 / 3.0) as i64;
            date(w, at, ground.now_unix)
        }
    });
    let empty = if metric == Metric::CountryRank && data.points.len() == 1 { w.t("country-history-start") } else { w.t("card-no-data") };
    let mut ranges = row![].spacing(2);
    for span in [30u32, 90] {
        ranges = ranges.push(button(text(w.n("days-short", u64::from(span))).font(theme::MONO_BOLD).size(11.0)).padding([4, 10]).style(ui::button_faded(segment(ground.span == span))).on_press(Message::Span(span)));
    }
    let k = ui::fade();
    let ranges = ui::sliding(ranges, if ground.span == 30 { 0 } else { 1 }, ui::Pill { fill: theme::accent_alpha(0.22), edge: theme::accent_alpha(0.45), radius: 6.0, underline: None });
    let control = container(ranges).padding(2).style(move |_| container::Style { background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.25 * k))), border: Border { radius: 8.0.into(), ..Border::default() }, ..container::Style::default() });
    let mut head = row![].spacing(10).align_y(iced::Center);
    if let Some((said, better)) = delta(w, metric, &data) {
        head = head.push(change(metric, said, better));
    }
    let canvas = Canvas::new(Chart { points, tips: data.points, words: w, metric, now: ground.now_unix, marks, empty, alpha: ui::fade(), reveal: ui::tally(t, 0.10) as f32 }).width(Length::Fill).height(200.0);
    slab(column![head.push(ui::grow()).push(control), canvas].spacing(12), [16, 18]).into()
}

struct Poster<'a> {
    beatmap: i64,
    grade: String,
    title: String,
    version: String,
    artist: String,
    mapper: String,
    pp: f64,
    accuracy: f64,
    mods: Vec<String>,
    counts: [Option<u32>; 4],
    combo: Option<u32>,
    most: Option<u32>,
    stars: Option<f32>,
    cover: Option<&'a iced::widget::image::Handle>,
    art: Option<&'a iced::widget::image::Handle>,
    scored: Option<screen::Scored>,
}

impl Poster<'_> {
    fn misses(&self) -> Option<u32> {
        self.counts[3]
    }

    fn full(&self) -> bool {
        self.misses() == Some(0) && self.most.is_none_or(|most| self.combo.is_none_or(|combo| combo + 10 >= most))
    }
}

fn posters_of<'a>(ground: &Ground<'a>, whose: &Whose<'a>) -> Vec<Poster<'a>> {
    let card = &whose.card;
    if card.top_scores.iter().any(|score| score.pp > 0.0 && score.hash.is_empty()) {
        return card
            .top_scores
            .iter()
            .take(5)
            .map(|score| {
                let grade = match score.rank.to_ascii_uppercase().as_str() {
                    "X" | "XH" | "SS" | "SSH" => "SS".to_owned(),
                    "SH" => "S".to_owned(),
                    other => other.to_owned(),
                };
                let counted = |n: f64| (n > 0.0 || score.great > 0.0).then_some(n as u32);
                let mods: Vec<String> = score.mods.split(',').map(str::trim).filter(|m| !m.is_empty() && *m != "CL" && *m != "NM").map(str::to_owned).collect();
                let counts = [counted(score.great), counted(score.ok), counted(score.meh), counted(score.miss)];
                let combo = (score.max_combo > 0.0).then_some(score.max_combo as u32);
                let most = (score.map_max_combo > 0.0).then_some(score.map_max_combo as u32);
                let stars = ground.duels.score_stars.get(score.beatmap_id as i64, &mods, (score.stars > 0.0).then_some(score.stars as f32));
                let set = (score.beatmapset_id > 0.0).then_some(score.beatmapset_id as u64);
                let beatmap = (score.beatmap_id > 0.0).then_some(score.beatmap_id as u64);
                let played = crate::news::unix_of(&score.played);
                let about = wire::Map { beatmap, set, artist: score.artist.clone(), title: score.title.clone(), version: score.version.clone(), creator: score.creator.clone(), stars };
                let scored = screen::Scored {
                    who: whose.person.id,
                    name: whose.person.name.clone(),
                    map: crate::community::MapRef { hash: score.hash.clone(), line: about.line(), set, stars, beatmap },
                    play: crate::community::Play {
                        pp: score.pp as f32,
                        accuracy: score.accuracy as f32,
                        mods: mods.clone(),
                        grade: grade.clone(),
                        at: played.unwrap_or(0),
                        full_combo: counts[3] == Some(0) && most.is_none_or(|most| combo.is_none_or(|combo| combo + 10 >= most)),
                        combo,
                        max_combo: most,
                        stars,
                        counts,
                        ..crate::community::Play::default()
                    },
                    passed: true,
                };
                Poster {
                    beatmap: score.beatmap_id as i64,
                    grade,
                    title: score.title.clone(),
                    version: score.version.clone(),
                    artist: score.artist.clone(),
                    mapper: score.creator.clone(),
                    pp: score.pp,
                    accuracy: score.accuracy,
                    mods,
                    counts,
                    combo,
                    most,
                    stars,
                    cover: score.cover().and_then(|url| ground.pictures.get(&url)).or_else(|| ground.thumbs.get(&score.hash)),
                    art: score.cover().and_then(|url| ground.pictures.get(&crate::community::poster_key(&url))),
                    scored: Some(scored),
                }
            })
            .collect();
    }
    whose
        .person
        .top
        .iter()
        .take(5)
        .map(|play| {
            let map = ground.catalog.map(Some(play.map));
            let line = screen::line_of(ground, play.map);
            let (artist, rest) = line.split_once(" — ").map_or((String::new(), line.clone()), |(artist, rest)| (artist.to_owned(), rest.to_owned()));
            let (title, version) = match rest.rsplit_once(" [") {
                Some((title, version)) => (title.to_owned(), version.trim_end_matches(']').to_owned()),
                None => (rest, String::new()),
            };
            let beatmap = map.and_then(|m| m.beatmap).unwrap_or_default() as i64;
            let stars = ground.duels.score_stars.get(beatmap, &play.mods, play.stars);
            let mut scored = screen::Scored::of(ground.catalog, whose.at, play, true);
            if let Some(score) = &mut scored {
                score.play.stars = stars;
                score.map.stars = stars;
            }
            Poster {
                beatmap,
                grade: play.grade.clone(),
                title,
                version,
                artist,
                mapper: String::new(),
                pp: f64::from(play.pp),
                accuracy: f64::from(play.accuracy),
                mods: play.mods.clone(),
                counts: play.counts,
                combo: play.combo,
                most: play.max_combo,
                stars,
                cover: map.and_then(|map| ground.thumbs.get(&map.hash).or_else(|| map.card().and_then(|card| ground.pictures.get(&card)))),
                art: map.and_then(|map| map.poster()).and_then(|key| ground.pictures.get(&key)),
                scored,
            }
        })
        .collect()
}

pub(crate) fn star_colour(stars: f32) -> Color {
    let stops: [(f32, [u8; 3]); 11] = [
        (0.1, [0x42, 0x90, 0xfb]),
        (1.25, [0x4f, 0xc0, 0xff]),
        (2.0, [0x4f, 0xff, 0xd5]),
        (2.5, [0x7c, 0xff, 0x4f]),
        (3.3, [0xf6, 0xf0, 0x5c]),
        (4.2, [0xff, 0x80, 0x68]),
        (4.9, [0xff, 0x4e, 0x6f]),
        (5.8, [0xc6, 0x45, 0xb8]),
        (6.7, [0x65, 0x63, 0xde]),
        (7.7, [0x18, 0x15, 0x8e]),
        (9.0, [0x00, 0x00, 0x00]),
    ];
    let stars = stars.clamp(0.1, 9.0);
    let at = stops.windows(2).position(|pair| stars <= pair[1].0).unwrap_or(stops.len() - 2);
    let ((from, a), (to, b)) = (stops[at], stops[at + 1]);
    let t = ((stars - from) / (to - from)).clamp(0.0, 1.0);
    let mix = |i: usize| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * t) / 255.0;
    Color::from_rgb(mix(0), mix(1), mix(2))
}

pub(crate) fn star_pill<'a, M: 'a>(label: String, stars: f32, size: f32) -> Element<'a, M> {
    let colour = star_colour(stars);
    let luminance = 0.299 * colour.r + 0.587 * colour.g + 0.114 * colour.b;
    let ink = if stars >= 6.5 { Color::from_rgb8(255, 204, 64) } else if luminance > 150.0 / 255.0 { Color::from_rgb8(20, 20, 24) } else { Color::WHITE };
    let size = size * 0.9;
    let scale = size / 15.0;
    container(row![glyph(Icon::Star, 12.0 * scale, ink), text(label).font(theme::STAR_RATING).size(size).color(ui::faded(ink))].spacing(5.0 * scale).align_y(iced::Center))
        .padding([4.0 * scale, 8.0 * scale])
        .style({ let fill = ui::faded(colour); move |_| container::Style { background: Some(Background::Color(fill)), border: crate::theme::edge(fill, 1.0, 30.0), ..container::Style::default() } }).into()
}

fn badge_pill<'a>(inside: Element<'a, Message>, fill: Color) -> Element<'a, Message> {
    let k = ui::fade();
    container(inside)
        .padding(Padding { top: 2.0, right: 7.0, bottom: 2.0, left: 7.0 })
        .style(move |_| container::Style {
            background: Some(Background::Color(Color { a: fill.a * k, ..fill })),
            border: Border { radius: 8.0.into(), ..Border::default() },
            ..container::Style::default()
        })
        .into()
}

fn combo_marks<'a>(poster: &Poster<'a>) -> Element<'a, Message> {
    let mut marks = column![].spacing(3).align_x(iced::alignment::Horizontal::Right);
    match poster.misses() {
        Some(misses) if misses > 0 => marks = marks.push(badge_pill(text(format!("{misses} {}", theme::CROSS)).font(theme::MONO_BOLD).size(10.5).color(ui::faded(CORAL)).into(), Color::from_rgb8(70, 26, 29))),
        Some(_) if poster.full() => marks = marks.push(badge_pill(text("FC").font(theme::MONO_BOLD).size(10.5).color(ui::faded(GREEN)).into(), Color::from_rgb8(38, 62, 44))),
        Some(_) => marks = marks.push(badge_pill(text("SB").font(theme::MONO_BOLD).size(10.5).color(ui::faded(AMBER)).into(), Color::from_rgb8(61, 42, 20))),
        None => {}
    }
    marks.into()
}

fn play_row<'a>(ground: &Ground<'a>, index: usize, poster: &Poster<'a>, wide: f32, f: f64) -> Element<'a, Message> {
    let w = ground.words;
    let k = ui::fade();
    let thumb: Element<'a, Message> = match poster.cover.or(poster.art) {
        Some(handle) => iced::widget::image(handle.clone()).width(THUMB_WIDE).height(THUMB_HIGH).content_fit(iced::ContentFit::Cover).border_radius(7.0).opacity(k).into(),
        None => container(ui::fine_hatch()).width(THUMB_WIDE).height(THUMB_HIGH).clip(true).into(),
    };
    let mut song = row![text(poster.title.clone()).font(theme::SANS_SEMI).size(14.0).wrapping(text::Wrapping::None).color(ui::faded(INK))].spacing(8).align_y(iced::alignment::Vertical::Bottom);
    if !poster.version.is_empty() {
        song = song.push(
            container(text(poster.version.clone()).font(theme::SANS).size(12.5).wrapping(text::Wrapping::None).color(ui::faded(MUTED)))
                .padding(Padding::ZERO.bottom(ui::baseline_lift(14.0, 12.5))),
        );
    }
    let mut names = column![container(song).clip(true)].spacing(3);
    let mut credit = row![].spacing(10).align_y(iced::Center);
    if !poster.artist.is_empty() {
        credit = credit.push(text(poster.artist.clone()).font(theme::SANS).size(12.0).wrapping(text::Wrapping::None).color(ui::faded(MUTED)));
    }
    if !poster.mapper.is_empty() {
        credit = credit.push(row![crate::duels_screen::mapper_face(&poster.mapper, poster.beatmap, 18.0), text(poster.mapper.clone()).font(theme::SANS).size(12.0).wrapping(text::Wrapping::None).color(ui::faded(MUTED))].spacing(4).align_y(iced::Center));
    }
    if !poster.artist.is_empty() || !poster.mapper.is_empty() {
        names = names.push(container(credit).clip(true));
    }
    let mut mods = row![].spacing(3).align_y(iced::Center);
    for acronym in poster.mods.iter().filter(|acronym| crate::modicons::shown(acronym)) {
        mods = mods.push(crate::modicons::badge(acronym, ROW_MOD, 1.0));
    }
    let mut line = row![
        ui::grade_tile(&poster.grade, 30.0),
        thumb,
        container(names).width(Length::Fill).clip(true),
        mods,
    ]
    .spacing(14)
    .align_y(iced::Center);
    if wide >= ROW_ROOMY {
        if let Some(stars) = poster.stars {
            line = line.push(star_pill(screen::decimal(w, stars, 2), stars, 11.0));
        }
        line = line.push(container(ui::mono_small(w.percent(poster.accuracy * f), MUTED)).width(58.0).align_x(iced::alignment::Horizontal::Right));
    }
    let line = line
        .push(container(combo_marks(poster)).width(46.0).align_x(iced::alignment::Horizontal::Right))
        .push(
            container(row![
                text(screen::decimal(w, (poster.pp * f) as f32, 0)).font(theme::SANS_SEMI).size(17.0).wrapping(text::Wrapping::None).color(ui::faded(INK)),
                text("PP").font(theme::SANS).size(11.0).color(ui::faded(MUTED)),
            ]
            .spacing(4)
            .align_y(iced::alignment::Vertical::Bottom))
            .width(72.0)
            .align_x(iced::alignment::Horizontal::Right),
        );
    let pressed = button(container(line).padding([0, 12]).height(ROW_HIGH).center_y(ROW_HIGH))
        .padding(0)
        .width(Length::Fill)
        .style(move |_, status| {
            let lit = matches!(status, button::Status::Hovered | button::Status::Pressed);
            let alpha = if lit { 0.9 } else { 0.5 } * k;
            let fill = theme::mix_color(Color::from_rgba(0.055, 0.025, 0.033, alpha), Color::from_rgba(0.022, 0.052, 0.064, alpha), theme::winter_t());
            button::Style {
                background: Some(Background::Color(fill)),
                text_color: INK,
                border: Border { radius: 10.0.into(), ..Border::default() },
                shadow: Shadow::default(),
                snap: true,
            }
        });
    let _ = index;
    match &poster.scored {
        Some(scored) => pressed.on_press(Message::Read(screen::Reading::Score(scored.clone()))).into(),
        None => pressed.into(),
    }
}

fn best_plays<'a>(ground: &Ground<'a>, whose: &Whose<'a>, wide: f32, t: f32) -> Element<'a, Message> {
    let w = ground.words;
    let posters = posters_of(ground, whose);
    let head = caption(w.t("best-plays"));
    if posters.is_empty() {
        let k = ui::fade();
        let inner = container(
            row![
                crate::glyphs::glyph(crate::glyphs::Icon::Star, 14.0, FAINT),
                text(w.t("best-plays-empty")).font(theme::SANS).size(12.5).color(ui::faded(MUTED)),
            ]
            .spacing(8)
            .align_y(iced::Center),
        )
        .width(Length::Fill)
        .padding([18, 16])
        .center_x(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.02 * k))),
            border: Border { radius: 10.0.into(), ..Border::default() },
            ..container::Style::default()
        });
        return slab(column![head, inner].spacing(10), [14, 16]).into();
    }
    let mut list = column![head].spacing(6);
    for (at, poster) in posters.iter().enumerate() {
        list = list.push(play_row(ground, at, poster, wide, ui::tally(t, 0.2 + 0.05 * at as f32)));
    }
    slab(list, [14, 16]).into()
}

fn grades<'a>(ground: &Ground<'a>, card: &wire::Card) -> Element<'a, Message> {
    let w = ground.words;
    let g = &card.grade_counts;
    let entries = [("A", g.a, theme::GRADE_A), ("S", g.s, theme::GRADE_S), ("S", g.sh, theme::GRADE_S_SILVER), ("SS", g.ss, theme::GRADE_SS), ("SS", g.ssh, theme::GRADE_SS_SILVER)];
    let total: f64 = entries.iter().map(|e| e.1.max(0.0)).sum();
    let share = |n: f64| screen::decimal(w, (n / total.max(1.0) * 100.0) as f32, 1) + "%";
    let mut tiles = row![].spacing(5);
    let mut bar = row![].spacing(2).height(8.0);
    for (index, (letter, n, colour)) in entries.iter().enumerate() {
        let on = ground.grade_hover == Some(index);
        let dim = ground.grade_hover.is_some() && !on;
        let colour = *colour;
        let tile = ui::fading(if dim { 0.5 } else { 1.0 }, || -> Element<'a, Message> {
            let k = ui::fade();
            container(
                column![
                    text(letter.to_string()).font(theme::SANS_SEMI).size(20.0).color(ui::faded(colour)),
                    text(w.lang().group(*n as u64)).font(theme::SANS_SEMI).size(13.0).color(ui::faded(INK)),
                    ui::mono_small(share(*n), if on { INK } else { FAINT }),
                ]
                .spacing(1)
                .align_x(iced::alignment::Horizontal::Center),
            )
            .padding([8, 0])
            .center_x(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(if on { Color { a: 0.1 * k, ..colour } } else { Color::from_rgba(0.0, 0.0, 0.0, 0.18 * k) })),
                border: crate::theme::edge(if on { Color { a: 0.5 * k, ..colour } } else { Color::from_rgba(1.0, 1.0, 1.0, 0.012 * k) }, 1.0, 10.0),
                shadow: if on { Shadow { color: Color { a: 0.3 * k, ..colour }, offset: Vector::ZERO, blur_radius: 14.0 } } else { Shadow::default() },
                ..container::Style::default()
            })
            .into()
        });
        tiles = tiles.push(mouse_area(container(tile).width(Length::FillPortion(1))).on_enter(Message::GradeHover(Some(index))));
        if *n > 0.0 {
            let alpha = ui::fade() * if dim { 0.25 } else { 1.0 };
            bar = bar.push(container(Space::new().height(8.0)).width(Length::FillPortion((*n as u16).max(1))).style(move |_| container::Style { background: Some(Background::Color(Color { a: alpha, ..colour })), border: Border { radius: 4.0.into(), ..Border::default() }, ..container::Style::default() }));
        }
    }
    let body = column![caption(w.t("card-grades")), tiles, bar.width(Length::Fill)].spacing(10);
    mouse_area(slab(body, [14, 16])).on_exit(Message::GradeHover(None)).into()
}

fn chip_style(colour: Color, held: bool, on: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let lit = on || matches!(status, button::Status::Hovered);
        button::Style {
            background: Some(Background::Color(if held { Color { a: if lit { 0.2 } else { 0.1 }, ..colour } } else { Color::TRANSPARENT })),
            text_color: if held { colour } else { FAINT },
            border: crate::theme::edge(Color { a: if lit { 0.9 } else if held { 0.4 } else { 0.25 }, ..colour }, 1.0, 8.0),
            shadow: if on { Shadow { color: Color { a: 0.35, ..colour }, offset: Vector::ZERO, blur_radius: 12.0 } } else { Shadow::default() },
            snap: true,
        }
    }
}

fn titles<'a>(ground: &Ground<'a>, whose: &Whose<'a>) -> Element<'a, Message> {
    let you = whose.person;
    let w = ground.words;
    let catalog = ground.catalog;
    let held = |title: &Title| you.titles.iter().any(|code| *code == title.code);
    let mut bars = row![].spacing(3);
    for rarity in Rarity::ALL {
        let all = catalog.titles.iter().filter(|t| t.rarity == rarity).count();
        if all == 0 {
            continue;
        }
        let got = catalog.titles.iter().filter(|t| t.rarity == rarity && held(t)).count();
        let colour = rarity.colour();
        let k = ui::fade();
        let fill = ((got as f32 / all as f32) * 100.0).round() as u16;
        let mut inner = row![].height(6.0);
        if fill > 0 {
            inner = inner.push(container(Space::new().height(6.0)).width(Length::FillPortion(fill)).style(move |_| container::Style { background: Some(Background::Color(Color { a: k, ..colour })), border: Border { radius: 3.0.into(), ..Border::default() }, ..container::Style::default() }));
        }
        if fill < 100 {
            inner = inner.push(Space::new().width(Length::FillPortion(100 - fill)).height(6.0));
        }
        bars = bars.push(container(inner).width(Length::FillPortion(all as u16)).style(move |_| container::Style { background: Some(Background::Color(Color { a: 0.15 * k, ..colour })), border: Border { radius: 3.0.into(), ..Border::default() }, ..container::Style::default() }));
    }
    let mut tiles = row![].spacing(5);
    for rarity in Rarity::ALL {
        let all = catalog.titles.iter().filter(|t| t.rarity == rarity).count();
        if all == 0 {
            continue;
        }
        let got = catalog.titles.iter().filter(|t| t.rarity == rarity && held(t)).count();
        let colour = rarity.colour();
        let k = ui::fade();
        let tile = container(
            column![
                text(got.to_string()).font(theme::SANS_SEMI).size(20.0).color(ui::faded(if got > 0 { colour } else { FAINT })),
                ui::mono_small(format!("{}%", (got as f32 / all as f32 * 100.0).round()), FAINT),
            ]
            .spacing(1)
            .align_x(iced::alignment::Horizontal::Center),
        )
        .padding([8, 0])
        .center_x(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.18 * k))),
            border: crate::theme::edge(Color::from_rgba(1.0, 1.0, 1.0, 0.012 * k), 1.0, 10.0),
            ..container::Style::default()
        });
        tiles = tiles.push(container(ui::tip(tile, w.t(rarity.key()))).width(Length::FillPortion(1)));
    }
    let body: Element<'a, Message> = column![caption(w.t("community-titles")), tiles, bars.width(Length::Fill)].spacing(10).into();
    let body: Element<'a, Message> = if you.you { mouse_area(body).on_press(Message::Go(screen::Section::Titles, None)).interaction(mouse::Interaction::Pointer).into() } else { body };
    slab(body, [14, 16]).into()
}

pub fn wear_button<'a>(ground: &Ground<'a>, you: &crate::community::Person, title: &Title) -> Element<'a, Message> {
    if ground.section != crate::community_screen::Section::Titles {
        return Space::new().width(0.0).into();
    }
    wear_button_anywhere(ground, you, title)
}

pub fn wear_button_anywhere<'a>(ground: &Ground<'a>, you: &crate::community::Person, title: &Title) -> Element<'a, Message> {
    let w = ground.words;
    if !you.you || !you.titles.iter().any(|code| *code == title.code) {
        return Space::new().width(0.0).into();
    }
    let worn = crate::community_screen::worn_sub_title(ground, you).is_none() && you.title.as_deref() == Some(title.code.as_str());
    let (words, press) = if worn { (w.t("take-off-title"), Message::Wear(None)) } else { (w.t("wear-title"), Message::Wear(Some(title.code.clone()))) };
    ui::hover(
        button(text(words).font(theme::SANS_SEMI).size(11.5))
            .padding([4, 11])
            .style(ui::button_faded(ui::calm(chip_style(title.rarity.colour(), true, worn))))
            .on_press(press),
        ui::Glow::tile(theme::CONTROL_RADIUS).edge(Color { a: 0.45, ..title.rarity.colour() }),
    )
    .into()
}

const HEAT_PAD: f32 = 2.0;

fn activity_days(first: i64, played: &[(i64, u32)]) -> [u32; 91] {
    let mut days = [0u32; 91];
    for &(at, count) in played {
        let offset = at.saturating_sub(first);
        if !(-DAY / 2..91 * DAY).contains(&offset) { continue; }
        // Match the nearest UTC day, excluding exact half-day ties.
        if offset.rem_euclid(DAY) == DAY / 2 { continue; }
        let index = (offset + DAY / 2).div_euclid(DAY);
        if let Some(total) = days.get_mut(index as usize) {
            *total = total.saturating_add(count);
        }
    }
    days
}

fn activity<'a>(ground: &Ground<'a>, whose: &Whose<'a>, wide: f32) -> Element<'a, Message> {
    let w = ground.words;
    let today = ground.now_unix - ground.now_unix.rem_euclid(DAY);
    let first = today - 90 * DAY;
    let played = whose.me.map(|me| me.activity.as_slice()).unwrap_or_default();
    let days = activity_days(first, played);
    let heat = Element::new(Heat {
        height: heat_height(wide - 32.0), days, first, now: ground.now_unix, words: w,
        less: w.t("less"), more: w.t("more"), alpha: ui::fade(),
    });
    let head = caption(w.t("activity-head"));
    slab(column![head, heat].spacing(10), [14, 16]).into()
}

pub struct Whose<'a> {
    pub at: usize,
    pub person: &'a Person,
    pub card: Cow<'a, wire::Card>,
    pub me: Option<&'a crate::community::Me>,
}

pub(crate) fn own_card<'a>(ground: &Ground<'a>) -> Option<Cow<'a, wire::Card>> {
    ground.card.map(Cow::Borrowed).or_else(|| ground.catalog.card_of().map(Cow::Owned))
}

impl Whose<'_> {
    // The community snapshot can be fresher than the saved osu! card.
    // Read the six displayed values without copying scores and rank history.
    fn current(&self, metric: Metric) -> f64 {
        let (person, card) = (self.person, &self.card);
        match metric {
            Metric::Pp if person.pp > 0 => f64::from(person.pp),
            Metric::Pp => card.pp,
            Metric::Rank if person.rank > 0 => f64::from(person.rank),
            Metric::Rank => card.global_rank,
            Metric::CountryRank => card.country_rank,
            Metric::Accuracy if person.accuracy > 0.0 => f64::from(person.accuracy),
            Metric::Accuracy => card.accuracy,
            Metric::Plays if person.plays > 0 => f64::from(person.plays),
            Metric::Plays => card.play_count,
            Metric::Hours => {
                let hours = card.play_seconds / 3600.0;
                if person.hours > 0 && hours.floor() != f64::from(person.hours) {
                    f64::from(person.hours)
                } else {
                    hours
                }
            }
        }
    }
}

pub fn card_from(person: &Person) -> wire::Card {
    wire::Card {
        username: person.name.clone(),
        pp: f64::from(person.pp),
        global_rank: f64::from(person.rank),
        accuracy: f64::from(person.accuracy),
        play_count: f64::from(person.plays),
        play_seconds: f64::from(person.hours) * 3600.0,
        ranked_score: person.score as f64,
        level: f64::from(person.level),
        country: person.country.clone(),
        avatar_url: person.avatar.clone(),
        cover_url: person.cover.clone(),
        grade_counts: wire::Grades { ss: f64::from(person.ss), s: f64::from(person.s), ..wire::Grades::default() },
        ..wire::Card::default()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Block {
    Identity,
    Places,
    Grades,
    Titles,
    Activity,
    Metrics,
    Chart,
    Best,
}

fn plan_outside(width: f32) -> Vec<Lane<Block>> {
    plan(width)
        .into_iter()
        .map(|mut lane| {
            lane.keys.retain(|key| *key != Block::Activity);
            if let Some(at) = lane.keys.iter().position(|key| *key == Block::Places) {
                lane.keys[at] = Block::Activity;
            }
            lane
        })
        .collect()
}

fn plan(width: f32) -> Vec<Lane<Block>> {
    use Block::*;
    let room = width.min(1880.0);
    let x = ((width - room) / 2.0).max(0.0);
    let left = (room * 0.21).clamp(LEFT, SIDE_MOST);
    if room >= LEFT + RIGHT + 540.0 + 32.0 {
        let right = (room * 0.21).clamp(RIGHT, SIDE_MOST);
        let middle = room - left - right - 32.0;
        vec![Lane::stack(x, left, [Identity, Places]), Lane::stack(x + left + 16.0, middle, [Metrics, Chart, Best]), Lane::stack(x + left + middle + 32.0, right, [Grades, Titles, Activity])]
    } else {
        let middle = room - left - 16.0;
        vec![Lane::stack(x, left, [Identity, Places, Grades, Activity]), Lane::stack(x + left + 16.0, middle, [Metrics, Chart, Best, Titles])]
    }
}

fn profile_scale(progress: f32) -> f32 {
    1.0 - (1.0 - crate::unfold::RESTING_SCALE) * (1.0 - progress)
}

pub fn columns<'a>(ground: &Ground<'a>, whose: &Whose<'a>, room: f32, t: f32, progress: f32) -> Element<'a, Message> {
    let in_group = ground.catalog.member_in_group(whose.at) && ground.catalog.in_group(whose.person);
    let shape: fn(f32) -> Vec<Lane<Block>> = if in_group { plan } else { plan_outside };
    let planned = shape(room);
    let mut pieces = Vec::new();
    for lane in &planned {
        let wide = lane.width;
        for block in &lane.keys {
            let piece = match block {
                Block::Identity => identity(ground, whose),
                Block::Places => places(ground, whose, t),
                Block::Grades => grades(ground, &whose.card),
                Block::Titles => titles(ground, whose),
                Block::Activity => activity(ground, whose, wide),
                Block::Metrics => metrics(ground, whose, wide, t),
                Block::Chart => chart(ground, whose, t),
                Block::Best => best_plays(ground, whose, wide, t),
            };
            pieces.push((*block, piece));
        }
    }
    lanes::lanes(pieces, shape).frame_scale(profile_scale(progress)).spacing(14.0).room(2.0, 28.0).into()
}

pub fn view<'a>(ground: &Ground<'a>) -> Element<'a, Message> {
    let w = ground.words;
    let Some(at) = ground.catalog.people.iter().position(|p| p.you) else {
        return screen::empty_panel(crate::glyphs::Icon::Person, w.t("profile-empty-title"), Some(w.t("profile-empty-note")));
    };
    let person = &ground.catalog.people[at];
    let Some(card) = own_card(ground) else {
        return screen::empty_panel(crate::glyphs::Icon::Person, w.t("profile-empty-title"), Some(w.t("profile-empty-note")));
    };
    let whose = Whose { at, person, card, me: ground.catalog.me.as_ref() };
    container(columns(ground, &whose, ground.width - 80.0, ground.section_t, 1.0)).padding(Padding { top: 4.0, right: 40.0, bottom: 0.0, left: 40.0 }).width(Length::Fill).height(Length::Fill).into()
}

#[cfg(test)]
mod chart_tests {
    use super::*;

    #[test]
    fn profile_metrics_use_fresh_values_without_mutating_the_saved_card() {
        let card = wire::Card {
            pp: 100., global_rank: 400., country_rank: 88., accuracy: 95.,
            play_count: 12., play_seconds: 3.5 * 3600., ..Default::default()
        };
        let values = |person: &Person| {
            let shown = Whose { at: 0, person, card: Cow::Borrowed(&card), me: None };
            Metric::ALL.map(|metric| shown.current(metric))
        };
        let mut member = Person { pp: 120, rank: 300, accuracy: 98.5, plays: 14, hours: 3, ..Default::default() };
        assert_eq!(values(&member), [120., 300., 88., 98.5, 14., 3.5]);
        member.hours = 4;
        assert_eq!(values(&member)[5], 4.);
        assert_eq!(values(&Person::default()), [100., 400., 88., 95., 12., 3.5]);
    }

    #[cfg(feature = "gpu-tests")]
    #[test]
    fn a_bright_picture_never_shows_as_a_thin_light_edge_around_its_shade() {
        let white = iced::widget::image::Handle::from_rgba(32, 32, [255, 255, 255, 255].repeat(32 * 32));
        let round = 14.0;
        let card = container(ui::veiled::<()>(white, round, Color::from_rgb(0.05, 0.03, 0.04), 0.5, 0.9, 0.98)).width(200).height(120);
        let page: Element<'_, ()> = container(card).padding(20).width(240).height(160).style(|_| container::Style {
            background: Some(Background::Color(Color::BLACK)),
            ..container::Style::default()
        }).into();
        let mut ui = iced_test::Simulator::with_size(crate::settings(), iced::Size::new(240.0, 160.0), page);
        let stem = std::env::temp_dir().join(format!("dossier-light-edge-{}", std::process::id()));
        ui.snapshot(&theme::theme()).unwrap().matches_image(&stem).unwrap();
        let picture = image::open(crate::gallery::written_as(&stem)).unwrap().to_rgba8();
        let scale = picture.width() / 240;
        let light = |x: u32, y: u32| { let p = picture.get_pixel(x * scale, y * scale).0; u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]) };
        for (x0, x1) in [(18, 34), (206, 222)] {
            for y in 124..=142 {
                let inner = light(120, y.min(136));
                for x in x0..=x1 {
                    assert!(light(x, y) <= inner + 12, "a light edge at {x},{y}: {} over {inner}", light(x, y));
                }
            }
        }
    }

    #[cfg(feature = "gpu-tests")]
    #[test]
    fn a_picture_rounds_only_the_corners_it_is_asked_to() {
        let white = iced::widget::image::Handle::from_rgba(32, 32, [255, 255, 255, 255].repeat(32 * 32));
        let top = iced::border::Radius { top_left: 16.0, top_right: 16.0, bottom_right: 0.0, bottom_left: 0.0 };
        let page: Element<'_, ()> = container(iced::widget::image(white).content_fit(iced::ContentFit::Fill).width(200).height(120).border_radius(top)).padding(20).width(240).height(160).style(|_| container::Style {
            background: Some(Background::Color(Color::BLACK)),
            ..container::Style::default()
        }).into();
        let mut ui = iced_test::Simulator::with_size(crate::settings(), iced::Size::new(240.0, 160.0), page);
        let stem = std::env::temp_dir().join(format!("dossier-corners-{}", std::process::id()));
        ui.snapshot(&theme::theme()).unwrap().matches_image(&stem).unwrap();
        let picture = image::open(crate::gallery::written_as(&stem)).unwrap().to_rgba8();
        let scale = picture.width() / 240;
        let light = |x: u32, y: u32| { let p = picture.get_pixel(x * scale, y * scale).0; u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]) };
        for x in [21, 218] {
            assert!(light(x, 21) < 100, "the top corner at {x} is rounded");
            assert!(light(x, 138) > 600, "the bottom corner at {x} stays square");
        }
    }

    #[test]
    fn profile_covers_are_prepared_once_and_never_appear_on_another_player() {
        let mut cache = Backdrops::default();
        let cover = |c| CoverImage::from_rgba(16, 16, vec![c; 16 * 16 * 4]);
        let (one, two) = (cover(100), cover(200));
        assert!(cache.picture(&one, 120., 20.).is_none());
        assert!(cache.waiting());
        let work = cache.next().unwrap();
        assert!(cache.picture(&one, 120., 20.).is_none());
        assert!(cache.picture(&two, 120., 20.).is_none());
        assert!(cache.next().is_none());
        let (key, picture) = work();
        cache.finish(key, picture);
        assert!(cache.picture(&one, 120., 20.).is_some());
        assert!(cache.picture(&two, 120., 20.).is_none());
        let (key, picture) = cache.next().unwrap()();
        cache.finish(key, picture);
        assert!(!cache.waiting());
        assert!(cache.picture(&two, 120., 20.).is_some());
    }

    #[test]
    fn arriving_profile_cover_preserves_the_page_tree() {
        use iced::advanced::widget::{Tree, tree::State};
        let art = CoverImage::from_rgba(16, 8, [32, 64, 128, 255].repeat(128));
        let mut cache = Backdrops::default();
        let page = |cache: &Backdrops| backdropped(cache, Some(&art), 200., PROFILE_RADIUS, 0.5,
            Space::new().width(Length::Fill).height(Length::Fill).into());
        let mut tree = Tree::new(&page(&cache));
        tree.children[1].state = State::new(71u32);
        let (key, image) = cache.next().unwrap()();
        assert!(image.is_some());
        cache.finish(key, image);
        tree.diff(&page(&cache));
        assert_eq!(*tree.children[1].state.downcast_ref::<u32>(), 71);
    }

    #[test]
    fn the_profile_backdrop_is_the_dimmed_cover_fading_away_at_the_bottom_and_the_sides() {
        let handle = iced::widget::image::Handle::from_rgba(64, 32, [255, 255, 255, 255].repeat(64 * 32));
        let Some(iced::widget::image::Handle::Rgba { width, height, pixels, .. }) = backdrop_picture(&handle, 400.0, 20.0, false) else {
            panic!("a backdrop of raw pixels");
        };
        let alpha = |x: u32, y: u32| pixels[((y * width + x) * 4 + 3) as usize];
        let red = |x: u32, y: u32| pixels[((y * width + x) * 4) as usize];
        assert!(alpha(width / 2, height / 5) > 150, "the upper middle shows the cover");
        assert!(red(width / 2, height / 5) < 140, "and it is dimmed");
        assert!(alpha(width / 2, height - 1) < alpha(width / 2, 0), "it quietens towards the bottom");
        assert!(alpha(width / 2, height - 1) > 60, "but reaches the whole panel");
        assert!(alpha(0, height / 5) > 150, "and its sides");
    }

    #[test]
    fn activity_bins_keep_nearest_days_and_exclude_ties() {
        let days = activity_days(0, &[
            (i64::MIN, 1), (-DAY / 2, 1), (-1, 2), (1, 3), (DAY / 2, 1),
            (DAY / 2 + 1, 4), (90 * DAY, 6), (91 * DAY, 1), (i64::MAX, 1),
        ]);
        assert_eq!((days[0], days[1], days[90]), (5, 4, 6));
        assert_eq!(days.iter().sum::<u32>(), 15);
    }

    #[test]
    fn activity_cells_stay_small_and_hover_only_real_squares() {
        let words = crate::lang::Words::new(crate::lang::Lang::En);
        let heat = Heat { height: heat_height(296.0), days: [0; 91], first: 0, now: 0, words: &words, less: String::new(), more: String::new(), alpha: 1.0 };
        for width in [232.0, 296.0, 500.0, 900.0] {
            let cell = heat_cell(width);
            let left = heat_left(width);
            let bounds = Rectangle::with_size(iced::Size::new(width, heat_height(width)));
            assert!(cell <= CELL_MOST);
            assert!((2.0 * left + 13.0 * cell + 12.0 * CELL_GAP - width).abs() < 0.001);
            assert_eq!(heat.cell_at(bounds, Point::new(left + cell / 2.0, HEAT_PAD + cell / 2.0)), Some(0));
            assert_eq!(heat.cell_at(bounds, Point::new(width - left - cell / 2.0, HEAT_PAD + 6.0 * (cell + CELL_GAP) + cell / 2.0)), Some(90));
            for point in [Point::ORIGIN, Point::new(left + cell + 1.0, HEAT_PAD + 1.0), Point::new(left + 1.0, bounds.height - 5.0)] {
                assert_eq!(heat.cell_at(bounds, point), None, "padding, gaps and legend must not show a day's tooltip");
            }
        }
    }

    #[cfg(feature = "gpu-tests")]
    #[test]
    fn the_activity_legend_stays_on_one_line_and_scrolling_updates_hover() {
        use iced::advanced::{renderer::Headless, Renderer as _};
        use iced::Size;
        let mut renderer = iced_test::futures::futures::executor::block_on(
            <Renderer as Headless>::new(theme::SANS, iced::Pixels(14.), Some("wgpu")),
        ).unwrap();
        let words = crate::lang::Words::new(crate::lang::Lang::Ru);
        for (width, scale) in [(232., 1.), (296., 1.5), (348., 2.)] {
            let height = heat_height(width);
            let mut heat = Heat {
                height, days: [1; 91], first: 0, now: 90 * DAY, words: &words,
                less: words.t("less"), more: words.t("more"), alpha: 1.,
            };
            let mut tree = Tree::new(&heat as &dyn Widget<Message, Theme, Renderer>);
            let size = Size::new(width, height);
            let node = heat.layout(&mut tree, &renderer, &layout::Limits::new(Size::ZERO, size));
            let viewport = Rectangle::with_size(size);
            let cursor = mouse::Cursor::Available(Point::new(heat_left(width) + 4., HEAT_PAD + 4.));
            let mut messages = Vec::new();
            for (clip, expected) in [(viewport, Some(0)), (viewport + Vector::new(0., 15.), None)] {
                heat.update(&mut tree, &iced::Event::Window(iced::window::Event::RedrawRequested(std::time::Instant::now())),
                    Layout::new(&node), cursor, &renderer, &mut iced::advanced::clipboard::Null,
                    &mut Shell::new(&mut messages), &clip);
                assert_eq!(tree.state.downcast_ref::<Hover>().at, expected);
            }
            assert!(messages.is_empty());
            renderer.reset(viewport);
            heat.draw(&tree, &mut renderer, &theme::theme(), &renderer::Style::default(),
                Layout::new(&node), mouse::Cursor::Unavailable, &viewport);
            let pixels = Size::new((width * scale).ceil() as u32, (height * scale).ceil() as u32);
            let data = Headless::screenshot(&mut renderer, pixels, scale, Color::BLACK);
            let right = width - heat_left(width);
            let legend = right - 5.0 * 13.0 - 4.0 - heat.more.chars().count() as f32 * 6.0;
            for (from, to) in [(legend - 60., legend - 5.), (right - 42., right)] {
                let mut xs = data.chunks_exact(4).enumerate().filter_map(|(index, rgba)| {
                    let x = (index % pixels.width as usize) as f32 / scale;
                    let y = (index / pixels.width as usize) as f32 / scale;
                    (x >= from && x < to && y > height - 16. && rgba[..3].iter().any(|&c| c > 55)).then_some(x)
                });
                let first = xs.next().expect("visible legend");
                let (left, right) = xs.fold((first, first), |(l, r), x| (l.min(x), r.max(x)));
                assert!(right - left > 18., "a label wrapped into a column at {width} x {scale}");
            }
        }
    }

    fn sample(words: &crate::lang::Words, reveal: f32) -> Chart<'_> {
        Chart {
            points: vec![(0.0, 0.8), (0.5, 0.2), (1.0, 0.6)],
            tips: vec![(0, 10.0); 3], words, metric: Metric::Pp, now: 0,
            marks: ["1".into(), "2".into(), "3".into(), "4".into()],
            empty: String::new(), alpha: 1.0, reveal,
        }
    }

    #[test]
    fn chart_hover_cannot_use_hidden_or_stale_points() {
        let words = crate::lang::Words::new(crate::lang::Lang::En);
        let mut chart = sample(&words, 0.5);
        assert_eq!(chart.visible_hover(Some(1)), Some(1));
        assert_eq!(chart.visible_hover(Some(2)), None);
        chart.reveal = 1.0;
        assert_eq!(chart.visible_hover(Some(2)), Some(2));
        chart.points.truncate(2);
        assert_eq!(chart.visible_hover(Some(2)), None);
        chart.tips.clear();
        assert_eq!(chart.visible_hover(Some(0)), None);
    }

    #[cfg(feature = "gpu-tests")]
    #[test]
    fn chart_reveals_the_curve_without_hiding_date_labels() {
        use iced_test::Simulator;
        let mut images = Vec::new();
        for (index, reveal) in [0.0, 0.5, 1.0].into_iter().enumerate() {
            let words = crate::lang::Words::new(crate::lang::Lang::En);
            let canvas = Canvas::new(sample(&words, reveal)).width(360).height(200);
            let mut ui = Simulator::with_size(crate::settings(), iced::Size::new(360.0, 200.0), canvas);
            let stem = std::env::temp_dir().join(format!("dossier-chart-reveal-{}-{index}", std::process::id()));
            ui.snapshot(&theme::theme()).unwrap().matches_image(&stem).unwrap();
            let path = crate::gallery::written_as(&stem);
            images.push(image::open(&path).unwrap().to_rgba8());
            std::fs::remove_file(path).unwrap();
        }
        let scale = images[0].width() / 360;
        let red = |image: &image::RgbaImage, from: u32, to: u32| {
            (from * scale..to * scale).flat_map(|x| (10 * scale..178 * scale).map(move |y| (x, y)))
                .filter(|(x, y)| { let p = image.get_pixel(*x, *y); p[0] > 100 && u16::from(p[0]) > u16::from(p[1]) * 2 && u16::from(p[0]) > u16::from(p[2]) * 2 }).count()
        };
        assert_eq!(red(&images[0], 0, 360), 0);
        assert!(red(&images[1], 0, 180) > 100);
        assert_eq!(red(&images[1], 190, 360), 0);
        assert!(red(&images[2], 190, 360) > 100);
        for image in &images[1..] {
            assert_eq!(image::imageops::crop_imm(image, 0, 180 * scale, image.width(), 20 * scale).to_image(), image::imageops::crop_imm(&images[0], 0, 180 * scale, image.width(), 20 * scale).to_image());
        }
    }
}

#[cfg(test)]
mod age_tests {
    #[test]
    fn a_climb_from_the_bottom_of_a_new_account_is_not_told_as_a_movement() {
        let words = crate::lang::Words::new(crate::lang::Lang::En);
        let from = |first: f64, last: f64| super::Series { points: vec![(0, first), (1, last)], lower_better: true };
        assert!(super::delta(&words, super::Metric::Rank, &from(23_681_434.0, 932_068.0)).is_none());
        assert!(super::delta(&words, super::Metric::Rank, &from(23_681_434.0, 829_422.0)).is_none());
        assert!(super::delta(&words, super::Metric::CountryRank, &from(400_000.0, 9_000.0)).is_none());
        assert_eq!(super::delta(&words, super::Metric::Rank, &from(950_000.0, 932_068.0)).map(|(_, better)| better), Some(true));
        assert_eq!(super::delta(&words, super::Metric::Rank, &from(900_000.0, 932_068.0)).map(|(_, better)| better), Some(false));
    }

    #[test]
    fn a_young_account_is_told_in_months_and_never_as_zero_years() {
        let words = crate::lang::Words::new(crate::lang::Lang::Ru);
        let now = 2_000_000_000;
        let day = super::DAY;
        assert_eq!(super::years(&words, 0, now), None);
        assert_eq!(super::years(&words, now - 5 * day, now), Some(words.t("under-a-month")));
        assert_eq!(super::years(&words, now - 95 * day, now), Some(words.n("months", 3)));
        assert_eq!(super::years(&words, now - 364 * day, now), Some(words.n("months", 11)));
        assert_eq!(super::years(&words, now - 800 * day, now), Some(words.n("years", 2)));
        assert_eq!(words.n("months", 3), "3 месяца");
    }

    #[test]
    fn country_rank_merges_earlier_local_samples_with_new_server_snapshots() {
        let day = super::DAY;
        let now = 20_000 * day + 43_200;
        let since = now - 30 * day;
        let samples = vec![
            (now - 5 * day, 4_800.0),
            (now - 2 * day, 4_650.0),
            (now - 600, 4_600.0),
        ];
        // Server just started recording country_rank today (1 point)
        let server = vec![(now - 1_200, 4_590.0)];
        let merged = super::merge_country_rank_points(server, &samples, since, now);
        assert_eq!(merged, vec![
            (now - 5 * day, 4_800.0),
            (now - 2 * day, 4_650.0),
            (now - 1_200, 4_590.0),
        ]);
    }
}
