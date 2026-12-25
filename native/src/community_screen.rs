use std::collections::HashMap;

use crate::button::{self, button};
use iced::widget::{canvas, column, container, image, row, scrollable, stack, text, text_input, Canvas, Space};
use iced::{mouse, Background, Border, Color, Element, Length, Padding, Point, Rectangle, Renderer, Shadow, Theme};

use crate::community::{Board, Catalog, Friend, Friends, Person, Rarity, Title};
use crate::glyphs::{glyph, Icon};
use crate::lang::Words;
use crate::news::{self, News};
use crate::theme::{self, ACCENT, FAINT, INK, MUTED};
use crate::ui;

pub const POOLS_OPEN: bool = true;
pub const COMPARE_OPEN: bool = false;
const PEOPLE_GAP: f32 = 12.0;
const PEOPLE_RED: Color = theme::ACCENT_LIGHT;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Profile,
    Feed,
    People,
    Boards,
    Titles,
    Compare,
    Pools,
    Duels,
    Balance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PeopleFilter {
    #[default]
    All,
    Chat,
    Friends,
    Dossier,
}

impl PeopleFilter {
    pub const ALL: [PeopleFilter; 4] = [PeopleFilter::All, PeopleFilter::Chat, PeopleFilter::Friends, PeopleFilter::Dossier];

    pub fn key(self) -> &'static str {
        match self {
            PeopleFilter::All => "people-filter-all",
            PeopleFilter::Chat => "people-filter-chat",
            PeopleFilter::Friends => "people-filter-friends",
            PeopleFilter::Dossier => "people-filter-dossier",
        }
    }

    pub fn takes(self, person: &Person, friend: bool) -> bool {
        match self {
            PeopleFilter::All => true,
            PeopleFilter::Chat => !person.outside,
            PeopleFilter::Friends => friend,
            PeopleFilter::Dossier => person.app,
        }
    }

    pub fn takes_friend(self, _friend: &Friend) -> bool {
        matches!(self, PeopleFilter::All | PeopleFilter::Friends)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TitleFilter {
    #[default]
    All,
    Progress,
    Earned,
    Locked,
}

impl TitleFilter {
    pub const ALL: [TitleFilter; 4] = [TitleFilter::All, TitleFilter::Progress, TitleFilter::Earned, TitleFilter::Locked];

    pub fn key(self) -> &'static str {
        match self {
            TitleFilter::All => "titles-filter-all",
            TitleFilter::Progress => "titles-filter-progress",
            TitleFilter::Earned => "titles-filter-earned",
            TitleFilter::Locked => "titles-filter-locked",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TitleSort {
    #[default]
    Rarity,
    Progress,
    Holders,
}

impl TitleSort {
    pub const ALL: [TitleSort; 3] = [TitleSort::Rarity, TitleSort::Progress, TitleSort::Holders];

    pub fn key(self) -> &'static str {
        match self {
            TitleSort::Rarity => "titles-sort-rarity",
            TitleSort::Progress => "titles-sort-progress",
            TitleSort::Holders => "titles-sort-holders",
        }
    }
}

pub(crate) fn scoped_holders(ground: &Ground<'_>, code: &str) -> Vec<usize> {
    ground.catalog.holders(code)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PeopleOrder {
    #[default]
    Pp,
    Name,
    Online,
}

impl PeopleOrder {
    pub const ALL: [PeopleOrder; 3] = [PeopleOrder::Pp, PeopleOrder::Name, PeopleOrder::Online];

    pub fn key(self) -> &'static str {
        match self {
            PeopleOrder::Pp => "people-order-pp",
            PeopleOrder::Name => "people-order-name",
            PeopleOrder::Online => "people-order-online",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeopleFrom {
    Chat,
    Game,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Standing {
    #[default]
    General,
    Adaptive,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Scored {
    pub who: i64,
    pub name: String,
    pub map: crate::community::MapRef,
    pub play: crate::community::Play,
    pub passed: bool,
}

impl Scored {
    pub fn of(catalog: &Catalog, who: usize, play: &crate::community::Play, passed: bool) -> Option<Scored> {
        let person = catalog.people.get(who)?;
        let map = catalog.maps.get(play.map)?.clone();
        Some(Scored { who: person.id, name: person.name.clone(), map, play: play.clone(), passed })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Reading {
    Story(news::Story),
    Post(news::Post),
    Build(news::Build),
    Score(Scored),
    Title { code: String, who: Option<i64> },
}

impl Reading {
    pub fn url(&self) -> &str {
        match self {
            Reading::Story(story) => &story.url,
            Reading::Post(post) => &post.url,
            Reading::Build(build) => &build.url,
            Reading::Score(_) | Reading::Title { .. } => "",
        }
    }

    pub fn pictures(&self) -> Vec<String> {
        match self {
            Reading::Story(story) => story
                .image
                .iter()
                .cloned()
                .chain(story.body.iter().filter_map(|block| match block {
                    news::Block::Image(url) => Some(url.clone()),
                    _ => None,
                }))
                .collect(),
            Reading::Post(post) => post.images.iter().cloned().chain(post.image.iter().cloned()).chain(post.videos.iter().filter_map(|video| video.thumb.clone())).collect(),
            Reading::Build(_) | Reading::Title { .. } => Vec::new(),
            Reading::Score(scored) => scored.map.sharp_cover().into_iter().collect(),
        }
    }
}

pub fn wide(url: &str) -> String {
    format!("wide:{url}")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fetch {
    Staged,
    Loading,
    Fresh(i64),
    Failed(Option<i64>, Fault),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    Offline,
    Server,
    Denied,
}

impl Fault {
    pub fn of(refused: &crate::bot::Refused) -> Fault {
        match refused {
            crate::bot::Refused::Network(_) => Fault::Offline,
            crate::bot::Refused::Said(code) if code == "401" => Fault::Denied,
            _ => Fault::Server,
        }
    }
}

pub const DONE_HOLD: f32 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pulse {
    Idle,
    Running,
    Done,
    Failed(Fault),
}

pub type Notice = (Option<i64>, Fault);

#[derive(Debug, Clone)]
pub enum Message {
    Tap(iced::Point, Option<iced::Rectangle>),
    Read(Reading),
    TitleOf(String, Option<i64>),
    ScorePick(i64),
    Unread,
    PeopleFrom(PeopleFrom),
    Standing(Standing),
    Section(Section),
    Board(Board),
    PrepareProfile(usize),
    Person(Option<usize>),
    Open(String),
    Refresh,
    Again,
    Reconnect,
    Pools(crate::pools_screen::Message),
    Duels(crate::duels_screen::Message),
    Desk(crate::desk_screen::Message),
    ChannelDraft(String),
    ChannelAdd,
    ChannelRemove(String),
    Filter(crate::chronicle::Filter),
    Search(String),
    FeedScrolled(f32),
    FeedMore(f32),
    ShowNew,
    PeopleScrolled(f32),
    PeopleSearch(String),
    PeopleFilter(PeopleFilter),
    TitleFilter(TitleFilter),
    TitleSort(TitleSort),
    TitleOrders(bool),
    PeopleOrder(PeopleOrder),
    PeopleOrders(bool),
    Toggle(String),
    Metric(crate::dossier::Metric),
    Span(u32),
    GradeHover(Option<usize>),
    Wear(Option<String>),
    PlayClip(Option<String>, String),
    Go(Section, Option<PeopleFrom>),
    CompareWith(usize),
    CompareAdd(i64),
    CompareRemove(i64),
    CompareSearch(String),
}

#[derive(Debug, Clone, Default)]
pub struct Seen {
    pub at: HashMap<String, std::time::Instant>,
    pub missed: std::collections::HashSet<String>,
}

impl Seen {
    pub fn lately(&self, url: &str, now: std::time::Instant, within: std::time::Duration) -> bool {
        self.at.get(url).is_some_and(|at| now.saturating_duration_since(*at) < within)
    }

    pub fn forget_before(&mut self, now: std::time::Instant, within: std::time::Duration) {
        self.at.retain(|_, at| now.saturating_duration_since(*at) < within);
    }
}

#[derive(Clone, Copy)]
pub struct Watch<'a> {
    pub seen: &'a std::cell::RefCell<Seen>,
    pub known: &'a HashMap<String, u32>,
    pub asked: &'a std::collections::HashSet<String>,
    pub now: std::time::Instant,
}

#[derive(Clone, Copy)]
pub struct Shelf<'a> {
    held: &'a HashMap<String, image::Handle>,
    watch: Option<Watch<'a>>,
    animations: Option<&'a HashMap<String, ui::avatar::Moving>>,
}

impl<'a> Shelf<'a> {
    pub fn plain(held: &'a HashMap<String, image::Handle>) -> Self {
        Shelf { held, watch: None, animations: None }
    }

    pub fn watched(held: &'a HashMap<String, image::Handle>, watch: Watch<'a>) -> Self {
        Shelf { held, watch: Some(watch), animations: None }
    }

    pub(crate) fn with_animations(mut self, animations: &'a HashMap<String, ui::avatar::Moving>) -> Self {
        self.animations = Some(animations);
        self
    }

    pub(crate) fn animation(&self, url: &str) -> Option<&'a ui::avatar::Moving> {
        self.animations?.get(url)
    }

    pub fn get(&self, url: &str) -> Option<&'a image::Handle> {
        let found = self.held.get(url);
        if let Some(watch) = self.watch.filter(|_| !url.is_empty()) {
            let mut seen = watch.seen.borrow_mut();
            match seen.at.get_mut(url) {
                Some(at) => *at = watch.now,
                None => {
                    seen.at.insert(url.to_owned(), watch.now);
                }
            }
            if found.is_none() && watch.known.contains_key(url) && !watch.asked.contains(url) && !seen.missed.contains(url) {
                seen.missed.insert(url.to_owned());
            }
        }
        found
    }
}

#[derive(Clone)]
pub struct Ground<'a> {
    pub words: &'a Words,
    pub catalog: &'a Catalog,
    pub thumbs: &'a HashMap<String, image::Handle>,
    pub section: Section,
    pub section_was: Option<Section>,
    pub section_k: f32,
    pub board: Board,
    pub person: Option<usize>,
    pub now_unix: i64,
    pub everyone: bool,
    pub worn: &'a HashMap<i64, crate::bot::Worn>,
    pub pool: &'a [Person],
    pub compare: &'a [i64],
    pub compare_query: &'a str,
    pub news: &'a News,
    pub pictures: Shelf<'a>,
    pub(crate) backdrops: &'a crate::dossier::Backdrops,
    pub frosts: &'a HashMap<String, Frost>,
    pub loading: &'a std::collections::HashSet<String>,
    pub failed: &'a std::collections::HashSet<String>,
    pub channels: &'a [String],
    pub channel_draft: &'a str,
    pub live_shown: usize,
    pub held: &'a std::collections::HashSet<String>,
    pub leaving: Option<crate::chronicle::Leave<'a>>,
    pub ghost: Option<Box<Ground<'a>>>,
    pub arrivals: HashMap<String, f32>,
    pub picture_came: HashMap<String, f32>,
    pub picture_lost: HashMap<String, f32>,
    pub pictures_asked: &'a std::collections::HashSet<String>,
    pub reading: Option<&'a Reading>,
    pub read_above: bool,
    pub read_k: f32,
    pub people_from: PeopleFrom,
    pub people_query: &'a str,
    pub people_filter: PeopleFilter,
    pub title_filter: TitleFilter,
    pub title_sort: TitleSort,
    pub title_orders_open: bool,
    pub people_order: PeopleOrder,
    pub people_orders_open: bool,
    pub standing: Standing,
    pub person_k: f32,
    pub person_card: Option<&'a crate::community::wire::Card>,
    pub person_dossier: Option<&'a crate::community::Me>,
    pub person_loading: bool,
    pub card: Option<&'a crate::community::wire::Card>,
    pub flags: &'a HashMap<String, iced::widget::svg::Handle>,
    pub avatar: Option<&'a image::Handle>,
    pub chat: String,
    pub fetch: Fetch,
    pub pools: &'a crate::pools_screen::State,
    pub duels: &'a crate::duels_screen::State,
    pub desk: &'a crate::desk_screen::State,
    pub pools_clocks: crate::pools_screen::Clocks,
    pub asked: bool,
    pub answered_t: f32,
    pub notice: Option<Notice>,
    pub notice_k: f32,
    pub width: f32,
    pub filter: crate::chronicle::Filter,
    pub query: &'a str,
    pub open_events: &'a std::collections::HashSet<String>,
    pub folds: HashMap<String, f32>,
    pub panel_from: Option<iced::Rectangle>,
    pub section_t: f32,
    pub feed_rows: usize,
    pub feed_offset: f32,
    pub feed_view: f32,
    pub people_offset: f32,
    pub shift_t: f32,
    pub stream_t: f32,
    pub metric: crate::dossier::Metric,
    pub span: u32,
    pub grade_hover: Option<usize>,
    pub boards: &'a HashMap<u64, crate::community::wire::MapBoard>,
    pub boards_waiting: &'a std::collections::HashSet<u64>,
    pub boards_failed: &'a std::collections::HashSet<u64>,
    pub score_pick: Option<i64>,
    pub clips_loading: &'a std::collections::HashSet<String>,
}

impl Ground<'_> {
    pub fn picture_shown(&self, url: &str) -> f32 {
        self.picture_came.get(url).copied().unwrap_or(1.0)
    }

    pub fn picture_room(&self, url: &str) -> f32 {
        match self.picture_lost.get(url) {
            Some(left) => *left,
            None if self.pictures_asked.contains(url) => 1.0,
            None => 0.0,
        }
    }
}

const READ_WIDE: f32 = 760.0;
const TURNING: f32 = 16.0;
const TURNING_LARGE: f32 = 26.0;
const GRID_GAP: f32 = 10.0;
const STAGE_ROOM: Padding = Padding { top: 6.0, right: 40.0, bottom: 28.0, left: 40.0 };

pub(crate) fn sheet_seen(k: f32) -> f32 {
    k.clamp(0.0, 1.0)
}

const SECTIONS: [Section; 9] = [Section::Profile, Section::Feed, Section::People, Section::Boards, Section::Titles, Section::Compare, Section::Pools, Section::Duels, Section::Balance];

fn body_of<'a>(ground: &Ground<'a>, section: Section) -> Element<'a, Message> {
    match section {
        Section::Profile => crate::dossier::view(ground),
        Section::Feed => crate::chronicle::view(ground),
        Section::People => people(ground),
        Section::Boards => boards(ground),
        Section::Titles => titles(ground),
        Section::Compare => comparing(ground),
        Section::Pools => crate::pools_screen::view(ground.pools, ground.words, ground.thumbs, ground.width - 80.0, ground.section_t, &ground.pools_clocks).map(Message::Pools),
        Section::Duels => crate::duels_screen::view(ground.duels, ground.words, ground.now_unix, ground.width - 80.0).map(Message::Duels),
        Section::Balance => crate::desk_screen::view(ground.desk, &ground.duels.roles, ground.words, ground.now_unix, ground.width).map(Message::Desk),
    }
}

fn entering<'a>(ground: &Ground<'a>) -> Element<'a, Message> {
    match ground.section {
        Section::People => ui::fading(ui::appear(ground.section_t, 0), || people(ground)),
        Section::Compare | Section::Duels | Section::Balance => ui::appearing(ui::appear(ground.section_t, 0), || body_of(ground, ground.section)),
        section => body_of(ground, section),
    }
}

