#[cfg(feature = "gpu-tests")]
#[test]
#[ignore = "renders the expanded worker timeline with a GPU"]
fn worker_upload_timeline() {
    use crate::worker::{journal, Step};
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::Ru)
        .into_iter().find(|(name, _)| name == "main-worker").unwrap();
    main.prefs_page = crate::settings_screen::Page::Worker;
    main.worker_journal = journal::Journal::default();
    main.worker_journal.expanded = true;
    let title = "NaumRedlo — yaseta - Bluenation [Grace]";
    let start = std::time::Instant::now();
    for (ms, key, detail, progress) in [
        (0, "worker-taken", "", None),
        (12, "worker-getting-replay", "56 KiB", None),
        (620, "worker-map-cache", "", None),
        (630, "worker-map-local", "", None),
        (710, "worker-map-api", "", None),
        (1120, "worker-map-connect", "osu.direct", None),
        (1590, "worker-map-download", "osu.direct", Some((0, 24 << 20))),
        (9590, "worker-map-download", "osu.direct", Some((24 << 20, 24 << 20))),
        (9600, "worker-map-unpack", "", None),
        (9880, "worker-map-check", "", None),
        (9920, "worker-avatars", "", None),
        (10600, "worker-render-profile", "CPU · NVENC · 1920×1080 · 60 FPS", None),
        (10700, "worker-prepare", "", None),
        (12000, "worker-drawing", "", Some((0, 5400))),
        (52000, "worker-drawing", "", Some((5400, 5400))),
        (52001, "worker-polishing", "", None),
        (55000, "worker-verify", "", None),
    ] {
        let _ = main.worked(start + std::time::Duration::from_millis(ms), Step::Detail { title: title.into(), key, detail: detail.into(), progress });
    }
    for (s, done) in [(56, 0), (88, 64 << 20)] {
        let _ = main.worked(start + std::time::Duration::from_secs(s), Step::Sending { title: title.into(), done, of: 128 << 20 });
    }
    let shot = crate::gallery::snapshot_main(&main, iced::Size::new(1440., 960.)).unwrap();
    let dir = tempfile::tempdir().expect("a directory for the worker snapshot");
    crate::gallery::write_snapshot(&shot, &dir.path().join("worker-cycle")).unwrap();
}

#[test]
fn modal_keys_do_not_control_the_player_or_the_library() {
    use super::{Message, Overlay};
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-player").unwrap();
    main.asking_delete = true;
    let paused = main.player.as_ref().unwrap().borrow().paused;
    let _ = main.update(Message::Key(iced::keyboard::key::Named::Space));
    assert_eq!(main.player.as_ref().unwrap().borrow().paused, paused);
    main.asking_delete = false;
    main.player = None;
    main.overlay = Overlay::None;
    main.removal = Some(Default::default());
    let old = main.chosen;
    let _ = main.update(Message::Key(iced::keyboard::key::Named::ArrowDown));
    assert_eq!(old, main.chosen);
    assert_eq!(super::latin("ф"), Some('a'));
    assert_eq!(super::latin("А"), Some('f'));
}

#[test]
fn a_new_render_keeps_the_open_video_and_empty_search_has_no_target() {
    use super::{Message, Overlay};
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-player").unwrap();
    let mut new = main.store.videos[main.open_video.unwrap()].clone();
    let opened = new.path.clone();
    new.path = "another-render.mp4".into();
    main.add_video(new);
    assert_eq!(main.store.videos[main.open_video.unwrap()].path, opened);
    main.player = None;
    main.overlay = Overlay::None;
    main.chosen = Some(0);
    main.picked.insert(0);
    let _ = main.update(Message::Search("no-such-replay-0989".into()));
    assert!(main.picked.is_empty());
    assert!(main.chosen_entry().is_none());
    let _ = main.update(Message::Search(String::new()));
    assert!(main.chosen_entry().is_some());
}

#[test]
fn opening_a_video_shows_loading_and_ignores_cancelled_or_replaced_results() {
    use super::{Message, Overlay};
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-player").unwrap();
    main.overlay = Overlay::Videos;
    let at = main.open_video.unwrap();
    let path = main.store.videos[at].path.clone();
    let _ = main.update(Message::OpenVideo(at));
    assert!(main.watching() && main.stage_open.value());
    assert_eq!(main.video_request.as_ref(), Some(&path));
    assert!(main.player.as_ref().unwrap().borrow().frame.is_none());
    let serial = main.video_serial;
    let _ = main.update(Message::OpenVideo(at));
    let ready = || crate::player::Prepared(std::sync::Arc::new(std::sync::Mutex::new(Some(crate::player::Player::still(&path, 1000, 0)))));
    let _ = main.update(Message::VideoReady(serial, path.clone(), None, ready()));
    assert_eq!(main.video_request.as_ref(), Some(&path), "a replaced request cannot complete the new one");
    let serial = main.video_serial;
    let _ = main.update(Message::ClosePlayer);
    let _ = main.update(Message::VideoReady(serial, path.clone(), None, ready()));
    assert!(main.leaving_player && main.video_request.is_none());
    let _ = main.update(Message::OpenVideo(at));
    let _ = main.update(Message::VideoReady(main.video_serial, path.clone(), None, crate::player::Prepared(std::sync::Arc::new(std::sync::Mutex::new(None)))));
    assert!(main.player.is_none() && main.video_request.is_none());
    assert!(!main.cinema.value(), "failed loading returns to the catalogue");
}

#[test]
fn presence_keeps_running_in_the_tray_without_overlapping_requests() {
    let mut main = super::Main::staged(crate::lang::Words::new(crate::lang::Lang::En), crate::settings::Settings::default(), crate::library::Library::default(), None);
    main.gallery = false;
    main.set_minimized(true);
    let _ = main.update(super::Message::PresenceTick);
    assert!(!main.presence_pending);
    let without_account = main.subscription().units();
    main.settings.token = "token".into();
    assert_eq!(main.subscription().units(), without_account + 3);
    let _ = main.update(super::Message::PresenceTick);
    assert!(main.presence_pending);
    let _ = main.update(super::Message::PresenceTick);
    assert!(main.presence_pending);
    let _ = main.update(super::Message::PresenceAnswered(Err(super::Refused::Network("offline".into()))));
    assert!(!main.presence_pending);
    let _ = main.update(super::Message::PresenceTick);
    assert!(main.presence_pending);
    let _ = main.update(super::Message::PresenceAnswered(Ok(Some(7))));
    assert_eq!(main.online, Some(7), "the answer carries how many people are online");
    assert!(!main.presence_pending);
    main.gallery = true;
    let _ = main.update(super::Message::PresenceTick);
    assert!(!main.presence_pending);
}

#[test]
fn the_event_socket_takes_over_presence_and_slows_duel_polling_until_it_is_lost() {
    use crate::events::{Heard, Topic};
    let mut main = super::Main::staged(crate::lang::Words::new(crate::lang::Lang::En), crate::settings::Settings::default(), crate::library::Library::default(), None);
    main.gallery = false;
    main.settings.token = "token".into();
    let _ = main.update(super::Message::PresenceTick);
    assert!(main.events_link.is_some() && main.presence_pending, "until the socket answers presence is still posted");
    let _ = main.update(super::Message::PresenceAnswered(Ok(Some(2))));
    let turn = main.events_turn;
    let _ = main.update(super::Message::Events(turn, Heard::Connected(4)));
    assert!(main.events_on);
    assert_eq!(main.online, Some(4));
    assert!(main.duels.loading, "connecting catches up on what was missed");
    let _ = main.update(super::Message::PresenceTick);
    assert!(!main.presence_pending, "the socket keeps the player online");
    assert_eq!(main.events_turn, turn, "the same account keeps its link");
    let _ = main.update(super::Message::Events(turn, Heard::Online(9)));
    assert_eq!(main.online, Some(9));
    main.duels.loading = false;
    let _ = main.update(super::Message::Events(turn, Heard::Changed(Topic::Live)));
    assert!(!main.duels.loading, "the public list is not asked for while it is not on screen");
    main.overlay = super::Overlay::Community;
    main.community_section = crate::community_screen::Section::Duels;
    let _ = main.update(super::Message::Events(turn, Heard::Changed(Topic::Live)));
    assert!(main.duels.loading);
    main.duels.loading = false;
    main.overlay = super::Overlay::None;
    let _ = main.update(super::Message::Events(turn, Heard::Changed(Topic::Duels)));
    assert!(main.duels.loading, "the player's own duels are asked for wherever they are");
    let _ = main.update(super::Message::Events(turn, Heard::Lost("closed".into())));
    assert!(!main.events_on);
    let _ = main.update(super::Message::PresenceTick);
    assert!(main.presence_pending, "without the socket presence is posted again");
    let _ = main.update(super::Message::Events(turn, Heard::Connected(4)));
    main.settings.token = "another".into();
    let _ = main.update(super::Message::PresenceTick);
    assert!(main.events_turn > turn && !main.events_on, "another account gets its own link");
    let _ = main.update(super::Message::Events(turn, Heard::Connected(4)));
    assert!(!main.events_on, "a word from the old link is not taken for the new one");
    let _ = main.update(super::Message::SignOut);
    assert!(main.events_link.is_none() && main.events_for.is_none());
}

#[test]
fn paste_shortcut_works_with_russian_layout_and_platform_modifiers() {
    use iced::keyboard::{key::{Code, Key, Physical}, Modifiers};
    for modifiers in [Modifiers::CTRL, Modifiers::COMMAND] {
        assert!(super::paste_shortcut(&Key::Character("м".into()), Physical::Code(Code::KeyV), modifiers));
        assert!(super::paste_shortcut(&Key::Character("v".into()), Physical::Code(Code::KeyV), modifiers));
        assert!(!super::paste_shortcut(&Key::Character("с".into()), Physical::Code(Code::KeyC), modifiers));
        assert!(!super::paste_shortcut(&Key::Character("м".into()), Physical::Code(Code::KeyV), modifiers | Modifiers::ALT));
    }
    assert!(!super::paste_shortcut(&Key::Character("м".into()), Physical::Code(Code::KeyV), Modifiers::empty()));
}

#[test]
fn tray_suspends_both_live_renderers_without_changing_manual_pause() {
    let mut main = super::Main::staged(crate::lang::Words::new(crate::lang::Lang::En), crate::settings::Settings::default(), crate::library::Library::default(), None);
    let make_live = || super::Live {
        control: std::sync::Arc::new(crate::live::Control::default()),
        for_path: "sample.osr".into(), frame: None, at_ms: 0.0,
        fade: iced::Animation::new(true), rest: iced::Animation::new(false),
    };
    main.live = Some(make_live());
    main.live.as_ref().unwrap().control.pause(true);
    main.reel.now = Some((0, make_live()));
    main.set_hidden(true);
    assert!(main.live.as_ref().unwrap().control.suspended());
    assert!(main.reel.now.as_ref().unwrap().1.control.suspended());
    assert!(!main.moving());
    main.set_hidden(false);
    assert!(!main.live.as_ref().unwrap().control.suspended());
    assert!(main.live.as_ref().unwrap().control.paused());
    assert!(!main.reel.now.as_ref().unwrap().1.control.suspended());
}

#[test]
fn minimizing_stops_periodic_work_and_restores_only_the_same_playing_video() {
    let mut main = super::Main::staged(crate::lang::Words::new(crate::lang::Lang::En), crate::settings::Settings::default(), crate::library::Library::default(), None);
    main.window_id = Some(iced::window::Id::unique());
    let player = std::rc::Rc::new(std::cell::RefCell::new(crate::player::Player::still(std::path::Path::new("sample.mp4"), 1_000, 0)));
    player.borrow_mut().toggle();
    main.player = Some(player.clone());
    assert!(!player.borrow().paused);
    main.set_minimized(true);
    assert!(player.borrow().paused);
    assert!(!main.moving());
    assert_eq!(main.subscription().units(), 2);
    let frozen_at = main.now;
    let _ = main.update(super::Message::Tick(frozen_at + std::time::Duration::from_secs(1)));
    assert_eq!(main.now, frozen_at);
    main.set_minimized(false);
    assert!(!player.borrow().paused);
    assert!(main.subscription().units() > 2);
    player.borrow_mut().toggle();
    main.set_minimized(true);
    main.set_minimized(false);
    assert!(player.borrow().paused);
    player.borrow_mut().toggle();
    main.set_minimized(true);
    let replacement = std::rc::Rc::new(std::cell::RefCell::new(crate::player::Player::still(std::path::Path::new("other.mp4"), 1_000, 0)));
    main.player = Some(replacement.clone());
    main.set_minimized(false);
    assert!(replacement.borrow().paused);
}

#[test]
fn compare_opens_with_you_and_them_and_holds_four_at_most() {
    use super::Message as M;
    use crate::community_screen::{Message as C, Section};
    let mut main = super::Main::staged(crate::lang::Words::new(crate::lang::Lang::En), crate::settings::Settings::default(), crate::library::Library::default(), None);
    main.community = Some(chat_catalogue());
    let _ = main.update(M::Community(C::CompareWith(1)));
    assert_eq!(main.community_section, Section::Compare);
    assert_eq!(main.compare, [7, 8], "the dossier's compare did not start with you and them");

    let _ = main.update(M::Community(C::CompareWith(0)));
    assert_eq!(main.compare, [7], "comparing yourself put you in twice");

    main.everyone = serde_json::from_str::<crate::community::wire::Everyone>(r#"{"people": [
        {"id": 901, "player": 91, "name": "a", "pp": 1}, {"id": 902, "player": 92, "name": "b", "pp": 2},
        {"id": 903, "player": 93, "name": "c", "pp": 3}, {"id": 904, "player": 94, "name": "d", "pp": 4}
    ]}"#).unwrap().people;
    main.pool_players();
    for id in [8, 901, 902, 903, 8] {
        let _ = main.update(M::Community(C::CompareAdd(id)));
    }
    assert_eq!(main.compare, [7, 8, 901, 902], "more than four were compared or one came twice");
    let _ = main.update(M::Community(C::CompareSearch("c".into())));
    let _ = main.update(M::Community(C::CompareRemove(901)));
    assert_eq!(main.compare, [7, 8, 902]);
    let _ = main.update(M::Community(C::CompareAdd(903)));
    assert_eq!(main.compare, [7, 8, 902, 903]);
    assert!(main.compare_query.is_empty(), "the search stayed after adding");

    main.compare.clear();
    let _ = main.update(M::Community(C::Section(Section::People)));
    let _ = main.update(M::Community(C::Section(Section::Compare)));
    assert_eq!(main.compare, [7], "an empty comparison did not start with you");
}

fn chat_catalogue() -> crate::community::Catalog {
    let said: crate::community::wire::Community = serde_json::from_str(r#"{"chat": -100, "group": "Osu Squad", "people": [
        {"id": 7, "player": 70, "name": "NaumRedlo", "pp": 9870, "you": true},
        {"id": 8, "player": 80, "name": "kotofey", "pp": 12480}
    ]}"#).unwrap();
    crate::community::Catalog::from_wire(said)
}

#[test]
fn every_player_comes_and_goes_with_the_setting_and_the_open_dossier_stays_open() {
    use super::Message as M;
    let mut main = super::Main::staged(crate::lang::Words::new(crate::lang::Lang::En), crate::settings::Settings::default(), crate::library::Library::default(), None);
    main.community = Some(chat_catalogue());
    main.community_person = Some(1);
    let everyone: crate::community::wire::Everyone = serde_json::from_str(r#"{"people": [
        {"id": 7, "player": 70, "name": "NaumRedlo", "pp": 9870},
        {"id": 900, "player": 90, "name": "Mirrorwave", "pp": 11215}
    ]}"#).unwrap();
    let _ = main.update(M::EveryoneArrived(Ok(everyone)));
    assert_eq!(main.community.as_ref().unwrap().people.len(), 2, "every player came in while the setting was off");

    main.settings.people_everyone = true;
    main.welcome_everyone();
    let people = &main.community.as_ref().unwrap().people;
    assert_eq!(people.iter().map(|person| person.name.as_str()).collect::<Vec<_>>(), ["NaumRedlo", "kotofey", "Mirrorwave"]);
    assert!(people[2].outside);
    assert_eq!(main.community_person, Some(1), "the open dossier moved to someone else");

    main.community_person = Some(2);
    main.settings.people_everyone = false;
    main.welcome_everyone();
    assert_eq!(main.community.as_ref().unwrap().people.len(), 2);
    assert_eq!(main.community_person, None, "a dossier of someone no longer listed stayed open");
}

#[test]
fn changing_update_channels_cancels_staged_and_in_flight_previews() {
    use super::{Main, Message as M, UpdateState};
    use crate::updates::{Release, Staged, Step};
    let release = Release { version: "9.9.9".into(), pre: true, page: String::new(), archive: String::new(),
        url: String::new(), size: 100, sums: String::new() };
    let staged = Staged { version: release.version.clone(), payload: Default::default(), dir: Default::default() };
    let mut main = Main::staged(crate::lang::Words::new(crate::lang::Lang::En), Default::default(), Default::default(), None);
    main.settings.preview_updates = true;
    main.update_wanted = true;
    main.update = UpdateState::Ready { release: release.clone(), staged: staged.clone() };
    let old = main.update_epoch;
    let _ = main.change_update_channel(false);
    assert!(!main.update_wanted && matches!(main.update, UpdateState::Unknown));
    main.update = UpdateState::Checking;
    let _ = main.update(M::UpdateChecked(old, Ok(crate::updates::Channels::from_release(release.clone()))));
    assert!(matches!(main.update, UpdateState::Checking));
    main.update = UpdateState::Getting { release: Release { pre: false, ..release }, done: 1, total: None };
    let _ = main.update(M::UpdateGot(old, Step::Ready(staged)));
    let _ = main.update(M::UpdateGot(old, Step::Failed("late".into())));
    assert!(matches!(main.update, UpdateState::Getting { done: 1, .. }));
}

#[test]
fn switching_groups_discards_old_scores_and_late_results_even_after_switching_back() {
    use super::{Main, Message as M};
    use crate::community::wire::{MapBoard, Pin};
    let mut main = Main::staged(crate::lang::Words::new(crate::lang::Lang::En), Default::default(), Default::default(), None);
    main.settings.token = "test".into();
    main.settings.chat_id = Some(-100);
    main.community = Some(chat_catalogue());
    main.community_person = Some(1);
    main.overlay_map = "map-a".into();
    main.map_boards.insert(8, MapBoard::default());
    main.map_boards_waiting.insert(7);
    main.map_boards_failed.insert(9);
    let old = main.group_epoch;
    let request = main.feed_request;
    let pin = |id| Pin { chat: Some(id), since: None, free_at: None, error: String::new() };
    let _ = main.update(M::PinRead(Ok(pin(-200))));
    assert_eq!(main.board_chat(), Some(-200));
    assert_eq!(main.settings.chat_id, Some(-100));
    assert!(main.map_boards.is_empty() && main.map_boards_waiting.is_empty() && main.map_boards_failed.is_empty());
    assert!(main.overlay_map.is_empty() && main.community_person.is_none());
    let _ = main.update(M::Pinned(Ok(pin(-100))));
    main.map_boards_waiting.insert(7);
    let _ = main.update(M::GroupReply(old, Box::new(M::MapBoard(7, true, Ok(MapBoard::default())))));
    let _ = main.update(M::FeedReceived(request, Ok(Default::default())));
    assert!(main.map_boards_waiting.contains(&7));
    assert!(main.map_boards.is_empty() && main.community.is_none());
}

#[test]
fn sign_out_drops_chat_destinations_and_ignores_outstanding_requests() {
    use super::{Main, Message as M};
    let mut main = Main::staged(crate::lang::Words::new(crate::lang::Lang::En), Default::default(), Default::default(), None);
    main.settings.token = "test".into();
    main.settings.chat_id = Some(-100);
    main.settings.chat_title = "Old group".into();
    main.community = Some(chat_catalogue());
    main.chats = vec![crate::bot::Chat { id: -100, title: "Old group".into(), private: false, photo: true }];
    main.pin = Some(crate::community::wire::Pin { chat: Some(-200), since: None, free_at: None, error: String::new() });
    main.osu_card = Some(Default::default());
    main.community_card = Some(Default::default());
    main.remerge();
    main.duels.roles = vec!["OWNER".into()];
    main.settings.duel_running = Some("old duel".into());
    main.desk.posting = true;
    main.sharing.loaded = true;
    main.community_section = crate::community_screen::Section::Balance;
    let old = main.account_epoch;
    let chats = main.chats.clone();
    let _ = main.update(M::SignOut);
    main.settings.token = "different".into();
    let _ = main.update(M::AccountReply(old, Box::new(M::Chats(chats))));
    let roles = crate::duels_screen::Message::Roles(Ok(vec!["OWNER".into()]));
    let reply = M::Community(crate::community_screen::Message::Duels(roles));
    let _ = main.update(M::AccountReply(old, Box::new(reply)));
    assert!(main.duels.roles.is_empty() && main.settings.duel_running.is_none());
    assert!(!main.sharing.loaded && !main.desk.posting);
    assert_eq!(main.community_section, crate::community_screen::Section::Feed);
    assert!(main.chats.is_empty() && main.pin.is_none());
    assert!(main.settings.chat_id.is_none() && main.settings.chat_title.is_empty());
    assert!(main.shown_card.is_none() && main.community.is_none());
    assert!(main.board_chat().is_none());
}

