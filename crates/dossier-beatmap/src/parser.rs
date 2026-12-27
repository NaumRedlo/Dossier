use crate::difficulty::Difficulty;
use crate::error::{BeatmapError, Result};
use crate::hitobject::{parse_curve, type_bits, HitObject, HitSample, ObjectKind, Point, Slider};
use crate::timing::{SamplePoint, SampleSet, Timing, TimingPoint, VelocityPoint};

pub const MAX_HIT_OBJECTS: usize = 100_000;
pub const MAX_TIMING_POINTS: usize = 100_000;
pub const MAX_BREAKS: usize = 20_000;
pub const MAX_SLIDER_CONTROL_POINTS: usize = 16_384;
pub const MAX_SLIDER_SLIDES: u32 = 4_096;
pub const MAX_SLIDER_LENGTH: f64 = 100_000.0;
pub const MAX_TIME_MS: f64 = 1_000_000_000_000_000.0;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Metadata {
    pub title: String,
    pub artist: String,
    pub creator: String,

    pub version: String,
    pub beatmap_id: Option<i64>,
    pub beatmapset_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Beatmap {
    pub format_version: u32,

    pub mode: u8,
    pub metadata: Metadata,
    pub difficulty: Difficulty,
    pub timing: Timing,
    pub objects: Vec<HitObject>,
    pub audio_filename: String,

    pub sample_set: SampleSet,

    pub background: Option<String>,

    pub breaks: Vec<(f64, f64)>,
    pub stack_leniency: f64,

    pub colours: Vec<Colour>,
}

impl Default for Beatmap {
    fn default() -> Self {
        Self {
            format_version: 0,
            mode: 0,
            metadata: Metadata::default(),
            difficulty: Difficulty::default(),
            timing: Timing::default(),
            objects: Vec::new(),
            audio_filename: String::new(),
            sample_set: SampleSet::Normal,
            background: None,
            breaks: Vec::new(),
            stack_leniency: 0.7,
            colours: Vec::new(),
        }
    }
}

impl Beatmap {
    pub fn combo_colours(&self) -> &[Colour] {
        if self.colours.is_empty() {
            DEFAULT_COMBO_COLOURS
        } else {
            &self.colours
        }
    }

    pub fn object_count(&self) -> usize {
        self.objects.len()
    }

    pub fn drain_time_ms(&self) -> f64 {
        match (self.objects.first(), self.objects.last()) {
            (Some(first), Some(last)) => last.end_time_ms() - first.time_ms,
            _ => 0.0,
        }
    }

    pub fn parse(text: &str) -> Result<Self> {
        let mut map = Beatmap::default();
        let mut section = String::new();
        let mut saw_header = false;

        let mut approach_rate: Option<f64> = None;

        for (idx, raw) in text.lines().enumerate() {
            let line = strip_comment(raw);
            if line.is_empty() {
                continue;
            }

            if !saw_header {
                if let Some(v) = parse_header(line) {
                    map.format_version = v;
                    saw_header = true;
                    continue;
                }
                return Err(BeatmapError::MissingHeader);
            }

            if let Some(name) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                section = name.to_ascii_lowercase();
                continue;
            }

            let line_no = idx + 1;
            match section.as_str() {
                "general" => {
                    if let Some((k, v)) = split_kv(line) {
                        match k.as_str() {
                            "mode" => map.mode = v.parse().unwrap_or(0),
                            "audiofilename" => map.audio_filename = v.to_owned(),
                            "sampleset" => {
                                map.sample_set = match v.to_ascii_lowercase().as_str() {
                                    "soft" => SampleSet::Soft,
                                    "drum" => SampleSet::Drum,
                                    _ => SampleSet::Normal,
                                }
                            }
                            "stackleniency" => {
                                map.stack_leniency = v
                                    .parse::<f64>()
                                    .ok()
                                    .filter(|n| n.is_finite())
                                    .unwrap_or(0.7);
                            }
                            _ => {}
                        }
                    }
                }
                "colours" => {
                    if let Some((k, v)) = split_kv(line) {
                        if k.starts_with("combo") {
                            if let Some(colour) = Colour::parse(v) {
                                map.colours.push(colour);
                            }
                        }
                    }
                }
                "metadata" => {
                    if let Some((k, v)) = split_kv(line) {
                        let m = &mut map.metadata;
                        match k.as_str() {
                            "title" => m.title = v.to_owned(),
                            "artist" => m.artist = v.to_owned(),
                            "creator" => m.creator = v.to_owned(),
                            "version" => m.version = v.to_owned(),
                            "beatmapid" => m.beatmap_id = v.parse().ok(),
                            "beatmapsetid" => m.beatmapset_id = v.parse().ok(),
                            _ => {}
                        }
                    }
                }
                "difficulty" => {
                    if let Some((k, v)) = split_kv(line) {
                        let d = &mut map.difficulty;
                        let num = v.parse::<f64>().ok().filter(|n| n.is_finite());
                        match (k.as_str(), num) {
                            ("hpdrainrate", Some(n)) => d.hp_drain = n,
                            ("circlesize", Some(n)) => d.circle_size = n,
                            ("overalldifficulty", Some(n)) => d.overall_difficulty = n,
                            ("approachrate", Some(n)) => approach_rate = Some(n),
                            ("slidermultiplier", Some(n)) => d.slider_multiplier = n,
                            ("slidertickrate", Some(n)) => d.slider_tick_rate = n,
                            _ => {}
                        }
                    }
                }
                "events" => {
                    if map.background.is_none() {
                        map.background = parse_background(line);
                    }
                    if let Some(gap) = parse_break(line) {
                        if map.breaks.len() >= MAX_BREAKS {
                            return Err(BeatmapError::LimitExceeded {
                                what: "breaks",
                                count: map.breaks.len() + 1,
                                limit: MAX_BREAKS,
                            });
                        }
                        map.breaks.push(gap);
                    }
                }
                "timingpoints" => {
                    if map.timing.samples.len() >= MAX_TIMING_POINTS {
                        return Err(BeatmapError::LimitExceeded {
                            what: "timing points",
                            count: map.timing.samples.len() + 1,
                            limit: MAX_TIMING_POINTS,
                        });
                    }
                    parse_timing_point(line, line_no, &mut map.timing)?;
                }
                "hitobjects" => {
                    if map.objects.len() >= MAX_HIT_OBJECTS {
                        return Err(BeatmapError::LimitExceeded {
                            what: "hit objects",
                            count: map.objects.len() + 1,
                            limit: MAX_HIT_OBJECTS,
                        });
                    }
                    map.objects.push(parse_hit_object(line, line_no, map.format_version)?);
                }
                _ => {}
            }
        }

        if !saw_header {
            return Err(BeatmapError::MissingHeader);
        }

        map.difficulty.approach_rate = approach_rate.unwrap_or(map.difficulty.overall_difficulty);

        map.timing
            .uninherited
            .sort_by(|a, b| a.time_ms.total_cmp(&b.time_ms));
        map.timing
            .inherited
            .sort_by(|a, b| a.time_ms.total_cmp(&b.time_ms));
        map.timing
            .samples
            .sort_by(|a, b| a.time_ms.total_cmp(&b.time_ms));
        map.objects.sort_by(|a, b| a.time_ms.total_cmp(&b.time_ms));

        Ok(map)
    }
}

