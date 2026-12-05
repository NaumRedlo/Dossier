use dossier_beatmap::Beatmap;
use dossier_replay::{Keys, Mods, Replay, ReplayFrame};
use dossier_sim::{GameState, TimedKind};

const EPS: f64 = 1e-6;

fn beatmap(body: &str) -> Beatmap {
    Beatmap::parse(&format!("osu file format v14\n\n{body}")).expect("test map should parse")
}

fn replay_with(frames: Vec<ReplayFrame>, mods: u32) -> Replay {
    Replay {
        mode: dossier_replay::GameMode::Standard,
        game_version: 20_260_101,
        beatmap_hash: String::new(),
        player: "tester".into(),
        replay_hash: String::new(),
        hits: Default::default(),
        score: 0,
        max_combo: 0,
        perfect_combo: false,
        mods: Mods::new(mods),
        life_bar: String::new(),
        timestamp_ticks: 0,
        online_score_id: 0,
        target_practice_accuracy: None,
        frames,
        rng_seed: None,
        score_info: None,
    }
}

fn frame(time_ms: i64, x: f32, y: f32, keys: u8) -> ReplayFrame {
    ReplayFrame {
        time_ms,
        x,
        y,
        keys: Keys(keys),
    }
}

const TIMED_MAP: &str = "
[Difficulty]
ApproachRate:5
OverallDifficulty:5
SliderMultiplier:1.4

[TimingPoints]
0,500,4,2,0,60,1,0

[HitObjects]
0,0,1000,2,0,L|140:0,1,140
";

#[test]
fn a_slider_lasts_its_length_in_beats() {
    let map = beatmap(TIMED_MAP);
    let state = GameState::from_beatmap(&map, Mods::default());
    let slider = &state.timeline().objects[0];

    let TimedKind::Slider {
        slide_duration_ms, ..
    } = &slider.kind
    else {
        panic!("expected a slider");
    };
    assert!((slide_duration_ms - 500.0).abs() < EPS, "one beat");
    assert!((slider.end_ms - 1500.0).abs() < EPS, "start + one beat");
}

#[test]
fn repeats_multiply_the_span_but_not_the_traversal() {
    let map = beatmap(
        "
[Difficulty]
SliderMultiplier:1.4

[TimingPoints]
0,500,4,2,0,60,1,0

[HitObjects]
0,0,1000,2,0,L|140:0,3,140
",
    );
    let state = GameState::from_beatmap(&map, Mods::default());
    let slider = &state.timeline().objects[0];

    let TimedKind::Slider {
        slide_duration_ms,
        slides,
        ..
    } = &slider.kind
    else {
        panic!("expected a slider");
    };
    assert_eq!(*slides, 3);
    assert!((slide_duration_ms - 500.0).abs() < EPS, "one traversal");
    assert!((slider.duration_ms() - 1500.0).abs() < EPS, "three of them");
}

#[test]
fn a_green_line_speeds_the_slider_up() {
    let map = beatmap(
        "
[Difficulty]
SliderMultiplier:1.4

[TimingPoints]
0,500,4,2,0,60,1,0
900,-50,4,2,0,60,0,0

[HitObjects]
0,0,1000,2,0,L|140:0,1,140
",
    );
    let state = GameState::from_beatmap(&map, Mods::default());
    let TimedKind::Slider {
        slide_duration_ms, ..
    } = &state.timeline().objects[0].kind
    else {
        panic!("expected a slider");
    };
    assert!(
        (slide_duration_ms - 250.0).abs() < EPS,
        "half a beat at SV2"
    );
}

