use std::time::{Duration, Instant};

use dossier_native::first_run::{FirstRun, Message, REVEAL};
use dossier_native::gallery;
use iced::Size;

fn settle(flow: &mut FirstRun) {
    std::thread::sleep(REVEAL + Duration::from_millis(80));
    let _ = flow.update(Message::Tick(Instant::now()));
}

#[test]
fn a_page_turn_moves_for_a_moment_and_then_rests() {
    dossier_native::sources::stage();
    let (mut flow, _) = FirstRun::new();
    let _ = flow.update(Message::Looked(vec![]));
    let _ = flow.update(Message::Tick(Instant::now()));
    assert!(flow.moving(), "a fresh page reveals itself");
    settle(&mut flow);
    assert!(!flow.moving(), "a revealed page asks for no more frames");
    let _ = flow.update(Message::Continue);
    let _ = flow.update(Message::Tick(Instant::now()));
    assert!(flow.moving(), "turning the page starts the reveal again");
    settle(&mut flow);
    assert!(!flow.moving());
}

#[test]
fn the_reveal_changes_the_picture_and_then_stops_changing_it() {
    dossier_native::sources::stage();
    let (mut flow, _) = FirstRun::new();
    let _ = flow.update(Message::Looked(vec![]));
    let _ = flow.update(Message::Continue);
    let _ = flow.update(Message::Tick(Instant::now()));
    let size = Size::new(980.0, 720.0);
    let early = gallery::snapshot(&flow, size).expect("a frame");
    let stem = std::env::temp_dir().join("dossier-motion-early");
    let _ = std::fs::remove_file(gallery::written_as(&stem));
    early.matches_image(&stem).expect("written");
    settle(&mut flow);
    let late = gallery::snapshot(&flow, size).expect("a frame");
    assert!(!late.matches_image(&stem).expect("compared"), "the settled frame differs from the first one");
    let again = gallery::snapshot(&flow, size).expect("a frame");
    let rest = std::env::temp_dir().join("dossier-motion-rest");
    let _ = std::fs::remove_file(gallery::written_as(&rest));
    late.matches_image(&rest).expect("written");
    assert!(again.matches_image(&rest).expect("compared"), "once settled, the frame holds still");
}

#[test]
fn switching_language_keeps_the_brand_visible_and_stationary() {
    use dossier_native::{first_run::LANGUAGE_FADE, lang::Lang, ui};
    let (_, mut flow) = gallery::states(Lang::En).into_iter().find(|(name, _)| name == "language").unwrap();
    let size = Size::new(980.0, 720.0);
    let backdrop = ui::backdrop_handle();
    let brand = {
        let mut sim = iced_test::Simulator::with_size(dossier_native::settings(), size, gallery::frame(&flow, &backdrop));
        sim.find("Dossier").unwrap().bounds()
    };
    let dir = tempfile::tempdir().unwrap();
    let frame = |flow: &FirstRun, name: &str| {
        let shot = gallery::snapshot(flow, size).unwrap();
        let path = gallery::write_snapshot(&shot, &dir.path().join(name)).unwrap();
        let image = image::open(path).unwrap();
        let scale = image.height() as f32 / size.height;
        let top = (brand.center_y() - ui::EMBLEM / 2.0 - 2.0) * scale;
        image.crop_imm(0, top as u32, image.width(), ((ui::EMBLEM + 4.0) * scale) as u32).to_rgba8()
    };
    let initial = frame(&flow, "before");
    let _ = flow.update(Message::PickLang(Lang::Ru));
    let start = Instant::now();
    let _ = flow.update(Message::Tick(start + LANGUAGE_FADE / 2));
    assert!(initial == frame(&flow, "middle"), "brand flashed during the language transition");
    let _ = flow.update(Message::Tick(start + LANGUAGE_FADE));
    assert_eq!(flow.words.lang(), Lang::Ru);
    assert!(initial == frame(&flow, "after"), "brand moved after the language transition");
}
