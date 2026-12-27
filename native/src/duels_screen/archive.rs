use super::{bold, names, player_face, strong, words, Effect, Message as Parent, Running, FAINT, INK, LOST, MUTED, WON};
use crate::button::button;
use crate::duel_view::slot_tag;
use crate::duels::{ArchivePage, ArchiveQuery, Overview, Played, ResultSheet, Seat};
use crate::glyphs::{glyph, Icon};
use crate::lang::Words;
use crate::{theme, ui};
use iced::widget::{canvas, column, container, image, row, scrollable, text, Space};
use iced::{Alignment, Color, Element, Length, Padding, Point};

type View<'a> = Element<'a, Parent>;

mod detail;
mod history;
mod layout;
mod state;
mod stats;
#[cfg(test)]
mod tests;

pub(crate) use state::COVER_PIXELS;
pub use state::{Message, RequestId, State, StatsMetric, Tab};
pub(crate) const LIST_ID: &str = "duels-archive-list";

impl State {
    pub(super) fn view<'a>(&self, state: &super::State, w: &Words, now: i64, wide: f32) -> Option<View<'a>> {
        let viewer = self
            .overview
            .as_ref()
            .map(|o| o.player)
            .or(state.player)
            .or_else(|| state.me.as_ref()?.player);
        let ctx = Context {
            state,
            w,
            now,
            viewer,
            wide: wide.min(1260.),
        };
        let page = match &self.page {
            state::Page::Closed => return None,
            state::Page::History => ctx.history(),
            state::Page::Result(selected) => ctx.detail(selected),
        };
        let back_label = if self.selected().is_some_and(|s| s.from_history) {
            w.t("duels-history")
        } else {
            w.t("back")
        };
        let footer = row![ui::back_button(back_label, Parent::Archive(Message::Back)), ui::grow()].align_y(Alignment::Center);
        let shell = column![container(page).width(Length::Fill).height(Length::Fill), footer]
            .spacing(12)
            .height(Length::Fill);
        Some(
            container(shell)
                .max_width(1260)
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
        )
    }
}

struct Context<'a> {
    state: &'a super::State,
    w: &'a Words,
    now: i64,
    viewer: Option<i64>,
    wide: f32,
}

pub(super) fn player_colour(p: &Seat) -> Color {
    match p.side.as_deref() {
        Some("A" | "B") => super::side_colour(p.side.as_deref()),
        _ => INK,
    }
}

fn label(p: &Seat) -> String {
    p.name
        .clone()
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| p.player.to_string())
}

fn when(d: &Running, now: i64) -> Option<i64> {
    d.finished_at
        .as_deref()
        .and_then(crate::clock::parse_rfc3339_seconds)
        .or_else(|| d.seconds_ago.map(|ago| now.saturating_sub(ago)))
}

fn ordered(d: &Running, viewer: Option<i64>) -> Option<(&Seat, &Seat, u32, u32)> {
    let [a, b] = d.players.as_slice() else { return None };
    let (a, b) = if a.side.as_deref() == Some("B") || b.side.as_deref() == Some("A") {
        (b, a)
    } else {
        (a, b)
    };
    Some(if viewer == Some(b.player) {
        (b, a, d.wins.b, d.wins.a)
    } else {
        (a, b, d.wins.a, d.wins.b)
    })
}

fn plate(fill: Color, radius: f32) -> impl Fn(&iced::Theme) -> container::Style {
    let fill = ui::faded(fill);
    move |_| container::Style {
        background: Some(fill.into()),
        border: iced::Border::default().rounded(radius),
        ..Default::default()
    }
}

fn tint_pill<'a>(inside: impl Into<View<'a>>, tint: Color) -> View<'a> {
    container(inside)
        .padding([4, 9])
        .style(plate(Color { a: 0.16, ..tint }, 7.))
        .into()
}

fn panel<'a>(inside: impl Into<View<'a>>) -> View<'a> {
    container(inside)
        .width(Length::Fill)
        .padding(20)
        .style(super::slab_faded())
        .into()
}

fn clipped_aligned<'a>(s: String, size: f32, colour: Color, right: bool) -> View<'a> {
    container(
        text(s)
            .size(size)
            .font(theme::SANS_SEMI)
            .color(ui::faded(colour))
            .wrapping(text::Wrapping::None),
    )
    .width(Length::Fill)
    .align_x(if right { Alignment::End } else { Alignment::Start })
    .clip(true)
    .into()
}

fn clipped<'a>(s: String, size: f32, colour: Color) -> View<'a> {
    clipped_aligned(s, size, colour, false)
}

fn title_with_version<'a>(title: String, version: Option<&str>, size: f32, colour: Color) -> View<'a> {
    let mut line = row![text(title)
        .size(size)
        .font(theme::SANS_SEMI)
        .color(ui::faded(colour))
        .wrapping(text::Wrapping::None),]
    .spacing(6)
    .align_y(Alignment::Center);
    if let Some(ver) = version.map(str::trim).filter(|v| !v.is_empty()) {
        line = line.push(
            text(ver.to_owned())
                .size((size - 2.).max(11.5))
                .font(theme::SANS)
                .color(ui::faded(MUTED))
                .wrapping(text::Wrapping::None),
        );
    }
    container(line).width(Length::Fill).clip(true).into()
}

