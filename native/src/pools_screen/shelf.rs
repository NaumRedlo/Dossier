use std::collections::HashMap;

use crate::button::button;
use iced::widget::{column, container, image, row, text, text_input, Space};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

use super::{style, Authors, CollectionTab, Message, State, Tab};
use crate::glyphs::{glyph, Icon};
use crate::lang::Words;
use crate::pools::{Pool, POOL_CATEGORIES};
use crate::theme::{self, INK, MUTED, SANS, SANS_SEMI};
use crate::ui;

pub fn view<'a>(
    state: &'a State,
    words: &'a Words,
    thumbs: &'a HashMap<String, image::Handle>,
    authors: Authors<'a>,
    width: f32,
) -> Element<'a, Message> {
    let k = ui::fade();
    let top = top_bar(state, words, width, k);

    let body: Element<'a, Message> = match state.tab {
        Tab::Mine => pool_grid(state, words, thumbs, authors, width, false, k),
        Tab::Catalogue => pool_grid(state, words, thumbs, authors, width, true, k),
        Tab::Collections => collections_view(state, words, thumbs, width, k),
    };

    style::page_scroll(column![top, body].spacing(22.0).width(Length::Fill))
}

fn collection_sub_tabs<'a>(state: &'a State, words: &'a Words) -> Element<'a, Message> {
    ui::primitives::segmented_tabs(
        vec![
            (words.t("pools-col-mine"), state.collection_tab == CollectionTab::Mine, Message::CollectionTab(CollectionTab::Mine)),
            (words.t("pools-col-published"), state.collection_tab == CollectionTab::Published, Message::CollectionTab(CollectionTab::Published)),
        ],
        12.0,
        [6, 13],
    )
}

fn empty_state<'a, M: 'a>(icon: Icon, title: String, subtitle: String, _k: f32) -> Element<'a, M> {
    ui::states::empty_notice(icon, title, subtitle, None, 64)
}

fn loading_state<'a, M: 'a>() -> Element<'a, M> {
    ui::states::loading_notice(28.0, 80)
}

fn top_bar<'a>(state: &'a State, words: &'a Words, width: f32, k: f32) -> Element<'a, Message> {
    let tabs = ui::primitives::segmented_tabs(
        vec![
            (words.t("pools-tab-mine"), state.tab == Tab::Mine, Message::Tab(Tab::Mine)),
            (words.t("pools-tab-catalogue"), state.tab == Tab::Catalogue, Message::Tab(Tab::Catalogue)),
            (words.t("pools-tab-collections"), state.tab == Tab::Collections, Message::Tab(Tab::Collections)),
        ],
        12.5,
        [6, 14],
    );

    let mut search_field = text_input(&words.t("pools-search-placeholder"), &state.search)
        .on_input(Message::Search)
        .size(12.5)
        .padding(Padding::from([8, 12]))
        .width(210.0)
        .style(style::tonal_input(k, 11.0));
    if let Some(code) = style::looks_like_pool_code(&state.search) {
        search_field = search_field.on_submit(Message::LookupCode(code));
    }
    let search = search_field;

    let (cta_label, cta_msg) = if state.tab == Tab::Collections {
        (words.t("pools-new-collection"), Message::NewCollection)
    } else {
        (words.t("pools-new-pool"), Message::NewPool)
    };
    let cta = button(
        row![
            glyph(Icon::Plus, 13.0, Color::WHITE),
            text(cta_label).font(SANS_SEMI).size(12.5).color(Color::from_rgba(1.0, 1.0, 1.0, k)),
        ]
        .spacing(6.0)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([8, 14]))
    .on_press(cta_msg)
    .style(style::pill_primary(k, 11.0));

    let mut bar = row![tabs, Space::new().width(Length::Fill)].spacing(10.0).align_y(Alignment::Center).width(Length::Fill);
    if state.tab == Tab::Collections && width >= 980.0 {
        bar = bar.push(collection_sub_tabs(state, words));
        bar = bar.push(Space::new().width(Length::Fill));
    }
    bar.push(search).push(cta).into()
}

fn catalogue_categories_bar<'a>(state: &'a State, words: &'a Words, k: f32) -> Element<'a, Message> {
    let chip = |code: &'static str, label: String| -> Element<'a, Message> {
        let active = state.catalogue_category == code;
        let accent = theme::accent();
        let ground = theme::live(theme::workspace::SURFACE);
        let bg = if active {
            Color { a: 0.96 * k, ..ui::mix(accent, ground, 0.78) }
        } else {
            style::surface_1(k)
        };
        let bg_hover = if active {
            Color { a: 0.98 * k, ..ui::mix(accent, ground, 0.70) }
        } else {
            style::surface_hover(k)
        };
        let fg = if active {
            Color::from_rgba(1.0, 1.0, 1.0, k)
        } else {
            ui::faded(theme::live(MUTED))
        };
        button(text(label).font(SANS_SEMI).size(12.0).color(fg))
            .padding(Padding::from([5, 11]))
            .on_press(Message::CatalogueCategory(code.to_owned()))
            .style(move |_, status| {
                let hovered = matches!(status, crate::button::Status::Hovered | crate::button::Status::Pressed);
                crate::button::Style {
                    background: Some(Background::Color(if hovered { bg_hover } else { bg })),
                    text_color: fg,
                    border: Border { radius: 8.0.into(), ..Default::default() },
                    ..Default::default()
                }
            })
            .into()
    };

    let mut r = row![chip("", words.t("pools-filter-all"))].spacing(6.0);
    for code in POOL_CATEGORIES {
        r = r.push(chip(code, style::category_label(words, code)));
    }
    r.wrap().into()
}

