//! Apply osu!standard Random to unshifted positions before stack offsets.
//! Geometry follows ppy/osu's OsuModRandom and OsuHitObjectGenerationUtils
//! (copyright ppy Pty Ltd, MIT, see ../LICENSE-osu). Keep calculations in
//! single precision since each angle also determines the next jump.

use crate::timeline::{RandomSettings, Reflect, TimedKind, TimedObject};
use dossier_beatmap::{Beatmap, CurveType, Flattening, ObjectKind, Point, SliderPath};
use std::f32::consts::PI;

const CENTRE: Vec2 = Vec2(256.0, 192.0);
// osuTK's approximate LengthFast for the 512 x 384 playfield.
const DIAGONAL: f32 = 640.99506;

// Replay seeds use the legacy seeded System.Random sequence. Changing the
// number of draws, including the short-circuit conditions, changes the map.
struct Sequence {
    ring: [i32; 55],
    at: usize,
}

impl Sequence {
    fn difference(a: i32, b: i32) -> i32 {
        let n = a.wrapping_sub(b);
        if n < 0 {
            n + i32::MAX
        } else {
            n
        }
    }

    fn new(seed: i32) -> Self {
        let mut ring = [0; 55];
        let mut a = 161_803_398 - seed.saturating_abs();
        let mut b = 1;
        ring[54] = a;
        for i in 1..55 {
            ring[(i * 21) % 55 - 1] = b;
            (a, b) = (b, Self::difference(a, b));
        }
        for _ in 0..4 {
            for i in 0..55 {
                ring[i] = Self::difference(ring[i], ring[(i + 31) % 55]);
            }
        }
        Self { ring, at: 0 }
    }

    fn unit(&mut self) -> f64 {
        let i = self.at;
        let sample = Self::difference(self.ring[i], self.ring[(i + 21) % 55]).min(i32::MAX - 1);
        self.ring[i] = sample;
        self.at = (i + 1) % 55;
        f64::from(sample) * (1.0 / f64::from(i32::MAX))
    }