#[test]
fn cancelling_sign_in_prevents_a_late_success_from_reopening_the_account() {
    use super::{Main, Message as M, Pairing};
    let mut main = Main::staged(crate::lang::Words::new(crate::lang::Lang::En), Default::default(), Default::default(), None);
    main.pairing = Pairing::Waiting { code: "123".into() };
    let _ = main.update(M::LaterSignIn);
    let _ = main.update(M::Polled(Ok(crate::bot::Paired::Linked { token: "ignored".into(), who: "Old".into() })));
    assert!(!main.signed_in());
    assert!(matches!(main.pairing, Pairing::Idle));
}

#[test]
fn a_pin_refused_says_when_it_can_move_and_a_pin_moves_the_community() {
    use super::Message as M;
    use crate::community::wire::Pin;
    let mut settings = crate::settings::Settings::default();
    settings.chat_id = Some(-100);
    let mut main = super::Main::staged(crate::lang::Words::new(crate::lang::Lang::En), settings, crate::library::Library::default(), None);
    main.community = Some(chat_catalogue());
    assert_eq!(main.community_chat(), Some(-100));

    let _ = main.update(M::PinRead(Ok(Pin { chat: Some(-200), since: Some(1_790_000_000), free_at: Some(1_792_592_000), error: String::new() })));
    assert_eq!(main.community_chat(), Some(-200), "the community did not follow the pinned chat");

    main.hint = None;
    let _ = main.update(M::Pinned(Ok(Pin { chat: Some(-200), since: Some(1_790_000_000), free_at: Some(1_792_592_000), error: "too soon".into() })));
    let (said, _) = main.hint.clone().expect("nothing was said about the refusal");
    assert!(said.contains(&main.words.day(1_792_592_000, super::unix_now())), "the refusal did not say when: {said}");
    assert_eq!(main.pin.as_ref().and_then(|pin| pin.chat), Some(-200));

    let _ = main.update(M::Pinned(Ok(Pin { chat: Some(-300), since: Some(1_795_000_000), free_at: Some(1_797_592_000), error: String::new() })));
    assert_eq!(main.community_chat(), Some(-300));
    assert_eq!(main.hint.clone().map(|(said, _)| said), Some(main.words.t("pin-done")));
}

#[test]
fn renders_asked_for_while_one_runs_wait_their_turn_and_start_by_themselves() {
    use super::Message as M;
    use crate::render::Step as R;
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-rest").unwrap();
    main.ffmpeg = Some(std::path::PathBuf::from("ffmpeg"));
    let drawable: Vec<std::path::PathBuf> = main.entries().iter().filter(|entry| entry.map.is_some()).map(|entry| entry.path.clone()).collect();
    assert!(drawable.len() >= 3, "the staged library needs three replays with maps");
    let press = |main: &mut super::Main, path: &std::path::Path| {
        main.chosen = main.entries().iter().position(|entry| entry.path == path);
        let _ = main.update(M::Render);
    };
    let queue = |main: &super::Main| main.queued.iter().map(|queued| queued.path.clone()).collect::<Vec<_>>();

    press(&mut main, &drawable[0]);
    assert_eq!(main.rendering.as_ref().map(|r| r.path.clone()), Some(drawable[0].clone()));
    assert!(main.queued.is_empty());
    press(&mut main, &drawable[1]);
    press(&mut main, &drawable[1]);
    press(&mut main, &drawable[0]);
    press(&mut main, &drawable[2]);
    assert_eq!(queue(&main), vec![drawable[1].clone(), drawable[2].clone()], "a replay was queued twice or the running one again");
    assert!(main.busy());

    let _ = main.update(M::Unqueue(drawable[2].clone()));
    assert_eq!(queue(&main), vec![drawable[1].clone()]);
    let _ = main.update(M::Rendered(R::Drawing { frames: 10, of: 100, left_seconds: 5.0 }));
    assert_eq!(main.rendering.as_ref().map(|r| r.path.clone()), Some(drawable[0].clone()), "the queue jumped ahead of a running render");

    let _ = main.update(M::Rendered(R::Stopped));
    assert_eq!(main.rendering.as_ref().map(|r| r.path.clone()), Some(drawable[1].clone()), "the next render did not start after a stop");
    assert!(main.queued.is_empty());
    assert!(main.rendering.as_ref().unwrap().reached.is_empty());
    let _ = main.update(M::Rendered(R::Failed("ffmpeg".into())));
    assert!(!main.busy(), "an empty queue kept the app busy");
}

#[test]
fn maps_download_side_by_side_and_each_keeps_its_own_progress_and_stop() {
    use super::Message as M;
    use crate::maps::Step as S;
    use std::sync::atomic::Ordering;
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-rest").unwrap();
    let mut hashes: Vec<String> = Vec::new();
    for entry in main.entries() {
        if !hashes.contains(&entry.map_hash) {
            hashes.push(entry.map_hash.clone());
        }
    }
    assert!(hashes.len() >= 4, "the staged library needs four maps");
    let choose = |main: &mut super::Main, hash: &str| {
        main.chosen = main.entries().iter().position(|entry| entry.map_hash == hash);
    };
    for hash in &hashes[..4] {
        choose(&mut main, hash);
        let _ = main.update(M::GetMap);
    }
    assert_eq!(main.fetching.len(), super::FETCHES_AT_ONCE, "a download started past the limit");
    assert!(!main.fetch_room());
    let (first, second) = (main.fetching[0].id, main.fetching[1].id);

    let _ = main.update(M::Fetched(second, S::Downloading { from: "osu.direct", done: 50, total: Some(100) }));
    assert!(main.fetching[0].last().is_none(), "one download's step went to another");
    assert!(matches!(main.fetching[1].last(), Some(S::Downloading { done: 50, .. })));
    let _ = main.update(M::Tick(main.now + std::time::Duration::from_millis(500)));
    assert!(main.fetching[1].shown > main.fetching[0].shown, "the progress is not each download's own");

    let _ = main.update(M::StopFetch(first));
    assert!(main.fetching[0].stop.load(Ordering::SeqCst));
    assert!(!main.fetching[1].stop.load(Ordering::SeqCst), "stopping one download stopped another");
    let _ = main.update(M::Fetched(first, S::Stopped));
    assert!(main.fetch_room(), "a stopped download kept its place");

    let _ = main.update(M::Fetched(first + 100, S::Nowhere));
    assert_eq!(main.fetching.len(), super::FETCHES_AT_ONCE, "a step of no download changed the list");

    choose(&mut main, &hashes[0]);
    let _ = main.update(M::GetMap);
    let again: Vec<_> = main.fetching.iter().filter(|fetching| fetching.hash == hashes[0]).collect();
    assert_eq!(again.len(), 1, "the map is fetched twice");
    assert_ne!(again[0].id, first);
    let _ = main.update(M::Fetched(first, S::Downloading { from: "osu.direct", done: 1, total: None }));
    assert!(main.fetch_of(&hashes[0]).unwrap().last().is_none(), "a late step of the stopped download reached the new one");
}

#[test]
fn notification_hover_preserves_remaining_time_and_ignores_duplicate_enters() {
    use std::time::{Duration, Instant};
    let now = Instant::now();
    let mut toast = super::Toast { id: 1, shown: iced::Animation::new(true), born: now, hovered: false, paused_at: None, stays: false };
    toast.hover(true, now + Duration::from_secs(2));
    toast.hover(true, now + Duration::from_secs(8));
    assert_eq!(toast.age(now + Duration::from_secs(10)), Duration::from_secs(2));
    toast.hover(false, now + Duration::from_secs(12));
    assert_eq!(toast.age(now + Duration::from_secs(15)), Duration::from_secs(5));
    toast.hover(false, now + Duration::from_secs(16));
    assert_eq!(toast.age(now + Duration::from_secs(16)), Duration::from_secs(6));
}

#[test]
fn settled_toasts_do_not_keep_the_window_rendering_at_frame_rate() {
    use std::time::{Duration, Instant};
    let mut main = super::Main::staged(crate::lang::Words::new(crate::lang::Lang::En), crate::settings::Settings::default(), crate::library::Library::default(), None);
    let now = Instant::now() + Duration::from_secs(10);
    let _ = main.update(super::Message::Tick(now));
    assert!(!main.moving(), "the staged screen must be settled before checking toast work");
    main.toasts.push(super::Toast { id: 1, shown: iced::Animation::new(true), born: now, hovered: false, paused_at: None, stays: true });
    assert!(!main.moving(), "a shown error needs no continuous redraw");
    let _ = main.update(super::Message::Tick(now + Duration::from_secs(7)));
    assert!(main.toasts[0].shown.value(), "an error is given longer than an ordinary notification");
    let _ = main.update(super::Message::Tick(now + Duration::from_secs(13)));
    assert!(!main.toasts[0].shown.value(), "and then goes away as well");
    assert!(main.moving(), "the dismissal animation still needs frames");
    let _ = main.update(super::Message::Tick(now + Duration::from_secs(14)));
    assert!(main.toasts.is_empty());
    assert!(!main.moving());
}

#[test]
fn dismissing_an_arriving_notification_keeps_the_visible_opacity() {
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-menu-feed").unwrap();
    let id = main.notices.notices[0].id;
    let now = std::time::Instant::now();
    main.arrivals.insert(id, iced::Animation::new(false).duration(super::NOTICE_ARRIVE).easing(crate::motion::CURVE).go(true, now - std::time::Duration::from_millis(50)));
    let before = main.arrivals[&id].interpolate(0.0_f32, 1.0, now);
    let _ = main.update(super::Message::DismissNotice(id));
    let after = main.leaving[&id].interpolate(0.0_f32, 1.0, std::time::Instant::now());
    assert!((before - after).abs() < 0.02, "dismissal must reverse the current arrival instead of jumping to full opacity: {before} -> {after}");
}

#[test]
fn notification_errors_stay_longer_and_closing_a_popup_keeps_its_history() {
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-notifications").unwrap();
    let bad = main.toasts.iter().find(|toast| toast.stays).unwrap().id;
    let _ = main.update(super::Message::Tick(main.now + std::time::Duration::from_secs(8)));
    assert!(main.toasts.iter().find(|toast| toast.id == bad).unwrap().shown.value());
    assert!(main.toasts.iter().filter(|toast| !toast.stays).all(|toast| !toast.shown.value()));
    let _ = main.update(super::Message::ToastClose(bad));
    assert!(!main.toasts.iter().find(|toast| toast.id == bad).unwrap().shown.value());
    assert!(main.notices.get(bad).is_some());
    main.height = 400.0;
    for n in 0..8 {
        main.announce(crate::notices::Mark::Plain, format!("event {n}"), String::new(), String::new(), String::new(), crate::notices::Link::None);
    }
    assert_eq!(main.toasts.iter().filter(|toast| toast.shown.value()).count(), 2);
    assert_eq!(main.notices.notices.len(), 11);
    assert_eq!(super::notice_preview("Карта\nс очень длинным именем", 8), "Карта с…");
}

#[test]
fn repeated_pointer_positions_do_not_wake_the_resting_interface() {
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-rest").unwrap();
    main.input_pointer.moved(iced::Point::new(100.0, 100.0), std::time::Instant::now());
    main.resting = iced::Animation::new(true);
    let last_input = main.last_input;
    let _ = main.update(super::Message::PointerActivity(iced::Point::new(100.0, 100.0)));
    assert!(main.resting.value());
    assert_eq!(main.last_input, last_input);
    let _ = main.update(super::Message::PointerActivity(iced::Point::new(101.0, 100.0)));
    assert!(!main.resting.value());
}

#[test]
fn pointer_activity_delays_rest_even_without_an_application_message() {
    use super::{Message, REST_AFTER};
    use std::time::{Duration, Instant};
    let mut main = signed("main-rest");
    main.gallery = false;
    let start = Instant::now();
    main.last_input = start;
    let moved = start + Duration::from_secs(90);
    main.input_pointer.moved(iced::Point::new(4., 8.), moved);
    let _ = main.update(Message::RestCheck(start + REST_AFTER));
    assert!(!main.rest_waiting && !main.resting.value());
    assert!(main.rest_check_in(start + REST_AFTER) >= Duration::from_secs(90));
    let _ = main.update(Message::RestCheck(moved + REST_AFTER));
    assert!(main.rest_waiting || main.resting.value());
}

#[test]
fn idle_reel_starts_from_both_timer_and_animation_ticks() {
    use super::{Message, REST_AFTER};
    let (_, base) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-rest").unwrap();
    for (animation, scenes_due) in [(false, false), (true, false), (true, true)] {
        let mut main = base.clone();
        main.gallery = false;
        main.settings.live_scene = true;
        main.scenes_due = scenes_due;
        let began = std::time::Instant::now();
        main.now = began;
        main.last_input = began;
        let message = |now| if animation { Message::Tick(now) } else { Message::RestCheck(now) };
        let task = main.update(message(began + REST_AFTER));
        assert!(main.rest_waiting && !main.resting.value(), "the screen stays visible until the first scene frame");
        assert!(main.reel.running(), "animation={animation}, scenes_due={scenes_due}");
        assert!(task.units() > 0, "the renderer task must reach the runtime");
        let serial = main.reel.serial;
        let _ = main.update(message(began + REST_AFTER + std::time::Duration::from_millis(16)));
        assert_eq!(main.reel.serial, serial, "later ticks must not restart the renderer");
        let _ = main.update(Message::UserInput(None));
        assert!(!main.resting.value());
        assert!(!main.reel.running());
    }
}

#[test]
fn idle_scene_waits_for_a_frame_and_keeps_it_until_waking_finishes() {
    use super::{Message, REST_AFTER, REST_FADE};
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-rest").unwrap();
    main.gallery = false;
    main.settings.live_scene = true;
    let now = std::time::Instant::now();
    main.last_input = now - REST_AFTER;
    let _ = main.update(Message::RestCheck(now));
    assert!(main.rest_waiting && !main.resting.value());
    let serial = main.reel.serial;
    let frame = crate::live::Frame::Picture { frame: crate::film::Frame::new(1, 1, 1, vec![255; 4]), at_ms: 1000.0, from_ms: 0.0, to_ms: 2000.0 };
    let _ = main.update(Message::Reel(serial, frame.clone()));
    assert!(!main.rest_waiting && main.resting.value());
    let awake_at = std::time::Instant::now() + REST_FADE;
    main.now = awake_at;
    main.wake(awake_at);
    assert!(!main.resting.value());
    assert!(main.reel.running(), "the scene and its caption survive the outgoing fade");
    let _ = main.check_rest(awake_at + REST_FADE / 2);
    assert!(main.reel.running());
    let _ = main.check_rest(awake_at + REST_FADE);
    assert!(!main.reel.running());
    assert!(main.reel.before.is_none(), "release scene memory when it is invisible");
    let _ = main.update(Message::Reel(serial, frame));
    assert!(!main.resting.value() && !main.reel.running(), "late frames cannot restart the idle scene");
}

#[test]
fn horizontal_arrows_open_the_focused_carousel_group() {
    use super::{Message, Overlay, select::Focus};
    use iced::keyboard::key::Named;
    let (_, base) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-rest").unwrap();
    for key in [Named::ArrowLeft, Named::ArrowRight] {
        let mut main = base.clone();
        let at = main.laid().rows.iter().find_map(|row| match row {
            crate::carousel::Row::Head { first, open: false, .. } => Some(*first),
            _ => None,
        }).unwrap();
        main.focus = Some(Focus::Head(at));
        main.overlay = Overlay::Settings;
        let before = main.chosen;
        let _ = main.update(Message::Key(key.clone()));
        assert_eq!(main.chosen, before, "panels must not change carousel selection");
        main.overlay = Overlay::None;
        let _ = main.update(Message::Key(key.clone()));
        assert_eq!(main.chosen, Some(at));
        assert!(main.laid().rows.iter().any(|row| matches!(row, crate::carousel::Row::Head { first, open: true, .. } if *first == at)));
        main.focus = Some(Focus::Head(at));
        let expected = main.jump_group(if key == Named::ArrowLeft { -1 } else { 1 });
        let _ = main.update(Message::Key(key));
        assert_eq!(main.chosen, expected.or(Some(at)), "an open group switches in the arrow's direction");
    }
}

#[test]
fn vertical_arrows_choose_replays_on_the_same_map() {
    use super::{Message, Overlay, select::Focus};
    use iced::keyboard::key::Named;
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-rest").unwrap();
    main.overlay = Overlay::None;
    let laid = main.laid();
    let pair = laid.order.iter().find_map(|first| {
        laid.order.iter().find(|next| *next != first && main.entries()[**next].map_hash == main.entries()[*first].map_hash).map(|next| (*first, *next))
    }).expect("two replays on the same map");
    let _ = main.choose(pair.0);
    main.focus = Some(Focus::Replay(pair.0));
    let _ = main.update(Message::Key(Named::ArrowDown));
    assert_eq!(main.chosen, Some(pair.1));
    let _ = main.update(Message::Key(Named::ArrowUp));
    assert_eq!(main.chosen, Some(pair.0));
    let expected = main.jump_group(1);
    let _ = main.update(Message::Key(Named::ArrowRight));
    assert_eq!(main.chosen, expected.or(Some(pair.0)));
}

#[test]
fn the_main_menu_rests_only_after_two_minutes_without_input() {
    use super::{Message, REST_AFTER};
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-rest").unwrap();
    let began = std::time::Instant::now();
    main.last_input = began;
    main.now = began;
    main.hover = Some(0);
    let _ = main.update(Message::RestCheck(began + REST_AFTER - std::time::Duration::from_millis(1)));
    assert!(!main.resting.value());
    let _ = main.update(Message::RestCheck(began + REST_AFTER));
    assert!(main.resting.value());
    assert!(main.hover.is_none());
    let _ = main.update(Message::UserInput(Some(Box::new(Message::Typed('x')))));
    assert!(!main.resting.value());
    assert!(main.search.is_empty(), "the first key wakes the interface without triggering a shortcut");
    main.resting = iced::Animation::new(false);
    let _ = main.update(Message::UserInput(Some(Box::new(Message::Typed('x')))));
    assert_eq!(main.search, "x", "keyboard actions work again after waking");
    let touched = main.last_input;
    let _ = main.update(Message::RestCheck(touched + REST_AFTER - std::time::Duration::from_millis(1)));
    assert!(!main.resting.value(), "input resets the deadline");
}

#[test]
fn open_panels_and_active_work_keep_the_interface_visible() {
    use super::{Message, REST_AFTER};
    let states = crate::gallery::main_states(crate::lang::Lang::En);
    for name in ["main-prefs", "main-community-feed", "main-videos", "main-menu-account", "main-player", "main-rendering", "main-fetching"] {
        let (_, base) = states.iter().find(|(state, _)| state == name).unwrap_or_else(|| panic!("missing gallery state {name}"));
        let mut main = base.clone();
        let began = std::time::Instant::now();
        main.last_input = began;
        main.now = began;
        let _ = main.update(Message::RestCheck(began + REST_AFTER * 2));
        assert!(!main.resting.value(), "{name}");
        assert_eq!(main.last_input, began + REST_AFTER * 2, "time in a panel does not consume the next idle interval");
    }
}

#[test]
fn closing_title_holders_keeps_the_original_dossier_return_point() {
    use crate::community_screen::Message as C;
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-community-person").unwrap();
    let original = iced::Rectangle { x: 120.0, y: 200.0, width: 320.0, height: 100.0 };
    main.community_tap = Some(original);
    let at = main.community_person.unwrap();
    let _ = main.update(super::Message::Community(C::Person(Some(at))));
    main.community_tap = Some(iced::Rectangle { x: 600.0, ..original });
    let _ = main.update(super::Message::Community(C::TitleOf("supporter".into(), None)));
    assert!(main.panel_from.is_none());
    let _ = main.update(super::Message::Community(C::Unread));
    let _ = main.update(super::Message::Community(C::Person(None)));
    assert_eq!(main.panel_from, Some(original));
    assert!(!main.person_fade.value());
}