fn code_lookup_banner<'a>(state: &'a State, code: String, words: &'a Words, k: f32) -> Element<'a, Message> {
    let busy = state.code_lookup_busy;
    let label = if busy {
        words.t("pools-code-looking")
    } else {
        words.with("pools-code-find-btn", &[("code", code.clone())])
    };
    let mut col = column![
        button(
            row![
                if busy {
                    ui::loading_colored(14.0, Color::from_rgba(1.0, 1.0, 1.0, k))
                } else {
                    glyph(Icon::Search, 14.0, Color::WHITE)
                },
                text(label).font(SANS_SEMI).size(13.0).color(Color::from_rgba(1.0, 1.0, 1.0, k)),
            ]
            .spacing(8.0)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([9, 16]))
        .on_press_maybe((!busy).then(|| Message::LookupCode(code)))
        .style(style::toggle_pill_style(!busy, k, 10.0)),
    ]
    .spacing(8.0)
    .align_x(Alignment::Center);
    if let Some(err) = &state.code_lookup_error {
        col = col.push(
            text(err.clone())
                .font(SANS)
                .size(12.0)
                .color(Color { a: k, ..theme::DANGER }),
        );
    }
    container(col)
        .width(Length::Fill)
        .padding(Padding::from([48, 16]))
        .center_x(Length::Fill)
        .into()
}

fn pool_grid<'a>(
    state: &'a State,
    words: &'a Words,
    thumbs: &'a HashMap<String, image::Handle>,
    authors: Authors<'a>,
    width: f32,
    catalogue: bool,
    k: f32,
) -> Element<'a, Message> {
    let q = state.search.trim().to_lowercase();
    let cat_filter = if catalogue { state.catalogue_category.as_str() } else { "" };
    let cols = if width >= 1040.0 {
        3
    } else if width >= 660.0 {
        2
    } else {
        1
    };
    let grid_avail = (width - 80.0).clamp(260.0, 1320.0);
    let card_w = ((grid_avail - 16.0 * (cols as f32 - 1.0)) / cols as f32).floor();

    let mut cards: Vec<Element<'a, Message>> = Vec::new();
    if catalogue {
        for pub_item in state
            .publications
            .iter()
            .filter(|p| p.kind == "pool" && p.visibility != "private" && !p.scheduled)
        {
            if !cat_filter.is_empty() && pub_item.category != cat_filter {
                continue;
            }
            let matches_q = q.is_empty()
                || pub_item.name.to_lowercase().contains(&q)
                || pub_item.code.to_lowercase().contains(&q)
                || pub_item.category.to_lowercase().contains(&q)
                || pub_item.tags.iter().any(|t| t.to_lowercase().contains(&q));
            if !matches_q {
                continue;
            }
            if let Some(pool) = state
                .list
                .iter()
                .find(|p| !p.id.starts_with("pub-") && p.saved.as_ref().is_some_and(|s| s.id == pub_item.id))
            {
                cards.push(pool_card(
                    state,
                    pool,
                    &pub_item.code,
                    true,
                    pub_item.mine,
                    &pub_item.id,
                    &pub_item.local_id,
                    &pub_item.category,
                    &pub_item.tags,
                    false,
                    None,
                    card_w,
                    words,
                    thumbs,
                    authors,
                    k,
                ));
            } else if let Some(preview) = state.pub_previews.get(&pub_item.id) {
                cards.push(pub_pool_card(
                    state,
                    preview,
                    pub_item.code.clone(),
                    pub_item.mine,
                    pub_item.id.clone(),
                    pub_item.local_id.clone(),
                    &pub_item.category,
                    &pub_item.tags,
                    card_w,
                    words,
                    thumbs,
                    authors,
                    k,
                ));
            }
        }
    } else {
        for pool in state.list.iter().filter(|p| !p.collection && !p.id.starts_with("pub-")) {
            let saved = pool.saved.as_ref();
            let code = saved.map(|s| s.code.as_str()).unwrap_or("");
            let category = saved.map(|s| s.category.as_str()).unwrap_or("");
            let tags: &[String] = saved.map(|s| s.tags.as_slice()).unwrap_or(&[]);
            let private = saved.is_some_and(|s| s.visibility == "private");
            let sched = saved.and_then(|s| s.publish_at.as_deref()).filter(|iso| style::is_scheduled_future(Some(iso)));
            let matches_q = q.is_empty()
                || pool.name.to_lowercase().contains(&q)
                || code.to_lowercase().contains(&q)
                || category.to_lowercase().contains(&q)
                || tags.iter().any(|t| t.to_lowercase().contains(&q))
                || pool.authors.iter().any(|a| a.to_lowercase().contains(&q));
            if !matches_q {
                continue;
            }
            cards.push(pool_card(
                state,
                pool,
                code,
                false,
                true,
                &pool.id,
                &pool.id,
                category,
                tags,
                private,
                sched,
                card_w,
                words,
                thumbs,
                authors,
                k,
            ));
        }
    }

    let content: Element<'a, Message> = if cards.is_empty() {
        if let Some(code) = style::looks_like_pool_code(&state.search) {
            code_lookup_banner(state, code, words, k)
        } else if catalogue && q.is_empty() && cat_filter.is_empty() {
            if state.catalogue_loading_pools {
                loading_state()
            } else if let Some(why) = &state.catalogue_error_pools {
                ui::states::error_notice(
                    words.t("catalogue-unavailable-now"),
                    why.clone(),
                    words.t("catalogue-retry"),
                    Message::RefreshCatalogue(false),
                    64,
                )
            } else {
                empty_state(
                    Icon::Globe,
                    words.t("pools-empty-catalogue"),
                    words.t("pools-empty-catalogue-sub"),
                    k,
                )
            }
        } else {
            let (icon, title_key, sub_key) = if !q.is_empty() || !cat_filter.is_empty() {
                (Icon::Search, "pools-empty-search", "pools-empty-search-sub")
            } else if catalogue {
                (Icon::Globe, "pools-empty-catalogue", "pools-empty-catalogue-sub")
            } else {
                (Icon::Pool, "pools-empty-mine", "pools-empty-mine-sub")
            };
            empty_state(icon, words.t(title_key), words.t(sub_key), k)
        }
    } else {
        grid_rows(cards, cols, 16.0)
    };

    if catalogue {
        column![catalogue_categories_bar(state, words, k), content]
            .spacing(14.0)
            .width(Length::Fill)
            .into()
    } else {
        content
    }
}