fn strip_comment(raw: &str) -> &str {
    let line = raw.trim();
    match line.match_indices("//").find_map(|(i, _)| {
        (i == 0 || line[..i].ends_with(char::is_whitespace)).then_some(i)
    }) {
        Some(0) => "",
        Some(i) => line[..i].trim_end(),
        None => line,
    }
}

fn parse_header(line: &str) -> Option<u32> {
    let idx = line.find("osu file format v")?;
    line[idx + "osu file format v".len()..].trim().parse().ok()
}

fn split_kv(line: &str) -> Option<(String, &str)> {
    let (k, v) = line.split_once(':')?;
    Some((k.trim().to_ascii_lowercase(), v.trim()))
}

fn parse_break(line: &str) -> Option<(f64, f64)> {
    let mut parts = line.split(',');
    let kind = parts.next()?.trim();
    if kind != "2" && !kind.eq_ignore_ascii_case("break") {
        return None;
    }
    let start: f64 = parts.next()?.trim().parse().ok()?;
    let end: f64 = parts.next()?.trim().parse().ok()?;
    (start.is_finite()
        && end.is_finite()
        && start.abs() <= MAX_TIME_MS
        && end.abs() <= MAX_TIME_MS
        && end > start)
        .then_some((start, end))
}

pub fn parse_background(line: &str) -> Option<String> {
    let mut parts = line.splitn(3, ',');
    if !matches!(parts.next()?.trim(), "0" | "Background") {
        return None;
    }
    parts.next()?;
    let rest = parts.next()?.trim();
    let name = match rest.strip_prefix('"') {
        Some(quoted) => quoted.split_once('"')?.0,
        None => rest.split(',').next()?.trim(),
    };
    (!name.is_empty()).then(|| name.to_owned())
}

