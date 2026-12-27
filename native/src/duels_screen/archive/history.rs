//! History is a window onto the loaded pages. Build day headings and game
//! buttons only for the visible range, preserving the rest as exact space.
use super::layout::{bands, visible_bands, Band, CARD, DAY, STRIDE};
use super::state::{Request, BUFFER, INITIAL_ROWS};
use super::*;
use crate::ui::collection::{self, Notice};
use iced::widget::column;

impl Context<'_> {
    fn history_tools<'a>(&self) -> View<'a> {
        let s = &self.state.archive;
        let w = self.w;
        let tabs = collection::tabs(
            [
                ("archive-all", None),
                ("archive-rated", Some("rated")),
                ("archive-direct", Some("direct")),
            ]
            .map(|(key, mode)| (w.t(key), s.query.mode == mode, Parent::Archive(Message::Filter(mode)))),
        );
        let search = collection::search(w, "duels-archive-search", "archive-search", &s.query.name, |v| {
            Parent::Archive(Message::Type(v))
        });
        let bar = collection::toolbar(tabs, container(search).width(220).into(), self.wide < 730.);
        if s.limited {
            column![bar, words(w.t("duels-history-limited"), 14., MUTED)]
                .spacing(8)
                .into()
        } else {
            bar
        }
    }

    fn history_status<'a>(&self) -> Option<View<'a>> {
        let s = &self.state.archive;
        let w = self.w;
        let more = |key| ui::states::action(w.t(key), Parent::Archive(Message::More));
        Some(match &s.request {
            Request::Debouncing(_) | Request::Fetching(_) if s.count() == 0 => {
                Notice::Loading.view(w.t("archive-loading"), None, None)
            }
            Request::Debouncing(_) | Request::Fetching(_) => ui::loading_centered(22.),
            Request::Failed(why) => Notice::Error.view(
                w.with("duels-failed", &[("reason", why.clone())]),
                None,
                Some(more("once-more")),
            ),
            Request::Idle if s.next.is_some() => more("catalogue-more"),
            Request::Idle if s.count() > 0 => return None,
            Request::Idle if s.query.mode.is_some() || !s.query.name.trim().is_empty() => Notice::Empty(Icon::Search).view(
                w.t("archive-no-matches"),
                None,
                Some(ui::states::action(w.t("archive-reset"), Parent::Archive(Message::Reset))),
            ),
            Request::Idle => Notice::Empty(Icon::Swords).view(w.t("archive-empty"), None, None),
        })
    }

    fn day_header<'a>(&self, at: i64) -> View<'a> {
        let w = self.w;
        let day = w.days_back(at, self.now);
        let title = match day {
            0 => w.t("day-today"),
            1 => w.t("day-yesterday"),
            _ => w.day(at, self.now),
        };
        let mut line = row![strong(title, 15., INK)].spacing(10).align_y(Alignment::Center);
        if day <= 1 {
            line = line.push(words(w.day(at, at + 86400), 13.5, MUTED));
        }
        container(line).height(DAY).padding(Padding::ZERO.top(6)).into()
    }

    fn games<'a>(&self, layout: &[Band]) -> View<'a> {
        let s = &self.state.archive;
        let visible = if s.visible == 0 { INITIAL_ROWS } else { s.visible };
        let range = collection::window(layout.len(), s.first_visible, visible, BUFFER);
        let top = layout.get(range.start).map_or(0., |band| band.top);
        let bottom = layout
            .get(range.end)
            .map_or(0., |band| layout.last().unwrap().end() - band.top);
        let mut list = column![].width(Length::Fill);
        if top > 0. {
            list = list.push(Space::new().height(top));
        }
        for index in range {
            if let Some(at) = layout[index].heading {
                list = list.push(self.day_header(at));
            }
            list = list.push(container(self.game(s.row(index))).height(STRIDE).width(Length::Fill));
        }
        if bottom > 0. {
            list = list.push(Space::new().height(bottom));
        }
        if let Some(status) = self.history_status() {
            list = list.push(status);
        }
        list.into()
    }

    pub(super) fn history<'a>(&self) -> View<'a> {
        let s = &self.state.archive;
        let title = row![
            container(glyph(Icon::Swords, 26., INK))
                .center(32)
                .padding(Padding::ZERO.top(3.)),
            bold(self.w.t("duels-history"), 28., INK)
        ]
        .spacing(12)
        .align_y(Alignment::Center);
        let head = container(title).center_x(Length::Fill);
        let tools = self.history_tools();
        let layout = s
            .layout
            .get_or_init(|| bands((0..s.count()).map(|i| s.row(i)), self.w, self.now))
            .clone();
        let list = s.reveal.view(|| self.games(&layout));
        let tracking = move |v: iced::widget::scrollable::Viewport| {
            let offset = v.absolute_offset().y;
            let range = visible_bands(&layout, offset, v.bounds().height);
            Parent::Archive(Message::Scrolled {
                first: range.start,
                visible: range.len().max(1),
                offset,
            })
        };
        let sidebar = self.overview();
        let split = self.wide >= 965.;
        let (body, aside) = if split {
            (list, Some(sidebar))
        } else {
            (column![list, sidebar].spacing(12).into(), None)
        };
        let list: View = if split && s.count() == 0 {
            container(body).center(Length::Fill).into()
        } else {
            scrollable(body)
                .id(iced::widget::Id::new(LIST_ID))
                .on_scroll(tracking)
                .direction(ui::hidden_bar())
                .height(Length::Fill)
                .into()
        };
        let left = container(column![tools, list].spacing(14))
            .padding(theme::workspace::INSET)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(super::super::slab_faded());
        let mut body = row![left].spacing(18).height(Length::Fill);
        if let Some(sidebar) = aside {
            body = body.push(
                scrollable(sidebar)
                    .direction(ui::hidden_bar())
                    .width(if self.wide < 1080. { 306 } else { 340 })
                    .height(Length::Fill),
            );
        }
        column![head, body].spacing(18).height(Length::Fill).into()
    }
    fn game<'a>(&self, d: &Running) -> View<'a> {
        let time = when(d, self.now).map(|t| self.w.clock(t)).unwrap_or_default();
        let Some((a, b, x, y)) = ordered(d, self.viewer) else {
            return match_row(self.w, d, time);
        };
        let mine = self.viewer == Some(a.player);
        let mode_label = self.w.t(if d.mode == "rated" {
            "archive-ranked"
        } else {
            "archive-friendly"
        });
        let diff = a.change.as_ref().filter(|_| mine).map(|c| c.after - c.before);
        let top_badge: View = if let Some(delta) = diff {
            let delta_col = tone(delta);
            container(strong(signed(delta), 13., delta_col))
                .padding([2, 8])
                .style(plate(
                    Color {
                        a: 0.88,
                        ..ui::mix(theme::ground(), delta_col, 0.24)
                    },
                    6.,
                ))
                .into()
        } else if d.winner.is_none() && x == 0 && y == 0 {
            container(words(self.w.t("archive-cancelled"), 11.5, Color { a: 0.84, ..INK }))
                .padding([2, 8])
                .style(plate(
                    Color {
                        a: 0.82,
                        ..theme::workspace::ITEM
                    },
                    6.,
                ))
                .into()
        } else {
            let mode_tint = if d.mode == "rated" {
                ui::mix(theme::accent(), Color::WHITE, 0.12)
            } else {
                Color { a: 0.86, ..INK }
            };
            container(strong(mode_label.clone(), 11.5, mode_tint))
                .padding([2, 8])
                .style(plate(
                    Color {
                        a: 0.82,
                        ..theme::workspace::ITEM
                    },
                    6.,
                ))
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
            row![
                bold(x.to_string(), 20., x_col),
                words(":".into(), 18., MUTED),
                bold(y.to_string(), 20., y_col)
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .center_x(if self.wide < 1130. { 68 } else { 84 })
        .padding([6, 0])
        .style(plate(
            Color {
                a: 0.74,
                ..theme::ground()
            },
            9.,
        ));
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
            container(line).padding([0, 14]).center_y(CARD).width(Length::Fill).into(),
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

    fn overview<'a>(&self) -> View<'a> {
        let w = self.w;
        let stats = self.state.archive.overview.as_ref();
        let rating = stats
            .map(|o| o.rating)
            .unwrap_or_else(|| self.state.me.as_ref()?.rating.rating);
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
                        canvas::Canvas::new(Graph(points.to_vec(), ui::faded(theme::ACCENT)))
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
            panel(super::super::standing(w, Some(me), Space::new().into()))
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
                            bar(r.won, r.total, MUTED, super::super::ROW),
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
}

struct Graph(Vec<i64>, Color);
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
            let f = if high == low {
                0.5
            } else {
                (v - low) as f32 / (high - low) as f32
            };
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
        let accent = self.1;
        frame.fill(
            &path(true),
            Color {
                a: 0.14 * accent.a,
                ..accent
            },
        );
        frame.stroke(&path(false), canvas::Stroke::default().with_width(2.6).with_color(accent));
        frame.fill(&canvas::Path::circle(last, 4.), accent);
        vec![frame.into_geometry()]
    }
}
