//! A single-window memory walk. No gallery of cloned screens, downloads or login.
//! By default use fixtures. --local reads existing community artwork, --stress
//! also cycles the entire cached catalogue. --group ID selects a cached group
//! for the current account when the app uses a server-side pin. No login or
//! network request is made. --client DIR [--songs DIR] instead
//! steps through replays with local maps. --resize exercises Retina downsizing.
//! --articles opens and closes large offline posts with eight wide images each.
//! --cycles N and --interval MS control the duration. Output is CSV.
#[path = "support/local.rs"]
mod local;

use std::{collections::HashSet, path::PathBuf, time::{Duration, Instant}};

use dossier_native::{
    community::{self, Catalog}, community_screen::Section, gallery, lang::{Lang, Words},
    library, main_screen::{backdrop_bytes, covered_bytes, fitted_bytes, poster_bytes, Main, Message, Overlay},
    mapper_faces, news, settings::Settings, soak::memory, sources, ui,
};
use iced::{window, Element, Size, Task};

const WINDOW: Size = Size::new(1280., 800.);
const SMALL: Size = Size::new(800., 500.);
const STEPS: [&str; 9] = ["feed", "boards", "titles", "profile", "close", "people", "profile", "close", "replays"];

fn value(key: &str) -> Option<String> {
    std::env::args().skip_while(|s| s != key).nth(1)
}

fn flag(key: &str) -> bool {
    std::env::args().any(|arg| arg == key)
}

struct Walk {
    main: Main,
    backdrop: iced::widget::image::Handle,
    images: Vec<(String, u32, PathBuf)>,
    players: Vec<usize>,
    start: Instant,
    changed: Instant,
    step: usize,
    cycles: usize,
    interval: Duration,
    mode: Mode,
}

#[derive(Clone, Copy)]
enum Mode { Community, Replays, Resize, Articles }

#[derive(Clone, Debug)]
enum Event { Frame(Instant), Result(Box<Message>), Ignore }

impl Walk {
    fn new() -> (Self, Task<Event>) {
        let start = Instant::now();
        let client = value("--client").map(PathBuf::from);
        let mode = if client.is_some() { Mode::Replays }
            else if flag("--resize") { Mode::Resize }
            else if flag("--articles") { Mode::Articles }
            else { Mode::Community };
        let mut players = Vec::new();
        let mut images = Vec::new();
        let mut catalog = None;
        let mut card = None;
        if matches!(mode, Mode::Community) && (flag("--local") || flag("--stress")) {
            let files = local::community_files();
            let local = Catalog::from_wire(files.feed().expect("No community cache for this account and group. Supply --group ID for a pinned group."));
            card = files.card();
            let mut wanted = if flag("--stress") { local.pictures_with(usize::MAX) } else { local.front_pictures(60) };
            for (at, player) in local.people.iter().enumerate() {
                if !player.cover.is_empty() && news::picture_path(&player.cover).is_file() {
                    players.push(at);
                    if players.len() <= 8 { wanted.push((player.cover.clone(), community::BACKDROP)); }
                }
            }
            if let Some(card) = &card { wanted.extend(card.pictures()); }
            let mut seen = HashSet::new();
            for (url, side) in wanted {
                if !seen.insert(url.clone()) { continue; }
                let path = news::picture_path(community::fetched(&url));
                if path.is_file() { images.push((url, side, path)); }
            }
            eprintln!("{} players, {} plays, {} cached images", local.people.len(), local.live.len(), images.len());
            catalog = Some(local);
        }
        // Redirect writes before indexing or constructing the application.
        mapper_faces::quiet();
        sources::stage();
        let settings = Settings { live_scene: true, ..Default::default() };
        let mut main = Main::staged(Words::new(Lang::Ru), settings, gallery::mock_library(), Some(0));
        main.width = WINDOW.width;
        main.height = WINDOW.height;
        let mut task = Task::none();
        if let Some(path) = client {
            let mut source = sources::lazer_at(&path).or_else(|| sources::stable_at(&path))
                .or_else(|| sources::folder_at(&path)).expect("No client or replay folder");
            if let Some(songs) = value("--songs") { source.songs = Some(songs.into()); }
            let mut library = library::read(&[source]);
            let total = library.entries.len();
            library.entries.retain(|e| e.map.is_some());
            assert!(!library.entries.is_empty(), "No local matches. Supply --songs DIR with .osu maps.");
            eprintln!("{} maps, {} replays, {} local matches", library.maps, total, library.entries.len());
            task = main.update(Message::Loaded(library)).map(result);
        } else {
            main.community = Some(catalog.unwrap_or_else(|| main.staged_community()));
            let catalog = main.community.as_ref().unwrap();
            if players.is_empty() { players.extend(0..catalog.people.len()); }
            assert!(!players.is_empty(), "The selected community has no players");
            main.live_shown = catalog.live.len();
            main.community_card = card;
            main.remerge();
        }
        let cycles = value("--cycles").map_or(2, |s| s.parse().expect("cycles"));
        let interval = Duration::from_millis(value("--interval").map_or(1100, |s| s.parse().expect("interval")));
        let backdrop = ui::backdrop_handle();
        let changed = Instant::now();
        (Self { main, backdrop, images, players, start, changed, step: 0, cycles, interval, mode }, task)
    }

    fn drive(&mut self, message: Message) -> Task<Event> {
        self.main.animate_staged(message).map_or_else(Task::none, |work| ui::in_thread(work).map(result))
    }

