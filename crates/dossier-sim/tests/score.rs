use dossier_beatmap::Beatmap;
use dossier_replay::{bits, HitCounts, Keys, Mods, Replay, ReplayFrame};
use dossier_sim::score::{difficulty_multiplier, stable_mod_multiplier};
use dossier_sim::{GameState, Ruleset, ScoreTrack};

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
        hits: HitCounts::default(),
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

fn click(time_ms: i64, x: f32, y: f32) -> Vec<ReplayFrame> {
    vec![
        ReplayFrame {
            time_ms: time_ms - 10,
            x,
            y,
            keys: Keys(0),
        },
        ReplayFrame {
            time_ms,
            x,
            y,
            keys: Keys(Keys::K1),
        },
        ReplayFrame {
            time_ms: time_ms + 10,
            x,
            y,
            keys: Keys(0),
        },
    ]
}

#[test]
fn leaderboard_scale_follows_the_scoring_method_including_stable_v2() {
    let map = beatmap("[HitObjects]\n256,192,1000,1,0\n");
    let replay = replay_with(click(1000, 256.0, 192.0), 0);
    let state = GameState::new(&map, &replay);
    let judge = state.judge().unwrap();
    for (client, mods, standardised) in [
        (Ruleset::STABLE, 0, false),
        (Ruleset::STABLE, bits::SCORE_V2, true),
        (Ruleset::LAZER, 0, true),
    ] {
        let track = ScoreTrack::build(judge, &map, Mods::new(mods), client);
        assert_eq!(track.standardised(), standardised);
        assert_eq!(track.total(), if standardised { 1_000_000 } else { 300 });
    }
}

#[test]
fn score_v2_spinner_bonus_does_not_reduce_the_perfect_base_score() {
    let map = beatmap("[Difficulty]\nOverallDifficulty:5\n\n[HitObjects]\n256,192,1000,12,0,5000\n");
    let mut previous = 1_000_000;
    for turns in [20.0, 25.0] {
        let frames = (1000..=5000).step_by(10).map(|time_ms| {
            let angle = (time_ms - 1000) as f64 / 4000.0 * turns * std::f64::consts::TAU;
            ReplayFrame { time_ms, x: (256.0 + 100.0 * angle.cos()) as f32,
                y: (192.0 + 100.0 * angle.sin()) as f32, keys: Keys(Keys::K1) }
        }).collect();
        let replay = replay_with(frames, bits::SCORE_V2);
        let state = GameState::new(&map, &replay);
        let judge = state.judge().unwrap();
        assert_eq!(judge.final_state().counts.count_300, 1);
        let score = ScoreTrack::build(judge, &map, replay.mods, Ruleset::of_replay_version(replay.game_version));
        assert!(score.total() > previous,
            "a perfect spinner earns the million-point base, and more rotations add bonus: got {} after {previous} for {turns} turns", score.total());
        previous = score.total();
    }
}

#[test]
fn a_multiplier_landing_on_a_half_rounds_to_the_even_side() {
    let m = beatmap(
        "[Difficulty]\nHPDrainRate:5\nCircleSize:4\nOverallDifficulty:9.2\n\n\
         [HitObjects]\n0,0,1000,1,0\n",
    );
    let raw: f64 = (5.0 + 9.2 + 4.0 + 16.0) / 38.0 * 5.0;
    assert!((raw - 4.5).abs() < 1e-12, "the premise of this test: {raw}");
    assert_eq!(difficulty_multiplier(&m, 1000, 100.0), 4);
}

