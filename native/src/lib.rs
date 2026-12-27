pub mod badge;
pub mod billing;
pub mod board;
pub mod carousel;
pub mod bot;
pub mod button;
pub mod chronicle;
pub mod checks;
pub mod client_sounds;
pub mod clock;
pub mod community;
pub mod compare;
pub mod community_screen;
pub mod confirm;
pub mod crash;
pub mod crops;
pub mod donate;
pub mod frames;
pub mod dossier;
pub mod dossier_cache;
pub mod duels;
pub mod duels_screen;
pub mod duel_view;
pub mod duel_watch;
pub mod events;
pub mod soak;
pub mod tunnel;
pub mod desk;
pub mod desk_screen;
pub mod chime;
pub mod preview;
pub mod desktop;
mod dropdown;
pub mod ffmpeg;
pub mod film;
pub mod first_run;
pub mod intro;
pub mod gallery;
pub mod glide;
pub mod glyphs;
pub mod icon;
pub mod inbox;
pub mod instance;
pub mod lanes;
pub mod links;
pub mod lang;
pub mod library;
pub mod live;
pub mod main_screen;
pub mod mapper_faces;
pub mod maps;
pub mod mixed;
pub mod motion;
pub mod modicons;
pub mod net;
mod private_file;
pub mod news;
pub mod notices;
pub mod osu_profile;
pub mod player;
mod playback_wake;
pub mod pool_links;
pub mod pool_collections;
pub mod pool_files;
pub mod pool_card;
pub mod pool_share;
pub mod pools;
pub mod pools_screen;
pub mod rating;
pub mod removal;
pub mod render;
mod telegram_video;
pub mod scan;
pub mod history;
pub mod scores;
pub mod settings;
pub mod settings_screen;
pub mod sheets;
pub mod sidebar;
pub mod sources;
pub mod theme;
pub mod tray;
pub mod unfold;
pub mod unzip;
pub mod updates;
pub mod tip;
pub mod ui;
pub mod videos;
pub mod witness;
pub mod witness_delivery;
pub mod worker;

use iced::widget::{image, stack};
use iced::{Element, Length, Size, Subscription, Task, Theme};

use first_run::FirstRun;
use lang::Words;
use main_screen::Main;
use settings::Settings;

pub const WINDOW: Size = Size::new(980.0, 720.0);
pub const MINIMUM: Size = Size::new(760.0, 560.0);

pub fn minimum_window(chosen: u32) -> Size {
    ui::viewport_at(MINIMUM, ui::scale_of(chosen), 1.0)
}

pub fn refit_window<T: Send + 'static>(fit: Option<Size>, minimum: Size) -> Task<T> {
    iced::window::oldest().and_then(move |id| {
        iced::window::is_maximized(id).then(move |maximized| {
            if maximized {
                return Task::none();
            }
            iced::window::is_minimized(id).then(move |minimized| {
                if minimized == Some(true) {
                    return Task::none();
                }
                iced::window::mode(id).then(move |mode| {
                    if mode != iced::window::Mode::Windowed {
                        return Task::none();
                    }
                    let floor = iced::window::set_min_size(id, Some(minimum));
                    match fit {
                        Some(size) => floor.chain(iced::window::resize(id, size)),
                        None => floor,
                    }
                })
            })
        })
    })
}

pub fn may_measure(measured: bool, focused: bool, hidden: bool) -> bool {
    !measured || (focused && !hidden)
}

pub fn room_on(monitor: Size) -> Size {
    Size::new(monitor.width * 0.94, monitor.height * 0.9)
}

pub fn floor_in(minimum: Size, room: Size) -> Size {
    Size::new(minimum.width.min(room.width), minimum.height.min(room.height))
}

fn scale_in(viewport: Size, chosen: u32) -> f32 {
    ui::scale_of(chosen)
        .min(viewport.width / MINIMUM.width)
        .min(viewport.height / MINIMUM.height)
        .max(0.1)
}

fn initial_window(room: Size, scale: f32) -> Size {
    Size::new((1100.0 * scale).min(room.width), (850.0 * scale).min(room.height))
}

pub enum Screen {
    FirstRun(FirstRun),
    Main(Main),
}

pub struct App {
    pub screen: Screen,
    pub backdrop: image::Handle,
    backdrop_winter: image::Handle,
    winter_anim: iced::Animation<bool>,
    winter_now: std::time::Instant,
    viewport: Size,
    monitor: Option<Size>,
    opened: bool,
    tray: Option<tray::Tray>,
    hidden: bool,
    focused: bool,
    intro: Option<intro::Intro>,
}

#[derive(Debug, Clone)]
pub enum Message {
    FirstRun(first_run::Message),
    Main(main_screen::Message),
    Snap,
    Snapped(Option<iced::window::Id>),
    Shot(iced::window::Screenshot),
    Opened(Size),
    CloseAsked(iced::window::Id),
    Tray(tray::Said),
    Instance(instance::Said),
    Focus(bool),
    Measure,
    Monitor(Option<Size>),
    Viewport(Size),
    IntroTick(std::time::Instant),
    ThemeTick(std::time::Instant),
    BackgroundIndex,
}