pub fn view<'a>(ground: &Ground<'a>) -> Element<'a, Message> {
    let slots = SECTIONS.map(|section| {
        if section == ground.section {
            ui::inert(entering(ground), false)
        } else if ground.section_was == Some(section) {
            // Keep section-specific controls in the outgoing layout until it fades out.
            let left = Ground { section, section_t: 60.0, shift_t: 60.0, ..ground.clone() };
            ui::inert(ui::fading(1.0 - ground.section_k, || body_of(&left, section)), true)
        } else {
            Space::new().width(Length::Fill).height(Length::Fill).into()
        }
    });
    let body = iced::widget::Stack::with_children(slots).width(Length::Fill).height(Length::Fill);
    let mut page = column![].width(Length::Fill).height(Length::Fill);
    if let Some(banner) = notice_banner(ground) {
        page = page.push(banner);
    }
    let layers: Vec<Element<'a, Message>> = vec![page.push(body).into()];
    ui::tapped(iced::widget::Stack::with_children(layers).width(Length::Fill).height(Length::Fill), Message::Tap)
}

pub(crate) fn pulse(ground: &Ground<'_>) -> Option<Pulse> {
    match ground.fetch {
        Fetch::Staged if ground.answered_t < DONE_HOLD => Some(Pulse::Done),
        Fetch::Staged => Some(Pulse::Idle),
        Fetch::Loading => Some(Pulse::Running),
        _ if ground.asked => Some(Pulse::Running),
        Fetch::Failed(_, fault) => Some(Pulse::Failed(fault)),
        Fetch::Fresh(_) if ground.answered_t < DONE_HOLD => Some(Pulse::Done),
        Fetch::Fresh(_) => Some(Pulse::Idle),
    }
}

fn notice_banner<'a>(ground: &Ground<'a>) -> Option<Element<'a, Message>> {
    let (was, fault) = ground.notice.filter(|(was, _)| was.is_some() || ground.section != Section::Feed).filter(|_| ground.notice_k > 0.001)?;
    let w = ground.words;
    let said = match (fault, was) {
        (Fault::Denied, _) => w.t("community-denied"),
        (Fault::Offline, _) => w.t("community-offline"),
        (Fault::Server, Some(at)) => w.with("community-stale", &[("when", format!("{} {}", w.day(at, ground.now_unix), w.clock(at)))]),
        (Fault::Server, None) => w.t("news-failed"),
    };
    let (action, press, strong) = match fault {
        Fault::Denied => (w.t("community-connect"), Message::Reconnect, true),
        _ => (w.t("community-retry"), Message::Again, false),
    };
    let action = button(container(text(action).font(theme::SANS_SEMI).size(12.0).wrapping(text::Wrapping::None).color(if strong { Color::WHITE } else { INK })).center_y(28.0))
        .padding([0, 12])
        .style(ui::button_faded(move |_, status| {
            let lit = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: Some(Background::Color(if strong { if lit { Color::from_rgb8(0xf0, 0x5e, 0x5e) } else { ACCENT } } else if lit { theme::workspace::HOVER } else { theme::workspace::ITEM })),
                text_color: INK,
                border: Border { color: crate::theme::outline(Color::from_rgba(1.0, 1.0, 1.0, if strong { 0.0 } else { 0.12 })), width: 1.0, radius: 8.0.into() },
                shadow: Shadow::default(),
                snap: true,
            }
        }))
        .on_press(press);
    let line = container(
        row![text(said).font(theme::SANS).size(13.0).wrapping(text::Wrapping::None).color(ui::faded(INK)).width(Length::Fill), action].spacing(12).align_y(iced::Center),
    )
    .padding([0, 12])
    .height(40.0)
    .align_y(iced::Center)
    .style(ui::box_faded(|_| container::Style {
        background: Some(Background::Color(theme::accent_alpha(0.1))),
        border: Border { color: crate::theme::outline(Color::from_rgba(1.0, 1.0, 1.0, 0.045)), width: 1.0, radius: 10.0.into() },
        ..container::Style::default()
    }));
    let k = ground.notice_k.clamp(0.0, 1.0);
    let shown: Element<'a, Message> = ui::fading(k, || line.into());
    let held = container(shown).padding(Padding { top: 6.0, right: 40.0, bottom: 4.0, left: 40.0 });
    Some(ui::collapsing(held, k))
}

pub(crate) fn reading_above<'a>(ground: &Ground<'a>) -> Option<Element<'a, Message>> {
    ground.reading.filter(|_| ground.read_k > 0.001).map(|reading| reader(ground, reading))
}

fn rolled<'a>(inside: Element<'a, Message>) -> Element<'a, Message> {
    let rolled = scrollable(container(inside).center_x(Length::Fill).padding(Padding { top: 6.0, right: 40.0, bottom: 28.0, left: 40.0 }))
        .style(ui::thin_scroll).direction(ui::hidden_bar())
        .width(Length::Fill)
        .height(Length::Fill);
    rolled.into()
}

pub(crate) fn video_tile<'a>(ground: &Ground<'a>, video: &news::Video, wide: bool, high: f32, across: f32) -> Element<'a, Message> {
    let k = ui::fade();
    let handle = video.thumb.as_deref().and_then(|url| if wide { ground.pictures.get(&self::wide(url)) } else { ground.pictures.get(url) });
    let width = if across > 0.0 { Length::Fixed(across) } else if wide { Length::Fill } else { Length::Fixed(high) };
    let back: Element<'a, Message> = match handle {
        Some(handle) if across > 0.0 => image(crate::crops::fitted(handle, across, high, 0.0)).content_fit(iced::ContentFit::Fill).width(width).height(high).border_radius(if wide { 12.0 } else { 6.0 }).opacity(k).into(),
        Some(handle) => image(handle.clone()).content_fit(iced::ContentFit::Cover).width(width).height(high).border_radius(if wide { 12.0 } else { 6.0 }).opacity(k).into(),
        None => container(ui::fine_hatch()).width(width).height(high).into(),
    };
    let loading = ground.clips_loading.contains(&video.link);
    let circle = if wide { 54.0 } else { 30.0 };
    let (icon, inset) = if video.src.is_some() { (crate::glyphs::Icon::Play, 0.55) } else { (crate::glyphs::Icon::External, 0.42) };
    let mark: Element<'a, Message> = if loading { ui::turning(circle * 0.6) } else { crate::glyphs::glyph(icon, circle * inset, Color::WHITE) };
    let play = container(mark).width(circle).height(circle).center(circle).style(move |_| container::Style {
        background: Some(Background::Color(Color::from_rgba(0.047, 0.027, 0.035, 0.6 * k))),
        border: crate::theme::edge(Color::from_rgba(1.0, 1.0, 1.0, 0.2 * k), 1.0, circle / 2.0),
        ..container::Style::default()
    });
    let said = if loading || video.src.is_none() {
        String::new()
    } else {
        video.duration.clone()
    };
    let badge: Element<'a, Message> = if said.is_empty() {
        Space::new().height(0.0).into()
    } else {
        container(ui::mono_small(said, Color::WHITE)).padding([2, 6]).style(move |_| container::Style {
            background: Some(Background::Color(Color::from_rgba(0.047, 0.027, 0.035, 0.7 * k))),
            border: Border { radius: 5.0.into(), ..Border::default() },
            ..container::Style::default()
        }).into()
    };
    let front = stack![
        container(play).width(width).height(high).center(Length::Fill),
        container(badge).width(width).height(high).padding(if wide && across <= 0.0 { 10 } else { 4 }).align_x(iced::alignment::Horizontal::Right).align_y(iced::alignment::Vertical::Bottom),
    ];
    let tile = stack![back, front].width(width).height(high);
    button(tile).padding(0).style(ui::button_faded(theme::bare)).on_press(Message::PlayClip(video.src.clone(), video.link.clone())).into()
}

pub(crate) fn avatar_colour(name: &str) -> Color {
    let tones = [(0.886, 0.282, 0.282), (0.753, 0.337, 0.478), (0.353, 0.478, 0.784), (0.345, 0.627, 0.690), (0.753, 0.541, 0.227), (0.478, 0.353, 0.784), (0.541, 0.416, 0.290), (0.290, 0.627, 0.478)];
    let sum: usize = name.bytes().map(usize::from).sum();
    let (r, g, b) = tones[sum % tones.len()];
    Color::from_rgb(r, g, b)
}

pub(crate) fn portrait<'a>(
    ground: &Ground<'a>, url: &str, fallback: Option<&'a image::Handle>, side: f32,
    initial: impl FnOnce() -> String,
) -> Element<'a, Message> {
    let fetched = ground.pictures.get(url);
    let Some(handle) = fetched.or(fallback) else { return ui::disc(&initial(), false, side); };
    let shown = if fetched.is_some() { ground.picture_shown(url) } else { 1.0 };
    let animation = ground.pictures.animation(url);
    let picture = ui::avatar::portrait(handle, animation, side, ui::fade() * shown);
    if shown >= 0.999 { picture } else { stack![ui::disc(&initial(), false, side), picture].width(side).height(side).into() }
}

pub(crate) fn face<'a>(ground: &Ground<'a>, person: &Person, side: f32) -> Element<'a, Message> {
    portrait(ground, &person.avatar, if person.you { ground.avatar } else { None }, side, || person.initial())
}

pub(crate) fn friend_face<'a>(ground: &Ground<'a>, friend: &Friend, side: f32) -> Element<'a, Message> {
    portrait(ground, &friend.avatar, None, side, || friend.initial())
}

pub(crate) fn quiet_mods<'a>(list: &[String]) -> Element<'a, Message> {
    let mut shown = row![].spacing(4).align_y(iced::Center);
    for acronym in list.iter().filter(|acronym| crate::modicons::shown(acronym)) {
        shown = shown.push(crate::modicons::badge(acronym, 24.0, 1.0));
    }
    shown.into()
}

pub(crate) fn worn_of<'a>(ground: &Ground<'a>, person: &Person) -> Option<&'a crate::bot::Worn> {
    ground.worn.get(&person.player?)
}

pub(crate) fn mark_of(ground: &Ground<'_>, person: &Person) -> Option<(usize, u8)> {
    match worn_of(ground, person) {
        Some(worn) => worn.rank.map(|rank| (rank, worn.stage.max(1))),
        None => crate::community::creator(person.osu_id).then_some((CREATOR_TIER, CREATOR_STAGE)),
    }
}

pub(crate) fn colour_of(ground: &Ground<'_>, person: &Person) -> Option<(usize, u8)> {
    match worn_of(ground, person) {
        Some(worn) => worn.colour_rank().map(|rank| (rank, worn.stage.max(1))),
        None => crate::community::creator(person.osu_id).then_some((CREATOR_TIER, CREATOR_STAGE)),
    }
}

pub(crate) fn name_colour(ground: &Ground<'_>, person: &Person, fallback: Color) -> Color {
    match colour_of(ground, person) {
        Some((rank, stage)) => crate::badge::name_colour(Some(rank), stage),
        None => fallback,
    }
}

pub(crate) fn with_mark<'a>(ground: &Ground<'a>, person: &Person, name: impl Into<Element<'a, Message>>, size: f32) -> Element<'a, Message> {
    match mark_of(ground, person) {
        Some((rank, stage)) => row![name.into(), crate::badge::mark(Some(rank), stage, size)].spacing(5).align_y(iced::Center).into(),
        None => name.into(),
    }
}

pub(crate) fn title_colour_for(ground: &Ground<'_>, person: &Person, title: &Title) -> Color {
    worn_of(ground, person)
        .and_then(|worn| worn.title_tint.map(|rank| crate::badge::title_colour(Some(rank), worn.title_stage.max(worn.stage).max(1))))
        .unwrap_or_else(|| title.rarity.colour())
}

pub(crate) fn worn_sub_title<'a>(ground: &Ground<'a>, person: &Person) -> Option<(&'a crate::bot::Worn, &'a crate::bot::BadgeTier)> {
    worn_of(ground, person).and_then(|worn| worn.title.as_ref().filter(|title| !title.name.is_empty()).map(|title| (worn, title)))
}

pub(crate) fn title_line<'a>(ground: &Ground<'a>, person: &Person, size: f32) -> Element<'a, Message> {
    if let Some((worn, title)) = worn_sub_title(ground, person) {
        return text(crate::billing::tier_name(&title.name, ground.words)).font(theme::SANS_SEMI).size(size).line_height(1.15).wrapping(text::Wrapping::None).color(ui::faded(crate::badge::title_colour(title.rank, worn.stage))).into();
    }
    if let Some(title) = ground.catalog.shown_title(person) {
        let tinted = worn_of(ground, person).is_some_and(|worn| worn.title_tint.is_some());
        let colour = title_colour_for(ground, person, title);
        return text(title.name(ground.words.lang()).to_owned())
            .font(if tinted { theme::SANS_SEMI } else { theme::SANS })
            .size(size)
            .line_height(1.15)
            .wrapping(text::Wrapping::None)
            .color(ui::faded(colour))
            .into();
    }
    text(ground.words.t("no-title")).font(theme::SANS).size(size).line_height(1.15).wrapping(text::Wrapping::None).color(ui::faded(FAINT)).into()
}

pub(crate) fn pp_of(words: &Words, pp: u32) -> String {
    format!("{} PP", words.lang().group(u64::from(pp)))
}

pub(crate) fn decimal(words: &Words, value: f32, places: usize) -> String {
    let made = format!("{value:.places$}");
    match words.lang() {
        crate::lang::Lang::En => made,
        crate::lang::Lang::Ru => made.replace('.', ","),
    }
}

pub(crate) fn rank_of(words: &Words, rank: u32) -> String {
    if rank == 0 {
        "—".to_owned()
    } else {
        format!("#{}", words.lang().group(u64::from(rank)))
    }
}

pub(crate) fn shown_value(words: &Words, board: Board, person: &Person) -> String {
    shown_value_at(words, board, person, 1.0)
}

pub(crate) fn shown_value_at(words: &Words, board: Board, person: &Person, f: f64) -> String {
    let counted = |value: f64| (value * f).round() as u64;
    match board {
        Board::Pp => pp_of(words, counted(f64::from(person.pp)) as u32),
        Board::Accuracy => words.percent(f64::from(person.accuracy) * f),
        Board::Plays => words.lang().group(counted(f64::from(person.plays))),
        Board::Hours => format!("{} {}", words.lang().group(counted(f64::from(person.hours))), words.t("hours-short")),
        Board::Score => words.lang().group(counted(person.score as f64)),
        Board::HitsPerPlay => decimal(words, (f64::from(person.hits_per_play) * f) as f32, 1),
    }
}

pub(crate) fn moved<'a>(by: i32) -> Element<'a, Message> {
    if by == 0 {
        return Space::new().width(0.0).height(0.0).into();
    }
    let (icon, colour) = if by > 0 { (crate::glyphs::Icon::Up, theme::HIT_100) } else { (crate::glyphs::Icon::Down, ACCENT) };
    let k = ui::fade();
    container(row![crate::glyphs::glyph(icon, 10.0, colour), text(by.unsigned_abs().to_string()).font(theme::MONO_BOLD).size(10.5).color(ui::faded(colour))].spacing(2).align_y(iced::Center))
        .padding(Padding { top: 1.0, right: 6.0, bottom: 1.0, left: 4.0 })
        .style(move |_| container::Style {
            background: Some(Background::Color(Color { a: 0.13 * k, ..colour })),
            border: Border { radius: 7.0.into(), ..Border::default() },
            ..container::Style::default()
        })
        .into()
}