#[test]
fn profile_press_prepares_only_local_art_and_keeps_the_current_panel() {
    use crate::community_screen::Message as C;
    use super::Message;
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter()
        .find(|(name, _)| name == "main-community-titles").unwrap();
    let catalog = main.community.as_mut().unwrap();
    let at = catalog.people.iter().position(|person| !person.you).unwrap();
    let url = "test/cover".to_owned();
    catalog.people[at].cover = url.clone();
    main.people_cards.clear();
    main.people_dossiers.clear();
    main.news_pictures.clear();
    let asked = main.news_asked.clone();
    let press = || Message::Community(C::PrepareProfile(at));
    assert!(main.animate_staged(press()).is_none());
    assert_eq!(main.news_asked, asked);
    let art = iced::widget::image::Handle::from_rgba(8, 4, [55, 66, 77, 255].repeat(32));
    let id = art.id();
    main.news_pictures.insert(url, art);
    let work = main.animate_staged(press()).expect("prepare on pointer down");
    assert!(!main.person_fade.value());
    assert!(main.community_person.is_none());
    assert!(main.animate_staged(press()).is_none(), "no duplicate worker");
    let finished = work();
    let Message::CoverReady(key, Some(_)) = &finished else { panic!("missing cover") };
    assert_eq!(key.0, id);
    let wide = crate::community_screen::profile_width(main.width / super::COMMUNITY_SCALE);
    assert_eq!(key.1, (wide / 2.).round() as u32);
    assert!(main.animate_staged(finished).is_none());
    assert!(main.animate_staged(Message::Community(C::Person(Some(at)))).is_none());
    assert_eq!(main.community_person, Some(at));
    assert!(main.person_fade.value());
    main.width = 840.0;
    assert!(main.animate_staged(press()).is_some(), "resize needs a new resolution");
}

#[test]
fn opening_a_player_profile_from_a_title_sheet_closes_the_title_sheet() {
    use crate::community_screen::{Message as C, Reading};
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-community-titles").unwrap();
    let _ = main.update(super::Message::Community(C::Read(Reading::Title { code: "registered".into(), who: None })));
    assert!(main.read_fade.value(), "title sheet opens");
    assert!(!main.read_over_person, "opened from Titles tab, not over a profile");
    let _ = main.update(super::Message::Community(C::Person(Some(0))));
    assert!(main.person_fade.value(), "profile panel opens");
    assert!(main.community_reading.is_none(), "the holders grid is released before the first profile frame");
    assert!(!main.read_fade.value(), "title sheet closes instead of staying on top of the profile");
}

#[cfg(feature = "gpu-tests")]
#[test]
fn long_replay_labels_leave_room_for_the_whole_accuracy() {
    let (_, main) = crate::gallery::main_states(crate::lang::Lang::Ru).into_iter().find(|(name, _)| name == "main-rest").unwrap();
    let entry = main.chosen_entry().unwrap();
    let mut shown = main.shown(entry);
    shown.player = "A player with a very long name".repeat(3);
    shown.map = "Mega Ultra Cool Collab Extra".repeat(10);
    shown.accuracy = "100,00%".into();
    for width in [480.0, 720.0, 1000.0] {
        let mut screen = iced_test::Simulator::with_size(crate::settings(), iced::Size::new(width, 400.0), main.block(entry, &shown, &shown, 1.0, true));
        let accuracy = screen.find("100,00%").unwrap().bounds();
        let map = screen.find(shown.map.clone()).unwrap().bounds();
        assert!(accuracy.x >= 0.0 && accuracy.x + accuracy.width <= width, "{accuracy:?}");
        assert!(map.x + map.width <= accuracy.x, "{map:?} {accuracy:?}");
    }
}

#[test]
fn shared_replay_avatars_use_cached_profiles_without_a_community_catalogue() {
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-community-person").unwrap();
    main.community = None;
    main.everyone.clear();
    main.people_cards.insert("guest".into(), crate::community::wire::Card { username: "Guest".into(), avatar_url: "https://a.ppy.sh/123".into(), ..Default::default() });
    assert_eq!(main.shared_avatar("GUEST"), Some("https://a.ppy.sh/123"));
    assert_eq!(main.shared_avatar("Unknown"), None);
}

#[cfg(feature = "gpu-tests")]
#[test]
fn a_cached_profile_keeps_its_content_and_close_control_while_updating() {
    let backdrop = crate::ui::backdrop_handle();
    for lang in crate::lang::Lang::ALL {
        let (_, mut main) = crate::gallery::main_states(lang).into_iter().find(|(name, _)| name == "main-community-person").unwrap();
        main.settings.token = "test-account".into();
        main.settings.chat_id = Some(-42);
        main.community.as_mut().unwrap().staged = false;
        let at = main.community_person.unwrap();
        let person = main.community.as_ref().unwrap().people[at].clone();
        main.sync_dossiers();
        let mut dossier = main.community.as_ref().unwrap().me.clone().unwrap();
        dossier.person = person.clone();
        main.people_dossiers.insert(person.id, dossier);
        main.dossier_cache.request(person.id, std::time::Instant::now(), super::unix_now()).unwrap();
        main.person_fade = iced::Animation::new(true);
        for width in [980.0, 1440.0] {
            main.width = width;
            main.height = 1100.0;
            let mut ui = iced_test::Simulator::with_size(crate::settings(), iced::Size::new(width, main.height), crate::gallery::main_frame(&main, &backdrop));
            assert!(ui.find(person.name.as_str()).is_ok());
            if let Ok(dir) = std::env::var("DOSSIER_DOSSIER_REVIEW") {
                std::fs::create_dir_all(&dir).unwrap();
                ui.snapshot(&crate::theme::theme()).unwrap().matches_image(std::path::Path::new(&dir).join(format!("cached-profile-{}-{}", lang.tag(), width as u32))).unwrap();
            }
        }
    }
}

#[test]
fn a_play_witness_saw_is_told_only_by_a_paired_device_and_counted_when_it_arrives() {
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-community-person").unwrap();
    let queue_path = std::env::temp_dir().join(format!("dossier-witness-main-{}.json", std::process::id()));
    main.witness_delivery = crate::witness_delivery::Queue::load(queue_path.clone());
    let replay = include_bytes!("../../tests/fixtures/witness.osr");
    let player = dossier_replay::Replay::heading(replay).unwrap().player;
    let hex: String = replay.iter().map(|byte| format!("{byte:02x}")).collect();
    let kept = crate::witness::Kept { osr: hex, passed: true, watched: Some(false), ..Default::default() };
    main.settings.token.clear();
    assert!(main.tell_task(&kept).is_none(), "an unpaired device told a play");
    main.settings.token = "test-account".into();
    for person in main.community.as_mut().unwrap().people.iter_mut().filter(|person| person.you) {
        person.name = player.clone();
    }
    assert!(main.tell_task(&kept).is_some());
    assert!(main.tell_task(&crate::witness::Kept { watched: Some(true), ..kept.clone() }).is_none());
    let owner = crate::witness_delivery::owner(&main.settings.server, &main.settings.token);
    let delivery = main.witness_delivery.ready(&owner, std::time::Instant::now()).unwrap();
    let _ = main.update(super::Message::WitnessDelivered(delivery.clone(), Err(crate::bot::Refused::Network("offline".into()))));
    assert_eq!((main.witness.told, main.witness.pending, main.witness.untold), (0, 1, false));
    let later = std::time::Instant::now() + std::time::Duration::from_secs(60);
    assert_eq!(main.witness_delivery.ready(&owner, later), Some(delivery.clone()));
    let _ = main.update(super::Message::WitnessDelivered(delivery, Ok(())));
    assert_eq!((main.witness.told, main.witness.pending, main.witness.untold), (1, 0, false));
    main.witness.take(&crate::witness::Event::Gone);
    assert_eq!((main.witness.told, main.witness.status.clone()), (1, crate::witness::Status::Absent));
    let _ = std::fs::remove_file(queue_path);
}

#[test]
fn the_overlay_switch_reaches_the_running_witness_with_the_language_and_the_journal() {
    use crate::settings_screen::Message as P;
    use crate::witness::Overlay;
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-prefs-witness").unwrap();
    let control = std::sync::Arc::new(crate::witness::Control::default());
    main.witness_control = Some(control.clone());
    main.settings.lang = crate::lang::Lang::En;
    main.settings.witness_overlay = false;
    main.settings.token = "linked".into();
    assert_eq!(control.overlay(), None);
    let _ = main.update(super::Message::Prefs(P::WitnessOverlay(true)));
    assert!(main.settings.witness_overlay);
    assert_eq!(control.overlay(), Some(Overlay { english: true, keeps: true, keeps_failed: false, offers: true }), "a linked player is offered to send a play");
    let _ = main.update(super::Message::Prefs(P::WitnessFailed(true)));
    assert_eq!(control.overlay(), Some(Overlay { english: true, keeps: true, keeps_failed: true, offers: true }), "the tile may say a failed play was saved");
    let _ = main.update(super::Message::Prefs(P::WitnessFailed(false)));
    let _ = main.update(super::Message::Prefs(P::OverlayScale(1.0)));
    assert_eq!(main.settings.overlay_scale, 130);
    let _ = main.update(super::Message::Prefs(P::OverlayShows("pp", false)));
    assert!(!main.settings.overlay_pp && main.settings.overlay_look().scale == 130 && !main.settings.overlay_look().pp);
    let _ = main.update(super::Message::Witness(crate::witness::Event::OverlayScale(90)));
    assert_eq!(main.settings.overlay_scale, 90, "a size chosen in the game is kept");
    let _ = main.update(super::Message::Prefs(P::Witness(false)));
    assert_eq!(control.overlay(), Some(Overlay { english: true, keeps: false, keeps_failed: false, offers: true }), "the tile may not say a play was saved");
    let _ = main.update(super::Message::Prefs(P::PickLang(crate::lang::Lang::Ru)));
    assert_eq!(control.overlay(), Some(Overlay { english: false, keeps: false, keeps_failed: false, offers: true }));
    let _ = main.update(super::Message::Prefs(P::WitnessOverlay(false)));
    assert_eq!(control.overlay(), None);
}

#[test]
fn local_scores_go_to_the_bot_only_when_asked_for_once_at_a_time_and_from_where_the_last_left_off() {
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-community-person").unwrap();
    main.settings.token = "test-account".into();
    main.settings.sources = vec![crate::sources::Source { kind: crate::sources::Kind::Stable, root: std::path::PathBuf::from("/no/such/client"), on: true, ..crate::sources::shared(true) }];
    main.gallery = false;
    let _ = main.history_task(true);
    assert!(!main.history_running, "nothing is told unless the person asked for it");
    let _ = main.update(super::Message::Prefs(crate::settings_screen::Message::WitnessHistory(true)));
    assert!(main.settings.history_share && main.history_running && main.settings.history_sent == 0);
    assert!(main.history_at.is_some());
    let _ = main.history_task(true);
    assert!(main.history_running, "a second sync does not start while one is going");
    let _ = main.update(super::Message::HistoryTold(crate::history::Sent { kept: 40, through: 1_700_000_000, failed: false }));
    assert!(!main.history_running);
    assert_eq!((main.witness.history_told, main.settings.history_sent, main.witness.history_failed), (40, 1_700_000_000, false));
    let _ = main.history_task(false);
    assert!(!main.history_running, "a new sync waits for its turn");
    let _ = main.history_task(true);
    let _ = main.update(super::Message::HistoryTold(crate::history::Sent { kept: 0, through: 0, failed: true }));
    assert_eq!((main.witness.history_failed, main.settings.history_sent), (true, 1_700_000_000), "a failure leaves the mark where it was");
    let _ = main.update(super::Message::Prefs(crate::settings_screen::Message::WitnessHistory(false)));
    main.history_at = None;
    let _ = main.history_task(true);
    assert!(!main.history_running && !main.settings.history_share);
    main.settings.history_share = true;
    main.settings.token.clear();
    let _ = main.history_task(true);
    assert!(!main.history_running, "an unpaired device tells nothing");
}

#[test]
fn a_cached_dossier_stays_visible_during_refresh_and_catalogue_reordering() {
    use crate::community::wire;
    use crate::dossier_cache::Entry;
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-community-person").unwrap();
    main.settings.token = "test-account".into();
    main.settings.chat_id = Some(-42);
    main.community.as_mut().unwrap().staged = false;
    let at = main.community.as_ref().unwrap().people.iter().position(|person| !person.you).unwrap();
    let person = main.community.as_ref().unwrap().people[at].clone();
    main.community_person = Some(at);
    main.sync_dossiers();
    let time = super::unix_now();
    let request = main.dossier_cache.request(person.id, std::time::Instant::now(), time).unwrap();
    let dossier = wire::Me {
        person: wire::Person { id: person.id, name: person.name.clone(), ..Default::default() },
        points: 123,
        recent: vec![wire::Recent { play: wire::Play { map: wire::Map { title: "Cached map".into(), ..Default::default() }, ..Default::default() }, ..Default::default() }],
        ..Default::default()
    };
    let probe = main.now + std::time::Duration::from_millis(80);
    main.person_fade = iced::Animation::new(false).duration(super::PANEL_SHOW).go(true, main.now);
    let entered = main.person_fade.interpolate(0., 1., probe);
    assert!(entered > 0. && entered < 1.);
    let fade = main.person_fade.value();
    let _ = main.update(super::Message::PersonDossierCached(request.clone(), Some(Entry { saved_at: time - 120, dossier })));
    assert_eq!(main.people_dossiers[&person.id].points, 123);
    assert!(main.dossier_cache.loading(person.id));
    assert_eq!(main.person_fade.interpolate(0., 1., probe), entered);
    assert_eq!(main.person_fade.value(), fade);
    let _ = main.update(super::Message::PersonDossier(request.clone(), Err("offline".into())));
    assert_eq!(main.people_dossiers[&person.id].points, 123);
    assert!(!main.dossier_cache.loading(person.id));
    let retry = main.dossier_cache.request(person.id, std::time::Instant::now() + std::time::Duration::from_secs(20), time + 20).unwrap();
    let refreshed = wire::Me {
        points: 124,
        ..main.dossier_cache.get(person.id).unwrap().dossier.clone()
    };
    let _ = main.update(super::Message::PersonDossier(retry, Ok(refreshed)));
    assert_eq!(main.people_dossiers[&person.id].points, 124);
    assert_eq!(main.person_fade.interpolate(0., 1., probe), entered);
    assert_eq!(main.person_fade.value(), fade);
    let fresh = wire::Community {
        chat: Some(-42),
        people: vec![wire::Person { id: person.id, name: person.name.clone(), ..Default::default() }],
        ..Default::default()
    };
    let _ = main.update(super::Message::CommunityArrived(Ok(fresh)));
    assert_eq!(main.community_person, Some(0), "selection follows identity, not the former row position");
    let shown = &main.people_dossiers[&person.id];
    assert_eq!(shown.points, 124);
    assert!(main.community.as_ref().unwrap().maps[shown.recent[0].map].line.contains("Cached map"));
    assert_eq!(main.person_fade.interpolate(0., 1., probe), entered, "refresh must not restart the opening animation");
    main.settings.chat_id = Some(-43);
    main.sync_dossiers();
    assert!(main.people_dossiers.is_empty());
    let late = wire::Me { person: wire::Person { id: person.id, ..Default::default() }, points: 999, ..Default::default() };
    let _ = main.update(super::Message::PersonDossier(request, Ok(late)));
    assert!(main.people_dossiers.is_empty(), "an old group's response must not enter the new cache");
}

#[test]
fn selected_community_switches_do_not_restart_panel_animations() {
    use crate::community_screen::{Message as C, PeopleFrom, Section, Standing};
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-community-boards").unwrap();
    for standing in [Standing::Adaptive, Standing::General] {
        let _ = main.update(super::Message::Community(C::Standing(standing)));
        let started = main.shift_at;
        let _ = main.update(super::Message::Community(C::Standing(standing)));
        assert_eq!(main.shift_at, started);
    }
    for board in crate::community::Board::ALL {
        let _ = main.update(super::Message::Community(C::Board(board)));
        let started = main.shift_at;
        let _ = main.update(super::Message::Community(C::Board(board)));
        assert_eq!(main.shift_at, started);
    }
    for section in [Section::People, Section::Profile, Section::Feed, Section::Boards, Section::Titles] {
        let _ = main.update(super::Message::Community(C::Section(section)));
        let started = main.section_at;
        let _ = main.update(super::Message::Community(C::Section(section)));
        assert_eq!(main.section_at, started);
    }
    for from in [PeopleFrom::Game, PeopleFrom::Chat] {
        let _ = main.update(super::Message::Community(C::PeopleFrom(from)));
        let started = main.shift_at;
        let _ = main.update(super::Message::Community(C::PeopleFrom(from)));
        assert_eq!(main.shift_at, started);
    }
    for filter in crate::chronicle::Filter::ALL {
        let _ = main.update(super::Message::Community(C::Filter(filter)));
        let started = main.stream_at;
        let _ = main.update(super::Message::Community(C::Filter(filter)));
        assert_eq!(main.stream_at, started);
        assert_eq!(main.feed_filter, filter);
    }
}