pub struct Rehearsal {
    pub folder: Option<std::path::PathBuf>,
    pub snap_to: Option<std::path::PathBuf>,
    pub after: std::time::Duration,
    pub render: bool,
    pub get_map: bool,
    pub look: bool,
    pub step: bool,
    pub hover: Option<usize>,
    pub videos: bool,
    pub play: Option<usize>,
    pub menu: Option<String>,
    pub prefs: bool,
    pub skin_room: bool,
    pub ask: bool,
    pub pause: bool,
    pub leave: bool,
    pub swap: bool,
    pub community: bool,
    pub read: bool,
    pub flood: Option<f64>,
    pub soak: Option<u64>,
    pub section: Option<String>,
}

impl Rehearsal {
    pub fn from_args(args: &[String]) -> Option<Rehearsal> {
        let at = args.iter().position(|a| a == "--open")?;
        let folder = args.get(at + 1).map(std::path::PathBuf::from);
        let snap_to = args.iter().position(|a| a == "--snap").and_then(|i| args.get(i + 1)).map(std::path::PathBuf::from);
        let after = args
            .iter()
            .position(|a| a == "--after")
            .and_then(|i| args.get(i + 1))
            .and_then(|s| s.parse::<u64>().ok())
            .map_or(std::time::Duration::from_millis(2500), std::time::Duration::from_millis);
        let render = args.iter().any(|a| a == "--render-first");
        let get_map = args.iter().any(|a| a == "--get-map-first");
        let look = args.iter().any(|a| a == "--look-first");
        let step = args.iter().any(|a| a == "--step-first");
        let hover = args.iter().position(|a| a == "--hover").and_then(|i| args.get(i + 1)).and_then(|s| s.parse().ok());
        let videos = args.iter().any(|a| a == "--videos-first");
        let play = args.iter().position(|a| a == "--play").and_then(|i| args.get(i + 1)).and_then(|s| s.parse().ok());
        let menu = args.iter().position(|a| a == "--menu").and_then(|i| args.get(i + 1)).cloned();
        let prefs = args.iter().any(|a| a == "--prefs");
        let skin_room = args.iter().any(|a| a == "--skin-room");
        let ask = args.iter().any(|a| a == "--ask");
        let pause = args.iter().any(|a| a == "--pause");
        let leave = args.iter().any(|a| a == "--leave");
        let swap = args.iter().any(|a| a == "--swap");
        let community = args.iter().any(|a| a == "--community");
        let read = args.iter().any(|a| a == "--read");
        let flood = args.iter().position(|a| a == "--flood").and_then(|i| args.get(i + 1)).and_then(|s| s.parse::<f64>().ok()).filter(|hz| *hz > 0.0);
        let section = args.iter().position(|a| a == "--section").and_then(|i| args.get(i + 1)).cloned();
        let soak = args.iter().position(|a| a == "--soak").and_then(|i| args.get(i + 1)).and_then(|s| s.parse::<u64>().ok()).filter(|minutes| *minutes > 0);
        Some(Rehearsal { folder, snap_to, after, render, get_map, look, step, hover, videos, play, menu, prefs, skin_room, ask, pause, leave, swap, community, read, flood, soak, section })
    }
}

pub static REHEARSAL: std::sync::OnceLock<Rehearsal> = std::sync::OnceLock::new();

impl App {
    fn winter_animation(on: bool) -> iced::Animation<bool> {
        iced::Animation::new(on)
            .duration(std::time::Duration::from_millis(420))
            .easing(crate::motion::CURVE)
    }

