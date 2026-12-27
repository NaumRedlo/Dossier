//! Run with cargo run --release --example window_cadence > cadence.csv.
//! Redraw intervals include the event loop and compositor pacing, not GPU timestamps.
//! Add --local after -- to show the cached account and community in the window.
//! Use --group ID with --local for a server-side pin.
//! --details includes saved public player cards with --local. --trace writes cover
//! delivery times to stderr. --cycle rotates profiles. --press models 80 ms
//! between button down and release. --holders opens from a real title sheet.
mod support;

use std::time::{Duration, Instant};

use dossier_native::{community_screen::{Message as Community, Reading, Section}, gallery, main_screen::{Main, Message}};
use iced::{Element, Size, Task, window};

const SIZE: Size = Size::new(1280.0, 800.0);
const PAIRS: usize = 6;

struct Probe {
    scene: Main,
    players: Vec<usize>,
    holders: bool,
    press: bool,
    pressed: bool,
    covers: [usize; 2],
    trace: bool,
    backdrop: iced::widget::image::Handle,
    previous: Option<Instant>,
    since: Option<Instant>,
    step: usize,
    intervals: Vec<(&'static str, usize, u128, u128)>,
}

#[derive(Debug, Clone)]
enum Event {
    Frame(Instant),
    Cover(Box<Message>),
    Ignore,
}

impl Probe {
    fn new() -> Self {
        let local = std::env::args().any(|arg| arg == "--local");
        let (scenes, player) = support::scenes(local, "main-community-titles");
        let (_, mut scene) = scenes.into_iter().find(|(name, _)| name == "main-community-titles").unwrap();
        scene.width = SIZE.width;
        scene.height = SIZE.height;
        Self {
            holders: std::env::args().any(|arg| arg == "--holders"),
            press: std::env::args().any(|arg| arg == "--press"),
            pressed: false,
            covers: [0, 0],
            trace: std::env::args().any(|arg| arg == "--trace"),
            players: support::players(&scene, player), scene, backdrop: dossier_native::ui::backdrop_handle(),
            previous: None, since: None, step: 0, intervals: Vec::with_capacity(2400),
        }
    }

    fn advance(&mut self, message: Message) -> Task<Event> {
        match self.scene.animate_staged(message) {
            Some(work) => dossier_native::ui::in_thread(work).map(|msg| Event::Cover(Box::new(msg))),
            None => Task::none(),
        }
    }

    fn update(&mut self, event: Event) -> Task<Event> {
        let now = match event {
            Event::Frame(now) => now,
            Event::Cover(message) => {
                if matches!(*message, Message::CoverReady(_, Some(_))) {
                    self.covers[usize::from(!self.pressed)] += 1;
                    if self.trace {
                        let elapsed = self.since.map_or(0, |start| start.elapsed().as_micros());
                        eprintln!("Cover delivered at step {} +{elapsed} us", self.step);
                    }
                }
                return self.advance(*message);
            }
            Event::Ignore => return Task::none(),
        };
        let age = now.saturating_duration_since(*self.since.get_or_insert(now));
        let dt = self.previous.replace(now).map(|t| now.saturating_duration_since(t));
        let task = self.advance(Message::Tick(now));
        let phase = self.step % 4;
        if let Some(dt) = dt {
            let at = age.saturating_sub(dt);
            if self.step == 0 {
                if at >= Duration::from_millis(500) && at < Duration::from_millis(1500) {
                    self.intervals.push(("idle", 0, at.as_micros(), dt.as_micros()));
                }
            } else if at < Duration::from_millis(if phase == 1 || phase == 2 { 240 } else { 200 }) {
                self.intervals.push((["titles", "open", "close", "boards"][phase], (self.step - 1) / 4 + 1, at.as_micros(), dt.as_micros()));
            }
        }
        let player = self.players[self.step / 4 % self.players.len()];
        let dwell = Duration::from_millis(if self.step == 0 { 1500 } else { 420 });
        let opening = phase == 0 && self.step < PAIRS * 4;
        let with_sheet = opening && self.holders;
        let until = if with_sheet { dwell + Duration::from_millis(400) } else { dwell };
        if with_sheet && age >= dwell && self.scene.community_reading.is_none() {
            let catalog = self.scene.community.as_ref().unwrap();
            let code = catalog.people[player].titles.iter().find(|code| catalog.title_of(code).is_some())
                .expect("benchmark player must hold a known title").clone();
            let sheet = self.advance(Message::Community(Community::Read(Reading::Title { code, who: None })));
            return Task::batch([task, sheet]);
        }
        if opening && self.press && !self.pressed && age + Duration::from_millis(80) >= until {
            self.pressed = true;
            let warm = self.advance(Message::Community(Community::PrepareProfile(player)));
            return Task::batch([task, warm]);
        }
        if age >= until {
            if self.step == PAIRS * 4 {
                eprintln!("Covers delivered while pressed: {}, otherwise: {}", self.covers[0], self.covers[1]);
                println!("phase,interval_us,cycle,start_us");
                for (phase, cycle, start, dt) in &self.intervals {
                    println!("{phase},{dt},{cycle},{start}");
                }
                return iced::exit();
            }
            self.since = Some(now);
            self.step += 1;
            match self.step % 4 {
                1 => {
                    self.pressed = false;
                    let open = self.advance(Message::Community(Community::Person(Some(player))));
                    return Task::batch([task, open]);
                }
                2 => {
                    let close = self.advance(Message::Community(Community::Person(None)));
                    return Task::batch([task, close]);
                }
                3 => gallery::section_transition(&mut self.scene, Section::Boards),
                _ => gallery::section_transition(&mut self.scene, Section::Titles),
            }
        }
        task
    }

    fn view(&self) -> Element<'_, Event> {
        gallery::main_frame(&self.scene, &self.backdrop).map(|_| Event::Ignore)
    }
}

fn main() -> iced::Result {
    iced::application(Probe::new, Probe::update, Probe::view)
        .title("Dossier / Frame cadence")
        .settings(dossier_native::settings())
        .window(window::Settings { size: SIZE, resizable: false, ..Default::default() })
        .theme(|_: &Probe| dossier_native::theme::theme())
        .subscription(|_: &Probe| window::frames().map(Event::Frame))
        .run()
}