#[cfg(feature = "gpu-tests")]
fn seen(main: &super::Main) -> ::image::RgbaImage {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let shot = crate::gallery::snapshot_main(main, iced::Size::new(1180.0, 760.0)).expect("a frame");
    let stem = std::env::temp_dir().join(format!("dossier-feed-motion-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let file = crate::gallery::write_snapshot(&shot, &stem).expect("written");
    let pixels = ::image::open(&file).expect("read back").to_rgba8();
    let _ = std::fs::remove_file(file);
    pixels
}

#[cfg(feature = "gpu-tests")]
fn moved(a: &::image::RgbaImage, b: &::image::RgbaImage) -> (f64, u32) {
    assert_eq!(a.dimensions(), b.dimensions());
    let mut sum = 0u64;
    let (mut top, mut bottom) = (u32::MAX, 0u32);
    for (y, (one, other)) in a.rows().zip(b.rows()).enumerate() {
        let row: u64 = one.zip(other).map(|(p, q)| p.0.iter().zip(q.0.iter()).map(|(x, y)| u64::from(x.abs_diff(*y))).sum::<u64>()).sum();
        if row > 0 {
            top = top.min(y as u32);
            bottom = bottom.max(y as u32);
        }
        sum += row;
    }
    (sum as f64 / (f64::from(a.width()) * f64::from(a.height()) * 4.0), if top == u32::MAX { 0 } else { bottom - top + 1 })
}

#[test]
fn a_failed_refresh_keeps_the_data_shown_remembers_how_old_it_is_and_a_new_try_does_not_blink_the_notice_away() {
    use crate::community_screen::Fetch;
    let mut main = feed_at_rest();
    main.settings.token = "token".into();
    let shown = main.community.as_ref().unwrap().people.len();
    main.community_fetch = Fetch::Fresh(1_000);
    let _ = main.update(super::Message::CommunityArrived(Err(crate::bot::Refused::Network("offline".into()))));
    assert_eq!(main.community_fetch, Fetch::Failed(Some(1_000), crate::community_screen::Fault::Offline));
    assert_eq!(main.community.as_ref().unwrap().people.len(), shown);
    let _ = main.update(super::Message::CommunityArrived(Err(crate::bot::Refused::Network("offline".into()))));
    assert_eq!(main.community_fetch, Fetch::Failed(Some(1_000), crate::community_screen::Fault::Offline), "a second failure keeps the time of the last good answer");
    let _ = main.community_task(true);
    assert_eq!(main.community_fetch, Fetch::Failed(Some(1_000), crate::community_screen::Fault::Offline), "a new try does not hide the notice");
    let _ = main.update(super::Message::CommunityArrived(Ok(crate::community::wire::Community { chat: Some(-42), ..Default::default() })));
    assert!(matches!(main.community_fetch, Fetch::Fresh(_)));
}

fn feed_at_rest() -> super::Main {
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-community-feed").unwrap();
    main.now_unix = super::unix_now();
    main.behind_fade = iced::Animation::new(false);
    let _ = main.update(super::Message::Tick(std::time::Instant::now()));
    main
}

fn happen(main: &mut super::Main, message: super::Message) -> std::time::Instant {
    let at = std::time::Instant::now();
    let _ = main.update(super::Message::Tick(at));
    let _ = main.update(message);
    at
}

#[cfg(feature = "gpu-tests")]
fn at_once(main: &mut super::Main, at: std::time::Instant) -> ::image::RgbaImage {
    let _ = main.update(super::Message::Tick(at));
    seen(main)
}

#[cfg(feature = "gpu-tests")]
fn after(main: &mut super::Main, wait: std::time::Duration) -> ::image::RgbaImage {
    std::thread::sleep(wait);
    let _ = main.update(super::Message::Tick(std::time::Instant::now()));
    seen(main)
}

#[test]
fn a_refused_device_is_told_apart_from_a_lost_connection_and_an_unwell_server() {
    use crate::bot::Refused;
    use crate::community_screen::Fault;
    assert_eq!(Fault::of(&Refused::Network("timed out".into())), Fault::Offline);
    assert_eq!(Fault::of(&Refused::Said("401".into())), Fault::Denied);
    assert_eq!(Fault::of(&Refused::Said("500".into())), Fault::Server);
    assert_eq!(Fault::of(&Refused::NotThere), Fault::Server);
}

#[test]
fn the_refresh_button_is_there_for_a_guest_too_and_does_not_stay_running() {
    use crate::community_screen::{pulse, Pulse};
    let mut main = feed_at_rest();
    assert!(main.settings.token.is_empty());
    let state = |main: &super::Main| pulse(&main.community_ground(main.community.as_ref().unwrap(), false));
    assert_eq!(state(&main), Some(Pulse::Idle));
    let _ = main.update(super::Message::Community(crate::community_screen::Message::Again));
    assert!(main.refresh_asked);
    let _ = main.update(super::Message::CommunityArrived(Ok(Default::default())));
    assert!(!main.refresh_asked);
    main.now = std::time::Instant::now();
    assert_eq!(state(&main), Some(Pulse::Done), "the feed has arrived");
    main.refresh_answered = Some(std::time::Instant::now() - std::time::Duration::from_secs(3));
    main.now = std::time::Instant::now();
    assert_eq!(state(&main), Some(Pulse::Idle), "and goes back to the resting one");
}

#[test]
fn the_refresh_button_goes_from_ready_to_running_to_done_and_back_and_a_refused_device_offers_to_connect() {
    use crate::community_screen::{pulse, Fault, Fetch, Pulse};
    let mut main = feed_at_rest();
    main.settings.token = "token".into();
    main.community.as_mut().unwrap().staged = false;
    main.community_fetch = Fetch::Fresh(super::unix_now());
    let state = |main: &super::Main| pulse(&main.community_ground(main.community.as_ref().unwrap(), false));
    assert_eq!(state(&main), Some(Pulse::Idle));

    let _ = main.update(super::Message::Community(crate::community_screen::Message::Again));
    assert_eq!(state(&main), Some(Pulse::Running));

    let _ = main.update(super::Message::CommunityArrived(Ok(crate::community::wire::Community { chat: Some(-42), ..Default::default() })));
    assert_eq!(state(&main), Some(Pulse::Done));
    main.refresh_answered = Some(std::time::Instant::now() - std::time::Duration::from_secs(3));
    main.now = std::time::Instant::now();
    assert_eq!(state(&main), Some(Pulse::Idle), "the word goes back to the resting one after two seconds");

    let _ = main.update(super::Message::CommunityArrived(Ok(crate::community::wire::Community { chat: Some(-42), ..Default::default() })));
    assert_eq!(state(&main), Some(Pulse::Idle), "a quiet poll does not flash the button");

    let _ = main.update(super::Message::CommunityArrived(Err(crate::bot::Refused::Said("401".into()))));
    assert_eq!(state(&main), Some(Pulse::Failed(Fault::Denied)));
    assert_eq!(main.notice_kept.map(|(_, fault)| fault), Some(Fault::Denied));

    let _ = main.update(super::Message::Community(crate::community_screen::Message::Reconnect));
    assert_eq!(main.overlay, super::Overlay::Settings);
    assert_eq!(main.side, super::Side::Bot);
}

#[test]
fn pasting_a_map_link_outside_the_constructor_opens_a_free_pool() {
    let mut main = feed_at_rest();
    main.pools.loaded = true;
    main.pools.dir = std::env::temp_dir().join(format!("dossier-pool-paste-main-{}", std::process::id()));
    main.overlay = super::Overlay::None;
    let _ = main.update(super::Message::PoolClipboard("ordinary text".into()));
    assert_eq!(main.overlay, super::Overlay::None);
    let _ = main.update(super::Message::PoolClipboard("https://osu.ppy.sh/beatmaps/123".into()));
    assert_eq!(main.overlay, super::Overlay::Community);
    assert_eq!(main.community_section, crate::community_screen::Section::Pools);
    assert_eq!(main.pools.editing().unwrap().frame, crate::pools::Frame::Free);
    assert!(matches!(main.pools.finding, Some(crate::pools_screen::Finding::Asking)));
    let _ = std::fs::remove_dir_all(&main.pools.dir);
}

#[test]
fn dropping_a_chart_or_pool_opens_the_constructor() {
    use crate::community_screen::{Message as C, Section};
    let mut main = feed_at_rest();
    main.pools.loaded = true;
    main.pools.dir = std::env::temp_dir().join(format!("dossier-pool-drop-main-{}", std::process::id()));
    main.overlay = super::Overlay::None;
    let _ = main.update(super::Message::Dropped(std::path::PathBuf::from("example.OSU")));
    assert_eq!(main.overlay, super::Overlay::Community);
    assert_eq!(main.community_section, Section::Pools);
    assert!(main.pools.importing.is_some());
    let _ = main.update(super::Message::Dropped(std::path::PathBuf::from("example.POOL")));
    assert_eq!(main.overlay, super::Overlay::Community);
    assert_eq!(main.community_section, Section::Pools);
    let _ = main.update(super::Message::Community(C::Pools(crate::pools_screen::Message::Back)));
    main.overlay = super::Overlay::None;
    let _ = main.update(super::Message::Dropped(std::path::PathBuf::from("example.OSZ")));
    assert_eq!(main.overlay, super::Overlay::Community);
    assert!(main.pools.importing.is_some());
    let _ = main.update(super::Message::Community(C::Pools(crate::pools_screen::Message::Back)));
    assert!(main.pools.importing.is_none());
    let _ = std::fs::remove_dir_all(&main.pools.dir);
}

#[test]
fn a_late_journal_thumbnail_does_not_replace_a_sharp_pool_cover() {
    let mut main = feed_at_rest();
    let small = iced::widget::image::Handle::from_rgba(176, 100, vec![0; 176 * 100 * 4]);
    let large = iced::widget::image::Handle::from_rgba(768, 432, vec![0; 768 * 432 * 4]);
    let hash = "pool-cover".to_owned();
    let _ = main.update(super::Message::Thumb(hash.clone(), small.clone()));
    let _ = main.update(super::Message::Thumb(hash.clone(), large.clone()));
    let _ = main.update(super::Message::Thumb(hash.clone(), small));
    assert_eq!(main.thumbs[&hash].id(), large.id());
}

#[test]
fn pool_best_plays_follow_the_own_profile_and_clear_when_it_is_removed() {
    let mut main = feed_at_rest();
    main.osu_card = None;
    main.community_card = Some(crate::community::wire::Card {
        top_scores: vec![crate::community::wire::Score { beatmap_id: 42.0, pp: 100.0, ..Default::default() }],
        ..Default::default()
    });
    main.remerge();
    assert_eq!(main.pools.best.as_ref().unwrap()[0].beatmap_id, 42.0);
    main.community_card = None;
    main.remerge();
    assert!(main.pools.best.is_none());
}

#[test]
fn the_sidebar_shows_pools_hides_comparing_and_opening_pools_loads_the_shelf() {
    use crate::community_screen::{Message as C, Section};
    use crate::sidebar::Entry;
    let mut main = feed_at_rest();
    main.pools.dir = std::env::temp_dir().join(format!("dossier-main-pools-{}", std::process::id()));
    let entries = main.community_entries();
    assert!(entries.iter().any(|entry| matches!(entry, Entry::Item { key: "pools", .. })), "pools are shown in the sidebar");
    assert!(!entries.iter().any(|entry| matches!(entry, Entry::Item { key: "compare", .. })), "comparing is switched off for now");
    assert!(entries.iter().any(|entry| matches!(entry, Entry::Item { key: "duels", .. })));
    let _ = main.update(super::Message::Community(C::Go(Section::Pools, None)));
    assert_eq!(main.community_section, Section::Pools);
    assert!(main.pools.loaded);
    assert_eq!(main.pools.screen, crate::pools_screen::Screen::Shelf);
    let _ = std::fs::remove_dir_all(&main.pools.dir);
}

#[cfg(feature = "gpu-tests")]
#[test]
fn a_play_arriving_in_the_feed_opens_its_row_instead_of_pushing_the_rest_down_at_once() {
    let mut main = feed_at_rest();
    let before = seen(&main);
    let at = happen(&mut main, super::Message::LiveArrive);
    let just = at_once(&mut main, at);
    let settled = after(&mut main, std::time::Duration::from_secs_f32(crate::ui::APPEAR + 0.15));
    let (jump, _) = moved(&before, &just);
    let (whole, _) = moved(&before, &settled);
    assert!(whole > 0.2, "the arrival is on screen: {whole}");
    assert!(jump < whole * 0.25, "the first frame after the arrival moved {jump} of the {whole} it ends up moving");
}

#[cfg(feature = "gpu-tests")]
#[test]
fn rows_that_leave_the_feed_close_gradually_instead_of_vanishing_at_once() {
    use crate::community_screen::Message as C;
    let mut main = feed_at_rest();
    main.feed_filter = crate::chronicle::Filter::News;
    let before = seen(&main);
    let at = happen(&mut main, super::Message::Community(C::ChannelRemove("osunewsru".into())));
    assert!(main.feed_leaving.busy(), "the removed channel's rows are kept to leave");
    let just = at_once(&mut main, at);
    let settled = after(&mut main, std::time::Duration::from_secs_f32(crate::ui::APPEAR + 0.15));
    let (jump, _) = moved(&before, &just);
    let (whole, _) = moved(&before, &settled);
    assert!(whole > 0.1, "the rows are gone in the end: {whole}");
    assert!(jump < whole * 0.25, "the first frame after the removal moved {jump} of the {whole} it ends up moving");
    assert!(!main.feed_leaving.busy(), "the kept rows are let go once they have left");
}

#[cfg(feature = "gpu-tests")]
#[test]
fn a_play_that_drops_out_of_the_answer_closes_with_its_own_player_and_map_even_when_the_people_are_reordered() {
    let mut main = feed_at_rest();
    let before_frame = seen(&main);
    let before = main.feed_before();
    let catalog = main.community.as_mut().unwrap();
    catalog.live.remove(0);
    catalog.people.reverse();
    let count = catalog.people.len();
    for play in &mut catalog.live {
        play.who = count - 1 - play.who;
    }
    for happened in &mut catalog.feed {
        happened.who = count - 1 - happened.who;
    }
    main.fresh_from(before);
    assert!(main.feed_leaving.busy(), "the dropped play is kept to leave");
    let at = std::time::Instant::now();
    let just = at_once(&mut main, at);
    let settled = after(&mut main, std::time::Duration::from_secs_f32(crate::ui::APPEAR + 0.15));
    let (jump, _) = moved(&before_frame, &just);
    let (whole, _) = moved(&before_frame, &settled);
    assert!(whole > 0.05, "the row is gone in the end: {whole}");
    assert!(jump < whole * 0.25, "the first frame moved {jump} of the {whole}");
}

#[test]
fn a_feed_that_only_gains_rows_keeps_none_to_leave() {
    let mut main = feed_at_rest();
    let _ = happen(&mut main, super::Message::LiveArrive);
    assert!(!main.feed_leaving.busy());
}

#[cfg(feature = "gpu-tests")]
#[test]
fn a_news_picture_has_its_room_before_it_arrives_and_fades_into_it() {
    let mut main = feed_at_rest();
    main.feed_filter = crate::chronicle::Filter::News;
    main.news.stories[0].at = main.now_unix + 60;
    let url = "test://story-picture".to_owned();
    main.news.stories[0].image = Some(url.clone());
    let bare = seen(&main);
    main.news_asked.insert(url.clone());
    let waiting = seen(&main);
    let lower = (bare.height() as f32 * 0.5) as u32;
    assert!((lower..bare.height()).all(|y| (0..bare.width()).all(|x| bare.get_pixel(x, y) == waiting.get_pixel(x, y))), "asking for a picture moves nothing: its slot is there from the first frame");

    let picture = iced::widget::image::Handle::from_rgba(192, 108, vec![200u8; 192 * 108 * 4]);
    let at = happen(&mut main, super::Message::NewsPicture(url, Some(picture)));
    let just = at_once(&mut main, at);
    let settled = after(&mut main, std::time::Duration::from_secs_f32(crate::chronicle::PICTURE_FADE + 0.15));
    let (jump, _) = moved(&waiting, &just);
    let (whole, _) = moved(&waiting, &settled);
    assert!(whole > 0.003, "the picture is on screen: {whole}");
    assert!(jump < whole * 0.25, "the first frame after the picture came changed {jump} of {whole}");
    let below = (settled.height() as f32 * 0.58) as u32;
    let unmoved = (below..settled.height()).all(|y| (0..settled.width()).all(|x| settled.get_pixel(x, y) == waiting.get_pixel(x, y)));
    assert!(unmoved, "only the picture's own box and the highlight changed; nothing below the picture moved");
}

#[cfg(feature = "gpu-tests")]
#[test]
fn a_news_picture_that_never_comes_leaves_its_slot_where_it_was() {
    let mut main = feed_at_rest();
    main.feed_filter = crate::chronicle::Filter::News;
    main.news.stories[0].at = main.now_unix + 60;
    let url = "test://lost-picture".to_owned();
    main.news.stories[0].image = Some(url.clone());
    main.news_asked.insert(url.clone());
    let waiting = seen(&main);
    let at = happen(&mut main, super::Message::NewsPicture(url, None));
    let just = at_once(&mut main, at);
    let settled = after(&mut main, std::time::Duration::from_secs_f32(crate::chronicle::PICTURE_FADE + 0.15));
    let lower = (waiting.height() as f32 * 0.5) as u32;
    for frame in [&just, &settled] {
        assert!((lower..waiting.height()).all(|y| (0..waiting.width()).all(|x| waiting.get_pixel(x, y) == frame.get_pixel(x, y))), "the rows below did not move");
    }
}

#[test]
fn filter_switches_only_restart_the_timeline_transition() {
    use crate::chronicle::Filter;
    use crate::community_screen::Message as CommunityMessage;
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-community-feed").unwrap();
    let section = main.section_at;
    let shift = main.shift_at;
    for filter in [Filter::Plays, Filter::News, Filter::All] {
        let previous = main.stream_at;
        let _ = main.update(super::Message::Community(CommunityMessage::Filter(filter)));
        assert!(main.stream_at > previous);
        assert_eq!((main.section_at, main.shift_at), (section, shift));
        let same = main.stream_at;
        let _ = main.update(super::Message::Community(CommunityMessage::Filter(filter)));
        assert_eq!(main.stream_at, same, "clicking the selected filter must not replay its animation");
    }
}

#[test]
fn vertical_arrows_scroll_through_collapsed_maps_and_enter_opens() {
    use super::select::Focus;
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-hover").unwrap();
    main.gallery = false;
    main.group = crate::carousel::Group::Maps;
    let rows = main.laid().rows.clone();
    let chosen = main.chosen;
    let heads: Vec<usize> = rows.iter().filter_map(|row| match row { crate::carousel::Row::Head { first, open: false, .. } => Some(*first), _ => None }).collect();
    for _ in 0..rows.len() {
        let _ = main.update(super::Message::Key(iced::keyboard::key::Named::ArrowDown));
    }
    assert_eq!(main.laid().rows, rows, "no group opened on the way");
    assert_eq!(main.chosen, chosen);
    assert_eq!(main.focus, Some(Focus::Head(*heads.last().unwrap())), "the light rests on the last row");
    let _ = main.update(super::Message::PoolHot(crate::pools_screen::Hot::Confirm));
    assert_eq!(main.chosen, heads.last().copied(), "enter opens the lit group");
    assert_eq!(main.focus, None);
}

#[test]
fn wheel_moves_the_carousel_immediately_and_can_reverse_without_inertia() {
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-hover").unwrap();
    main.gallery = false;
    main.height = 360.0;
    main.group = crate::carousel::Group::Flat;
    let start = main.carousel_target();
    main.scroll = Some(start);
    let _ = main.update(super::Message::Wheel(-1.0));
    assert_eq!(main.scroll, Some(start - super::select::WHEEL_STEP));
    assert_eq!(main.scroll_speed, 0.0);
    let _ = main.update(super::Message::Wheel(1.0));
    assert_eq!(main.scroll, Some(start));
    assert_eq!(main.scroll_speed, 0.0);
}

#[test]
fn dragging_the_carousel_moves_it_with_the_pointer_and_a_fling_carries_on() {
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-hover").unwrap();
    main.gallery = false;
    main.height = 360.0;
    main.group = crate::carousel::Group::Flat;
    let start = main.carousel_target();
    let _ = main.update(super::Message::CarouselDrag(-40.0));
    assert_eq!(main.scroll, Some(start - 40.0));
    let _ = main.update(super::Message::CarouselDrop(-400.0));
    assert!(main.carousel_target() < start - 40.0, "a fling goes further than the hand");
}

#[test]
fn stepping_keeps_the_chosen_row_in_place_and_then_glides() {
    use super::{select, Main};
    use std::time::{Duration, Instant};
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-hover").unwrap();
    main.gallery = false;
    main.height = 360.0;
    main.group = crate::carousel::Group::Flat;
    let start = Instant::now();
    main.now = start;
    main.spring_carousel(start);
    main.spring_carousel(start + Duration::from_secs(2));
    let place = |main: &Main| {
        let laid = main.laid();
        let shown = main.display(&laid);
        main.scroll.unwrap() + select::row_top(&shown.rows, &shown.factors, main.chosen).unwrap()
    };
    let before_next = {
        let laid = main.laid();
        let shown = main.display(&laid);
        let next = crate::carousel::step(&main.laid().order, main.chosen, 1).unwrap();
        main.scroll.unwrap() + select::row_top(&shown.rows, &shown.factors, Some(next)).unwrap()
    };
    let _ = main.update(super::Message::Step(1));
    assert_eq!(main.focus, Some(select::Focus::Replay(crate::carousel::step(&main.laid().order, main.chosen, 1).unwrap())), "the arrow only moves the light");
    let _ = main.update(super::Message::PoolHot(crate::pools_screen::Hot::Confirm));
    assert!((place(&main) - before_next).abs() < 0.5, "the newly chosen row jumped from {before_next} to {}", place(&main));
    let mut at = start + Duration::from_secs(2);
    let mut seen = Vec::new();
    for _ in 0..30 {
        at += Duration::from_millis(16);
        main.now = at;
        main.spring_carousel(at);
        seen.push(place(&main));
    }
    let biggest = seen.windows(2).map(|pair| (pair[1] - pair[0]).abs()).fold(0.0f32, f32::max);
    assert!(biggest < 24.0, "a single frame moved {biggest} px: {seen:?}");
}

#[test]
fn jumping_to_another_group_moves_every_head_without_a_leap() {
    use super::{select, Main};
    use std::collections::HashMap;
    use std::time::{Duration, Instant};
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-hover").unwrap();
    main.gallery = false;
    main.height = 520.0;
    main.group = crate::carousel::Group::Maps;
    let start = Instant::now();
    main.now = start;
    main.spring_carousel(start);
    main.spring_carousel(start + Duration::from_secs(2));
    let heads = |main: &Main| -> HashMap<String, f32> {
        let laid = main.laid();
        let shown = main.display(&laid);
        let mut out = HashMap::new();
        for (index, row) in shown.rows.iter().enumerate() {
            if let crate::carousel::Row::Head { title, first, .. } = row {
                out.insert(format!("{title}{first}"), main.scroll.unwrap() + select::shown_top(&shown.rows, &shown.factors, index));
            }
        }
        out
    };
    for by in [1, 1, -1] {
        let mut at = main.now + Duration::from_secs(2);
        main.now = at;
        main.spring_carousel(at);
        let mut last = heads(&main);
        let _ = main.update(super::Message::Jump(by));
        for frame in 0..40 {
            at += Duration::from_millis(16);
            main.now = at;
            main.spring_carousel(at);
            let now = heads(&main);
            for (name, y) in &now {
                if let Some(was) = last.get(name) {
                    assert!((y - was).abs() < 28.0, "jump {by}, frame {frame}: {name} moved from {was} to {y}; before {:?} after {:?}", { let mut v: Vec<_> = last.iter().collect(); v.sort_by(|a, b| a.1.total_cmp(b.1)); v }, { let mut v: Vec<_> = now.iter().collect(); v.sort_by(|a, b| a.1.total_cmp(b.1)); v });
                }
            }
            last = now;
        }
    }
}

#[test]
fn typing_opens_the_search_line_and_escape_closes_the_panel_before_the_search() {
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-hover").unwrap();
    main.gallery = false;
    assert!(!main.search_shown());
    let _ = main.update(super::Message::Typed('a'));
    assert!(main.search_shown() && main.search == "a", "a letter opens the line and goes into it");
    assert_eq!(main.scroll, Some(main.carousel_target()), "typing focuses a matching row immediately");
    assert_eq!(main.scroll_speed, 0.0);
    let _ = main.update(super::Message::FiltersPanel(true));
    assert!(main.filters_open);
    let _ = main.update(super::Message::Escape);
    assert!(!main.filters_open && main.search == "a", "the first escape shuts only the panel");
    let _ = main.update(super::Message::Escape);
    assert!(!main.search_shown() && main.search.is_empty(), "the second one clears and hides the line");
    let _ = main.update(super::Message::SearchLine(true));
    assert!(main.search_shown() && main.search.is_empty(), "the line can be opened empty");
}

#[test]
fn search_and_filters_finish_opening_and_closing() {
    use super::Message;
    use std::time::Duration;
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-hover").unwrap();
    main.gallery = false;
    let start = main.now;
    for (open, offset) in [(true, 0), (false, 300)] {
        let _ = main.update(Message::SearchLine(open));
        let _ = main.update(Message::FiltersPanel(open));
        for elapsed in [0, 75, 160] {
            let now = start + Duration::from_millis(offset + elapsed);
            let _ = main.update(Message::Tick(now));
            if elapsed == 75 {
                let k = main.search_fade.interpolate(0.0_f32, 1.0, now);
                assert!(k > 0.0 && k < 1.0);
            }
        }
        assert_eq!(main.search_fade.interpolate(0.0, 1.0, main.now), if open { 1.0 } else { 0.0 });
        assert_eq!(main.filters_fade.interpolate(0.0, 1.0, main.now), if open { 1.0 } else { 0.0 });
        assert!(!main.search_fade.is_animating(main.now));
        assert!(!main.filters_fade.is_animating(main.now));
    }
}

#[test]
fn rapid_group_jumps_never_leap() {
    use super::{select, Main};
    use std::collections::HashMap;
    use std::time::{Duration, Instant};
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-hover").unwrap();
    main.gallery = false;
    main.height = 520.0;
    main.group = crate::carousel::Group::Maps;
    let start = Instant::now();
    main.now = start;
    main.spring_carousel(start);
    main.spring_carousel(start + Duration::from_secs(2));
    let heads = |main: &Main| -> HashMap<String, f32> {
        let laid = main.laid();
        let shown = main.display(&laid);
        let mut out = HashMap::new();
        for (index, row) in shown.rows.iter().enumerate() {
            if let crate::carousel::Row::Head { title, first, .. } = row {
                out.insert(format!("{title}{first}"), main.scroll.unwrap() + select::shown_top(&shown.rows, &shown.factors, index));
            }
        }
        out
    };
    let mut at = start + Duration::from_secs(2);
    main.now = at;
    let mut last = heads(&main);
    for (turn, by) in [1, 1, 1, 1, -1, -1, 1, -1, -1, -1, 1, 1].into_iter().enumerate() {
        let _ = main.update(super::Message::Jump(by));
        for frame in 0..3 + 30 * usize::from(turn == 11) {
            at += Duration::from_millis(16);
            main.now = at;
            main.spring_carousel(at);
            let now = heads(&main);
            for (name, y) in &now {
                if let Some(was) = last.get(name) {
                    assert!((y - was).abs() < 28.0, "turn {turn}, frame {frame}: {name} moved from {was} to {y}");
                }
            }
            last = now;
        }
    }
}

#[test]
fn a_saved_video_uses_encoded_metadata_instead_of_replay_time_or_current_settings() {
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().next().unwrap();
    let replay = main.entries()[0].path.clone();
    main.lengths.insert(replay.clone(), 300_000);
    main.settings.render_fps = 30;
    main.settings.render_height = 720;
    main.rendering = Some(super::Rendering { path: replay, reached: vec![], out: None });
    let media = crate::videos::Probe { length_ms: 202_500, width: 1920, height: 1080, fps: 120.0 };
    let _ = main.update(super::Message::Rendered(crate::render::Step::Saved("finished.mp4".into(), media)));
    let saved = &main.store.videos[0];
    assert_eq!((saved.length_ms, saved.width, saved.height, saved.fps), (202_500, 1920, 1080, 120.0));
}

#[test]
fn a_borrowed_replay_is_drawn_with_the_look_it_came_with_and_the_video_keeps_it() {
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().next().unwrap();
    main.ffmpeg = Some("ffmpeg".into());
    main.settings.render_fps = 60;
    let entry = main.entries().iter().find(|entry| entry.map.is_some()).cloned().unwrap();
    let own = main.render_ask(&entry).unwrap();
    let look = crate::inbox::Look { width: 1280, height: 720, fps: 30, music: 0.4, hitsounds: 0.9, play: Some(crate::render::Play { hud: false, ..crate::render::Play::default() }) };
    main.sharing.looks.insert(entry.path.clone(), look.clone());
    let borrowed = main.render_ask(&entry).unwrap();
    assert_eq!((borrowed.size, borrowed.fps, borrowed.play.hud), ((1280, 720), 30, false));
    assert_eq!((borrowed.skin, borrowed.crf, borrowed.out), (own.skin, own.crf, own.out));
    main.sharing.render_look = Some(look.clone());
    main.rendering = Some(super::Rendering { path: entry.path.clone(), reached: vec![], out: None });
    let media = crate::videos::Probe { length_ms: 1000, width: 1280, height: 720, fps: 30.0 };
    let _ = main.update(super::Message::Rendered(crate::render::Step::Saved("borrowed.mp4".into(), media)));
    assert_eq!(main.store.videos[0].look, Some(look.clone()));
    let meta = main.send_meta(&main.store.videos[0], None);
    assert_eq!(meta["settings"]["fps"], 30);
    assert_eq!(meta["settings"]["play"]["hud"], false);
    assert_eq!(meta["player"], entry.player.as_str());
    assert!(meta["chat"].is_null());
}

#[test]
fn drawing_a_received_replay_brings_it_into_the_journal_and_picks_it() {
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-videos-received-open").unwrap();
    let library = main.library.clone().unwrap();
    let at = library.entries.iter().position(|entry| entry.map.is_some()).unwrap();
    let path = library.entries[at].path.clone();
    main.sharing.videos[0].settings = Some(crate::inbox::Look { width: 1280, height: 720, fps: 30, ..crate::inbox::Look::default() });
    main.sharing.drawing = Some(3);
    let _ = main.update(super::Message::Sharing(super::sharing::Message::Drawn(3, Ok((path.clone(), Box::new(library))))));
    assert_eq!(main.overlay, super::Overlay::None);
    assert_eq!(main.sharing.open, None);
    assert_eq!(main.sharing.drawing, None);
    assert_eq!(main.chosen_entry().map(|entry| entry.path.clone()), Some(path.clone()));
    assert_eq!(main.sharing.looks.get(&path).map(|look| look.fps), Some(30));
}

#[test]
fn replays_brought_from_other_players_do_not_say_a_new_play_happened() {
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().next().unwrap();
    let mut library = main.library.clone().unwrap();
    let mut brought = library.entries[0].clone();
    brought.path = crate::sources::shared_root().join(format!("kotofey ({}).osr", "f".repeat(32)));
    brought.replay_hash = "f".repeat(32);
    library.entries.insert(0, brought.clone());
    let before = main.notices.notices.len();
    let _ = main.update(super::Message::Refreshed(library.clone()));
    assert_eq!(main.notices.notices.len(), before);
    assert!(main.entries().iter().any(|entry| entry.replay_hash == brought.replay_hash));
    assert_eq!(main.shown(&brought).from, "another player's replay", "a replay from the server is not told apart in the journal");
    assert_eq!(main.shown(&library.entries[1]).from, "");
    let mut own = brought;
    own.path = "/replays/own.osr".into();
    own.replay_hash = "e".repeat(32);
    library.entries.insert(0, own);
    let _ = main.update(super::Message::Refreshed(library));
    assert_eq!(main.notices.notices.len(), before + 1);
}

#[test]
fn leaving_the_previous_frame_does_not_clear_the_new_hover() {
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().next().unwrap();
    let bounds = iced::Rectangle::new(iced::Point::ORIGIN, iced::Size::new(108.0, 70.0));
    let _ = main.update(super::Message::Over(2, bounds));
    let _ = main.update(super::Message::Over(1, bounds));
    let since = main.hover_since;
    let _ = main.update(super::Message::HoverLeft(2));
    assert_eq!(main.hover, Some(1));
    let _ = main.update(super::Message::Over(1, bounds));
    assert_eq!(main.hover_since, since, "layout updates must not restart the hover animation");
    let _ = main.update(super::Message::HoverLeft(1));
    assert_eq!(main.hover, None);
}

#[test]
fn bubble_anchor_ignores_subpixel_noise_and_follows_real_layout_moves() {
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().next().unwrap();
    let bounds = iced::Rectangle::new(iced::Point::new(100.0, 650.0), iced::Size::new(108.0, 70.0));
    let _ = main.update(super::Message::Over(1, bounds));
    let since = main.hover_since;
    let noisy = iced::Rectangle { x: bounds.x + 0.1, y: bounds.y - 0.1, ..bounds };
    let _ = main.update(super::Message::Over(1, noisy));
    assert_eq!(main.hover_bounds, Some(bounds));
    let scrolled = iced::Rectangle { x: bounds.x - 24.0, ..bounds };
    let _ = main.update(super::Message::Over(1, scrolled));
    assert_eq!(main.hover_bounds, Some(scrolled));
    assert_eq!(main.hover_since, since);
}

#[test]
fn operations_menu_can_open_in_every_catalogue() {
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().next().unwrap();
    for overlay in [super::Overlay::None, super::Overlay::Videos, super::Overlay::Community, super::Overlay::Settings] {
        main.menu = None;
        let _ = main.update(super::Message::Show(overlay));
        let _ = main.update(super::Message::Circle);
        assert_eq!(main.menu, Some(super::Tab::Head));
    }
}

fn signed(name: &str) -> super::Main {
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(state, _)| state == name).expect("a staged screen");
    main.settings.token = "staged".into();
    main
}

#[test]
fn linked_osu_name_never_uses_telegram_or_a_previous_player() {
    let mut main = signed("main-prefs");
    main.community = None;
    main.settings.linked_as = "@chat_handle".into();
    main.account = Some(crate::bot::Me { telegram_id: 7, name: "Chat Name".into(), username: "chat_handle".into(), avatar: false, telegram: true, player: Some(42) });
    assert_eq!(main.linked_osu_username(), None);
    let _ = main.update(super::Message::LinkedOsuName(42, "  Game Name  ".into()));
    assert_eq!(main.linked_osu_username(), Some("Game Name"));
    main.account.as_mut().unwrap().player = Some(43);
    let _ = main.update(super::Message::LinkedOsuName(42, "Previous".into()));
    assert_eq!(main.linked_osu_username(), None);
    let me = main.account.as_mut().unwrap();
    me.telegram = false;
    me.name = "Solo".into();
    assert_eq!(main.linked_osu_username(), Some("Solo"));
}

#[test]
fn opening_a_menu_puts_away_the_toasts_and_clearing_lets_every_notification_fade_before_it_goes() {
    let mut main = signed("main-menu-feed");
    main.menu = None;
    main.menu_open = iced::Animation::new(false);
    main.announce(crate::notices::Mark::Plain, "One more".into(), String::new(), String::new(), String::new(), crate::notices::Link::None);
    assert!(main.toasts.iter().any(|toast| toast.shown.value()));
    assert!(main.bell_flash.is_animating(std::time::Instant::now()), "a new notification flashes the bell");
    let _ = main.update(super::Message::Circle);
    assert!(main.toasts.iter().all(|toast| !toast.shown.value()), "the account menu takes the place of the toasts");
    let count = main.notices.notices.len();
    assert!(count > 1);
    let _ = main.update(super::Message::ClearNotices);
    assert_eq!(main.notices.notices.len(), count, "nothing vanishes at once");
    assert_eq!(main.leaving.len(), count);
    assert!(main.leaving.values().all(|going| !going.value()));
}

#[test]
fn the_bell_and_the_avatar_open_two_separate_panels_and_only_the_bell_reads_the_notifications() {
    let mut main = signed("main-menu-account");
    main.menu = None;
    main.menu_open = iced::Animation::new(false);
    assert!(main.notices.unseen() > 0);
    let _ = main.update(super::Message::Circle);
    assert_eq!(main.menu, Some(super::Tab::Head));
    assert!(main.notices.unseen() > 0, "the account menu does not read the notifications");
    let _ = main.update(super::Message::MenuTab(super::Tab::Bell));
    assert_eq!(main.menu, Some(super::Tab::Bell));
    assert!(main.menu_open.value());
    assert_eq!(main.notices.unseen(), 0);
    let _ = main.update(super::Message::MenuTab(super::Tab::Bell));
    assert!(!main.menu_open.value(), "a second press on the bell closes its list");
    let _ = main.update(super::Message::Circle);
    assert_eq!(main.menu, Some(super::Tab::Head));
    let _ = main.update(super::Message::Circle);
    assert!(!main.menu_open.value());
}

#[cfg(feature = "gpu-tests")]
#[test]
fn the_bell_stands_left_of_the_avatar_and_the_menu_holds_the_account_and_the_subscription_in_one_panel() {
    let words = crate::lang::Words::new(crate::lang::Lang::En);
    let size = iced::Size::new(980.0, 720.0);
    let backdrop = crate::ui::backdrop_handle();
    let main = signed("main-menu-account");
    let mut ui = iced_test::Simulator::with_size(crate::settings(), size, crate::gallery::main_frame(&main, &backdrop));
    for gone in ["Account", "Feed", "Stats", "Maps in the library"] {
        assert!(ui.find(gone).is_err(), "{gone}");
    }
    for key in ["sign-out", "billing-manage", "billing-badge-active"] {
        assert!(ui.find(words.t(key)).is_ok(), "{key}");
    }
    assert!(ui.find(words.t("bell-title")).is_err(), "the notifications are not part of the account menu");
    let quiet = signed("main-menu-quiet");
    let mut ui = iced_test::Simulator::with_size(crate::settings(), size, crate::gallery::main_frame(&quiet, &backdrop));
    ui.click(words.t("billing-subscribe").as_str()).unwrap();
    assert!(ui.into_messages().any(|message| matches!(message, crate::Message::Main(super::Message::Billing(crate::billing::Message::Open)))));
    let mut bell = signed("main-menu-feed");
    {
        let mut ui = iced_test::Simulator::with_size(crate::settings(), size, crate::gallery::main_frame(&bell, &backdrop));
        assert!(ui.find(words.t("bell-title")).is_ok() && ui.find(words.t("bell-clear")).is_ok());
        assert!(ui.find(words.t("sign-out")).is_err());
    }
    bell.notices.clear();
    bell.rendering = None;
    let mut ui = iced_test::Simulator::with_size(crate::settings(), size, crate::gallery::main_frame(&bell, &backdrop));
    assert!(ui.find(words.t("bell-empty")).is_ok() && ui.find(words.t("bell-clear")).is_err());
}

#[test]
fn regression_billing_rejects_replies_from_a_previous_account() {
    let mut main = signed("main-menu-waiting");
    let old = main.billing.subscription().cloned().unwrap();
    let epoch = main.billing_epoch;
    main.billing.email = "previous@example.org".into();
    main.billing.paying = true;
    main.billing_status_pending = true;
    main.reset_billing();
    assert!(main.billing.subscription().is_none());
    assert!(main.billing.email.is_empty() && !main.billing.paying && !main.billing.shown);
    assert!(!main.billing_status_pending);
    main.settings.token = "next-account".into();
    let notices = main.notices.notices.len();
    for reply in [crate::billing::Message::Status(Ok(Some(old.clone()))), crate::billing::Message::Paid(Ok(old.clone())), crate::billing::Message::Cancelled(Ok(old))] {
        assert_eq!(main.update(super::Message::BillingReply(epoch, reply)).units(), 0);
        assert!(main.billing.subscription().is_none());
    }
    assert_eq!(main.notices.notices.len(), notices);
}

#[test]
fn regression_billing_fetches_each_resource_once_until_it_answers() {
    let mut main = signed("main-menu-waiting");
    main.menu = None;
    main.billing.plans = None;
    assert_eq!(main.billing_step(crate::billing::Message::Open).units(), 2);
    assert_eq!(main.billing_step(crate::billing::Message::Open).units(), 0);
    assert_eq!(main.billing_step(crate::billing::Message::Poll).units(), 0);
    let epoch = main.billing_epoch;
    let _ = main.update(super::Message::BillingReply(epoch, crate::billing::Message::Status(Err("offline".into()))));
    assert_eq!(main.billing_step(crate::billing::Message::Poll).units(), 1);
    assert_eq!(main.billing_asks(true).units(), 0);
}

#[test]
fn regression_an_old_status_cannot_undo_cancellation() {
    let mut main = signed("main-menu-waiting");
    let old = main.billing.subscription().cloned().unwrap();
    let epoch = main.billing_epoch;
    let _ = main.billing_asks(false);
    main.billing.asking = true;
    assert_eq!(main.billing_step(crate::billing::Message::Cancel).units(), 1);
    assert_ne!(main.billing_epoch, epoch);
    assert_eq!(main.billing_asks(false).units(), 0);
    let mut cancelled = old.clone();
    cancelled.state = "cancelled".into();
    let _ = main.update(super::Message::BillingReply(main.billing_epoch, crate::billing::Message::Cancelled(Ok(cancelled))));
    let _ = main.update(super::Message::BillingReply(epoch, crate::billing::Message::Status(Ok(Some(old)))));
    assert_eq!(main.billing.subscription().unwrap().state, "cancelled");
}

#[test]
fn regression_failed_pictures_retry_after_a_delay_without_duplicates() {
    let mut main = signed("main-menu-waiting");
    let url = "test://retry-avatar".to_owned();
    let now = std::time::Instant::now();
    assert!(main.ask_picture(&url, now));
    assert!(!main.ask_picture(&url, now));
    let _ = main.update(super::Message::NewsPicture(url.clone(), None));
    assert!(!main.ask_picture(&url, now + std::time::Duration::from_secs(10)));
    assert!(main.ask_picture(&url, now + std::time::Duration::from_secs(31)));
    assert!(!main.ask_picture(&url, now + std::time::Duration::from_secs(32)));
    let image = iced::widget::image::Handle::from_rgba(1, 1, vec![255; 4]);
    let _ = main.update(super::Message::NewsPicture(url.clone(), Some(image)));
    assert!(main.news_picture_failures.is_empty());
    assert!(!main.ask_picture(&url, now + std::time::Duration::from_secs(60)));
    let dormant = "test://closed-picture".to_owned();
    main.news_asked.insert(dormant.clone());
    main.news_picture_failures.insert(dormant.clone(), now - std::time::Duration::from_secs(31));
    let _ = main.update(super::Message::RetryPictures);
    assert!(!main.news_picture_failures.contains_key(&dormant));
    assert!(!main.news_asked.contains(&dormant));
}

#[test]
fn the_subscription_line_opens_the_sheet_closes_the_menu_and_asks_the_server_only_when_signed_in() {
    let mut main = signed("main-menu-account");
    assert!(main.menu_open.value());
    let _ = main.update(super::Message::Billing(crate::billing::Message::Open));
    assert!(main.billing.shown && main.billing.fade.value());
    assert!(!main.menu_open.value(), "the menu steps aside for the sheet");
    let _ = main.update(super::Message::Escape);
    assert!(!main.billing.fade.value(), "escape closes the sheet first");
    let mut guest = signed("main-billing-guest");
    guest.settings.token.clear();
    let _ = guest.update(super::Message::Billing(crate::billing::Message::SignIn));
    assert!(!guest.billing.fade.value());
}

#[test]
fn a_payment_that_goes_through_while_waiting_says_so_once() {
    let mut main = signed("main-menu-waiting");
    let before = main.notices.notices.len();
    let mut paid = main.billing.subscription().cloned().unwrap();
    paid.state = "active".into();
    paid.access = true;
    paid.paid_until = Some("2999-01-01T00:00:00Z".into());
    paid.payment_url = None;
    let _ = main.update(super::Message::Billing(crate::billing::Message::Status(Ok(Some(paid.clone())))));
    assert_eq!(main.notices.notices.len(), before + 1);
    assert_eq!(main.notices.notices[0].words, crate::lang::Words::new(crate::lang::Lang::En).t("billing-thanks"));
    let _ = main.update(super::Message::Billing(crate::billing::Message::Status(Ok(Some(paid)))));
    assert_eq!(main.notices.notices.len(), before + 1);
}

#[test]
fn the_email_used_to_pay_is_remembered_for_next_time() {
    let mut main = signed("main-billing-plans");
    main.billing.email = "me@example.org".into();
    let _ = main.update(super::Message::Billing(crate::billing::Message::Pay));
    assert_eq!(main.settings.billing_email, "me@example.org");
    assert!(main.billing.paying);
}

#[test]
fn the_menu_names_the_chat_the_videos_go_to() {
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().next().expect("a staged screen");
    main.account = Some(crate::bot::Me { telegram_id: 7, name: "Naum Redlo".into(), username: "naumredlo".into(), avatar: false, telegram: true, player: None });
    main.chats = vec![crate::bot::Chat { id: -100, title: "Osu Squad".into(), private: false, photo: false }];
    assert_eq!(main.chat_name(), "@naumredlo");
    main.settings.chat_id = Some(-100);
    assert_eq!(main.chat_name(), "Osu Squad");
    main.chats.clear();
    main.settings.chat_title = "Osu Squad".into();
    assert_eq!(main.chat_name(), "Osu Squad", "the title is remembered before the chats arrive");
    main.settings.chat_id = Some(7);
    assert_eq!(main.chat_name(), "@naumredlo");
}

#[test]
fn events_that_arrive_while_the_feed_is_read_below_wait_and_come_in_at_the_top() {
    use crate::community_screen::Message as C;
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-community-feed").unwrap();
    let keys = main.feed_keys();
    assert!(keys.len() > 3);
    let _ = main.update(super::Message::Community(C::FeedScrolled(400.0)));
    main.fresh_from(crate::chronicle::Before { keys: keys[2..].to_vec(), frozen: None });
    assert_eq!(main.feed_held.len(), 2, "the two newest are held back while the reader is below");
    assert!(main.feed_held.contains(&keys[0]) && main.feed_held.contains(&keys[1]));
    assert!(main.feed_arrivals.ages(main.now).is_empty(), "nothing is animated while it is hidden");
    let _ = main.update(super::Message::Community(C::FeedScrolled(40.0)));
    assert!(main.feed_held.is_empty(), "back at the top they come in");
    let ages = main.feed_arrivals.ages(main.now);
    assert!(ages.contains_key(&keys[0]) && ages.contains_key(&keys[1]));
}

#[test]
fn the_new_events_pill_brings_them_in_and_a_reader_at_the_top_holds_nothing_back() {
    use crate::community_screen::Message as C;
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-community-feed").unwrap();
    let keys = main.feed_keys();
    main.fresh_from(crate::chronicle::Before { keys: keys[1..].to_vec(), frozen: None });
    assert!(main.feed_held.is_empty(), "at the top new rows open at once");
    let _ = main.update(super::Message::Community(C::FeedScrolled(500.0)));
    main.fresh_from(crate::chronicle::Before { keys: keys[3..].to_vec(), frozen: None });
    assert_eq!(main.feed_held.len(), 3);
    let _ = main.update(super::Message::Community(C::ShowNew));
    assert!(main.feed_held.is_empty());
    assert_eq!(main.feed_offset, 0.0);
    let _ = main.update(super::Message::Community(C::FeedScrolled(500.0)));
    main.fresh_from(crate::chronicle::Before { keys: keys[1..].to_vec(), frozen: None });
    let _ = main.update(super::Message::Community(C::Section(crate::community_screen::Section::People)));
    assert!(main.feed_held.is_empty(), "leaving the feed lets the held rows go");
}


#[cfg(feature = "gpu-tests")]
fn bright_in_the_page(image: &::image::RgbaImage) -> Vec<(u32, u32, [u8; 4])> {
    let (width, height) = image.dimensions();
    let (left, top) = ((width as f32 * 0.09) as u32, (height as f32 * 0.11) as u32);
    let mut found = Vec::new();
    for y in top..height {
        for x in left..width {
            let pixel = image.get_pixel(x, y).0;
            if pixel[0] > 36 || pixel[1] > 36 || pixel[2] > 36 {
                found.push((x, y, pixel));
                if found.len() > 5 {
                    return found;
                }
            }
        }
    }
    found
}

#[cfg(feature = "gpu-tests")]
#[test]
fn nothing_of_the_pool_editor_is_shown_before_its_entrance_has_begun() {
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-pools-editor").unwrap();
    if let crate::pools_screen::Screen::Editor(editor) = &mut main.pools.screen {
        editor.panel = crate::pools_screen::Panel::Closed;
        editor.selected = None;
    }
    main.scenes.clear();
    main.scene_before = None;
    main.now = std::time::Instant::now();
    main.section_at = main.now;
    let hidden = seen(&main);
    let lit = bright_in_the_page(&hidden);
    assert!(lit.is_empty(), "something is drawn at full strength at the first instant: {lit:?}");

    main.section_at = main.now - std::time::Duration::from_secs(5);
    let settled = seen(&main);
    assert!(!bright_in_the_page(&settled).is_empty(), "and the settled page is not empty");
}

#[cfg(feature = "gpu-tests")]
#[test]
fn the_week_s_own_tile_comes_in_with_the_others_instead_of_standing_there_already() {
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-community-adaptive").unwrap();
    for person in main.community.as_mut().unwrap().people.iter_mut().filter(|person| person.you) {
        person.gained = Default::default();
    }
    main.scenes.clear();
    main.scene_before = None;
    main.now = std::time::Instant::now();
    main.section_at = main.now;
    main.shift_at = main.now;
    let hidden = seen(&main);
    let lit = bright_in_the_page(&hidden);
    assert!(lit.is_empty(), "the board is empty at the first instant, the own tile included: {lit:?}");
    main.section_at = main.now - std::time::Duration::from_secs(5);
    main.shift_at = main.section_at;
    let settled = seen(&main);
    let (width, height) = settled.dimensions();
    let lower = ((height as f32 * 0.55) as u32, height);
    let own_tile_lit = (lower.0..lower.1).any(|y| ((width as f32 * 0.2) as u32..(width as f32 * 0.9) as u32).any(|x| settled.get_pixel(x, y).0[0] > 60));
    assert!(own_tile_lit, "the own tile is on the page when it has settled");
}


#[test]
fn the_pool_screens_ask_for_frames_while_they_come_in_and_stop_asking_when_they_are_in() {
    use crate::community_screen::Message as C;
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-pools-shelf").unwrap();
    main.pools.dir = std::env::temp_dir().join(format!("dossier-main-pools-motion-{}", std::process::id()));
    let _ = main.update(super::Message::Tick(std::time::Instant::now()));
    assert!(!main.pools_marks.animating(main.now), "what is on screen when the section is looked at is not moving");
    let _ = main.update(super::Message::Community(C::Pools(crate::pools_screen::Message::New)));
    assert!(matches!(main.pools.screen, crate::pools_screen::Screen::Editor(_)));
    assert!(main.moving(), "a new screen must keep the ticks coming, or its clock stands still and it stays invisible");
    let clocks = main.pools_marks.clocks(main.now);
    assert!(clocks.screen < 0.5, "the clock of the new screen is young: {}", clocks.screen);
    main.now = std::time::Instant::now() + std::time::Duration::from_secs(4);
    assert!(!main.pools_marks.animating(main.now), "and it stops asking once the screen is in");
    let _ = std::fs::remove_dir_all(&main.pools.dir);
}

#[test]
fn a_closed_pool_panel_keeps_the_frames_coming_until_it_has_faded_and_then_it_is_gone() {
    use crate::community_screen::Message as C;
    use crate::pools_screen::Message as P;
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-pools-shelf").unwrap();
    main.pools.dir = std::env::temp_dir().join(format!("dossier-main-pools-leaving-{}", std::process::id()));
    let _ = main.update(super::Message::Tick(std::time::Instant::now()));
    let _ = main.update(super::Message::Community(C::Pools(P::New)));
    let _ = main.update(super::Message::Community(C::Pools(P::AddPanel(true))));
    assert_eq!(main.pools.panel_key(), "panel");
    assert_eq!(main.pools_marks.clocks(std::time::Instant::now()).gone, crate::pools_screen::SETTLED);
    let before = std::time::Instant::now();
    let _ = main.update(super::Message::Community(C::Pools(P::Select(None))));
    let after = std::time::Instant::now();
    assert_eq!(main.pools.panel_key(), "none");
    assert!(main.moving(), "the fade needs frames, or the panel stays on screen as it was");
    let fading = main.pools_marks.clocks(after + std::time::Duration::from_millis(150)).gone;
    assert!(fading >= 0.15 && fading <= 0.15 + after.duration_since(before).as_secs_f32() + 0.001, "the clock of the fade started when the panel was closed: {fading}");
    assert!(fading < crate::ui::APPEAR);
    assert!(main.pools_marks.clocks(after + std::time::Duration::from_millis(600)).gone >= crate::ui::APPEAR, "and after its time nothing of it is drawn");
    assert!(main.pools_marks.animating(after + std::time::Duration::from_millis(600)));
    assert!(!main.pools_marks.animating(after + std::time::Duration::from_secs(4)), "and the frames stop");
    let _ = std::fs::remove_dir_all(&main.pools.dir);
}

#[test]
fn duel_clock_updates_without_fetching_or_user_activity() {
    use super::{unix_now, Message};
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-rest").unwrap();
    main.now_unix = 1;
    main.duels.searching = Some(unix_now() - 30);
    assert!(main.duels.clock_running());
    assert!(main.duels.update(crate::duels_screen::Message::Clock, unix_now()).is_empty());
    let _ = main.update(Message::Community(crate::community_screen::Message::Duels(crate::duels_screen::Message::Clock)));
    assert!(main.now_unix >= main.duels.searching.unwrap() + 30);
    main.duels.searching = None;
    assert!(!main.duels.clock_running());
}

fn gif_of(frames: usize, delay_ms: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    {
        let mut encoder = ::image::codecs::gif::GifEncoder::new(&mut bytes);
        for at in 0..frames {
            let shade = (at * 40 % 256) as u8;
            let picture = ::image::RgbaImage::from_pixel(8, 8, ::image::Rgba([shade, 0, 0, 255]));
            encoder.encode_frame(::image::Frame::from_parts(picture, 0, 0, ::image::Delay::from_numer_denom_ms(delay_ms, 1))).expect("a frame");
        }
    }
    bytes
}

#[test]
fn an_animated_avatar_keeps_its_frames_and_turns_them_by_their_delays() {
    let moving = super::moving_bytes(&gif_of(3, 100), 16).expect("an animated picture");
    assert_eq!(moving.frames.len(), 3);
    assert_eq!(moving.ends_ms, [100, 200, 300]);
    assert_eq!([moving.at(0), moving.at(150), moving.at(299), moving.at(300), moving.at(450)], [0, 1, 2, 0, 1]);
    let long = super::moving_bytes(&gif_of(150, 30), 16).expect("a long animation");
    assert!(long.frames.len() <= super::MOVING_FRAMES, "{}", long.frames.len());
    assert_eq!(long.ends_ms.last(), Some(&4_500), "taking every third frame keeps the whole length");
    assert!(super::moving_bytes(&gif_of(1, 100), 16).is_none(), "one frame is a still picture");
    let mut png = Vec::new();
    ::image::RgbaImage::from_pixel(4, 4, ::image::Rgba([1, 2, 3, 255])).write_to(&mut std::io::Cursor::new(&mut png), ::image::ImageFormat::Png).expect("a png");
    assert!(super::moving_bytes(&png, 16).is_none());
    assert_eq!(super::moving_bytes(&gif_of(4, 0), 16).expect("zero delays").ends_ms, [100, 200, 300, 400], "a zero delay plays like a browser plays it");
}

#[test]
fn animated_avatars_share_the_still_and_only_run_in_the_active_community() {
    let mut main = signed("main-menu-waiting");
    main.gallery = false;
    main.overlay = super::Overlay::Community;
    let url = "test://moving".to_owned();
    let animation = super::moving_bytes(&gif_of(3, 60), 16).unwrap();
    let original = animation.frames[0].id();
    main.news_asked.insert(url.clone());
    let _ = main.update(super::Message::NewsMoving(url.clone(), animation));
    assert_eq!(main.shelf().get(&url).unwrap().id(), original);
    assert!(!main.news_asked.contains(&url));
    assert_eq!(main.shelf().animation(&url).unwrap().at(90), 1);
    assert_eq!(main.weigh().into_iter().find(|entry| entry.0 == "moving").unwrap().2, 16 * 16 * 4 * 2);
    main.minimized = true;
    assert!(main.shelf().animation(&url).is_none());
    main.minimized = false;
    main.overlay = super::Overlay::None;
    assert!(main.shelf().animation(&url).is_none());
    main.overlay = super::Overlay::Community;
    assert_eq!(main.shelf().get(&url).unwrap().id(), original);
    let still = iced::widget::image::Handle::from_rgba(1, 1, vec![255; 4]);
    let _ = main.update(super::Message::NewsPicture(url.clone(), Some(still.clone())));
    assert_eq!(main.shelf().get(&url).unwrap().id(), still.id());
    assert!(main.shelf().animation(&url).is_none());
    assert!(!main.moving_order.contains(&url));
}

#[test]
fn dropping_an_old_animation_keeps_its_first_frame_without_a_second_download() {
    let mut main = signed("main-menu-waiting");
    for at in 0..=super::MOVING_CACHE_LIMIT {
        let animation = super::moving_bytes(&gif_of(3, 60), 16).unwrap();
        let _ = main.update(super::Message::NewsMoving(format!("test://moving-{at}"), animation));
    }
    assert_eq!(main.moving_pictures.len(), super::MOVING_CACHE_LIMIT);
    assert_eq!(main.moving_order.len(), super::MOVING_CACHE_LIMIT);
    assert!(!main.moving_pictures.contains_key("test://moving-0"));
    assert!(main.shelf().get("test://moving-0").is_some());
    assert!(!main.ask_picture("test://moving-0", std::time::Instant::now()));
}

#[test]
fn only_a_subscriber_sees_the_map_behind_the_interface_and_may_turn_it_off() {
    use std::time::Instant;
    let plan: crate::bot::Plan = serde_json::from_value(serde_json::json!({ "id": "a", "offer_id": "a", "periodicity": "MONTHLY", "currency": "RUB", "amount": "120.0" })).expect("a plan");
    let held = |access: bool| crate::bot::Subscription { state: "active".into(), access, plan: plan.clone(), paid_until: None, cancelled_at: None, created_at: Some("2026-10-01T00:00:00Z".into()), payment_url: None, carried_seconds: 0, change: None, badge: None };
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-rest").expect("a frame");
    main.settings.map_backdrop = true;
    main.behind_fade = iced::Animation::new(false);
    let _ = main.update(super::Message::Tick(Instant::now()));
    assert!(!main.behind_fade.value(), "a free account never got the map");
    assert!(main.glass_picture().is_none());
    main.billing.held = Some(Some(held(true)));
    let _ = main.update(super::Message::Tick(Instant::now()));
    assert!(main.behind_fade.value(), "a subscriber gets the map");
    main.settings.map_backdrop = false;
    let _ = main.update(super::Message::Tick(Instant::now()));
    assert!(!main.behind_fade.value(), "the subscriber turned it off");
    main.settings.map_backdrop = true;
    main.billing.held = Some(Some(held(false)));
    let _ = main.update(super::Message::Tick(Instant::now()));
    assert!(!main.behind_fade.value(), "an ended subscription takes the map away");
}

#[test]
fn a_full_scene_shelf_keeps_the_scene_on_screen() {
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-rest").expect("a frame");
    let shown = main.chosen_entry().expect("a chosen replay").map_hash.clone();
    let picture = iced::widget::image::Handle::from_rgba(1, 1, vec![0, 0, 0, 255]);
    main.scenes.insert(shown.clone(), picture.clone());
    for at in 0..30 {
        let _ = main.update(super::Message::Scene(format!("other-{at}"), Some(picture.clone())));
    }
    assert!(main.scenes.contains_key(&shown));
    assert!(main.scenes.len() <= 26);
}

#[test]
fn the_fan_stays_a_moment_after_the_cursor_leaves_and_a_return_keeps_it_open() {
    use std::time::{Duration, Instant};
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-community-feed").expect("a frame");
    let _ = main.update(super::Message::SideOpen(true));
    assert!(main.side_open.value());
    let _ = main.update(super::Message::SideOpen(false));
    assert!(main.side_open.value(), "the fan shut at once");
    let _ = main.update(super::Message::SideOpen(true));
    let _ = main.update(super::Message::Tick(Instant::now() + super::SIDE_STAYS * 2));
    assert!(main.side_open.value(), "a return of the cursor did not keep the fan open");
    let _ = main.update(super::Message::SideOpen(false));
    let _ = main.update(super::Message::Tick(Instant::now() + super::SIDE_STAYS + Duration::from_millis(30)));
    assert!(!main.side_open.value(), "the fan never shut");
}

#[test]
fn rows_far_from_the_view_are_left_out_and_one_scroll_burst_adds_one_page() {
    assert!(!crate::chronicle::far_from_view(0.0, 80.0, 800.0));
    assert!(!crate::chronicle::far_from_view(-800.0, 80.0, 800.0), "a screen above stays built");
    assert!(crate::chronicle::far_from_view(-1000.0, 80.0, 800.0));
    assert!(!crate::chronicle::far_from_view(1500.0, 80.0, 800.0), "a screen below stays built");
    assert!(crate::chronicle::far_from_view(1700.0, 80.0, 800.0));
    assert!(!crate::chronicle::far_below_unmeasured(1900.0, 0.0, 800.0));
    assert!(crate::chronicle::far_below_unmeasured(2100.0, 0.0, 800.0));
    use crate::community_screen::Message as C;
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-community-feed").expect("a page");
    let first = main.feed_rows;
    for _ in 0..5 {
        let _ = main.update(super::Message::Community(C::FeedMore(4000.0)));
    }
    assert_eq!(main.feed_rows, first + crate::chronicle::FEED_PAGE);
    assert_eq!(main.feed_offset, 4000.0);
}

#[test]
fn people_list_virtualizes_offscreen_cards_and_pictures() {
    use crate::community_screen::{Message as C, PeopleFilter};
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En)
        .into_iter()
        .find(|(name, _)| name == "main-community-people")
        .expect("a people page");
    main.gallery = false;
    let template = main.community.as_ref().unwrap().people[0].clone();
    let total = 300usize;
    let mut people = Vec::with_capacity(total);
    for idx in 0..total {
        let mut p = template.clone();
        p.id = 10_000 + idx as i64;
        p.osu_id = Some(10_000 + idx as i64);
        p.name = format!("Player{idx:03}");
        p.pp = (10_000 - idx as u32 * 10).max(1);
        p.rank = 100 + idx as u32;
        p.outside = false;
        p.you = idx == 0;
        p.cover = format!("https://assets.ppy.sh/user-profile-covers/virt-{idx}.jpg");
        p.avatar = format!("https://a.ppy.sh/virt-{idx}");
        main.picture_sides.insert(p.cover.clone(), crate::community::BACKDROP);
        people.push(p);
    }
    main.community.as_mut().unwrap().people = people;
    main.community.as_mut().unwrap().friends.clear();
    main.pictures_seen.borrow_mut().at.clear();
    main.pictures_seen.borrow_mut().missed.clear();

    let _ = main.view();
    let seen_top: std::collections::HashSet<String> = main.pictures_seen.borrow().at.keys().cloned().collect();
    assert!(seen_top.contains("https://assets.ppy.sh/user-profile-covers/virt-0.jpg"), "top row cover is drawn");
    assert!(!seen_top.contains("https://assets.ppy.sh/user-profile-covers/virt-280.jpg"), "far off-screen person cover must not be drawn or fetched");

    let _ = main.update(super::Message::Community(C::PeopleScrolled(12_000.0)));
    assert_eq!(main.people_offset, 12_000.0);
    main.pictures_seen.borrow_mut().at.clear();
    main.pictures_seen.borrow_mut().missed.clear();
    let _ = main.view();
    let seen_mid: std::collections::HashSet<String> = main.pictures_seen.borrow().at.keys().cloned().collect();
    assert!(!seen_mid.contains("https://assets.ppy.sh/user-profile-covers/virt-0.jpg"), "scrolled-away top row must not stay drawn");
    assert!(seen_mid.iter().any(|url| url.contains("virt-200") || url.contains("virt-190")), "scrolled-into-view rows are drawn");

    let _ = main.update(super::Message::Community(C::PeopleFilter(PeopleFilter::Dossier)));
    assert_eq!(main.people_offset, 0.0, "changing filter resets people scroll offset");
}

