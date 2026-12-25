use std::path::{Path, PathBuf};

use iced::widget::stack;
use iced::{Element, Length, Size};
#[cfg(feature = "gpu-tests")]
use iced_test::Simulator;

use crate::checks::Outcome;
use crate::first_run::{Check, Fetch, FirstRun, Pairing, Step, CHECKS};
use crate::lang::Lang;
use crate::sources::{Kind, Source};
#[cfg(feature = "gpu-tests")]
use crate::{App, Screen};
use crate::{ui, Message};

fn stable() -> Source {
    Source {
        kind: Kind::Stable,
        root: crate::sources::home().join("osu"),
        songs: None,
        skins: None,
        replays: None,
        maps: Some(1342),
        skin_count: 14,
        replay_count: 187,
        scores: 0,
        on: true,
    }
}

fn own() -> Source {
    Source {
        kind: Kind::Own,
        root: crate::sources::home().join(".dossier"),
        songs: None,
        skins: None,
        replays: None,
        maps: Some(0),
        skin_count: 0,
        replay_count: 0,
        scores: 0,
        on: true,
    }
}

fn lazer() -> Source {
    Source {
        kind: Kind::Lazer,
        root: crate::sources::home().join(".local").join("share").join("osu"),
        songs: None,
        skins: None,
        replays: None,
        maps: None,
        skin_count: 3,
        replay_count: 212,
        scores: 0,
        on: true,
    }
}

fn checked(outcomes: &[(Check, Option<Outcome>)]) -> Vec<(Check, Option<Outcome>)> {
    outcomes.to_vec()
}

fn all_passed() -> Vec<(Check, Option<Outcome>)> {
    checked(&[
        (Check::Folder, Some(Outcome::Passed("1,342 maps".into()))),
        (Check::Ffmpeg, Some(Outcome::Passed("7.1".into()))),
        (Check::Engine, Some(Outcome::Passed("0.89.4".into()))),
        (Check::Bot, Some(Outcome::Passed("41 ms".into()))),
    ])
}

fn downloading(done: u64, total: u64) -> crate::ffmpeg::Step {
    crate::ffmpeg::Step::Downloading { from: "martin-riedl.de", done, total: Some(total) }
}

pub fn states(lang: Lang) -> Vec<(String, FirstRun)> {
    let waiting = Pairing::Waiting {
        code: "K7QN-M4XZ".into(),
    };
    let none: Vec<(Check, Option<Outcome>)> = Vec::new();
    let mut out = vec![
        ("language", FirstRun::staged(Step::Language, lang, vec![], Pairing::Idle, none.clone())),
        ("folder-stable", FirstRun::staged(Step::Folder, lang, vec![stable()], Pairing::Idle, none.clone())),
        ("folder-lazer", FirstRun::staged(Step::Folder, lang, vec![lazer()], Pairing::Idle, none.clone())),
        ("folder-both", FirstRun::staged(Step::Folder, lang, vec![stable(), lazer()], Pairing::Idle, none.clone())),
        ("folder-missing", FirstRun::staged(Step::Folder, lang, vec![], Pairing::Idle, none.clone())),
        ("folder-own", FirstRun::staged(Step::Folder, lang, vec![own()], Pairing::Idle, none.clone())),
        ("device", FirstRun::staged(Step::Device, lang, vec![stable()], Pairing::Idle, none.clone())),
        ("bot-waiting", FirstRun::staged(Step::Bot, lang, vec![stable()], waiting.clone(), none.clone())),
        ("bot-linked", FirstRun::staged(Step::Bot, lang, vec![stable()], Pairing::Linked { who: "naumredlo".into() }, none.clone())),
        (
            "checks-running",
            FirstRun::staged(
                Step::Checks,
                lang,
                vec![stable()],
                Pairing::Idle,
                checked(&[
                    (Check::Folder, Some(Outcome::Passed("1,342 maps".into()))),
                    (Check::Ffmpeg, Some(Outcome::Passed("7.1".into()))),
                    (Check::Engine, None),
                    (Check::Bot, None),
                ]),
            ),
        ),
        (
            "checks-ffmpeg-missing",
            FirstRun::staged(
                Step::Checks,
                lang,
                vec![stable()],
                Pairing::Idle,
                checked(&[
                    (Check::Folder, Some(Outcome::Passed("1,342 maps".into()))),
                    (Check::Ffmpeg, Some(Outcome::Failed(String::new()))),
                    (Check::Engine, Some(Outcome::Passed("0.89.4".into()))),
                    (Check::Bot, Some(Outcome::Passed("41 ms".into()))),
                ]),
            ),
        ),
        ("checks-ffmpeg-downloading", {
            let mut flow = FirstRun::staged(
                Step::Checks,
                lang,
                vec![stable()],
                Pairing::Idle,
                checked(&[
                    (Check::Folder, Some(Outcome::Passed("1,342 maps".into()))),
                    (Check::Ffmpeg, Some(Outcome::Failed(String::new()))),
                    (Check::Engine, Some(Outcome::Passed("0.89.4".into()))),
                    (Check::Bot, Some(Outcome::Passed("41 ms".into()))),
                ]),
            );
            flow.fetch = Fetch::Going(downloading(12_950_000, 28_832_991));
            flow
        }),
        ("done", FirstRun::staged(Step::Checks, lang, vec![stable()], Pairing::Idle, all_passed())),
        (
            "checks-bot-skipped",
            FirstRun::staged(
                Step::Checks,
                lang,
                vec![own()],
                Pairing::Idle,
                checked(&[
                    (Check::Folder, Some(Outcome::Passed(String::new()))),
                    (Check::Ffmpeg, Some(Outcome::Passed("7.1".into()))),
                    (Check::Engine, Some(Outcome::Passed("0.89.4".into()))),
                    (Check::Bot, Some(Outcome::Skipped(String::new()))),
                ]),
            ),
        ),
    ];
    debug_assert_eq!(CHECKS.len(), 4);
    out.iter_mut().for_each(|_| {});
    out.into_iter().map(|(name, flow)| (name.to_owned(), flow)).collect()
}

pub const SIZES: [(&str, Size); 3] = [
    ("980", Size::new(980.0, 720.0)),
    ("1280", Size::new(1280.0, 800.0)),
    ("1920", Size::new(1920.0, 1080.0)),
];

pub fn frame<'a>(flow: &'a FirstRun, backdrop: &iced::widget::image::Handle) -> Element<'a, Message> {
    stack![
        ui::backdrop(backdrop),
        flow.view().map(Message::FirstRun),
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

static FONTS_LOADED: std::sync::Once = std::sync::Once::new();

pub(crate) fn settings_once() -> iced::Settings {
    let mut settings = crate::settings();
    FONTS_LOADED.call_once(|| {
        let mut fonts = iced::advanced::graphics::text::font_system().write().expect("the font system");
        for bytes in crate::theme::FONTS {
            fonts.load_font(std::borrow::Cow::Borrowed(bytes));
        }
    });
    settings.fonts.clear();
    settings
}

#[cfg(feature = "gpu-tests")]
pub fn snapshot(flow: &FirstRun, size: Size) -> Result<iced_test::simulator::Snapshot, iced_test::Error> {
    let backdrop = ui::backdrop_handle();
    let mut ui = Simulator::with_size(settings_once(), size, frame(flow, &backdrop));
    ui.snapshot(&crate::theme::theme())
}

pub fn frame_name(name: &str, lang: Lang, label: &str) -> String {
    format!("first-run-{name}-{}-{label}", lang.tag())
}

pub fn written_as(stem: &Path) -> PathBuf {
    let name = stem.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let dir = stem.parent().map(Path::to_path_buf).unwrap_or_default();
    std::fs::read_dir(&dir)
        .ok()
        .and_then(|entries| {
            entries.flatten().map(|e| e.path()).find(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.starts_with(&format!("{name}-")) && n.ends_with(".png"))
                    .unwrap_or(false)
            })
        })
        .unwrap_or_else(|| dir.join(format!("{name}-unknown.png")))
}

#[cfg(feature = "gpu-tests")]
pub fn write_snapshot(shot: &iced_test::simulator::Snapshot, stem: &Path) -> Result<PathBuf, String> {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    struct Staging(PathBuf);
    impl Drop for Staging { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
    let parent = stem.parent().filter(|path| !path.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let serial = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|e| e.to_string())?.as_nanos();
    let staged = Staging(parent.join(format!(".dossier-frame-{}-{stamp}-{serial}", std::process::id())));
    std::fs::create_dir(&staged.0).map_err(|e| e.to_string())?;
    let name = stem.file_name().ok_or_else(|| "snapshot needs a file name".to_owned())?;
    shot.matches_image(staged.0.join(name)).map_err(|e| format!("{e:?}"))?;
    let file = written_as(&staged.0.join(name));
    let into = parent.join(file.file_name().ok_or_else(|| "snapshot PNG was not written".to_owned())?);
    std::fs::rename(&file, &into).map_err(|e| e.to_string())?;
    Ok(into)
}

pub fn every_frame() -> Vec<(String, FirstRun, Size)> {
    let mut out = Vec::new();
    for lang in Lang::ALL {
        for (name, flow) in states(lang) {
            for (label, size) in SIZES {
                let wide = label != SIZES[0].0;
                if wide && !matches!(name.as_str(), "folder-stable" | "bot-waiting") {
                    continue;
                }
                out.push((frame_name(&name, lang, label), flow.clone(), size));
            }
        }
    }
    out
}

#[cfg(feature = "gpu-tests")]
pub fn write(dir: &Path) -> Result<usize, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut written = 0;
    for (name, flow, size) in every_frame() {
        let stem = dir.join(&name);
        let shot = snapshot(&flow, size).map_err(|e| format!("{e:?}"))?;
        write_snapshot(&shot, &stem)?;
        written += 1;
    }
    let _ = App::boot;
    let _ = Screen::Main;
    Ok(written)
}

pub fn main_frame<'a>(main: &'a crate::main_screen::Main, backdrop: &iced::widget::image::Handle) -> Element<'a, Message> {
    stack![ui::backdrop(backdrop), main.view().map(Message::Main)]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

#[cfg(feature = "gpu-tests")]
pub fn snapshot_main(main: &crate::main_screen::Main, size: Size) -> Result<iced_test::simulator::Snapshot, iced_test::Error> {
    struct Restore(u32);
    impl Drop for Restore { fn drop(&mut self) { ui::set_auto_scale(self.0); } }
    let _restore = Restore(ui::auto_scale());
    ui::set_auto_scale(std::env::var("DOSSIER_PREVIEW_SCALE").ok().and_then(|said| said.parse().ok()).unwrap_or_else(|| ui::auto_scale_for(1080.0)));
    let backdrop = ui::backdrop_handle();
    let factor = crate::scale_in(size, main.settings.ui_scale);
    let mut frame = main.clone();
    if (factor - 1.0).abs() > 0.001 {
        let viewport = ui::viewport_at(size, 1.0, factor);
        frame.width = viewport.width;
        frame.height = viewport.height;
    }
    let mut ui = Simulator::with_size(settings_once(), size, ui::scaled(main_frame(&frame, &backdrop), factor));
    ui.snapshot(&crate::theme::theme())
}

#[cfg(feature = "gpu-tests")]
pub fn shot_folder(root: &Path, lang: Lang, out: &Path) -> Result<(), String> {
    use crate::main_screen::{decoded, length_of, Main};
    let source = crate::sources::folder_at(root).ok_or_else(|| format!("no replays in {}", root.display()))?;
    let mut settings = crate::settings::Settings::default();
    settings.lang = lang;
    settings.sources = vec![source.clone()];
    let library = crate::library::read(&[source]);
    let mut main = Main::staged(crate::lang::Words::new(lang), settings, library, Some(0));
    let entries: Vec<_> = main.entries().to_vec();
    for entry in &entries {
        if let Some(bg) = entry.map.as_ref().and_then(|m| m.background.as_deref()) {
            if !main.thumbs.contains_key(&entry.map_hash) {
                if let Some(handle) = decoded(bg, 176, Some((176, 100))) {
                    main.thumbs.insert(entry.map_hash.clone(), handle);
                }
            }
        }
    }
    if let Some(first) = entries.first() {
        if let Some(bg) = first.map.as_ref().and_then(|m| m.background.as_deref()) {
            match crate::main_screen::scene_picture(bg) {
                Some(handle) => {
                    main.scenes.insert(first.map_hash.clone(), handle);
                }
                None => eprintln!("could not decode {}", bg.display()),
            }
        } else {
            eprintln!("no background for the first replay");
        }
        main.lengths.insert(first.path.clone(), length_of(&first.path));
    }
    let shot = snapshot_main(&main, Size::new(980.0, 720.0)).map_err(|e| format!("{e:?}"))?;
    let stem = out.with_extension("");
    let _ = std::fs::remove_file(written_as(&stem));
    shot.matches_image(&stem).map_err(|e| format!("{e:?}"))?;
    Ok(())
}

fn mock_map(key: &str, artist: &str, title: &str, version: &str) -> crate::library::Map {
    let docs = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("docs").join("mockups").join("main");
    crate::library::Map {
        set_id: None,
        file: docs.join(format!("{key}.osu")),
        artist: artist.to_owned(),
        title: title.to_owned(),
        version: version.to_owned(),
        background: Some(docs.join(format!("bg-{key}.jpg"))),
    }
}

const NOON: i64 = 1_789_560_000;
const DAY: i64 = 86_400;

fn mock_entry(
    player: &str,
    map: Option<crate::library::Map>,
    named: Option<crate::library::Named>,
    mods: &[&str],
    combo: u16,
    counts: [u16; 4],
    days_ago: i64,
    kind: Kind,
) -> crate::library::Entry {
    use crate::library::{Grade, Outcome};
    let hash = map.as_ref().map_or_else(|| format!("none-{player}-{days_ago}"), |m| format!("hash-{}", m.title));
    let miss = counts[3];
    let outcome = if miss > 0 { Outcome::Misses(miss) } else if combo % 2 == 0 { Outcome::FullCombo } else { Outcome::SliderBreak };
    let total = counts.iter().map(|c| *c as f64).sum::<f64>().max(1.0);
    let accuracy = (300.0 * counts[0] as f64 + 100.0 * counts[1] as f64 + 50.0 * counts[2] as f64) / (300.0 * total) * 100.0;
    crate::library::Entry {
        path: PathBuf::from(format!("{player}-{days_ago}.osr")),
        kind,
        client: if kind == Kind::Lazer { crate::library::Client::Lazer } else { crate::library::Client::Stable },
        player: player.to_owned(),
        replay_hash: format!("{player}-{days_ago}"),
        map_hash: hash,
        mods: mods.iter().map(|m| (*m).to_owned()).collect(),
        combo,
        counts,
        mania: None,
        accuracy,
        grade: Grade::of(counts, false),
        outcome,
        played_at: NOON - days_ago * DAY - 3600,
        named,
        map,
    }
}

pub fn mock_library() -> crate::library::Library {
    let astral = mock_map("astral", "Dj Grimoire", "Astral Quantization", "Nattu VN0TH3R");
    let zenith = mock_map("zenith", "xi", "Blue Zenith", "FOUR DIMENSIONS");
    let freedom = mock_map("freedom", "xi", "FREEDOM DiVE", "Extra");
    let sink = mock_map("sink", "Chroma", "sink to the deep sea world", "Ascension");
    let nevermind = mock_map("nevermind", "Phoneboy", "Nevermind", "Insane");
    let galactic = mock_map("galactic", "DragonForce", "Galactic Astro Domination", "Extreme");
    let lucky = crate::library::named("Deeo_XD - Chocofan - LUCKY CAT [_] (2026-08-03) Osu");
    let entries = vec![
        mock_entry("NaumRedlo", Some(astral), None, &["HD", "DT", "HR"], 604, [1184, 77, 15, 0], 0, Kind::Lazer),
        mock_entry("Guest", Some(zenith.clone()), None, &["EZ"], 401, [1900, 40, 3, 0], 33, Kind::Stable),
        mock_entry("-legusshhka-", Some(freedom), None, &[], 227, [1700, 140, 20, 27], 33, Kind::Stable),
        mock_entry("Deeo_XD", None, lucky, &["DT"], 312, [520, 40, 6, 4], 44, Kind::Stable),
        mock_entry("kazak1865", Some(sink), None, &["HR"], 180, [900, 200, 40, 60], 49, Kind::Stable),
        mock_entry("kazak1865", Some(nevermind), None, &[], 421, [880, 60, 4, 3], 49, Kind::Stable),
        mock_entry("kazak1865", Some(galactic), None, &["HD"], 690, [1480, 90, 10, 1], 49, Kind::Stable),
        mock_entry("Guest", Some(zenith), None, &[], 233, [1600, 250, 30, 9], 494, Kind::Stable),
    ];
    crate::library::Library { entries, maps: 6 }
}

pub const SHOWN_BUILD: &str = "0.92.3";

fn pool_tint(seed: usize) -> iced::widget::image::Handle {
    const HUES: [[f32; 3]; 6] = [[0.46, 0.28, 0.16], [0.16, 0.26, 0.42], [0.34, 0.16, 0.38], [0.38, 0.38, 0.14], [0.14, 0.34, 0.30], [0.42, 0.16, 0.22]];
    let hue = HUES[seed % HUES.len()];
    let (width, height) = (768u32, 432u32);
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let dx = (x as f32 / width as f32) - 0.62;
            let dy = (y as f32 / height as f32) - 0.38;
            let glow = (1.0 - (dx * dx + dy * dy).sqrt() * 1.6).clamp(0.0, 1.0);
            let dark = 0.55 + 0.45 * (1.0 - y as f32 / height as f32);
            for channel in hue {
                pixels.push((255.0 * (channel * (0.55 + 0.9 * glow) * dark).clamp(0.0, 1.0)) as u8);
            }
            pixels.push(255);
        }
    }
    iced::widget::image::Handle::from_rgba(width, height, pixels)
}

pub fn pool_sample() -> (Vec<crate::pools::Pool>, std::collections::HashMap<String, crate::library::Map>, Vec<(String, iced::widget::image::Handle)>) {
    use crate::pools::{Frame, Measure, Mod, Pool, Slot};
    let titles = [
        ("Glass Orchard", "Nova Tide", "Garden", 172.0, 132_000, 4.52),
        ("Salt and Static", "Marrow", "Another", 168.0, 160_000, 5.05),
        ("Ninth Window", "Kite and Ash", "Hard", 150.0, 181_000, 4.92),
        ("Velvet Gravity", "Linden", "Insane", 184.0, 140_000, 5.20),
        ("Low Orbit", "Tessellate", "Expert", 300.0, 83_000, 5.65),
        ("Cold Frequency", "Ostinato", "Extra", 210.0, 210_000, 6.35),
        ("Tideline", "Sora Vale", "Normal", 160.0, 120_000, 4.95),
        ("Lowlight", "Amber Field", "Hard", 175.0, 150_000, 5.15),
        ("Marble Hours", "Ivy Row", "Insane", 190.0, 170_000, 4.83),
        ("Quiet Machines", "Hollow Choir", "Expert", 200.0, 190_000, 5.69),
    ];
    let mut maps = std::collections::HashMap::new();
    let mut covers = Vec::new();
    let mut hashes = Vec::new();
    for (at, (title, artist, version, ..)) in titles.iter().enumerate() {
        let hash = format!("{at:032x}");
        maps.insert(hash.clone(), crate::library::Map { set_id: None, file: PathBuf::from(format!("/songs/{at}/{version}.osu")), artist: (*artist).to_owned(), title: (*title).to_owned(), version: (*version).to_owned(), background: None });
        covers.push((hash.clone(), pool_tint(at)));
        hashes.push(hash);
    }
    let measure = |at: usize| {
        let (_, _, _, bpm, length, stars) = titles[at];
        Measure { stars, bpm, length_ms: length, ar: 9.3, od: 8.9, cs: 4.0, hp: 5.0, max_combo: 942, aim: 2.4, speed: 2.6, reading: 0.8, stamina: 1.2 }
    };
    let fill = |pool: &mut Pool, slot: usize, at: usize| {
        pool.slots[slot].hash = Some(hashes[at].clone());
        pool.slots[slot].artist = titles[at].1.to_owned();
        pool.slots[slot].title = titles[at].0.to_owned();
        pool.slots[slot].version = titles[at].2.to_owned();
        pool.slots[slot].measure = Some(measure(at));
    };
    let mut spring = Pool::new(Frame::Duel, "Spring duel", NOON - 2 * DAY);
    for (slot, at) in [(0, 0), (1, 1), (2, 2), (3, 3), (4, 4), (6, 5)] {
        fill(&mut spring, slot, at);
    }
    spring.slots[1].mods = Mod::Nm;
    spring.changed_at = NOON - 3600;
    let mut stage = Pool::new(Frame::Stage, "Chat stage", NOON - 6 * DAY);
    for slot in 0..10 {
        fill(&mut stage, slot, slot);
    }
    stage.changed_at = NOON - 2 * DAY;
    let mut weak = Pool::new(Frame::Free, "Weak spots", NOON - 8 * DAY);
    for at in [6, 7, 8, 9, 3, 2] {
        weak.slots.push(Slot::empty(Mod::Nm));
        let slot = weak.slots.len() - 1;
        fill(&mut weak, slot, at);
    }
    weak.changed_at = NOON - 3 * DAY;
    let mut warm = Pool::new(Frame::Free, "Warm up", NOON - 9 * DAY);
    for at in [2, 6, 8, 0, 1] {
        warm.slots.push(Slot::empty(Mod::Nm));
        let slot = warm.slots.len() - 1;
        fill(&mut warm, slot, at);
    }
    warm.changed_at = NOON - 4 * DAY;
    let mut speed = Pool::new(Frame::Free, "Speed and stamina", NOON - 10 * DAY);
    for at in [3, 4, 5, 7, 9, 1, 0, 2] {
        speed.slots.push(Slot::empty(Mod::Nm));
        let slot = speed.slots.len() - 1;
        fill(&mut speed, slot, at);
    }
    speed.changed_at = NOON - 5 * DAY;
    (vec![spring, stage, weak, warm, speed], maps, covers)
}