#[allow(clippy::too_many_arguments)]
fn pool_card<'a>(
    state: &'a State,
    pool: &'a Pool,
    code: &str,
    catalogue: bool,
    mine: bool,
    open_id: &str,
    server_key: &str,
    category: &str,
    tags: &'a [String],
    private: bool,
    scheduled_iso: Option<&str>,
    card_w: f32,
    words: &'a Words,
    thumbs: &'a HashMap<String, image::Handle>,
    authors_ctx: Authors<'a>,
    k: f32,
) -> Element<'a, Message> {
    let names: Vec<String> = if !pool.authors.is_empty() {
        pool.authors.clone()
    } else if !pool.compiler.is_empty() {
        vec![pool.compiler.clone()]
    } else {
        Vec::new()
    };

    let custom_bg = pool.backdrop.as_ref().and_then(|b| {
        state.backdrops.get(&pool.id).cloned().or_else(|| match &b.from {
            crate::pools::BackdropFrom::Map(h) => thumbs.get(h).cloned(),
            crate::pools::BackdropFrom::File(_) => None,
        })
    });
    let has_custom_bg = custom_bg.is_some();
    let visual: Element<'a, Message> = if let Some(handle) = custom_bg {
        image(handle)
            .content_fit(iced::ContentFit::Cover)
            .width(Length::Fill)
            .height(Length::Fill)
            .border_radius(iced::border::Radius {
                top_left: 9.0,
                top_right: 9.0,
                bottom_right: 0.0,
                bottom_left: 0.0,
            })
            .opacity(k)
            .into()
    } else {
        mini_mosaic(
            pool.slots.iter().filter_map(|s| s.hash.as_deref()).take(8).collect(),
            thumbs,
            k,
        )
    };

    let ground = theme::live(theme::GROUND);
    let card_solid = style::card_solid_rgb();
    let scrim = iced::gradient::Linear::new(iced::Radians(std::f32::consts::PI))
        .add_stop(0.0, Color { a: (if has_custom_bg { 0.56 } else { 0.42 }) * k, ..ground })
        .add_stop(0.36, Color { a: (if has_custom_bg { 0.46 } else { 0.24 }) * k, ..ground })
        .add_stop(0.66, Color { a: 0.84 * k, ..card_solid })
        .add_stop(0.86, Color { a: 1.0 * k, ..card_solid })
        .add_stop(1.0, Color { a: 1.0 * k, ..card_solid });
    let top_radius = iced::border::Radius {
        top_left: 11.0,
        top_right: 11.0,
        bottom_right: 0.0,
        bottom_left: 0.0,
    };
    let sr_badge = style::avg_star_badge_in(pool, words, 12.5);
    let title_cap = if sr_badge.is_some() {
        (card_w - 36.0 - 82.0).max(80.0)
    } else {
        (card_w - 36.0).max(80.0)
    };
    let mut title_line = row![
        container(
            text(pool.name.clone())
                .font(SANS_SEMI)
                .size(18.5)
                .wrapping(text::Wrapping::None)
                .color(ui::faded(theme::live(INK))),
        )
        .width(Length::Shrink)
        .max_width(title_cap)
        .clip(true),
    ]
    .spacing(8.0)
    .align_y(Alignment::Center)
    .width(Length::Fill);
    if let Some(sr_badge) = sr_badge {
        title_line = title_line.push(sr_badge);
    }
    title_line = title_line.push(Space::new().width(Length::Fill));

    let head = container(
        iced::widget::stack![
            container(container(visual).width(Length::Fill).height(Length::Fill).clip(true))
                .width(Length::Fill)
                .height(128.0)
                .padding(Padding { top: 2.0, right: 2.0, bottom: 6.0, left: 2.0 }),
            container(
                column![
                    Space::new().height(Length::Fill),
                    title_line,
                ]
                .height(Length::Fill),
            )
            .width(Length::Fill)
            .height(128.0)
            .padding(12.0)
            .style(move |_| container::Style {
                background: Some(Background::Gradient(iced::Gradient::Linear(scrim))),
                border: Border {
                    color: Color { a: k, ..card_solid },
                    width: 2.0,
                    radius: top_radius,
                },
                ..Default::default()
            }),
        ],
    )
    .width(Length::Fill)
    .padding(Padding { top: 6.0, right: 6.0, bottom: 0.0, left: 6.0 });

    let mut body = column![].spacing(10.0).padding(14.0);
    if !names.is_empty() {
        body = body.push(
            container(authors_ctx.row(&names, 22.0, 13.5, true, ui::faded(theme::live(INK)), k))
                .width(Length::Fill)
                .clip(true),
        );
    }
    body = body.push(mod_spectrum(pool, 6.0, false, k));
    if let Some(tags_strip) = card_tags_strip(category, tags, words, k) {
        body = body.push(tags_strip);
    }

    let has_left = !code.is_empty() || private || scheduled_iso.is_some();
    let show_delete = !catalogue;
    let show_withdraw = catalogue && mine;
    let has_right = (catalogue && !mine) || show_delete || show_withdraw;
    if has_left || has_right {
        let mut foot = row![].spacing(8.0).align_y(Alignment::Center).width(Length::Fill);
        if !code.is_empty() {
            foot = foot.push(
                text(code.to_owned())
                    .font(theme::MONO_BOLD)
                    .size(11.5)
                    .color(ui::faded(theme::live(MUTED))),
            );
        }
        if private {
            foot = foot.push(glyph(Icon::Lock, 12.0, theme::live(theme::FAINT)));
        }
        if let Some(iso) = scheduled_iso {
            let when = style::format_schedule_local(iso, words);
            foot = foot.push(
                row![
                    glyph(Icon::Clock, 11.5, theme::accent()),
                    text(when).font(SANS).size(11.0).color(ui::faded(theme::live(MUTED))),
                ]
                .spacing(4.0)
                .align_y(Alignment::Center),
            );
        }
        foot = foot.push(Space::new().width(Length::Fill));
        if show_delete {
            foot = foot.push(
                button(
                    row![
                        glyph(Icon::Trash, 12.5, theme::DANGER),
                        text(words.t("pools-confirm-delete")).font(SANS_SEMI).size(12.0),
                    ]
                    .spacing(5.0)
                    .align_y(Alignment::Center),
                )
                .padding(Padding::from([5, 10]))
                .on_press(Message::AskDeletePool(pool.id.clone()))
                .style(style::pill_danger(k, 8.0)),
            );
        } else if show_withdraw {
            let key = if server_key.is_empty() { open_id.to_owned() } else { server_key.to_owned() };
            foot = foot.push(
                button(
                    row![
                        glyph(Icon::Trash, 12.5, theme::DANGER),
                        text(words.t("pools-delete-server")).font(SANS_SEMI).size(12.0),
                    ]
                    .spacing(5.0)
                    .align_y(Alignment::Center),
                )
                .padding(Padding::from([5, 10]))
                .on_press(Message::AskWithdrawServer {
                    id: pool.id.clone(),
                    kind: "pool".to_owned(),
                    key,
                    is_collection: false,
                })
                .style(style::pill_danger(k, 8.0)),
            );
        } else if catalogue && !mine {
            foot = foot.push(
                row![
                    glyph(Icon::Check, 12.0, theme::live(theme::FAINT)),
                    text(words.t("pools-saved-btn"))
                        .font(SANS_SEMI)
                        .size(12.0)
                        .color(ui::faded(theme::live(theme::FAINT))),
                ]
                .spacing(5.0)
                .align_y(Alignment::Center),
            );
        }
        body = body.push(foot);
    }

    let card = button(column![head, body].width(Length::Fill))
        .width(Length::Fill)
        .padding(0)
        .clip(true)
        .on_press(Message::OpenPool(open_id.to_owned()))
        .style(style::card_button_style(k, 16.0));
    ui::hover(card, ui::Glow::card(16.0)).into()
}

