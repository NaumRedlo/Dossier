use dossier_native::first_run::Message;
use dossier_native::gallery;
use dossier_native::lang::Lang;
use iced::Point;
use iced_test::Simulator;

fn flow(name: &str) -> dossier_native::first_run::FirstRun {
    gallery::states(Lang::En)
        .into_iter()
        .find(|(n, _)| n == name)
        .map(|(_, f)| f)
        .expect("a staged state")
}

#[test]
fn a_click_on_the_edge_of_a_button_presses_it() {
    let staged = flow("folder-stable");
    let backdrop = dossier_native::ui::backdrop_handle();
    let mut ui = Simulator::with_size(dossier_native::settings(), iced::Size::new(980.0, 720.0), gallery::frame(&staged, &backdrop));
    let target = ui.find("Use this").expect("the button's label");
    let bounds = target.bounds();
    ui.point_at(Point::new(bounds.x - 8.0, bounds.y + bounds.height / 2.0));
    let _ = ui.simulate(iced_test::simulator::click());
    let messages: Vec<_> = ui.into_messages().collect();
    assert!(
        messages.iter().any(|m| matches!(m, dossier_native::Message::FirstRun(Message::Continue))),
        "a click beside the label, inside the button, produced {messages:?}"
    );
}

#[test]
fn a_click_on_the_label_presses_it() {
    let staged = flow("folder-stable");
    let backdrop = dossier_native::ui::backdrop_handle();
    let mut ui = Simulator::with_size(dossier_native::settings(), iced::Size::new(980.0, 720.0), gallery::frame(&staged, &backdrop));
    let _ = ui.click("Use this").expect("clicked");
    let messages: Vec<_> = ui.into_messages().collect();
    assert!(messages.iter().any(|m| matches!(m, dossier_native::Message::FirstRun(Message::Continue))), "{messages:?}");
}

#[test]
fn a_missing_ffmpeg_offers_a_download_and_a_way_past() {
    let staged = flow("checks-ffmpeg-missing");
    let backdrop = dossier_native::ui::backdrop_handle();
    let mut ui = Simulator::with_size(dossier_native::settings(), iced::Size::new(980.0, 720.0), gallery::frame(&staged, &backdrop));
    assert!(ui.find("Where to download").is_err(), "the link belongs to a failed download, not to a missing ffmpeg");
    let _ = ui.click("Install FFmpeg").expect("clicked");
    let messages: Vec<_> = ui.into_messages().collect();
    assert!(messages.iter().any(|m| matches!(m, dossier_native::Message::FirstRun(Message::Download))), "{messages:?}");

    let mut ui = Simulator::with_size(dossier_native::settings(), iced::Size::new(980.0, 720.0), gallery::frame(&staged, &backdrop));
    let _ = ui.click("Continue anyway").expect("clicked");
    let messages: Vec<_> = ui.into_messages().collect();
    assert!(messages.iter().any(|m| matches!(m, dossier_native::Message::FirstRun(Message::Finish))), "{messages:?}");
}

#[test]
fn while_ffmpeg_downloads_there_is_no_second_download_button() {
    let staged = flow("checks-ffmpeg-downloading");
    let backdrop = dossier_native::ui::backdrop_handle();
    let mut ui = Simulator::with_size(dossier_native::settings(), iced::Size::new(980.0, 720.0), gallery::frame(&staged, &backdrop));
    assert!(ui.find("Install FFmpeg").is_err());
    assert!(ui.find("Continue anyway").is_ok());
}

fn main_state(name: &str) -> dossier_native::main_screen::Main {
    gallery::main_states(Lang::En)
        .into_iter()
        .find(|(n, _)| n == name)
        .map(|(_, m)| m)
        .expect("a staged main screen")
}

