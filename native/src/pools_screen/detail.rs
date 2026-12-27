use std::collections::HashMap;

use crate::button::{self, button};
use iced::widget::{column, container, image, row, text, Space};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

use super::{hero_wall, shelf, style, Authors, Message, State};
use crate::glyphs::{glyph, Icon};
use crate::lang::Words;
use crate::pools::{Pool, Slot};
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

    let hero = hero_panel(state, pool, words, thumbs, authors, width, is_collection, k);
    let mut page = column![hero].spacing(16.0).width(Length::Fill);

    if is_collection {
        let mut rows = column![].spacing(7.0).width(Length::Fill);
        for (idx, slot) in pool.slots.iter().enumerate() {
            rows = rows.push(map_row(state, pool, slot, idx, true, thumbs, words, k));
        }
        page = page.push(rows);
    } else {
        let avail = (width - 80.0).clamp(280.0, 1320.0);
        let cols: usize = if avail >= 860.0 {
            3
        } else if avail >= 560.0 {
            2
        } else {
            1
        };
        let gap = 10.0_f32;
        let card_w = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).floor();
        let mut grid = column![].spacing(10.0).width(Length::Fill);
        let codes = style::all_category_codes(pool);
        for code in codes {
            let group: Vec<(usize, &Slot)> = pool
                .slots
                .iter()
                .enumerate()
                .filter(|(_, s)| style::slot_category_code(s) == code)
                .collect();
            if group.is_empty() {
                continue;
            }
            for chunk in group.chunks(cols) {
                let mut band = row![].spacing(gap).align_y(Alignment::Center);
                for (idx, slot) in chunk {
                    band = band.push(pool_banner_card(
                        state, pool, slot, *idx, card_w, thumbs, words, k,
                    ));
                }
                grid = grid.push(container(band).width(Length::Fill).center_x(Length::Fill));
            }
        }
        page = page.push(grid);
    }

    style::page_scroll(page)
}