#[test]
fn the_ball_walks_the_path_over_the_slider_span() {
    let map = beatmap(TIMED_MAP);
    let state = GameState::from_beatmap(&map, Mods::default());
    let slider = &state.timeline().objects[0];

    let start = slider.ball_at(1000.0).expect("ball at the start");
    let mid = slider.ball_at(1250.0).expect("ball halfway");
    let end = slider.ball_at(1500.0).expect("ball at the end");

    assert!((start.x - 0.0).abs() < 0.5);
    assert!((mid.x - 70.0).abs() < 0.5, "half of 140px");
    assert!((end.x - 140.0).abs() < 0.5);

    assert!(slider.ball_at(999.0).is_none());
    assert!(slider.ball_at(1501.0).is_none());
}

#[test]
fn a_circle_has_no_duration_and_no_ball() {
    let map = beatmap("[HitObjects]\n100,100,2000,1,0\n");
    let state = GameState::from_beatmap(&map, Mods::default());
    let circle = &state.timeline().objects[0];

    assert_eq!(circle.duration_ms(), 0.0);
    assert!(circle.ball_at(2000.0).is_none());
}

#[test]
fn a_spinner_spans_to_its_stated_end() {
    let map = beatmap("[HitObjects]\n0,0,1000,12,0,4000\n");
    let state = GameState::from_beatmap(&map, Mods::default());
    assert_eq!(state.timeline().objects[0].duration_ms(), 3000.0);
}

#[test]
fn a_slider_on_a_map_with_no_timing_is_instant_rather_than_infinite() {
    let map = beatmap("[HitObjects]\n0,0,1000,2,0,L|140:0,1,140\n");
    let state = GameState::from_beatmap(&map, Mods::default());
    let slider = &state.timeline().objects[0];
    assert!(slider.duration_ms().is_finite());
    assert_eq!(slider.duration_ms(), 0.0);
}

#[test]
fn objects_appear_one_preempt_before_they_are_due() {
    let map = beatmap("[Difficulty]\nApproachRate:5\n\n[HitObjects]\n0,0,5000,1,0\n");
    let state = GameState::from_beatmap(&map, Mods::default());

    assert_eq!(state.update(3799.0).objects.len(), 0, "not spawned yet");
    assert_eq!(state.update(3801.0).objects.len(), 1, "just spawned");
    assert_eq!(state.update(5000.0).objects.len(), 1, "due now");
    assert_eq!(state.update(5001.0).objects.len(), 0, "gone");
}

#[test]
fn approach_runs_from_zero_at_spawn_to_one_when_due() {
    let map = beatmap("[Difficulty]\nApproachRate:5\n\n[HitObjects]\n0,0,5000,1,0\n");
    let state = GameState::from_beatmap(&map, Mods::default());

    let at = |t: f64| state.update(t).objects[0].approach;
    assert!((at(3800.0) - 0.0).abs() < 1e-3, "spawn");
    assert!((at(4400.0) - 0.5).abs() < 1e-3, "halfway");
    assert!((at(5000.0) - 1.0).abs() < 1e-3, "due");
}

#[test]
fn a_slider_stays_visible_while_it_is_being_played() {
    let map = beatmap(TIMED_MAP);
    let state = GameState::from_beatmap(&map, Mods::default());

    assert_eq!(state.update(1400.0).objects.len(), 1);
    assert!(state.update(1400.0).objects[0].ball.is_some());
    assert_eq!(state.update(1600.0).objects.len(), 0);
}

#[test]
fn hard_rock_tightens_the_difficulty() {
    let map = beatmap("[Difficulty]\nApproachRate:5\nOverallDifficulty:5\nCircleSize:4\n");
    let plain = GameState::from_beatmap(&map, Mods::default());
    let hr = GameState::from_beatmap(&map, Mods::new(dossier_replay::bits::HARD_ROCK));

    assert_eq!(hr.difficulty().approach_rate, 7.0);
    assert!((hr.difficulty().circle_size - 5.2).abs() < EPS);
    assert!(hr.difficulty().preempt_ms() < plain.difficulty().preempt_ms());
    assert!(hr.difficulty().circle_radius() < plain.difficulty().circle_radius());
}

