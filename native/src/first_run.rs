use std::time::{Duration, Instant};

use iced::animation::Easing;
use crate::button::button;
use iced::widget::{column, container, row, scrollable, text, text_input};
use iced::{window, Animation, Element, Length, Subscription, Task};

use crate::bot::{self, Paired, Refused};
use crate::checks::{self, Outcome};
use crate::ffmpeg;
use crate::lang::{Lang, Words};
use crate::settings::Settings;
use crate::sources::{self, Source};
use crate::theme::{self, INK, MUTED};
use crate::ui::{self, Glyph, Line, Mood, Sign};

pub const STEPS: u64 = 4;
const POLL: Duration = Duration::from_secs(3);
pub const REVEAL: Duration = crate::motion::ENTER;
pub const LANGUAGE_FADE: Duration = Duration::from_millis(240);
pub const SETTLE: Duration = crate::motion::PAGE;
pub const BREATH: Duration = Duration::from_millis(1600);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Language,
    Folder,
    Device,
    Bot,
    Checks,
}

impl Step {
    fn number(self) -> u64 {
        match self {
            Step::Language => 1,
            Step::Folder => 2,
            Step::Device => 3,
            Step::Bot => 4,
            Step::Checks => 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pairing {
    Idle,
    Asking,
    Opening,
    Waiting { code: String },
    Linked { who: String },
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check {
    Folder,
    Ffmpeg,
    Engine,
    Bot,
}

pub const CHECKS: [Check; 4] = [Check::Folder, Check::Ffmpeg, Check::Engine, Check::Bot];

#[derive(Debug, Clone)]
pub enum Message {
    PickLang(Lang),
    Continue,
    Back,
    Looked(Vec<Source>),
    Progress(Source, Option<u64>),
    Switch(usize, bool),
    Browse,
    FolderPicked(Option<std::path::PathBuf>),
    Browsed(Option<Source>),
    OwnFolder,
    OwnFolderMade(Result<Source, String>),
    Device(String),
    PairAsked(Result<(String, bool), Refused>),
    OpenOsu,
    Poll,
    Polled(Result<Paired, Refused>),
    Later,
    Checked(Check, Outcome),
    CheckAgain,
    WhereToGet,
    Download,
    Fetched(ffmpeg::Step),
    Finish,
    Tick(Instant),
}

#[derive(Debug, Clone)]
pub enum Fetch {
    Idle,
    Going(ffmpeg::Step),
    Failed(String),
}

#[derive(Clone)]
pub struct FirstRun {
    pub words: Words,
    pub settings: Settings,
    pub step: Step,
    pub looked: bool,
    pub sources: Vec<Source>,
    pub counting: std::collections::HashMap<std::path::PathBuf, u64>,
    source_switches: std::collections::HashMap<usize, Animation<bool>>,
    pub analyzing_folder: bool,
    pub pairing: Pairing,
    pub checks: Vec<(Check, Option<Outcome>)>,
    pub now: Instant,
    pub reveal: Animation<bool>,
    pub settles: Vec<Animation<bool>>,
    pub breath: Animation<bool>,
    pub came_from: Step,
    pub language_fade: Animation<bool>,
    pub fetch: Fetch,
}

fn reveal_from(now: Instant) -> Animation<bool> {
    Animation::new(false).duration(REVEAL).easing(crate::motion::CURVE).go(true, now)
}

fn settled() -> Animation<bool> {
    Animation::new(true)
}

fn breathing(now: Instant) -> Animation<bool> {
    Animation::new(false)
        .duration(BREATH)
        .easing(Easing::EaseInOut)
        .repeat_forever()
        .auto_reverse()
        .go(true, now)
}

pub enum Done {
    NotYet,
    Finished(Settings),
}

impl FirstRun {
    pub fn new() -> (FirstRun, Task<Message>) {
        let settings = Settings::default();
        let made = FirstRun {
            words: Words::new(settings.lang),
            settings,
            step: Step::Language,
            looked: false,
            sources: Vec::new(),
            counting: std::collections::HashMap::new(),
            source_switches: Default::default(),
            analyzing_folder: false,
            pairing: Pairing::Idle,
            checks: Vec::new(),
            now: Instant::now(),
            reveal: reveal_from(Instant::now()),
            settles: Vec::new(),
            breath: breathing(Instant::now()),
            came_from: Step::Language,
            language_fade: settled(),
            fetch: Fetch::Idle,
        };
        let discovery = ui::streamed(|push| {
            sources::discover(|source| { push(Message::Looked(vec![source])); });
            push(Message::Looked(Vec::new()));
        });
        (made, discovery)
    }

    fn count_later(&mut self, source: &Source) -> Task<Message> {
        if !matches!(source.kind, sources::Kind::Stable | sources::Kind::Lazer) {
            return Task::none();
        }
        self.counting.insert(source.root.clone(), 0);
        let source = source.clone();
        ui::streamed(move |push| {
            let mut last = None;
            let counted = sources::analyze(source, |snapshot, visited| {
                if last.is_none_or(|t: Instant| t.elapsed() >= Duration::from_millis(100)) {
                    push(Message::Progress(snapshot.clone(), Some(visited)));
                    last = Some(Instant::now());
                }
            });
            push(Message::Progress(counted, None));
        })
    }

    fn waiting_on_something(&self) -> bool {
        matches!(self.pairing, Pairing::Waiting { .. } | Pairing::Asking | Pairing::Opening)
            || (self.step == Step::Checks && !self.all_checked())
            || self.fetching()
            || self.analyzing_folder
    }

    fn fetching(&self) -> bool {
        matches!(self.fetch, Fetch::Going(_))
    }

    fn can_fetch(&self) -> bool {
        !ffmpeg::builds().is_empty()
    }

    pub fn moving(&self) -> bool {
        self.reveal.is_animating(self.now)
            || !self.source_switches.is_empty()
            || self.language_fade.is_animating(self.now)
            || self.settles.iter().any(|s| s.is_animating(self.now))
            || self.waiting_on_something()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let mut parts = Vec::new();
        if matches!(self.pairing, Pairing::Waiting { .. }) {
            parts.push(iced::time::every(POLL).map(|_| Message::Poll));
        }
        if self.moving() {
            parts.push(window::frames().map(Message::Tick));
        }
        Subscription::batch(parts)
    }

    fn turn_page(&mut self, step: Step) {
        if self.words.lang() != self.settings.lang {
            self.words = Words::new(self.settings.lang);
        }
        self.language_fade = settled();
        if self.step == Step::Bot && !matches!(self.pairing, Pairing::Linked { .. }) {
            self.pairing = Pairing::Idle;
        }
        self.came_from = self.step;
        self.step = step;
        self.reveal = reveal_from(Instant::now());
    }


    fn live_sources(&self) -> Vec<Source> {
        self.sources.iter().filter(|s| s.on).cloned().collect()
    }

    fn start_checks(&mut self) -> Task<Message> {
        self.turn_page(Step::Checks);
        self.fetch = Fetch::Idle;
        self.checks = CHECKS.iter().map(|c| (*c, None)).collect();
        self.settles = CHECKS.iter().map(|_| Animation::new(false).duration(SETTLE).easing(crate::motion::CURVE)).collect();
        let selected = self.sources.iter().any(|s| s.on);
        let server = self.settings.server.clone();
        let token = self.settings.token.clone();
        let name = self.settings.device.clone();
        Task::done(Message::Checked(Check::Folder, if selected { Outcome::Passed(String::new()) } else { Outcome::Failed(String::new()) }))
            .chain(ui::in_thread(checks::ffmpeg).map(|o| Message::Checked(Check::Ffmpeg, o)))
            .chain({
                let (server, token, name) = (server.clone(), token.clone(), name.clone());
                ui::in_thread(move || checks::engine(&server, &token, &name)).map(|o| Message::Checked(Check::Engine, o))
            })
            .chain(ui::in_thread(move || checks::bot(&server, &token, &name)).map(|o| Message::Checked(Check::Bot, o)))
    }

    fn ask_to_pair(&mut self) -> Task<Message> {
        if !self.settings.token.is_empty() {
            return Task::none();
        }
        self.pairing = Pairing::Asking;
        let server = self.settings.server.clone();
        let name = self.settings.device.clone();
        ui::in_thread(move || Message::PairAsked(bot::pair(&server, &name).map(|p| (p.code, p.osu))))
    }

    pub fn update(&mut self, message: Message) -> (Task<Message>, Done) {
        let mut done = Done::NotYet;
        let task = match message {
            Message::PickLang(lang) => {
                if lang != self.settings.lang {
                    self.settings.lang = lang;
                    self.language_fade = Animation::new(false).duration(LANGUAGE_FADE).easing(Easing::Linear).go(true, Instant::now());
                }
                Task::none()
            }
            Message::Continue => match self.step {
                Step::Language => {
                    self.turn_page(Step::Folder);
                    Task::none()
                }
                Step::Folder => {
                    self.turn_page(Step::Device);
                    Task::none()
                }
                Step::Device => {
                    self.turn_page(Step::Bot);
                    self.ask_to_pair()
                }
                Step::Bot => self.start_checks(),
                Step::Checks => Task::none(),
            },
            Message::Back => {
                self.turn_page(match self.step {
                    Step::Language | Step::Folder => Step::Language,
                    Step::Device => Step::Folder,
                    Step::Bot => Step::Device,
                    Step::Checks => Step::Bot,
                });
                Task::none()
            }
            Message::Looked(found) => {
                self.looked = true;
                let mut counts = Vec::new();
                for source in found {
                    if !self.sources.iter().any(|s| s.root == source.root) {
                        let mut source = source;
                        source.on = matches!(self.step, Step::Language | Step::Folder);
                        counts.push(self.count_later(&source));
                        self.sources.push(source);
                    }
                }
                Task::batch(counts)
            }
            Message::Progress(mut snapshot, progress) => {
                if let Some(source) = self.sources.iter_mut().find(|s| s.root == snapshot.root) {
                    snapshot.on = source.on;
                    *source = snapshot;
                    if let Some(n) = progress {
                        self.counting.insert(source.root.clone(), n);
                    } else {
                        self.counting.remove(&source.root);
                    }
                }
                Task::none()
            }
            Message::Switch(index, on) => {
                if let Some(source) = self.sources.get_mut(index) {
                    let now = Instant::now();
                    self.now = now;
                    self.source_switches.entry(index)
                        .or_insert_with(|| Animation::new(source.on).duration(crate::main_screen::MARK).easing(crate::motion::CURVE))
                        .go_mut(on, now);
                    source.on = on;
                }
                Task::none()
            }
            Message::Browse => Task::perform(
                async { rfd::AsyncFileDialog::new().pick_folder().await.map(|picked| picked.path().to_path_buf()) },
                Message::FolderPicked,
            ),
            Message::FolderPicked(picked) => {
                if let Some(path) = picked {
                    self.analyzing_folder = true;
                    ui::in_thread(move || sources::probe(&path)).map(Message::Browsed)
                } else {
                    Task::none()
                }
            }
            Message::Browsed(found) => {
                self.analyzing_folder = false;
                let mut count = Task::none();
                if let Some(source) = found {
                    if !self.sources.iter().any(|s| s.root == source.root) {
                        count = self.count_later(&source);
                        self.sources.push(source);
                        self.looked = true;
                    }
                }
                count
            }
            Message::OwnFolder => Task::perform(async { sources::own() }, Message::OwnFolderMade),
            Message::OwnFolderMade(Ok(source)) => {
                if !self.sources.iter().any(|s| s.root == source.root) {
                    self.sources.push(source);
                }
                Task::none()
            }
            Message::OwnFolderMade(Err(_)) => Task::none(),
            Message::Device(name) => {
                self.settings.device = name;
                Task::none()
            }
            Message::PairAsked(_) if !matches!(self.pairing, Pairing::Asking | Pairing::Opening) => Task::none(),
            Message::PairAsked(Ok((code, osu))) => {
                let open = matches!(self.pairing, Pairing::Opening);
                self.pairing = if osu && !code.is_empty() { Pairing::Waiting { code } } else { Pairing::Unavailable };
                if open && matches!(self.pairing, Pairing::Waiting { .. }) {
                    Task::done(Message::OpenOsu)
                } else {
                    Task::none()
                }
            }
            Message::OpenOsu => match &self.pairing {
                Pairing::Asking => {
                    self.pairing = Pairing::Opening;
                    Task::none()
                }
                Pairing::Unavailable => {
                    let task = self.ask_to_pair();
                    self.pairing = Pairing::Opening;
                    task
                }
                Pairing::Waiting { code } => {
                    if !crate::links::open(&bot::osu_link(&self.settings.server, code)) {
                        self.pairing = Pairing::Unavailable;
                    }
                    Task::none()
                }
                _ => Task::none(),
            },
            Message::PairAsked(Err(_)) => {
                self.pairing = Pairing::Unavailable;
                Task::none()
            }
            Message::Poll => match &self.pairing {
                Pairing::Waiting { code, .. } => {
                    let server = self.settings.server.clone();
                    let code = bot::tidy(code);
                    ui::in_thread(move || Message::Polled(bot::paired(&server, &code)))
                }
                _ => Task::none(),
            },
            Message::Polled(_) if !matches!(self.pairing, Pairing::Waiting { .. }) => Task::none(),
            Message::Polled(Ok(Paired::Linked { token, who })) => {
                self.settings.token = token;
                self.settings.linked_as = who.clone();
                self.pairing = Pairing::Linked { who };
                Task::none()
            }
            Message::Polled(Ok(Paired::Gone)) | Message::Polled(Err(Refused::NotThere)) => self.ask_to_pair(),
            Message::Polled(_) => Task::none(),
            Message::Later => self.start_checks(),
            Message::Checked(which, outcome) => {
                if let Some(at) = self.checks.iter().position(|(c, _)| *c == which) {
                    self.checks[at].1 = Some(outcome);
                    if let Some(settle) = self.settles.get_mut(at) {
                        settle.go_mut(true, Instant::now());
                    }
                }
                Task::none()
            }
            Message::CheckAgain => self.start_checks(),
            Message::WhereToGet => {
                crate::links::open(ffmpeg::HOME);
                Task::none()
            }
            Message::Download => {
                if self.fetching() {
                    return (Task::none(), done);
                }
                let from = ffmpeg::builds().first().map_or("", |b| b.from);
                self.fetch = Fetch::Going(ffmpeg::Step::Downloading { from, done: 0, total: None });
                Task::run(fetching_ffmpeg(), Message::Fetched)
            }
            Message::Fetched(step) => match step {
                ffmpeg::Step::Done(_) => {
                    self.fetch = Fetch::Idle;
                    if let Some(at) = self.checks.iter().position(|(c, _)| *c == Check::Ffmpeg) {
                        self.checks[at].1 = None;
                        if let Some(settle) = self.settles.get_mut(at) {
                            *settle = Animation::new(false).duration(SETTLE).easing(crate::motion::CURVE);
                        }
                    }
                    ui::in_thread(checks::ffmpeg).map(|o| Message::Checked(Check::Ffmpeg, o))
                }
                ffmpeg::Step::Failed(why) => {
                    self.fetch = Fetch::Failed(why);
                    Task::none()
                }
                step => {
                    self.fetch = Fetch::Going(step);
                    Task::none()
                }
            },
            Message::Finish => {
                let mut settings = self.settings.clone();
                settings.sources = self.sources.clone();
                done = Done::Finished(settings);
                Task::none()
            }
            Message::Tick(now) => {
                self.source_switches.retain(|_, animation| animation.is_animating(now));
                self.now = now;
                if self.words.lang() != self.settings.lang && self.language_fade.interpolate(0.0, 1.0, now) >= 0.5 {
                    self.words = Words::new(self.settings.lang);
                }
                Task::none()
            }
        };
        (task, done)
    }

    fn checks_done(&self) -> u64 {
        self.checks.iter().filter(|(_, o)| o.is_some()).count() as u64
    }

    fn checks_failed(&self) -> Vec<Check> {
        self.checks
            .iter()
            .filter_map(|(c, o)| match o {
                Some(Outcome::Failed(_)) => Some(*c),
                _ => None,
            })
            .collect()
    }

    fn all_checked(&self) -> bool {
        self.checks_done() == self.checks.len() as u64 && !self.checks.is_empty()
    }

    fn breath(&self) -> f32 {
        if self.waiting_on_something() {
            self.breath.interpolate(0.0, 1.0, self.now)
        } else {
            0.0
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        let opacity = (2.0 * self.language_fade.interpolate(0.0, 1.0, self.now) - 1.0_f32).abs();
        let w = &self.words;
        let (head_sign, head_words, head_count) = match self.step {
            Step::Checks if self.all_checked() && self.checks_failed().is_empty() => {
                (Sign::settled(Glyph::Tick), w.t("everything-works"), String::new())
            }
            Step::Checks => (Sign::settled(Glyph::None), w.t("checking"), w.of(self.checks_done(), CHECKS.len() as u64)),
            step => (Sign::settled(Glyph::None), w.t("setting-up"), w.of(step.number(), STEPS)),
        };
        let k = self.reveal.interpolate(0.0, 1.0, self.now);
        let card = match self.step {
            Step::Checks => ui::fading(k, || self.checks_card()),
            _ => ui::card(
                ui::fading(opacity, || ui::ledger(&self.steps_ledger(), None)),
                Some(ui::fading(k, || self.step_body(opacity))),
            ),
        };
        let column = column![
            container(ui::brand()).width(Length::Fill).center_x(Length::Fill),
            ui::gap(28.0),
            container(ui::headline(head_sign, head_words, head_count)).width(Length::Fill).center_x(Length::Fill),
            ui::gap(16.0),
            card,
        ]
        .width(theme::COLUMN);
        container(
            scrollable(
                container(column)
                    .width(Length::Fill)
                    .padding(iced::Padding::ZERO.top(24.0).bottom(24.0))
                    .center_x(Length::Fill),
            )
            .width(Length::Fill)
            .height(Length::Shrink)
            .direction(ui::hidden_bar())
            .style(ui::thin_scroll()),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center(Length::Fill)
        .into()
    }

    fn steps_ledger(&self) -> Vec<Line> {
        let w = &self.words;
        let names = [
            ("step-language", Step::Language),
            ("step-folder", Step::Folder),
            ("step-device", Step::Device),
            ("step-bot", Step::Bot),
        ];
        let at = self.step.number();
        let moved = self.came_from.number() != at;
        let k = self.reveal.interpolate(0.0, 1.0, self.now);
        names
            .iter()
            .map(|(key, step)| {
                let n = step.number();
                let mood = if n < at {
                    Mood::Done
                } else if n == at {
                    Mood::Now
                } else {
                    Mood::Todo
                };
                let line = Line::new(mood, w.t(key));
                if moved && (n == at || n == self.came_from.number()) {
                    line.settling(k)
                } else {
                    line
                }
            })
            .collect()
    }

    fn step_body(&self, opacity: f32) -> Element<'_, Message> {
        match self.step {
            Step::Language => self.language_body(opacity),
            Step::Folder => self.folder_body(),
            Step::Device => self.device_body(),
            Step::Bot => self.bot_body(),
            Step::Checks => column![].into(),
        }
    }

    fn language_body(&self, opacity: f32) -> Element<'_, Message> {
        let w = &self.words;
        let mut options = row![].spacing(8);
        for lang in Lang::ALL {
            let on = lang == self.settings.lang;
            options = options.push(
                button(container(text(lang.own_name()).font(theme::SANS_SEMI).size(theme::LEAD).color(ui::faded(INK))).center(Length::Fill))
                    .width(Length::Fill)
                    .height(64.0)
                    .style(ui::button_faded(theme::choice(on)))
                    .on_press(Message::PickLang(lang)),
            );
        }
        column![
            ui::fading(opacity, || ui::heading(w.t("step-language"), w.t("language-why"))),
            options,
            row![ui::grow(), ui::fading(opacity, || ui::primary(w.t("continue"), Some(Message::Continue)))].spacing(8),
        ]
        .spacing(16)
        .into()
    }

    fn source_row(&self, index: usize, source: &Source) -> Element<'_, Message> {
        let w = &self.words;
        let position = self.source_switches.get(&index)
            .map_or(if source.on { 1.0 } else { 0.0 }, |animation| animation.interpolate(0.0, 1.0, self.now));
        let mut counts = Vec::new();
        if let Some(maps) = source.maps {
            counts.push(w.count("maps-label", maps));
        }
        counts.push(w.count("skins-label", source.skin_count));
        counts.push(w.count("replays-label", source.replay_count + source.scores));
        let values = row![
            ui::turning_if(self.counting.contains_key(&source.root), 13.0),
            text(counts.join("    ")).font(theme::SANS).size(theme::CAPTION).color(ui::faded(MUTED)),
        ].spacing(6).align_y(iced::Center);
        container(
            row![
                ui::tag(source.kind.tag().to_owned()),
                column![ui::moving_text(source.shown(), theme::MONO, theme::BODY, INK), values].spacing(5).width(Length::Fill),
                container(ui::setting_switch(position, Some(Message::Switch(index, !source.on))))
                    .id(iced::widget::Id::from(format!("setup-switch-{index}"))),
            ]
            .spacing(12)
            .align_y(iced::Center),
        )
        .padding([10, 12])
        .width(Length::Fill)
        .style(theme::well)
        .into()
    }

    fn folder_body(&self) -> Element<'_, Message> {
        let w = &self.words;
        if !self.looked {
            return column![
                ui::heading(w.t("step-folder"), w.t("folder-looking")),
                row![ui::quiet(w.t("back"), Some(Message::Back)), ui::grow(), ui::primary(w.t("browse"), (!self.analyzing_folder).then_some(Message::Browse))].spacing(8),
            ]
            .spacing(16)
            .into();
        }
        let mut body = column![].spacing(16);
        if self.analyzing_folder {
            body = body.push(ui::turning(14.0));
        }
        match self.sources.len() {
            0 => {
                body = body.push(ui::heading(w.t("step-folder"), w.t("folder-missing")));
                body = body.push(ui::faint(w.t("folder-missing-note")));
                body = body.push(
                    row![
                        ui::quiet(w.t("back"), Some(Message::Back)),
                        ui::grow(),
                        ui::quiet(w.t("own-folder"), Some(Message::OwnFolder)),
                        ui::primary(w.t("browse"), (!self.analyzing_folder).then_some(Message::Browse)),
                    ]
                    .spacing(8),
                );
            }
            1 => {
                let source = &self.sources[0];
                let found = match source.kind {
                    sources::Kind::Own => w.t("folder-own"),
                    _ => w.t("folder-found"),
                };
                body = body.push(ui::heading(w.t("step-folder"), found));
                body = body.push(ui::well(
                    row![
                        container(ui::moving_text(source.shown(), theme::MONO, theme::BODY, INK)).width(Length::Fill).id("setup-path"),
                        ui::tag(source.kind.tag().to_owned()),
                    ]
                    .spacing(8)
                    .align_y(iced::Center)
                    .into(),
                ));
                let busy = self.counting.contains_key(&source.root);
                let maps = match source.maps {
                    Some(n) => ui::counting_tile(w.lang().group(n), w.n("maps-label", n), busy),
                    None => ui::counting_tile("—".to_owned(), w.t("maps-from-mirrors"), busy),
                };
                let skins = match source.kind {
                    sources::Kind::Lazer => ui::tile(w.lang().group(source.skin_count), w.t("skins-exported")),
                    _ => ui::tile(w.lang().group(source.skin_count), w.n("skins-label", source.skin_count)),
                };
                body = body.push(
                    row![maps, skins, ui::tile(w.lang().group(source.replay_count + source.scores), w.n("replays-label", source.replay_count + source.scores))].spacing(8),
                );
                body = body.push(
                    row![
                        ui::quiet(w.t("back"), Some(Message::Back)),
                        ui::grow(),
                        ui::quiet(w.t("add-another"), (!self.analyzing_folder).then_some(Message::Browse)),
                        ui::primary(w.t("use-this"), (!self.analyzing_folder).then_some(Message::Continue)),
                    ]
                    .spacing(8),
                );
            }
            _ => {
                body = body.push(ui::heading(w.t("step-folder"), w.t("folder-found-two")));
                let mut rows = column![].spacing(8);
                for (index, source) in self.sources.iter().enumerate() {
                    rows = rows.push(self.source_row(index, source));
                }
                body = body.push(rows);
                let any = self.sources.iter().any(|s| s.on);
                body = body.push(
                    row![
                        ui::quiet(w.t("back"), Some(Message::Back)),
                        ui::grow(),
                        ui::quiet(w.t("add-another"), (!self.analyzing_folder).then_some(Message::Browse)),
                        ui::primary(w.t(match self.sources.iter().filter(|s| s.on).count() { 1 => "use-this", 2 => "use-both", _ => "use-selected" }), (any && !self.analyzing_folder).then_some(Message::Continue)),
                    ]
                    .spacing(8),
                );
            }
        }
        body.into()
    }

    fn device_body(&self) -> Element<'_, Message> {
        let w = &self.words;
        let ready = !self.settings.device.trim().is_empty();
        column![
            ui::heading(w.t("step-device"), w.t("device-why")),
            column![
                ui::cap(w.t("device-name")),
                text_input("", &self.settings.device)
                    .on_input(Message::Device)
                    .on_submit(Message::Continue)
                    .font(theme::MONO)
                    .size(theme::BODY)
                    .padding([6, 12])
                    .style(theme::field),
            ]
            .spacing(4),
            row![
                ui::quiet(w.t("back"), Some(Message::Back)),
                ui::grow(),
                ui::primary(w.t("continue"), ready.then_some(Message::Continue)),
            ]
            .spacing(8),
        ]
        .spacing(16)
        .into()
    }

    fn bot_body(&self) -> Element<'_, Message> {
        let w = &self.words;
        let linked = matches!(self.pairing, Pairing::Linked { .. });
        let mut body = column![ui::heading(w.t("step-bot"), w.t("sign-in-how"))].spacing(16);
        match &self.pairing {
            Pairing::Linked { who } => body = body.push(ui::body(if who.is_empty() { w.t("signed-in") } else { who.clone() }, INK)),
            Pairing::Unavailable => body = body.push(ui::body(w.t("no-pairing-yet"), MUTED))
                .push(ui::primary(w.t("try-again"), Some(Message::OpenOsu))),
            Pairing::Opening => body = body.push(ui::body(w.t("asking-bot"), MUTED)),
            _ => body = body.push(ui::primary(w.t("sign-in-osu"), (!matches!(self.pairing, Pairing::Opening)).then_some(Message::OpenOsu))),
        }
        let mut actions = row![ui::quiet(w.t("back"), Some(Message::Back)), ui::grow()].spacing(8);
        actions = actions.push(if linked { ui::primary(w.t("continue"), Some(Message::Continue)) } else { ui::quiet(w.t("later"), Some(Message::Later)) });
        body = body.push(actions);
        body.into()
    }