fn pools_state(main: &mut crate::main_screen::Main, with: bool) {
    let (list, maps, covers) = pool_sample();
    let mut state = crate::pools_screen::State::new(std::env::temp_dir().join("dossier-gallery-pools"));
    state.loaded = true;
    if with {
        state.list = list;
        state.songs = Some(std::sync::Arc::new(maps));
        for (hash, handle) in covers {
            main.thumbs.insert(hash, handle);
        }
    }
    main.pools = state;
}

macro_rules! frames {
    ($out:ident; $(($name:expr, $state:expr)),+ $(,)?) => {
        $( added(&mut $out, $name, || $state); )+
    };
}

fn added(out: &mut Vec<(String, crate::main_screen::Main)>, name: String, build: impl FnOnce() -> crate::main_screen::Main) {
    out.push((name, build()));
}

/// Use the simulator clock rather than wall time between GPU readbacks.
pub fn section_transition(main: &mut crate::main_screen::Main, section: crate::community_screen::Section) {
    main.community_was = Some((main.community_section, main.now));
    main.community_section = section;
    main.section_at = main.now;
}

/// Drive the same profile transition in frame_cost without fetching a real player.
pub fn profile_transition(main: &mut crate::main_screen::Main, opening: bool) {
    if let Some(at) = main.community_person.filter(|_| opening) {
        main.open_profile_panel(at, main.now);
    } else {
        main.person_fade.go_mut(false, main.now);
    }
}

// The gallery repeatedly builds the same screens from immutable bundled artwork.
fn fixture_image(path: &Path, width: u32, crop: Option<(u32, u32)>) -> Option<iced::widget::image::Handle> {
    type Key = (PathBuf, u32, Option<(u32, u32)>);
    static CACHE: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<Key, iced::widget::image::Handle>>> =
        std::sync::LazyLock::new(Default::default);
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let key = (path.to_owned(), width, crop);
    if let Some(handle) = cache.get(&key) { return Some(handle.clone()); }
    let handle = if width == 0 {
        crate::main_screen::scene_picture(path)?
    } else {
        crate::main_screen::decoded(path, width, crop)?
    };
    cache.insert(key, handle.clone());
    Some(handle)
}

