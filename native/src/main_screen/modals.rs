//! Unified modal priority stack, Escape dismissal, and top-level overlay/status layer composition.
use std::path::{Path, PathBuf};
use std::time::Instant;

use iced::widget::{button, column, container, image, mouse_area, row, scrollable, stack, text, Space};
use iced::{Element, Length, Padding, Task};

use super::{
    sharing, Main, Message, Pairing, HINT_SHOWN, NAME_WIDTH, PANEL, REST_BRAND_SCALE, ROOM_GAP,
    ROOM_SIDE, ROOM_TOP,
};
use crate::settings_screen as prefs;
use crate::theme::{self, FAINT, INK, MUTED};
use crate::ui;

/// Authoritative top-to-bottom priority order of active blocking modals and popovers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ActiveModal {
    ErrorBanner,
    DuelLeaving,
    WitnessAsk,
    Removal,
    SkinDelete,
    Pairing,
    Billing,
    Menu,
    ShareMenu,
    SharingPicker,
    DeleteVideo,
    SkinRoom,
}

impl Main {
    pub(super) fn active_modal(&self) -> Option<ActiveModal> {
        if self.error_shown.is_some() && self.error_fade.value() {
            return Some(ActiveModal::ErrorBanner);
        }
        if self.duel_leaving {
            return Some(ActiveModal::DuelLeaving);
        }
        if self.witness_asking {
            return Some(ActiveModal::WitnessAsk);
        }
        if self.removal.is_some() || self.removal_left.is_some() {
            return Some(ActiveModal::Removal);
        }
        if self.skin_delete.is_some() {
            return Some(ActiveModal::SkinDelete);
        }
        if !matches!(self.pairing, Pairing::Idle) {
            return Some(ActiveModal::Pairing);
        }
        if self.billing.shown && self.billing.fade.value() {
            return Some(ActiveModal::Billing);
        }
        if self.menu.is_some() {
            return Some(ActiveModal::Menu);
        }
        if self.share_open {
            return Some(ActiveModal::ShareMenu);
        }
        if self.sharing.picker.is_some() {
            return Some(ActiveModal::SharingPicker);
        }
        if self.asking_delete {
            return Some(ActiveModal::DeleteVideo);
        }
        if self.skin_room {
            return Some(ActiveModal::SkinRoom);
        }
        None
    }

    pub(super) fn nothing_over(&self) -> bool {
        self.active_modal().is_none()
            && self.prefs_menu.is_none()
            && !self.billing.shown
            && self.sharing.open.is_none()
    }

    pub(super) fn escape_modal(&mut self) -> Option<Task<Message>> {
        if self.prefs_menu.take().is_some() {
            return Some(Task::none());
        }
        let active = self.active_modal()?;
        let task = match active {
            ActiveModal::ErrorBanner => {
                self.error_fade.go_mut(false, Instant::now());
                Task::none()
            }
            ActiveModal::DuelLeaving => self.duel_window(crate::duels_screen::Message::Stay),
            ActiveModal::WitnessAsk => self.prefs(prefs::Message::WitnessDecline),
            ActiveModal::Removal => self.update(Message::KeepReplays),
            ActiveModal::SkinDelete => self.prefs(prefs::Message::KeepSkin),
            ActiveModal::Pairing => {
                self.pairing = Pairing::Idle;
                self.account_epoch = self.account_epoch.wrapping_add(1);
                Task::none()
            }
            ActiveModal::Billing => self.billing_step(crate::billing::Message::Close),
            ActiveModal::Menu => self.update(Message::MenuClose),
            ActiveModal::ShareMenu => {
                self.share_open = false;
                Task::none()
            }
            ActiveModal::SharingPicker => self.update(Message::Sharing(sharing::Message::Close)),
            ActiveModal::DeleteVideo => {
                self.asking_delete = false;
                Task::none()
            }
            ActiveModal::SkinRoom => self.update(Message::ShowSkins(false)),
        };
        Some(task)
    }

