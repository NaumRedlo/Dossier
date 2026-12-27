use super::*;
use iced::widget::{column, slider};
use iced::{Border, Color};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Appearance,
    Account,
    Game,
    Replays,
    Skins,
    Sound,
    Render,
    Community,
    Witness,
    Worker,
    Storage,
    About,
    // Legacy board retained for the existing drag-and-drop gallery fixtures.
    All,
}

impl Page {
    const MENU: [(Self, Icon); 13] = [
        (Self::General, Icon::Sliders),
        (Self::Appearance, Icon::Eye),
        (Self::Account, Icon::Person),
        (Self::Game, Icon::Gamepad),
        (Self::Replays, Icon::Play),
        (Self::Skins, Icon::Brush),
        (Self::Sound, Icon::Volume),
        (Self::Render, Icon::Film),
        (Self::Community, Icon::People),
        (Self::Witness, Icon::Link),
        (Self::Worker, Icon::Gear),
        (Self::Storage, Icon::File),
        (Self::About, Icon::Help),
    ];

    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::General => "prefs-general",
            Self::Account => "account",
            Self::Game => "prefs-game",
            Self::Witness => "pref-integrations",
            Self::Appearance => "pref-look",
            Self::Replays => "replays",
            Self::About => "pref-about",
            Self::Skins => "skins",
            Self::Sound => "sound",
            Self::Render => "render-tile",
            Self::Community => "community-tile",
            Self::Worker => "worker",
            Self::Storage => "storage",
            Self::All => "prefs-all",
        }
    }

    #[cfg(test)]
    fn columns(self) -> (&'static [Tile], &'static [Tile]) {
        use Tile::*;
        match self {
            Self::General => (&[Language], &[]),
            Self::Appearance => (&[Look], &[Scene]),
            Self::Replays => (&[Play, Elements], &[]),
            Self::About => (&[Builds], &[]),
            Self::Account => (&[Account, Device], &[ThisDevice]),
            Self::Game => (&[Sources], &[]),
            Self::Witness => (&[Witness], &[Overlay]),
            Self::Skins => (&[Skins], &[]),
            Self::Render => (&[Render], &[]),
            Self::Sound => (&[Sound], &[]),
            Self::Community => (&[Community], &[Receive, Chats]),
            Self::Worker => (&[Worker], &[]),
            Self::Storage => (&[Storage], &[Maps, Videos]),
            Self::All => (&[], &[]),
        }
    }

    pub fn side(self) -> Side {
        match self {
            Self::Account | Self::Community | Self::Worker => Side::Bot,
            _ => Side::App,
        }
    }

    pub fn tag(self) -> &'static str {
        match self {
            Self::General | Self::All => "app",
            Self::Account => "account",
            Self::Game => "game",
            Self::Witness => "witness",
            Self::Appearance => "appearance",
            Self::Replays => "replays",
            Self::About => "about",
            Self::Skins => "skins",
            Self::Render => "render",
            Self::Sound => "sound",
            Self::Community => "community",
            Self::Worker => "worker",
            Self::Storage => "storage",
        }
    }

    pub fn saved(tag: &str) -> Self {
        if tag == "bot" {
            return Self::Account;
        }
        Self::MENU
            .iter()
            .find(|(page, _)| page.tag() == tag)
            .map_or(Self::General, |(page, _)| *page)
    }
}

const INK: Color = theme::INK;
type El<'a> = Element<'a, Message>;

fn red() -> Color {
    theme::accent()
}

fn hot() -> Color {
    theme::accent_hot()
}

fn soft() -> Color {
    theme::mix_color(
        Color::from_rgb8(182, 165, 168),
        Color::from_rgb8(152, 184, 194),
        theme::winter_t(),
    )
}

fn heading_ink() -> Color {
    theme::mix_color(
        Color::from_rgb8(168, 148, 154),
        Color::from_rgb8(142, 180, 194),
        theme::winter_t(),
    )
}

fn item() -> Color {
    theme::mix_color(
        Color::from_rgb8(33, 29, 34),
        Color::from_rgb8(21, 35, 43),
        theme::winter_t(),
    )
}

fn item_hover() -> Color {
    theme::mix_color(
        Color::from_rgb8(50, 44, 51),
        Color::from_rgb8(31, 50, 61),
        theme::winter_t(),
    )
}

fn paper() -> Color {
    theme::mix_color(
        Color::from_rgb8(14, 10, 15),
        Color::from_rgb8(11, 19, 25),
        theme::winter_t(),
    )
}

fn preview_well() -> Color {
    theme::mix_color(
        Color::from_rgb8(14, 14, 18),
        Color::from_rgb8(9, 16, 22),
        theme::winter_t(),
    )
}

fn card_edge() -> Color {
    theme::mix_color(
        Color::from_rgba(1.0, 1.0, 1.0, 0.035),
        Color::from_rgba(0.68, 0.92, 0.97, 0.050),
        theme::winter_t(),
    )
}

fn surface(c: Color, r: f32) -> iced::widget::container::Style {
    iced::widget::container::Style {
        background: Some(c.into()),
        border: Border::default().rounded(r),
        ..Default::default()
    }
}

fn card_surface(r: f32) -> iced::widget::container::Style {
    iced::widget::container::Style {
        background: Some(paper().into()),
        border: Border {
            color: card_edge(),
            width: 1.0,
            radius: r.into(),
        },
        ..Default::default()
    }
}

pub(super) fn label<'a>(s: impl Into<String>, size: f32, ink: Color) -> El<'a> {
    text(s.into())
        .size(size)
        .color(ui::faded(ink))
        .font(theme::SANS_SEMI)
        .wrapping(text::Wrapping::None)
        .into()
}

fn panel_heading<'a>(title: String) -> El<'a> {
    text(title)
        .size(13.5)
        .color(ui::faded(heading_ink()))
        .font(theme::SANS_SEMI)
        .wrapping(text::Wrapping::None)
        .into()
}

fn note<'a>(s: String) -> El<'a> {
    text(s)
        .size(13.0)
        .line_height(1.32)
        .color(ui::faded(soft()))
        .font(theme::SANS)
        .into()
}

fn small_note<'a>(s: String, colour: Color) -> El<'a> {
    text(s)
        .size(13.0)
        .line_height(1.32)
        .color(ui::faded(colour))
        .font(theme::SANS)
        .into()
}

pub(super) fn action<'a>(content: impl Into<El<'a>>, msg: Message) -> El<'a> {
    button(content)
        .padding([8, 14])
        .style(ui::button_faded(|_, status| button::Style {
            background: Some(
                if status == button::Status::Hovered {
                    item_hover()
                } else {
                    item()
                }
                .into(),
            ),
            border: Border::default().rounded(8),
            text_color: INK,
            ..Default::default()
        }))
        .on_press(msg)
        .into()
}

fn accent_action<'a>(text_label: String, msg: Message) -> El<'a> {
    button(label(text_label, 14.5, Color::WHITE))
        .padding([9, 16])
        .style(ui::button_faded(|_, status| button::Style {
            background: Some(
                if status == button::Status::Hovered {
                    theme::control_fill_hover()
                } else {
                    theme::control_fill()
                }
                .into(),
            ),
            border: Border::default().rounded(8),
            text_color: Color::WHITE,
            ..Default::default()
        }))
        .on_press(msg)
        .into()
}

fn chip_button<'a>(words: String, press: Message, danger: bool) -> El<'a> {
    action(label(words, 14.0, if danger { hot() } else { INK }), press)
}

fn option_row<'a>(inside: impl Into<El<'a>>, active: f32, h: f32, msg: Message) -> El<'a> {
    let line_bar = container(Space::new())
        .width(3)
        .height(h - 14.)
        .style(ui::box_faded(move |_| surface(ui::dim(red(), active), 2.)));
    let body = container(inside)
        .padding([0, 8])
        .height(Length::Fill)
        .align_y(iced::Center)
        .width(Length::Fill);
    button(row![Space::new().width(5), line_bar, body].align_y(iced::Center).height(h))
        .width(Length::Fill)
        .padding(0)
        .style(ui::button_faded(move |_, status| button::Style {
            background: Some(
                if active > 0. {
                    theme::accent_alpha(0.14 * active)
                } else if status == button::Status::Hovered {
                    item()
                } else {
                    Color::TRANSPARENT
                }
                .into(),
            ),
            border: Border::default().rounded(8),
            text_color: INK,
            ..Default::default()
        }))
        .on_press(msg)
        .into()
}

fn block<'a>(title: String, rows: Vec<El<'a>>) -> El<'a> {
    block_header(title, None, rows)
}

fn block_header<'a>(title: String, trailing: Option<El<'a>>, rows: Vec<El<'a>>) -> El<'a> {
    let header: El<'a> = match trailing {
        Some(right) => row![panel_heading(title), ui::grow(), right]
            .align_y(iced::Center)
            .spacing(12)
            .into(),
        None => panel_heading(title),
    };
    let mut list = column![header, Space::new().height(6)].spacing(2);
    for r in rows {
        list = list.push(r);
    }
    container(list)
        .padding(Padding {
            left: 24.,
            right: 24.,
            top: 18.,
            bottom: 14.,
        })
        .width(Length::Fill)
        .style(ui::box_faded(|_| card_surface(14.)))
        .into()
}

fn query_hits(g: &Ground<'_>, name: &str, detail: Option<&str>) -> bool {
    let q = g.query.trim().to_lowercase();
    if q.is_empty() {
        return false;
    }
    name.to_lowercase().contains(&q) || detail.is_some_and(|d| d.to_lowercase().contains(&q))
}

fn highlight_title(name: String, matched: bool) -> iced::widget::Text<'static> {
    let color = if matched { hot() } else { INK };
    text(name)
        .size(15)
        .font(theme::SANS_SEMI)
        .color(ui::faded(color))
}

fn setting_inner<'a>(matched: bool, name: String, detail: Option<String>, control: El<'a>) -> El<'a> {
    let mut copy = column![highlight_title(name, matched)]
        .spacing(4)
        .width(Length::Fill);
    if let Some(detail) = detail {
        if !detail.is_empty() {
            copy = copy.push(note(detail));
        }
    }
    let body = container(copy).padding(Padding {
        top: 9.,
        right: 12.,
        bottom: 9.,
        left: 0.,
    });
    let mut row_line = row![Space::new().height(52)];
    if matched {
        row_line = row_line.push(
            container(Space::new())
                .width(3)
                .height(26)
                .style(ui::box_faded(|_| surface(red(), 2.))),
        ).push(Space::new().width(10));
    }
    row_line.push(body)
        .push(control)
        .width(Length::Fill)
        .align_y(iced::Center)
        .into()
}

pub(super) fn setting<'a>(name: String, detail: Option<String>, control: El<'a>) -> El<'a> {
    setting_inner(false, name, detail, control)
}

fn q_setting<'a>(g: &Ground<'a>, name: String, detail: Option<String>, control: El<'a>) -> El<'a> {
    let matched = query_hits(g, &name, detail.as_deref());
    setting_inner(matched, name, detail, control)
}

pub(super) fn switch<'a>(g: &Ground<'a>, id: &str, on: bool, msg: Option<Message>) -> El<'a> {
    ui::setting_switch(mark_at(g, id, on), msg)
}

fn switch_setting<'a>(
    g: &Ground<'a>,
    id: &str,
    name: String,
    detail: Option<String>,
    on: bool,
    msg: Option<Message>,
) -> El<'a> {
    let matched = query_hits(g, &name, detail.as_deref());
    let row = setting_inner(matched, name, detail, switch(g, id, on, None));
    match msg {
        Some(press) => button(row)
            .width(Length::Fill)
            .padding(0)
            .style(theme::bare)
            .on_press(press)
            .into(),
        None => ui::fading(0.55, || row),
    }
}

