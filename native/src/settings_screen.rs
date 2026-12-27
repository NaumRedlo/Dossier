use std::path::PathBuf;

#[path = "settings_screen_layout.rs"]
mod layout;
pub use layout::Page;

use crate::button::{self, button};
use iced::widget::{column, container, row, text, text_input, Space};
use crate::glyphs::{glyph, Icon};
use iced::{Element, Length, Padding};

use crate::lang::{Lang, Words};
use crate::settings::{Effect, Settings, CPU_SHARES, CRFS, CURSOR_SIZES, HEIGHTS, METER_SIZES, RATES, WORKER_CACHE_LIMITS};
use crate::sources::{self, Kind, Source};
use crate::theme::{self, ACCENT, FAINT, INK, MUTED};
use crate::ui;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    App,
    Bot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tile {
    Render,
    Language,
    Look,
    Device,
    Scene,
    Sources,
    Skins,
    Sound,
    Play,
    Elements,
    Videos,
    Maps,
    Storage,
    Builds,
    Witness,
    Overlay,
    Account,
    Chats,
    Receive,
    Community,
    Worker,
    ThisDevice,
}

impl Tile {
    pub fn tag(self) -> &'static str {
        match self {
            Tile::Render => "render",
            Tile::Language => "language",
            Tile::Look => "look",
            Tile::Device => "device",
            Tile::Scene => "scene",
            Tile::Sources => "sources",
            Tile::Skins => "skins",
            Tile::Sound => "sound",
            Tile::Play => "play",
            Tile::Elements => "elements",
            Tile::Videos => "videos",
            Tile::Maps => "maps",
            Tile::Storage => "storage",
            Tile::Builds => "builds",
            Tile::Witness => "witness",
            Tile::Overlay => "overlay",
            Tile::Account => "account",
            Tile::Chats => "chats",
            Tile::Receive => "receive",
            Tile::Community => "community",
            Tile::Worker => "worker",
            Tile::ThisDevice => "this-device",
        }
    }

    pub fn of(tag: &str) -> Option<Tile> {
        APP.iter().chain(BOT.iter()).copied().find(|tile| tile.tag() == tag)
    }
}

pub const APP: [Tile; 16] = [
    Tile::Elements,
    Tile::Overlay,
    Tile::Look,
    Tile::Scene,
    Tile::Render,
    Tile::Play,
    Tile::Builds,
    Tile::Skins,
    Tile::Storage,
    Tile::Witness,
    Tile::Sources,
    Tile::Sound,
    Tile::Maps,
    Tile::Videos,
    Tile::Device,
    Tile::Language,
];

pub const BOT: [Tile; 6] = [Tile::Community, Tile::Worker, Tile::ThisDevice, Tile::Receive, Tile::Chats, Tile::Account];

pub fn order(kept: &[String], all: &[Tile]) -> Vec<Tile> {
    let mut out: Vec<Tile> = kept.iter().filter_map(|tag| Tile::of(tag)).filter(|tile| all.contains(tile)).collect();
    for tile in all {
        if !out.contains(tile) {
            out.push(*tile);
        }
    }
    out
}

pub fn moved(kept: &[String], all: &[Tile], what: Tile, before: Option<Tile>) -> Vec<String> {
    let mut list = order(kept, all);
    list.retain(|tile| *tile != what);
    let at = before.and_then(|edge| list.iter().position(|tile| *tile == edge)).unwrap_or(list.len());
    list.insert(at.min(list.len()), what);
    list.iter().map(|tile| tile.tag().to_owned()).collect()
}

#[derive(Clone)]
pub struct Ground<'a> {
    pub words: &'a Words,
    pub analyzing_folder: bool,
    pub settings: &'a Settings,
    pub machine: ui::Machine,
    pub machine_name: String,
    pub side: Side,
    pub page: Page,
    pub previous: Option<Page>,
    pub menu: Option<&'a Menu>,
    pub query: &'a str,
    pub preview_frame: Option<&'a crate::film::Frame>,
    pub preview_failed: bool,
    pub preview_title: Option<&'a str>,
    pub width: f32,
    pub subscribed: bool,
    pub replays: usize,
    pub videos: usize,
    pub videos_size: u64,
    pub maps: usize,
    pub maps_size: u64,
    pub cache_size: u64,
    pub storage: &'a Storage,
    pub ffmpeg: Option<String>,
    pub ffmpeg_found: bool,
    pub ffmpeg_install: &'a crate::first_run::Fetch,
    pub account: Option<&'a crate::bot::Me>,
    pub osu_name: Option<&'a str>,
    pub badge: Option<&'a crate::bot::Badge>,
    pub avatar: Option<&'a iced::widget::image::Handle>,
    pub chats: &'a [crate::bot::Chat],
    pub chat_faces: &'a std::collections::HashMap<i64, iced::widget::image::Handle>,
    pub renaming: Option<&'a String>,
    pub skins: &'a [PathBuf],
    pub skin_faces: &'a std::collections::HashMap<PathBuf, iced::widget::image::Handle>,
    pub marks: &'a std::collections::HashMap<String, f32>,
    pub slides: &'a std::collections::HashMap<String, (f32, f32)>,
    pub came: f32,
    pub swap: f32,
    pub swap_from: f32,
    pub update: &'a crate::updates::State,
    pub update_waits: bool,
    pub worker: Option<&'a crate::worker::Step>,
    pub worker_last: Option<&'a crate::worker::Step>,
    pub worker_journal: &'a crate::worker::journal::Journal,
    pub worker_done: u32,
    pub worker_back: u32,
    pub donated: usize,
    pub tray: bool,
    pub autostart: Option<bool>,
    pub build: &'static str,
    pub pin: Option<&'a crate::community::wire::Pin>,
    pub now_unix: i64,
    pub link: crate::bot::Link,
    pub farm: Option<&'a crate::bot::Farm>,
    pub scale_draft: Option<u32>,
    pub accept: crate::inbox::Accept,
    pub accept_ready: bool,
    pub accept_unregistered: bool,
    pub share_replays: Option<&'a crate::mixed::State>,
    pub witness: &'a crate::witness::Seen,
}

#[derive(Debug, Clone, Copy)]
pub struct Menu {
    pub id: &'static str,
    pub selected: usize,
    pub cursor: Option<usize>,
    pub count: usize,
    pub choose: fn(usize) -> Message,
}

#[derive(Debug, Clone)]
pub enum Message {
    Menu(Option<Menu>),
    ResetPage,
    Startup(u8),
    PreviewUpdates(bool),
    SkinReplays(bool),
    SkinWatch(bool),
    SkinExport(bool),
    SkinCursor(bool),
    ExportAudio(bool),
    Page(Page),
    Search(String),
    Side(Side),
    MapBackdrop(bool),
    WinterTheme(bool),
    Subscribe,
    PickLang(Lang),
    Rename(String),
    RenameDone,
    Scene(bool),
    PauseUnfocused(bool),
    Donate(bool),
    AutoFlip(bool),
    Height(f32),
    Rate(f32),
    Crf(f32),
    Cpu(f32),
    Scale(f32),
    ScaleDone,
    ExportedOnly(bool),
    AutoScale(bool),
    CloseToTray(bool),
    Autostart(bool),
    PoolHints(bool),
    AutoFetchMaps(bool),
    ShowBadge(bool),
    ShowTitle(bool),
    WearTitle(String),
    WitnessRun(bool),
    WitnessAgree,
    WitnessDecline,
    WitnessAskTap,
    Witness(bool),
    WitnessOverlay(bool),
    WitnessFailed(bool),
    RenderGpu(bool),
    VideoBoardChat(bool),
    OverlayScale(f32),
    OverlayShows(&'static str, bool),
    WitnessHistory(bool),
    PeopleEveryone(bool),
    Pin(i64),
    Source(usize, bool),
    RemoveSource(usize),
    AddFolder,
    FolderPicked(Option<PathBuf>),
    Added(Option<Source>),
    OpenRenders,
    PickRenders,
    PickedRenders(Option<PathBuf>),
    OpenMaps,
    ClearCache,
    OpenData,
    ClearAppCache,
    CheckBuild,
    Update,
    WhatsNew,
    QuietUpdates(bool),
    GetFfmpeg,
    Chat(i64),
    Worker(bool),
    WorkerHistory(bool, usize),
    WorkerDetails(Option<usize>),
    WorkerCache(f32),
    Skin(Option<PathBuf>),
    MoveSkin(PathBuf, Option<PathBuf>),
    AskDeleteSkin(PathBuf),
    KeepSkin,
    DeleteSkin,
    SkinDeleteTap,
    RescanSkins,
    OpenSkin,
    AddSkin,
    MoreSkins,
    AddedSkin(Option<PathBuf>),
    OpenSkinsFolder,
    Music(f32),
    SpectatorMusic(f32),
    SpectatorHitsounds(f32),
    Dim(f32),
    Blur(f32),
    Hud(bool),
    CursorGrows(bool),
    Effect(Effect, bool),
    CursorSize(f32),
    MeterSize(f32),
    MapSounds(bool),
    SkinSounds(bool),
    Hitsounds(f32),
    PlayerLevel(f32),
    PreviewLevel(f32),
    Unlink,
    SignIn,
    SignOut,
    Accept(crate::inbox::Accept),
    ShareReplays(bool),
    LinkTelegram,
    Moved(Tile, Option<Tile>),
}

pub fn view<'a>(ground: &Ground<'a>) -> Element<'a, Message> {
    if ground.page != Page::All {
        return layout::view(ground);
    }
    let (kept, all) = match ground.side {
        Side::App => (&ground.settings.tiles_app, &APP[..]),
        Side::Bot => (&ground.settings.tiles_bot, &BOT[..]),
    };
    let swap = ground.swap.clamp(0.0, 1.0);
    let tiles = order(kept, all);
    let board = ui::fading(swap, || {
        let pieces: Vec<(Tile, Element<'a, Message>)> = tiles
            .iter()
            .enumerate()
            .map(|(at, tile)| (*tile, card(ground, *tile, arrival(ground.came, at, tiles.len()))))
            .collect();
        Element::from(ui::grown(crate::board::board(pieces, 10.0, Message::Moved).solid(theme::palette().slab_solid), iced::Point::new(0.5, 0.0), 0.0, 1.0))
    });
    let grid = container(board).padding(Padding { top: 4.0, right: 40.0, bottom: 28.0, left: 40.0 });
    let rolled = iced::widget::scrollable(grid)
        .id(iced::widget::Id::new("settings-tiles"))
        .anchor_y(iced::widget::scrollable::Anchor::Start)
        .style(ui::thin_scroll())
        .direction(ui::hidden_bar())
        .width(Length::Fill)
        .height(Length::Fill);
    let rolled = crate::glide::brim(crate::glide::edged(rolled, iced::widget::Id::new("settings-tiles"))).bottom();
    column![rolled].width(Length::Fill).height(Length::Fill).into()
}