pub fn main_states(lang: Lang) -> Vec<(String, crate::main_screen::Main)> {
    crate::mapper_faces::quiet();
    use crate::main_screen::{Main, Overlay};
    let mut settings = crate::settings::Settings::default();
    settings.lang = lang;
    settings.device = "Dossier device".to_owned();
    let library = mock_library();
    let staged = |chosen: Option<usize>| {
        let mut main = Main::staged(crate::lang::Words::new(lang).in_zone(3 * 3600), settings.clone(), library.clone(), chosen);
        main.now_unix = NOON;
        main.behind_fade = iced::Animation::new(true);
        for entry in &library.entries {
            if let Some(bg) = entry.map.as_ref().and_then(|m| m.background.as_deref()) {
                if let Some(handle) = fixture_image(bg, 176, Some((176, 100))) {
                    main.thumbs.insert(entry.map_hash.clone(), handle);
                }
            }
        }
        for (at, entry) in library.entries.iter().enumerate() {
            let step = at as f64;
            main.ratings.known.insert(entry.replay_hash.clone(), crate::rating::Rating { stars: 4.2 + (step * 0.73) % 3.6, pp: 120.0 + (step * 37.0) % 300.0, max_combo: u32::from(entry.combo) + 260, pp_fc: 146.0 + (step * 41.0) % 320.0, pp_ss: 188.0 + (step * 43.0) % 340.0 });
        }
        if let Some(entry) = chosen.and_then(|c| library.entries.get(c)) {
            if let Some(bg) = entry.map.as_ref().and_then(|m| m.background.as_deref()) {
                if let Some(handle) = fixture_image(bg, 0, None) {
                    main.scenes.insert(entry.map_hash.clone(), handle);
                }
            }
            main.lengths.insert(entry.path.clone(), 231_400);
        }
        main
    };
    let mut worker = staged(Some(0));
    worker.overlay = Overlay::Settings;
    worker.overlay_drawn = Overlay::Settings;
    worker.overlay_fade = iced::Animation::new(true);
    worker.side = crate::settings_screen::Side::Bot;
    worker.prefs_page = crate::settings_screen::Page::All;
    worker.settings.worker_on = true;
    worker.settings.token = "staged".into();
    worker.ffmpeg_version = Some("7.1".to_owned());
    worker.worker_step = Some(crate::worker::Step::Drawing { title: "NaumRedlo — yaseta - Bluenation [Grace]".into(), done: 9_120, of: 19_200, left_seconds: 96.0, fps: 142.0 });
    worker.worker_done = 3;
    worker.worker_back = 1;
    worker.worker_last = Some(crate::worker::Step::Delivered { title: "kotofey — xi - FREEDOM DiVE [Extra]".into() });
    worker.farm = Some(crate::bot::Farm {
        waiting: 2,
        workers: vec![
            crate::bot::FarmWorker { name: "MacBook Pro Наума".into(), state: "rendering".into(), delivered: 3, handed_back: 1, mine: true },
            crate::bot::FarmWorker { name: "ssnowy-pc".into(), state: "ready".into(), delivered: 12, handed_back: 0, mine: false },
            crate::bot::FarmWorker { name: "kotofey studio".into(), state: "resting".into(), delivered: 7, handed_back: 2, mine: false },
        ],
        upcoming: Vec::new(),
    });
    worker.ground_fade = iced::Animation::new(true);
    let mut rendering = staged(Some(0));
    rendering.ffmpeg = Some(PathBuf::from("ffmpeg"));
    rendering.rendering = Some(crate::main_screen::Rendering {
        path: library.entries[0].path.clone(),
        reached: vec![
            crate::render::Step::ReplayRead,
            crate::render::Step::MapOnDisk,
            crate::render::Step::Judged,
            crate::render::Step::Drawing { frames: 4512, of: 7280, left_seconds: 18.0 },
        ],
        out: None,
    });
    rendering.progress_shown = rendering.progress_target().unwrap_or(0.0);
    let mut queued = staged(Some(1));
    queued.ffmpeg = Some(PathBuf::from("ffmpeg"));
    queued.rendering = rendering.rendering.clone();
    queued.progress_shown = rendering.progress_shown;
    queued.menu_open = iced::Animation::new(true);
    queued.menu = Some(crate::main_screen::Tab::Bell);
    queued.queued = [1, 2]
        .into_iter()
        .map(|at| crate::main_screen::Queued {
            path: library.entries[at].path.clone(),
            ask: crate::render::Ask {
                replay: library.entries[at].path.clone(),
                map: PathBuf::from("map.osu"),
                map_hash: library.entries[at].map_hash.clone(),
                ffmpeg: PathBuf::from("ffmpeg"),
                out: PathBuf::from("out.mp4"),
                size: crate::render::SIZE,
                fps: 60,
                crf: 20,
                max_bytes: None,
                skin: None,
                music_level: 1.0,
                duck_music: true,
                hitsound_level: 1.0,
                play: crate::render::Play::default(),
                rivals: Vec::new(),
                rivals_from: None,
                gpu: false,
            },
        })
        .collect();
    let mut fetching = staged(Some(3));
    fetching.fetching = vec![crate::main_screen::Fetching::new(
        1,
        library.entries[3].map_hash.clone(),
        vec![
            crate::maps::Step::Looking,
            crate::maps::Step::Found(crate::maps::Found { from: "osu.direct", set: 2190769, map: 0, artist: "Chocofan".into(), title: "LUCKY CAT".into(), version: String::new() }),
            crate::maps::Step::Downloading { from: "osu.direct", done: 14_890_000, total: Some(22_860_000) },
        ],
    )];
    let mut hovering = staged(Some(0));
    hovering.hover = Some(1);
    hovering.hover_bounds = Some(iced::Rectangle::new(iced::Point::new(40.0 + 116.0 + 22.0, 720.0 - 10.0 - 61.0), iced::Size::new(108.0, 61.0)));
    hovering.lifts.insert(1, iced::Animation::new(true));
    hovering.combos.insert(library.entries[1].path.clone(), Some(1224));
    let mut rendered = staged(Some(0));
    rendered.ffmpeg = Some(PathBuf::from("ffmpeg"));
    rendered.rendering = Some(crate::main_screen::Rendering {
        path: library.entries[0].path.clone(),
        reached: vec![crate::render::Step::Encoded, crate::render::Step::Saved(PathBuf::from("out.mp4"), crate::videos::Probe { length_ms: 120_000, width: 1920, height: 1080, fps: 60.0 })],
        out: Some(PathBuf::from("out.mp4")),
    });
    rendered.announce(
        crate::notices::Mark::Done,
        rendered.words.t("rendered-notice"),
        "NaumRedlo — Dj Grimoire — Astral Quantization [Nattu VN0TH3R]".to_owned(),
        "3:51  84,2 МБ".to_owned(),
        library.entries[0].map_hash.clone(),
        crate::notices::Link::OpenVideo(PathBuf::from("out.mp4")),
    );
    for notice in &mut rendered.notices.notices { notice.at = NOON; }
    for toast in &mut rendered.toasts {
        toast.shown = iced::Animation::new(true);
        toast.born = rendered.now - std::time::Duration::from_secs(2);
    }
    if let Some(bg) = library.entries[0].map.as_ref().and_then(|m| m.background.clone()) {
        if let Some(handle) = fixture_image(&bg, 0, None) {
            rendered.scenes.insert(library.entries[0].map_hash.clone(), handle);
        }
    }
    let mut empty = Main::staged(crate::lang::Words::new(lang).in_zone(3 * 3600), settings.clone(), crate::library::Library::default(), None);
    empty.now_unix = NOON;
    let mut looking = Main::staged(crate::lang::Words::new(lang).in_zone(3 * 3600), settings.clone(), crate::library::Library::default(), None);
    looking.now_unix = NOON;
    looking.looking = Some(crate::scan::Step::Looking { files: 84_120, found: 37, seconds: 12 });
    let mut with_videos = staged(Some(0));
    with_videos.overlay = crate::main_screen::Overlay::Videos;
    with_videos.overlay_drawn = crate::main_screen::Overlay::Videos;
    with_videos.overlay_fade = iced::Animation::new(true);
    with_videos.ground_fade = iced::Animation::new(true);
    let mock_video = |at: usize, made_at: i64, length_ms: i64, size: u64, mods: &[&str]| {
        let entry = &library.entries[at];
        crate::videos::Video {
            path: std::path::PathBuf::from(format!("/renders/{}.mp4", entry.player)),
            replay: entry.path.clone(),
            replay_hash: entry.replay_hash.clone(),
            map_hash: entry.map_hash.clone(),
            player: entry.player.clone(),
            song: entry.song().unwrap_or_default(),
            version: entry.map.as_ref().map(|m| m.version.clone()).unwrap_or_default(),
            mods: mods.iter().map(|m| (*m).to_owned()).collect(),
            length_ms,
            width: 1920,
            height: 1080,
            fps: 60.0,
            size,
            made_at,
            sent_at: None,
            background: None,
            remote: None,
            look: None,
        }
    };
    with_videos.store.videos = vec![
        mock_video(0, NOON - 1800, 231_000, 84_200_000, &["HD", "DT", "HR"]),
        mock_video(1, NOON - 38 * 3600, 134_000, 51_000_000, &["EZ"]),
        mock_video(2, NOON - 39 * 3600, 242_000, 97_700_000, &[]),
    ];
    rendered.store.videos = with_videos.store.videos.clone();
    let mut playing = with_videos.clone();
    playing.open_video = Some(0);
    playing.player = Some(std::rc::Rc::new(std::cell::RefCell::new(crate::player::Player::still(
        std::path::Path::new("/renders/NaumRedlo.mp4"),
        231_000,
        67_000,
    ))));
    playing.cinema = iced::Animation::new(true);
    playing.stage_open = iced::Animation::new(true);
    playing.settings.player_level = 0.8;
    let got = |id: u64, from: (i64, &str), at: usize, mods: &[&str], duration: u32, size: u64, ago: i64, seen: bool| {
        let entry = &library.entries[at];
        crate::inbox::Received {
            id,
            from: Some(crate::inbox::Face { player: from.0, name: from.1.to_owned(), country: "RU".into(), avatar: String::new(), shared: true }),
            player: from.1.to_owned(),
            song: entry.song().unwrap_or_default(),
            version: entry.map.as_ref().map(|m| m.version.clone()).unwrap_or_default(),
            mods: mods.iter().map(|m| (*m).to_owned()).collect(),
            map_hash: entry.map_hash.clone(),
            duration,
            size,
            width: 1920,
            height: 1080,
            thumb: true,
            replay: true,
            storage: "app".to_owned(),
            available: true,
            expires_at: None,
            settings: None,
            sent_at: NOON - ago,
            seen,
        }
    };
    let mut received = with_videos.clone();
    received.settings.token = "staged".to_owned();
    received.settings.linked_as = "@naumredlo".to_owned();
    received.account = Some(crate::bot::Me { telegram_id: 7, name: "Naum Redlo".into(), username: "naumredlo".into(), avatar: false, telegram: true, player: None });
    received.sharing.tab = crate::main_screen::sharing::Tab::Received;
    received.sharing.loaded = true;
    received.sharing.registered = true;
    received.sharing.videos = vec![
        got(3, (2, "kotofey"), 1, &["HD", "HR"], 134, 51_000_000, 1200, false),
        got(2, (3, "ssnowy"), 2, &[], 242, 97_700_000, 26 * 3600, true),
        got(1, (2, "kotofey"), 0, &["DT"], 231, 84_200_000, 4 * 86_400, true),
    ];
    let mut received_open = received.clone();
    received_open.sharing.open = Some(3);
    received_open.sharing.videos[0].seen = true;
    received_open.cinema = iced::Animation::new(true);
    received_open.stage_open = iced::Animation::new(true);
    let mut received_getting = received_open.clone();
    received_getting.sharing.getting = Some(crate::main_screen::sharing::Getting { id: 3, done: 19_400_000, total: 51_000_000, stop: Default::default() });
    let mut share = playing.clone();
    share.settings.token = "staged".to_owned();
    share.settings.linked_as = "@naumredlo".to_owned();
    share.account = Some(crate::bot::Me { telegram_id: 7, name: "Naum Redlo".into(), username: "naumredlo".into(), avatar: false, telegram: true, player: None });
    share.sharing.loaded = true;
    share.sharing.registered = true;
    share.sharing.receivers = Some(vec![
        crate::inbox::Face { player: 2, name: "kotofey".into(), country: "RU".into(), avatar: String::new(), shared: true },
        crate::inbox::Face { player: 3, name: "ssnowy".into(), country: "RU".into(), avatar: String::new(), shared: true },
        crate::inbox::Face { player: 4, name: "Mirrorwave".into(), country: "KZ".into(), avatar: String::new(), shared: false },
    ]);
    share.sharing.picker = Some(crate::main_screen::sharing::Picker { path: std::path::PathBuf::from("/renders/NaumRedlo.mp4"), picked: vec![2], busy: false });
    let mut playing_mini = playing.clone();
    playing_mini.mini_player = true;
    playing_mini.cinema = iced::Animation::new(false);
    playing_mini.stage_open = iced::Animation::new(false);
    let mut playing_wide = playing.clone();
    playing_wide.widened = iced::Animation::new(true);
    let mut menu_guest = staged(Some(0));
    menu_guest.menu_open = iced::Animation::new(true);
    menu_guest.menu = Some(crate::main_screen::Tab::Head);
    let mut menu_feed = staged(Some(0));
    menu_feed.now_unix = NOON;
    menu_feed.settings.token = "staged".to_owned();
    menu_feed.settings.linked_as = "Naum Redlo".to_owned();
    menu_feed.account = Some(crate::bot::Me { telegram_id: 7, name: "Naum Redlo".into(), username: "naumredlo".into(), avatar: false, telegram: true, player: None });
    menu_feed.menu_open = iced::Animation::new(true);
    menu_feed.menu = Some(crate::main_screen::Tab::Bell);
    menu_feed.rendering = Some(crate::main_screen::Rendering {
        path: library.entries[0].path.clone(),
        reached: vec![crate::render::Step::Judged, crate::render::Step::Drawing { frames: 8_400, of: 13_860, left_seconds: 18.0 }],
        out: None,
    });
    menu_feed.progress_shown = menu_feed.progress_target().unwrap_or(0.0);
    for (mark, words, detail, note, at, link) in [
        (crate::notices::Mark::Bad, "Не удалось завершить рендер", "Guest — xi — Blue Zenith", "ffmpeg завершился с кодом 1", 1, crate::notices::Link::RenderAgain(library.entries[1].path.clone())),
        (crate::notices::Mark::Done, "Карта скачана", "xi — Blue Zenith", "[FOUR DIMENSIONS]", 1, crate::notices::Link::None),
        (crate::notices::Mark::Done, "Отправлено в Telegram", "-legusshhka- — xi — FREEDOM DiVE [Extra]", "@naumredlo  97,7 МБ", 2, crate::notices::Link::None),
        (crate::notices::Mark::Plain, "Открыто", "сборка 0.89.4", "", 0, crate::notices::Link::None),
    ]
    .into_iter()
    .rev()
    {
        let hash = if note.is_empty() { String::new() } else { library.entries[at].map_hash.clone() };
        menu_feed.notices.push(mark, words.to_owned(), detail.to_owned(), note.to_owned(), hash, link);
    }
    for (i, notice) in menu_feed.notices.notices.iter_mut().enumerate() {
        notice.at = NOON - 60 * (i as i64 + 1) * 17;
    }
    for entry in &library.entries {
        if let Some(bg) = entry.map.as_ref().and_then(|m| m.background.clone()) {
            if let Some(handle) = fixture_image(&bg, 0, None) {
                menu_feed.scenes.insert(entry.map_hash.clone(), handle);
            }
        }
    }
    const UNTIL: &str = "2026-10-07T12:00:00Z";
    let tier = |offer: &str, name: &str, period: &str, currency: &str, amount: &str| crate::bot::Plan {
        id: format!("{offer}:{currency}:{period}"), offer_id: offer.into(), title: "Subscription naumredlo".into(), name: name.into(), description: String::new(), currency: currency.into(), periodicity: period.into(), amount: amount.into(),
    };
    let held = |state: &str, access: bool, until: Option<&str>, url: Option<&str>| crate::bot::Subscription {
        state: state.to_owned(),
        access,
        plan: tier("b", "Делегат", "MONTHLY", "RUB", "240.0"),
        paid_until: until.map(str::to_owned),
        cancelled_at: None,
        created_at: None,
        payment_url: url.map(str::to_owned),
        carried_seconds: 0,
        change: None,
        badge: None,
    };
    let mut plans = vec![tier("a", "Сторонник", "MONTHLY", "RUB", "90.0"), tier("a", "Сторонник", "MONTHLY", "USD", "5.0")];
    for (offer, name, rub, usd) in [("b", "Делегат", [240.0, 690.0, 1320.0, 2400.0], [7.0, 20.0, 38.0, 70.0]), ("c", "Комиссар", [490.0, 1400.0, 2690.0, 4900.0], [12.0, 34.0, 65.0, 120.0]), ("d", "Советник", [990.0, 2820.0, 5450.0, 9900.0], [24.0, 68.0, 130.0, 240.0]), ("e", "Член Президиума", [1990.0, 5670.0, 10950.0, 19900.0], [48.0, 135.0, 260.0, 480.0])] {
        for (at, period) in crate::billing::PERIODS.iter().enumerate() {
            plans.push(tier(offer, name, period, "RUB", &format!("{:.1}", rub[at])));
            plans.push(tier(offer, name, period, "USD", &format!("{:.1}", usd[at])));
            plans.push(tier(offer, name, period, "EUR", &format!("{:.1}", (usd[at] * 0.92_f64).round())));
        }
    }
    let mut menu_account = menu_feed.clone();
    menu_account.menu_open = iced::Animation::new(true);
    menu_account.menu = Some(crate::main_screen::Tab::Head);
    menu_account.rendering = None;
    menu_account.billing.held = Some(Some(held("active", true, Some(UNTIL), None)));
    if let Some(Some(worn)) = menu_account.billing.held.as_mut() {
        let level = |offer: &str, name: &str, rank: usize| crate::bot::BadgeTier { offer: offer.into(), name: name.into(), rank: Some(rank) };
        worn.badge = Some(crate::bot::Badge { tier: level("b", "Делегат", 1), title: level("b", "Делегат", 1), owned: vec![level("a", "Сторонник", 0), level("b", "Делегат", 1)], stage: 4, served_days: 800, show_badge: true, show_title: true, active: true });
    }
    let mut menu_top = menu_account.clone();
    if let Some(Some(worn)) = menu_top.billing.held.as_mut() {
        worn.plan = tier("e", "Член Президиума", "PERIOD_YEAR", "RUB", "19900.0");
        worn.paid_until = None;
        let level = |offer: &str, name: &str, rank: usize| crate::bot::BadgeTier { offer: offer.into(), name: name.into(), rank: Some(rank) };
        worn.badge = Some(crate::bot::Badge { tier: level("e", "Член Президиума", 4), title: level("e", "Член Президиума", 4), owned: vec![level("e", "Член Президиума", 4)], stage: 2, served_days: 40, show_badge: true, show_title: true, active: true });
    }
    let mut menu_quiet = menu_account.clone();
    menu_quiet.billing.held = Some(None);
    let mut menu_waiting = menu_account.clone();
    menu_waiting.billing.held = Some(Some(held("pending", false, None, Some("https://pay.example/1"))));
    let mut billing_plans = menu_quiet.clone();
    billing_plans.menu = None;
    billing_plans.menu_open = iced::Animation::new(false);
    billing_plans.billing.plans = Some(plans);
    billing_plans.billing.currency = "RUB".into();
    billing_plans.billing.period = "PERIOD_YEAR".into();
    billing_plans.billing.tier = Some("c".into());
    billing_plans.billing.email = "naum@example.org".into();
    billing_plans.billing.shown = true;
    billing_plans.billing.fade = iced::Animation::new(true);
    let mut billing_waiting = billing_plans.clone();
    billing_waiting.billing.held = Some(Some(held("pending", false, None, Some("https://pay.example/1"))));
    let mut billing_active = billing_plans.clone();
    billing_active.billing.held = Some(Some(held("active", true, Some(UNTIL), None)));
    if let Some(Some(held)) = billing_active.billing.held.as_mut() {
        let tier = |offer: &str, name: &str, rank: usize| crate::bot::BadgeTier { offer: offer.into(), name: name.into(), rank: Some(rank) };
        held.badge = Some(crate::bot::Badge { tier: tier("b", "Делегат", 1), title: tier("b", "Делегат", 1), owned: vec![tier("a", "Сторонник", 0), tier("b", "Делегат", 1)], stage: 3, served_days: 400, show_badge: true, show_title: true, active: true });
    }
    let mut billing_change = billing_active.clone();
    billing_change.billing.changing = true;
    billing_change.billing.tier = Some("c".to_owned());
    let mut billing_changing = billing_active.clone();
    if let Some(Some(old)) = billing_changing.billing.held.as_mut() {
        let mut coming = held("pending", false, None, Some("https://app.lava.top/checkout"));
        coming.plan = tier("c", "Комиссар", "MONTHLY", "RUB", "490.0");
        old.change = Some(Box::new(coming));
    }
    let mut billing_top = billing_plans.clone();
    billing_top.billing.held = menu_top.billing.held.clone();
    let mut billing_cancelled = billing_plans.clone();
    billing_cancelled.billing.held = Some(Some(held("cancelled", true, Some(UNTIL), None)));
    let mut billing_failed = billing_plans.clone();
    billing_failed.billing.period = "MONTHLY".into();
    billing_failed.billing.held = Some(Some(held("failed", false, Some("2026-09-01T12:00:00Z"), None)));
    let mut billing_guest = staged(Some(0));
    billing_guest.billing.shown = true;
    billing_guest.billing.fade = iced::Animation::new(true);
    let mut failing = menu_feed.clone();
    failing.menu = None;
    failing.menu_open = iced::Animation::new(false);
    failing.error_shown = failing.notices.notices.iter().find(|n| n.mark == crate::notices::Mark::Bad).map(|n| n.id);
    failing.error_fade = iced::Animation::new(true);
    let mut prefs_app = staged(Some(0));
    prefs_app.prefs_page = crate::settings_screen::Page::All;
    prefs_app.now_unix = NOON;
    prefs_app.overlay = crate::main_screen::Overlay::Settings;
    prefs_app.overlay_drawn = crate::main_screen::Overlay::Settings;
    prefs_app.overlay_fade = iced::Animation::new(true);
    prefs_app.ground_fade = iced::Animation::new(true);
    prefs_app.ffmpeg_version = Some("7.1".to_owned());
    prefs_app.update = crate::updates::State::Latest { at: NOON };
    prefs_app.sizes = (596_000_000, 1_180_000_000, 146_800_000);
    prefs_app.storage = crate::settings_screen::Storage { app: 48_200_000, data: 2_140_000_000, videos: 596_000_000, skins: 277_000_000, maps: 1_180_000_000, cache: 14_600_000 };
    prefs_app.store.videos = with_videos.store.videos.clone();
    prefs_app.marks_now = std::collections::HashMap::new();
    let mut prefs_bot = prefs_app.clone();
    prefs_bot.side = crate::settings_screen::Side::Bot;
    prefs_bot.settings.token = "staged".to_owned();
    prefs_bot.settings.linked_as = "@naumredlo".to_owned();
    prefs_bot.account = Some(crate::bot::Me { telegram_id: 7, name: "Naum Redlo".into(), username: "naumredlo".into(), avatar: false, telegram: true, player: None });
    prefs_app.skins = vec![std::path::PathBuf::from("/skins/- # Seoul v11"), std::path::PathBuf::from("/skins/rafis 2019")];
    prefs_bot.chats = vec![
        crate::bot::Chat { id: 7, title: "Личный чат".into(), private: true, photo: false },
        crate::bot::Chat { id: -100, title: "osu! RU  lounge".into(), private: false, photo: false },
        crate::bot::Chat { id: -101, title: "1984 crew".into(), private: false, photo: false },
    ];
    prefs_bot.now_unix = NOON;
    prefs_bot.sharing.loaded = true;
    prefs_bot.sharing.registered = true;
    prefs_bot.sharing.replays = Some(crate::mixed::State { on: true, name: "NaumRedlo".into(), count: 128, most: 300 });
    let mut prefs_osu = prefs_bot.clone();
    prefs_osu.account = Some(crate::bot::Me { telegram_id: 0, name: "NaumRedlo".into(), username: String::new(), avatar: false, telegram: false, player: Some(1) });
    prefs_osu.settings.linked_as = "NaumRedlo".to_owned();
    prefs_osu.chats = Vec::new();
    prefs_osu.pin = None;
    let mut linking = prefs_osu.clone();
    linking.pairing = crate::main_screen::Pairing::Linking { code: "K7QN-M4XZ".into(), link: "https://t.me/bot?start=pair-K7QNM4XZ".into() };
    linking.qr = crate::first_run::qr_for("https://t.me/bot?start=pair-K7QNM4XZ");
    let mut prefs_witness = prefs_app.clone();
    prefs_witness.settings.tiles_app = vec!["witness".to_owned()];
    prefs_witness.settings.witness_on = true;
    prefs_witness.settings.witness_keep = true;
    prefs_witness.settings.witness_overlay = true;
    prefs_witness.witness = crate::witness::Seen {
        status: crate::witness::Status::Playing,
        state: Some(crate::witness::State { mode: "Play".into(), artist: "xi".into(), title: "FREEDOM DiVE".into(), version: "FOUR DIMENSIONS".into(), ..crate::witness::State::default() }),
        playing: Some(crate::witness::Progress { frames: 3886, score: 92_242, ..crate::witness::Progress::default() }),
        kept: 5,
        written: 3,
        told: 2,
        pending: 0,
        untold: false,
        build: "b20260924cuttingedge".to_owned(),
        player: "NaumRedlo".to_owned(),
        history_told: 0,
        history_failed: false,
        overlay: true,
        screen: None,
    };
    let mut witness_ask = prefs_app.clone();
    witness_ask.settings.tiles_app = vec!["witness".to_owned()];
    witness_ask.witness_asking = true;
    let mut prefs_shared = prefs_app.clone();
    prefs_shared.settings.tiles_app = vec!["sources".to_owned()];
    prefs_shared.settings.sources.push(Source { replay_count: 37, ..crate::sources::shared(true) });
    prefs_bot.link_shown = Some(crate::bot::Link { answered: Some(NOON - 120), refused: Some((NOON - 3_600, crate::bot::Refused::Network(String::new()))), retries: 2, asked: 41 });
    let mut prefs_device = prefs_bot.clone();
    prefs_device.settings.tiles_bot = vec!["this-device".to_owned()];
    prefs_device.settings.device = "дрейк старший".to_owned();
    prefs_device.link_shown = Some(crate::bot::Link { answered: Some(NOON - 120), refused: Some((NOON - 960, crate::bot::Refused::Said("502".to_owned()))), retries: 15, asked: 41 });
    prefs_bot.pin = Some(crate::community::wire::Pin { chat: Some(-100), since: Some(NOON - 5 * DAY), free_at: Some(NOON + 25 * DAY), error: String::new() });
    let community = |section: crate::community_screen::Section, person: Option<usize>| {
        let mut main = staged(Some(0));
        main.now_unix = NOON;
        main.overlay = Overlay::Community;
        main.overlay_drawn = Overlay::Community;
        main.overlay_fade = iced::Animation::new(true);
        main.ground_fade = iced::Animation::new(true);
        main.community = Some(main.staged_community());
        main.news = sample_news();
        main.community_section = section;
        main.community_person = person;
        main.person_fade = iced::Animation::new(person.is_some());
        main
    };
    let scored = |picks: bool| {
        use crate::community::wire;
        let mut main = community(crate::community_screen::Section::Feed, None);
        let staged = main.community.as_ref().and_then(|catalog| {
            let play = catalog.live.iter().filter(|play| play.passed && catalog.people.get(play.who).is_some_and(|person| !person.you)).max_by(|a, b| a.pp.total_cmp(&b.pp))?;
            let mut scored = crate::community_screen::Scored::of(catalog, play.who, &play.more, true)?;
            scored.map.beatmap = Some(1);
            scored.map.set = Some(1);
            scored.map.stars = Some(5.84);
            let others = [(0usize, 412.6f32, 98.34f32, 1_204u32, "S", &["HD"][..], 34i64), (2, 611.0, 99.21, 1_480, "SS", &["HD", "HR"][..], 18), (3, 402.2, 97.1, 1_101, "A", &[][..], 29), (4, 356.9, 95.12, 902, "A", &["DT"][..], 55)];
            let mut rows: Vec<wire::BoardRow> = others
                .into_iter()
                .filter(|(who, ..)| *who != play.who)
                .enumerate()
                .filter_map(|(at, (who, pp, accuracy, combo, grade, mods, days))| {
                    let person = catalog.people.get(who)?;
                    Some(wire::BoardRow {
                        who: person.id,
                        name: person.name.clone(),
                        country: person.country.clone(),
                        you: person.you,
                        play: wire::Play { id: Some(100 + at as u64), pp, accuracy, combo: Some(combo), grade: grade.to_owned(), mods: mods.iter().map(|m| (*m).to_owned()).collect(), score: (pp * 2_000.0) as u64, at: Some(NOON - days * 86_400), counts: vec![Some(1_000 - at as u32 * 40), Some(20 + at as u32 * 6), Some(at as u32), Some(at as u32)], ..wire::Play::default() },
                        ..wire::BoardRow::default()
                    })
                })
                .collect();
            rows.push(wire::BoardRow {
                who: scored.who,
                name: scored.name.clone(),
                country: catalog.people[play.who].country.clone(),
                play: wire::Play { id: play.more.id, pp: play.pp, accuracy: play.accuracy, combo: play.more.combo, grade: play.grade.clone(), mods: play.mods.clone(), score: play.more.score, at: Some(play.at), ..wire::Play::default() },
                ..wire::BoardRow::default()
            });
            rows.sort_by(|a, b| b.play.pp.total_cmp(&a.play.pp));
            for (at, row) in rows.iter_mut().enumerate() {
                row.place = at as u32 + 1;
            }
            let about = wire::MapAbout { map: wire::Map { creator: "Mapper".into(), ..wire::Map::default() }, creator_id: Some(2), bpm: Some(172.0), length: Some(192), max_combo: Some(1_480), status: "ranked".into() };
            Some((scored, wire::MapBoard { beatmap: 1, metric: "pp".into(), map: Some(about), plays: 23, players: 5, rows, ..wire::MapBoard::default() }))
        });
        if let Some((scored, board)) = staged {
            let scored_who = scored.who;
            if let Some((cover, picture)) = scored.map.sharp_cover().zip(fixture_image(&Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("docs").join("mockups").join("main").join("bg-nevermind.jpg"), 1280, None)) {
                main.news_pictures.insert(crate::community_screen::wide(&cover), picture);
            }
            if let Some(face) = board.mapper_face().zip(std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("docs").join("mockups").join("main").join("bg-nevermind.jpg")).ok().and_then(|bytes| crate::main_screen::covered_bytes(&bytes, 128, 128))) {
                main.news_pictures.insert(face.0, face.1);
            }
            main.map_boards.insert(1, board);
            main.community_reading = Some(crate::community_screen::Reading::Score(scored));
            main.read_fade = iced::Animation::new(true);
            main.score_pick = picks.then(|| main.map_boards.get(&1).and_then(|board| board.rows.iter().find(|row| row.who != scored_who).map(|row| row.who))).flatten();
        }
        main
    };
    let titled = |code: &str, picked: &str| {
        let mut main = community(crate::community_screen::Section::Titles, None);
        let who = main.community.as_ref().and_then(|catalog| catalog.people.iter().find(|person| person.name == picked).map(|person| person.id));
        if let Some(catalog) = main.community.as_mut() {
            for (at, person) in catalog.people.iter_mut().enumerate() {
                if person.titles.iter().any(|held| held == code) {
                    person.title_dates.insert(code.to_owned(), NOON - (20 + 31 * at as i64) * 86_400);
                }
            }
        }
        main.community_reading = Some(crate::community_screen::Reading::Title { code: code.to_owned(), who });
        main.read_fade = iced::Animation::new(true);
        main
    };
    let mut signing = staged(Some(0));
    signing.pairing = crate::main_screen::Pairing::Waiting { code: "K7QN-M4XZ".into() };
    let mut idle = staged(Some(0));
    idle.resting = iced::Animation::new(true);
    let mut notifications = staged(Some(0));
    notifications.now_unix = NOON;
    for (mark, heading, detail, note, link) in [
        (crate::notices::Mark::Done, notifications.words.t("rendered-notice"), "NaumRedlo — Dj Grimoire — Astral Quantization [Nattu VN0TH3R]", "3:51  84,2 МБ", crate::notices::Link::OpenVideo(PathBuf::from("out.mp4"))),
        (crate::notices::Mark::Plain, notifications.words.t("whats-new"), &format!("Dossier {SHOWN_BUILD}"), "", crate::notices::Link::Page("https://example.com/changes".into())),
        (crate::notices::Mark::Bad, notifications.words.t("render-failed"), "A very long map name with several words that should wrap naturally inside the notification without covering its actions or closing button", "ffmpeg exited with code 1", crate::notices::Link::RenderAgain(library.entries[0].path.clone())),
    ] {
        notifications.announce(mark, heading, detail.into(), note.into(), String::new(), link);
    }
    for notice in &mut notifications.notices.notices { notice.at = NOON; }
    for toast in &mut notifications.toasts {
        toast.shown = iced::Animation::new(true);
        toast.born = notifications.now - std::time::Duration::from_secs(2);
    }
    let mut mania = staged(Some(0));
    if let Some(shelf) = mania.library.as_mut() {
        let entry = &mut shelf.entries[0];
        let hits = dossier_replay::HitCounts { count_geki: 1412, count_300: 391, count_katu: 64, count_100: 18, count_50: 5, count_miss: 3 };
        entry.mods = Vec::new();
        entry.counts = [hits.count_300, hits.count_100, hits.count_50, hits.count_miss];
        entry.mania = Some(crate::library::ManiaHits { max: hits.count_geki, good: hits.count_katu });
        entry.accuracy = crate::library::mania_accuracy(hits);
        entry.grade = crate::library::Grade::of_mania(entry.accuracy, false);
        entry.combo = 1208;
        entry.outcome = crate::library::Outcome::Misses(3);
        mania.ratings.known.insert(entry.replay_hash.clone(), crate::rating::Rating { stars: 4.36, pp: 318.0, max_combo: 2306, pp_fc: 329.0, pp_ss: 371.0 });
    }
    let mut states: Vec<(String, Main)> = Vec::new();
    frames![states;
        ("main-rest".to_owned(), staged(Some(0))),
        ("main-rest-free".to_owned(), {
            let mut main = staged(Some(0));
            main.behind_fade = iced::Animation::new(false);
            main
        }),
        ("main-mania".to_owned(), mania),
        ("main-idle".to_owned(), idle),
        ("main-notifications".to_owned(), notifications),
        ("main-menu-guest".to_owned(), menu_guest),
        ("main-menu-account".to_owned(), menu_account),
        ("main-menu-top".to_owned(), menu_top),
        ("main-menu-quiet".to_owned(), menu_quiet),
        ("main-menu-waiting".to_owned(), menu_waiting),
        ("main-menu-feed".to_owned(), menu_feed),
        ("main-billing-plans".to_owned(), billing_plans),
        ("main-billing-failed".to_owned(), billing_failed),
        ("main-billing-waiting".to_owned(), billing_waiting),
        ("main-billing-active".to_owned(), billing_active),
        ("main-billing-top".to_owned(), billing_top),
        ("main-billing-change".to_owned(), billing_change),
        ("main-billing-changing".to_owned(), billing_changing),
        ("main-billing-cancelled".to_owned(), billing_cancelled),
        ("main-billing-guest".to_owned(), billing_guest),
        ("main-signing".to_owned(), signing),
        ("main-prefs".to_owned(), prefs_app),
        ("main-prefs-bot".to_owned(), prefs_bot),
        ("main-prefs-device".to_owned(), prefs_device),
        ("main-prefs-shared".to_owned(), prefs_shared),
        ("main-prefs-witness-full".to_owned(), {
            let mut full = prefs_witness.clone();
            full.settings.tiles_app = vec!["overlay".to_owned()];
            full.witness.screen = Some("full".to_owned());
            full
        }),
        ("main-prefs-overlay".to_owned(), {
            let mut tuned = prefs_witness.clone();
            tuned.settings.tiles_app = vec!["overlay".to_owned()];
            tuned.settings.overlay_scale = 115;
            tuned.settings.overlay_pp = false;
            tuned
        }),
        ("main-prefs-witness".to_owned(), prefs_witness),
        ("main-prefs-witness-ask".to_owned(), witness_ask),
        ("main-prefs-bot-osu".to_owned(), prefs_osu),
        ("main-linking".to_owned(), linking),
        ("main-failure".to_owned(), failing),
        ("main-videos".to_owned(), with_videos),
        ("main-videos-received".to_owned(), received),
        ("main-videos-received-open".to_owned(), received_open),
        ("main-videos-received-getting".to_owned(), received_getting),
        ("main-videos-share".to_owned(), share),
        ("main-player".to_owned(), playing),
        ("main-player-mini".to_owned(), playing_mini),
        ("main-player-wide".to_owned(), playing_wide),
        ("main-nomap".to_owned(), staged(Some(3))),
        ("main-worker".to_owned(), worker),
        ("main-rendering".to_owned(), rendering),
        ("main-queued".to_owned(), queued),
        ("main-rendered".to_owned(), rendered),
        ("main-hover".to_owned(), hovering.clone()),
        ("main-focus".to_owned(), {
            let mut lit = hovering.clone();
            lit.hover = None;
            lit.hover_since = None;
            let heads: Vec<usize> = lit.laid().rows.iter().filter_map(|row| match row { crate::carousel::Row::Head { first, open: false, .. } => Some(*first), _ => None }).collect();
            lit.focus = heads.get(1).map(|first| crate::main_screen::select::Focus::Head(*first));
            lit
        }),
        ("main-select-menu".to_owned(), {
            let mut opened = hovering.clone();
            opened.filters_open = true;
            opened
        }),
        ("main-select-flat".to_owned(), {
            let mut flat = hovering.clone();
            flat.group = crate::carousel::Group::Flat;
            flat
        }),
        ("main-select-players".to_owned(), {
            let mut players = hovering.clone();
            players.group = crate::carousel::Group::Players;
            players
        }),
        ("main-select-picked".to_owned(), {
            let mut picked = hovering.clone();
            picked.hover = None;
            picked.hover_since = None;
            picked.group = crate::carousel::Group::Flat;
            let shown: Vec<usize> = picked.laid().rows.iter().filter_map(|row| match row { crate::carousel::Row::Replay { at, .. } => Some(*at), _ => None }).collect();
            picked.picked.extend(shown.iter().skip(1).take(2).copied());
            picked
        }),
        ("main-remove-ask".to_owned(), {
            let mut asking = hovering.clone();
            asking.hover = None;
            asking.hover_since = None;
            asking.removal = Some(crate::removal::Plan { files: vec!["/r/a.osr".into(), "/r/b.osr".into(), "/r/c.osr".into()], bytes: 3 * 172_000, local: 1, stored: 2 });
            asking
        }),
        ("main-remove-stayed".to_owned(), {
            let mut stayed = hovering.clone();
            stayed.hover = None;
            stayed.hover_since = None;
            stayed.removal_left = Some(crate::removal::Done { removed: Vec::new(), stayed: vec![("/r/Naum - xi - FREEDOM DiVE [FOUR DIMENSIONS] (2026-11-08).osr".into(), "The process cannot access the file because it is being used by another process. (os error 32)".to_owned())] });
            stayed
        }),
        ("main-select-empty".to_owned(), {
            let mut nothing = hovering.clone();
            nothing.filters_open = true;
            nothing.filter.witness = true;
            nothing
        }),
        ("main-shared".to_owned(), {
            let mut shared = hovering;
            if let Some(library) = shared.library.as_mut() {
                for entry in library.entries.iter_mut().take(2) {
                    let name = entry.path.file_name().map(std::path::PathBuf::from).unwrap_or_default();
                    entry.path = crate::sources::shared_root().join(name);
                }
            }
            let face = "avatar://staged".to_owned();
            let picture = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("docs").join("mockups").join("main").join("bg-nevermind.jpg");
            if let Some(handle) = std::fs::read(&picture).ok().and_then(|bytes| crate::main_screen::covered_bytes(&bytes, 128, 128)) {
                shared.news_pictures.insert(face.clone(), handle);
            }
            let sharing = shared.entries().first().map(|entry| entry.player.to_lowercase());
            shared.community = Some(shared.staged_community());
            if let Some(catalog) = shared.community.as_mut() {
                for person in catalog.people.iter_mut().filter(|person| Some(person.name.to_lowercase()) == sharing) {
                    person.avatar = face.clone();
                }
            }
            shared
        }),
        ("main-fetching".to_owned(), {
            for job in &mut fetching.fetching {
                job.shown = job.target().unwrap_or(0.0);
            }
            fetching
        }),
        ("main-empty".to_owned(), empty),
        ("main-looking".to_owned(), looking),
    ];
    states.extend(community_states(&community, &scored, &titled));
    states.extend(feed_states(&community));
    states.extend(duel_states(&community, &staged));
    states.extend(desk_states(&community));
    if std::env::var_os("DOSSIER_MOTION_FRAMES").is_some() {
        states.extend(motion_states(&community));
    }
    states
}