fn tagged_switch_setting<'a>(
    g: &Ground<'a>,
    id: &str,
    name: String,
    badge: Option<String>,
    detail: Option<String>,
    on: bool,
    msg: Option<Message>,
) -> El<'a> {
    let matched = query_hits(g, &name, detail.as_deref());
    let mut head = row![highlight_title(name, matched)]
        .spacing(8)
        .align_y(iced::Center);
    if let Some(tag) = badge {
        head = head.push(ui::tag(tag));
    }
    let mut copy = column![head].spacing(4).width(Length::Fill);
    if let Some(detail) = detail.filter(|d| !d.is_empty()) {
        copy = copy.push(note(detail));
    }
    let body = container(copy).padding(Padding {
        top: 9.,
        right: 12.,
        bottom: 9.,
        left: 0.,
    });
    let mut row_line = row![Space::new().height(52)];
    if matched {
        row_line = row_line.push(
            container(Space::new())
                .width(3)
                .height(26)
                .style(ui::box_faded(|_| surface(red(), 2.))),
        ).push(Space::new().width(10));
    }
    let row = row_line
        .push(body)
        .push(switch(g, id, on, None))
        .width(Length::Fill)
        .align_y(iced::Center)
        .into();
    match msg {
        Some(press) => button(row)
            .width(Length::Fill)
            .padding(0)
            .style(theme::bare)
            .on_press(press)
            .into(),
        None => ui::fading(0.55, || row),
    }
}

fn grid_switches<'a>(items: Vec<El<'a>>) -> Vec<El<'a>> {
    let mut rows = Vec::new();
    let mut iter = items.into_iter();
    while let Some(left) = iter.next() {
        let right = iter
            .next()
            .unwrap_or_else(|| Space::new().width(Length::Fill).into());
        rows.push(
            row![
                container(left).width(Length::FillPortion(1)),
                container(right).width(Length::FillPortion(1)),
            ]
            .spacing(24)
            .align_y(iced::Center)
            .into(),
        );
    }
    rows
}

fn compact_switch<'a>(g: &Ground<'a>, id: &str, name: String, on: bool, msg: Message) -> El<'a> {
    let matched = query_hits(g, &name, None);
    let inner = row![
        Space::new().height(46),
        text(name)
            .size(14.5)
            .font(theme::SANS_SEMI)
            .color(ui::faded(if matched { hot() } else { INK }))
            .width(Length::Fill),
        switch(g, id, on, None),
    ]
    .spacing(10)
    .align_y(iced::Center)
    .width(Length::Fill);
    button(inner)
        .width(Length::Fill)
        .padding(0)
        .style(theme::bare)
        .on_press(msg)
        .into()
}

pub(super) fn dropdown<'a>(
    g: &Ground<'a>,
    id: &'static str,
    options: Vec<String>,
    index: usize,
    width: f32,
    choose: fn(usize) -> Message,
) -> El<'a> {
    let active = g.menu.filter(|menu| menu.id == id);
    let menu = Menu {
        id,
        selected: index,
        cursor: None,
        count: options.len(),
        choose,
    };
    let anchor = crate::dropdown::field(
        options[index].clone(),
        width,
        active.is_some(),
        Message::Menu(active.is_none().then_some(menu)),
    );
    crate::dropdown::choices(
        anchor,
        options
            .into_iter()
            .enumerate()
            .map(|(i, name)| (name, i == index, choose(i))),
        width,
        active.and_then(|m| m.cursor),
        Message::Menu(None),
        active.is_some(),
    )
}

fn fixed<'a>(s: &'static str) -> El<'a> {
    container(label(s, 14.0, soft()))
        .padding([8, 12])
        .style(ui::box_faded(|_| surface(item(), 8.)))
        .into()
}

fn slider_readout<'a>(value: String, ink: Color, width: f32) -> El<'a> {
    container(
        text(value)
            .size(13.5)
            .color(ui::faded(ink))
            .font(theme::MONO_BOLD)
            .wrapping(text::Wrapping::None),
    )
    .align_right(width)
    .into()
}

fn slider_row_inner<'a>(
    matched: bool,
    name: String,
    detail: Option<String>,
    value: String,
    shown: f32,
    steps: usize,
    on: impl Fn(f32) -> Message + 'a,
) -> El<'a> {
    let bar = slider(0.0..=1.0, shown, on)
        .step(1.0 / steps.max(1) as f32)
        .width(156)
        .height(20)
        .style(ui::slider_style());
    let readout = slider_readout(value, INK, 60.);
    setting_inner(
        matched,
        name,
        detail,
        row![bar, readout].spacing(10).align_y(iced::Center).into(),
    )
}

fn slider_row<'a>(
    name: String,
    detail: Option<String>,
    value: String,
    shown: f32,
    steps: usize,
    on: impl Fn(f32) -> Message + 'a,
) -> El<'a> {
    slider_row_inner(false, name, detail, value, shown, steps, on)
}

fn q_slider<'a>(
    g: &Ground<'a>,
    name: String,
    detail: Option<String>,
    value: String,
    shown: f32,
    steps: usize,
    on: impl Fn(f32) -> Message + 'a,
) -> El<'a> {
    let matched = query_hits(g, &name, detail.as_deref());
    slider_row_inner(matched, name, detail, value, shown, steps, on)
}

pub(super) fn level<'a>(
    name: String,
    value: String,
    shown: f32,
    steps: usize,
    on: impl Fn(f32) -> Message + 'a,
) -> El<'a> {
    slider_row(name, None, value, shown, steps, on)
}

pub(super) fn scale_row<'a>(g: &Ground<'a>) -> El<'a> {
    let w = g.words;
    let s = g.settings;
    let auto = s.ui_scale == 0;
    let scale = g.scale_draft.unwrap_or_else(|| {
        if auto {
            ui::auto_scale()
        } else {
            s.ui_scale
        }
    });
    let shown = crate::settings::scale_fraction(scale);
    let bar: El<'a> = slider(0.0..=1.0, shown, Message::Scale)
        .step(1.0 / (crate::settings::SCALE_MOST - crate::settings::SCALE_LEAST) as f32)
        .width(156)
        .height(20)
        .on_release(Message::ScaleDone)
        .style(ui::slider_style())
        .into();
    let bar = if auto {
        ui::fading(0.45, || bar)
    } else {
        bar
    };
    let readout_text = if auto {
        format!("{} ({scale}%)", w.t("pref-auto"))
    } else {
        format!("{scale}%")
    };
    let title = w.t("scale");
    let detail = Some(w.t("pref-size-note"));
    let matched = query_hits(g, &title, detail.as_deref());
    setting_inner(
        matched,
        title,
        detail,
        row![
            bar,
            slider_readout(readout_text, if auto { soft() } else { INK }, 96.),
        ]
        .spacing(10)
        .align_y(iced::Center)
        .into(),
    )
}

fn general<'a>(g: &Ground<'a>) -> El<'a> {
    let w = g.words;
    let s = g.settings;
    let lang = dropdown(
        g,
        "lang",
        vec!["Русский".into(), "English".into()],
        usize::from(s.lang == Lang::En),
        118.,
        |i| Message::PickLang(if i == 0 { Lang::Ru } else { Lang::En }),
    );
    let start_items = if s.token.is_empty() {
        vec![w.t("replays"), w.t("videos")]
    } else {
        vec![w.t("replays"), w.t("videos"), w.t("community")]
    };
    let start_selected = if s.token.is_empty() {
        usize::from(s.start_page == 1)
    } else {
        s.start_page.min(2) as usize
    };
    let start = dropdown(
        g,
        "start",
        start_items,
        start_selected,
        190.,
        |i| Message::Startup(i as u8),
    );
    let autostart_control: El<'a> = match g.autostart {
        Some(on) => switch(g, "autostart", on, Some(Message::Autostart(!on))),
        None => ui::tip(
            switch(g, "autostart", false, None),
            w.t("pref-autorun-info"),
        ),
    };
    let tray_row: El<'a> = if g.tray {
        switch_setting(
            g,
            "close-to-tray",
            w.t("pref-tray"),
            Some(w.t("pref-tray-note")),
            s.close_to_tray,
            Some(Message::CloseToTray(!s.close_to_tray)),
        )
    } else {
        q_setting(
            g,
            w.t("pref-tray"),
            Some(w.t("pref-tray-note")),
            ui::tip(
                switch(g, "close-to-tray", false, None),
                w.t("pref-autorun-info"),
            ),
        )
    };
    column![
        block(
            w.t("look-tile"),
            vec![
                q_setting(g, w.t("pref-lang"), None, lang),
                switch_setting(
                    g,
                    "auto-scale",
                    w.t("scale-to-monitor"),
                    None,
                    s.ui_scale == 0,
                    Some(Message::AutoScale(s.ui_scale != 0)),
                ),
                scale_row(g),
                q_setting(g, w.t("pref-start"), None, start),
            ],
        ),
        block(
            w.t("pref-behavior"),
            vec![
                q_setting(g, w.t("pref-autorun"), None, autostart_control),
                tray_row,
                switch_setting(
                    g,
                    "pause",
                    w.t("pref-background"),
                    Some(w.t("pref-background-note")),
                    s.pause_unfocused,
                    Some(Message::PauseUnfocused(!s.pause_unfocused)),
                ),
            ],
        ),
    ]
    .spacing(16)
    .into()
}

fn theme_card<'a>(
    title: String,
    subtitle: String,
    selected: bool,
    matched: bool,
    swatch_bg: Color,
    swatch_accent: Color,
    swatch_line: Color,
    msg: Message,
) -> El<'a> {
    let preview = container(
        column![
            container(Space::new().height(4).width(44))
                .style(ui::box_faded(move |_| surface(swatch_accent, 2.))),
            container(Space::new().height(4).width(82))
                .style(ui::box_faded(move |_| surface(swatch_line, 2.))),
        ]
        .spacing(6),
    )
    .padding([10, 12])
    .width(Length::Fill)
    .style(ui::box_faded(move |_| iced::widget::container::Style {
        background: Some(swatch_bg.into()),
        border: Border {
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.08),
            width: 1.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }));
    let mut head = row![
        label(title, 15.0, if matched { hot() } else { INK }),
        ui::grow(),
    ]
    .align_y(iced::Center);
    if selected {
        head = head.push(glyph(Icon::Check, 15., hot()));
    }
    let inside = column![preview, head, note(subtitle)].spacing(8);
    button(inside)
        .padding(12)
        .width(Length::FillPortion(1))
        .style(ui::button_faded(move |_, status| button::Style {
            background: Some(
                if selected {
                    theme::accent_alpha(0.12)
                } else if status == button::Status::Hovered {
                    item_hover()
                } else {
                    item()
                }
                .into(),
            ),
            border: Border {
                color: if selected {
                    red()
                } else {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.06)
                },
                width: if selected { 1.5 } else { 1.0 },
                radius: 10.0.into(),
            },
            text_color: INK,
            ..Default::default()
        }))
        .on_press(msg)
        .into()
}