fn parse_timing_point(line: &str, line_no: usize, timing: &mut Timing) -> Result<()> {
    let bad = || BeatmapError::BadTimingPoint {
        line: line_no,
        text: line.to_owned(),
    };
    let parts: Vec<&str> = line.split(',').map(str::trim).collect();
    if parts.len() < 2 {
        return Err(bad());
    }

    let time: f64 = parts[0].parse().map_err(|_| bad())?;
    let beat_length: f64 = parts[1].parse().map_err(|_| bad())?;
    let meter: u32 = parts.get(2).and_then(|s| s.parse().ok()).unwrap_or(4);

    let uninherited = parts
        .get(6)
        .and_then(|s| s.parse::<i32>().ok())
        .map_or(beat_length > 0.0, |v| v != 0);
    let disables_ticks = beat_length.is_nan() && parts.get(6) == Some(&"0");
    if !time.is_finite()
        || time.abs() > MAX_TIME_MS
        || (!beat_length.is_finite() && !disables_ticks)
    {
        return Err(bad());
    }
    let effects = parts
        .get(7)
        .and_then(|s| s.parse::<i32>().ok())
        .unwrap_or_default();
    let kiai = effects & 1 != 0;

    timing.samples.push(SamplePoint {
        time_ms: time,
        set: SampleSet::from_code(parts.get(3).and_then(|s| s.parse().ok()).unwrap_or(0)),
        set_given: parts
            .get(3)
            .and_then(|s| s.trim().parse::<u8>().ok())
            .is_some_and(|code| code != 0),
        index: parts.get(4).and_then(|s| s.parse().ok()).unwrap_or(0),
        volume: parts.get(5).and_then(|s| s.parse().ok()).unwrap_or(100),
    });

    if uninherited {
        timing.uninherited.push(TimingPoint {
            time_ms: time,
            beat_length: beat_length.abs(),
            meter,
            omit_first_bar_line: effects & 8 != 0,
            kiai,
        });
    } else {
        let velocity = if beat_length < 0.0 {
            (-100.0 / beat_length).clamp(0.1, 10.0)
        } else {
            1.0
        };
        let beat_multiplier = if beat_length < 0.0 {
            ((-beat_length) as f32).clamp(10.0, 1000.0) / 100.0
        } else {
            1.0
        };
        timing.inherited.push(VelocityPoint {
            time_ms: time,
            velocity,
            beat_multiplier,
            generate_ticks: !disables_ticks,
            kiai,
        });
    }
    Ok(())
}