#[cfg(feature = "gpu-tests")]
#[test]
fn scrolling_keeps_the_window_background_under_navigation() {
    use crate::{theme, ui};

    let size = iced::Size::new(980.0, 460.0);
    let folder = tempfile::tempdir().expect("a folder for the snapshots");
    let backdrop = ui::backdrop_handle();
    let pages = crate::gallery::main_states(crate::lang::Lang::En);
    for (name, mut main) in pages.into_iter().filter(|(name, _)| matches!(name.as_str(), "main-community-people" | "main-prefs")) {
        main.width = size.width;
        main.height = size.height;
        let view = crate::gallery::main_frame(&main, &backdrop);
        let mut screen = iced_test::Simulator::with_size(crate::gallery::settings_once(), size, view);
        screen.point_at(iced::Point::new(780.0, 350.0));
        let capture = |screen: &mut iced_test::Simulator<'_, crate::Message>, moment: &str| {
            let shot = screen.snapshot(&theme::theme()).expect("a GPU frame");
            let file = crate::gallery::write_snapshot(&shot, &folder.path().join(format!("{name}-{moment}"))).expect("a frame file");
            ::image::open(file).expect("frame pixels").to_rgba8()
        };
        let before = capture(&mut screen, "before");
        screen.simulate([iced::Event::Mouse(iced::mouse::Event::WheelScrolled { delta: iced::mouse::ScrollDelta::Pixels { x: 0.0, y: -280.0 } })]);
        let after = capture(&mut screen, "after");
        let top = (before.width() * 96 * 4) as usize;
        assert_ne!(&before.as_raw()[top..], &after.as_raw()[top..], "{name} should scroll");
        assert_eq!(&before.as_raw()[..top], &after.as_raw()[..top], "{name} should keep the header background");
    }
}