#[test]
fn the_three_words_and_the_frames_answer_to_clicks() {
    use dossier_native::main_screen::{Message as M, Overlay};
    let staged = main_state("main-rest");
    let backdrop = dossier_native::ui::backdrop_handle();
    let mut ui = Simulator::with_size(dossier_native::settings(), iced::Size::new(980.0, 720.0), gallery::main_frame(&staged, &backdrop));
    let _ = ui.click("Settings").expect("clicked");
    let messages: Vec<_> = ui.into_messages().collect();
    assert!(messages.iter().any(|m| matches!(m, dossier_native::Message::Main(M::Show(Overlay::Settings)))), "{messages:?}");

    let mut ui = Simulator::with_size(dossier_native::settings(), iced::Size::new(980.0, 720.0), gallery::main_frame(&staged, &backdrop));
    let _ = ui.click("FREEDOM DiVE").expect("clicked");
    let messages: Vec<_> = ui.into_messages().collect();
    assert!(messages.iter().any(|m| matches!(m, dossier_native::Message::Main(M::Head(_)))), "a click on a map set produced {messages:?}");
}

#[test]
fn the_worker_is_a_tile_of_the_bot_settings_and_its_switch_answers() {
    use dossier_native::main_screen::Message as M;
    use dossier_native::settings_screen::{Message as P, Side};
    let staged = main_state("main-worker");
    let backdrop = dossier_native::ui::backdrop_handle();
    let mut ui = Simulator::with_size(dossier_native::settings(), iced::Size::new(980.0, 720.0), gallery::main_frame(&staged, &backdrop));
    let _ = ui.click("Accept tasks from the bot").expect("clicked");
    let messages: Vec<_> = ui.into_messages().collect();
    assert!(messages.iter().any(|m| matches!(m, dossier_native::Message::Main(M::Prefs(P::Worker(false))))), "{messages:?}");

    let mut app = main_state("main-prefs");
    app.side_open = iced::Animation::new(true);
    let mut ui = Simulator::with_size(dossier_native::settings(), iced::Size::new(980.0, 720.0), gallery::main_frame(&app, &backdrop));
    assert!(ui.find("Accept tasks from the bot").is_err());
    let _ = ui.click(iced::widget::Id::new("side-bot-side")).expect("clicked");
    let messages: Vec<_> = ui.into_messages().collect();
    assert!(messages.iter().any(|m| matches!(m, dossier_native::Message::Main(M::Prefs(P::Side(Side::Bot))))), "{messages:?}");
}

#[test]
fn the_wheel_over_the_carousel_walks_the_replays() {
    use dossier_native::main_screen::Message as M;
    use iced::mouse;
    let staged = main_state("main-rest");
    let backdrop = dossier_native::ui::backdrop_handle();
    let size = iced::Size::new(980.0, 720.0);
    let mut ui = Simulator::with_size(dossier_native::settings(), size, gallery::main_frame(&staged, &backdrop));
    ui.point_at(Point::new(160.0, 520.0));
    let _ = ui.simulate(vec![iced::Event::Mouse(mouse::Event::WheelScrolled { delta: mouse::ScrollDelta::Lines { x: 0.0, y: -1.0 } })]);
    let messages: Vec<_> = ui.into_messages().collect();
    assert!(messages.iter().any(|m| matches!(m, dossier_native::Message::Main(M::Wheel(lines)) if *lines < 0.0)), "the wheel produced {messages:?}");
}

#[test]
fn a_staged_screen_saves_its_settings_away_from_the_real_ones() {
    use dossier_native::main_screen::Message as M;
    use dossier_native::settings_screen::{Message as P, Side};
    let real = std::path::PathBuf::from(std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).expect("a home")).join(".dossier");
    let mut app = main_state("main-prefs");
    let kept = dossier_native::settings::path();
    assert!(!kept.starts_with(&real), "a staged screen keeps its settings in {}", kept.display());
    let _ = app.update(M::Prefs(P::Side(Side::App)));
    let _ = app.update(M::Prefs(P::Side(Side::Bot)));
    let written = std::fs::read_to_string(&kept).expect("the staged settings were written");
    assert!(written.contains("\"settings_tab\": \"account\""), "{written}");
}