fn country_lookup(code: &str, lang: crate::lang::Lang) -> Option<&'static str> {
    let up = code.trim().to_ascii_uppercase();
    let ru = matches!(lang, crate::lang::Lang::Ru);
    let found = match up.as_str() {
        "RU" => if ru { "Россия" } else { "Russia" },
        "BY" => if ru { "Беларусь" } else { "Belarus" },
        "UA" => if ru { "Украина" } else { "Ukraine" },
        "KZ" => if ru { "Казахстан" } else { "Kazakhstan" },
        "UZ" => if ru { "Узбекистан" } else { "Uzbekistan" },
        "KG" => if ru { "Киргизия" } else { "Kyrgyzstan" },
        "AM" => if ru { "Армения" } else { "Armenia" },
        "AZ" => if ru { "Азербайджан" } else { "Azerbaijan" },
        "GE" => if ru { "Грузия" } else { "Georgia" },
        "MD" => if ru { "Молдова" } else { "Moldova" },
        "TJ" => if ru { "Таджикистан" } else { "Tajikistan" },
        "TM" => if ru { "Туркменистан" } else { "Turkmenistan" },
        "EE" => if ru { "Эстония" } else { "Estonia" },
        "LV" => if ru { "Латвия" } else { "Latvia" },
        "LT" => if ru { "Литва" } else { "Lithuania" },
        "PL" => if ru { "Польша" } else { "Poland" },
        "DE" => if ru { "Германия" } else { "Germany" },
        "FR" => if ru { "Франция" } else { "France" },
        "GB" => if ru { "Великобритания" } else { "United Kingdom" },
        "US" => if ru { "США" } else { "United States" },
        "CA" => if ru { "Канада" } else { "Canada" },
        "AU" => if ru { "Австралия" } else { "Australia" },
        "NZ" => if ru { "Новая Зеландия" } else { "New Zealand" },
        "JP" => if ru { "Япония" } else { "Japan" },
        "KR" => if ru { "Южная Корея" } else { "South Korea" },
        "CN" => if ru { "Китай" } else { "China" },
        "TW" => if ru { "Тайвань" } else { "Taiwan" },
        "HK" => if ru { "Гонконг" } else { "Hong Kong" },
        "SG" => if ru { "Сингапур" } else { "Singapore" },
        "MY" => if ru { "Малайзия" } else { "Malaysia" },
        "ID" => if ru { "Индонезия" } else { "Indonesia" },
        "PH" => if ru { "Филиппины" } else { "Philippines" },
        "TH" => if ru { "Таиланд" } else { "Thailand" },
        "VN" => if ru { "Вьетнам" } else { "Vietnam" },
        "IN" => if ru { "Индия" } else { "India" },
        "TR" => if ru { "Турция" } else { "Turkey" },
        "IL" => if ru { "Израиль" } else { "Israel" },
        "AE" => if ru { "ОАЭ" } else { "United Arab Emirates" },
        "SA" => if ru { "Саудовская Аравия" } else { "Saudi Arabia" },
        "QA" => if ru { "Катар" } else { "Qatar" },
        "KW" => if ru { "Кувейт" } else { "Kuwait" },
        "BH" => if ru { "Бахрейн" } else { "Bahrain" },
        "OM" => if ru { "Оман" } else { "Oman" },
        "JO" => if ru { "Иордания" } else { "Jordan" },
        "LB" => if ru { "Ливан" } else { "Lebanon" },
        "IQ" => if ru { "Ирак" } else { "Iraq" },
        "IR" => if ru { "Иран" } else { "Iran" },
        "FI" => if ru { "Финляндия" } else { "Finland" },
        "SE" => if ru { "Швеция" } else { "Sweden" },
        "NO" => if ru { "Норвегия" } else { "Norway" },
        "DK" => if ru { "Дания" } else { "Denmark" },
        "IS" => if ru { "Исландия" } else { "Iceland" },
        "NL" => if ru { "Нидерланды" } else { "Netherlands" },
        "BE" => if ru { "Бельгия" } else { "Belgium" },
        "LU" => if ru { "Люксембург" } else { "Luxembourg" },
        "CH" => if ru { "Швейцария" } else { "Switzerland" },
        "AT" => if ru { "Австрия" } else { "Austria" },
        "CZ" => if ru { "Чехия" } else { "Czechia" },
        "SK" => if ru { "Словакия" } else { "Slovakia" },
        "HU" => if ru { "Венгрия" } else { "Hungary" },
        "RO" => if ru { "Румыния" } else { "Romania" },
        "BG" => if ru { "Болгария" } else { "Bulgaria" },
        "RS" => if ru { "Сербия" } else { "Serbia" },
        "HR" => if ru { "Хорватия" } else { "Croatia" },
        "SI" => if ru { "Словения" } else { "Slovenia" },
        "BA" => if ru { "Босния и Герцеговина" } else { "Bosnia and Herzegovina" },
        "ME" => if ru { "Черногория" } else { "Montenegro" },
        "MK" => if ru { "Северная Македония" } else { "North Macedonia" },
        "AL" => if ru { "Албания" } else { "Albania" },
        "GR" => if ru { "Греция" } else { "Greece" },
        "CY" => if ru { "Кипр" } else { "Cyprus" },
        "MT" => if ru { "Мальта" } else { "Malta" },
        "IT" => if ru { "Италия" } else { "Italy" },
        "ES" => if ru { "Испания" } else { "Spain" },
        "PT" => if ru { "Португалия" } else { "Portugal" },
        "IE" => if ru { "Ирландия" } else { "Ireland" },
        "AD" => if ru { "Андорра" } else { "Andorra" },
        "MC" => if ru { "Монако" } else { "Monaco" },
        "LI" => if ru { "Лихтенштейн" } else { "Liechtenstein" },
        "SM" => if ru { "Сан-Марино" } else { "San Marino" },
        "BR" => if ru { "Бразилия" } else { "Brazil" },
        "AR" => if ru { "Аргентина" } else { "Argentina" },
        "CL" => if ru { "Чили" } else { "Chile" },
        "CO" => if ru { "Колумбия" } else { "Colombia" },
        "PE" => if ru { "Перу" } else { "Peru" },
        "MX" => if ru { "Мексика" } else { "Mexico" },
        "UY" => if ru { "Уругвай" } else { "Uruguay" },
        "PY" => if ru { "Парагвай" } else { "Paraguay" },
        "BO" => if ru { "Боливия" } else { "Bolivia" },
        "VE" => if ru { "Венесуэла" } else { "Venezuela" },
        "EC" => if ru { "Эквадор" } else { "Ecuador" },
        "CR" => if ru { "Коста-Рика" } else { "Costa Rica" },
        "PA" => if ru { "Панама" } else { "Panama" },
        "DO" => if ru { "Доминикана" } else { "Dominican Republic" },
        "PR" => if ru { "Пуэрто-Рико" } else { "Puerto Rico" },
        "GT" => if ru { "Гватемала" } else { "Guatemala" },
        "HN" => if ru { "Гондурас" } else { "Honduras" },
        "SV" => if ru { "Сальвадор" } else { "El Salvador" },
        "NI" => if ru { "Никарагуа" } else { "Nicaragua" },
        "CU" => if ru { "Куба" } else { "Cuba" },
        "JM" => if ru { "Ямайка" } else { "Jamaica" },
        "TT" => if ru { "Тринидад и Тобаго" } else { "Trinidad and Tobago" },
        "ZA" => if ru { "ЮАР" } else { "South Africa" },
        "EG" => if ru { "Египет" } else { "Egypt" },
        "MA" => if ru { "Марокко" } else { "Morocco" },
        "DZ" => if ru { "Алжир" } else { "Algeria" },
        "TN" => if ru { "Тунис" } else { "Tunisia" },
        "NG" => if ru { "Нигерия" } else { "Nigeria" },
        "KE" => if ru { "Кения" } else { "Kenya" },
        "MN" => if ru { "Монголия" } else { "Mongolia" },
        "PK" => if ru { "Пакистан" } else { "Pakistan" },
        "BD" => if ru { "Бангладеш" } else { "Bangladesh" },
        "LK" => if ru { "Шри-Ланка" } else { "Sri Lanka" },
        "NP" => if ru { "Непал" } else { "Nepal" },
        "MM" => if ru { "Мьянма" } else { "Myanmar" },
        "KH" => if ru { "Камбоджа" } else { "Cambodia" },
        "LA" => if ru { "Лаос" } else { "Laos" },
        "BN" => if ru { "Бруней" } else { "Brunei" },
        "MV" => if ru { "Мальдивы" } else { "Maldives" },
        "MO" => if ru { "Макао" } else { "Macao" },
        _ => return None,
    };
    Some(found)
}

pub(crate) fn country_name(code: &str, lang: crate::lang::Lang) -> String {
    country_lookup(code, lang).map(str::to_owned).unwrap_or_else(|| code.trim().to_ascii_uppercase())
}

pub(crate) fn country_label(code: &str, fallback_name: &str, lang: crate::lang::Lang) -> String {
    if let Some(found) = country_lookup(code, lang) {
        return found.to_owned();
    }
    let fallback = fallback_name.trim();
    if !fallback.is_empty() {
        return fallback.to_owned();
    }
    code.trim().to_ascii_uppercase()
}

pub(crate) fn flag<'a>(ground: &Ground<'a>, code: &str, high: f32) -> Element<'a, Message> {
    let code = code.trim();
    if code.chars().count() != 2 {
        return Space::new().width(0.0).height(0.0).into();
    }
    let wide = (high * 36.0 / 26.0).round();
    let k = ui::fade();
    let radius = high * 0.2;
    let shadow = Shadow {
        color: Color::from_rgba(0.0, 0.0, 0.0, 0.78 * k),
        offset: iced::Vector::new(0.0, 1.0),
        blur_radius: 4.5,
    };
    let badge: Element<'a, Message> = if let Some(handle) = ground.flags.get(&code.to_ascii_lowercase()) {
        let picture = iced::widget::svg(handle.clone()).width(wide).height(high).opacity(k);
        let clipped = container(picture)
            .width(wide)
            .height(high)
            .clip(true)
            .style(move |_| container::Style {
                border: Border { radius: radius.into(), ..Border::default() },
                text_color: None,
                background: Some(Background::Color(Color::from_rgba(0.035, 0.012, 0.018, 0.88 * k))),
                shadow: Shadow::default(),
                snap: k > 0.0,
            });
        container(clipped)
            .width(wide)
            .height(high)
            .style(move |_| container::Style {
                border: Border { radius: radius.into(), ..Border::default() },
                background: Some(Background::Color(Color::from_rgba(0.035, 0.012, 0.018, 0.88 * k))),
                shadow,
                snap: k > 0.0,
                ..container::Style::default()
            })
            .into()
    } else {
        container(text(code.to_ascii_uppercase()).font(theme::MONO_BOLD).size((high * 0.62).max(7.5)).color(ui::faded(INK)))
            .width(wide)
            .height(high)
            .center_x(wide)
            .center_y(high)
            .style(move |_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.055, 0.02, 0.03, 0.92 * k))),
                border: crate::theme::edge(Color::from_rgba(1.0, 1.0, 1.0, 0.1 * k), 1.0, radius),
                shadow,
                ..container::Style::default()
            })
            .into()
    };
    ui::tip(badge, country_name(code, ground.words.lang()))
}

pub(crate) fn columns_for(ground: &Ground<'_>, target: f32) -> usize {
    let room = (ground.width - 80.0).max(target);
    ((room / target).round() as usize).clamp(1, 6)
}

pub(crate) fn grid<'a>(cells: Vec<Element<'a, Message>>, columns: usize, gap: f32) -> Element<'a, Message> {
    crate::board::flowing(cells.into_iter().enumerate().collect(), gap).across(columns).into()
}

pub(crate) fn source_state<'a>(ground: &Ground<'a>, source: &str) -> Element<'a, Message> {
    let w = ground.words;
    let quiet = |words: String, colour: Color| -> Element<'a, Message> {
        button(ui::mono_small(words, colour)).padding(0).style(ui::button_faded(theme::bare)).on_press(Message::Refresh).into()
    };
    if ground.failed.contains(source) && !ground.loading.contains(source) {
        return quiet(w.t("news-failed"), ACCENT);
    }
    ui::turning_if(ground.loading.contains(source), TURNING)
}

pub(crate) fn empty_panel<'a>(icon: Icon, title: String, note: Option<String>) -> Element<'a, Message> {
    let k = ui::fade();
    let badge = container(glyph(icon, 16.0, MUTED))
        .center(38.0)
        .style(move |_| container::Style {
            background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.045 * k))),
            border: Border { radius: 19.0.into(), ..Border::default() },
            ..container::Style::default()
        });
    let mut body = column![
        badge,
        text(title).font(theme::SANS_SEMI).size(14.5).color(ui::faded(INK)).align_x(iced::alignment::Horizontal::Center),
    ]
    .spacing(10)
    .align_x(iced::Center);
    if let Some(note) = note {
        body = body.push(
            text(note).font(theme::SANS).size(12.5).color(ui::faded(MUTED)).align_x(iced::alignment::Horizontal::Center),
        );
    }
    let panel = container(body)
        .padding([24, 28])
        .max_width(360.0)
        .style(move |_| container::Style {
            background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.028 * k))),
            border: Border { radius: theme::CARD_RADIUS.into(), ..Border::default() },
            ..container::Style::default()
        });
    container(panel).width(Length::Fill).height(Length::Fill).center(Length::Fill).into()
}

pub(crate) fn empty<'a>(words: String) -> Element<'a, Message> {
    let k = ui::fade();
    let panel = container(
        text(words).font(theme::SANS).size(13.0).color(ui::faded(MUTED)).align_x(iced::alignment::Horizontal::Center),
    )
    .padding([16, 22])
    .max_width(360.0)
    .style(move |_| container::Style {
        background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.025 * k))),
        border: Border { radius: theme::CARD_RADIUS.into(), ..Border::default() },
        ..container::Style::default()
    });
    container(panel).width(Length::Fill).height(Length::Fill).center(Length::Fill).into()
}

pub(crate) fn ago(words: &Words, minutes: u32) -> String {
    match minutes {
        0 => words.t("online"),
        m if m < 60 => words.n("minutes-ago", u64::from(m)),
        m if m < 24 * 60 => words.n("hours-ago", u64::from(m / 60)),
        u32::MAX => "—".to_owned(),
        m => words.n("days-ago", u64::from(m / (24 * 60))),
    }
}

pub(crate) fn since<'a>(ground: &Ground<'a>, at: i64) -> String {
    let w = ground.words;
    let seconds = (ground.now_unix - at).max(0);
    match seconds {
        s if s < 90 => w.t("live-now"),
        s if s < 3600 => w.n("minutes-ago", (s / 60) as u64),
        s if s < 86_400 => w.n("hours-ago", (s / 3600) as u64),
        s => w.n("days-ago", (s / 86_400) as u64),
    }
}

pub(crate) fn line_of(ground: &Ground<'_>, map: usize) -> String {
    ground.catalog.maps.get(map).map(|map| map.line.clone()).unwrap_or_default()
}

pub(crate) fn title_chip_for<'a>(ground: &Ground<'a>, person: &Person, title: &Title) -> Element<'a, Message> {
    let colour = title_colour_for(ground, person, title);
    container(text(title.name(ground.words.lang()).to_owned()).font(theme::SANS_SEMI).size(12.5).color(ui::faded(colour)))
        .padding([2, 0])
        .into()
}