#[cfg(feature = "gpu-tests")]
#[test]
fn a_page_leaves_nothing_behind_once_it_has_faded_out() {
    let dir = std::env::temp_dir().join(format!("dossier-leaving-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a folder");
    let shot = |main: &super::Main, name: &str| {
        let stem = dir.join(name);
        let size = iced::Size::new(1280.0, 800.0);
        crate::gallery::snapshot_main(main, size).expect("a frame").matches_image(&stem).expect("written");
        let path = crate::gallery::written_as(&stem);
        let image = ::image::open(&path).expect("a picture").to_rgba8();
        let _ = std::fs::remove_file(path);
        image
    };
    let mut left: Vec<String> = Vec::new();
    for (name, base) in crate::gallery::main_states(crate::lang::Lang::En) {
        const PAGES: [&str; 22] = [
            "main-community-duel-watch", "main-prefs", "main-videos", "main-community-feed", "main-community-profile",
            "main-community-sidebar", "main-community-people", "main-community-boards", "main-community-titles",
            "main-community-pools", "main-community-duels", "main-community-duel-room", "main-community-duel-draft",
            "main-community-duel-result", "main-community-balance", "main-community-balance-catalog",
            "main-community-balance-label", "main-community-balance-batches", "main-community-balance-model",
            "main-community-balance-duels", "main-community-balance-journal", "main-community-balance-people",
        ];
        if !PAGES.contains(&name.as_str()) {
            continue;
        }
        let mut gone = base.clone();
        gone.width = 1280.0;
        gone.height = 800.0;
        gone.overlay_fade = iced::Animation::new(false);
        let mut empty = gone.clone();
        empty.overlay = super::Overlay::None;
        empty.overlay_drawn = super::Overlay::None;
        *empty.duels = Default::default();
        let (seen, bare) = (shot(&gone, &format!("{name}-gone")), shot(&empty, &format!("{name}-bare")));
        let below_the_bar = 2 * (crate::theme::CONTROL_HEIGHT as u32 + 26);
        let mut rows: std::collections::BTreeMap<u32, (u32, u32, u8, u32)> = Default::default();
        for (x, y, pixel) in seen.enumerate_pixels().filter(|(_, y, _)| *y >= below_the_bar) {
            let other = bare.get_pixel(x, y);
            let most = pixel.0.iter().zip(other.0.iter()).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0);
            if most > 8 {
                let band = y / 100 * 100;
                let was = rows.entry(band).or_insert((x, x, most, 0));
                *was = (was.0.min(x), was.1.max(x), was.2.max(most), was.3 + 1);
            }
        }
        if !rows.is_empty() {
            left.push(format!("{name}: {rows:?}"));
        }
    }
    assert!(left.is_empty(), "these pages stay on screen after they fade out: {left:#?}");
}