    pub fn boot() -> (App, Task<Message>) {
        let backdrop = ui::backdrop_handle_for(false);
        let backdrop_winter = ui::backdrop_handle_for(true);
        let now = std::time::Instant::now();
        if let Some(rehearsal) = REHEARSAL.get() {
            let mut said = Settings::load();
            if let Some(source) = rehearsal.folder.as_deref().and_then(sources::folder_at) {
                said.sources = vec![source];
            }
            let winter = said.winter_theme;
            theme::set_winter(winter);
            let (mut main, task) = Main::new(Words::new(said.lang), said);
            main.notices = notices::Queue::default();
            if rehearsal.prefs {
                if let Ok(page) = std::env::var("DOSSIER_PREVIEW_PREFS") {
                    main.settings.settings_tab = page;
                }
            }
            let snap = match &rehearsal.snap_to {
                Some(_) => {
                    let after = rehearsal.after;
                    Task::perform(async move { tokio_sleep(after).await }, |_| Message::Snap)
                }
                None => Task::none(),
            };
            let press = if rehearsal.render {
                Task::perform(async { tokio_sleep(std::time::Duration::from_millis(1500)).await }, |_| Message::Main(main_screen::Message::Render))
            } else if rehearsal.get_map {
                Task::perform(async { tokio_sleep(std::time::Duration::from_millis(1500)).await }, |_| Message::Main(main_screen::Message::GetMap))
            } else if rehearsal.look {
                Task::perform(async { tokio_sleep(std::time::Duration::from_millis(1500)).await }, |_| Message::Main(main_screen::Message::Look))
            } else if rehearsal.step {
                Task::perform(async { tokio_sleep(std::time::Duration::from_millis(2500)).await }, |_| Message::Main(main_screen::Message::Step(1)))
            } else if let Some(at) = rehearsal.hover {
                Task::perform(async { tokio_sleep(std::time::Duration::from_millis(2500)).await }, move |_| Message::Main(main_screen::Message::HoverStaged(at)))
            } else if let Some(at) = rehearsal.play {
                let asking = rehearsal.ask;
                let open = Task::perform(async { tokio_sleep(std::time::Duration::from_millis(1500)).await }, |_| Message::Main(main_screen::Message::Show(main_screen::Overlay::Videos)))
                    .chain(Task::perform(async { tokio_sleep(std::time::Duration::from_millis(1200)).await }, move |_| Message::Main(main_screen::Message::OpenVideo(at))));
                if asking {
                    open.chain(Task::perform(async { tokio_sleep(std::time::Duration::from_millis(2500)).await }, |_| Message::Main(main_screen::Message::AskDelete)))
                } else if rehearsal.pause {
                    open.chain(Task::perform(async { tokio_sleep(std::time::Duration::from_millis(2500)).await }, |_| Message::Main(main_screen::Message::PlayerToggle)))
                } else {
                    open
                }
            } else if false {
                let at = 0usize;
                Task::perform(async { tokio_sleep(std::time::Duration::from_millis(1500)).await }, |_| Message::Main(main_screen::Message::Show(main_screen::Overlay::Videos)))
                    .chain(Task::perform(async { tokio_sleep(std::time::Duration::from_millis(1200)).await }, move |_| Message::Main(main_screen::Message::OpenVideo(at))))
            } else if let Some(tab) = rehearsal.menu.clone() {
                let tab = match tab.as_str() {
                    "bell" | "feed" => main_screen::Tab::Bell,
                    _ => main_screen::Tab::Head,
                };
                Task::perform(async { tokio_sleep(std::time::Duration::from_millis(1500)).await }, move |_| Message::Main(main_screen::Message::MenuTab(tab)))
            } else if rehearsal.swap {
                Task::perform(async { tokio_sleep(std::time::Duration::from_millis(1200)).await }, |_| Message::Main(main_screen::Message::Show(main_screen::Overlay::Settings)))
                    .chain(Task::perform(async { tokio_sleep(std::time::Duration::from_millis(1200)).await }, |_| Message::Main(main_screen::Message::Show(main_screen::Overlay::Videos))))
            } else if rehearsal.leave {
                Task::perform(async { tokio_sleep(std::time::Duration::from_millis(1200)).await }, |_| Message::Main(main_screen::Message::Show(main_screen::Overlay::Settings)))
                    .chain(Task::perform(async { tokio_sleep(std::time::Duration::from_millis(1200)).await }, |_| Message::Main(main_screen::Message::Show(main_screen::Overlay::None))))
            } else if rehearsal.skin_room {
                Task::perform(async { tokio_sleep(std::time::Duration::from_millis(1200)).await }, |_| Message::Main(main_screen::Message::Show(main_screen::Overlay::Settings)))
                    .chain(Task::perform(async { tokio_sleep(std::time::Duration::from_millis(1600)).await }, |_| Message::Main(main_screen::Message::ShowSkins(true))))
            } else if rehearsal.read {
                Task::perform(async { tokio_sleep(std::time::Duration::from_millis(1500)).await }, |_| Message::Main(main_screen::Message::Show(main_screen::Overlay::Community)))
                    .chain(Task::perform(async { tokio_sleep(std::time::Duration::from_millis(1500)).await }, |_| Message::Main(main_screen::Message::ReadFirst)))
            } else if rehearsal.community {
                let section = rehearsal.section.as_deref().and_then(|named| match named {
                    "people" | "profile-cycle" => Some(community_screen::Section::People),
                    "profile" => Some(community_screen::Section::Profile),
                    "boards" => Some(community_screen::Section::Boards),
                    "titles" => Some(community_screen::Section::Titles),
                    "duels" => Some(community_screen::Section::Duels),
                    "balance" => Some(community_screen::Section::Balance),
                    _ => None,
                });
                let shown = Task::perform(async { tokio_sleep(std::time::Duration::from_millis(1500)).await }, |_| Message::Main(main_screen::Message::Show(main_screen::Overlay::Community)));
                let shown = match section {
                    Some(section) => shown.chain(Task::perform(async { tokio_sleep(std::time::Duration::from_millis(600)).await }, move |_| Message::Main(main_screen::Message::Community(community_screen::Message::Go(section, None))))),
                    None => shown,
                };
                if rehearsal.section.as_deref() == Some("profile-cycle") {
                    let mut sequence = shown;
                    for _ in 0..3 {
                        for person in [Some(1), None] {
                            sequence = sequence.chain(Task::perform(
                                async { tokio_sleep(std::time::Duration::from_millis(850)).await },
                                move |_| Message::Main(main_screen::Message::Community(community_screen::Message::Person(person))),
                            ));
                        }
                    }
                    sequence
                } else { shown }
            } else if rehearsal.prefs {
                Task::perform(async { tokio_sleep(std::time::Duration::from_millis(1500)).await }, |_| Message::Main(main_screen::Message::Show(main_screen::Overlay::Settings)))
            } else if rehearsal.videos {
                Task::perform(async { tokio_sleep(std::time::Duration::from_millis(1500)).await }, |_| Message::Main(main_screen::Message::Show(main_screen::Overlay::Videos)))
            } else {
                Task::none()
            };
            let flood = match rehearsal.flood {
                Some(hz) => ui::streamed(move |push| {
                    let began = std::time::Instant::now();
                    let mut n = 0u64;
                    loop {
                        n += 1;
                        if let Some(wait) = (began + std::time::Duration::from_secs_f64(n as f64 / hz)).checked_duration_since(std::time::Instant::now()) {
                            std::thread::sleep(wait);
                        }
                        if !push(Message::Main(main_screen::Message::PointerActivity(iced::Point::new(200.0 + (n % 400) as f32, 300.0)))) {
                            return;
                        }
                    }
                }),
                None => Task::none(),
            };
            let soak = match rehearsal.soak {
                Some(minutes) => ui::streamed(move |push| soak::run(minutes, &mut |step| push(Message::Main(step)))),
                None => Task::none(),
            };
            return (App { screen: Screen::Main(main), backdrop, backdrop_winter, winter_anim: Self::winter_animation(winter), winter_now: now, viewport: WINDOW, monitor: None, opened: false, tray: None, hidden: false, focused: true, intro: None }, Task::batch([task.map(Message::Main), snap, press, flood, soak]));
        }
        let demo_intro = std::env::var_os("DOSSIER_FIRST_RUN_INTRO").is_some();
        if settings::first_run() {
            let intro = Some(intro::Intro::first_run(now));
            let winter = Settings::default().winter_theme;
            theme::set_winter(winter);
            let (flow, task) = FirstRun::new();
            (App { screen: Screen::FirstRun(flow), backdrop, backdrop_winter, winter_anim: Self::winter_animation(winter), winter_now: now, viewport: WINDOW, monitor: None, opened: false, tray: None, hidden: false, focused: true, intro }, task.map(Message::FirstRun))
        } else {
            let intro = Some(if demo_intro { intro::Intro::first_run(now) } else { intro::Intro::new(now) });
            let said = Settings::load();
            let winter = said.winter_theme;
            theme::set_winter(winter);
            let (mut main, task) = Main::new(Words::new(said.lang), said);
            let launched = main.launched();
            (App { screen: Screen::Main(main), backdrop, backdrop_winter, winter_anim: Self::winter_animation(winter), winter_now: now, viewport: WINDOW, monitor: None, opened: false, tray: None, hidden: false, focused: true, intro }, Task::batch([task, launched]).map(Message::Main))
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        let before = self.chosen_scale();
        let mut task = self.update_inner(message);
        let chosen = self.chosen_scale();
        if chosen != before {
            let room = self.monitor.map(room_on).unwrap_or(self.viewport);
            let minimum = floor_in(minimum_window(chosen), room);
            let desired = ui::viewport_at(WINDOW, ui::scale_of(chosen), 1.0);
            let fit = floor_in(Size::new(self.viewport.width.max(desired.width), self.viewport.height.max(desired.height)), room);
            task = Task::batch([task, refit_window((fit != self.viewport).then_some(fit), minimum)]);
        }
        let viewport = ui::viewport_at(self.viewport, 1.0, self.scale_factor());
        if let Screen::Main(main) = &mut self.screen {
            main.width = viewport.width;
            main.height = viewport.height;
        }
        task
    }

    fn update_inner(&mut self, message: Message) -> Task<Message> {
        if !frames::on() {
            return self.handle(message);
        }
        let label = match (&message, &self.screen) {
            (Message::Main(inner), Screen::Main(main)) => {
                if let main_screen::Message::Tick(at) = inner {
                    frames::frame(*at, &frames::name(&main.overlay));
                }
                frames::name(inner)
            }
            (Message::FirstRun(inner), _) => frames::name(inner),
            _ => frames::name(&message),
        };
        let from = std::time::Instant::now();
        let task = self.handle(message);
        frames::slow("update", from, &label);
        task
    }

    fn quit(&mut self) -> Task<Message> {
        if let Screen::Main(main) = &mut self.screen {
            if !main.prepare_exit() {
                return self.handle(Message::Tray(tray::Said::Show));
            }
        }
        iced::exit()
    }

    fn handle(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::FirstRun(inner) => {
                let Screen::FirstRun(flow) = &mut self.screen else {
                    return Task::none();
                };
                let (task, done) = flow.update(inner);
                if let first_run::Done::Finished(mut said) = done {
                    said.news_channels = settings::channels_for(said.lang, std::mem::take(&mut said.news_channels));
                    let _ = said.save();
                    let winter = said.winter_theme;
                    let now = std::time::Instant::now();
                    self.winter_now = now;
                    self.winter_anim = Self::winter_animation(winter);
                    theme::set_winter(winter);
                    let (mut main, task) = Main::new(Words::new(said.lang), said);
                    let launched = main.launched();
                    self.intro = Some(intro::Intro::new(std::time::Instant::now()));
                    self.screen = Screen::Main(main);
                    self.keep_tray();
                    return Task::batch([task, launched]).map(Message::Main);
                }
                task.map(Message::FirstRun)
            }
            Message::Main(inner) => {
                let Screen::Main(main) = &mut self.screen else {
                    return Task::none();
                };
                let task = main.update(inner).map(Message::Main);
                let wanted = main.settings.winter_theme;
                if wanted != self.winter_anim.value() {
                    let now = std::time::Instant::now();
                    self.winter_now = now;
                    self.winter_anim.go_mut(wanted, now);
                }
                self.keep_tray();
                task
            }
            Message::ThemeTick(now) => {
                self.winter_now = self.winter_now.max(now);
                theme::set_winter_t(self.winter_anim.interpolate(0.0, 1.0, self.winter_now));
                Task::none()
            }
            Message::Opened(size) => {
                self.viewport = size;
                self.opened = true;
                self.keep_tray();
                self.handle(Message::Measure)
            }
            Message::CloseAsked(id) => match (&mut self.screen, &self.tray) {
                (Screen::Main(main), Some(_)) => {
                    self.hidden = true;
                    main.set_hidden(true);
                    tray::dock(false);
                    let hidden = iced::window::set_mode(id, iced::window::Mode::Hidden);
                    if cfg!(target_os = "linux") {
                        hidden.chain(iced::window::minimize(id, true))
                    } else {
                        hidden
                    }
                }
                _ => self.quit(),
            },
            Message::Tray(tray::Said::Show) => {
                if let Screen::Main(main) = &mut self.screen {
                    main.set_hidden(false);
                }
                let was_hidden = std::mem::replace(&mut self.hidden, false);
                tray::dock(true);
                iced::window::oldest().and_then(move |id| {
                    let shown = match (was_hidden, cfg!(target_os = "linux")) {
                        (false, _) => Task::none(),
                        (true, false) => iced::window::set_mode(id, iced::window::Mode::Windowed),
                        (true, true) => iced::window::minimize(id, false).chain(iced::window::set_mode(id, iced::window::Mode::Windowed)),
                    };
                    shown.chain(iced::window::gain_focus(id))
                })
            }
            Message::Tray(tray::Said::Quit) | Message::Instance(instance::Said::Quit) => self.quit(),
            Message::Instance(instance::Said::Show) => {
                let shown = self.handle(Message::Tray(tray::Said::Show));
                shown.chain(iced::window::oldest().and_then(|id| iced::window::minimize(id, false).chain(iced::window::gain_focus(id))))
            }
            Message::Focus(focused) => {
                self.focused = focused;
                frames::mark("window", std::time::Instant::now(), if focused { "in front" } else { "behind" });
                if let Screen::Main(main) = &mut self.screen {
                    main.set_focused(focused, std::time::Instant::now());
                }
                if !focused {
                    return Task::none();
                }
                let later = |after: u64| Task::perform(async move { tokio_sleep(std::time::Duration::from_millis(after)).await }, |_| Message::Measure);
                Task::batch([later(300), later(1500)])
            }
            Message::Measure => {
                if !may_measure(self.monitor.is_some(), self.focused, self.hidden) {
                    return Task::none();
                }
                iced::window::oldest().and_then(|id| iced::window::is_minimized(id).then(move |minimized| {
                    if minimized == Some(true) {
                        return Task::none();
                    }
                    Task::batch([
                        iced::window::monitor_size(id).map(Message::Monitor),
                        iced::window::size(id).map(Message::Viewport),
                    ])
                }))
            }
            Message::Viewport(size) => {
                if size.width <= 0.0 || size.height <= 0.0 { return Task::none(); }
                self.viewport = size;
                Task::none()
            }
            Message::Monitor(None) => Task::none(),
            Message::Monitor(Some(monitor)) => {
                if !may_measure(self.monitor.is_some(), self.focused, self.hidden) || monitor.width <= 0.0 || monitor.height <= 0.0 {
                    return Task::none();
                }
                let auto = ui::auto_scale_for(monitor.height);
                let previous = self.monitor.replace(monitor);
                let first = previous.is_none();
                if previous == Some(monitor) && auto == ui::auto_scale() { return Task::none(); }
                ui::set_auto_scale(auto);
                frames::mark("window", std::time::Instant::now(), &format!("monitor {}x{}", monitor.width, monitor.height));
                let room = room_on(monitor);
                let minimum = floor_in(minimum_window(self.chosen_scale()), room);
                let requested = if first && std::env::var_os("DOSSIER_WINDOW").is_none() {
                    initial_window(room, ui::scale_of(self.chosen_scale()))
                } else {
                    self.viewport
                };
                let fit = Size::new(requested.width.max(minimum.width).min(room.width), requested.height.max(minimum.height).min(room.height));
                refit_window((fit != self.viewport).then_some(fit), minimum)
            }
            Message::BackgroundIndex => {
                if let (Screen::Main(main), Some(intro)) = (&mut self.screen, &mut self.intro) {
                    if main.library.is_none() && intro.can_background() {
                        main.index_background = true;
                        intro.leaving = Some(intro.now);
                        main.unveil(intro.now);
                    }
                }
                Task::none()
            }
            Message::IntroTick(now) => {
                let ready = match &self.screen {
                    Screen::Main(main) => main.library.is_some(),
                    Screen::FirstRun(_) => true,
                };
                let Some(intro) = self.intro.as_mut() else {
                    return Task::none();
                };
                intro.now = intro.now.max(now);
                if intro.may_leave(ready) {
                    intro.leaving = Some(intro.now);
                    if let Screen::Main(main) = &mut self.screen {
                        main.unveil(now);
                    }
                }
                if intro.done() {
                    self.intro = None;
                }
                Task::none()
            }
            Message::Snap => iced::window::oldest().map(Message::Snapped),
            Message::Snapped(Some(id)) => iced::window::screenshot(id).map(Message::Shot),
            Message::Snapped(None) => iced::exit(),
            Message::Shot(shot) => {
                if let Some(to) = REHEARSAL.get().and_then(|r| r.snap_to.clone()) {
                    let _ = ::image::save_buffer(&to, &shot.rgba, shot.size.width, shot.size.height, ::image::ColorType::Rgba8);
                }
                iced::exit()
            }
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        if self.hidden {
            return iced::widget::Space::new().width(iced::Length::Fill).height(iced::Length::Fill).into();
        }
        let wt = self.winter_anim.interpolate(0.0, 1.0, self.winter_now);
        theme::set_winter_t(wt);
        let from = std::time::Instant::now();
        let front: Element<'_, Message> = match &self.screen {
            Screen::FirstRun(flow) => flow.view().map(Message::FirstRun),
            Screen::Main(main) => main.view().map(Message::Main),
        };
        if frames::on() {
            let label = match &self.screen {
                Screen::Main(main) => frames::name(&main.overlay),
                Screen::FirstRun(_) => "FirstRun".to_owned(),
            };
            frames::slow("view", from, &label);
        }
        let intro: Element<'_, Message> = match &self.intro {
            Some(intro) => {
                let action = match &self.screen {
                    Screen::Main(main) if main.library.is_none() && intro.can_background() =>
                        Some((main.words.t("index-background"), Message::BackgroundIndex)),
                    _ => None,
                };
                intro.view(Message::IntroTick(intro.now), action)
            }
            None => iced::widget::Space::new().width(Length::Fill).height(Length::Fill).into(),
        };
        let snow = wt > 0.005
            && !self.hidden
            && match &self.screen {
                Screen::FirstRun(_) => self.focused,
                Screen::Main(main) => main.snow_active(self.focused),
            };
        let snow_layer: Element<'_, Message> = if wt > 0.005 {
            ui::snowfall(snow, wt)
        } else {
            iced::widget::Space::new().width(Length::Fill).height(Length::Fill).into()
        };
        let backdrop_layer: Element<'_, Message> = if wt <= 0.001 {
            ui::backdrop(&self.backdrop)
        } else if wt >= 0.999 {
            ui::backdrop(&self.backdrop_winter)
        } else {
            stack![ui::backdrop(&self.backdrop), ui::backdrop_faded(&self.backdrop_winter, wt)]
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        };
        ui::scaled(stack![backdrop_layer, snow_layer, front, intro]
            .width(Length::Fill)
            .height(Length::Fill), self.scale_factor()).into()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let screen = match &self.screen {
            Screen::FirstRun(flow) => flow.subscription().map(Message::FirstRun),
            Screen::Main(main) => main.subscription().map(Message::Main),
        };
        let window = iced::event::listen_with(|event, _, _| match event {
            iced::Event::Window(iced::window::Event::Opened { size, .. }) => Some(Message::Opened(size)),
            iced::Event::Window(iced::window::Event::Moved(_) | iced::window::Event::Rescaled(_)) => Some(Message::Measure),
            iced::Event::Window(iced::window::Event::Resized(size)) => Some(Message::Viewport(size)),
            iced::Event::Window(iced::window::Event::Focused) => Some(Message::Focus(true)),
            iced::Event::Window(iced::window::Event::Unfocused) => Some(Message::Focus(false)),
            _ => None,
        });
        let closing = iced::window::close_requests().map(Message::CloseAsked);
        let tray = match self.tray {
            Some(_) => Subscription::run(tray::events).map(Message::Tray),
            None => Subscription::none(),
        };
        let intro = match (&self.intro, self.hidden) {
            (Some(_), false) => iced::window::frames().map(Message::IntroTick),
            _ => Subscription::none(),
        };
        let theme_tick = if !self.hidden && self.winter_anim.is_animating(self.winter_now) {
            iced::window::frames().map(Message::ThemeTick)
        } else {
            Subscription::none()
        };
        Subscription::batch([screen, window, closing, tray, intro, theme_tick, Subscription::run(instance::events).map(Message::Instance)])
    }

    fn keep_tray(&mut self) {
        let Screen::Main(main) = &self.screen else {
            return;
        };
        let wanted = self.opened && main.settings.close_to_tray && REHEARSAL.get().is_none();
        match (&mut self.tray, wanted) {
            (Some(tray), true) => tray.speak(&main.words),
            (None, true) => self.tray = tray::Tray::new(&main.words),
            (Some(_), false) if !self.hidden => self.tray = None,
            _ => {}
        }
    }

    pub fn scale_factor(&self) -> f32 {
        scale_in(self.viewport, self.chosen_scale())
    }

    fn chosen_scale(&self) -> u32 {
        match &self.screen {
            Screen::FirstRun(flow) => flow.settings.ui_scale,
            Screen::Main(main) => main.settings.ui_scale,
        }
    }

    pub fn theme(&self) -> Theme {
        theme::theme()
    }
}

