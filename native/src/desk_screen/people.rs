use crate::button::{self, button};
use iced::widget::{column, container, row, scrollable};
use iced::{Alignment, Background, Border, Element, Length};

use crate::desk;
use crate::duels_screen::{player_face, ROW};
use crate::glyphs::{glyph, Icon};
use crate::lang::Words;
use crate::theme::{self, workspace, FAINT, INK, MUTED};
use crate::ui;

use super::shared::{
    field_k, main_button_k, panel, quiet, role_name, selected_fill, strong, words,
};
use super::{Message, State, BAD};

fn people_list<'a>(w: &Words, state: &'a State, owner: bool, k: f32) -> Element<'a, Message> {
    let mut list = column![].spacing(8.0 * k);
    for held in &state.desk.people {
        let name = held.name.clone().unwrap_or_else(|| held.player.to_string());
        let mut line = row![player_face(&name, held.osu_id, 38.0 * k), container(strong(name.clone(), 17.0 * k, INK)).width(Length::Fill)].spacing(12.0 * k).align_y(Alignment::Center);
        for role in &held.roles {
            if !owner || role == desk::OWNER {
                let fill = ui::faded(selected_fill());
                line = line.push(container(strong(role_name(w, role), 14.0 * k, INK)).padding([6.0 * k, 12.0 * k]).style(move |_| container::Style { background: Some(Background::Color(fill)), border: Border { radius: 8.0.into(), ..Border::default() }, ..container::Style::default() }));
                continue;
            }
            let asking = state.revoking.as_ref() == Some(&(held.player, role.clone()));
            let said = if asking { w.t("desk-revoke-sure") } else { role_name(w, role) };
            let inside = row![strong(said, 14.0 * k, if asking { BAD } else { INK }), glyph(Icon::Close, 13.0 * k, if asking { BAD } else { MUTED })].spacing(8).align_y(Alignment::Center);
            line = line.push(button(inside).padding([6.0 * k, 12.0 * k]).style(ui::button_faded(move |_, status| {
                let lit = matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style { background: Some(Background::Color(if asking { ui::mix(theme::accent(), theme::ground(), 0.82) } else if lit { workspace::HOVER } else { workspace::ITEM })), text_color: INK, border: Border { radius: 8.0.into(), ..Border::default() }, ..button::Style::default() }
            })).on_press_maybe((!state.posting).then(|| Message::Revoke(held.player, role.clone()))));
        }
        let row_fill = ui::faded(ROW);
        list = list.push(container(line).padding([10.0 * k, 14.0 * k]).width(Length::Fill).style(move |_| container::Style { background: Some(Background::Color(row_fill)), border: Border { radius: 12.0.into(), ..Border::default() }, ..container::Style::default() }));
    }
    list.into()
}

pub(super) fn people_view<'a>(w: &Words, state: &'a State, roles: &[String], k: f32) -> Element<'a, Message> {
    let owner = roles.iter().any(|role| role == desk::OWNER);
    let mut choices = column![].spacing(8.0 * k);
    for role in desk::GRANTED {
        let on = state.role == Some(role);
        let inside = column![
            strong(role_name(w, role), 16.0 * k, INK),
            words(w.t(&format!("desk-role-{}-means", role.to_lowercase().replace('_', "-"))), 13.0 * k, if on { MUTED } else { FAINT }),
        ]
        .spacing(3);
        choices = choices.push(button(container(inside).padding([10.0 * k, 14.0 * k]).width(Length::Fill)).padding(0).width(Length::Fill).style(quiet(on, 12.0)).on_press(Message::Role(role)));
    }
    let ready = owner && !state.player.trim().is_empty() && state.role.is_some() && !state.posting;
    let form = container(column![
        strong(w.t("desk-grant"), 20.0 * k, INK),
        column![words(w.t("desk-player"), 13.0 * k, FAINT), field_k(w.t("desk-player-hint"), &state.player, Message::Player, k)].spacing(6),
        column![words(w.t("desk-role"), 13.0 * k, FAINT), choices].spacing(6),
        column![words(w.t("desk-reason"), 13.0 * k, FAINT), field_k(w.t("desk-reason-hint"), &state.reason, Message::Reason, k)].spacing(6),
        main_button_k(w.t("desk-grant"), ready.then_some(Message::Grant), k),
    ].spacing(16.0 * k))
    .padding(22.0 * k)
    .width(440.0 * k)
    .height(Length::Fill)
    .style(ui::box_faded(theme::slab));
    let list: Element<'a, Message> = if state.desk.people.is_empty() {
        if state.loading {
            ui::loading_centered(26.0 * k)
        } else {
            ui::states::Notice::Empty(Icon::People).line(w.t("desk-people-none"), k)
        }
    } else { people_list(w, state, owner, k) };
    row![panel(column![strong(w.t("desk-people"), 20.0 * k, INK), scrollable(list).direction(ui::hidden_bar())].spacing(14.0 * k).into()), form].spacing(14).height(Length::Fill).into()
}