#[test]
fn a_picture_is_asked_for_when_a_screen_draws_it_and_only_if_its_size_is_known() {
    let mut main = signed("main-menu-waiting");
    main.gallery = false;
    let (cover, stranger) = ("test://someone-cover".to_owned(), "test://never-heard-of".to_owned());
    main.picture_sides.insert(cover.clone(), crate::community::BACKDROP);
    let _ = main.update(super::Message::SoakRest);
    assert!(!main.news_asked.contains(&cover), "nothing is fetched for a screen that is not shown");
    assert!(main.shelf().get(&cover).is_none() && main.shelf().get(&stranger).is_none());
    assert!(main.shelf().get("").is_none());
    let _ = main.update(super::Message::SoakRest);
    assert!(main.news_asked.contains(&cover), "the picture a screen missed is fetched");
    assert!(!main.news_asked.contains(&stranger), "a picture of an unknown size is left to the code that knows it");
    let _ = main.shelf().get(&cover);
    assert!(main.pictures_seen.borrow().missed.is_empty(), "a picture on its way is not asked for twice");
    let _ = main.update(super::Message::NewsPicture(cover.clone(), Some(iced::widget::image::Handle::from_rgba(1, 1, vec![255; 4]))));
    assert!(main.shelf().get(&cover).is_some());
    main.gallery = true;
    main.news_pictures.remove(&cover);
    main.pictures_seen.borrow_mut().at.clear();
    assert!(main.shelf().get(&cover).is_none());
    assert!(main.pictures_seen.borrow().at.is_empty(), "the gallery draws what it was given and asks for nothing");
}

#[test]
fn a_picture_drawn_lately_outlives_a_full_cache_and_one_long_unseen_goes_and_comes_back() {
    let mut main = signed("main-menu-waiting");
    main.gallery = false;
    let one = || iced::widget::image::Handle::from_rgba(1, 1, vec![255; 4]);
    let (shown, left) = ("test://shown-cover".to_owned(), "test://left-cover".to_owned());
    for url in [&shown, &left] {
        main.picture_sides.insert(url.clone(), crate::community::BACKDROP);
        let _ = main.update(super::Message::NewsPicture(url.clone(), Some(one())));
    }
    assert!(main.shelf().get(&shown).is_some() && main.shelf().get(&left).is_some());
    let long_ago = std::time::Instant::now() - super::PICTURE_HELD_FOR - std::time::Duration::from_secs(1);
    main.pictures_seen.borrow_mut().at.insert(left.clone(), long_ago);
    for at in 0..3 {
        let big = iced::widget::image::Handle::from_rgba(4096, 4096, vec![0; 4]);
        let _ = main.update(super::Message::NewsPicture(format!("test://big-{at}"), Some(big)));
    }
    assert!(main.news_pictures.contains_key(&shown), "what the screen drew a moment ago stays");
    assert!(!main.news_pictures.contains_key(&left), "what no screen drew for a while makes room");
    assert!(main.shelf().get(&left).is_none());
    let _ = main.update(super::Message::SoakRest);
    assert!(main.news_asked.contains(&left), "and it is fetched again the next time a screen draws it");
}

#[test]
fn regression_pictures_still_on_screen_survive_a_full_picture_cache() {
    let mut main = signed("main-menu-waiting");
    let avatar = "test://kept-avatar".to_owned();
    main.kept_pictures.community.insert(avatar.clone());
    let _ = main.update(super::Message::NewsPicture(avatar.clone(), Some(iced::widget::image::Handle::from_rgba(1, 1, vec![255; 4]))));
    let stale = "test://stale-cover".to_owned();
    let _ = main.update(super::Message::NewsPicture(stale.clone(), Some(iced::widget::image::Handle::from_rgba(1, 1, vec![255; 4]))));
    for at in 0..3 {
        let big = iced::widget::image::Handle::from_rgba(4096, 4096, vec![0; 4]);
        let _ = main.update(super::Message::NewsPicture(format!("test://big-{at}"), Some(big)));
    }
    assert!(main.news_pictures.contains_key(&avatar));
    assert!(!main.news_pictures.contains_key(&stale));
    assert!(!main.ask_picture(&avatar, std::time::Instant::now()));
}

#[test]
fn command_and_shift_clicks_pick_replays_and_a_plain_click_still_chooses_one() {
    use super::{Message, Overlay};
    use iced::keyboard::Modifiers;
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-rest").unwrap();
    main.overlay = Overlay::None;
    let order = main.visible();
    assert!(order.len() >= 4);
    let chosen = main.chosen;
    let _ = main.update(Message::Held(Modifiers::COMMAND));
    let _ = main.update(Message::Choose(order[1]));
    let _ = main.update(Message::Choose(order[3]));
    assert_eq!(main.picked.iter().copied().collect::<Vec<_>>(), { let mut both = vec![order[1], order[3]]; both.sort(); both });
    assert_eq!(main.chosen, chosen, "picking does not change the shown replay");
    let _ = main.update(Message::Choose(order[3]));
    assert!(!main.picked.contains(&order[3]), "a second command click lets go");
    let _ = main.update(Message::Held(Modifiers::SHIFT));
    let _ = main.update(Message::Choose(order[0]));
    assert!(order[0..=3].iter().all(|at| main.picked.contains(at)), "shift picks everything between the last click and this one");
    let _ = main.update(Message::Held(Modifiers::default()));
    let _ = main.update(Message::Escape);
    assert!(main.picked.is_empty());
    let _ = main.update(Message::Choose(order[2]));
    assert_eq!(main.chosen, Some(order[2]));
    assert!(main.picked.is_empty());
}

#[test]
fn a_group_is_picked_whole_from_its_card_or_with_command_a() {
    use super::{Message, Overlay};
    use iced::keyboard::Modifiers;
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-rest").unwrap();
    main.overlay = Overlay::None;
    let laid = main.laid();
    let (first, count) = laid.rows.iter().find_map(|row| match row {
        crate::carousel::Row::Head { first, count, .. } if *count > 1 => Some((*first, *count)),
        _ => None,
    }).expect("a group of several replays");
    let start = laid.order.iter().position(|at| *at == first).unwrap();
    let members: std::collections::BTreeSet<usize> = laid.order[start..start + count].iter().copied().collect();
    let _ = main.update(Message::Held(Modifiers::COMMAND));
    let _ = main.update(Message::Head(first));
    assert_eq!(main.picked, members);
    let _ = main.update(Message::Head(first));
    assert!(main.picked.is_empty(), "the whole group lets go together");
    let _ = main.update(Message::Held(Modifiers::default()));
    main.chosen = Some(first);
    let _ = main.update(Message::PickAll);
    assert_eq!(main.picked, members);
}

#[test]
fn delete_asks_about_the_picked_replays_only_on_the_replay_screen() {
    use super::{Message, Overlay};
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-rest").unwrap();
    main.overlay = Overlay::None;
    let order = main.visible();
    main.picked.extend([order[0], order[1]]);
    main.overlay = Overlay::Community;
    let _ = main.update(Message::PoolHot(crate::pools_screen::Hot::Remove));
    assert!(main.removal.is_none(), "inside the community the key belongs to its own section");
    main.overlay = Overlay::None;
    let _ = main.update(Message::PoolHot(crate::pools_screen::Hot::Remove));
    let plan = main.removal.clone().expect("a question before anything moves");
    let wanted: Vec<std::path::PathBuf> = [order[0], order[1]].iter().map(|at| main.entries()[*at].path.clone()).collect();
    assert_eq!(plan.files.len() + plan.stored, 2);
    assert!(plan.files.iter().all(|path| wanted.contains(path)));
    let _ = main.update(Message::Escape);
    assert!(main.removal.is_none());
    assert_eq!(main.picked.len(), 2, "closing the question keeps the selection");
}

#[test]
fn files_that_stayed_are_listed_until_the_player_closes_the_note() {
    use super::Message;
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-rest").unwrap();
    main.removal = Some(crate::removal::Plan { files: vec!["/r/a.osr".into()], bytes: 1, local: 0, stored: 0 });
    main.removing = true;
    main.picked.insert(0);
    let stayed = crate::removal::Done { removed: Vec::new(), stayed: vec![("/r/a.osr".into(), "in use".to_owned())] };
    let _ = main.update(Message::Removed(stayed.clone()));
    assert!(!main.removing && main.removal.is_none() && main.picked.is_empty());
    assert_eq!(main.removal_left, Some(stayed));
    let _ = main.update(Message::Escape);
    assert!(main.removal_left.is_none());
}

#[test]
fn picked_replays_follow_their_files_when_the_library_is_read_again() {
    use super::Message;
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-rest").unwrap();
    let mut library = main.library.clone().unwrap();
    let kept = library.entries[2].path.clone();
    main.picked.extend([1, 2]);
    library.entries.remove(1);
    let _ = main.update(Message::Refreshed(library));
    let now: Vec<std::path::PathBuf> = main.picked.iter().map(|at| main.entries()[*at].path.clone()).collect();
    assert_eq!(now, vec![kept], "a file that left the library leaves the selection and the rest keep theirs");
}

#[test]
fn the_rest_check_waits_for_the_moment_it_is_due_instead_of_waking_every_second() {
    use super::REST_AFTER;
    use std::time::Duration;
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-rest").unwrap();
    let began = std::time::Instant::now();
    main.last_input = began;
    let wait = main.rest_check_in(began + Duration::from_secs(10));
    assert!(wait >= REST_AFTER - Duration::from_secs(10), "the check must not come before the screen may rest");
    assert!(wait <= REST_AFTER - Duration::from_secs(9), "and no more than a second after it");
    assert_eq!(main.rest_check_in(began + REST_AFTER * 2), Duration::from_secs(1));
    main.rest_waiting = true;
    assert_eq!(main.rest_check_in(began), Duration::from_secs(1), "a screen waiting for its first scene frame is checked every second");
}

#[test]
fn a_folder_change_seen_during_a_refresh_is_read_once_the_refresh_is_over() {
    use super::{Message, REFRESH_AT_MOST};
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().next().unwrap();
    let library = main.library.clone().unwrap();
    main.refreshing = false;
    main.watch_sig = 0;
    main.refreshed_at = std::time::Instant::now() - REFRESH_AT_MOST * 2;
    let _ = main.update(Message::Watched(7));
    assert_eq!(main.watch_sig, 7, "the first signature is the baseline");
    assert!(!main.refreshing && !main.watch_behind());
    let _ = main.update(Message::Watched(7));
    assert!(!main.refreshing, "the same signature reads nothing");
    let _ = main.update(Message::Watched(8));
    assert!(main.refreshing, "a changed folder is read again");
    let _ = main.update(Message::Watched(9));
    assert_eq!(main.watch_sig, 8, "a change during the read waits");
    let _ = main.update(Message::Refreshed(library));
    assert!(!main.refreshing && main.watch_behind(), "the timer that settles it runs only now");
    let _ = main.update(Message::WatchTick);
    assert!(!main.refreshing, "a library read a moment ago is not read again at once");
    main.refreshed_at = std::time::Instant::now() - REFRESH_AT_MOST * 2;
    let _ = main.update(Message::WatchTick);
    assert!(main.refreshing && !main.watch_behind());
    assert_eq!(main.watch_sig, 9);
}

#[test]
fn the_search_for_maps_to_fetch_slows_down_when_nothing_is_wanted_and_speeds_up_with_a_new_library() {
    use super::Message;
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().next().unwrap();
    main.settings.auto_fetch_maps = true;
    let mut library = main.library.clone().unwrap();
    for entry in &mut library.entries {
        entry.map_hash.clear();
    }
    let _ = main.update(Message::Refreshed(library.clone()));
    assert!(!main.auto_fetch_quiet);
    let _ = main.update(Message::AutoFetch);
    assert!(main.auto_fetch_quiet, "no replay lacks a map that can be asked for");
    let _ = main.update(Message::Refreshed(library));
    assert!(!main.auto_fetch_quiet, "a new library is looked through at the usual pace");
}

#[test]
fn a_rank_tile_glowing_alone_does_not_ask_for_every_frame_of_the_display() {
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().next().unwrap();
    main.gallery = false;
    main.banners_waiting = false;
    main.live = None;
    main.settings.live_scene = false;
    let began = std::time::Instant::now();
    for frame in 0..600u32 {
        let _ = main.update(super::Message::Tick(began + std::time::Duration::from_millis(16) * frame));
    }
    assert!(main.glowing(), "the chosen replay has a rank tile");
    assert!(main.moving(), "its tide keeps moving");
    assert!(!main.stirring(), "but nothing else on the screen needs the display's own pace");
}

#[test]
fn a_window_left_without_focus_eases_its_scenes_to_a_stop_and_picks_them_up_on_return() {
    use super::{Message, AWAY_AFTER};
    use std::time::{Duration, Instant};
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().next().unwrap();
    main.gallery = false;
    let make_live = || super::Live {
        control: std::sync::Arc::new(crate::live::Control::default()),
        for_path: "sample.osr".into(), frame: None, at_ms: 0.0,
        fade: iced::Animation::new(true), rest: iced::Animation::new(false),
    };
    main.live = Some(make_live());
    main.reel.now = Some((0, make_live()));
    let left = Instant::now() - AWAY_AFTER - Duration::from_secs(1);
    let epoch = main.glow_epoch;
    main.set_focused(false, left);
    assert!(!main.away() && main.glowing(), "nothing stops the moment the window is left");
    assert!(!main.live.as_ref().unwrap().control.paused());
    let _ = main.update(Message::AwayCheck);
    assert!(main.away());
    assert!(main.live.as_ref().unwrap().control.paused(), "the scene is paused the way a hand pauses it, with its ease");
    assert!(main.reel.now.as_ref().unwrap().1.control.paused());
    assert!(!main.glowing(), "the tile's tide stands still");
    let back = Instant::now();
    main.set_focused(true, back);
    assert!(!main.away());
    assert!(!main.live.as_ref().unwrap().control.paused());
    assert!(!main.reel.now.as_ref().unwrap().1.control.paused());
    assert!(main.glow_epoch > epoch, "the tide goes on from where it stood");
    assert_eq!(main.last_input, back, "the two minutes before the rest screen start again");
}

#[test]
fn a_glance_at_another_window_stops_nothing_and_a_scene_paused_by_hand_stays_paused() {
    use super::{Message, AWAY_AFTER};
    use std::time::{Duration, Instant};
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().next().unwrap();
    main.gallery = false;
    main.live = Some(super::Live {
        control: std::sync::Arc::new(crate::live::Control::default()),
        for_path: "sample.osr".into(), frame: None, at_ms: 0.0,
        fade: iced::Animation::new(true), rest: iced::Animation::new(false),
    });
    main.set_focused(false, Instant::now());
    let _ = main.update(Message::AwayCheck);
    assert!(!main.away(), "the check that comes too early changes nothing");
    main.set_focused(true, Instant::now());
    assert!(!main.live.as_ref().unwrap().control.paused());
    main.paused_by_hand = true;
    main.live.as_ref().unwrap().control.pause(true);
    main.set_focused(false, Instant::now() - AWAY_AFTER - Duration::from_secs(1));
    let _ = main.update(Message::AwayCheck);
    main.set_focused(true, Instant::now());
    assert!(main.live.as_ref().unwrap().control.paused(), "coming back does not start what the player stopped");
}

#[test]
fn the_rest_screen_does_not_begin_behind_another_window() {
    use super::{Message, AWAY_AFTER, REST_AFTER};
    use std::time::{Duration, Instant};
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::En).into_iter().find(|(name, _)| name == "main-rest").unwrap();
    main.gallery = false;
    let now = Instant::now();
    main.last_input = now - REST_AFTER;
    main.set_focused(false, now - AWAY_AFTER - Duration::from_secs(1));
    let _ = main.update(Message::AwayCheck);
    let _ = main.update(Message::RestCheck(now));
    assert!(!main.rest_waiting && !main.resting.value());
}

#[test]
fn a_change_of_screen_draws_the_leaving_one_until_the_dissolve_is_over() {
    use super::Overlay;
    let mut main = feed_at_rest();
    assert_eq!(main.overlay_share(Overlay::Community), Some(1.0));
    assert_eq!(main.overlay_share(Overlay::Settings), None);
    let at = happen(&mut main, super::Message::Show(Overlay::Settings));
    let started = std::time::Instant::now();
    let _ = main.update(super::Message::Tick(at));
    assert_eq!(main.overlay_drawn, Overlay::Settings);
    assert_eq!(main.overlay_leaving, Some(Overlay::Community));
    let (leaving, coming) = (main.overlay_share(Overlay::Community).unwrap(), main.overlay_share(Overlay::Settings).unwrap());
    assert!(leaving > 0.9 && coming < 0.1, "the dissolve starts from the screen that leaves: {leaving} and {coming}");
    assert!(main.moving(), "frames keep coming while two screens are drawn");
    let _ = main.update(super::Message::Tick(started + super::OVERLAY_FADE / 2));
    let (leaving, coming) = (main.overlay_share(Overlay::Community).unwrap(), main.overlay_share(Overlay::Settings).unwrap());
    assert!((leaving + coming - 1.0).abs() < 1e-4, "one fades out as the other fades in: {leaving} and {coming}");
    assert!(coming > 0.5, "the curve is ahead of the clock: {coming}");
    let _ = main.update(super::Message::Tick(started + super::OVERLAY_FADE + std::time::Duration::from_millis(50)));
    assert_eq!(main.overlay_leaving, None);
    assert_eq!(main.overlay_share(Overlay::Community), None);
    assert_eq!(main.overlay_share(Overlay::Settings), Some(1.0));
}