fn community_states(
    community: &dyn Fn(crate::community_screen::Section, Option<usize>) -> crate::main_screen::Main,
    scored: &dyn Fn(bool) -> crate::main_screen::Main,
    titled: &dyn Fn(&str, &str) -> crate::main_screen::Main,
) -> Vec<(String, crate::main_screen::Main)> {
    let mut states: Vec<(String, crate::main_screen::Main)> = Vec::new();
    frames![states;
        ("main-community-feed".to_owned(), community(crate::community_screen::Section::Feed, None)),
        ("main-community-feed-cover".to_owned(), {
            let mut main = community(crate::community_screen::Section::Feed, None);
            let cover = "cover://staged".to_owned();
            let picture = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("docs").join("mockups").join("main").join("bg-freedom.jpg");
            if let Ok(bytes) = std::fs::read(&picture) {
                if let (Some(handle), Some(frost)) = (crate::main_screen::fitted_bytes(&bytes, crate::community::COVER), crate::community_screen::Frost::of(&bytes)) {
                    main.news_pictures.insert(cover.clone(), handle);
                    main.news_frosts.insert(cover.clone(), frost);
                }
            }
            if let Some(catalog) = main.community.as_mut() {
                if let Some(me) = catalog.me.as_mut() {
                    me.person.cover = cover.clone();
                }
                for person in catalog.people.iter_mut().filter(|person| person.you) {
                    person.cover = cover.clone();
                }
            }
            main
        }),
        ("main-community-people".to_owned(), community(crate::community_screen::Section::People, None)),
        ("main-community-people-covers".to_owned(), {
            let mut main = community(crate::community_screen::Section::People, None);
            let cover = "cover://staged".to_owned();
            if let Some(handle) = fixture_image(&Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("docs").join("mockups").join("main").join("bg-freedom.jpg"), 720, None) {
                main.news_pictures.insert(cover.clone(), handle);
            }
            if let Some(catalog) = main.community.as_mut() {
                for person in catalog.people.iter_mut() {
                    person.cover = cover.clone();
                }
                for (at, person) in catalog.people.iter_mut().enumerate() {
                    person.online = at % 2 == 0;
                }
            }
            main.people_order = crate::community_screen::PeopleOrder::Name;
            main
        }),
        ("main-community-people-worn".to_owned(), {
            let mut main = community(crate::community_screen::Section::People, None);
            if let Some(catalog) = main.community.as_mut() {
                for (at, person) in catalog.people.iter_mut().enumerate().take(3) {
                    person.player = Some(at as i64 + 1);
                }
            }
            main.worn.insert(1, crate::bot::Worn { rank: Some(3), name_rank: Some(3), stage: 4, title: Some(crate::bot::BadgeTier { offer: "d".into(), name: "Советник".into(), rank: Some(3) }), title_tint: Some(3), title_stage: 4 });
            main.worn.insert(2, crate::bot::Worn { rank: Some(1), name_rank: Some(1), stage: 2, title: None, title_tint: Some(1), title_stage: 2 });
            main.worn.insert(3, crate::bot::Worn { rank: None, stage: 1, title: Some(crate::bot::BadgeTier { offer: "a".into(), name: "Сторонник".into(), rank: Some(0) }), ..Default::default() });
            main
        }),
        ("main-community-sidebar".to_owned(), {
            let mut main = community(crate::community_screen::Section::Feed, None);
            main.side_open = iced::Animation::new(true);
            main
        }),
        ("main-community-compare".to_owned(), {
            let mut main = community(crate::community_screen::Section::Compare, None);
            main.pool_players();
            let pick = |name: &str| main.compare_pool.iter().find(|person| person.name == name).map(|person| person.id);
            main.compare = main.compare_pool.iter().filter(|person| person.you).map(|person| person.id).chain(pick("kotofey")).chain(pick("Mirrorwave")).collect();
            main
        }),
        ("main-community-everyone".to_owned(), {
            let mut main = community(crate::community_screen::Section::People, None);
            main.settings.people_everyone = true;
            if let Some(catalog) = main.community.as_mut() {
                let outsiders: Vec<crate::community::Person> = [("Mirrorwave", "KZ", 11_215, 5_127), ("ssnowy", "BY", 8_402, 18_966)]
                    .into_iter()
                    .enumerate()
                    .map(|(at, (name, country, pp, rank))| crate::community::Person {
                        id: 900 + at as i64,
                        player: Some(90 + at as i64),
                        name: name.to_owned(),
                        country: country.to_owned(),
                        pp,
                        rank,
                        accuracy: 97.4,
                        plays: 31_000,
                        hours: 1_100,
                        outside: true,
                        ..crate::community::Person::default()
                    })
                    .collect();
                catalog.people.retain(|person| person.name != "Mirrorwave" && person.name != "ssnowy");
                catalog.people.extend(outsiders);
            }
            main
        }),
        ("main-community-person".to_owned(), community(crate::community_screen::Section::People, Some(1))),
        ("main-community-boards".to_owned(), community(crate::community_screen::Section::Boards, None)),
        ("main-community-adaptive".to_owned(), {
            let mut main = community(crate::community_screen::Section::Boards, None);
            main.community_standing = crate::community_screen::Standing::Adaptive;
            main
        }),
        ("main-community-titles".to_owned(), community(crate::community_screen::Section::Titles, None)),
        ("main-community-profile".to_owned(), community(crate::community_screen::Section::Profile, None)),
        ("main-community-profile-cover".to_owned(), {
            let mut main = community(crate::community_screen::Section::Profile, None);
            let cover = "cover://staged".to_owned();
            if let Some(handle) = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("docs").join("mockups").join("main").join("bg-freedom.jpg")).ok().and_then(|bytes| crate::main_screen::fitted_bytes(&bytes, crate::community::COVER)) {
                main.news_pictures.insert(cover.clone(), handle);
            }
            if let Some(me) = main.community.as_mut().and_then(|catalog| catalog.me.as_mut()) {
                me.person.cover = cover.clone();
            }
            if let Some(you) = main.community.as_mut().and_then(|catalog| catalog.people.iter_mut().find(|person| person.you)) {
                you.cover = cover;
            }
            main.own_cover_fade = iced::Animation::new(true);
            main
        }),
        ("main-community-reading".to_owned(), {
            let mut main = community(crate::community_screen::Section::Feed, None);
            main.community_reading = main.news.stories.first().cloned().map(crate::community_screen::Reading::Story);
            main.read_fade = iced::Animation::new(true);
            main
        }),
        ("main-community-score".to_owned(), scored(false)),
        ("main-community-score-picked".to_owned(), scored(true)),
        ("main-community-score-witnessed".to_owned(), {
            let mut main = scored(false);
            if let Some(crate::community_screen::Reading::Score(scored)) = main.community_reading.as_mut() {
                scored.play = crate::community::Play { pp: 0.0, pp_if: Some(scored.play.pp), id: None, witnessed: true, ..scored.play.clone() };
            }
            main
        }),
        ("main-community-title".to_owned(), titled("ss_100", "ssnowy")),
        ("main-community-title-unheld".to_owned(), titled("combo_1984", "NaumRedlo")),
        ("main-community-title-earned".to_owned(), titled("combo_2000", "Mirrorwave")),
        ("main-community-clip".to_owned(), {
            let mut main = community(crate::community_screen::Section::Feed, None);
            main.clip = Some(crate::main_screen::Clip {
                path: std::path::PathBuf::from("/clips/osunewsru.mp4"),
                link: "https://t.me/osunewsru/4242".into(),
                from: "осу!новостник".into(),
                said: "kotofey поставил первое HDDT FC на карте из пула мирового кубка".into(),
                thumb: None,
            });
            main.player = Some(std::rc::Rc::new(std::cell::RefCell::new(crate::player::Player::still(std::path::Path::new("/clips/osunewsru.mp4"), 42_000, 12_000))));
            main.cinema = iced::Animation::new(true);
            main.stage_open = iced::Animation::new(true);
            main
        }),
        ("main-community-clip-mini".to_owned(), {
            let mut main = community(crate::community_screen::Section::Feed, None);
            main.clip = Some(crate::main_screen::Clip {
                path: std::path::PathBuf::from("/clips/osunewsru.mp4"),
                link: "https://t.me/osunewsru/4242".into(),
                from: "осу!новостник".into(),
                said: "kotofey поставил первое HDDT FC на карте из пула мирового кубка".into(),
                thumb: None,
            });
            main.player = Some(std::rc::Rc::new(std::cell::RefCell::new(crate::player::Player::still(std::path::Path::new("/clips/osunewsru.mp4"), 42_000, 12_000))));
            main.mini_player = true;
            main
        }),
    ];
    states
}

fn motion_states(community: &dyn Fn(crate::community_screen::Section, Option<usize>) -> crate::main_screen::Main) -> Vec<(String, crate::main_screen::Main)> {
    use crate::duels_screen::{Moments, Phase};
    let ago = |seconds: f32| Some(std::time::Instant::now() - std::time::Duration::from_secs_f32(seconds));
    let seconds: f32 = std::env::var("DOSSIER_MOTION_AT").ok().and_then(|said| said.parse().ok()).unwrap_or(1.2);
    let staged = |state: &str, moments: Moments| {
        let mut main = community(crate::community_screen::Section::Duels, None);
        main.duels = Box::new(staged_duels(false));
        let mut duel = staged_duel(state);
        let mut players = std::collections::BTreeMap::new();
        players.insert("1".to_owned(), crate::duels::Record { rating: Some(1612), rd: Some(168), won: 14, lost: 9, cover: Some("staged:banner-a".into()) });
        players.insert("3".to_owned(), crate::duels::Record { rating: Some(1598), rd: Some(141), won: 22, lost: 17, cover: None });
        let between = [("1".to_owned(), 2), ("3".to_owned(), 1)].into_iter().collect();
        duel.meeting = Some(crate::duels::Meeting { players, between });
        let id = duel.id.clone();
        main.duels.duel = Some(duel);
        main.duels.moments = Moments { duel: Some(id), ..moments };
        main
    };
    let mut states: Vec<(String, crate::main_screen::Main)> = Vec::new();
    frames![states;
        ("motion-meet".to_owned(), staged("WAITING_PLAYERS", Moments { phase: Some(Phase::Room), phase_at: ago(seconds), met_at: ago(seconds), ..Moments::default() })),
        ("motion-reveal".to_owned(), staged("PREPARING", Moments { phase: Some(Phase::Reveal), from: Some(Phase::Room), phase_at: ago(seconds), ..Moments::default() })),
        ("motion-choose".to_owned(), staged("DRAFTING", Moments { phase: Some(Phase::Draft), turns: 3, sent: Some("NM1".to_owned()), sent_at: ago(seconds), ..Moments::default() })),
        ("motion-turn".to_owned(), staged("DRAFTING", Moments { phase: Some(Phase::Draft), turns: 3, turn_at: ago(seconds), ..Moments::default() })),
        ("motion-round".to_owned(), staged("WAITING_READY", Moments { phase: Some(Phase::Ready), from: Some(Phase::Draft), phase_at: ago(seconds), ..Moments::default() })),
        ("motion-result".to_owned(), staged("COMPLETED", Moments { phase: Some(Phase::Result), from: Some(Phase::Playing), phase_at: ago(seconds), ..Moments::default() })),
    ];
    states
}

fn desk_states(community: &dyn Fn(crate::community_screen::Section, Option<usize>) -> crate::main_screen::Main) -> Vec<(String, crate::main_screen::Main)> {
    use crate::desk_screen::Tab;
    let tabbed = |tab: Tab| {
        let mut main = community(crate::community_screen::Section::Balance, None);
        main.duels = Box::new(staged_duels(false));
        main.duels.roles = vec!["OWNER".into()];
        main.desk = Box::new(staged_desk());
        main.desk.tab = tab;
        main.desk.supporter = true;
        main
    };
    let mut states: Vec<(String, crate::main_screen::Main)> = Vec::new();
    frames![states;
        ("main-community-balance".to_owned(), {
            let mut main = tabbed(Tab::Queue);
            main.desk.reason = "Альтернейт есть, но стримов больше".into();
            main
        }),
        ("main-community-balance-dt".to_owned(), {
            let mut main = tabbed(Tab::Queue);
            if let Some(task) = main.desk.desk.tasks.iter_mut().find(|task| task.slot.as_deref() == Some("DT2")) {
                task.map.mods = vec!["DT".into()];
                task.map.plain_stars = task.map.stars;
                task.map.stars = task.map.stars.map(|stars| stars + 1.4);
                task.map.settings.insert("ar".into(), 10.3);
                task.map.length = Some(144.0);
                main.desk.picked = Some(task.map.beatmap_id);
            }
            main
        }),
        ("main-community-balance-move".to_owned(), {
            let mut main = tabbed(Tab::Queue);
            main.desk.moving = true;
            main.desk.reason = "Тут альтернейт, а не техникал".into();
            main
        }),
        ("main-community-balance-label".to_owned(), tabbed(Tab::Label)),
        ("main-community-balance-empty-batches".to_owned(), {
            let mut main = tabbed(Tab::Label);
            main.desk.desk.cells.retain(|cell| cell.corpus != "own-v1");
            main
        }),
        ("main-community-balance-relabel".to_owned(), {
            let mut main = tabbed(Tab::Label);
            let cell = main.desk.desk.cells.iter().find(|cell| cell.corpus == "own-v1" && cell.maps.iter().any(|map| map.verified)).unwrap().clone();
            let map = cell.maps.iter().find(|map| map.verified).unwrap().beatmap_id;
            main.desk.revisiting = Some((cell, map));
            main
        }),
        ("main-community-balance-workers".to_owned(), {
            let mut main = tabbed(Tab::Queue);
            main.desk.presence = vec![
                crate::desk::Presence { player: 1, name: "NaumRedlo".into(), section: "queue".into(), mine: true, ..Default::default() },
                crate::desk::Presence { player: 2, name: "StarlightAlmi".into(), section: "label".into(), beatmap: Some(5687673), ..Default::default() },
                crate::desk::Presence { player: 3, name: "Lopuhh".into(), section: "queue".into(), beatmap: Some(5687673), ..Default::default() },
            ];
            main
        }),
        ("main-community-balance-tournament".to_owned(), {
            let mut main = tabbed(Tab::Label);
            main.desk.adding = true;
            main.desk.name = "Russian Cup 2024".into();
            main.desk.year_text = "2024".into();
            main.desk.pool = crate::desk_screen::Pool::with_text("NM1 https://osu.ppy.sh/b/1222416\nNM2 https://osu.ppy.sh/b/5379506\nNM3 https://osu.ppy.sh/b/5687673\nHD2 https://osu.ppy.sh/b/5824105\nDT1 https://osu.ppy.sh/b/5860624\nTB https://osu.ppy.sh/b/5397135");
            main
        }),
        ("main-community-balance-catalog-folded".to_owned(), {
            let mut main = tabbed(Tab::Catalog);
            main.desk.folded = ["NM6", "HD1", "HD3", "HR3", "FM3"].into_iter().map(String::from).collect();
            main
        }),
        ("main-community-balance-catalog".to_owned(), {
            let mut main = tabbed(Tab::Catalog);
            main.desk.band = Some(("NM3".into(), 1));
            main.desk.held = vec![
                crate::desk::Held { reviewer: Some("NaumRedlo".into()), beatmap_id: 5687673, beatmapset_id: Some(2612145), stars: 5.71, level: "human".into(), tier: Some("exemplary".into()), typical: Some(0.71), mapper: Some("Nevo".into()), artist: Some("T.M.Revolution".into()), title: Some("HOT LIMIT".into()), version: Some("Extreme".into()), main_slot: None, ..Default::default() },
                crate::desk::Held { reviewer: None, beatmap_id: 5379506, beatmapset_id: Some(2440213), stars: 5.94, level: "uncertain".into(), tier: None, typical: Some(0.48), mapper: Some("Shmiklak".into()), artist: Some("Nagi Yanagi".into()), title: Some("Harumodoki".into()), version: Some("Insane".into()), main_slot: None, ..Default::default() },
                crate::desk::Held { reviewer: Some("NaumRedlo".into()), beatmap_id: 4851296, beatmapset_id: Some(2290766), stars: 5.48, level: "human".into(), tier: Some("borderline".into()), typical: Some(0.52), mapper: Some("Nevo".into()), artist: Some("xi".into()), title: Some("Ascension to Heaven".into()), version: Some("Heaven".into()), main_slot: Some("NM2".into()), ..Default::default() },
            ];
            main.desk.added = Some(5379506);
            main
        }),
        ("main-community-balance-catalog-extra".to_owned(), {
            let mut main = tabbed(Tab::Catalog);
            main.desk.band = Some(("HD2".into(), 1));
            main.desk.held = vec![
                crate::desk::Held { reviewer: None, beatmap_id: 5379506, beatmapset_id: Some(2440213), stars: 5.94, level: "uncertain".into(), tier: None, typical: Some(0.48), mapper: Some("Shmiklak".into()), artist: Some("Nagi Yanagi".into()), title: Some("Harumodoki".into()), version: Some("Insane".into()), main_slot: None, ..Default::default() },
                crate::desk::Held { reviewer: Some("NaumRedlo".into()), beatmap_id: 4851296, beatmapset_id: Some(2290766), stars: 5.48, level: "human".into(), tier: Some("borderline".into()), typical: Some(0.52), mapper: Some("Nevo".into()), artist: Some("xi".into()), title: Some("Ascension to Heaven".into()), version: Some("Heaven".into()), main_slot: Some("NM2".into()), ..Default::default() },
            ];
            main
        }),
        ("main-community-balance-catalog-workers".to_owned(), {
            let mut main = tabbed(Tab::Catalog);
            main.desk.band = Some(("NM3".into(), 1));
            main.desk.presence = vec![
                crate::desk::Presence { player: 1, name: "NaumRedlo".into(), section: "catalog".into(), mine: true, slot: Some("NM3".into()), band: Some(1), ..Default::default() },
                crate::desk::Presence { player: 2, name: "StarlightAlmi".into(), section: "catalog".into(), slot: Some("NM3".into()), band: Some(1), ..Default::default() },
                crate::desk::Presence { player: 3, name: "Lopuhh".into(), section: "catalog".into(), slot: Some("NM2".into()), band: Some(2), ..Default::default() },
            ];
            main
        }),
        ("main-community-balance-catalog-gaps".to_owned(), tabbed(Tab::Catalog)),
        ("main-community-balance-catalog-add".to_owned(), {
            let mut main = tabbed(Tab::Catalog);
            main.desk.band = Some(("NM3".into(), 1));
            main.desk.adding_map = true;
            main.desk.map_link = "https://osu.ppy.sh/beatmapsets/2612145#osu/5687673".into();
            main.desk.map_slot = None;
            main.desk.abouts.insert(5687673, crate::desk::About {
                set: Some(2612145), title: "HOT LIMIT".into(), artist: "T.M.Revolution".into(), version: "Extreme".into(), mapper: "Nevo".into(),
                stars: Some(5.71), bpm: Some(138.0), seconds: Some(216), status: "graveyard".into(), standard: true, ..Default::default()
            });
            main
        }),
        ("main-community-balance-batches".to_owned(), tabbed(Tab::Batches)),
        ("main-community-balance-batches-empty".to_owned(), {
            let mut main = tabbed(Tab::Batches);
            main.desk.desk.batches.clear();
            main
        }),
        ("main-community-balance-archive".to_owned(), {
            let mut main = tabbed(Tab::Label);
            main.desk.adding = true;
            main.desk.name = "Russian Cup 2024".into();
            main.desk.year_text = "2024".into();
            main.desk.archive = vec![
                crate::desk::Packed { beatmap: 5687673, version: "Pata-Mon's YO SAY!".into(), stars: Some(5.86), standard: true },
                crate::desk::Packed { beatmap: 4936463, version: "Hard Collab".into(), stars: Some(3.41), standard: true },
                crate::desk::Packed { beatmap: 4915662, version: "Insane".into(), stars: Some(4.62), standard: true },
                crate::desk::Packed { beatmap: 4915700, version: "4K Hyper".into(), stars: None, standard: false },
            ];
            main.desk.archive_picked = [5687673].into_iter().collect();
            main
        }),
        ("main-community-balance-model".to_owned(), tabbed(Tab::Model)),
        ("main-community-balance-training".to_owned(), {
            let mut main = tabbed(Tab::Model);
            let mut active = crate::desk_screen::Training::new(main.desk.desk.versions.len());
            active.job = Some("preview-training".into());
            active.status = Some(crate::desk::Job {
                job: "preview-training".into(), state: "running".into(), phase: "validation".into(),
                completed: 5602, total: 16008, maps: 842, checks_done: 2, checks_total: 7,
                fold: Some("2024".into()), elapsed_seconds: 43, revision: 56, ..Default::default()
            });
            main.desk.training = Some(active);
            main.desk.training_selected = true;
            main
        }),
        ("main-community-balance-training-offline".to_owned(), {
            let mut main = tabbed(Tab::Model);
            let mut active = crate::desk_screen::Training::new(main.desk.desk.versions.len());
            active.job = Some("preview-training".into());
            active.status = Some(crate::desk::Job {
                job: "preview-training".into(), state: "running".into(), phase: "fitting".into(),
                completed: 13000, total: 16008, maps: 842, checks_done: 7, checks_total: 7,
                elapsed_seconds: 123, revision: 130, ..Default::default()
            });
            active.disconnected = true;
            main.desk.training = Some(active);
            main.desk.training_selected = true;
            main
        }),
        ("main-community-balance-duels".to_owned(), {
            let mut main = tabbed(Tab::Duels);
            main.desk.match_id = "114482093".into();
            main.desk.game_id = "602118554".into();
            main.desk.reason = "API отдал игру с задержкой".into();
            main
        }),
        ("main-community-balance-duels-running".to_owned(), {
            let mut main = tabbed(Tab::Duels);
            main.desk.stuck = Some("r1".into());
            main
        }),
        ("main-community-balance-journal".to_owned(), tabbed(Tab::Journal)),
        ("main-community-balance-people".to_owned(), {
            let mut main = tabbed(Tab::People);
            main.desk.player = "aeris".into();
            main.desk.role = Some(crate::desk::REVIEWER);
            main
        }),
    ];
    states
}