#[allow(clippy::too_many_arguments)]
fn pub_pool_card<'a>(
    _state: &'a State,
    pool: &'a Pool,
    code: String,
    mine: bool,
    pub_id: String,
    local_id: String,
    category: &str,
    tags: &'a [String],
    card_w: f32,
    words: &'a Words,
    thumbs: &'a HashMap<String, image::Handle>,
    authors_ctx: Authors<'a>,
    k: f32,
) -> Element<'a, Message> {
    let avg_badge = style::avg_star_badge_in(pool, words, 12.5);
    let names: Vec<String> = if !pool.authors.is_empty() {
        pool.authors.clone()
    } else if !pool.compiler.is_empty() {
        vec![pool.compiler.clone()]
    } else {
        Vec::new()
    };

    let mosaic = mini_mosaic(
        pool.slots.iter().filter_map(|s| s.hash.as_deref()).take(8).collect(),
        thumbs,
        k,
    );
    let ground = theme::live(theme::GROUND);
    let card_solid = style::card_solid_rgb();
    let scrim = iced::gradient::Linear::new(iced::Radians(std::f32::consts::PI))
        .add_stop(0.0, Color { a: 0.42 * k, ..ground })
        .add_stop(0.36, Color { a: 0.24 * k, ..ground })
        .add_stop(0.66, Color { a: 0.84 * k, ..card_solid })
        .add_stop(0.86, Color { a: 1.0 * k, ..card_solid })
        .add_stop(1.0, Color { a: 1.0 * k, ..card_solid });
    let top_radius = iced::border::Radius {
        top_left: 11.0,
        top_right: 11.0,
        bottom_right: 0.0,
        bottom_left: 0.0,
    };
    let title_cap = if avg_badge.is_some() {
        (card_w - 36.0 - 82.0).max(80.0)
    } else {
        (card_w - 36.0).max(80.0)
    };
    let mut title_line = row![
        container(
            text(pool.name.clone())
                .font(SANS_SEMI)
                .size(18.5)
                .wrapping(text::Wrapping::None)
                .color(ui::faded(theme::live(INK))),
        )
        .width(Length::Shrink)
        .max_width(title_cap)
        .clip(true),
    ]
    .spacing(8.0)
    .align_y(Alignment::Center)
    .width(Length::Fill);
    if let Some(sr_badge) = avg_badge {
        title_line = title_line.push(sr_badge);
    }
    title_line = title_line.push(Space::new().width(Length::Fill));

    let head = container(
        iced::widget::stack![
            container(container(mosaic).width(Length::Fill).height(Length::Fill).clip(true))
                .width(Length::Fill)
                .height(128.0)
                .padding(Padding { top: 2.0, right: 2.0, bottom: 6.0, left: 2.0 }),
            container(
                column![
                    Space::new().height(Length::Fill),
                    title_line,
                ]
                .height(Length::Fill),
            )
            .width(Length::Fill)
            .height(128.0)
            .padding(12.0)
            .style(move |_| container::Style {
                background: Some(Background::Gradient(iced::Gradient::Linear(scrim))),
                border: Border {
                    color: Color { a: k, ..card_solid },
                    width: 2.0,
                    radius: top_radius,
                },
                ..Default::default()
            }),
        ],
    )
    .width(Length::Fill)
    .padding(Padding { top: 6.0, right: 6.0, bottom: 0.0, left: 6.0 });

    let mut body = column![].spacing(10.0).padding(14.0);
    if !names.is_empty() {
        body = body.push(
            container(authors_ctx.row(&names, 22.0, 13.5, true, ui::faded(theme::live(INK)), k))
                .width(Length::Fill)
                .clip(true),
        );
    }
    body = body.push(mod_spectrum(pool, 6.0, false, k));
    if let Some(tags_strip) = card_tags_strip(category, tags, words, k) {
        body = body.push(tags_strip);
    }

    let mut foot = row![].spacing(8.0).align_y(Alignment::Center).width(Length::Fill);
    if !code.is_empty() {
        foot = foot.push(
            text(code)
                .font(theme::MONO_BOLD)
                .size(11.5)
                .color(ui::faded(theme::live(MUTED))),
        );
    }
    foot = foot.push(Space::new().width(Length::Fill));
    if mine {
        let key = if local_id.is_empty() { pub_id.clone() } else { local_id };
        foot = foot.push(
            button(
                row![
                    glyph(Icon::Trash, 12.5, theme::DANGER),
                    text(words.t("pools-delete-server")).font(SANS_SEMI).size(12.0),
                ]
                .spacing(5.0)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([5, 10]))
            .on_press(Message::AskWithdrawServer {
                id: format!("pub-{pub_id}"),
                kind: "pool".to_owned(),
                key,
                is_collection: false,
            })
            .style(style::pill_danger(k, 8.0)),
        );
    } else {
        foot = foot.push(
            button(
                row![
                    glyph(Icon::Download, 12.5, theme::live(MUTED)),
                    text(words.t("pools-save-btn")).font(SANS_SEMI).size(12.0),
                ]
                .spacing(5.0)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([5, 10]))
            .on_press(Message::SavePublication(pub_id.clone()))
            .style(style::pill_soft(k, 8.0)),
        );
    }
    body = body.push(foot);

    let card = button(column![head, body].width(Length::Fill))
        .width(Length::Fill)
        .padding(0)
        .clip(true)
        .on_press(Message::OpenPool(pub_id))
        .style(style::card_button_style(k, 16.0));
    ui::hover(card, ui::Glow::card(16.0)).into()
}

