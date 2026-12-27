//! Compose the statistics tab from independent views. The two sides
//! use the same ordering for summaries, the plot and the comparison.
use super::*;
use iced::widget::column;

mod plot;
mod values;
use plot::{MetricChart, CHART_PLOT_LEFT, CHART_PLOT_RIGHT};
use values::{
    compact_score, metric_advantage, metric_delta, mod_breakdown, round_metric_series, series_highlights, series_match_cost,
    share, Picks, PlayerStats,
};

impl PlayerStats {
    fn headline(&self, w: &Words, metric: StatsMetric) -> String {
        match metric {
            StatsMetric::Score => self.total.map(|value| w.lang().group(value)),
            StatsMetric::Accuracy => self.average.map(|value| w.percent(value)),
            StatsMetric::Combo => self.combo.map(|value| format!("{}x", w.lang().group(value as u64))),
            StatsMetric::Misses => self.misses.map(|value| format!("{} {}", theme::CROSS, w.lang().group(value))),
        }
        .unwrap_or_else(|| "—".into())
    }

    fn cells(&self, w: &Words) -> [(String, Option<f64>); 10] {
        let show = |s: Option<String>| s.unwrap_or_else(|| "—".into());
        let count = |n: Option<u64>| (show(n.map(|v| w.lang().group(v))), n.map(|v| v as f64));
        let picks = |p: &Picks| {
            if p.total > 0 {
                (format!("{} / {}", p.won, p.total), Some(p.won as f64 / p.total as f64))
            } else {
                ("—".into(), None)
            }
        };
        [
            (show(self.average.map(|v| w.percent(v))), self.average),
            (show(self.peak.map(|v| w.percent(v))), self.peak),
            (self.headline(w, StatsMetric::Combo), self.combo.map(|v| v as f64)),
            count(self.misses),
            count(self.mean),
            count(self.best),
            (self.wins.to_string(), Some(self.wins as f64)),
            (show(self.cost.map(|v| w.decimal(v, 2))), self.cost),
            picks(&self.own),
            picks(&self.away),
        ]
    }
}