#[test]
fn sign_in_accepts_an_early_click_and_ignores_a_reply_after_leaving() {
    use dossier_native::first_run::{Pairing, Step};
    let mut staged = flow("device");
    let _ = staged.update(Message::Continue);
    assert_eq!(staged.step, Step::Bot);
    assert!(matches!(staged.pairing, Pairing::Asking));
    let backdrop = dossier_native::ui::backdrop_handle();
    let mut ui = Simulator::with_size(dossier_native::settings(), iced::Size::new(980.0, 720.0), gallery::frame(&staged, &backdrop));
    let _ = ui.click(staged.words.t("sign-in-osu").as_str()).unwrap();
    assert!(ui.into_messages().any(|m| matches!(m, dossier_native::Message::FirstRun(Message::OpenOsu))));
    let _ = staged.update(Message::OpenOsu);
    assert!(matches!(staged.pairing, Pairing::Opening));
    let _ = staged.update(Message::Back);
    let _ = staged.update(Message::PairAsked(Ok(("test".into(), true))));
    assert!(matches!(staged.pairing, Pairing::Idle));
}

#[test]
fn analysis_can_finish_on_another_page_without_reenabling_a_client() {
    let mut staged = flow("folder-both");
    let mut source = staged.sources[0].clone();
    let _ = staged.update(Message::Switch(0, false));
    let _ = staged.update(Message::Progress(source.clone(), Some(256)));
    let _ = staged.update(Message::Continue);
    assert_eq!(staged.step, dossier_native::first_run::Step::Device);
    source.replay_count = 123;
    let _ = staged.update(Message::Progress(source, None));
    assert_eq!(staged.sources[0].replay_count, 123);
    assert!(!staged.sources[0].on);
    assert!(staged.counting.is_empty());
}

#[test]
fn language_changes_whole_labels_and_survives_immediate_continue() {
    let mut staged = flow("language");
    let _ = staged.update(Message::PickLang(Lang::Ru));
    let _ = staged.update(Message::Tick(std::time::Instant::now() + std::time::Duration::from_millis(160)));
    assert_eq!(staged.words.t("continue"), "Продолжить");
    let _ = staged.update(Message::PickLang(Lang::En));
    let _ = staged.update(Message::Continue);
    assert_eq!(staged.words.t("browse"), "Browse");
}

#[test]
fn an_installed_ffmpeg_is_available_immediately() {
    use dossier_native::{ffmpeg::Step, main_screen::Message as M};
    let mut app = main_state("main-prefs");
    app.ffmpeg = None;
    let path = std::path::PathBuf::from("/test/ffmpeg");
    let _ = app.update(M::FfmpegInstall(Step::Done(path.clone())));
    assert_eq!(app.ffmpeg, Some(path));
}

#[test]
fn the_wizard_reports_each_client_in_place_and_only_the_engine_version() {
    let mut staged = flow("folder-both");
    let mut source = staged.sources[1].clone();
    source.maps = Some(321);
    let _ = staged.update(Message::Progress(source, Some(321)));
    let backdrop = dossier_native::ui::backdrop_handle();
    let size = iced::Size::new(980.0, 720.0);
    let mut ui = Simulator::with_size(dossier_native::settings(), size, gallery::frame(&staged, &backdrop));
    assert!(ui.find("Choose which client folders to index").is_ok());
    assert!(ui.find("Analyzing game folder…").is_err());
    assert_eq!(staged.sources[1].maps, Some(321));
    assert_ne!(staged.sources[0].maps, Some(321));
    let done = flow("done");
    let mut ui = Simulator::with_size(dossier_native::settings(), size, gallery::frame(&done, &backdrop));
    assert!(ui.find("0.89.4").is_ok());
    assert!(ui.find("0.89.4, Latest build").is_err());
}
