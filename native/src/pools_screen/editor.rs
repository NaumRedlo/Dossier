use std::collections::HashMap;

use crate::button::{self, button};
use iced::widget::{column, container, image, row, scrollable, text, text_input, Space};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

use super::{hero_wall, shelf, style, Authors, EditorPanel, Message, SourceTab, State, MAX_CUSTOM_CATEGORIES};
use crate::board;
use crate::glyphs::{glyph, Icon};
use crate::lang::Words;
use crate::pools::{Mod, Pool, Slot};
use crate::theme::{self, INK, MUTED, SANS, SANS_SEMI};
use crate::ui;

pub fn view<'a>(
    state: &'a State,
    words: &'a Words,
    thumbs: &'a HashMap<String, image::Handle>,
    authors: Authors<'a>,
    width: f32,
    id: &'a str,
    is_collection: bool,
) -> Element<'a, Message> {
    let k = ui::fade();
    let Some(pool) = state.pool(id) else {
        return container(
            button(text(words.t("pools-back-pools")).font(SANS_SEMI).size(13.0))
                .padding(Padding::from([8, 14]))
                .on_press(Message::BackToShelf)
                .style(style::pill_soft(k, 10.0)),
        )
        .padding(24.0)
        .into();
    };

    let toolbar = top_bar(state, pool, words, is_collection, k);
    let hero = hero_bar(state, pool, words, thumbs, authors, is_collection, k);
    let list_col = slot_list(state, pool, words, thumbs, is_collection, k);
    let inspector_col = inspector(state, pool, words, thumbs, is_collection, k);

    let workspace: Element<'a, Message> = if width >= 820.0 {
        row![
            container(list_col).width(Length::FillPortion(7)),
            container(inspector_col).width(Length::FillPortion(5)),
        ]
        .spacing(18.0)
        .align_y(Alignment::Start)
        .width(Length::Fill)
        .into()
    } else {
        column![list_col, inspector_col].spacing(16.0).width(Length::Fill).into()
    };

    style::page_scroll(column![toolbar, hero, workspace].spacing(16.0).width(Length::Fill))
}

fn top_bar<'a>(
    state: &'a State,
    pool: &'a Pool,
    words: &'a Words,
    is_collection: bool,
    k: f32,
) -> Element<'a, Message> {
    let back = button(
        row![
            glyph(Icon::Left, 13.0, MUTED),
            text(words.t("pools-done")).font(SANS_SEMI).size(12.0),
        ]
        .spacing(5.0)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([6, 10]))
    .on_press(Message::BackToDetail)
    .style(style::pill_quiet(k, 8.0));

    let dirty = is_collection && state.dirty_ids.contains(&pool.id);
    let mut left = row![back].spacing(10.0).align_y(Alignment::Center);
    if dirty {
        let dot_col = Color { a: k, ..Color::from_rgb8(231, 164, 84) };
        let status = row![
            container(Space::new().width(6.0).height(6.0)).style(move |_| container::Style {
                background: Some(Background::Color(dot_col)),
                border: Border { radius: 999.0.into(), ..Default::default() },
                ..Default::default()
            }),
            text(words.t("pools-dirty-indicator"))
                .font(SANS)
                .size(12.0)
                .color(ui::faded(theme::live(theme::FAINT))),
        ]
        .spacing(6.0)
        .align_y(Alignment::Center);
        left = left.push(status);
    }
    if !state.undo.is_empty() || !state.redo.is_empty() {
        left = left
            .push(
                button(glyph(Icon::Undo, 13.0, MUTED))
                    .padding(Padding::from([6, 8]))
                    .on_press_maybe((!state.undo.is_empty()).then_some(Message::Undo))
                    .style(style::pill_quiet(k, 8.0)),
            )
            .push(
                button(glyph(Icon::Redo, 13.0, MUTED))
                    .padding(Padding::from([6, 8]))
                    .on_press_maybe((!state.redo.is_empty()).then_some(Message::Redo))
                    .style(style::pill_quiet(k, 8.0)),
            );
    }

    let pub_label = if state.publishing {
        "pools-publishing"
    } else if pool.published_revision > 0 {
        "pools-publish-update"
    } else {
        "pools-publish"
    };
    let pub_fg = if state.publishing {
        ui::faded(theme::live(MUTED))
    } else {
        Color::from_rgba(1.0, 1.0, 1.0, k)
    };
    let mut pub_row = row![].spacing(6.0).align_y(Alignment::Center);
    if state.publishing {
        pub_row = pub_row.push(ui::loading_colored(13.0, pub_fg));
    } else {
        pub_row = pub_row.push(glyph(Icon::Globe, 13.5, pub_fg));
    }
    pub_row = pub_row.push(
        text(words.t(pub_label))
            .font(SANS_SEMI)
            .size(12.5)
            .color(pub_fg),
    );
    let publish_btn = button(pub_row)
        .padding(Padding::from([7, 14]))
        .on_press_maybe((!state.publishing).then(|| Message::OpenPublishModal(pool.id.clone())))
        .style(style::toggle_pill_style(!state.publishing, k, 10.0));

    let menu_open = state.menu_open.as_deref() == Some("editor-menu");
    let more_anchor = button(
        container(style::more_dots(k))
            .width(34.0)
            .height(34.0)
            .center_x(34.0)
            .center_y(34.0),
    )
    .width(34.0)
    .height(34.0)
    .padding(0)
    .on_press(Message::ToggleMenu("editor-menu".to_owned()))
    .style(style::pill_soft(k, 10.0));
    let more_btn = ui::under_leaning(
        more_anchor,
        menu_open.then(|| editor_menu(state, pool, words, is_collection, k)),
        Message::CloseMenu,
        ui::Lean::Right,
        6.0,
    );

    row![left, Space::new().width(Length::Fill), publish_btn, more_btn]
        .spacing(8.0)
        .align_y(Alignment::Center)
        .into()
}

fn editor_menu<'a>(
    state: &'a State,
    pool: &'a Pool,
    words: &'a Words,
    is_collection: bool,
    k: f32,
) -> Element<'a, Message> {
    let mut items: Vec<Element<'a, Message>> = Vec::new();
    if is_collection {
        let label = if state.is_in_game(pool) {
            "pools-update-osu"
        } else {
            "pools-add-osu"
        };
        items.push(style::popover_action(
            Icon::Plus,
            words.t(label),
            None,
            false,
            Message::RequestWriteGame(pool.id.clone()),
            k,
        ));
        items.push(style::popover_action(
            Icon::Pool,
            words.t("pools-menu-pool-from-col"),
            None,
            false,
            Message::PoolFromCollection(pool.id.clone()),
            k,
        ));
        items.push(style::popover_divider(k));
        if let Some((kind, key)) = state.server_withdraw_target(pool) {
            items.push(style::popover_action(
                Icon::Trash,
                words.t("pools-delete-server"),
                None,
                true,
                Message::AskWithdrawServer {
                    id: pool.id.clone(),
                    kind,
                    key,
                    is_collection: true,
                },
                k,
            ));
        }
        items.push(style::popover_action(
            Icon::Trash,
            words.t("pools-menu-delete-col"),
            None,
            true,
            Message::AskDeleteCollection(pool.id.clone()),
            k,
        ));
    } else {
        items.push(style::popover_action(
            Icon::Brush,
            words.t("pools-menu-backdrop"),
            None,
            false,
            Message::SetPanel(EditorPanel::Backdrop),
            k,
        ));
        items.push(style::popover_action(
            Icon::External,
            words.t("pools-menu-share"),
            None,
            false,
            Message::SetPanel(EditorPanel::Share),
            k,
        ));
        items.push(style::popover_divider(k));
        if let Some((kind, key)) = state.server_withdraw_target(pool) {
            items.push(style::popover_action(
                Icon::Trash,
                words.t("pools-delete-server"),
                None,
                true,
                Message::AskWithdrawServer {
                    id: pool.id.clone(),
                    kind,
                    key,
                    is_collection: false,
                },
                k,
            ));
        }
        items.push(style::popover_action(
            Icon::Trash,
            words.t("pools-menu-delete-pool"),
            None,
            true,
            Message::AskDeletePool(pool.id.clone()),
            k,
        ));
    }
    style::popover_pane(items, 224.0, k)
}