pub fn settings() -> iced::Settings {
    iced::Settings {
        fonts: theme::FONTS.iter().map(|bytes| std::borrow::Cow::Borrowed(*bytes)).collect(),
        default_font: theme::SANS,
        default_text_size: theme::BODY.into(),
        antialiasing: true,
        ..iced::Settings::default()
    }
}

#[cfg(test)]
mod workspace_tests {
    use super::*;
    static SCALE_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn background_index_keeps_the_real_library_pending_and_preserves_navigation() {
        let start = std::time::Instant::now();
        let mut main = Main::staged(Words::new(lang::Lang::Ru), Settings::default(), library::Library::default(), None);
        main.library = None;
        let mut app = App {
            screen: Screen::Main(main), backdrop: ui::backdrop_handle(), backdrop_winter: ui::backdrop_handle(),
            winter_anim: App::winter_animation(false), winter_now: start, viewport: WINDOW,
            monitor: None, opened: false, tray: None, hidden: false, focused: true,
            intro: Some(intro::Intro::new(start)),
        };
        let _ = app.handle(Message::BackgroundIndex);
        assert!(app.intro.as_ref().unwrap().leaving.is_none());
        let _ = app.handle(Message::IntroTick(start + intro::BACKGROUND_AFTER));
        let _ = app.handle(Message::BackgroundIndex);
        assert!(app.intro.as_ref().unwrap().leaving.is_some());
        let Screen::Main(main) = &mut app.screen else { unreachable!() };
        assert!(main.index_background && main.library.is_none());
        main.overlay = main_screen::Overlay::Videos;
        let _ = main.update(main_screen::Message::Loaded(library::Library { maps: 12, entries: vec![] }));
        assert_eq!(main.library.as_ref().unwrap().maps, 12);
        assert!(!main.index_background);
        assert_eq!(main.overlay, main_screen::Overlay::Videos);
    }

