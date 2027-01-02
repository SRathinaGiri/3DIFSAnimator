//! Pieces that fall between mirrors, and planets that travel round suns.
//!
//! Both are equation structures: `morph` is their clock, so they can be played,
//! stopped and wound back like anything else on the timeline.

use crate::equations::Cloud;
use crate::ifs;
use crate::project::{Chance, FoldMode, OrbitPart, Shape};
use glam::{Affine3A, Mat3, Mat3A, Quat, Vec3, vec3};
use std::collections::VecDeque;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::{Arc, Mutex};

/// Repeatable random numbers.
pub(crate) struct Dice(pub u64);

/// Scramble a number so that different numbers always give different results.
pub(crate) fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

impl Dice {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        mix(self.0)
    }
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * ((self.next() >> 40) as f32 / (1u64 << 24) as f32)
    }
    /// A whole number from `lo` to `hi`, both possible.
    pub fn count(&mut self, lo: i32, hi: i32) -> i32 {
        lo + (self.next() % (hi - lo + 1) as u64) as i32
    }
    pub fn chance(&mut self, share: f32) -> bool {
        self.range(0.0, 1.0) < share
    }
    pub fn sign(&mut self) -> f32 {
        if self.chance(0.5) { 1.0 } else { -1.0 }
    }
    pub fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[(self.next() % from.len() as u64) as usize]
    }
    pub fn direction(&mut self) -> Vec3 {
        let (z, a) = (self.range(-1.0, 1.0), self.range(0.0, TAU));
        ((1.0 - z * z).sqrt() * vec3(a.cos(), a.sin(), 0.0)) + Vec3::Z * z
    }
    pub fn turn(&mut self) -> Quat {
        Quat::from_axis_angle(self.direction(), self.range(0.0, PI))
    }
}

// ---- Falling pieces ----

/// The walls round the part of space that the symmetry repeats, as directions
/// pointing in. All of them pass through the centre.
pub fn walls(mode: FoldMode, count: i32) -> Vec<Vec3> {
    let n = count.max(2) as f32;
    let at = |a: f32| vec3(a.cos(), a.sin(), 0.0);
    match mode {
        FoldMode::None => vec![],
        FoldMode::Mirror => vec![Vec3::X],
        FoldMode::PolyFold => vec![Vec3::Y, at(TAU / n - PI / 2.0)],
        FoldMode::Dihedral => vec![Vec3::Y, at(TAU / n - PI / 2.0), Vec3::Z],
        FoldMode::Symmetry => vec![Vec3::X, at(PI - PI / n)],
        FoldMode::Octant => vec![Vec3::X, Vec3::Y, Vec3::Z],
        FoldMode::Tetrahedral => vec![vec3(1.0, -1.0, 0.0), vec3(1.0, 0.0, -1.0), vec3(1.0, 0.0, 1.0), Vec3::Y],
        FoldMode::Octahedral => vec![vec3(1.0, -1.0, 0.0), vec3(1.0, 0.0, -1.0), Vec3::Y, Vec3::Z],
        FoldMode::CubeMirrors | FoldMode::StarMirrors => ifs::mirrors(mode).to_vec(),
    }
    .into_iter()
    .map(Vec3::normalize)
    .collect()
}

/// Half the length of the tube, where the symmetry goes round one axis only.
fn tube(mode: FoldMode) -> Option<f32> {
    match mode {
        FoldMode::PolyFold | FoldMode::Symmetry => Some(0.3),
        FoldMode::Dihedral => Some(0.45),
        _ => None,
    }
}

#[derive(Clone, Copy)]
struct Piece {
    p: Vec3,
    v: Vec3,
    turn: Quat,
    spin: Vec3,
    r: f32,
    /// Light pieces rise, as in a kaleidoscope filled with oil, so that every
    /// pattern has something both near the centre and at the rim.
    weight: f32,
}

const STEP: f32 = 1.0 / 120.0;
/// One turn of the kaleidoscope is 360° of morph and lasts four seconds.
const FRAMES_PER_TURN: f32 = 240.0;
/// Time to come to rest before the first turn.
const SETTLE: usize = 150;
const LONGEST: f32 = 40.0;