#[test]
fn a_change_of_part_in_the_community_dissolves_and_then_forgets_the_part_it_left() {
    use crate::community_screen::{Message as C, Section};
    let mut main = feed_at_rest();
    assert!(main.section_leaving().is_none());
    let at = happen(&mut main, super::Message::Community(C::Section(Section::People)));
    let _ = main.update(super::Message::Tick(at));
    let (was, k) = main.section_leaving().expect("the feed is still drawn");
    assert_eq!(was, Section::Feed);
    assert!(k < 0.9, "it has only begun: {k}");
    let _ = happen(&mut main, super::Message::Community(C::Section(Section::People)));
    assert_eq!(main.section_leaving().map(|(was, _)| was), Some(Section::Feed), "choosing the same part again changes nothing");
    let _ = main.update(super::Message::Tick(std::time::Instant::now() + crate::motion::STATE + std::time::Duration::from_millis(40)));
    assert!(main.section_leaving().is_none());
}

#[test]
fn country_names_localise_and_fall_back_to_code() {
    use crate::community_screen::{country_label, country_name};
    use crate::lang::Lang;
    assert_eq!(country_name("ru", Lang::Ru), "Россия");
    assert_eq!(country_name("RU", Lang::En), "Russia");
    assert_eq!(country_name("jp", Lang::Ru), "Япония");
    assert_eq!(country_name("zz", Lang::En), "ZZ");
    assert_eq!(country_label("RU", "Russian Federation", Lang::Ru), "Россия");
    assert_eq!(country_label("RU", "Russian Federation", Lang::En), "Russia");
    assert_eq!(country_label("zz", "Unknownia", Lang::Ru), "Unknownia");
    assert_eq!(country_label("zz", "", Lang::En), "ZZ");
}

#[test]
fn arriving_map_banners_and_scenes_fade_in_and_settle() {
    let mut main = signed("main-rest");
    main.gallery = false;
    let one = || iced::widget::image::Handle::from_rgba(1, 1, vec![255; 4]);
    let hash = "new-map-hash".to_owned();
    let _ = main.update(super::Message::Banner(hash.clone(), Some(one())));
    let _ = main.update(super::Message::Scene(hash.clone(), Some(one())));
    main.now = std::time::Instant::now();
    assert!(main.cover_shown(&hash) < 0.5, "new map banner fades in");
    assert!(main.scene_shown(&hash) < 0.5, "new map background fades in");
    assert!(main.moving());
    let settled = main.now + std::time::Duration::from_secs(2);
    let _ = main.update(super::Message::Tick(settled));
    assert_eq!(main.cover_shown(&hash), 1.0);
    assert_eq!(main.scene_shown(&hash), 1.0);
}

#[test]
fn choosing_a_replay_flashes_once_and_clears_after_settling() {
    let mut main = signed("main-rest");
    main.gallery = false;
    let next = (0..main.entries().len()).find(|&at| main.chosen != Some(at)).expect("another replay");
    let _ = main.update(super::Message::Head(next));
    assert!(main.head_flash.is_some_and(|(at, _)| at == next));
    assert!(main.choose_flash.is_some_and(|(at, _)| at == next));
    main.now = std::time::Instant::now();
    assert!(main.moving());
    let after = main.now + std::time::Duration::from_secs_f32(super::select::HEAD_FLASH + 0.05);
    let _ = main.update(super::Message::Tick(after));
    assert!(main.choose_flash.is_none());
    assert!(main.head_flash.is_none());
    let _ = main.update(super::Message::Step(1));
    assert!(main.head_flash.is_some() || main.choose_flash.is_some(), "arrow navigation triggers one-shot flash");
}

#[test]
fn title_filters_and_sorting_update_state_and_live_events_refresh_community() {
    use crate::community_screen::{Message as C, Section, TitleFilter, TitleSort};
    use crate::events::{Heard, Topic};

    let mut main = signed("main-community-titles");
    main.gallery = false;
    main.overlay = super::Overlay::Community;
    main.community_section = Section::Titles;
    let _ = main.update(super::Message::Community(C::TitleFilter(TitleFilter::Progress)));
    assert_eq!(main.title_filter, TitleFilter::Progress);
    let _ = main.update(super::Message::Community(C::TitleOrders(true)));
    assert!(main.title_orders_open);
    let _ = main.update(super::Message::Community(C::TitleSort(TitleSort::Holders)));
    assert_eq!(main.title_sort, TitleSort::Holders);
    assert!(!main.title_orders_open);

    main.community_section = Section::Feed;
    main.community_asked = None;
    let turn = main.events_turn;
    let task = main.update(super::Message::Events(turn, Heard::Changed(Topic::Live)));
    assert!(task.units() >= 1, "live WebSocket event triggers community refresh");
    assert!(main.community_asked.is_some());
}

#[test]
fn dropdown_keyboard_selection_and_escape() {
    use super::{prefs, Message, Overlay};
    use iced::keyboard::key::Named;
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::Ru).into_iter().find(|(name, _)| name == "main-prefs").unwrap();
    main.prefs_page = prefs::Page::General;
    let menu = prefs::Menu {
        id: "start", selected: 0, cursor: None, count: 3,
        choose: |index| prefs::Message::Search(index.to_string()),
    };
    let _ = main.prefs(prefs::Message::Menu(Some(menu)));
    #[cfg(feature = "gpu-tests")]
    if let Some(path) = std::env::var_os("DOSSIER_DROPDOWN_SNAPSHOT") {
        let shot = crate::gallery::snapshot_main(&main, iced::Size::new(1280., 820.)).unwrap();
        crate::gallery::write_snapshot(&shot, std::path::Path::new(&path)).unwrap();
    }
    let _ = main.update(Message::Key(Named::ArrowUp));
    assert_eq!(main.prefs_menu.unwrap().cursor, Some(2));
    let _ = main.update(Message::Escape);
    assert!(main.prefs_menu.is_none() && main.overlay == Overlay::Settings);
    let _ = main.prefs(prefs::Message::Menu(Some(menu)));
    let _ = main.update(Message::Key(Named::ArrowDown));
    let _ = main.update(Message::PoolHot(crate::pools_screen::Hot::Confirm));
    assert_eq!(main.prefs_query, "1");
    assert!(main.prefs_menu.is_none());
}


#[test]
fn settings_page_transition_keeps_the_navigation_and_finishes() {
    use super::{prefs, Message, Overlay};
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::Ru).into_iter().find(|(name, _)| name == "main-prefs").unwrap();
    main.prefs_page = prefs::Page::General;
    // Keep this test independent of the user's saved settings.
    main.settings.settings_tab = prefs::Page::Sound.tag().to_owned();
    let _ = main.update(Message::Prefs(prefs::Message::Page(prefs::Page::Sound)));
    assert_eq!(main.overlay, Overlay::Settings);
    assert_eq!(main.prefs_previous, Some(prefs::Page::General));
    let now = std::time::Instant::now();
    let mid = main.side_fade.interpolate(0., 1., now + super::OVERLAY_FADE / 2);
    assert!(mid > 0. && mid < 1.);
    assert!(!main.side_fade.is_animating(now + super::OVERLAY_FADE));
}

#[cfg(feature = "gpu-tests")]
#[test]
#[ignore = "renders replay controls at several window sizes using the GPU"]
fn replay_controls_at_window_sizes() {
    let (_, mut main) = crate::gallery::main_states(crate::lang::Lang::Ru).into_iter()
        .find(|(name, _)| name == "main-rest").unwrap();
    let video = crate::videos::Video::from_render(main.chosen_entry().unwrap(), "test.mp4".into(), 5000, 1920, 1080, 60.);
    main.settings.token = "staged".into();
    main.account = Some(crate::bot::Me { telegram_id: 7, name: "Test".into(), username: "test".into(), avatar: false, telegram: true, player: None });
    let dir = std::env::temp_dir().join("dossier-replay-controls");
    for (width, height, scale) in [(820, 600, 100), (1024, 640, 100), (1280, 800, 125), (1512, 840, 150), (1920, 1080, 150)] {
        main.width = width as f32;
        main.height = height as f32;
        main.settings.ui_scale = scale;
        for open in [false, true] {
            main.store.videos.clear();
            if width == 820 || width == 1280 { main.store.videos.push(video.clone()); }
            main.share_open = open;
            let size = iced::Size::new(width as f32, height as f32);
            let shot = crate::gallery::snapshot_main(&main, size).unwrap();
            crate::gallery::write_snapshot(&shot, &dir.join(format!("{width}-{scale}-{open}"))).unwrap();
        }
    }
}

#[test]
fn old_live_failure_cannot_stop_a_new_preview() {
    use super::{live, Main, Message};
    let mut main = Main::staged(crate::lang::Words::new(crate::lang::Lang::En), crate::settings::Settings::default(), crate::library::Library::default(), None);
    let old = std::sync::Arc::new(live::Control::default());
    let current = std::sync::Arc::new(live::Control::default());
    main.live = Some(super::Live {
        control: current.clone(), for_path: "new.osr".into(), frame: None, at_ms: 0.,
        fade: iced::Animation::new(false), rest: iced::Animation::new(false),
    });
    let _ = main.handle(Message::Live(old, live::Frame::Failed("previous".into())));
    assert!(std::sync::Arc::ptr_eq(&main.live.as_ref().unwrap().control, &current));
    let _ = main.handle(Message::Live(current, live::Frame::Failed("current".into())));
    assert!(main.live.is_none());
}

#[test]
fn community_cache_cannot_replace_a_newer_feed_or_cross_accounts() {
    use super::{CommunityCache, Main, Message};
    let mut main = Main::staged(crate::lang::Words::new(crate::lang::Lang::En), Default::default(), Default::default(), None);
    main.settings.token = "test".into();
    main.settings.chat_id = Some(-100);
    main.community = None;
    let cached = |epoch, chat| Message::CommunityCache(epoch, Some(chat), Box::new(CommunityCache {
        catalog: Some((Some(42), chat_catalogue())),
        news: Default::default(),
        card: None,
        osu: None,
    }));
    let epoch = main.group_epoch;
    let _ = main.update(cached(epoch + 1, -100));
    let _ = main.update(cached(epoch, -200));
    assert!(main.community.is_none());
    let _ = main.update(cached(epoch, -100));
    assert_eq!(main.community.as_ref().unwrap().group, "Osu Squad");
    main.community.as_mut().unwrap().group = "Fresh".into();
    main.news.mark("fresh", 100);
    let _ = main.update(cached(epoch, -100));
    assert_eq!(main.community.as_ref().unwrap().group, "Fresh");
    assert_eq!(main.news.fetched_at("fresh"), Some(100));
}

#[test]
fn the_first_switch_frame_stays_at_the_previous_position() {
    let mut main = super::Main::staged(crate::lang::Words::new(crate::lang::Lang::Ru), Default::default(), Default::default(), None);
    main.remember_mark("pause", true);
    assert_eq!(main.marks_now["pause"], 0.);
    main.remember_mark("close-to-tray", false);
    assert_eq!(main.marks_now["close-to-tray"], 1.);
    let later = std::time::Instant::now() + super::MARK;
    assert_eq!(main.marks["pause"].interpolate(0., 1., later), 1.);
    assert_eq!(main.marks["close-to-tray"].interpolate(0., 1., later), 0.);
}

#[test]
fn dragging_through_three_digits_keeps_the_window_scale_until_release() {
    let mut main = super::Main::staged(crate::lang::Words::new(crate::lang::Lang::Ru), Default::default(), Default::default(), None);
    main.settings.ui_scale = 100;
    for value in [80, 99, 100, 101, 150, 100] {
        let _ = main.prefs(super::prefs::Message::Scale(crate::settings::scale_fraction(value)));
        assert_eq!(main.scale_draft, Some(value));
        assert_eq!(main.settings.ui_scale, 100);
    }
    let _ = main.prefs(super::prefs::Message::ScaleDone);
    assert!(main.scale_draft.is_none());
}

#[test]
fn narrow_covers_crop_the_middle_before_scaling() {
    for (w, h) in [(16_383, 1), (1, 16_383)] {
        let mut pixels = ::image::RgbaImage::new(w, h);
        pixels.put_pixel(w / 2, h / 2, ::image::Rgba([255; 4]));
        let result = super::shaped(pixels.into(), 96, Some((96, 96))).unwrap();
        let iced::widget::image::Handle::Rgba { width, height, pixels, .. } = result else { panic!() };
        assert_eq!((width, height), (96, 96));
        assert!(pixels.iter().all(|&b| b == 255));
    }
}

#[test]
fn oversized_images_are_rejected_at_decode() {
    let mut png = std::io::Cursor::new(Vec::new());
    ::image::DynamicImage::new_rgba8(16_385, 1).write_to(&mut png, ::image::ImageFormat::Png).unwrap();
    assert!(super::decoded_bytes(png.get_ref(), 64).is_none());
    assert!(super::decoded_from(png.get_ref(), 176, None).is_none());
}

#[test]
fn community_requires_sign_in_and_leaves_on_sign_out() {
    let mut main = super::Main::staged(crate::lang::Words::new(crate::lang::Lang::Ru), Default::default(), Default::default(), None);
    main.gallery = false;
    assert!(!main.signed_in());
    assert!(!main.community_allowed());

    let _ = main.update(super::Message::Show(super::Overlay::Community));
    assert_eq!(main.overlay, super::Overlay::None, "guest cannot open Community");

    let _ = main.update(super::Message::PoolClipboard("https://osu.ppy.sh/beatmaps/123".into()));
    assert_eq!(main.overlay, super::Overlay::None, "guest clipboard paste does not open Community");

    let _ = main.update(super::Message::Dropped(std::path::PathBuf::from("example.pool")));
    assert_eq!(main.overlay, super::Overlay::None, "guest file drop does not open Community");

    main.settings.token = "token".into();
    assert!(main.community_allowed());
    let _ = main.update(super::Message::Show(super::Overlay::Community));
    assert_eq!(main.overlay, super::Overlay::Community);

    let _ = main.update(super::Message::SignOut);
    assert_eq!(main.overlay, super::Overlay::None, "signing out leaves Community");
}

#[test]
fn preview_keeps_space_at_high_scale() {
    let mut main = super::Main::staged(crate::lang::Words::new(crate::lang::Lang::Ru), crate::settings::Settings::default(), crate::library::Library::default(), None);
    for (width, height, scale) in [(1512., 840., 150), (1280., 800., 125), (1920., 1080., 150), (820., 600., 100)] {
        let factor = crate::scale_in(iced::Size::new(width, height), scale);
        main.width = width / factor;
        main.height = height / factor;
        let layout = main.scene_layout();
        assert!((layout.wide / layout.tall - 16.0 / 9.0).abs() < 0.001);
        assert!(layout.wide <= layout.details_width + 0.01);
        assert!(layout.wide >= layout.details_width * 0.80, "{width}x{height} {scale}%: {layout:?}");
    }
}

#[cfg(test)]
mod memory {
    use super::super::{Main, Message, Moving, Overlay, IDLE_PICTURE_CACHE_BYTES, NEWS_PICTURE_CACHE_BYTES, SCENE_CACHE_BYTES};
    use crate::{gallery, lang::{Lang, Words}, settings::Settings};
    use iced::widget::image::Handle;
    use std::time::{Duration, Instant};

    fn window() -> Main {
        let mut main = Main::staged(Words::new(Lang::En), Settings::default(), gallery::mock_library(), Some(0));
        main.width = 1280.0;
        main.height = 800.0;
        main
    }

    fn art() -> Handle {
        // Clones share storage. Each cache key still accounts for its full pixel size.
        Handle::from_rgba(1024, 1024, vec![128; 1024 * 1024 * 4])
    }

    #[test]
    fn library_warmup_is_bounded_and_tracks_the_actual_carousel() {
        let mut main = window();
        let model = main.entries().iter().find(|e| e.map.is_some()).unwrap().clone();
        main.library.as_mut().unwrap().entries = (0..2000).map(|at| {
            let mut e = model.clone();
            e.map_hash = format!("map-{at}");
            e.replay_hash = format!("replay-{at}");
            e.path = format!("{at}.osr").into();
            let map = e.map.as_mut().unwrap();
            map.title = format!("song-{at}");
            map.background = Some(format!("{at}.jpg").into());
            e
        }).collect();
        main.group = crate::carousel::Group::Maps;
        let first = main.initial_thumbs();
        assert!(!first.is_empty() && first.len() <= crate::main_screen::select::BANNERS_AT_ONCE * 2);
        main.cache_thumb(first[0].0.clone(), art());
        assert!(!main.initial_thumbs().contains(&first[0]));
        main.free = Some(-100_000.0);
        main.scroll = None;
        let other = main.near_banners();
        assert!(!other.is_empty());
        assert!(other.iter().all(|p| !first.contains(p)));
    }

    #[test]
    fn large_scenes_respect_the_byte_limit_and_keep_the_selection() {
        let mut main = window();
        let art = art();
        let current = main.chosen_entry().unwrap().map_hash.clone();
        main.cache_scene(&current, art.clone());
        for at in 0..40 {
            main.cache_scene(&format!("other-{at}"), art.clone());
        }
        assert!(main.scenes.contains_key(&current));
        assert!(main.scenes.contains_key("other-39"));
        assert_eq!(main.scenes.len(), SCENE_CACHE_BYTES / (4 * 1024 * 1024));
        assert_eq!(main.scene_order.len(), main.scenes.len());
    }

    #[test]
    fn cover_and_frost_share_the_cache_budget_and_are_evicted_together() {
        let mut main = window();
        let art = art();
        let cost = super::super::image_bytes(&art);
        let frost = crate::community_screen::Frost {
            width: 2, height: 2, pixels: std::sync::Arc::new(vec![255; 16]),
        };
        let before = main.news_picture_bytes;
        main.cover_arrived("pair".into(), art.clone(), Some(frost.clone()));
        assert_eq!(main.news_picture_bytes, before + cost + 16);
        main.cover_arrived("pair".into(), art.clone(), Some(frost.clone()));
        assert_eq!(main.news_picture_bytes, before + cost + 16);
        main.picture_arrived("pair".into(), art.clone());
        assert_eq!(main.news_picture_bytes, before + cost);
        assert!(!main.news_frosts.contains_key("pair"));
        main.cover_arrived("pair".into(), art.clone(), Some(frost));
        for i in 0..=NEWS_PICTURE_CACHE_BYTES / cost {
            main.picture_arrived(format!("fill-{i}"), art.clone());
        }
        assert!(!main.news_pictures.contains_key("pair"));
        assert!(!main.news_frosts.contains_key("pair"));
        assert_eq!(main.news_picture_bytes, main.news_pictures.values().map(super::super::image_bytes).sum::<usize>());
    }

    #[test]
    fn closing_community_frees_old_art_after_the_fade_but_keeps_the_front_page() {
        let mut main = window();
        main.overlay = Overlay::Community;
        main.overlay_drawn = Overlay::Community;
        main.overlay_fade = iced::Animation::new(true).duration(Duration::from_millis(200));
        let art = art();
        main.kept_pictures.community.insert("avatar".into());
        main.picture_arrived("avatar".into(), art.clone());
        let old = "old-cover".to_owned();
        let frames = Moving { frames: vec![art.clone(), art.clone()], ends_ms: vec![50, 100] };
        let _ = main.update(Message::NewsMoving(old.clone(), frames));
        for at in 0..9 {
            main.picture_arrived(format!("poster-{at}"), art.clone());
        }
        assert!(main.news_picture_bytes > IDLE_PICTURE_CACHE_BYTES);
        let _ = main.update(Message::Show(Overlay::None));
        let _ = main.update(Message::Tick(Instant::now() + Duration::from_millis(20)));
        assert!(main.moving_pictures.contains_key(&old));
        let _ = main.update(Message::Tick(Instant::now() + Duration::from_secs(1)));
        assert!(main.news_picture_bytes <= IDLE_PICTURE_CACHE_BYTES);
        assert!(main.news_pictures.contains_key("avatar"));
        assert!(!main.moving_pictures.contains_key(&old) && !main.moving_order.contains(&old));
        assert!(main.ask_picture(&old, Instant::now()));
        assert_eq!(main.news_picture_order.len(), main.news_pictures.len());
        assert_eq!(main.news_picture_bytes, main.news_pictures.values().map(super::super::image_bytes).sum::<usize>());
    }

    #[test]
    fn minimizing_keeps_recent_art_and_late_loads_respect_the_idle_budget() {
        let mut main = window();
        main.overlay = Overlay::Community;
        let art = art();
        main.picture_arrived("visible".into(), art.clone());
        main.pictures_seen.borrow_mut().at.insert("visible".into(), Instant::now());
        for at in 0..14 { main.picture_arrived(format!("old-{at}"), art.clone()); }
        main.set_minimized(true);
        assert!(main.news_pictures.contains_key("visible"));
        assert!(main.news_picture_bytes <= IDLE_PICTURE_CACHE_BYTES);
        main.picture_arrived("late".into(), art);
        assert!(main.news_pictures.contains_key("late") && main.news_pictures.contains_key("visible"));
        assert!(main.news_picture_bytes <= IDLE_PICTURE_CACHE_BYTES);
        main.set_minimized(false);
        assert!(!main.minimized);
    }
}