fn arrival(came: f32, at: usize, count: usize) -> f32 {
    let step = if count > 1 { (0.7 / (count - 1) as f32).min(0.09) } else { 0.0 };
    (came * 1.7 - step * at as f32).clamp(0.0, 1.0)
}

fn card<'a>(ground: &Ground<'a>, tile: Tile, late: f32) -> Element<'a, Message> {
    let k = (ui::fade() * late).clamp(0.0, 1.0);
    let inside: Element<'a, Message> = ui::fading(late.clamp(0.0, 1.0).powf(2.2), || one(ground, tile));
    let card: Element<'a, Message> = container(inside).padding([14, 16]).style(ui::box_at(theme::slab, k.powf(0.6))).into();
    ui::grown(card, iced::Point::new(0.5, 0.5), 0.0, 0.96 + 0.04 * late).into()
}

pub fn machine_name() -> String {
    static NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    NAME.get_or_init(|| {
        #[cfg(target_os = "macos")]
        let found = crate::checks::quiet("sysctl")
            .args(["-n", "hw.model"])
            .output()
            .ok()
            .and_then(|out| String::from_utf8(out.stdout).ok());
        #[cfg(target_os = "linux")]
        let found = std::fs::read_to_string("/sys/devices/virtual/dmi/id/product_name")
            .ok()
            .or_else(|| std::fs::read_to_string("/etc/hostname").ok());
        #[cfg(target_os = "windows")]
        let found = std::env::var("COMPUTERNAME").ok();
        #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
        let found = None;
        found
            .and_then(|name| name.lines().next().map(str::trim).filter(|name| !name.is_empty()).map(str::to_owned))
            .unwrap_or_else(crate::settings::device_name)
    })
    .clone()
}

fn tongue<'a>(ground: &Ground<'a>, lang: Lang, name: &str, on: bool) -> Element<'a, Message> {
    let id = if lang == Lang::Ru { "lang-ru" } else { "lang-en" };
    let k = mark_at(ground, id, on);
    let face = ui::flag(if lang == Lang::Ru { ui::Lang::Ru } else { ui::Lang::En }, on, k, 28.0);
    let words = text(name.to_owned())
        .font(theme::SANS_SEMI)
        .size(theme::CAPTION)
        .wrapping(text::Wrapping::None)
        .color(ui::faded(if on { INK } else { MUTED }));
    button(row![face, words].spacing(10).align_y(iced::Center))
        .padding([2, 2])
        .style(ui::button_faded(theme::bare))
        .on_press(Message::PickLang(lang))
        .into()
}

fn first_letter(name: &str) -> String {
    name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default()
}

fn chat_photo<'a>(handle: &iced::widget::image::Handle, _selected: f32) -> Element<'a, Message> {
    iced::widget::image(crate::crops::circle(handle))
        .content_fit(iced::ContentFit::Fill)
        .width(28.)
        .height(28.)
        .opacity(ui::fade())
        .into()
}

fn chat_line<'a>(
    ground: &Ground<'a>,
    chat: &crate::bot::Chat,
    face: Option<&iced::widget::image::Handle>,
    under: String,
    on: bool,
    (mark, press): (&str, Message),
) -> Element<'a, Message> {
    let k = mark_at(ground, &format!("{mark}-{}", chat.id), on);
    let mark: Element<'a, Message> = match face {
        Some(handle) => chat_photo(handle, k),
        None => ui::mark(if chat.private { "@" } else { "#" }, on, k, 28.0),
    };
    let words = column![
        text(chat.title.clone()).font(theme::SANS_SEMI).size(if ground.page == Page::All { theme::CAPTION } else { 15. }).wrapping(text::Wrapping::None).color(ui::faded(INK)),
        text(under).font(theme::SANS).size(if ground.page == Page::All { 11. } else { 14. }).wrapping(text::Wrapping::None).color(ui::faded(MUTED)),
    ]
    .spacing(1);
    button(row![mark, words].spacing(10).align_y(iced::Center))
        .padding([2, 2])
        .style(ui::button_faded(theme::bare))
        .on_press(press)
        .into()
}

fn mark_at(ground: &Ground<'_>, id: &str, on: bool) -> f32 {
    ground.marks.get(id).copied().unwrap_or(if on { 1.0 } else { 0.0 })
}

fn slide<'a>(ground: &Ground<'a>, id: &'static str, label: String, value: String, at: f32, stops: Vec<f32>, on: impl Fn(f32) -> Message + 'a) -> Element<'a, Message> {
    if ground.page != Page::All {
        let steps = if stops.is_empty() { 100 } else { stops.len() + 1 };
        return layout::level(label, value, at, steps, on);
    }
    let (shown, snap) = ground.slides.get(id).copied().unwrap_or((at, 1.0));
    ui::steps(label, value, at, shown, snap, stops, on)
}

fn head<'a>(w: &Words, key: &str) -> Element<'a, Message> {
    container(layout::label(w.t(key), 18., INK))
        .padding(Padding { top: 2.0, right: 0.0, bottom: 12.0, left: 1.0 })
        .into()
}

fn head_told<'a>(w: &Words, key: &str, words: String) -> Element<'a, Message> {
    container(ui::told(layout::label(w.t(key), 18., INK), words, 15.0))
        .padding(Padding { top: 2.0, right: 0.0, bottom: 12.0, left: 1.0 })
        .into()
}

fn line<'a>(ground: &Ground<'a>, id: &str, glyph: &str, name: String, under: String, on: bool, press: Option<Message>) -> Element<'a, Message> {
    if ground.page == Page::Game && id != "add-folder" {
        return layout::setting(name, Some(under), layout::switch(ground, id, on, press));
    }
    let k = mark_at(ground, id, on);
    let mut words = column![
        container(text(name).font(theme::SANS_SEMI).size(if ground.page == Page::All { theme::CAPTION } else { 15. }).wrapping(text::Wrapping::None).color(ui::faded(INK)))
            .width(Length::Fill)
            .clip(true),
    ]
    .spacing(1)
    .width(Length::Fill);
    if !under.is_empty() {
        words = words.push(
            container(text(under).font(theme::SANS).size(if ground.page == Page::All { 11. } else { 14. }).wrapping(text::Wrapping::WordOrGlyph).color(ui::faded(MUTED)))
                .width(Length::Fill)
                .clip(true),
        );
    }
    let inside = row![ui::mark(glyph, on, k, 28.0), words].spacing(10).align_y(iced::Center).width(Length::Fill);
    match press {
        Some(message) => button(inside).width(Length::Fill).padding([2, 2]).style(ui::button_faded(theme::bare)).on_press(message).into(),
        None => container(inside).width(Length::Fill).padding([2, 2]).into(),
    }
}

fn icon_line<'a>(ground: &Ground<'a>, id: &str, icon: Icon, name: String, under: String, on: bool, press: Option<Message>) -> Element<'a, Message> {
    let k = mark_at(ground, id, on);
    let disc = ui::mark(" ", on, k, 28.0);
    let face = iced::widget::stack![disc, container(glyph(icon, 15.0, if on { iced::Color::WHITE } else { MUTED })).center(28.0)].width(28.0).height(28.0);
    let words = column![
        text(name).font(theme::SANS_SEMI).size(if ground.page == Page::All { theme::CAPTION } else { 15. }).wrapping(text::Wrapping::None).color(ui::faded(INK)),
        text(under).font(theme::SANS).size(if ground.page == Page::All { 11. } else { 14. }).wrapping(text::Wrapping::WordOrGlyph).color(ui::faded(MUTED)),
    ]
    .spacing(1)
    .width(Length::Fill);
    let inside = row![face, words].spacing(10).align_y(iced::Center).width(Length::Fill);
    match press {
        Some(message) => button(inside).width(Length::Fill).padding([2, 2]).style(ui::button_faded(theme::bare)).on_press(message).into(),
        None => container(inside).width(Length::Fill).padding([2, 2]).into(),
    }
}

fn pill<'a>(ground: &Ground<'a>, id: &str, name: String, on: bool, press: Message) -> Element<'a, Message> {
    switch_row(ground, id, name, None, on, Some(press))
}

fn chip<'a>(ground: &Ground<'a>, id: &str, name: String, on: bool, press: Message) -> Element<'a, Message> {
    switch_sized(ground, id, name, None, None, on, Some(press), false)
}

fn pill_told<'a>(ground: &Ground<'a>, id: &str, name: String, told: String, on: bool, press: Message) -> Element<'a, Message> {
    switch_sized(ground, id, name, None, Some(told), on, Some(press), true)
}

fn pill_tagged<'a>(ground: &Ground<'a>, id: &str, name: String, tag: String, on: bool, press: Message) -> Element<'a, Message> {
    switch_row(ground, id, name, Some(tag), on, Some(press))
}

fn switch_row<'a>(ground: &Ground<'a>, id: &str, name: String, tag: Option<String>, on: bool, press: Option<Message>) -> Element<'a, Message> {
    switch_sized(ground, id, name, tag, None, on, press, true)
}

fn switch_sized<'a>(ground: &Ground<'a>, id: &str, name: String, tag: Option<String>, told: Option<String>, on: bool, press: Option<Message>, fill: bool) -> Element<'a, Message> {
    if fill && ground.page != Page::All {
        let control = layout::switch(ground, id, on, None);
        let mut row = layout::setting(name, told.or(tag), control);
        if let Some(msg) = press {
            row = button(row).width(Length::Fill).padding(0).style(theme::bare).on_press(msg).into();
        } else {
            row = ui::fading(0.55, || row);
        }
        return row;
    }
    let k = mark_at(ground, id, on);
    let live = press.is_some();
    let mut inside = row![text(name).font(theme::SANS_SEMI).size(if ground.page == Page::All { theme::CAPTION } else { 15. }).wrapping(text::Wrapping::None).color(ui::faded(if live { INK } else { MUTED }))]
        .spacing(8)
        .align_y(iced::Center);
    if let Some(tag) = tag {
        inside = inside.push(ui::tag(tag));
    }
    if let Some(told) = told {
        inside = inside.push(ui::explained(told, 14.0));
    }
    inside = inside.push(if fill { Space::new().width(Length::Fill) } else { Space::new().width(6.0) }).push(ui::track(k));
    let face = button(container(inside).padding(Padding { top: 0.0, right: 9.0, bottom: 0.0, left: 14.0 }).center_y(38.0))
        .padding(0)
        .width(if fill { Length::Fixed(SWITCH_WIDE) } else { Length::Shrink })
        .style(ui::button_faded(theme::switch_row()))
        .on_press_maybe(press);
    if live {
        face.into()
    } else {
        ui::fading(0.45, || face.into())
    }
}

fn figure<'a>(value: String, under: String) -> Element<'a, Message> {
    column![
        text(value).font(theme::SANS_SEMI).size(22.0).wrapping(text::Wrapping::None).color(ui::faded(INK)),
        text(under).font(theme::SANS).size(14.).wrapping(text::Wrapping::WordOrGlyph).color(ui::faded(FAINT)),
    ]
    .spacing(2)
    .into()
}