/// Everything that happened in the chamber so far, 60 times a second.
struct Tumble {
    pieces: Vec<Piece>,
    walls: Vec<Vec3>,
    tube: Option<f32>,
    /// Which way is down in each turn.
    down: Vec<Vec3>,
    dice: Dice,
    frames: Vec<Vec<(Vec3, Quat)>>,
}

impl Tumble {
    fn new(seed: u32, count: usize, mode: FoldMode, folds: i32) -> Self {
        let mut dice = Dice(mix(seed as u64 ^ 0xFA11));
        let (walls, tube) = (walls(mode, folds), tube(mode));
        let space = tube.map_or(4.0 / 3.0 * PI, |h| TAU * h) / ifs::fold_matrices(mode, folds).len() as f32;
        let sizes: Vec<f32> = (0..count).map(|_| dice.range(0.5, 1.5)).collect();
        // Large enough to touch each other, with room left to fall.
        let total = sizes.iter().map(|r| r.powi(3)).sum::<f32>() * 4.0 / 3.0 * PI;
        let scale = (0.38 * space / total).cbrt().min(0.2);
        // A direction well inside all walls, to start from.
        let mut inside: Vec3 = walls.iter().sum::<Vec3>().normalize_or(Vec3::X);
        for _ in 0..200 {
            if let Some(w) = walls.iter().min_by(|a, b| a.dot(inside).total_cmp(&b.dot(inside))) {
                inside = (inside + *w * 0.02).normalize();
            }
        }
        let pieces = sizes
            .iter()
            .map(|s| {
                let p = inside * dice.range(0.3, 0.9) + dice.direction() * 0.1;
                Piece { p, v: Vec3::ZERO, turn: dice.turn(), spin: dice.direction() * dice.range(0.5, 4.0), r: s * scale, weight: if dice.chance(0.32) { -0.6 } else { 1.0 } }
            })
            .collect();
        let mut made = Self { pieces, walls, tube, down: vec![], dice, frames: vec![] };
        made.next_down();
        for _ in 0..SETTLE {
            made.advance(0.0);
        }
        made.frames.drain(..SETTLE - 1);
        made
    }

    /// Tip the chamber over to a new side, always by a good part of a turn.
    fn next_down(&mut self) {
        let last = self.down.last().copied();
        let tube = self.tube.is_some();
        let next = loop {
            let mut d = self.dice.direction();
            if tube {
                d.z *= 0.35;
            }
            let d = d.normalize_or(Vec3::X);
            if last.is_none_or(|l| (-0.95..0.2).contains(&l.dot(d))) {
                break d;
            }
        };
        self.down.push(next);
    }

    fn advance(&mut self, turns: f32) {
        while self.down.len() < turns as usize + 2 {
            self.next_down();
        }
        let (k, part) = (turns as usize, turns.fract());
        // The turn itself takes the first third; then everything falls and rests.
        let s = (part / 0.34).min(1.0);
        let s = s * s * (3.0 - 2.0 * s);
        let (from, to) = (self.down[k], self.down[k + 1]);
        let down = Quat::IDENTITY.slerp(Quat::from_rotation_arc(from, to), s) * from;
        for _ in 0..2 {
            self.step(down * 2.6);
        }
        self.frames.push(self.pieces.iter().map(|b| (b.p, b.turn)).collect());
    }