fn staged_desk() -> crate::desk_screen::State {
    use crate::desk::{Cell, CorpusMap, Coverage, Desk, Entry, Guess, Map, Odds, Opinions, Person, Reason, Stuck, Task, Totals, Version};
    use crate::duels::{Seat, Wins};
    let stamp = |ago: i64| crate::clock::format_rfc3339(NOON - ago);
    let map = |id: i64, set: i64, title: &str, version: &str, mapper: &str, stars: f32| Map {
        bpm: Some(180.0),
        beatmap_id: id, beatmapset_id: Some(set), title: Some(title.into()), artist: Some("Artist".into()), version: Some(version.into()), mapper: Some(mapper.into()), stars: Some(stars), model: None,
        settings: [("cs".to_owned(), 4.2), ("ar".to_owned(), 9.3), ("od".to_owned(), 8.8), ("hp".to_owned(), 5.5)].into_iter().collect(), length: Some(216.0), plain_stars: None, mods: Vec::new(), ..Default::default()
    };
    let guess = Guess {
        slot: Some("NM3".into()), probability: 0.64, margin: 0.43,
        top: vec![Odds { slot: "NM3".into(), probability: 0.64 }, Odds { slot: "NM2".into(), probability: 0.21 }, Odds { slot: "NM4".into(), probability: 0.09 }, Odds { slot: "OTHER".into(), probability: 0.06 }],
        reasons: vec![Reason { feature: "streams.lengths.3-5".into(), weight: 1.2, level: Some(1.4) }, Reason { feature: "angle_deg.p90".into(), weight: 0.8, level: Some(0.9) }, Reason { feature: "streams.lengths.16-31".into(), weight: -0.6, level: Some(0.2) }],
        outside: false, version: "kamerton-3".into(),
    };
    let task = |kind: &str, reason: &str, slot: Option<&str>, map: Map, ago: i64| Task { secondary: None, tier: None, reasons: Vec::new(), kind: kind.into(), id: Some(map.beatmap_id), reason: reason.into(), since: stamp(ago), slot: slot.map(Into::into), state: None, map, opinions: None, ..Default::default() };
    let mut first = task("review", "uncertain_revealed", Some("NM3"), map(5687673, 2612145, "HOT LIMIT", "Extreme", "Nevo", 5.71), 720);
    first.map.model = Some(guess);
    first.map.tags = Some(crate::desk::Tags { raw: "owc2024 qf nm2 stream technical japanese vocaloid".into(), tournaments: vec!["owc2024".into()], stages: vec!["qf".into()], slots: vec!["NM3".into()] });
    first.opinions = Some(Opinions { played: 5, fits: 3, off: 2, difficulty: [("fine".to_owned(), 4), ("hard".to_owned(), 1)].into_iter().collect(), comments: vec!["Альтернейта тут половина".into()] });
    let tasks = vec![
        first,
        task("review", "feedback", Some("HD2"), map(5824105, 2662331, "Ascension to Heaven", "Heaven", "Sotarks", 5.68), 3600),
        task("review", "feedback_exclusion", Some("NM2"), map(5379506, 2440213, "Harumodoki", "Insane", "Shmiklak", 5.39), 10_800),
        task("review", "uncertain_revealed", Some("DT2"), map(5860624, 2681134, "Blue Zenith", "Zenith", "Asphyxia", 5.30), 18_000),
        task("unassigned", "unassigned", None, map(1222416, 571525, "The Big Black", "WHO'S AFRAID OF THE BIG BLACK", "Blue Dragon", 6.10), 90_000),
        task("unassigned", "unassigned", None, map(5397135, 2448804, "Nihon-shiki Koukaku", "Ouka", "Mirash", 5.95), 95_000),
    ];
    let counts: [(&str, [u32; 10]); 9] = [
        ("NM1", [14, 12, 8, 5, 2, 1, 0, 0, 0, 0]), ("NM2", [11, 10, 6, 3, 1, 1, 0, 0, 0, 0]), ("NM3", [3, 2, 1, 0, 0, 0, 0, 0, 0, 0]), ("NM4", [9, 7, 5, 2, 1, 0, 0, 0, 0, 0]),
        ("HD2", [8, 9, 6, 3, 1, 0, 0, 0, 0, 0]), ("HR2", [7, 6, 4, 2, 0, 0, 0, 0, 0, 0]), ("DT1", [6, 9, 12, 11, 8, 4, 2, 1, 1, 0]), ("DT2", [3, 5, 8, 8, 5, 2, 1, 0, 0, 0]),
        ("TB", [3, 3, 2, 1, 0, 0, 0, 0, 0, 0]),
    ];
    let coverage = Coverage {
        slots: counts.iter().map(|(slot, _)| (*slot).to_owned()).collect(),
        grid: counts.iter().map(|(slot, row)| ((*slot).to_owned(), row.to_vec())).collect(),
        secondary: [("HD2".to_owned(), vec![0, 2, 1, 0, 0, 0, 0, 0, 0, 0]), ("DT2".to_owned(), vec![0, 0, 1, 0, 0, 0, 0, 0, 0, 0])].into_iter().collect(),
        totals: Totals { playable: 412, human: 96, uncertain: 58, quarantined: 7, unassigned: 1204 },
        ..Default::default()
    };
    let corpus_map = |id: i64, label: &str, verified: bool, title: &str| CorpusMap { beatmap_id: id, beatmapset_id: None, label: label.into(), verified, file: true, conflict: false, excluded: false, title: Some(title.into()), artist: Some("Artist".into()), version: Some("Insane".into()), mapper: Some("Mapper".into()), ..Default::default() };
    let mut cells = Vec::new();
    let slots = ["NM1", "NM2", "NM3", "NM4", "NM5", "HD1", "HD2", "HD3", "HR1", "HR2", "HR3", "DT1", "DT2", "DT3", "FM1", "TB"];
    let label_of = |slot: &str| match slot {
        "NM1" | "NM2" | "NM3" | "NM4" | "HD2" | "HR2" | "DT1" | "DT2" | "TB" => slot.to_owned(),
        _ => "NONE".to_owned(),
    };
    for (row, stage) in ["grand finals", "finals", "semifinals", "quarterfinals", "round of 16", "round of 32", "qualifiers"].into_iter().enumerate() {
        for (column, slot) in slots.into_iter().enumerate() {
            let verified = (row * 7 + column * 3) % 5 < 2;
            let id = (row * 100 + column) as i64 + 1;
            cells.push(Cell { corpus: "owc-2021-2025-v1".into(), year: 2024, stage: stage.into(), slot: slot.into(), label: None, maps: vec![corpus_map(id, &label_of(slot), verified, "Map")] });
        }
    }
    if let Some(cell) = cells.iter_mut().find(|cell| cell.stage == "finals" && cell.slot == "NM3") {
        let with_set = |mut map: CorpusMap, set: i64| {
            map.beatmapset_id = Some(set);
            map
        };
        cell.maps = vec![with_set(corpus_map(9001, "NM2", false, "Harumodoki"), 2440213), with_set(corpus_map(9002, "NM2", false, "Blue Zenith"), 2681134), with_set(corpus_map(9003, "NM3", true, "HOT LIMIT"), 2612145)];
    }
    for (stage, slot, label) in [("grand finals", "NM3", "NM2"), ("semifinals", "HD3", "DT1"), ("quarterfinals", "NM5", "NM4"), ("round of 16", "HR3", "HD2"), ("qualifiers", "DT3", "NM4")] {
        if let Some(cell) = cells.iter_mut().find(|cell| cell.stage == stage && cell.slot == slot) {
            cell.maps[0].label = label.into();
        }
    }
    for year in [2021, 2022, 2023, 2025] {
        cells.push(Cell { corpus: "owc-2021-2025-v1".into(), year, stage: "finals".into(), slot: "NM1".into(), label: None, maps: vec![corpus_map(8000 + i64::from(year), "NM1", false, "Map")] });
    }
    let own = |id: i64, slot: &str, title: &str, version: &str, mapper: &str, verified: bool| CorpusMap { beatmap_id: id, beatmapset_id: Some(id), label: slot.into(), verified, file: true, conflict: false, excluded: false, title: Some(title.into()), artist: Some("t+pazolite".into()), version: Some(version.into()), mapper: Some(mapper.into()), cs: Some(4.2), ar: Some(9.3), od: Some(8.8), guess: vec![Odds { slot: slot.into(), probability: 0.74 }, Odds { slot: "NM4".into(), probability: 0.16 }], ..Default::default() };
    cells.push(Cell { corpus: "own-v1".into(), year: 2024, stage: "Russian Cup".into(), slot: "NM1".into(), label: None, maps: vec![own(571525, "NM1", "The Big Black", "WHO'S AFRAID", "Blue Dragon", true), own(2612145, "NM3", "HOT LIMIT", "Extreme", "Nevo", false), own(2440213, "NM2", "Harumodoki", "Insane", "Shmiklak", false)] });
    let version = |name: &str, state: &str, f1: f64, ago: i64| Version {
        version: name.into(), state: state.into(), labels: 214,
        report: serde_json::json!({ "verified": 41, "maps": 572, "test": { "macro_f1": f1, "confident": { "precision": 0.75, "slots": { "NM1": { "count": 14, "right": 13 }, "NM2": { "count": 11, "right": 10 }, "NM3": { "count": 6, "right": 3 }, "NM4": { "count": 9, "right": 9 }, "HD2": { "count": 12, "right": 10 }, "HR2": { "count": 10, "right": 9 }, "DT1": { "count": 13, "right": 13 }, "DT2": { "count": 8, "right": 7 }, "TB": { "count": 15, "right": 14 } } }, "per_slot": {
            "NM1": { "precision": 0.62, "recall": 0.71 }, "NM2": { "precision": 0.75, "recall": 0.43 }, "NM3": { "precision": 0.25, "recall": 0.14 },
            "NM4": { "precision": 0.75, "recall": 0.43 }, "HD2": { "precision": 0.57, "recall": 0.57 }, "HR2": { "precision": 0.67, "recall": 0.57 },
            "DT1": { "precision": 1.0, "recall": 0.43 }, "DT2": { "precision": 0.75, "recall": 0.43 }, "TB": { "precision": 0.86, "recall": 1.0 },
            "NM5": { "precision": 0.4, "recall": 0.33, "support": 6 }, "FM1": { "precision": 0.5, "recall": 0.29, "support": 7 }, "FM3": { "precision": 0.0, "recall": 0.0, "support": 2 } } },
            "years": { "2021": { "macro_f1": f1 - 0.04 }, "2022": { "macro_f1": f1 + 0.03 }, "2023": { "macro_f1": f1 - 0.07 }, "2024": { "macro_f1": f1 + 0.05 }, "2025": { "macro_f1": f1 + 0.01 }, "queue": { "macro_f1": f1 + 0.12 } } }),
        created_at: stamp(ago), published_at: None,
    };
    let seat = |player: i64, side: &str, name: &str| Seat { player, side: Some(side.into()), name: Some(name.into()), ..Default::default() };
    let stuck = |id: &str, reason: &str, a: Seat, b: Seat, wins: (u32, u32), ago: i64| Stuck { id: id.into(), state: "VERIFYING".into(), reason: reason.into(), since: stamp(ago), stuck: true, wins: Wins { a: wins.0, b: wins.1 }, mode: "rated".into(), players: vec![a, b], ..Stuck::default() };
    let going = |id: &str, state: &str, a: Seat, b: Seat, wins: (u32, u32), ago: i64| Stuck { id: id.into(), state: state.into(), reason: state.to_lowercase(), since: stamp(ago), stuck: false, wins: Wins { a: wins.0, b: wins.1 }, mode: "rated".into(), players: vec![a, b], ..Stuck::default() };
    let entry = |id: i64, name: &str, role: &str, action: &str, target: &str, reason: &str, ago: i64, after: serde_json::Value| Entry { id, actor: id, name: Some(name.into()), osu_id: None, role: role.into(), action: action.into(), target: target.into(), reason: reason.into(), at: stamp(ago), before: serde_json::Value::Null, after };
    let desk = Desk {
        tasks,
        coverage: Some(coverage),
        stuck: vec![
            Stuck {
                room: Some(crate::desk::StuckRoom { match_id: Some(114_482_093), name: "DSR: kotofey vs Mirrorwave".into(), status: "open".into() }),
                round: Some(crate::desk::StuckRound { ordinal: 3, slot: "HR2".into(), state: "PLAYING".into(), beatmap_id: Some(5824105), title: Some("Ascension to Heaven".into()), attempt: 2, ties: 0 }),
                events: vec![
                    crate::desk::Happened { kind: "state".into(), reason: Some("VERIFYING".into()), at: stamp(480) },
                    crate::desk::Happened { kind: "state".into(), reason: Some("PLAYING".into()), at: stamp(700) },
                    crate::desk::Happened { kind: "ready".into(), reason: None, at: stamp(760) },
                    crate::desk::Happened { kind: "round".into(), reason: None, at: stamp(1_100) },
                ],
                deadline: Some(crate::desk::Due { kind: "evidence".into(), at: stamp(-120) }),
                players: vec![Seat { present: Some(true), ..seat(2, "A", "kotofey") }, Seat { present: Some(false), ..seat(6, "B", "Mirrorwave") }],
                ..stuck("s1", "verifying", seat(2, "A", "kotofey"), seat(6, "B", "Mirrorwave"), (1, 1), 480)
            },
            stuck("s2", "absent", seat(4, "A", "d1ce"), seat(8, "B", "hmosha"), (2, 0), 900),
            stuck("s3", "room_setup", seat(5, "A", "aeris"), seat(7, "B", "mrekk"), (0, 0), 1500),
            Stuck {
                round: Some(crate::desk::StuckRound { ordinal: 4, slot: "DT1".into(), state: "playing".into(), beatmap_id: Some(4606518), title: Some("Kyouran Hey Kids!!".into()), attempt: 1, ties: 1 }),
                room: Some(crate::desk::StuckRoom { match_id: Some(114_490_311), name: "DSR: ssnowy vs Lunarine".into(), status: "open".into() }),
                events: vec![
                    crate::desk::Happened { kind: "state".into(), reason: Some("PLAYING".into()), at: stamp(40) },
                    crate::desk::Happened { kind: "tie".into(), reason: None, at: stamp(300) },
                    crate::desk::Happened { kind: "round".into(), reason: None, at: stamp(620) },
                ],
                deadline: Some(crate::desk::Due { kind: "playing".into(), at: stamp(-260) }),
                watching: 3,
                players: vec![Seat { present: Some(true), ..seat(3, "A", "ssnowy") }, Seat { present: Some(true), ..seat(9, "B", "Lunarine") }],
                ..going("r1", "PLAYING", seat(3, "A", "ssnowy"), seat(9, "B", "Lunarine"), (2, 1), 40)
            },
            going("r2", "SELECTING", seat(10, "A", "Akasha"), seat(11, "B", "rxzy"), (1, 0), 30),
            going("r3", "WAITING_READY", seat(12, "A", "Kalindraz"), seat(13, "B", "miniature"), (0, 0), 200),
        ],
        journal: vec![
            Entry { actor: 5, ..entry(9, "aeris", "BALANCE_REVIEWER", "map_add", "5860624", "", 1_200, serde_json::json!({ "slot": "DT2" })) },
            Entry { actor: 5, before: serde_json::json!({ "slot": "NM2", "state": "AUTO_ASSIGNED" }), ..entry(8, "aeris", "BALANCE_REVIEWER", "map_move", "5824105", "Скорее чтение, чем стримы", 2_400, serde_json::json!({ "slot": "HD2", "state": "HUMAN_APPROVED" })) },
            entry(7, "ssnowy", "BALANCE_REVIEWER", "discover", "6.5-7.0", "Мало альтернейта", 7_200, serde_json::Value::Null),
            entry(3, "ssnowy", "BALANCE_REVIEWER", "map_approve", "5687673", "Короткие группы, повороты", 10_800, serde_json::json!({ "slot": "NM3" })),
            entry(3, "ssnowy", "BALANCE_REVIEWER", "corpus_label", "2024:finals:NM3", "В 2024 NM3 был стримами", 14_400, serde_json::json!({ "label": "NM2" })),
            entry(4, "d1ce", "TECHNICAL_OPERATOR", "cancel", "a1b2", "Комната не создаётся", 18_000, serde_json::Value::Null),
            entry(3, "ssnowy", "BALANCE_REVIEWER", "map_quarantine", "5379506", "Карта обновлена маппером", 90_000, serde_json::json!({ "slot": "NM2" })),
            entry(1, "NaumRedlo", "OWNER", "publish_model", "kamerton-2", "Лучше на NM1 и HR2", 172_800, serde_json::Value::Null),
            entry(1, "NaumRedlo", "OWNER", "grant", "5:MODEL_PUBLISHER", "Будет публиковать Kamerton", 200_000, serde_json::Value::Null),
        ],
        people: vec![
            Person { player: 3, name: Some("ssnowy".into()), osu_id: None, roles: vec!["BALANCE_REVIEWER".into()] },
            Person { player: 4, name: Some("d1ce".into()), osu_id: None, roles: vec!["TECHNICAL_OPERATOR".into()] },
            Person { player: 5, name: Some("aeris".into()), osu_id: None, roles: vec!["BALANCE_REVIEWER".into(), "MODEL_PUBLISHER".into()] },
        ],
        versions: vec![version("kamerton-3", "shadow", 0.58, 3600), version("kamerton-2", "published", 0.55, 172_800), version("kamerton-1", "retired", 0.49, 777_600)],
        cells,
        batches: vec![
            crate::desk::Batch { name: "Russian Cup".into(), year: 2024, maps: 3, labelled: 1, excluded: 0, author: Some(crate::desk::Author { player: 3, name: Some("ssnowy".into()), osu_id: None }), added_at: stamp(259_200) },
            crate::desk::Batch { name: "Training samples".into(), year: 0, maps: 12, labelled: 12, excluded: 12, author: Some(crate::desk::Author { player: 5, name: Some("aeris".into()), osu_id: None }), added_at: stamp(1_209_600) },
        ],
    };
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("docs").join("mockups").join("main");
    let mut covers = std::collections::HashMap::new();
    for (set, name) in [(2612145, "bg-nevermind.jpg"), (2662331, "bg-astral.jpg"), (2440213, "bg-sink.jpg"), (2681134, "bg-zenith.jpg"), (571525, "bg-galactic.jpg"), (2448804, "bg-lucky.jpg")] {
        if let Some(handle) = fixture_image(&folder.join(name), 640, None) {
            covers.insert(set, handle);
        }
    }
    let about = |set: i64, title: &str, version: &str, mapper: &str, stars: f32, bpm: f32, seconds: u32| crate::desk::About { set: Some(set), title: title.into(), artist: "Artist".into(), version: version.into(), mapper: mapper.into(), stars: Some(stars), cs: Some(4.2), ar: Some(9.3), od: Some(8.8), bpm: Some(bpm), seconds: Some(seconds), status: "ranked".into(), standard: true };
    let abouts = [
        (2612145, about(2612145, "HOT LIMIT", "Extreme", "Nevo", 5.71, 137.0, 216)),
        (1222416, about(571525, "The Big Black", "WHO'S AFRAID", "Blue Dragon", 6.10, 360.0, 119)),
        (5379506, about(2440213, "Harumodoki", "Insane", "Shmiklak", 5.39, 190.0, 152)),
        (5687673, about(2612145, "HOT LIMIT", "Extreme", "Nevo", 5.86, 137.0, 216)),
        (5824105, about(2662331, "Ascension to Heaven", "Heaven", "Sotarks", 5.90, 200.0, 201)),
        (5860624, about(2681134, "Blue Zenith", "Zenith", "Asphyxia", 6.04, 200.0, 245)),
        (5397135, about(2448804, "Nihon-shiki Koukaku", "Ouka", "Mirash", 5.97, 175.0, 230)),
    ]
    .into_iter()
    .collect();
    crate::desk_screen::State { desk, year: Some(2024), covers, abouts, ..crate::desk_screen::State::default() }
}

