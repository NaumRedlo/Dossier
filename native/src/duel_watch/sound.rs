use std::collections::HashSet;
use std::sync::{Arc, atomic::{AtomicBool, Ordering}, mpsc};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use dossier_audio::{SampleSet, Voice};
use dossier_replay::{Keys, Mods, ReplayFrame};
use dossier_sim::TimedKind;
use super::Stage;

pub struct Sounds {
    sender: mpsc::Sender<Vec<f32>>,
    stop: Arc<AtomicBool>,
    seen: usize,
    keys: u8,
    at: Option<i64>,
    hit: HashSet<usize>,
}

impl Sounds {
    pub fn new() -> Self {
        let (sender, receiver) = mpsc::channel::<Vec<f32>>();
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        std::thread::spawn(move || {
            let Some(device) = cpal::default_host().default_output_device() else { return };
            let Ok(config) = device.default_output_config() else { return };
            let channels = usize::from(config.channels()).max(1);
            let step = f64::from(dossier_audio::SAMPLE_RATE) / f64::from(config.sample_rate().0);
            let mut active: Vec<(Vec<f32>, f64)> = Vec::new();
            let Ok(stream) = device.build_output_stream(&config.into(), move |output: &mut [f32], _| {
                while let Ok(samples) = receiver.try_recv() { active.push((samples, 0.0)); }
                for frame in output.chunks_mut(channels) {
                    let mut sample = 0.0;
                    for (samples, at) in &mut active {
                        if let Some(value) = samples.get(*at as usize) { sample += value; }
                        *at += step;
                    }
                    active.retain(|(samples, at)| (*at as usize) < samples.len());
                    for channel in frame { *channel = sample.clamp(-1.0, 1.0); }
                }
            }, |_| {}, None) else { return };
            if stream.play().is_err() { return; }
            while !stopped.load(Ordering::Relaxed) { std::thread::sleep(Duration::from_millis(30)); }
        });
        Self { sender, stop, seen: 0, keys: 0, at: None, hit: HashSet::new() }
    }