    fn check_line(&self, which: Check, outcome: &Option<Outcome>, reached: bool) -> Line {
        let w = &self.words;
        let name = match which {
            Check::Folder => w.t("check-folder"),
            Check::Ffmpeg => w.t("check-ffmpeg"),
            Check::Engine => w.t("check-engine"),
            Check::Bot => w.t("check-bot"),
        };
        match outcome {
            Some(Outcome::Passed(detail)) => {
                let detail = match which {
                    Check::Folder => {
                        let live = self.live_sources();
                        let maps: u64 = live.iter().filter_map(|s| s.maps).sum();
                        let replays: u64 = live.iter().map(|s| s.replay_count + s.scores).sum();
                        format!("{}  {}", w.count("maps-label", maps), w.count("replays-label", replays))
                    }
                    _ => detail.clone(),
                };
                Line::new(Mood::Done, name).detail(detail)
            }
            Some(Outcome::Failed(detail)) => {
                let line = Line::new(Mood::Failed, name.clone());
                match which {
                    Check::Ffmpeg => match &self.fetch {
                        Fetch::Going(ffmpeg::Step::Downloading { from, done, total }) => {
                            let size = match total {
                                Some(total) => w.mb_of(*done, *total),
                                None => w.mb(*done),
                            };
                            Line::new(Mood::Now, name).detail(format!("{}  {}  {}", w.t("downloading"), size, from))
                        }
                        Fetch::Going(_) => Line::new(Mood::Now, name).detail(w.t("unpacking")),
                        Fetch::Failed(why) => line
                            .detail(w.t("could-not-download"))
                            .note(ffmpeg_why(why), Some(w.t("where-to-get")))
                            .action(w.t("download")),
                        Fetch::Idle if self.can_fetch() => line.detail(w.t("not-installed")).action(w.t("download")),
                        Fetch::Idle => line
                            .detail(w.t("not-installed"))
                            .note(w.t("ffmpeg-why"), Some(w.t("where-to-get"))),
                    },
                    _ => line.detail(if detail.is_empty() { w.t("no-answer") } else { detail.clone() }),
                }
            }
            Some(Outcome::Skipped(_)) => Line::new(Mood::Todo, name).detail(match which {
                Check::Bot => w.t("not-linked"),
                _ => String::new(),
            }),
            None if reached => Line::new(Mood::Now, name).detail(match which {
                Check::Engine | Check::Bot => w.t("asking-bot"),
                _ => String::new(),
            }),
            None => Line::new(Mood::Todo, name),
        }
    }