fn signed(diff: i64) -> String {
    format!("{diff:+}").replace('-', "−")
}
fn tone(diff: i64) -> Color {
    if diff > 0 {
        WON
    } else if diff < 0 {
        LOST
    } else {
        MUTED
    }
}

impl Context<'_> {
    fn art(&self, set: Option<i64>) -> Option<image::Handle> {
        let id = set?;
        self.state
            .archive
            .covers
            .get(&id)
            .or_else(|| self.state.covers.get(&id))
            .cloned()
    }

    fn backdrop<'a>(&self, front: View<'a>, set: Option<i64>, radius: f32, hero: bool) -> View<'a> {
        let surface: View = if let Some(pic) = self.art(set) {
            let k = ui::fade();
            let ground = theme::ground();
            let (s0, s1, s2) = if hero { (0.80, 0.64, 0.80) } else { (0.86, 0.72, 0.88) };
            let veil = iced::Background::Gradient(iced::Gradient::Linear(
                iced::gradient::Linear::new(iced::Radians(std::f32::consts::FRAC_PI_2))
                    .add_stop(0.0, Color { a: s0 * k, ..ground })
                    .add_stop(0.5, Color { a: s1 * k, ..ground })
                    .add_stop(1.0, Color { a: s2 * k, ..ground }),
            ));
            // A translucent cover must not become brighter as its veil fades.
            let opacity = if hero { 0.36 } else { 0.30 };
            ui::under_veil(pic, radius, opacity * (1. - s1) / (1. - s1 * k), veil)
        } else {
            Space::new().width(Length::Fill).height(Length::Fill).into()
        };
        ui::behind(
            front,
            container(surface).style(plate(
                Color {
                    a: 1.,
                    ..theme::workspace::ITEM
                },
                radius,
            )),
        )
    }

    fn player<'a>(&self, p: &Seat, hero: bool, right: bool, winner: Option<i64>) -> View<'a> {
        let compact = self.wide < 1130.;
        let name = label(p);
        let face = player_face(
            &name,
            p.osu_id,
            if hero {
                if compact {
                    50.
                } else {
                    78.
                }
            } else if compact {
                32.
            } else {
                44.
            },
        );
        let mut info = column![text(name)
            .font(theme::SANS_SEMI)
            .size(if hero {
                if compact {
                    18
                } else {
                    25
                }
            } else {
                16
            })
            .wrapping(text::Wrapping::None)
            .color(ui::faded(player_colour(p)))]
        .spacing(3)
        .align_x(if right { Alignment::End } else { Alignment::Start });
        if winner == Some(p.player) {
            let gold = iced::color!(0xffd376);
            let badge = row![glyph(Icon::Trophy, 15., gold), strong(self.w.t("archive-winner"), 13., gold)]
                .spacing(6)
                .align_y(Alignment::Center);
            info = info.push(container(badge).padding([3, 8]).style(plate(Color { a: 0.14, ..gold }, 7.)));
        }
        if let Some(c) = &p.change {
            let diff = c.after - c.before;
            let rating = self.w.lang().group(c.after.max(0) as u64);
            let mut line = row![words(rating, 14., MUTED)].spacing(8).align_y(Alignment::Center);
            if hero && diff != 0 {
                line = line.push(strong(signed(diff), 14., tone(diff)));
            }
            info = info.push(line);
        }
        let info = container(info)
            .clip(true)
            .width(Length::Fill)
            .align_x(if right { Alignment::End } else { Alignment::Start });
        let line = if right { row![info, face] } else { row![face, info] };
        line.spacing(if hero { 16 } else { 10 })
            .width(Length::Fill)
            .align_y(Alignment::Center)
            .into()
    }
}

fn accuracy(v: &Played) -> Option<f64> {
    v.accuracy
        .filter(|a| (0.0..=100.0).contains(a))
        .map(|a| f64::from(a) * if a <= 1. { 100. } else { 1. })
}

fn sized_bar<'a>(won: u32, total: u32, yes: Color, no: Color, height: f32) -> View<'a> {
    let share = (1000. * won as f64 / total.max(1) as f64).round().clamp(0., 1000.) as u16;
    let radius = height * 0.5;
    let mut line = row![].spacing(2);
    for (width, colour) in [(share, yes), (1000 - share, no)] {
        if width > 0 {
            line = line.push(
                container(Space::new())
                    .width(Length::FillPortion(width))
                    .height(height)
                    .style(plate(colour, radius)),
            );
        }
    }
    line.width(Length::Fill).into()
}

fn bar<'a>(won: u32, total: u32, yes: Color, no: Color) -> View<'a> {
    sized_bar(won, total, yes, no, 6.)
}

fn thin_bar<'a>(won: u32, total: u32, yes: Color, no: Color) -> View<'a> {
    sized_bar(won, total, yes, no, 4.)
}

pub(super) fn match_row<'a>(w: &Words, duel: &Running, when: String) -> Element<'a, Parent> {
    let line = row![
        container(names(w, duel, 14.0)).width(Length::Fill),
        column![
            bold(format!("{}:{}", duel.wins.a, duel.wins.b), 15.0, INK),
            words(when, 12.0, FAINT)
        ]
        .align_x(Alignment::End),
    ]
    .spacing(8)
    .align_y(Alignment::Center);
    crate::button::button(line)
        .style(ui::button_faded(theme::quiet))
        .padding([4, 8])
        .width(Length::Fill)
        .on_press(Parent::Archive(Message::Select(duel.clone())))
        .into()
}