fn friend_person(catalog: &Catalog, name: &str) -> Option<usize> {
    let name = name.trim().to_lowercase();
    catalog.people.iter().position(|person| person.name.trim().to_lowercase() == name)
}

fn people_match(name: &str, query: &str) -> bool {
    name.to_lowercase().contains(&query.trim().to_lowercase())
}

pub(crate) fn friends_said<'a>(ground: &Ground<'a>) -> Option<Element<'a, Message>> {
    let w = ground.words;
    match &ground.catalog.friends_state {
        Friends::Staged | Friends::Ready if ground.catalog.friends.is_empty() => {
            Some(empty_panel(Icon::People, w.t("friends-empty-title"), Some(w.t("friends-empty-note"))))
        }
        Friends::Staged | Friends::Ready => None,
        Friends::Waiting => Some(container(ui::turning(TURNING_LARGE)).width(Length::Fill).height(Length::Fill).center(Length::Fill).into()),
        Friends::Need(need) => Some(empty(w.t(if need == "friends" { "friends-relink" } else { "friends-link" }))),
        Friends::Failed => Some(
            container(button(ui::mono_small(w.t("news-failed"), ACCENT)).padding(0).style(ui::button_faded(theme::bare)).on_press(Message::Again))
                .width(Length::Fill)
                .height(Length::Fill)
                .center(Length::Fill)
                .into(),
        ),
    }
}

pub(crate) fn channel_tools<'a>(ground: &Ground<'a>) -> Element<'a, Message> {
    let w = ground.words;
    let k = ui::fade();
    let mut chips = row![].spacing(6).align_y(iced::Center);
    for channel in ground.channels {
        let chip = row![
            ui::mono_small(format!("@{channel}"), MUTED),
            button(text(theme::CROSS).size(10.0).color(ui::faded(FAINT))).padding([0, 2]).style(ui::button_faded(theme::bare)).on_press(Message::ChannelRemove(channel.clone())),
        ]
        .spacing(4)
        .align_y(iced::Center);
        chips = chips.push(container(chip).padding([2, 8]).style(move |_| container::Style {
            background: Some(Background::Color(ui::dim(theme::mix_color(
                Color::from_rgba(1.0, 1.0, 1.0, 0.05), theme::WINTER_ACCENT_TINT, theme::winter_t(),
            ), k))),
            border: Border { radius: 10.0.into(), ..Border::default() },
            ..container::Style::default()
        }));
    }
    let adding = row![
        text_input(&w.t("channel-hint"), ground.channel_draft)
            .on_input(Message::ChannelDraft)
            .on_submit(Message::ChannelAdd)
            .size(12.0)
            .padding([4, 8])
            .width(Length::Fill)
            .style(theme::field_faded(ui::fade())),
        button(text(w.t("channel-add")).font(theme::SANS_SEMI).size(theme::CAPTION)).padding([5, 10]).style(ui::button_faded(theme::pill(false))).on_press(Message::ChannelAdd),
    ]
    .spacing(6)
    .align_y(iced::Center);
    column![chips, adding].spacing(8).into()
}

fn panel_from(ground: &Ground<'_>) -> Option<iced::Rectangle> {
    ground.panel_from
}

fn stage_look() -> crate::unfold::Look {
    let k = ui::fade();
    crate::unfold::Look {
        fill: Color { a: k, ..theme::SLAB_SOLID },
        line: Color::from_rgba(1.0, 1.0, 1.0, 0.1 * k),
        veil: Color::from_rgba(0.027, 0.012, 0.016, 0.88 * k),
        radius: 16.0,
    }
}

pub(crate) fn rich<'a>(spans: &[news::Span], colour: Color, size: f32) -> Element<'a, Message> {
    rich_as(spans, colour, size, false)
}

pub(crate) fn rich_as<'a>(spans: &[news::Span], colour: Color, size: f32, heading: bool) -> Element<'a, Message> {
    let made: Vec<iced::widget::text::Span<'a, String>> = spans
        .iter()
        .map(|piece| {
            let font = match (piece.code, piece.bold || heading) {
                (true, _) => theme::MONO,
                (false, true) => theme::SANS_SEMI,
                (false, false) => theme::SANS,
            };
            let span = iced::widget::span(ui::settled(&piece.text)).font(font).size(if piece.code { size - 1.0 } else { size }).color(ui::faded(colour));
            match &piece.link {
                Some(link) => span.link(link.clone()).color(ui::faded(ACCENT)).underline(true),
                None => span,
            }
        })
        .collect();
    iced::widget::rich_text(made).on_link_click(Message::Open).line_height(1.45).width(Length::Fill).into()
}

fn blocks<'a>(list: &[news::Block], skip_image: Option<&str>, size: f32, picture: &dyn Fn(&str) -> Element<'a, Message>) -> Vec<Element<'a, Message>> {
    list.iter()
        .filter(|block| !matches!(block, news::Block::Image(url) if Some(url.as_str()) == skip_image))
        .map(|block| match block {
            news::Block::Heading(spans) => rich_as(spans, INK, theme::LEAD + 1.0, true),
            news::Block::Text(spans) => rich(spans, INK, size),
            news::Block::Item(spans) => row![text("•").font(theme::SANS_SEMI).size(size).color(ui::faded(ACCENT)), rich(spans, INK, size)].spacing(10).into(),
            news::Block::Quote(spans) => row![
                container(Space::new()).width(2.0).height(Length::Fill).style(ui::box_faded(|_| container::Style {
                    background: Some(Background::Color(Color { a: 0.7, ..ACCENT })),
                    border: Border { radius: 1.0.into(), ..Border::default() },
                    ..container::Style::default()
                })),
                rich(spans, MUTED, size),
            ]
            .spacing(14)
            .height(Length::Shrink)
            .into(),
            news::Block::Image(url) => picture(url),
        })
        .collect()
}

fn reader<'a>(ground: &Ground<'a>, reading: &'a Reading) -> Element<'a, Message> {
    let w = ground.words;
    let k = ground.read_k;
    let mut look = stage_look();
    look.veil = Color::TRANSPARENT;
    if let Reading::Score(_) | Reading::Title { .. } = reading {
        let sheet = ui::fading(sheet_seen(k), || match reading {
            Reading::Score(scored) => crate::sheets::score(ground, scored),
            Reading::Title { code, who } => crate::sheets::title(ground, code, *who),
            _ => Space::new().into(),
        });
        return crate::unfold::unfold(sheet, None, panel_from(ground), k, Message::Unread).wide(crate::sheets::WIDE).room(STAGE_ROOM).look(look).fit().into();
    }
    let after = ui::fading(sheet_seen(k), || -> Element<'a, Message> {
        let picture = |url: &str| -> Element<'a, Message> {
            ui::smooth(match ground.pictures.get(&wide(url)) {
                Some(handle) => image(handle.clone()).width(Length::Fill).content_fit(iced::ContentFit::Contain).opacity(ui::fade() * ground.picture_shown(&wide(url))).into(),
                None => Element::from(container(ui::fine_hatch()).width(Length::Fill).height(220.0)),
            })
        };
        let (source, title, meta, mut body): (String, String, String, Vec<Element<'a, Message>>) = match reading {
            Reading::Score(_) | Reading::Title { .. } => (String::new(), String::new(), String::new(), Vec::new()),
            Reading::Story(story) => {
                let story = ground.news.stories.iter().find(|fresh| fresh.url == story.url).unwrap_or(story);
                let mut body: Vec<Element<'a, Message>> = Vec::new();
                if let Some(url) = &story.image {
                    body.push(picture(url));
                }
                if story.body.is_empty() {
                    body.push(rich(&[news::Span::plain(&story.lead)], INK, theme::BODY));
                }
                body.extend(blocks(&story.body, story.image.as_deref(), theme::BODY, &picture));
                (w.t("panel-news"), story.title.clone(), w.day(story.at, ground.now_unix) + "  " + &w.clock(story.at), body)
            }
            Reading::Post(post) => {
                let post = ground.news.posts.iter().find(|fresh| fresh.url == post.url).unwrap_or(post);
                let mut body: Vec<Element<'a, Message>> = Vec::new();
                let mut photos: Vec<&String> = post.images.iter().collect();
                if photos.is_empty() {
                    photos.extend(post.image.iter());
                }
                for url in photos {
                    body.push(picture(url));
                }
                for video in &post.videos {
                    body.push(video_tile(ground, video, true, 300.0, 0.0));
                }
                if post.body.is_empty() {
                    body.push(rich(&[news::Span::plain(&post.text)], INK, theme::LEAD));
                }
                body.extend(blocks(&post.body, None, theme::LEAD, &picture));
                (format!("@{}", post.channel), post.name.clone(), w.day(post.at, ground.now_unix) + "  " + &w.clock(post.at), body)
            }
            Reading::Build(build) => {
                let build = ground.news.builds.iter().find(|fresh| fresh.url == build.url).unwrap_or(build);
                let mut body: Vec<Element<'a, Message>> = Vec::new();
                let mut categories: Vec<&str> = Vec::new();
                for change in &build.changes {
                    if !categories.contains(&change.category.as_str()) {
                        categories.push(&change.category);
                    }
                }
                for category in categories {
                    body.push(ui::section(category.to_owned()));
                    for change in build.changes.iter().filter(|change| change.category == category) {
                        body.push(
                            row![
                                text("•").font(theme::SANS_SEMI).size(theme::BODY).color(ui::faded(if change.major { ACCENT } else { FAINT })),
                                text(change.title.clone()).font(if change.major { theme::SANS_SEMI } else { theme::SANS }).size(theme::BODY).color(ui::faded(if change.major { INK } else { MUTED })),
                            ]
                            .spacing(10)
                            .into(),
                        );
                    }
                }
                (build.stream.clone(), format!("{} {}", build.stream, build.version), w.day(build.at, ground.now_unix), body)
            }
        };
        body.push(container(ui::primary(w.t("read-outside"), Some(Message::Open(reading.url().to_owned())))).padding(Padding::ZERO.top(8.0)).into());
        let head = column![
            row![ui::label(source.clone(), FAINT), ui::grow(), ui::close_square(Some(Message::Unread), ui::CLOSE_SIDE)].align_y(iced::Center),
            text(ui::settled(&title)).font(theme::SANS_SEMI).size(theme::TITLE).color(ui::faded(INK)),
            ui::mono_small(meta, FAINT),
        ]
        .spacing(6);
        let body = scrollable(container(iced::widget::Column::with_children(body).spacing(14)).padding(Padding::ZERO.right(10.0))).style(ui::thin_scroll).direction(ui::hidden_bar()).width(Length::Fill).height(Length::Shrink);
        let body = crate::glide::brim(body).on(theme::SLAB_SOLID).bottom().high(22.0);
        container(column![head, body].spacing(16)).padding([22, 26]).width(Length::Fill).into()
    });
    crate::unfold::unfold(after, None, panel_from(ground), k, Message::Unread).wide(READ_WIDE).room(STAGE_ROOM).look(look).fit().into()
}

const PERSON_FACE: f32 = 58.0;
const PERSON_PLACE: f32 = 28.0;
const PERSON_HIGH: f32 = 108.0;
const PEOPLE_HEAD_SPACE: f32 = 72.0;
const SUPPORTER: Color = Color::from_rgb(1.0, 0.4, 0.671);
const CREATOR_TIER: usize = 2;
const CREATOR_STAGE: u8 = 4;

pub(crate) fn prepare_creator_badge() {
    crate::badge::prepare(CREATOR_TIER, CREATOR_STAGE);
}

pub(crate) fn people_window(total_rows: usize, offset: f32, view_high: f32) -> (usize, usize) {
    if total_rows == 0 {
        return (0, 0);
    }
    let stride = PERSON_HIGH + PEOPLE_GAP;
    let view = view_high.max(400.0);
    let overscan = 3.0 * stride;
    // Resizing from one column to two or dropping people during a refresh
    // reduces the scroll range before the widget emits its next offset.
    let last_page = (PEOPLE_HEAD_SPACE + total_rows as f32 * stride + 28.0 - view).max(0.0);
    let offset = offset.min(last_page).max(0.0);
    let top = (offset - PEOPLE_HEAD_SPACE - overscan).max(0.0);
    let bottom = (offset - PEOPLE_HEAD_SPACE + view + overscan).max(0.0);
    let first = ((top / stride).floor() as usize).min(total_rows);
    let last = ((bottom / stride).ceil() as usize).clamp(first, total_rows);
    (first, last)
}


enum Someone<'a> {
    Member(usize, &'a Person),
    Friend(&'a Friend),
}

impl Someone<'_> {
    fn cover(&self) -> &str {
        match self {
            Someone::Member(_, person) => &person.cover,
            Someone::Friend(friend) => &friend.cover,
        }
    }

    fn name(&self) -> &str {
        match self {
            Someone::Member(_, person) => &person.name,
            Someone::Friend(friend) => &friend.name,
        }
    }

    fn pp(&self) -> u32 {
        match self {
            Someone::Member(_, person) => person.pp,
            Someone::Friend(friend) => friend.pp,
        }
    }

    fn rank(&self) -> u32 {
        match self {
            Someone::Member(_, person) => person.rank,
            Someone::Friend(friend) => friend.rank,
        }
    }

    fn online(&self) -> bool {
        match self {
            Someone::Member(_, person) => person.online,
            Someone::Friend(friend) => friend.online,
        }
    }
}

fn friend_names(catalog: &Catalog) -> std::collections::HashSet<String> {
    catalog.friends.iter().map(|friend| friend.name.to_lowercase()).collect()
}

fn everyone_of(catalog: &Catalog) -> Vec<Someone<'_>> {
    let mut everyone: Vec<Someone<'_>> = catalog.people.iter().enumerate().map(|(at, person)| Someone::Member(at, person)).collect();
    everyone.extend(catalog.friends.iter().filter(|friend| friend_person(catalog, &friend.name).is_none()).map(Someone::Friend));
    everyone
}

fn takes_one(filter: PeopleFilter, one: &Someone<'_>, friends: &std::collections::HashSet<String>) -> bool {
    match one {
        Someone::Member(_, person) => filter.takes(person, friends.contains(&person.name.to_lowercase())),
        Someone::Friend(friend) => filter.takes_friend(friend),
    }
}

fn shown_of<'b, 'a>(everyone: &'b [Someone<'a>], friends: &std::collections::HashSet<String>, filter: PeopleFilter, query: &str, order: PeopleOrder) -> Vec<&'b Someone<'a>> {
    let mut shown: Vec<&Someone<'a>> = everyone.iter().filter(|one| takes_one(filter, one, friends) && people_match(one.name(), query)).collect();
    match order {
        PeopleOrder::Pp => shown.sort_by(|a, b| b.pp().cmp(&a.pp())),
        PeopleOrder::Name => shown.sort_by_key(|one| one.name().to_lowercase()),
        PeopleOrder::Online => shown.sort_by(|a, b| b.online().cmp(&a.online()).then(b.pp().cmp(&a.pp()))),
    }
    shown
}

pub(crate) fn online_ring(online: bool) -> Color {
    if online { theme::HIT_100 } else { Color::from_rgba(1.0, 1.0, 1.0, 0.3) }
}