fn hero_bar<'a>(
    state: &'a State,
    pool: &'a Pool,
    words: &'a Words,
    thumbs: &'a HashMap<String, image::Handle>,
    authors_ctx: Authors<'a>,
    is_collection: bool,
    k: f32,
) -> Element<'a, Message> {
    let placeholder = words.t(if is_collection {
        "pools-col-name-placeholder"
    } else {
        "pools-name-placeholder"
    });
    let name_input = text_input(&placeholder, &pool.name)
        .on_input(Message::Rename)
        .font(SANS_SEMI)
        .size(22.0)
        .padding(Padding::from([4, 8]))
        .width(Length::Fill)
        .style(style::title_input(k));

    let mut head = row![name_input]
        .spacing(10.0)
        .align_y(Alignment::Center);
    if let Some(sr_badge) = style::avg_star_badge_in(pool, words, 12.5) {
        head = head.push(sr_badge);
    }

    let names: Vec<String> = if !pool.authors.is_empty() {
        pool.authors.clone()
    } else if !pool.compiler.is_empty() {
        vec![pool.compiler.clone()]
    } else {
        Vec::new()
    };
    let mut content = column![head].spacing(12.0).width(Length::Fill);
    if !is_collection || !names.is_empty() {
        let mut sub_row = row![].spacing(16.0).align_y(Alignment::Center).width(Length::Fill);
        if !names.is_empty() {
            sub_row = sub_row.push(container(authors_ctx.row(
                &names,
                22.0,
                13.5,
                true,
                ui::faded(theme::live(INK)),
                k,
            )).clip(true));
        }
        sub_row = sub_row.push(Space::new().width(Length::Fill));
        if !is_collection {
            let on_bg = pool.backdrop.is_some();
            sub_row = sub_row.push(container(shelf::mod_spectrum(pool, 6.0, on_bg, k)).max_width(360.0));
        }
        content = content.push(sub_row);
    }

    if let Some(backdrop) = &pool.backdrop {
        let chosen_handle = state
            .backdrops
            .get(&pool.id)
            .cloned()
            .or_else(|| match &backdrop.from {
                crate::pools::BackdropFrom::Map(h) => thumbs.get(h).cloned(),
                crate::pools::BackdropFrom::File(_) => None,
            });
        if let Some(handle) = chosen_handle {
            let fg = container(content).width(Length::Fill).padding(18.0);
            return hero_wall::backdrop_panel(fg, handle, backdrop.dim, 22.0, k);
        }
    }

    container(content)
        .width(Length::Fill)
        .padding(18.0)
        .style(style::card_style(k, 22.0))
        .into()
}

fn slot_list<'a>(
    state: &'a State,
    pool: &'a Pool,
    words: &'a Words,
    thumbs: &'a HashMap<String, image::Handle>,
    is_collection: bool,
    k: f32,
) -> Element<'a, Message> {
    if pool.slots.is_empty() {
        let key = if is_collection {
            "pools-editor-empty-col"
        } else {
            "pools-editor-empty-pool"
        };
        let bg = style::surface_1(k);
        return container(
            text(words.t(key))
                .font(SANS)
                .size(13.0)
                .color(ui::faded(theme::live(theme::FAINT))),
        )
        .width(Length::Fill)
        .padding(44.0)
        .center_x(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(bg)),
            border: Border { radius: 16.0.into(), ..Default::default() },
            ..Default::default()
        })
        .into();
    }

    let selected = match state.editor_panel {
        EditorPanel::Slot(idx) => Some(idx),
        _ => None,
    };

    let pieces: Vec<(usize, Element<'a, Message>)> = pool
        .slots
        .iter()
        .enumerate()
        .map(|(idx, slot)| {
            let is_sel = selected == Some(idx);
            let sel_col = if is_sel {
                Some(if is_collection {
                    theme::accent()
                } else {
                    style::slot_color(pool, slot)
                })
            } else {
                None
            };
            (
                idx,
                editable_row(pool, slot, idx, is_collection, sel_col, thumbs, k),
            )
        })
        .collect();

    board::board(pieces, 6.0, Message::DragMove)
        .identity(format!("pool-editor-{}", pool.id))
        .across(1)
        .anywhere()
        .radius(12.0)
        .into()
}

fn editable_row<'a>(
    pool: &'a Pool,
    slot: &'a Slot,
    index: usize,
    is_collection: bool,
    selected_color: Option<Color>,
    thumbs: &'a HashMap<String, image::Handle>,
    k: f32,
) -> Element<'a, Message> {
    let slot_col = style::slot_color(pool, slot);
    let hash = slot.hash.as_deref().unwrap_or("");

    let mut r = row![].spacing(10.0).align_y(Alignment::Center).width(Length::Fill);

    // Always reserve the 3px left bar so selecting a row never shifts content horizontally.
    let bar = selected_color.map_or(Color::TRANSPARENT, |c| Color { a: k, ..c });
    r = r.push(
        container(Space::new().width(3.0).height(34.0)).style(move |_| container::Style {
            background: Some(Background::Color(bar)),
            border: Border { radius: 2.0.into(), ..Default::default() },
            ..Default::default()
        }),
    );

    if !is_collection {
        r = r.push(
            container(
                text(style::slot_badge_label(pool, index))
                    .font(SANS_SEMI)
                    .size(12.0)
                    .color(Color { a: k, ..slot_col }),
            )
            .width(46.0)
            .padding(Padding::from([5, 6]))
            .center_x(46.0)
            .style(style::slot_badge_style(slot_col, k)),
        );
    }

    let placeholder = style::surface_2(k);
    let cover: Element<'a, Message> = thumbs
        .get(hash)
        .map(|h| {
            image(h.clone())
                .content_fit(iced::ContentFit::Cover)
                .width(56.0)
                .height(32.0)
                .border_radius(7.0)
                .opacity(k)
                .into()
        })
        .unwrap_or_else(|| {
            container(Space::new().width(56.0).height(32.0))
                .style(move |_| container::Style {
                    background: Some(Background::Color(placeholder)),
                    border: Border { radius: 7.0.into(), ..Default::default() },
                    ..Default::default()
                })
                .into()
        });
    r = r.push(container(cover).clip(true));

    let title_text = if slot.title.is_empty() {
        hash.chars().take(8).collect::<String>()
    } else {
        slot.title.clone()
    };
    let mut title_line = row![
        text(title_text)
            .font(SANS_SEMI)
            .size(13.0)
            .wrapping(text::Wrapping::None)
            .color(ui::faded(theme::live(INK))),
    ]
    .spacing(6.0)
    .align_y(Alignment::End);
    if !slot.version.is_empty() {
        title_line = title_line.push(
            container(
                text(slot.version.clone())
                    .font(SANS)
                    .size(12.0)
                    .wrapping(text::Wrapping::None)
                    .color(ui::faded(theme::live(MUTED))),
            )
            .padding(Padding::ZERO.bottom(ui::baseline_lift(13.0, 12.0))),
        );
    }

    let mut sub_line = row![].spacing(8.0);
    if !slot.artist.is_empty() {
        sub_line = sub_line.push(
            text(slot.artist.clone())
                .font(SANS)
                .size(12.0)
                .wrapping(text::Wrapping::None)
                .color(ui::faded(theme::live(theme::FAINT))),
        );
    }
    if !is_collection && !slot.note.is_empty() {
        sub_line = sub_line.push(
            text(slot.note.clone())
                .font(SANS)
                .size(12.0)
                .wrapping(text::Wrapping::None)
                .color(ui::faded(theme::live(MUTED))),
        );
    }

    r = r.push(
        column![
            container(title_line).width(Length::Fill).clip(true),
            container(sub_line).width(Length::Fill).clip(true),
        ]
        .spacing(1.5)
        .width(Length::Fill),
    );

    if let Some(m) = slot.measure {
        r = r.push(
            container(crate::dossier::star_pill(
                format!("{:.2}", m.stars),
                m.stars as f32,
                11.5,
            ))
            .width(64.0)
            .align_x(iced::alignment::Horizontal::Right),
        );
    }

    button(r)
        .width(Length::Fill)
        .padding(Padding::from([8, 10]))
        .on_press(Message::SelectSlot(index))
        .style(style::row_button_style(k, selected_color))
        .into()
}