    fn checks_card(&self) -> Element<'_, Message> {
        let w = &self.words;
        let mut lines = Vec::new();
        let mut reached = true;
        let breath = self.breath();
        for (at, (which, outcome)) in self.checks.iter().enumerate() {
            let settled = self.settles.get(at).map_or(1.0, |s| s.interpolate(0.0, 1.0, self.now));
            let line = self.check_line(*which, outcome, reached);
            let line = match outcome {
                Some(_) if *which == Check::Ffmpeg && self.fetching() => line.breathing(breath),
                Some(_) => line.settling(settled),
                None if reached => line.breathing(breath),
                None => line,
            };
            lines.push(line);
            if outcome.is_none() {
                reached = false;
            }
        }
        let failed = self.checks_failed();
        let finished = self.all_checked();
        if finished && failed == [Check::Ffmpeg] && self.can_fetch() {
            for line in &mut lines {
                line.action = None;
            }
        }
        let ledger = ui::ledger_with(&lines, Some(Message::WhereToGet), Some(Message::Download));
        if !finished {
            return ui::card(ledger, None);
        }
        let buttons = if self.fetching() {
            row![ui::grow(), ui::quiet(w.t("continue-anyway"), None)]
        } else if failed == [Check::Ffmpeg] && self.can_fetch() {
            row![ui::quiet(w.t("continue-anyway"), Some(Message::Finish)), ui::grow(),
                ui::primary(w.t("install-ffmpeg"), Some(Message::Download))]
        } else if failed.is_empty() {
            row![ui::grow(), ui::primary(w.t("open-dossier"), Some(Message::Finish))]
        } else {
            row![
                ui::quiet(w.t("check-again"), Some(Message::CheckAgain)),
                ui::grow(),
                ui::primary(w.t("continue-anyway"), Some(Message::Finish)),
            ]
        };
        ui::card(ledger, Some(buttons.spacing(8).into()))
    }
}

