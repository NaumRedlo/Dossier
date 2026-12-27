use std::collections::BTreeMap;
use std::io::{BufReader, Cursor};

use crate::error::{ReplayError, Result};
use crate::mods::{bits, GameMode, Mods};
use crate::reader::Reader;

const TICKS_EPOCH_OFFSET_SECS: i64 = 62_135_596_800;
const TICKS_PER_SEC: i64 = 10_000_000;

const SEED_FRAME_TIME: i64 = -12345;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Keys(pub u8);

impl Keys {
    pub const M1: u8 = 1 << 0;
    pub const M2: u8 = 1 << 1;
    pub const K1: u8 = 1 << 2;
    pub const K2: u8 = 1 << 3;
    pub const SMOKE: u8 = 1 << 4;

    pub fn is_pressed(self) -> bool {
        self.0 & (Self::M1 | Self::M2 | Self::K1 | Self::K2) != 0
    }

    pub fn contains(self, key: u8) -> bool {
        self.0 & key != 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReplayFrame {
    pub time_ms: i64,
    pub x: f32,
    pub y: f32,
    pub keys: Keys,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HitCounts {
    pub count_300: u16,
    pub count_100: u16,
    pub count_50: u16,
    pub count_geki: u16,
    pub count_katu: u16,
    pub count_miss: u16,
}

impl HitCounts {
    pub fn total_hits(self) -> u32 {
        u32::from(self.count_300)
            + u32::from(self.count_100)
            + u32::from(self.count_50)
            + u32::from(self.count_miss)
    }

    pub fn accuracy_std(self) -> f64 {
        let total = self.total_hits();
        if total == 0 {
            return 100.0;
        }
        let weighted = 300.0 * f64::from(self.count_300)
            + 100.0 * f64::from(self.count_100)
            + 50.0 * f64::from(self.count_50);
        weighted / (300.0 * f64::from(total)) * 100.0
    }
}

#[derive(Debug, Clone)]
pub struct Replay {
    pub mode: GameMode,
    pub game_version: i32,
    pub beatmap_hash: String,
    pub player: String,
    pub replay_hash: String,
    pub hits: HitCounts,
    pub score: i32,
    pub max_combo: u16,
    pub perfect_combo: bool,
    pub mods: Mods,

    pub life_bar: String,

    pub timestamp_ticks: i64,
    pub online_score_id: i64,

    pub target_practice_accuracy: Option<f64>,
    pub frames: Vec<ReplayFrame>,

    pub rng_seed: Option<i64>,

    pub score_info: Option<ScoreInfo>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LazerMod {
    pub acronym: String,

    pub settings: BTreeMap<String, Setting>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Setting {
    Bool(bool),
    Number(f64),
    Text(String),
}

impl LazerMod {
    pub fn plain(acronym: &str) -> Self {
        Self {
            acronym: acronym.to_owned(),
            settings: BTreeMap::new(),
        }
    }

    pub fn switch(&self, name: &str, default: bool) -> bool {
        match self.settings.get(name) {
            Some(Setting::Bool(b)) => *b,
            _ => default,
        }
    }

    pub fn number(&self, name: &str, default: f64) -> f64 {
        match self.settings.get(name) {
            Some(Setting::Number(n)) => *n,
            _ => default,
        }
    }

    pub fn uses_default_configuration(&self) -> bool {
        self.settings.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ScoreInfo {
    pub client_version: Option<String>,
    pub rank: Option<String>,
    pub mods: Vec<LazerMod>,
    pub statistics: BTreeMap<String, i64>,
    pub maximum_statistics: BTreeMap<String, i64>,

    pub total_score_without_mods: Option<i64>,
}

impl ScoreInfo {
    /// osu!standard accuracy (0..=1) when the replay includes the maximum
    /// statistics for this play. Ignore nested bonuses and unplayed objects.
    pub fn standard_accuracy(&self, hits: HitCounts) -> Option<f64> {
        let objects = hits.total_hits();
        if objects == 0 || self.maximum_statistics.get("great") != Some(&i64::from(objects)) {
            return None;
        }
        let mut earned = 300.0 * f64::from(hits.count_300)
            + 100.0 * f64::from(hits.count_100)
            + 50.0 * f64::from(hits.count_50);
        let mut possible = 300.0 * f64::from(objects);
        for (key, weight) in [
            ("slider_tail_hit", 150.0),
            ("large_tick_hit", 30.0),
            ("small_tick_hit", 10.0),
        ] {
            let count = u32::try_from(*self.statistics.get(key).unwrap_or(&0)).ok()?;
            let max = u32::try_from(*self.maximum_statistics.get(key).unwrap_or(&0)).ok()?;
            if count > max {
                return None;
            }
            earned += weight * f64::from(count);
            possible += weight * f64::from(max);
        }
        Some(earned / possible)
    }

    pub fn mod_named(&self, acronym: &str) -> Option<&LazerMod> {
        self.mods.iter().find(|m| m.acronym == acronym)
    }
}

impl Replay {
    /// osu!standard accuracy in percent, with lazer slider statistics when available.
    pub fn accuracy_std(&self) -> f64 {
        self.score_info.as_ref()
            .and_then(|info| info.standard_accuracy(self.hits))
            .map_or_else(|| self.hits.accuracy_std(), |value| value * 100.0)
    }

    pub fn played_at_unix(&self) -> i64 {
        self.timestamp_ticks / TICKS_PER_SEC - TICKS_EPOCH_OFFSET_SECS
    }

    pub fn duration_ms(&self) -> i64 {
        match (self.frames.first(), self.frames.last()) {
            (Some(first), Some(last)) => last.time_ms - first.time_ms,
            _ => 0,
        }
    }

    pub fn parse(data: &[u8]) -> Result<Self> {
        Self::read(data, true)
    }

    pub fn heading(data: &[u8]) -> Result<Self> {
        Self::read(data, false)
    }

    fn read(data: &[u8], with_frames: bool) -> Result<Self> {
        let mut r = Reader::new(data);

        let mode_byte = r.u8()?;
        let mode = GameMode::from_byte(mode_byte).ok_or(ReplayError::UnknownMode(mode_byte))?;
        let game_version = r.i32()?;
        let beatmap_hash = r.string()?;
        let player = r.string()?;
        let replay_hash = r.string()?;

        let hits = HitCounts {
            count_300: r.u16()?,
            count_100: r.u16()?,
            count_50: r.u16()?,
            count_geki: r.u16()?,
            count_katu: r.u16()?,
            count_miss: r.u16()?,
        };

        let score = r.i32()?;
        let max_combo = r.u16()?;
        let perfect_combo = r.u8()? != 0;
        let mods = Mods::new(r.u32()?);
        let life_bar = r.string()?;
        let timestamp_ticks = r.i64()?;

        let compressed_len = r.i32()?;
        let compressed = if compressed_len > 0 {
            r.bytes(compressed_len as usize)?
        } else {
            &[][..]
        };

        let online_score_id = if r.remaining() >= 8 { r.i64()? } else { 0 };
        let target_practice_accuracy = if mods.contains(bits::TARGET) && r.remaining() >= 8 {
            Some(r.f64()?)
        } else {
            None
        };

        let score_info = read_score_info(&mut r);

        let (frames, rng_seed) = if compressed.is_empty() || !with_frames {
            (Vec::new(), None)
        } else {
            parse_frames(&decompress(compressed)?)?
        };

        Ok(Self {
            mode,
            game_version,
            beatmap_hash,
            player,
            replay_hash,
            hits,
            score,
            max_combo,
            perfect_combo,
            mods,
            life_bar,
            timestamp_ticks,
            online_score_id,
            target_practice_accuracy,
            frames,
            rng_seed,
            score_info,
        })
    }

    pub fn lazer_mods(&self) -> &[LazerMod] {
        self.score_info.as_ref().map_or(&[], |info| &info.mods)
    }

    pub fn client_version(&self) -> String {
        match self
            .score_info
            .as_ref()
            .and_then(|i| i.client_version.clone())
        {
            Some(version) => version,
            None => {
                let v = self.game_version;
                let (y, m, d) = (v / 10_000, (v / 100) % 100, v % 100);
                if (2000..2100).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d) {
                    format!("{y}.{m}.{d}")
                } else {
                    v.to_string()
                }
            }
        }
    }
}

fn read_score_info(r: &mut Reader) -> Option<ScoreInfo> {
    let length = r.i32().ok()?;
    if length <= 0 {
        return None;
    }
    let blob = r.bytes(length as usize).ok()?;
    let text = decompress(blob).ok()?;
    let root = crate::json::parse(&text)?;

    let mods = root
        .get("mods")
        .and_then(crate::json::Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let acronym = item.get("acronym")?.as_str()?.to_owned();
                    let settings = item
                        .get("settings")
                        .and_then(crate::json::Value::as_object)
                        .map(|map| {
                            map.iter()
                                .filter_map(|(k, v)| Some((k.clone(), setting(v)?)))
                                .collect()
                        })
                        .unwrap_or_default();
                    Some(LazerMod { acronym, settings })
                })
                .collect()
        })
        .unwrap_or_default();

    let counts = |key: &str| {
        root.get(key)
            .and_then(crate::json::Value::as_object)
            .map(|map| {
                map.iter()
                    .filter_map(|(k, v)| Some((k.clone(), v.as_i64()?)))
                    .collect()
            })
            .unwrap_or_default()
    };

    Some(ScoreInfo {
        client_version: root
            .get("client_version")
            .and_then(crate::json::Value::as_str)
            .map(str::to_owned),
        rank: root
            .get("rank")
            .and_then(crate::json::Value::as_str)
            .map(str::to_owned),
        mods,
        statistics: counts("statistics"),
        maximum_statistics: counts("maximum_statistics"),
        total_score_without_mods: root
            .get("total_score_without_mods")
            .and_then(crate::json::Value::as_i64)
            .filter(|n| *n >= 0),
    })
}

fn setting(value: &crate::json::Value) -> Option<Setting> {
    if let Some(b) = value.as_bool() {
        return Some(Setting::Bool(b));
    }
    if let Some(s) = value.as_str() {
        return Some(Setting::Text(s.to_owned()));
    }
    match value {
        crate::json::Value::Number(n) => Some(Setting::Number(*n)),
        _ => None,
    }
}

const MAX_DECOMPRESSED_BYTES: usize = 64 * 1024 * 1024;

struct Capped {
    buffer: Vec<u8>,
    limit: usize,
}

impl std::io::Write for Capped {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        if self.buffer.len() + data.len() > self.limit {
            return Err(std::io::Error::new(
                std::io::ErrorKind::WriteZero,
                "decompression ceiling reached",
            ));
        }
        self.buffer.extend_from_slice(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn decompress(compressed: &[u8]) -> Result<String> {
    let mut out = Capped {
        buffer: Vec::new(),
        limit: MAX_DECOMPRESSED_BYTES,
    };
    lzma_rs::lzma_decompress(&mut BufReader::new(Cursor::new(compressed)), &mut out).map_err(
        |e| {
            if out.buffer.len() >= out.limit {
                ReplayError::DecompressionTooLarge {
                    limit_mb: MAX_DECOMPRESSED_BYTES / (1024 * 1024),
                }
            } else {
                ReplayError::Lzma(e.to_string())
            }
        },
    )?;
    String::from_utf8(out.buffer).map_err(|_| ReplayError::Lzma("frame data is not UTF-8".into()))
}

fn parse_frames(text: &str) -> Result<(Vec<ReplayFrame>, Option<i64>)> {
    let mut frames = Vec::new();
    let mut seed = None;
    let mut clock: i64 = 0;

    for record in text.split(',') {
        if record.is_empty() {
            continue;
        }
        let mut parts = record.split('|');
        let (Some(w), Some(x), Some(y), Some(z), None) = (
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
        ) else {
            return Err(ReplayError::BadFrame {
                frame: record.to_owned(),
            });
        };

        let bad = || ReplayError::BadFrame {
            frame: record.to_owned(),
        };
        let delta: i64 = w.parse().map_err(|_| bad())?;

        if delta == SEED_FRAME_TIME {
            seed = z.parse::<i64>().ok();
            continue;
        }

        clock = clock.saturating_add(delta);
        let px: f32 = x.parse().map_err(|_| bad())?;
        let py: f32 = y.parse().map_err(|_| bad())?;
        if !px.is_finite() || !py.is_finite() {
            return Err(bad());
        }
        frames.push(ReplayFrame {
            time_ms: clock,
            x: px,
            y: py,
            keys: Keys(z.parse::<u32>().map_err(|_| bad())? as u8),
        });
    }

    Ok((frames, seed))
}

pub fn life_points(life_bar: &str) -> Vec<(f64, f32)> {
    let mut out: Vec<(f64, f32)> = life_bar
        .split(',')
        .filter_map(|entry| {
            let (time, value) = entry.trim().split_once('|')?;
            let time: f64 = time.parse().ok()?;
            let value: f32 = value.parse().ok()?;
            if !time.is_finite() || !value.is_finite() {
                return None;
            }
            Some((time, value.clamp(0.0, 1.0)))
        })
        .collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

#[cfg(test)]
mod decompress_tests {
    use super::{decompress, MAX_DECOMPRESSED_BYTES};
    use std::io::BufReader;

    fn compress(bytes: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        lzma_rs::lzma_compress(&mut BufReader::new(bytes), &mut out).expect("compresses");
        out
    }

    #[test]
    fn ordinary_frame_text_round_trips() {
        let frames = "0|256|192|0,16|257|193|1,32|258|194|0,-12345|0|0|4242";
        assert_eq!(decompress(&compress(frames.as_bytes())).unwrap(), frames);
    }

    #[test]
    fn a_bomb_is_refused_rather_than_unpacked() {
        let payload = vec![b'A'; MAX_DECOMPRESSED_BYTES + 1];
        let bomb = compress(&payload);

        assert!(
            bomb.len() * 10 < payload.len(),
            "the bomb should expand, {} compressed vs {} unpacked",
            bomb.len(),
            payload.len()
        );
        let error = decompress(&bomb).expect_err("must refuse to unpack it");
        assert!(
            matches!(error, super::ReplayError::DecompressionTooLarge { .. }),
            "expected a ceiling error, got {error:?}"
        );
    }

    #[test]
    fn genuine_garbage_is_still_an_lzma_error_not_a_ceiling_one() {
        let error = decompress(b"this is not lzma").expect_err("not valid lzma");
        assert!(
            matches!(error, super::ReplayError::Lzma(_)),
            "expected an lzma error, got {error:?}"
        );
    }
}

#[cfg(test)]
mod accuracy_tests {
    use super::{HitCounts, ScoreInfo};

    #[test]
    fn lazer_uses_the_maximum_even_when_no_tail_was_hit() {
        let hits = HitCounts { count_300: 2, ..Default::default() };
        let mut info = ScoreInfo::default();
        for (key, count) in [("great", 2), ("slider_tail_hit", 1), ("large_tick_hit", 2)] {
            info.maximum_statistics.insert(key.into(), count);
        }
        info.statistics.insert("large_tick_hit".into(), 1);
        info.statistics.insert("large_bonus".into(), 9);
        assert_eq!(info.standard_accuracy(hits), Some(630.0 / 810.0));
        info.maximum_statistics.insert("great".into(), 5);
        assert_eq!(info.standard_accuracy(hits), None, "unfinished play");
    }
}

#[cfg(test)]
mod life_tests {
    use super::life_points;

    #[test]
    fn a_health_graph_is_read_as_time_and_value() {
        let points = life_points("38005|1,40250|0.5,42426|0");
        assert_eq!(points.len(), 3);
        assert_eq!(points[0], (38005.0, 1.0));
        assert_eq!(points[2], (42426.0, 0.0));
    }

    #[test]
    fn a_replay_without_a_graph_gives_nothing() {
        assert!(life_points("").is_empty());
        assert!(life_points("   ").is_empty());
    }
}