#[test]
fn hard_rock_caps_at_ten() {
    let map = beatmap("[Difficulty]\nApproachRate:9\nOverallDifficulty:9\n");
    let hr = GameState::from_beatmap(&map, Mods::new(dossier_replay::bits::HARD_ROCK));
    assert_eq!(hr.difficulty().approach_rate, 10.0);
    assert_eq!(hr.difficulty().overall_difficulty, 10.0);
}

#[test]
fn easy_halves_the_difficulty() {
    let map = beatmap("[Difficulty]\nApproachRate:8\nOverallDifficulty:8\n");
    let ez = GameState::from_beatmap(&map, Mods::new(dossier_replay::bits::EASY));
    assert_eq!(ez.difficulty().approach_rate, 4.0);
}

#[test]
fn doubletime_changes_the_playback_rate_not_the_timeline() {
    let map = beatmap(TIMED_MAP);
    let plain = GameState::from_beatmap(&map, Mods::default());
    let dt = GameState::from_beatmap(&map, Mods::new(dossier_replay::bits::DOUBLE_TIME));

    assert_eq!(dt.playback_rate(), 1.5);
    assert_eq!(plain.playback_rate(), 1.0);
    assert_eq!(
        dt.timeline().objects[0].start_ms,
        plain.timeline().objects[0].start_ms
    );
}

#[test]
fn the_cursor_is_interpolated_between_frames() {
    let map = beatmap("[HitObjects]\n0,0,1000,1,0\n");
    let replay = replay_with(vec![frame(0, 0.0, 0.0, 0), frame(100, 100.0, 200.0, 0)], 0);
    let state = GameState::new(&map, &replay);

    let cursor = state.update(50.0).cursor.expect("mid-frame cursor");
    assert!((cursor.pos.x - 50.0).abs() < EPS, "halfway in x");
    assert!((cursor.pos.y - 100.0).abs() < EPS, "halfway in y");
}

#[test]
fn key_state_is_held_not_blended() {
    let map = beatmap("[HitObjects]\n0,0,1000,1,0\n");
    let replay = replay_with(
        vec![frame(0, 0.0, 0.0, 0), frame(100, 0.0, 0.0, Keys::K1)],
        0,
    );
    let state = GameState::new(&map, &replay);

    assert!(!state.update(99.0).cursor.unwrap().keys.is_pressed());
    assert!(state.update(100.0).cursor.unwrap().keys.is_pressed());
}

#[test]
fn outside_the_recording_the_nearest_end_is_held() {
    let map = beatmap("[HitObjects]\n0,0,1000,1,0\n");
    let replay = replay_with(
        vec![frame(500, 10.0, 20.0, 0), frame(600, 90.0, 80.0, 0)],
        0,
    );
    let state = GameState::new(&map, &replay);

    let before = state.update(0.0).cursor.unwrap();
    assert!((before.pos.x - 10.0).abs() < EPS, "held at the first frame");
    let after = state.update(9999.0).cursor.unwrap();
    assert!((after.pos.x - 90.0).abs() < EPS, "held at the last frame");
}

#[test]
fn sequential_and_random_access_agree() {
    let map = beatmap("[HitObjects]\n0,0,1000,1,0\n");
    let frames: Vec<_> = (0..200)
        .map(|i| frame(i * 16, i as f32, (i * 2) as f32, 0))
        .collect();
    let replay = replay_with(frames, 0);
    let state = GameState::new(&map, &replay);

    let forward: Vec<f64> = (0..400)
        .map(|i| state.update(f64::from(i) * 8.0).cursor.unwrap().pos.x)
        .collect();

    let seeking = GameState::new(&map, &replay);
    let sought: Vec<f64> = (0..400)
        .map(|i| {
            seeking.update(f64::from(399 - i) * 8.0);
            seeking.update(f64::from(i) * 8.0).cursor.unwrap().pos.x
        })
        .collect();
    assert_eq!(forward, sought);
}