fn duel_states(community: &dyn Fn(crate::community_screen::Section, Option<usize>) -> crate::main_screen::Main, staged: &dyn Fn(Option<usize>) -> crate::main_screen::Main) -> Vec<(String, crate::main_screen::Main)> {
    let mut states: Vec<(String, crate::main_screen::Main)> = Vec::new();
    frames![states;
        ("main-community-duels".to_owned(), {
            let mut main = community(crate::community_screen::Section::Duels, None);
            main.duels = Box::new(staged_duels(false));
            main
        }),
        ("main-community-duels-history".to_owned(), {
            let mut main = community(crate::community_screen::Section::Duels, None);
            main.duels = Box::new(staged_duels(false));
            stage_archive(&mut main.duels, false);
            main
        }),
        ("main-community-duels-placement".to_owned(), {
            let mut main = community(crate::community_screen::Section::Duels, None);
            main.duels = Box::new(staged_duels(false));
            if let Some(me) = main.duels.me.as_mut() {
                me.rating.calibrating = true;
                me.rating.played = 2;
                me.rating.needed = 5;
                me.rating.rating = None;
            }
            stage_archive(&mut main.duels, false);
            main
        }),
        ("main-community-duels-result".to_owned(), {
            let mut main = community(crate::community_screen::Section::Duels, None);
            main.duels = Box::new(staged_duels(false));
            stage_archive(&mut main.duels, true);
            main
        }),
        ("main-community-duels-pool".to_owned(), {
            let mut main = community(crate::community_screen::Section::Duels, None);
            main.duels = Box::new(staged_duels(false));
            stage_archive(&mut main.duels, true);
            use crate::duels_screen::archive::{Message, Tab};
            main.duels.update(crate::duels_screen::Message::Archive(Message::Tab(Tab::Pool)), 0);
            main
        }),
        ("main-community-duels-stats".to_owned(), {
            let mut main = community(crate::community_screen::Section::Duels, None);
            main.duels = Box::new(staged_duels(false));
            stage_archive(&mut main.duels, true);
            use crate::duels_screen::archive::{Message, Tab};
            main.duels.update(crate::duels_screen::Message::Archive(Message::Tab(Tab::Stats)), 0);
            main
        }),
        ("main-community-duels-calibrating".to_owned(), {
            let mut main = community(crate::community_screen::Section::Duels, None);
            main.duels = Box::new(staged_duels(false));
            if let Some(me) = main.duels.me.as_mut() {
                me.rating.calibrating = true;
                me.rating.played = 2;
                me.rating.needed = 5;
                me.rating.rating = None;
                me.won = 2;
                me.lost = 0;
            }
            main.duels.live = crate::duels::Live::default();
            main
        }),
        ("main-community-duel-meeting".to_owned(), {
            let mut main = community(crate::community_screen::Section::Duels, None);
            main.duels = Box::new(staged_duels(false));
            main.duels.duel = Some(staged_duel("WAITING_PLAYERS"));
            main.duels.moments.frozen_met = Some(2.0);
            main
        }),
        ("main-community-duel-generating".to_owned(), {
            let mut main = community(crate::community_screen::Section::Duels, None);
            main.duels = Box::new(staged_duels(false));
            main.duels.duel = Some(staged_duel("GENERATING_POOL"));
            main
        }),
        ("main-community-duel-room".to_owned(), {
            let mut main = community(crate::community_screen::Section::Duels, None);
            main.duels = Box::new(staged_duels(false));
            main.duels.duel = Some(staged_duel("WAITING_PLAYERS"));
            main
        }),
        ("main-community-duel-reveal".to_owned(), {
            let mut main = community(crate::community_screen::Section::Duels, None);
            main.duels = Box::new(staged_duels(false));
            main.duels.duel = Some(staged_duel("PREPARING"));
            main
        }),
        ("main-community-duel-listen".to_owned(), {
            let mut main = community(crate::community_screen::Section::Duels, None);
            main.duels = Box::new(staged_duels(false));
            main.duels.duel = Some(staged_duel("PREPARING"));
            let beatmap = 1004;
            let now = std::time::Instant::now();
            main.duels.hovered = Some((beatmap, now - std::time::Duration::from_secs(2)));
            main
        }),
        ("main-community-duel-draft".to_owned(), {
            let mut main = community(crate::community_screen::Section::Duels, None);
            main.duels = Box::new(staged_duels(false));
            main.duels.duel = Some(staged_duel("DRAFTING"));
            main
        }),
        ("main-community-duel-ready".to_owned(), {
            let mut main = community(crate::community_screen::Section::Duels, None);
            main.duels = Box::new(staged_duels(false));
            main.duels.duel = Some(staged_duel("WAITING_READY"));
            main
        }),
        ("main-community-duel-playing".to_owned(), {
            let mut main = community(crate::community_screen::Section::Duels, None);
            main.duels = Box::new(staged_duels(false));
            main.duels.duel = Some(staged_duel("PLAYING"));
            main.duels.played_ms = Some(48_000);
            main
        }),
        ("main-community-duel-result".to_owned(), {
            let mut main = community(crate::community_screen::Section::Duels, None);
            main.duels = Box::new(staged_duels(false));
            main.duels.duel = Some(staged_duel("COMPLETED"));
            main
        }),
        ("main-community-duel-cancelled".to_owned(), {
            let mut main = community(crate::community_screen::Section::Duels, None);
            main.duels = Box::new(staged_duels(false));
            let mut duel = staged_duel("CANCELLED");
            duel.outcome = Some("pool_unavailable".into());
            duel.wins = Default::default();
            duel.rounds.clear();
            duel.pool = None;
            duel.winner = None;
            duel.rating = None;
            duel.actions.clear();
            main.duels.duel = Some(duel);
            main
        }),
        ("main-community-duel-watch".to_owned(), {
            let mut main = community(crate::community_screen::Section::Duels, None);
            main.duels = Box::new(staged_duels(false));
            let mut running = main.duels.live.running[0].clone();
            running.beatmap_id = Some(898_576);
            running.slot = Some("TB".into());
            running.title = Some("BLUE DRAGON".into());
            running.song_seconds = None;
            let map = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../crates/dossier-assay/corpus/maps/898576.osu")).ok();
            let stage = map.and_then(|text| crate::duel_watch::Stage::read(898_576, &text)).map(std::sync::Arc::new);
            main.duels.watch_asked = Some(898_576);
            main.duels.watch_stage = Some((898_576, stage.clone()));
            let heard = std::time::Instant::now() - std::time::Duration::from_secs(10);
            for (index, (player, phase, score, combo, accuracy, mods)) in [(4_i64, 0.0_f32, 512_340_i64, 412_i64, 0.9871_f64, 1_u32), (5, 1.7, 498_115, 236, 0.9794, 25)].into_iter().enumerate() {
                let frames: Vec<(i32, f32, f32, u32)> = (0..375).map(|step| {
                    let t = step as f32 / 60.0 + phase;
                    (35_016 + step * 16, 256.0 + 170.0 * (t * 1.3).sin(), 192.0 + 120.0 * (t * 2.1).cos(), 1)
                }).collect();
                main.duels.broadcast.take(player, 2, &frames, heard);
                main.duels.rounds.insert(player, 2);
                main.duels.heard_states.insert(player, serde_json::json!({ "score": score, "combo": combo, "accuracy": accuracy, "time": 41_000, "mods": mods }));
                if let Some(stage) = stage.as_deref() {
                    let player_name = running.players.get(index).and_then(|seat| seat.name.as_deref()).unwrap_or_default();
                    let rendered = crate::duel_watch::engine::render_once(
                        stage,
                        player_name,
                        dossier_replay::Mods::new(mods),
                        main.duels.broadcast.frames_of(player, 2),
                        41_000.0,
                        crate::duel_watch::engine::SIZE_SPLIT,
                    );
                    main.duels.watch_frames[index] = Some(crate::duel_watch::RenderedFrame {
                        beatmap: 898_576,
                        player,
                        round: 2,
                        time_ms: 41_000,
                        frame: rendered,
                    });
                }
            }
            main.duels.watching = Some(running);
            main
        }),
        ("main-community-duel-watch-waiting".to_owned(), {
            let mut main = community(crate::community_screen::Section::Duels, None);
            main.duels = Box::new(staged_duels(false));
            let mut running = main.duels.live.running[0].clone();
            running.beatmap_id = Some(898_576);
            main.duels.watch_asked = Some(898_576);
            let heard = std::time::Instant::now() - std::time::Duration::from_secs(10);
            let frames: Vec<(i32, f32, f32, u32)> = (0..375).map(|step| (35_016 + step * 16, 256.0 + 120.0 * (step as f32 / 40.0).sin(), 192.0, 1)).collect();
            main.duels.broadcast.take(4, 2, &frames, heard);
            main.duels.rounds.insert(4, 2);
            main.duels.heard_states.insert(4, serde_json::json!({ "score": 312_000, "combo": 140, "accuracy": 0.9711, "time": 41_000 }));
            main.duels.watching = Some(running);
            main
        }),
        ("main-community-duels-offer".to_owned(), {
            let mut main = community(crate::community_screen::Section::Duels, None);
            main.duels = Box::new(staged_duels(true));
            main
        }),
        ("main-duel-away".to_owned(), {
            let mut main = staged(Some(0));
            main.duels = Box::new(staged_duels(false));
            let mut duel = staged_duel("DRAFTING");
            duel.draft.clear();
            duel.actions = vec!["ban".into()];
            main.duels.duel = Some(duel);
            main
        }),
        ("main-duel-leaving".to_owned(), {
            let mut main = staged(Some(0));
            main.duels = Box::new(staged_duels(false));
            main.duels.duel = Some(staged_duel("PLAYING"));
            main.duel_leaving = true;
            main
        }),
    ];
    states
}