fn ffmpeg_why(why: &str) -> String {
    let mut short: String = why.chars().take(72).collect();
    if short.len() < why.len() {
        short.push('…');
    }
    short
}

pub fn fetching_ffmpeg() -> impl iced::futures::Stream<Item = ffmpeg::Step> {
    iced::stream::channel(16, async move |out: iced::futures::channel::mpsc::Sender<ffmpeg::Step>| {
        std::thread::spawn(move || {
            let mut out = out;
            ffmpeg::fetch(|step| {
                let must = matches!(step, ffmpeg::Step::Done(_) | ffmpeg::Step::Failed(_));
                loop {
                    match out.try_send(step.clone()) {
                        Ok(()) => break,
                        Err(e) if must && e.is_full() => std::thread::sleep(Duration::from_millis(20)),
                        Err(_) => break,
                    }
                }
            });
        });
    })
}

pub fn qr_for(link: &str) -> Option<ui::Qr> {
    let code = qrcode::QrCode::with_error_correction_level(link.as_bytes(), qrcode::EcLevel::H).ok()?;
    let n = code.width();
    let colors = code.to_colors();
    let cells = (0..n)
        .map(|y| (0..n).map(|x| colors[y * n + x] == qrcode::Color::Dark).collect())
        .collect();
    Some(ui::Qr::new(cells))
}

impl FirstRun {
    pub fn staged(step: Step, lang: Lang, sources: Vec<Source>, pairing: Pairing, checks: Vec<(Check, Option<Outcome>)>) -> FirstRun {
        crate::sources::stage();
        let mut settings = Settings::default();
        settings.lang = lang;
        settings.device = "MacBook Pro".to_owned();
        let settles = checks.iter().map(|_| settled()).collect();
        FirstRun {
            words: Words::new(lang),
            settings,
            step,
            looked: true,
            sources,
            counting: std::collections::HashMap::new(),
            source_switches: Default::default(),
            analyzing_folder: false,
            pairing,
            checks,
            now: Instant::now(),
            reveal: settled(),
            settles,
            breath: Animation::new(false),
            came_from: step,
            language_fade: settled(),
            fetch: Fetch::Idle,
        }
    }
}
