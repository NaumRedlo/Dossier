use std::collections::HashMap;
use std::path::{Path, PathBuf};

use dossier_assay::performance::{performance, Score};

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Rating {
    pub stars: f64,
    pub pp: f64,
    pub max_combo: u32,
    #[serde(default)]
    pub pp_fc: f64,
    #[serde(default)]
    pub pp_ss: f64,
}

impl Rating {
    pub fn complete(&self) -> bool {
        self.pp_ss > 0.0
    }
}

fn worth(pp: f64) -> f64 {
    if pp.is_finite() { pp.max(0.0) } else { 0.0 }
}

pub fn rate(path: &Path, map: &crate::library::Map, hash: &str) -> Option<Rating> {
    let bytes = std::fs::read(path).ok()?;
    let replay = dossier_replay::Replay::parse(&bytes).ok()?;
    let found = dossier_produce::locate::load_map(&map.file, hash).ok()?;
    let beatmap = dossier_beatmap::Beatmap::parse(&found.text).ok()?;
    if replay.mode == dossier_replay::GameMode::Mania {
        return rate_mania(&beatmap, &replay);
    }
    if beatmap.mode != 0 {
        return None;
    }
    let rules = dossier_sim::Ruleset::of_replay(&replay);
    let timeline = dossier_sim::Timeline::for_client(
        &beatmap, replay.mods, dossier_sim::Tuning::of_replay(&replay), rules.client(),
    );
    Some(standard(&beatmap, &timeline, &replay))
}

// The card and the last frame must describe exactly the same attempt, including
// failed attempts, lazer slider accuracy and custom clock rates.
pub(crate) fn standard(beatmap: &dossier_beatmap::Beatmap, timeline: &dossier_sim::Timeline, replay: &dossier_replay::Replay) -> Rating {
    let difficulty = dossier_assay::DifficultyProgress::new(beatmap, timeline);
    let objects = beatmap.objects.len();
    let attributes = difficulty.after(objects);
    let played = replay.hits.total_hits() as usize;
    let reached = if played < objects { difficulty.after(played) } else { attributes.clone() };
    let pp = recorded_pp(replay, &reached);
    let score = replay_score(replay, &attributes);
    let mut full = Score {
        great: (objects as u32).saturating_sub(score.ok + score.meh),
        miss: 0, max_combo: attributes.max_combo, slider_tail_hit: attributes.slider_count,
        large_tick_miss: 0, legacy_total_score: None, accuracy: None, ..score
    };
    full.accuracy = Some(full.lazer_accuracy(attributes.slider_count, attributes.large_tick_count));
    let pp_fc = performance(&full, &attributes, replay.mods).pp;
    let perfect = Score { great: objects as u32, ok: 0, meh: 0, accuracy: Some(1.0), ..full };
    let pp_ss = performance(&perfect, &attributes, replay.mods).pp;
    Rating {
        stars: attributes.star_rating,
        pp,
        max_combo: attributes.max_combo,
        pp_fc: worth(pp_fc),
        pp_ss: worth(pp_ss),
    }
}

fn classic_scoring(replay: &dossier_replay::Replay) -> bool {
    let rules = dossier_sim::Ruleset::of_replay(replay);
    rules.client() == dossier_sim::Client::Stable || !rules.slider_is_scored_by_its_head()
}

fn attempted(
    replay: &dossier_replay::Replay, attributes: &dossier_assay::Attributes,
    hits: dossier_replay::HitCounts, max_combo: u32, missed_tails: u32, missed_ticks: u32,
) -> Score {
    let mut score = Score {
        max_combo: max_combo.min(attributes.max_combo),
        great: u32::from(hits.count_300),
        ok: u32::from(hits.count_100),
        meh: u32::from(hits.count_50),
        miss: u32::from(hits.count_miss),
        slider_tail_hit: attributes.slider_count.saturating_sub(missed_tails),
        large_tick_miss: missed_ticks.min(attributes.large_tick_count),
        classic: classic_scoring(replay),
        ..Score::default()
    };
    score.accuracy = Some(score.lazer_accuracy(attributes.slider_count, attributes.large_tick_count));
    score
}