#[test]
fn the_pieces_of_a_slider_score_flat_however_long_the_combo() {
    let map = beatmap(
        "[Difficulty]\nHPDrainRate:5\nCircleSize:5\nOverallDifficulty:5\n\
         SliderMultiplier:1.0\nSliderTickRate:1\n\n\
         [TimingPoints]\n0,500,4,2,0,100,1,0\n\n\
         [HitObjects]\n\
         100,100,1000,1,0\n100,100,2000,1,0\n100,100,3000,1,0\n\
         100,100,4000,2,0,L|200:100,1,100\n",
    );

    let mut frames = Vec::new();
    for t in [1000, 2000, 3000] {
        frames.extend(click(t, 100.0, 100.0));
    }

    for t in (3990..=4600).step_by(10) {
        let progress = ((t - 4000) as f32 / 500.0).clamp(0.0, 1.0);
        frames.push(ReplayFrame {
            time_ms: t,
            x: 100.0 + 100.0 * progress,
            y: 100.0,
            keys: Keys(if (4000..=4500).contains(&t) {
                Keys::K1
            } else {
                0
            }),
        });
    }

    let replay = replay_with(frames, 0);
    let state = GameState::new(&map, &replay);
    let judge = state.judge().expect("the map should be judged");

    assert_eq!(judge.final_state().combo, 5, "{:?}", judge.events());
    assert!(
        !judge.events().iter().any(|e| e.result.is_miss()),
        "{:?}",
        judge.events()
    );

    let m = u64::from(difficulty_multiplier(
        &map,
        map.objects.len(),
        dossier_sim::score::drain_seconds(&map),
    ));
    let track = ScoreTrack::build(judge, &map, Mods::new(0), Ruleset::STABLE);
    assert_eq!(track.total(), 1260 + 60 * m, "multiplier was {m}");
}

#[test]
fn the_first_two_objects_of_a_map_are_worth_their_face_value() {
    let map = beatmap(
        "[Difficulty]\nHPDrainRate:5\nCircleSize:5\nOverallDifficulty:5\n\n\
         [HitObjects]\n100,100,1000,1,0\n100,100,2000,1,0\n100,100,3000,1,0\n",
    );
    let mut frames = Vec::new();
    for t in [1000, 2000, 3000] {
        frames.extend(click(t, 100.0, 100.0));
    }
    let replay = replay_with(frames, 0);
    let state = GameState::new(&map, &replay);
    let judge = state.judge().expect("the map should be judged");
    let track = ScoreTrack::build(judge, &map, Mods::new(0), Ruleset::STABLE);

    assert_eq!(track.at(1000.0), 300, "the first note is worth 300 flat");
    assert_eq!(track.at(2000.0), 600, "so is the second");

    let multiplier = f64::from(difficulty_multiplier(
        &map,
        map.objects.len(),
        dossier_sim::score::drain_seconds(&map),
    ));
    assert_eq!(track.at(3000.0), 900 + (300.0 / 25.0 * multiplier) as u64);
}

#[test]
fn nofail_halves_the_whole_score_and_not_just_the_combo_part() {
    let map = beatmap(
        "[Difficulty]\nHPDrainRate:5\nCircleSize:5\nOverallDifficulty:5\n\n\
         [HitObjects]\n100,100,1000,1,0\n100,100,2000,1,0\n100,100,3000,1,0\n",
    );
    let mut frames = Vec::new();
    for t in [1000, 2000, 3000] {
        frames.extend(click(t, 100.0, 100.0));
    }
    let plain = GameState::new(&map, &replay_with(frames.clone(), 0));
    let nofail = GameState::new(&map, &replay_with(frames, bits::NO_FAIL));

    let a = ScoreTrack::build(
        plain.judge().expect("judged"),
        &map,
        Mods::new(0),
        Ruleset::STABLE,
    );
    let b = ScoreTrack::build(
        nofail.judge().expect("judged"),
        &map,
        Mods::new(bits::NO_FAIL),
        Ruleset::STABLE,
    );

    assert_eq!(stable_mod_multiplier(Mods::new(bits::NO_FAIL)), 0.5);
    assert!(b.total() < a.total(), "{} against {}", b.total(), a.total());
    assert!(b.total() >= 900, "the face value is not scaled");
}