fn appearance<'a>(g: &Ground<'a>) -> El<'a> {
    let w = g.words;
    let s = g.settings;
    let held = g.subscribed;
    let classic_title = w.t("pref-theme-classic");
    let classic_note = w.t("pref-theme-classic-note");
    let winter_title = w.t("pref-theme-winter");
    let winter_note = w.t("pref-theme-winter-short");
    let theme_picker = container(
        row![
            theme_card(
                classic_title.clone(),
                classic_note.clone(),
                !s.winter_theme,
                query_hits(g, &classic_title, Some(&classic_note)),
                Color::from_rgb8(21, 13, 21),
                Color::from_rgb8(0xe6, 0x3a, 0x46),
                Color::from_rgba(0.95, 0.90, 0.91, 0.32),
                Message::WinterTheme(false),
            ),
            theme_card(
                winter_title.clone(),
                winter_note.clone(),
                s.winter_theme,
                query_hits(g, &winter_title, Some(&winter_note)),
                Color::from_rgb8(11, 22, 30),
                Color::from_rgb8(0x3c, 0xd6, 0xd0),
                Color::from_rgba(0.76, 0.95, 0.98, 0.34),
                Message::WinterTheme(true),
            ),
        ]
        .spacing(12)
        .width(Length::Fill),
    )
    .padding([6, 0]);
    let mut replay_rows = vec![if held {
        tagged_switch_setting(
            g,
            "map-backdrop",
            w.t("map-backdrop"),
            None,
            Some(w.t("map-backdrop-note")),
            s.map_backdrop,
            Some(Message::MapBackdrop(!s.map_backdrop)),
        )
    } else {
        q_setting(
            g,
            w.t("map-backdrop"),
            Some(w.t("map-backdrop-note")),
            accent_action(w.t("subscribe-now"), Message::Subscribe),
        )
    }];
    replay_rows.push(switch_setting(
        g,
        "live",
        w.t("live-replay"),
        None,
        s.live_scene,
        Some(Message::Scene(!s.live_scene)),
    ));
    replay_rows.push(switch_setting(
        g,
        "auto-flip",
        w.t("auto-flip"),
        None,
        s.auto_flip,
        Some(Message::AutoFlip(!s.auto_flip)),
    ));
    let mut blocks = vec![
        block(w.t("pref-theme"), vec![theme_picker.into()]),
        block(w.t("replays"), replay_rows),
        block(
            w.t("pref-behavior"),
            vec![
                switch_setting(
                    g,
                    "pool-hints",
                    w.t("pool-hints"),
                    None,
                    s.pool_guide.on,
                    Some(Message::PoolHints(!s.pool_guide.on)),
                ),
                switch_setting(
                    g,
                    "auto-fetch-maps",
                    w.t("auto-fetch-maps"),
                    None,
                    s.auto_fetch_maps,
                    Some(Message::AutoFetchMaps(!s.auto_fetch_maps)),
                ),
            ],
        ),
    ];
    if let Some(badge) = g.badge {
        let mut seen = row![label(w.t("badge-seen"), 14.5, soft())]
            .spacing(8)
            .align_y(iced::Center);
        if badge.show_badge {
            seen = seen.push(crate::badge::mark(badge.tier.rank, badge.stage, 20.0));
        }
        if badge.show_title && !badge.title.name.is_empty() {
            seen = seen.push(label(
                crate::billing::tier_name(&badge.title.name, w),
                14.5,
                crate::badge::title_colour(badge.title.rank, badge.stage),
            ));
        }
        let mut badge_rows = vec![
            container(seen).padding([10, 0]).into(),
            switch_setting(
                g,
                "show-badge",
                w.t("badge-show"),
                None,
                badge.show_badge,
                Some(Message::ShowBadge(!badge.show_badge)),
            ),
            switch_setting(
                g,
                "show-title",
                w.t("badge-show-title"),
                None,
                badge.show_title,
                Some(Message::ShowTitle(!badge.show_title)),
            ),
        ];
        if badge.owned.len() > 1 {
            let mut choice = row![].spacing(8);
            for tier in &badge.owned {
                let on = badge.show_title && tier.offer == badge.title.offer;
                let ink = crate::badge::title_colour(tier.rank, if on { badge.stage } else { 1 });
                choice = choice.push(
                    button(label(crate::billing::tier_name(&tier.name, w), 14.0, ink))
                        .padding([7, 12])
                        .style(ui::button_faded(move |_: &iced::Theme, _| button::Style {
                            background: on.then_some(iced::Background::Color(Color {
                                a: 0.16,
                                ..ink
                            })),
                            text_color: ink,
                            border: theme::edge(
                                if on {
                                    Color { a: 0.6, ..ink }
                                } else {
                                    Color::from_rgba(1.0, 1.0, 1.0, 0.085)
                                },
                                1.0,
                                8.0,
                            ),
                            shadow: iced::Shadow::default(),
                            snap: true,
                        }))
                        .on_press(Message::WearTitle(tier.offer.clone())),
                );
            }
            badge_rows.push(setting(w.t("badge-wear"), None, choice.wrap().into()));
        }
        blocks.push(block(w.t("badge-heading"), badge_rows));
    }
    column(blocks).spacing(16).into()
}

fn account_page<'a>(g: &Ground<'a>) -> El<'a> {
    let w = g.words;
    let s = g.settings;
    if s.token.is_empty() {
        return block(
            w.t("prefs-account"),
            vec![q_setting(
                g,
                w.t("account"),
                Some(w.t("pref-account-empty")),
                accent_action(w.t("prefs-login"), Message::SignIn),
            )],
        );
    }
    let name = g
        .account
        .map(|me| me.name.clone())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| s.linked_as.trim_start_matches('@').to_owned());
    let name = if name.is_empty() {
        w.t("signed-in")
    } else {
        name
    };
    let apart = g.account.is_some_and(|me| !me.telegram);
    let under = match g.account {
        Some(_) if apart => w.t("account-osu"),
        Some(me) if !me.username.is_empty() => format!("@{}   ID {}", me.username, me.telegram_id),
        Some(me) => format!("ID {}", me.telegram_id),
        None => s.linked_as.clone(),
    };
    let face: El<'a> = match g.avatar {
        Some(handle) => iced::widget::image(crate::crops::circle(handle))
            .content_fit(iced::ContentFit::Cover)
            .width(44.0)
            .height(44.0)
            .opacity(ui::fade())
            .into(),
        None => ui::disc(&first_letter(&name), false, 44.0),
    };
    let who = row![
        face,
        column![
            label(name, 16.0, INK),
            text(under)
                .font(theme::MONO)
                .size(13.0)
                .wrapping(text::Wrapping::None)
                .color(ui::faded(soft())),
        ]
        .spacing(2),
    ]
    .spacing(12)
    .align_y(iced::Center);
    let mut deeds = row![].spacing(8);
    if apart {
        deeds = deeds.push(chip_button(
            w.t("link-telegram"),
            Message::LinkTelegram,
            false,
        ));
    }
    deeds = deeds.push(chip_button(w.t("sign-out"), Message::SignOut, false));

    let device_input = text_input("", g.renaming.unwrap_or(&s.device))
        .on_input(Message::Rename)
        .on_submit(Message::RenameDone)
        .font(theme::SANS_SEMI)
        .size(15)
        .padding([9, 12])
        .width(210)
        .style(theme::field_faded(ui::fade()));
    let device_who = row![
        ui::badge(g.machine, 28.0),
        column![
            label(g.machine_name.clone(), 15.0, INK),
            note(w.t("linked-status")),
        ]
        .spacing(2),
    ]
    .spacing(10)
    .align_y(iced::Center);

    let link = &g.link;
    let moment = |at: i64| format!("{} {}", w.day(at, g.now_unix), w.clock(at));
    let mut device_rows = vec![
        container(row![device_who, ui::grow(), device_input].align_y(iced::Center))
            .padding([8, 0])
            .into(),
        setting(
            w.t("link-answered"),
            None,
            label(link.answered.map_or_else(|| w.t("link-never"), moment), 14.0, INK),
        ),
    ];
    if let Some((at, refused)) = &link.refused {
        let kind = match refused {
            crate::bot::Refused::Network(_) => w.t("link-fault-network"),
            crate::bot::Refused::Said(code) if code == "401" => w.t("link-fault-denied"),
            crate::bot::Refused::Said(code) => {
                w.with("link-fault-server", &[("code", code.clone())])
            }
            crate::bot::Refused::NotThere => w.t("link-fault-gone"),
        };
        device_rows.push(setting(
            w.t("link-refused"),
            Some(moment(*at)),
            label(kind, 14.0, hot()),
        ));
    }
    device_rows.push(setting(
        w.t("link-retries"),
        None,
        label(link.retries.to_string(), 14.0, INK),
    ));

    column![
        block(
            w.t("prefs-account"),
            vec![container(row![who, ui::grow(), deeds].align_y(iced::Center))
                .padding([8, 0])
                .into()],
        ),
        block_header(
            w.t("this-device"),
            Some(chip_button(w.t("unlink"), Message::Unlink, true)),
            device_rows,
        ),
    ]
    .spacing(16)
    .into()
}

fn game_page<'a>(g: &Ground<'a>) -> El<'a> {
    let w = g.words;
    let s = g.settings;
    let add = if g.analyzing_folder {
        label(w.t("folder-analyzing"), 14.0, MUTED)
    } else {
        action(label(w.t("add-folder"), 14.5, INK), Message::AddFolder)
    };
    let mut sources_rows = Vec::new();
    for (at, source) in s.sources.iter().enumerate() {
        let mut under = match (source.replay_count, source.maps) {
            (replays, Some(maps)) if maps > 0 => {
                format!(
                    "{}, {}",
                    w.count("replays-count", replays),
                    w.count("maps-count", maps)
                )
            }
            (replays, _) => w.count("replays-count", replays),
        };
        if source.scores > 0 {
            under = format!("{under}, {}", w.count("scores-count", source.scores));
        }
        let shared = source.is_shared();
        let witnessed = source.is_witnessed();
        if shared && source.replay_count == 0 {
            under = w.t("source-shared-how");
        }
        if witnessed && source.replay_count == 0 {
            under = w.t("source-witnessed-how");
        }
        let (badge, name) = if shared {
            ("bot", w.t("source-shared"))
        } else if witnessed {
            ("wtn", w.t("source-witnessed"))
        } else {
            (short(source.kind), source.shown())
        };
        let k = mark_at(g, &format!("source-{at}"), source.on);
        let left = row![
            ui::mark(badge, source.on, k, 28.0),
            column![ui::moving_text(name, theme::SANS_SEMI, 15.0, INK), note(under)].spacing(2).width(Length::Fill),
        ]
        .spacing(12)
        .align_y(iced::Center)
        .width(Length::Fill);
        let mut right = row![].spacing(10).align_y(iced::Center);
        if !shared && !witnessed {
            right = right.push(chip_button(w.t("delete"), Message::RemoveSource(at), true));
        }
        right = right.push(switch(
            g,
            &format!("source-{at}"),
            source.on,
            Some(Message::Source(at, !source.on)),
        ));
        sources_rows.push(
            container(
                row![left, right]
                    .spacing(12)
                    .align_y(iced::Center)
                    .width(Length::Fill),
            )
            .padding([8, 0])
            .into(),
        );
    }
    column![
        block_header(w.t("sources"), Some(add), sources_rows),
        block(
            w.t("replays"),
            vec![switch_setting(
                g,
                "exported-only",
                w.t("exported-only"),
                None,
                s.exported_only,
                Some(Message::ExportedOnly(!s.exported_only)),
            )],
        ),
    ]
    .spacing(16)
    .into()
}