    fn step(&mut self, pull: Vec3) {
        let before: Vec<Vec3> = self.pieces.iter().map(|b| b.p).collect();
        let mut touch = vec![Vec3::ZERO; before.len()];
        for b in &mut self.pieces {
            b.v = (b.v + pull * b.weight * STEP) * 0.9985;
            b.p += b.v * STEP;
        }
        for _ in 0..3 {
            for i in 1..self.pieces.len() {
                let (left, right) = self.pieces.split_at_mut(i);
                let a = &mut right[0];
                for (j, b) in left.iter_mut().enumerate() {
                    let (gap, reach) = (a.p - b.p, (a.r + b.r) * 0.86);
                    let far = gap.length_squared();
                    if far < reach * reach {
                        let far = far.sqrt();
                        let n = if far > 1e-6 { gap / far } else { Vec3::Z };
                        let (ma, mb) = (a.r.powi(3), b.r.powi(3));
                        let push = n * (reach - far) / (ma + mb);
                        a.p += push * mb;
                        b.p -= push * ma;
                        touch[i] += n;
                        touch[j] -= n;
                    }
                }
            }
            for (b, touch) in self.pieces.iter_mut().zip(&mut touch) {
                let mut hold = |p: &mut Vec3, n: Vec3, short: f32| {
                    if short > 0.0 {
                        *p += n * short;
                        *touch += n;
                    }
                };
                for w in &self.walls {
                    // Pieces lean into the mirrors, so they join up with their
                    // own reflections into new shapes.
                    let short = b.r * 0.35 - b.p.dot(*w);
                    hold(&mut b.p, *w, short);
                }
                let across = if let Some(h) = self.tube {
                    for end in [Vec3::Z, Vec3::NEG_Z] {
                        let short = b.r * 0.8 - h - b.p.dot(end);
                        hold(&mut b.p, end, short);
                    }
                    b.p.with_z(0.0)
                } else {
                    b.p
                };
                let far = across.length();
                hold(&mut b.p, -across / far.max(1e-6), far + b.r - 1.0);
            }
        }
        for ((b, before), touch) in self.pieces.iter_mut().zip(before).zip(touch) {
            b.v = ((b.p - before) / STEP).clamp_length_max(3.5);
            if touch != Vec3::ZERO {
                // Roll over whatever is underneath.
                let n = touch.normalize_or_zero();
                let roll = n.cross(b.v) / b.r;
                b.spin = b.spin.lerp(roll.clamp_length_max(9.0), 0.12);
                b.v *= 0.985;
            }
            b.turn = (Quat::from_scaled_axis(b.spin * STEP) * b.turn).normalize();
        }
    }

    fn at(&mut self, turns: f32) -> Vec<(Vec3, Quat, f32)> {
        let t = turns.abs().min(LONGEST) * FRAMES_PER_TURN;
        let (i, part) = (t as usize, t.fract());
        while self.frames.len() < i + 2 {
            let now = self.frames.len() as f32 / FRAMES_PER_TURN;
            self.advance(now);
        }
        let (a, b) = (&self.frames[i], &self.frames[i + 1]);
        a.iter().zip(b).zip(&self.pieces).map(|((a, b), piece)| (a.0.lerp(b.0, part), a.1.lerp(b.1, part), piece.r)).collect()
    }
}

/// How many pieces fall together.
pub fn pieces(depth: i32) -> usize {
    depth.clamp(1, 12) as usize * 8
}

/// The pieces of one share, at one moment.
pub fn falling(shape: &Shape, depth: i32, morph: f32) -> Cloud {
    type Key = (u32, i32, FoldMode, i32);
    type Runs = VecDeque<(Key, Arc<Mutex<Tumble>>)>;
    static RUNS: Mutex<Runs> = Mutex::new(VecDeque::new());
    let c = &shape.chance;
    let folds = if shape.fold_mode.uses_count() { shape.fold_count } else { 0 };
    let key = (c.seed, depth, shape.fold_mode, folds);
    let found = RUNS.lock().unwrap().iter().find(|r| r.0 == key).map(|r| r.1.clone());
    let run = found.unwrap_or_else(|| {
        let made = Arc::new(Mutex::new(Tumble::new(c.seed, pieces(depth), shape.fold_mode, folds)));
        let mut runs = RUNS.lock().unwrap();
        if runs.len() >= 16 {
            runs.pop_front();
        }
        runs.push_back((key, made.clone()));
        made
    });
    let all = run.lock().unwrap().at(morph / 360.0);
    let shares = c.shares.max(1) as usize;
    all.into_iter()
        .enumerate()
        .filter(|(i, _)| i % shares == c.share as usize % shares)
        .map(|(i, (p, turn, r))| {
            let tag = (i as f32 * 0.618_034).fract();
            (Affine3A::from_scale_rotation_translation(Vec3::splat(r * c.size), turn, p), tag)
        })
        .collect()
}

