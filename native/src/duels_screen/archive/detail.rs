//! A result keeps its score and players in place as the round sheet arrives.
use super::*;
use crate::ui::collection::{self, Notice};
use iced::widget::column;

impl Context<'_> {
    pub(super) fn detail<'a>(&self, selected: &state::Selected) -> View<'a> {
        let d = &selected.duel;
        let result = selected.sheet.as_ref();
        let w = self.w;
        let status = || match result {
            None => Notice::Loading.view(w.t("archive-result-loading"), None, None),
            Some(Err(why)) => Notice::Error.view(
                w.with("duels-failed", &[("reason", why.clone())]),
                None,
                Some(ui::states::action(
                    w.t("once-more"),
                    Parent::Archive(Message::Select(d.clone())),
                )),
            ),
            Some(Ok(_)) => self.no_rounds(),
        };
        let mut page = column![].spacing(16);
        let Some((a, b, x, y)) = ordered(d, self.viewer) else {
            return status();
        };
        let mut score = column![bold(format!("{x} : {y}"), 46., INK)]
            .spacing(8)
            .align_x(Alignment::Center);
        if let Some(Ok(sheet)) = result {
            let mut progress = row![].spacing(5);
            for r in &sheet.rounds {
                let colour = [a, b]
                    .into_iter()
                    .find(|p| Some(p.player) == r.round.winner)
                    .map(player_colour)
                    .unwrap_or(FAINT);
                progress = progress.push(container(Space::new()).width(20).height(5).style(plate(colour, 3.)));
            }
            if !sheet.rounds.is_empty() {
                score = score.push(progress);
            }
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
            None | Some(Err(_)) => page = page.push(status()),
            Some(Ok(sheet)) => {
                let tabs = collection::tabs(
                    [
                        (Tab::Rounds, "archive-rounds"),
                        (Tab::Pool, "archive-pool"),
                        (Tab::Stats, "archive-stats"),
                    ]
                    .map(|(tab, key)| (w.t(key), selected.tab == tab, Parent::Archive(Message::Tab(tab)))),
                );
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
                    column![container(tabs).center_x(Length::Fill), container(meta).center_x(Length::Fill),]
                        .spacing(8)
                        .into()
                };
                let body = self.state.archive.reveal.view(|| match selected.tab {
                    Tab::Rounds => self.rounds(sheet, a, b),
                    Tab::Pool => self.pool(sheet, d),
                    Tab::Stats => self.stats(sheet, a, b, x, y, selected.metric),
                });
                page = page.push(nav).push(body);
            }
        }
        scrollable(page.width(Length::Fill))
            .direction(ui::hidden_bar())
            .height(Length::Fill)
            .into()
    }

    pub(super) fn no_rounds<'a>(&self) -> View<'a> {
        Notice::Empty(Icon::Swords).view(self.w.t("duels-history-no-rounds"), None, None)
    }

    fn rounds<'a>(&self, sheet: &ResultSheet, a: &Seat, b: &Seat) -> View<'a> {
        let w = self.w;
        if sheet.rounds.is_empty() {
            return self.no_rounds();
        }
        let narrow = self.wide < 820.;
        let show_thumb = self.wide >= 1020.;
        let name_a = label(a);
        let name_b = label(b);
        let col_head = row![
            row![
                clipped_aligned(name_a.clone(), 14., player_colour(a), true),
                player_face(&name_a, a.osu_id, 22.)
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill),
            container(words(w.t("archive-score"), 13.5, MUTED)).center_x(84),
            row![
                player_face(&name_b, b.osu_id, 22.),
                clipped(name_b.clone(), 14., player_colour(b))
            ]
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
                let mut block =
                    column![head, stats_row]
                        .spacing(3)
                        .align_x(if right { Alignment::End } else { Alignment::Start });
                if show_mods {
                    if let Some(map) = entry {
                        let mods = if v.mods.is_empty() { &map.mods } else { &v.mods };
                        let main_mods: Vec<&str> = mods
                            .iter()
                            .map(String::as_str)
                            .filter(|m| !matches!(*m, "NM" | "CL" | "NF"))
                            .collect();
                        let base_mods: Vec<&str> = map
                            .mods
                            .iter()
                            .map(String::as_str)
                            .filter(|m| !matches!(*m, "NM" | "CL" | "NF"))
                            .collect();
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
                    .style(plate(
                        Color {
                            a: 0.48,
                            ..theme::ground()
                        },
                        8.,
                    )),
            )
            .center_x(84);
            let mut card = if narrow {
                if let Some(sr) = sr_pill() {
                    map = map.push(sr);
                }
                let map_band = container(map)
                    .padding(Padding {
                        top: 7.,
                        right: 14.,
                        bottom: 3.,
                        left: 14.,
                    })
                    .width(Length::Fill);
                let duel_band = row![
                    container(value(a, true)).width(Length::Fill).align_x(Alignment::End),
                    score_badge,
                    container(value(b, false)).width(Length::Fill).align_x(Alignment::Start),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .padding(Padding {
                    top: 2.,
                    right: 14.,
                    bottom: 6.,
                    left: 14.,
                });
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
                    .padding(Padding {
                        top: 8.,
                        right: 14.,
                        bottom: 6.,
                        left: 14.,
                    });
                column![line].spacing(2)
            };
            if let (Some(left), Some(right)) = (played(a), played(b)) {
                let total = left.score.max(0) as f64 + right.score.max(0) as f64;
                if total > 0. {
                    let share = (1000. * left.score.max(0) as f64 / total).round() as u32;
                    card = card.push(
                        container(bar(share, 1000, player_colour(a), player_colour(b)))
                            .padding(Padding::ZERO.left(14).right(14).bottom(8)),
                    );
                }
            }
            lines = lines.push(container(card).width(Length::Fill).style(plate(super::super::ROW, 10.)));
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
                            words(
                                self.w.with("duels-caption-round", &[("round", r.ordinal.to_string())]),
                                12.5,
                                MUTED
                            ),
                        ]
                        .spacing(5)
                        .align_y(Alignment::Center),
                    )
                    .padding([4, 9])
                    .style(plate(Color { a: 0.07, ..INK }, 7.))
                    .into()
                } else {
                    container(
                        row![glyph(Icon::Clock, 13., FAINT), words(self.w.t("archive-unused"), 12.5, MUTED),]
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
                        row![glyph(Icon::Trophy, 12.5, wt), strong(label(win_player), 12.5, wt),]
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
                let content: View = ui::fading(if banned { 0.76 } else { 1.0 }, || {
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
                    body.push(status_bar).into()
                });
                let tile = container(content).padding(15).height(158).width(Length::Fill);
                line = line.push(if let Some(h) = self.art(e.beatmapset_id) {
                    let veil = if banned {
                        ui::veiled(h, 13., theme::ground(), 0.78, 0.93, 0.998)
                    } else {
                        ui::veiled(h, 13., theme::ground(), 0.64, 0.90, 0.995)
                    };
                    ui::behind(tile, veil)
                } else {
                    container(tile).style(super::super::slab_faded()).into()
                });
            }
            for _ in chunk.len()..cols {
                line = line.push(ui::grow());
            }
            grid = grid.push(line);
        }
        grid.into()
    }
}