fn replays_page<'a>(g: &Ground<'a>) -> El<'a> {
    let w = g.words;
    let s = g.settings;
    let board = dropdown(
        g,
        "video-board",
        vec![w.t("video-board-global"), w.t("video-board-chat")],
        usize::from(s.video_board_chat),
        190.,
        |i| Message::VideoBoardChat(i == 1),
    );
    let effect_items: Vec<El<'a>> = Effect::ALL
        .into_iter()
        .map(|effect| {
            let on = s.effect(effect);
            compact_switch(
                g,
                effect.tag(),
                w.t(effect.tag()),
                on,
                Message::Effect(effect, !on),
            )
        })
        .collect();
    column![
        block(
            w.t("play-tile"),
            vec![
                q_slider(
                    g,
                    w.t("background-dim"),
                    None,
                    percent(s.background_dim),
                    s.background_dim,
                    100,
                    Message::Dim,
                ),
                q_slider(
                    g,
                    w.t("background-blur"),
                    None,
                    percent(s.background_blur),
                    s.background_blur,
                    100,
                    Message::Blur,
                ),
                q_slider(
                    g,
                    w.t("cursor-size"),
                    None,
                    format!("{} %", s.cursor_size),
                    at(s.cursor_size, &CURSOR_SIZES),
                    CURSOR_SIZES.len().saturating_sub(1),
                    Message::CursorSize,
                ),
                q_slider(
                    g,
                    w.t("meter-size"),
                    None,
                    format!("{} %", s.meter_size),
                    at(s.meter_size, &METER_SIZES),
                    METER_SIZES.len().saturating_sub(1),
                    Message::MeterSize,
                ),
            ],
        ),
        block(
            w.t("pref-display"),
            vec![
                switch_setting(
                    g,
                    "hud",
                    w.t("hud"),
                    None,
                    s.hud,
                    Some(Message::Hud(!s.hud)),
                ),
                switch_setting(
                    g,
                    "cursor-grows",
                    w.t("cursor-grows"),
                    None,
                    s.cursor_grows,
                    Some(Message::CursorGrows(!s.cursor_grows)),
                ),
                switch_setting(
                    g,
                    "map-sounds",
                    w.t("map-sounds"),
                    None,
                    s.map_sounds,
                    Some(Message::MapSounds(!s.map_sounds)),
                ),
                switch_setting(
                    g,
                    "skin-sounds",
                    w.t("skin-sounds"),
                    None,
                    s.skin_sounds,
                    Some(Message::SkinSounds(!s.skin_sounds)),
                ),
                q_setting(g, w.t("video-board"), Some(w.t("video-board-note")), board),
            ],
        ),
        block(w.t("elements-tile"), grid_switches(effect_items)),
    ]
    .spacing(16)
    .into()
}

fn sound_page<'a>(g: &Ground<'a>) -> El<'a> {
    let w = g.words;
    let s = g.settings;
    column![
        block(
            w.t("replays"),
            vec![
                q_slider(
                    g,
                    w.t("music"),
                    None,
                    percent(s.music_level),
                    s.music_level,
                    100,
                    Message::Music,
                ),
                q_slider(
                    g,
                    w.t("hitsounds"),
                    None,
                    percent(s.hitsound_level),
                    s.hitsound_level,
                    100,
                    Message::Hitsounds,
                ),
                q_slider(
                    g,
                    w.t("player-sound"),
                    None,
                    percent(s.player_level),
                    s.player_level,
                    100,
                    Message::PlayerLevel,
                ),
                q_slider(
                    g,
                    w.t("preview-sound"),
                    None,
                    percent(s.preview_level),
                    s.preview_level,
                    100,
                    Message::PreviewLevel,
                ),
            ],
        ),
        block(
            w.t("pref-watch-sound"),
            vec![
                q_slider(
                    g,
                    w.t("music"),
                    None,
                    percent(s.spectator_music_level),
                    s.spectator_music_level,
                    100,
                    Message::SpectatorMusic,
                ),
                q_slider(
                    g,
                    w.t("hitsounds"),
                    None,
                    percent(s.spectator_hitsound_level),
                    s.spectator_hitsound_level,
                    100,
                    Message::SpectatorHitsounds,
                ),
            ],
        ),
    ]
    .spacing(16)
    .into()
}

fn community_page<'a>(g: &Ground<'a>) -> El<'a> {
    let w = g.words;
    let s = g.settings;
    let pinned = g.pin.and_then(|pin| pin.chat);
    let free_at = g
        .pin
        .and_then(|pin| pin.free_at)
        .filter(|at| *at > g.now_unix);
    let groups: Vec<&crate::bot::Chat> = g.chats.iter().filter(|chat| !chat.private).collect();
    let mut group_list = column![].spacing(4);
    for chat in &groups {
        let on = pinned == Some(chat.id);
        let k = mark_at(g, &format!("pin-{}", chat.id), on);
        let mark: El<'a> = match g.chat_faces.get(&chat.id) {
            Some(handle) => chat_photo(handle, k),
            None => ui::mark("#", on, k, 28.0),
        };
        let under = if on { w.t("chat-pinned") } else { w.t("group-chat") };
        let line = row![
            mark,
            chat_caption(&chat.title, under),
        ]
        .spacing(10)
        .align_y(iced::Center);
        let line = if on {
            line.push(glyph(Icon::Check, 16., hot()))
        } else {
            line
        };
        group_list = group_list.push(option_row(
            line,
            if on { 1. } else { 0. },
            54.,
            Message::Pin(chat.id),
        ));
    }
    let pin_said = match (pinned, free_at) {
        (_, _) if groups.is_empty() => w.t("pin-no-groups"),
        (Some(_), Some(at)) => w.with("pin-free-from", &[("day", w.day(at, g.now_unix))]),
        (Some(_), None) => w.t("pin-can-move"),
        (None, _) => w.t("pin-first"),
    };
    let mut pin_rows = Vec::new();
    if !groups.is_empty() {
        pin_rows.push(container(group_list.width(Length::Fill)).padding([4, 0]).into());
    }
    pin_rows.push(container(note(pin_said)).padding([8, 0]).into());

    let mut privacy_rows = vec![switch_setting(
        g,
        "people-everyone",
        w.t("people-everyone"),
        None,
        s.people_everyone,
        Some(Message::PeopleEveryone(!s.people_everyone)),
    )];
    if let Some(sharing) = g.share_replays {
        privacy_rows.push(switch_setting(
            g,
            "share-replays",
            w.t("share-replays"),
            Some(w.t("share-replays-about")),
            sharing.on,
            Some(Message::ShareReplays(!sharing.on)),
        ));
    }
    let mut blocks = vec![
        block(w.t("prefs-community-tile"), pin_rows),
        block(w.t("community-tile"), privacy_rows),
    ];

    if s.token.is_empty() {
        blocks.push(
            container(ui::states::Notice::Empty(Icon::People).line(w.t("pref-community-empty"), 1.))
                .padding([4, 6])
                .into(),
        );
    } else {
        let here = s.chat_id.or(g.account.map(|me| me.telegram_id));
        let mut send_rows = Vec::new();
        if g.account.is_some_and(|me| !me.telegram) {
            send_rows.push(container(ui::states::Notice::Empty(Icon::Chat).line(w.t("no-telegram-chats"), 1.)).padding([8, 0]).into());
        } else if g.chats.is_empty() {
            let k = mark_at(g, "chat-own", true);
            send_rows.push(
                container(
                    row![
                        ui::mark("@", true, k, 28.0),
                        column![
                            label(s.linked_as.clone(), 15.0, INK),
                            note(w.t("private-chat")),
                        ]
                        .spacing(2),
                    ]
                    .spacing(12)
                    .align_y(iced::Center),
                )
                .padding([8, 0])
                .into(),
            );
        } else {
            let mut chat_list = column![].spacing(4);
            for chat in g.chats {
                let on = Some(chat.id) == here;
                let k = mark_at(g, &format!("chat-{}", chat.id), on);
                let mark: El<'a> = match g.chat_faces.get(&chat.id) {
                    Some(handle) => chat_photo(handle, k),
                    None => ui::mark(if chat.private { "@" } else { "#" }, on, k, 28.0),
                };
                let under = if chat.private {
                    w.t("private-chat")
                } else {
                    w.t("group-chat")
                };
                let line = row![
                    mark,
                    chat_caption(&chat.title, under),
                ]
                .spacing(10)
                .align_y(iced::Center);
                let line = if on {
                    line.push(glyph(Icon::Check, 16., hot()))
                } else {
                    line
                };
                chat_list = chat_list.push(option_row(
                    line,
                    if on { 1. } else { 0. },
                    54.,
                    Message::Chat(chat.id),
                ));
            }
            send_rows.push(container(chat_list.width(Length::Fill)).padding([4, 0]).into());
        }
        blocks.push(block(w.t("videos-go-to"), send_rows));

        use crate::inbox::Accept;
        let mut accept_list = column![].spacing(4);
        for (accept, icon) in [
            (Accept::Shared, Icon::People),
            (Accept::Everyone, Icon::Globe),
            (Accept::Nobody, Icon::Ban),
        ] {
            let key = format!("accept-{}", accept.tag());
            let on = g.accept_ready && g.accept == accept;
            let k = mark_at(g, &key, on);
            let build_line = || {
                let disc = ui::mark(" ", on, k, 28.0);
                let face = iced::widget::stack![
                    disc,
                    container(glyph(icon, 15.0, if on { Color::WHITE } else { soft() })).center(28.0),
                ]
                .width(28.0)
                .height(28.0);
                let line = row![
                    face,
                    column![
                        label(w.t(&key), 14.5, INK),
                        note(w.t(&format!("{key}-how"))),
                    ]
                    .spacing(1),
                    ui::grow(),
                ]
                .spacing(10)
                .align_y(iced::Center);
                if on {
                    line.push(glyph(Icon::Check, 16., hot()))
                } else {
                    line
                }
            };
            if g.accept_ready {
                accept_list = accept_list.push(option_row(
                    build_line(),
                    if on { 1. } else { 0. },
                    54.,
                    Message::Accept(accept),
                ));
            } else {
                accept_list = accept_list.push(container(ui::fading(0.55, || build_line())).padding([8, 8]));
            }
        }
        let mut accept_rows = vec![container(accept_list.width(Length::Fill)).padding([4, 0]).into()];
        if g.accept_unregistered {
            accept_rows.push(container(note(w.t("accept-unregistered"))).padding([8, 0]).into());
        }
        blocks.push(block(w.t("accept-tile"), accept_rows));
    }

    column(blocks).spacing(16).into()
}

fn integration_badge<'a>(service: ui::Service, connected: bool) -> El<'a> {
    let (tone, ink) = match (service, connected) {
        (ui::Service::Osu, true) => (
            Color::from_rgba(1.0, 0.4, 0.667, 0.14),
            Color::from_rgb(1.0, 0.46, 0.70),
        ),
        (ui::Service::Telegram, true) => (
            Color::from_rgba(0.165, 0.671, 0.933, 0.14),
            Color::from_rgb(0.26, 0.73, 0.96),
        ),
        (_, false) => (item(), soft()),
    };
    container(ui::service_mark(service, 23.0, ink))
        .center(36.0)
        .style(ui::box_faded(move |_| surface(tone, 10.0)))
        .into()
}

fn chat_caption<'a>(title: &str, detail: String) -> El<'a> {
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    column![
        ui::moving_text(title, theme::SANS_SEMI, 14.5, INK),
        note(detail),
    ]
    .spacing(1)
    .width(Length::Fill)
    .into()
}

fn community_group_title(chats: &[crate::bot::Chat], pinned: Option<i64>) -> Option<&str> {
    let id = pinned?;
    let group = chats.iter().find(|chat| !chat.private && chat.id == id)?;
    Some(group.title.trim()).filter(|title| !title.is_empty())
}

