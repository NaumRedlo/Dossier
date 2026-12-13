use super::{bold, names, player_face, strong, words, Effect, Message as Parent, Running, FAINT, INK, LOST, MUTED, WON};
use crate::button::button;
use crate::duel_view::slot_tag;
use crate::duels::{ArchivePage, ArchiveQuery, Overview, Played, ResultSheet, Seat};
use crate::glyphs::{glyph, Icon};
use crate::lang::Words;
use crate::{theme, ui};
use iced::widget::{canvas, column, container, image, row, scrollable, text, text_input, Space};
use iced::{Alignment, Color, Element, Length, Padding, Point};
use std::collections::{HashMap, HashSet};

type View<'a> = Element<'a, Parent>;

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
    first_visible: usize,
    covers: HashMap<i64, image::Handle>,
    fetching: HashSet<i64>,
    failed: HashSet<i64>,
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
}

impl State {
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
                *self = Self {
                    browsing: true,
                    ..Self::default()
                };
                return self.request(None);
            }
            Message::Back => {
                self.first_visible = 0;
                if self.from_home || self.selected.take().is_none() {
                    *self = Self::default();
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
            Message::Cover(id, handle) if self.fetching.remove(&id) => {
                if let Some(handle) = handle {
                    self.covers.insert(id, handle);
                } else {
                    self.failed.insert(id);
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
        let visible = self.rows[first..].iter().take(24)
            .chain(self.rows[..first].iter().rev().take(12));
        let wanted: Vec<_> = detail
            .chain(visible.filter_map(|r| r.cover_set))
            .filter(|&id| id > 0)
            .collect();
        self.covers.retain(|id, _| wanted.contains(id));
        self.failed.retain(|id| wanted.contains(id));
        for id in wanted {
            if self.fetching.len() >= 4 {
                break;
            }
            if !existing.contains_key(&id) && !self.covers.contains_key(&id) && !self.failed.contains(&id) && self.fetching.insert(id) {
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
        Some(container(page).max_width(1260).width(Length::Fill).height(Length::Fill).into())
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

fn clipped<'a>(s: String, size: f32, colour: Color) -> View<'a> {
    container(
        text(s)
            .size(size)
            .font(theme::SANS_SEMI)
            .color(ui::faded(colour))
            .wrapping(text::Wrapping::None),
    )
    .width(Length::Fill)
    .clip(true)
    .into()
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
        self.state.covers.get(&id).or_else(|| self.state.archive.covers.get(&id)).cloned()
    }

    fn backdrop<'a>(&self, front: View<'a>, set: Option<i64>, radius: f32, hero: bool) -> View<'a> {
        let tone = iced::color!(0x181217);
        let base = container(Space::new())
            .width(Length::Fill)
            .height(Length::Fill)
            .style(plate(tone, radius));
        // Cap the image itself so a clipped gradient can never expose a white banner.
        if let Some(pic) = self.art(set) {
            let cover = ui::inset_picture_seen(pic, radius, if hero { 0.16 } else { 0.115 });
            ui::behind(front, iced::widget::stack![base, cover])
        } else {
            ui::behind(front, base)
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
        let tint = if !mine || d.winner.is_none() {
            FAINT
        } else if d.winner == self.viewer {
            WON
        } else {
            LOST
        };
        let diff = a.change.as_ref().filter(|_| mine).map(|c| c.after - c.before);
        let meta = match diff {
            Some(delta) => strong(signed(delta), 16., tone(delta)),
            None => words(
                self.w.t(if d.mode == "rated" { "archive-ranked" } else { "archive-friendly" }),
                12.,
                MUTED,
            ),
        };
        let line = row![
            container(Space::new()).width(3).height(52).style(plate(tint, 2.)),
            self.player(a, false, false, None),
            container(bold(format!("{x} : {y}"), 23., INK)).center_x(if self.wide < 1130. { 62 } else { 80 }),
            self.player(b, false, false, None),
            container(meta).align_x(Alignment::End).width(106),
            words(time, 14., MUTED),
            glyph(Icon::Right, 17., MUTED)
        ]
        .spacing(if self.wide < 1130. { 7 } else { 13 })
        .align_y(Alignment::Center);
        let card = self.backdrop(
            container(line)
                .padding(Padding::ZERO.right(14))
                .center_y(84)
                .width(Length::Fill)
                .into(),
            d.cover_set,
            11.,
            false,
        );
        ui::hover(
            button(card)
                .style(theme::bare)
                .padding(0)
                .width(Length::Fill)
                .on_press(Parent::Archive(Message::Select(d.clone()))),
            ui::Glow::tile(11.),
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
        let head = row![
            ui::grow(),
            title,
            container(ui::small_button(w.t("back"), Parent::Archive(Message::Back))).align_right(Length::Fill)
        ]
        .align_y(Alignment::Center);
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
                    let mut line = row![strong(title, 16., INK)].spacing(10).align_y(Alignment::Center);
                    if day <= 1 {
                        line = line.push(words(w.day(at, at + 86400), 14., MUTED));
                    }
                    list = list.push(container(line).padding(Padding::ZERO.top(5).bottom(3)));
                    top += 38.;
                    last = Some(day);
                }
            }
            offsets.push(top);
            top += 93.;
            list = list.push(self.game(d));
        }
        if s.loading {
            list = list.push(words(w.t("desk-loading"), 14., MUTED));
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
            let left = container(column![tools, scrollable(list).on_scroll(tracking).direction(ui::hidden_bar()).height(Length::Fill)].spacing(14))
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
        let back = ui::small_button(
            w.t(if self.state.archive.from_home { "back" } else { "duels-history" }),
            Parent::Archive(Message::Back),
        );
        let mut meta = row![].spacing(10).align_y(Alignment::Center);
        if let Some(at) = when(d, self.now) {
            let date = w.with("replay-when", &[("day", w.day(at, self.now)), ("time", w.clock(at))]);
            meta = meta.push(glyph(Icon::Calendar, 16., MUTED)).push(words(date, 14., MUTED));
        }
        let header = row![back, ui::grow(), meta].align_y(Alignment::Center);
        let mut page = column![header].spacing(16);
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
            None => page = page.push(words(w.t("desk-loading"), 14., FAINT)),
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
                let body = match self.state.archive.tab {
                    Tab::Rounds => self.rounds(sheet, a, b),
                    Tab::Pool => self.pool(sheet, d),
                    Tab::Stats => self.stats(sheet, a, b, x, y),
                };
                page = page.push(tabs).push(body);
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
        let compact = self.wide < 920.;
        let layout = |n: View<'a>, map: View<'a>, left: View<'a>, right: View<'a>, score: View<'a>| -> View<'a> {
            row![
                container(n).center_x(28),
                container(map).width(Length::FillPortion(3)),
                container(left).width(Length::FillPortion(2)),
                container(right).width(Length::FillPortion(2)),
                container(score).center_x(56)
            ]
            .spacing(if compact { 7 } else { 14 })
            .align_y(Alignment::Center)
            .padding([10, 14])
            .into()
        };
        let mut lines = column![layout(
            words("№".into(), 14., MUTED),
            words(w.t("archive-map"), 14., MUTED),
            clipped(label(a), 14., player_colour(a)),
            clipped(label(b), 14., player_colour(b)),
            words(w.t("archive-score"), 14., MUTED)
        )]
        .spacing(8);
        let (mut x, mut y) = (0, 0);
        for r in &sheet.rounds {
            let round = &r.round;
            let entry = sheet.pool.iter().find(|e| e.slot == round.slot);
            let title = entry
                .and_then(|e| e.title.clone())
                .or_else(|| r.title.clone())
                .unwrap_or_else(|| round.slot.clone());
            let mut map = row![].spacing(12).align_y(Alignment::Center);
            let badge = slot_tag(&round.slot);
            if let Some(pic) = self.art(entry.and_then(|e| e.beatmapset_id)).filter(|_| !compact) {
                map = map.push(ui::behind(
                    container(badge).padding(4).width(92).height(55).align_y(Alignment::End),
                    iced::widget::image(pic)
                        .content_fit(iced::ContentFit::Cover)
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .border_radius(8.)
                        .opacity(ui::fade()),
                ));
            } else {
                map = map.push(badge);
            }
            let mut song = column![clipped(title, 15., INK)].spacing(4);
            let sub = [entry.and_then(|e| e.artist.clone()), entry.and_then(|e| e.version.clone())]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" — ");
            if !sub.is_empty() {
                song = song.push(clipped(sub, 13., MUTED));
            }
            let mut info_line = row![].spacing(8).align_y(Alignment::Center);
            if let Some(picker) = [a, b].into_iter().find(|p| Some(p.player) == round.picked_by) {
                let pt = player_colour(picker);
                info_line = info_line.push(
                    row![
                        container(Space::new()).width(6).height(6).style(plate(pt, 3.)),
                        strong(w.with("archive-pick-by", &[("player", label(picker))]), 12., pt),
                    ]
                    .spacing(5)
                    .align_y(Alignment::Center),
                );
            }
            if let Some(sr) = entry.and_then(|m| m.stars).filter(|v| *v > 0.) {
                info_line = info_line.push(crate::dossier::star_pill(w.decimal(sr.into(), 2), sr, 11.));
            }
            if entry.and_then(|m| m.stars).is_some_and(|v| v > 0.) || round.picked_by.is_some() {
                song = song.push(info_line);
            }
            map = map.push(song.width(Length::Fill));
            let played = |p: &Seat| round.scores.get(&p.player.to_string());
            let score_a = played(a).map(|s| s.score.max(0));
            let score_b = played(b).map(|s| s.score.max(0));
            let value = |p: &Seat, other_score: Option<i64>| -> View<'a> {
                let Some(v) = played(p) else {
                    return words("—".into(), 15., FAINT);
                };
                let won = round.winner == Some(p.player);
                let tint = player_colour(p);
                let mut head = row![strong(w.lang().group(v.score.max(0) as u64), 17., if won { tint } else { INK })]
                    .spacing(6).align_y(Alignment::Center);
                if won {
                    head = head.push(glyph(Icon::Trophy, 14., tint));
                    if let Some(other) = other_score.filter(|&o| v.score.max(0) > o) {
                        head = head.push(words(format!("+{}", compact_score(v.score.max(0) - other)), 12., MUTED));
                    }
                }
                let mut stats_row = row![].spacing(8).align_y(Alignment::Center);
                if let Some(acc) = accuracy(v) {
                    stats_row = stats_row.push(words(w.percent(acc), 13., MUTED));
                }
                if let Some(combo) = v.combo {
                    stats_row = stats_row.push(words(format!("{}x", w.lang().group(combo.max(0) as u64)), 13., MUTED));
                }
                if let Some(misses) = v.misses {
                    let miss_colour = if misses > 0 { LOST } else { Color { a: 0.8, ..WON } };
                    stats_row = stats_row.push(strong(format!("✕ {misses}"), 12.5, miss_colour));
                }
                let mut block = column![head, stats_row].spacing(4);
                if let Some(map) = entry {
                    let mods = if v.mods.is_empty() { &map.mods } else { &v.mods };
                    let mut extra = row![].spacing(6).align_y(Alignment::Center);
                    let visible: Vec<&str> = mods.iter().map(String::as_str).filter(|m| !matches!(*m, "NM" | "CL")).collect();
                    let main_mods: Vec<&str> = visible.iter().copied().filter(|m| *m != "NF").collect();
                    let has_nf = visible.contains(&"NF");
                    if !main_mods.is_empty() || has_nf {
                        let mut mod_line = row![].spacing(4).align_y(Alignment::Center);
                        if !main_mods.is_empty() {
                            mod_line = mod_line.push(strong(main_mods.join(" "), 12., tint));
                        }
                        if has_nf {
                            mod_line = mod_line.push(words("NF".into(), 11.5, FAINT));
                        }
                        extra = extra.push(mod_line);
                    }
                    // The archive stores the difficulty of the pool combination.
                    // A player's different free-mod choice needs a fresh calculation.
                    let differ = mods != &map.mods;
                    let stars = if !differ {
                        None
                    } else {
                        self.state.score_stars.get(map.beatmap_id, mods, None)
                    };
                    if let Some(sr) = stars.filter(|v| *v > 0.) {
                        extra = extra.push(crate::dossier::star_pill(w.decimal(sr.into(), 2), sr, 11.));
                    }
                    if !visible.is_empty() || differ {
                        block = block.push(extra);
                    }
                }
                block.into()
            };
            x += u32::from(round.winner == Some(a.player));
            y += u32::from(round.winner == Some(b.player));
            let line = layout(
                words(round.ordinal.to_string(), 14., MUTED),
                map.into(),
                value(a, score_b),
                value(b, score_a),
                bold(format!("{x} : {y}"), 19., INK),
            );
            let mut card = column![line].spacing(2);
            if let (Some(left), Some(right)) = (played(a), played(b)) {
                let total = left.score.max(0) as f64 + right.score.max(0) as f64;
                if total > 0. {
                    let share = (1000. * left.score.max(0) as f64 / total).round() as u32;
                    card = card.push(container(bar(share, 1000, player_colour(a), player_colour(b)))
                        .padding(Padding::ZERO.left(14).right(14).bottom(10)));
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
                let (icon, action) = if banned {
                    (Icon::Ban, self.w.t("duels-ban"))
                } else if actor.is_some() {
                    (Icon::Check, self.w.t("duels-pick"))
                } else if let Some(r) = round {
                    (
                        Icon::Swords,
                        self.w.with("duels-caption-round", &[("round", r.ordinal.to_string())]),
                    )
                } else {
                    (Icon::Clock, self.w.t("archive-unused"))
                };
                let mut left_status = row![glyph(icon, 15., tint), strong(action, 13., tint)]
                    .spacing(6)
                    .align_y(Alignment::Center);
                if let Some(player) = actor {
                    left_status = left_status.push(
                        text(label(player))
                            .size(13.)
                            .font(theme::SANS_SEMI)
                            .color(ui::faded(tint))
                            .wrapping(text::Wrapping::None),
                    );
                }
                let winner = if !banned {
                    round.and_then(|r| {
                        let win_id = r.winner?;
                        let player = d.players.iter().find(|p| p.player == win_id)?;
                        Some((r.ordinal, player))
                    })
                } else {
                    None
                };
                let mut status_bar = row![container(left_status).clip(true).width(Length::Fill)]
                    .spacing(8)
                    .align_y(Alignment::Center);
                if let Some((ordinal, win_player)) = winner {
                    let wt = player_colour(win_player);
                    let win_badge = row![
                        glyph(Icon::Trophy, 12., wt),
                        strong(
                            self.w.with(
                                "archive-round-win",
                                &[("round", ordinal.to_string()), ("player", label(win_player))],
                            ),
                            12.,
                            wt,
                        ),
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center);
                    status_bar = status_bar.push(win_badge);
                }
                let stars: View = e
                    .stars
                    .filter(|v| *v > 0.)
                    .map(|v| crate::dossier::star_pill(self.w.decimal(v.into(), 2), v, 13.))
                    .unwrap_or_else(|| Space::new().into());
                let body = column![
                    row![slot_tag(&e.slot), ui::grow(), stars],
                    ui::grow_tall(),
                    clipped(e.title.clone().unwrap_or_else(|| e.slot.clone()), 17., INK),
                    clipped(
                        [e.artist.clone(), e.version.clone()]
                            .into_iter()
                            .flatten()
                            .collect::<Vec<_>>()
                            .join(" — "),
                        13.,
                        MUTED
                    ),
                    container(status_bar).padding([4, 8]).style(plate(iced::color!(0x110e15), 7.))
                ]
                .spacing(4);
                let content: View = if banned {
                    ui::fading(0.74, || body.into())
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
                    tile.style(super::slab_faded()).into()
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
                    return "—".into();
                }
                format!(
                    "{} / {}",
                    picks.iter().filter(|r| r.winner == Some(seat.player)).count(),
                    picks.len()
                )
            };
            let sum: u64 = scores.iter().map(|s| s.score.max(0) as u64).sum();
            let average = acc.as_ref().filter(|v| !v.is_empty()).map(|v| v.iter().sum::<f64>() / v.len() as f64);
            let combo = scores.iter().map(|s| s.combo).collect::<Option<Vec<_>>>().and_then(|v| v.into_iter().max());
            let peak = acc.as_ref().and_then(|v| v.iter().copied().reduce(f64::max));
            let best = scores.iter().map(|s| s.score.max(0) as u64).max();
            let mean = sum.checked_div(scores.len() as u64);
            let total = fmt(Some(self.w.lang().group(sum)));
            let metrics = [
                (fmt(average.map(|v| self.w.percent(v))), average),
                (fmt(peak.map(|v| self.w.percent(v))), peak),
                (fmt(combo.map(|n| format!("{}x", self.w.lang().group(n.max(0) as u64)))), combo.map(|v| v as f64)),
                (fmt(missed.map(|n| self.w.lang().group(n))), missed.map(|v| v as f64)),
                (fmt(mean.map(|v| self.w.lang().group(v))), mean.map(|v| v as f64)),
                (fmt(best.map(|v| self.w.lang().group(v))), best.map(|v| v as f64)),
                (wins.to_string(), Some(wins as f64)),
                (fmt(cost.map(|v| self.w.decimal(v, 2))), cost),
                (picked(true), None),
                (picked(false), None),
            ];
            (total, metrics)
        };
        let (left_total, left) = values(a, x, mc.map(|v| v.0));
        let (right_total, right) = values(b, y, mc.map(|v| v.1));
        let colours = [player_colour(a), player_colour(b)];
        let heading = |icon, key| row![glyph(icon, 19., MUTED), strong(self.w.t(key), 18., INK)]
            .spacing(10).align_y(Alignment::Center);
        let summary = |seat: &Seat, total: String| {
            let colour = player_colour(seat);
            column![clipped(label(seat), 14., colour), strong(total, 25., INK)]
                .spacing(4).width(Length::Fill)
        };
        let mut chart = column![
            heading(Icon::Chart, "archive-by-round"),
            row![summary(a, left_total), summary(b, right_total)].spacing(16)
        ].spacing(16);
        let scores = round_scores(sheet, [a.player, b.player]);
        let max_cols = if self.wide < 520. { 4 } else { 6 };
        for (points, rounds) in scores.chunks(max_cols).zip(sheet.rounds.chunks(max_cols)) {
            let mut labels = row![];
            for round in rounds {
                labels = labels.push(container(slot_tag(&round.round.slot)).center_x(Length::Fill));
            }
            chart = chart.push(column![
                canvas::Canvas::new(ScoreChart { points: points.to_vec(), colours, alpha: ui::fade() })
                    .width(Length::Fill).height(198),
                labels
            ].spacing(8));
        }
        let chart = panel(chart);
        let mut table = column![heading(Icon::Compare, "archive-compare")].spacing(12);
        for (i, key) in ["archive-accuracy", "archive-peak", "archive-combo", "archive-misses",
            "archive-average", "archive-best", "duels-won", "duels-match-cost", "archive-own", "archive-away"].iter().enumerate() {
            let (l, r) = (&left[i], &right[i]);
            let lead = l.1.zip(r.1).filter(|_| l.0 != r.0 && l.0 != "—" && r.0 != "—")
                .and_then(|(l, r)| if l == r { None } else { Some(usize::from((l < r) != (*key == "archive-misses"))) });
            let tint = |n| if lead == Some(n) { colours[n] } else { INK };
            if i == 4 || i == 6 || i == 8 {
                table = table.push(container(Space::new()).height(1).width(Length::Fill)
                    .style(plate(Color { a: 0.08, ..INK }, 0.)));
            }
            let metric_title: View = if *key == "duels-match-cost" {
                ui::tip(
                    row![words(self.w.t(key), 14., MUTED), glyph(Icon::Help, 12., FAINT)]
                        .spacing(5)
                        .align_y(Alignment::Center),
                    self.w.t("duels-match-cost-tip"),
                )
            } else {
                words(self.w.t(key), 14., MUTED)
            };
            table = table.push(row![
                container(strong(l.0.clone(), 16., tint(0))).width(Length::Fill),
                container(metric_title).center_x(Length::FillPortion(2)),
                container(strong(r.0.clone(), 16., tint(1))).width(Length::Fill).align_x(Alignment::End)
            ].align_y(Alignment::Center));
        }
        let table = panel(table);
        if self.wide >= 930. {
            row![container(chart).width(Length::FillPortion(11)), container(table).width(Length::FillPortion(10))]
                .spacing(16).into()
        } else {
            column![chart, table].spacing(16).into()
        }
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

fn round_scores(sheet: &ResultSheet, ids: [i64; 2]) -> Vec<[Option<i64>; 2]> {
    let keys = ids.map(|id| id.to_string());
    sheet.rounds.iter().map(|r| {
        std::array::from_fn(|i| r.round.scores.get(&keys[i]).map(|s| s.score.max(0)))
    }).collect()
}

struct ScoreChart {
    points: Vec<[Option<i64>; 2]>,
    colours: [Color; 2],
    alpha: f32,
}

impl canvas::Program<Parent> for ScoreChart {
    type State = ();
    fn draw(&self, _: &(), renderer: &iced::Renderer, _: &iced::Theme, bounds: iced::Rectangle,
        _: iced::mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let values = self.points.iter().flatten().flatten();
        let Some(&min) = values.clone().min() else { return vec![] };
        let max = *values.max().unwrap_or(&min);
        let span = (max - min).max(10_000) as f32;
        let step = bounds.width / self.points.len() as f32;
        let y = |v: i64| bounds.height * 0.5 - ((v - min) as f32 - (max - min) as f32 * 0.5)
            * (bounds.height - 60.) / span;
        for i in 0..=4 {
            let h = 8. + (bounds.height - 16.) * i as f32 / 4.;
            frame.stroke(&canvas::Path::line(Point::new(0., h), Point::new(bounds.width, h)),
                canvas::Stroke::default().with_color(Color { a: 0.07 * self.alpha, ..INK }));
            if i == 0 || i == 2 {
                let tick_val = if i == 0 { max } else { min + (max - min) / 2 };
                frame.fill_text(canvas::Text {
                    content: compact_score(tick_val),
                    position: Point::new(4., h + 8.),
                    color: Color { a: 0.35 * self.alpha, ..MUTED },
                    size: 10.5.into(),
                    font: theme::SANS,
                    ..Default::default()
                });
            }
        }
        let mut pts = Vec::with_capacity(self.points.len());
        let mut ys = Vec::with_capacity(self.points.len());
        for scores in &self.points {
            let y0 = scores[0].map(y);
            let y1 = scores[1].map(y);
            let mut l0 = y0.map(|p| {
                let above = scores[1].map_or(true, |other| scores[0].unwrap() >= other);
                p + if above { -14. } else { 14. }
            });
            let mut l1 = y1.map(|p| {
                let above = scores[0].map_or(false, |other| scores[1].unwrap() > other);
                p + if above { -14. } else { 14. }
            });
            if let (Some(a), Some(b)) = (l0.as_mut(), l1.as_mut()) {
                let diff = (*a - *b).abs();
                if diff < 20. {
                    let push = (20. - diff) * 0.5;
                    if *a <= *b { *a -= push; *b += push; } else { *a += push; *b -= push; }
                }
            }
            let clamp_y = |v: f32| v.clamp(11., bounds.height - 11.);
            pts.push([y0, y1]);
            ys.push([l0.map(clamp_y), l1.map(clamp_y)]);
        }
        for side in 0..2 {
            let colour = Color { a: self.alpha, ..self.colours[side] };
            let mut prev = None;
            for (at, scores) in self.points.iter().enumerate() {
                let Some(v) = scores[side] else { prev = None; continue };
                let point = Point::new((at as f32 + 0.5) * step, pts[at][side].unwrap());
                if let Some(start) = prev {
                    frame.stroke(&canvas::Path::line(start, point),
                        canvas::Stroke::default().with_color(colour).with_width(2.5));
                }
                prev = Some(point);
                frame.fill(&canvas::Path::circle(point, 5.), Color { a: self.alpha, ..theme::GROUND });
                frame.fill(&canvas::Path::circle(point, 3.5), colour);
                frame.fill_text(canvas::Text {
                    content: compact_score(v),
                    position: Point::new(point.x, ys[at][side].unwrap()),
                    color: colour, size: 12.5.into(), font: theme::SANS_SEMI,
                    align_x: iced::alignment::Horizontal::Center.into(),
                    align_y: iced::alignment::Vertical::Center,
                    ..Default::default()
                });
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

fn bar<'a>(won: u32, total: u32, yes: Color, no: Color) -> View<'a> {
    let share = (1000. * won as f64 / total.max(1) as f64).round().clamp(0., 1000.) as u16;
    let mut line = row![].spacing(2);
    for (width, colour) in [(share, yes), (1000 - share, no)] {
        if width > 0 {
            line = line.push(
                container(Space::new())
                    .width(Length::FillPortion(width))
                    .height(6)
                    .style(plate(colour, 3.)),
            );
        }
    }
    line.width(Length::Fill).into()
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
}