#[test]
fn a_dropped_lazer_tail_does_not_pay_the_combo_bonus() {
    let map = beatmap("[Difficulty]\nSliderMultiplier:1\n[TimingPoints]\n0,500,4,1,0,100,1,0\n[HitObjects]\n100,100,1000,2,0,L|200:100,1,100\n");
    let mut replay = replay_with(click(1000, 100.0, 100.0), 0);
    replay.game_version = 30_000_019;
    let state = GameState::new(&map, &replay);
    let judge = state.judge().unwrap();
    let tail = judge.events().iter().find(|e| e.part == dossier_sim::Part::SliderTail).unwrap();
    assert!(tail.result.is_miss());
    assert_eq!(tail.combo_after, 1, "losing a tail keeps the combo");
    let accuracy = 300.0_f64 / 450.0;
    let combo_part = 300.0 / (300.0 + 150.0 * 2.0_f64.sqrt());
    let expected = 500_000.0 * (accuracy * combo_part + accuracy.powi(5));
    let track = state.score_track().unwrap();
    assert_eq!(track.total(), expected.round_ties_even() as u64);
    assert_eq!(track.lazer_accuracy_at(1100.0), Some(1.0));
    assert_eq!(track.lazer_accuracy_at(1500.0), Some(accuracy));
}

#[test]
fn lazers_score_is_capped_near_a_million_where_stables_is_not() {
    let map = beatmap(
        "[Difficulty]\nHPDrainRate:5\nCircleSize:5\nOverallDifficulty:5\n\n\
         [HitObjects]\n100,100,1000,1,0\n100,100,2000,1,0\n100,100,3000,1,0\n",
    );
    let mut frames = Vec::new();
    for t in [1000, 2000, 3000] {
        frames.extend(click(t, 100.0, 100.0));
    }
    let state = GameState::new(&map, &replay_with(frames, 0));
    let judge = state.judge().expect("judged");

    let stable = ScoreTrack::build(judge, &map, Mods::new(0), Ruleset::STABLE);
    let lazer = ScoreTrack::build(judge, &map, Mods::new(0), Ruleset::LAZER);

    assert!(stable.total() < 2_000, "{}", stable.total());

    assert_eq!(lazer.total(), 1_000_000);
}

#[test]
fn lazer_never_exceeds_a_million_on_a_clean_play() {
    let map = beatmap(
        "[Difficulty]\nHPDrainRate:5\nCircleSize:5\nOverallDifficulty:5\nSliderMultiplier:1.0\n\n\
         [HitObjects]\n100,100,1000,2,0,L|200:100,1,100\n300,200,3000,1,0\n",
    );
    let mut frames: Vec<ReplayFrame> = (990..=1600)
        .step_by(10)
        .map(|t| {
            let progress = ((t - 1000) as f32 / 100.0).clamp(0.0, 1.0);
            ReplayFrame {
                time_ms: t,
                x: 100.0 + 100.0 * progress,
                y: 100.0,
                keys: Keys(if t >= 1000 { Keys::K1 } else { 0 }),
            }
        })
        .collect();
    frames.extend(click(3000, 300.0, 200.0));

    let state = GameState::new(&map, &replay_with(frames, 0));
    let judge = state.judge().expect("judged");
    let track = ScoreTrack::build(judge, &map, Mods::new(0), Ruleset::LAZER);
    assert!(track.total() <= 1_000_000, "{}", track.total());
}

fn missed_middle() -> (String, Vec<ReplayFrame>) {
    let body = String::from(
        "[Difficulty]\nHPDrainRate:5\nCircleSize:5\nOverallDifficulty:5\n\n\
         [HitObjects]\n100,100,1000,1,0\n100,100,2000,1,0\n\
         300,200,3000,1,0\n100,100,4000,1,0\n",
    );
    let mut frames = Vec::new();
    for t in [1000, 2000, 4000] {
        frames.extend(click(t, 100.0, 100.0));
    }
    (body, frames)
}

#[test]
fn stables_score_never_goes_backwards() {
    let (body, frames) = missed_middle();
    let map = beatmap(&body);
    let replay = replay_with(frames, 0);
    let state = GameState::new(&map, &replay);
    let judge = state.judge().expect("judged");
    let track = ScoreTrack::build(judge, &map, Mods::new(0), Ruleset::STABLE);

    let mut last = 0;
    for t in (0..5000).step_by(50) {
        let now = track.at(f64::from(t));
        assert!(now >= last, "stable went backwards at {t}ms");
        last = now;
    }

    assert_eq!(track.total(), 900, "three hits at face value");

    let mut clean = Vec::new();
    for t in [1000, 2000, 4000] {
        clean.extend(click(t, 100.0, 100.0));
    }
    clean.extend(click(3000, 300.0, 200.0));
    clean.sort_by_key(|f| f.time_ms);
    let replay = replay_with(clean, 0);
    let state = GameState::new(&map, &replay);
    let track = ScoreTrack::build(
        state.judge().expect("judged"),
        &map,
        Mods::new(0),
        Ruleset::STABLE,
    );
    assert!(
        track.total() > 1200,
        "the clean play should carry a combo bonus: {}",
        track.total()
    );
}