    fn gaussian(&mut self, scale: f32) -> f32 {
        let radius = (-2.0 * (1.0 - self.unit()).ln()).sqrt();
        let angle = std::f64::consts::TAU * (1.0 - self.unit());
        scale * (radius * angle.sin()) as f32
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
struct Vec2(f32, f32);

impl From<Point> for Vec2 {
    fn from(p: Point) -> Self {
        Self(p.x as f32, p.y as f32)
    }
}

impl From<Vec2> for Point {
    fn from(p: Vec2) -> Self {
        Point {
            x: f64::from(p.0),
            y: f64::from(p.1),
        }
    }
}

impl std::ops::Add for Vec2 {
    type Output = Self;
    fn add(self, b: Self) -> Self {
        Self(self.0 + b.0, self.1 + b.1)
    }
}
impl std::ops::Sub for Vec2 {
    type Output = Self;
    fn sub(self, b: Self) -> Self {
        Self(self.0 - b.0, self.1 - b.1)
    }
}
impl std::ops::Mul<f32> for Vec2 {
    type Output = Self;
    fn mul(self, n: f32) -> Self {
        Self(self.0 * n, self.1 * n)
    }
}

impl Vec2 {
    fn polar(length: f32, angle: f32) -> Self {
        Self(length * angle.cos(), length * angle.sin())
    }

    fn angle(self) -> f32 {
        self.1.atan2(self.0)
    }

    fn len(self) -> f32 {
        (self.0 * self.0 + self.1 * self.1).sqrt()
    }

    fn rotated(self, angle: f32) -> Self {
        Self::polar(self.len(), self.angle() + angle)
    }

    fn inward(self, origin: Self) -> Self {
        let to_centre = CENTRE - origin;
        let x = (to_centre.0.abs() - 64.0) / 192.0;
        let y = (to_centre.1.abs() - 48.0) / 144.0;
        let strength = (x.max(y) * 0.5).clamp(0.0, 1.0);
        let direction = self.angle();
        let mut delta = to_centre.angle() - direction;
        if delta < -PI {
            delta += 2.0 * PI;
        }
        if delta > PI {
            delta -= 2.0 * PI;
        }
        Self::polar(self.len(), direction + strength * delta)
    }

    fn inset(self, radius: f32) -> Self {
        Self(
            self.0.clamp(radius, 512.0 - radius),
            self.1.clamp(radius, 384.0 - radius),
        )
    }
}

struct Shape {
    controls: Vec<Vec2>,
    kind: CurveType,
    length: f64,
    path: SliderPath,
}

impl Shape {
    fn new(slider: &dossier_beatmap::Slider, head: Point, mirror: Reflect) -> Self {
        let controls = slider
            .points
            .iter()
            .map(|&point| {
                let Vec2(x, y) = Vec2::from(point) - Vec2::from(head);
                Vec2(
                    if mirror.along { -x } else { x },
                    if mirror.across { -y } else { y },
                )
            })
            .collect::<Vec<_>>();
        let path = Self::flatten(&controls, slider.curve_type, slider.length);
        Self {
            controls,
            kind: slider.curve_type,
            length: slider.length,
            path,
        }
    }

    fn flatten(points: &[Vec2], kind: CurveType, length: f64) -> SliderPath {
        let points = points.iter().copied().map(Point::from).collect::<Vec<_>>();
        SliderPath::flattened(kind, &points, Some(length), Flattening::Lazer)
    }

    fn change(&mut self, transform: impl Fn(Vec2) -> Vec2) {
        for p in &mut self.controls {
            *p = transform(*p);
        }
        self.path = Self::flatten(&self.controls, self.kind, self.length);
    }

    fn tip(&self) -> Vec2 {
        self.path
            .points()
            .last()
            .copied()
            .map(Vec2::from)
            .unwrap_or_default()
    }

    fn centre(&self) -> Vec2 {
        let distance = self.path.length();
        if distance <= 50.0 {
            return self.tip() * 0.5;
        }
        let count = ((distance / 50.0).ceil() as usize).clamp(1, 8192);
        let mut sum = Vec2::default();
        for i in 0..count {
            if let Some(p) = self.path.position_at(i as f64 * 50.0 / distance) {
                sum = sum + Vec2::from(p);
            }
        }
        sum * (1.0 / count as f32)
    }

    fn bounds(&self, radius: f32) -> (Vec2, Vec2) {
        let (mut low, mut high) = (Vec2(radius, radius), Vec2(512.0 - radius, 384.0 - radius));
        for &p in self.path.points() {
            let Vec2(x, y) = Vec2::from(p);
            low.0 = low.0.max(radius - x);
            low.1 = low.1.max(radius - y);
            high.0 = high.0.min(512.0 - (radius + x));
            high.1 = high.1.min(384.0 - (radius + y));
        }
        (low, high)
    }

    fn place(&mut self, head: Vec2, direction: f32, radius: f32) -> Vec2 {
        let original = self.tip().angle();
        let mass = self.centre();
        let desired = mass.rotated(direction - original).inward(head);
        let turn = desired.angle() - mass.angle();
        if turn.abs() > 1e-3 {
            self.change(|p| p.rotated(turn));
        }

        let (mut low, mut high) = self.bounds(radius);
        if high.0 < low.0 || high.1 < low.1 {
            // A long slider fits in its original orientation or its reverse.
            let delta = original - self.tip().angle();
            let turn = if delta.cos() > 0.0 {
                delta
            } else {
                original + PI - self.tip().angle()
            };
            self.change(|p| p.rotated(turn));
            (low, high) = self.bounds(radius);
        }
        let fit = |p: f32, min: f32, max: f32, extent: f32| {
            if min > max {
                min.clamp(0.0, extent)
            } else {
                p.clamp(min, max)
            }
        };
        Vec2(
            fit(head.0, low.0, high.0, 512.0),
            fit(head.1, low.1, high.1, 384.0),
        )
    }
}

struct Flow {
    random: Sequence,
    sharpness: f32,
    section: f32,
    clockwise: bool,
}

impl Flow {
    fn jump(
        &mut self,
        map: &Beatmap,
        previous: Option<&TimedObject>,
        combo: bool,
        distance: f32,
        slider: bool,
    ) -> (f32, f32, bool) {
        let scale = (15.0 - self.sharpness) / 8.0;
        let (bar, beat) = previous.map_or((true, false), |prev| {
            let at = prev.start_ms;
            let (origin, period, meter) = map
                .timing
                .timing_point_at(at)
                .map_or((0.0, 1000.0, 4), |p| (p.time_ms, p.beat_length, p.meter));
            let elapsed = (at - origin + 1.0).abs();
            (
                elapsed % (period * f64::from(meter)) < 2.0,
                elapsed % period < 2.0,
            )
        });
        if (combo && self.random.unit() < f64::from(0.6f32))
            || bar
            || (beat && self.random.unit() < f64::from(0.4f32))
        {
            self.section = self.random.gaussian(0.0008 * scale);
            self.clockwise = !self.clockwise;
        }
        let flip = slider && self.random.unit() < 0.5;
        if previous.is_none() {
            let r = (self.random.unit() * 192.0) as f32;
            let angle = (self.random.unit() * std::f64::consts::TAU - std::f64::consts::PI) as f32;
            return (r, angle, flip);
        }

        let accent = self.random.gaussian(0.002 * scale);
        let mut offset = (self.section + accent) * distance;
        if combo && self.random.unit() < f64::from(0.6f32) {
            offset += self.random.gaussian(0.002 * scale) * (DIAGONAL - distance);
            self.clockwise = !self.clockwise;
        }
        let sharp = self.sharpness / 10.0;
        let shift = sharp * 100.0 - 70.0;
        let falloff = (0.036 * f64::from(distance + shift - 310.0 + shift)).exp();
        let base = (2.16 / (1.0 + 200.0 * falloff) + 0.5) as f32;
        let angle = PI - (base + (offset + ((1.0 - sharp) * 0.25 - 0.075)));
        (distance, if self.clockwise { -angle } else { angle }, flip)
    }
}

fn last_point(obj: &TimedObject) -> Vec2 {
    if let TimedKind::Slider { path, slides, .. } = &obj.kind {
        if slides % 2 == 1 {
            if let Some(&p) = path.points().last() {
                return p.into();
            }
        }
    }
    obj.pos.into()
}

pub(super) fn apply(
    objects: &mut [TimedObject],
    map: &Beatmap,
    mirror: Reflect,
    radius: f64,
    settings: RandomSettings,
) {
    let radius = (radius as f32).clamp(0.0, 192.0);
    let mut flow = Flow {
        random: Sequence::new(settings.seed),
        sharpness: settings.angle_sharpness,
        section: 0.0,
        clockwise: false,
    };
    let (mut original_end, mut anchor) = (CENTRE, CENTRE);
    let mut slider_angle = None;
    let (mut combo, mut just_reset) = (0, false);
    for i in 0..objects.len() {
        let (placed, rest) = objects.split_at_mut(i);
        let current = &mut rest[0];
        let source = &map.objects[i];
        let shape = match &source.kind {
            ObjectKind::Slider(slider) => Some(Shape::new(slider, source.pos, mirror)),
            _ => None,
        };
        let start = Vec2::from(current.pos);
        let delta = start - original_end;
        let previous = placed.last();
        let (length, angle, flip) =
            flow.jump(map, previous, just_reset, delta.len(), shape.is_some());
        just_reset = combo > 1 && current.new_combo;
        combo = if !current.is_spinner()
            && (i == 0 || current.new_combo || previous.is_some_and(TimedObject::is_spinner))
        {
            0
        } else {
            combo + 1
        };
        original_end = start;
        if current.is_spinner() {
            anchor = start;
            slider_angle = None;
            continue;
        }

        let heading = slider_angle.take().unwrap_or_else(|| {
            let earlier = if i >= 2 {
                last_point(&placed[i - 2])
            } else {
                CENTRE
            };
            (anchor - earlier).angle()
        });
        let jump = Vec2::polar(length, heading + angle).inward(anchor);
        let target = anchor + jump;
        let pos = if let (Some(mut s), TimedKind::Slider { path, slides, .. }) =
            (shape, &mut current.kind)
        {
            let tip = s.tip();
            if *slides % 2 == 1 {
                original_end = start + tip;
            }
            let rotation = tip.angle() - delta.angle();
            if flip {
                s.change(|p| Vec2(-p.0, p.1));
            }
            let head = s.place(target, rotation + jump.angle(), radius);
            let tip = s.tip();
            slider_angle = Some(tip.angle());
            anchor = if *slides % 2 == 1 { head + tip } else { head };
            *path = s.path;
            path.translate(head.0 as f64, head.1 as f64);
            head
        } else {
            anchor = target.inset(radius);
            anchor
        };
        current.pos = pos.into();

        let shift = pos - target;
        if shift != Vec2::default() {
            let count = placed
                .iter()
                .rev()
                .take(10)
                .take_while(|p| matches!(p.kind, TimedKind::Circle))
                .count();
            for (j, obj) in placed.iter_mut().rev().take(count).enumerate() {
                let fraction = (count - j) as f32 / (count + 1) as f32;
                obj.pos = (Vec2::from(obj.pos) + shift * fraction)
                    .inset(radius)
                    .into();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Client, Timeline, Tuning};

    #[test]
    fn stacks_are_decided_before_random_and_slider_paths_follow_the_heads() {
        let map = Beatmap::parse(
            r#"osu file format v14

[General]
Mode:0
StackLeniency:0.7

[Difficulty]
CircleSize:4
OverallDifficulty:6
ApproachRate:7
HPDrainRate:5
SliderMultiplier:1.6
SliderTickRate:1

[TimingPoints]
0,500,4,2,1,80,1,0

[HitObjects]
100,120,1000,1,0
100,120,1100,1,0
100,120,1200,2,0,L|450:120,1,350
340,90,2440,1,0
330,70,2600,6,0,P|235:202|315:277,2,270
180,250,4500,1,0
"#,
        )
        .unwrap();
        let arrange = |seed| {
            let tuning = Tuning {
                random: Some(RandomSettings {
                    seed,
                    angle_sharpness: 7.0,
                }),
                ..Tuning::default()
            };
            Timeline::for_client(&map, Default::default(), tuning, Client::Lazer)
        };

        // osu!lazer's playable beatmap for the fixture above, including the stack offsets.
        let timeline = arrange(42);
        let expected = [
            (221.1050, 188.1363, 2),
            (173.3050, 191.7858, 1),
            (125.5050, 195.4353, 0),
            (374.4670, 304.7801, 0),
            (284.9152, 312.9356, 0),
            (475.5050, 347.5050, 0),
        ];
        assert_eq!(timeline.objects.len(), expected.len());
        for (obj, (x, y, stack)) in timeline.objects.iter().zip(expected) {
            assert_eq!(obj.stack_height, stack);
            assert!(obj.pos.distance_to(Point { x, y }) < 0.02, "{:?}", obj.pos);
        }
        let line = &timeline.objects[2];
        let tail = line.ball_at(line.end_ms).unwrap();
        assert!(
            tail.distance_to(Point {
                x: 475.5050,
                y: 195.4353
            }) < 0.02
        );
        let repeat = &timeline.objects[4];
        assert!(
            repeat
                .ball_at(repeat.end_ms)
                .unwrap()
                .distance_to(repeat.pos)
                < 0.02
        );
        assert_ne!(arrange(43).objects[0].pos, timeline.objects[0].pos);
    }
    #[test]
    fn seeded_draws_match_the_replay_sequence() {
        for (seed, expected) in [
            (0, [1559595546, 1755192844, 1649316166, 1198642031]),
            (676767676, [1059981988, 1586738860, 1364610504, 1393936687]),
        ] {
            let mut rng = Sequence::new(seed);
            assert_eq!(
                expected.map(|_| (rng.unit() * f64::from(i32::MAX)).round() as i32),
                expected
            );
        }
    }
}