fn replay_score(replay: &dossier_replay::Replay, attributes: &dossier_assay::Attributes) -> Score {
    let stat = |key| replay.score_info.as_ref().and_then(|info| {
        info.statistics.get(key).and_then(|&v| u32::try_from(v).ok())
    });
    let missing = |key| replay.score_info.as_ref().is_some_and(|info| info.maximum_statistics.contains_key(key));
    let tails = stat("slider_tail_hit").unwrap_or_else(|| if missing("slider_tail_hit") { 0 } else { attributes.slider_count });
    let missed_ticks = stat("large_tick_miss").unwrap_or_else(|| {
        attributes.large_tick_count.saturating_sub(stat("large_tick_hit").unwrap_or(attributes.large_tick_count))
    });
    let mut score = attempted(replay, attributes, replay.hits, u32::from(replay.max_combo),
        attributes.slider_count.saturating_sub(tails), missed_ticks);
    if let Some(accuracy) = replay.score_info.as_ref().and_then(|info| info.standard_accuracy(replay.hits)) {
        score.accuracy = Some(accuracy);
    }
    if replay.score > 0 && !replay.mods.contains(dossier_replay::bits::SCORE_V2)
        && dossier_sim::Ruleset::of_replay(replay).client() == dossier_sim::Client::Stable {
        score.legacy_total_score = Some(replay.score as u64);
    }
    score
}

pub(crate) fn recorded_pp(replay: &dossier_replay::Replay, attributes: &dossier_assay::Attributes) -> f64 {
    if replay.hits.total_hits() == 0 { return 0.0; }
    worth(performance(&replay_score(replay, attributes), attributes, replay.mods).pp)
}

pub(crate) fn running_pp(
    replay: &dossier_replay::Replay, attributes: &dossier_assay::Attributes,
    state: dossier_sim::ScoreState, missed_tails: u32, missed_ticks: u32,
) -> f64 {
    if state.counts.total_hits() == 0 { return 0.0; }
    let score = attempted(replay, attributes, state.counts, state.max_combo, missed_tails, missed_ticks);
    worth(performance(&score, attributes, replay.mods).pp)
}