fn inspector<'a>(
    state: &'a State,
    pool: &'a Pool,
    words: &'a Words,
    thumbs: &'a HashMap<String, image::Handle>,
    is_collection: bool,
    k: f32,
) -> Element<'a, Message> {
    let inner = match state.editor_panel {
        EditorPanel::Backdrop if !is_collection => backdrop_panel(pool, words, thumbs, k),
        EditorPanel::Share if !is_collection => share_panel(pool, words, k),
        EditorPanel::Slot(idx) if idx < pool.slots.len() => {
            slot_panel(state, pool, idx, words, thumbs, is_collection, k)
        }
        _ => add_panel(state, pool, words, thumbs, is_collection, k),
    };

    container(inner)
        .width(Length::Fill)
        .padding(18.0)
        .style(style::card_style(k, 22.0))
        .into()
}

fn back_pill<'a>(words: &'a Words, k: f32) -> Element<'a, Message> {
    button(
        row![
            glyph(Icon::Left, 13.0, INK),
            text(words.t("pools-back")).font(SANS_SEMI).size(12.0),
        ]
        .spacing(4.0)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([5, 10]))
    .on_press(Message::SetPanel(EditorPanel::Add))
    .style(style::pill_soft(k, 8.0))
    .into()
}

fn add_panel<'a>(
    state: &'a State,
    pool: &'a Pool,
    words: &'a Words,
    thumbs: &'a HashMap<String, image::Handle>,
    is_collection: bool,
    k: f32,
) -> Element<'a, Message> {
    let mut col = column![text(words.t("pools-add-map")).font(SANS_SEMI).size(14.5).color(ui::faded(theme::live(INK)))]
        .spacing(14.0)
        .width(Length::Fill);

    if !is_collection {
        let custom_count = style::custom_category_codes(pool).len();
        let mut label_row = row![
            text(words.t("pools-target-mod"))
                .font(SANS)
                .size(12.0)
                .color(ui::faded(theme::live(theme::FAINT))),
        ]
        .align_y(Alignment::Center);
        if custom_count > 0 {
            label_row = label_row.push(Space::new().width(Length::Fill));
            label_row = label_row.push(
                text(words.with(
                    "pools-custom-count",
                    &[
                        ("n", custom_count.to_string()),
                        ("max", MAX_CUSTOM_CATEGORIES.to_string()),
                    ],
                ))
                .font(SANS)
                .size(12.0)
                .color(ui::faded(theme::live(theme::FAINT))),
            );
        }
        let chips = mod_chips(state, pool, None, k);
        let mut block = column![label_row, chips].spacing(7.0).width(Length::Fill);
        if state.custom_drawer_open {
            block = block.push(custom_drawer(state, words, k));
        }
        col = col.push(block);
    }

    let source_btn = |tab: SourceTab, key: &'static str| {
        let active = state.source_tab == tab;
        let bg = style::surface_2(k);
        let hover_bg = style::surface_1(k);
        let fg = if active {
            ui::faded(theme::live(INK))
        } else {
            ui::faded(theme::live(theme::FAINT))
        };
        let fg_hover = ui::faded(theme::live(INK));
        button(
            text(words.t(key))
                .font(SANS_SEMI)
                .size(if is_collection { 12.0 } else { 11.5 })
                .wrapping(text::Wrapping::None)
                .align_x(Alignment::Center)
                .width(Length::Fill),
        )
        .width(Length::Fill)
        .padding(Padding::from(if is_collection { [6, 8] } else { [6, 4] }))
        .on_press(Message::SourceTab(tab))
        .style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: if active {
                    Some(Background::Color(bg))
                } else if hovered {
                    Some(Background::Color(hover_bg))
                } else {
                    None
                },
                text_color: if active || hovered { fg_hover } else { fg },
                border: Border { radius: 8.0.into(), ..Default::default() },
                ..Default::default()
            }
        })
    };

    let well = style::well_bg(k);
    let mut tabs_row = row![source_btn(SourceTab::Library, "pools-source-library")].spacing(3.0);
    if !is_collection {
        tabs_row = tabs_row.push(source_btn(SourceTab::Kamerton, "pools-source-kamerton"));
    }
    tabs_row = tabs_row
        .push(source_btn(SourceTab::Link, "pools-source-link"))
        .push(source_btn(SourceTab::Collections, "pools-source-collections"));
    let source_tabs = container(tabs_row)
        .padding(4.0)
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(well)),
            border: Border { radius: 11.0.into(), ..Default::default() },
            ..Default::default()
        });
    col = col.push(source_tabs);

    let (plus_label, plus_col) = if is_collection {
        ("+".to_owned(), theme::accent())
    } else if !state.add_category.is_empty() {
        (
            format!("+{}", state.add_category),
            style::color_of_code(pool, &state.add_category),
        )
    } else {
        (
            format!("+{}", state.add_mod.code()),
            style::base_mod_color(state.add_mod),
        )
    };
    let plus_bg = Color {
        a: k,
        ..ui::mix(plus_col, theme::live(theme::GROUND), 0.78)
    };
    let plus_fg = Color { a: k, ..plus_col };

    match state.source_tab {
        SourceTab::Library => {
            let mut search_bar = row![
                text_input(&words.t("pools-source-search"), &state.add_search)
                    .on_input(Message::AddSearch)
                    .size(12.5)
                    .padding(Padding::from([7, 11]))
                    .width(Length::Fill)
                    .style(style::tonal_input(k, 10.0)),
            ]
            .spacing(6.0)
            .align_y(Alignment::Center)
            .width(Length::Fill);
            if state.add_search.trim().is_empty() && state.songs.is_some() {
                search_bar = search_bar.push(
                    button(
                        container(glyph(Icon::Refresh, 13.5, theme::live(MUTED)))
                            .width(32.0)
                            .height(32.0)
                            .center_x(32.0)
                            .center_y(32.0),
                    )
                    .width(32.0)
                    .height(32.0)
                    .padding(0)
                    .on_press(Message::ShuffleLibrary)
                    .style(style::pill_soft(k, 9.0)),
                );
            }
            col = col.push(search_bar);
            let mut results = column![].spacing(6.0).width(Length::Fill);
            match &state.songs {
                None => {
                    results = results.push(
                        container(
                            row![
                                ui::loading(15.0),
                                text(words.t("pools-library-loading"))
                                    .font(SANS)
                                    .size(12.5)
                                    .color(ui::faded(theme::live(theme::FAINT))),
                            ]
                            .spacing(8.0)
                            .align_y(Alignment::Center),
                        )
                        .width(Length::Fill)
                        .padding(Padding::from([24, 8]))
                        .center_x(Length::Fill),
                    );
                }
                Some(songs) if state.library_hits.is_empty() => {
                    results = results.push(
                        container(
                            text(words.t("pools-library-empty"))
                                .font(SANS)
                                .size(12.5)
                                .color(ui::faded(theme::live(theme::FAINT))),
                        )
                        .width(Length::Fill)
                        .padding(Padding::from([24, 8]))
                        .center_x(Length::Fill),
                    );
                    let _ = songs;
                }
                Some(songs) => {
                    for hash in &state.library_hits {
                        let Some(map) = songs.get(hash) else {
                            continue;
                        };
                        let placeholder = style::surface_2(k);
                        let cover: Element<'a, Message> = thumbs
                            .get(hash)
                            .map(|h| {
                                image(h.clone())
                                    .content_fit(iced::ContentFit::Cover)
                                    .width(44.0)
                                    .height(26.0)
                                    .border_radius(5.0)
                                    .opacity(k)
                                    .into()
                            })
                            .unwrap_or_else(|| {
                                container(Space::new().width(44.0).height(26.0))
                                    .style(move |_| container::Style {
                                        background: Some(Background::Color(placeholder)),
                                        border: Border { radius: 5.0.into(), ..Default::default() },
                                        ..Default::default()
                                    })
                                    .into()
                            });
                        let title_row = row![
                            text(map.title.clone())
                                .font(SANS_SEMI)
                                .size(12.0)
                                .wrapping(text::Wrapping::None)
                                .color(ui::faded(theme::live(INK))),
                            text(map.version.clone())
                                .font(SANS)
                                .size(11.5)
                                .wrapping(text::Wrapping::None)
                                .color(ui::faded(theme::live(MUTED))),
                        ]
                        .spacing(6.0)
                        .align_y(Alignment::End);
                        results = results.push(
                            button(
                                row![
                                    container(cover).clip(true),
                                    column![
                                        container(title_row).width(Length::Fill).clip(true),
                                        container(
                                            text(map.artist.clone())
                                                .font(SANS)
                                                .size(12.0)
                                                .wrapping(text::Wrapping::None)
                                                .color(ui::faded(theme::live(theme::FAINT))),
                                        )
                                        .width(Length::Fill)
                                        .clip(true),
                                    ]
                                    .spacing(1.0)
                                    .width(Length::Fill),
                                    container(
                                        text(plus_label.clone())
                                            .font(SANS_SEMI)
                                            .size(11.5)
                                            .color(plus_fg),
                                    )
                                    .padding(Padding::from([3, 8]))
                                    .style(move |_| container::Style {
                                        background: Some(Background::Color(plus_bg)),
                                        border: Border { radius: 7.0.into(), ..Default::default() },
                                        ..Default::default()
                                    }),
                                ]
                                .spacing(8.0)
                                .align_y(Alignment::Center),
                            )
                            .width(Length::Fill)
                            .padding(Padding::from([7, 9]))
                            .on_press(Message::AddFromLibrary(hash.clone()))
                            .style(style::row_button_style(k, None)),
                        );
                    }
                }
            }
            col = col.push(
                scrollable(results)
                    .direction(ui::hidden_bar())
                    .height(Length::Fixed(310.0))
                    .width(Length::Fill),
            );
        }
        SourceTab::Kamerton => {
            let family: &[&str] = match state.add_mod {
                Mod::Nm => &["NM1", "NM2", "NM3", "NM4", "NM5", "NM6"],
                Mod::Hd => &["HD1", "HD2", "HD3"],
                Mod::Hr => &["HR1", "HR2", "HR3"],
                Mod::Dt => &["DT1", "DT2", "DT3"],
                Mod::Fm => &["FM1", "FM2", "FM3"],
                Mod::Tb => &["TB"],
            };
            let active_slot = state
                .kamerton_chosen_slot
                .as_deref()
                .or_else(|| (!state.kamerton_slot.is_empty()).then_some(state.kamerton_slot.as_str()))
                .unwrap_or(family[0]);

            if family.len() > 1 {
                let mod_col = style::base_mod_color(state.add_mod);
                let ground = theme::live(theme::GROUND);
                let mut slot_chips = row![].spacing(5.0).align_y(Alignment::Center);
                for &code in family {
                    let is_active = active_slot == code;
                    let bg = if is_active {
                        Color { a: k, ..ui::mix(mod_col, ground, 0.76) }
                    } else {
                        style::surface_2(k)
                    };
                    let hover_bg = if is_active {
                        Color { a: k, ..ui::mix(mod_col, ground, 0.70) }
                    } else {
                        style::surface_hover(k)
                    };
                    let fg = if is_active {
                        Color { a: k, ..mod_col }
                    } else {
                        ui::faded(theme::live(MUTED))
                    };
                    let fg_hover = if is_active {
                        Color { a: k, ..mod_col }
                    } else {
                        ui::faded(theme::live(INK))
                    };
                    slot_chips = slot_chips.push(
                        button(text(code).font(SANS_SEMI).size(11.5))
                            .padding(Padding::from([4, 8]))
                            .on_press(Message::SetKamertonSlot(code.to_owned()))
                            .style(move |_, status| {
                                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                                button::Style {
                                    background: Some(Background::Color(if hovered { hover_bg } else { bg })),
                                    text_color: if hovered { fg_hover } else { fg },
                                    border: Border { radius: 7.0.into(), ..Default::default() },
                                    ..Default::default()
                                }
                            }),
                    );
                }
                col = col.push(slot_chips.wrap());
            }

            let mut head = row![
                text(words.with("pools-kamerton-for", &[("slot", active_slot.to_owned())]))
                    .font(SANS_SEMI)
                    .size(12.0)
                    .wrapping(text::Wrapping::None)
                    .color(ui::faded(theme::live(MUTED))),
            ]
            .spacing(8.0)
            .align_y(Alignment::Center)
            .width(Length::Fill);
            if let Some(sr) = state.kamerton_target_sr {
                head = head.push(crate::dossier::star_pill(words.decimal(sr, 2), sr as f32, 11.0));
            }
            head = head.push(Space::new().width(Length::Fill)).push(
                button(
                    row![
                        glyph(Icon::Refresh, 12.0, theme::live(MUTED)),
                        text(words.t("pools-kamerton-more"))
                            .font(SANS_SEMI)
                            .size(11.5)
                            .color(ui::faded(theme::live(INK))),
                    ]
                    .spacing(5.0)
                    .align_y(Alignment::Center),
                )
                .padding(Padding::from([5, 10]))
                .on_press_maybe((!state.kamerton_busy).then_some(Message::FetchKamerton))
                .style(style::pill_soft(k, 8.0)),
            );
            col = col.push(head);

            let mut results = column![].spacing(6.0).width(Length::Fill);
            if state.kamerton_busy && state.kamerton_picks.is_empty() {
                results = results.push(
                    container(
                        row![
                            ui::loading(15.0),
                            text(words.t("pools-kamerton-loading"))
                                .font(SANS)
                                .size(12.5)
                                .color(ui::faded(theme::live(theme::FAINT))),
                        ]
                        .spacing(8.0)
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding(Padding::from([28, 8]))
                    .center_x(Length::Fill),
                );
            } else if let Some(err) = &state.kamerton_error {
                results = results.push(
                    container(
                        text(err.clone())
                            .font(SANS)
                            .size(12.0)
                            .color(ui::faded(theme::live(MUTED))),
                    )
                    .width(Length::Fill)
                    .padding(Padding::from([24, 8]))
                    .center_x(Length::Fill),
                );
            } else if state.kamerton_picks.is_empty() {
                results = results.push(
                    container(
                        text(words.t("pools-kamerton-empty"))
                            .font(SANS)
                            .size(12.5)
                            .color(ui::faded(theme::live(theme::FAINT))),
                    )
                    .width(Length::Fill)
                    .padding(Padding::from([24, 8]))
                    .center_x(Length::Fill),
                );
            } else {
                for (idx, pick) in state.kamerton_picks.iter().enumerate() {
                    let placeholder = style::surface_2(k);
                    let cover: Element<'a, Message> = thumbs
                        .get(&pick.md5)
                        .map(|h| {
                            image(h.clone())
                                .content_fit(iced::ContentFit::Cover)
                                .width(44.0)
                                .height(26.0)
                                .border_radius(5.0)
                                .opacity(k)
                                .into()
                        })
                        .unwrap_or_else(|| {
                            container(Space::new().width(44.0).height(26.0))
                                .style(move |_| container::Style {
                                    background: Some(Background::Color(placeholder)),
                                    border: Border { radius: 5.0.into(), ..Default::default() },
                                    ..Default::default()
                                })
                                .into()
                        });
                    let (primary_title, diff_label) = if !pick.title.is_empty() {
                        (pick.title.clone(), pick.version.clone())
                    } else if !pick.version.is_empty() {
                        (pick.version.clone(), String::new())
                    } else {
                        (format!("#{}", pick.id), String::new())
                    };
                    let mut title_row = row![
                        text(primary_title)
                            .font(SANS_SEMI)
                            .size(12.0)
                            .wrapping(text::Wrapping::None)
                            .color(ui::faded(theme::live(INK))),
                    ]
                    .spacing(6.0)
                    .align_y(Alignment::End);
                    if !diff_label.is_empty() {
                        title_row = title_row.push(
                            text(diff_label)
                                .font(SANS)
                                .size(11.5)
                                .wrapping(text::Wrapping::None)
                                .color(ui::faded(theme::live(MUTED))),
                        );
                    }
                    let sub_text = if !pick.mapper.is_empty() && !pick.artist.is_empty() {
                        format!("{} ({})", pick.artist, pick.mapper)
                    } else if !pick.artist.is_empty() {
                        pick.artist.clone()
                    } else {
                        pick.mapper.clone()
                    };
                    let mut text_col = column![container(title_row).width(Length::Fill).clip(true)]
                        .spacing(1.0)
                        .width(Length::Fill);
                    let source_tag = match pick.source.as_str() {
                        "mirror" => Some(words.t("pools-kamerton-src-mirror")),
                        "osu" => Some(words.t("pools-kamerton-src-osu")),
                        _ => None,
                    };
                    if !sub_text.is_empty() || source_tag.is_some() {
                        let mut sub_row = row![].spacing(6.0).align_y(Alignment::Center);
                        if !sub_text.is_empty() {
                            sub_row = sub_row.push(
                                text(sub_text)
                                    .font(SANS)
                                    .size(11.5)
                                    .wrapping(text::Wrapping::None)
                                    .color(ui::faded(theme::live(theme::FAINT))),
                            );
                        }
                        if let Some(tag_label) = source_tag {
                            let tag_bg = style::surface_2(k);
                            sub_row = sub_row.push(
                                container(
                                    text(tag_label)
                                        .font(SANS_SEMI)
                                        .size(10.0)
                                        .wrapping(text::Wrapping::None)
                                        .color(ui::faded(theme::live(MUTED))),
                                )
                                .padding(Padding::from([1, 5]))
                                .style(move |_| container::Style {
                                    background: Some(Background::Color(tag_bg)),
                                    border: Border { radius: 5.0.into(), ..Default::default() },
                                    ..Default::default()
                                }),
                            );
                        }
                        text_col = text_col.push(
                            container(sub_row)
                                .width(Length::Fill)
                                .clip(true),
                        );
                    }
                    results = results.push(
                        button(
                            row![
                                container(cover).clip(true),
                                text_col,
                                crate::dossier::star_pill(
                                    words.decimal(pick.stars, 2),
                                    pick.stars as f32,
                                    10.5,
                                ),
                                container(
                                    text(plus_label.clone())
                                        .font(SANS_SEMI)
                                        .size(11.5)
                                        .color(plus_fg),
                                )
                                .padding(Padding::from([3, 7]))
                                .style(move |_| container::Style {
                                    background: Some(Background::Color(plus_bg)),
                                    border: Border { radius: 7.0.into(), ..Default::default() },
                                    ..Default::default()
                                }),
                            ]
                            .spacing(7.0)
                            .align_y(Alignment::Center),
                        )
                        .width(Length::Fill)
                        .padding(Padding::from([7, 9]))
                        .on_press(Message::AddKamertonPick(idx))
                        .style(style::row_button_style(k, None)),
                    );
                }
            }
            col = col.push(
                scrollable(results)
                    .direction(ui::hidden_bar())
                    .height(Length::Fixed(310.0))
                    .width(Length::Fill),
            );
        }
        SourceTab::Link => {
            col = col.push(
                text_input(&words.t("pools-link-placeholder"), &state.link_input)
                    .on_input(Message::LinkInput)
                    .on_submit(Message::LinkSubmit)
                    .size(12.5)
                    .padding(Padding::from([8, 11]))
                    .style(style::tonal_input(k, 10.0)),
            );
            let btn_label = if state.link_busy {
                words.t("pools-link-busy")
            } else if is_collection {
                words.t("pools-link-find")
            } else {
                let code = if !state.add_category.is_empty() {
                    state.add_category.clone()
                } else {
                    state.add_mod.code().to_owned()
                };
                words.with("pools-link-find-in", &[("slot", code)])
            };
            let mut link_content = row![].spacing(7.0).align_y(Alignment::Center);
            if state.link_busy {
                link_content = link_content.push(ui::loading_colored(13.0, Color::from_rgba(1.0, 1.0, 1.0, k)));
            }
            link_content = link_content.push(
                text(btn_label)
                    .font(SANS_SEMI)
                    .size(12.5)
                    .color(Color::from_rgba(1.0, 1.0, 1.0, k)),
            );
            col = col.push(
                button(container(link_content).width(Length::Fill).center_x(Length::Fill))
                    .width(Length::Fill)
                    .padding(Padding::from([9, 14]))
                    .on_press_maybe((!state.link_busy).then_some(Message::LinkSubmit))
                    .style(style::pill_primary(k, 11.0)),
            );
            if let Some(err) = &state.link_error {
                col = col.push(
                    text(words.t(err))
                        .font(SANS)
                        .size(12.0)
                        .color(Color::from_rgba(0.98, 0.50, 0.54, k)),
                );
            }
            if let Some(found) = &state.link_found {
                let mut diffs = column![
                    text(format!("{} - {}", found.artist, found.title))
                        .font(SANS_SEMI)
                        .size(12.5)
                        .color(ui::faded(theme::live(INK))),
                ]
                .spacing(6.0);
                for (i, d) in found.difficulties.iter().enumerate() {
                    diffs = diffs.push(
                        button(
                            row![
                                text(d.version.clone())
                                    .font(SANS_SEMI)
                                    .size(12.0)
                                    .wrapping(text::Wrapping::None)
                                    .color(ui::faded(theme::live(INK))),
                                Space::new().width(Length::Fill),
                                crate::dossier::star_pill(
                                    format!("{:.2}", d.stars),
                                    d.stars as f32,
                                    11.0,
                                ),
                            ]
                            .align_y(Alignment::Center),
                        )
                        .width(Length::Fill)
                        .padding(Padding::from([7, 10]))
                        .on_press(Message::AddDifficulty(i))
                        .style(style::row_button_style(k, None)),
                    );
                }
                col = col.push(diffs);
            }
        }
        SourceTab::Collections => {
            let mut list = column![].spacing(6.0).width(Length::Fill);
            if state.game_collections.is_empty() {
                list = list.push(
                    container(
                        text(words.t("pools-cols-empty-game"))
                            .font(SANS)
                            .size(12.5)
                            .color(ui::faded(theme::live(theme::FAINT))),
                    )
                    .width(Length::Fill)
                    .padding(Padding::from([24, 8]))
                    .center_x(Length::Fill),
                );
            }
            for (idx, gc) in state.game_collections.iter().enumerate() {
                list = list.push(
                    button(
                        row![
                            text(gc.name.clone()).font(SANS_SEMI).size(12.5).color(ui::faded(theme::live(INK))),
                            Space::new().width(Length::Fill),
                            text(style::maps_label(words, gc.hashes.len()))
                                .font(SANS)
                                .size(12.0)
                                .color(ui::faded(theme::live(theme::FAINT))),
                        ]
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding(Padding::from([9, 12]))
                    .on_press(Message::AddFromCollection(idx))
                    .style(style::row_button_style(k, None)),
                );
            }
            col = col.push(list);
        }
    }

    col.into()
}

fn mod_chips<'a>(state: &'a State, pool: &'a Pool, slot_idx: Option<usize>, k: f32) -> Element<'a, Message> {
    let mut wrap = row![].spacing(6.0);
    let custom_codes = style::custom_category_codes(pool);
    let custom_count = custom_codes.len();

    for m in Mod::ALL {
        let active = match slot_idx {
            Some(idx) => pool.slots.get(idx).is_some_and(|s| s.category.is_empty() && s.mods == m),
            None => state.add_category.is_empty() && state.add_mod == m,
        };
        let col = style::base_mod_color(m);
        let ground = theme::live(theme::GROUND);
        let bg = if active {
            Color { a: k, ..ui::mix(col, ground, 0.76) }
        } else {
            style::surface_2(k)
        };
        let hover_bg = if active {
            Color { a: k, ..ui::mix(col, ground, 0.70) }
        } else {
            style::surface_hover(k)
        };
        let fg = if active {
            Color { a: k, ..col }
        } else {
            ui::faded(theme::live(MUTED))
        };
        let fg_hover = if active {
            Color { a: k, ..col }
        } else {
            ui::faded(theme::live(INK))
        };
        let msg = match slot_idx {
            Some(idx) => Message::SlotMod(idx, m, String::new()),
            None => Message::SetAddMod(m, String::new()),
        };
        wrap = wrap.push(
            button(text(m.code()).font(SANS_SEMI).size(12.0))
                .padding(Padding::from([6, 10]))
                .on_press(msg)
                .style(move |_, status| {
                    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                    button::Style {
                        background: Some(Background::Color(if hovered { hover_bg } else { bg })),
                        text_color: if hovered { fg_hover } else { fg },
                        border: Border { radius: 8.0.into(), ..Default::default() },
                        ..Default::default()
                    }
                }),
        );
    }

    for code in custom_codes {
        let active = match slot_idx {
            Some(idx) => pool.slots.get(idx).is_some_and(|s| s.category == code),
            None => state.add_category == code,
        };
        let col = style::color_of_code(pool, &code);
        let ground = theme::live(theme::GROUND);
        let bg = if active {
            Color { a: k, ..ui::mix(col, ground, 0.76) }
        } else {
            style::surface_2(k)
        };
        let fg = if active {
            Color { a: k, ..col }
        } else {
            ui::faded(theme::live(MUTED))
        };
        let close_hover = Color::from_rgba(1.0, 1.0, 1.0, 0.08 * k);
        let select_msg = match slot_idx {
            Some(idx) => Message::SlotMod(idx, Mod::Fm, code.clone()),
            None => Message::SetAddMod(Mod::Fm, code.clone()),
        };
        let chip = row![
            button(text(code.clone()).font(SANS_SEMI).size(12.0).color(fg))
                .padding(Padding::from([6, 4]))
                .on_press(select_msg)
                .style(move |_, _| button::Style {
                    background: None,
                    text_color: fg,
                    ..Default::default()
                }),
            button(glyph(Icon::Close, 10.0, fg))
                .padding(Padding::from([4, 4]))
                .on_press(Message::RemoveCustomCategory(code))
                .style(move |_, status| {
                    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                    button::Style {
                        background: hovered.then_some(Background::Color(close_hover)),
                        border: Border { radius: 5.0.into(), ..Default::default() },
                        ..Default::default()
                    }
                }),
        ]
        .spacing(0.0)
        .align_y(Alignment::Center);

        wrap = wrap.push(
            container(chip)
                .padding(Padding::from([0, 4]))
                .style(move |_| container::Style {
                    background: Some(Background::Color(bg)),
                    border: Border { radius: 8.0.into(), ..Default::default() },
                    ..Default::default()
                }),
        );
    }

    if custom_count < MAX_CUSTOM_CATEGORIES {
        wrap = wrap.push(
            button(text("+").font(SANS_SEMI).size(13.0))
                .padding(Padding::from([5, 11]))
                .on_press(Message::ToggleCustomDrawer)
                .style(style::toggle_pill_style(state.custom_drawer_open, k, 8.0)),
        );
    }

    wrap.wrap().into()
}

fn custom_drawer<'a>(state: &'a State, words: &'a Words, k: f32) -> Element<'a, Message> {
    let preview_code = if state.new_cat_code.is_empty() {
        "SV"
    } else {
        state.new_cat_code.as_str()
    };
    let preview_col = style::rgb_color(state.new_cat_rgb);

    let input_row = row![
        text_input(&words.t("pools-custom-placeholder"), &state.new_cat_code)
            .on_input(Message::NewCatCode)
            .on_submit(Message::AddCustomCategory)
            .size(12.0)
            .padding(Padding::from([6, 10]))
            .width(Length::Fill)
            .style(style::tonal_input(k, 8.0)),
        container(
            text(format!("{preview_code}1"))
                .font(SANS_SEMI)
                .size(12.0)
                .color(Color { a: k, ..preview_col }),
        )
        .padding(Padding::from([6, 10]))
        .style(style::slot_badge_style(preview_col, k)),
        button(
            text(words.t("pools-custom-add"))
                .font(SANS_SEMI)
                .size(12.0)
                .color(Color::from_rgba(1.0, 1.0, 1.0, k)),
        )
        .padding(Padding::from([6, 10]))
        .on_press(Message::AddCustomCategory)
        .style(style::pill_primary(k, 8.0)),
    ]
    .spacing(6.0)
    .align_y(Alignment::Center);

    let is_preset = style::SWATCHES.contains(&state.new_cat_rgb);
    let mut swatches = row![].spacing(8.0).align_y(Alignment::Center);
    for rgb in style::SWATCHES {
        let active = state.new_cat_rgb == rgb;
        let fill = Color { a: k, ..style::rgb_color(rgb) };
        let ring = Color::from_rgba(1.0, 1.0, 1.0, 0.92 * k);
        swatches = swatches.push(
            button(Space::new().width(20.0).height(20.0))
                .padding(0)
                .on_press(Message::PickPresetColor(rgb))
                .style(move |_, _| button::Style {
                    background: Some(Background::Color(fill)),
                    border: Border {
                        color: if active { ring } else { Color::TRANSPARENT },
                        width: if active { 2.0 } else { 0.0 },
                        radius: 999.0.into(),
                    },
                    ..Default::default()
                }),
        );
    }

    swatches = swatches.push(
        button(style::rainbow_chip(22.0, state.new_cat_rgb, state.rainbow_open || !is_preset, !is_preset, k))
            .padding(0)
            .on_press(Message::ToggleRainbowPicker)
            .style(|_, _| button::Style {
                background: None,
                ..Default::default()
            }),
    );

    let mut content = column![input_row, swatches.wrap()].spacing(10.0).width(Length::Fill);

    if state.rainbow_open {
        let hex_dot_col = Color { a: k, ..style::rgb_color(state.new_cat_rgb) };
        let picker_bg = style::drawer_inner_bg(k);
        let picker = container(
            column![
                style::color_field(state.custom_hue, state.custom_sat, state.custom_val, k, Message::PickColorField),
                style::hue_strip(state.custom_hue, k, Message::PickHue),
                row![
                    container(Space::new().width(20.0).height(20.0)).style(move |_| container::Style {
                        background: Some(Background::Color(hex_dot_col)),
                        border: Border { radius: 6.0.into(), ..Default::default() },
                        ..Default::default()
                    }),
                    text_input("#5EC2D0", &state.hex_draft)
                        .on_input(Message::HexDraft)
                        .size(12.0)
                        .padding(Padding::from([5, 9]))
                        .width(Length::Fill)
                        .style(style::tonal_input(k, 8.0)),
                ]
                .spacing(8.0)
                .align_y(Alignment::Center),
            ]
            .spacing(8.0)
            .width(Length::Fill),
        )
        .padding(10.0)
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(picker_bg)),
            border: Border { radius: 12.0.into(), ..Default::default() },
            ..Default::default()
        });
        content = content.push(picker);
    }

    let drawer_bg = style::drawer_bg(k);
    container(content)
        .padding(12.0)
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(drawer_bg)),
            border: Border { radius: 14.0.into(), ..Default::default() },
            shadow: crate::dropdown::shadow(),
            ..Default::default()
        })
        .into()
}

