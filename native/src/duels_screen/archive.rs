use super::{bold, names, player_face, strong, words, Effect, Message as Parent, Running, FAINT, INK, LOST, MUTED, WON};
use crate::button::button;
use crate::duel_view::slot_tag;
use crate::duels::{ArchivePage, ArchiveQuery, Client, Overview, Played, ResultSheet, Seat};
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
    expanded: Option<u32>,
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
    Cover(i64, Option<image::Handle>),
    Tab(Tab),
    Expand(u32),
}

impl State {
    fn request(&mut self, before: Option<String>) -> Option<Effect> {
        self.query.before = before;
        self.loading = true;
        self.error = None;
        if self.query.before.is_none() {
            self.next = None;
            self.rows.clear();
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
                self.expanded = None;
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
            Message::Expand(n) => self.expanded = (self.expanded != Some(n)).then_some(n),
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
        let wanted: Vec<_> = detail
            .chain(self.rows.iter().rev().take(30).filter_map(|r| r.cover_set))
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
        match self.art(set) {
            Some(pic) => ui::behind(
                front,
                ui::veiled_across(
                    pic,
                    radius,
                    tone,
                    if hero { (0.89, 0.993, 0.89) } else { (0.994, 0.92, 0.99) },
                    true,
                ),
            ),
            None => container(front).width(Length::Fill).style(plate(tone, radius)).into(),
        }
    }

    fn player<'a>(&self, p: &Seat, hero: bool, right: bool) -> View<'a> {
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
            .color(ui::faded(INK))]
        .spacing(3)
        .align_x(if right { Alignment::End } else { Alignment::Start });
        if let Some(c) = &p.change {
            let diff = c.after - c.before;
            let mut line = row![words(self.w.lang().group(c.before.max(0) as u64), 14., MUTED)].spacing(7);
            if hero {
                line = line
                    .push(words(format!("→ {}", self.w.lang().group(c.after.max(0) as u64)), 14., MUTED))
                    .push(strong(signed(diff), 14., tone(diff)));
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
            self.player(a, false, false),
            container(bold(format!("{x} : {y}"), 23., INK)).center_x(if self.wide < 1130. { 62 } else { 80 }),
            self.player(b, false, false),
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
        let head = row![
            glyph(Icon::Swords, 22., INK),
            bold(w.t("duels-history"), 28., INK),
            ui::grow(),
            ui::small_button(w.t("back"), Parent::Archive(Message::Back))
        ]
        .spacing(12)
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
                    last = Some(day);
                }
            }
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
        let sidebar = self.overview();
        let body: View = if self.wide >= 965. {
            let left = container(column![tools, scrollable(list).direction(ui::hidden_bar()).height(Length::Fill)].spacing(14))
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
            scrollable(column![left, sidebar].spacing(12))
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
        let mut info = column![row![
            strong(w.t("duels-rating"), 19., INK),
            ui::grow(),
            words("Glicko-2".into(), 14., MUTED)
        ]
        .align_y(Alignment::Center)]
        .spacing(12);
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
        } else if let Some(me) = self.state.me.as_ref().filter(|m| m.rating.calibrating) {
            info = info.push(strong(w.t("duels-calibration"), 21., INK)).push(words(
                w.with(
                    "duels-calibration-of",
                    &[("played", me.rating.played.to_string()), ("needed", me.rating.needed.to_string())],
                ),
                15.,
                MUTED,
            ));
        } else {
            info = info.push(words("—".into(), 18., MUTED));
        }
        let mut side = column![panel(info)].spacing(16);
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
        let client = match d.client {
            Some(Client::Lazer) => "lazer",
            Some(Client::Stable) => "stable",
            None => "",
        };
        let mode = match d.mode.as_str() {
            "rated" => w.t("duels-rated"),
            "direct" => w.t("duels-friendly"),
            _ => String::new(),
        };
        let date = when(d, self.now).map(|t| w.compact_date(t, self.now)).unwrap_or_default();
        let meta = [date, mode, client.into(), "BO5".into()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("   ·   ");
        let mut page = column![row![back, ui::grow(), glyph(Icon::Calendar, 17., MUTED), words(meta, 14., MUTED)]
            .spacing(10)
            .align_y(Alignment::Center)]
        .spacing(16);
        let Some((a, b, x, y)) = ordered(d, self.viewer) else {
            return page.push(words(w.t("duels-history-no-rounds"), 14., MUTED)).into();
        };
        let mut score = column![bold(format!("{x} : {y}"), 46., INK)].align_x(Alignment::Center);
        if let Some(p) = d.winner.and_then(|id| d.players.iter().find(|p| p.player == id)) {
            let mine = self.viewer == Some(a.player);
            let won = p.player == a.player;
            score = score.push(if mine {
                strong(
                    w.t(if won { "duels-won-title" } else { "duels-lost-title" }),
                    15.,
                    if won { WON } else { LOST },
                )
            } else {
                strong(w.with("duels-history-winner", &[("name", label(p))]), 14., WON)
            });
        }
        let hero = row![
            self.player(a, true, false),
            container(score).center_x(if self.wide < 900. { 140 } else { 228 }),
            self.player(b, true, true)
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
                let count = sheet.rounds.iter().filter(|r| !r.round.scores.is_empty()).count();
                tabs = tabs
                    .push(ui::grow())
                    .push(words(w.with("archive-played", &[("count", count.to_string())]), 14., MUTED));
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
        let layout = |n: View<'a>, map: View<'a>, left: View<'a>, right: View<'a>, score: View<'a>, arrow: View<'a>| -> View<'a> {
            row![
                container(n).width(24),
                container(map).width(Length::FillPortion(3)),
                container(left).width(Length::FillPortion(2)),
                container(right).width(Length::FillPortion(2)),
                container(score).center_x(56),
                container(arrow).width(18)
            ]
            .spacing(if compact { 7 } else { 14 })
            .align_y(Alignment::Center)
            .padding([10, 14])
            .into()
        };
        let mut lines = column![layout(
            words("№".into(), 14., MUTED),
            words(w.t("archive-map"), 14., MUTED),
            clipped(label(a), 14., MUTED),
            clipped(label(b), 14., MUTED),
            words(w.t("archive-score"), 14., MUTED),
            Space::new().into()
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
                    image(pic)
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
            if let Some(artist) = entry.and_then(|e| e.artist.clone()) {
                song = song.push(clipped(artist, 13., MUTED));
            }
            map = map.push(song.width(Length::Fill));
            let played = |p: &Seat| round.scores.get(&p.player.to_string());
            let value = |p: &Seat| -> View<'a> {
                let Some(v) = played(p) else {
                    return words("—".into(), 15., FAINT);
                };
                let mut parts = Vec::new();
                if let Some(acc) = accuracy(v) {
                    parts.push(w.percent(acc));
                }
                if let Some(combo) = v.combo {
                    parts.push(format!("{}×", w.lang().group(combo.max(0) as u64)));
                }
                column![
                    strong(
                        w.lang().group(v.score.max(0) as u64),
                        17.,
                        if round.winner == Some(p.player) { WON } else { INK }
                    ),
                    words(parts.join("  ·  "), 13., MUTED)
                ]
                .spacing(4)
                .into()
            };
            x += u32::from(round.winner == Some(a.player));
            y += u32::from(round.winner == Some(b.player));
            let open = self.state.archive.expanded == Some(round.ordinal);
            let line = layout(
                words(round.ordinal.to_string(), 14., MUTED),
                map.into(),
                value(a),
                value(b),
                bold(format!("{x} : {y}"), 19., INK),
                glyph(if open { Icon::Chevron } else { Icon::Right }, 17., MUTED),
            );
            lines = lines.push(
                button(container(line).center_y(82).width(Length::Fill))
                    .width(Length::Fill)
                    .padding(0)
                    .style(ui::button_faded(theme::quiet))
                    .on_press(Parent::Archive(Message::Expand(round.ordinal))),
            );
            if open {
                let picker = [a, b]
                    .into_iter()
                    .find(|p| Some(p.player) == round.picked_by)
                    .map(label)
                    .unwrap_or_else(|| "—".into());
                let more = |p: &Seat| {
                    let misses = played(p)
                        .and_then(|v| v.misses)
                        .map(|v| v.to_string())
                        .unwrap_or_else(|| "—".into());
                    let mods = played(p)
                        .map(|v| &v.mods)
                        .filter(|v| !v.is_empty())
                        .or_else(|| entry.map(|e| &e.mods))
                        .map(|m| m.join(" "))
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| "—".into());
                    clipped(format!("{}  {}  ·  {}", w.t("archive-misses"), misses, mods), 13., INK)
                };
                let head = format!("{}   {}", w.t("archive-picker"), picker);
                let mut extra = column![clipped(head, 14., MUTED)].spacing(4);
                if let Some(v) = entry.and_then(|e| e.version.as_ref()) {
                    extra = extra.push(clipped(v.clone(), 13., MUTED));
                }
                lines = lines.push(layout(
                    Space::new().into(),
                    extra.into(),
                    more(a),
                    more(b),
                    Space::new().into(),
                    Space::new().into(),
                ));
            }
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
                let status = if let Some(id) = e.banned_by {
                    let who = d.players.iter().find(|p| p.player == id).map(label).unwrap_or_default();
                    format!("{} · {who}", self.w.t("duels-ban"))
                } else if let Some(r) = sheet.rounds.iter().find(|r| r.round.slot == e.slot) {
                    self.w.with("duels-caption-round", &[("round", r.round.ordinal.to_string())])
                } else {
                    self.w.t("archive-unused")
                };
                let stars = e
                    .stars
                    .map(|v| format!("★ {}", self.w.decimal(f64::from(v), 2)))
                    .unwrap_or_default();
                let content = column![
                    row![slot_tag(&e.slot), ui::grow(), strong(stars, 14., INK)],
                    ui::grow_tall(),
                    clipped(e.title.clone().unwrap_or_else(|| e.slot.clone()), 17., INK),
                    clipped(
                        [e.artist.clone(), e.version.clone()]
                            .into_iter()
                            .flatten()
                            .collect::<Vec<_>>()
                            .join(" · "),
                        13.,
                        MUTED
                    ),
                    words(
                        status,
                        14.,
                        if e.banned_by.is_some() {
                            LOST
                        } else if e.used {
                            WON
                        } else {
                            MUTED
                        }
                    )
                ]
                .spacing(4);
                let tile = container(content).padding(15).height(158).width(Length::Fill);
                line = line.push(if let Some(h) = self.art(e.beatmapset_id) {
                    ui::behind(tile, ui::veiled(h, 13., theme::GROUND, 0.42, 0.69, 0.96))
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
        let mut table = column![].spacing(8);
        let values = |seat: &Seat, wins: u32| {
            let scores: Vec<_> = sheet
                .rounds
                .iter()
                .filter_map(|r| r.round.scores.get(&seat.player.to_string()))
                .collect();
            let acc: Option<Vec<_>> = scores.iter().map(|s| accuracy(s)).collect();
            let missed: Option<u64> = scores.iter().map(|s| s.misses.map(u64::from)).sum();
            let complete = !scores.is_empty() && scores.len() == sheet.rounds.len();
            let fmt = |s: Option<String>| s.filter(|_| complete).unwrap_or_else(|| "—".into());
            [
                label(seat),
                wins.to_string(),
                fmt(acc
                    .filter(|v| !v.is_empty())
                    .map(|v| self.w.percent(v.iter().sum::<f64>() / v.len() as f64))),
                fmt(scores
                    .iter()
                    .map(|s| s.combo)
                    .collect::<Option<Vec<_>>>()
                    .and_then(|v| v.into_iter().max())
                    .map(|n| format!("{n}×"))),
                fmt(missed.map(|n| n.to_string())),
                fmt(Some(self.w.lang().group(scores.iter().map(|s| s.score.max(0) as u64).sum()))),
            ]
        };
        let left = values(a, x);
        let right = values(b, y);
        for (i, key) in [
            "archive-stats",
            "duels-won",
            "archive-accuracy",
            "archive-combo",
            "archive-misses",
            "archive-total",
        ]
        .iter()
        .enumerate()
        {
            let cell = |s: String, c| container(strong(s, 16., c)).center_x(Length::Fill);
            table = table.push(
                container(row![
                    cell(left[i].clone(), INK),
                    cell(self.w.t(key), MUTED),
                    cell(right[i].clone(), INK)
                ])
                .padding(16)
                .style(plate(super::ROW, 10.)),
            );
        }
        panel(table)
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
    fn legacy_rounds_can_be_expanded_without_pool_data() {
        let sheet: ResultSheet = serde_json::from_str(r#"{"rounds":[{"ordinal":1,"slot":"NM1","scores":{"1":{"score":300}}}]}"#).unwrap();
        assert!(sheet.pool.is_empty() && sheet.duel.is_none());
        assert_eq!(sheet.rounds[0].round.scores["1"].misses, None);
        let mut state = State::default();
        state.update(Message::Expand(1));
        assert_eq!(state.expanded, Some(1));
        state.update(Message::Expand(1));
        assert_eq!(state.expanded, None);
        state.update(Message::Tab(Tab::Stats));
        state.update(Message::Select(Default::default()));
        assert_eq!(state.tab, Tab::Rounds);
    }
}
