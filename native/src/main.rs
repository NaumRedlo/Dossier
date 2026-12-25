#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(feature = "gpu-tests")]
use dossier_native::gallery;
use dossier_native::{settings, App, WINDOW};
use iced::{window, Size};

fn requested_replay(arg: Option<&String>) -> dossier_native::library::Entry {
    let path = std::path::Path::new(arg.map(String::as_str).unwrap_or_default());
    dossier_native::library::open_replay(path).unwrap_or_else(|| {
        eprintln!("could not read replay {}", path.display());
        std::process::exit(1)
    })
}

fn or_exit<T>(result: Result<T, String>) -> T {
    result.unwrap_or_else(|why| {
        eprintln!("{why}");
        std::process::exit(1)
    })
}

fn main() -> iced::Result {
    dossier_native::crash::install();
    let args: Vec<String> = std::env::args().collect();
    #[cfg(feature = "gpu-tests")]
    if let Some(at) = args.iter().position(|a| a == "--gallery") {
        let dir = args.get(at + 1).cloned().unwrap_or_else(|| "gallery".to_owned());
        match gallery::write(std::path::Path::new(&dir)).and_then(|n| gallery::write_main(std::path::Path::new(&dir)).map(|m| n + m)) {
            Ok(n) => println!("{n} frames in {dir}"),
            Err(why) => {
                eprintln!("{why}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    if let Some(at) = args.iter().position(|a| a == "--icons") {
        let dir = args.get(at + 1).cloned().unwrap_or_else(|| "assets/icon".to_owned());
        match dossier_native::icon::write(std::path::Path::new(&dir)) {
            Ok(n) => println!("{n} icons in {dir}"),
            Err(why) => {
                eprintln!("{why}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    dossier_native::frames::start();
    if let Some(rehearsal) = dossier_native::Rehearsal::from_args(&args) {
        let _ = dossier_native::REHEARSAL.set(rehearsal);
    }
    #[cfg(feature = "gpu-tests")]
    if let Some(at) = args.iter().position(|a| a == "--shot") {
        let root = std::path::PathBuf::from(args.get(at + 1).cloned().unwrap_or_else(|| ".".to_owned()));
        let out = std::path::PathBuf::from(args.get(at + 2).cloned().unwrap_or_else(|| "main.png".to_owned()));
        let lang = if args.iter().any(|a| a == "--ru") { dossier_native::lang::Lang::Ru } else { dossier_native::lang::Lang::En };
        if let Err(why) = gallery::shot_folder(&root, lang, &out) {
            eprintln!("{why}");
            std::process::exit(1);
        }
        return Ok(());
    }
    if let Some(at) = args.iter().position(|a| a == "--render") {
        let entry = requested_replay(args.get(at + 1));
        let (Some(map), Some(ffmpeg)) = (&entry.map, dossier_native::checks::ffmpeg_on_path()) else {
            eprintln!("no map on disk or no ffmpeg");
            std::process::exit(1);
        };
        let out = std::env::temp_dir().join(dossier_native::render::file_name(&entry.player, &map.line()));
        let said = dossier_native::settings::Settings::load();
        dossier_native::render::share_cpu(std::env::var("DOSSIER_CPU").ok().and_then(|share| share.parse().ok()).unwrap_or(said.cpu_share));
        let height: u32 = std::env::var("DOSSIER_RENDER_HEIGHT").ok().and_then(|h| h.parse().ok()).unwrap_or(1080);
        let ask = dossier_native::render::Ask {
            replay: entry.path.clone(),
            map: map.file.clone(),
            map_hash: entry.map_hash.clone(),
            ffmpeg,
            out,
            size: ((height * 16 / 9 + 1) & !1, height),
            fps: std::env::var("DOSSIER_RENDER_FPS").ok().and_then(|f| f.parse().ok()).unwrap_or(60),
            crf: 20,
            max_bytes: None,
            skin: said.skin.clone(),
            music_level: said.music_level,
            duck_music: true,
            hitsound_level: said.hitsound_level,
            play: dossier_native::render::Play::of(&said),
            rivals: Vec::new(),
            rivals_from: None,
            gpu: false,
        };
        println!("skin {:?} · {:?}", ask.skin, ask.play);
        let started = std::time::Instant::now();
        let mut saved = false;
        dossier_native::render::perform(ask, &mut |step| {
            println!("{:>7.2?} {step:?}", started.elapsed());
            if let dossier_native::render::Step::Failed(why) = &step {
                eprintln!("{why}");
            }
            saved |= matches!(step, dossier_native::render::Step::Saved(..));
            true
        });
        if !saved {
            std::process::exit(1);
        }
        return Ok(());
    }
    if let Some(at) = args.iter().position(|a| a == "--frame") {
        let entry = requested_replay(args.get(at + 1));
        let when: f64 = args.get(at + 2).and_then(|t| t.parse().ok()).unwrap_or(10_000.0);
        let out = std::path::PathBuf::from(args.get(at + 3).cloned().unwrap_or_else(|| "frame.png".to_owned()));
        let Some(map) = &entry.map else {
            eprintln!("no map on disk");
            std::process::exit(1);
        };
        let said = dossier_native::settings::Settings::load();
        if args.get(at + 2).map(String::as_str) == Some("list") {
            for (when, what) in or_exit(dossier_native::render::verdicts(&entry.path, &map.file, &entry.map_hash)) {
                println!("{when:>9.0} ms  {what}");
            }
            return Ok(());
        }
        let png = or_exit(dossier_native::render::still(&entry.path, &map.file, &entry.map_hash, said.skin.as_deref(), said.hud, when, (1280, 720)));
        or_exit(std::fs::write(&out, png).map_err(|why| format!("{}: {why}", out.display())));
        println!("{} at {when} ms", out.display());
        return Ok(());
    }

    if args.iter().any(|a| a == "--skins") {
        let settings = dossier_native::settings::Settings::load();
        let started = std::time::Instant::now();
        let found = dossier_native::settings::hunt_skins_except(&settings.sources, &settings.own_skins, &settings.removed_skins);
        println!("{} skins, {:.1?}", found.len(), started.elapsed());
        for path in &found {
            let what = if dossier_native::settings::is_skin_file(path) { "osk" } else { "folder" };
            let sounds = dossier_audio::SamplePack::load(path);
            println!(
                "  {what} · {} · {} sounds of its own, {} not taken · {}",
                dossier_native::settings::skin_name(path),
                sounds.len(),
                sounds.unused().len(),
                path.display()
            );
            if args.iter().any(|a| a == "--loud") {
                println!("    not taken: {}", sounds.unused().join(", "));
            }
        }
        return Ok(());
    }

    if let Some(at) = args.iter().position(|a| a == "--library") {
        let root = std::path::PathBuf::from(args.get(at + 1).cloned().unwrap_or_else(|| ".".to_owned()));
        let Some(source) = dossier_native::sources::folder_at(&root) else {
            eprintln!("no replays in {}", root.display());
            std::process::exit(1);
        };
        let started = std::time::Instant::now();
        let library = dossier_native::library::read(&[source]);
        let with_map = library.entries.iter().filter(|e| e.map.is_some()).count();
        println!("{} replays, {} with their map, {} maps indexed, {:.1?}", library.entries.len(), with_map, library.maps, started.elapsed());
        for entry in library.entries.iter().take(8) {
            println!(
                "  {} · {} · {} · {:.2}% · {} · {} · {}",
                entry.played_at,
                entry.player,
                entry.map_line().unwrap_or_else(|| format!("? {}", entry.map_hash.chars().take(8).collect::<String>())),
                entry.accuracy,
                entry.grade.letter(),
                entry.outcome.mark(),
                entry.mods.join("")
            );
        }
        return Ok(());
    }
    dossier_native::checks::lend_ffmpeg_to_path();
    if dossier_native::REHEARSAL.get().is_none() && !settings::first_run() && dossier_native::updates::on_launch(&settings::Settings::load()) {
        return Ok(());
    }
    let _alone = match (dossier_native::REHEARSAL.get().is_none() && std::env::var_os("DOSSIER_BESIDE").is_none()).then(dossier_native::instance::claim) {
        Some(dossier_native::instance::Claim::Theirs) => return Ok(()),
        Some(dossier_native::instance::Claim::Ours(guard)) => Some(guard),
        None => None,
    };
    if _alone.is_some() {
        std::thread::spawn(|| {
            if let Err(why) = dossier_native::desktop::register() {
                eprintln!("dossier: desktop entry: {why}");
                dossier_native::crash::note(&format!("desktop entry: {why}"));
            }
        });
    }
    iced::application(App::boot, App::update, App::view)
        .title("Dossier")
        .settings(settings())
        .window(dossier_native::desktop::window(window::Settings {
            size: std::env::var("DOSSIER_WINDOW")
                .ok()
                .and_then(|said| {
                    let (w, h) = said.split_once('x')?;
                    Some(Size::new(w.trim().parse().ok()?, h.trim().parse().ok()?))
                })
                .unwrap_or(WINDOW),
            min_size: Some(Size::new(760.0, 560.0)),
            icon: dossier_native::icon::window(),
            position: window::Position::Centered,
            exit_on_close_request: false,
            ..window::Settings::default()
        }))
        .theme(App::theme)
        .subscription(App::subscription)
        .run()
}