fn parse_hit_object(line: &str, line_no: usize, format_version: u32) -> Result<HitObject> {
    let bad = || BeatmapError::BadHitObject {
        line: line_no,
        text: line.to_owned(),
    };
    let parts: Vec<&str> = line.split(',').map(str::trim).collect();
    if parts.len() < 4 {
        return Err(bad());
    }

    let coordinate = |raw: &str| -> Result<f64> {
        let value: f32 = raw.parse().map_err(|_| bad())?;
        if !value.is_finite() {
            return Err(bad());
        }
        Ok(f64::from(value.clamp(0.0, 512.0)))
    };
    let pos = Point { x: coordinate(parts[0])?, y: coordinate(parts[1])? }
        .at_format_precision(format_version);
    let time_ms: f64 = parts[2].parse().map_err(|_| bad())?;
    if !time_ms.is_finite() || time_ms.abs() > MAX_TIME_MS {
        return Err(bad());
    }
    let type_field: u32 = parts[3].parse().map_err(|_| bad())?;
    let new_combo = type_field & type_bits::NEW_COMBO != 0;

    let hit_sound: u8 = parts.get(4).and_then(|s| s.parse().ok()).unwrap_or(0);

    let hold_sample = parts.get(5).and_then(|s| s.split_once(':')).map(|(_, sample)| sample);
    let hit_sample = if type_field & type_bits::MANIA_HOLD != 0 {
        HitSample::parse(hold_sample.as_ref())
    } else {
        HitSample::parse(parts.last().filter(|s| s.contains(':')))
    };

    let kind = if type_field & type_bits::SLIDER != 0 {
        let spec = parts.get(5).ok_or_else(bad)?;
        let (curve_type, mut points) =
            parse_curve(spec, MAX_SLIDER_CONTROL_POINTS.saturating_sub(1), format_version)
                .ok_or_else(bad)?;
        points.insert(0, pos);
        let slides = parts
            .get(6)
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(1)
            .clamp(1, MAX_SLIDER_SLIDES);
        let raw_length = parts.get(7).and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
        let length = if raw_length.is_finite() {
            raw_length.clamp(0.0, MAX_SLIDER_LENGTH)
        } else {
            0.0
        };
        let edge_limit = slides as usize + 1;
        Slider {
            curve_type,
            points,
            slides,
            length,

            edge_sounds: parts
                .get(8)
                .map(|f| f.split('|').take(edge_limit).filter_map(|v| v.parse().ok()).collect())
                .unwrap_or_default(),

            edge_sets: parts
                .get(9)
                .map(|f| {
                    f.split('|')
                        .take(edge_limit)
                        .filter_map(|v| {
                            let (normal, addition) = v.split_once(':')?;
                            Some((normal.parse().ok()?, addition.parse().ok()?))
                        })
                        .collect()
                })
                .unwrap_or_default(),
        }
        .into()
    } else if type_field & type_bits::SPINNER != 0 {
        let end_time_ms: f64 = parts.get(5).and_then(|s| s.parse().ok()).ok_or_else(bad)?;
        if !end_time_ms.is_finite() || end_time_ms.abs() > MAX_TIME_MS {
            return Err(bad());
        }
        ObjectKind::Spinner { end_time_ms }
    } else if type_field & type_bits::MANIA_HOLD != 0 {
        let end_time_ms: f64 = parts.get(5).and_then(|s| s.split(':').next())
            .and_then(|s| s.parse().ok()).ok_or_else(bad)?;
        if !time_ms.is_finite()
            || !end_time_ms.is_finite()
            || end_time_ms.abs() > MAX_TIME_MS
            || end_time_ms < time_ms
        {
            return Err(bad());
        }
        ObjectKind::Hold { end_time_ms }
    } else if type_field & type_bits::CIRCLE != 0 {
        ObjectKind::Circle
    } else {
        return Err(BeatmapError::UnknownObjectType {
            line: line_no,
            type_bits: type_field,
        });
    };

    Ok(HitObject {
        pos,
        time_ms,
        new_combo,
        hit_sound,
        hit_sample,
        kind,
    })
}

impl From<Slider> for ObjectKind {
    fn from(s: Slider) -> Self {
        ObjectKind::Slider(s)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Colour {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Colour {
    fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split(',').map(|p| p.trim().parse::<u8>());
        Some(Self {
            r: parts.next()?.ok()?,
            g: parts.next()?.ok()?,
            b: parts.next()?.ok()?,
        })
    }
}

pub const DEFAULT_COMBO_COLOURS: &[Colour] = &[
    Colour {
        r: 255,
        g: 192,
        b: 0,
    },
    Colour { r: 0, g: 202, b: 0 },
    Colour {
        r: 18,
        g: 124,
        b: 255,
    },
    Colour {
        r: 242,
        g: 24,
        b: 57,
    },
];