#[test]
fn a_map_with_no_replay_has_no_cursor() {
    let map = beatmap("[HitObjects]\n0,0,1000,1,0\n");
    let state = GameState::from_beatmap(&map, Mods::default());
    assert!(state.update(1000.0).cursor.is_none());
}

#[test]
fn the_render_span_starts_at_the_first_note_and_not_at_the_first_frame() {
    let map = beatmap("[Difficulty]\nApproachRate:5\n\n[HitObjects]\n0,0,5000,1,0\n");
    let replay = replay_with(vec![frame(-2000, 0.0, 0.0, 0), frame(9000, 0.0, 0.0, 0)], 0);
    let state = GameState::new(&map, &replay);

    let (from, to) = state.span_ms();
    assert_eq!(from, 3000.0, "the empty opening is skipped");
    assert_eq!(to, 9000.0, "and the replay still runs past the last object");
}

fn a_play_that_died_halfway() -> (Beatmap, Replay) {
    let map = beatmap(
        "
[Difficulty]
ApproachRate:5
OverallDifficulty:5
CircleSize:5

[HitObjects]
100,100,1000,1,0
100,100,1400,1,0
100,100,1800,1,0
100,100,2200,1,0
",
    );
    let mut frames = Vec::new();
    for at in [1000, 1400] {
        frames.push(frame(at - 10, 100.0, 100.0, 0));
        frames.push(frame(at, 100.0, 100.0, Keys::K1));
        frames.push(frame(at + 10, 100.0, 100.0, 0));
    }

    frames.push(frame(3000, 100.0, 100.0, 0));

    let mut replay = replay_with(frames, 0);
    replay.hits.count_300 = 2;
    replay.max_combo = 2;
    (map, replay)
}

#[test]
fn quitting_before_the_first_hit_window_keeps_the_counters_at_zero() {
    let map = beatmap(TIMED_MAP);
    let replay = replay_with(vec![frame(0, 256.0, 192.0, 0), frame(200, 200.0, 100.0, 0)], 0);
    let state = GameState::new(&map, &replay);
    assert_eq!(state.span_ms().1, 200.0);
    assert_eq!(state.update(5000.0).score.unwrap().counts.count_miss, 0);
    assert_eq!(state.verify(&replay).unwrap().judged, 0);
}

#[test]
fn zero_padding_after_gameplay_preserves_the_last_input_time() {
    let cursor = dossier_sim::CursorTrack::new(vec![
        frame(0, 0.0, 0.0, 0),
        frame(1000, 128.0, 64.0, Keys::K1),
        frame(0, 0.0, 0.0, 0),
        frame(0, 0.0, 0.0, 0),
    ]);
    assert_eq!(cursor.span_ms(), Some((0.0, 1000.0)));
    assert_eq!(cursor.frames().len(), 2);
}

#[test]
fn a_play_that_ended_early_ends_the_render_span_with_it() {
    let (map, replay) = a_play_that_died_halfway();
    let state = GameState::new(&map, &replay);

    assert_eq!(state.objects_played(), 2);
    let ending = state.ending().expect("this play ended early");
    assert_eq!(ending.time_ms, 1400.0, "the last judgement it produced");
    assert_eq!(state.span_ms().1, 1400.0);
}

#[test]
fn the_score_freezes_where_the_play_ended() {
    let (map, replay) = a_play_that_died_halfway();
    let state = GameState::new(&map, &replay);

    let at_the_end = state.update(1400.0).score.expect("a replay was judged");
    let long_after = state.update(60_000.0).score.expect("a replay was judged");
    assert_eq!(at_the_end, long_after);
    assert_eq!(long_after.counts.count_300, 2);
    assert_eq!(long_after.counts.count_miss, 0);
    assert_eq!(long_after.max_combo, 2);

    let check = state.verify(&replay).expect("a replay was supplied");
    assert_eq!(check.ours, long_after.counts);
    assert!(check.is_exact(), "{check:?}");
}