#[allow(clippy::too_many_arguments)]
fn hero_panel<'a>(
    state: &'a State,
    pool: &'a Pool,
    words: &'a Words,
    thumbs: &'a HashMap<String, image::Handle>,
    authors_ctx: Authors<'a>,
    width: f32,
    is_collection: bool,
    k: f32,
) -> Element<'a, Message> {
    let total = pool.slots.len();
    let in_game = pool
        .slots
        .iter()
        .filter_map(|s| s.hash.as_ref())
        .filter(|h| state.songs.as_ref().is_some_and(|m| m.contains_key(*h)))
        .count();
    let missing = total.saturating_sub(in_game);
    let synced = state.is_in_game(pool);
    let dirty = state.dirty_ids.contains(&pool.id);
    let is_remote = pool.id.starts_with("pub-");

    let back_key = if is_collection {
        "pools-back-collections"
    } else {
        "pools-back-pools"
    };
    let back_btn = button(
        row![
            glyph(Icon::Left, 13.0, MUTED),
            text(words.t(back_key)).font(SANS_SEMI).size(12.0),
        ]
        .spacing(5.0)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([6, 10]))
    .on_press(Message::BackToShelf)
    .style(style::pill_quiet(k, 8.0));

    let any_downloading = pool
        .slots
        .iter()
        .filter_map(|s| s.hash.as_deref())
        .any(|h| state.is_downloading(h));
    let is_published = pool.published_revision > 0 || pool.saved.as_ref().is_some_and(|s| !s.code.is_empty());
    let primary_btn = if !is_remote {
        let enabled = total > 0 && !state.publishing;
        let label = if state.publishing {
            "pools-publishing"
        } else if is_published {
            "pools-publish-update"
        } else {
            "pools-publish"
        };
        let fg = if enabled {
            Color::from_rgba(1.0, 1.0, 1.0, k)
        } else {
            ui::faded(theme::live(MUTED))
        };
        let icon_el: Element<'a, Message> = if state.publishing {
            ui::loading_colored(13.0, fg)
        } else {
            glyph(Icon::Globe, 13.5, fg)
        };
        button(
            row![
                icon_el,
                text(words.t(label)).font(SANS_SEMI).size(12.5).color(fg),
            ]
            .spacing(6.0)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([8, 15]))
        .on_press_maybe(enabled.then(|| Message::OpenPublishModal(pool.id.clone())))
        .style(style::toggle_pill_style(enabled, k, 11.0))
    } else if missing > 0 {
        let label = if any_downloading {
            "pools-downloading"
        } else {
            "pools-download-all"
        };
        let fg = if any_downloading {
            ui::faded(theme::live(MUTED))
        } else {
            Color::from_rgba(1.0, 1.0, 1.0, k)
        };
        let icon_el: Element<'a, Message> = if any_downloading {
            ui::loading_colored(13.0, fg)
        } else {
            glyph(Icon::Download, 13.0, Color::WHITE)
        };
        button(
            row![
                icon_el,
                text(words.t(label)).font(SANS_SEMI).size(12.5).color(fg),
            ]
            .spacing(6.0)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([8, 15]))
        .on_press_maybe((!any_downloading).then(|| Message::DownloadAll(pool.id.clone())))
        .style(style::toggle_pill_style(!any_downloading, k, 11.0))
    } else {
        let pub_id = pool.id.strip_prefix("pub-").unwrap_or(&pool.id).to_owned();
        let fg = Color::from_rgba(1.0, 1.0, 1.0, k);
        button(
            row![
                glyph(Icon::Download, 13.5, fg),
                text(words.t("pools-save-btn")).font(SANS_SEMI).size(12.5).color(fg),
            ]
            .spacing(6.0)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([8, 15]))
        .on_press(Message::SavePublication(pub_id))
        .style(style::toggle_pill_style(true, k, 11.0))
    };

    let secondary_btn = if is_remote {
        button(
            row![
                glyph(Icon::Copy, 13.0, theme::live(MUTED)),
                text(words.t("pools-to-draft")).font(SANS_SEMI).size(12.5),
            ]
            .spacing(6.0)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([8, 14]))
        .on_press(Message::ForkPool(pool.id.clone()))
        .style(style::pill_soft(k, 11.0))
    } else {
        let msg = if is_collection {
            Message::OpenCollectionEditor(pool.id.clone())
        } else {
            Message::OpenPoolEditor(pool.id.clone())
        };
        button(
            row![
                glyph(Icon::Sliders, 13.0, theme::live(MUTED)),
                text(words.t("pools-edit")).font(SANS_SEMI).size(12.5),
            ]
            .spacing(6.0)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([8, 14]))
        .on_press(msg)
        .style(style::pill_soft(k, 11.0))
    };

    let menu_key = if is_collection { "col-detail" } else { "pool-detail" };
    let menu_open = state.menu_open.as_deref() == Some(menu_key);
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
    .on_press(Message::ToggleMenu(menu_key.to_owned()))
    .style(style::pill_soft(k, 11.0));
    let withdraw_target = state.server_withdraw_target(pool);
    let more_btn = ui::under_leaning(
        more_anchor,
        menu_open.then(|| {
            detail_menu(
                pool,
                words,
                is_collection,
                missing > 0 && !any_downloading,
                synced,
                dirty,
                state.detail_share_open,
                withdraw_target,
                k,
            )
        }),
        Message::CloseMenu,
        ui::Lean::Right,
        6.0,
    );

    let top_row = row![back_btn, Space::new().width(Length::Fill), primary_btn, secondary_btn, more_btn]
        .spacing(8.0)
        .align_y(Alignment::Center);

    let code = pool
        .saved
        .as_ref()
        .map(|s| s.code.clone())
        .filter(|c| !c.is_empty());

    let mut title_row = row![
        text(pool.name.clone())
            .font(SANS_SEMI)
            .size(30.0)
            .color(ui::faded(theme::live(INK))),
    ]
    .spacing(10.0)
    .align_y(Alignment::Center);

    if let Some(sr_badge) = style::avg_star_badge_in(pool, words, 13.0) {
        title_row = title_row.push(sr_badge);
    }

    if let Some(code) = code.clone() {
        title_row = title_row.push(
            button(
                text(code.clone())
                    .font(theme::MONO_BOLD)
                    .size(12.0)
                    .color(ui::faded(theme::live(INK))),
            )
            .padding(Padding::from([4, 10]))
            .on_press(Message::CopyCode(code))
            .style(style::pill_soft(k, 8.0)),
        );
    }

    let names: Vec<String> = if !pool.authors.is_empty() {
        pool.authors.clone()
    } else if !pool.compiler.is_empty() {
        vec![pool.compiler.clone()]
    } else {
        Vec::new()
    };

    let mut left = column![title_row.wrap()]
        .spacing(10.0)
        .width(Length::Fill);

    let mut meta_bar = row![].spacing(12.0).align_y(Alignment::Center);
    let mut has_meta = false;
    if !names.is_empty() {
        has_meta = true;
        meta_bar = meta_bar.push(authors_ctx.row(
            &names,
            24.0,
            14.5,
            true,
            ui::faded(theme::live(INK)),
            k,
        ));
    }
    if let Some(saved) = pool.saved.as_ref() {
        let is_private = saved.visibility == "private";
        let is_sched = style::is_scheduled_future(saved.publish_at.as_deref());
        if is_private {
            has_meta = true;
            let badge = row![
                glyph(Icon::Lock, 12.0, theme::live(MUTED)),
                text(words.t("pools-vis-private"))
                    .font(SANS_SEMI)
                    .size(11.5)
                    .color(ui::faded(theme::live(MUTED))),
            ]
            .spacing(4.0)
            .align_y(Alignment::Center);
            if !is_remote {
                meta_bar = meta_bar.push(
                    button(badge)
                        .padding(Padding::from([3, 8]))
                        .on_press(Message::OpenPublishModal(pool.id.clone()))
                        .style(style::pill_soft(k, 7.0)),
                );
            } else {
                meta_bar = meta_bar.push(badge);
            }
        }
        if is_sched {
            if let Some(iso) = saved.publish_at.as_deref() {
                has_meta = true;
                let when = style::format_schedule_local(iso, words);
                let badge = row![
                    glyph(Icon::Clock, 12.0, theme::accent()),
                    text(words.with("pools-sched-badge", &[("when", when)]))
                        .font(SANS_SEMI)
                        .size(11.5)
                        .color(ui::faded(theme::live(INK))),
                ]
                .spacing(5.0)
                .align_y(Alignment::Center);
                if !is_remote {
                    meta_bar = meta_bar.push(
                        button(badge)
                            .padding(Padding::from([3, 9]))
                            .on_press(Message::OpenPublishModal(pool.id.clone()))
                            .style(style::pill_soft(k, 7.0)),
                    );
                } else {
                    meta_bar = meta_bar.push(badge);
                }
            }
        }
    }
    if has_meta {
        left = left.push(meta_bar.wrap());
    }

    if let Some(saved) = pool.saved.as_ref() {
        let cat_name = style::category_label(words, &saved.category);
        if !cat_name.is_empty() || !saved.tags.is_empty() {
            let mut tags_row = row![].spacing(6.0).align_y(Alignment::Center);
            let chip_bg = style::surface_2(k);
            if !cat_name.is_empty() {
                tags_row = tags_row.push(
                    container(
                        text(cat_name)
                            .font(SANS_SEMI)
                            .size(11.5)
                            .color(ui::faded(theme::live(INK))),
                    )
                    .padding(Padding::from([3, 8]))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(chip_bg)),
                        border: Border { radius: 7.0.into(), ..Default::default() },
                        ..Default::default()
                    }),
                );
            }
            for tag in &saved.tags {
                tags_row = tags_row.push(
                    text(format!("#{tag}"))
                        .font(SANS)
                        .size(11.5)
                        .color(ui::faded(theme::live(MUTED))),
                );
            }
            left = left.push(tags_row.wrap());
        }
    }

    if !is_collection {
        left = left.push(container(shelf::mod_spectrum(pool, 7.0, true, k)).max_width(520.0));
    }

    let _ = width;
    let hashes: Vec<&str> = pool.slots.iter().filter_map(|s| s.hash.as_deref()).collect();
    let fg = container(column![top_row, left].spacing(12.0).width(Length::Fill))
        .width(Length::Fill)
        .padding(Padding::from([20, 24]));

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
            return hero_wall::backdrop_panel(fg, handle, backdrop.dim, 22.0, k);
        }
    }

    hero_wall::panel(fg, &hashes, thumbs, state.hero_elapsed, 22.0, k)
}