fn people<'a>(ground: &Ground<'a>) -> Element<'a, Message> {
    let w = ground.words;
    let catalog = ground.catalog;
    let friends = friend_names(catalog);
    let is_friend = |person: &Person| friends.contains(&person.name.to_lowercase());
    let everyone = everyone_of(catalog);
    let mut members: Vec<usize> = catalog.people.iter().enumerate().filter(|(_, person)| !person.outside).map(|(at, _)| at).collect();
    members.sort_by(|a, b| catalog.people[*b].pp.cmp(&catalog.people[*a].pp));
    let place_of = |at: usize| members.iter().position(|member| *member == at).map(|place| place + 1);

    let tabs = segmented_compact(PeopleFilter::ALL.iter().map(|filter| (w.t(filter.key()), ground.people_filter == *filter, Message::PeopleFilter(*filter))).collect());

    let mut search = row![text_input(&w.t("people-search"), ground.people_query).id(iced::widget::Id::new("community-people-search"))
        .on_input(Message::PeopleSearch).font(theme::SANS).size(14.0).padding([10, 14]).width(Length::Fill).style(theme::field_faded(ui::fade()))].spacing(8).align_y(iced::Center);
    if !ground.people_query.is_empty() {
        search = search.push(button(text(w.t("clear")).font(theme::SANS_SEMI).size(12.0)).padding([8, 10]).style(ui::button_faded(theme::bare)).on_press(Message::PeopleSearch(String::new())));
    }
    let order_button = button(row![
        text(w.t("people-order")).font(theme::SANS).size(14.0).wrapping(text::Wrapping::None).color(ui::faded(FAINT)),
        text(w.t(ground.people_order.key())).font(theme::SANS_SEMI).size(14.0).wrapping(text::Wrapping::None).color(ui::faded(INK)),
        glyph(Icon::Chevron, 14.0, MUTED),
    ].spacing(8).align_y(iced::Center))
    .padding([10, 14])
    .style(ui::button_faded(ui::calm(theme::row(ground.people_orders_open))))
    .on_press(Message::PeopleOrders(!ground.people_orders_open));
    let order_button = crate::dropdown::choices(
        order_button.into(),
        PeopleOrder::ALL.iter().map(|&order| (w.t(order.key()), ground.people_order == order, Message::PeopleOrder(order))),
        240., None, Message::PeopleOrders(false), ground.people_orders_open,
    );
    let search_wide = (ground.width - 780.0).clamp(160.0, 300.0);
    let head = row![tabs, ui::grow(), container(search).width(search_wide), order_button].spacing(16).align_y(iced::Center);

    let shown = shown_of(&everyone, &friends, ground.people_filter, ground.people_query, ground.people_order);
    let body: Element<'a, Message> = if everyone.is_empty() {
        match friends_said(ground) {
            Some(said) => container(said).height(160.0).width(Length::Fill).into(),
            None => container(empty(w.t("community-no-group"))).height(160.0).width(Length::Fill).into(),
        }
    } else if shown.is_empty() {
        container(empty(w.t("people-no-results"))).height(160.0).width(Length::Fill).into()
    } else {
        let across = columns_for(ground, 520.0).clamp(1, 2);
        let body_wide = (ground.width - 80.0).max(320.0);
        let card_wide = (body_wide - across.saturating_sub(1) as f32 * PEOPLE_GAP) / across as f32;
        let total_rows = shown.len().div_ceil(across);
        let (first_row, last_row) = people_window(total_rows, ground.people_offset, ground.feed_view);
        let start = (first_row * across).min(shown.len());
        let end = (last_row * across).min(shown.len());
        let cards: Vec<Element<'a, Message>> = shown[start..end].iter().map(|one| {
            let (place, friend) = match one {
                Someone::Member(at, person) => (if person.outside { None } else { place_of(*at) }, is_friend(person)),
                Someone::Friend(_) => (None, true),
            };
            someone_card(ground, one, place, friend, card_wide)
        }).collect();
        if first_row == 0 && last_row == total_rows {
            grid(cards, across, PEOPLE_GAP)
        } else {
            let stride = PERSON_HIGH + PEOPLE_GAP;
            let mut band = column![].spacing(0);
            if first_row > 0 {
                band = band.push(Space::new().width(Length::Fill).height(first_row as f32 * stride));
            }
            if !cards.is_empty() {
                band = band.push(grid(cards, across, PEOPLE_GAP));
            }
            if last_row < total_rows {
                band = band.push(Space::new().width(Length::Fill).height((total_rows - last_row) as f32 * stride));
            }
            band.into()
        }
    };
    let page = scrollable(container(column![head, body].spacing(20)).width(Length::Fill).padding(Padding { top: 6.0, right: 40.0, bottom: 28.0, left: 40.0 }))
        .id(iced::widget::Id::new("community-people"))
        .on_scroll(|viewport| Message::PeopleScrolled(viewport.absolute_offset().y))
        .style(ui::thin_scroll)
        .direction(ui::hidden_bar())
        .width(Length::Fill)
        .height(Length::Fill);
    page.into()
}

fn someone_card<'a>(ground: &Ground<'a>, one: &Someone<'a>, place: Option<usize>, friend: bool, card_wide: f32) -> Element<'a, Message> {
    let w = ground.words;
    let side = PERSON_FACE;
    let ring = online_ring(one.online());
    let face: Element<'a, Message> = match one {
        Someone::Member(_, person) => ringed(ground, person, side, ring),
        Someone::Friend(friend) => ring_around(friend_face(ground, friend, side), side, ring),
    };
    let country = match one {
        Someone::Member(_, person) => person.country.clone(),
        Someone::Friend(friend) => friend.country.clone(),
    };
    let face: Element<'a, Message> = stack![
        face,
        container(flag(ground, &country, 13.0)).width(side + 6.0).height(side + 2.0).align_x(iced::alignment::Horizontal::Right).align_y(iced::alignment::Vertical::Bottom),
    ]
    .into();
    let place_text = place.map(|place| place.to_string()).unwrap_or_default();
    let place_size = if place_text.len() <= 2 { 20.0 } else {
        ui::fit_size(&place_text, theme::SANS_SEMI, 20.0, 9.0, PERSON_PLACE)
    };
    let number = container(text(place_text).font(theme::SANS_SEMI).size(place_size).wrapping(text::Wrapping::None)
        .line_height(1.0)
        .color(ui::faded(place.and_then(medal).unwrap_or(FAINT))))
        .width(PERSON_PLACE)
        .height(side)
        .center_x(PERSON_PLACE)
        .center_y(side);
    let status = match one {
        Someone::Friend(friend) if !friend.online => friend.seen.map(|_| ago(w, friend.minutes_away(ground.now_unix))).unwrap_or_default(),
        _ => String::new(),
    };
    let (supporter, level, osu_id) = match one {
        Someone::Member(_, person) => (person.supporter, person.support_level, person.osu_id),
        Someone::Friend(friend) => (friend.supporter, friend.support_level, friend.osu_id),
    };
    let ink = match one {
        Someone::Member(_, person) => name_colour(ground, person, INK),
        Someone::Friend(_) if crate::community::creator(osu_id) => crate::badge::name_colour(Some(CREATOR_TIER), CREATOR_STAGE),
        Someone::Friend(_) => INK,
    };
    let main = w.lang().group(u64::from(one.pp()));
    let side_fact = rank_of(w, one.rank());
    let numbers_w = ui::text_width(&main, theme::SANS_SEMI, 26.0)
        .max(ui::text_width(&side_fact, theme::SANS, 13.0))
        .ceil();
    let mark_w = match one {
        Someone::Member(_, person) if mark_of(ground, person).is_some() => 17.0 + 5.0,
        Someone::Friend(_) if crate::community::creator(osu_id) => 18.0 + 5.0,
        _ => 0.0,
    };
    let hearts_w = if supporter {
        let count = level.clamp(1, 3) as f32;
        7.0 + 12.0 + count * 13.0 + (count - 1.0) * 2.0
    } else {
        0.0
    };
    let name_max = (card_wide - 44.0 - PERSON_PLACE - (side + 6.0) - 48.0 - numbers_w - mark_w - hearts_w - 4.0).max(60.0);
    // Shrink to the name so badges stay next to the last letter, while long names scroll inside name_max.
    let said = container(
        ui::marquee(vec![ui::piece(one.name().to_owned(), theme::SANS_SEMI, 19.0, ink)]).width(Length::Shrink)
    )
    .max_width(name_max);
    let mut name = row![match one {
        Someone::Member(_, person) => with_mark(ground, person, said, 17.0),
        Someone::Friend(_) if crate::community::creator(osu_id) => row![said, crate::badge::mark(Some(CREATOR_TIER), CREATOR_STAGE, 18.0)].spacing(5).align_y(iced::Center).into(),
        Someone::Friend(_) => said.into(),
    }]
    .spacing(7)
    .align_y(iced::Center);
    if supporter {
        let k = ui::fade();
        let hearts = row((0..level.clamp(1, 3)).map(|_| glyph(Icon::Heart, 13.0, Color::WHITE))).spacing(2).align_y(iced::Center);
        name = name.push(container(hearts).padding([2, 6]).style(move |_| container::Style {
            background: Some(Background::Color(Color { a: k, ..SUPPORTER })),
            border: Border { radius: 9.0.into(), ..Border::default() },
            ..container::Style::default()
        }));
    }
    let mut has_under = false;
    let mut under = row![].spacing(10).align_y(iced::Center);
    if let Someone::Member(_, person) = one {
        under = under.push(title_line(ground, person, 13.5));
        has_under = true;
    }
    if !status.is_empty() {
        under = under.push(text(status).font(theme::SANS).size(13.0).line_height(1.15).wrapping(text::Wrapping::None).color(ui::faded(FAINT)));
        has_under = true;
    }
    let mut marks = row![].spacing(6).align_y(iced::Center);
    let mut has_marks = false;
    if let Someone::Member(_, person) = one {
        if !person.outside {
            marks = marks.push(ui::tag(w.t("people-mark-chat")));
            has_marks = true;
        }
    }
    if friend {
        marks = marks.push(ui::tag(w.t("people-mark-friend")));
        has_marks = true;
    }
    if let Someone::Member(_, person) = one {
        if person.app {
            marks = marks.push(ui::tag(w.t("people-mark-app")));
            has_marks = true;
        }
    }
    let head: Element<'a, Message> = if has_under {
        column![name, container(under).width(Length::Fill).clip(true)].spacing(3).width(Length::Fill).into()
    } else {
        name.into()
    };
    let mut words = column![head].spacing(7).width(Length::Fill);
    if has_marks {
        words = words.push(marks);
    }
    let main_colour = PEOPLE_RED;
    let numbers = column![
        text(main).font(theme::SANS_SEMI).size(26.0).wrapping(text::Wrapping::None).color(ui::faded(main_colour)),
        text(side_fact).font(theme::SANS).size(13.0).wrapping(text::Wrapping::None).color(ui::faded(MUTED)),
    ]
    .spacing(2)
    .align_x(iced::alignment::Horizontal::Right);
    let inside = row![number, face, container(words).width(Length::Fill).clip(true), numbers].spacing(16).align_y(iced::Center);
    let press = match one {
        Someone::Member(at, _) => Message::Person(Some(*at)),
        Someone::Friend(friend) => Message::Open(format!("https://osu.ppy.sh/users/{}", friend.name)),
    };
    let k = ui::fade();
    let cover = one.cover();
    let back = {
        let shown = ground.picture_shown(cover);
        ui::fading(shown.max(0.001), || backdrop_under(ground.pictures.get(cover), PERSON_HIGH, 18.0, avatar_colour(one.name()), true, (0.93, 0.88, 0.95)))
    };
    let card = button(stack![back, container(inside).padding([14, 22]).height(PERSON_HIGH).center_y(PERSON_HIGH)])
        .padding(0)
        .width(Length::Fill)
        .style(move |_: &Theme, status: button::Status| {
            let lit = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: Some(Background::Color({ let glass = if lit { theme::workspace::TILE_HOVER } else { theme::workspace::PANEL }; Color { a: glass.a * k, ..glass } })),
                text_color: INK,
                border: crate::theme::edge({ let edge = if lit { theme::GLASS_EDGE_LIT } else { theme::GLASS_EDGE }; Color { a: edge.a * k, ..edge } }, 1.0, 18.0),
                shadow: Shadow::default(),
                snap: true,
            }
        })
        .on_press(press)
        .prepare_with(Message::prepare_profile);
    card.into()
}

fn spread<'a>(inside: Element<'a, Message>) -> Element<'a, Message> {
    let spread = scrollable(container(inside).width(Length::Fill).padding(Padding { top: 6.0, right: 40.0, bottom: 28.0, left: 40.0 }))
        .style(ui::thin_scroll)
        .direction(ui::hidden_bar())
        .width(Length::Fill)
        .height(Length::Fill);
    spread.into()
}

#[derive(Debug, Clone)]
pub struct Frost {
    pub width: u32,
    pub height: u32,
    pub pixels: std::sync::Arc<Vec<u8>>,
}

impl Frost {
    pub fn of(bytes: &[u8]) -> Option<Frost> {
        let _guard = crate::ui::media::thumbnail::decode_guard();
        let picture = crate::ui::media::read_picture(std::io::Cursor::new(bytes))?;
        Self::from_picture(&picture)
    }

    pub(crate) fn from_picture(picture: &::image::DynamicImage) -> Option<Frost> {
        let soft = crate::ui::media::thumbnail::fit(picture, FROST_WIDE, 1280)?;
        let (width, height) = soft.dimensions();
        Some(Frost { width, height, pixels: std::sync::Arc::new(soft.into_raw()) })
    }

    fn at(&self, x: f32, y: f32) -> [f32; 3] {
        let (x, y) = (x.clamp(0.0, self.width as f32 - 1.0), y.clamp(0.0, self.height as f32 - 1.0));
        let (x0, y0) = (x.floor() as usize, y.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(self.width as usize - 1), (y0 + 1).min(self.height as usize - 1));
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let texel = |x: usize, y: usize, channel: usize| f32::from(self.pixels[(y * self.width as usize + x) * 4 + channel]);
        std::array::from_fn(|channel| {
            let top = texel(x0, y0, channel) * (1.0 - fx) + texel(x1, y0, channel) * fx;
            let bottom = texel(x0, y1, channel) * (1.0 - fx) + texel(x1, y1, channel) * fx;
            top * (1.0 - fy) + bottom * fy
        })
    }

    pub fn pane(&self, pane: iced::Rectangle, card: iced::Size, round: f32) -> image::Handle {
        let (wide, high) = (self.width.max(1) as f32, self.height.max(1) as f32);
        let (room_wide, room_high) = ((card.width - 4.0).max(1.0), (card.height - 4.0).max(1.0));
        let scale = (room_wide / wide).max(room_high / high);
        let (left, top) = (2.0 + (room_wide - wide * scale) / 2.0, 2.0 + (room_high - high * scale) / 2.0);
        let (out_wide, out_high) = (((pane.width * FROST_DENSE).round() as u32).max(1), ((pane.height * FROST_DENSE).round() as u32).max(1));
        let round = round * FROST_DENSE;
        let mut out = vec![0u8; (out_wide * out_high * 4) as usize];
        for py in 0..out_high {
            for px in 0..out_wide {
                let (fx, fy) = (px as f32 + 0.5, py as f32 + 0.5);
                let colour = self.at((pane.x + fx / FROST_DENSE - left) / scale - 0.5, (pane.y + fy / FROST_DENSE - top) / scale - 0.5);
                let (dx, dy) = ((round - fx).max(fx - (out_wide as f32 - round)).max(0.0), (round - fy).max(fy - (out_high as f32 - round)).max(0.0));
                let cover = (round + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0);
                let at = ((py * out_wide + px) * 4) as usize;
                out[at] = (colour[0] * FROST_LIGHT) as u8;
                out[at + 1] = (colour[1] * FROST_LIGHT) as u8;
                out[at + 2] = (colour[2] * FROST_LIGHT) as u8;
                out[at + 3] = (cover * 255.0) as u8;
            }
        }
        image::Handle::from_rgba(out_wide, out_high, out)
    }
}