fn rate_mania(beatmap: &dossier_beatmap::Beatmap, replay: &dossier_replay::Replay) -> Option<Rating> {
    use dossier_assay::mania::{performance, stars, Hits};
    if beatmap.mode != 3 {
        return None;
    }
    let clock = dossier_sim::mania::Playback::new(beatmap, replay).map_or_else(|_| replay.mods.speed_multiplier(), |playback| playback.clock_rate());
    let stars = stars(beatmap, clock);
    let hits = replay.hits;
    let played = Hits {
        perfect: u32::from(hits.count_geki),
        great: u32::from(hits.count_300),
        good: u32::from(hits.count_katu),
        ok: u32::from(hits.count_100),
        meh: u32::from(hits.count_50),
        miss: u32::from(hits.count_miss),
    };
    let (no_fail, easy) = (replay.mods.contains(dossier_replay::bits::NO_FAIL), replay.mods.contains(dossier_replay::bits::EASY));
    let worth_of = |hits: Hits| worth(performance(stars, hits, no_fail, easy));
    let full = Hits { great: played.great + played.miss, miss: 0, ..played };
    let perfect = Hits { perfect: played.total(), ..Hits::default() };
    Some(Rating {
        stars,
        pp: worth_of(played),
        max_combo: dossier_produce::render::mania_max_combo(beatmap, replay).unwrap_or(0),
        pp_fc: worth_of(full),
        pp_ss: worth_of(perfect),
    })
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Ratings {
    formula: u32,
    #[serde(default)]
    pub known: HashMap<String, Rating>,
}

impl Default for Ratings {
    fn default() -> Self {
        Self { formula: Self::FORMULA, known: HashMap::new() }
    }
}

impl Ratings {
    const FORMULA: u32 = 2;

    pub fn file() -> PathBuf {
        crate::sources::home().join(".dossier").join("ratings.json")
    }

    pub fn load(file: &Path) -> Ratings {
        std::fs::read_to_string(file).ok()
            .and_then(|text| serde_json::from_str::<Self>(&text).ok())
            .filter(|saved| saved.formula == Self::FORMULA)
            .unwrap_or_default()
    }

    pub fn save(&self, file: &Path) {
        let Ok(text) = serde_json::to_string(self) else {
            return;
        };
        if let Some(folder) = file.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        let staged = file.with_extension("json.part");
        if std::fs::write(&staged, text).is_ok() && std::fs::rename(&staged, file).is_err() {
            let _ = std::fs::remove_file(&staged);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_cache_comes_back_and_a_broken_one_is_empty() {
        let folder = std::env::temp_dir().join(format!("dossier-ratings-{}", std::process::id()));
        let file = folder.join("ratings.json");
        let mut ratings = Ratings::default();
        ratings.known.insert("abc".to_owned(), Rating { stars: 6.24, pp: 274.5, max_combo: 1102, pp_fc: 301.0, pp_ss: 355.5 });
        ratings.save(&file);
        assert_eq!(Ratings::load(&file).known.get("abc"), Some(&Rating { stars: 6.24, pp: 274.5, max_combo: 1102, pp_fc: 301.0, pp_ss: 355.5 }));
        std::fs::write(&file, "not json").unwrap();
        assert!(Ratings::load(&file).known.is_empty());
        let _ = std::fs::remove_dir_all(folder);
    }
}


// A score's difficulty belongs to the map and the whole mod combination.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StarKey(i64, u32);

fn difficulty_bits(mods: &[String]) -> Option<u32> {
    use dossier_replay::bits::*;
    let mut bits = 0;
    for name in mods {
        bits |= match name.trim() {
            "" | "NM" | "CL" | "NF" | "SO" | "PF" | "SD" | "V2" | "MR" => 0,
            "HD" => HIDDEN,
            "HR" => HARD_ROCK,
            "DT" | "NC" => DOUBLE_TIME,
            "HT" | "DC" => HALF_TIME,
            "EZ" => EASY,
            "FL" => FLASHLIGHT,
            "TD" => TOUCH_DEVICE,
            _ => return None,
        };
    }
    Some(bits)
}

#[derive(Default, Debug, Clone)]
pub struct ScoreStars {
    values: HashMap<StarKey, (Option<f32>, std::time::Instant)>,
    pending: std::cell::RefCell<Vec<StarKey>>,
    active: Option<StarKey>,
}

impl ScoreStars {
    pub fn get(&self, map: i64, mods: &[String], nominal: Option<f32>) -> Option<f32> {
        let bits = difficulty_bits(mods)?;
        if bits == 0 && nominal.is_some_and(|sr| sr.is_finite() && sr > 0.) { return nominal; }
        if map <= 0 { return None; }
        let key = StarKey(map, bits);
        if let Some(&(value, at)) = self.values.get(&key) {
            if value.is_some() || at.elapsed().as_secs() < 60 { return value; }
        }
        let mut pending = self.pending.borrow_mut();
        if self.active != Some(key) && pending.len() < 24 && !pending.contains(&key) {
            pending.push(key);
        }
        None
    }

    pub fn next_job(&mut self) -> Option<StarKey> {
        if self.active.is_some() { return None; }
        self.active = self.pending.get_mut().pop();
        self.active
    }

    pub fn finish(&mut self, key: StarKey, stars: Option<f32>) {
        if self.active != Some(key) { return; }
        self.active = None;
        if self.values.len() >= 512 {
            if let Some(old) = self.values.iter().min_by_key(|(_, (_, at))| *at).map(|(key, _)| *key) {
                self.values.remove(&old);
            }
        }
        self.values.insert(key, (stars, std::time::Instant::now()));
    }
}

impl StarKey {
    pub fn measure(self) -> Option<f32> {
        let map = crate::desk::details::load_map(self.0, "")?;
        self.on_map(&map)
    }

    fn on_map(self, map: &dossier_beatmap::Beatmap) -> Option<f32> {
        let stars = dossier_assay::attributes(map, dossier_replay::Mods::new(self.1)).star_rating as f32;
        (stars.is_finite() && stars > 0.).then_some(stars)
    }
}

#[test]
fn profile_stars_follow_the_combination_and_never_substitute_nomod() {
    let map = dossier_beatmap::Beatmap::parse(include_str!("../../crates/dossier-assay/corpus/maps/1355247.osu")).unwrap();
    let mut cache = ScoreStars::default();
    let dt = ["HD".to_owned(), "DT".to_owned()];
    let base = StarKey(1355247, 0).on_map(&map);
    assert_eq!(cache.get(1355247, &[], base), base);
    assert_eq!(cache.get(1355247, &dt, base), None);
    let key = cache.next_job().unwrap();
    let stars = key.on_map(&map);
    assert!(stars > base);
    cache.finish(key, stars);
    assert_eq!(cache.get(1355247, &["NC".into(), "HD".into()], base), stars);
    assert_eq!(cache.get(1355247, &["HR".into()], base), None);
    assert_eq!(cache.get(1355247, &["DA".into()], base), None);
    assert_ne!(cache.next_job().unwrap().on_map(&map), stars);
}