#[test]
fn a_play_that_finished_is_left_alone() {
    let (map, mut replay) = a_play_that_died_halfway();
    replay.hits.count_300 = 2;
    replay.hits.count_miss = 2;
    replay.max_combo = 2;
    let state = GameState::new(&map, &replay);

    assert!(state.ending().is_none(), "every object was judged");
    assert_eq!(
        state.span_ms().1,
        3000.0,
        "the span still covers the replay"
    );
    let final_score = state.update(60_000.0).score.expect("a replay was judged");
    assert_eq!(
        final_score.counts.count_miss, 2,
        "those two are the player's"
    );
}

#[test]
fn a_game_state_can_be_shared_between_threads() {
    fn assert_shareable<T: Sync + Send>() {}
    assert_shareable::<GameState>();
}

const THREE_CIRCLES: &str = "
[Difficulty]
ApproachRate:5
OverallDifficulty:5
CircleSize:4

[TimingPoints]
0,500,4,2,0,60,1,0

[HitObjects]
100,100,1000,1,0
200,100,2000,1,0
300,100,3000,1,0
";

fn tap(at: i64, x: f32, y: f32) -> Vec<ReplayFrame> {
    vec![
        frame(at - 20, x, y, 0),
        frame(at, x, y, 1),
        frame(at + 20, x, y, 0),
    ]
}

#[test]
fn combo_chains_report_the_runs_and_what_ended_them() {
    let map = beatmap(THREE_CIRCLES);
    let mut frames = tap(1000, 100.0, 100.0);
    frames.extend(tap(3000, 300.0, 100.0));
    let state = GameState::new(&map, &replay_with(frames, 0));

    let chains = state.combo_chains();
    assert_eq!(chains.len(), 2, "{chains:?}");
    assert!(chains.iter().all(|c| c.length == 1), "{chains:?}");

    let ended = chains
        .iter()
        .find(|c| c.ended_at_ms.is_finite())
        .expect("the miss ended a run");
    assert_eq!(ended.object_index, 1, "the dropped circle is the culprit");
    assert!(
        chains.iter().any(|c| c.part.is_none()),
        "the run the map ended has nothing to blame: {chains:?}"
    );
}

#[test]
fn an_unbroken_play_is_one_chain_with_nothing_to_blame() {
    let map = beatmap(THREE_CIRCLES);
    let mut frames = tap(1000, 100.0, 100.0);
    frames.extend(tap(2000, 200.0, 100.0));
    frames.extend(tap(3000, 300.0, 100.0));
    let state = GameState::new(&map, &replay_with(frames, 0));

    let chains = state.combo_chains();
    assert_eq!(chains.len(), 1, "{chains:?}");
    assert_eq!(chains[0].length, 3);
    assert!(chains[0].part.is_none());
    assert!(chains[0].ended_at_ms.is_infinite());
}

#[test]
fn there_are_no_break_suspects_when_our_combo_is_not_the_higher_one() {
    let map = beatmap(THREE_CIRCLES);
    let mut frames = tap(1000, 100.0, 100.0);
    frames.extend(tap(2000, 200.0, 100.0));
    frames.extend(tap(3000, 300.0, 100.0));
    let state = GameState::new(&map, &replay_with(frames, 0));

    assert!(state.combo_break_suspects(3).is_empty());
    assert!(state.combo_break_suspects(99).is_empty());
    assert_eq!(
        state.combo_break_suspects(1).len(),
        2,
        "1 and 2 into the run"
    );
}