fn deed<'a>(words: String, press: Message, hot: bool) -> Element<'a, Message> {
    button(container(text(words).font(theme::SANS_SEMI).size(theme::CAPTION)).center_y(26.0).padding([0, 10]))
        .padding(0)
        .style(ui::button_faded(if hot { theme::small_hot } else { theme::small }))
        .on_press(press)
        .into()
}

fn percent(level: f32) -> String {
    format!("{} %", (level.clamp(0.0, 1.0) * 100.0).round() as u32)
}

const ELEMENTS_WIDE: f32 = 420.0;
const SWITCH_WIDE: f32 = 372.0;

fn at(value: u32, of: &[u32]) -> f32 {
    let last = (of.len().max(2) - 1) as f32;
    of.iter().position(|v| *v == value).map_or(0.5, |i| i as f32 / last)
}

fn stops(of: &[u32]) -> Vec<f32> {
    let last = (of.len().max(2) - 1) as f32;
    (1..of.len().saturating_sub(1)).map(|i| i as f32 / last).collect()
}

pub fn nearest(fraction: f32, of: &[u32]) -> u32 {
    let last = (of.len().max(2) - 1) as f32;
    let at = (fraction.clamp(0.0, 1.0) * last).round() as usize;
    of[at.min(of.len() - 1)]
}