fn card_tags_strip<'a, M: 'a>(
    category: &str,
    tags: &[String],
    words: &'a Words,
    k: f32,
) -> Option<Element<'a, M>> {
    let cat = style::category_label(words, category);
    if cat.is_empty() && tags.is_empty() {
        return None;
    }
    let chip_bg = style::surface_2(k);
    let mut r = row![].spacing(6.0).align_y(Alignment::Center);
    if !cat.is_empty() {
        r = r.push(
            container(
                text(cat)
                    .font(SANS_SEMI)
                    .size(11.0)
                    .color(ui::faded(theme::live(INK))),
            )
            .padding(Padding::from([2, 7]))
            .style(move |_| container::Style {
                background: Some(Background::Color(chip_bg)),
                border: Border { radius: 6.0.into(), ..Default::default() },
                ..Default::default()
            }),
        );
    }
    for tag in tags.iter().take(3) {
        r = r.push(
            text(format!("#{tag}"))
                .font(SANS)
                .size(11.0)
                .color(ui::faded(theme::live(theme::FAINT))),
        );
    }
    Some(container(r).width(Length::Fill).clip(true).into())
}

pub fn mod_spectrum<'a, M: 'a>(pool: &Pool, height: f32, on_backdrop: bool, k: f32) -> Element<'a, M> {
    let codes = style::all_category_codes(pool);
    let mut counts: Vec<(String, usize, Color)> = Vec::new();
    for code in codes {
        let count = pool
            .slots
            .iter()
            .filter(|s| style::slot_category_code(s) == code)
            .count();
        if count > 0 {
            counts.push((code.clone(), count, style::color_of_code(pool, &code)));
        }
    }
    if counts.is_empty() {
        let empty = style::surface_2(k);
        return container(Space::new().width(Length::Fill).height(height))
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(empty)),
                border: Border { radius: (height / 2.0).into(), ..Default::default() },
                ..Default::default()
            })
            .into();
    }

    let mut bar = row![].spacing(4.0).width(Length::Fill);
    let mut labels = row![].spacing(if on_backdrop { 6.0 } else { 12.0 });
    let chip_bg = Color::from_rgba(0.04, 0.03, 0.06, 0.72 * k);
    let count_col = if on_backdrop {
        Color::from_rgba(1.0, 1.0, 1.0, 0.94 * k)
    } else {
        ui::faded(theme::live(MUTED))
    };
    for (code, count, col) in counts {
        let fill = Color { a: k, ..col };
        bar = bar.push(
            container(Space::new().width(Length::Fill).height(height))
                .width(Length::FillPortion(count as u16))
                .style(move |_| container::Style {
                    background: Some(Background::Color(fill)),
                    border: Border { radius: (height / 2.0).into(), ..Default::default() },
                    ..Default::default()
                }),
        );
        let pair = row![
            text(code).font(SANS_SEMI).size(12.0).color(fill),
            text(count.to_string())
                .font(SANS_SEMI)
                .size(12.0)
                .color(count_col),
        ]
        .spacing(5.0)
        .align_y(Alignment::Center);
        if on_backdrop {
            labels = labels.push(
                container(pair)
                    .padding(Padding::from([3, 7]))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(chip_bg)),
                        border: Border { radius: 6.0.into(), ..Default::default() },
                        ..Default::default()
                    }),
            );
        } else {
            labels = labels.push(pair);
        }
    }

    let bar_el: Element<'a, M> = if on_backdrop {
        let track_bg = Color::from_rgba(0.04, 0.03, 0.06, 0.58 * k);
        container(bar)
            .width(Length::Fill)
            .padding(2.0)
            .style(move |_| container::Style {
                background: Some(Background::Color(track_bg)),
                border: Border { radius: 999.0.into(), ..Default::default() },
                ..Default::default()
            })
            .into()
    } else {
        bar.into()
    };

    column![bar_el, labels.wrap()].spacing(7.0).width(Length::Fill).into()
}

