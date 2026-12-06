use super::{
    bold, names, strong, words, Effect, Message as Parent, Running, FAINT, INK, MUTED, WON,
};
use crate::duels::{ArchivePage, RecordedRound};
use crate::lang::Words;
use crate::{theme, ui};
use iced::widget::{column, container, row, Space};
use iced::{Alignment, Element, Length};

#[derive(Debug, Clone, Default)]
pub struct State {
    browsing: bool,
    rows: Vec<Running>,
    next: Option<String>,
    loading: bool,
    limited: bool,
    from_home: bool,
    error: Option<String>,
    selected: Option<(Running, Option<Result<Vec<RecordedRound>, String>>)>,
}

#[derive(Debug, Clone)]
pub enum Message {
    Open,
    Back,
    More,
    Loaded(Option<String>, Result<ArchivePage, String>),
    Select(Running),
    Result(String, Result<Vec<RecordedRound>, String>),
}

impl State {
    pub(super) fn update(&mut self, message: Message) -> Option<Effect> {
        match message {
            Message::Open => {
                *self = Self {
                    browsing: true,
                    loading: true,
                    ..Self::default()
                };
                Some(Effect::ArchivePage(None))
            }
            Message::Back => {
                if self.from_home || self.selected.take().is_none() {
                    *self = Self::default();
                }
                None
            }
            Message::More
                if !self.loading
                    && self.browsing
                    && (self.next.is_some() || self.error.is_some()) =>
            {
                self.loading = true;
                self.error = None;
                Some(Effect::ArchivePage(self.next.clone()))
            }
            Message::Loaded(before, said)
                if self.browsing && self.loading && self.next == before =>
            {
                self.loading = false;
                match said {
                    Ok(page) => {
                        self.next = page.next;
                        self.limited = page.limited;
                        self.rows.extend(page.duels);
                    }
                    Err(why) => self.error = Some(why),
                }
                None
            }
            Message::Select(row) => {
                if self.selected.is_none() {
                    self.from_home = !self.browsing;
                }
                self.browsing = true;
                let id = row.id.clone();
                self.selected = Some((row, None));
                Some(Effect::ArchiveResult(id))
            }
            Message::Result(id, said) => {
                if let Some((_, result)) = self.selected.as_mut().filter(|(row, _)| row.id == id) {
                    *result = Some(said);
                }
                None
            }
            _ => None,
        }
    }

    pub(super) fn view<'a>(&self, w: &Words) -> Option<Element<'a, Parent>> {
        let back = ui::small_button(w.t("back"), Parent::Archive(Message::Back));
        if let Some((duel, result)) = &self.selected {
            let mut list = column![
                row![
                    back,
                    Space::new().width(Length::Fill),
                    words(date(w, duel), 12.0, FAINT)
                ]
                .align_y(Alignment::Center),
                names(w, duel, 16.0),
                bold(format!("{}:{}", duel.wins.a, duel.wins.b), 28.0, INK),
            ]
            .spacing(10);
            if let Some(winner) = duel
                .winner
                .and_then(|id| duel.players.iter().find(|p| p.player == id))
                .and_then(|p| p.name.clone())
            {
                list = list.push(strong(
                    w.with("duels-history-winner", &[("name", winner)]),
                    14.0,
                    WON,
                ));
            }
            match result {
                None => list = list.push(words(w.t("desk-loading"), 14.0, FAINT)),
                Some(Err(why)) => {
                    list = list
                        .push(words(
                            w.with("duels-failed", &[("reason", why.clone())]),
                            13.0,
                            MUTED,
                        ))
                        .push(ui::small_button(
                            w.t("once-more"),
                            Parent::Archive(Message::Select(duel.clone())),
                        ));
                }
                Some(Ok(rounds)) if rounds.is_empty() => {
                    list = list.push(words(w.t("duels-history-no-rounds"), 14.0, MUTED))
                }
                Some(Ok(rounds)) => {
                    for record in rounds {
                        let round = &record.round;
                        let mut lines = column![row![
                            strong(
                                w.with(
                                    "duels-caption-round",
                                    &[("round", round.ordinal.to_string())]
                                ),
                                14.0,
                                INK
                            ),
                            words(round.slot.clone(), 13.0, MUTED)
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center)]
                        .spacing(4);
                        if let Some(title) = &record.title {
                            lines = lines.push(words(title.clone(), 14.0, INK));
                        }
                        for seat in &duel.players {
                            if let Some(played) = round.scores.get(&seat.player.to_string()) {
                                let name =
                                    seat.name.clone().unwrap_or_else(|| seat.player.to_string());
                                let colour = if round.winner == Some(seat.player) {
                                    WON
                                } else {
                                    MUTED
                                };
                                lines = lines.push(
                                    row![
                                        container(words(name, 13.0, colour)).width(Length::Fill),
                                        strong(
                                            w.lang().group(played.score.max(0) as u64),
                                            13.0,
                                            colour
                                        ),
                                    ]
                                    .spacing(6),
                                );
                            }
                        }
                        list = list.push(lines);
                    }
                }
            }
            return Some(list.into());
        }
        if !self.browsing {
            return None;
        }
        let mut list = column![row![
            strong(w.t("duels-history"), 17.0, INK),
            Space::new().width(Length::Fill),
            back,
        ]
        .align_y(Alignment::Center)]
        .spacing(10);
        if self.limited {
            list = list.push(words(w.t("duels-history-limited"), 14.0, MUTED));
        }
        for duel in &self.rows {
            list = list.push(match_row(w, duel, date(w, duel)));
        }
        if self.loading {
            list = list.push(words(w.t("desk-loading"), 14.0, FAINT));
        } else if let Some(why) = &self.error {
            list = list
                .push(words(
                    w.with("duels-failed", &[("reason", why.clone())]),
                    13.0,
                    MUTED,
                ))
                .push(ui::small_button(
                    w.t("once-more"),
                    Parent::Archive(Message::More),
                ));
        } else if self.next.is_some() {
            list = list.push(ui::small_button(
                w.t("catalogue-more"),
                Parent::Archive(Message::More),
            ));
        } else if self.rows.is_empty() {
            list = list.push(words(w.t("duels-finished-none"), 14.0, FAINT));
        }
        Some(list.into())
    }
}

fn date(w: &Words, duel: &Running) -> String {
    duel.finished_at
        .as_deref()
        .and_then(crate::clock::parse_rfc3339_seconds)
        .map_or_else(String::new, |time| {
            w.compact_date(time, crate::clock::now())
        })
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
        let row = Running { id: "recent".into(), ..Running::default() };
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
        assert_eq!(state.update(Message::Open), Some(Effect::ArchivePage(None)));
        let row = Running {
            id: "a".into(),
            ..Running::default()
        };
        state.update(Message::Loaded(
            None,
            Ok(ArchivePage {
                duels: vec![row.clone()],
                next: Some(row.id.clone()),
                limited: false,
            }),
        ));
        assert_eq!(
            state.update(Message::More),
            Some(Effect::ArchivePage(Some(row.id.clone())))
        );
        assert_eq!(state.update(Message::More), None);
        state.update(Message::Select(row.clone()));
        state.update(Message::Back);
        state.update(Message::Result(row.id.clone(), Ok(vec![])));
        state.update(Message::Loaded(Some(row.id), Ok(ArchivePage::default())));
        assert!(state.selected.is_none() && state.browsing && state.next.is_none());
        assert_eq!(state.rows.len(), 1);
    }
}