#[test]
fn lazers_score_falls_when_a_note_is_missed() {
    let (body, frames) = missed_middle();
    let map = beatmap(&body);
    let replay = replay_with(frames, 0);
    let state = GameState::new(&map, &replay);
    let judge = state.judge().expect("judged");
    let track = ScoreTrack::build(judge, &map, Mods::new(0), Ruleset::LAZER);

    let before = track.at(2500.0);
    let after = track.at(3500.0);
    assert!(
        after < before,
        "the miss cost nothing: {before} then {after}"
    );
    let first = track.reached(before);
    assert!(first.is_finite() && first <= 2500.0, "a later miss hid an earlier lead");
}

#[test]
fn lazers_combo_half_is_weighted_by_what_the_note_was_worth_at_best() {
    let mut body = String::from(
        "[Difficulty]\nHPDrainRate:5\nCircleSize:5\nOverallDifficulty:5\n\n[HitObjects]\n",
    );
    let mut frames = Vec::new();
    for n in 0..12i64 {
        let (x, y) = (80.0 + (n % 4) as f32 * 90.0, 80.0 + (n / 4) as f32 * 90.0);
        let t = 1000 + n * 400;
        body.push_str(&format!("{x},{y},{t},1,0\n"));
        frames.extend(click(t + 60, x, y));
    }

    let map = beatmap(&body);
    let mut replay = replay_with(frames, 0);
    replay.game_version = 30_000_016;
    let state = GameState::new(&map, &replay);
    let judge = state.judge().expect("judged");

    assert_eq!(
        judge.final_state().counts.count_100,
        12,
        "{:?}",
        judge.events()
    );
    assert_eq!(judge.final_state().combo, 12);

    let track = ScoreTrack::build(judge, &map, Mods::new(0), Ruleset::LAZER);
    let expected = (500_000.0 / 3.0 + 500_000.0 * (1.0f64 / 3.0).powi(5)).round() as u64;
    assert_eq!(track.total(), expected);
}

#[test]
fn the_length_a_map_is_played_over_is_counted_in_whole_seconds() {
    let m = beatmap(
        "[Events]\n2,20000,30999\n\n\
         [Difficulty]\nHPDrainRate:5\nCircleSize:4\nOverallDifficulty:8\n\n\
         [HitObjects]\n0,0,1000,1,0\n0,0,61999,1,0\n",
    );
    assert_eq!(
        dossier_sim::score::drain_seconds(&m),
        50.0,
        "60 999 ms from the first note to the last, less a break of 10 999, is 50 000 and comes to fifty seconds, not 50.999"
    );
}

#[test]
fn a_map_with_no_length_to_speak_of_is_taken_at_its_densest() {
    let m = beatmap(
        "[Difficulty]\nHPDrainRate:6\nCircleSize:4\nOverallDifficulty:9\n\n\
         [HitObjects]\n0,0,1000,1,0\n",
    );
    assert_eq!(
        difficulty_multiplier(&m, 10, 0.0),
        5,
        "the client divides by its whole seconds, and a division by none of them is clamped to the densest the formula knows: (6 + 9 + 4 + 16) / 38 * 5 rounds to five"
    );
}

#[test]
fn the_mod_multipliers_are_taken_in_the_order_the_client_takes_them() {
    let all = Mods::new(bits::HIDDEN | bits::HARD_ROCK | bits::DOUBLE_TIME | bits::FLASHLIGHT);
    let as_the_client: f64 = 1.0 * 1.06 * 1.06 * 1.12 * 1.12;
    assert_eq!(
        stable_mod_multiplier(all).to_bits(),
        as_the_client.to_bits(),
        "Hidden, Hard Rock, Double Time, Flashlight: the same product bit for bit, because a combo of a thousand turns the last of those bits into a point"
    );
}