// ---- Orbits ----

/// An ellipse with its focus at the centre, travelled as Kepler described:
/// fast when close, slow when far away.
#[derive(Clone, Copy)]
struct Orbit {
    /// Half the length, and the two directions of the ellipse.
    a: f32,
    e: f32,
    along: Vec3,
    across: Vec3,
    /// Rounds in 360° of morph. Whole numbers, so every path closes.
    rounds: i32,
    start: f32,
}

impl Orbit {
    fn at(&self, turns: f32) -> Vec3 {
        let mean = ((self.rounds as f32 * turns).rem_euclid(1.0) + self.start) * TAU;
        let mut x = mean + self.e * mean.sin();
        for _ in 0..5 {
            x -= (x - self.e * x.sin() - mean) / (1.0 - self.e * x.cos());
        }
        self.along * (self.a * (x.cos() - self.e)) + self.across * (self.a * (1.0 - self.e * self.e).sqrt() * x.sin())
    }
    fn farthest(&self) -> f32 {
        self.a * (1.0 + self.e)
    }
}

struct Moon {
    orbit: Orbit,
    r: f32,
}

struct Planet {
    orbit: Orbit,
    r: f32,
    moons: Vec<Moon>,
    ring: Option<Quat>,
}

struct System {
    suns: Vec<Moon>,
    planets: Vec<Planet>,
}

/// An orbit in a plane that leans so far, towards `node`.
fn orbit(d: &mut Dice, a: f32, e: f32, (node, lean): (f32, f32), rounds: i32) -> Orbit {
    let turn = d.range(0.0, TAU);
    let q = Quat::from_rotation_z(node) * Quat::from_rotation_x(lean) * Quat::from_rotation_z(turn);
    Orbit { a, e, along: q * Vec3::X, across: q * Vec3::Y, rounds, start: d.range(0.0, 1.0) }
}

/// The same number always gives the same planets. All of it fits a ball of radius 1.
fn system(seed: u32, planets: usize) -> System {
    let d = &mut Dice(mix(seed as u64 ^ 0x0AB1_7000));
    let count = d.pick(&[1, 1, 1, 1, 2, 3]);
    let sun = d.range(0.075, 0.12) / (count as f32).cbrt();
    let apart = if count == 1 { 0.0 } else { sun * d.range(1.25, 1.7) };
    let (plane, rounds) = ((d.range(0.0, TAU), d.range(-0.3, 0.3)), d.0 as i32 % 4 + 3);
    let pair = orbit(d, apart, 0.0, plane, rounds);
    let suns: Vec<Moon> = (0..count).map(|i| Moon { orbit: Orbit { start: i as f32 / count as f32, ..pair }, r: sun }).collect();
    // Every planet has a plane of its own. Steps of the golden angle keep
    // neighbours from leaning the same way.
    let (first_node, steep) = (d.range(0.0, TAU), d.pick(&[0.9f32, 1.2, FRAC_PI_2]));
    let stretch = d.pick(&[0.12f32, 0.35, 0.6]);
    let (first, fastest) = (0.24f32, d.range(5.0, 13.0));
    let mut out: Vec<Planet> = (0..planets)
        .map(|i| {
            let far = (i as f32 + d.range(-0.2, 0.2)).max(0.0) / (planets.max(2) - 1) as f32;
            let a = first * (1.0 / first).powf(far);
            let e = d.range(0.0, stretch).min(1.0 - 0.17 / a);
            let pace = (fastest * (first / a).powf(1.2) * d.range(0.7, 1.4)).round().max(1.0) as i32;
            let rounds = if d.chance(0.18) { -pace } else { pace };
            let r = d.range(0.018, 0.047) * (0.7 + 0.5 * far);
            let mut moons: Vec<Moon> = vec![];
            for _ in 0..d.pick(&[0, 1, 1, 2, 3]) {
                let near = moons.last().map_or(r * 1.5, |m| m.orbit.a * 1.25 + m.r);
                let a = near + d.range(0.012, 0.05) * (0.6 + far);
                let e = d.range(0.0, 0.25);
                let rounds = pace * d.count(3, 9) + d.count(0, 4);
                let way = if d.chance(0.3) { -1 } else { 1 };
                let plane = (d.range(0.0, TAU), d.range(0.4, FRAC_PI_2));
                moons.push(Moon { orbit: orbit(d, a, e, plane, rounds * way), r: r * d.range(0.22, 0.42) });
            }
            let ring = d.chance(0.28).then(|| Quat::from_rotation_z(d.range(0.0, TAU)) * Quat::from_rotation_x(d.range(0.1, 0.8)));
            let plane = (first_node + i as f32 * 2.399_963, d.range(0.3, steep));
            Planet { orbit: orbit(d, a, e, plane, rounds), r, moons, ring }
        })
        .collect();
    if !out.is_empty() && out.iter().all(|p| p.moons.is_empty()) {
        let p = out.last_mut().expect("not empty");
        p.moons.push(Moon { orbit: orbit(d, p.r * 2.6, 0.1, (0.0, 0.9), 11), r: p.r * 0.35 });
    }
    let reach = out.iter().map(|p| p.orbit.farthest() + p.moons.iter().map(|m| m.orbit.farthest() + m.r).fold(p.r * 2.2, f32::max)).fold(0.3, f32::max);
    let k = 1.0 / reach;
    for p in &mut out {
        p.orbit.a *= k;
        for m in &mut p.moons {
            m.orbit.a *= k;
        }
    }
    System { suns, planets: out }
}