    #[test]
    fn resizing_keeps_main_and_rendering_in_the_same_coordinate_space() {
        let _lock = SCALE_TEST.lock().unwrap();
        struct Restore(u32);
        impl Drop for Restore { fn drop(&mut self) { ui::set_auto_scale(self.0); } }
        let _restore = Restore(ui::auto_scale());
        ui::set_auto_scale(100);
        let main = Main::staged(Words::new(lang::Lang::En), Settings::default(), library::Library::default(), None);
        let blank = image::Handle::from_rgba(1, 1, vec![0, 0, 0, 255]);
        let mut app = App { screen: Screen::Main(main), backdrop: blank.clone(), backdrop_winter: blank, winter_anim: App::winter_animation(false), winter_now: std::time::Instant::now(), viewport: WINDOW, monitor: None, opened: false, tray: None, hidden: false, focused: true, intro: None };
        let _ = app.update(Message::Monitor(Some(Size::new(1920.0, 1080.0))));
        for window in [Size::new(1512.0, 840.0), Size::new(1920.0, 1080.0), Size::new(2560.0, 1440.0), WINDOW] {
            for _ in 0..3 {
                let _ = app.update(Message::Viewport(window));
                let factor = app.scale_factor();
                assert_eq!(factor, 1.0);
                assert_eq!(minimum_window(0), MINIMUM);
                assert_eq!(app.viewport, window);
                let Screen::Main(main) = &app.screen else { panic!("main") };
                let viewport = ui::viewport_at(window, 1.0, factor);
                assert_eq!((main.width, main.height), (viewport.width, viewport.height));
            }
        }
        let _ = app.update(Message::Monitor(Some(Size::new(2560.0, 1440.0))));
        assert_eq!(app.scale_factor(), 1.2);
        let minimum = minimum_window(0);
        assert!((minimum.width - 912.0).abs() < 0.001);
        assert!((minimum.height - 672.0).abs() < 0.001);
        let Screen::Main(main) = &mut app.screen else { panic!("main") };
        main.settings.ui_scale = 125;
        let window = Size::new(1920.0, 1080.0);
        let _ = app.update(Message::Viewport(window));
        assert_eq!(app.scale_factor(), 1.25);
        assert_eq!(minimum_window(125), Size::new(950.0, 700.0));
        assert_eq!(app.viewport, window);
        let Screen::Main(main) = &app.screen else { panic!("main") };
        assert_eq!((main.width, main.height), (1536.0, 864.0));
        let _ = app.update(Message::Viewport(Size::ZERO));
        assert_eq!(app.viewport, window);
    }