fn one<'a>(ground: &Ground<'a>, tile: Tile) -> Element<'a, Message> {
    let w = ground.words;
    let s = ground.settings;
    let modern = ground.page != Page::All;
    let deed = |words, msg, hot| -> Element<'a, Message> {
        if modern {
            layout::action(layout::label(words, 15., if hot { ACCENT } else { INK }), msg)
        } else {
            deed(words, msg, hot)
        }
    };
    let toggle = if ground.page == Page::All { chip } else { pill };
    let choices = |items: Vec<Element<'a, Message>>, gap| -> Element<'a, Message> {
        if ground.page == Page::All { ui::wrap(items, gap).into() } else { column(items).into() }
    };
    match tile {
        Tile::Render => column![
            head(w, if ground.page == Page::All { "render-tile" } else { "prefs-render-tile" }),
            container(
                column![
                    slide(ground, "height", w.t("render-size"), format!("{}p", s.render_height), at(s.render_height, &HEIGHTS), stops(&HEIGHTS), Message::Height),
                    slide(ground, "rate", w.t("render-frames"), s.render_fps.to_string(), at(s.render_fps, &RATES), stops(&RATES), Message::Rate),
                    slide(ground, "crf", w.t("render-quality"), format!("CRF {}", s.render_crf), at(s.render_crf, &CRFS), stops(&CRFS), Message::Crf),
                    slide(ground, "cpu", w.t("render-cpu"), format!("{} %", s.cpu_share), at(s.cpu_share, &CPU_SHARES), stops(&CPU_SHARES), Message::Cpu),
                ]
                .spacing(6)
                .width(360.0)
            )
            .padding(Padding::ZERO.top(6.0)),
            container(pill_told(ground, "render-gpu", w.t("render-gpu"), w.t("render-gpu-note"), s.render_gpu, Message::RenderGpu(!s.render_gpu))).padding(Padding::ZERO.top(10.0)),
        ]
        .spacing(2)
        .into(),
        Tile::Language => column![
            head(w, "language"),
            tongue(ground, Lang::Ru, "Русский", s.lang == Lang::Ru),
            tongue(ground, Lang::En, "English", s.lang == Lang::En),
        ]
        .spacing(2)
        .into(),
        Tile::Look => {
            let applied = if s.ui_scale == 0 { ui::auto_scale() } else { s.ui_scale };
            let shown = ground.scale_draft.unwrap_or(applied);
            let value = if s.ui_scale == 0 && ground.scale_draft.is_none() { format!("{} {} %", w.t("scale-auto"), shown) } else { format!("{shown} %") };
            let fraction = crate::settings::scale_fraction(shown);
            let (moving, snap) = ground.slides.get("scale").copied().unwrap_or((fraction, 1.0));
            let mut panel = column![
                head_told(w, "look-tile", w.t("scale-space-note")),
                pill(ground, "auto-scale", w.t("scale-to-monitor"), s.ui_scale == 0, Message::AutoScale(s.ui_scale != 0)),
                if ground.page == Page::All {
                    container(ui::steps_released(w.t("scale"), value, fraction, moving, snap, Message::Scale, || Message::ScaleDone)).width(280.).into()
                } else {
                    layout::scale_row(ground)
                },
            ]
            .spacing(2);
            if ground.tray {
                panel = panel.push(container(pill(ground, "close-to-tray", w.t("close-to-tray"), s.close_to_tray, Message::CloseToTray(!s.close_to_tray))).padding(Padding::ZERO.top(10.0)));
            }
            if let Some(on) = ground.autostart {
                panel = panel.push(container(pill(ground, "autostart", w.t("autostart"), on, Message::Autostart(!on))).padding(Padding::ZERO.top(10.0)));
            }
            panel = panel.push(container(pill(ground, "pool-hints", w.t("pool-hints"), s.pool_guide.on, Message::PoolHints(!s.pool_guide.on))).padding(Padding::ZERO.top(10.0)));
            panel = panel.push(container(pill(ground, "auto-fetch-maps", w.t("auto-fetch-maps"), s.auto_fetch_maps, Message::AutoFetchMaps(!s.auto_fetch_maps))).padding(Padding::ZERO.top(10.0)));
            if let Some(badge) = ground.badge {
                let mut seen = row![text(w.t("badge-seen")).font(theme::SANS).size(if ground.page == Page::All { theme::CAPTION } else { 15. }).color(ui::faded(MUTED))].spacing(6).align_y(iced::Center);
                if badge.show_badge {
                    seen = seen.push(crate::badge::mark(badge.tier.rank, badge.stage, 20.0));
                }
                if badge.show_title && !badge.title.name.is_empty() {
                    seen = seen.push(text(crate::billing::tier_name(&badge.title.name, w)).font(theme::SANS_SEMI).size(if ground.page == Page::All { theme::CAPTION } else { 15. }).color(ui::faded(crate::badge::title_colour(badge.title.rank, badge.stage))));
                }
                panel = panel.push(container(ui::section(w.t("badge-heading"))).padding(Padding::ZERO.top(18.0)));
                panel = panel.push(container(seen).padding(Padding::ZERO.top(8.0)));
                panel = panel.push(container(pill(ground, "show-badge", w.t("badge-show"), badge.show_badge, Message::ShowBadge(!badge.show_badge))).padding(Padding::ZERO.top(10.0)));
                panel = panel.push(container(pill(ground, "show-title", w.t("badge-show-title"), badge.show_title, Message::ShowTitle(!badge.show_title))).padding(Padding::ZERO.top(10.0)));
                if badge.owned.len() > 1 {
                    let mut choice = row![].spacing(8);
                    for tier in &badge.owned {
                        let on = badge.show_title && tier.offer == badge.title.offer;
                        let ink = crate::badge::title_colour(tier.rank, if on { badge.stage } else { 1 });
                        choice = choice.push(
                            button(text(crate::billing::tier_name(&tier.name, w)).font(theme::SANS_SEMI).size(if ground.page == Page::All { theme::CAPTION } else { 15. }).color(ui::faded(ink)))
                                .padding([7, 12])
                                .style(ui::button_faded(move |_: &iced::Theme, _| button::Style {
                                    background: on.then_some(iced::Background::Color(iced::Color { a: 0.16, ..ink })),
                                    text_color: ink,
                                    border: crate::theme::edge(if on { iced::Color { a: 0.6, ..ink } } else { iced::Color::from_rgba(1.0, 1.0, 1.0, 0.085) }, 1.0, 8.0),
                                    shadow: iced::Shadow::default(),
                                    snap: true,
                                }))
                                .on_press(Message::WearTitle(tier.offer.clone())),
                        );
                    }
                    panel = panel.push(container(text(w.t("badge-wear")).font(theme::SANS).size(if ground.page == Page::All { theme::CAPTION } else { 15. }).color(ui::faded(MUTED))).padding(Padding::ZERO.top(12.0)));
                    panel = panel.push(container(choice.wrap()).padding(Padding::ZERO.top(8.0)));
                }
            }
            panel.into()
        }
        Tile::Device => column![
            head(w, "device-tile"),
            container(row![ui::badge(ground.machine, 24.0), text(ground.machine_name.clone()).font(theme::SANS).size(if ground.page == Page::All { 11. } else { 14. }).color(ui::faded(FAINT))].spacing(8).align_y(iced::Center))
                .padding(Padding::ZERO.bottom(4.0)),
            container(
                text_input("", ground.renaming.unwrap_or(&s.device))
                    .on_input(Message::Rename)
                    .on_submit(Message::RenameDone)
                    .font(theme::MONO)
                    .size(if ground.page == Page::All { theme::CAPTION } else { 15. })
                    .padding([6, 10])
                    .width(180.0)
                    .style(theme::field_faded(ui::fade()))
            )
            .padding(Padding::ZERO.top(6.0)),
        ]
        .spacing(2)
        .into(),
        Tile::Scene => {
            let held = ground.subscribed;
            let mut panel = column![
                head_told(w, "scene-tile", w.t("map-backdrop-note")),
                switch_row(ground, "map-backdrop", w.t("map-backdrop"), (!held).then(|| w.t("with-subscription")), held && s.map_backdrop, held.then_some(Message::MapBackdrop(!s.map_backdrop))),
            ]
            .spacing(6);
            if !held {
                panel = panel.push(container(deed(w.t("subscribe-now"), Message::Subscribe, false)).padding(Padding { top: 2.0, right: 0.0, bottom: 6.0, left: 0.0 }));
            }
            panel
                .push(pill(ground, "live", w.t("live-replay"), s.live_scene, Message::Scene(!s.live_scene)))
                .push(pill(ground, "pause", w.t("pause-unfocused"), s.pause_unfocused, Message::PauseUnfocused(!s.pause_unfocused)))
                .push(pill(ground, "auto-flip", w.t("auto-flip"), s.auto_flip, Message::AutoFlip(!s.auto_flip)))
                .into()
        }
        Tile::Witness => {
            use crate::witness::Status;
            let seen = ground.witness;
            let running = s.witness_on;
            let on = s.witness_keep;
            let said = match &seen.status {
                Status::Off => String::new(),
                Status::Unavailable => w.t("witness-missing"),
                Status::LaunchFailed(why) => w.with("witness-launch-failed", &[("reason", why.clone())]),
                Status::Absent => w.t("witness-idle"),
                Status::Loading => w.t("witness-loading"),
                Status::Watching => w.t("witness-watching"),
                Status::Playing => seen.state.as_ref().map_or_else(|| w.t("witness-watching"), |state| w.with("witness-playing", &[("map", state.map_line())])),
            };
            let line = |said: String, colour: iced::Color, top: f32| container(text(said).font(theme::SANS).size(if ground.page == Page::All { 11. } else { 14. }).color(ui::faded(colour))).width(if ground.page == Page::All { Length::Fixed(300.0) } else { Length::Fill }).padding(Padding::ZERO.top(top));
            let mut panel = column![if running { head(w, if ground.page == Page::All { "witness-tile" } else { "prefs-witness-tile" }) } else { head_told(w, if ground.page == Page::All { "witness-tile" } else { "prefs-witness-tile" }, w.t("witness-off-note")) }].spacing(2);
            if running && !said.is_empty() {
                panel = panel.push(line(said, if matches!(seen.status, Status::Unavailable | Status::LaunchFailed(_)) { theme::ACCENT } else { FAINT }, 0.0));
            }
            if running && !seen.build.is_empty() && matches!(seen.status, Status::Loading | Status::Watching | Status::Playing) {
                panel = panel.push(line(w.with("witness-client", &[("build", seen.build.clone())]), FAINT, 2.0));
            }
            if seen.told > 0 {
                panel = panel.push(line(w.with("witness-told", &[("n", w.lang().group(u64::from(seen.told)))]), FAINT, 2.0));
            }
            if seen.pending > 0 {
                panel = panel.push(line(w.with("witness-pending", &[("n", w.lang().group(u64::from(seen.pending)))]), FAINT, 2.0));
            }
            if seen.untold {
                panel = panel.push(line(w.t("witness-untold"), theme::ACCENT, 2.0));
            }
            panel = panel.push(container(pill_tagged(ground, "witness-run", w.t("witness-run"), w.t("witness-risk"), running, Message::WitnessRun(!running))).padding(Padding::ZERO.top(10.0)));
            if running {
                panel = panel.push(container(pill(ground, "witness", w.t("witness-on"), on, Message::Witness(!on))).padding(Padding::ZERO.top(4.0)));
                if on {
                    panel = panel.push(container(pill(ground, "witness-failed", w.t("witness-keep-failed"), s.witness_keep_failed, Message::WitnessFailed(!s.witness_keep_failed))).padding(Padding::ZERO.top(4.0)));
                }
            }
            panel = panel.push(container(pill(ground, "witness-history", w.t("witness-history"), s.history_share, Message::WitnessHistory(!s.history_share))).padding(Padding::ZERO.top(4.0)));
            if s.history_share && seen.history_told > 0 {
                panel = panel.push(line(w.with("witness-history-told", &[("n", w.lang().group(u64::from(seen.history_told)))]), FAINT, 8.0));
            }
            if s.history_share && seen.history_failed {
                panel = panel.push(line(w.t("witness-history-failed"), theme::ACCENT, 2.0));
            }
            if running && on && seen.written > 0 {
                panel = panel.push(line(w.with("witness-kept", &[("n", w.lang().group(u64::from(seen.written)))]), FAINT, 8.0));
            }
            panel.into()
        }
        Tile::Overlay => {
            let running = s.witness_on;
            let note = |said: String, colour: iced::Color, top: f32| container(text(said).font(theme::SANS).size(if ground.page == Page::All { 11. } else { 14. }).color(ui::faded(colour))).width(if ground.page == Page::All { Length::Fixed(300.0) } else { Length::Fill }).padding(Padding::ZERO.top(top));
            let mut panel = column![head_told(w, "overlay-tile", w.t(if running { "overlay-keys" } else { "overlay-off-note" }))].spacing(2);
            let press = running.then_some(Message::WitnessOverlay(!s.witness_overlay));
            panel = panel.push(container(switch_row(ground, "witness-overlay", w.t("witness-overlay"), Some(w.t("witness-experimental")), s.witness_overlay, press)).padding(Padding::ZERO.top(if running { 0.0 } else { 10.0 })));
            if running && s.witness_overlay {
                if ground.witness.screen.as_deref() == Some("full") {
                    panel = panel.push(note(w.t("overlay-full-screen"), theme::ACCENT, 4.0));
                } else {
                    panel = panel.push(note(w.t(if ground.witness.overlay { "overlay-running" } else { "overlay-waiting" }), FAINT, 4.0));
                }
            }
            let scales: Vec<u32> = dossier_hud::SCALES.iter().map(|scale| u32::from(*scale)).collect();
            let scale = u32::from(dossier_hud::SCALES[dossier_hud::nearest_scale(s.overlay_scale)]);
            panel = panel.push(
                container(slide(ground, "overlay-scale", w.t("overlay-scale"), format!("{scale} %"), at(scale, &scales), stops(&scales), Message::OverlayScale))
                    .width(if ground.page == Page::All { Length::Fixed(360.) } else { Length::Fill })
                    .padding(Padding::ZERO.top(10.0)),
            );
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
            for (at, (key, words, on)) in shows.into_iter().enumerate() {
                panel = panel.push(container(pill(ground, words, w.t(words), on, Message::OverlayShows(key, !on))).padding(Padding::ZERO.top(if at == 0 { 10.0 } else { 4.0 })));
            }
            panel.into()
        }
        Tile::Sources => {
            let mut rows = if modern {
                let add = if ground.analyzing_folder {
                    layout::label(w.t("folder-analyzing"), 14., MUTED)
                } else {
                    deed(w.t("add-folder"), Message::AddFolder, false)
                };
                column![row![layout::label(w.t("sources"), 18., INK), ui::grow(), add].align_y(iced::Center)].spacing(8)
            } else { column![head(w, "sources")].spacing(2) };
            for (at, source) in s.sources.iter().enumerate() {
                let mut under = match (source.replay_count, source.maps) {
                    (replays, Some(maps)) if maps > 0 => format!("{}  {}", w.count("replays-count", replays), w.count("maps-count", maps)),
                    (replays, _) => w.count("replays-count", replays),
                };
                if source.scores > 0 {
                    under = format!("{under}  {}", w.count("scores-count", source.scores));
                }
                let shared = source.is_shared();
                let witnessed = source.is_witnessed();
                if shared && source.replay_count == 0 {
                    under = w.t("source-shared-how");
                }
                if witnessed && source.replay_count == 0 {
                    under = w.t("source-witnessed-how");
                }
                let (glyph, name) = if shared {
                    ("bot", w.t("source-shared"))
                } else if witnessed {
                    ("wtn", w.t("source-witnessed"))
                } else {
                    (short(source.kind), source.shown())
                };
                let source_line = line(ground, &format!("source-{at}"), glyph, name, under, source.on, Some(Message::Source(at, !source.on)));
                if shared || witnessed {
                    rows = rows.push(source_line);
                    continue;
                }
                rows = rows.push(
                    row![
                        container(source_line).width(Length::Fill),
                        deed(w.t("delete"), Message::RemoveSource(at), true),
                    ]
                    .spacing(4)
                    .align_y(iced::Center),
                );
            }
            if !modern { rows = rows.push(line(ground, "add-folder", "+", w.t(if ground.analyzing_folder { "folder-analyzing" } else { "add-folder" }), String::new(), false, (!ground.analyzing_folder).then_some(Message::AddFolder))); }
            rows.push(container(pill(ground, "exported-only", w.t("exported-only"), s.exported_only, Message::ExportedOnly(!s.exported_only))).padding(Padding::ZERO.top(8.0)))
                .width(if ground.page == Page::All { Length::Fixed(360.0) } else { Length::Fill })
                .into()
        }
        Tile::Skins => {
            let chosen = s.skin.clone();
            let cell = |name: String, folder: Option<PathBuf>, face: Option<&iced::widget::image::Handle>, picked: bool, k: f32| -> Element<'a, Message> {
                let picture: Element<'a, Message> = match face {
                    Some(handle) => iced::widget::image(handle.clone())
                        .content_fit(iced::ContentFit::Cover)
                        .width(56.0)
                        .height(56.0)
                        .border_radius(10.0)
                        .opacity(ui::fade())
                        .into(),
                    None => container(ui::fine_hatch()).width(56.0).height(56.0).into(),
                };
                let framed: Element<'a, Message> = match &folder {
                    Some(path) => iced::widget::stack![picture, ui::frame_mark(k, 56.0), container(button(text("×").size(14.0)).padding([0, 4]).style(ui::button_faded(theme::bare)).on_press(Message::AskDeleteSkin(path.clone())))
                        .id(iced::widget::Id::from(format!("skin-remove-{}", path.display())))
                        .width(56.0).height(56.0).align_x(iced::alignment::Horizontal::Right)].width(56.0).height(56.0).into(),
                    None => iced::widget::stack![picture, ui::frame_mark(k, 56.0)].width(56.0).height(56.0).into(),
                };
                let inside = column![
                    framed,
                    text(ui::shortened(name, 26))
                        .font(theme::SANS)
                        .size(if ground.page == Page::All { 11. } else { 14. })
                        .align_x(iced::Center)
                        .width(64.0)
                        .height(28.0)
                        .color(ui::faded(if picked { INK } else { MUTED })),
                ]
                .spacing(4)
                .align_x(iced::Center)
                .width(64.0);
                container(inside)
                    .padding([4, 2])
                    .into()
            };
            let keys = crate::settings::skin_keys(ground.skins);
            let identity = format!("{keys:?}");
            let tapped = keys.clone();
            let mut cells = vec![(usize::MAX, cell(
                w.t("own-skin-short"),
                None,
                ground.skin_faces.get(std::path::Path::new("")),
                chosen.is_none(),
                mark_at(ground, "skin-own", chosen.is_none()),
            ))];
            for folder in ground.skins.iter().take(40) {
                let name = crate::settings::skin_name(folder);
                let picked = chosen.as_deref() == Some(folder.as_path());
                let k = mark_at(ground, &format!("skin-{name}"), picked);
                let key = keys.iter().position(|path| path == folder).unwrap();
                cells.push((key, cell(name.clone(), Some(folder.clone()), ground.skin_faces.get(folder), picked, k)));
            }
            let width = cells.len() as f32 * 68.0 + cells.len().saturating_sub(1) as f32 * 6.0;
            let shelf = container(crate::board::board(cells, 6.0, move |what, before| Message::MoveSkin(keys[what].clone(), before.and_then(|key| keys.get(key).cloned())))
                .fixed_first(usize::MAX).identity(identity).on_tap(move |key, _| Message::Skin(tapped.get(key).cloned()))).width(width);
            let strip = container(
                iced::widget::scrollable(shelf)
                    .anchor_x(iced::widget::scrollable::Anchor::Start)
                    .direction(iced::widget::scrollable::Direction::Horizontal(
                        iced::widget::scrollable::Scrollbar::new().width(0).scroller_width(0).margin(0),
                    ))
                    .width(if ground.skins.is_empty() { 200.0 } else { 366.0 }),
            );
            let packed = ground.skins.iter().filter(|path| crate::settings::is_skin_file(path)).count();
            let said = match (ground.skins.is_empty(), packed) {
                (true, _) => Some(w.t("no-skins")),
                (false, 0) => None,
                (false, packed) => Some(w.n("skins-packed", packed as u64)),
            };
            let mut under = column![].spacing(4);
            if let Some(said) = said {
                under = under.push(text(said).font(theme::SANS).size(if ground.page == Page::All { 11. } else { 14. }).wrapping(text::Wrapping::None).color(ui::faded(FAINT)));
            }
            let under: Element<'a, Message> = under.into();
            let deeds = row![
                deed(w.t("more-skins"), Message::MoreSkins, false),
                deed(w.t("add-skin"), Message::AddSkin, false),
                deed(w.t("skins-folder"), Message::OpenSkinsFolder, false)
            ]
            .spacing(6);
            column![head_told(w, if ground.page == Page::All { "skins" } else { "prefs-skins" }, w.t("skin-reorder-hint")), strip, container(under).padding(Padding::ZERO.top(2.0)), container(deeds).padding(Padding::ZERO.top(6.0))]
                .spacing(2)
                .into()
        }
        Tile::Sound => column![
            head(w, if ground.page == Page::All { "sound" } else { "prefs-sound" }),
            container(
                column![
                    slide(ground, "music", w.t("music"), percent(s.music_level), s.music_level, Vec::new(), Message::Music),
                    slide(ground, "hits", w.t("hitsounds"), percent(s.hitsound_level), s.hitsound_level, Vec::new(), Message::Hitsounds),
                    slide(ground, "spectator-music", w.t("spectator-music"), percent(s.spectator_music_level), s.spectator_music_level, Vec::new(), Message::SpectatorMusic),
                    slide(ground, "spectator-hits", w.t("spectator-hitsounds"), percent(s.spectator_hitsound_level), s.spectator_hitsound_level, Vec::new(), Message::SpectatorHitsounds),
                    slide(ground, "player", w.t("player-sound"), percent(s.player_level), s.player_level, Vec::new(), Message::PlayerLevel),
                    slide(ground, "preview", w.t("preview-sound"), percent(s.preview_level), s.preview_level, Vec::new(), Message::PreviewLevel),
                ]
                .spacing(6)
                .width(if ground.page == Page::Sound { Length::Fill } else { Length::Fixed(260.0) })
            )
            .padding(Padding::ZERO.top(6.0)),
        ]
        .spacing(2)
        .into(),
        Tile::Play => column![
            head(w, "play-tile"),
            container(
                column![
                    slide(ground, "dim", w.t("background-dim"), percent(s.background_dim), s.background_dim, Vec::new(), Message::Dim),
                    slide(ground, "blur", w.t("background-blur"), percent(s.background_blur), s.background_blur, Vec::new(), Message::Blur),
                ]
                .spacing(6)
                .width(if ground.page == Page::All { Length::Fixed(280.0) } else { Length::Fill })
            )
            .padding(Padding { top: 6.0, right: 0.0, bottom: 4.0, left: 0.0 }),
            choices(
                vec![
                    toggle(ground, "hud", w.t("hud"), s.hud, Message::Hud(!s.hud)),
                    toggle(ground, "cursor-grows", w.t("cursor-grows"), s.cursor_grows, Message::CursorGrows(!s.cursor_grows)),
                    toggle(ground, "map-sounds", w.t("map-sounds"), s.map_sounds, Message::MapSounds(!s.map_sounds)),
                    toggle(ground, "skin-sounds", w.t("skin-sounds"), s.skin_sounds, Message::SkinSounds(!s.skin_sounds)),
                ],
                6.0,
            ),
        ]
        .spacing(4)
        .width(if ground.page == Page::All { Length::Shrink } else { Length::Fill })
        .into(),
        Tile::Elements => column![
            head(w, "elements-tile"),
            container(
                column![
                    slide(ground, "cursor-size", w.t("cursor-size"), format!("{} %", s.cursor_size), at(s.cursor_size, &CURSOR_SIZES), stops(&CURSOR_SIZES), Message::CursorSize),
                    slide(ground, "meter-size", w.t("meter-size"), format!("{} %", s.meter_size), at(s.meter_size, &METER_SIZES), stops(&METER_SIZES), Message::MeterSize),
                ]
                .spacing(6)
                .width(if ground.page == Page::All { Length::Fixed(ELEMENTS_WIDE) } else { Length::Fill })
            )
            .padding(Padding { top: 6.0, right: 0.0, bottom: 4.0, left: 0.0 }),
            container(choices(
                Effect::ALL
                    .into_iter()
                    .map(|effect| {
                        let on = s.effect(effect);
                        toggle(ground, effect.tag(), w.t(effect.tag()), on, Message::Effect(effect, !on))
                    })
                    .collect(),
                6.0,
            ))
            .width(if ground.page == Page::All { Length::Fixed(ELEMENTS_WIDE) } else { Length::Fill }),
            if modern {
                let board = layout::dropdown(ground, "video-board",
                    vec![w.t("video-board-global"), w.t("video-board-chat")],
                    usize::from(s.video_board_chat), 190., |i| Message::VideoBoardChat(i == 1));
                layout::setting(w.t("video-board"), Some(w.t("video-board-note")), board)
            } else {
                column![
                    ui::told(ui::label(w.t("video-board"), MUTED), w.t("video-board-note"), 14.0),
                    row![
                        chip(ground, "video-board-global", w.t("video-board-global"), !s.video_board_chat, Message::VideoBoardChat(false)),
                        chip(ground, "video-board-chat", w.t("video-board-chat"), s.video_board_chat, Message::VideoBoardChat(true)),
                    ].spacing(6)
                ].into()
            },
        ]
        .spacing(4)
        .width(if ground.page == Page::All { Length::Shrink } else { Length::Fill })
        .into(),
        Tile::Videos => column![
            head(w, "videos"),
            figure(ground.videos.to_string(), w.mb(ground.videos_size)),
            container(row![deed(w.t("in-folder"), Message::OpenRenders, false), deed(w.t("change"), Message::PickRenders, false)].spacing(6))
                .padding(Padding::ZERO.top(6.0)),
        ]
        .spacing(2)
        .into(),
        Tile::Maps => column![
            head(w, "maps-and-cache"),
            figure(ground.maps.to_string(), format!("{}  {} {}", w.mb(ground.maps_size), w.t("cache"), w.mb(ground.cache_size))),
            container(row![deed(w.t("in-folder"), Message::OpenMaps, false), deed(w.t("clear"), Message::ClearCache, true)].spacing(6))
                .padding(Padding::ZERO.top(6.0)),
        ]
        .spacing(2)
        .into(),
        Tile::Storage => {
            let k = ui::fade();
            let store = ground.storage;
            let rest = store.data.saturating_sub(store.videos + store.skins + store.maps + store.cache);
            let parts = [
                ("storage-videos", store.videos, theme::ACCENT),
                ("storage-skins", store.skins, theme::GRADE_C),
                ("storage-maps", store.maps, theme::HIT_300),
                ("storage-cache", store.cache, theme::GRADE_S),
                ("storage-rest", rest, FAINT),
            ];
            let total = parts.iter().map(|part| part.1).sum::<u64>().max(1);
            let mut bar = row![].spacing(2).height(8.0).width(Length::Fill);
            for (_, size, colour) in parts {
                if size > 0 {
                    let share = ((size as f64 / total as f64) * 1000.0).round().max(1.0) as u16;
                    bar = bar.push(container(Space::new().height(8.0)).width(Length::FillPortion(share)).style(move |_| container::Style {
                        background: Some(iced::Background::Color(iced::Color { a: k, ..colour })),
                        border: iced::Border { radius: 3.0.into(), ..iced::Border::default() },
                        ..container::Style::default()
                    }));
                }
            }
            let mut legend = column![].spacing(if modern { 0 } else { 5 });
            for (key, size, colour) in parts {
                let swatch = container(Space::new().width(12.0).height(3.0)).style(move |_| container::Style {
                    background: Some(iced::Background::Color(iced::Color { a: k, ..colour })),
                    border: iced::Border { radius: 4.0.into(), ..iced::Border::default() },
                    ..container::Style::default()
                });
                if modern {
                    legend = legend.push(row![swatch, layout::label(w.t(key), 15., INK), ui::grow(), layout::label(w.mb(size), 15., MUTED)].spacing(10).height(44).align_y(iced::Center));
                    continue;
                }
                legend = legend.push(
                    row![swatch, text(w.t(key)).font(theme::SANS).size(12.0).color(ui::faded(MUTED)), ui::grow(), text(w.mb(size)).font(theme::MONO).size(12.0).color(ui::faded(INK))]
                        .spacing(8)
                        .align_y(iced::Center),
                );
            }
            column![
                head(w, if ground.page == Page::All { "storage" } else { "prefs-storage" }),
                figure(w.mb(store.data), format!("{} {}", w.t("storage-app"), w.mb(store.app))),
                container(bar).padding(Padding { top: 10.0, right: 0.0, bottom: 8.0, left: 0.0 }),
                legend,
                container(row![ui::grow(), deed(w.t("in-folder"), Message::OpenData, false), deed(w.t("clear-cache"), Message::ClearAppCache, true)].spacing(6)).padding(Padding::ZERO.top(8.0)),
            ]
            .spacing(2)
            .width(if ground.page == Page::All { Length::Fixed(260.0) } else { Length::Fill })
            .into()
        }
        Tile::Builds => {
            use crate::updates::State as U;
            let engine = ground.build.to_owned();
            let mut under: Vec<String> = Vec::new();
            if !ground.ffmpeg_found {
                under.push(w.t("no-ffmpeg"));
            }
            let under = under.join("  ");
            let pre = |release: &crate::updates::Release| if release.pre { format!("  {}", w.t("prerelease")) } else { String::new() };
            let (said, colour) = match ground.update {
                U::Unknown | U::Checking => (w.t("update-checking"), FAINT),
                U::PreviewAvailable { version } => (w.with("update-preview-available", &[("version", version.clone())]), FAINT),
                U::Latest { at } => (format!("{}  {}", w.t("update-latest"), w.clock(*at)), FAINT),
                U::Found(release) => (format!("{} {}{}", w.t("update-found"), release.version, pre(release)), ACCENT),
                U::Getting { release, done, total } => {
                    let how_far = match total {
                        Some(total) if *total > 0 => format!("{} %", (done * 100 / total).min(100)),
                        _ => w.mb(*done),
                    };
                    (format!("{} {}  {how_far}", w.t("update-getting"), release.version), INK)
                }
                U::Ready { release, .. } => {
                    let when = if ground.update_waits {
                        w.t("update-ready-waits")
                    } else if s.quiet_updates {
                        w.t("update-ready-quiet")
                    } else {
                        w.t("update-ready")
                    };
                    (format!("{}  {when}", release.version), INK)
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
                    (format!("{}  {said}", w.t("update-failed")), ACCENT)
                }
                U::Source => (String::new(), FAINT),
            };
            let said_text = text(said)
                .font(theme::SANS)
                .size(if ground.page == Page::All { 11. } else { 14. })
                .width(if ground.page == Page::All { Length::Fixed(300.0) } else { Length::Fill })
                .color(ui::faded(colour));
            let said: Element<'a, Message> = if matches!(ground.update, U::Unknown | U::Checking | U::Getting { .. }) {
                row![ui::loading(14.0), said_text]
                    .spacing(8)
                    .align_y(iced::Center)
                    .into()
            } else {
                said_text.into()
            };
            let mut deeds = row![].spacing(6);
            match ground.update {
                U::PreviewAvailable { .. } => deeds = deeds.push(deed(w.t("update-switch-preview"), Message::PreviewUpdates(true), false)),
                U::Found(_) | U::Failed { release: Some(_), .. } | U::Ready { .. } => deeds = deeds.push(deed(w.t("update-now"), Message::Update, false)),
                U::Latest { .. } | U::Failed { release: None, .. } => deeds = deeds.push(deed(w.t("check"), Message::CheckBuild, false)),
                _ => {}
            }
            let deeds = deeds.push(deed(w.t("whats-new"), Message::WhatsNew, false)).push(deed("ffmpeg".to_owned(), Message::GetFfmpeg, false));
            if modern {
                return column![
                    head(w, "builds"),
                    row![figure(engine, under), ui::grow(), deeds.wrap()].spacing(12).align_y(iced::Center),
                    said,
                    pill(ground, "quiet-updates", w.t("quiet-updates"), s.quiet_updates, Message::QuietUpdates(!s.quiet_updates)),
                ].spacing(8).into();
            }
            column![
                head(w, "builds"),
                figure(engine, under),
                container(said).padding(Padding::ZERO.top(if matches!(ground.update, U::Source) { 0.0 } else { 6.0 })),
                container(deeds).padding(Padding::ZERO.top(6.0)),
                container(pill(ground, "quiet-updates", w.t("quiet-updates"), s.quiet_updates, Message::QuietUpdates(!s.quiet_updates))).padding(Padding::ZERO.top(8.0)),
            ]
            .spacing(2)
            .into()
        }
        Tile::Account if s.token.is_empty() => column![
            head(w, if ground.page == Page::All { "account" } else { "prefs-account" }),
            deed(w.t("prefs-login"), Message::SignIn, true),
        ].spacing(12).into(),
        Tile::Account => {
            let name = ground
                .account
                .map(|me| me.name.clone())
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| s.linked_as.trim_start_matches('@').to_owned());
            let name = if name.is_empty() { w.t("signed-in") } else { name };
            let apart = ground.account.is_some_and(|me| !me.telegram);
            let under = match ground.account {
                Some(_) if apart => w.t("account-osu"),
                Some(me) if !me.username.is_empty() => format!("@{}  ID {}", me.username, me.telegram_id),
                Some(me) => format!("ID {}", me.telegram_id),
                None => s.linked_as.clone(),
            };
            let face: Element<'a, Message> = match ground.avatar {
                Some(handle) => iced::widget::image(crate::crops::circle(handle))
                    .content_fit(iced::ContentFit::Cover)
                    .width(40.0)
                    .height(40.0)
                    .opacity(ui::fade())
                    .into(),
                None => ui::disc(&first_letter(&name), false, 40.0),
            };
            let who = row![
                face,
                column![
                    text(name).font(theme::SANS_SEMI).size(theme::BODY).wrapping(text::Wrapping::None).color(ui::faded(INK)),
                    text(under).font(theme::MONO).size(if ground.page == Page::All { 11. } else { 14. }).wrapping(text::Wrapping::None).color(ui::faded(FAINT)),
                ]
                .spacing(2),
            ]
            .spacing(10)
            .align_y(iced::Center);
            let mut deeds = row![deed(w.t("sign-out"), Message::SignOut, false)].spacing(6);
            if apart {
                deeds = deeds.push(deed(w.t("link-telegram"), Message::LinkTelegram, false));
            }
            if modern {
                return column![head(w, "prefs-account"), row![who, ui::grow(), deeds].align_y(iced::Center)].into();
            }
            column![head(w, if ground.page == Page::All { "account" } else { "prefs-account" }), who, container(deeds).padding(Padding::ZERO.top(6.0))].spacing(2).into()
        }
        Tile::Chats => {
            let mut rows = column![head(w, "videos-go-to")].spacing(2);
            let here = s.chat_id.or(ground.account.map(|me| me.telegram_id));
            for chat in ground.chats {
                let under = if chat.private { w.t("private-chat") } else { w.t("group-chat") };
                let face: Option<&iced::widget::image::Handle> = ground.chat_faces.get(&chat.id);
                rows = rows.push(chat_line(ground, chat, face, under, Some(chat.id) == here, ("chat", Message::Chat(chat.id))));
            }
            if ground.account.is_some_and(|me| !me.telegram) {
                rows = rows.push(container(text(w.t("no-telegram-chats")).font(theme::SANS).size(if ground.page == Page::All { 11. } else { 14. }).color(ui::faded(FAINT))).width(if ground.page == Page::All { Length::Fixed(196.0) } else { Length::Fill }));
            } else if ground.chats.is_empty() {
                let words = column![
                    text(s.linked_as.clone()).font(theme::SANS_SEMI).size(if ground.page == Page::All { theme::CAPTION } else { 15. }).wrapping(text::Wrapping::None).color(ui::faded(INK)),
                    text(w.t("private-chat")).font(theme::SANS).size(if ground.page == Page::All { 11. } else { 14. }).wrapping(text::Wrapping::None).color(ui::faded(MUTED)),
                ]
                .spacing(1);
                let own = row![ui::mark("@", true, mark_at(ground, "chat-own", true), 28.0), words].spacing(10).align_y(iced::Center);
                rows = rows.push(container(own).padding([2, 2]));
            }
            rows.into()
        }
        Tile::Receive => {
            use crate::inbox::Accept;
            let mut rows = column![head(w, "accept-tile")].spacing(2);
            for (accept, icon) in [(Accept::Shared, Icon::People), (Accept::Everyone, Icon::Globe), (Accept::Nobody, Icon::Ban)] {
                let key = format!("accept-{}", accept.tag());
                let on = ground.accept_ready && ground.accept == accept;
                rows = rows.push(icon_line(ground, &key, icon, w.t(&key), w.t(&format!("{key}-how")), on, ground.accept_ready.then_some(Message::Accept(accept))));
            }
            if ground.accept_unregistered {
                rows = rows.push(container(text(w.t("accept-unregistered")).font(theme::SANS).size(if ground.page == Page::All { 11. } else { 14. }).color(ui::faded(FAINT))).padding(Padding::ZERO.top(6.0)));
            }
            container(rows).width(if ground.page == Page::All { Length::Fixed(196.0) } else { Length::Fill }).into()
        }
        Tile::Community => community_tile(ground),
        Tile::Worker => worker_tile(ground),
        Tile::ThisDevice => container(column![
            head(w, "this-device"),
            row![
                ui::badge(ground.machine, 28.0),
                column![
                    text(s.device.clone()).font(theme::SANS_SEMI).size(if ground.page == Page::All { theme::CAPTION } else { 15. }).wrapping(text::Wrapping::WordOrGlyph).color(ui::faded(INK)),
                    text(w.t("linked-status")).font(theme::SANS).size(if ground.page == Page::All { 11. } else { 14. }).wrapping(text::Wrapping::None).color(ui::faded(MUTED)),
                ]
                .spacing(1)
                .width(Length::Fill),
            ]
            .spacing(10)
            .align_y(iced::Center),
            link_rows(ground),
            container(deed(w.t("unlink"), Message::Unlink, true)).padding(Padding::ZERO.top(6.0)),
        ]
        .spacing(2))
        .width(if ground.page == Page::All { Length::Fixed(268.0) } else { Length::Fill })
        .into(),
    }
}