/// A thin stick from one point to another.
pub(crate) fn stick(a: Vec3, b: Vec3, wide: f32, overlap: f32) -> Affine3A {
    let d = b - a;
    let long = d.length().max(1e-6);
    let x = d / long;
    let y = x.any_orthonormal_vector();
    Affine3A { matrix3: Mat3A::from(Mat3::from_cols(x * (long * 0.5 * overlap), y * wide, x.cross(y) * wide)), translation: ((a + b) * 0.5).into() }
}

/// Follow a body over the stretch of time its trail covers.
fn trail(out: &mut Cloud, c: &Chance, now: f32, steps: usize, tag: f32, wide: f32, at: impl Fn(f32) -> Vec3) {
    let (from, long) = window(c, now);
    // Points stay where they are while the trail moves on.
    let d = 1.0 / steps.clamp(24, 2400) as f32;
    let (lo, hi) = ((from / d).ceil() as i64, (now / d).floor() as i64);
    let times = std::iter::once(from).chain((lo..=hi).map(|k| k as f32 * d)).chain([now]);
    let mut last: Option<(f32, Vec3)> = None;
    for t in times {
        let p = at(t);
        if let Some((s, q)) = last
            && t - s > d * 1e-3
        {
            let left = if c.fades { 1.0 - (now - s) / long.max(1e-6) } else { 1.0 };
            out.push((stick(q, p, wide * left.max(0.02).sqrt(), 1.12), tag));
        }
        last = Some((t, p));
    }
}

/// Where trails begin, and how long they are, in rounds of the clock.
fn window(c: &Chance, now: f32) -> (f32, f32) {
    let long = c.trail / 360.0;
    // A fading trail was always there; a drawn one starts with the animation.
    (if c.fades { now - long } else { (now - long).max(now.min(0.0)) }, long)
}