    #[test]
    fn a_window_that_is_behind_or_hidden_does_not_take_a_passing_screen_for_its_own() {
        let _lock = SCALE_TEST.lock().unwrap();
        struct Restore(u32);
        impl Drop for Restore { fn drop(&mut self) { ui::set_auto_scale(self.0); } }
        let _restore = Restore(ui::auto_scale());
        ui::set_auto_scale(100);
        let main = Main::staged(Words::new(lang::Lang::En), Settings::default(), library::Library::default(), None);
        let blank = image::Handle::from_rgba(1, 1, vec![0, 0, 0, 255]);
        let mut app = App { screen: Screen::Main(main), backdrop: blank.clone(), backdrop_winter: blank, winter_anim: App::winter_animation(false), winter_now: std::time::Instant::now(), viewport: WINDOW, monitor: None, opened: false, tray: None, hidden: false, focused: false, intro: None };
        let _ = app.update(Message::Monitor(Some(Size::new(2560.0, 1440.0))));
        assert_eq!(app.scale_factor(), 1.2, "the first measurement counts even before the window is in front");
        let _ = app.update(Message::Monitor(Some(Size::new(1280.0, 720.0))));
        assert_eq!(app.scale_factor(), 1.2, "a game's own screen mode seen from behind changes nothing");
        let _ = app.update(Message::Focus(true));
        let _ = app.update(Message::Monitor(Some(Size::ZERO)));
        assert_eq!(app.scale_factor(), 1.2, "a screen without a size is not a screen");
        app.hidden = true;
        let _ = app.update(Message::Monitor(Some(Size::new(1280.0, 720.0))));
        assert_eq!(app.scale_factor(), 1.2, "nor does it while the window sits in the tray");
        app.hidden = false;
        let _ = app.update(Message::Monitor(Some(Size::new(1280.0, 720.0))));
        assert!(app.scale_factor() < 1.2, "in front, the screen the window is on is the one that counts");
        let _ = app.update(Message::Focus(false));
        let _ = app.update(Message::Monitor(Some(Size::new(2560.0, 1440.0))));
        assert!(app.scale_factor() < 1.2);
    }