fn link_rows<'a>(ground: &Ground<'a>) -> Element<'a, Message> {
    let w = ground.words;
    let link = &ground.link;
    let moment = |at: i64| format!("{} {}", w.day(at, ground.now_unix), w.clock(at));
    let fact = |label: String, value: String, colour: iced::Color| -> Element<'a, Message> {
        if ground.page != Page::All {
            return layout::setting(label, None, layout::label(value, 15., colour));
        }
        row![
            text(label).font(theme::SANS).size(11.5).wrapping(text::Wrapping::WordOrGlyph).color(ui::faded(MUTED)).width(118.0),
            text(value).font(theme::MONO).size(if ground.page == Page::All { 11. } else { 14. }).wrapping(text::Wrapping::WordOrGlyph).color(ui::faded(colour)).width(Length::Fill),
        ]
        .spacing(10)
        .align_y(iced::Top)
        .into()
    };
    let mut rows = column![fact(w.t("link-answered"), link.answered.map_or_else(|| w.t("link-never"), moment), INK)].spacing(7);
    if let Some((at, refused)) = &link.refused {
        let kind = match refused {
            crate::bot::Refused::Network(_) => w.t("link-fault-network"),
            crate::bot::Refused::Said(code) if code == "401" => w.t("link-fault-denied"),
            crate::bot::Refused::Said(code) => w.with("link-fault-server", &[("code", code.clone())]),
            crate::bot::Refused::NotThere => w.t("link-fault-gone"),
        };
        rows = rows.push(fact(w.t("link-refused"), kind, theme::ACCENT)).push(fact(w.t("link-refused-at"), moment(*at), MUTED));
    }
    rows = rows.push(fact(w.t("link-retries"), link.retries.to_string(), INK));
    container(rows).padding(Padding { top: 8.0, right: 0.0, bottom: 2.0, left: 0.0 }).into()
}