fn feed_states(community: &dyn Fn(crate::community_screen::Section, Option<usize>) -> crate::main_screen::Main) -> Vec<(String, crate::main_screen::Main)> {
    let hollow_feed = || {
        let mut main = community(crate::community_screen::Section::Feed, None);
        main.news = crate::news::News::default();
        if let Some(catalog) = main.community.as_mut() {
            catalog.people.clear();
            catalog.live.clear();
            catalog.feed.clear();
            catalog.friends.clear();
            catalog.group.clear();
            catalog.staged = false;
            catalog.me = None;
        }
        main
    };
    let mut states: Vec<(String, crate::main_screen::Main)> = Vec::new();
    frames![states;
        ("main-community-feed-loading".to_owned(), {
            let mut main = hollow_feed();
            main.community_fetch = crate::community_screen::Fetch::Loading;
            main
        }),
        ("main-community-feed-failed".to_owned(), {
            let mut main = hollow_feed();
            main.community_fetch = crate::community_screen::Fetch::Failed(None, crate::community_screen::Fault::Offline);
            main
        }),
        ("main-community-feed-quiet".to_owned(), {
            let mut main = hollow_feed();
            main.community_fetch = crate::community_screen::Fetch::Fresh(NOON - 30);
            main
        }),
        ("main-community-feed-filter-empty".to_owned(), {
            let mut main = community(crate::community_screen::Section::Feed, None);
            main.news = crate::news::News::default();
            main.feed_filter = crate::chronicle::Filter::News;
            main
        }),
        ("main-community-feed-new".to_owned(), {
            let mut main = community(crate::community_screen::Section::Feed, None);
            let keys = main.community.as_ref().map(|catalog| crate::chronicle::event_keys(catalog, &main.news, &main.settings.news_channels, main.live_shown)).unwrap_or_default();
            main.feed_held = keys.into_iter().take(3).collect();
            main
        }),
        ("main-community-feed-wide".to_owned(), community(crate::community_screen::Section::Feed, None)),
        ("main-community-feed-search-empty".to_owned(), {
            let mut main = community(crate::community_screen::Section::Feed, None);
            main.feed_query = "zzzqx".to_owned();
            main
        }),
        ("main-pools-empty".to_owned(), {
            let mut main = community(crate::community_screen::Section::Pools, None);
            pools_state(&mut main, false);
            main
        }),
        ("main-pools-shelf".to_owned(), {
            let mut main = community(crate::community_screen::Section::Pools, None);
            pools_state(&mut main, true);
            main.pools.list[0].authors = vec!["NaumRedlo".into(), "kotofey".into()];
            main.pools.list[0].compiler = "NaumRedlo".into();
            main.pools.faces.insert("naumredlo".into(), iced::widget::image::Handle::from_rgba(96, 96, [80, 130, 210, 255].repeat(96 * 96)));
            main.pools.faces.insert("kotofey".into(), iced::widget::image::Handle::from_rgba(96, 96, [160, 80, 190, 255].repeat(96 * 96)));
            main
        }),
        ("main-pools-new".to_owned(), {
            let mut main = community(crate::community_screen::Section::Pools, None);
            pools_state(&mut main, false);
            let mut pool = crate::pools::Pool::new(crate::pools::Frame::Free, "", NOON);
            pool.slots = vec![crate::pools::Slot::empty(crate::pools::Mod::Nm); 4];
            let id = pool.id.clone();
            main.pools.list.push(pool);
            main.pools.screen = crate::pools_screen::Screen::Editor(crate::pools_screen::Editor::at(id));
            main
        }),
        ("main-pools-start".to_owned(), {
            let mut main = community(crate::community_screen::Section::Pools, None);
            pools_state(&mut main, false);
            let mut pool = crate::pools::Pool::new(crate::pools::Frame::Free, "", NOON);
            pool.slots = vec![crate::pools::Slot::empty(crate::pools::Mod::Nm); 4];
            let id = pool.id.clone();
            main.pools.list.push(pool);
            main.pools.screen = crate::pools_screen::Screen::Editor(crate::pools_screen::Editor { untouched: true, starting: true, ..crate::pools_screen::Editor::at(id) });
            main
        }),
        ("main-pools-catalogue".to_owned(), {
            let mut main = community(crate::community_screen::Section::Pools, None);
            pools_state(&mut main, false);
            let mut pool = pool_sample().0.remove(0);
            pool.authors = vec!["NaumRedlo".into()];
            main.pools.faces.insert("naumredlo".into(), iced::widget::image::Handle::from_rgba(96, 96, [80, 130, 210, 255].repeat(96 * 96)));
            pool.compiler = "NaumRedlo".into();
            let content: serde_json::Value = serde_json::from_slice(&crate::pool_share::to_file(&pool)).unwrap();
            main.pools.publications.push(crate::bot::Publication { code: "XQIS43GB".into(), id: "published-pool".into(), kind: "pool".into(), local_id: "draft".into(), revision: 3, name: pool.name.clone(), content: content.clone(), mine: false });
            main.pools.publications.push(crate::bot::Publication { code: "K7M2PD4T".into(), id: "published-own".into(), kind: "pool".into(), local_id: "own".into(), revision: 2, name: "Autumn stage".into(), content, mine: true });
            main.pools.shelf = crate::pools_screen::Shelf::Published;
            main
        }),
        ("main-pools-saved".to_owned(), {
            let mut main = community(crate::community_screen::Section::Pools, None);
            pools_state(&mut main, true);
            main.pools.list.truncate(3);
            for (at, pool) in main.pools.list.iter_mut().enumerate() {
                pool.compiler = "kotofey".into();
                pool.saved = Some(crate::pools::Saved { id: format!("saved-{at}"), code: ["R9F3WQ6H", "B2T8LX5C", "H4N6VZ1J"][at].into(), revision: at as u64 + 1, publisher: "kotofey".into(), collected: at == 0 });
            }
            if let Some(songs) = main.pools.songs.as_mut() {
                let songs = std::sync::Arc::make_mut(songs);
                for hash in main.pools.list[2].slots.iter().filter_map(|slot| slot.hash.clone()).take(2) {
                    songs.remove(&hash);
                }
            }
            let newer = main.pools.list[1].clone();
            main.pools.publications.push(crate::bot::Publication { code: "B2T8LX5C".into(), id: "saved-1".into(), kind: "pool".into(), local_id: "x".into(), revision: 4, name: newer.name.clone(), content: serde_json::from_slice(&crate::pool_share::to_file(&newer)).unwrap(), mine: false });
            main.pools.shelf = crate::pools_screen::Shelf::Saved;
            main
        }),
        ("main-pools-collections".to_owned(), {
            let mut main = community(crate::community_screen::Section::Pools, None);
            pools_state(&mut main, true);
            main.pools.collection_shelf = true;
            main.pools.list[0].collection = true;
            main.pools.list[0].name = "Favorites".into();
            main.pools.publications.push(crate::bot::Publication { code: String::new(), id: "published-collection".into(), kind: "collection".into(), local_id: "favorites".into(), revision: 2, name: "Weekend practice".into(), content: serde_json::json!({"name": "Weekend practice", "hashes": []}), mine: true });
            main
        }),
        ("main-pools-category".to_owned(), {
            let mut main = community(crate::community_screen::Section::Pools, None);
            pools_state(&mut main, true);
            let pool = &mut main.pools.list[0];
            pool.authors = vec!["NaumRedlo".into(), "kotofey".into()];
            pool.compiler = "NaumRedlo".into();
            let id = pool.id.clone();
            main.pools.screen = crate::pools_screen::Screen::Editor(crate::pools_screen::Editor { selected: Some(0), panel: crate::pools_screen::Panel::Slot, category_creator: true, category_draft: "AI".into(), colour_draft: "#5ec2d0".into(), editing_authors: false, ..crate::pools_screen::Editor::at(id) });
            main
        }),
        ("main-pools-editor".to_owned(), {
            let mut main = community(crate::community_screen::Section::Pools, None);
            pools_state(&mut main, true);
            let id = main.pools.list[0].id.clone();
            main.pools.screen = crate::pools_screen::Screen::Editor(crate::pools_screen::Editor { selected: Some(4), panel: crate::pools_screen::Panel::Slot, query: String::new(), untouched: false, ..crate::pools_screen::Editor::at(id) });
            main
        }),
        ("main-pools-tools".to_owned(), {
            let mut main = community(crate::community_screen::Section::Pools, None);
            pools_state(&mut main, true);
            let id = main.pools.list[0].id.clone();
            main.pools.screen = crate::pools_screen::Screen::Editor(crate::pools_screen::Editor { palette: true, untouched: false, ..crate::pools_screen::Editor::at(id) });
            main
        }),
        ("main-pools-slot-menu".to_owned(), {
            let mut main = community(crate::community_screen::Section::Pools, None);
            pools_state(&mut main, true);
            let id = main.pools.list[0].id.clone();
            main.pools.screen = crate::pools_screen::Screen::Editor(crate::pools_screen::Editor { menu: Some(1), find: "a".into(), untouched: false, ..crate::pools_screen::Editor::at(id) });
            main
        }),
        ("main-pools-backdrop".to_owned(), {
            let mut main = community(crate::community_screen::Section::Pools, None);
            pools_state(&mut main, true);
            main.pools.guide.on = false;
            let id = main.pools.list[0].id.clone();
            let hash = main.pools.list[0].slots.iter().filter_map(|slot| slot.hash.clone()).nth(2).unwrap_or_default();
            main.pools.list[0].backdrop = Some(crate::pools::Backdrop::of(crate::pools::BackdropFrom::Map(hash.clone())));
            main.pools.screen = crate::pools_screen::Screen::Editor(crate::pools_screen::Editor { backdrop: true, untouched: false, ..crate::pools_screen::Editor::at(id) });
            if let Some(songs) = main.pools.songs.as_mut() {
                if let Some(map) = std::sync::Arc::make_mut(songs).get_mut(&hash) {
                    map.background = Some(std::path::PathBuf::from("backdrop.png"));
                }
            }
            if let (Some((key, _)), Some(picture)) = (main.pools.backdrop_key(), main.thumbs.get(&hash).cloned()) {
                main.pools.backdrop = Some((key, picture));
            }
            main
        }),
        ("main-pools-guide".to_owned(), {
            let mut main = community(crate::community_screen::Section::Pools, None);
            pools_state(&mut main, true);
            main.pools.guide = crate::pools::Guide::default();
            let id = main.pools.list[0].id.clone();
            main.pools.screen = crate::pools_screen::Screen::Editor(crate::pools_screen::Editor { grouped: true, editing_authors: false, ..crate::pools_screen::Editor::at(id) });
            main
        }),
        ("main-pools-errors".to_owned(), {
            let mut main = community(crate::community_screen::Section::Pools, None);
            pools_state(&mut main, true);
            main.pools.guide.on = false;
            let id = main.pools.list[0].id.clone();
            let hashes: Vec<String> = main.pools.list[0].slots.iter().filter_map(|slot| slot.hash.clone()).collect();
            if let Some(songs) = main.pools.songs.as_mut() {
                let songs = std::sync::Arc::make_mut(songs);
                songs.remove(&hashes[1]);
                songs.remove(&hashes[2]);
            }
            main.thumbs.remove(&hashes[1]);
            main.thumbs.remove(&hashes[2]);
            main.pools.fetching = Some((1, hashes[2].clone()));
            main.pools.finding = Some(crate::pools_screen::Finding::Fetching(crate::pools_screen::Fetching {
                queue: Vec::new(),
                total: 1,
                step: Some(crate::maps::Step::Downloading { from: "osu.direct", done: 4_300_000, total: Some(10_276_000) }),
                place: None,
                stop: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            }));
            let mods = main.pools.list[0].slots[3].mods;
            main.pools.list[0].slots[1].measure = None;
            main.pools.list[0].slots[2].measure = None;
            main.pools.list[0].slots[3].measure = None;
            main.pools.measures.put(&hashes[3], mods, Err("broken".into()));
            main.pools.stray = Some("osu.ppy.sh/users/12345678".into());
            main.pools.catalogue_error = Some("503".into());
            main.pools.screen = crate::pools_screen::Screen::Editor(crate::pools_screen::Editor { untouched: false, ..crate::pools_screen::Editor::at(id) });
            main
        }),
        ("main-pools-conflict".to_owned(), {
            let mut main = community(crate::community_screen::Section::Pools, None);
            pools_state(&mut main, true);
            main.pools.list[0].compiler = "NaumRedlo".into();
            main.pools.list[0].published_revision = 3;
            let id = main.pools.list[0].id.clone();
            main.pools.publications = vec![crate::bot::Publication { code: String::new(), id: "remote".into(), kind: "pool".into(), local_id: id.clone(), revision: 4, name: "Spring duel".into(), content: serde_json::json!({}), mine: true }];
            main.pools.conflict = Some(id.clone());
            main.pools.screen = crate::pools_screen::Screen::Editor(crate::pools_screen::Editor { grouped: true, editing_authors: false, ..crate::pools_screen::Editor::at(id) });
            main
        }),
        ("main-pools-balance".to_owned(), {
            let mut main = community(crate::community_screen::Section::Pools, None);
            pools_state(&mut main, true);
            for slot in &mut main.pools.list[0].slots {
                if let Some(measure) = &mut slot.measure {
                    measure.aim *= 2.4;
                }
            }
            let id = main.pools.list[0].id.clone();
            main.pools.screen = crate::pools_screen::Screen::Editor(crate::pools_screen::Editor { grouped: true, editing_authors: false, ..crate::pools_screen::Editor::at(id) });
            main
        }),
        ("main-pools-publish".to_owned(), {
            let mut main = community(crate::community_screen::Section::Pools, None);
            pools_state(&mut main, true);
            main.pools.list[0].compiler = "NaumRedlo".into();
            main.pools.list[0].published_revision = 3;
            main.pools.list[0].slots.push(crate::pools::Slot::empty(crate::pools::Mod::Tb));
            let id = main.pools.list[0].id.clone();
            main.pools.screen = crate::pools_screen::Screen::Editor(crate::pools_screen::Editor { publish: true, editing_authors: false, ..crate::pools_screen::Editor::at(id) });
            main
        }),
        ("main-pools-grouped".to_owned(), {
            let mut main = community(crate::community_screen::Section::Pools, None);
            pools_state(&mut main, true);
            let id = main.pools.list[0].id.clone();
            main.pools.screen = crate::pools_screen::Screen::Editor(crate::pools_screen::Editor { grouped: true, ..crate::pools_screen::Editor::at(id) });
            main
        }),
        ("main-pools-head".to_owned(), {
            let mut main = community(crate::community_screen::Section::Pools, None);
            pools_state(&mut main, true);
            main.pools.list[0].authors = vec!["Lopuhh".to_owned(), "-legusshhka-".to_owned()];
            main.pools.list[0].compiler = "NaumRedlo".to_owned();
            let id = main.pools.list[0].id.clone();
            main.pools.screen = crate::pools_screen::Screen::Editor(crate::pools_screen::Editor { selected: None, panel: crate::pools_screen::Panel::Closed, query: String::new(), untouched: false, editing_authors: false, ..crate::pools_screen::Editor::at(id) });
            main
        }),
        ("main-pools-collected".to_owned(), {
            let mut main = community(crate::community_screen::Section::Pools, None);
            pools_state(&mut main, true);
            main.pools.collection_shelf = true;
            main.pools.list[0].collection = true;
            main.pools.list[0].authors = vec!["Lopuhh".to_owned()];
            main.pools.list[0].compiler = "NaumRedlo".to_owned();
            let id = main.pools.list[0].id.clone();
            main.pools.screen = crate::pools_screen::Screen::Editor(crate::pools_screen::Editor { selected: None, panel: crate::pools_screen::Panel::Closed, query: String::new(), untouched: false, editing_authors: false, ..crate::pools_screen::Editor::at(id) });
            main
        }),
        ("main-pools-delete".to_owned(), {
            let mut main = community(crate::community_screen::Section::Pools, None);
            pools_state(&mut main, true);
            let pool = &mut main.pools.list[0];
            pool.saved = Some(crate::pools::Saved { id: "shared".into(), code: "ABC123".into(), revision: 1, publisher: "Lopuhh".into(), collected: true });
            let id = pool.id.clone();
            main.pools.screen = crate::pools_screen::Screen::Editor(crate::pools_screen::Editor { asking_delete: true, ..crate::pools_screen::Editor::at(id) });
            main.pools.uncollect_refused = true;
            main
        }),
        ("main-pools-link".to_owned(), {
            let mut main = community(crate::community_screen::Section::Pools, None);
            pools_state(&mut main, true);
            let id = main.pools.list[0].id.clone();
            let url = "https://osu.ppy.sh/beatmapsets/2370103".to_owned();
            main.pools.screen = crate::pools_screen::Screen::Editor(crate::pools_screen::Editor { selected: Some(5), panel: crate::pools_screen::Panel::Add, query: url, untouched: false, ..crate::pools_screen::Editor::at(id) });
            let found = crate::pool_links::Found {
                set: 2370103,
                artist: "Nova Tide".to_owned(),
                title: "Glass Orchard".to_owned(),
                difficulties: [("Easy", 1.21), ("Normal", 2.04), ("Hard", 3.38), ("Insane", 4.52), ("Expert", 5.31), ("Extra", 6.02)]
                    .into_iter()
                    .enumerate()
                    .map(|(at, (version, stars))| crate::pool_links::Difficulty { id: 100 + at as u64, hash: format!("{:032x}", 900 + at), version: version.to_owned(), stars })
                    .collect(),
                picked: None,
            };
            main.pools.finding = Some(crate::pools_screen::Finding::Found(crate::pools_screen::Candidate { found, choice: Some(4), place: crate::pools_screen::Place::Slot(5), cover: Some(pool_tint(1)) }));
            main
        }),
        ("main-pools-fetching".to_owned(), {
            let mut main = community(crate::community_screen::Section::Pools, None);
            pools_state(&mut main, true);
            let id = main.pools.list[0].id.clone();
            main.pools.screen = crate::pools_screen::Screen::Editor(crate::pools_screen::Editor { selected: Some(5), panel: crate::pools_screen::Panel::Add, query: "https://osu.ppy.sh/beatmapsets/2370103#osu/5114204".to_owned(), untouched: false, ..crate::pools_screen::Editor::at(id) });
            main.pools.finding = Some(crate::pools_screen::Finding::Fetching(crate::pools_screen::Fetching {
                queue: vec!["x".to_owned()],
                total: 3,
                step: Some(crate::maps::Step::Downloading { from: "osu.direct", done: 3_250_000, total: Some(5_200_000) }),
                place: None,
                stop: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            }));
            main
        }),
        ("main-pools-refused".to_owned(), {
            let mut main = community(crate::community_screen::Section::Pools, None);
            pools_state(&mut main, true);
            let id = main.pools.list[0].id.clone();
            main.pools.screen = crate::pools_screen::Screen::Editor(crate::pools_screen::Editor { selected: None, panel: crate::pools_screen::Panel::Add, query: "https://osu.ppy.sh/beatmapsets/5#taiko/6".to_owned(), untouched: false, ..crate::pools_screen::Editor::at(id) });
            main.pools.finding = Some(crate::pools_screen::Finding::Refused("taiko".to_owned()));
            main
        }),
        ("main-pools-choose".to_owned(), {
            let mut main = community(crate::community_screen::Section::Pools, None);
            pools_state(&mut main, true);
            let id = main.pools.list[0].id.clone();
            main.pools.screen = crate::pools_screen::Screen::Editor(crate::pools_screen::Editor { choosing: true, marked: vec![1, 2, 3], bulk: Some(crate::pools_screen::Bulk::Mod), ..crate::pools_screen::Editor::at(id) });
            main
        }),
        ("main-pools-share".to_owned(), {
            let mut main = community(crate::community_screen::Section::Pools, None);
            pools_state(&mut main, true);
            let id = main.pools.list[0].id.clone();
            main.pools.screen = crate::pools_screen::Screen::Editor(crate::pools_screen::Editor { selected: None, panel: crate::pools_screen::Panel::Closed, query: String::new(), untouched: false, share: true, ..crate::pools_screen::Editor::at(id) });
            main
        }),
        ("main-pools-open".to_owned(), {
            let mut main = community(crate::community_screen::Section::Pools, None);
            pools_state(&mut main, true);
            let mut draft = main.pools.list[0].clone();
            draft.name = "Spring duel".to_owned();
            for at in [2, 4] {
                draft.slots[at].hash = Some(format!("{:032x}", 700 + at));
                draft.slots[at].measure = None;
            }
            main.pools.screen = crate::pools_screen::Screen::Open(crate::pools_screen::Opening {
                pool: draft,
                queue: Vec::new(),
                total: 0,
                step: None,
                stop: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
                running: false,
                lost: 0,
            });
            main
        }),
        ("main-pools-add".to_owned(), {
            let mut main = community(crate::community_screen::Section::Pools, None);
            pools_state(&mut main, true);
            let id = main.pools.list[0].id.clone();
            main.pools.screen = crate::pools_screen::Screen::Editor(crate::pools_screen::Editor { selected: Some(5), panel: crate::pools_screen::Panel::Add, query: "o".to_owned(), untouched: false, ..crate::pools_screen::Editor::at(id) });
            main
        }),
        ("main-pools-collection".to_owned(), {
            let mut main = community(crate::community_screen::Section::Pools, None);
            pools_state(&mut main, true);
            let id = main.pools.list[0].id.clone();
            let mut hashes: Vec<String> = main.pools.songs.as_ref().unwrap().keys().cloned().collect();
            hashes.sort();
            hashes.truncate(8);
            hashes.push("0123456789abcdef0123456789abcdef".to_owned());
            main.pools.collections = Some(vec![crate::pool_collections::Collection { origin: None, name: "Tournament picks".to_owned(), hashes }]);
            main.pools.screen = crate::pools_screen::Screen::Editor(crate::pools_screen::Editor { selected: Some(5), panel: crate::pools_screen::Panel::Add, source: crate::pools_screen::SourceTab::Collections, collection: Some(0), ..crate::pools_screen::Editor::at(id) });
            main
        }),
        ("main-pools-suggest".to_owned(), {
            let mut main = community(crate::community_screen::Section::Pools, None);
            pools_state(&mut main, true);
            let pool = &main.pools.list[0];
            let id = pool.id.clone();
            let fingerprint = pool.fingerprint();
            let used: std::collections::HashSet<String> = pool.slots.iter().filter_map(|slot| slot.hash.clone()).collect();
            let mut hashes: Vec<String> = main.pools.songs.as_ref().unwrap().keys().filter(|hash| !used.contains(*hash)).cloned().collect();
            hashes.sort();
            let maps = hashes.into_iter().take(4).enumerate().map(|(at, hash)| {
                let mut measure = pool.slots[0].measure.unwrap();
                measure.stars = 4.76 + at as f64 * 0.13;
                (hash, measure)
            }).collect();
            main.pools.suggestions = Some(crate::pools_screen::Suggestions { request: 1, pool: id.clone(), fingerprint, slot: 5, mods: crate::pools::Mod::Fm, target: Some(4.9), maps: Some(maps), offered: Some(Ok(Vec::new())), stop: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)) });
            main.pools.screen = crate::pools_screen::Screen::Editor(crate::pools_screen::Editor { selected: Some(5), panel: crate::pools_screen::Panel::Add, source: crate::pools_screen::SourceTab::Suggest, ..crate::pools_screen::Editor::at(id) });
            main
        }),
        ("main-pools-best".to_owned(), {
            let mut main = community(crate::community_screen::Section::Pools, None);
            pools_state(&mut main, true);
            let id = main.pools.list[0].id.clone();
            let mut maps: Vec<_> = main.pools.songs.as_ref().unwrap().iter().collect();
            maps.sort_by_key(|(hash, _)| *hash);
            let mut scores: Vec<_> = maps.into_iter().take(6).enumerate().map(|(at, (hash, map))| crate::community::wire::Score {
                hash: hash.clone(), artist: map.artist.clone(), title: map.title.clone(), version: map.version.clone(), pp: 410.0 - at as f64 * 23.0, beatmap_id: 1000.0 + at as f64, ..Default::default()
            }).collect();
            scores.push(crate::community::wire::Score { title: "FREEDOM DiVE".into(), artist: "xi".into(), version: "FOUR DIMENSIONS".into(), beatmap_id: 129891.0, pp: 239.0, ..Default::default() });
            main.pools.set_best(Some(&scores));
            main.pools.screen = crate::pools_screen::Screen::Editor(crate::pools_screen::Editor { selected: Some(5), panel: crate::pools_screen::Panel::Add, source: crate::pools_screen::SourceTab::Best, ..crate::pools_screen::Editor::at(id) });
            main
        }),
    ];
    states
}

fn sample_news() -> crate::news::News {
    use crate::news::{Block, Build, Change, News, Post, Story};
    let change = |title: &str, major: bool| Change { category: "Gameplay".into(), title: title.into(), major, kind: "fix".into() };
    let mut news = News {
        builds: vec![
            Build { stream: "Lazer".into(), version: "2026.921.0".into(), at: NOON - 30 * 3600, url: String::new(), changes: vec![change("Fix startup crashes for some windows users", true)] },
            Build {
                stream: "Lazer".into(),
                version: "2026.920.0".into(),
                at: NOON - 52 * 3600,
                url: String::new(),
                changes: vec![change("Add legacy style hit error bar", true), change("Use colour hit error meter by default in osu!catch HUD", false), change("Fix beatmap carousel flicker", false)],
            },
            Build { stream: "Tachyon".into(), version: "2026.918.0".into(), at: NOON - 100 * 3600, url: String::new(), changes: vec![change("Improve performance when loading chat", false)] },
        ],
        stories: vec![
            Story {
                title: "osu!mania 4K World Cup 2026: Semifinals Recap".into(),
                url: "https://osu.ppy.sh/home/news/2026-09-22-mwc4k-semifinals".into(),
                at: NOON - 11 * 3600,
                lead: "A recap of the second half of the tournament.".into(),
                image: None,
                body: crate::news::blocks_of(
                    "<p>Four teams came into the last weekend before the finals, and two of them leave with a place on the <strong>final stage</strong>.</p>\
                     <h2>Winners bracket</h2>\
                     <p>The first semifinal went the full distance: the tiebreaker was decided by a single miss in its closing stream. Every match is on the <a href=\"/wiki/en/Tournaments/MWC\">tournament's wiki page</a>.</p>\
                     <ul><li>South Korea 7 : 6 China</li><li>United States 7 : 3 Indonesia</li></ul>\
                     <blockquote><p>We practised the tiebreaker more than any other map in the pool, and it still nearly got away from us.</p></blockquote>\
                     <h2>Looking ahead</h2><p>The grand finals are played next weekend, with the mappool shown on Thursday.</p>",
                    "https://osu.ppy.sh/home/news/2026-09-22-mwc4k-semifinals",
                    crate::news::Flow::Article,
                ),
            },
            Story { title: "New Featured Artist: Exsy".into(), url: String::new(), at: NOON - 70 * 3600, lead: "A new artist joins the Featured Artist library.".into(), image: None, body: vec![Block::Text(vec![crate::news::Span::plain("A new artist joins the Featured Artist library.")])] },
            Story { title: "Project Loved: September 2026".into(), url: String::new(), at: NOON - 96 * 3600, lead: "This month's picks for Project Loved.".into(), image: None, body: vec![Block::Text(vec![crate::news::Span::plain("This month's picks for Project Loved.")])] },
        ],
        threads: Vec::new(),
        posts: vec![{
            let markup = "<a href=\"https://osu.ppy.sh/users/2\"><b>kotofey</b></a> поставил <b>первое HDDT FC</b> на карте из пула мирового кубка<br/>сыграв в 99.21% аккураси<br/><br/><a href=\"?q=%23скор\"><b>#скор</b></a>";
            Post {
                channel: "osunewsru".into(),
                name: "осу!новостник".into(),
                text: crate::news::plain(markup),
                url: "https://t.me/osunewsru/1".into(),
                at: NOON - 3 * 3600,
                image: None,
                body: crate::news::blocks_of(markup, "https://t.me/s/osunewsru", crate::news::Flow::Post),
                images: Vec::new(),
                videos: vec![crate::news::Video { thumb: None, src: Some("https://cdn4.telesco.pe/file/clip.mp4".into()), duration: "0:42".into(), link: "https://t.me/osunewsru/1".into() }],
            }
        }],
        fetched: std::collections::HashMap::new(),
    };
    for source in [crate::news::UPDATES, crate::news::STORIES] {
        news.mark(source, NOON - 600);
    }
    news.mark(&crate::news::channel_source("osunewsru"), NOON - 600);
    news
}

pub fn every_main_frame() -> Vec<(String, crate::main_screen::Main, Size)> {
    let mut out = Vec::new();
    for lang in Lang::ALL {
        for (name, main) in main_states(lang) {
            for (label, size) in SIZES {
                if label != SIZES[0].0 && name != "main-rest" && name != "main-idle" && name != "main-notifications" && name != "main-player-mini" && name != "main-community-clip-mini" && name != "main-community-feed-wide" && name != "main-pools-best" && name != "main-pools-backdrop" && name != "main-pools-errors" && name != "main-pools-tools" && name != "main-pools-slot-menu" && name != "main-pools-editor" && name != "main-pools-head" && name != "main-pools-grouped" && name != "main-pools-new" && name != "main-pools-start" && name != "main-billing-plans" && name != "main-billing-active" && name != "main-menu-feed" && name != "main-pools-conflict" && name != "main-pools-guide" && name != "main-pools-balance" && name != "main-pools-publish" && name != "main-prefs-device" && name != "main-hover" && name != "main-community-duels-calibrating" {
                    continue;
                }
                let mut frame = main.clone();
                if name == "main-idle" || name == "main-notifications" || name == "main-player-mini" || name == "main-community-clip-mini" || name == "main-community-feed-wide" || name == "main-pools-best" || name == "main-pools-editor" || name == "main-pools-head" || name == "main-pools-grouped" || name == "main-pools-new" || name == "main-pools-start" || name == "main-pools-backdrop" || name == "main-pools-errors" || name == "main-pools-tools" || name == "main-pools-slot-menu" || name == "main-billing-plans" || name == "main-billing-active" || name == "main-menu-feed" || name == "main-pools-conflict" || name == "main-pools-guide" || name == "main-pools-balance" || name == "main-pools-publish" || name == "main-prefs-device" || name == "main-hover" || name == "main-community-duels-calibrating" { frame.width = size.width; frame.height = size.height; }
                out.push((format!("{name}-{}-{label}", lang.tag()), frame, size));
            }
        }
    }
    out
}

#[cfg(feature = "gpu-tests")]
pub fn write_main(dir: &Path) -> Result<usize, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut written = 0;
    for (name, main, size) in every_main_frame() {
        let stem = dir.join(&name);
        let shot = snapshot_main(&main, size).map_err(|e| format!("{e:?}"))?;
        write_snapshot(&shot, &stem)?;
        written += 1;
    }
    Ok(written)
}

#[cfg(all(test, feature = "gpu-tests"))]
mod tests {
    use super::*;
    use iced::mouse;
    use iced::window;
    use std::time::{Duration, Instant};

    type Screen<'a> = Simulator<'a, Message>;

    fn still(ui: &mut Screen<'_>, dir: &Path, name: &str) {
        let stem = dir.join(name);
        let _ = std::fs::remove_file(written_as(&stem));
        let shot = ui.snapshot(&crate::theme::theme()).expect("a snapshot");
        let _ = shot.matches_image(&stem);
    }

    #[test]
    #[ignore]
    fn a_wheel_notch_glides_the_journal() {
        use crate::main_screen::Main;
        let Some(root) = std::env::var_os("DOSSIER_CORPUS").map(PathBuf::from) else {
            return;
        };
        let source = crate::sources::folder_at(&root).expect("replays");
        let mut settings = crate::settings::Settings::default();
        settings.sources = vec![source.clone()];
        let library = crate::library::read(&[source]);
        let main = Main::staged(crate::lang::Words::new(Lang::Ru), settings, library, Some(0));
        let backdrop = ui::backdrop_handle();
        let size = Size::new(980.0, 720.0);
        let mut screen = Simulator::with_size(settings_once(), size, main_frame(&main, &backdrop));
        screen.point_at(iced::Point::new(490.0, 690.0));
        let mut at = Instant::now() + Duration::from_secs(3600);
        let _ = screen.simulate([iced::Event::Mouse(mouse::Event::WheelScrolled { delta: mouse::ScrollDelta::Lines { x: 0.0, y: -1.0 } })]);
        for _ in 0..40 {
            at += Duration::from_micros(8_333);
            let _ = screen.simulate([iced::Event::Window(window::Event::RedrawRequested(at))]);
        }
        let offsets: Vec<f32> = screen
            .into_messages()
            .filter_map(|message| match message {
                Message::Main(crate::main_screen::Message::Strip(viewport)) => Some(viewport.absolute_offset().x),
                _ => None,
            })
            .collect();
        assert!(offsets.len() > 10, "the journal jumped instead of gliding: {offsets:?}");
        assert!(offsets.windows(2).all(|pair| pair[1] >= pair[0]), "the journal went back and forth");
    }