#[allow(clippy::too_many_arguments)]
fn detail_menu<'a>(
    pool: &'a Pool,
    words: &'a Words,
    is_collection: bool,
    can_download_all: bool,
    synced: bool,
    dirty: bool,
    share_open: bool,
    withdraw_target: Option<(String, String)>,
    k: f32,
) -> Element<'a, Message> {
    let mut items: Vec<Element<'a, Message>> = Vec::new();
    let is_remote = pool.id.starts_with("pub-");
    if share_open && !is_collection {
        let head = row![
            button(
                row![
                    glyph(Icon::Left, 12.5, MUTED),
                    text(words.t("pools-back")).font(SANS_SEMI).size(12.5),
                ]
                .spacing(5.0)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([5, 9]))
            .on_press(Message::ToggleDetailShare(false))
            .style(style::pill_quiet(k, 8.0)),
            Space::new().width(Length::Fill),
        ]
        .align_y(Alignment::Center)
        .width(Length::Fill);
        items.push(head.into());
        items.push(style::popover_divider(k));
        if let Some(code) = pool.saved.as_ref().map(|s| s.code.clone()).filter(|c| !c.is_empty()) {
            items.push(style::popover_action(
                Icon::Copy,
                words.t("pools-share-code"),
                Some(code.clone()),
                false,
                Message::CopyCode(code),
                k,
            ));
        }
        items.push(style::popover_action(
            Icon::Shapes,
            words.t("pools-share-png"),
            None,
            false,
            Message::ExportPng(pool.id.clone()),
            k,
        ));
        items.push(style::popover_action(
            Icon::File,
            words.t("pools-share-file"),
            None,
            false,
            Message::ExportFile(pool.id.clone()),
            k,
        ));
        items.push(style::popover_action(
            Icon::News,
            words.t("pools-share-list"),
            None,
            false,
            Message::CopyList(pool.id.clone()),
            k,
        ));
        return style::popover_pane(items, 268.0, k);
    }

    if !is_remote && can_download_all {
        items.push(style::popover_action(
            Icon::Download,
            words.t("pools-download-all"),
            None,
            false,
            Message::DownloadAll(pool.id.clone()),
            k,
        ));
    }
    if !pool.slots.is_empty() {
        let osu_label = if synced && dirty {
            "pools-update-osu"
        } else if synced {
            "pools-write-again"
        } else {
            "pools-add-osu"
        };
        items.push(style::popover_action(
            Icon::Plus,
            words.t(osu_label),
            None,
            false,
            Message::RequestWriteGame(pool.id.clone()),
            k,
        ));
    }
    if is_collection {
        items.push(style::popover_action(
            Icon::Pool,
            words.t("pools-menu-pool-from-col"),
            None,
            false,
            Message::PoolFromCollection(pool.id.clone()),
            k,
        ));
        if synced {
            items.push(style::popover_divider(k));
            items.push(style::popover_action(
                Icon::Trash,
                words.t("pools-remove-osu"),
                None,
                true,
                Message::RequestRemoveGame(pool.id.clone()),
                k,
            ));
        }
    } else {
        items.push(style::popover_action(
            Icon::External,
            words.t("pools-menu-share"),
            None,
            false,
            Message::ToggleDetailShare(true),
            k,
        ));
        items.push(style::popover_action(
            Icon::Copy,
            words.t("pools-menu-copy-pool"),
            None,
            false,
            Message::ForkPool(pool.id.clone()),
            k,
        ));
    }
    if withdraw_target.is_some() || !is_remote {
        items.push(style::popover_divider(k));
        if let Some((kind, key)) = withdraw_target {
            items.push(style::popover_action(
                Icon::Trash,
                words.t("pools-delete-server"),
                None,
                true,
                Message::AskWithdrawServer {
                    id: pool.id.clone(),
                    kind,
                    key,
                    is_collection,
                },
                k,
            ));
        }
        if !is_remote {
            let (del_key, del_msg) = if is_collection {
                ("pools-menu-delete-col", Message::AskDeleteCollection(pool.id.clone()))
            } else {
                ("pools-menu-delete-pool", Message::AskDeletePool(pool.id.clone()))
            };
            items.push(style::popover_action(
                Icon::Trash,
                words.t(del_key),
                None,
                true,
                del_msg,
                k,
            ));
        }
    }

    style::popover_pane(items, 226.0, k)
}