#[test]
fn a_relax_play_can_be_read_press_by_press() {
    let map = beatmap(
        "
[Difficulty]
CircleSize:4
ApproachRate:9
OverallDifficulty:8

[TimingPoints]
0,500,4,2,0,60,1,0

[HitObjects]
100,100,1000,1,0
200,100,1500,1,0
",
    );

    let frames = vec![
        frame(900, 100.0, 100.0, 0),
        frame(1000, 100.0, 100.0, 0),
        frame(1400, 200.0, 100.0, 0),
        frame(1500, 200.0, 100.0, 0),
    ];
    let relaxed = replay_with(frames.clone(), dossier_replay::bits::RELAX);
    let state = GameState::new(&map, &relaxed);

    let detail = state.press_detail();
    assert!(
        !detail.is_empty(),
        "a Relax play cannot be read press by press"
    );

    assert!(
        detail.iter().all(|p| p.time_ms > 0.0),
        "the detail is there and says nothing about when"
    );

    let plain = replay_with(frames, 0);
    assert!(GameState::new(&map, &plain).press_detail().is_empty());
}

fn first_slider(body: &str) -> dossier_sim::TimedObject {
    let map = beatmap(body);
    GameState::from_beatmap(&map, Mods::default()).timeline().objects[0].clone()
}

#[test]
fn a_tick_ten_milliseconds_from_the_end_is_the_last_one_the_client_leaves_out() {
    let ticked = |length: f64| {
        first_slider(&format!(
            "
[Difficulty]
SliderMultiplier:1
SliderTickRate:1

[TimingPoints]
0,300,4,2,0,60,1,0

[HitObjects]
0,0,1000,2,0,L|400:0,1,{length}
"
        ))
        .tick_times()
    };
    assert_eq!(ticked(106.0).len(), 1, "a tick eighteen milliseconds before the end is a tick");
    assert!((ticked(106.0)[0] - 1300.0).abs() < 1e-3);
    assert!(ticked(103.0).is_empty(), "one nine milliseconds before it is not");
}

#[test]
fn a_green_line_a_fraction_of_a_millisecond_after_a_slider_still_sets_its_speed() {
    let long = |green_at: &str| {
        first_slider(&format!(
            "
[Difficulty]
SliderMultiplier:1

[TimingPoints]
0,500,4,2,0,60,1,0
{green_at},-50,4,2,0,60,0,0

[HitObjects]
0,0,1000,2,0,L|200:0,1,100
"
        ))
        .duration_ms()
    };
    assert!((long("1000.7") - 250.0).abs() < 1e-3, "the client compares the whole millisecond of the line, so 1000.7 has begun at 1000: {}", long("1000.7"));
    assert!((long("1001") - 500.0).abs() < 1e-3, "a line at the next millisecond has not: {}", long("1001"));
}

#[test]
fn the_speed_of_a_green_line_is_held_in_single_precision() {
    let slider = first_slider(
        "
[Difficulty]
SliderMultiplier:1.8

[TimingPoints]
0,300,4,2,0,60,1,0
0,-83.3333333333333,4,2,0,60,0,0

[HitObjects]
239,218,1000,2,0,L|180:224,1,59.9999981689454
",
    );
    let exact = 59.9999981689454 / (100.0 * 1.8) * 300.0 * 0.833_333_333_333_333;
    assert!((slider.duration_ms() - exact).abs() > 1e-7, "a double would give {exact}, and the client does not: {}", slider.duration_ms());
    assert!((slider.duration_ms() - exact).abs() < 1e-4, "but it is the same slider to a tenth of a microsecond: {}", slider.duration_ms());
}

#[test]
fn a_slider_that_turns_back_keeps_its_ticks_where_they_were() {
    let slider = first_slider(
        "
[Difficulty]
SliderMultiplier:1
SliderTickRate:2

[TimingPoints]
0,400,4,2,0,60,1,0

[HitObjects]
0,0,1000,2,0,L|400:0,2,130
",
    );
    let ticks: Vec<f64> = slider.tick_times().iter().map(|t| t.round()).collect();
    assert_eq!(ticks, vec![1200.0, 1400.0, 1640.0, 1840.0], "out at fifty and a hundred pixels, and back over the same two");
    assert_eq!(slider.repeat_times().iter().map(|t| t.round()).collect::<Vec<_>>(), vec![1520.0]);
}