pub fn orbits(shape: &Shape, depth: i32, morph: f32) -> Cloud {
    let c = &shape.chance;
    let s = system(c.seed, depth.clamp(1, 12) as usize);
    let now = morph / 360.0;
    let planets = s.planets.len();
    let ball = |p: Vec3, r: f32| Affine3A::from_scale_rotation_translation(Vec3::splat(r * c.size), Quat::IDENTITY, p);
    let tag = |i: usize| i as f32 / (planets.max(2) - 1) as f32;
    let moon_tag = |i: usize, j: usize| (tag(i) + 0.31 * (j + 1) as f32).fract();
    let mut out: Cloud = vec![];
    match c.part {
        OrbitPart::Suns => out.extend(s.suns.iter().enumerate().map(|(i, m)| (ball(m.orbit.at(now), m.r), i as f32 / 2.0))),
        OrbitPart::Planets => out.extend(s.planets.iter().enumerate().map(|(i, p)| (ball(p.orbit.at(now), p.r), tag(i)))),
        OrbitPart::Moons => {
            for (i, p) in s.planets.iter().enumerate() {
                out.extend(p.moons.iter().enumerate().map(|(j, m)| (ball(p.orbit.at(now) + m.orbit.at(now), m.r), moon_tag(i, j))));
            }
        }
        OrbitPart::Rings => {
            for (i, p) in s.planets.iter().enumerate() {
                out.extend(p.ring.map(|q| (Affine3A::from_scale_rotation_translation(Vec3::splat(p.r * 2.1 * c.size), q, p.orbit.at(now)), tag(i))));
            }
        }
        OrbitPart::Paths => {
            for (i, p) in s.planets.iter().enumerate() {
                trail(&mut out, c, now, p.orbit.rounds.unsigned_abs() as usize * 72, tag(i), 0.0032 * c.size, |t| p.orbit.at(t));
            }
        }
        OrbitPart::MoonPaths => {
            for (i, p) in s.planets.iter().enumerate() {
                for (j, m) in p.moons.iter().enumerate() {
                    let steps = m.orbit.rounds.unsigned_abs() as usize * 40 + p.orbit.rounds.unsigned_abs() as usize * 30;
                    trail(&mut out, c, now, steps, moon_tag(i, j), 0.0017 * c.size, |t| p.orbit.at(t) + m.orbit.at(t));
                }
            }
        }
        OrbitPart::Strings => {
            // Lines between two neighbours, drawn again and again as they travel.
            const LINES: f32 = 300.0;
            let (from, long) = window(c, now);
            let first = c.seed as usize % planets.max(2).saturating_sub(1).max(1);
            if let (Some(a), Some(b)) = (s.planets.get(first), s.planets.get(first + 1)) {
                for k in (from * LINES).ceil() as i64..=(now * LINES).floor() as i64 {
                    let t = k as f32 / LINES;
                    let left = if c.fades { 1.0 - (now - t) / long.max(1e-6) } else { 1.0 };
                    let tag = (k.rem_euclid(LINES as i64) as f32 / LINES * 2.0 - 1.0).abs();
                    out.push((stick(a.orbit.at(t), b.orbit.at(t), 0.0014 * c.size * left.max(0.02).sqrt(), 1.0), tag));
                }
                out.push((stick(a.orbit.at(now), b.orbit.at(now), 0.002 * c.size, 1.0), (now.rem_euclid(1.0) * 2.0 - 1.0).abs()));
            }
        }
        OrbitPart::Stars => {
            let d = &mut Dice(mix(c.seed as u64 ^ 0x57A5));
            out.extend((0..420).map(|_| {
                let far = d.range(5.5, 9.0);
                let size = d.range(0.2, 1.0).powi(3) * 0.019 + 0.004;
                (ball(d.direction() * far, size), d.range(0.0, 1.0))
            }));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::StructureKind;

    fn shape(mode: FoldMode, seed: u32) -> Shape {
        Shape { structure: StructureKind::Falling, fold_mode: mode, fold_count: 6, chance: Chance { seed, ..Chance::default() }, ..Shape::default() }
    }

    #[test]
    fn walls_enclose_exactly_what_the_symmetry_repeats() {
        let d = &mut Dice(5);
        for &mode in FoldMode::ALL {
            for count in [2, 3, 6, 11] {
                let (walls, folds) = (walls(mode, count), ifs::fold_matrices(mode, count));
                for _ in 0..200 {
                    let p = d.direction();
                    let images = folds.iter().filter(|f| walls.iter().all(|w| w.dot(Vec3::from(**f * glam::Vec3A::from(p))) > 0.0)).count();
                    assert_eq!(images, 1, "{mode:?} {count}");
                }
            }
        }
    }

    #[test]
    fn pieces_fall_rest_and_can_be_wound_back() {
        for mode in [FoldMode::Symmetry, FoldMode::StarMirrors, FoldMode::None] {
            let s = shape(mode, 7);
            let at = |m: f32| falling(&s, 4, m);
            let moved = |a: &Cloud, b: &Cloud| a.iter().zip(b).map(|(a, b)| a.0.translation.distance(b.0.translation)).sum::<f32>() / a.len() as f32;
            let start = at(0.0);
            let turned = at(720.0);
            assert_eq!(start.len(), 32);
            assert!(moved(&start, &turned) > 0.05, "{mode:?} did not fall");
            // The end of a turn is calm.
            assert!(moved(&at(700.0), &at(704.0)) < 0.01, "{mode:?} {}", moved(&at(700.0), &at(704.0)));
            assert!(moved(&start, &at(0.0)) == 0.0);
            let walls = walls(mode, 6);
            for m in (0..12).map(|i| i as f32 * 90.0) {
                for (a, _) in at(m) {
                    let p = Vec3::from(a.translation);
                    assert!(p.is_finite() && p.length() < 1.06, "{mode:?} {p}");
                    assert!(walls.iter().all(|w| w.dot(p) > -0.02), "{mode:?} {p}");
                }
            }
        }
    }

    #[test]
    fn shares_split_the_same_pieces() {
        let mut s = shape(FoldMode::Symmetry, 3);
        let whole = falling(&s, 3, 100.0);
        s.chance.shares = 5;
        let parts: usize = (0..5).map(|i| { s.chance.share = i; falling(&s, 3, 100.0) }).inspect(|p| assert!(p.iter().all(|a| whole.contains(a)))).map(|p| p.len()).sum();
        assert_eq!(parts, whole.len());
    }

    #[test]
    fn planets_and_moons_have_planes_of_their_own() {
        let plane = |o: &Orbit| o.along.cross(o.across);
        for seed in 0..60 {
            let s = system(seed, 7);
            for (i, p) in s.planets.iter().enumerate() {
                for q in &s.planets[..i] {
                    assert!(plane(&p.orbit).angle_between(plane(&q.orbit)) > 0.02, "{seed}");
                }
                assert!(plane(&p.orbit).angle_between(Vec3::Z) > 0.25 && p.moons.iter().all(|m| plane(&m.orbit).angle_between(Vec3::Z) > 0.35), "{seed}");
            }
            let widest = s.planets.iter().flat_map(|p| s.planets.iter().map(|q| plane(&p.orbit).angle_between(plane(&q.orbit)))).fold(0.0, f32::max);
            assert!(widest > 0.8, "{seed}: {widest}");
        }
    }

    #[test]
    fn planets_stay_near_and_every_path_closes() {
        for seed in 0..60 {
            let s = system(seed, 1 + seed as usize % 12);
            for p in &s.planets {
                for t in (0..200).map(|i| i as f32 / 200.0) {
                    let at = p.orbit.at(t);
                    assert!(at.length() < 1.001 && at.length() > 0.03, "{seed}: {at}");
                    for m in &p.moons {
                        assert!((at + m.orbit.at(t)).length() < 1.001);
                    }
                }
                assert!(p.orbit.at(0.0).distance(p.orbit.at(1.0)) < 1e-3);
                // Kepler: the sweep past the sun is the fastest.
                assert!((0.0..0.9).contains(&p.orbit.e));
            }
        }
    }

    #[test]
    fn trails_grow_or_follow() {
        let mut s = Shape { structure: StructureKind::Orbits, chance: Chance { part: OrbitPart::Paths, trail: 360.0, ..Chance::default() }, ..Shape::default() };
        s.chance.fades = false;
        let count = |s: &Shape, m: f32| orbits(s, 6, m).len();
        assert_eq!(count(&s, 0.0), 0);
        assert!(count(&s, 90.0) * 2 < count(&s, 270.0));
        s.chance.fades = true;
        s.chance.trail = 40.0;
        assert!(count(&s, 0.0) > 20);
        assert!(count(&s, 0.0).abs_diff(count(&s, 200.0)) < 20);
    }
}