const FROST_WIDE: u32 = 640;
const FROST_DENSE: f32 = 2.0;
const FROST_LIGHT: f32 = 0.34;

pub(crate) fn cover_backdrop<'a>(ground: &Ground<'a>, url: &str, high: f32, radius: f32, tint: Color, across: bool) -> Element<'a, Message> {
    let cover = ground.pictures.get(url);
    let shown = ground.picture_shown(url);
    if shown >= 0.999 { backdrop(cover, high, radius, tint, across) } else { ui::fading(shown, || backdrop(cover, high, radius, tint, across)) }
}

pub(crate) fn backdrop<'a>(handle: Option<&image::Handle>, high: f32, radius: f32, tint: Color, across: bool) -> Element<'a, Message> {
    backdrop_under(handle, high, radius, tint, across, if across { (0.9, 0.94, 0.98) } else { (0.8, 0.9, 0.98) })
}

pub(crate) fn backdrop_under<'a>(handle: Option<&image::Handle>, high: f32, radius: f32, tint: Color, across: bool, stops: (f32, f32, f32)) -> Element<'a, Message> {
    let k = ui::fade();
    let angle = if across { std::f32::consts::FRAC_PI_2 } else { std::f32::consts::PI };
    let Some(handle) = handle else {
        return container(Space::new().width(Length::Fill).height(high))
            .style(move |_| container::Style {
                background: Some(Background::Gradient(iced::Gradient::Linear(
                    iced::gradient::Linear::new(iced::Radians(angle)).add_stop(0.0, Color { a: 0.03 * k, ..tint }).add_stop(1.0, Color { a: 0.0, ..tint }),
                ))),
                border: Border { radius: radius.into(), ..Border::default() },
                ..container::Style::default()
            })
            .into();
    };
    let ground = Color::from_rgb(0.047, 0.027, 0.035);
    container(ui::veiled_across(handle.clone(), radius, ground, stops, across)).width(Length::Fill).height(high).into()
}

pub(crate) fn medal(place: usize) -> Option<Color> {
    match place {
        1 => Some(theme::GRADE_S),
        2 => Some(Color::from_rgb8(200, 204, 220)),
        3 => Some(Color::from_rgb8(205, 127, 50)),
        _ => None,
    }
}

pub(crate) fn ringed<'a>(ground: &Ground<'a>, person: &Person, side: f32, ring: Color) -> Element<'a, Message> {
    ring_around(face(ground, person, side), side, ring)
}

struct StatusRing {
    colour: Color,
    band: f32,
}

impl<M> canvas::Program<M> for StatusRing {
    type State = ui::geometry::Drawing<(Color, f32)>;

    fn draw(&self, state: &Self::State, renderer: &Renderer, _: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        if self.colour.a <= 0.01 { return Vec::new(); }
        let colour = theme::live(self.colour);
        vec![state.draw(renderer, bounds.size(), (colour, self.band), |frame| {
            let centre = Point::new(bounds.width / 2.0, bounds.height / 2.0);
            let radius = (bounds.width.min(bounds.height) / 2.0 - self.band / 2.0 - 0.5).max(1.0);
            frame.stroke(&canvas::Path::circle(centre, radius), canvas::Stroke::default().with_color(colour).with_width(self.band));
        })]
    }
}

fn ring_around<'a>(face: Element<'a, Message>, side: f32, ring: Color) -> Element<'a, Message> {
    let outer = side + 4.0;
    let colour = crate::theme::outline(Color { a: ring.a * ui::fade(), ..ring });
    stack![
        container(face).width(outer).height(outer).center(outer),
        iced::widget::Canvas::new(StatusRing { colour, band: 2.0 }).width(outer).height(outer),
    ]
    .width(outer)
    .height(outer)
    .into()
}

pub(crate) struct Standings {
    pub(crate) order: Vec<(usize, f64)>,
}

pub(crate) fn standings(catalog: &Catalog, board: Board, standing: Standing) -> Standings {
    let at = board.index();
    match standing {
        Standing::General => {
            let order: Vec<(usize, f64)> = catalog.ranked(board).into_iter().filter(|who| !catalog.people[*who].outside).map(|who| (who, board.value(&catalog.people[who]))).filter(|(_, value)| *value > 0.0).collect();
            Standings { order }
        }
        Standing::Adaptive => {
            let mut order: Vec<(usize, f64)> = (0..catalog.people.len()).filter(|who| !catalog.people[*who].outside).map(|who| (who, catalog.people[who].gained[at])).filter(|(_, gained)| *gained > 0.0).collect();
            order.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| board.value(&catalog.people[b.0]).total_cmp(&board.value(&catalog.people[a.0]))));
            Standings { order }
        }
    }
}

pub(crate) fn grown(words: &Words, board: Board, value: f64, plus: bool) -> String {
    let sign = if plus { "+" } else { "" };
    match board {
        Board::Pp => format!("{sign}{} PP", words.lang().group(value.round() as u64)),
        Board::Accuracy => format!("{sign}{} {}", decimal(words, value as f32, 2), words.t("board-acc-unit")),
        Board::Plays | Board::Score => format!("{sign}{}", words.lang().group(value.round() as u64)),
        Board::Hours => {
            let minutes = (value / 60.0).round() as u64;
            match (minutes / 60, minutes % 60) {
                (0, m) => format!("{sign}{m} {}", words.t("minutes-short")),
                (h, 0) => format!("{sign}{h} {}", words.t("hours-short")),
                (h, m) => format!("{sign}{h} {} {m:02} {}", words.t("hours-short"), words.t("minutes-short")),
            }
        }
        Board::HitsPerPlay => decimal(words, value as f32, 1),
    }
}

fn whole(words: &Words, board: Board, person: &Person) -> String {
    match board {
        Board::Pp => words.lang().group(u64::from(person.pp)),
        _ => shown_value(words, board, person),
    }
}

struct Said {
    value: String,
    sub: String,
    note: Option<String>,
    moved: Option<Option<i32>>,
}

fn said_for(ground: &Ground<'_>, list: &Standings, place: usize, who: usize, value: f64, f: f64) -> Said {
    let w = ground.words;
    let board = ground.board;
    let person = &ground.catalog.people[who];
    match ground.standing {
        Standing::General => Said {
            value: shown_value_at(w, board, person, f),
            sub: if board == Board::Pp { rank_of(w, person.rank) } else { String::new() },
            note: None,
            moved: None,
        },
        Standing::Adaptive => {
            let was = person.was[board.index()];
            let note = (person.you && place > 1)
                .then(|| list.order.get(place - 2).map(|above| above.1 - value))
                .flatten()
                .filter(|gap| *gap > 0.0)
                .map(|gap| w.with("board-gap", &[("value", grown(w, board, gap, false)), ("place", (place - 1).to_string())]));
            Said {
                value: grown(w, board, value * f, board != Board::HitsPerPlay),
                sub: w.with("board-total", &[("value", whole(w, board, person))]),
                note,
                moved: Some((was > 0).then(|| was as i32 - place as i32)),
            }
        }
    }
}

pub(crate) fn movement<'a>(ground: &Ground<'a>, shift: Option<Option<i32>>) -> Element<'a, Message> {
    let k = ui::fade();
    match shift {
        None => Space::new().width(0.0).height(0.0).into(),
        Some(None) => container(text(ground.words.t("board-new")).font(theme::MONO_BOLD).size(10.0).color(ui::faded(theme::HIT_100)))
            .padding(Padding { top: 3.0, right: 9.0, bottom: 3.0, left: 9.0 })
            .style(move |_| container::Style {
                background: Some(Background::Color(Color { a: k, ..Color::from_rgb8(38, 62, 44) })),
                border: Border { radius: 10.0.into(), ..Border::default() },
                ..container::Style::default()
            })
            .into(),
        Some(Some(0)) => Space::new().width(0.0).height(0.0).into(),
        Some(Some(by)) => moved(by),
    }
}

pub(crate) fn row_style(you: bool, frame: Option<Color>) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let lit = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let edge = if you { ACCENT } else { frame.unwrap_or(Color::WHITE) };
        let strength = match (you, frame.is_some(), lit) {
            (true, _, true) => 0.9,
            (true, _, false) => 0.6,
            (false, true, true) => 0.62,
            (false, true, false) => 0.34,
            (false, false, true) => 0.14,
            (false, false, false) => 0.06,
        };
        button::Style {
            background: Some(Background::Color(Color::from_rgba(0.055, 0.025, 0.033, 0.96))),
            text_color: INK,
            border: crate::theme::edge(Color { a: strength, ..edge }, if you { 1.5 } else { 1.0 }, 14.0),
            shadow: match (frame.or(you.then_some(ACCENT)), lit) {
                (Some(glow), true) => Shadow { color: Color { a: 0.1, ..glow }, offset: iced::Vector::ZERO, blur_radius: 14.0 },
                (Some(glow), false) if frame.is_some() => Shadow { color: Color { a: 0.045, ..glow }, offset: iced::Vector::ZERO, blur_radius: 10.0 },
                _ => Shadow::default(),
            },
            snap: true,
        }
    }
}

fn podium_card<'a>(ground: &Ground<'a>, list: &Standings, place: usize, who: usize, value: f64, high: f32) -> Element<'a, Message> {
    let person = &ground.catalog.people[who];
    let colour = medal(place).unwrap_or(INK);
    let said = said_for(ground, list, place, who, value, ui::tally(ground.section_t.min(ground.shift_t), 0.1 + 0.04 * (3 - place.min(3)) as f32));
    let side = if place == 1 { 68.0 } else { 56.0 };
    let value_colour = if ground.standing == Standing::Adaptive { theme::HIT_100 } else { INK };
    let mut inside = column![
        ringed(ground, person, side, colour),
        row![with_mark(ground, person, container(ui::marquee(vec![ui::piece(person.name.clone(), theme::SANS_SEMI, 16.0, name_colour(ground, person, INK))]).width(Length::Shrink)).max_width(170.0), 16.0), flag(ground, &person.country, 11.0)].spacing(6).align_y(iced::Center),
        title_line(ground, person, 11.5),
        Space::new().height(4.0),
        row![text(said.value).font(theme::SANS_SEMI).size(if place == 1 { 22.0 } else { 19.0 }).wrapping(text::Wrapping::None).color(ui::faded(value_colour)), movement(ground, said.moved)].spacing(8).align_y(iced::Center),
    ]
    .spacing(3)
    .align_x(iced::alignment::Horizontal::Center);
    if !said.sub.is_empty() {
        inside = inside.push(ui::mono_small(said.sub, MUTED));
    }
    if let Some(note) = said.note {
        inside = inside.push(text(note).font(theme::SANS).size(11.5).wrapping(text::Wrapping::None).color(ui::faded(theme::ACCENT_LIGHT)));
    }
    let content = container(inside).width(Length::Fill).height(high).padding([16, 12]).center_x(Length::Fill).align_y(iced::alignment::Vertical::Bottom);
    let card = button(stack![cover_backdrop(ground, &person.cover, high, 14.0, colour, false), content])
        .padding(0)
        .width(Length::FillPortion(1))
        .style(ui::button_faded(ui::calm(row_style(person.you, Some(colour)))))
        .on_press(Message::Person(Some(who)))
        .prepare_with(Message::prepare_profile);
    ui::hover(card, ui::Glow::card(14.0).edge(Color { a: 0.4, ..if person.you { ACCENT } else { colour } }).shadow(Color { a: 0.14, ..colour }))
}

fn board_row<'a>(ground: &Ground<'a>, list: &Standings, place: Option<usize>, who: usize, value: f64) -> Element<'a, Message> {
    let high = 60.0;
    let person = &ground.catalog.people[who];
    let said = match place {
        Some(place) => said_for(ground, list, place, who, value, ui::tally(ground.section_t.min(ground.shift_t), 0.1 + 0.04 * place.min(16) as f32)),
        None => Said { value: "—".to_owned(), sub: ground.words.with("board-total", &[("value", whole(ground.words, ground.board, person))]), note: Some(ground.words.t("board-not-played")), moved: None },
    };
    let value_colour = if ground.standing == Standing::Adaptive && place.is_some() { theme::HIT_100 } else { INK };
    let under: Element<'a, Message> = match &said.note {
        Some(note) => text(note.clone()).font(theme::SANS).size(11.5).wrapping(text::Wrapping::None).color(ui::faded(theme::ACCENT_LIGHT)).into(),
        None => title_line(ground, person, 11.5),
    };
    let mut line = row![
        container(ui::labels::wrapped(place.map_or_else(|| "—".to_owned(), |p| p.to_string()), theme::MONO_BOLD, 14.0, if person.you { ACCENT } else { MUTED })).width(30.0).align_x(iced::alignment::Horizontal::Center),
        ringed(ground, person, 36.0, online_ring(person.online)),
        container(column![row![with_mark(ground, person, ui::marquee(vec![ui::piece(person.name.clone(), theme::SANS_SEMI, 15.0, name_colour(ground, person, if person.you { theme::ACCENT_LIGHT } else { INK }))]).width(Length::Shrink), 15.0), flag(ground, &person.country, 11.0)].spacing(7).align_y(iced::Center), under].spacing(2))
            .width(Length::Fill)
            .clip(true),
    ]
    .spacing(12)
    .align_y(iced::Center);
    if ground.standing == Standing::Adaptive {
        line = line.push(container(movement(ground, said.moved)).width(54.0).center_x(54.0));
    }
    let mut numbers = column![text(said.value).font(theme::SANS_SEMI).size(15.0).wrapping(text::Wrapping::None).color(ui::faded(value_colour))].align_x(iced::alignment::Horizontal::Right).spacing(1);
    if !said.sub.is_empty() {
        numbers = numbers.push(ui::mono_small(said.sub, MUTED));
    }
    line = line.push(container(numbers).width(170.0).align_x(iced::alignment::Horizontal::Right));
    let content = container(line).width(Length::Fill).height(high).padding([0, 16]).center_y(high);
    let card = button(stack![cover_backdrop(ground, &person.cover, high, 14.0, avatar_colour(&person.name), true), content])
        .padding(0)
        .width(Length::Fill)
        .style(ui::button_faded(ui::calm(row_style(person.you, None))))
        .on_press(Message::Person(Some(who)))
        .prepare_with(Message::prepare_profile);
    ui::hover(card, ui::Glow::card(14.0).edge(Color { a: if person.you { 0.35 } else { 0.1 }, ..if person.you { ACCENT } else { Color::WHITE } }).shadow(Color::from_rgba(0.0, 0.0, 0.0, 0.35)))
}

