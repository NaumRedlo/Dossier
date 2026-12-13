use super::*;
use iced::widget::column;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Account,
    Game,
    Witness,
    Appearance,
    Replays,
    About,
    Skins,
    Sound,
    Render,
    Community,
    Worker,
    Storage,
    // Legacy board retained for the existing drag-and-drop gallery fixtures.
    All,
}

impl Page {
    const MENU: [(Self, Icon); 13] = [
        (Self::General, Icon::Sliders),
        (Self::Appearance, Icon::Eye),
        (Self::Account, Icon::Person),
        (Self::Game, Icon::Target),
        (Self::Replays, Icon::Play),
        (Self::Skins, Icon::Shapes),
        (Self::Sound, Icon::Volume),
        (Self::Render, Icon::Film),
        (Self::Community, Icon::People),
        (Self::Witness, Icon::Link),
        (Self::Worker, Icon::Gear),
        (Self::Storage, Icon::File),
        (Self::About, Icon::Help),
    ];

    fn title(self) -> &'static str {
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

    fn columns(self) -> (&'static [Tile], &'static [Tile]) {
        use Tile::*;
        match self {
            Self::General => (&[Language], &[]),
            Self::Appearance => (&[Look], &[Scene]),
            Self::Replays => (&[Play, Elements], &[Skins]),
            Self::About => (&[Builds], &[Videos]),
            Self::Account => (&[Account, Device], &[ThisDevice]),
            Self::Game => (&[Sources], &[]),
            Self::Witness => (&[Witness], &[Overlay]),
            Self::Skins => (&[Skins, Play, Elements], &[]),
            Self::Render => (&[Render, Videos, Elements], &[]),
            Self::Sound => (&[Sound], &[]),
            Self::Community => (&[Community], &[Receive, Chats]),
            Self::Worker => (&[Worker], &[]),
            Self::Storage => (&[Storage], &[Maps]),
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

fn panel<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(content)
        .width(Length::Fill)
        .padding([20, 24])
        .style(ui::box_faded(|_| surface(PAPER, 14.)))
        .into()
}

use iced::widget::slider;
use iced::{Border, Color};
const INK: Color = Color::from_rgb8(245, 238, 235);
const RED: Color = Color::from_rgb8(237, 51, 68);
const HOT: Color = Color::from_rgb8(255, 112, 122);
const ITEM: Color = Color::from_rgb8(33, 30, 34);
const SOFT: Color = Color::from_rgb8(188, 168, 169);
const PAPER: Color = Color::from_rgb8(13, 9, 14);
type El<'a> = Element<'a, Message>;
fn surface(c: Color, r: f32) -> iced::widget::container::Style {
    iced::widget::container::Style {
        background: Some(c.into()),
        border: Border::default().rounded(r),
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
fn note<'a>(s: String) -> El<'a> {
    text(s)
        .size(14)
        .color(ui::faded(SOFT))
        .font(theme::SANS)
        .into()
}
pub(super) fn action<'a>(content: impl Into<El<'a>>, msg: Message) -> El<'a> {
    button(content)
        .padding([9, 14])
        .style(ui::button_faded(|_, status| button::Style {
            background: Some(
                if status == button::Status::Hovered {
                    Color::from_rgb8(51, 45, 50)
                } else {
                    ITEM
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
fn option_row<'a>(inside: impl Into<El<'a>>, active: f32, h: f32, msg: Message) -> El<'a> {
    let line = container(Space::new())
        .width(3)
        .height(h - 14.)
        .style(ui::box_faded(move |_| surface(ui::dim(RED, active), 2.)));
    let body = container(inside)
        .padding([0, 8])
        .height(Length::Fill)
        .align_y(iced::Center)
        .width(Length::Fill);
    button(row![Space::new().width(5), line, body].align_y(iced::Center).height(h))
        .width(Length::Fill)
        .padding(0)
        .style(ui::button_faded(move |_, status| button::Style {
            background: Some(
                if active > 0. {
                    ui::dim(Color::from_rgb8(48, 17, 24), active)
                } else if status == button::Status::Hovered {
                    ITEM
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
    let mut list = column![label(title, 18., INK), Space::new().height(10)];
    for (i, r) in rows.into_iter().enumerate() {
        if i > 0 {
            list = list.push(
                container(Space::new())
                    .height(1)
                    .width(Length::Fill)
                    .style(ui::box_faded(|_| surface(Color::from_rgb8(25, 20, 25), 0.))),
            );
        }
        list = list.push(r);
    }
    container(list)
        .padding(Padding {
            left: 24.,
            right: 24.,
            top: 20.,
            bottom: 12.,
        })
        .width(Length::Fill)
        .style(ui::box_faded(|_| surface(PAPER, 14.)))
        .into()
}
pub(super) fn setting<'a>(name: String, detail: Option<String>, control: El<'a>) -> El<'a> {
    let mut copy = column![text(name)
        .size(15)
        .font(theme::SANS_SEMI)
        .color(ui::faded(INK))]
    .spacing(4)
    .width(Length::Fill);
    if let Some(detail) = detail {
        copy = copy.push(note(detail));
    }
    row![
        Space::new().height(58),
        container(copy).padding(Padding::ZERO.right(10)),
        control
    ]
    .width(Length::Fill)
    .align_y(iced::Center)
    .into()
}
pub(super) fn switch<'a>(g: &Ground<'a>, id: &str, on: bool, msg: Option<Message>) -> El<'a> {
    let track = iced::widget::canvas(ui::Track {
        k: mark_at(g, id, on),
        alpha: ui::fade(),
    })
    .width(42)
    .height(24);
    match msg {
        Some(m) => button(track)
            .padding(0)
            .style(theme::bare)
            .on_press(m)
            .into(),
        None => track.into(),
    }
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
    container(label(s, 15., SOFT))
        .padding([9, 12])
        .style(ui::box_faded(|_| surface(ITEM, 8.)))
        .into()
}
fn rail() -> impl Fn(&iced::Theme, slider::Status) -> slider::Style {
    let alpha = ui::fade();
    move |theme, status| {
        let mut style = slider::default(theme, status);
        let active = status != slider::Status::Active;
        style.handle.shape = slider::HandleShape::Rectangle {
            width: 12,
            border_radius: 5.into(),
        };
        style.rail.backgrounds = (
            ui::dim(if active { HOT } else { RED }, alpha).into(),
            ui::dim(Color::from_rgb8(61, 55, 62), alpha).into(),
        );
        style.rail.width = if active { 6. } else { 5. };
        style.rail.border = Border::default().rounded(4);
        style.handle.background = ui::dim(if active { Color::WHITE } else { INK }, alpha).into();
        style.handle.border_width = 0.;
        style
    }
}

pub(super) fn divided<'a>(content: El<'a>) -> El<'a> {
    column![
        container(Space::new())
            .height(1)
            .width(Length::Fill)
            .style(ui::box_faded(|_| surface(Color::from_rgb8(25, 20, 25), 0.))),
        content
    ]
    .into()
}

pub(super) fn level<'a>(
    name: String,
    value: String,
    shown: f32,
    steps: usize,
    on: impl Fn(f32) -> Message + 'a,
) -> El<'a> {
    let bar = slider(0.0..=1.0, shown, on)
        .step(1.0 / steps as f32)
        .width(148)
        .height(18)
        .style(rail());
    let readout = container(label(value, 15., INK)).align_right(64);
    divided(setting(
        name,
        None,
        row![bar, readout].spacing(6).align_y(iced::Center).into(),
    ))
}

pub(super) fn scale_row<'a>(g: &Ground<'a>) -> El<'a> {
    let w = g.words;
    let s = g.settings;
    let scale = g.scale_draft.unwrap_or_else(|| {
        if s.ui_scale == 0 {
            ui::auto_scale()
        } else {
            s.ui_scale
        }
    });
    // Keep the handle under the pointer. The window adopts the scale on release.
    let shown = crate::settings::scale_fraction(scale);
    let bar = slider(0.0..=1.0, shown, Message::Scale)
        .step(1.0 / (crate::settings::SCALE_MOST - crate::settings::SCALE_LEAST) as f32)
        .width(148)
        .height(18)
        .on_release(Message::ScaleDone)
        .style(rail());
    setting(
        w.t("scale"),
        Some(w.t("pref-size-note")),
        row![bar, container(label(format!("{scale}%"), 15., INK)).align_right(54)]
            .spacing(6)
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
        110.,
        |i| Message::PickLang(if i == 0 { Lang::Ru } else { Lang::En }),
    );
    let start = dropdown(
        g,
        "start",
        vec![w.t("replays"), w.t("videos"), w.t("community")],
        s.start_page.min(2) as usize,
        202.,
        |i| Message::Startup(i as u8),
    );
    let channel = dropdown(
        g,
        "channel",
        vec![w.t("pref-stable"), w.t("pref-test")],
        usize::from(s.preview_updates),
        146.,
        |i| Message::PreviewUpdates(i == 1),
    );
    column![
        block(
            w.t("look-tile"),
            vec![
                setting(w.t("pref-lang"), None, lang),
                scale_row(g),
                setting(w.t("pref-start"), None, start)
            ]
        ),
        block(
            w.t("pref-behavior"),
            vec![
                setting(
                    w.t("pref-autorun"),
                    None,
                    match g.autostart {
                        Some(on) => switch(g, "autostart", on, Some(Message::Autostart(!on))),
                        None => iced::widget::tooltip(
                            switch(g, "autostart", false, None),
                            note(w.t("pref-autorun-info")),
                            iced::widget::tooltip::Position::Left,
                        )
                        .style(theme::slab)
                        .padding(10)
                        .into(),
                    },
                ),
                setting(
                    w.t("pref-tray"),
                    Some(w.t("pref-tray-note")),
                    switch(
                        g,
                        "close-to-tray",
                        s.close_to_tray,
                        Some(Message::CloseToTray(!s.close_to_tray))
                    )
                ),
                setting(
                    w.t("pref-background"),
                    Some(w.t("pref-background-note")),
                    switch(
                        g,
                        "pause",
                        s.pause_unfocused,
                        Some(Message::PauseUnfocused(!s.pause_unfocused))
                    )
                )
            ]
        ),
        block(
            w.t("builds"),
            vec![setting(w.t("pref-channel"), None, channel)]
        )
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
        None => container(note(g.words.t(if g.preview_failed {
            "prefs-unavailable"
        } else if g.preview_title.is_none() {
            "prefs-no-replay"
        } else {
            "prefs-loading"
        })))
        .center(Length::Fill)
        .into(),
    };
    let (x, y) = s.render_size();
    let title = if g.page == Page::Render {
        format!("{x} × {y} · {} FPS · H.264", s.render_fps)
    } else {
        skin
    };
    let height = if g.width < 1060. { 145. } else { 190. };
    let body = column![
        label(g.words.t("prefs-preview"), 18., INK),
        Space::new().height(16),
        container(picture)
            .width(Length::Fill)
            .height(height)
            .style(ui::box_faded(|_| surface(Color::from_rgb8(14, 14, 18), 8.))),
        Space::new().height(16),
        label(ui::shortened(title, 36), 15., INK),
        Space::new().height(4),
        note(ui::shortened(
            g.preview_title.unwrap_or_default().to_owned(),
            42
        ))
    ];
    container(body)
        .width(Length::Fill)
        .padding(20)
        .style(ui::box_faded(|_| surface(PAPER, 14.)))
        .into()
}
fn skins<'a>(g: &Ground<'a>) -> (El<'a>, El<'a>) {
    let s = g.settings;
    let w = g.words;
    let mut list = column![].spacing(6);
    let mut folders: Vec<_> = std::iter::once(None)
        .chain(g.skins.iter().map(Some))
        .collect();
    folders.sort_by_key(|path| *path != s.skin.as_ref());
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
            Some(face) => crate::media::picture(face.clone())
                .opacity(ui::fade())
                .width(36)
                .height(36)
                .into(),
            None => container(label("1", 16., INK))
                .center(36)
                .style(ui::box_faded(|_| {
                    surface(Color::from_rgb8(32, 54, 80), 18.)
                }))
                .into(),
        };
        let mut line = row![
            img,
            label(ui::shortened(name, 32), 15., if on { HOT } else { INK })
        ]
        .spacing(12)
        .align_y(iced::Center);
        if on {
            line = line.push(glyph(Icon::Check, 18., INK));
        }
        list = list.push(option_row(
            line,
            if on { 1. } else { 0. },
            62.,
            Message::Skin(folder.cloned()),
        ));
    }
    let installed = container(
        column![
            label(w.t("prefs-skins"), 18., INK),
            iced::widget::scrollable(list.width(Length::Fill))
                .height(266)
                .direction(ui::hidden_bar())
        ]
        .spacing(10),
    )
    .padding(Padding {
        left: 24.,
        right: 24.,
        top: 20.,
        bottom: 18.,
    })
    .width(Length::Fill)
    .style(ui::box_faded(|_| surface(PAPER, 14.)));
    let trail = s.effect(Effect::CursorTrail);
    let elements = block(
        w.t("pref-parts"),
        vec![
            setting(
                w.t("pref-cursor"),
                None,
                switch(
                    g,
                    "skin-cursor",
                    s.skin_cursor,
                    Some(Message::SkinCursor(!s.skin_cursor)),
                ),
            ),
            setting(
                w.t("cursor-trail"),
                None,
                switch(
                    g,
                    Effect::CursorTrail.tag(),
                    trail,
                    Some(Message::Effect(Effect::CursorTrail, !trail)),
                ),
            ),
            setting(
                w.t("hitsounds"),
                None,
                switch(
                    g,
                    "skin-sounds",
                    s.skin_sounds,
                    Some(Message::SkinSounds(!s.skin_sounds)),
                ),
            ),
        ],
    );
    let uses = block(
        w.t("pref-use"),
        vec![
            setting(
                w.t("pref-in-replays"),
                None,
                switch(
                    g,
                    "skin-replays",
                    s.skin_replays,
                    Some(Message::SkinReplays(!s.skin_replays)),
                ),
            ),
            setting(
                w.t("pref-in-watch"),
                None,
                switch(
                    g,
                    "skin-watch",
                    s.skin_watch,
                    Some(Message::SkinWatch(!s.skin_watch)),
                ),
            ),
            setting(
                w.t("pref-in-video"),
                None,
                switch(
                    g,
                    "skin-export",
                    s.skin_export,
                    Some(Message::SkinExport(!s.skin_export)),
                ),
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
            setting(w.t("pref-resolution"), None, res),
            setting(w.t("render-frames"), None, fps),
            setting(w.t("pref-codec"), None, fixed("H.264")),
            setting(w.t("pref-quality"), None, quality),
        ],
    );
    let processing = block(
        w.t("pref-processing"),
        vec![
            setting(
                w.t("pref-gpu"),
                Some(w.t("pref-gpu-note")),
                switch(
                    g,
                    "render-gpu",
                    s.render_gpu,
                    Some(Message::RenderGpu(!s.render_gpu)),
                ),
            ),
            setting(
                w.t("pref-audio"),
                None,
                switch(
                    g,
                    "export-audio",
                    s.export_audio,
                    Some(Message::ExportAudio(!s.export_audio)),
                ),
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
    let export = block(
        w.t("pref-export"),
        vec![
            setting(w.t("pref-format"), None, fixed("MP4")),
            setting(
                w.t("pref-folder"),
                Some(ui::shortened(folder, 26)),
                button(glyph(Icon::File, 18., SOFT))
                    .style(theme::bare)
                    .on_press(Message::PickRenders)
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
            glyph(Icon::Search, 18., SOFT),
            text_input(&w.t("prefs-find"), g.query)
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
    .style(ui::box_faded(|_| surface(ITEM, 8.)));
    let mut nav = column![];
    let query = g.query.trim().to_lowercase();
    let mut matches = 0;
    for (page, icon) in Page::MENU {
        let keys: &[&str] = match page {
            Page::Appearance => &[
                "look-tile",
                "scale-to-monitor",
                "scene-tile",
                "map-backdrop",
                "pool-hints",
                "auto-fetch-maps",
                "badge-heading",
            ],
            Page::About => &["builds", "videos", "update", "ffmpeg", "render-cpu"],
            Page::Replays => &[
                "play-tile",
                "elements-tile",
                "hud",
                "skins-folder",
                "add-skin",
                "cursor-size",
                "meter-size",
                "background-blur",
                "background-dim",
            ],
            Page::General => &[
                "pref-lang",
                "pref-start",
                "pref-channel",
                "pref-background",
                "pref-autorun",
                "pref-behavior",
                "pref-tray",
                "look-tile",
                "language",
                "scale",
                "builds",
            ],
            Page::Skins => &[
                "pref-use",
                "pref-in-watch",
                "pref-in-replays",
                "pref-in-video",
                "pref-cursor",
                "cursor-trail",
                "hitsounds",
                "prefs-skins",
            ],
            Page::Render => &[
                "pref-resolution",
                "render-frames",
                "pref-quality",
                "pref-codec",
                "pref-processing",
                "pref-gpu",
                "pref-audio",
                "pref-export",
                "pref-format",
                "pref-folder",
            ],
            Page::Account => &[
                "sign-in",
                "sign-out",
                "link-telegram",
                "device-tile",
                "this-device",
                "unlink",
            ],
            Page::Game => &[
                "sources",
                "exported-only",
                "add-folder",
                "scene-tile",
                "map-backdrop",
                "live-replay",
                "pause-unfocused",
                "auto-flip",
            ],
            Page::Witness => &[
                "witness-tile",
                "witness-history",
                "witness-on",
                "witness-run",
                "witness-keep-failed",
                "witness-overlay",
                "overlay-tile",
                "overlay-scale",
            ],
            Page::Sound => &[
                "music",
                "hitsounds",
                "spectator-music",
                "spectator-hitsounds",
                "player-sound",
                "preview-sound",
            ],
            Page::Community => &[
                "videos-go-to",
                "accept-tile",
                "group-chat",
                "people-everyone",
                "share-replays",
                "chat-pinned",
            ],
            Page::Worker => &["worker-take", "worker-cache", "worker-about"],
            Page::Storage => &[
                "storage-cache",
                "storage-maps",
                "storage-videos",
                "storage-skins",
                "maps-and-cache",
                "cache",
            ],
            Page::All => unreachable!(),
        };
        if !query.is_empty() {
            let found =
                (matches!(page, Page::Replays)
                    && Effect::ALL
                        .into_iter()
                        .any(|e| w.t(e.tag()).to_lowercase().contains(&query)))
                    || page.tag().contains(&query)
                    || keys.iter().copied().chain([page.title()]).any(|key| {
                        w.t(key).to_lowercase().contains(&query) || key.contains(&query)
                    });
            if !found {
                continue;
            }
            matches += 1;
        }
        if query.is_empty() && matches!(page, Page::Game | Page::Community | Page::About) {
            nav = nav.push(Space::new().height(24));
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
                glyph(icon, 18., Color::from_rgb8(205, 201, 202)),
                label(w.t(page.title()), 15., ui::mix(SOFT, HOT, active))
            ]
            .spacing(12)
            .align_y(iced::Center),
            active,
            39.,
            Message::Page(page),
        ));
    }
    if !query.is_empty() && matches == 0 {
        nav = nav.push(
            text(w.t("prefs-empty"))
                .font(theme::SANS)
                .size(14)
                .color(ui::faded(MUTED)),
        );
    }
    let links = iced::widget::scrollable(nav.width(Length::Fill))
        .direction(ui::hidden_bar())
        .style(ui::thin_scroll);
    let nav = container(column![search, links].spacing(14))
        .width(if narrow { 192. } else { 235. })
        .padding(14)
        .style(ui::box_faded(|_| surface(PAPER, 14.)));
    let current = ui::fading(g.swap, || page_body(g));
    let previous = match g.previous {
        Some(page) if g.swap < 1. && page != Page::All => {
            let from = Ground {
                page,
                side: page.side(),
                menu: None,
                ..g.clone()
            };
            ui::inert(ui::fading(1. - g.swap, || page_body(&from)), true)
        }
        _ => Space::new().into(),
    };
    let body = iced::widget::stack![current, previous]
        .width(Length::Fill)
        .height(Length::Fill);
    let layout = container(row![nav, body].spacing(if narrow { 12. } else { 24. })).max_width(1120);
    container(layout)
        .center_x(Length::Fill)
        .height(Length::Fill)
        .padding(Padding {
            top: 24.,
            right: 20.,
            bottom: 8.,
            left: 20.,
        })
        .into()
}

fn section<'a>(g: &Ground<'a>, tile: Tile) -> El<'a> {
    let w = g.words;
    let cmd = |key: &str, msg| action(label(w.t(key), 15., INK), msg);
    match tile {
        Tile::Device => {
            let input = text_input("", g.renaming.unwrap_or(&g.settings.device))
                .on_input(Message::Rename)
                .on_submit(Message::RenameDone)
                .font(theme::SANS_SEMI)
                .size(15)
                .padding([9, 12])
                .width(210)
                .style(theme::field_faded(ui::fade()));
            block(
                w.t("device-tile"),
                vec![setting(g.machine_name.clone(), None, input.into())],
            )
        }
        Tile::Account if g.settings.token.is_empty() => panel(
            row![
                label(w.t("prefs-account"), 18., INK),
                ui::grow(),
                cmd("prefs-login", Message::SignIn)
            ]
            .align_y(iced::Center),
        ),
        Tile::Maps | Tile::Videos => {
            let (title, count, size, open, extra) = if tile == Tile::Maps {
                (
                    "maps-and-cache",
                    g.maps,
                    format!(
                        "{} · {} {}",
                        w.mb(g.maps_size),
                        w.t("cache"),
                        w.mb(g.cache_size)
                    ),
                    Message::OpenMaps,
                    cmd("clear", Message::ClearCache),
                )
            } else {
                (
                    "videos",
                    g.videos,
                    w.mb(g.videos_size),
                    Message::OpenRenders,
                    cmd("change", Message::PickRenders),
                )
            };
            block(
                w.t(title),
                vec![setting(
                    count.to_string(),
                    Some(size),
                    row![cmd("in-folder", open), extra].spacing(8).into(),
                )],
            )
        }
        _ => panel(one(g, tile)),
    }
}

fn page_body<'a>(g: &Ground<'a>) -> El<'a> {
    let w = g.words;
    let (first, second) = g.page.columns();
    let tiles = || {
        let mut group = column![].spacing(16).width(Length::Fill);
        for &tile in first.iter().chain(second) {
            if g.settings.token.is_empty()
                && matches!(tile, Tile::ThisDevice | Tile::Receive | Tile::Chats)
            {
                continue;
            }
            group = group.push(section(g, tile));
            if tile == Tile::Videos {
                group = group.push(panel(slide(
                    g,
                    "cpu",
                    w.t("render-cpu"),
                    format!("{} %", g.settings.cpu_share),
                    at(g.settings.cpu_share, &CPU_SHARES),
                    stops(&CPU_SHARES),
                    Message::Cpu,
                )));
            }
        }
        group
    };
    let compact = g.width < 1090.;
    let scroll = |items: Element<'a, Message>| -> Element<'a, Message> {
        iced::widget::scrollable(container(items).padding(Padding::ZERO.bottom(20.)))
            .id(iced::widget::Id::new(g.page.title()))
            .height(Length::Fill)
            .width(Length::Fill)
            .direction(ui::hidden_bar())
            .style(ui::thin_scroll)
            .into()
    };
    let content = match g.page {
        Page::General => scroll(general(g)),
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
                        container(right).width(Length::FillPortion(45))
                    ]
                    .spacing(16)
                    .into(),
                )
            }
        }
        _ => scroll(tiles().into()),
    };
    let mut title = row![
        label(w.t(g.page.title()), 26., INK),
        Space::new().width(Length::Fill)
    ]
    .height(44)
    .align_y(iced::Center);
    if matches!(g.page, Page::General | Page::Skins | Page::Render) {
        title = title.push(action(
            row![
                glyph(Icon::Undo, 18., SOFT),
                label(w.t("pref-reset"), 15., INK)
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
        let dir = std::env::temp_dir().join("dossier-settings");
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