    pub(super) fn witness_ask_layer(&self) -> Element<'_, Message> {
        if !self.witness_asking {
            return Space::new().into();
        }
        let w = &self.words;
        let note = |key: &str| {
            text(w.t(key))
                .font(theme::SANS)
                .size(13.0)
                .wrapping(text::Wrapping::WordOrGlyph)
                .color(MUTED)
        };
        let body = column![
            text(w.t("witness-ask-title"))
                .font(theme::SANS_SEMI)
                .size(20.0)
                .wrapping(text::Wrapping::WordOrGlyph)
                .color(INK),
            note("witness-ask-what"),
            note("witness-ask-support"),
            note("witness-ask-yours"),
            row![
                ui::quiet(w.t("witness-ask-no"), Some(Message::Prefs(prefs::Message::WitnessDecline))),
                container(ui::primary(w.t("witness-ask-yes"), Some(Message::Prefs(prefs::Message::WitnessAgree))))
                    .id(iced::widget::Id::new("witness-ask-confirm"))
            ]
            .spacing(8),
        ]
        .spacing(14);
        let card = container(body).padding(24).width(480).style(|theme| container::Style {
            background: Some(iced::Background::Color(theme::palette().slab_solid)),
            ..theme::stage(theme)
        });
        let card = mouse_area(card).on_press(Message::Prefs(prefs::Message::WitnessAskTap));
        ui::patterns::modal_shell(card, theme::DEEP_SCRIM, Message::Prefs(prefs::Message::WitnessDecline))
    }

    pub(super) fn removal_layer(&self) -> Element<'_, Message> {
        let w = &self.words;
        let note = |said: String| {
            text(said)
                .font(theme::SANS)
                .size(13.0)
                .wrapping(text::Wrapping::WordOrGlyph)
                .color(MUTED)
        };
        let title = |said: String| {
            text(said)
                .font(theme::SANS_SEMI)
                .size(20.0)
                .wrapping(text::Wrapping::WordOrGlyph)
                .color(INK)
        };
        let body = if let Some(left) = &self.removal_left {
            let mut body = column![
                title(w.count("remove-stayed", left.stayed.len() as u64)),
                note(w.t("remove-stayed-note"))
            ]
            .spacing(14);
            for (path, why) in left.stayed.iter().take(6) {
                let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
                body = body.push(
                    column![
                        text(name).font(theme::MONO).size(12.0).wrapping(text::Wrapping::WordOrGlyph).color(INK),
                        text(why.clone()).font(theme::SANS).size(12.0).wrapping(text::Wrapping::WordOrGlyph).color(MUTED),
                    ]
                    .spacing(2),
                );
            }
            body.push(row![ui::grow(), ui::primary(w.t("remove-done"), Some(Message::KeepReplays))])
        } else if let Some(plan) = &self.removal {
            let mut body = column![].spacing(14);
            if plan.files.is_empty() {
                body = body.push(title(w.t("remove-nothing")));
            } else {
                body = body
                    .push(title(w.count("remove-replays", plan.files.len() as u64)))
                    .push(note(w.with("remove-size", &[("size", w.mb(plan.bytes))])));
            }
            if plan.local > 0 {
                body = body.push(note(w.n("remove-local", plan.local as u64)));
            }
            if plan.stored > 0 && !plan.files.is_empty() {
                body = body.push(note(w.n("remove-stored", plan.stored as u64)));
            }
            let keep = (!self.removing).then_some(Message::KeepReplays);
            let go = (!self.removing && !plan.files.is_empty()).then_some(Message::RemoveReplays);
            let buttons = if plan.files.is_empty() {
                row![ui::grow(), ui::primary(w.t("remove-done"), keep)]
            } else {
                row![
                    ui::grow(),
                    ui::quiet(w.t("keep"), keep),
                    container(ui::primary(w.t(if self.removing { "remove-moving" } else { "remove-bin" }), go))
                        .id(iced::widget::Id::new("removal-confirm"))
                ]
            };
            body.push(buttons.spacing(8))
        } else {
            return Space::new().into();
        };
        let card = mouse_area(container(body).padding(24).width(440).style(theme::stage))
            .on_press(Message::RemovalTap);
        ui::patterns::modal_shell(card, theme::DEEP_SCRIM, Message::KeepReplays)
    }

    pub(super) fn skin_delete_layer(&self) -> Element<'_, Message> {
        let Some(folder) = &self.skin_delete else { return Space::new().into(); };
        let w = &self.words;
        let keep = (!self.skin_deleting).then_some(Message::Prefs(prefs::Message::KeepSkin));
        let delete = (!self.skin_deleting).then_some(Message::Prefs(prefs::Message::DeleteSkin));
        let body = column![
            text(w.with("delete-skin", &[("name", crate::settings::skin_name(folder))]))
                .font(theme::SANS_SEMI)
                .size(20.0)
                .wrapping(text::Wrapping::WordOrGlyph)
                .color(INK),
            text(folder.to_string_lossy().into_owned())
                .font(theme::MONO)
                .size(11.0)
                .wrapping(text::Wrapping::WordOrGlyph)
                .color(MUTED),
            text(w.t("skin-delete-note")).font(theme::SANS).size(13.0).color(MUTED),
            row![
                ui::quiet(w.t("keep"), keep.clone()),
                container(ui::primary(w.t(if self.skin_deleting { "skin-deleting" } else { "delete" }), delete))
                    .id(iced::widget::Id::new("skin-delete-confirm"))
            ]
            .spacing(8),
        ]
        .spacing(16);
        let card = mouse_area(container(body).padding(24).width(440).style(theme::stage))
            .on_press(Message::Prefs(prefs::Message::SkinDeleteTap));
        ui::patterns::modal_shell(card, theme::DEEP_SCRIM, Message::Prefs(prefs::Message::KeepSkin))
    }

    pub(super) fn skin_room_layer(&self) -> Element<'_, Message> {
        let k = self.room_fade.interpolate(0.0, 1.0, self.now);
        if !self.skin_room && k < 0.001 {
            return Space::new().width(Length::Fill).height(Length::Fill).into();
        }
        ui::fading(k, || {
            let w = &self.words;
            let chosen = self.settings.skin.clone();
            let panel = |name: String, folder: Option<PathBuf>, picture: Option<&image::Handle>, picked: bool| -> Element<'_, Message> {
                let face: Element<'_, Message> = match picture {
                    Some(handle) => iced::widget::image(handle.clone()).width(PANEL.0).height(PANEL.1).opacity(ui::fade()).into(),
                    None => container(ui::fine_hatch()).width(PANEL.0).height(PANEL.1).into(),
                };
                let fits = name.chars().count() as f32 * NAME_WIDTH <= PANEL.0 - 8.0;
                let words = text(name)
                    .font(theme::SANS_SEMI)
                    .size(theme::BODY)
                    .wrapping(text::Wrapping::None)
                    .color(ui::faded(if picked { INK } else { MUTED }));
                let label: Element<'_, Message> = match fits {
                    true => container(words).width(PANEL.0).height(22.0).center_x(PANEL.0).align_y(iced::alignment::Vertical::Center).into(),
                    false => ui::trailing(words.into(), PANEL.0, 22.0, if picked { theme::ROOM_PICKED } else { theme::ROOM_GROUND }),
                };
                let mut inside = column![
                    container(face).width(PANEL.0).height(PANEL.1).style(ui::box_faded(theme::screen)).clip(true),
                    label
                ]
                .spacing(6);
                let delete: Element<'_, Message> = match folder {
                    Some(path) => container(ui::small_button(w.t("delete"), Message::Prefs(prefs::Message::AskDeleteSkin(path.clone()))))
                        .id(iced::widget::Id::from(format!("skin-remove-{}", path.display())))
                        .width(PANEL.0)
                        .height(24)
                        .align_x(iced::alignment::Horizontal::Right)
                        .into(),
                    None => Space::new().height(24).into(),
                };
                inside = inside.push(delete);
                container(inside)
                    .padding(6)
                    .style(ui::box_faded(move |t| {
                        let look = theme::slot_choice(picked)(t, button::Status::Active);
                        container::Style {
                            background: look.background,
                            border: look.border,
                            shadow: look.shadow,
                            ..container::Style::default()
                        }
                    }))
                    .into()
            };
            let keys = crate::settings::skin_keys(&self.skins);
            let identity = format!("{keys:?}");
            let tapped = keys.clone();
            let mut cells = vec![(
                usize::MAX,
                panel(w.t("own-skin-short"), None, self.skin_scenes.get(Path::new("")), chosen.is_none()),
            )];
            for folder in &self.skins {
                let picked = chosen.as_deref() == Some(folder.as_path());
                let key = keys.iter().position(|path| path == folder).unwrap();
                cells.push((key, panel(crate::settings::skin_name(folder), Some(folder.clone()), self.skin_scenes.get(folder), picked)));
            }
            let title = row![
                text(w.t("skins")).font(theme::SANS_SEMI).size(20.0).color(ui::faded(INK)),
                ui::grow(),
                ui::close_square(Some(Message::ShowSkins(false)), ui::CLOSE_SIDE),
            ]
            .align_y(iced::Center);
            let title = column![
                title,
                text(w.t("skin-reorder-hint")).font(theme::SANS).size(11.0).color(ui::faded(FAINT))
            ]
            .spacing(4);
            let each = PANEL.0 + 12.0 + ROOM_GAP;
            let per = ((((self.width - 120.0).clamp(420.0, 1180.0) - 2.0 * ROOM_SIDE + ROOM_GAP) / each).floor() as usize)
                .clamp(1, cells.len().max(1));
            let wide = per as f32 * each - ROOM_GAP + 2.0 * ROOM_SIDE;
            let lines = cells.len().div_ceil(per);
            let line_high = PANEL.1 + 12.0 + 22.0 + 12.0 + 24.0;
            let room_high = lines as f32 * line_high + (lines.saturating_sub(1)) as f32 * ROOM_GAP + ROOM_SIDE;
            let tall = (ROOM_TOP + room_high).min(self.height - 150.0).max(ROOM_TOP + line_high);
            let room_ground = theme::palette().room_ground;
            let grid = crate::board::board(
                cells,
                ROOM_GAP,
                move |what, before| {
                    Message::Prefs(prefs::Message::MoveSkin(
                        keys[what].clone(),
                        before.and_then(|key| keys.get(key).cloned()),
                    ))
                },
            )
            .fixed_first(usize::MAX)
            .identity(identity)
            .solid(room_ground)
            .on_tap(move |key, _| Message::Prefs(prefs::Message::Skin(tapped.get(key).cloned())));
            let inside = column![
                container(title)
                    .height(ROOM_TOP)
                    .align_y(iced::alignment::Vertical::Center)
                    .padding(Padding { top: 2.0, right: ROOM_SIDE - 7.0, bottom: 0.0, left: ROOM_SIDE + 6.0 }),
                crate::glide::brim(
                    scrollable(
                        container(grid)
                            .width(Length::Fill)
                            .padding(Padding { top: 0.0, right: ROOM_SIDE, bottom: ROOM_SIDE, left: ROOM_SIDE })
                    )
                    .anchor_y(scrollable::Anchor::Start)
                    .style(ui::thin_scroll())
                    .direction(ui::hidden_bar())
                    .height(tall - ROOM_TOP),
                )
                .on(room_ground),
            ]
            .width(Length::Fill);
            let card = container(inside).width(wide).height(tall).style(ui::box_faded(theme::stage)).clip(true);
            ui::patterns::modal_shell(card, theme::SCRIM, Message::ShowSkins(false))
        })
    }

    pub(super) fn hint_layer(&self) -> Element<'_, Message> {
        let blank = || -> Element<'_, Message> { Space::new().width(Length::Fill).height(Length::Fill).into() };
        match &self.hint {
            Some((words, since)) if self.player.is_none() || self.mini_player => {
                let elapsed = self.now.saturating_duration_since(*since).as_secs_f32();
                let total = HINT_SHOWN.as_secs_f32();
                let fade_in = (elapsed / 0.14).clamp(0.0, 1.0);
                let fade_out = ((total - elapsed) / 0.35).clamp(0.0, 1.0);
                let hk = fade_in.min(fade_out);
                if hk <= 0.001 {
                    blank()
                } else {
                    container(ui::fading(hk, || {
                        container(text(words.clone()).font(theme::SANS_SEMI).size(theme::BODY).color(ui::faded(INK)))
                            .padding(Padding { top: 8.0, right: 16.0, bottom: 8.0, left: 16.0 })
                            .style(ui::box_faded(theme::bubble))
                    }))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_x(iced::alignment::Horizontal::Center)
                    .align_y(iced::alignment::Vertical::Bottom)
                    .padding(Padding::ZERO.bottom(28.0))
                    .into()
                }
            }
            _ => blank(),
        }
    }

    pub(super) fn modal_layers(&self) -> Element<'_, Message> {
        let blank = || -> Element<'_, Message> { Space::new().width(Length::Fill).height(Length::Fill).into() };
        let wrap = |message: crate::duels_screen::Message| Message::Community(crate::community_screen::Message::Duels(message));
        let room = self.skin_room_layer();
        let ask: Element<'_, Message> = if self.asking_delete || self.ask_fade.is_animating(self.now) {
            self.delete_card()
        } else {
            blank()
        };
        let sharing = self.share_layer();
        let menu = self.menu_layer();
        let billing = self.billing_layer();
        let signing = self.sign_in_layer();
        let skin_ask = self.skin_delete_layer();
        let removal_ask = self.removal_layer();
        let witness_ask = self.witness_ask_layer();
        let duel_leaving: Element<'_, Message> = if self.duel_leaving {
            crate::duel_view::leaving(&self.words).map(wrap)
        } else {
            Space::new().into()
        };
        let failure = self.error_layer();
        stack![room, ask, sharing, menu, billing, signing, skin_ask, removal_ask, witness_ask, duel_leaving, failure]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    pub(super) fn status_layers(&self) -> Element<'_, Message> {
        stack![self.toast_layer(), self.hint_layer()]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    pub(super) fn rest_layers(&self, loaded: bool, rest: f32) -> Element<'_, Message> {
        let blank = || -> Element<'_, Message> { Space::new().width(Length::Fill).height(Length::Fill).into() };
        let rest_scene = if loaded { self.reel_view(rest) } else { blank() };
        let resting: Element<'_, Message> = if rest > 0.001 || self.resting.value() {
            let mark = container(ui::fading(rest, || ui::brand_scaled(REST_BRAND_SCALE)))
                .id(iced::widget::Id::new("rest-mark"));
            let mark = container(mark)
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(28)
                .align_y(iced::alignment::Vertical::Bottom);
            let shield = iced::widget::opaque(
                mouse_area(Space::new().width(Length::Fill).height(Length::Fill))
                    .on_press(Message::UserInput(None))
                    .on_right_press(Message::UserInput(None))
                    .on_middle_press(Message::UserInput(None))
                    .on_scroll(|_| Message::UserInput(None))
                    .interaction(iced::mouse::Interaction::Idle),
            );
            stack![shield, mark].into()
        } else {
            blank()
        };
        stack![rest_scene, resting]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}