pub(crate) fn segmented<'a>(parts: Vec<(String, bool, Message)>) -> Element<'a, Message> {
    let k = ui::fade();
    let mut line = row![].spacing(2);
    let active = parts.iter().position(|(_, on, _)| *on).unwrap_or(0);
    for (label, on, message) in parts {
        line = line.push(ui::hover(
            button(container(text(label).font(theme::SANS_SEMI).size(14.5)).center_x(Length::Fill))
                .padding([9, 0])
                .width(152.0)
                .style(ui::button_faded(move |_, _| button::Style {
                    background: None,
                    text_color: if on { INK } else { MUTED },
                    border: Border { radius: 10.0.into(), ..Border::default() },
                    shadow: Shadow::default(),
                    snap: true,
                }))
                .on_press(message),
            ui::Glow::row(10.0),
        ));
    }
    let pill = ui::Pill { fill: theme::accent_alpha(0.2), edge: theme::accent_alpha(0.5), radius: 10.0, underline: None };
    container(ui::sliding(line, active, pill))
        .padding(4)
        .style(move |_| container::Style {
            background: Some(Background::Color(Color { a: theme::workspace::PANEL.a * k, ..theme::workspace::PANEL })),
            border: crate::theme::edge(Color::from_rgba(1.0, 1.0, 1.0, 0.06 * k), 1.0, 13.0),
            ..container::Style::default()
        })
        .into()
}

pub(crate) fn segmented_compact<'a>(parts: Vec<(String, bool, Message)>) -> Element<'a, Message> {
    let k = ui::fade();
    let mut line = row![].spacing(2);
    let active = parts.iter().position(|(_, on, _)| *on).unwrap_or(0);
    for (label, on, message) in parts {
        line = line.push(ui::hover(
            button(container(text(label).font(theme::SANS_SEMI).size(13.5).wrapping(text::Wrapping::None)).center_x(Length::Shrink))
                .padding([8, 14])
                .style(ui::button_faded(move |_, _| button::Style {
                    background: None,
                    text_color: if on { INK } else { MUTED },
                    border: Border { radius: 10.0.into(), ..Border::default() },
                    shadow: Shadow::default(),
                    snap: true,
                }))
                .on_press(message),
            ui::Glow::row(10.0),
        ));
    }
    let pill = ui::Pill { fill: theme::accent_alpha(0.2), edge: theme::accent_alpha(0.5), radius: 10.0, underline: None };
    container(ui::sliding(line, active, pill))
        .padding(4)
        .style(move |_| container::Style {
            background: Some(Background::Color(Color { a: theme::workspace::PANEL.a * k, ..theme::workspace::PANEL })),
            border: crate::theme::edge(Color::from_rgba(1.0, 1.0, 1.0, 0.06 * k), 1.0, 13.0),
            ..container::Style::default()
        })
        .into()
}

fn boards<'a>(ground: &Ground<'a>) -> Element<'a, Message> {
    let w = ground.words;
    let catalog = ground.catalog;
    let list = standings(catalog, ground.board, ground.standing);
    let adaptive = ground.standing == Standing::Adaptive;
    let top = ui::appearing(ui::appear(ground.section_t, 0), || {
        let mut chips = row![].spacing(6);
        for board in Board::ALL {
            chips = chips.push(ui::hover(
                button(text(w.t(board.key())).font(theme::SANS_SEMI).size(13.5).color(ui::faded(if ground.board == board { INK } else { MUTED })))
                    .padding([8, 16])
                    .style(ui::button_faded(ui::calm(theme::filter_chip(ground.board == board))))
                    .on_press(Message::Board(board)),
                ui::Glow::tile(theme::CONTROL_RADIUS).edge(Color::from_rgba(1.0, 1.0, 1.0, 0.085)),
            ));
        }
        column![
            container(segmented(vec![
                (w.t("board-general"), ground.standing == Standing::General, Message::Standing(Standing::General)),
                (w.t("board-adaptive"), ground.standing == Standing::Adaptive, Message::Standing(Standing::Adaptive)),
            ]))
            .center_x(Length::Fill),
            container(chips).center_x(Length::Fill),
        ]
        .spacing(12)
        .into()
    });
    let mut page = column![top]
    .spacing(12)
    .width(Length::Fill)
    .max_width(920.0);
    if adaptive && catalog.collecting {
        let date = crate::clock::format_utc(catalog.week_began + 7 * 86_400 + 3 * 3600, "%d.%m");
        page = page.push(container(empty(w.with("board-collecting", &[("date", date)]))).height(200.0));
        return rolled(page.into());
    }
    if list.order.is_empty() {
        let placeholder = if adaptive {
            empty_panel(Icon::Chart, w.t("board-no-gain"), None)
        } else {
            empty_panel(Icon::Trophy, w.t("board-empty-title"), Some(w.t("board-empty-note")))
        };
        page = page.push(container(placeholder).height(240.0));
        return rolled(page.into());
    }
    let podium: Vec<(usize, usize, f64)> = list.order.iter().take(3).enumerate().map(|(at, (who, value))| (at + 1, *who, *value)).collect();
    let mut stand = row![].spacing(12).align_y(iced::alignment::Vertical::Bottom);
    for place in [2usize, 1, 3] {
        match podium.iter().find(|(p, _, _)| *p == place) {
            Some((place, who, value)) => {
                let high = match place {
                    1 => 252.0,
                    2 => 234.0,
                    _ => 222.0,
                };
                let order = [2usize, 1, 0][*place - 1];
                stand = stand.push(ui::appearing(ui::appear(ground.section_t.min(ground.shift_t), order), || podium_card(ground, &list, *place, *who, *value, high)));
            }
            None => stand = stand.push(Space::new().width(Length::FillPortion(1)).height(0.0)),
        }
    }
    page = page.push(stand);
    let mut rows = column![].spacing(8);
    for (at, (who, value)) in list.order.iter().enumerate().skip(3) {
        rows = rows.push(ui::appearing(ui::appear(ground.section_t.min(ground.shift_t), at), || board_row(ground, &list, Some(at + 1), *who, *value)));
    }
    let you_out = catalog.people.iter().position(|p| p.you && !p.outside).filter(|you| !list.order.iter().any(|(who, _)| who == you));
    if let Some(you) = you_out {
        let last = list.order.len();
        rows = rows.push(container(ui::appearing(ui::appear(ground.section_t.min(ground.shift_t), last), || board_row(ground, &list, None, you, 0.0))).padding(Padding::ZERO.top(8.0)));
    }
    page = page.push(rows);
    rolled(page.into())
}

fn comparing<'a>(ground: &Ground<'a>) -> Element<'a, Message> {
    let w = ground.words;
    let people = crate::compare::chosen(ground.pool, ground.compare);
    let full = people.len() >= crate::compare::MOST;
    let search = text_input(&w.t(if full { "compare-full" } else { "compare-add" }), ground.compare_query)
        .id(iced::widget::Id::new("compare-search"))
        .on_input_maybe((!full).then_some(Message::CompareSearch))
        .font(theme::SANS)
        .size(13.0)
        .padding([8, 12])
        .width(300)
        .style(theme::field_faded(ui::fade()));
    let offered: Vec<Element<'a, Message>> = crate::compare::offered(ground.pool, ground.compare, ground.compare_query)
        .into_iter()
        .map(|person| {
            let inside = row![face(ground, person, 22.0), text(person.name.clone()).font(theme::SANS_SEMI).size(13.0).color(ui::faded(INK)), ui::mono_small(format!("{} PP", w.lang().group(u64::from(person.pp))), MUTED)]
                .spacing(8)
                .align_y(iced::Center);
            button(inside).padding([6, 12]).style(ui::button_faded(ui::calm(theme::filter_chip(false)))).on_press(Message::CompareAdd(person.id)).into()
        })
        .collect();
    let mut page = column![ui::appearing(ui::appear(ground.section_t, 0), || container(search).center_x(Length::Fill).into())].spacing(14).width(Length::Fill).max_width(920.0);
    if !offered.is_empty() {
        page = page.push(container(ui::wrap(offered, 6.0)).center_x(Length::Fill));
    }
    if people.len() < 2 {
        let hint = if people.is_empty() { "compare-empty" } else { "compare-hint" };
        let mut alone = column![].spacing(14).align_x(iced::Center);
        if let Some(person) = people.first() {
            alone = alone.push(ringed(ground, person, 64.0, Color::from_rgba(1.0, 1.0, 1.0, 0.22))).push(text(person.name.clone()).font(theme::SANS_SEMI).size(17.0).color(ui::faded(name_colour(ground, person, INK))));
        }
        alone = alone.push(empty(w.t(hint)));
        return rolled(page.push(container(alone).center_x(Length::Fill).padding(Padding::ZERO.top(24.0))).into());
    }
    let label_part = 3;
    let mut heads = row![Space::new().width(Length::FillPortion(label_part))].spacing(12).align_y(iced::alignment::Vertical::Bottom);
    for person in &people {
        let remove = button(text(theme::CROSS).size(11.0).color(ui::faded(FAINT))).padding([2, 4]).style(ui::button_faded(theme::bare)).on_press(Message::CompareRemove(person.id));
        let whose = column![
            ringed(ground, person, 52.0, if person.you { theme::ACCENT } else { Color::from_rgba(1.0, 1.0, 1.0, 0.22) }),
            row![with_mark(ground, person, container(ui::marquee(vec![ui::piece(person.name.clone(), theme::SANS_SEMI, 15.0, name_colour(ground, person, INK))]).width(Length::Shrink)).max_width(140.0), 15.0), flag(ground, &person.country, 11.0)].spacing(6).align_y(iced::Center),
            remove,
        ]
        .spacing(6)
        .align_x(iced::Center);
        heads = heads.push(container(whose).width(Length::FillPortion(2)).center_x(Length::FillPortion(2)));
    }
    let mut table = column![heads].spacing(10);
    let k = ui::fade();
    for (at, compared) in crate::compare::table(w, &people).into_iter().enumerate() {
        let mut line = row![container(text(w.t(compared.line.key())).font(theme::SANS).size(13.0).color(ui::faded(MUTED))).width(Length::FillPortion(label_part))].spacing(12).align_y(iced::Center);
        for ((cell, best), share) in compared.cells.into_iter().zip(compared.best).zip(compared.share) {
            let colour = if best { theme::ACCENT } else { INK };
            let filled = (share.clamp(0.0, 1.0) * 1000.0).round().max(1.0) as u16;
            let bar_colour = if best { theme::ACCENT } else { Color::from_rgba(1.0, 1.0, 1.0, 0.28) };
            let bar = row![
                container(Space::new().height(3.0)).width(Length::FillPortion(filled)).style(move |_| container::Style {
                    background: Some(Background::Color(Color { a: bar_colour.a * k, ..bar_colour })),
                    border: Border { radius: 2.0.into(), ..Border::default() },
                    ..container::Style::default()
                }),
                Space::new().width(Length::FillPortion(1000u16.saturating_sub(filled).max(1))).height(3.0),
            ];
            let value = column![text(cell).font(theme::SANS_SEMI).size(15.0).color(ui::faded(colour)).wrapping(text::Wrapping::None), bar].spacing(5).align_x(iced::Center);
            line = line.push(container(value).width(Length::FillPortion(2)).center_x(Length::FillPortion(2)));
        }
        table = table.push(ui::appearing(ui::appear(ground.section_t.min(ground.shift_t), at + 1), || container(line).padding([10, 16]).style(ui::box_faded(theme::workspace::panel)).into()));
    }
    page = page.push(table);
    rolled(page.into())
}

fn faces<'a>(ground: &Ground<'a>, holders: &[usize]) -> Element<'a, Message> {
    if holders.is_empty() {
        return Space::new().width(0.0).height(0.0).into();
    }
    let mut shown = row![].spacing(4).align_y(iced::Center);
    for at in holders.iter().take(5) {
        shown = shown.push(face(ground, &ground.catalog.people[*at], 20.0));
    }
    if holders.len() > 5 {
        shown = shown.push(ui::mono_small(format!("+{}", holders.len() - 5), FAINT));
    }
    shown.into()
}

#[derive(Clone, Copy, PartialEq)]
struct TitleEdgeGlow {
    share: f32,
    colour: Color,
    earned: bool,
    alpha: f32,
}

impl canvas::Program<Message> for TitleEdgeGlow {
    type State = ui::geometry::Drawing<Self>;

    fn draw(&self, state: &Self::State, renderer: &Renderer, _: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        if self.alpha <= 0.001 || (self.share <= 0.0 && !self.earned) || bounds.width <= 2. || bounds.height <= 2. {
            return Vec::new();
        }
        vec![state.draw(renderer, bounds.size(), *self, |frame| self.paint(frame, bounds.width, bounds.height))]
    }
}

impl TitleEdgeGlow {
    fn paint(&self, frame: &mut canvas::Frame, w: f32, h: f32) {
        let a = self.alpha;
        let c = self.colour;
        let r = theme::CARD_RADIUS.min(w * 0.5).min(h * 0.5);
        let share = if self.earned { 1.0 } else { self.share.clamp(0.0, 1.0) };
        let fill_w = (w * share).max(8.0).min(w);

        // Exact bottom boundary of the card's rounded rectangle (radius = r)
        let y_bot = |x: f32| -> f32 {
            if x < r {
                let dx = r - x;
                (h - r) + (r * r - dx * dx).max(0.0).sqrt()
            } else if x > w - r {
                let dx = x - (w - r);
                (h - r) + (r * r - dx * dx).max(0.0).sqrt()
            } else {
                h
            }
        };

        let sample_xs = |end: f32| -> Vec<f32> {
            let mut xs = Vec::with_capacity(48);
            let left_end = r.min(end);
            let left_steps = 14usize;
            for i in 0..=left_steps {
                let t = i as f32 / left_steps as f32;
                let x = r * (1.0 - (t * std::f32::consts::FRAC_PI_2).cos());
                if x <= left_end {
                    xs.push(x);
                }
            }
            if end > r {
                let flat_end = (w - r).min(end);
                if flat_end > left_end {
                    xs.push(flat_end);
                }
            }
            if end > w - r {
                let right_steps = 14usize;
                for i in 1..=right_steps {
                    let t = i as f32 / right_steps as f32;
                    let x = (w - r) + r * (t * std::f32::consts::FRAC_PI_2).sin();
                    if x <= end {
                        xs.push(x);
                    }
                }
            }
            if xs.last().copied().unwrap_or(-1.0) < end - 0.01 {
                xs.push(end);
            }
            xs
        };

        let ribbon = |end: f32, thick: f32| -> canvas::Path {
            let xs = sample_xs(end);
            canvas::Path::new(|p| {
                if let Some(&first) = xs.first() {
                    p.move_to(Point::new(first, y_bot(first)));
                    for &x in xs.iter().skip(1) {
                        p.line_to(Point::new(x, y_bot(x)));
                    }
                    for &x in xs.iter().rev() {
                        let inner_y = (y_bot(x) - thick).max(h - r);
                        p.line_to(Point::new(x, inner_y));
                    }
                    p.close();
                }
            })
        };

        let line_h = if self.earned { 2.0 } else { 2.5 };

        if !self.earned && share < 1.0 {
            frame.fill(&ribbon(w, line_h), Color { a: 0.10 * a, ..c });
        }

        // Single continuous edge-to-edge upward glow clipped to the card's rounded bottom silhouette
        let glow_h = if self.earned { 10.0 } else { 15.0 };
        let glow_top = (h - glow_h).max(0.0);
        let xs = sample_xs(fill_w);
        let glow = canvas::Path::new(|p| {
            if let Some(&first) = xs.first() {
                let top_left_y = glow_top.min(y_bot(first));
                p.move_to(Point::new(first, top_left_y));
                p.line_to(Point::new(fill_w, glow_top.min(y_bot(fill_w))));
                for &x in xs.iter().rev() {
                    p.line_to(Point::new(x, y_bot(x)));
                }
                p.close();
            }
        });
        let peak = if self.earned { 0.12 } else { 0.23 };
        let mid = if self.earned { 0.045 } else { 0.085 };
        let grad = canvas::gradient::Linear::new(Point::new(0.0, h), Point::new(0.0, glow_top))
            .add_stop(0.0, Color { a: peak * a, ..c })
            .add_stop(0.45, Color { a: mid * a, ..c })
            .add_stop(1.0, Color { a: 0.0, ..c });
        frame.fill(&glow, grad);

        // Luminous edge-to-edge bottom ribbon hugging the rounded corners
        let tip = if self.earned { c } else { ui::mix(c, Color::WHITE, 0.22) };
        let bar_grad = canvas::gradient::Linear::new(Point::new(0.0, h), Point::new(fill_w, h))
            .add_stop(0.0, Color { a: (if self.earned { 0.36 } else { 0.70 }) * a, ..c })
            .add_stop(1.0, Color { a: (if self.earned { 0.48 } else { 0.94 }) * a, ..tip });
        frame.fill(&ribbon(fill_w, line_h), bar_grad);
    }
}