    pub fn advance(&mut self, stage: &Stage, mods: Mods, frames: &[ReplayFrame], at: i64, level: f32, enabled: bool) {
        if self.at.is_none() || self.seen > frames.len() || self.at.is_some_and(|last| at < last) {
            self.seen = frames.len();
            self.keys = frames.last().map_or(0, |f| f.keys.0);
            self.at = Some(at);
            self.hit.clear();
            return;
        }
        let timeline = stage.timeline(mods);
        let mask = Keys::M1 | Keys::M2 | Keys::K1 | Keys::K2;
        for frame in &frames[self.seen..] {
            let pressed = frame.keys.0 & mask & !self.keys;
            self.keys = frame.keys.0 & mask;
            if pressed == 0 { continue; }
            let time = frame.time_ms as f64;
            let window = timeline.difficulty.hit_window_50();
            let radius = timeline.difficulty.circle_radius();
            let first = timeline.objects.partition_point(|o| o.start_ms < time - window);
            let last = timeline.objects.partition_point(|o| o.start_ms <= time + window);
            let candidate = timeline.objects[first..last].iter().filter(|o| !o.is_spinner() && !self.hit.contains(&o.index))
                .filter(|o| (o.pos.x - f64::from(frame.x)).hypot(o.pos.y - f64::from(frame.y)) <= radius)
                .min_by(|a, b| (a.start_ms - time).abs().total_cmp(&(b.start_ms - time).abs()));
            if let Some(object) = candidate {
                self.hit.insert(object.index);
                self.strike(stage, object.index, object.start_ms, false, level, enabled);
            }
        }
        let previous = self.at.unwrap_or(at) as f64;
        if let Some(frame) = frames.last() {
            if frame.keys.0 & mask != 0 {
                let first = stage.last_ends.partition_point(|end| *end < previous);
                let last = timeline.objects.partition_point(|object| object.start_ms <= at as f64);
                for object in &timeline.objects[first.min(last)..last] {
                    if !self.hit.contains(&object.index) { continue; }
                    if let TimedKind::Slider { tick_times_ms, turn_times_ms, .. } = &object.kind {
                        for (stamp, tick) in tick_times_ms.iter().map(|t| (object.start_ms + t, true)).chain(turn_times_ms.iter().take(turn_times_ms.len().saturating_sub(1)).map(|t| (object.start_ms + t, false))).chain(std::iter::once((object.end_ms, false))) {
                            if stamp > previous && stamp <= at as f64 {
                                if let Some(pos) = object.ball_at(stamp) {
                                    if (pos.x - f64::from(frame.x)).hypot(pos.y - f64::from(frame.y)) <= timeline.difficulty.circle_radius() * 2.4 {
                                        self.strike(stage, object.index, stamp, tick, level, enabled);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        self.seen = frames.len();
        self.at = Some(at);
    }

    fn strike(&self, stage: &Stage, index: usize, time: f64, tick: bool, level: f32, enabled: bool) {
        let Some(object) = stage.map.objects.get(index) else { return };
        let point = stage.map.timing.sample_point_at(time + 1.0);
        let inherited = point.filter(|p| p.set_given).map_or(stage.map.sample_set, |p| p.set);
        let set = |code| match if code == 0 { inherited } else { dossier_beatmap::SampleSet::from_code(code) } {
            dossier_beatmap::SampleSet::Normal => SampleSet::Normal,
            dossier_beatmap::SampleSet::Soft => SampleSet::Soft,
            dossier_beatmap::SampleSet::Drum => SampleSet::Drum,
        };
        let sample = object.hit_sample;
        let volume = if sample.volume > 0 { sample.volume } else { point.map_or(100, |p| p.volume) };
        let bank = if sample.index > 0 { sample.index } else { point.map_or(1, |p| p.index).max(1) };
        let mut voices = vec![(if tick { Voice::Tick } else { Voice::Normal }, set(sample.normal_set))];
        if !tick {
            let addition = set(if sample.addition_set == 0 { sample.normal_set } else { sample.addition_set });
            for (bit, voice) in [(dossier_beatmap::sound_bits::WHISTLE, Voice::Whistle), (dossier_beatmap::sound_bits::FINISH, Voice::Finish), (dossier_beatmap::sound_bits::CLAP, Voice::Clap)] {
                if object.hit_sound & bit != 0 { voices.push((voice, addition)); }
            }
        }
        for (voice, set) in voices {
            let samples = enabled.then(|| stage.sounds.get(set, voice, bank)).flatten().map_or_else(|| voice.render(&dossier_audio::Kit::plain()), |samples| samples.to_vec());
            let gain = level.clamp(0.0, 1.0) * f32::from(volume) / 100.0;
            let _ = self.sender.send(samples.into_iter().map(|sample| sample * gain).collect());
        }
    }
}

impl Drop for Sounds {
    fn drop(&mut self) { self.stop.store(true, Ordering::Relaxed); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sounds_follow_new_visible_hits_and_ignore_misses_and_old_frames() {
        let map = "osu file format v14\n[General]\nMode:0\n[Difficulty]\nCircleSize:4\nOverallDifficulty:5\n[HitObjects]\n256,192,1000,1,0,0:0:0:0:\n256,192,2000,1,0,0:0:0:0:\n";
        let stage = Stage::read(1, map).unwrap();
        let (sender, receiver) = mpsc::channel();
        let mut sounds = Sounds { sender, stop: Arc::new(AtomicBool::new(false)), seen: 0, keys: 0, at: None, hit: HashSet::new() };
        let frame = |time_ms, x, keys| ReplayFrame { time_ms, x, y: 192.0, keys: Keys(keys) };
        let mut frames = vec![frame(500, 256.0, 0)];
        sounds.advance(&stage, Mods::new(0), &frames, 500, 1.0, true);
        assert!(receiver.try_recv().is_err());
        frames.push(frame(1000, 256.0, Keys::K1));
        sounds.advance(&stage, Mods::new(0), &frames, 1000, 1.0, true);
        assert!(!receiver.try_recv().unwrap().is_empty());
        sounds.advance(&stage, Mods::new(0), &frames, 1100, 1.0, true);
        assert!(receiver.try_recv().is_err());
        frames.extend([frame(1500, 256.0, 0), frame(2000, 0.0, Keys::K1)]);
        sounds.advance(&stage, Mods::new(0), &frames, 2000, 1.0, true);
        assert!(receiver.try_recv().is_err(), "a press far from the circle is a miss");
    }
}