fn slot_panel<'a>(
    state: &'a State,
    pool: &'a Pool,
    index: usize,
    words: &'a Words,
    thumbs: &'a HashMap<String, image::Handle>,
    is_collection: bool,
    k: f32,
) -> Element<'a, Message> {
    let slot = &pool.slots[index];
    let heading = if is_collection {
        words.t("pools-col-map-title")
    } else {
        words.with("pools-slot-title", &[("slot", style::slot_badge_label(pool, index))])
    };
    let head = row![
        text(heading).font(SANS_SEMI).size(14.5).color(ui::faded(theme::live(INK))),
        Space::new().width(Length::Fill),
        back_pill(words, k),
    ]
    .align_y(Alignment::Center);

    let hash = slot.hash.as_deref().unwrap_or("");
    let placeholder = style::surface_2(k);
    let cover: Element<'a, Message> = thumbs
        .get(hash)
        .map(|h| {
            image(h.clone())
                .content_fit(iced::ContentFit::Cover)
                .width(64.0)
                .height(36.0)
                .border_radius(8.0)
                .opacity(k)
                .into()
        })
        .unwrap_or_else(|| {
            container(Space::new().width(64.0).height(36.0))
                .style(move |_| container::Style {
                    background: Some(Background::Color(placeholder)),
                    border: Border { radius: 8.0.into(), ..Default::default() },
                    ..Default::default()
                })
                .into()
        });

    let title_text = if slot.title.is_empty() {
        hash.chars().take(8).collect::<String>()
    } else {
        slot.title.clone()
    };
    let mut title_col = column![
        text(title_text)
            .font(SANS_SEMI)
            .size(13.0)
            .wrapping(text::Wrapping::None)
            .color(ui::faded(theme::live(INK))),
    ]
    .spacing(2.0);
    if !slot.version.is_empty() || slot.measure.is_some() {
        let mut meta = row![].spacing(8.0).align_y(Alignment::Center);
        if !slot.version.is_empty() {
            meta = meta.push(
                text(slot.version.clone())
                    .font(SANS)
                    .size(12.0)
                    .wrapping(text::Wrapping::None)
                    .color(ui::faded(theme::live(MUTED))),
            );
        }
        if let Some(m) = slot.measure {
            meta = meta.push(crate::dossier::star_pill(
                format!("{:.2}", m.stars),
                m.stars as f32,
                11.0,
            ));
        }
        title_col = title_col.push(meta);
    }
    let well = style::well_bg(k);
    let preview = container(
        row![
            container(cover).clip(true),
            container(title_col).width(Length::Fill).clip(true),
        ]
        .spacing(10.0)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding(10.0)
    .style(move |_| container::Style {
        background: Some(Background::Color(well)),
        border: Border { radius: 12.0.into(), ..Default::default() },
        ..Default::default()
    });

    let mut col = column![head, preview].spacing(14.0).width(Length::Fill);

    if !is_collection {
        let mut mod_block = column![
            text(words.t("pools-slot-mod")).font(SANS).size(12.0).color(ui::faded(theme::live(theme::FAINT))),
            mod_chips(state, pool, Some(index), k),
        ]
        .spacing(7.0);
        if state.custom_drawer_open {
            mod_block = mod_block.push(custom_drawer(state, words, k));
        }
        col = col.push(mod_block);
        col = col.push(
            column![
                text(words.t("pools-note-label")).font(SANS).size(12.0).color(ui::faded(theme::live(theme::FAINT))),
                text_input(&words.t("pools-note-placeholder"), &slot.note)
                    .on_input(move |val| Message::SlotNote(index, val))
                    .size(12.5)
                    .padding(Padding::from([8, 11]))
                    .style(style::tonal_input(k, 10.0)),
            ]
            .spacing(6.0),
        );
    }

    let remove_key = if is_collection {
        "pools-remove-map"
    } else {
        "pools-remove-slot"
    };
    let foot = row![
        button(glyph(Icon::Up, 13.0, INK))
            .padding(Padding::from([7, 10]))
            .on_press_maybe((index > 0).then_some(Message::MoveSlot(index, -1)))
            .style(style::pill_soft(k, 8.0)),
        button(glyph(Icon::Down, 13.0, INK))
            .padding(Padding::from([7, 10]))
            .on_press_maybe((index + 1 < pool.slots.len()).then_some(Message::MoveSlot(index, 1)))
            .style(style::pill_soft(k, 8.0)),
        Space::new().width(Length::Fill),
        button(text(words.t(remove_key)).font(SANS_SEMI).size(12.0))
            .padding(Padding::from([7, 12]))
            .on_press(Message::RemoveSlot(index))
            .style(style::pill_danger(k, 10.0)),
    ]
    .spacing(6.0)
    .align_y(Alignment::Center);

    col.push(foot).into()
}