#[derive(Clone, Copy)]
struct TitleTile<'a> {
    title: &'a Title,
    earned: bool,
    share: f32,
}

impl<'a> TitleTile<'a> {
    fn new(catalog: &Catalog, title: &'a Title) -> Self {
        let earned = catalog.you().is_some_and(|you| you.titles.contains(&title.code));
        let share = if earned {
            1.0
        } else {
            catalog.locked_title_progress(title).map_or(0.0, |n| n as f32 / title.target as f32)
        };
        Self { title, earned, share }
    }

    fn bucket(&self) -> u8 {
        if self.earned { 1 } else if self.share > 0.0 { 0 } else { 2 }
    }
}

fn title_card<'a>(ground: &Ground<'a>, tile: TitleTile<'a>, holders: &[usize]) -> Element<'a, Message> {
    let TitleTile { title, earned, share: progress_share } = tile;
    let w = ground.words;
    let rarity_colour = title.rarity.colour();
    let colour = if holders.is_empty() && !earned && progress_share <= 0.0 { FAINT } else { rarity_colour };
    let name = title.name(w.lang());
    let about = title.about(w.lang());
    let can_wear = ground.section == Section::Titles && earned && ground.catalog.you().is_some();
    let mut inner = column![
        ui::labels::single(name, theme::SANS_SEMI, 15.0, colour),
        ui::labels::wrapped(about, theme::SANS, 12.0, MUTED),
    ]
    .spacing(7);
    if !holders.is_empty() || can_wear {
        let mut foot = row![faces(ground, holders), ui::grow()].align_y(iced::Center);
        if let Some(you) = ground.catalog.you() {
            foot = foot.push(crate::dossier::wear_button(ground, you, title));
        }
        inner = inner.push(foot);
    }
    let content = container(inner)
    .padding(Padding { top: 16.0, right: 18.0, bottom: 18.0, left: 18.0 })
    .width(Length::Fill);

    let body: Element<'a, Message> = if earned || progress_share > 0.0 {
        let glow = Canvas::new(TitleEdgeGlow {
            share: if earned { 1.0 } else { progress_share },
            colour: rarity_colour,
            earned,
            alpha: ui::fade(),
        })
        .width(Length::Fill)
        .height(Length::Fill);
        stack![content, glow].into()
    } else {
        content.into()
    };

    let card = container(body)
        .width(Length::Fill)
        .clip(true)
        .style(ui::box_faded(theme::workspace::panel));
    let pressed = button(card).padding(0).width(Length::Fill).style(|_, _| button::Style { background: None, text_color: INK, border: Border::default(), shadow: Shadow::default(), snap: true });
    ui::hover(pressed.on_press(Message::Read(Reading::Title { code: title.code.clone(), who: None })), ui::Glow::tile(theme::CARD_RADIUS))
}

fn titles<'a>(ground: &Ground<'a>) -> Element<'a, Message> {
    // Index ownership once instead of rescanning every player per tile and sort comparison.
    let mut index: HashMap<&str, Vec<usize>> = HashMap::new();
    for (at, person) in ground.catalog.people.iter().enumerate() {
        for code in &person.titles {
            let people = index.entry(code.as_str()).or_default();
            if people.last() != Some(&at) { people.push(at); }
        }
    }
    let holders = |title: &Title| index.get(title.code.as_str()).map_or(&[][..], Vec::as_slice);
    let w = ground.words;
    let filters = segmented_compact(
        TitleFilter::ALL
            .iter()
            .map(|filter| (w.t(filter.key()), ground.title_filter == *filter, Message::TitleFilter(*filter)))
            .collect(),
    );
    let order_button = button(
        row![
            text(w.t("people-order")).font(theme::SANS).size(14.0).wrapping(text::Wrapping::None).color(ui::faded(FAINT)),
            text(w.t(ground.title_sort.key())).font(theme::SANS_SEMI).size(14.0).wrapping(text::Wrapping::None).color(ui::faded(INK)),
            glyph(Icon::Chevron, 14.0, MUTED),
        ]
        .spacing(8)
        .align_y(iced::Center),
    )
    .padding([10, 14])
    .style(ui::button_faded(ui::calm(theme::row(ground.title_orders_open))))
    .on_press(Message::TitleOrders(!ground.title_orders_open));
    let order_button = crate::dropdown::choices(
        order_button.into(),
        TitleSort::ALL.iter().map(|&order| (w.t(order.key()), ground.title_sort == order, Message::TitleSort(order))),
        240., None, Message::TitleOrders(false), ground.title_orders_open,
    );

    let bar = row![filters, ui::grow(), order_button].spacing(12).align_y(iced::Center);
    let mut list = column![bar].spacing(22).width(Length::Fill);

    // Calculate progress once, even when the sort compares a title many times.
    let mut tiles: Vec<_> = ground.catalog.titles.iter()
        .map(|title| TitleTile::new(ground.catalog, title))
        .filter(|tile| match ground.title_filter {
            TitleFilter::All => true,
            TitleFilter::Progress => !tile.earned && tile.share > 0.0,
            TitleFilter::Earned => tile.earned,
            TitleFilter::Locked => !tile.earned,
        })
        .collect();
    let card = |tile: &TitleTile<'a>| title_card(ground, *tile, holders(tile.title));

    let t = ground.section_t.min(ground.shift_t);
    let cols = columns_for(ground, 360.0);

    if ground.title_sort == TitleSort::Rarity && ground.title_filter != TitleFilter::Progress {
        let mut shown = 0;
        for rarity in Rarity::ALL {
            let group = tiles.iter().filter(|tile| tile.title.rarity == rarity);
            if group.clone().next().is_none() {
                continue;
            }
            let at = shown;
            shown += 1;
            list = list.push(ui::appearing(ui::appear(t, at * 2), || {
                let head = container(
                    text(w.t(rarity.key()))
                        .font(theme::SANS_SEMI)
                        .size(19.0)
                        .wrapping(text::Wrapping::None)
                        .color(ui::faded(rarity.colour())),
                )
                .center_x(Length::Fill)
                .padding(Padding { top: 4.0, right: 0.0, bottom: 2.0, left: 0.0 });
                let cards = group.map(card).collect();
                column![head, grid(cards, cols, GRID_GAP)].spacing(10).into()
            }));
        }
        if shown == 0 {
            list = list.push(empty(w.t("titles-empty-filter")));
        }
    } else {
        match ground.title_sort {
            TitleSort::Progress | TitleSort::Rarity => {
                tiles.sort_by(|a, b| a.bucket().cmp(&b.bucket())
                    .then_with(|| b.share.total_cmp(&a.share))
                    .then_with(|| a.title.rarity.cmp(&b.title.rarity))
                    .then_with(|| a.title.code.cmp(&b.title.code)));
            }
            TitleSort::Holders => {
                let held_count = |title: &Title| ground.catalog.held.get(&title.code).copied()
                    .unwrap_or(0).max(holders(title).len() as u32);
                tiles.sort_by(|a, b| held_count(a.title).cmp(&held_count(b.title))
                    .then_with(|| b.title.rarity.cmp(&a.title.rarity))
                    .then_with(|| a.title.code.cmp(&b.title.code)));
            }
        }
        if tiles.is_empty() {
            list = list.push(empty(w.t("titles-empty-filter")));
        } else {
            let cards = tiles.iter().map(card).collect();
            list = list.push(ui::appearing(ui::appear(t, 0), || grid(cards, cols, GRID_GAP)));
        }
    }
    spread(list.into())
}

impl Message {
    pub(crate) fn prepare_profile(&self) -> Option<Self> {
        match self {
            Self::Person(Some(at)) => Some(Self::PrepareProfile(*at)),
            _ => None,
        }
    }
}

pub(crate) fn profile_width(width: f32) -> f32 {
    (width - STAGE_ROOM.left - STAGE_ROOM.right).clamp(640.0, 1560.0)
}

pub(crate) fn profile_panel<'a>(ground: &Ground<'a>, at: usize) -> Element<'a, Message> {
    let k = ground.person_k;
    let person = &ground.catalog.people[at];
    let wide = profile_width(ground.width);
    let after = ui::fading(sheet_seen(k), || -> Element<'a, Message> {
        let own_card = if person.you { crate::dossier::own_card(ground) } else { None };
        let person = ground.person_dossier.map(|me| &me.person).unwrap_or(person);
        let card = own_card.or_else(|| ground.person_card.map(std::borrow::Cow::Borrowed))
            .unwrap_or_else(|| std::borrow::Cow::Owned(crate::dossier::card_from(person)));
        let me = ground.person_dossier.or_else(|| if person.you { ground.catalog.me.as_ref() } else { None });
        let whose = crate::dossier::Whose { at, person, card, me };
        let close = ui::close_square(Some(Message::Person(None)), ui::CLOSE_SIDE);
        let status: Element<'a, Message> = ui::turning_if(ground.person_loading, TURNING);
        let head = row![status, ui::grow(), close].spacing(10).align_y(iced::Center);
        let cover = crate::dossier::cover_of(ground, whose.person, &whose.card);
        let page = container(column![head, crate::dossier::columns(ground, &whose, wide - 44.0, 60., k)].spacing(10)).padding(Padding { top: 12.0, right: 22.0, bottom: 16.0, left: 22.0 }).width(Length::Fill).height(Length::Fill).into();
        crate::dossier::backdropped(ground.backdrops, cover, wide, crate::dossier::PROFILE_RADIUS, k, page)
    });
    let mut look = stage_look();
    look.veil = Color::TRANSPARENT;
    look.radius = crate::dossier::PROFILE_RADIUS;
    crate::unfold::unfold(after, None, panel_from(ground), k, Message::Person(None)).wide(wide).room(STAGE_ROOM).look(look).fixed_content().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn people_window_builds_only_visible_rows_and_preserves_total_height() {
        assert_eq!(people_window(0, 0.0, 800.0), (0, 0));
        assert_eq!(people_window(8, 0.0, 800.0), (0, 8), "small communities draw every row");
        assert_eq!(people_window(8, 16_000.0, 800.0), (0, 8), "a shorter list never becomes an empty spacer");
        let (first, last) = people_window(80, 16_000.0, 800.0);
        assert!(first < 74 && last == 80, "the resized last page must contain visible players");

        let total = 250usize;
        let stride = PERSON_HIGH + PEOPLE_GAP;
        let expected_height = total as f32 * PERSON_HIGH + (total - 1) as f32 * PEOPLE_GAP;
        for offset in [0.0f32, 6000.0, 15000.0, 29000.0] {
            let (first, last) = people_window(total, offset, 800.0);
            assert!(first <= last && last <= total);
            assert!(last - first <= 25, "only viewport + overscan rows are built at offset {offset}: {first}..{last}");
            let vis = last - first;
            let top = first as f32 * stride;
            let mid = if vis > 0 { vis as f32 * PERSON_HIGH + (vis - 1) as f32 * PEOPLE_GAP } else { 0.0 };
            let bottom = (total - last) as f32 * stride;
            if vis > 0 {
                assert!((top + mid + bottom - expected_height).abs() < 0.01, "total height must stay exact at offset {offset}");
            }
        }
        assert!(people_window(total, 6000.0, 800.0).0 > 30, "rows far above the viewport are skipped");
        assert!(people_window(total, 0.0, 800.0).1 < 20, "rows far below the viewport are skipped");
    }

    #[test]
    fn a_frosted_pane_is_the_dimmed_cover_behind_it_with_round_corners() {
        let mut picture = ::image::RgbaImage::new(400, 100);
        for (x, _, pixel) in picture.enumerate_pixels_mut() {
            *pixel = if x < 200 { ::image::Rgba([255, 0, 0, 255]) } else { ::image::Rgba([0, 0, 255, 255]) };
        }
        let mut bytes = Vec::new();
        ::image::DynamicImage::ImageRgba8(picture).write_to(&mut std::io::Cursor::new(&mut bytes), ::image::ImageFormat::Png).unwrap();
        let frost = Frost::of(&bytes).expect("a picture");
        assert_eq!((frost.width, frost.height), (400, 100));
        let card = iced::Size::new(404.0, 104.0);
        let pane = |x: f32| match frost.pane(iced::Rectangle::new(iced::Point::new(x, 20.0), iced::Size::new(60.0, 40.0)), card, 10.0) {
            image::Handle::Rgba { width, height, pixels, .. } => (width, height, pixels.to_vec()),
            _ => panic!("not pixels"),
        };
        let (width, height, left) = pane(30.0);
        assert_eq!((width, height), (120, 80), "a pane is drawn at twice its size for dense screens");
        let at = |pixels: &[u8], x: u32, y: u32| -> [u8; 4] { std::array::from_fn(|channel| pixels[((y * width + x) * 4) as usize + channel]) };
        assert_eq!(at(&left, 0, 0)[3], 0, "the corner is cut round");
        assert_eq!(at(&left, 60, 40)[3], 255);
        let middle = at(&left, 60, 40);
        assert!(middle[0] > 60 && middle[0] <= 90 && middle[2] < 10, "the left of the cover is red and dimmed: {middle:?}");
        let (_, _, right) = pane(310.0);
        let middle = at(&right, 60, 40);
        assert!(middle[2] > 60 && middle[0] < 10, "the right of the cover is blue: {middle:?}");
    }

    #[test]
    fn the_adaptive_board_ranks_only_the_week_s_gains() {
        let catalog = Catalog::staged(Vec::new(), "", 1_790_000_000);
        let adaptive = standings(&catalog, Board::Pp, Standing::Adaptive);
        let names: Vec<&str> = adaptive.order.iter().map(|(who, _)| catalog.people[*who].name.as_str()).collect();
        assert_eq!(names, ["kotofey", "ssnowy", "NaumRedlo", "Mirrorwave", "d1ce", "tarakan_3000"]);
        let general = standings(&catalog, Board::Pp, Standing::General);
        assert_eq!(general.order.len(), catalog.people.len());
        assert_eq!(catalog.people[general.order[0].0].name, "kotofey");
    }

    #[test]
    fn a_gain_reads_the_way_the_bot_writes_it() {
        let words = Words::new(crate::lang::Lang::Ru);
        assert_eq!(grown(&words, Board::Pp, 74.4, true), "+74 PP");
        assert_eq!(grown(&words, Board::Accuracy, 0.12, true), "+0,12 п.п.");
        assert_eq!(grown(&words, Board::Hours, 21.0 * 3600.0 + 5.0 * 60.0, true), "+21 ч 05 м");
        assert_eq!(grown(&words, Board::HitsPerPlay, 612.84, false), "612,8");
    }
}