    #[test]
    fn the_least_window_never_asks_for_more_than_the_screen_has() {
        let room = room_on(Size::new(1024.0, 600.0));
        assert_eq!(floor_in(Size::new(950.0, 700.0), room), Size::new(950.0, 540.0));
        assert_eq!(floor_in(MINIMUM, room_on(Size::new(1920.0, 1080.0))), MINIMUM);
        assert!(may_measure(false, false, true) && may_measure(true, true, false));
        assert!(!may_measure(true, false, false) && !may_measure(true, true, true));
    }

    #[test]
    fn manual_scale_keeps_the_whole_layout_visible() {
        for size in [Size::new(1366., 696.), Size::new(1024., 540.), Size::new(800., 800.)] {
            let logical = ui::viewport_at(size, 1., scale_in(size, 150));
            assert!(logical.width >= MINIMUM.width - 0.01 && logical.height >= MINIMUM.height - 0.01);
        }
        assert_eq!(scale_in(Size::new(1920., 1080.), 150), 1.5);
    }

    #[test]
    fn initial_window_uses_available_room_without_outgrowing_the_screen() {
        assert_eq!(initial_window(room_on(Size::new(1920.0, 1080.0)), 1.0), Size::new(1100.0, 850.0));
        let small = initial_window(room_on(Size::new(1024.0, 600.0)), 1.0);
        assert!((small.width - 962.56).abs() < 0.01 && (small.height - 540.0).abs() < 0.01);
        let large = initial_window(room_on(Size::new(2560.0, 1440.0)), 1.2);
        assert!((large.width - 1320.0).abs() < 0.01 && (large.height - 1020.0).abs() < 0.01);
    }