fn services_block<'a>(g: &Ground<'a>) -> El<'a> {
    let w = g.words;
    let s = g.settings;
    let signed_in = !s.token.is_empty();

    let osu_sub = if signed_in {
        match g.osu_name {
            Some(name) => w.with("integration-as", &[("who", name.to_owned())]),
            None => w.t("integration-connected"),
        }
    } else {
        w.t("integration-osu-note")
    };
    let osu_action: El<'a> = if signed_in {
        chip_button(w.t("account"), Message::Page(Page::Account), false)
    } else {
        accent_action(w.t("prefs-login"), Message::SignIn)
    };
    let osu_row: El<'a> = container(
        row![
            row![
                integration_badge(ui::Service::Osu, signed_in),
                column![label(w.t("integration-osu"), 15.0, INK), note(osu_sub)].spacing(2),
            ]
            .spacing(12)
            .align_y(iced::Center)
            .width(Length::Fill),
            osu_action,
        ]
        .spacing(12)
        .align_y(iced::Center)
        .width(Length::Fill),
    )
    .padding([8, 0])
    .into();

    let tg_linked = signed_in && g.account.is_some_and(|me| me.telegram);
    let tg_checking = signed_in && g.account.is_none();
    let tg_sub = if !signed_in {
        w.t("integration-telegram-sign-in")
    } else if tg_checking {
        w.t("integration-checking")
    } else if let Some(me) = g.account.filter(|me| me.telegram) {
        let who = if !me.username.is_empty() {
            format!("@{}", me.username)
        } else {
            format!("ID {}", me.telegram_id)
        };
        if let Some(title) = community_group_title(g.chats, g.pin.and_then(|pin| pin.chat)) {
            w.with(
                "integration-telegram-chat",
                &[("who", who), ("chat", title.to_owned())],
            )
        } else {
            w.with("integration-as", &[("who", who)])
        }
    } else {
        w.t("link-telegram-how")
    };
    let tg_action: El<'a> = if !signed_in {
        label(w.t("integration-after-sign-in"), 13.5, soft())
    } else if tg_checking {
        ui::turning(16.0)
    } else if tg_linked {
        chip_button(w.t("integration-chats"), Message::Page(Page::Community), false)
    } else {
        accent_action(w.t("link-telegram"), Message::LinkTelegram)
    };
    let tg_row: El<'a> = container(
        row![
            row![
                integration_badge(ui::Service::Telegram, tg_linked),
                column![label(w.t("integration-telegram"), 15.0, INK), note(tg_sub)].spacing(2),
            ]
            .spacing(12)
            .align_y(iced::Center)
            .width(Length::Fill),
            tg_action,
        ]
        .spacing(12)
        .align_y(iced::Center)
        .width(Length::Fill),
    )
    .padding([8, 0])
    .into();

    block(w.t("pref-services"), vec![osu_row, tg_row])
}

fn witness_page<'a>(g: &Ground<'a>) -> El<'a> {
    use crate::witness::Status;
    let w = g.words;
    let s = g.settings;
    let seen = g.witness;
    let running = s.witness_on;
    let on = s.witness_keep;

    let status_said = match &seen.status {
        Status::Off => String::new(),
        Status::Unavailable => w.t("witness-missing"),
        Status::LaunchFailed(why) => w.with("witness-launch-failed", &[("reason", why.clone())]),
        Status::Absent => w.t("witness-idle"),
        Status::Loading => w.t("witness-loading"),
        Status::Watching => w.t("witness-watching"),
        Status::Playing => seen.state.as_ref().map_or_else(
            || w.t("witness-watching"),
            |state| w.with("witness-playing", &[("map", state.map_line())]),
        ),
    };

    let mut witness_rows = vec![tagged_switch_setting(
        g,
        "witness-run",
        w.t("witness-run"),
        Some(w.t("witness-risk")),
        (!running).then(|| w.t("witness-off-note")),
        running,
        Some(Message::WitnessRun(!running)),
    )];
    if running && !status_said.is_empty() {
        let mut meta = Vec::new();
        if !seen.build.is_empty()
            && matches!(seen.status, Status::Loading | Status::Watching | Status::Playing)
        {
            meta.push(w.with("witness-client", &[("build", seen.build.clone())]));
        }
        if seen.told > 0 {
            meta.push(w.with("witness-told", &[("n", w.lang().group(u64::from(seen.told)))]));
        }
        if seen.pending > 0 {
            meta.push(w.with(
                "witness-pending",
                &[("n", w.lang().group(u64::from(seen.pending)))],
            ));
        }
        if running && on && seen.written > 0 {
            meta.push(w.with(
                "witness-kept",
                &[("n", w.lang().group(u64::from(seen.written)))],
            ));
        }
        let detail = (!meta.is_empty()).then(|| meta.join(", "));
        let status_colour = if matches!(seen.status, Status::Unavailable | Status::LaunchFailed(_)) {
            hot()
        } else {
            INK
        };
        let mut status_col = column![
            text(status_said)
                .size(14.5)
                .font(theme::SANS_SEMI)
                .color(ui::faded(status_colour)),
        ]
        .spacing(3);
        if let Some(d) = detail {
            status_col = status_col.push(note(d));
        }
        if seen.untold {
            status_col = status_col.push(small_note(w.t("witness-untold"), hot()));
        }
        witness_rows.push(
            container(status_col)
                .padding([10, 0])
                .into(),
        );
    }
    if running {
        witness_rows.push(switch_setting(
            g,
            "witness",
            w.t("witness-on"),
            None,
            on,
            Some(Message::Witness(!on)),
        ));
        if on {
            witness_rows.push(switch_setting(
                g,
                "witness-failed",
                w.t("witness-keep-failed"),
                None,
                s.witness_keep_failed,
                Some(Message::WitnessFailed(!s.witness_keep_failed)),
            ));
        }
    }
    let history_detail = if s.history_share && seen.history_failed {
        Some(w.t("witness-history-failed"))
    } else if s.history_share && seen.history_told > 0 {
        Some(w.with(
            "witness-history-told",
            &[("n", w.lang().group(u64::from(seen.history_told)))],
        ))
    } else {
        None
    };
    witness_rows.push(switch_setting(
        g,
        "witness-history",
        w.t("witness-history"),
        history_detail,
        s.history_share,
        Some(Message::WitnessHistory(!s.history_share)),
    ));

    let overlay_detail = if !running {
        w.t("overlay-off-note")
    } else if s.witness_overlay && g.witness.screen.as_deref() == Some("full") {
        w.t("overlay-full-screen")
    } else if s.witness_overlay {
        let state_text = w.t(if g.witness.overlay {
            "overlay-running"
        } else {
            "overlay-waiting"
        });
        format!("{state_text} ({})", w.t("overlay-keys"))
    } else {
        w.t("overlay-keys")
    };
    let scales: Vec<u32> = dossier_hud::SCALES.iter().map(|scale| u32::from(*scale)).collect();
    let scale = u32::from(dossier_hud::SCALES[dossier_hud::nearest_scale(s.overlay_scale)]);

    let shows = [
        ("notices", "overlay-show-notices", s.overlay_notices),
        ("card", "overlay-show-card", s.overlay_card),
        ("card-accuracy", "overlay-show-card-accuracy", s.overlay_card_accuracy),
        ("card-pp", "overlay-show-card-pp", s.overlay_card_pp),
        ("card-date", "overlay-show-card-date", s.overlay_card_date),
        ("pp", "overlay-show-pp", s.overlay_pp),
        ("rate", "overlay-show-rate", s.overlay_rate),
        ("hits", "overlay-show-hits", s.overlay_hits),
        ("maxpp", "overlay-show-maxpp", s.overlay_maxpp),
        ("maxcombo", "overlay-show-maxcombo", s.overlay_maxcombo),
        ("profile", "overlay-show-profile", s.overlay_profile),
        ("duel", "overlay-show-duel", s.overlay_duel),
    ];
    let overlay_active = running && s.witness_overlay;
    let overlay_alpha = if overlay_active { 1.0 } else { 0.45 };
    let scale_row_el = ui::inert(
        ui::fading(overlay_alpha, || {
            q_slider(
                g,
                w.t("overlay-scale"),
                None,
                format!("{scale} %"),
                at(scale, &scales),
                scales.len().saturating_sub(1),
                Message::OverlayScale,
            )
        }),
        !overlay_active,
    );
    let parts_block = ui::inert(
        ui::fading(overlay_alpha, || {
            let overlay_toggles: Vec<El<'a>> = shows
                .into_iter()
                .map(|(key, words, on)| {
                    compact_switch(g, words, w.t(words), on, Message::OverlayShows(key, !on))
                })
                .collect();
            block(w.t("pref-overlay-parts"), grid_switches(overlay_toggles))
        }),
        !overlay_active,
    );

    column![
        services_block(g),
        block(w.t("prefs-witness-tile"), witness_rows),
        block(
            w.t("overlay-tile"),
            vec![
                tagged_switch_setting(
                    g,
                    "witness-overlay",
                    w.t("witness-overlay"),
                    Some(w.t("witness-experimental")),
                    Some(overlay_detail),
                    s.witness_overlay,
                    running.then_some(Message::WitnessOverlay(!s.witness_overlay)),
                ),
                scale_row_el,
            ],
        ),
        parts_block,
    ]
    .spacing(16)
    .into()
}

fn worker_history<'a>(g: &Ground<'a>) -> El<'a> {
    const PER_PAGE: usize = 6;
    let w = g.words;
    let log = g.worker_journal;
    let only = log.returns_only;
    let count = log.visible().count();
    let pages = count.div_ceil(PER_PAGE);
    let page = log.page.min(pages.saturating_sub(1));
    let mut body = column![
        row![
            panel_heading(w.t("worker-history")),
            ui::grow(),
            deed(w.t("worker-history-all"), Message::WorkerHistory(false, 0), !only),
            deed(w.t("worker-history-returns"), Message::WorkerHistory(true, 0), only),
        ].spacing(6).align_y(iced::Center),
        note(w.t("worker-history-local")),
    ].spacing(12);
    if log.storage_error {
        body = body.push(ui::states::Notice::Error.line(w.t("worker-history-error"), 1.));
    }
    if count == 0 {
        body = body.push(ui::states::Notice::Empty(Icon::Clock).line(w.t(if only { "worker-history-none" } else { "worker-history-empty" }), 1.));
    }
    for (index, entry) in log.entries.iter().enumerate().filter(|(_, entry)| !only || entry.reason.is_some()).skip(page * PER_PAGE).take(PER_PAGE) {
        let (status, colour) = if entry.reason.is_some() {
            ("worker-handed-back", hot())
        } else {
            ("worker-delivered", theme::HIT_100)
        };
        let mut line = row![
            label(w.t(status), 14., colour),
            ui::grow(),
            ui::mono_small(entry.time.clone(), soft()),
        ].align_y(iced::Center).spacing(10);
        if let Some(s) = entry.seconds {
            line = line.push(ui::mono_small(format!("{}:{:02}", s / 60, s % 60), INK));
        }
        let expanded = log.expanded_entry == Some(index);
        if !entry.phases.is_empty() {
            line = line.push(details_button(w, expanded, Some(index)));
        }
        let mut item_col = column![
            line,
            text(entry.title.clone()).font(theme::SANS_SEMI).size(15).color(ui::faded(INK)),
        ].spacing(5);
        if let Some(reason) = &entry.reason {
            let why = if reason == crate::worker::CLAIM_LOST { w.t("worker-claim-lost") } else { reason.clone() };
            item_col = item_col.push(note(format!("{}: {why}", w.t(&entry.stage))));
        }
        if expanded && !entry.phases.is_empty() {
            item_col = item_col.push(cycle(w, &entry.phases, false, entry.reason.is_some()));
        }
        body = body.push(container(item_col).width(Length::Fill).padding([12, 14])
            .style(ui::box_faded(|_| surface(item(), 9.))));
    }
    if pages > 1 {
        let mut nav = row![].spacing(10).align_y(iced::Center);
        if page > 0 {
            nav = nav.push(deed(w.t("worker-newer"), Message::WorkerHistory(only, page - 1), false));
        }
        nav = nav.push(ui::grow()).push(note(format!("{} / {pages}", page + 1))).push(ui::grow());
        if page + 1 < pages {
            nav = nav.push(deed(w.t("worker-older"), Message::WorkerHistory(only, page + 1), false));
        }
        body = body.push(nav);
    }
    container(body).width(Length::Fill).padding([20, 24]).style(ui::box_faded(|_| card_surface(14.))).into()
}