fn mini_mosaic<'a, M: 'a>(
    hashes: Vec<&str>,
    thumbs: &'a HashMap<String, image::Handle>,
    k: f32,
) -> Element<'a, M> {
    let placeholder = style::surface_2(k);
    let mut top = row![].spacing(2.0).height(Length::Fill);
    let mut bot = row![].spacing(2.0).height(Length::Fill);
    for i in 0..8 {
        let radius = iced::border::Radius {
            top_left: if i == 0 { 9.0 } else { 0.0 },
            top_right: if i == 3 { 9.0 } else { 0.0 },
            bottom_right: 0.0,
            bottom_left: 0.0,
        };
        let cell: Element<'a, M> = hashes
            .get(i)
            .and_then(|h| thumbs.get(*h))
            .map(|handle| {
                image(handle.clone())
                    .content_fit(iced::ContentFit::Cover)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .border_radius(radius)
                    .opacity(k)
                    .into()
            })
            .unwrap_or_else(|| {
                container(Space::new().width(Length::Fill).height(Length::Fill))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(placeholder)),
                        border: Border { radius, ..Default::default() },
                        ..Default::default()
                    })
                    .into()
            });
        if i < 4 {
            top = top.push(container(cell).width(Length::Fill).height(Length::Fill).clip(true));
        } else {
            bot = bot.push(container(cell).width(Length::Fill).height(Length::Fill).clip(true));
        }
    }
    column![top, bot].spacing(2.0).width(Length::Fill).height(Length::Fill).into()
}