pub fn worker_said(w: &Words, step: Option<&crate::worker::Step>, on: bool) -> (String, iced::Color) {
    use crate::worker::{Getting, Step as W};
    let (green, gold) = (theme::HIT_100, theme::GRADE_S);
    match (step, on) {
        (_, false) => (w.t("worker-off"), FAINT),
        (None | Some(W::Waiting { .. }) | Some(W::Stopped) | Some(W::Delivered { .. }) | Some(W::HandedBack { .. }), true) => (w.t("worker-waiting"), green),
        (Some(W::Resting), true) => (w.t("worker-resting"), MUTED),
        (Some(W::Offline(why)), true) => (format!("{}  {why}", w.t("worker-offline")), ACCENT),
        (Some(W::Taken { .. }), true) => (w.t("worker-taken"), gold),
        (Some(W::Stage { key, .. } | W::Detail { key, .. }), true) => (w.t(key), gold),
        (Some(W::Getting { what, .. }), true) => (
            w.t(match what {
                Getting::Replay => "worker-getting-replay",
                Getting::Map => "worker-getting-map",
                Getting::Skin => "worker-getting-skin",
            }),
            gold,
        ),
        (Some(W::Drawing { .. }), true) => (w.t("worker-drawing"), gold),
        (Some(W::Polishing { .. }), true) => (w.t("worker-polishing"), gold),
        (Some(W::Sending { .. }), true) => (w.t("worker-sending"), gold),
    }
}

