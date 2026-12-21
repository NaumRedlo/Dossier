//! Nightcore percussion is scheduled in map time and mixed in output time.
use std::io::{self, BufWriter, Write};

use dossier_beatmap::Beatmap;
use dossier_replay::{bits, LazerMod, Mods, Replay};
use tempfile::NamedTempFile;

use crate::video::Plan;

#[derive(Clone, Copy)]
pub struct Nightcore<'a>(&'a Beatmap);

#[cfg(test)]
pub(crate) fn for_test(map: &Beatmap) -> Nightcore<'_> {
    Nightcore(map)
}

fn enabled(mods: Mods, lazer: &[LazerMod]) -> bool {
    mods.contains(bits::NIGHTCORE) || lazer.iter().any(|m| m.acronym == "NC")
}

pub fn for_replay<'a>(replay: &Replay, map: &'a Beatmap) -> Option<Nightcore<'a>> {
    enabled(replay.mods, replay.lazer_mods()).then_some(Nightcore(map))
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Drum {
    Kick,
    Clap,
    Hat,
    Finish,
}

const RATE: f64 = 44_100.0;

// Generate short, deterministic one-shots once per render, independent of the hit kit.
fn sample(drum: Drum) -> Vec<f32> {
    let duration = match drum {
        Drum::Kick => 0.24,
        Drum::Clap => 0.16,
        Drum::Hat => 0.07,
        Drum::Finish => 0.45,
    };
    let mut seed = 0x7124_3391u32;
    let mut last = 0.0;
    (0..(RATE * duration) as usize)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let noise = seed as i32 as f32 / i32::MAX as f32;
            let high = (noise - last) * 0.5;
            last = noise;
            let value = match drum {
                Drum::Kick => {
                    let phase = 52.0 * t + 2.4 * (1.0 - (-60.0 * t).exp());
                    0.31 * (std::f32::consts::TAU * phase).sin() * (-19.0 * t).exp()
                }
                Drum::Clap => {
                    let burst = if t < 0.03 { t % 0.01 } else { t - 0.03 };
                    0.19 * (noise + high) * (-44.0 * burst).exp()
                }
                Drum::Hat => 0.18 * high * (-85.0 * t).exp(),
                Drum::Finish => 0.21 * high * (-12.0 * t).exp(),
            };
            value * ((duration as f32 - t) * 200.0).clamp(0.0, 1.0)
        })
        .collect()
}

impl Nightcore<'_> {
    fn beats(self, from: f64, to: f64, mut play: impl FnMut(f64, Drum)) {
        let points = &self.0.timing.uninherited;
        let tick = self.0.difficulty.slider_tick_rate;
        let hats = tick > 0.0 && (tick % 2.0).abs() < 1e-6;
        for (i, point) in points.iter().enumerate() {
            let start = point.time_ms;
            let end = points.get(i + 1).map_or(to, |next| to.min(next.time_ms));
            let step = point.beat_length / 2.0;
            // Skip corrupt timing points and never iterate through the skipped part of a clip.
            if step < 10.0 || !step.is_finite() || end <= from || start >= end || point.meter == 0 {
                continue;
            }
            let first = ((from - start) / step).ceil().max(0.0) as u64;
            let stop = ((end - start) / step).ceil() as u64;
            for n in first..stop {
                let time = start + n as f64 * step;
                if time >= end {
                    break;
                }
                if n % (8 * u64::from(point.meter)) == 0 && (n != 0 || !point.omit_first_bar_line) {
                    play(time, Drum::Finish);
                }
                let cycle = match point.meter {
                    3 => 6,
                    4 => 4,
                    _ => continue,
                };
                match n % cycle {
                    0 => play(time, Drum::Kick),
                    k if k == cycle / 2 => play(time, Drum::Clap),
                    _ if hats => play(time, Drum::Hat),
                    _ => {}
                }
            }
        }
    }

    pub(crate) fn render(self, plan: &Plan) -> io::Result<NamedTempFile> {
        let mut file = NamedTempFile::new()?;
        let mut out = BufWriter::new(file.as_file_mut());
        let sounds = [Drum::Kick, Drum::Clap, Drum::Hat, Drum::Finish].map(sample);
        let mut events = Vec::new();
        let end = plan.fail_at_ms.unwrap_or(plan.to_ms).min(plan.to_ms);
        self.beats(plan.from_ms.max(0.0), end, |time, drum| {
            events.push(((plan.video_time_of(time) * RATE).round() as usize, drum));
        });
        // Carry only the tails of overlapping samples across one-second blocks.
        let total = (plan.video_seconds * RATE).ceil() as usize;
        let mut block = vec![0.0f32; RATE as usize];
        let mut active = 0;
        for base in (0..total).step_by(block.len()) {
            let len = block.len().min(total - base);
            block.fill(0.0);
            while active < events.len()
                && events[active].0 + sounds[events[active].1 as usize].len() <= base
            {
                active += 1;
            }
            for &(at, drum) in &events[active..] {
                if at >= base + len {
                    break;
                }
                let sound = &sounds[drum as usize];
                for (dst, src) in block[at.saturating_sub(base)..len]
                    .iter_mut()
                    .zip(sound.iter().skip(base.saturating_sub(at)))
                {
                    *dst += src;
                }
            }
            for value in &block[..len] {
                out.write_all(&((*value * i16::MAX as f32) as i16).to_le_bytes())?;
            }
        }
        out.flush()?;
        drop(out);
        Ok(file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_nightcore_enables_the_effect() {
        assert!(!enabled(Mods::new(0), &[]));
        assert!(!enabled(
            Mods::new(bits::DOUBLE_TIME),
            &[LazerMod::plain("DT")]
        ));
        assert!(!enabled(Mods::new(bits::HALF_TIME), &[]));
        assert!(enabled(Mods::new(bits::DOUBLE_TIME | bits::NIGHTCORE), &[]));
        assert!(enabled(Mods::new(0), &[LazerMod::plain("NC")]));
    }

    #[test]
    fn nightcore_clip_preserves_phase_and_follows_timing_changes() {
        let map = Beatmap::parse("osu file format v14\n[Difficulty]\nSliderTickRate:2\n[TimingPoints]\n0,500,4,1,1,100,1,0\n250,-50,4,1,1,100,0,0\n1000,400,3,1,1,100,1,8\n").unwrap();
        let mut events = Vec::new();
        Nightcore(&map).beats(200.0, 1700.0, |time, drum| events.push((time as u32, drum)));
        use Drum::*;
        assert_eq!(
            events,
            [
                (250, Hat),
                (500, Clap),
                (750, Hat),
                (1000, Kick),
                (1200, Hat),
                (1400, Hat),
                (1600, Clap)
            ]
        );
    }

    #[test]
    fn nightcore_finish_repeats_every_four_bars_without_odd_tick_hats() {
        let map =
            Beatmap::parse("osu file format v14\n[TimingPoints]\n0,500,4,1,1,100,1,0\n").unwrap();
        let mut accents = Vec::new();
        Nightcore(&map).beats(0.0, 8100.0, |time, drum| {
            assert_ne!(drum, Drum::Hat);
            if drum == Drum::Finish {
                accents.push(time);
            }
        });
        assert_eq!(accents, [0.0, 8000.0]);
    }
}