fn collections_view<'a>(
    state: &'a State,
    words: &'a Words,
    thumbs: &'a HashMap<String, image::Handle>,
    width: f32,
    k: f32,
) -> Element<'a, Message> {
    let q = state.search.trim().to_lowercase();
    let cols = if width >= 760.0 { 2 } else { 1 };
    let mut cards: Vec<Element<'a, Message>> = Vec::new();

    match state.collection_tab {
        CollectionTab::Mine => {
            for pool in state.list.iter().filter(|p| p.collection && !p.id.starts_with("pub-")) {
                let code = pool.saved.as_ref().map(|s| s.code.as_str()).unwrap_or("");
                if !q.is_empty()
                    && !pool.name.to_lowercase().contains(&q)
                    && !code.to_lowercase().contains(&q)
                {
                    continue;
                }
                let in_game = state.is_in_game(pool);
                let dirty = state.dirty_ids.contains(&pool.id);
                let published = pool.published_revision > 0 || !code.is_empty();
                cards.push(collection_card(
                    pool.name.clone(),
                    pool.slots.len(),
                    pool.slots.iter().filter_map(|s| s.hash.as_deref()).next(),
                    in_game,
                    dirty,
                    published,
                    false,
                    code.to_owned(),
                    Message::OpenCollection(pool.id.clone()),
                    Some(pool.id.clone()),
                    None,
                    words,
                    thumbs,
                    k,
                ));
            }
            for (idx, gc) in state.game_collections.iter().enumerate() {
                if state.list.iter().any(|p| p.collection && p.name == gc.name) {
                    continue;
                }
                if !q.is_empty() && !gc.name.to_lowercase().contains(&q) {
                    continue;
                }
                cards.push(collection_card(
                    gc.name.clone(),
                    gc.hashes.len(),
                    gc.hashes.first().map(String::as_str),
                    true,
                    false,
                    false,
                    false,
                    String::new(),
                    Message::OpenGameCollection(idx),
                    None,
                    None,
                    words,
                    thumbs,
                    k,
                ));
            }
        }
        CollectionTab::Published => {
            for pub_item in state
                .publications
                .iter()
                .filter(|p| p.kind == "collection" && p.visibility != "private" && !p.scheduled)
            {
                if !q.is_empty()
                    && !pub_item.name.to_lowercase().contains(&q)
                    && !pub_item.code.to_lowercase().contains(&q)
                    && !pub_item.category.to_lowercase().contains(&q)
                    && !pub_item.tags.iter().any(|t| t.to_lowercase().contains(&q))
                {
                    continue;
                }
                let count = pub_item
                    .content
                    .get("hashes")
                    .and_then(|v| v.as_array())
                    .map_or(0, Vec::len);
                let first_hash = pub_item
                    .content
                    .get("hashes")
                    .and_then(|v| v.as_array())
                    .and_then(|arr| arr.first())
                    .and_then(|v| v.as_str());
                cards.push(collection_card(
                    pub_item.name.clone(),
                    count,
                    first_hash,
                    false,
                    false,
                    true,
                    pub_item.mine,
                    pub_item.code.clone(),
                    Message::OpenCollection(pub_item.id.clone()),
                    if pub_item.mine {
                        Some(if pub_item.local_id.is_empty() {
                            pub_item.id.clone()
                        } else {
                            pub_item.local_id.clone()
                        })
                    } else {
                        Some(pub_item.id.clone())
                    },
                    pub_item.mine.then(|| format!("pub-{}", pub_item.id)),
                    words,
                    thumbs,
                    k,
                ));
            }
        }
    }

    let grid = if cards.is_empty() {
        if let Some(code) = style::looks_like_pool_code(&state.search) {
            code_lookup_banner(state, code, words, k)
        } else if state.collection_tab == CollectionTab::Published && q.is_empty() {
            if state.catalogue_loading_cols {
                loading_state()
            } else if let Some(why) = &state.catalogue_error_cols {
                ui::states::error_notice(
                    words.t("catalogue-unavailable-now"),
                    why.clone(),
                    words.t("catalogue-retry"),
                    Message::RefreshCatalogue(true),
                    64,
                )
            } else {
                empty_state(
                    Icon::Globe,
                    words.t("pools-empty-cols-pub"),
                    words.t("pools-empty-cols-pub-sub"),
                    k,
                )
            }
        } else {
            let (icon, title_key, sub_key) = if !q.is_empty() {
                (Icon::Search, "pools-empty-search", "pools-empty-search-sub")
            } else {
                (Icon::Pool, "pools-empty-cols", "pools-empty-cols-sub")
            };
            empty_state(icon, words.t(title_key), words.t(sub_key), k)
        }
    } else {
        grid_rows(cards, cols, 16.0)
    };

    if width < 980.0 {
        column![
            container(collection_sub_tabs(state, words))
                .width(Length::Fill)
                .center_x(Length::Fill),
            grid,
        ]
        .spacing(18.0)
        .width(Length::Fill)
        .into()
    } else {
        grid
    }
}

