use std::path::PathBuf;

use dossier_native::{gallery, lang::Lang, ui};
use iced::Size;

fn main() -> Result<(), String> {
    std::env::set_var("ICED_TEST_BACKEND", "wgpu");
    let mut args = std::env::args().skip(1);
    let name = args.next().unwrap_or_else(|| "main-prefs".to_owned());
    let out = args.next().map(PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join("dossier-gpu"));
    let lang = match std::env::var("DOSSIER_PREVIEW_LANG").as_deref() {
        Ok("en-US") => Lang::En,
        Ok("ru-RU") | Err(_) => Lang::Ru,
        Ok(other) => return Err(format!("Unsupported preview language: {other}")),
    };
    let (_, mut main) = gallery::main_states(lang).into_iter()
        .find(|(candidate, _)| candidate == &name)
        .ok_or_else(|| format!("Unknown gallery frame: {name}"))?;
    if let Ok(page) = std::env::var("DOSSIER_PREVIEW_PREFS") {
        use dossier_native::settings_screen::Page;
        main.prefs_page = Page::saved(&page);
        main.side = main.prefs_page.side();
        main.skin_faces.insert(PathBuf::new(), iced::widget::image::Handle::from_rgba(160, 160, dossier_native::settings::own_skin_picture(160)));
    }
    let size = std::env::var("DOSSIER_PREVIEW_SIZE").ok().and_then(|said| {
        let (wide, high) = said.split_once('x')?;
        Some(Size::new(wide.parse().ok()?, high.parse().ok()?))
    }).unwrap_or(Size::new(980.0, 720.0));
    main.width = size.width;
    main.height = size.height;
    if std::env::var("DOSSIER_PREVIEW_FREE").is_ok() {
        main.behind_fade = iced::Animation::new(false);
    }
    let action = args.next();
    let shot = if let Some(action) = action {
        use iced::{Event, Point, mouse, window};
        ui::set_auto_scale(ui::auto_scale_for(1080.0));
        let factor = ui::scale_of(main.settings.ui_scale);
        let viewport = ui::viewport_at(size, 1.0, factor);
        main.width = viewport.width;
        main.height = viewport.height;
        let backdrop = ui::backdrop_handle();
        let mut screen = iced_test::Simulator::with_size(dossier_native::settings(), size, ui::scaled(gallery::main_frame(&main, &backdrop), factor));
        let coords: Vec<f32> = args.map(|arg| arg.parse().expect("coordinate")).collect();
        if action == "after" && coords.len() == 1 && (0.0..=10_000.0).contains(&coords[0]) {
            screen.simulate([Event::Window(window::Event::RedrawRequested(std::time::Instant::now()))]);
            std::thread::sleep(std::time::Duration::from_secs_f32(coords[0] / 1_000.0));
        } else if action == "scroll-drag" && coords.len() == 5 {
            screen.point_at(Point::new(450.0, 400.0));
            screen.simulate([Event::Mouse(mouse::Event::WheelScrolled { delta: mouse::ScrollDelta::Pixels { x: 0.0, y: -coords[0] } })]);
            let start = std::time::Instant::now();
            for n in 0..60 {
                screen.simulate([Event::Window(window::Event::RedrawRequested(start + std::time::Duration::from_millis(n * 16)))]);
            }
            screen.point_at(Point::new(coords[1], coords[2]));
            screen.simulate([Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))]);
            let position = Point::new(coords[3], coords[4]);
            screen.point_at(position);
            screen.simulate([Event::Mouse(mouse::Event::CursorMoved { position })]);
        } else if action == "drag" && coords.len() == 4 {
            screen.point_at(Point::new(coords[0], coords[1]));
            screen.simulate([Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))]);
            let position = Point::new(coords[2], coords[3]);
            screen.point_at(position);
            screen.simulate([Event::Mouse(mouse::Event::CursorMoved { position })]);
        } else if action == "hover" && coords.len() == 2 {
            let position = Point::new(coords[0], coords[1]);
            screen.point_at(position);
            screen.simulate([Event::Mouse(mouse::Event::CursorMoved { position })]);
            screen.simulate([Event::Window(window::Event::RedrawRequested(std::time::Instant::now()))]);
            std::thread::sleep(std::time::Duration::from_millis(700));
        } else if action == "scroll" {
            screen.point_at(Point::new(coords.get(1).copied().unwrap_or(450.0), coords.get(2).copied().unwrap_or(400.0)));
            screen.simulate([Event::Mouse(mouse::Event::WheelScrolled { delta: mouse::ScrollDelta::Pixels { x: 0.0, y: -coords.first().copied().unwrap_or(350.0) } })]);
        } else { return Err("Use after milliseconds, drag x y to-x to-y, hover x y, scroll pixels [x y], or scroll-drag pixels x y to-x to-y".into()); }
        let start = std::time::Instant::now();
        for n in 0..60 {
            screen.simulate([Event::Window(window::Event::RedrawRequested(start + std::time::Duration::from_millis(n * 16)))]);
        }
        screen.snapshot(&dossier_native::theme::theme()).map_err(|e| format!("{e:?}"))?
    } else {
        gallery::snapshot_main(&main, size).map_err(|error| format!("{error:?}"))?
    };
    let file = gallery::write_snapshot(&shot, &out.join(format!("{name}-{}-{}", lang.tag(), size.width as u32)))?;
    println!("{}", file.display());
    Ok(())
}