fn backdrop_panel<'a>(
    pool: &'a Pool,
    words: &'a Words,
    thumbs: &'a HashMap<String, image::Handle>,
    k: f32,
) -> Element<'a, Message> {
    let head = row![
        text(words.t("pools-menu-backdrop")).font(SANS_SEMI).size(14.5).color(ui::faded(theme::live(INK))),
        Space::new().width(Length::Fill),
        back_pill(words, k),
    ]
    .align_y(Alignment::Center);

    let auto_btn = button(text(words.t("pools-backdrop-auto")).font(SANS_SEMI).size(12.0))
        .padding(Padding::from([7, 12]))
        .on_press(Message::SetBackdropAuto)
        .style(style::toggle_pill_style(pool.backdrop.is_none(), k, 9.0));

    let file_btn = button(text(words.t("pools-backdrop-file")).font(SANS_SEMI).size(12.0))
        .padding(Padding::from([7, 12]))
        .on_press(Message::PickBackdropFile)
        .style(style::pill_soft(k, 9.0));

    let mut tiles = row![].spacing(8.0);
    let accent = Color { a: k, ..theme::accent() };
    let sel_tint = theme::accent_alpha(0.18 * k);
    let hover_ring = Color::from_rgba(1.0, 1.0, 1.0, 0.28 * k);
    let check_bg = Color { a: k, ..theme::control_fill() };
    let check_fg = Color::from_rgba(1.0, 1.0, 1.0, k);
    for hash in pool.slots.iter().filter_map(|s| s.hash.as_deref()).take(9) {
        if let Some(handle) = thumbs.get(hash) {
            let selected = matches!(
                &pool.backdrop,
                Some(b) if matches!(&b.from, crate::pools::BackdropFrom::Map(h) if h == hash)
            );
            let thumb_img = image(handle.clone())
                .content_fit(iced::ContentFit::Cover)
                .width(92.0)
                .height(52.0)
                .border_radius(7.0)
                .opacity(if selected { k } else { 0.78 * k });
            let tile_content: Element<'a, Message> = if selected {
                let badge = container(
                    container(glyph(Icon::Check, 11.0, check_fg))
                        .width(20.0)
                        .height(20.0)
                        .center_x(20.0)
                        .center_y(20.0)
                        .style(move |_| container::Style {
                            background: Some(Background::Color(check_bg)),
                            border: Border {
                                color: Color::from_rgba(0.0, 0.0, 0.0, 0.45 * k),
                                width: 1.0,
                                radius: 999.0.into(),
                            },
                            ..Default::default()
                        }),
                )
                .width(92.0)
                .height(52.0)
                .padding(5.0)
                .align_x(iced::alignment::Horizontal::Right)
                .align_y(iced::alignment::Vertical::Top);
                iced::widget::stack![thumb_img, badge].into()
            } else {
                thumb_img.into()
            };
            tiles = tiles.push(
                button(tile_content)
                    .padding(3.0)
                    .on_press(Message::SetBackdropMap(hash.to_owned()))
                    .style(move |_, status| {
                        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                        button::Style {
                            background: Some(Background::Color(if selected {
                                sel_tint
                            } else {
                                Color::TRANSPARENT
                            })),
                            border: Border {
                                color: if selected {
                                    accent
                                } else if hovered {
                                    hover_ring
                                } else {
                                    Color::TRANSPARENT
                                },
                                width: if selected { 2.5 } else { 1.0 },
                                radius: 10.0.into(),
                            },
                            ..Default::default()
                        }
                    }),
            );
        }
    }

    column![
        head,
        text(words.t("pools-backdrop-note")).font(SANS).size(12.0).color(ui::faded(theme::live(MUTED))),
        row![auto_btn, file_btn].spacing(8.0),
        text(words.t("pools-backdrop-pick")).font(SANS).size(12.0).color(ui::faded(theme::live(theme::FAINT))),
        tiles.wrap(),
    ]
    .spacing(12.0)
    .into()
}