fn worker_page<'a>(g: &Ground<'a>) -> El<'a> {
    use crate::worker::Step as W;
    let w = g.words;
    let s = g.settings;
    let k = ui::fade();
    let on = s.worker_on;
    let (said, colour) = worker_said(w, g.worker, on);
    let mut state_line = row![label(ui::shortened(said, 44), 15.0, colour)]
        .spacing(8)
        .align_y(iced::Center);
    if let Some(W::Drawing { fps, .. }) = g.worker {
        if *fps > 0.0 {
            state_line = state_line
                .push(ui::grow())
                .push(ui::mono_small(
                    w.with("worker-fps", &[("n", format!("{}", fps.round() as u64))]),
                    soft(),
                ));
        }
    }
    let current = worker_progress(g);
    if on && current.is_some() {
        state_line = state_line.push(details_button(w, g.worker_journal.expanded, None));
    }
    let mut status_block = column![state_line].spacing(6);
    if let Some((title, share, left)) = current.filter(|_| on) {
        let mut active = column![note(ui::shortened(title, 54))].spacing(6);
        if let Some(share) = share {
            let filled = (share.clamp(0.0, 1.0) * 1000.0).round().max(1.0) as u16;
            active = active.push(row![
                container(Space::new().height(4.0))
                    .width(Length::FillPortion(filled))
                    .style(move |_| container::Style {
                        background: Some(iced::Background::Color(Color {
                            a: k,
                            ..theme::GRADE_S
                        })),
                        border: Border {
                            radius: 2.0.into(),
                            ..Border::default()
                        },
                        ..container::Style::default()
                    }),
                Space::new()
                    .width(Length::FillPortion(1000u16.saturating_sub(filled).max(1)))
                    .height(4.0),
            ]);
        }
        if let Some(left) = left {
            active = active.push(ui::mono_small(left, soft()));
        }
        status_block = status_block.push(active);
        if g.worker_journal.expanded {
            status_block = status_block.push(cycle(w, &g.worker_journal.phases, true, false));
        }
    }
    status_block = status_block.push(
        row![
            ui::mono_small(format!("{} {}", w.t("worker-delivered"), g.worker_done), soft()),
            ui::mono_small(format!("{} {}", w.t("worker-handed-back"), g.worker_back), soft()),
        ]
        .spacing(16),
    );
    if s.token.is_empty() {
        status_block = status_block.push(small_note(w.t("worker-not-paired"), hot()));
    }
    if !g.ffmpeg_found {
        status_block = status_block.push(small_note(w.t("worker-no-ffmpeg"), hot()));
    }
    match g.worker_last {
        Some(W::Delivered { title }) => {
            status_block = status_block.push(small_note(
                ui::shortened(w.with("worker-last-delivered", &[("title", title.clone())]), 60),
                theme::HIT_100,
            ));
        }
        Some(W::HandedBack { title, reason }) => {
            let why = if reason == crate::worker::CLAIM_LOST { w.t("worker-claim-lost") } else { ui::shortened(reason.clone(), 300) };
            status_block = status_block.push(small_note(
                w.with("worker-last-back", &[("title", title.clone()), ("reason", why)]), hot(),
            ));
        }
        _ => {}
    }

    let donate_detail = if s.donate_replays {
        format!(
            "{} ({})",
            w.t("donate-about"),
            w.with("donate-count", &[("n", g.donated.to_string())])
        )
    } else {
        w.t("donate-about")
    };
    let mut blocks = vec![block(
        w.t("prefs-worker"),
        vec![
            switch_setting(
                g,
                "worker",
                w.t("worker-take"),
                Some(w.t("worker-about")),
                on,
                Some(Message::Worker(!on)),
            ),
            container(status_block).padding([10, 0]).into(),
            q_slider(
                g,
                w.t("worker-cache"),
                None,
                format!("{} {}", s.worker_cache_mb, w.t("mb")),
                at(s.worker_cache_mb, &WORKER_CACHE_LIMITS),
                WORKER_CACHE_LIMITS.len().saturating_sub(1),
                Message::WorkerCache,
            ),
            switch_setting(
                g,
                "donate",
                w.t("donate-replays"),
                Some(donate_detail),
                s.donate_replays,
                Some(Message::Donate(!s.donate_replays)),
            ),
        ],
    )];

    if !s.token.is_empty() {
        let waiting = g.farm.map_or(0, |farm| farm.waiting);
        let workers = g.farm.map(|farm| farm.workers.clone()).unwrap_or_default();
        let queue = label(w.with("farm-waiting", &[("n", waiting.to_string())]), 14.0, soft());
        let mut farm_rows = Vec::new();
        if workers.is_empty() {
            farm_rows.push(container(note(w.t("farm-nobody"))).padding([8, 0]).into());
        } else {
            for worker in workers.into_iter().take(5) {
                let (said, colour) = match worker.state.as_str() {
                    "rendering" => (w.t("farm-rendering"), theme::GRADE_S),
                    "ready" => (w.t("farm-ready"), theme::HIT_100),
                    _ => (w.t("farm-resting"), soft()),
                };
                farm_rows.push(setting(
                    worker.name,
                    worker.mine.then(|| w.t("farm-this")),
                    column![
                        label(said, 14.0, colour),
                        label(format!("{}: {}", w.t("worker-delivered"), worker.delivered), 13.0, soft()),
                    ]
                    .spacing(3)
                    .align_x(iced::Right)
                    .into(),
                ));
            }
        }
        blocks.push(block_header(w.t("farm-head"), Some(queue), farm_rows));
    }

    blocks.push(worker_history(g));
    column(blocks).spacing(16).into()
}

fn storage_page<'a>(g: &Ground<'a>) -> El<'a> {
    let w = g.words;
    let k = ui::fade();
    let store = g.storage;
    let rest = store
        .data
        .saturating_sub(store.videos + store.skins + store.maps + store.cache);
    let parts = [
        ("storage-videos", store.videos, red()),
        ("storage-skins", store.skins, theme::GRADE_C),
        ("storage-maps", store.maps, theme::HIT_300),
        ("storage-cache", store.cache, theme::GRADE_S),
        ("storage-rest", rest, soft()),
    ];
    let total = parts.iter().map(|part| part.1).sum::<u64>().max(1);
    let mut bar = row![].spacing(2).height(8.0).width(Length::Fill);
    for (_, size, colour) in parts {
        if size > 0 {
            let share = ((size as f64 / total as f64) * 1000.0).round().max(1.0) as u16;
            bar = bar.push(
                container(Space::new().height(8.0))
                    .width(Length::FillPortion(share))
                    .style(move |_| container::Style {
                        background: Some(iced::Background::Color(Color { a: k, ..colour })),
                        border: Border {
                            radius: 3.0.into(),
                            ..Border::default()
                        },
                        ..container::Style::default()
                    }),
            );
        }
    }
    let mut summary_rows = vec![container(
        column![
            figure(
                w.mb(store.data),
                format!("{} {}", w.t("storage-app"), w.mb(store.app)),
            ),
            container(bar).padding(Padding {
                top: 10.0,
                right: 0.0,
                bottom: 4.0,
                left: 0.0,
            }),
        ]
        .spacing(4),
    )
    .padding([6, 0])
    .into()];
    for (key, size, colour) in parts {
        let swatch = container(Space::new().width(12.0).height(4.0)).style(move |_| {
            container::Style {
                background: Some(iced::Background::Color(Color { a: k, ..colour })),
                border: Border {
                    radius: 2.0.into(),
                    ..Border::default()
                },
                ..container::Style::default()
            }
        });
        summary_rows.push(
            row![
                swatch,
                label(w.t(key), 15., INK),
                ui::grow(),
                label(w.mb(size), 14.0, soft()),
            ]
            .spacing(10)
            .height(44)
            .align_y(iced::Center)
            .into(),
        );
    }
    let actions = row![
        chip_button(w.t("in-folder"), Message::OpenData, false),
        chip_button(w.t("clear-cache"), Message::ClearAppCache, true),
    ]
    .spacing(8);

    let folders_rows = vec![
        setting(
            w.t("maps-and-cache"),
            Some(format!(
                "{} ({}), {} {}",
                g.maps,
                w.mb(g.maps_size),
                w.t("cache"),
                w.mb(g.cache_size)
            )),
            row![
                chip_button(w.t("in-folder"), Message::OpenMaps, false),
                chip_button(w.t("clear"), Message::ClearCache, true),
            ]
            .spacing(8)
            .into(),
        ),
        setting(
            w.t("videos"),
            Some(format!("{} ({})", g.videos, w.mb(g.videos_size))),
            row![
                chip_button(w.t("in-folder"), Message::OpenRenders, false),
                chip_button(w.t("change"), Message::PickRenders, false),
            ]
            .spacing(8)
            .into(),
        ),
    ];

    column![
        block_header(w.t("prefs-storage"), Some(actions.into()), summary_rows),
        block(w.t("pref-folders"), folders_rows),
    ]
    .spacing(16)
    .into()
}

fn about_page<'a>(g: &Ground<'a>) -> El<'a> {
    use crate::updates::State as U;
    let w = g.words;
    let s = g.settings;
    let pre = |release: &crate::updates::Release| {
        if release.pre {
            format!("  {}", w.t("prerelease"))
        } else {
            String::new()
        }
    };
    let (said, colour) = match g.update {
        U::Unknown | U::Checking => (w.t("update-checking"), soft()),
        U::PreviewAvailable { version } => (w.with("update-preview-available", &[("version", version.clone())]), soft()),
        U::Latest { at } => (format!("{} ({})", w.t("update-latest"), w.clock(*at)), soft()),
        U::Found(release) => (
            format!("{} {}{}", w.t("update-found"), release.version, pre(release)),
            hot(),
        ),
        U::Getting {
            release,
            done,
            total,
        } => {
            let how_far = match total {
                Some(total) if *total > 0 => format!("{} %", (done * 100 / total).min(100)),
                _ => w.mb(*done),
            };
            (
                format!("{} {} — {how_far}", w.t("update-getting"), release.version),
                INK,
            )
        }
        U::Ready { release, .. } => {
            let when = if g.update_waits {
                w.t("update-ready-waits")
            } else if s.quiet_updates {
                w.t("update-ready-quiet")
            } else {
                w.t("update-ready")
            };
            (format!("{} — {when}", release.version), INK)
        }
        U::Failed { why, .. } => {
            let said = match why.as_str() {
                crate::updates::FROM_SOURCE => w.t("update-source"),
                crate::updates::MOVED => w.t("update-moved"),
                crate::updates::QUARANTINED => w.t("update-quarantined"),
                crate::updates::DAMAGED => w.t("update-damaged"),
                crate::updates::EMPTY => w.t("update-empty"),
                other => other.to_owned(),
            };
            (format!("{}: {said}", w.t("update-failed")), hot())
        }
        U::Source => (String::new(), soft()),
    };
    let mut deeds = row![].spacing(8);
    match g.update {
        U::PreviewAvailable { .. } => deeds = deeds.push(accent_action(w.t("update-switch-preview"), Message::PreviewUpdates(true))),
        U::Found(_) | U::Failed { release: Some(_), .. } | U::Ready { .. } => {
            deeds = deeds.push(accent_action(w.t("update-now"), Message::Update));
        }
        U::Latest { .. } | U::Failed { release: None, .. } => {
            deeds = deeds.push(chip_button(w.t("check"), Message::CheckBuild, false));
        }
        _ => {}
    }
    deeds = deeds.push(chip_button(w.t("whats-new"), Message::WhatsNew, false));
    let status_note: El<'a> = if matches!(g.update, U::Unknown | U::Checking | U::Getting { .. }) {
        row![ui::loading(14.0), small_note(said, colour)]
            .spacing(8)
            .align_y(iced::Center)
            .into()
    } else {
        small_note(said, colour)
    };
    let version_row = container(
        row![
            column![
                figure(g.build.to_owned(), String::new()),
                status_note,
            ]
            .spacing(4)
            .width(Length::Fill),
            deeds.wrap(),
        ]
        .spacing(12)
        .align_y(iced::Center),
    )
    .padding([8, 0])
    .into();

    let channel = dropdown(
        g,
        "channel",
        vec![w.t("pref-stable"), w.t("pref-test")],
        usize::from(s.preview_updates),
        150.,
        |i| Message::PreviewUpdates(i == 1),
    );

    use crate::first_run::Fetch;
    let (ffmpeg_detail, ffmpeg_action): (String, El<'a>) = match g.ffmpeg_install {
        Fetch::Going(crate::ffmpeg::Step::Downloading { done, total, .. }) => {
            let size = total.map_or_else(|| w.mb(*done), |total| w.mb_of(*done, total));
            (size, ui::turning(16.0))
        }
        Fetch::Going(_) => (w.t("unpacking"), ui::turning(16.0)),
        Fetch::Failed(_) => (
            w.t("could-not-download"),
            chip_button(w.t("try-again"), Message::GetFfmpeg, false),
        ),
        Fetch::Idle if g.ffmpeg_found => (
            w.t("ffmpeg-ready"),
            chip_button(w.t("ffmpeg-reinstall"), Message::GetFfmpeg, false),
        ),
        Fetch::Idle if crate::ffmpeg::builds().is_empty() => (
            w.t("no-ffmpeg"),
            chip_button(w.t("where-to-get"), Message::GetFfmpeg, false),
        ),
        Fetch::Idle => (
            w.t("no-ffmpeg"),
            accent_action(w.t("install-ffmpeg"), Message::GetFfmpeg),
        ),
    };

    column![
        block(
            w.t("builds"),
            vec![
                version_row,
                q_setting(g, w.t("pref-channel"), None, channel),
                switch_setting(
                    g,
                    "quiet-updates",
                    w.t("quiet-updates"),
                    None,
                    s.quiet_updates,
                    Some(Message::QuietUpdates(!s.quiet_updates)),
                ),
            ],
        ),
        block(
            "FFmpeg".into(),
            vec![q_setting(g, "FFmpeg".into(), Some(ffmpeg_detail), ffmpeg_action)],
        ),
    ]
    .spacing(16)
    .into()
}

