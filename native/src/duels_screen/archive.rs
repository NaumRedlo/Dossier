use super::{bold, names, player_face, strong, words, Effect, Message as Parent, Running, FAINT, INK, LOST, MUTED, WON};
use crate::button::button;
use crate::duel_view::slot_tag;
use crate::duels::{ArchivePage, ArchiveQuery, Overview, Played, ResultSheet, Seat};
use crate::glyphs::{glyph, Icon};
use crate::lang::Words;
use crate::{theme, ui};
use iced::widget::{canvas, column, container, image, row, scrollable, text, text_input, Space};
use iced::{Alignment, Color, Element, Length, Padding, Point};
use std::collections::{HashMap, HashSet, VecDeque};

type View<'a> = Element<'a, Parent>;

const COVER_CACHE_LIMIT: usize = 180;
const COVER_RETRY_AFTER: std::time::Duration = std::time::Duration::from_secs(10);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StatsMetric {
    #[default]
    Score,
    Accuracy,
    Combo,
    Misses,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Tab {
    #[default]
    Rounds,
    Pool,
    Stats,
}

#[derive(Debug, Clone, Default)]
pub struct State {
    browsing: bool,
    rows: Vec<Running>,
    next: Option<String>,
    loading: bool,
    limited: bool,
    from_home: bool,
    error: Option<String>,
    selected: Option<(Running, Option<Result<ResultSheet, String>>)>,
    overview: Option<Overview>,
    query: ArchiveQuery,
    tab: Tab,
    stats_metric: StatsMetric,
    first_visible: usize,
    covers: HashMap<i64, image::Handle>,
    cover_order: VecDeque<i64>,
    fetching: HashSet<i64>,
    failed: HashMap<i64, std::time::Instant>,
}

#[derive(Debug, Clone)]
pub enum Message {
    Open,
    Back,
    More,
    Filter(Option<&'static str>),
    Type(String),
    Search(String),
    Loaded(ArchiveQuery, Result<ArchivePage, String>),
    Select(Running),
    Result(String, Result<ResultSheet, String>),
    Scrolled(usize),
    Cover(i64, Option<image::Handle>),
    Tab(Tab),
    StatsMetric(StatsMetric),
}

impl State {
    pub fn is_browsing(&self) -> bool {
        self.browsing
    }

    fn request(&mut self, before: Option<String>) -> Option<Effect> {
        self.query.before = before;
        self.loading = true;
        self.error = None;
        if self.query.before.is_none() {
            self.next = None;
            self.rows.clear();
            self.first_visible = 0;
        }
        Some(Effect::ArchivePage(self.query.clone()))
    }

    pub(super) fn update(&mut self, message: Message) -> Option<Effect> {
        match message {
            Message::Open => {
                let covers = std::mem::take(&mut self.covers);
                let cover_order = std::mem::take(&mut self.cover_order);
                *self = Self {
                    browsing: true,
                    covers,
                    cover_order,
                    ..Self::default()
                };
                return self.request(None);
            }
            Message::Back => {
                if self.from_home || self.selected.take().is_none() {
                    let covers = std::mem::take(&mut self.covers);
                    let cover_order = std::mem::take(&mut self.cover_order);
                    *self = Self {
                        covers,
                        cover_order,
                        ..Self::default()
                    };
                }
            }
            Message::Filter(mode) if self.query.mode != mode => {
                self.query.mode = mode;
                return self.request(None);
            }
            Message::Type(name) => {
                self.query.name = name.chars().take(64).collect();
                self.loading = true;
                self.next = None;
                self.rows.clear();
                self.first_visible = 0;
                self.error = None;
                return Some(Effect::ArchiveSearch(self.query.name.clone()));
            }
            Message::Search(name) if self.browsing && name == self.query.name => return self.request(None),
            Message::More if !self.loading && self.browsing && (self.next.is_some() || self.error.is_some()) => {
                return self.request(self.next.clone());
            }
            Message::Loaded(query, said) if self.browsing && self.loading && self.query == query => {
                self.loading = false;
                match said {
                    Ok(page) => {
                        if page.overview.is_some() {
                            self.overview = page.overview;
                        }
                        self.next = page.next;
                        self.limited = page.limited;
                        let name = query.name.to_lowercase();
                        self.rows.extend(page.duels.into_iter().filter(|d| {
                            query.mode.is_none_or(|m| m == d.mode)
                                && (name.trim().is_empty() || d.players.iter().any(|p| label(p).to_lowercase().contains(name.trim())))
                        }));
                    }
                    Err(why) => self.error = Some(why),
                }
            }
            Message::Select(row) => {
                if self.selected.is_none() {
                    self.from_home = !self.browsing;
                }
                self.browsing = true;
                self.tab = Tab::Rounds;
                self.stats_metric = StatsMetric::Score;
                let id = row.id.clone();
                self.selected = Some((row, None));
                return Some(Effect::ArchiveResult(id));
            }
            Message::Result(id, said) => {
                if let Some((duel, result)) = self.selected.as_mut().filter(|(row, _)| row.id == id) {
                    if let Some(detail) = said.as_ref().ok().and_then(|sheet| sheet.duel.as_ref()).filter(|d| d.id == id) {
                        *duel = detail.clone();
                    }
                    *result = Some(said);
                }
            }
            Message::Scrolled(first) => self.first_visible = first,
            Message::Tab(tab) => self.tab = tab,
            Message::StatsMetric(metric) => self.stats_metric = metric,
            Message::Cover(id, handle) => {
                self.fetching.remove(&id);
                if let Some(handle) = handle {
                    self.failed.remove(&id);
                    self.covers.insert(id, handle);
                    self.cover_order.retain(|&seen| seen != id);
                    self.cover_order.push_back(id);
                } else {
                    self.failed.insert(id, std::time::Instant::now());
                }
            }
            _ => {}
        }
        None
    }

    pub(super) fn fetch_covers(&mut self, existing: &HashMap<i64, image::Handle>, effects: &mut Vec<Effect>) {
        let detail = self.selected.iter().flat_map(|(d, s)| {
            d.cover_set.into_iter().chain(
                s.as_ref()
                    .and_then(|r| r.as_ref().ok())
                    .into_iter()
                    .flat_map(|r| r.pool.iter().filter_map(|e| e.beatmapset_id)),
            )
        });
        // Keep the viewport warm across pagination, with a bounded look-ahead
        // in both directions. The end of the last page may be far off screen.
        let first = self.first_visible.min(self.rows.len());
        let visible = self.rows[first..]
            .iter()
            .take(24)
            .chain(self.rows[..first].iter().rev().take(12))
            .chain(self.rows.iter().skip(first + 24))
            .chain(self.rows[..first].iter().rev().skip(12));
        let mut seen = HashSet::new();
        let wanted: Vec<_> = detail
            .chain(visible.filter_map(|r| r.cover_set))
            .filter(|&id| id > 0 && seen.insert(id))
            .take(COVER_CACHE_LIMIT)
            .collect();
        let wanted_set: HashSet<i64> = seen;
        if self.covers.len() > COVER_CACHE_LIMIT {
            let mut idx = 0;
            while self.covers.len() > COVER_CACHE_LIMIT && idx < self.cover_order.len() {
                let oldest = self.cover_order[idx];
                if wanted_set.contains(&oldest) {
                    idx += 1;
                } else {
                    self.cover_order.remove(idx);
                    self.covers.remove(&oldest);
                }
            }
        }
        let now = std::time::Instant::now();
        self.failed
            .retain(|id, at| wanted_set.contains(id) && now.saturating_duration_since(*at) < COVER_RETRY_AFTER);
        for id in wanted {
            if self.fetching.len() >= 4 {
                break;
            }
            if !existing.contains_key(&id) && !self.covers.contains_key(&id) && !self.failed.contains_key(&id) && self.fetching.insert(id) {
                effects.push(Effect::ArchiveCover(id));
            }
        }
    }

    pub(super) fn view<'a>(&self, state: &super::State, w: &Words, now: i64, wide: f32) -> Option<View<'a>> {
        if !self.browsing {
            return None;
        }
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
        let page = if let Some((duel, result)) = &self.selected {
            ctx.detail(duel, result.as_ref())
        } else {
            ctx.history()
        };
        let back_label = if self.selected.is_some() && !self.from_home {
            w.t("duels-history")
        } else {
            w.t("back")
        };
        let footer = row![ui::back_button(back_label, Parent::Archive(Message::Back)), ui::grow()].align_y(Alignment::Center);
        let shell = column![container(page).width(Length::Fill).height(Length::Fill), footer]
            .spacing(12)
            .height(Length::Fill);
        Some(container(shell).max_width(1260).width(Length::Fill).height(Length::Fill).into())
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
    container(inside).width(Length::Fill).padding(20).style(super::slab_faded()).into()
}

fn chip<'a>(title: String, on: bool, action: Message) -> View<'a> {
    button(text(title).size(14).font(theme::SANS_SEMI).wrapping(text::Wrapping::None))
        .padding([9, 14])
        .style(ui::button_faded(theme::choice(on)))
        .on_press(Parent::Archive(action))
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
    let mut line = row![
        text(title)
            .size(size)
            .font(theme::SANS_SEMI)
            .color(ui::faded(colour))
            .wrapping(text::Wrapping::None),
    ]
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
        self.state.archive.covers.get(&id).or_else(|| self.state.covers.get(&id)).cloned()
    }

    fn backdrop<'a>(&self, front: View<'a>, set: Option<i64>, radius: f32, hero: bool) -> View<'a> {
        let tone = iced::color!(0x140f13);
        if let Some(pic) = self.art(set) {
            let k = ui::fade();
            let ground = theme::GROUND;
            let (s0, s1, s2) = if hero { (0.80, 0.64, 0.80) } else { (0.86, 0.72, 0.88) };
            let veil = iced::Background::Gradient(iced::Gradient::Linear(
                iced::gradient::Linear::new(iced::Radians(std::f32::consts::FRAC_PI_2))
                    .add_stop(0.0, Color { a: s0 * k, ..ground })
                    .add_stop(0.5, Color { a: s1 * k, ..ground })
                    .add_stop(1.0, Color { a: s2 * k, ..ground }),
            ));
            let base_with_cover = container(ui::inset_picture_seen(pic, radius, if hero { 0.36 } else { 0.30 }))
                .width(Length::Fill)
                .height(Length::Fill)
                .style(plate(tone, radius));
            let scrim_box = container(Space::new().width(Length::Fill).height(Length::Fill))
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(veil),
                    border: iced::Border::default().rounded((radius - ui::PICTURE_SAFE / 2.0).max(0.0)),
                    ..Default::default()
                });
            let scrim = container(scrim_box)
                .padding(ui::PICTURE_SAFE / 2.0)
                .width(Length::Fill)
                .height(Length::Fill);
            ui::behind(front, iced::widget::stack![base_with_cover, scrim])
        } else {
            ui::behind(
                front,
                container(Space::new())
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .style(plate(tone, radius)),
            )
        }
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

    fn game<'a>(&self, d: &Running) -> View<'a> {
        let time = when(d, self.now).map(|t| self.w.clock(t)).unwrap_or_default();
        let Some((a, b, x, y)) = ordered(d, self.viewer) else {
            return match_row(self.w, d, time);
        };
        let mine = self.viewer == Some(a.player);
        let mode_label = self.w.t(if d.mode == "rated" { "archive-ranked" } else { "archive-friendly" });
        let diff = a.change.as_ref().filter(|_| mine).map(|c| c.after - c.before);
        let top_badge: View = if let Some(delta) = diff {
            let delta_col = tone(delta);
            container(strong(signed(delta), 13., delta_col))
                .padding([2, 8])
                .style(plate(Color { a: 0.88, ..ui::mix(theme::GROUND, delta_col, 0.24) }, 6.))
                .into()
        } else if d.winner.is_none() && x == 0 && y == 0 {
            container(words(self.w.t("archive-cancelled"), 11.5, Color { a: 0.84, ..INK }))
                .padding([2, 8])
                .style(plate(Color::from_rgba(0.075, 0.05, 0.068, 0.82), 6.))
                .into()
        } else {
            let mode_tint = if d.mode == "rated" {
                ui::mix(theme::ACCENT, Color::WHITE, 0.12)
            } else {
                Color { a: 0.86, ..INK }
            };
            container(strong(mode_label.clone(), 11.5, mode_tint))
                .padding([2, 8])
                .style(plate(Color::from_rgba(0.075, 0.05, 0.068, 0.82), 6.))
                .into()
        };
        let time_col = Color { a: 0.84, ..INK };
        let sub_time: View = if diff.is_some() {
            row![words(mode_label, 11.5, MUTED), words(time, 12., time_col)]
                .spacing(8)
                .align_y(Alignment::Center)
                .into()
        } else {
            words(time, 12., time_col)
        };
        let meta = column![top_badge, sub_time].spacing(4).align_x(Alignment::End);
        let x_col = if d.winner == Some(a.player) || x > y { INK } else { MUTED };
        let y_col = if d.winner == Some(b.player) || y > x { INK } else { MUTED };
        let score_pill = container(
            row![bold(x.to_string(), 20., x_col), words(":".into(), 18., MUTED), bold(y.to_string(), 20., y_col)]
                .spacing(6)
                .align_y(Alignment::Center),
        )
        .center_x(if self.wide < 1130. { 68 } else { 84 })
        .padding([6, 0])
        .style(plate(Color { a: 0.74, ..theme::GROUND }, 9.));
        let line = row![
            container(self.player(a, false, false, None)).width(Length::FillPortion(4)),
            score_pill,
            container(self.player(b, false, true, None)).width(Length::FillPortion(4)),
            container(meta).width(126).align_x(Alignment::End),
            glyph(Icon::Right, 16., Color { a: 0.72, ..INK })
        ]
        .spacing(if self.wide < 1130. { 8 } else { 12 })
        .align_y(Alignment::Center);
        let card = self.backdrop(
            container(line)
                .padding([0, 14])
                .center_y(78)
                .width(Length::Fill)
                .into(),
            d.cover_set,
            12.,
            false,
        );
        ui::hover(
            button(card)
                .style(theme::bare)
                .padding(0)
                .width(Length::Fill)
                .on_press(Parent::Archive(Message::Select(d.clone()))),
            ui::Glow::tile(12.),
        )
    }

    fn history<'a>(&self) -> View<'a> {
        let s = &self.state.archive;
        let w = self.w;
        let title = row![
            container(glyph(Icon::Swords, 26., INK)).center(32).padding(Padding::ZERO.top(3.)),
            bold(w.t("duels-history"), 28., INK)
        ]
        .spacing(12)
        .align_y(Alignment::Center);
        let head = container(title).center_x(Length::Fill);
        let mut tabs = row![].spacing(6);
        for (key, mode) in [
            ("archive-all", None),
            ("archive-rated", Some("rated")),
            ("archive-direct", Some("direct")),
        ] {
            tabs = tabs.push(chip(w.t(key), s.query.mode == mode, Message::Filter(mode)));
        }
        let search = container(
            row![
                glyph(Icon::Search, 17., MUTED),
                text_input(&w.t("archive-search"), &s.query.name)
                    .on_input(|v| Parent::Archive(Message::Type(v)))
                    .size(14)
                    .style(ui::bare_input(ui::fade()))
                    .padding(0)
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .width(218)
        .padding([10, 14])
        .style(plate(super::ROW, 9.));
        let tools: View = if self.wide < 730. {
            column![tabs, search].spacing(8).into()
        } else {
            row![tabs, ui::grow(), search].align_y(Alignment::Center).into()
        };
        let mut list = column![].spacing(9);
        if s.limited {
            list = list.push(words(w.t("duels-history-limited"), 14., MUTED));
        }
        let mut last = None;
        let mut offsets = Vec::with_capacity(s.rows.len());
        let mut top = 0.;
        for d in &s.rows {
            if let Some(at) = when(d, self.now) {
                let day = w.days_back(at, self.now);
                if last != Some(day) {
                    let title = match day {
                        0 => w.t("day-today"),
                        1 => w.t("day-yesterday"),
                        _ => w.day(at, self.now),
                    };
                    let mut line = row![strong(title, 15., INK)].spacing(10).align_y(Alignment::Center);
                    if day <= 1 {
                        line = line.push(words(w.day(at, at + 86400), 13.5, MUTED));
                    }
                    list = list.push(container(line).padding(Padding::ZERO.top(6).bottom(2)));
                    top += 34.;
                    last = Some(day);
                }
            }
            offsets.push(top);
            top += 87.;
            list = list.push(self.game(d));
        }
        if s.loading {
            list = list.push(ui::loading_centered(24.));
        } else if let Some(why) = &s.error {
            list = list
                .push(words(w.with("duels-failed", &[("reason", why.clone())]), 14., MUTED))
                .push(ui::small_button(w.t("once-more"), Parent::Archive(Message::More)));
        } else if s.next.is_some() {
            list = list.push(ui::small_button(w.t("catalogue-more"), Parent::Archive(Message::More)));
        } else if s.rows.is_empty() {
            list = list.push(words(w.t("duels-finished-none"), 14., MUTED));
        }
        let tracking = move |v: iced::widget::scrollable::Viewport| {
            let at = offsets.partition_point(|&y| y <= v.absolute_offset().y).saturating_sub(1);
            Parent::Archive(Message::Scrolled(at))
        };
        let sidebar = self.overview();
        let body: View = if self.wide >= 965. {
            let left = container(column![tools, scrollable(list).id(iced::widget::Id::new("duels-archive-list")).on_scroll(tracking).direction(ui::hidden_bar()).height(Length::Fill)].spacing(14))
                .padding(20)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(super::slab_faded());
            row![
                left,
                scrollable(sidebar)
                    .direction(ui::hidden_bar())
                    .width(if self.wide < 1080. { 306 } else { 340 })
                    .height(Length::Fill)
            ]
            .spacing(18)
            .into()
        } else {
            let left = panel(column![tools, list].spacing(14));
            scrollable(column![left, sidebar].spacing(12)).on_scroll(tracking)
                .direction(ui::hidden_bar())
                .height(Length::Fill)
                .into()
        };
        column![head, body].spacing(18).height(Length::Fill).into()
    }

    fn overview<'a>(&self) -> View<'a> {
        let w = self.w;
        let stats = self.state.archive.overview.as_ref();
        let rating = stats.map(|o| o.rating).unwrap_or_else(|| self.state.me.as_ref()?.rating.rating);
        let points = stats.map(|o| o.points.as_slice()).unwrap_or_default();
        let mut info = column![strong(w.t("duels-rating"), 19., INK)].spacing(12);
        if let Some(value) = rating {
            let mut line = row![bold(w.lang().group(value.max(0) as u64), 38., INK)]
                .spacing(12)
                .align_y(Alignment::Center);
            if let Some(initial) = points.first() {
                line = line.push(strong(signed(value - initial), 16., tone(value - initial)));
            }
            info = info.push(line);
            if points.len() > 1 {
                info = info
                    .push(
                        canvas::Canvas::new(Graph(points.to_vec(), ui::fade()))
                            .width(Length::Fill)
                            .height(104),
                    )
                    .push(row![
                        words(w.lang().group(points[0].max(0) as u64), 13., MUTED),
                        ui::grow(),
                        words(w.t("archive-periods"), 13., MUTED)
                    ]);
            }
        } else {
            info = info.push(words("—".into(), 18., MUTED));
        }
        let card = if let Some(me) = self.state.me.as_ref().filter(|m| rating.is_none() && m.rating.calibrating) {
            panel(super::standing(w, Some(me), Space::new().into()))
        } else {
            panel(info)
        };
        let mut side = column![card].spacing(16);
        if let Some(o) = stats {
            let total = o.total;
            let lost = total.saturating_sub(o.won);
            let pct = if total > 0 {
                format!("{}%", w.decimal(100.0 * f64::from(o.won) / f64::from(total), 1))
            } else {
                "—".into()
            };
            let mut counts = row![].spacing(8);
            for (key, value, colour) in [
                ("archive-games", total.to_string(), INK),
                ("duels-won", o.won.to_string(), WON),
                ("duels-lost", lost.to_string(), LOST),
                ("duels-winrate", pct, INK),
            ] {
                counts = counts.push(
                    column![bold(value, 20., colour), words(w.t(key), 12., MUTED)]
                        .spacing(4)
                        .width(Length::FillPortion(match key {
                            "archive-games" => 3,
                            "duels-lost" => 6,
                            _ => 5,
                        })),
                );
            }
            let mut games = column![strong(w.t("archive-my-rated"), 18., INK), counts].spacing(16);
            if total > 0 {
                games = games.push(bar(o.won, total, WON, LOST));
            }
            side = side.push(panel(games));
            let mut slots: Vec<_> = o.slots.iter().filter(|(_, r)| r.total > 0).collect();
            slots.sort_by_key(|(_, r)| std::cmp::Reverse(u64::from(r.won) * 10000 / u64::from(r.total)));
            if !slots.is_empty() {
                let mut lines = column![strong(w.t("archive-slots"), 18., INK)].spacing(16);
                for (slot, r) in slots {
                    lines = lines.push(
                        row![
                            slot_tag(slot),
                            bar(r.won, r.total, MUTED, super::ROW),
                            strong(format!("{:.0}%", 100. * f64::from(r.won) / f64::from(r.total)), 14., INK)
                        ]
                        .spacing(12)
                        .align_y(Alignment::Center),
                    );
                }
                side = side.push(panel(lines));
            }
        }
        side.into()
    }

    fn detail<'a>(&self, d: &Running, result: Option<&Result<ResultSheet, String>>) -> View<'a> {
        let w = self.w;
        let mut page = column![].spacing(16);
        let Some((a, b, x, y)) = ordered(d, self.viewer) else {
            return page.push(words(w.t("duels-history-no-rounds"), 14., MUTED)).into();
        };
        let mut score = column![bold(format!("{x} : {y}"), 46., INK)].spacing(8).align_x(Alignment::Center);
        if let Some(Ok(sheet)) = result {
            let mut progress = row![].spacing(5);
            for r in &sheet.rounds {
                let colour = [a, b].into_iter().find(|p| Some(p.player) == r.round.winner)
                    .map(player_colour).unwrap_or(FAINT);
                progress = progress.push(container(Space::new()).width(20).height(5).style(plate(colour, 3.)));
            }
            if !sheet.rounds.is_empty() { score = score.push(progress); }
        }
        let hero = row![
            self.player(a, true, false, d.winner),
            container(score).center_x(if self.wide < 900. { 140 } else { 228 }),
            self.player(b, true, true, d.winner)
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        let art = d
            .cover_set
            .or_else(|| result?.as_ref().ok()?.pool.iter().find(|m| m.used)?.beatmapset_id);
        page = page.push(
            self.backdrop(
                container(hero)
                    .padding([26, if self.wide < 900. { 18 } else { 48 }])
                    .width(Length::Fill)
                    .into(),
                art,
                16.,
                true,
            ),
        );
        match result {
            None => page = page.push(panel(ui::loading_centered(32.))),
            Some(Err(why)) => {
                page = page
                    .push(words(w.with("duels-failed", &[("reason", why.clone())]), 14., MUTED))
                    .push(ui::small_button(w.t("once-more"), Parent::Archive(Message::Select(d.clone()))))
            }
            Some(Ok(sheet)) => {
                let mut tabs = row![].spacing(7).align_y(Alignment::Center);
                for (tab, key) in [
                    (Tab::Rounds, "archive-rounds"),
                    (Tab::Pool, "archive-pool"),
                    (Tab::Stats, "archive-stats"),
                ] {
                    tabs = tabs.push(chip(w.t(key), self.state.archive.tab == tab, Message::Tab(tab)));
                }
                let mut meta = row![].spacing(8).align_y(Alignment::Center);
                if let Some(at) = when(d, self.now) {
                    let date = w.with("replay-when", &[("day", w.day(at, self.now)), ("time", w.clock(at))]);
                    meta = meta.push(glyph(Icon::Calendar, 15., MUTED)).push(words(date, 13.5, MUTED));
                }
                let nav: View = if self.wide >= 740. {
                    row![
                        container(Space::new()).width(Length::Fill),
                        tabs,
                        container(meta).width(Length::Fill).align_x(Alignment::End),
                    ]
                    .align_y(Alignment::Center)
                    .into()
                } else {
                    column![
                        container(tabs).center_x(Length::Fill),
                        container(meta).center_x(Length::Fill),
                    ]
                    .spacing(8)
                    .into()
                };
                let body = match self.state.archive.tab {
                    Tab::Rounds => self.rounds(sheet, a, b),
                    Tab::Pool => self.pool(sheet, d),
                    Tab::Stats => self.stats(sheet, a, b, x, y),
                };
                page = page.push(nav).push(body);
            }
        }
        scrollable(page.width(Length::Fill))
            .direction(ui::hidden_bar())
            .height(Length::Fill)
            .into()
    }

    fn rounds<'a>(&self, sheet: &ResultSheet, a: &Seat, b: &Seat) -> View<'a> {
        let w = self.w;
        if sheet.rounds.is_empty() {
            return panel(words(w.t("duels-history-no-rounds"), 15., MUTED));
        }
        let narrow = self.wide < 820.;
        let show_thumb = self.wide >= 1020.;
        let name_a = label(a);
        let name_b = label(b);
        let col_head = row![
            row![clipped_aligned(name_a.clone(), 14., player_colour(a), true), player_face(&name_a, a.osu_id, 22.)]
                .spacing(8)
                .align_y(Alignment::Center)
                .width(Length::Fill),
            container(words(w.t("archive-score"), 13.5, MUTED)).center_x(84),
            row![player_face(&name_b, b.osu_id, 22.), clipped(name_b.clone(), 14., player_colour(b))]
                .spacing(8)
                .align_y(Alignment::Center)
                .width(Length::Fill),
        ]
        .spacing(if narrow { 8 } else { 12 })
        .align_y(Alignment::Center)
        .padding([4, 16]);
        let mut lines = column![col_head].spacing(8);
        let (mut x, mut y) = (0, 0);
        for r in &sheet.rounds {
            let round = &r.round;
            let entry = sheet.pool.iter().find(|e| e.slot == round.slot);
            let title = entry
                .and_then(|e| e.title.clone())
                .or_else(|| r.title.clone())
                .unwrap_or_else(|| round.slot.clone());
            let mut map = row![container(words(round.ordinal.to_string(), 13., MUTED)).center_x(20)]
                .spacing(10)
                .align_y(Alignment::Center);
            let badge = slot_tag(&round.slot);
            if let Some(pic) = self.art(entry.and_then(|e| e.beatmapset_id)).filter(|_| show_thumb || narrow) {
                map = map.push(ui::behind(
                    container(badge).padding(3).width(72).height(40).align_y(Alignment::End),
                    iced::widget::image(pic)
                        .content_fit(iced::ContentFit::Cover)
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .border_radius(6.)
                        .opacity(ui::fade()),
                ));
            } else {
                map = map.push(badge);
            }
            let title_colour = [a, b]
                .into_iter()
                .find(|p| Some(p.player) == round.picked_by)
                .map(player_colour)
                .unwrap_or(INK);
            let mut song = column![title_with_version(
                title,
                entry.and_then(|e| e.version.as_deref()),
                14.,
                title_colour,
            )]
            .spacing(2);
            if let Some(artist) = entry.and_then(|e| e.artist.clone()).filter(|s| !s.trim().is_empty()) {
                song = song.push(clipped(artist, 12., MUTED));
            }
            map = map.push(song.width(Length::Fill));
            let sr_pill = || {
                entry
                    .and_then(|m| m.stars)
                    .filter(|v| *v > 0.)
                    .map(|sr| crate::dossier::star_pill(w.decimal(sr.into(), 2), sr, 11.))
            };
            let played = |p: &Seat| round.scores.get(&p.player.to_string());
            let show_mods = round.slot == "TB" || round.slot.starts_with("FM");
            let value = |p: &Seat, right: bool| -> View<'a> {
                let Some(v) = played(p) else {
                    return words("—".into(), 15., FAINT);
                };
                let won = round.winner == Some(p.player);
                let tint = player_colour(p);
                let score_text = strong(w.lang().group(v.score.max(0) as u64), 16.5, if won { tint } else { INK });
                let mut head = row![].spacing(6).align_y(Alignment::Center);
                if right {
                    if won {
                        head = head.push(glyph(Icon::Trophy, 13.5, tint));
                    }
                    head = head.push(score_text);
                } else {
                    head = head.push(score_text);
                    if won {
                        head = head.push(glyph(Icon::Trophy, 13.5, tint));
                    }
                }
                let mut stats_row = row![].spacing(7).align_y(Alignment::Center);
                if let Some(acc) = accuracy(v) {
                    stats_row = stats_row.push(words(w.percent(acc), 12.5, MUTED));
                }
                if let Some(combo) = v.combo {
                    stats_row = stats_row.push(words(format!("{}x", w.lang().group(combo.max(0) as u64)), 12.5, MUTED));
                }
                if let Some(misses) = v.misses {
                    let miss_colour = if misses > 0 { LOST } else { Color { a: 0.8, ..WON } };
                    stats_row = stats_row.push(strong(format!("{} {misses}", theme::CROSS), 12., miss_colour));
                }
                let mut block = column![head, stats_row]
                    .spacing(3)
                    .align_x(if right { Alignment::End } else { Alignment::Start });
                if show_mods {
                    if let Some(map) = entry {
                        let mods = if v.mods.is_empty() { &map.mods } else { &v.mods };
                        let main_mods: Vec<&str> = mods.iter().map(String::as_str).filter(|m| !matches!(*m, "NM" | "CL" | "NF")).collect();
                        let base_mods: Vec<&str> = map.mods.iter().map(String::as_str).filter(|m| !matches!(*m, "NM" | "CL" | "NF")).collect();
                        let mut extra = row![].spacing(6).align_y(Alignment::Center);
                        if !main_mods.is_empty() {
                            extra = extra.push(strong(main_mods.join(" "), 12., tint));
                        }
                        let differ = main_mods != base_mods;
                        let stars = if !differ {
                            None
                        } else {
                            self.state
                                .score_stars
                                .get(map.beatmap_id, mods, None)
                                .filter(|sr| *sr > 0. && map.stars.is_none_or(|base| (*sr - base).abs() >= 0.02))
                        };
                        if let Some(sr) = stars {
                            extra = extra.push(crate::dossier::star_pill(w.decimal(sr.into(), 2), sr, 11.));
                        }
                        if !main_mods.is_empty() || stars.is_some() {
                            block = block.push(extra);
                        }
                    }
                }
                block.into()
            };
            x += u32::from(round.winner == Some(a.player));
            y += u32::from(round.winner == Some(b.player));
            let score_badge = container(
                container(bold(format!("{x} : {y}"), 19., INK))
                    .center_x(72)
                    .padding([4, 0])
                    .style(plate(Color { a: 0.48, ..theme::GROUND }, 8.)),
            )
            .center_x(84);
            let mut card = if narrow {
                if let Some(sr) = sr_pill() {
                    map = map.push(sr);
                }
                let map_band = container(map)
                    .padding(Padding { top: 7., right: 14., bottom: 3., left: 14. })
                    .width(Length::Fill);
                let duel_band = row![
                    container(value(a, true)).width(Length::Fill).align_x(Alignment::End),
                    score_badge,
                    container(value(b, false)).width(Length::Fill).align_x(Alignment::Start),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .padding(Padding { top: 2., right: 14., bottom: 6., left: 14. });
                column![map_band, duel_band].spacing(2)
            } else {
                let left_half = row![map.width(Length::Fill), value(a, true)]
                    .spacing(12)
                    .align_y(Alignment::Center)
                    .width(Length::Fill);
                let mut right_half = row![value(b, false), ui::grow()]
                    .spacing(10)
                    .align_y(Alignment::Center)
                    .width(Length::Fill);
                if let Some(sr) = sr_pill() {
                    right_half = right_half.push(sr);
                }
                let line = row![left_half, score_badge, right_half]
                    .spacing(12)
                    .align_y(Alignment::Center)
                    .padding(Padding { top: 8., right: 14., bottom: 6., left: 14. });
                column![line].spacing(2)
            };
            if let (Some(left), Some(right)) = (played(a), played(b)) {
                let total = left.score.max(0) as f64 + right.score.max(0) as f64;
                if total > 0. {
                    let share = (1000. * left.score.max(0) as f64 / total).round() as u32;
                    card = card.push(container(bar(share, 1000, player_colour(a), player_colour(b)))
                        .padding(Padding::ZERO.left(14).right(14).bottom(8)));
                }
            }
            lines = lines.push(container(card).width(Length::Fill).style(plate(super::ROW, 10.)));
        }
        panel(lines)
    }

    fn pool<'a>(&self, sheet: &ResultSheet, d: &Running) -> View<'a> {
        if sheet.pool.is_empty() {
            return panel(words(self.w.t("archive-no-pool"), 15., MUTED));
        }
        let mut grid = column![].spacing(12);
        let cols = if self.wide >= 940. { 3 } else { 2 };
        for chunk in sheet.pool.chunks(cols) {
            let mut line = row![].spacing(12);
            for e in chunk {
                let round = sheet.rounds.iter().map(|r| &r.round).find(|r| r.slot == e.slot);
                let banned = e.banned_by.is_some();
                let actor = e
                    .banned_by
                    .or_else(|| round?.picked_by)
                    .and_then(|id| d.players.iter().find(|p| p.player == id));
                let tint = actor.map(player_colour).unwrap_or(MUTED);
                let winner = if !banned {
                    round.and_then(|r| {
                        let win_id = r.winner?;
                        let player = d.players.iter().find(|p| p.player == win_id)?;
                        Some((r.ordinal, player))
                    })
                } else {
                    None
                };
                let left_pill: View = if banned {
                    let text = actor
                        .map(|p| self.w.with("archive-banned-by", &[("player", label(p))]))
                        .unwrap_or_else(|| self.w.t("duels-ban"));
                    tint_pill(
                        row![glyph(Icon::Ban, 13., tint), strong(text, 12.5, tint)]
                            .spacing(5)
                            .align_y(Alignment::Center),
                        tint,
                    )
                } else if let Some(picker) = actor {
                    tint_pill(
                        row![
                            glyph(Icon::Check, 13., tint),
                            strong(self.w.with("archive-picked-by", &[("player", label(picker))]), 12.5, tint),
                        ]
                        .spacing(5)
                        .align_y(Alignment::Center),
                        tint,
                    )
                } else if let Some(r) = round {
                    container(
                        row![
                            glyph(Icon::Swords, 13., MUTED),
                            words(self.w.with("duels-caption-round", &[("round", r.ordinal.to_string())]), 12.5, MUTED),
                        ]
                        .spacing(5)
                        .align_y(Alignment::Center),
                    )
                    .padding([4, 9])
                    .style(plate(Color { a: 0.07, ..INK }, 7.))
                    .into()
                } else {
                    container(
                        row![
                            glyph(Icon::Clock, 13., FAINT),
                            words(self.w.t("archive-unused"), 12.5, MUTED),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    )
                    .padding([4, 2])
                    .into()
                };
                let mut status_bar = row![container(left_pill).clip(true)].spacing(8).align_y(Alignment::Center);
                if let Some((_ordinal, win_player)) = winner {
                    let wt = player_colour(win_player);
                    status_bar = status_bar.push(ui::grow()).push(tint_pill(
                        row![
                            glyph(Icon::Trophy, 12.5, wt),
                            strong(label(win_player), 12.5, wt),
                        ]
                        .spacing(5)
                        .align_y(Alignment::Center),
                        wt,
                    ));
                }
                let stars: View = e
                    .stars
                    .filter(|v| *v > 0.)
                    .map(|v| crate::dossier::star_pill(self.w.decimal(v.into(), 2), v, 13.))
                    .unwrap_or_else(|| Space::new().into());
                let title_colour = if banned {
                    INK
                } else {
                    actor.map(player_colour).unwrap_or(INK)
                };
                let mut body = column![
                    row![slot_tag(&e.slot), ui::grow(), stars],
                    ui::grow_tall(),
                    title_with_version(
                        e.title.clone().unwrap_or_else(|| e.slot.clone()),
                        e.version.as_deref(),
                        17.,
                        title_colour,
                    ),
                ]
                .spacing(5);
                if let Some(artist) = e.artist.clone().filter(|s| !s.trim().is_empty()) {
                    body = body.push(clipped(artist, 13., MUTED));
                }
                let body = body.push(status_bar);
                let content: View = if banned {
                    ui::fading(0.76, || body.into())
                } else {
                    body.into()
                };
                let tile = container(content).padding(15).height(158).width(Length::Fill);
                line = line.push(if let Some(h) = self.art(e.beatmapset_id) {
                    let veil = if banned {
                        ui::veiled(h, 13., theme::GROUND, 0.78, 0.93, 0.998)
                    } else {
                        ui::veiled(h, 13., theme::GROUND, 0.64, 0.90, 0.995)
                    };
                    ui::behind(tile, veil)
                } else {
                    container(tile).style(super::slab_faded()).into()
                });
            }
            for _ in chunk.len()..cols {
                line = line.push(ui::grow());
            }
            grid = grid.push(line);
        }
        grid.into()
    }

    fn stats<'a>(&self, sheet: &ResultSheet, a: &Seat, b: &Seat, x: u32, y: u32) -> View<'a> {
        if sheet.rounds.is_empty() {
            return panel(words(self.w.t("duels-history-no-rounds"), 15., MUTED));
        }
        let mc = series_match_cost(sheet, a.player, b.player);
        let values = |seat: &Seat, wins: u32, cost: Option<f64>| {
            let scores: Vec<_> = sheet
                .rounds
                .iter()
                .filter_map(|r| r.round.scores.get(&seat.player.to_string()))
                .collect();
            let acc: Option<Vec<_>> = scores.iter().map(|s| accuracy(s)).collect();
            let missed = series_misses(&scores);
            let complete = !scores.is_empty() && scores.len() == sheet.rounds.len();
            let fmt = |s: Option<String>| s.filter(|_| complete).unwrap_or_else(|| "—".into());
            let picked = |own: bool| {
                let picks: Vec<_> = sheet
                    .rounds
                    .iter()
                    .map(|r| &r.round)
                    .filter(|r| {
                        r.picked_by
                            == Some(if own {
                                seat.player
                            } else if seat.player == a.player {
                                b.player
                            } else {
                                a.player
                            })
                            && r.winner.is_some()
                    })
                    .collect();
                if picks.is_empty() {
                    return ("—".into(), None);
                }
                let won = picks.iter().filter(|r| r.winner == Some(seat.player)).count();
                (
                    format!("{won} / {}", picks.len()),
                    Some(won as f64 / picks.len() as f64),
                )
            };
            let sum: u64 = scores.iter().map(|s| s.score.max(0) as u64).sum();
            let average = acc.as_ref().filter(|v| !v.is_empty()).map(|v| v.iter().sum::<f64>() / v.len() as f64);
            let combo = scores.iter().map(|s| s.combo).collect::<Option<Vec<_>>>().and_then(|v| v.into_iter().max());
            let peak = acc.as_ref().and_then(|v| v.iter().copied().reduce(f64::max));
            let best = scores.iter().map(|s| s.score.max(0) as u64).max();
            let mean = sum.checked_div(scores.len() as u64);
            let total = fmt(Some(self.w.lang().group(sum)));
            let own_pick = picked(true);
            let away_pick = picked(false);
            let metrics = [
                (fmt(average.map(|v| self.w.percent(v))), average),
                (fmt(peak.map(|v| self.w.percent(v))), peak),
                (fmt(combo.map(|n| format!("{}x", self.w.lang().group(n.max(0) as u64)))), combo.map(|v| v as f64)),
                (fmt(missed.map(|n| self.w.lang().group(n))), missed.map(|v| v as f64)),
                (fmt(mean.map(|v| self.w.lang().group(v))), mean.map(|v| v as f64)),
                (fmt(best.map(|v| self.w.lang().group(v))), best.map(|v| v as f64)),
                (wins.to_string(), Some(wins as f64)),
                (fmt(cost.map(|v| self.w.decimal(v, 2))), cost),
                own_pick,
                away_pick,
            ];
            (total, average, combo, missed, metrics)
        };
        let (left_total, left_acc, left_combo, left_miss, left) = values(a, x, mc.map(|v| v.0));
        let (right_total, right_acc, right_combo, right_miss, right) = values(b, y, mc.map(|v| v.1));
        let colours = [player_colour(a), player_colour(b)];

        // 1. KPI Highlights Strip
        let hi = series_highlights(sheet, a.player, b.player);
        let winner_colour = |who: Option<i64>| {
            [a, b]
                .into_iter()
                .find(|p| Some(p.player) == who)
                .map(player_colour)
                .unwrap_or(INK)
        };
        let slot_set = |slot: &str| sheet.pool.iter().find(|e| e.slot == slot).and_then(|e| e.beatmapset_id);
        let margin_banner = |slot: &str| -> View<'a> {
            let badge = container(slot_tag(slot))
                .padding(4)
                .width(96.)
                .height(46.)
                .align_y(Alignment::End);
            if let Some(pic) = self.art(slot_set(slot)) {
                ui::behind(badge, ui::veiled(pic, 8., theme::GROUND, 0.08, 0.30, 0.72))
            } else {
                container(badge)
                    .width(96.)
                    .height(46.)
                    .style(plate(super::ROW, 8.))
                    .into()
            }
        };
        let kpi_player = |who: Option<i64>| -> View<'a> {
            let Some(seat) = [a, b].into_iter().find(|p| Some(p.player) == who) else {
                return Space::new().into();
            };
            let who_name = label(seat);
            let col = player_colour(seat);
            row![player_face(&who_name, seat.osu_id, 20.), clipped(who_name, 13., col)]
                .spacing(7)
                .align_y(Alignment::Center)
                .into()
        };
        let kpi_card = |title: String, body: View<'a>| -> View<'a> {
            container(column![words(title, 12.5, MUTED), body].spacing(8))
                .padding([12, 14])
                .width(Length::Fill)
                .height(106.)
                .style(super::slab_faded())
                .into()
        };
        let kpi_metric_row = |slot: &str, metric: String, col: Color, who: Option<i64>| -> View<'a> {
            row![
                margin_banner(slot),
                column![strong(metric, 18.5, col), kpi_player(who)]
                    .spacing(4)
                    .width(Length::Fill),
            ]
            .spacing(12)
            .align_y(Alignment::Center)
            .into()
        };
        let closest_card = match &hi.closest {
            Some((slot, margin, who)) => kpi_card(
                self.w.t("archive-closest"),
                kpi_metric_row(slot, format!("+{}", compact_score(*margin)), winner_colour(*who), *who),
            ),
            None => kpi_card(
                self.w.t("archive-closest"),
                container(words("—".into(), 18., FAINT)).center_y(46.).into(),
            ),
        };
        let biggest_card = match &hi.biggest {
            Some((slot, margin, who)) => kpi_card(
                self.w.t("archive-biggest-gap"),
                kpi_metric_row(slot, format!("+{}", compact_score(*margin)), winner_colour(*who), *who),
            ),
            None => kpi_card(
                self.w.t("archive-biggest-gap"),
                container(words("—".into(), 18., FAINT)).center_y(46.).into(),
            ),
        };
        let top_play_card = match &hi.top_play {
            Some((slot, pid, sc, _)) => kpi_card(
                self.w.t("archive-top-play"),
                kpi_metric_row(slot, compact_score(*sc), winner_colour(Some(*pid)), Some(*pid)),
            ),
            None => kpi_card(
                self.w.t("archive-top-play"),
                container(words("—".into(), 18., FAINT)).center_y(46.).into(),
            ),
        };
        let share_total = (hi.sum_a + hi.sum_b).max(1);
        let pct_a = 100.0 * hi.sum_a as f64 / share_total as f64;
        let pct_b = 100.0 - pct_a;
        let name_a = label(a);
        let name_b = label(b);
        let share_card = kpi_card(
            self.w.t("archive-score-share"),
            column![
                row![
                    player_face(&name_a, a.osu_id, 20.),
                    strong(format!("{}%", self.w.decimal(pct_a, 1)), 16.5, colours[0]),
                    ui::grow(),
                    strong(format!("{}%", self.w.decimal(pct_b, 1)), 16.5, colours[1]),
                    player_face(&name_b, b.osu_id, 20.),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                if hi.sum_a + hi.sum_b > 0 {
                    bar((1000.0 * hi.sum_a as f64 / share_total as f64).round() as u32, 1000, colours[0], colours[1])
                } else {
                    words("—".into(), 12.5, FAINT)
                },
                row![
                    words(compact_score(hi.sum_a as i64), 12., MUTED),
                    ui::grow(),
                    words(compact_score(hi.sum_b as i64), 12., MUTED),
                ],
            ]
            .spacing(6)
            .into(),
        );
        let highlights_strip: View = if self.wide >= 900. {
            row![closest_card, biggest_card, top_play_card, share_card].spacing(12).into()
        } else {
            column![
                row![closest_card, biggest_card].spacing(12),
                row![top_play_card, share_card].spacing(12),
            ]
            .spacing(12)
            .into()
        };

        // 2. Interactive Metric Chart + Comparison Table
        let active_metric = self.state.archive.stats_metric;
        let mut switcher = row![].spacing(6);
        for (metric, key) in [
            (StatsMetric::Score, "archive-metric-score"),
            (StatsMetric::Accuracy, "archive-metric-acc"),
            (StatsMetric::Combo, "archive-metric-combo"),
            (StatsMetric::Misses, "archive-metric-misses"),
        ] {
            let on = active_metric == metric;
            switcher = switcher.push(
                button(text(self.w.t(key)).size(12.5).font(theme::SANS_SEMI).wrapping(text::Wrapping::None))
                    .padding([5, 10])
                    .style(ui::button_faded(theme::choice(on)))
                    .on_press(Parent::Archive(Message::StatsMetric(metric))),
            );
        }
        let metric_headline = |side_acc: Option<f64>, side_combo: Option<i64>, side_miss: Option<u64>, side_total: String| -> String {
            match active_metric {
                StatsMetric::Score => side_total,
                StatsMetric::Accuracy => side_acc.map(|v| self.w.percent(v)).unwrap_or_else(|| "—".into()),
                StatsMetric::Combo => side_combo
                    .map(|n| format!("{}x", self.w.lang().group(n.max(0) as u64)))
                    .unwrap_or_else(|| "—".into()),
                StatsMetric::Misses => side_miss
                    .map(|n| format!("{} {}", theme::CROSS, self.w.lang().group(n)))
                    .unwrap_or_else(|| "—".into()),
            }
        };
        let summary = |seat: &Seat, headline: String| {
            let colour = player_colour(seat);
            let sname = label(seat);
            column![
                row![player_face(&sname, seat.osu_id, 22.), clipped(sname, 13.5, colour)]
                    .spacing(7)
                    .align_y(Alignment::Center),
                strong(headline, 24., INK),
            ]
            .spacing(4)
            .width(Length::Fill)
        };
        let chart_title_key = match active_metric {
            StatsMetric::Score => "archive-by-round",
            StatsMetric::Accuracy => "archive-by-round-acc",
            StatsMetric::Combo => "archive-by-round-combo",
            StatsMetric::Misses => "archive-by-round-misses",
        };
        let chart_head: View = if self.wide >= 560. {
            row![strong(self.w.t(chart_title_key), 17., INK), ui::grow(), switcher]
                .align_y(Alignment::Center)
                .into()
        } else {
            column![strong(self.w.t(chart_title_key), 17., INK), switcher].spacing(10).into()
        };
        let mut chart = column![
            chart_head,
            row![
                summary(a, metric_headline(left_acc, left_combo, left_miss, left_total)),
                summary(b, metric_headline(right_acc, right_combo, right_miss, right_total)),
            ]
            .spacing(16),
        ]
        .spacing(14);
        let series = round_metric_series(sheet, [a.player, b.player], active_metric);
        let winners: Vec<Option<usize>> = sheet
            .rounds
            .iter()
            .map(|r| {
                if r.round.winner == Some(a.player) {
                    Some(0)
                } else if r.round.winner == Some(b.player) {
                    Some(1)
                } else {
                    None
                }
            })
            .collect();
        let max_cols = if self.wide < 520. { 4 } else { 6 };
        for ((points, round_wins), rounds) in series
            .chunks(max_cols)
            .zip(winners.chunks(max_cols))
            .zip(sheet.rounds.chunks(max_cols))
        {
            let mut labels = row![];
            for (round, win_side) in rounds.iter().zip(round_wins.iter()) {
                let mut cell = column![slot_tag(&round.round.slot)].spacing(4).align_x(Alignment::Center);
                if let Some(side) = win_side {
                    cell = cell.push(container(Space::new()).width(22).height(3).style(plate(colours[*side], 2.)));
                } else {
                    cell = cell.push(Space::new().height(3));
                }
                labels = labels.push(container(cell).center_x(Length::Fill));
            }
            chart = chart.push(
                column![
                    canvas::Canvas::new(MetricChart {
                        points: points.to_vec(),
                        metric: active_metric,
                        colours,
                        alpha: ui::fade(),
                    })
                    .width(Length::Fill)
                    .height(224),
                    row![
                        Space::new().width(CHART_PLOT_LEFT),
                        labels.width(Length::Fill),
                        Space::new().width(CHART_PLOT_RIGHT),
                    ],
                ]
                .spacing(6),
            );
        }
        let chart = panel(chart);

        let metric_keys = [
            "archive-accuracy",
            "archive-peak",
            "archive-combo",
            "archive-misses",
            "archive-average",
            "archive-best",
            "duels-won",
            "duels-match-cost",
            "archive-own",
            "archive-away",
        ];
        let mut leads_a = 0usize;
        let mut leads_b = 0usize;
        let mut row_adv = Vec::with_capacity(metric_keys.len());
        for (i, key) in metric_keys.iter().enumerate() {
            let (l, r) = (&left[i], &right[i]);
            let lower_better = *key == "archive-misses";
            let adv = l
                .1
                .zip(r.1)
                .filter(|_| l.0 != r.0 && l.0 != "—" && r.0 != "—")
                .and_then(|(lv, rv)| metric_advantage(key, lv, rv, lower_better));
            if let Some((0, _)) = adv {
                leads_a += 1;
            } else if let Some((1, _)) = adv {
                leads_b += 1;
            }
            row_adv.push(adv);
        }
        let compare_players = container(
            row![
                row![player_face(&name_a, a.osu_id, 24.), clipped(name_a.clone(), 13.5, colours[0])]
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .width(Length::Fill),
                container(
                    row![
                        strong(leads_a.to_string(), 13., colours[0]),
                        words(":".into(), 12.5, MUTED),
                        strong(leads_b.to_string(), 13., colours[1]),
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center),
                )
                .padding([3, 9])
                .style(plate(Color { a: 0.55, ..theme::GROUND }, 7.)),
                row![clipped_aligned(name_b.clone(), 13.5, colours[1], true), player_face(&name_b, b.osu_id, 24.)]
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .width(Length::Fill),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([8, 12])
        .width(Length::Fill)
        .style(plate(super::ROW, 10.));
        let mut table = column![strong(self.w.t("archive-compare"), 17., INK), compare_players].spacing(10);
        for (sec_key, range) in [
            ("archive-section-play", 0..4),
            ("archive-section-score", 4..8),
            ("archive-section-draft", 8..10),
        ] {
            let mut sec_col = column![strong(self.w.t(sec_key), 11.5, FAINT)].spacing(8);
            for i in range {
                let key = metric_keys[i];
                let (l, r) = (&left[i], &right[i]);
                let adv = row_adv[i];
                let lead = adv.map(|(s, _)| s);
                let val_view = |text_val: &str, side: usize| -> View<'a> {
                    if lead == Some(side) {
                        container(strong(text_val.to_owned(), 14.5, colours[side]))
                            .padding([2, 7])
                            .style(plate(Color { a: 0.14, ..colours[side] }, 6.))
                            .into()
                    } else {
                        container(strong(
                            text_val.to_owned(),
                            14.5,
                            if text_val == "—" { FAINT } else { INK },
                        ))
                        .padding([2, 0])
                        .into()
                    }
                };
                let metric_title: View = if key == "duels-match-cost" {
                    ui::tip(
                        row![words(self.w.t(key), 13., MUTED), glyph(Icon::Help, 12., FAINT)]
                            .spacing(5)
                            .align_y(Alignment::Center),
                        self.w.t("duels-match-cost-tip"),
                    )
                } else {
                    words(self.w.t(key), 13., MUTED)
                };
                let mut label_row = row![metric_title].spacing(6).align_y(Alignment::Center);
                if let Some((leader, _)) = adv {
                    if let Some((lv, rv)) = l.1.zip(r.1) {
                        if let Some(delta) = metric_delta(self.w, key, lv, rv) {
                            label_row = label_row.push(strong(delta, 11.5, Color { a: 0.85, ..colours[leader] }));
                        }
                    }
                }
                let diverging: View = match adv {
                    Some((side, strength)) => {
                        let frac = (strength.clamp(0.14, 1.0) * 500.0).round() as u16;
                        let left_half: View = if side == 0 {
                            let mut pieces = row![].align_y(Alignment::Center);
                            if let Some(gap) = 500u16.checked_sub(frac).filter(|&g| g > 0) {
                                pieces = pieces.push(container(Space::new()).width(Length::FillPortion(gap)));
                            }
                            pieces
                                .push(
                                    container(Space::new())
                                        .width(Length::FillPortion(frac.max(1)))
                                        .height(4)
                                        .style(plate(colours[0], 2.)),
                                )
                                .width(Length::FillPortion(1))
                                .into()
                        } else {
                            container(Space::new()).width(Length::FillPortion(1)).into()
                        };
                        let right_half: View = if side == 1 {
                            let mut pieces = row![container(Space::new())
                                .width(Length::FillPortion(frac.max(1)))
                                .height(4)
                                .style(plate(colours[1], 2.))]
                            .align_y(Alignment::Center);
                            if let Some(gap) = 500u16.checked_sub(frac).filter(|&g| g > 0) {
                                pieces = pieces.push(container(Space::new()).width(Length::FillPortion(gap)));
                            }
                            pieces.width(Length::FillPortion(1)).into()
                        } else {
                            container(Space::new()).width(Length::FillPortion(1)).into()
                        };
                        container(row![left_half, right_half].spacing(4).align_y(Alignment::Center))
                            .width(Length::Fill)
                            .height(4)
                            .style(plate(Color::from_rgba(1.0, 1.0, 1.0, 0.05), 3.))
                            .into()
                    }
                    None => container(
                        container(Space::new())
                            .width(4)
                            .height(4)
                            .style(plate(Color::from_rgba(1.0, 1.0, 1.0, 0.18), 2.)),
                    )
                    .center_x(Length::Fill)
                    .center_y(4)
                    .style(plate(Color::from_rgba(1.0, 1.0, 1.0, 0.05), 3.))
                    .into(),
                };
                let center_col = column![label_row, diverging].spacing(4).align_x(Alignment::Center);
                sec_col = sec_col.push(
                    row![
                        container(val_view(&l.0, 0))
                            .width(Length::FillPortion(3))
                            .align_x(Alignment::Start),
                        container(center_col)
                            .width(Length::FillPortion(5))
                            .center_x(Length::FillPortion(5)),
                        container(val_view(&r.0, 1))
                            .width(Length::FillPortion(3))
                            .align_x(Alignment::End),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                );
            }
            table = table.push(
                container(sec_col)
                    .padding([10, 12])
                    .width(Length::Fill)
                    .style(plate(super::ROW, 10.)),
            );
        }
        let table = panel(table);

        // 3. Round Margins + Mod Breakdown
        let margins_card = {
            let mut body = column![strong(self.w.t("archive-margins"), 17., INK)].spacing(12);
            let mut rows_data = Vec::new();
            let mut max_gap = 1i64;
            for r in &sheet.rounds {
                let sa = r.round.scores.get(&a.player.to_string()).map(|s| s.score.max(0));
                let sb = r.round.scores.get(&b.player.to_string()).map(|s| s.score.max(0));
                if let (Some(va), Some(vb)) = (sa, sb) {
                    let gap = (va - vb).abs();
                    max_gap = max_gap.max(gap);
                    let win_side = if va > vb {
                        Some(0usize)
                    } else if vb > va {
                        Some(1usize)
                    } else {
                        None
                    };
                    let is_break = r.round.picked_by.is_some()
                        && r.round.winner.is_some()
                        && r.round.winner != r.round.picked_by;
                    rows_data.push((r.round.slot.clone(), win_side, gap, is_break));
                }
            }
            if rows_data.is_empty() {
                body = body.push(words("—".into(), 14., FAINT));
            } else {
                for (slot, win_side, gap, is_break) in rows_data {
                    let frac = ((gap as f64 / max_gap as f64).clamp(0.06, 1.0) * 500.0).round() as u16;
                    let left_half: View = match win_side {
                        Some(0) => row![
                            container(Space::new()).width(Length::FillPortion(500u16.saturating_sub(frac).max(1))),
                            container(Space::new())
                                .width(Length::FillPortion(frac))
                                .height(8)
                                .style(plate(colours[0], 4.)),
                        ]
                        .width(Length::FillPortion(1))
                        .align_y(Alignment::Center)
                        .into(),
                        _ => container(Space::new()).width(Length::FillPortion(1)).into(),
                    };
                    let right_half: View = match win_side {
                        Some(1) => row![
                            container(Space::new())
                                .width(Length::FillPortion(frac))
                                .height(8)
                                .style(plate(colours[1], 4.)),
                            container(Space::new()).width(Length::FillPortion(500u16.saturating_sub(frac).max(1))),
                        ]
                        .width(Length::FillPortion(1))
                        .align_y(Alignment::Center)
                        .into(),
                        _ => container(Space::new()).width(Length::FillPortion(1)).into(),
                    };
                    let diverging = container(
                        row![left_half, right_half]
                            .spacing(4)
                            .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding([4, 6])
                    .style(plate(super::ROW, 6.));
                    let gap_col = win_side.map(|s| colours[s]).unwrap_or(MUTED);
                    let break_slot: View = if is_break {
                        let br_col = iced::color!(0xffb74d);
                        let badge = ui::tip(
                            container(strong(self.w.t("archive-break"), 10.5, br_col))
                                .padding([2, 6])
                                .style(plate(Color { a: 0.14, ..br_col }, 5.)),
                            self.w.t("archive-break-tip"),
                        );
                        container(badge).width(52).align_x(Alignment::Center).into()
                    } else {
                        Space::new().width(52).into()
                    };
                    let right_meta = row![
                        container(strong(format!("+{}", compact_score(gap)), 13., gap_col))
                            .width(56)
                            .align_x(Alignment::End),
                        break_slot,
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center);
                    body = body.push(
                        row![margin_banner(&slot), diverging, right_meta]
                            .spacing(10)
                            .align_y(Alignment::Center),
                    );
                }
            }
            panel(body)
        };

        let mods_card = {
            let mut body = column![strong(self.w.t("archive-mod-groups"), 17., INK)].spacing(12);
            let groups = mod_breakdown(sheet, a.player, b.player);
            if groups.is_empty() {
                body = body.push(words("—".into(), 14., FAINT));
            } else {
                for g in groups {
                    let avg_a = g.avg_acc_a.map(|v| self.w.percent(v)).unwrap_or_else(|| "—".into());
                    let avg_b = g.avg_acc_b.map(|v| self.w.percent(v)).unwrap_or_else(|| "—".into());
                    let sr_pill: View = g
                        .avg_stars
                        .filter(|v| *v > 0.)
                        .map(|v| crate::dossier::star_pill(self.w.decimal(v, 2), v as f32, 11.))
                        .unwrap_or_else(|| Space::new().into());
                    let w_a_col = if g.wins_a > g.wins_b { colours[0] } else { INK };
                    let w_b_col = if g.wins_b > g.wins_a { colours[1] } else { INK };
                    body = body.push(
                        row![
                            slot_tag(&g.group),
                            row![
                                strong(g.wins_a.to_string(), 15., w_a_col),
                                words(":".into(), 14., MUTED),
                                strong(g.wins_b.to_string(), 15., w_b_col),
                            ]
                            .spacing(4)
                            .width(42)
                            .align_y(Alignment::Center),
                            container(thin_bar(g.wins_a, g.wins_a + g.wins_b, colours[0], colours[1])).width(Length::Fill),
                            words(avg_a, 13., colours[0]),
                            words(avg_b, 13., colours[1]),
                            sr_pill,
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center),
                    );
                }
            }
            panel(body)
        };

        let body_grid: View = if self.wide >= 930. {
            row![
                column![chart, margins_card].spacing(16).width(Length::FillPortion(11)),
                column![table, mods_card].spacing(16).width(Length::FillPortion(10)),
            ]
            .spacing(16)
            .into()
        } else {
            column![chart, table, margins_card, mods_card].spacing(16).into()
        };

        column![highlights_strip, body_grid].spacing(16).into()
    }
}

struct Highlights {
    closest: Option<(String, i64, Option<i64>)>,
    biggest: Option<(String, i64, Option<i64>)>,
    top_play: Option<(String, i64, i64, Option<f64>)>,
    sum_a: u64,
    sum_b: u64,
}

fn series_highlights(sheet: &ResultSheet, a: i64, b: i64) -> Highlights {
    let (ka, kb) = (a.to_string(), b.to_string());
    let mut closest: Option<(String, i64, Option<i64>)> = None;
    let mut biggest: Option<(String, i64, Option<i64>)> = None;
    let mut top_play: Option<(String, i64, i64, Option<f64>)> = None;
    let (mut sum_a, mut sum_b) = (0u64, 0u64);
    for r in &sheet.rounds {
        let sa = r.round.scores.get(&ka);
        let sb = r.round.scores.get(&kb);
        if let Some(pa) = sa {
            let v = pa.score.max(0);
            sum_a += v as u64;
            if top_play.as_ref().is_none_or(|t| v > t.2) {
                top_play = Some((r.round.slot.clone(), a, v, accuracy(pa)));
            }
        }
        if let Some(pb) = sb {
            let v = pb.score.max(0);
            sum_b += v as u64;
            if top_play.as_ref().is_none_or(|t| v > t.2) {
                top_play = Some((r.round.slot.clone(), b, v, accuracy(pb)));
            }
        }
        if let (Some(pa), Some(pb)) = (sa, sb) {
            let (va, vb) = (pa.score.max(0), pb.score.max(0));
            let diff = (va - vb).abs();
            let who = r.round.winner.or_else(|| {
                if va > vb {
                    Some(a)
                } else if vb > va {
                    Some(b)
                } else {
                    None
                }
            });
            if closest.as_ref().is_none_or(|c| diff < c.1) {
                closest = Some((r.round.slot.clone(), diff, who));
            }
            if biggest.as_ref().is_none_or(|g| diff > g.1) {
                biggest = Some((r.round.slot.clone(), diff, who));
            }
        }
    }
    Highlights {
        closest,
        biggest,
        top_play,
        sum_a,
        sum_b,
    }
}

#[derive(Debug, Clone, PartialEq)]
struct ModGroupStats {
    group: String,
    wins_a: u32,
    wins_b: u32,
    avg_acc_a: Option<f64>,
    avg_acc_b: Option<f64>,
    avg_stars: Option<f64>,
}

fn slot_mod_group(slot: &str) -> &str {
    if slot == "TB" {
        "TB"
    } else if slot.len() >= 2 {
        &slot[..2]
    } else {
        slot
    }
}

fn mod_breakdown(sheet: &ResultSheet, a: i64, b: i64) -> Vec<ModGroupStats> {
    let (ka, kb) = (a.to_string(), b.to_string());
    let mut order: Vec<String> = Vec::new();
    let mut acc: HashMap<String, (u32, u32, Vec<f64>, Vec<f64>, Vec<f64>)> = HashMap::new();
    for r in &sheet.rounds {
        let group = slot_mod_group(&r.round.slot).to_owned();
        if !acc.contains_key(&group) {
            order.push(group.clone());
        }
        let item = acc.entry(group).or_insert_with(|| (0, 0, Vec::new(), Vec::new(), Vec::new()));
        if r.round.winner == Some(a) {
            item.0 += 1;
        } else if r.round.winner == Some(b) {
            item.1 += 1;
        }
        if let Some(va) = r.round.scores.get(&ka).and_then(accuracy) {
            item.2.push(va);
        }
        if let Some(vb) = r.round.scores.get(&kb).and_then(accuracy) {
            item.3.push(vb);
        }
        if let Some(sr) = sheet.pool.iter().find(|e| e.slot == r.round.slot).and_then(|e| e.stars).filter(|v| *v > 0.) {
            item.4.push(f64::from(sr));
        }
    }
    let rank = |g: &str| match g {
        "NM" => 0,
        "HD" => 1,
        "HR" => 2,
        "DT" => 3,
        "FM" => 4,
        "TB" => 5,
        _ => 6,
    };
    order.sort_by_key(|g| rank(g));
    let mean = |vals: &[f64]| (!vals.is_empty()).then(|| vals.iter().sum::<f64>() / vals.len() as f64);
    order
        .into_iter()
        .map(|group| {
            let (wins_a, wins_b, acc_a, acc_b, stars) = acc.remove(&group).unwrap();
            ModGroupStats {
                group,
                wins_a,
                wins_b,
                avg_acc_a: mean(&acc_a),
                avg_acc_b: mean(&acc_b),
                avg_stars: mean(&stars),
            }
        })
        .collect()
}

fn metric_advantage(key: &str, lv: f64, rv: f64, lower_better: bool) -> Option<(usize, f32)> {
    if lv < 0. || rv < 0. {
        return None;
    }
    let diff = (lv - rv).abs();
    if diff < 1e-9 {
        return None;
    }
    let leader = usize::from((lv < rv) != lower_better);
    let strength = match key {
        "archive-accuracy" | "archive-peak" => (diff / 12.0).clamp(0.14, 1.0) as f32,
        "duels-match-cost" => (diff / 0.8).clamp(0.14, 1.0) as f32,
        "archive-own" | "archive-away" => diff.clamp(0.14, 1.0) as f32,
        _ => (diff / lv.max(rv).max(1e-6)).clamp(0.14, 1.0) as f32,
    };
    Some((leader, strength))
}

fn metric_delta(w: &Words, key: &str, lv: f64, rv: f64) -> Option<String> {
    let diff = (lv - rv).abs();
    if diff < 1e-9 {
        return None;
    }
    match key {
        "archive-accuracy" | "archive-peak" => Some(format!("+{}%", w.decimal(diff, 2))),
        "archive-combo" => Some(format!("+{}x", w.lang().group(diff.round() as u64))),
        "archive-misses" => Some(format!("−{}", w.lang().group(diff.round() as u64))),
        "archive-average" | "archive-best" => Some(format!("+{}", compact_score(diff.round() as i64))),
        "duels-match-cost" => Some(format!("+{}", w.decimal(diff, 2))),
        _ => None,
    }
}

fn round_metric_series(sheet: &ResultSheet, ids: [i64; 2], metric: StatsMetric) -> Vec<[Option<f64>; 2]> {
    let keys = ids.map(|id| id.to_string());
    sheet
        .rounds
        .iter()
        .map(|r| {
            std::array::from_fn(|i| {
                let s = r.round.scores.get(&keys[i])?;
                match metric {
                    StatsMetric::Score => Some(s.score.max(0) as f64),
                    StatsMetric::Accuracy => accuracy(s),
                    StatsMetric::Combo => s.combo.map(|c| c.max(0) as f64),
                    StatsMetric::Misses => s.misses.map(|m| m as f64),
                }
            })
        })
        .collect()
}

fn format_metric_value(metric: StatsMetric, v: f64) -> String {
    match metric {
        StatsMetric::Score => compact_score(v.round() as i64),
        StatsMetric::Accuracy => format!("{v:.1}%"),
        StatsMetric::Combo => format!("{}x", v.round() as i64),
        StatsMetric::Misses => format!("{}", v.round() as i64),
    }
}

fn series_misses(scores: &[&Played]) -> Option<u64> {
    scores.iter().any(|s| s.misses.is_some()).then(|| scores.iter().map(|s| u64::from(s.misses.unwrap_or(0))).sum())
}

fn series_match_cost(sheet: &ResultSheet, a: i64, b: i64) -> Option<(f64, f64)> {
    let (a_id, b_id) = (a.to_string(), b.to_string());
    let mut sum_a = 0.0;
    let mut sum_b = 0.0;
    let mut n = 0usize;
    for r in &sheet.rounds {
        let (Some(pa), Some(pb)) = (r.round.scores.get(&a_id), r.round.scores.get(&b_id)) else { continue };
        let (sa, sb) = (pa.score.max(0) as f64, pb.score.max(0) as f64);
        let avg = (sa + sb) / 2.0;
        if avg <= 0.0 {
            continue;
        }
        sum_a += sa / avg;
        sum_b += sb / avg;
        n += 1;
    }
    if n == 0 {
        return None;
    }
    let factor = (2.0 / (n as f64 + 2.0)) * 1.2;
    Some((sum_a * factor, sum_b * factor))
}

fn compact_score(v: i64) -> String {
    if v >= 1_000_000 {
        format!("{:.2}M", v as f64 / 1_000_000.)
    } else if v >= 100_000 {
        format!("{}k", (v + 500) / 1_000)
    } else if v >= 10_000 {
        format!("{:.1}k", v as f64 / 1_000.)
    } else {
        v.to_string()
    }
}

#[cfg(test)]
fn round_scores(sheet: &ResultSheet, ids: [i64; 2]) -> Vec<[Option<i64>; 2]> {
    let keys = ids.map(|id| id.to_string());
    sheet.rounds.iter().map(|r| {
        std::array::from_fn(|i| r.round.scores.get(&keys[i]).map(|s| s.score.max(0)))
    }).collect()
}

const CHART_PLOT_LEFT: f32 = 48.0;
const CHART_PLOT_RIGHT: f32 = 14.0;
const CHART_PLOT_TOP: f32 = 26.0;
const CHART_PLOT_BOTTOM: f32 = 26.0;

fn smooth_metric_path(points: &[Point], ground: Option<f32>) -> canvas::Path {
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
        tangents[k] = if slopes[k - 1] * slopes[k] <= 0.0 { 0.0 } else { (slopes[k - 1] + slopes[k]) * 0.5 };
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
    canvas::Path::new(|b| {
        if let Some(ground) = ground {
            b.move_to(Point::new(points[0].x, ground));
            b.line_to(points[0]);
        } else {
            b.move_to(points[0]);
        }
        for k in 0..n.saturating_sub(1) {
            let dx = (points[k + 1].x - points[k].x) / 3.0;
            let c1 = Point::new(points[k].x + dx, points[k].y + tangents[k] * dx);
            let c2 = Point::new(points[k + 1].x - dx, points[k + 1].y - tangents[k + 1] * dx);
            b.bezier_curve_to(c1, c2, points[k + 1]);
        }
        if let Some(ground) = ground {
            b.line_to(Point::new(points[n - 1].x, ground));
            b.close();
        }
    })
}

fn nice_chart_bounds(metric: StatsMetric, raw_min: f64, raw_max: f64) -> (f64, f64) {
    match metric {
        StatsMetric::Accuracy => {
            let low = (raw_min - 2.0).floor().max(0.0);
            let high = if raw_max >= 98.0 { 100.0 } else { (raw_max + 2.0).ceil().min(100.0) };
            (low.min(high - 4.0).max(0.0), high)
        }
        StatsMetric::Score => {
            let span = (raw_max - raw_min).max(10_000.0);
            let low = if raw_min < span * 0.35 { 0.0 } else { (raw_min - span * 0.08).max(0.0) };
            let high = raw_max + span * 0.08;
            (low, high)
        }
        StatsMetric::Combo => {
            let span = (raw_max - raw_min).max(50.0);
            let low = if raw_min < span * 0.35 { 0.0 } else { (raw_min - span * 0.1).max(0.0) };
            (low, raw_max + span * 0.1)
        }
        StatsMetric::Misses => {
            let span = (raw_max - raw_min).max(4.0);
            (0.0, raw_max.max(4.0) + span * 0.1)
        }
    }
}

struct MetricChart {
    points: Vec<[Option<f64>; 2]>,
    metric: StatsMetric,
    colours: [Color; 2],
    alpha: f32,
}

impl canvas::Program<Parent> for MetricChart {
    type State = ();
    fn draw(&self, _: &(), renderer: &iced::Renderer, _: &iced::Theme, bounds: iced::Rectangle,
        _: iced::mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let values: Vec<f64> = self.points.iter().flatten().flatten().copied().collect();
        let Some(&raw_min) = values.iter().min_by(|a, b| a.total_cmp(b)) else { return vec![] };
        let raw_max = *values.iter().max_by(|a, b| a.total_cmp(b)).unwrap_or(&raw_min);
        let (min, max) = nice_chart_bounds(self.metric, raw_min, raw_max);
        let span = (max - min).max(1e-6) as f32;
        let plot_left = CHART_PLOT_LEFT.min(bounds.width * 0.2);
        let plot_right = (bounds.width - CHART_PLOT_RIGHT).max(plot_left + 10.0);
        let plot_w = plot_right - plot_left;
        let top_y = CHART_PLOT_TOP;
        let ground = (bounds.height - CHART_PLOT_BOTTOM).max(top_y + 20.0);
        let plot_h = ground - top_y;
        let step = plot_w / self.points.len().max(1) as f32;
        let y = |v: f64| ground - ((v - min) as f32 / span).clamp(0.0, 1.0) * plot_h;

        for i in 0..=2 {
            let frac = i as f32 / 2.0;
            let h = top_y + plot_h * frac;
            frame.stroke(
                &canvas::Path::line(Point::new(plot_left, h), Point::new(plot_right, h)),
                canvas::Stroke::default().with_color(Color { a: 0.045 * self.alpha, ..INK }),
            );
            let tick_val = max - (max - min) * f64::from(frac);
            frame.fill_text(canvas::Text {
                content: format_metric_value(self.metric, tick_val),
                position: Point::new(plot_left - 8.0, h),
                color: Color { a: 0.45 * self.alpha, ..MUTED },
                size: 10.5.into(),
                font: theme::SANS,
                align_x: iced::alignment::Horizontal::Right.into(),
                align_y: iced::alignment::Vertical::Center,
                ..Default::default()
            });
        }

        let mut pts = Vec::with_capacity(self.points.len());
        let mut ys = Vec::with_capacity(self.points.len());
        for scores in &self.points {
            let y0 = scores[0].map(y);
            let y1 = scores[1].map(y);
            let mut l0 = y0.map(|p| {
                let above = scores[1].map_or(true, |other| scores[0].unwrap() >= other);
                p + if above { -15. } else { 15. }
            });
            let mut l1 = y1.map(|p| {
                let above = scores[0].map_or(false, |other| scores[1].unwrap() > other);
                p + if above { -15. } else { 15. }
            });
            if let (Some(a), Some(b)) = (l0.as_mut(), l1.as_mut()) {
                let diff = (*a - *b).abs();
                if diff < 22. {
                    let push = (22. - diff) * 0.5;
                    if *a <= *b { *a -= push; *b += push; } else { *a += push; *b -= push; }
                }
            }
            let clamp_y = |v: f32| v.clamp(10., (bounds.height - 10.).max(10.));
            pts.push([y0, y1]);
            ys.push([l0.map(clamp_y), l1.map(clamp_y)]);
        }

        for side in 0..2 {
            let col = self.colours[side];
            let colour = Color { a: self.alpha, ..col };
            let shade = canvas::gradient::Linear::new(Point::new(0.0, top_y), Point::new(0.0, ground))
                .add_stop(0.0, Color { a: 0.16 * self.alpha, ..col })
                .add_stop(1.0, Color { a: 0.0, ..col });
            let mut seg: Vec<(Point, f64, f32)> = Vec::new();
            let flush = |frame: &mut canvas::Frame, seg: &[(Point, f64, f32)]| {
                let line_pts: Vec<Point> = seg.iter().map(|(p, _, _)| *p).collect();
                if line_pts.len() >= 2 {
                    frame.fill(
                        &smooth_metric_path(&line_pts, Some(ground)),
                        canvas::Fill {
                            style: canvas::Style::Gradient(shade.into()),
                            ..canvas::Fill::default()
                        },
                    );
                    frame.stroke(
                        &smooth_metric_path(&line_pts, None),
                        canvas::Stroke::default()
                            .with_color(colour)
                            .with_width(2.6)
                            .with_line_join(canvas::LineJoin::Round)
                            .with_line_cap(canvas::LineCap::Round),
                    );
                }
                for &(point, val, label_y) in seg {
                    frame.fill(&canvas::Path::circle(point, 6.0), Color { a: 0.22 * self.alpha, ..col });
                    frame.fill(&canvas::Path::circle(point, 3.6), colour);
                    frame.fill(&canvas::Path::circle(point, 1.4), Color { a: 0.85 * self.alpha, ..INK });
                    frame.fill_text(canvas::Text {
                        content: format_metric_value(self.metric, val),
                        position: Point::new(point.x, label_y),
                        color: colour,
                        size: 12.0.into(),
                        font: theme::SANS_SEMI,
                        align_x: iced::alignment::Horizontal::Center.into(),
                        align_y: iced::alignment::Vertical::Center,
                        ..Default::default()
                    });
                }
            };
            for (at, scores) in self.points.iter().enumerate() {
                if let Some(v) = scores[side] {
                    let point = Point::new(plot_left + (at as f32 + 0.5) * step, pts[at][side].unwrap());
                    seg.push((point, v, ys[at][side].unwrap()));
                } else if !seg.is_empty() {
                    flush(&mut frame, &seg);
                    seg.clear();
                }
            }
            if !seg.is_empty() {
                flush(&mut frame, &seg);
            }
        }
        vec![frame.into_geometry()]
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

struct Graph(Vec<i64>, f32);
impl canvas::Program<Parent> for Graph {
    type State = ();
    fn draw(
        &self,
        _: &(),
        renderer: &iced::Renderer,
        _: &iced::Theme,
        bounds: iced::Rectangle,
        _: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let low = *self.0.iter().min().unwrap_or(&0);
        let high = *self.0.iter().max().unwrap_or(&0);
        let mut points = Vec::new();
        for (i, v) in self.0.iter().enumerate() {
            let f = if high == low { 0.5 } else { (v - low) as f32 / (high - low) as f32 };
            points.push(Point::new(
                4. + (bounds.width - 8.) * i as f32 / (self.0.len() - 1) as f32,
                bounds.height - 8. - (bounds.height - 16.) * f,
            ));
        }
        let last = points[points.len() - 1];
        let path = |fill: bool| {
            canvas::Path::new(|b| {
                b.move_to(points[0]);
                for &p in &points[1..] {
                    b.line_to(p);
                }
                if fill {
                    b.line_to(Point::new(last.x, bounds.height));
                    b.line_to(Point::new(4., bounds.height));
                    b.close();
                }
            })
        };
        let accent = Color {
            a: self.1,
            ..theme::ACCENT
        };
        frame.fill(
            &path(true),
            Color {
                a: 0.14 * self.1,
                ..accent
            },
        );
        frame.stroke(&path(false), canvas::Stroke::default().with_width(2.6).with_color(accent));
        frame.fill(&canvas::Path::circle(last, 4.), accent);
        vec![frame.into_geometry()]
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chart_preserves_missing_scores_and_the_viewers_side() {
        use crate::duels::RecordedRound;
        let mut first = RecordedRound { round: Default::default(), title: None };
        first.round.scores.insert("7".into(), Played { score: 0, ..Default::default() });
        let mut second = RecordedRound { round: Default::default(), title: None };
        second.round.scores.insert("8".into(), Played { score: 42, ..Default::default() });
        second.round.scores.insert("7".into(), Played { score: 36, ..Default::default() });
        let sheet = ResultSheet { rounds: vec![first, second], ..Default::default() };
        assert_eq!(round_scores(&sheet, [8, 7]), [[None, Some(0)], [Some(42), Some(36)]]);
    }

    #[test]
    fn covers_follow_the_viewport_across_pages_and_back() {
        let mut state = State::default();
        state.rows = (1..=90).map(|id| Running { cover_set: Some(id), ..Default::default() }).collect();
        let mut effects = vec![];
        state.fetch_covers(&HashMap::new(), &mut effects);
        assert!(effects.contains(&Effect::ArchiveCover(1)));
        assert_eq!(effects.len(), 4);
        state.fetching.clear();
        effects.clear();
        state.update(Message::Scrolled(70));
        state.fetch_covers(&HashMap::new(), &mut effects);
        assert!(effects.contains(&Effect::ArchiveCover(71)));
        state.fetching.clear();
        effects.clear();
        state.update(Message::Scrolled(0));
        state.fetch_covers(&HashMap::new(), &mut effects);
        assert!(effects.contains(&Effect::ArchiveCover(1)));
    }

    #[test]
    fn selecting_a_recent_duel_opens_a_browsable_history() {
        let mut state = State::default();
        let row = Running {
            id: "recent".into(),
            ..Running::default()
        };
        assert_eq!(state.update(Message::Select(row)), Some(Effect::ArchiveResult("recent".into())));
        assert!(state.browsing && state.selected.is_some());
        state.update(Message::Result("recent".into(), Err("offline".into())));
        let retry = state.selected.as_ref().unwrap().0.clone();
        assert_eq!(state.update(Message::Select(retry)), Some(Effect::ArchiveResult("recent".into())));
        state.update(Message::Back);
        assert!(!state.browsing && state.selected.is_none());
    }

    #[test]
    fn closing_a_result_ignores_late_reads_and_keeps_older_pages() {
        let mut state = State::default();
        assert_eq!(state.update(Message::Open), Some(Effect::ArchivePage(Default::default())));
        let row = Running {
            id: "a".into(),
            ..Running::default()
        };
        state.update(Message::Loaded(
            Default::default(),
            Ok(ArchivePage {
                duels: vec![row.clone()],
                next: Some(row.id.clone()),
                ..Default::default()
            }),
        ));
        assert_eq!(
            state.update(Message::More),
            Some(Effect::ArchivePage(ArchiveQuery {
                before: Some(row.id.clone()),
                ..Default::default()
            }))
        );
        assert_eq!(state.update(Message::More), None);
        state.update(Message::Select(row.clone()));
        state.update(Message::Back);
        state.update(Message::Result(row.id.clone(), Ok(Default::default())));
        state.update(Message::Loaded(
            ArchiveQuery {
                before: Some(row.id),
                ..Default::default()
            },
            Ok(ArchivePage::default()),
        ));
        assert!(state.selected.is_none() && state.browsing && state.next.is_none());
        assert_eq!(state.rows.len(), 1);
    }

    #[test]
    fn search_ignores_outdated_pages_and_filters_legacy_results() {
        let mut state = State::default();
        state.update(Message::Open);
        state.update(Message::Type("mosh".into()));
        state.update(Message::Filter(Some("rated")));
        state.update(Message::Loaded(Default::default(), Ok(Default::default())));
        assert!(state.loading);
        assert_eq!(state.update(Message::Search("mos".into())), None);
        let mut row = Running {
            mode: "rated".into(),
            players: vec![Seat {
                name: Some("hMosha".into()),
                ..Default::default()
            }],
            ..Default::default()
        };
        let mut page = ArchivePage::default();
        page.duels.push(row.clone());
        row.mode = "direct".into();
        page.duels.push(row);
        state.update(Message::Loaded(state.query.clone(), Ok(page)));
        assert_eq!(state.rows.len(), 1);
        assert_eq!(state.rows[0].mode, "rated");
    }

    #[test]
    fn archived_colours_follow_the_recorded_side_even_when_the_viewer_moves_left() {
        let duel = Running {
            players: vec![
                Seat {
                    player: 1,
                    side: Some("A".into()),
                    ..Default::default()
                },
                Seat {
                    player: 2,
                    side: Some("B".into()),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let (left, right, _, _) = ordered(&duel, Some(2)).unwrap();
        assert_eq!(player_colour(left), super::super::SIDE_B);
        assert_eq!(player_colour(right), super::super::SIDE_A);
        assert_eq!(player_colour(&Seat::default()), INK);
    }

    #[test]
    fn viewer_on_side_b_keeps_their_own_score() {
        let mut duel = Running::default();
        duel.players = vec![
            Seat {
                player: 1,
                ..Default::default()
            },
            Seat {
                player: 2,
                ..Default::default()
            },
        ];
        duel.wins.b = 3;
        let (left, right, x, y) = ordered(&duel, Some(2)).unwrap();
        assert_eq!((left.player, right.player, x, y), (2, 1, 3, 0));
        assert_eq!(ordered(&duel, Some(3)).unwrap().0.player, 1);
    }

    #[test]
    fn legacy_rounds_work_without_pool_data() {
        let sheet: ResultSheet = serde_json::from_str(r#"{"rounds":[{"ordinal":1,"slot":"NM1","scores":{"1":{"score":300}}}]}"#).unwrap();
        assert!(sheet.pool.is_empty() && sheet.duel.is_none());
        assert_eq!(sheet.rounds[0].round.scores["1"].misses, None);
        let mut state = State::default();
        state.update(Message::Tab(Tab::Stats));
        state.update(Message::Select(Default::default()));
        assert_eq!(state.tab, Tab::Rounds);
    }

    #[test]
    fn misses_and_match_cost_handle_partial_zero_miss_and_round_weights() {
        let zero_omitted = Played { score: 982_490, misses: None, ..Default::default() };
        let with_misses = Played { score: 43_991, misses: Some(170), ..Default::default() };
        assert_eq!(series_misses(&[&zero_omitted, &with_misses]), Some(170));
        assert_eq!(series_misses(&[&zero_omitted]), None);

        assert_eq!(compact_score(1_033_205), "1.03M");
        assert_eq!(compact_score(982_490), "982k");
        assert_eq!(compact_score(78_473), "78.5k");
        assert_eq!(compact_score(62), "62");

        use crate::duels::RecordedRound;
        let mut r = RecordedRound { round: Default::default(), title: None };
        r.round.scores.insert("1".into(), Played { score: 600_000, ..Default::default() });
        r.round.scores.insert("2".into(), Played { score: 200_000, ..Default::default() });
        let sheet = ResultSheet { rounds: vec![r], ..Default::default() };
        let (mc_a, mc_b) = series_match_cost(&sheet, 1, 2).unwrap();
        assert!((mc_a - 1.2).abs() < 1e-6);
        assert!((mc_b - 0.4).abs() < 1e-6);
    }

    #[test]
    fn covers_stay_cached_while_scrolling_returning_and_retrying() {
        let mut state = State::default();
        state.browsing = true;
        state.rows = (1..=90)
            .map(|id| Running { id: format!("d-{id}"), cover_set: Some(id), ..Default::default() })
            .collect();
        let dummy = image::Handle::from_rgba(1, 1, vec![0, 0, 0, 255]);
        state.fetching.insert(1);
        state.update(Message::Cover(1, Some(dummy.clone())));
        assert!(state.covers.contains_key(&1));

        // Even if fetching no longer lists an id, arriving covers are kept.
        state.update(Message::Cover(2, Some(dummy)));
        assert!(state.covers.contains_key(&2));

        let mut effects = vec![];
        state.update(Message::Scrolled(65));
        state.fetch_covers(&HashMap::new(), &mut effects);
        assert!(state.covers.contains_key(&1), "scrolling must keep previously loaded covers warm");

        state.update(Message::Select(state.rows[65].clone()));
        state.update(Message::Back);
        assert_eq!(state.first_visible, 65, "returning from detail must preserve scroll offset and covers");
        assert!(state.covers.contains_key(&1));

        // Exiting history and reopening preserves warm covers.
        state.update(Message::Back);
        assert!(!state.is_browsing());
        assert!(state.covers.contains_key(&1));
        state.update(Message::Open);
        assert!(state.is_browsing());
        assert!(state.covers.contains_key(&1));

        // Expired cover failures retry cleanly.
        state.rows = vec![Running { id: "d-99".into(), cover_set: Some(99), ..Default::default() }];
        state.failed.insert(99, std::time::Instant::now() - COVER_RETRY_AFTER - std::time::Duration::from_secs(1));
        effects.clear();
        state.fetch_covers(&HashMap::new(), &mut effects);
        assert!(effects.contains(&Effect::ArchiveCover(99)));
    }

    #[test]
    fn stats_highlights_margins_and_mod_breakdown_compute_from_rounds() {
        use crate::duels::{Entry, RecordedRound};
        let mut r1 = RecordedRound { round: Default::default(), title: None };
        r1.round.ordinal = 1;
        r1.round.slot = "NM1".into();
        r1.round.picked_by = Some(1);
        r1.round.winner = Some(1);
        r1.round.scores.insert("1".into(), Played { score: 900_000, accuracy: Some(98.5), combo: Some(500), misses: Some(1), mods: vec![] });
        r1.round.scores.insert("2".into(), Played { score: 850_000, accuracy: Some(97.0), combo: Some(420), misses: Some(3), mods: vec![] });

        let mut r2 = RecordedRound { round: Default::default(), title: None };
        r2.round.ordinal = 2;
        r2.round.slot = "DT2".into();
        r2.round.picked_by = Some(1);
        r2.round.winner = Some(2);
        r2.round.scores.insert("1".into(), Played { score: 400_000, accuracy: Some(91.0), combo: Some(200), misses: Some(12), mods: vec![] });
        r2.round.scores.insert("2".into(), Played { score: 700_000, accuracy: Some(95.0), combo: Some(380), misses: Some(2), mods: vec![] });

        let sheet = ResultSheet {
            duel: None,
            rounds: vec![r1, r2],
            pool: vec![
                Entry { slot: "NM1".into(), stars: Some(6.2), ..Default::default() },
                Entry { slot: "DT2".into(), stars: Some(6.8), ..Default::default() },
            ],
        };
        let hi = series_highlights(&sheet, 1, 2);
        assert_eq!(hi.closest, Some(("NM1".into(), 50_000, Some(1))));
        assert_eq!(hi.biggest, Some(("DT2".into(), 300_000, Some(2))));
        assert_eq!(hi.top_play.as_ref().map(|t| (t.0.clone(), t.1, t.2)), Some(("NM1".into(), 1, 900_000)));
        assert_eq!((hi.sum_a, hi.sum_b), (1_300_000, 1_550_000));

        let acc_series = round_metric_series(&sheet, [1, 2], StatsMetric::Accuracy);
        assert_eq!(acc_series, vec![[Some(98.5), Some(97.0)], [Some(91.0), Some(95.0)]]);
        let miss_series = round_metric_series(&sheet, [1, 2], StatsMetric::Misses);
        assert_eq!(miss_series, vec![[Some(1.0), Some(3.0)], [Some(12.0), Some(2.0)]]);

        let mods = mod_breakdown(&sheet, 1, 2);
        assert_eq!(mods.len(), 2);
        assert_eq!((mods[0].group.as_str(), mods[0].wins_a, mods[0].wins_b), ("NM", 1, 0));
        assert_eq!((mods[1].group.as_str(), mods[1].wins_a, mods[1].wins_b), ("DT", 0, 1));
    }

    #[test]
    fn metric_advantage_and_delta_scale_by_metric_type() {
        let w = Words::new(crate::lang::Lang::En);
        assert_eq!(metric_advantage("archive-accuracy", 95.0, 95.0, false), None);
        assert_eq!(metric_advantage("archive-misses", 4.0, 12.0, true), Some((0, (8.0f64 / 12.0) as f32)));
        let (acc_lead, acc_str) = metric_advantage("archive-accuracy", 91.0, 97.0, false).unwrap();
        assert_eq!(acc_lead, 1);
        assert!((acc_str - 0.5).abs() < 1e-6);
        assert_eq!(metric_delta(&w, "archive-accuracy", 91.0, 97.0), Some("+6.00%".into()));
        assert_eq!(metric_delta(&w, "archive-misses", 4.0, 12.0), Some("−8".into()));
        assert_eq!(metric_delta(&w, "archive-average", 240_000.0, 360_000.0), Some("+120k".into()));
        assert_eq!(metric_delta(&w, "duels-won", 3.0, 2.0), None);
    }
}