impl Context<'_> {
    pub(super) fn stats<'a>(
        &self,
        sheet: &ResultSheet,
        a: &Seat,
        b: &Seat,
        x: u32,
        y: u32,
        active_metric: StatsMetric,
    ) -> View<'a> {
        if sheet.rounds.is_empty() {
            return self.no_rounds();
        }
        let cost = series_match_cost(sheet, a.player, b.player);
        let sides = [
            PlayerStats::from_rounds(sheet, a.player, b.player, x, cost.map(|v| v.0)),
            PlayerStats::from_rounds(sheet, b.player, a.player, y, cost.map(|v| v.1)),
        ];
        let highlights_strip = self.highlights(sheet, a, b, &sides);
        let chart = self.chart(sheet, a, b, &sides, active_metric);
        let table = self.comparison(a, b, &sides);
        let margins_card = self.margins(sheet, a, b);
        let mods_card = self.mod_groups(sheet, a, b);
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

    fn margin_banner<'a>(&self, sheet: &ResultSheet, slot: &str) -> View<'a> {
        let set = sheet.pool.iter().find(|e| e.slot == slot).and_then(|e| e.beatmapset_id);
        let badge = container(slot_tag(slot))
            .padding(4)
            .width(96.)
            .height(46.)
            .align_y(Alignment::End);
        if let Some(pic) = self.art(set) {
            ui::behind(badge, ui::veiled(pic, 8., theme::ground(), 0.08, 0.30, 0.72))
        } else {
            container(badge)
                .width(96.)
                .height(46.)
                .style(plate(super::super::ROW, 8.))
                .into()
        }
    }

    fn highlights<'a>(&self, sheet: &ResultSheet, a: &Seat, b: &Seat, sides: &[PlayerStats; 2]) -> View<'a> {
        let hi = series_highlights(sheet, a.player, b.player);
        let winner_colour = |who: Option<i64>| {
            [a, b]
                .into_iter()
                .find(|p| Some(p.player) == who)
                .map(player_colour)
                .unwrap_or(INK)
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
                .style(super::super::slab_faded())
                .into()
        };
        let kpi_metric_row = |slot: &str, metric: String, col: Color, who: Option<i64>| -> View<'a> {
            row![
                self.margin_banner(sheet, slot),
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
            Some((slot, pid, sc)) => kpi_card(
                self.w.t("archive-top-play"),
                kpi_metric_row(slot, compact_score(*sc), winner_colour(Some(*pid)), Some(*pid)),
            ),
            None => kpi_card(
                self.w.t("archive-top-play"),
                container(words("—".into(), 18., FAINT)).center_y(46.).into(),
            ),
        };
        let share_card = kpi_card(self.w.t("archive-score-share"), self.score_share([a, b], sides));
        if self.wide >= 900. {
            row![closest_card, biggest_card, top_play_card, share_card].spacing(12).into()
        } else {
            column![
                row![closest_card, biggest_card].spacing(12),
                row![top_play_card, share_card].spacing(12),
            ]
            .spacing(12)
            .into()
        }
    }

    fn score_share<'a>(&self, players: [&Seat; 2], sides: &[PlayerStats; 2]) -> View<'a> {
        let [a, b] = players;
        let [left, right] = sides.each_ref().map(|side| side.total);
        let Some(portion) = share(left, right) else {
            return container(words("—".into(), 18., FAINT)).center_y(46.).into();
        };
        let [first, second] = players.map(player_colour);
        let percent = |n: u32| format!("{}%", self.w.decimal(f64::from(n) / 10., 1));
        let total = |side: &PlayerStats| {
            let value = side
                .total
                .and_then(|n| i64::try_from(n).ok())
                .map(compact_score)
                .unwrap_or_else(|| "—".into());
            words(value, 12., MUTED)
        };
        column![
            row![
                player_face(&label(a), a.osu_id, 20.),
                strong(percent(portion), 16.5, first),
                ui::grow(),
                strong(percent(1000 - portion), 16.5, second),
                player_face(&label(b), b.osu_id, 20.),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            bar(portion, 1000, first, second),
            row![total(&sides[0]), ui::grow(), total(&sides[1])],
        ]
        .spacing(6)
        .into()
    }

    fn chart<'a>(
        &self,
        sheet: &ResultSheet,
        a: &Seat,
        b: &Seat,
        sides: &[PlayerStats; 2],
        active_metric: StatsMetric,
    ) -> View<'a> {
        let colours = [player_colour(a), player_colour(b)];
        let switcher = ui::collection::tabs(
            [
                (StatsMetric::Score, "archive-metric-score"),
                (StatsMetric::Accuracy, "archive-metric-acc"),
                (StatsMetric::Combo, "archive-metric-combo"),
                (StatsMetric::Misses, "archive-metric-misses"),
            ]
            .map(|(metric, key)| {
                (
                    self.w.t(key),
                    active_metric == metric,
                    Parent::Archive(Message::StatsMetric(metric)),
                )
            }),
        );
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
        let chart_head: View = if self.wide >= 1160. {
            row![strong(self.w.t(chart_title_key), 17., INK), ui::grow(), switcher]
                .align_y(Alignment::Center)
                .into()
        } else {
            column![strong(self.w.t(chart_title_key), 17., INK), switcher]
                .spacing(10)
                .into()
        };
        let mut chart = column![
            chart_head,
            row![
                summary(a, sides[0].headline(self.w, active_metric)),
                summary(b, sides[1].headline(self.w, active_metric)),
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
        panel(chart)
    }

    fn comparison<'a>(&self, a: &Seat, b: &Seat, sides: &[PlayerStats; 2]) -> View<'a> {
        let colours = [player_colour(a), player_colour(b)];
        let (name_a, name_b) = (label(a), label(b));
        let [left, right] = sides.each_ref().map(|side| side.cells(self.w));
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
            let adv =
                l.1.zip(r.1)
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
                .style(plate(
                    Color {
                        a: 0.55,
                        ..theme::ground()
                    },
                    7.
                )),
                row![
                    clipped_aligned(name_b.clone(), 13.5, colours[1], true),
                    player_face(&name_b, b.osu_id, 24.)
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .width(Length::Fill),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([8, 12])
        .width(Length::Fill)
        .style(plate(super::super::ROW, 10.));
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
                            .style(plate(
                                Color {
                                    a: 0.14,
                                    ..colours[side]
                                },
                                6.,
                            ))
                            .into()
                    } else {
                        container(strong(text_val.to_owned(), 14.5, if text_val == "—" { FAINT } else { INK }))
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
                            label_row = label_row.push(strong(
                                delta,
                                11.5,
                                Color {
                                    a: 0.85,
                                    ..colours[leader]
                                },
                            ));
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
                    .style(plate(super::super::ROW, 10.)),
            );
        }
        panel(table)
    }

    fn margins<'a>(&self, sheet: &ResultSheet, a: &Seat, b: &Seat) -> View<'a> {
        let colours = [player_colour(a), player_colour(b)];
        let mut body = column![strong(self.w.t("archive-margins"), 17., INK)].spacing(12);
        let mut rows_data = Vec::with_capacity(sheet.rounds.len());
        let keys = [a.player.to_string(), b.player.to_string()];
        let mut max_gap = 1i64;
        for r in &sheet.rounds {
            let sa = r.round.scores.get(&keys[0]).map(|s| s.score.max(0));
            let sb = r.round.scores.get(&keys[1]).map(|s| s.score.max(0));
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
                let is_break = r.round.picked_by.is_some() && r.round.winner.is_some() && r.round.winner != r.round.picked_by;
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
                let diverging = container(row![left_half, right_half].spacing(4).align_y(Alignment::Center))
                    .width(Length::Fill)
                    .padding([4, 6])
                    .style(plate(super::super::ROW, 6.));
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
                    row![self.margin_banner(sheet, &slot), diverging, right_meta]
                        .spacing(10)
                        .align_y(Alignment::Center),
                );
            }
        }
        panel(body)
    }

    fn mod_groups<'a>(&self, sheet: &ResultSheet, a: &Seat, b: &Seat) -> View<'a> {
        let colours = [player_colour(a), player_colour(b)];
        let mut body = column![strong(self.w.t("archive-mod-groups"), 17., INK)].spacing(12);
        let groups = mod_breakdown(sheet, a.player, b.player);
        if groups.is_empty() {
            body = body.push(words("—".into(), 14., FAINT));
        } else {
            for g in groups {
                let [avg_a, avg_b] = g
                    .accuracy()
                    .map(|value| value.map(|v| self.w.percent(v)).unwrap_or_else(|| "—".into()));
                let sr_pill: View = g
                    .stars()
                    .map(|v| crate::dossier::star_pill(self.w.decimal(v, 2), v as f32, 11.))
                    .unwrap_or_else(|| Space::new().into());
                let w_a_col = if g.wins_a > g.wins_b { colours[0] } else { INK };
                let w_b_col = if g.wins_b > g.wins_a { colours[1] } else { INK };
                body = body.push(
                    row![
                        slot_tag(g.group),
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
    }
}