fn preview<'a>(g: &Ground<'a>) -> El<'a> {
    let s = g.settings;
    let skin = s
        .skin
        .as_deref()
        .filter(|_| g.page != Page::Render || s.skin_export)
        .map(crate::settings::skin_name)
        .unwrap_or_else(|| "Dossier".into());
    let picture = match g.preview_frame {
        Some(f) => crate::film::show_rounded(f, crate::film::Fit::Contain, ui::fade(), 8.),
        None => {
            use ui::states::Notice;
            let (kind, key) = if g.preview_failed {
                (Notice::Error, "prefs-unavailable")
            } else if g.preview_title.is_none() {
                (Notice::Empty(Icon::Play), "prefs-no-replay")
            } else {
                (Notice::Loading, "prefs-loading")
            };
            container(kind.line(g.words.t(key), 1.)).center(Length::Fill).into()
        }
    };
    let (x, y) = s.render_size();
    let title = if g.page == Page::Render {
        format!("{x} × {y}   {} FPS   H.264", s.render_fps)
    } else {
        skin
    };
    let height = if g.width < 1060. { 145. } else { 190. };
    let body = column![
        panel_heading(g.words.t("prefs-preview")),
        Space::new().height(12),
        container(picture)
            .width(Length::Fill)
            .height(height)
            .style(ui::box_faded(|_| surface(preview_well(), 8.))),
        Space::new().height(14),
        label(ui::shortened(title, 36), 15., INK),
        Space::new().height(4),
        note(ui::shortened(
            g.preview_title.unwrap_or_default().to_owned(),
            42,
        ))
    ];
    container(body)
        .width(Length::Fill)
        .padding(20)
        .style(ui::box_faded(|_| card_surface(14.)))
        .into()
}

fn skins<'a>(g: &Ground<'a>) -> (El<'a>, El<'a>) {
    let s = g.settings;
    let w = g.words;
    let mut list = column![].spacing(6);
    let folders: Vec<_> = std::iter::once(None)
        .chain(g.skins.iter().map(Some))
        .collect();
    for folder in folders {
        let on = folder == s.skin.as_ref();
        let name = folder
            .map(|f| crate::settings::skin_name(f))
            .unwrap_or_else(|| "Dossier".into());
        let img: El<'a> = match g.skin_faces.get(
            folder
                .map(|f| f.as_path())
                .unwrap_or(std::path::Path::new("")),
        ) {
            Some(face) => iced::widget::image(face.clone())
                .opacity(ui::fade())
                .width(36)
                .height(36)
                .into(),
            None => container(label("1", 16., INK))
                .center(36)
                .style(ui::box_faded(|_| surface(Color::from_rgb8(32, 54, 80), 18.)))
                .into(),
        };
        let mut line = row![
            img,
            label(ui::shortened(name, 26), 15., if on { hot() } else { INK }),
        ]
        .spacing(12)
        .align_y(iced::Center);
        if on {
            line = line.push(glyph(Icon::Check, 18., INK));
        }
        line = line.push(ui::grow());
        if let Some(path) = folder {
            line = line.push(
                button(container(glyph(Icon::Close, 13., soft())).center(24))
                    .padding(0)
                    .style(ui::button_faded(theme::bare))
                    .on_press(Message::AskDeleteSkin(path.clone())),
            );
        }
        list = list.push(option_row(
            line,
            if on { 1. } else { 0. },
            60.,
            Message::Skin(folder.cloned()),
        ));
    }
    let skin_actions = row![
        chip_button(w.t("add-skin"), Message::AddSkin, false),
        chip_button(w.t("skins-folder"), Message::OpenSkinsFolder, false),
        chip_button(w.t("more-skins"), Message::MoreSkins, false),
    ]
    .spacing(8)
    .wrap();
    let installed = container(
        column![
            panel_heading(w.t("prefs-skins")),
            iced::widget::scrollable(list.width(Length::Fill))
                .height(254)
                .direction(ui::hidden_bar()),
            skin_actions,
        ]
        .spacing(12),
    )
    .padding(Padding {
        left: 24.,
        right: 24.,
        top: 20.,
        bottom: 18.,
    })
    .width(Length::Fill)
    .style(ui::box_faded(|_| card_surface(14.)));
    let trail = s.effect(Effect::CursorTrail);
    let elements = block(
        w.t("pref-parts"),
        vec![
            switch_setting(
                g,
                "skin-cursor",
                w.t("pref-cursor"),
                None,
                s.skin_cursor,
                Some(Message::SkinCursor(!s.skin_cursor)),
            ),
            switch_setting(
                g,
                Effect::CursorTrail.tag(),
                w.t("cursor-trail"),
                None,
                trail,
                Some(Message::Effect(Effect::CursorTrail, !trail)),
            ),
            switch_setting(
                g,
                "skin-sounds",
                w.t("hitsounds"),
                None,
                s.skin_sounds,
                Some(Message::SkinSounds(!s.skin_sounds)),
            ),
        ],
    );
    let uses = block(
        w.t("pref-use"),
        vec![
            switch_setting(
                g,
                "skin-replays",
                w.t("pref-in-replays"),
                None,
                s.skin_replays,
                Some(Message::SkinReplays(!s.skin_replays)),
            ),
            switch_setting(
                g,
                "skin-watch",
                w.t("pref-in-watch"),
                None,
                s.skin_watch,
                Some(Message::SkinWatch(!s.skin_watch)),
            ),
            switch_setting(
                g,
                "skin-export",
                w.t("pref-in-video"),
                None,
                s.skin_export,
                Some(Message::SkinExport(!s.skin_export)),
            ),
        ],
    );
    (
        column![installed, elements].spacing(16).into(),
        column![preview(g), uses].spacing(16).into(),
    )
}