    #[cfg(feature = "gpu-tests")]
    #[test]
    fn queued_window_events_keep_navigation_within_the_retina_window() {
        let _lock = SCALE_TEST.lock().unwrap();
        struct Restore(u32);
        impl Drop for Restore { fn drop(&mut self) { ui::set_auto_scale(self.0); } }
        let _restore = Restore(ui::auto_scale());
        ui::set_auto_scale(100);
        let said = Settings { close_to_tray: false, ..Settings::default() };
        let main = Main::staged(Words::new(lang::Lang::Ru), said, library::Library::default(), None);
        let size = Size::new(1512.0, 840.0);
        let blank = image::Handle::from_rgba(1, 1, vec![0, 0, 0, 255]);
        let mut app = App { screen: Screen::Main(main), backdrop: blank.clone(), backdrop_winter: blank, winter_anim: App::winter_animation(false), winter_now: std::time::Instant::now(), viewport: WINDOW, monitor: None, opened: false, tray: None, hidden: false, focused: true, intro: None };
        for _ in 0..4 {
            let _ = app.update(Message::Opened(size));
            let _ = app.update(Message::Viewport(size));
            let _ = app.update(Message::Monitor(Some(Size::new(1512.0, 982.0))));
            assert_eq!(app.scale_factor(), 0.95);
            assert_eq!(app.viewport, size);
        }
        let mut screen = iced_test::Simulator::with_size(settings(), size, app.view());
        let bounds = screen.find("Настройки").unwrap().bounds();
        let drawn = bounds * iced::Transformation::scale(app.scale_factor());
        assert!(drawn.x + drawn.width <= size.width);
        assert!(drawn.y + drawn.height < 100.0);
        assert!(drawn.height < 35.0);
    }
}


async fn tokio_sleep(after: std::time::Duration) {
    let (sender, receiver) = iced::futures::channel::oneshot::channel::<()>();
    std::thread::spawn(move || {
        std::thread::sleep(after);
        let _ = sender.send(());
    });
    let _ = receiver.await;
}