    // Load in a fixed order through the normal picture budget. Time spent
    // decoding in this artificial burst is excluded from the dwell interval.
    fn load(&mut self) {
        for (url, side, path) in &self.images {
            if self.main.news_pictures.contains_key(url) { continue; }
            let Ok(bytes) = std::fs::read(path) else { continue };
            let handle = match *side {
                community::BACKDROP => backdrop_bytes(&bytes, *side),
                community::POSTER => poster_bytes(&bytes),
                x if x <= 256 => covered_bytes(&bytes, x, x),
                x => fitted_bytes(&bytes, x),
            };
            let _ = self.main.update(Message::NewsPicture(url.clone(), handle));
        }
    }

    fn advance(&mut self) -> Task<Event> {
        let at = (self.step - 1) % STEPS.len();
        match self.mode {
            Mode::Articles => {
                use dossier_native::community_screen::{self, Message as Action, Reading};
                if at == STEPS.len() - 1 {
                    return self.drive(Message::Show(Overlay::None));
                }
                if at % 2 == 1 {
                    return self.drive(Message::Community(Action::Unread));
                }
                self.main.overlay = Overlay::Community;
                self.main.overlay_drawn = Overlay::Community;
                self.main.overlay_fade = iced::Animation::new(true);
                let images: Vec<_> = (0..8).map(|i| format!("test://post/{}/{i}", self.step)).collect();
                let post = news::Post { images: images.clone(), ..Default::default() };
                // drive discards network work. Supply the same decoded images to each run.
                let open = self.drive(Message::Community(Action::Read(Reading::Post(post))));
                for (i, url) in images.iter().enumerate() {
                    let handle = iced::widget::image::Handle::from_rgba(1840, 1035, vec![96 + i as u8; 1840 * 1035 * 4]);
                    let _ = self.main.update(Message::NewsPicture(community_screen::wide(url), Some(handle)));
                }
                return open;
            }
            Mode::Resize => {
                let size = if at == STEPS.len() - 1 { WINDOW } else { SMALL };
                self.main.width = size.width;
                self.main.height = size.height;
                return window::oldest().and_then(move |id| window::resize(id, size));
            }
            Mode::Replays => return self.main.update(Message::Choose(self.step % self.main.entries().len())).map(result),
            Mode::Community => {}
        }
        match at {
            0 => {
                self.main.overlay = Overlay::Community;
                self.main.overlay_drawn = Overlay::Community;
                self.main.overlay_fade = iced::Animation::new(true);
                self.main.community_section = Section::Feed;
                self.load();
            }
            1 => gallery::section_transition(&mut self.main, Section::Boards),
            2 => gallery::section_transition(&mut self.main, Section::Titles),
            5 => gallery::section_transition(&mut self.main, Section::People),
            3 | 6 => {
                let index = (self.step / STEPS.len()) * 2 + usize::from(at == 6);
                self.main.community_person = Some(self.players[index % self.players.len()]);
                gallery::profile_transition(&mut self.main, true);
            }
            4 | 7 => gallery::profile_transition(&mut self.main, false),
            _ => return self.drive(Message::Show(Overlay::None)),
        }
        Task::none()
    }

    fn update(&mut self, event: Event) -> Task<Event> {
        let now = match event {
            Event::Frame(now) => now,
            Event::Result(m) => return self.drive(*m),
            Event::Ignore => return Task::none(),
        };
        let tick = self.drive(Message::Tick(now));
        if now.saturating_duration_since(self.changed) < self.interval { return tick; }
        let label = match self.mode {
            Mode::Resize if self.main.width == SMALL.width => "small",
            Mode::Resize => "large",
            Mode::Replays => "replay",
            Mode::Articles if self.main.overlay == Overlay::None => "replays",
            Mode::Articles if self.main.community_reading.is_some() => "article",
            Mode::Articles => "close",
            Mode::Community if self.step == 0 => "replays",
            Mode::Community => STEPS[(self.step - 1) % STEPS.len()],
        };
        let bytes: usize = self.main.weigh().iter().map(|item| item.2).sum();
        let memory = memory::bytes().map(|b| (b / 1024).to_string()).unwrap_or_default();
        let playing = self.main.live.as_ref().is_some_and(|l| l.frame.is_some());
        println!("{},{label},{},{memory},{},{},{},{},{}", self.step, self.start.elapsed().as_millis(),
            bytes / 1024, self.main.news_pictures.len(), self.main.thumbs.len(), self.main.scenes.len(), playing);
        if self.step / STEPS.len() >= self.cycles { return iced::exit(); }
        self.step += 1;
        let next = self.advance();
        self.changed = Instant::now();
        Task::batch([tick, next])
    }

    fn view(&self) -> Element<'_, Event> {
        gallery::main_frame(&self.main, &self.backdrop).map(|_| Event::Ignore)
    }
}

fn result(message: Message) -> Event { Event::Result(Box::new(message)) }

fn main() -> iced::Result {
    println!("step,screen,wall_ms,{}_kib,images_kib,urls,thumbs,scenes,preview", memory::COUNTER);
    iced::application(Walk::new, Walk::update, Walk::view)
        .title("Dossier / Memory")
        .settings(dossier_native::settings())
        .window(window::Settings { size: WINDOW, ..Default::default() })
        .theme(|_: &Walk| dossier_native::theme::theme())
        .subscription(|_: &Walk| window::frames().map(Event::Frame))
        .run()
}