fn share_panel<'a>(pool: &'a Pool, words: &'a Words, k: f32) -> Element<'a, Message> {
    let head = row![
        text(words.t("pools-menu-share")).font(SANS_SEMI).size(14.5).color(ui::faded(theme::live(INK))),
        Space::new().width(Length::Fill),
        back_pill(words, k),
    ]
    .align_y(Alignment::Center);

    let item = |icon: Icon, title_key: &'static str, msg: Message| {
        button(
            row![
                glyph(icon, 15.0, theme::live(MUTED)),
                text(words.t(title_key)).font(SANS_SEMI).size(13.0).color(ui::faded(theme::live(INK))),
            ]
            .spacing(10.0)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding(Padding::from([10, 12]))
        .on_press(msg)
        .style(style::row_button_style(k, None))
    };

    let well = style::well_bg(k);
    let list_preview = style::pool_list_text(pool);

    column![
        head,
        item(Icon::Shapes, "pools-share-png", Message::ExportPng(pool.id.clone())),
        item(Icon::File, "pools-share-file", Message::ExportFile(pool.id.clone())),
        item(Icon::Plus, "pools-add-osu", Message::RequestWriteGame(pool.id.clone())),
        container(
            column![
                row![
                    text(words.t("pools-share-list")).font(SANS_SEMI).size(12.0).color(ui::faded(theme::live(INK))),
                    Space::new().width(Length::Fill),
                    button(
                        row![
                            glyph(Icon::Copy, 12.0, theme::live(MUTED)),
                            text(words.t("pools-share-copy")).font(SANS_SEMI).size(12.0),
                        ]
                        .spacing(5.0)
                        .align_y(Alignment::Center),
                    )
                    .padding(Padding::from([4, 10]))
                    .on_press(Message::CopyList(pool.id.clone()))
                    .style(style::pill_soft(k, 7.0)),
                ]
                .align_y(Alignment::Center),
                text(if list_preview.is_empty() { words.t("pools-no-maps") } else { list_preview })
                    .font(SANS)
                    .size(12.0)
                    .color(ui::faded(theme::live(MUTED))),
            ]
            .spacing(8.0),
        )
        .width(Length::Fill)
        .padding(12.0)
        .style(move |_| container::Style {
            background: Some(Background::Color(well)),
            border: Border { radius: 12.0.into(), ..Default::default() },
            ..Default::default()
        }),
    ]
    .spacing(10.0)
    .into()
}