fn community_tile<'a>(ground: &Ground<'a>) -> Element<'a, Message> {
    let w = ground.words;
    let s = ground.settings;
    let pinned = ground.pin.and_then(|pin| pin.chat);
    let free_at = ground.pin.and_then(|pin| pin.free_at).filter(|at| *at > ground.now_unix);
    let mut body = column![head(w, if ground.page == Page::All { "community-tile" } else { "prefs-community-tile" })].spacing(2);
    let groups: Vec<&crate::bot::Chat> = ground.chats.iter().filter(|chat| !chat.private).collect();
    for chat in &groups {
        let face: Option<&iced::widget::image::Handle> = ground.chat_faces.get(&chat.id);
        let on = pinned == Some(chat.id);
        let under = if on { w.t("chat-pinned") } else { w.t("group-chat") };
        body = body.push(chat_line(ground, chat, face, under, on, ("pin", Message::Pin(chat.id))));
    }
    let said = match (pinned, free_at) {
        (_, _) if groups.is_empty() => w.t("pin-no-groups"),
        (Some(_), Some(at)) => w.with("pin-free-from", &[("day", w.day(at, ground.now_unix))]),
        (Some(_), None) => w.t("pin-can-move"),
        (None, _) => w.t("pin-first"),
    };
    body = body.push(container(text(said).font(theme::SANS).size(if ground.page == Page::All { 11. } else { 14. }).color(ui::faded(FAINT))).width(if ground.page == Page::All { Length::Fixed(300.0) } else { Length::Fill }).padding(Padding::ZERO.top(6.0)));
    body = body.push(container(pill(ground, "people-everyone", w.t("people-everyone"), s.people_everyone, Message::PeopleEveryone(!s.people_everyone))).padding(Padding::ZERO.top(14.0)));
    if let Some(sharing) = ground.share_replays {
        body = body.push(container(pill_told(ground, "share-replays", w.t("share-replays"), w.t("share-replays-about"), sharing.on, Message::ShareReplays(!sharing.on))).padding(Padding::ZERO.top(8.0)));
    }
    body.into()
}

fn details_button<'a>(w: &Words, expanded: bool, index: Option<usize>) -> Element<'a, Message> {
    let icon = if expanded { Icon::Chevron } else { Icon::Right };
    button(row![glyph(icon, 14., INK), text(w.t("worker-details")).font(theme::SANS_SEMI).size(13)]
        .spacing(5).align_y(iced::Center))
        .padding([5, 9]).style(ui::button_faded(theme::small))
        .on_press(Message::WorkerDetails(index)).into()
}

fn cycle<'a>(w: &Words, phases: &[crate::worker::journal::Phase], live: bool, failed: bool) -> Element<'a, Message> {
    use crate::worker::journal::CYCLE;
    let mut list = column![].spacing(6).width(Length::Fill);
    for (i, phase) in phases.iter().enumerate() {
        let last = i + 1 == phases.len();
        let active = last && live;
        let (icon, ink) = if active {
            (Icon::Right, theme::GRADE_S)
        } else if last && failed || phase.warning() {
            (Icon::Warn, ACCENT)
        } else {
            (Icon::Check, theme::HIT_100)
        };
        let mut line = row![glyph(icon, 15., ink), text(w.t(&phase.key)).size(14).font(theme::SANS)
            .color(ui::faded(if active || (last && failed) { ink } else { INK })), ui::grow()]
            .align_y(iced::Center).spacing(8);
        if !phase.detail.is_empty() {
            line = line.push(ui::mono_small(phase.detail.clone(), MUTED));
        }
        if let Some((done, total)) = phase.progress {
            let transfer = matches!(phase.key.as_str(), "worker-sending" | "worker-map-download");
            let mut amount = if transfer {
                if total > 0 { w.mb_of(done, total) } else { w.mb(done) }
            } else {
                w.with("worker-frames", &[("n", format!("{done} / {total}"))])
            };
            if total > 0 {
                amount.push_str(&format!("  {}%", done.saturating_mul(100) / total));
            }
            if let Some(rate) = phase.rate() {
                let speed = if transfer {
                    w.with("worker-transfer-rate", &[("amount", w.mb(rate))])
                } else {
                    w.with("worker-fps", &[("n", rate.to_string())])
                };
                amount.push_str(&format!("  ·  {speed}"));
            }
            line = line.push(ui::mono_small(amount, INK));
        }
        if !active && phase.key != "worker-accepted" {
            let ms = phase.elapsed_ms;
            let duration = if ms < 1000 {
                w.with("worker-millis", &[("n", ms.to_string())])
            } else {
                format!("{}:{:02}.{}", ms / 60000, ms / 1000 % 60, ms / 100 % 10)
            };
            line = line.push(ui::mono_small(duration, MUTED));
        }
        list = list.push(line);
    }
    if live {
        let last = phases.last().map(|p| p.key.as_str()).unwrap_or_default();
        let group = match last {
            "worker-avatars" | "worker-render-profile" => "worker-getting-skin",
            "worker-retry-replay" => "worker-getting-replay",
            "worker-retry-skin" => "worker-getting-skin",
            key if key.starts_with("worker-map-") || matches!(key, "worker-mirror-error" | "worker-archive-error") => "worker-getting-map",
            key if key.starts_with("worker-skin-") => "worker-getting-skin",
            key => key,
        };
        if let Some(i) = CYCLE.iter().position(|key| *key == group) {
            for key in &CYCLE[i + 1..] {
                if matches!(*key, "worker-getting-skin" | "worker-fit") { continue; }
                list = list.push(row![glyph(Icon::Clock, 15., FAINT), text(w.t(key)).size(14).font(theme::SANS)
                    .color(ui::faded(MUTED))].spacing(8).align_y(iced::Center));
            }
        }
    }
    container(list).padding([8, 4]).into()
}

fn worker_progress(ground: &Ground<'_>) -> Option<(String, Option<f32>, Option<String>)> {
    use crate::worker::Step as W;
    let w = ground.words;
    let current = match ground.worker {
        Some(W::Detail { title, detail, progress: Some((done, total)), .. }) => {
            let size = if *total > 0 { w.mb_of(*done, *total) } else { w.mb(*done) };
            Some((title.clone(), (*total > 0).then(|| *done as f32 / *total as f32), Some(format!("{detail} · {size}"))))
        }
        Some(W::Taken { title } | W::Getting { title, .. } | W::Polishing { title } | W::Stage { title, .. } | W::Detail { title, .. }) => Some((title.clone(), None, None)),
        Some(W::Drawing { title, done, of, left_seconds, .. }) => {
            let left = *left_seconds as u64;
            Some((title.clone(), Some(if *of > 0 { *done as f32 / *of as f32 } else { 0.0 }), Some(w.with("worker-left", &[("left", format!("{}:{:02}", left / 60, left % 60))]))))
        }
        Some(W::Sending { title, done, of }) => {
            let mut summary = w.mb_of(*done, *of);
            if let Some(rate) = ground.worker_journal.phases.last().and_then(|p| p.rate()).filter(|r| *r > 0) {
                let speed = w.with("worker-transfer-rate", &[("amount", w.mb(rate))]);
                let eta = of.saturating_sub(*done).div_ceil(rate);
                summary.push_str(&format!("  ·  {speed}  ·  ~{}:{:02}", eta / 60, eta % 60));
            }
            Some((title.clone(), Some(if *of > 0 { *done as f32 / *of as f32 } else { 0.0 }), Some(summary)))
        }
        _ => None,
    };
    current
}