    #[test]
    #[ignore]
    fn a_tile_carried_to_the_edge_scrolls_the_page_in_frames() {
        let Some(dir) = std::env::var_os("DOSSIER_DRAG_FRAMES").map(PathBuf::from) else {
            return;
        };
        std::fs::create_dir_all(&dir).expect("a folder");
        let (_, main, size) = every_main_frame().into_iter().find(|(name, _, _)| name.starts_with("main-prefs-en")).expect("the settings are staged");
        let backdrop = ui::backdrop_handle();
        let mut screen = Simulator::with_size(settings_once(), size, main_frame(&main, &backdrop));
        let mut at = Instant::now() + Duration::from_secs(3600);
        let tick = Duration::from_micros(16_667);
        let redraw = |screen: &mut Screen<'_>, at: &mut Instant| {
            *at += tick;
            let _ = screen.simulate([iced::Event::Window(window::Event::RedrawRequested(*at))]);
        };
        screen.point_at(iced::Point::new(490.0, 500.0));
        let _ = screen.simulate([iced::Event::Mouse(mouse::Event::WheelScrolled { delta: mouse::ScrollDelta::Pixels { x: 0.0, y: -400.0 } })]);
        redraw(&mut screen, &mut at);
        still(&mut screen, &dir, "edge-000-scrolled");
        let tile = screen.find("Maps and cache").expect("the maps tile").visible_bounds().expect("the maps tile is on screen");
        let grip = iced::Point::new(tile.x + tile.width + 30.0, tile.center_y());
        screen.point_at(grip);
        let _ = screen.simulate([iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))]);
        let top = iced::Point::new(200.0, 150.0);
        for step in 1..=30 {
            let k = step as f32 / 30.0;
            let p = grip + (top - grip) * (k * k * (3.0 - 2.0 * k));
            screen.point_at(p);
            let _ = screen.simulate([iced::Event::Mouse(mouse::Event::CursorMoved { position: p })]);
            redraw(&mut screen, &mut at);
        }
        still(&mut screen, &dir, "edge-030-at-the-top");
        for step in 1..=90 {
            redraw(&mut screen, &mut at);
            if step % 30 == 0 {
                still(&mut screen, &dir, &format!("edge-{:03}-scrolling", 30 + step));
            }
        }
        let render = iced::Point::new(120.0, 230.0);
        for step in 1..=12 {
            let p = top + (render - top) * (step as f32 / 12.0);
            screen.point_at(p);
            let _ = screen.simulate([iced::Event::Mouse(mouse::Event::CursorMoved { position: p })]);
            redraw(&mut screen, &mut at);
        }
        for _ in 0..12 {
            redraw(&mut screen, &mut at);
        }
        still(&mut screen, &dir, "edge-150-over-render");
        let _ = screen.simulate([iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))]);
        for _ in 0..50 {
            redraw(&mut screen, &mut at);
        }
        still(&mut screen, &dir, "edge-200-landed");
        let moved: Vec<_> = screen
            .into_messages()
            .filter_map(|message| match message {
                Message::Main(crate::main_screen::Message::Prefs(crate::settings_screen::Message::Moved(what, before))) => Some((what, before)),
                _ => None,
            })
            .collect();
        assert_eq!(moved.first().map(|(what, _)| *what), Some(crate::settings_screen::Tile::Maps));
    }

    #[test]
    #[ignore]
    fn free_space_shows_the_places_in_frames() {
        let Some(dir) = std::env::var_os("DOSSIER_DRAG_FRAMES").map(PathBuf::from) else {
            return;
        };
        std::fs::create_dir_all(&dir).expect("a folder");
        let (_, main, size) = every_main_frame().into_iter().find(|(name, _, _)| name.starts_with("main-prefs-en")).expect("the settings are staged");
        let backdrop = ui::backdrop_handle();
        let mut screen = Simulator::with_size(settings_once(), size, main_frame(&main, &backdrop));
        let language = screen.find("Language").expect("the language tile").bounds();
        let empty = iced::Point::new(language.x + 380.0, language.y + 40.0);
        let mut at = Instant::now() + Duration::from_secs(3600);
        let tick = Duration::from_micros(16_667);
        screen.point_at(empty);
        let _ = screen.simulate([iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))]);
        for step in 1..=24 {
            at += tick;
            let _ = screen.simulate([iced::Event::Window(window::Event::RedrawRequested(at))]);
            if step % 8 == 0 {
                still(&mut screen, &dir, &format!("free-{step:03}-pressed"));
            }
        }
        let _ = screen.simulate([iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))]);
        for step in 1..=90 {
            at += tick;
            let _ = screen.simulate([iced::Event::Window(window::Event::RedrawRequested(at))]);
            if step % 15 == 0 {
                still(&mut screen, &dir, &format!("free-{:03}-released", 24 + step));
            }
        }
    }

    #[test]
    #[ignore]
    fn a_dragged_tile_in_frames() {
        let Some(dir) = std::env::var_os("DOSSIER_DRAG_FRAMES").map(PathBuf::from) else {
            return;
        };
        std::fs::create_dir_all(&dir).expect("a folder");
        let (_, main, size) = every_main_frame().into_iter().find(|(name, _, _)| name.starts_with("main-prefs-en")).expect("the settings are staged");
        let backdrop = ui::backdrop_handle();
        let mut screen = Simulator::with_size(settings_once(), size, main_frame(&main, &backdrop));
        let heading = screen.find("Gameplay").expect("the gameplay tile").bounds();
        let grip = iced::Point::new(heading.x + heading.width + 30.0, heading.center_y());
        let reach = iced::Vector::new(std::env::var("DOSSIER_DRAG_X").ok().and_then(|v| v.parse().ok()).unwrap_or(-518.0), std::env::var("DOSSIER_DRAG_Y").ok().and_then(|v| v.parse().ok()).unwrap_or(-124.0));
        let mut at = Instant::now() + Duration::from_secs(3600);
        let tick = Duration::from_micros(16_667);
        let redraw = |screen: &mut Screen<'_>, at: &mut Instant| {
            *at += tick;
            let _ = screen.simulate([iced::Event::Window(window::Event::RedrawRequested(*at))]);
        };
        still(&mut screen, &dir, "drag-000-rest");
        screen.point_at(grip);
        let _ = screen.simulate([iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))]);
        let steps = 48;
        for step in 1..=steps {
            let k = step as f32 / steps as f32;
            let eased = k * k * (3.0 - 2.0 * k);
            let p = grip + reach * eased;
            screen.point_at(p);
            let _ = screen.simulate([iced::Event::Mouse(mouse::Event::CursorMoved { position: p })]);
            redraw(&mut screen, &mut at);
            if step % 6 == 0 || step == 2 {
                still(&mut screen, &dir, &format!("drag-{step:03}-carry"));
            }
        }
        for step in 1..=30 {
            redraw(&mut screen, &mut at);
            if step % 10 == 0 {
                still(&mut screen, &dir, &format!("drag-{:03}-held", steps + step));
            }
        }
        let _ = screen.simulate([iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))]);
        for step in 1..=40 {
            redraw(&mut screen, &mut at);
            if step % 5 == 0 {
                still(&mut screen, &dir, &format!("drag-{:03}-land", steps + 30 + step));
            }
        }
        let moved = screen
            .into_messages()
            .any(|message| matches!(message, Message::Main(crate::main_screen::Message::Prefs(crate::settings_screen::Message::Moved(..)))));
        assert!(moved, "dropping a tile elsewhere did not move it");
    }
}

fn stage_archive(state: &mut crate::duels_screen::State, detail: bool) {
    use crate::duels::{ArchivePage, Change, Overview, RecordedRound, ResultSheet, Running, Seat, Wins, WinsBySlot};
    use crate::duels_screen::{archive::Message as A, Message::Archive};
    let mut rating = 1647;
    let calibrating = state.me.as_ref().is_some_and(|me| me.rating.calibrating);
    let rows: Vec<_> = [("hmosha",3,1,24), ("kazak1865",2,3,-17), ("Lopuhh",3,0,0), ("aeseunx",3,2,18), ("hmosha",3,1,20), ("Lopuhh",1,3,-15)]
        .into_iter().enumerate().map(|(i,(name,a,b,diff))| {
            rating -= diff;
            let (left, nick) = if calibrating && i > 1 { (4, "Witness") } else { (1, "NaumRedlo") };
            let seat = |id, name: &str, side: &str, before, delta| Seat {
                player: id, name: Some(name.into()), side: Some(side.into()),
                change: (delta != 0 && !(calibrating && id == 1)).then_some(Change { before, after: before+delta }), ..Default::default()
            };
            Running { id: format!("history-{i}"), mode: if diff==0 {"direct"} else {"rated"}.into(), state:"COMPLETED".into(),
                wins: Wins { a,b }, winner: Some(if a>b {left} else {3}), client: Some(crate::duels::Client::Stable),
                cover_set: Some(2000 + [0,4,5,1,6,2][i]), players: vec![seat(left,nick,"A",rating,diff),seat(3,name,"B",1582,-diff)],
                seconds_ago: Some([600,3600,7200,86500,91000,95000][i]), ..Default::default() }
        }).collect();
    let mut overview = Overview { player:1, rating:Some(1647), won:18, total:27,
        points:vec![1500,1524,1511,1522,1549,1537,1555,1571,1562,1551,1574,1565,1590,1583,1601,1617,1602,1622,1640,1623,1647],
        slots: [("NM1",14,17),("HR2",9,12),("DT2",13,19),("NM3",11,20),("HD2",6,14)].into_iter().map(|(s,won,total)|(s.to_owned(),WinsBySlot{won,total})).collect()
    };
    if calibrating {
        overview = Overview { player: 1, total: 2, won: 1, ..Default::default() };
    }
    let first=rows[0].clone();
    state.update(Archive(A::Open),0);
    state.update(Archive(A::Loaded(Default::default(), Ok(ArchivePage { duels:rows,overview:Some(overview),..Default::default() }))),0);
    if detail {
        let game=staged_duel("COMPLETED");
        let mut pool=game.pool.unwrap().entries;
        for entry in &mut pool {
            entry.banned_by = match entry.slot.as_str() {
                "NM1" | "HR2" => Some(1),
                "NM3" | "NM4" => Some(3),
                _ => None,
            };
        }
        let rounds = game.rounds.into_iter().map(|mut round| {
            let map=pool.iter_mut().find(|e|e.slot==round.slot).unwrap();
            map.used=true;
            map.mods = vec![map.slot[..2].to_string()];
            for (i,p) in round.scores.values_mut().enumerate(){
                p.accuracy=Some(0.9842-i as f32*0.021-round.ordinal as f32*0.002);
                p.combo=Some(1024-i as i64*152);
                p.misses=Some(1+i as u32*2);
                p.mods=vec![map.slot[..2].to_string()];
            }
            RecordedRound { round, title: map.title.clone() }
        }).collect();
        state.update(Archive(A::Select(first.clone())),0);
        state.update(Archive(A::Result(first.id,Ok(ResultSheet{duel:None,rounds,pool}))),0);

    }
}

fn staged_duels(offer: bool) -> crate::duels_screen::State {
    use crate::duels::{Deadline, Duel, Live, Me, Participant, Running, Seat, Standing, Wins};
    let seat = |player: i64, side: &str, name: &str| Seat { player, side: Some(side.into()), name: Some(name.into()), ..Default::default() };
    let running = |id: &str, a: Seat, b: Seat, wins: (u32, u32), title: Option<&str>, watching: u32| Running {
        id: id.into(), mode: "rated".into(), state: "PLAYING".into(), wins: Wins { a: wins.0, b: wins.1 }, players: vec![a, b], watching, title: title.map(Into::into), slot: title.map(|_| "DT1".into()), stars: title.map(|_| 5.95), song_seconds: title.map(|_| 216.0), ..Running::default()
    };
    let finished = |id: &str, a: Seat, b: Seat, wins: (u32, u32), ago: i64| Running { id: id.into(), state: "COMPLETED".into(), wins: Wins { a: wins.0, b: wins.1 }, players: vec![a, b], seconds_ago: Some(ago), ..Running::default() };
    let live = Live {
        running: vec![
            running("r1", seat(4, "A", "d1ce"), seat(5, "B", "aeris"), (2, 1), Some("Nihon-shiki Koukaku -OukaRanman-"), 23),
            running("r2", seat(2, "A", "kotofey"), seat(6, "B", "Mirrorwave"), (1, 1), Some("Harumodoki"), 9),
            running("r3", seat(7, "A", "mrekk"), seat(8, "B", "hmosha"), (0, 0), None, 4),
        ],
        finished: vec![
            finished("f1", seat(3, "A", "ssnowy"), seat(1, "B", "NaumRedlo"), (1, 3), 30),
            finished("f2", seat(5, "A", "aeris"), seat(2, "B", "kotofey"), (3, 2), 720),
            finished("f3", seat(6, "A", "Mirrorwave"), seat(4, "B", "d1ce"), (0, 3), 2400),
            finished("f4", seat(8, "A", "hmosha"), seat(7, "B", "mrekk"), (3, 1), 3700),
        ],
    };
    let mine = if offer {
        let at = crate::clock::format_rfc3339(NOON + 12).unwrap_or_default();
        vec![Duel {
            id: "offer".into(),
            mode: "rated".into(),
            state: "MATCH_OFFERED".into(),
            version: 2,
            participants: vec![Participant { player: 1, name: Some("NaumRedlo".into()), ..Participant::default() }, Participant { player: 3, name: Some("ssnowy".into()), ..Participant::default() }],
            actions: vec!["accept".into(), "decline".into()],
            deadlines: vec![Deadline { kind: "pair_confirm".into(), at: Some(at) }],
            ..Duel::default()
        }]
    } else {
        Vec::new()
    };
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("docs").join("mockups").join("main");
    let pictures = ["bg-astral.jpg", "bg-freedom.jpg", "bg-galactic.jpg", "bg-lucky.jpg", "bg-nevermind.jpg", "bg-sink.jpg", "bg-zenith.jpg"];
    let covers = (0..9).filter_map(|at| fixture_image(&folder.join(pictures[at % pictures.len()]), 640, None).map(|handle| (2000 + at as i64, handle))).collect();
    let banners = fixture_image(&folder.join("bg-astral.jpg"), 1280, None)
        .map(|handle| ("staged:banner-a".to_owned(), handle))
        .into_iter()
        .collect();
    crate::duels_screen::State {
        covers,
        banners,
        me: Some(Me { player: Some(1), rating: Standing { calibrating: false, played: 5, needed: 5, rating: Some(1612), rd: Some(168) }, observations: 40, won: 14, lost: 9 }),
        live,
        mine,
        player: Some(1),
        ..crate::duels_screen::State::default()
    }
}

fn staged_duel(state: &str) -> crate::duels::Duel {
    use crate::duels::{Bonus, Deadline, Duel, Entry, Meeting, Participant, Played, PoolView, Record, Room, Round, Turn, Wins};
    let maps = [
        ("NM1", "Atropos", "sasakure.UK", "LEGGENDARIA", "captin1", 6.25), ("NM2", "Empyrean", "himmel", "Extra", "Moete", 5.72),
        ("NM3", "HOT LIMIT", "T.M.Revolution", "Pata-Mon's YO SAY!", "Pata-Mon", 5.86), ("NM4", "Space Pirates", "Waterflame", "Galactic Thieves", "ItzShadowCraft", 5.88),
        ("HD2", "Kurage", "BLU-SWING", "pink jellyfish", "FuJu", 5.90), ("HR2", "Harumodoki", "Pastel*Palettes", "Elegiac", "Zawajiro", 5.90),
        ("DT1", "Nihon-shiki Koukaku -OukaRanman-", "ETIA.", "yuyu's Expert", "yuyu", 6.04), ("DT2", "reach for your victory!!!", "AAAA", "basherman's extra!!!", "basherman", 5.99),
        ("TB", "LONG LIVE THE KING", "fur:trash", "Extra", "-Links", 5.97),
    ];
    let entries = maps.iter().enumerate().map(|(at, (slot, title, artist, version, mapper, stars))| Entry {
        slot: (*slot).into(), beatmap_id: 1000 + at as i64, beatmapset_id: Some(2000 + at as i64), stars: Some(*stars), title: Some((*title).into()), artist: Some((*artist).into()),
        version: Some((*version).into()), mapper: Some((*mapper).into()), song_seconds: (*slot == "TB").then_some(318.0), ..Entry::default()
    }).collect();
    let at = crate::clock::format_rfc3339(NOON + 64);
    let me = Participant { player: 1, name: Some("NaumRedlo".into()), side: Some("A".into()), connection: "present".into(), ..Participant::default() };
    let them = Participant { player: 3, name: Some("ssnowy".into()), side: Some("B".into()), connection: "present".into(), ..Participant::default() };
    let turn = |turn: u32, kind: &str, slot: &str, by: i64| Turn { turn, kind: kind.into(), slot: slot.into(), by: Some(by), automatic: false };
    let meeting = Meeting {
        players: [
            ("1".to_owned(), Record { rating: Some(1612), rd: Some(168), won: 14, lost: 9, cover: Some("staged:banner-a".into()) }),
            ("3".to_owned(), Record { rating: Some(1584), rd: Some(142), won: 11, lost: 8, cover: None }),
        ].into_iter().collect(),
        between: [("1".to_owned(), 3), ("3".to_owned(), 2)].into_iter().collect(),
    };
    let mut duel = Duel {
        id: "staged".into(), mode: "rated".into(), state: state.into(), version: 7, participants: vec![me, them],
        deadlines: vec![Deadline { kind: "draft".into(), at }], pool: Some(PoolView { manifest: "m".into(), entries }),
        room: Some(Room { name: "Dossier: NaumRedlo и ssnowy".into(), match_id: Some(114_482_093), password: Some("kx4Rv0aZ".into()) }),
        meeting: Some(meeting),
        ..Duel::default()
    };
    let scores = |a: i64, b: i64| [("1".to_owned(), Played { score: a, ..Played::default() }), ("3".to_owned(), Played { score: b, ..Played::default() })].into_iter().collect();
    match state {
        "GENERATING_POOL" => {
            duel.deadlines.clear();
            duel.actions = vec!["surrender".into()];
            duel.pool = None;
            duel.room = None;
        }
        "WAITING_PLAYERS" => {
            duel.deadlines = vec![Deadline { kind: "room_join".into(), at: crate::clock::format_rfc3339(NOON + 199) }];
            duel.actions = vec!["reinvite".into(), "surrender".into()];
            duel.pool = None;
        }
        "DRAFTING" => {
            duel.draft = vec![turn(0, "ban", "NM3", 1), turn(1, "ban", "HR2", 3), turn(2, "ban", "NM2", 1)];
            duel.actions = Vec::new();
        }
        "WAITING_READY" | "PLAYING" => {
            duel.wins = Wins { a: 2, b: 1 };
            duel.rounds = vec![Round { ordinal: 4, slot: "DT1".into(), state: "playing".into(), picked_by: Some(3), ..Round::default() }];
            duel.actions = if state == "WAITING_READY" { vec!["ready".into(), "surrender".into()] } else { vec!["surrender".into()] };
            if state == "WAITING_READY" {
                duel.participants[0].connection = "ready".into();
            } else {
                duel.participants[0].connection = "playing".into();
                duel.participants[1].connection = "playing".into();
                if let Some(entry) = duel.pool.as_mut().and_then(|pool| pool.entries.iter_mut().find(|entry| entry.slot == "DT1")) {
                    entry.song_seconds = Some(116.0);
                }
            }
        }
        "COMPLETED" => {
            duel.wins = Wins { a: 3, b: 1 };
            duel.winner = Some(1);
            duel.rounds = vec![
                Round { ordinal: 1, slot: "NM2".into(), winner: Some(1), picked_by: Some(3), scores: scores(812_440, 790_115), ..Round::default() },
                Round { ordinal: 2, slot: "HD2".into(), winner: Some(3), picked_by: Some(1), scores: scores(655_902, 701_330), ..Round::default() },
                Round { ordinal: 3, slot: "DT2".into(), winner: Some(1), picked_by: Some(3), scores: scores(744_018, 612_774), ..Round::default() },
                Round { ordinal: 4, slot: "DT1".into(), winner: Some(1), picked_by: Some(1), scores: scores(690_551, 688_902), ..Round::default() },
            ];
            duel.bonus = Some(Bonus { state: "offered".into(), consents: Vec::new(), winner: None });
            duel.actions = vec!["bonus".into()];
            duel.rating = Some(crate::duels::Projection { before: 1612, after: 1635 });
            duel.deadlines = vec![
                Deadline { kind: "bonus_tb".into(), at: crate::clock::format_rfc3339(NOON + 48) },
                Deadline { kind: "room_linger".into(), at: crate::clock::format_rfc3339(NOON + 252) },
            ];
        }
        _ => {}
    }
    duel
}