fn render_page<'a>(g: &Ground<'a>) -> (El<'a>, El<'a>) {
    let w = g.words;
    let s = g.settings;
    let res = dropdown(
        g,
        "res",
        HEIGHTS
            .iter()
            .map(|h| format!("{} × {h}", (h * 16 / 9 + 1) & !1))
            .collect(),
        HEIGHTS
            .iter()
            .position(|h| *h == s.render_height)
            .unwrap_or(2),
        142.,
        |i| Message::Height(at(HEIGHTS[i], &HEIGHTS)),
    );
    let fps = dropdown(
        g,
        "fps",
        RATES.iter().map(|f| format!("{f} FPS")).collect(),
        RATES.iter().position(|f| *f == s.render_fps).unwrap_or(2),
        108.,
        |i| Message::Rate(at(RATES[i], &RATES)),
    );
    let quality = dropdown(
        g,
        "quality",
        [
            "pref-low",
            "pref-normal",
            "pref-high",
            "pref-higher",
            "pref-max",
        ]
        .iter()
        .map(|k| w.t(k))
        .collect(),
        CRFS.iter().position(|f| *f == s.render_crf).unwrap_or(2),
        164.,
        |i| Message::Crf(at(CRFS[i], &CRFS)),
    );
    let params = block(
        w.t("prefs-render-tile"),
        vec![
            q_setting(g, w.t("pref-resolution"), None, res),
            q_setting(g, w.t("render-frames"), None, fps),
            q_setting(g, w.t("pref-codec"), None, fixed("H.264")),
            q_setting(g, w.t("pref-quality"), None, quality),
        ],
    );
    let processing = block(
        w.t("pref-processing"),
        vec![
            switch_setting(
                g,
                "render-gpu",
                w.t("pref-gpu"),
                Some(w.t("pref-gpu-note")),
                s.render_gpu,
                Some(Message::RenderGpu(!s.render_gpu)),
            ),
            switch_setting(
                g,
                "export-audio",
                w.t("pref-audio"),
                None,
                s.export_audio,
                Some(Message::ExportAudio(!s.export_audio)),
            ),
            q_slider(
                g,
                w.t("render-cpu"),
                None,
                format!("{} %", s.cpu_share),
                at(s.cpu_share, &CPU_SHARES),
                CPU_SHARES.len().saturating_sub(1),
                Message::Cpu,
            ),
        ],
    );
    let path = s.renders_dir();
    let folder = path
        .components()
        .rev()
        .take(2)
        .map(|p| p.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<Vec<_>>()
        .join(" / ");
    let open_renders = ui::tip(
        button(container(glyph(Icon::File, 16., INK)).center(34))
            .padding(0)
            .style(ui::button_faded(|_, status| button::Style {
                background: Some(
                    if status == button::Status::Hovered {
                        item_hover()
                    } else {
                        item()
                    }
                    .into(),
                ),
                border: Border::default().rounded(8),
                text_color: INK,
                ..Default::default()
            }))
            .on_press(Message::OpenRenders),
        w.t("in-folder"),
    );
    let export = block(
        w.t("pref-export"),
        vec![
            setting(w.t("pref-format"), None, fixed("MP4")),
            setting(
                w.t("pref-folder"),
                Some(ui::shortened(folder, 24)),
                row![
                    open_renders,
                    chip_button(w.t("change"), Message::PickRenders, false),
                ]
                .spacing(6)
                .align_y(iced::Center)
                .into(),
            ),
        ],
    );
    (
        column![params, processing].spacing(16).into(),
        column![preview(g), export].spacing(16).into(),
    )
}

pub(super) fn view<'a>(g: &Ground<'a>) -> Element<'a, Message> {
    let w = g.words;
    let narrow = g.width < 950.;
    let input = theme::field_faded(ui::fade());
    let search = container(
        row![
            glyph(Icon::Search, 18., soft()),
            text_input(&w.t(if narrow { "prefs-find-short" } else { "prefs-find" }), g.query)
                .on_input(Message::Search)
                .font(theme::SANS)
                .size(15)
                .padding(0)
                .style(move |theme, status| text_input::Style {
                    background: Color::TRANSPARENT.into(),
                    border: Border::default(),
                    ..input(theme, status)
                })
        ]
        .spacing(12)
        .align_y(iced::Center),
    )
    .padding([0, 10])
    .height(40)
    .align_y(iced::Center)
    .style(ui::box_faded(|_| surface(item(), 8.)));
    let mut nav = column![];
    let query = g.query.trim().to_lowercase();
    let mut matches = 0;
    for (page, icon) in Page::MENU {
        let keys: &[&str] = match page {
            Page::General => &[
                "pref-lang",
                "scale",
                "scale-to-monitor",
                "pref-start",
                "pref-autorun",
                "pref-behavior",
                "pref-tray",
                "pref-background",
                "look-tile",
                "language",
            ],
            Page::Appearance => &[
                "pref-theme",
                "pref-theme-classic",
                "pref-theme-winter",
                "pref-winter-theme",
                "replays",
                "map-backdrop",
                "live-replay",
                "auto-flip",
                "pool-hints",
                "auto-fetch-maps",
                "badge-heading",
                "badge-show",
                "badge-show-title",
            ],
            Page::Account => &[
                "sign-in",
                "sign-out",
                "link-telegram",
                "device-tile",
                "this-device",
                "unlink",
            ],
            Page::Game => &["sources", "exported-only", "add-folder"],
            Page::Replays => &[
                "play-tile",
                "elements-tile",
                "background-dim",
                "background-blur",
                "cursor-size",
                "meter-size",
                "hud",
                "cursor-grows",
                "map-sounds",
                "skin-sounds",
                "video-board",
            ],
            Page::Skins => &[
                "prefs-skins",
                "add-skin",
                "skins-folder",
                "more-skins",
                "pref-cursor",
                "cursor-trail",
                "hitsounds",
                "pref-use",
                "pref-in-replays",
                "pref-in-watch",
                "pref-in-video",
            ],
            Page::Sound => &[
                "music",
                "hitsounds",
                "pref-watch-sound",
                "spectator-music",
                "spectator-hitsounds",
                "player-sound",
                "preview-sound",
            ],
            Page::Render => &[
                "pref-resolution",
                "render-frames",
                "pref-quality",
                "pref-codec",
                "pref-processing",
                "pref-gpu",
                "pref-audio",
                "render-cpu",
                "pref-export",
                "pref-format",
                "pref-folder",
            ],
            Page::Community => &[
                "prefs-community-tile",
                "people-everyone",
                "share-replays",
                "chat-pinned",
                "videos-go-to",
                "accept-tile",
                "group-chat",
            ],
            Page::Witness => &[
                "pref-services",
                "integration-osu",
                "integration-telegram",
                "link-telegram",
                "telegram-linked",
                "integration-chats",
                "prefs-witness-tile",
                "witness-run",
                "witness-on",
                "witness-keep-failed",
                "witness-history",
                "witness-overlay",
                "overlay-tile",
                "overlay-scale",
            ],
            Page::Worker => &["prefs-worker", "worker-take", "worker-cache", "donate-replays", "farm-head", "worker-history"],
            Page::Storage => &[
                "prefs-storage",
                "storage-cache",
                "storage-maps",
                "storage-videos",
                "storage-skins",
                "maps-and-cache",
                "videos",
                "cache",
            ],
            Page::About => &["builds", "pref-channel", "update-now", "whats-new", "quiet-updates", "ffmpeg"],
            Page::All => unreachable!(),
        };
        if !query.is_empty() {
            let found = (matches!(page, Page::Replays)
                && Effect::ALL
                    .into_iter()
                    .any(|e| w.t(e.tag()).to_lowercase().contains(&query)))
                || page.tag().contains(&query)
                || keys
                    .iter()
                    .copied()
                    .chain([page.title()])
                    .any(|key| w.t(key).to_lowercase().contains(&query) || key.contains(&query));
            if !found {
                continue;
            }
            matches += 1;
        }
        if query.is_empty() {
            let group = match page {
                Page::General => Some("pref-nav-app"),
                Page::Game => Some("pref-nav-play"),
                Page::Community => Some("pref-nav-network"),
                _ => None,
            };
            if let Some(key) = group {
                let top = if page == Page::General { 2. } else { 14. };
                nav = nav.push(
                    container(label(w.t(key), 11.5, Color { a: 0.65, ..soft() }))
                        .padding(Padding { top, right: 12., bottom: 4., left: 12. }),
                );
            }
        }
        let active = if page == g.page {
            g.swap
        } else if Some(page) == g.previous {
            1. - g.swap
        } else {
            0.
        };
        nav = nav.push(option_row(
            row![
                glyph(icon, 18., ui::mix(soft(), theme::live(INK), active)),
                label(w.t(page.title()), 15., ui::mix(soft(), hot(), active))
            ]
            .spacing(12)
            .align_y(iced::Center),
            active,
            39.,
            Message::Page(page),
        ));
    }
    if !query.is_empty() && matches == 0 {
        nav = nav.push(ui::states::Notice::Empty(Icon::Search).view(
            w.t("prefs-empty"), None,
            Some(ui::states::action(w.t("clear"), Message::Search(String::new()))),
        ));
    }
    let links = iced::widget::scrollable(nav.width(Length::Fill))
        .id(iced::widget::Id::new("prefs-nav-scroll"))
        .direction(ui::hidden_bar())
        .style(ui::thin_scroll());
    let nav = container(column![search, links].spacing(14))
        .width(if narrow { 192. } else { 235. })
        .padding(14)
        .style(ui::box_faded(|_| card_surface(14.)));
    let slots: Vec<El<'a>> = Page::MENU
        .iter()
        .map(|&(page, _)| {
            if page == g.page {
                ui::fading(g.swap, || page_body(g))
            } else if g.previous == Some(page) && g.swap < 1. {
                let from = Ground {
                    page,
                    side: page.side(),
                    menu: None,
                    ..g.clone()
                };
                ui::inert(ui::fading(1. - g.swap, || page_body(&from)), true)
            } else {
                Space::new().into()
            }
        })
        .collect();
    let body = iced::widget::Stack::with_children(slots)
        .width(Length::Fill)
        .height(Length::Fill);
    let layout = container(row![nav, body].spacing(if narrow { 12. } else { 24. })).max_width(1120);
    container(layout)
        .center_x(Length::Fill)
        .height(Length::Fill)
        .padding(Padding {
            top: 4.,
            right: 20.,
            bottom: 8.,
            left: 20.,
        })
        .into()
}

fn page_body<'a>(g: &Ground<'a>) -> El<'a> {
    let w = g.words;
    let compact = g.width < 1090.;
    let scroll = |items: Element<'a, Message>| -> Element<'a, Message> {
        iced::widget::scrollable(container(items).padding(Padding::ZERO.bottom(20.)))
            .id(iced::widget::Id::new(g.page.title()))
            .height(Length::Fill)
            .width(Length::Fill)
            .direction(ui::hidden_bar())
            .style(ui::thin_scroll())
            .into()
    };
    let content = match g.page {
        Page::General => scroll(general(g)),
        Page::Appearance => scroll(appearance(g)),
        Page::Account => scroll(account_page(g)),
        Page::Game => scroll(game_page(g)),
        Page::Replays => scroll(replays_page(g)),
        Page::Sound => scroll(sound_page(g)),
        Page::Community => scroll(community_page(g)),
        Page::Witness => scroll(witness_page(g)),
        Page::Worker => scroll(worker_page(g)),
        Page::Storage => scroll(storage_page(g)),
        Page::About => scroll(about_page(g)),
        Page::Render | Page::Skins => {
            let (left, right) = if g.page == Page::Render {
                render_page(g)
            } else {
                skins(g)
            };
            if compact {
                scroll(column![right, left].spacing(16).into())
            } else {
                scroll(
                    row![
                        container(left).width(Length::FillPortion(55)),
                        container(right).width(Length::FillPortion(45)),
                    ]
                    .spacing(16)
                    .into(),
                )
            }
        }
        Page::All => scroll(Space::new().into()),
    };
    let mut title = row![
        label(w.t(g.page.title()), 26., INK),
        Space::new().width(Length::Fill),
    ]
    .height(44)
    .align_y(iced::Center);
    if matches!(
        g.page,
        Page::General | Page::Replays | Page::Skins | Page::Sound | Page::Render | Page::Witness
    ) {
        title = title.push(action(
            row![
                glyph(Icon::Undo, 18., soft()),
                label(w.t("pref-reset"), 15., INK),
            ]
            .spacing(12)
            .align_y(iced::Center),
            Message::ResetPage,
        ));
    }
    column![title, content]
        .spacing(16)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn community_group_title_only_shows_the_pinned_group() {
        let chats = [
            crate::bot::Chat { id: -1, title: "Video destination".into(), private: false, photo: false },
            crate::bot::Chat { id: -2, title: "Dossier".into(), private: false, photo: false },
            crate::bot::Chat { id: 3, title: "Direct".into(), private: true, photo: false },
        ];
        assert_eq!(community_group_title(&chats, Some(-2)), Some("Dossier"));
        assert_eq!(community_group_title(&chats, None), None);
        assert_eq!(community_group_title(&chats, Some(-4)), None);
        assert_eq!(community_group_title(&chats, Some(3)), None);
    }

    #[cfg(feature = "gpu-tests")]
    fn gallery_dir() -> std::path::PathBuf {
        // Keep the screenshots for manual inspection after the test exits.
        tempfile::Builder::new().prefix("dossier-settings-").tempdir().unwrap().keep()
    }

    #[cfg(feature = "gpu-tests")]
    #[test]
    #[ignore = "renders the settings gallery with a GPU"]
    fn compact_settings_gallery() {
        let root = gallery_dir();
        for lang in [Lang::Ru, Lang::En] {
            let (_, mut main) = crate::gallery::main_states(lang).into_iter().find(|(name, _)| name == "main-prefs").unwrap();
            main.settings.ui_scale = 150;
            let dir = root.join(lang.tag());
            std::fs::create_dir(&dir).unwrap();
            eprintln!("{}", dir.display());
            for (page, _) in Page::MENU {
                main.prefs_page = page;
                main.side = page.side();
                let shot = crate::gallery::snapshot_main(&main, iced::Size::new(1366., 696.)).unwrap();
                crate::gallery::write_snapshot(&shot, &dir.join(page.tag())).unwrap();
            }
        }
    }

    #[cfg(feature = "gpu-tests")]
    #[test]
    #[ignore = "renders the settings gallery with a GPU"]
    fn settings_gallery() {
        let (_, mut main) = crate::gallery::main_states(Lang::Ru)
            .into_iter()
            .find(|(name, _)| name == "main-prefs")
            .unwrap();
        main.width = 1280.;
        main.height = 820.;
        let dir = gallery_dir();
        eprintln!("{}", dir.display());
        for (page, _) in Page::MENU {
            main.prefs_page = page;
            main.side = page.side();
            let shot = crate::gallery::snapshot_main(&main, iced::Size::new(1280., 820.)).unwrap();
            crate::gallery::write_snapshot(&shot, &dir.join(page.tag())).unwrap();
        }
        // A scene must remain visible through the settings backdrop.
        main.prefs_page = Page::General;
        main.side = Page::General.side();
        let hash = main.chosen_entry().unwrap().map_hash.clone();
        main.behind_fade = iced::Animation::new(true);
        main.scenes.insert(
            hash,
            iced::widget::image::Handle::from_rgba(1, 1, vec![32, 164, 220, 255]),
        );
        let shot = crate::gallery::snapshot_main(&main, iced::Size::new(1280., 820.)).unwrap();
        let path = crate::gallery::write_snapshot(&shot, &dir.join("scene")).unwrap();
        let scene = ::image::open(path).unwrap().to_rgb8();
        let [r, _, b] = scene.get_pixel(20, scene.height() / 2).0;
        assert!(b > r, "the settings background hid the blue map scene");
    }

    #[test]
    fn all_settings_have_a_destination_and_restore_their_page() {
        for tile in APP.iter().chain(BOT.iter()) {
            assert!(
                Page::MENU.iter().any(|(page, _)| {
                    let (a, b) = page.columns();
                    a.contains(tile) || b.contains(tile)
                }),
                "missing {tile:?}"
            );
        }
        for (page, _) in Page::MENU {
            assert_eq!(Page::saved(page.tag()), page);
        }
        assert_eq!(Page::saved("bot"), Page::Account);
        assert_eq!(Page::saved(""), Page::General);
    }
}