#[allow(clippy::too_many_arguments)]
fn collection_card<'a>(
    name: String,
    count: usize,
    first_hash: Option<&str>,
    in_game: bool,
    dirty: bool,
    published: bool,
    mine_pub: bool,
    code: String,
    on_open: Message,
    action_id: Option<String>,
    withdraw_id: Option<String>,
    words: &'a Words,
    thumbs: &'a HashMap<String, image::Handle>,
    k: f32,
) -> Element<'a, Message> {
    let placeholder = style::surface_2(k);
    let cover: Element<'a, Message> = first_hash
        .and_then(|h| thumbs.get(h))
        .map(|h| {
            image(h.clone())
                .content_fit(iced::ContentFit::Cover)
                .width(76.0)
                .height(54.0)
                .border_radius(11.0)
                .opacity(k)
                .into()
        })
        .unwrap_or_else(|| {
            container(glyph(Icon::Pool, 20.0, theme::FAINT))
                .width(76.0)
                .height(54.0)
                .center_x(76.0)
                .center_y(54.0)
                .style(move |_| container::Style {
                    background: Some(Background::Color(placeholder)),
                    border: Border { radius: 11.0.into(), ..Default::default() },
                    ..Default::default()
                })
                .into()
        });

    let mut badges = row![].spacing(6.0);
    if code.is_empty() {
        if published {
            let bg = style::surface_2(k);
            badges = badges.push(
                container(text(words.t("pools-status-published")).font(SANS).size(12.0).color(ui::faded(theme::live(MUTED))))
                    .padding(Padding::from([2, 8]))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(bg)),
                        border: Border { radius: 999.0.into(), ..Default::default() },
                        ..Default::default()
                    }),
            );
        }
        let (label, bg, fg) = if in_game && dirty {
            (
                words.t("pools-status-dirty"),
                Color::from_rgba(0.906, 0.643, 0.329, 0.14 * k),
                Color { a: k, ..Color::from_rgb8(231, 164, 84) },
            )
        } else if in_game {
            (
                words.t("pools-status-in-game"),
                Color::from_rgba(0.561, 0.753, 0.490, 0.14 * k),
                Color { a: k, ..Color::from_rgb8(143, 192, 125) },
            )
        } else {
            (
                words.t("pools-status-local"),
                style::surface_1(k),
                ui::faded(theme::live(theme::FAINT)),
            )
        };
        badges = badges.push(
            container(text(label).font(SANS).size(12.0).color(fg))
                .padding(Padding::from([2, 8]))
                .style(move |_| container::Style {
                    background: Some(Background::Color(bg)),
                    border: Border { radius: 999.0.into(), ..Default::default() },
                    ..Default::default()
                }),
        );
    }

    let top = row![
        container(cover).clip(true),
        column![
            row![
                container(
                    text(name)
                        .font(SANS_SEMI)
                        .size(17.5)
                        .wrapping(text::Wrapping::None)
                        .color(ui::faded(theme::live(INK))),
                )
                .width(Length::Fill)
                .clip(true),
                badges,
            ]
                .spacing(8.0)
                .align_y(Alignment::Center),
            text(style::maps_label(words, count))
                .font(SANS)
                .size(12.0)
                .color(ui::faded(theme::live(MUTED))),
        ]
        .spacing(5.0)
        .width(Length::Fill),
    ]
    .spacing(12.0)
    .align_y(Alignment::Center);

    let mut foot = row![].align_y(Alignment::Center).spacing(8.0).width(Length::Fill);
    if !code.is_empty() {
        foot = foot.push(
            text(code)
                .font(theme::MONO_BOLD)
                .size(11.5)
                .color(ui::faded(theme::live(MUTED))),
        );
    }
    if mine_pub {
        foot = foot.push(Space::new().width(Length::Fill));
        if let (Some(key), Some(wid)) = (action_id, withdraw_id) {
            foot = foot.push(
                button(
                    row![
                        glyph(Icon::Trash, 12.5, theme::DANGER),
                        text(words.t("pools-delete-server")).font(SANS_SEMI).size(12.0),
                    ]
                    .spacing(5.0)
                    .align_y(Alignment::Center),
                )
                .padding(Padding::from([5, 10]))
                .on_press(Message::AskWithdrawServer {
                    id: wid,
                    kind: "collection".to_owned(),
                    key,
                    is_collection: true,
                })
                .style(style::pill_danger(k, 8.0)),
            );
        } else {
            foot = foot.push(
                text(words.t("pools-your-pub"))
                    .font(SANS)
                    .size(12.0)
                    .color(ui::faded(theme::live(theme::FAINT))),
            );
        }
    } else if published && !in_game {
        if let Some(id) = action_id {
            foot = foot.push(Space::new().width(Length::Fill));
            foot = foot.push(
                button(
                    row![
                        glyph(Icon::Download, 12.5, theme::live(MUTED)),
                        text(words.t("pools-save-btn")).font(SANS_SEMI).size(12.0),
                    ]
                    .spacing(5.0)
                    .align_y(Alignment::Center),
                )
                .padding(Padding::from([6, 12]))
                .on_press(Message::SavePublication(id))
                .style(style::pill_soft(k, 9.0)),
            );
        }
    } else if in_game && !dirty {
        foot = foot
            .push(Space::new().width(Length::Fill))
            .push(
                text(words.t("pools-synced-osu"))
                    .font(SANS_SEMI)
                    .size(12.0)
                    .color(Color { a: k, ..Color::from_rgb8(143, 192, 125) }),
            );
    } else if let Some(id) = action_id {
        let label = if in_game {
            words.t("pools-update-osu")
        } else {
            words.t("pools-add-osu")
        };
        foot = foot
            .push(Space::new().width(Length::Fill))
            .push(
                button(
                    row![
                        glyph(Icon::Plus, 12.5, theme::live(MUTED)),
                        text(label).font(SANS_SEMI).size(12.0),
                    ]
                    .spacing(5.0)
                    .align_y(Alignment::Center),
                )
                .padding(Padding::from([6, 12]))
                .on_press(Message::RequestWriteGame(id))
                .style(style::pill_soft(k, 9.0)),
            );
    }

    let card = button(column![top, foot].spacing(12.0).width(Length::Fill))
        .width(Length::Fill)
        .padding(16.0)
        .on_press(on_open)
        .style(style::card_button_style(k, 16.0));
    ui::hover(card, ui::Glow::card(16.0)).into()
}

fn grid_rows<'a>(items: Vec<Element<'a, Message>>, cols: usize, gap: f32) -> Element<'a, Message> {
    let mut rows = column![].spacing(gap).width(Length::Fill);
    let mut iter = items.into_iter();
    loop {
        let mut r = row![].spacing(gap).width(Length::Fill);
        let mut any = false;
        for _ in 0..cols {
            if let Some(item) = iter.next() {
                any = true;
                r = r.push(container(item).width(Length::Fill));
            } else if any {
                r = r.push(Space::new().width(Length::Fill));
            }
        }
        if !any {
            break;
        }
        rows = rows.push(r);
    }
    rows.into()
}