#[allow(clippy::too_many_arguments)]
fn pool_banner_card<'a>(
    state: &'a State,
    pool: &'a Pool,
    slot: &'a Slot,
    index: usize,
    card_w: f32,
    thumbs: &'a HashMap<String, image::Handle>,
    words: &'a Words,
    k: f32,
) -> Element<'a, Message> {
    let col = style::slot_color(pool, slot);
    let hash = slot.hash.as_deref().unwrap_or("");
    let local = !hash.is_empty() && state.songs.as_ref().is_some_and(|m| m.contains_key(hash));
    let anim = (!hash.is_empty()).then(|| state.downloads.get(hash)).flatten();
    let card_h = 78.0_f32;
    let pad = ui::PICTURE_SAFE / 2.0;
    let outer_r = 9.0_f32;
    let img_pad = 2.0_f32;
    let img_r = (outer_r - img_pad).max(0.0);

    let placeholder = style::surface_2(k);
    let bg_img: Element<'a, Message> = thumbs
        .get(hash)
        .map(|h| {
            container(
                image(h.clone())
                    .content_fit(iced::ContentFit::Cover)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .border_radius(img_r)
                    .opacity(k),
            )
            .padding(img_pad)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
        })
        .unwrap_or_else(|| {
            container(Space::new().width(Length::Fill).height(Length::Fill))
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(placeholder)),
                    border: Border { radius: outer_r.into(), ..Default::default() },
                    ..Default::default()
                })
                .into()
        });

    let veil_base = theme::palette().ground_veil;
    let scrim_grad = iced::gradient::Linear::new(iced::Radians(std::f32::consts::FRAC_PI_2))
        .add_stop(0.0, Color { a: 0.94 * k, ..veil_base })
        .add_stop(0.58, Color { a: 0.80 * k, ..veil_base })
        .add_stop(1.0, Color { a: 0.86 * k, ..veil_base });
    let scrim = container(Space::new().width(Length::Fill).height(Length::Fill))
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Gradient(iced::Gradient::Linear(scrim_grad))),
            border: Border {
                color: Color { a: k, ..veil_base },
                width: 1.5,
                radius: outer_r.into(),
            },
            ..Default::default()
        });

    let title_text = if !slot.title.is_empty() {
        slot.title.clone()
    } else {
        hash.chars().take(8).collect()
    };

    let mut title_line = row![
        text(title_text)
            .font(SANS_SEMI)
            .size(13.5)
            .wrapping(text::Wrapping::None)
            .color(Color::from_rgba(1.0, 1.0, 1.0, 0.96 * k)),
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
                    .color(Color::from_rgba(0.86, 0.82, 0.84, 0.82 * k)),
            )
            .padding(Padding::ZERO.bottom(ui::baseline_lift(13.5, 12.0))),
        );
    }

    let mut meta_line = row![].spacing(8.0).align_y(Alignment::Center);
    if let Some(mapper) = state.mappers.get(hash).filter(|m| !m.name.is_empty()) {
        let avatar: Element<'a, Message> = match &mapper.face {
            Some(face) => image(crate::crops::circle(face))
                .content_fit(iced::ContentFit::Cover)
                .width(16.0)
                .height(16.0)
                .opacity(k)
                .into(),
            None => crate::duels_screen::person(&mapper.name, 16.0),
        };
        meta_line = meta_line.push(
            row![
                avatar,
                text(mapper.name.clone())
                    .font(SANS_SEMI)
                    .size(11.5)
                    .wrapping(text::Wrapping::None)
                    .color(Color::from_rgba(1.0, 1.0, 1.0, 0.90 * k)),
            ]
            .spacing(5.0)
            .align_y(Alignment::Center),
        );
    }
    if let Some(m) = slot.measure {
        meta_line = meta_line.push(ui::primitives::star_pill(words, m.stars as f32, 10.0));
    }

    let _ = words;
    let mut left_text = column![
        container(title_line)
            .width(Length::Fill)
            .height(20.0)
            .align_y(iced::alignment::Vertical::Center)
            .clip(true),
    ]
    .spacing(3.0)
    .width(Length::Fill);
    if !slot.artist.is_empty() {
        left_text = left_text.push(
            container(
                text(slot.artist.clone())
                    .font(SANS)
                    .size(11.5)
                    .wrapping(text::Wrapping::None)
                    .color(Color::from_rgba(0.92, 0.89, 0.90, 0.88 * k)),
            )
            .width(Length::Fill)
            .height(16.0)
            .align_y(iced::alignment::Vertical::Center)
            .clip(true),
        );
    }
    left_text = left_text.push(
        container(meta_line)
            .width(Length::Fill)
            .height(20.0)
            .align_y(iced::alignment::Vertical::Center)
            .clip(true),
    );

    let mut right = row![].spacing(7.0).align_y(Alignment::Center);
    if let Some(anim) = anim {
        let now = std::time::Instant::now();
        let alpha = anim.fade_alpha(now);
        right = right.push(style::download_progress_box(
            anim.shown,
            alpha,
            anim.finished.is_some(),
            anim.pulse(now),
            now.saturating_duration_since(anim.started).as_secs_f32(),
            k,
        ));
    } else if !local && !hash.is_empty() {
        let dl_bg = Color {
            a: k,
            ..ui::mix(theme::control_fill(), theme::live(theme::GROUND), 0.48)
        };
        let dl_hover = Color { a: k, ..theme::control_fill() };
        right = right.push(
            button(
                container(glyph(Icon::Download, 14.0, Color::WHITE))
                    .width(32.0)
                    .height(32.0)
                    .center_x(32.0)
                    .center_y(32.0),
            )
            .width(32.0)
            .height(32.0)
            .padding(0)
            .on_press(Message::DownloadMap(hash.to_owned()))
            .style(move |_, status| {
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    background: Some(Background::Color(if hovered { dl_hover } else { dl_bg })),
                    border: Border { radius: 8.0.into(), ..Default::default() },
                    ..Default::default()
                }
            }),
        );
    }
    right = right.push(style::slot_emblem(style::slot_badge_label(pool, index), col, k));

    let content = container(
        row![left_text, right]
            .spacing(10.0)
            .align_y(Alignment::Center)
            .width(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(Padding { top: 6.0, right: 9.0, bottom: 6.0, left: 12.0 })
    .align_y(iced::alignment::Vertical::Center);

    let card = container(iced::widget::stack![bg_img, scrim, content])
        .width(Length::Fill)
        .height(Length::Fill)
        .clip(true)
        .style(move |_| container::Style {
            border: Border { radius: outer_r.into(), ..Default::default() },
            ..Default::default()
        });
    container(ui::hover(card, ui::Glow::row(outer_r)))
        .width(card_w)
        .height(card_h)
        .padding(pad)
        .into()
}

#[allow(clippy::too_many_arguments)]
pub fn map_row<'a>(
    state: &'a State,
    pool: &'a Pool,
    slot: &'a Slot,
    index: usize,
    is_collection: bool,
    thumbs: &'a HashMap<String, image::Handle>,
    words: &'a Words,
    k: f32,
) -> Element<'a, Message> {
    let col = style::slot_color(pool, slot);
    let hash = slot.hash.as_deref().unwrap_or("");
    let local = !hash.is_empty() && state.songs.as_ref().is_some_and(|m| m.contains_key(hash));
    let anim = (!hash.is_empty()).then(|| state.downloads.get(hash)).flatten();

    let mut r = row![].spacing(10.0).align_y(Alignment::Center).width(Length::Fill);
    if !is_collection {
        r = r.push(
            container(
                text(style::slot_badge_label(pool, index))
                    .font(SANS_SEMI)
                    .size(12.0)
                    .color(Color { a: k, ..col }),
            )
            .width(48.0)
            .padding(Padding::from([5, 6]))
            .center_x(48.0)
            .style(style::slot_badge_style(col, k)),
        );
    }

    let placeholder = style::surface_2(k);
    let cover: Element<'a, Message> = thumbs
        .get(hash)
        .map(|h| {
            image(h.clone())
                .content_fit(iced::ContentFit::Cover)
                .width(64.0)
                .height(36.0)
                .border_radius(7.0)
                .opacity(k)
                .into()
        })
        .unwrap_or_else(|| {
            container(Space::new().width(64.0).height(36.0))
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
            .size(13.5)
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
            .padding(Padding::ZERO.bottom(ui::baseline_lift(13.5, 12.0))),
        );
    }

    let mut sub_line = row![].spacing(10.0);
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
        .spacing(2.0)
        .width(Length::Fill),
    );

    if let Some(m) = slot.measure {
        r = r.push(
            container(
                text(style::format_duration(m.length_ms))
                    .font(theme::MONO)
                    .size(12.0)
                    .wrapping(text::Wrapping::None)
                    .color(ui::faded(theme::live(theme::FAINT))),
            )
            .width(42.0)
            .align_x(iced::alignment::Horizontal::Right),
        );
        r = r.push(
            container(ui::primitives::star_pill(words, m.stars as f32, 12.0))
                .width(68.0)
                .align_x(iced::alignment::Horizontal::Right),
        );
    }

    if let Some(anim) = anim {
        let now = std::time::Instant::now();
        let alpha = anim.fade_alpha(now);
        r = r.push(style::download_progress_box(
            anim.shown,
            alpha,
            anim.finished.is_some(),
            anim.pulse(now),
            now.saturating_duration_since(anim.started).as_secs_f32(),
            k,
        ));
    } else if !local && !hash.is_empty() {
        let dl_bg = Color {
            a: k,
            ..ui::mix(theme::control_fill(), theme::live(theme::GROUND), 0.48)
        };
        let dl_hover = Color { a: k, ..theme::control_fill() };
        let dl_btn = button(
            container(glyph(Icon::Download, 14.0, Color::WHITE))
                .width(32.0)
                .height(32.0)
                .center_x(32.0)
                .center_y(32.0),
        )
        .width(32.0)
        .height(32.0)
        .padding(0)
        .on_press(Message::DownloadMap(hash.to_owned()))
        .style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: Some(Background::Color(if hovered { dl_hover } else { dl_bg })),
                border: Border { radius: 8.0.into(), ..Default::default() },
                ..Default::default()
            }
        });
        r = r.push(dl_btn);
    }

    let bg = style::surface_1(k);
    let _ = words;
    let card = container(r)
        .width(Length::Fill)
        .padding(Padding::from([8, 12]))
        .style(move |_| container::Style {
            background: Some(Background::Color(bg)),
            border: Border { radius: 12.0.into(), ..Default::default() },
            ..Default::default()
        });
    ui::hover(card, ui::Glow::row(12.0)).into()
}