fn worker_tile<'a>(ground: &Ground<'a>) -> Element<'a, Message> {
    use crate::worker::Step as W;
    let w = ground.words;
    let s = ground.settings;
    let k = ui::fade();
    let on = s.worker_on;
    let (green, gold) = (theme::HIT_100, theme::GRADE_S);
    let small = |words: String, colour: iced::Color| -> Element<'a, Message> { text(words).font(theme::SANS).size(if ground.page == Page::All { 11. } else { 14. }).color(ui::faded(colour)).into() };
    let (said, colour) = worker_said(w, ground.worker, on);
    let mut state = row![text(ui::shortened(said, 40)).font(theme::SANS_SEMI).size(if ground.page == Page::All { theme::CAPTION } else { 15. }).wrapping(text::Wrapping::None).color(ui::faded(colour))]
        .spacing(8)
        .align_y(iced::Center)
        .width(Length::Fill);
    if let Some(W::Drawing { fps, .. }) = ground.worker {
        if *fps > 0.0 {
            state = state.push(ui::grow()).push(ui::mono_small(w.with("worker-fps", &[("n", format!("{}", fps.round() as u64))]), MUTED));
        }
    }
    let mut body = column![head_told(w, if ground.page == Page::All { "worker" } else { "prefs-worker" }, w.t("worker-about")), pill(ground, "worker", w.t("worker-take"), on, Message::Worker(!on))].spacing(2).width(if ground.page == Page::Worker { Length::Fill } else { Length::Fixed(330.0) });
    let current = worker_progress(ground);
    let log = ground.worker_journal;
    let details = ground.page == Page::Worker && current.is_some() && on;
    if details {
        state = state.push(details_button(w, log.expanded, None));
    }
    body = body.push(container(state).padding(Padding::ZERO.top(10.0)));
    if let Some((title, share, left)) = current.filter(|_| on) {
        let mut block = column![ui::marquee(vec![ui::piece(title, theme::SANS, theme::CAPTION, INK)])].spacing(6);
        if let Some(share) = share {
            let filled = (share.clamp(0.0, 1.0) * 1000.0).round().max(1.0) as u16;
            block = block.push(row![
                container(Space::new().height(4.0)).width(Length::FillPortion(filled)).style(move |_| container::Style {
                    background: Some(iced::Background::Color(iced::Color { a: k, ..gold })),
                    border: iced::Border { radius: 2.0.into(), ..iced::Border::default() },
                    ..container::Style::default()
                }),
                Space::new().width(Length::FillPortion(1000u16.saturating_sub(filled).max(1))).height(4.0),
            ]);
        }
        if let Some(left) = left {
            block = block.push(ui::mono_small(left, MUTED));
        }
        body = body.push(container(block).padding(Padding::ZERO.top(8.0)));
        if details && log.expanded {
            body = body.push(cycle(w, &log.phases, true, false));
        }
    }
    body = body.push(
        container(ui::mono_small(format!("{} {}  {} {}", w.t("worker-delivered"), ground.worker_done, w.t("worker-handed-back"), ground.worker_back), FAINT))
            .padding(Padding::ZERO.top(8.0)),
    );
    let mut problems: Vec<String> = Vec::new();
    if s.token.is_empty() {
        problems.push(w.t("worker-not-paired"));
    }
    if !ground.ffmpeg_found {
        problems.push(w.t("worker-no-ffmpeg"));
    }
    for problem in problems {
        body = body.push(container(row![text(theme::CROSS).font(theme::SANS_SEMI).size(if ground.page == Page::All { 11. } else { 14. }).color(ui::faded(ACCENT)), small(problem, INK)].spacing(6)).padding(Padding::ZERO.top(6.0)));
    }
    match ground.worker_last {
        Some(W::Delivered { title }) => body = body.push(container(small(ui::shortened(w.with("worker-last-delivered", &[("title", title.clone())]), 60), green)).padding(Padding::ZERO.top(6.0))),
        Some(W::HandedBack { title, reason }) => {
            let reason = if reason == crate::worker::CLAIM_LOST { w.t("worker-claim-lost") } else { ui::shortened(reason.clone(), 300) };
            body = body.push(container(small(w.with("worker-last-back", &[("title", title.clone()), ("reason", reason)]), ACCENT)).padding(Padding::ZERO.top(6.0)))
        }
        _ => {}
    }
    if !s.token.is_empty() {
        let waiting = ground.farm.map_or(0, |farm| farm.waiting);
        let mut farm = column![text(w.t("farm-head")).font(theme::SANS_SEMI).size(if ground.page == Page::All { theme::CAPTION } else { 15. }).color(ui::faded(INK)), small(w.with("farm-waiting", &[("n", waiting.to_string())]), MUTED)]
            .spacing(6);
        let workers = ground.farm.map(|farm| farm.workers.clone()).unwrap_or_default();
        if workers.is_empty() {
            farm = farm.push(small(w.t("farm-nobody"), FAINT));
        }
        for worker in workers.into_iter().take(5) {
            let (said, colour) = match worker.state.as_str() {
                "rendering" => (w.t("farm-rendering"), gold),
                "ready" => (w.t("farm-ready"), green),
                _ => (w.t("farm-resting"), FAINT),
            };
            let name = if worker.mine { format!("{}  {}", worker.name, w.t("farm-this")) } else { worker.name.clone() };
            farm = farm.push(
                row![
                    text(ui::shortened(name, 30)).font(theme::SANS).size(12.0).wrapping(text::Wrapping::None).color(ui::faded(if worker.mine { INK } else { MUTED })),
                    ui::grow(),
                    small(said, colour),
                    ui::mono_small(worker.delivered.to_string(), FAINT),
                ]
                .spacing(8)
                .align_y(iced::Center),
            );
        }
        body = body.push(container(farm).padding(Padding::ZERO.top(14.0)));
    }
    body = body.push(
        container(slide(
            ground,
            "worker-cache",
            w.t("worker-cache"),
            format!("{} {}", s.worker_cache_mb, w.t("mb")),
            at(s.worker_cache_mb, &WORKER_CACHE_LIMITS),
            stops(&WORKER_CACHE_LIMITS),
            Message::WorkerCache,
        ))
        .padding(Padding::ZERO.top(12.0)),
    );
    body = body.push(container(pill_told(ground, "donate", w.t("donate-replays"), w.t("donate-about"), s.donate_replays, Message::Donate(!s.donate_replays))).padding(Padding::ZERO.top(14.0)));
    if s.donate_replays {
        body = body.push(container(small(w.with("donate-count", &[("n", ground.donated.to_string())]), FAINT)).padding(Padding::ZERO.top(6.0)));
    }
    body.into()
}

fn short(kind: Kind) -> &'static str {
    match kind {
        Kind::Stable => "stb",
        Kind::Lazer => "lz",
        Kind::Own => "dsr",
        Kind::Folder | Kind::Found => "dir",
    }
}

pub async fn pick_folder() -> Option<PathBuf> {
    let picked = rfd::AsyncFileDialog::new().pick_folder().await?;
    Some(picked.path().to_path_buf())
}

pub async fn pick_skin() -> Option<PathBuf> {
    let picked = rfd::AsyncFileDialog::new().add_filter("osu!", &["osk", "ini"]).pick_file().await?;
    Some(picked.path().to_path_buf())
}

pub async fn pick_renders() -> Option<PathBuf> {
    let picked = rfd::AsyncFileDialog::new().pick_folder().await?;
    Some(picked.path().to_path_buf())
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Storage {
    pub app: u64,
    pub data: u64,
    pub videos: u64,
    pub skins: u64,
    pub maps: u64,
    pub cache: u64,
}

const CACHES: [&str; 8] = ["cache", "maps.json", "found.json", "news.json", "community.json", "card.json", "osu-profile.json", "people.json"];

pub fn app_size() -> u64 {
    let Ok(exe) = std::env::current_exe() else {
        return 0;
    };
    match exe.ancestors().find(|folder| folder.extension().is_some_and(|ext| ext == "app")) {
        Some(bundle) => folder_size(bundle),
        None => folder_size(&exe),
    }
}

pub fn measure(renders: &std::path::Path) -> Storage {
    let root = sources::own_root();
    let videos = folder_size(renders);
    let inside = renders.starts_with(&root);
    Storage {
        app: app_size(),
        data: folder_size(&root) + if inside { 0 } else { videos },
        videos,
        skins: folder_size(&root.join("Skins")) + folder_size(&root.join("worker-skins")),
        maps: folder_size(&root.join("Songs")),
        cache: CACHES.iter().map(|name| folder_size(&root.join(name))).sum(),
    }
}

pub fn clear_app_cache() {
    let root = sources::own_root();
    for name in CACHES {
        let path = root.join(name);
        if path.is_dir() {
            let _ = std::fs::remove_dir_all(&path);
        } else {
            let _ = std::fs::remove_file(&path);
        }
    }
}

pub fn folder_size(root: &std::path::Path) -> u64 {
    if let Ok(meta) = std::fs::symlink_metadata(root) {
        if meta.is_file() {
            return meta.len();
        }
    }
    let Ok(read) = std::fs::read_dir(root) else {
        return 0;
    };
    read.flatten()
        .map(|entry| match entry.file_type() {
            Ok(kind) if kind.is_dir() => folder_size(&entry.path()),
            Ok(_) => entry.metadata().map(|meta| meta.len()).unwrap_or(0),
            Err(_) => 0,
        })
        .sum()
}

pub fn clear_cache() {
    let root = sources::own_root();
    for name in ["maps.json", "found.json"] {
        let _ = std::fs::remove_file(root.join(name));
    }
}

pub fn blank<'a>() -> Element<'a, Message> {
    Space::new().width(Length::Fill).height(Length::Fill).into()
}

pub const ACCENT_HINT: iced::Color = ACCENT;

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "gpu-tests")]
    #[test]
    #[ignore = "requires a GPU for the final scaled chat image"]
    fn chat_photos_keep_a_clear_perimeter_after_scaling() {
        let photo = iced::widget::image::Handle::from_rgba(128, 128, vec![255; 128 * 128 * 4]);
        for percent in [100, 125, 150] {
            let factor = percent as f32 / 100.;
            let avatars = row![chat_photo(&photo, 0.), chat_photo(&photo, 1.)].spacing(12);
            let page = container(avatars).padding(8).style(|_| container::Style {
                background: Some(iced::Color::BLACK.into()), ..Default::default()
            });
            let size = iced::Size::new(84. * factor, 44. * factor);
            let mut sim = iced_test::Simulator::with_size(crate::gallery::settings_once(), size, ui::scaled(page, factor));
            let shot = sim.snapshot(&theme::theme()).unwrap();
            let stem = std::env::temp_dir().join(format!("chat-photo-{percent}-{}", std::process::id()));
            let file = crate::gallery::write_snapshot(&shot, &stem).unwrap();
            let pixels = ::image::open(file).unwrap().to_rgb8();
            let scale = pixels.width() as f32 / 84.;
            for centre in [22., 62.] {
                let mut radii = Vec::new();
                for angle in 0..360 {
                    let (dy, dx) = (angle as f32).to_radians().sin_cos();
                    let distance = (0..(16. * scale) as u32).rev().find(|&r| {
                        let x = (centre * scale + dx * r as f32) as u32;
                        let y = (22. * scale + dy * r as f32) as u32;
                        pixels.get_pixel(x, y).0[0] > 128
                    }).unwrap();
                    radii.push(distance);
                }
                let min = *radii.iter().min().unwrap();
                let max = *radii.iter().max().unwrap();
                assert!(min as f32 >= 12. * scale && max as f32 <= 14. * scale && max - min <= 2,
                    "scale {percent}%, centre {centre}, radii {min}..{max}");
            }
        }
    }

    #[test]
    fn every_tile_has_fully_arrived_once_the_settings_have() {
        for count in [1, 5, 14, 30] {
            assert!((0..count).all(|at| arrival(1.0, at, count) == 1.0), "a tile of {count} stayed dim");
            assert!((1..count).all(|at| arrival(0.4, at, count) <= arrival(0.4, at - 1, count)), "a later tile of {count} came first");
        }
        assert!(arrival(0.4, 0, 14) > arrival(0.4, 13, 14), "the tiles came all at once");
    }

    #[test]
    fn a_moved_tile_keeps_the_others_in_order() {
        let kept: Vec<String> = Vec::new();
        let after = moved(&kept, &APP, Tile::Builds, Some(Tile::Language));
        let at = |tile: Tile| after.iter().position(|tag| tag == tile.tag()).unwrap();
        assert_eq!(after[0], APP[0].tag());
        assert_eq!(at(Tile::Builds) + 1, at(Tile::Language));
        assert_eq!(after.len(), APP.len());
        let last = moved(&after, &APP, Tile::Render, None);
        assert_eq!(last.last().map(String::as_str), Some(Tile::Render.tag()));
    }

    #[test]
    fn a_saved_application_order_does_not_keep_the_worker_on_the_old_tab() {
        let kept = vec!["worker".to_owned(), "render".to_owned(), "language".to_owned()];
        assert!(!order(&kept, &APP).contains(&Tile::Worker));
        assert!(order(&[], &BOT).contains(&Tile::Worker));
    }

    #[test]
    fn a_slider_lands_on_its_own_steps() {
        assert_eq!(nearest(0.0, &HEIGHTS), HEIGHTS[0]);
        assert_eq!(nearest(1.0, &HEIGHTS), HEIGHTS[HEIGHTS.len() - 1]);
        assert_eq!(nearest(0.5, &HEIGHTS), 1080);
        assert_eq!(nearest(0.51, &CRFS), 20);
        assert_eq!(at(RATES[RATES.len() - 1], &RATES), 1.0);
        assert_eq!(at(HEIGHTS[0], &HEIGHTS), 0.0);
    }
}
