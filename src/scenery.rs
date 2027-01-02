//! Worlds that grow, turn or swim: rangoli, kolam, snow crystals, fireworks, trees,
//! galaxies, clockwork, cities, castles, butterflies, reefs, jellyfish, caves.
//!
//! Each is a handful of layers, one for every kind of piece, in a ball of
//! radius 1. `morph` is the clock: 360° is the whole story. Worlds that go on
//! for ever are then back where they began; the others stay as they are.

use crate::equations::Cloud;
use crate::flower::{Colours, Tint};
use crate::motion::{Dice, mix};
use crate::project::*;
use crate::worlds::{REACH, World, alone, distance, paints, run, stage};
use glam::{Affine3A, Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::{Arc, Mutex};

/// The pieces of every layer at one moment.
struct Layers(Vec<Cloud>);

impl Layers {
    fn put(&mut self, layer: usize, at: Affine3A, tag: f32) {
        // Nothing is drawn of what has not come yet.
        if at.matrix3.x_axis.length_squared().max(at.matrix3.z_axis.length_squared()) > 1e-7 {
            self.0[layer].push((at, tag.clamp(0.0, 1.0)));
        }
    }
}

/// A piece by its place, turn and half its size.
fn piece(at: Vec3, turn: Quat, size: Vec3) -> Affine3A {
    Affine3A::from_scale_rotation_translation(size, turn, at)
}

fn ball(at: Vec3, r: f32) -> Affine3A {
    piece(at, Quat::IDENTITY, Vec3::splat(r))
}

/// Something that stands along Z, laid from one point to another.
fn rod(a: Vec3, b: Vec3, wide: f32) -> Affine3A {
    let d = b - a;
    piece((a + b) * 0.5, Quat::from_rotation_arc(Vec3::Z, d.normalize_or(Vec3::Z)), vec3(wide, wide, d.length() * 0.5))
}

/// A petal, leaf or wing that grows from `foot` along `way`, its face to `up`.
fn blade(foot: Vec3, way: Vec3, up: Vec3, long: f32, wide: f32) -> Affine3A {
    let x = way.normalize_or(Vec3::X);
    let y = up.cross(x).normalize_or(x.any_orthonormal_vector());
    let m = glam::Mat3::from_cols(x * long * 0.5, y * wide * 0.5, x.cross(y) * long * 0.5);
    Affine3A { matrix3: m.into(), translation: (foot + x * long * 0.5).into() }
}

/// From 0 to 1, beginning at `from` and taking `over`.
fn ease(t: f32, from: f32, over: f32) -> f32 {
    let x = ((t - from) / over).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// The same, going a little too far before it settles.
fn pop(t: f32, from: f32, over: f32) -> f32 {
    let x = ((t - from) / over).clamp(0.0, 1.0) - 1.0;
    (1.0 + 2.4 * x * x * x + 1.4 * x * x).max(0.0)
}

fn round(a: f32) -> Vec3 {
    vec3(a.cos(), a.sin(), 0.0)
}

/// Points spread evenly over a ball.
fn all_around(i: usize, count: usize) -> Vec3 {
    let z = 1.0 - (2 * i + 1) as f32 / count as f32;
    round(i as f32 * 2.399_963) * (1.0 - z * z).sqrt() + Vec3::Z * z
}

pub fn cloud(shape: &Shape, depth: i32, morph: f32) -> Cloud {
    type Key = (World, u32, i32, u32);
    static LAST: Mutex<Vec<(Key, Arc<Layers>)>> = Mutex::new(vec![]);
    let c = &shape.chance;
    let key = (c.world, c.seed, depth, morph.to_bits());
    let lock = || LAST.lock().unwrap_or_else(|e| e.into_inner());
    // All layers of a world are asked for one after the other.
    let found = lock().iter().find(|k| k.0 == key).map(|k| k.1.clone());
    let all = found.unwrap_or_else(|| {
        let made = Arc::new(moment(c.world, c.seed, depth, morph / 360.0));
        let mut last = lock();
        if last.len() >= 12 {
            last.remove(0);
        }
        last.push((key, made.clone()));
        made
    });
    let mut out = all.0.get(c.share as usize).cloned().unwrap_or_default();
    if c.size != 1.0 {
        out.iter_mut().for_each(|(a, _)| a.matrix3 *= c.size);
    }
    out
}

const LAYERS: usize = 10;

fn moment(world: World, seed: u32, depth: i32, t: f32) -> Layers {
    let d = &mut Dice(mix(seed as u64 ^ (world as u64) << 40 ^ 0x5CE4E));
    let mut out = Layers(vec![vec![]; LAYERS]);
    let o = &mut out;
    match world {
        World::Flower | World::Kaleidoscope | World::Planets => {}
        World::Rangoli => rangoli(o, d, t),
        World::Snow => snow(o, d, t),
        World::Fireworks => fireworks(o, d, depth, t),
        World::Tree => tree(o, d, t),
        World::Galaxy => galaxy(o, d, depth, t),
        World::Clockwork => clockwork(o, d, t),
        World::City => city(o, d, t),
        World::Castle => castle(o, d, t),
        World::Butterflies => butterflies(o, d, t),
        World::Reef => reef(o, d, t),
        World::Jellyfish => jellyfish(o, d, t),
        World::Cave => cave(o, d, t),
        World::Kolam => kolam(o, d, t),
    }
    out
}

// ---- Rangoli ----

/// Powder lines, petals and beads, ring after ring from the centre, then lamps.
/// Every ring is a step lower than the one inside, so it has depth from the side.
fn rangoli(o: &mut Layers, d: &mut Dice, t: f32) {
    let n = d.pick(&[6, 8, 8, 10, 12, 16]);
    let rings = d.count(5, 7);
    let (first, last) = (0.13, 0.9);
    let drawn = 0.84 / rings as f32;
    o.put(6, piece(vec3(0.0, 0.0, -0.03), Quat::IDENTITY, vec3(1.0, 1.0, 0.02)), 0.0);
    let step = |i: i32| 0.03 * (rings - i) as f32;
    o.put(1, ball(Vec3::Z * (step(0) + 0.03), 0.045 * pop(t, 0.0, 0.04)), 0.0);
    let mut before = 9;
    for i in 0..rings {
        let share = |i: i32| first + (last - first) * (i as f32 / rings as f32).powf(0.85);
        let (a, b) = (share(i), share(i + 1));
        let (mid, half) = ((a + b) * 0.5, (b - a) * 0.5);
        let from = i as f32 * drawn;
        let tag = d.pick(&[0.0, 0.5, 1.0]);
        let high = Vec3::Z * step(i);
        // Coloured powder first.
        let wide = a + (b - a) * ease(t, from - drawn * 0.1, drawn * 0.7);
        if t > from {
            o.put(8, piece(high * 0.5, Quat::IDENTITY, vec3(wide, wide, high.z * 0.5)), d.pick(&[0.0, 0.25, 0.5, 0.75, 1.0]));
        } else {
            d.next();
        }
        // The centre is a lotus; after that no two rings in a row are alike.
        let kind = if i == 0 {
            0
        } else {
            loop {
                let k = d.pick(&[0, 1, 2, 3, 4, 5, 6, 0]);
                if k != before {
                    break k;
                }
            }
        };
        before = kind;
        let many = if i < 2 { n } else { n * d.pick(&[1, 2, 2]) };
        let shift = d.pick(&[0.0, 0.5]);
        // A line drawn by one hand in every sector at once.
        let line = |o: &mut Layers, wide: f32, path: &dyn Fn(f32) -> (f32, f32)| {
            let steps = (many * 16) as usize;
            let point = |k: usize| {
                let (angle, r) = path(k as f32 / steps as f32);
                round(angle * TAU) * r + high + Vec3::Z * 0.006
            };
            let each = steps / n as usize;
            for k in 0..steps {
                let done = ease(t, from + drawn * 0.9 * (k % each) as f32 / each as f32, drawn * 0.1);
                if done > 0.0 {
                    o.put(0, rod(point(k), point(k).lerp(point(k + 1), 1.15), wide * done), tag);
                }
            }
        };
        match kind {
            // Petals, and smaller ones on top of them.
            0 | 6 => {
                let bright = d.pick(&[2, 3]);
                for k in 0..many {
                    let angle = (k as f32 + shift) / many as f32;
                    let p = pop(t, from + drawn * 0.7 * (angle * n as f32).fract(), drawn * 0.35);
                    let way = round(angle * TAU);
                    let wide = (TAU * mid / many as f32 * 1.15).min((b - a) * 0.9);
                    // They stand up, the lotus in the middle most of all.
                    let lift = Vec3::Z * if i == 0 { 0.75 } else { 0.4 };
                    let foot = way * a + high + Vec3::Z * 0.008;
                    o.put(bright, blade(foot, way + lift, Vec3::Z, (b - a) * 1.05 * p, wide * p), tag);
                    o.put(5 - bright, blade(foot, way + lift * 2.2, Vec3::Z, (b - a) * 0.75 * p, wide * 0.6 * p), 1.0 - tag);
                }
            }
            1 => line(o, 0.011, &|u| (u, a + (b - a) * (PI * u * many as f32).sin().abs())),
            2 => {
                for side in [0.0, PI] {
                    line(o, 0.01, &|u| (u, mid + half * 0.9 * (TAU * u * many as f32 * 0.5 + side).sin()));
                }
                for k in 0..many {
                    let p = pop(t, from + drawn * 0.8, drawn * 0.3);
                    o.put(1, ball(round((k as f32 + 0.5) / many as f32 * TAU) * mid + high + Vec3::Z * 0.014, 0.024 * p), tag);
                }
            }
            // Loops round every dot, as in a kolam.
            3 => {
                let wide = 1.35 / many as f32;
                line(o, 0.01, &|u| (u + wide * 0.5 * (TAU * u * many as f32).sin(), mid - half * 0.85 * (TAU * u * many as f32).cos()));
                for k in 0..many {
                    let p = pop(t, from + drawn * 0.5, drawn * 0.3);
                    o.put(1, ball(round(k as f32 / many as f32 * TAU) * (mid - half * 0.3) + high + Vec3::Z * 0.012, 0.018 * p), 1.0 - tag);
                }
            }
            4 => {
                for k in 0..many * 2 {
                    let angle = k as f32 / (many * 2) as f32;
                    let p = pop(t, from + drawn * 0.8 * (angle * n as f32).fract(), drawn * 0.25);
                    let r = if k % 2 == 0 { half * 0.42 } else { half * 0.24 };
                    let r = r.min(0.04);
                    o.put(1, ball(round(angle * TAU) * mid + high + Vec3::Z * r * 0.6, r * p), if k % 2 == 0 { tag } else { 1.0 - tag });
                }
            }
            _ => {
                let tooth = |u: f32| 1.0 - ((u * many as f32).fract() * 2.0 - 1.0).abs();
                line(o, 0.01, &|u| (u, a + (b - a) * tooth(u)));
                line(o, 0.008, &|u| (u, b - (b - a) * tooth(u)));
            }
        }
        // A thin ring between two patterns.
        line(o, 0.0085, &|u| (u, b));
    }
    let lamps = if n < 10 { n * 2 } else { n };
    for k in 0..lamps {
        let p = pop(t, 0.84 + 0.1 * k as f32 / lamps as f32, 0.05);
        let at = round((k as f32 + 0.5) / lamps as f32 * TAU) * 0.95;
        o.put(4, piece(at + Vec3::Z * 0.012, Quat::IDENTITY, vec3(0.036, 0.036, 0.02) * p), 0.5);
        let flicker = 1.0 + 0.16 * (t * 420.0 + k as f32 * 2.4).sin() + 0.1 * (t * 970.0 + k as f32).sin();
        let lit = ease(t, 0.9 + 0.08 * k as f32 / lamps as f32, 0.02);
        o.put(7, piece(at + Vec3::Z * (0.03 + 0.03 * flicker), Quat::IDENTITY, vec3(0.013, 0.013, 0.034 * flicker) * lit), 0.5);
    }
}

// ---- Snow crystal ----

/// Six arms, one a little after the other, with the same twigs on both sides.
fn snow(o: &mut Layers, d: &mut Dice, t: f32) {
    // Drawn flat, then stood upright.
    let stand = Quat::from_rotation_x(FRAC_PI_2);
    let wide = d.range(0.016, 0.026);
    struct Twig {
        at: f32,
        long: f32,
        twigs: Vec<(f32, f32)>,
        end: bool,
    }
    let (full, fern) = (d.range(0.35, 0.75), d.range(0.3, 0.48));
    let count = d.count(4, 10);
    let twigs: Vec<Twig> = (0..count)
        .map(|i| {
            let at = 0.18 + 0.74 * (i as f32 + d.range(0.1, 0.7)) / count as f32;
            // Longest near the middle, and never into the next arm.
            let long = (fern * (PI * (at * 0.9 + 0.08)).sin().max(0.1).powf(full) * d.range(0.6, 1.0)).min(at * 0.9);
            let twigs = if long > 0.2 && d.chance(0.7) { (1..=d.count(1, 3)).map(|k| (k as f32 * 0.25 + 0.08, long * d.range(0.2, 0.34))).collect() } else { vec![] };
            Twig { at, long, twigs, end: d.chance(0.45) }
        })
        .collect();
    let (heart, tip, plates) = (d.range(0.08, 0.2), d.pick(&[0.0, 0.045, 0.07]), d.chance(0.6));
    let hex = |at: Vec3, turn: f32, r: f32, thick: f32| piece(stand * at, stand * Quat::from_rotation_z(turn), vec3(r, r, thick));
    let needle = |a: Vec3, b: Vec3, w: f32| {
        let m = rod(stand * a, stand * b, w);
        Affine3A { matrix3: m.matrix3, ..m }
    };
    o.put(2, hex(Vec3::ZERO, 0.0, heart * pop(t, 0.0, 0.1), wide * 1.5), 0.0);
    o.put(2, hex(Vec3::ZERO, FRAC_PI_2, heart * 0.6 * pop(t, 0.05, 0.1), wide * 2.1), 1.0);
    for arm in 0..6 {
        let begin = 0.05 + arm as f32 * 0.085;
        let along = round(arm as f32 * PI / 3.0);
        let grown = ease(t, begin, 0.4);
        let front = heart * 0.5 + (0.93 - heart * 0.5) * grown;
        if grown <= 0.0 {
            continue;
        }
        // Thinner towards the tip.
        let parts = 8;
        for k in 0..parts {
            let (a, b) = (k as f32 / parts as f32, (k + 1) as f32 / parts as f32);
            if a < front {
                o.put(0, needle(along * a, along * (b.min(front) + 0.008), wide * (1.15 - 0.55 * a)), a);
            }
        }
        o.put(3, piece(stand * along * front, stand * Quat::from_rotation_z(arm as f32 * PI / 3.0), vec3(0.04, 0.02, 0.018)), 1.0);
        for w in &twigs {
            // A twig sets out when the arm has passed by.
            let late = begin + 0.4 * w.at;
            let g = ease(t, late, 0.28);
            if g <= 0.0 {
                continue;
            }
            for side in [1.0f32, -1.0] {
                let turn = (arm as f32 + side) * PI / 3.0;
                let (from, way) = (along * w.at, round(turn));
                let end = from + way * w.long * g;
                o.put(1, needle(from, end, wide * 0.62), w.at);
                if w.end {
                    o.put(2, hex(end, turn, 0.028 * g, wide * 0.7), 0.5);
                } else {
                    o.put(3, piece(stand * end, stand * Quat::from_rotation_z(turn), vec3(0.03, 0.012, 0.012) * g), 0.6);
                }
                for (at, long) in &w.twigs {
                    let g = ease(t, late + 0.28 * at, 0.16);
                    for s in [1.0f32, -1.0] {
                        let from = from + way * w.long * *at;
                        o.put(1, needle(from, from + round(turn + s * PI / 3.0) * *long * g, wide * 0.4 * g.min(1.0)), (w.at + 0.3).min(1.0));
                    }
                }
            }
        }
        let crown = ease(t, begin + 0.36, 0.15);
        if plates {
            o.put(2, hex(along * 0.42, arm as f32 * PI / 3.0, 0.05 * ease(t, begin + 0.16, 0.14), wide * 1.1), 0.5);
        }
        o.put(2, hex(along * 0.93, 0.0, tip * crown, wide * 0.9), 0.7);
    }
    // Little ones drift by.
    for i in 0..46 {
        let side = Vec2::from_angle(d.range(0.0, TAU)) * d.range(0.0, 1.0).sqrt();
        let (x, y, start) = (side.x, side.y, d.range(0.0, 1.0));
        let (speed, r, phase) = (d.count(1, 2) as f32, d.range(0.008, 0.02), d.range(0.0, TAU));
        let z = 1.0 - 2.0 * (start + speed * t).rem_euclid(1.0);
        let near = (1.0 - z * z).max(0.0).sqrt();
        let at = vec3(x * near + 0.04 * (TAU * t * 2.0 + phase).sin(), y * near, z);
        let turn = Quat::from_rotation_y(phase + TAU * t * speed) * Quat::from_rotation_z(i as f32);
        for k in 0..3 {
            o.put(4, piece(at, turn * Quat::from_rotation_y(k as f32 * PI / 3.0), vec3(r, r * 0.16, r * 0.16) * near.min(0.3) * 3.3), 0.5);
        }
    }
}

// ---- Fireworks ----

/// Rockets climb and burst into balls, rings, palms, willows, hearts and stars.
fn fireworks(o: &mut Layers, d: &mut Dice, depth: i32, t: f32) {
    const SHELLS: usize = 17;
    let rise = 0.085;
    let much = depth.clamp(1, 12) as f32 / 6.0;
    for i in 0..SHELLS {
        let start = (i as f32 + d.range(-0.3, 0.3)) / SHELLS as f32;
        let ground = vec3(d.range(-0.25, 0.25), d.range(-0.15, 0.15), -0.98);
        let top = vec3(d.range(-0.5, 0.5), d.range(-0.3, 0.3), d.range(0.0, 0.42));
        let (kind, size, lasts) = (d.count(0, 6), d.range(0.42, 0.64), d.range(0.24, 0.34));
        let tilt = Quat::from_rotation_z(d.range(-0.7, 0.7)) * Quat::from_rotation_x(d.range(-0.5, 0.5) + if kind == 1 { 1.1 } else { 0.0 });
        let (seed, second) = (d.next(), d.chance(0.5));
        let now = (t - start).rem_euclid(1.0);
        let path = |x: f32| ground.lerp(top, 1.0 - (1.0 - x) * (1.0 - x));
        if now < rise {
            let x = now / rise;
            for k in 0..14 {
                let back = (x - k as f32 * 0.022).max(0.0);
                let left = 1.0 - k as f32 / 14.0;
                o.put(4, rod(path(back), path((back - 0.03).max(0.0)) - Vec3::Z * 0.002, 0.007 * left), 1.0 - left);
            }
            continue;
        }
        let age = (now - rise) / lasts;
        if age >= 1.0 {
            continue;
        }
        o.put(5, ball(top, 0.05 * (1.0 - age * 9.0).max(0.0)), 0.0);
        let layer = i % 4;
        let c = &mut Dice(seed);
        let (many, fall, trail, wide) = match kind {
            2 => (22.0, 0.34, 0.26, 0.018),
            3 => (90.0, 0.55, 0.36, 0.0085),
            4 | 5 => (100.0, 0.12, 0.06, 0.013),
            _ => (210.0, 0.2, 0.15, 0.0095),
        };
        let many = (many * if kind == 2 { 1.0 } else { much }) as usize;
        for k in 0..many.max(8) {
            let u = k as f32 / many as f32;
            let way = match kind {
                // A ring, now and then with a ball inside.
                1 => if second && k % 3 == 0 { c.direction() * 0.45 } else { round(u * TAU) * c.range(0.95, 1.0) },
                4 => {
                    let a = u * TAU;
                    let y = 13.0 * a.cos() - 5.0 * (2.0 * a).cos() - 2.0 * (3.0 * a).cos() - (4.0 * a).cos();
                    vec3(16.0 * a.sin().powi(3), 0.0, y + 2.0) / 17.0
                }
                5 => {
                    let (corner, part) = ((u * 10.0) as usize, (u * 10.0).fract());
                    let at = |c: usize| {
                        let a = FRAC_PI_2 + c as f32 * PI / 5.0;
                        vec3(a.cos(), 0.0, a.sin()) * if c.is_multiple_of(2) { 1.0 } else { 0.4 }
                    };
                    at(corner).lerp(at(corner + 1), part)
                }
                2 | 3 => (c.direction() + Vec3::Z * 0.45).normalize() * c.range(0.8, 1.0),
                6 => c.direction() * if k % 2 == 0 { 1.0 } else { 0.5 },
                _ => c.direction() * c.range(0.93, 1.0),
            };
            let way = if matches!(kind, 4 | 5) { way } else { tilt * way };
            let (born, flicker) = (c.range(0.0, 0.05), c.range(0.0, TAU));
            let at = |x: f32| top + way * size * (1.0 - (-4.2 * x).exp()) - Vec3::Z * fall * x * x;
            let x = (age - born).max(0.0);
            let pieces = if kind == 2 || kind == 3 { 7 } else { 4 };
            let twinkle = if x > 0.55 { 0.55 + 0.45 * (x * 90.0 + flicker).sin() } else { 1.0 };
            let left = (1.0 - x).powf(0.6) * twinkle;
            for s in 0..pieces {
                let (near, far) = (x - trail * s as f32 / pieces as f32, x - trail * (s + 1) as f32 / pieces as f32);
                if near > 0.0 {
                    let thin = 1.0 - s as f32 / pieces as f32;
                    o.put(layer, rod(at(near), at(far.max(0.0)), wide * left * (0.25 + 0.75 * thin)), (x * 1.15 + 0.3 * (1.0 - thin)).min(1.0));
                }
            }
        }
    }
}

// ---- A tree and its seasons ----

/// It sprouts, blossoms, stands green, turns gold, and sleeps under snow.
fn tree(o: &mut Layers, d: &mut Dice, t: f32) {
    struct Limb {
        a: Vec3,
        b: Vec3,
        wide: [f32; 2],
        born: f32,
        takes: f32,
        level: i32,
    }
    let (spread, droop, upward) = (d.range(0.45, 0.85), d.pick(&[0.0, 0.0, 0.05, 0.3]), d.range(0.1, 0.45));
    let (levels, bend) = (6, d.range(0.05, 0.22));
    let mut limbs: Vec<Limb> = vec![];
    // Place, direction, length, width and level of what still has to grow.
    let mut open = vec![(Vec3::ZERO, Vec3::Z, d.range(0.36, 0.5), 0.062f32, 0, 0.0f32)];
    while let Some((at, way, long, wide, level, born)) = open.pop() {
        let takes = 0.085 - level as f32 * 0.006;
        let (mut p, mut w) = (at, way);
        const PARTS: usize = 3;
        for k in 0..PARTS {
            let pull = Vec3::Z * if level > 2 { upward * 0.35 - droop } else { upward * 0.3 };
            w = (w + d.direction() * bend + pull * 0.4).normalize();
            let q = p + w * long / PARTS as f32;
            let thin = |k: usize| wide * (1.0 - 0.34 * k as f32 / PARTS as f32);
            limbs.push(Limb { a: p, b: q, wide: [thin(k), thin(k + 1)], born: born + takes * k as f32 / PARTS as f32, takes: takes / PARTS as f32, level });
            p = q;
        }
        if level + 1 < levels {
            let children = if level == 0 { d.count(3, 4) } else { d.pick(&[2, 2, 3]) };
            let turn = d.range(0.0, TAU);
            let (x, y) = w.any_orthonormal_pair();
            for c in 0..children {
                let a = turn + TAU * c as f32 / children as f32 + d.range(-0.4, 0.4);
                let lean = spread * d.range(0.65, 1.25);
                let out = (w * lean.cos() + (x * a.cos() + y * a.sin()) * lean.sin()).normalize();
                let start = if c == 0 || level > 0 { p } else { at.lerp(p, d.range(0.7, 1.0)) };
                open.push((start, out, long * d.range(0.66, 0.84), wide * 0.64, level + 1, born + takes));
            }
        }
    }
    // Stand it on the ground and fit it into the ball.
    const GROUND: f32 = -0.86;
    const WIDE: f32 = 0.8;
    let ground = |p: Vec3| GROUND - 0.05 + 0.065 * (1.0 - p.truncate().length_squared() / (WIDE * WIDE)).max(0.0).sqrt();
    let high = limbs.iter().map(|l| l.b.z).fold(0.1, f32::max);
    let far = limbs.iter().map(|l| l.b.truncate().length()).fold(0.1, f32::max);
    let k = (1.72 / high).min(0.7 / far);
    let sway = |p: Vec3| {
        let p = p * k;
        let free = p.z * p.z * 0.012;
        p + vec3((TAU * t * 9.0 + p.x).sin(), (TAU * t * 7.0 + p.y * 2.0).sin(), 0.0) * free + Vec3::Z * GROUND
    };
    for l in &limbs {
        let g = ease(t, l.born, l.takes * 1.3);
        if g > 0.0 {
            let thick = 0.25 + 0.75 * ease(t, l.born, 0.3);
            let (a, b) = (sway(l.a), sway(l.a.lerp(l.b, g)));
            let over = (b - a).normalize_or_zero() * l.wide[0] * k * 0.35;
            o.put(0, rod(a - over, b + over, (l.wide[0] + l.wide[1]) * 0.5 * k * thick), l.level as f32 / levels as f32);
            // Snow lies on what is flat and thick enough.
            let white = ease(t, 0.9 + 0.07 * (1.0 - (l.a.z / high)), 0.07);
            let flat = (b - a).normalize_or(Vec3::Z).truncate().length();
            if white > 0.0 && flat > 0.45 {
                let w = (l.wide[0] * k * 0.9).max(0.006);
                let m = rod(a + Vec3::Z * w * 0.9, b + Vec3::Z * w * 0.9, w * white * flat);
                o.put(4, m, 0.5);
            }
        }
    }
    let mut number = 0;
    for l in limbs.iter().filter(|l| l.level >= levels - 2) {
        let outer = l.level == levels - 1;
        for _ in 0..if outer { 3 } else { 1 } {
            number += 1;
            let (along, way) = (d.range(0.1, 1.0), (d.direction() + (l.b - l.a).normalize_or(Vec3::Z) * 0.7 + Vec3::Z * 0.25).normalize());
            let (own, size, side) = (d.range(0.0, 1.0), d.range(0.055, 0.095), d.direction());
            let foot = sway(l.a.lerp(l.b, along));
            if number % 2 == 0 {
                // Five petals, which the wind takes when the leaves come.
                let open = pop(t, 0.36 + 0.07 * own, 0.05) * (1.0 - ease(t, 0.48 + 0.06 * own, 0.03));
                if open > 0.0 {
                    let (x, y) = way.any_orthonormal_pair();
                    for p in 0..5 {
                        let a = p as f32 * TAU / 5.0;
                        let out = (x * a.cos() + y * a.sin() + way * 0.35).normalize();
                        o.put(2, blade(foot + way * 0.01, out, way, 0.034 * open, 0.03 * open), own);
                    }
                    o.put(3, ball(foot + way * 0.014, 0.0075 * open), 1.0);
                }
            }
            let grown = ease(t, 0.46 + 0.08 * own, 0.07);
            if grown <= 0.0 {
                continue;
            }
            let gold = ease(t, 0.64 + 0.09 * own, 0.09) * (0.55 + 0.45 * (own * 7.0).fract());
            let falls = 0.765 + 0.105 * (own * 13.0).fract();
            let drop = ((t - falls) / 0.055).max(0.0);
            let flutter = vec3((drop * 7.0 + own * 9.0).sin(), (drop * 6.0 + own * 5.0).cos() - (own * 5.0).cos(), 0.0) * 0.05 * drop.min(1.0);
            let wind = side.with_z(0.0) * 0.1;
            let height = foot.z - ground(foot + wind * 0.5) - 0.006;
            let down = (drop * 0.9).min(height.max(0.0));
            let rest = height > 0.0 && down >= height;
            let at = foot + (flutter + wind * (down / 0.9)) * if rest { 0.8 } else { 1.0 } - Vec3::Z * down;
            let buried = 1.0 - ease(t, 0.93, 0.05);
            let turn = if rest { side.with_z(0.1) } else { (way + side * (drop * 5.0).sin() * drop.min(1.0)).normalize_or(way) };
            let up = if rest { Vec3::Z } else { side.cross(way).normalize_or(Vec3::Z) };
            o.put(1, blade(at, turn, up, size * grown * buried, size * 0.62 * grown * buried), gold);
            if number % 19 == 0 {
                let ripe = pop(t, 0.56 + 0.05 * own, 0.05) * (1.0 - ease(t, 0.72 + 0.05 * own, 0.03));
                o.put(3, ball(foot - Vec3::Z * 0.02, 0.019 * ripe), 0.0);
            }
        }
    }
    // The ground goes with the seasons.
    let winter = ease(t, 0.9, 0.09);
    o.put(5, piece(vec3(0.0, 0.0, GROUND - 0.05), Quat::IDENTITY, vec3(WIDE, WIDE, 0.065) * ease(t, -0.06, 0.1)), winter);
    for _ in 0..420 {
        let (r, a, h) = (d.range(0.006, 1.0).sqrt() * 0.76, d.range(0.0, TAU), d.range(0.03, 0.065));
        let at = round(a) * r;
        let at = at + Vec3::Z * (ground(at) - 0.004);
        let g = ease(t, r * 0.2, 0.1) * (1.0 - 0.75 * winter);
        let lean = vec3(0.2 * (TAU * t * 9.0 + a * 3.0).sin(), d.range(-0.3, 0.3), 1.0).normalize();
        o.put(6, blade(at, lean, round(a), h * g, h * 0.2 * g), winter.max(ease(t, 0.66, 0.16) * 0.5));
    }
}

// ---- Galaxy ----

/// Stars on nested ellipses, each turned a little further than the one inside:
/// where they crowd together, arms appear that never wind up.
fn galaxy(o: &mut Layers, d: &mut Dice, depth: i32, t: f32) {
    let (wind, squeeze, thick) = (d.range(1.5, 3.1) * d.sign(), d.range(0.26, 0.4), d.range(0.012, 0.03));
    let much = depth.clamp(1, 12) as f32 / 6.0;
    let turn = |a: f32| wind * (a / 0.1).max(0.5).ln();
    let at = |a: f32, m: f32, z: f32| {
        let p = vec2(a * m.cos(), a * (1.0 - squeeze * (1.0 - 0.35 * a)) * m.sin());
        p.rotate(Vec2::from_angle(turn(a))).extend(z)
    };
    let rounds = |a: f32| (2.6 * (0.14 / (a + 0.05)).powf(0.7)).round().max(1.0);
    for _ in 0..(3400.0 * much) as usize {
        let a = 0.05 + 0.93 * d.range(0.0, 1.0).powf(1.25);
        let (u, flat) = (d.range(0.0, 1.0), d.range(-1.0, 1.0));
        let z = flat * flat * flat * thick * 3.5;
        let size = 0.0025 + 0.0085 * d.range(0.0, 1.0).powi(5);
        let tag = (0.15 + a * 0.75 + d.range(-0.25, 0.25)).clamp(0.0, 1.0);
        o.put(2, ball(at(a + d.range(-0.02, 0.02), TAU * (u + rounds(a) * t), z), size), tag);
    }
    // Glowing clouds sit where the ellipses are tightest: in the arms.
    for i in 0..(260.0 * much) as usize {
        let a = d.range(0.2, 0.9);
        let side = if i % 2 == 0 { 0.0 } else { PI };
        let p = at(a, side + d.range(-0.32, 0.32), d.range(-1.0, 1.0) * thick);
        let breathe = 1.0 + 0.25 * (TAU * t * 3.0 + i as f32).sin();
        o.put(3, ball(p, d.range(0.006, 0.017) * breathe), d.range(0.0, 1.0));
    }
    for _ in 0..(900.0 * much) as usize {
        let r = 0.17 * d.range(0.0, 1.0).powf(0.7);
        let way = d.direction() * vec3(1.0, 1.0, 0.6);
        let p = Quat::from_rotation_z(TAU * t * d.count(2, 4) as f32 * wind.signum()) * way * r;
        o.put(1, ball(p, d.range(0.0028, 0.007)), (r / 0.17).min(1.0));
    }
    o.put(0, piece(Vec3::ZERO, Quat::IDENTITY, vec3(0.058, 0.058, 0.044) * (1.0 + 0.05 * (TAU * t * 5.0).sin())), 0.0);
    for _ in 0..170 {
        o.put(4, ball(d.direction() * d.range(0.35, 1.0).sqrt(), d.range(0.002, 0.005)), d.range(0.0, 1.0));
    }
}

// ---- Clockwork ----

/// Wheels whose teeth really mesh. All turn whole rounds, so nothing jumps.
fn clockwork(o: &mut Layers, d: &mut Dice, t: f32) {
    struct Wheel {
        at: Vec2,
        level: i32,
        teeth: i32,
        rounds: i32,
        /// Where its first tooth is at the start.
        phase: f32,
        metal: f32,
    }
    const M: f32 = 0.0245;
    let radius = |teeth: i32| teeth as f32 * M * 0.5;
    let sizes = [8, 9, 10, 12, 12, 15, 16, 18, 20, 24, 24, 30, 36, 40];
    let mut all = vec![Wheel { at: vec2(d.range(-0.2, 0.2), d.range(-0.2, 0.2)), level: 0, teeth: d.pick(&[24, 30, 36, 40]), rounds: d.pick(&[2, 3]) * d.sign() as i32, phase: 0.0, metal: 0.0 }];
    let most = d.count(16, 24) as usize;
    for _ in 0..2000 {
        if all.len() >= most {
            break;
        }
        let from = d.count(0, all.len() as i32 - 1) as usize;
        let (teeth, metal) = (d.pick(&sizes), d.pick(&[0.0, 0.0, 0.5, 1.0]));
        let p = &all[from];
        let (at, level, rounds, phase);
        if d.chance(0.3) {
            // On the same axle, before or behind.
            (at, level, rounds, phase) = (p.at, p.level + d.sign() as i32, p.rounds, 0.0);
            if level.abs() > 1 || (teeth - p.teeth).abs() < 6 {
                continue;
            }
        } else {
            let way = d.range(0.0, TAU);
            at = p.at + Vec2::from_angle(way) * (radius(p.teeth) + radius(teeth));
            level = p.level;
            if p.rounds * p.teeth % teeth != 0 {
                continue;
            }
            rounds = -p.rounds * p.teeth / teeth;
            // A tooth of one points into a gap of the other.
            let share = (way - p.phase) / TAU * p.teeth as f32;
            phase = way + PI - (0.5 - share) / teeth as f32 * TAU;
        }
        let free = |w: &Wheel| {
            let apart = w.at.distance(at);
            let touch = radius(w.teeth) + radius(teeth);
            if w.level == level { (apart - touch).abs() < 1e-4 && std::ptr::eq(w, p) || apart > touch + 2.3 * M } else { apart < 1e-4 || apart > M * 2.5 }
        };
        if rounds.abs() > 12 || at.length() + radius(teeth) > 0.95 || !all.iter().all(free) {
            continue;
        }
        let new = Wheel { at, level, teeth, rounds, phase, metal };
        all.push(new);
    }
    // Made lying down, then stood up to face the viewer.
    let stand = Affine3A::from_rotation_x(FRAC_PI_2);
    let thick = 0.019;
    for w in &all {
        let r = radius(w.teeth);
        let z = w.level as f32 * 0.062;
        let base = stand * Affine3A::from_rotation_translation(Quat::from_rotation_z(w.phase + TAU * w.rounds as f32 * t), w.at.extend(z));
        let root = r - 1.05 * M;
        for k in 0..w.teeth {
            let way = round(k as f32 / w.teeth as f32 * TAU);
            let turn = Quat::from_rotation_z(k as f32 / w.teeth as f32 * TAU);
            // Two blocks, the outer one slimmer, as teeth are.
            o.put(0, base * piece(way * (root + 0.55 * M), turn, vec3(0.75 * M, 0.72 * M, thick)), w.metal);
            o.put(0, base * piece(way * (root + 1.35 * M), turn, vec3(0.5 * M, 0.45 * M, thick)), w.metal);
        }
        if w.teeth >= 15 {
            // The mesh of a Ring is a fifth of its radius wide.
            o.put(1, base * piece(Vec3::ZERO, Quat::IDENTITY, vec3(root, root, thick * 4.2)), w.metal);
            let spokes = if w.teeth > 28 { 6 } else if w.teeth > 18 { 5 } else { 4 };
            for k in 0..spokes {
                let turn = Quat::from_rotation_z(k as f32 / spokes as f32 * TAU);
                o.put(0, base * piece(turn * Vec3::X * root * 0.5, turn, vec3(root * 0.42, M * 0.5, thick * 0.6)), w.metal);
            }
            o.put(2, base * piece(Vec3::ZERO, Quat::IDENTITY, vec3(root * 0.25, root * 0.25, thick * 1.2)), w.metal);
        } else {
            o.put(2, base * piece(Vec3::ZERO, Quat::IDENTITY, vec3(root * 1.02, root * 1.02, thick * 0.95)), w.metal);
            for k in 0..3 {
                o.put(3, base * ball(round(k as f32 * TAU / 3.0) * root * 0.6 + Vec3::Z * thick, M * 0.28), 0.0);
            }
        }
        o.put(2, base * piece(Vec3::ZERO, Quat::IDENTITY, vec3(M * 0.62, M * 0.62, 0.055)), 0.5);
        o.put(3, base * ball(Vec3::Z * 0.055, M * 0.5), 1.0);
    }
    // A pendulum keeps the time behind them.
    let swing = 0.32 * (TAU * t * 10.0).sin();
    let top = vec3(0.0, 0.14, 0.35);
    let end = top + vec3(swing.sin(), 0.0, -swing.cos()) * 1.16;
    o.put(4, rod(top, end, 0.011), 0.5);
    o.put(4, piece(end, Quat::from_rotation_y(-swing) * Quat::from_rotation_x(FRAC_PI_2), vec3(0.105, 0.105, 0.022)), 0.0);
}

// ---- City ----

/// Towers rise floor by floor from the centre outwards; windows light up.
fn city(o: &mut Layers, d: &mut Dice, t: f32) {
    const GROUND: f32 = -0.42;
    let (blocks, tall) = (d.count(5, 7), d.range(0.75, 1.15));
    let pitch = 1.9 / blocks as f32;
    o.put(3, piece(vec3(0.0, 0.0, GROUND - 0.02), Quat::IDENTITY, vec3(1.0, 1.0, 0.018) * ease(t, -0.05, 0.1)), 0.0);
    let (cx, cy) = (d.range(-0.2, 0.2), d.range(-0.2, 0.2));
    for i in 0..blocks {
        for j in 0..blocks {
            let centre = vec2(i as f32 - (blocks - 1) as f32 / 2.0, j as f32 - (blocks - 1) as f32 / 2.0) * pitch;
            if centre.length() > 0.84 {
                continue;
            }
            let far = centre.distance(vec2(cx, cy));
            let begin = 0.03 + far * 0.4;
            let half = pitch * 0.39;
            o.put(0, piece(centre.extend(GROUND + 0.002), Quat::IDENTITY, vec3(half * 1.06, half * 1.06, 0.006) * ease(t, begin - 0.03, 0.05)), 0.0);
            if d.chance(0.1) {
                // A park.
                for _ in 0..14 {
                    let at = (centre + vec2(d.range(-0.85, 0.85), d.range(-0.85, 0.85)) * half).extend(GROUND + 0.008);
                    let (h, g) = (d.range(0.03, 0.06), pop(t, begin + d.range(0.0, 0.2), 0.06));
                    o.put(4, piece(at + Vec3::Z * h * 0.9 * g, Quat::IDENTITY, vec3(h * 0.5, h * 0.5, h) * g), d.range(0.0, 1.0));
                }
                continue;
            }
            let split = if far < 0.25 { 1 } else { d.pick(&[1, 2, 2]) };
            for a in 0..split {
                for b in 0..split {
                    let w = half / split as f32;
                    let at = centre + vec2(a as f32 - (split - 1) as f32 / 2.0, b as f32 - (split - 1) as f32 / 2.0) * w * 2.0;
                    let high = (0.06 + tall * (-far * far * 5.5).exp() * d.range(0.45, 1.0) + d.range(0.0, 0.14)).min(1.22);
                    let (late, tint) = (begin + d.range(0.0, 0.1), d.range(0.0, 1.0));
                    let wide = w * d.range(0.68, 0.9);
                    tower(o, d, at, wide, high, late, tint, GROUND + 0.008, t);
                }
            }
        }
    }
    // Cars with their lights on, once there are streets to drive on.
    let lit = ease(t, 0.4, 0.1);
    for k in 0..90 {
        let street = (d.count(0, blocks) as f32 - blocks as f32 / 2.0) * pitch;
        let (way, lane, start, speed) = (d.chance(0.5), d.sign(), d.range(0.0, 1.0), d.count(3, 6) as f32);
        let end = (0.86f32 - street * street).max(0.0).sqrt();
        let s = ((start + speed * t).rem_euclid(1.0) * 2.0 - 1.0) * lane;
        if s.abs() > end {
            continue;
        }
        let side = street + lane * pitch * 0.045;
        let at = if way { vec3(s, side, GROUND + 0.008) } else { vec3(-side, s, GROUND + 0.008) };
        let size = if way { vec3(0.014, 0.006, 0.006) } else { vec3(0.006, 0.014, 0.006) };
        o.put(5, piece(at, Quat::IDENTITY, size * lit), (k % 2) as f32);
    }
}

/// One tower of a city, in up to four steps.
#[allow(clippy::too_many_arguments)]
fn tower(o: &mut Layers, d: &mut Dice, at: Vec2, half: f32, high: f32, late: f32, tint: f32, ground: f32, t: f32) {
    const FLOOR: f32 = 0.034;
    let steps = if high > 0.35 { d.count(1, 4) } else { 1 };
    let takes = 0.16 + high * 0.34;
    let round_one = steps == 1 && high > 0.3 && d.chance(0.3);
    let risen = high * ease(t, late, takes);
    let (mut z, mut w) = (0.0, half);
    for s in 0..steps {
        let top = if s + 1 == steps { high } else { high * (1.0 - 0.5f32.powi(s + 1)) };
        if risen > z {
            let now = risen.min(top);
            o.put(if round_one { 6 } else { 0 }, piece(at.extend(ground + (z + now) * 0.5), Quat::IDENTITY, vec3(w, w, (now - z) * 0.5)), tint);
            let floors = ((now - z) / FLOOR) as i32;
            let panes = ((w / 0.018) as i32).clamp(2, 4);
            let whole = ((top - z) / FLOOR) as i32;
            // The same lamps burn however far the tower has come.
            let lamps = &mut Dice(mix((at.x * 9e3) as i64 as u64 ^ ((at.y * 7e3) as i64 as u64) << 20 ^ s as u64));
            for f in 0..whole {
                for side in 0..4 {
                    for k in 0..panes {
                        let (burns, warm) = (lamps.chance(0.55), lamps.range(0.0, 1.0));
                        if f >= floors || !burns {
                            continue;
                        }
                        let turn = Quat::from_rotation_z(side as f32 * FRAC_PI_2);
                        let along = (k as f32 + 0.5) / panes as f32 * 2.0 - 1.0;
                        let (x, y) = if round_one { (w * (1.0 - along * along * 0.4).sqrt(), along * 0.6 * w) } else { (w, along * w * 0.92) };
                        let height = ground + z + (f as f32 + 0.55) * FLOOR;
                        let p = at.extend(height) + turn * vec3(x, y, 0.0);
                        o.put(1, piece(p, turn, vec3(0.0022, w / panes as f32 * 0.6, FLOOR * 0.3)), warm);
                    }
                }
            }
        }
        (z, w) = (top, w * d.range(0.6, 0.8));
    }
    let crown = pop(t, late + takes * 0.92, 0.05);
    let w = w / 0.7;
    match d.count(0, 4) {
        0 if high > 0.3 => {
            o.put(2, piece(at.extend(ground + high + w * 0.7 * crown), Quat::IDENTITY, vec3(w, w, w) * crown), tint);
        }
        1 | 2 if high > 0.5 => {
            o.put(6, piece(at.extend(ground + high + 0.07 * crown), Quat::IDENTITY, vec3(0.005, 0.005, 0.07) * crown), 0.5);
            let blink = 0.5 + 0.5 * (TAU * t * 14.0).sin();
            o.put(7, ball(at.extend(ground + high + 0.142 * crown), 0.009 * crown * blink), 0.0);
        }
        _ => {
            o.put(0, piece(at.extend(ground + high + 0.008), Quat::IDENTITY, vec3(w * 0.45, w * 0.35, 0.01) * crown), 1.0 - tint);
        }
    }
}

// ---- Castle ----

/// Stone falls on stone until walls, towers and roofs stand on their hill.
fn castle(o: &mut Layers, d: &mut Dice, t: f32) {
    const GROUND: f32 = -0.5;
    /// A stone that drops into its place.
    fn lay(o: &mut Layers, layer: usize, at: Vec3, turn: Quat, size: Vec3, when: f32, tag: f32, t: f32) {
        let g = ease(t, when, 0.045);
        if g > 0.0 {
            let high = (1.0 - g) * (1.0 - g) * 0.45;
            o.put(layer, piece(at + Vec3::Z * high, turn, size * (0.3 + 0.7 * g)), tag);
        }
    }
    struct Spire {
        at: Vec2,
        r: f32,
        foot: f32,
        high: f32,
        when: f32,
    }
    fn spire(o: &mut Layers, d: &mut Dice, s: &Spire, t: f32) {
        let drums = (s.high / (s.r * 0.75)).ceil().max(3.0) as i32;
        let each = s.high / drums as f32;
        let over = 0.2;
        for k in 0..drums {
            lay(o, 1, s.at.extend(s.foot + (k as f32 + 0.5) * each), Quat::IDENTITY, vec3(s.r, s.r, each * 0.505), s.when + over * k as f32 / drums as f32, d.range(0.0, 1.0), t);
        }
        let top = s.foot + s.high;
        let crown = s.when + over + 0.01;
        lay(o, 1, s.at.extend(top + s.r * 0.12), Quat::IDENTITY, vec3(s.r * 1.24, s.r * 1.24, s.r * 0.17), crown, 0.5, t);
        for k in 0..8 {
            let a = k as f32 * TAU / 8.0;
            lay(o, 0, (s.at + Vec2::from_angle(a) * s.r * 1.1).extend(top + s.r * 0.42), Quat::from_rotation_z(a), vec3(s.r * 0.13, s.r * 0.2, s.r * 0.16), crown + 0.02 + 0.004 * k as f32, 0.6, t);
        }
        let roof = s.r * 1.45;
        lay(o, 2, s.at.extend(top + s.r * 0.3 + roof), Quat::IDENTITY, vec3(s.r * 1.02, s.r * 1.02, roof), crown + 0.06, 0.5, t);
        // A flag in the wind.
        let pole = top + s.r * 0.3 + roof * 2.0;
        let up = ease(t, crown + 0.11, 0.05);
        if up > 0.0 {
            o.put(6, piece(s.at.extend(pole + 0.03 * up), Quat::IDENTITY, vec3(0.0035, 0.0035, 0.045 * up)), 0.5);
            let wave = |x: f32| (TAU * t * 16.0 - x * 5.0 + s.at.x * 9.0).sin() * 0.011 * x;
            for k in 0..6 {
                let (a, b) = (k as f32 / 6.0, (k + 1) as f32 / 6.0);
                let (p, q) = (vec2(a * 0.085 * up, wave(a)), vec2(b * 0.085 * up, wave(b)));
                let way = q - p;
                o.put(4, piece((s.at + (p + q) * 0.5).extend(pole + 0.052 * up), Quat::from_rotation_z(way.to_angle()), vec3(way.length() * 0.56, 0.0016, 0.021 * (1.0 - a * 0.45) * up)), 0.5);
            }
        }
        for k in 0..3 {
            let a = -FRAC_PI_2 + (k as f32 - 1.0) * 1.3;
            let lit = ease(t, crown + 0.15 + 0.02 * k as f32, 0.03);
            let glow = if k == 1 { 0.72 } else { 0.5 };
            o.put(3, piece((s.at + Vec2::from_angle(a) * s.r).extend(s.foot + s.high * glow), Quat::from_rotation_z(a), vec3(0.006, s.r * 0.13, s.r * 0.26) * lit), 0.5);
        }
    }
    let corners = d.count(5, 8);
    let turn = -FRAC_PI_2 + PI / corners as f32;
    o.put(5, piece(vec3(0.0, 0.0, GROUND - 0.2), Quat::IDENTITY, vec3(0.98, 0.98, 0.25) * ease(t, -0.06, 0.1)), 0.3);
    // A wall of stones from tower to tower, its top with teeth.
    let wall = |o: &mut Layers, d: &mut Dice, a: Vec2, b: Vec2, foot: f32, high: f32, when: f32, gate: bool| {
        let (long, rows) = (a.distance(b), 5);
        let many = (long / 0.062).round().max(3.0) as i32;
        let (way, face) = ((b - a) / long, Quat::from_rotation_z((b - a).to_angle()));
        for row in 0..rows {
            for k in 0..many {
                let middle = (k as f32 + 0.5) / many as f32;
                let gap = gate && (middle - 0.5).abs() * long < 0.07 && row < 4;
                let (tag, jitter) = (d.range(0.0, 1.0), d.range(0.0, 0.02));
                if !gap {
                    let at = (a + way * middle * long).extend(foot + (row as f32 + 0.5) * high / rows as f32);
                    lay(o, 0, at, face, vec3(long / many as f32 * 0.5, 0.03, high / rows as f32 * 0.5), when + 0.16 * row as f32 / rows as f32 + 0.06 * k as f32 / many as f32 + jitter, tag, t);
                }
            }
        }
        for k in 0..many {
            let at = (a + way * (k as f32 + 0.5) / many as f32 * long).extend(foot + high + 0.014);
            lay(o, 0, at, face, vec3(long / many as f32 * 0.27, 0.032, 0.016), when + 0.25 + 0.03 * k as f32 / many as f32, 0.6, t);
        }
        if gate {
            let at = a.lerp(b, 0.5);
            let shut = ease(t, when + 0.3, 0.06);
            o.put(6, piece(at.extend(foot + high * 0.36 * shut), face, vec3(0.066, 0.012, high * 0.36) * shut), 0.0);
        }
    };
    for (ring, (r, high, foot, when)) in [(0.66, 0.17, GROUND, 0.05), (d.range(0.34, 0.4), 0.22, GROUND + 0.1, 0.24)].into_iter().enumerate() {
        let n = if ring == 0 { corners } else { d.count(4, 5) };
        let at = |k: i32| Vec2::from_angle(if ring == 0 { turn } else { -FRAC_PI_2 + PI / n as f32 } + k as f32 * TAU / n as f32) * r;
        for k in 0..n {
            // The gate looks to the front, between the last tower and the first.
            wall(o, d, at(k), at(k + 1), foot - 0.02, high, when + 0.02 * k as f32, k == n - 1);
            let (slim, tall) = (if ring == 0 { d.range(0.062, 0.08) } else { d.range(0.05, 0.066) }, d.range(1.35, 1.9));
            spire(o, d, &Spire { at: at(k), r: slim, foot: foot - 0.02, high: high * tall + ring as f32 * 0.08, when: when + 0.07 + 0.02 * k as f32 }, t);
        }
    }
    // The keep, and its own turrets.
    let (half, high) = (d.range(0.12, 0.15), d.range(0.42, 0.58));
    let foot = GROUND + 0.12;
    for row in 0..9 {
        for side in 0..4 {
            for k in 0..4 {
                let face = Quat::from_rotation_z(side as f32 * FRAC_PI_2);
                let p = face * vec3((k as f32 - 1.5) / 2.0 * half, -half, 0.0);
                lay(o, 0, p + Vec3::Z * (foot + (row as f32 + 0.5) * high / 9.0), face, vec3(half / 4.0, 0.03, high / 18.0), 0.42 + 0.022 * row as f32 + 0.004 * k as f32, d.range(0.0, 1.0), t);
            }
        }
    }
    lay(o, 0, vec3(0.0, 0.0, foot + high), Quat::IDENTITY, vec3(half * 1.15, half * 1.15, 0.02), 0.63, 0.5, t);
    for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let s = Spire { at: vec2(x, y) * half, r: 0.036, foot: foot + high * 0.6, high: high * d.range(0.55, 0.75), when: 0.58 };
        spire(o, d, &s, t);
    }
    let s = Spire { at: Vec2::ZERO, r: half * 0.52, foot: foot + high, high: d.range(0.14, 0.24), when: 0.64 };
    spire(o, d, &s, t);
    for side in 0..4 {
        for k in 0..6 {
            let face = Quat::from_rotation_z(side as f32 * FRAC_PI_2);
            let p = face * vec3((k % 2) as f32 * half - half * 0.5, -half - 0.03, 0.0);
            let lit = ease(t, 0.78 + 0.02 * k as f32, 0.03);
            o.put(3, piece(p + Vec3::Z * (foot + high * (0.3 + 0.22 * (k / 2) as f32)), face, vec3(0.013, 0.003, 0.024) * lit), 0.5);
        }
    }
    for _ in 0..90 {
        let (r, a, h) = (d.range(0.76, 0.93), d.range(0.0, TAU), d.range(0.03, 0.07));
        // Leave the way to the gate free.
        if (a - 1.5 * PI).abs() > 0.16 {
            let g = pop(t, 0.1 + d.range(0.0, 0.4), 0.06);
            let drop = 0.25 - 0.25 * (1.0 - r * r / 0.96).max(0.0).sqrt();
            o.put(7, piece((round(a) * r) + Vec3::Z * (GROUND + 0.05 - drop + h * 0.9 * g), Quat::IDENTITY, vec3(h * 0.5, h * 0.5, h) * g), d.range(0.0, 1.0));
        }
    }
}

// ---- Butterflies ----

/// They beat their wings along closed ways through the air.
fn butterflies(o: &mut Layers, d: &mut Dice, t: f32) {
    let many = d.count(5, 9);
    for i in 0..many {
        let tag = if many > 1 { i as f32 / (many - 1) as f32 } else { 0.5 };
        let size = d.range(0.2, 0.31);
        let waves: Vec<(Vec3, f32, f32)> = (1..=3).map(|k| (d.direction() * vec3(1.0, 1.0, 0.8) * 0.5 / k as f32, k as f32, d.range(0.0, TAU))).collect();
        // Each keeps to a part of the air of its own.
        let middle = all_around(i as usize, many as usize) * vec3(0.5, 0.5, 0.62);
        let at = |t: f32| middle + waves.iter().map(|(v, k, p)| *v * (TAU * k * t + p).sin()).sum::<Vec3>() * 0.5;
        let beats = d.count(34, 52) as f32;
        let beat = (TAU * beats * t + d.range(0.0, TAU)).sin();
        let here = at(t) - Vec3::Z * beat * size * 0.07;
        let way = at(t + 0.004) - at(t - 0.004);
        let ahead = (way.with_z(way.z * 0.4)).normalize_or(Vec3::X);
        // Looked at from above and the side, the body tilts up a little.
        let side = Vec3::Z.cross(ahead).normalize_or(Vec3::Y);
        let ahead = Quat::from_axis_angle(side, -0.35) * ahead;
        let up = ahead.cross(side);
        o.put(2, piece(here, Quat::from_rotation_arc(Vec3::Z, ahead), vec3(0.055, 0.055, 0.34) * size), 0.0);
        o.put(2, piece(here + ahead * size * 0.34, Quat::IDENTITY, Vec3::splat(0.06 * size)), 0.0);
        let (spots, big) = (d.count(3, 6), d.range(0.6, 1.0));
        for s in [-1.0f32, 1.0] {
            // From nearly closed above the back to a little below it.
            let lift = 0.5 + 0.85 * beat;
            let out = side * s * lift.cos() + up * lift.sin();
            let face = up * lift.cos() - side * s * lift.sin();
            let feeler = here + ahead * size * 0.38;
            o.put(4, rod(feeler, feeler + (ahead * 0.34 + side * s * 0.13 + up * 0.12) * size, 0.007 * size), 0.0);
            o.put(4, ball(feeler + (ahead * 0.34 + side * s * 0.13 + up * 0.12) * size, 0.015 * size), 0.0);
            for (layer, forward, long, wide, from) in [(0, 0.5f32, 1.0, 0.78, 0.1), (1, -0.62, 0.74, 0.72, -0.08)] {
                let way = (out * forward.cos() + ahead * forward.sin()).normalize();
                let foot = here + ahead * from * size + face * if layer == 0 { 0.006 } else { 0.0 } * size;
                o.put(layer, blade(foot, way, face, long * size, wide * size), tag);
                // Spots along the rim, seen from both sides, and an eye.
                let across = face.cross(way);
                let turn = Quat::from_mat3(&glam::Mat3::from_cols(way, across, face));
                for k in 0..spots {
                    let a = ((k as f32 + 0.5) / spots as f32 - 0.5) * 1.5;
                    let p = foot + (way * (0.55 + 0.34 * a.cos()) * long + across * a.sin() * 0.36 * wide) * size;
                    o.put(3, piece(p, turn, vec3(0.03, 0.03, 0.014) * size), 1.0);
                }
                let eye = foot + way * 0.56 * long * size;
                o.put(3, piece(eye, turn, vec3(0.085 * big, 0.085 * big, 0.012) * size), 0.0);
                o.put(3, piece(eye, turn, vec3(0.048 * big, 0.048 * big, 0.017) * size), 0.5);
            }
        }
    }
}

// ---- Coral reef ----

/// Corals and weeds sway on a rock, fish go round it, bubbles rise.
fn reef(o: &mut Layers, d: &mut Dice, t: f32) {
    const SEA_BED: f32 = -0.55;
    let floor = |p: Vec2| SEA_BED + 0.13 * (1.0 - p.length_squared()).max(0.0).sqrt();
    o.put(7, piece(vec3(0.0, 0.0, SEA_BED - 0.05), Quat::IDENTITY, vec3(0.98, 0.98, 0.18)), 0.2);
    for _ in 0..24 {
        let p = Vec2::from_angle(d.range(0.0, TAU)) * d.range(0.1, 0.9);
        let r = d.range(0.03, 0.1);
        o.put(8, piece(p.extend(floor(p)), d.turn(), vec3(r, r * d.range(0.6, 1.0), r * 0.7)), d.range(0.0, 1.0));
    }
    // Everything loose leans with the same slow swell.
    let swell = |p: Vec3, high: f32, soft: f32| vec3((TAU * t * 5.0 + p.x * 3.0 - high * 4.0).sin(), 0.5 * (TAU * t * 4.0 + p.y * 3.0 - high * 3.0).sin(), 0.0) * soft * high * high;
    let mut taken: Vec<(Vec2, f32)> = vec![];
    for i in 0..34 {
        let r = if i < 9 { d.range(0.12, 0.17) } else { d.range(0.05, 0.1) };
        let spot = (0..40).map(|_| Vec2::from_angle(d.range(0.0, TAU)) * d.range(0.0, 0.86f32.powi(2)).sqrt()).find(|p| taken.iter().all(|(q, s)| p.distance(*q) > (r + s) * 0.9));
        let Some(p) = spot else { continue };
        taken.push((p, r));
        let foot = p.extend(floor(p));
        let tag = d.range(0.0, 1.0);
        match i % 9 {
            // A branching coral.
            0 | 1 | 5 => {
                let mut open = vec![(Vec3::ZERO, Vec3::Z, r * 1.1, r * 0.17, 0)];
                while let Some((a, way, long, wide, level)) = open.pop() {
                    let b = a + way * long;
                    let bent = |p: Vec3| foot + p + swell(foot, p.z, 0.12);
                    o.put(0, rod(bent(a), bent(b), wide), tag);
                    if level < 3 {
                        let (x, y) = way.any_orthonormal_pair();
                        let start = d.range(0.0, TAU);
                        for k in 0..3 {
                            let a = start + k as f32 * TAU / 3.0;
                            let out = (way + (x * a.cos() + y * a.sin()) * d.range(0.45, 0.85) + Vec3::Z * 0.3).normalize();
                            open.push((b, out, long * d.range(0.65, 0.85), wide * 0.75, level + 1));
                        }
                    } else {
                        o.put(0, ball(bent(b), wide * 1.5), (tag + 0.35).min(1.0));
                    }
                }
            }
            // Tubes, open at the top.
            2 | 6 => {
                for k in 0..d.count(4, 8) {
                    let out = Vec2::from_angle(k as f32 * 2.4) * r * 0.25 * (k as f32).sqrt();
                    let (h, w) = (r * d.range(1.0, 2.6), r * d.range(0.2, 0.32));
                    let lean = (Vec3::Z + out.extend(0.0) * 2.5).normalize();
                    let at = foot + out.extend(0.0);
                    // The mesh of a Ring is a quarter as high as it is wide.
                    let m = rod(at, at + lean * h, w);
                    o.put(1, m * Affine3A::from_scale(vec3(1.0, 1.0, 1.0 / 0.24)), tag);
                }
            }
            // A round coral covered with knobs.
            3 | 7 => {
                o.put(2, ball(foot, r * 0.92), tag);
                for k in 0..90 {
                    let n = all_around(k, 90);
                    if n.z > -0.1 {
                        o.put(2, ball(foot + n * r * 0.9, r * 0.14), (tag + 0.3).min(1.0));
                    }
                }
            }
            // An anemone: soft arms with bright tips.
            4 => {
                o.put(2, piece(foot, Quat::IDENTITY, vec3(r * 0.5, r * 0.5, r * 0.6)), tag);
                for k in 0..46 {
                    let n = (all_around(k, 92) * vec3(1.0, 1.0, 0.9) + Vec3::Z * 0.5).normalize();
                    let base = foot + Vec3::Z * r * 0.35 + n * r * 0.35;
                    let way = |s: f32| base + n * s * r * 1.05 + Vec3::Z * s * s * r * 0.3 + vec3((TAU * t * 6.0 + k as f32 * 0.5 - s * 2.5).sin(), (TAU * t * 5.0 + k as f32 * 0.9 - s * 2.0).cos(), 0.0) * r * 0.28 * s * s;
                    for s in 0..4 {
                        let (a, b) = (s as f32 / 4.0, (s + 1) as f32 / 4.0);
                        o.put(4, rod(way(a), way(b), r * (0.075 - 0.03 * a)), a * 0.7);
                    }
                    o.put(4, ball(way(1.0), r * 0.075), 1.0);
                }
            }
            // Weeds.
            _ => {
                for _ in 0..d.count(3, 6) {
                    let at = foot + (Vec2::from_angle(d.range(0.0, TAU)) * r * 0.5).extend(-0.01);
                    let (high, own) = (d.range(0.3, 0.72), d.range(0.0, 1.0));
                    let way = |s: f32| at + Vec3::Z * s * high + vec3((TAU * t * 5.0 - s * 5.0 + own * 3.0 + at.x * 4.0).sin(), 0.6 * (TAU * t * 4.0 - s * 4.0 + own * 5.0).sin(), 0.0) * 0.085 * s * high * 2.0;
                    let parts = (high * 20.0) as usize;
                    for k in 0..parts {
                        let s = k as f32 / parts as f32;
                        let (p, q) = (way(s), way(s + 1.0 / parts as f32));
                        for side in [-1.0f32, 1.0] {
                            let out = Quat::from_rotation_z(own * 6.0) * vec3(side, 0.0, 0.55);
                            o.put(3, blade(p, out, Vec3::Y, 0.075 * (1.0 - s * 0.55), 0.024), own);
                        }
                        o.put(5, rod(p, q, 0.0055), 0.0);
                    }
                }
            }
        }
    }
    // Schools of fish.
    for s in 0..d.count(3, 4) {
        let (r, z, way, rounds) = (d.range(0.5, 0.78), -0.2 + 0.24 * s as f32, d.sign(), d.count(1, 3) as f32);
        let (tag, start, size) = (s as f32 / 3.0, d.range(0.0, TAU), d.range(0.03, 0.055));
        for _ in 0..d.count(7, 15) {
            let (lag, out, up) = (d.range(0.0, 0.9), d.range(-0.09, 0.09), d.range(-0.08, 0.08));
            let (size, own) = (size * d.range(0.8, 1.2), d.range(0.0, TAU));
            let at = |t: f32| {
                let a = start + way * (TAU * rounds * t - lag);
                round(a) * (r + out + 0.04 * (TAU * t * 3.0 + own).sin()) + Vec3::Z * (z + up + 0.05 * (TAU * t * 2.0 + own).sin())
            };
            let (here, ahead) = (at(t), (at(t + 0.002) - at(t - 0.002)).normalize_or(Vec3::X));
            let left = Vec3::Z.cross(ahead).normalize_or(Vec3::Y);
            let up = ahead.cross(left);
            let m = glam::Mat3::from_cols(ahead * size, left * size * 0.3, up * size * 0.56);
            o.put(6, Affine3A { matrix3: m.into(), translation: here.into() }, tag);
            let wag = 0.5 * (TAU * t * 60.0 + own).sin();
            let back = (-ahead + left * wag).normalize();
            for v in [1.0f32, -1.0] {
                o.put(9, blade(here - ahead * size * 0.8, back + up * v * 0.75, left, size * 0.95, size * 0.45), tag);
            }
            o.put(9, blade(here + up * size * 0.3, up - ahead * 0.8, left, size * 0.6, size * 0.5), tag);
            for v in [1.0f32, -1.0] {
                o.put(5, ball(here + ahead * size * 0.6 + left * v * size * 0.22 + up * size * 0.12, size * 0.1), 1.0);
            }
        }
    }
    for _ in 0..40 {
        let p = Vec2::from_angle(d.range(0.0, TAU)) * d.range(0.1, 0.7);
        let (start, r, own) = (d.range(0.0, 1.0), d.range(0.005, 0.014), d.range(0.0, TAU));
        let s = (start + 2.0 * t).rem_euclid(1.0);
        let z = floor(p) + s * 1.2;
        let fade = (s * 8.0).min((1.0 - s) * 8.0).min(1.0);
        o.put(5, ball(p.extend(z) + vec3((own + s * 20.0).sin(), (own + s * 17.0).cos(), 0.0) * 0.014, r * fade), 0.5);
    }
}

// ---- Jellyfish ----

/// Bells that close and open, and everything below them follows late.
fn jellyfish(o: &mut Layers, d: &mut Dice, t: f32) {
    let many = d.pick(&[1, 2, 3, 3, 4, 5]);
    for i in 0..many {
        let tag = if many > 1 { i as f32 / (many - 1) as f32 } else { d.range(0.0, 1.0) };
        let r = match many {
            1 => 0.4,
            2 => 0.3,
            _ => d.range(0.16, 0.27),
        };
        let place = if many == 1 { Vec3::ZERO } else { round(i as f32 * TAU / many as f32 + d.range(-0.3, 0.3)) * d.range(0.42, 0.56) + Vec3::Z * d.range(-0.15, 0.35) };
        let place = place + Vec3::Z * if many == 1 { 0.45 } else { 0.12 };
        let (beats, own) = (d.count(7, 11) as f32, d.range(0.0, 1.0));
        let (tilt, lean) = (d.range(0.0, TAU), d.range(0.08, 0.4));
        let clock = |late: f32| {
            let x = (beats * t + own - late).rem_euclid(1.0);
            // Quick to close, slow to open.
            if x < 0.3 { ease(x, 0.0, 0.3) } else { 1.0 - ease(x, 0.3, 0.7) }
        };
        let close = clock(0.0);
        let bob = Vec3::Z * (0.05 * clock(0.25) + 0.05 * (TAU * t + own * TAU).sin()) * (r / 0.25).min(1.2);
        let turn = Quat::from_rotation_z(tilt) * Quat::from_rotation_x(lean * (0.8 + 0.2 * (TAU * t * 2.0).sin())) * Quat::from_rotation_z(-tilt);
        let body = Affine3A::from_rotation_translation(turn, place + bob);
        let ribs = d.pick(&[6, 8, 8, 12]) as f32;
        // The bell, from its top to the rim: v runs from 0 to 1.
        let bell = |v: f32, a: f32, size: f32| {
            let s = v * 1.78;
            let wide = r * size * s.sin() * (1.06 - 0.3 * close * v * v) * (1.0 + 0.05 * v * (a * ribs).cos());
            round(a) * wide + Vec3::Z * r * size * (s.cos() * (0.82 + 0.16 * close) - 0.1)
        };
        const ROWS: i32 = 11;
        for row in 0..=ROWS {
            let v = (row as f32 + 0.1) / ROWS as f32;
            let around = ((v * 1.78).sin() * 30.0).round().max(1.0) as i32;
            for k in 0..around {
                let a = (k as f32 + 0.5 * (row % 2) as f32) / around as f32 * TAU;
                let p = bell(v, a, 1.0);
                let along = (bell(v + 0.02, a, 1.0) - bell((v - 0.02).max(0.0), a, 1.0)).normalize_or(Vec3::X);
                let across = round(a + FRAC_PI_2);
                let out = across.cross(along).normalize_or(Vec3::Z);
                let m = glam::Mat3::from_cols(along * r * 0.115, across * r * 0.125, out * r * 0.02);
                let stripe = 0.5 + 0.5 * (a * ribs).cos();
                o.put(0, body * Affine3A { matrix3: m.into(), translation: p.into() }, tag * 0.55 + 0.45 * stripe * v);
            }
        }
        // Four rings glow inside.
        for k in 0..4 {
            let a = k as f32 * FRAC_PI_2;
            o.put(1, body * piece(round(a) * r * 0.27 + Vec3::Z * r * 0.38, Quat::IDENTITY, Vec3::splat(r * 0.2) * (1.0 - 0.15 * close)), tag);
        }
        let frills = (ribs * 3.0) as i32;
        for k in 0..frills {
            let a = k as f32 / frills as f32 * TAU;
            o.put(2, body * ball(bell(1.0, a, 1.0), r * 0.045), tag);
        }
        // Thin threads at the rim, and broad arms in the middle.
        let threads = frills / 2;
        let end = (place.z + 0.9).min(if many == 1 { 1.3 } else { 0.85 });
        for k in 0..threads + 5 {
            let arm = k >= threads;
            let a = if arm { (k - threads) as f32 / 5.0 * TAU } else { (k as f32 + 0.5) / threads as f32 * TAU };
            let long = end * if arm { d.range(0.5, 0.7) } else { d.range(0.65, 1.0) };
            let top = body.transform_point3(if arm { round(a) * r * 0.12 + Vec3::Z * r * 0.1 } else { bell(1.0, a, 1.0) });
            let down = (turn * Vec3::NEG_Z * 0.6 + Vec3::NEG_Z * 0.4).normalize();
            let out = turn * round(a);
            let parts = if arm { 22 } else { 16 };
            let path = |s: f32| {
                let wave = (TAU * (beats * t + own) - s * 7.5 + a).sin() * 0.05 + (TAU * (3.0 * t) - s * 4.0 + a * 2.0).cos() * 0.04;
                top + down * s * long + out * (wave * s + 0.05 * s * (1.0 - close)) + Vec3::Z * 0.035 * (1.0 - clock(0.25 + s * 0.3)) * s
            };
            for p in 0..parts {
                let (s, e) = (p as f32 / parts as f32, (p + 1) as f32 / parts as f32);
                if arm {
                    // Frilled: each piece is turned against the last.
                    let side = Quat::from_axis_angle(down, p as f32 * 1.1 + a) * out;
                    o.put(4, blade(path(s) - side * r * 0.1 * (1.0 - s), side, down, r * 0.34 * (1.05 - s), r * 0.2), (tag * 0.6 + s * 0.4).min(1.0));
                    o.put(3, rod(path(s), path(e), r * 0.045 * (1.1 - s)), tag);
                } else {
                    o.put(3, rod(path(s), path(e), 0.0052 * (1.15 - s)), tag);
                }
            }
        }
    }
    for _ in 0..120 {
        let (at, own) = (d.direction() * d.range(0.2, 1.0).cbrt(), d.range(0.0, TAU));
        let p = at + vec3((TAU * t + own).sin(), (TAU * t + own * 2.0).cos(), (TAU * t * 2.0 + own).sin()) * 0.03;
        o.put(5, ball(p * 0.95, d.range(0.002, 0.0055) * (0.7 + 0.3 * (TAU * t * 6.0 + own).sin())), own / TAU);
    }
}

// ---- Crystal cave ----

/// A hollow in the rock, open to the front, where crystals grow.
fn cave(o: &mut Layers, d: &mut Dice, t: f32) {
    let open = |n: Vec3| n.y > -0.32;
    for k in 0..520 {
        let n = all_around(k, 520);
        if open(n) {
            let (r, far) = (d.range(0.085, 0.14), d.range(0.9, 0.98));
            o.put(2, piece(n * far, d.turn(), vec3(r, r * d.range(0.7, 1.0), r)), d.range(0.0, 1.0));
        }
    }
    let many = d.count(52, 68);
    for k in 0..many {
        let n = loop {
            let n = (d.direction() + Vec3::Y * 0.25 - Vec3::Z * 0.12).normalize();
            if n.y > -0.2 {
                break n;
            }
        };
        let (begin, large) = (0.02 + 0.5 * d.range(0.0, 1.0), if k < 12 { d.range(0.45, 0.72) } else { d.range(0.16, 0.42) });
        let (layer, tag) = (d.pick(&[0, 0, 1]), d.range(0.0, 1.0));
        let (x, y) = n.any_orthonormal_pair();
        for c in 0..d.count(5, 11) {
            let out = (c as f32).sqrt() * 0.34;
            let a = c as f32 * 2.4 + tag * 6.0;
            let side = x * a.cos() + y * a.sin();
            let way = (-n + side * out * d.range(0.5, 0.9)).normalize();
            let long = large * (1.0 - 0.5 * out.min(1.0)) * d.range(0.7, 1.05);
            let g = ease(t, begin + 0.025 * c as f32, 0.34);
            let wide = long * d.range(0.1, 0.16) * (0.35 + 0.65 * g);
            let foot = n * 0.9 + side * large * 0.16 * out;
            let roll = d.range(0.0, TAU);
            if g > 0.0 {
                let body = long * g;
                let turn = Quat::from_rotation_arc(Vec3::Z, way) * Quat::from_rotation_z(roll);
                o.put(layer, piece(foot + way * body * 0.5, turn, vec3(wide, wide, body * 0.5)), tag);
            }
        }
    }
    // Motes of light, brighter once the crystals stand.
    for _ in 0..130 {
        let (at, own, speed) = (d.direction() * d.range(0.05, 0.75), d.range(0.0, TAU), d.count(1, 3) as f32);
        let p = at + vec3((TAU * t * speed + own).sin(), (TAU * t * speed + own).cos(), (TAU * t + own).sin()) * 0.06;
        let lit = 0.3 + 0.7 * ease(t, 0.2, 0.6);
        o.put(3, ball(p, d.range(0.003, 0.009) * lit * (0.6 + 0.4 * (TAU * t * 9.0 + own).sin())), own / TAU);
    }
}

// ---- 3D kolam ----

/// The turns of a cube (24), or of a football (60), and the axes of them with
/// how often each looks the same in one round. The first axis is the Y axis, so
/// that the finest view is from the front.
fn turns(football: bool) -> (Vec<Quat>, Vec<(Vec3, i32)>) {
    let gold = (1.0 + 5.0f32.sqrt()) / 2.0;
    let five = vec3(0.0, 1.0, gold).normalize();
    let front = if football { Quat::from_rotation_arc(five, Vec3::Y) } else { Quat::IDENTITY };
    let corner = front * Vec3::ONE.normalize();
    let fold = if football { 5 } else { 4 };
    let third = Quat::from_axis_angle(corner, TAU / 3.0);
    let other = Quat::from_rotation_y(TAU / fold as f32);
    let mut all = vec![Quat::IDENTITY];
    let mut i = 0;
    while i < all.len() {
        for g in [third, other] {
            let new = (g * all[i]).normalize();
            if all.iter().all(|q| q.dot(new).abs() < 0.999) {
                all.push(new);
            }
        }
        i += 1;
    }
    let mut axes = vec![(Vec3::Y, fold), (corner, 3)];
    if !football {
        axes.push((vec3(1.0, 1.0, 0.0).normalize(), 2));
    }
    (all, axes)
}

/// One line that closes, and how often and where it is repeated.
struct Loops {
    line: Vec<Vec3>,
    places: Vec<glam::Mat3>,
    /// Half of what is free between two strands.
    room: f32,
}

impl Loops {
    /// A line that winds round an axis the whole figure is symmetrical about,
    /// and looks the same upside down. So few copies of it make all sides alike.
    fn new(d: &mut Dice, group: &[Quat], axis: Vec3, fold: i32, radius: f32) -> Self {
        let half_turn = group.iter().filter(|q| q.w.abs() < 1e-3).map(|q| q.xyz().normalize()).find(|a| a.dot(axis).abs() < 1e-3);
        let x = half_turn.unwrap_or_else(|| axis.any_orthonormal_vector());
        let base = glam::Mat3::from_cols(x, axis.cross(x), axis);
        let mut places: Vec<glam::Mat3> = vec![];
        for g in group {
            let m = glam::Mat3::from_quat(*g) * base;
            if places.iter().all(|p| p.z_axis.dot(m.z_axis).abs() < 0.999) {
                places.push(m);
            }
        }
        let gcd = |mut a: i32, mut b: i32| {
            while b != 0 {
                (a, b) = (b, a % b);
            }
            a
        };
        // Of a few that chance offers, the one whose strands keep farthest apart.
        let mut best = Loops { line: vec![], places: vec![], room: -1.0 };
        for _ in 0..70 {
            let waves = fold * if fold < 4 { d.pick(&[1, 2, 2, 3]) } else { d.pick(&[1, 1, 2]) };
            let rounds = d.pick(&[1, 1, 2, 2, 3]);
            if gcd(waves, rounds) != 1 {
                continue;
            }
            // It runs on a ball: how far up and down, how wide its loops are,
            // and how deep it dives below the others.
            let (up, up2) = (d.range(0.35, 0.95), d.range(-0.15, 0.15));
            // More than half a step back at every turn makes it a round loop.
            let (sway, sway2) = (d.range(-0.3, 0.3) / waves as f32, rounds as f32 / waves as f32 * d.range(0.7, 1.7));
            let (deep, deep2) = (d.range(-0.13, 0.13), d.range(-0.13, 0.13));
            // As many steps to each wave, so that the copies fit exactly.
            let steps = ((60 * rounds + 24 * waves).min(280) / waves * waves) as usize;
            let mut line: Vec<Vec3> = (0..steps)
                .map(|i| {
                    let u = i as f32 / steps as f32 * TAU;
                    let w = u * waves as f32;
                    let high = up * w.sin() + up2 * (2.0 * w).sin();
                    let side = round(u * rounds as f32 + sway * w.sin() + sway2 * (2.0 * w).sin());
                    (side * high.cos() + Vec3::Z * high.sin()) * (1.0 + deep * w.cos() + deep2 * (2.0 * w).cos())
                })
                .collect();
            let far = line.iter().map(|p| p.length()).fold(0.1, f32::max);
            line.iter_mut().for_each(|p| *p *= radius / far);
            let some: Vec<Vec3> = line.iter().step_by(line.len().div_ceil(80)).copied().collect();
            let mut near = f32::MAX;
            for (n, m) in places.iter().enumerate() {
                let m = places[0].transpose() * *m;
                for (j, q) in some.iter().enumerate() {
                    let q = m * *q;
                    for (i, p) in some.iter().enumerate() {
                        let apart = i.abs_diff(j).min(some.len() - i.abs_diff(j));
                        if n > 0 || apart as f32 > some.len() as f32 / (rounds * 4).max(waves) as f32 {
                            near = near.min(p.distance_squared(q));
                        }
                    }
                }
            }
            let room = near.sqrt() * 0.5;
            if room > best.room {
                best = Loops { line, places: places.clone(), room };
            }
        }
        best
    }
}

/// Thick lines drawn through space, alike from all sides.
fn kolam(o: &mut Layers, d: &mut Dice, t: f32) {
    // Found once, as it takes many tries.
    static LAST: Mutex<Vec<(u64, Arc<Loops>)>> = Mutex::new(vec![]);
    let key = d.0;
    let lock = || LAST.lock().unwrap_or_else(|e| e.into_inner());
    let found = lock().iter().find(|k| k.0 == key).map(|k| k.1.clone());
    let loops = found.unwrap_or_else(|| {
        let (group, axes) = turns(d.chance(0.45));
        let (axis, fold) = d.pick(&axes);
        let made = Arc::new(Loops::new(d, &group, axis, fold, 0.9));
        let mut last = lock();
        if last.len() >= 24 {
            last.remove(0);
        }
        last.push((key, made.clone()));
        made
    });
    let wide = (loops.room * 0.86).clamp(0.02, 0.065);
    let (steps, strands) = (loops.line.len(), loops.places.len());
    for (n, place) in loops.places.iter().enumerate() {
        // One line by itself, then all the others together.
        let (from, takes) = if n == 0 { (0.0, 0.45) } else { (0.42, 0.5) };
        let drawn = ease(t, from, takes) * steps as f32;
        if drawn <= 0.0 {
            continue;
        }
        let tag = n as f32 / (strands - 1).max(1) as f32;
        let at = |i: usize| *place * loops.line[i % steps];
        for i in 0..(drawn.ceil() as usize).min(steps) {
            let (a, b) = (at(i), at(i).lerp(at(i + 1), (drawn - i as f32).min(1.0)));
            o.put(0, rod(a, b, wide), tag);
            o.put(1, ball(b, wide), tag);
            if i == 0 {
                o.put(1, ball(a, wide), tag);
            }
        }
        // A light goes ahead of it.
        let whole = drawn as usize;
        let light = 1.0 - ease(t, from + takes * 0.96, takes * 0.08);
        o.put(2, ball(at(whole).lerp(at(whole + 1), drawn.fract()), wide * 1.5 * light), 0.5);
    }
}

// ---- As scenes ----

/// One layer: what its pieces look like.
struct Coat {
    kind: ShapeKind,
    faces: f32,
    colors: [Rgb; 3],
    shine: f32,
    petal: Petal,
}

fn coat(kind: ShapeKind, faces: f32, colors: [Tint; 3]) -> Coat {
    Coat { kind, faces, colors: colors.map(Tint::rgb), shine: 0.0, petal: Petal::default() }
}

impl Coat {
    fn shines(self, shine: f32) -> Self {
        Self { shine, ..self }
    }
    fn petal(self, petal: Petal) -> Self {
        Self { petal, ..self }
    }
}

const fn tint(h: f32, s: f32, v: f32) -> Tint {
    Tint { h, s, v }
}

/// How the camera looks at a world, and for how long.
struct Show {
    elevation: f32,
    /// 0 is straight from the front.
    azimuth: f32,
    /// How much of the ball fills the picture.
    near: f32,
    seconds: f32,
    /// How far it goes round and up while everything happens.
    turns: f32,
    climbs: f32,
    /// Looks a little higher or lower than the centre.
    height: f32,
    back: [Tint; 2],
}

/// A world as a scene of its own.
pub fn scene(world: World, seed: u64, colours: Colours, picture: Option<(u32, u32)>) -> Project {
    use ShapeKind as K;
    let d = &mut Dice(mix(seed ^ (world as u64) << 32 ^ 0x5CE7E));
    let chance = Chance { seed: (d.next() >> 32) as u32, world, size: 1.0, ..Chance::default() };
    // Powder, wings and corals want more than shades of one colour.
    let many = colours == Colours::Any && matches!(world, World::Rangoli | World::Butterflies | World::Reef | World::Kolam);
    let c = paints(d, if many { Colours::Many } else { colours }, 6);
    let three = [c[0], c[1], c[2]];
    let other = [c[3], c[4], c[5]];
    let white = tint(0.0, 0.0, 1.0);
    let way = d.sign();
    let flat = Petal { cup: 0.15, curl: 0.0, thickness: 0.03, ..Petal::default() };
    let night = |h: f32, v: f32| [tint(h, 0.6, v * 0.35), tint(h + 15.0, 0.55, v)];
    let fire = [tint(42.0, 0.6, 1.0), tint(34.0, 0.85, 1.0), tint(22.0, 1.0, 1.0)];
    let usual = Show { elevation: 22.0, azimuth: 0.0, near: 1.0, seconds: 20.0, turns: 0.5 * way, climbs: 0.0, height: 0.0, back: night(d.range(200.0, 280.0), 0.14) };
    let (coats, show): (Vec<Coat>, Show) = match world {
        World::Flower | World::Kaleidoscope | World::Planets => unreachable!("made elsewhere"),
        World::Rangoli => {
            let petal = Petal { tip: d.range(0.2, 1.0), widest: d.range(0.45, 0.7), foot: 0.25, markings: d.pick(&[Markings::Edges, Markings::Throat, Markings::Veins]), marking_color: c[3].shade(0.5).rgb(), marking_size: 0.5, cup: 0.3, ..flat };
            let floor = Tint { h: c[0].h + 170.0, s: 0.3, v: 0.1 };
            let coats = vec![
                coat(K::Capsule, 60.0, [white, c[1].shade(0.7), white]),
                coat(K::Sphere, 80.0, [white, c[2].shade(0.2), c[1]]),
                coat(K::Petal, 160.0, three).petal(petal),
                coat(K::Petal, 160.0, other).petal(Petal { marking_color: c[1].shade(0.3).rgb(), ..petal }),
                coat(K::Sphere, 200.0, [tint(18.0, 0.75, 0.55); 3]),
                coat(K::Sphere, 80.0, fire),
                coat(K::Cylinder, 300.0, [floor; 3]),
                coat(K::Sphere, 80.0, fire).shines(3.0),
                coat(K::Cylinder, 300.0, [c[4].shade(-0.35), c[2].shade(-0.45), c[5].shade(-0.3)]),
            ];
            (coats, Show { elevation: 78.0, near: 1.0, seconds: 20.0, turns: 0.25 * way, climbs: -42.0, back: night(floor.h, 0.08), ..usual })
        }
        World::Snow => {
            let h = d.range(188.0, 232.0);
            let ice = [tint(h, 0.06, 1.0), tint(h, 0.22, 1.0), tint(h + 12.0, 0.42, 1.0)];
            let coats = vec![coat(K::Prism, 20.0, ice).shines(0.25), coat(K::Prism, 20.0, ice).shines(0.25), coat(K::Prism, 20.0, ice).shines(0.15), coat(K::Octahedron, 20.0, ice).shines(0.7), coat(K::Cube, 12.0, [white; 3]).shines(0.5)];
            (coats, Show { elevation: 8.0, azimuth: -22.0 * way, turns: 0.12 * way, seconds: 16.0, near: 0.92, back: night(h + 20.0, 0.3), ..usual })
        }
        World::Fireworks => {
            let burst = |c: Tint| [Tint { s: c.s * 0.25, v: 1.0, ..c }, Tint { s: c.s.max(0.7), v: 1.0, ..c }, Tint { h: c.h + 20.0, s: 0.95, v: 0.85 }];
            let mut coats: Vec<Coat> = (0..4).map(|i| coat(K::Octahedron, 12.0, burst(c[i])).shines(2.6)).collect();
            coats.push(coat(K::Octahedron, 12.0, fire).shines(2.2));
            coats.push(coat(K::Sphere, 300.0, [white; 3]).shines(4.0));
            (coats, Show { elevation: 3.0, turns: 0.1 * way, near: 1.15, seconds: 22.0, back: night(d.range(215.0, 265.0), 0.12), ..usual })
        }
        World::Tree => {
            let bark = tint(d.range(18.0, 34.0), d.range(0.35, 0.6), d.range(0.3, 0.5));
            let (green, gold, red) = (tint(d.range(85.0, 115.0), 0.75, 0.75), tint(d.range(38.0, 50.0), 0.9, 1.0), tint(d.range(2.0, 20.0), 0.9, 0.85));
            let bloom = if colours == Colours::Any { tint(d.range(318.0, 350.0), d.range(0.1, 0.45), 1.0) } else { c[0].shade(0.3) };
            let leaf = Petal { tip: 1.0, widest: 0.45, foot: 0.12, markings: Markings::Stripe, marking_color: [235, 240, 190], marking_size: 0.14, curl: 20.0, ..flat };
            let coats = vec![
                coat(K::Capsule, 110.0, [bark, bark.shade(0.1), bark.shade(0.25)]),
                coat(K::Petal, 60.0, [green, gold, red]).petal(leaf),
                coat(K::Petal, 48.0, [bloom, bloom.shade(0.3), bloom.shade(-0.1)]).petal(Petal { tip: -0.3, widest: 0.65, ..flat }),
                coat(K::Sphere, 80.0, [tint(d.pick(&[5.0, 350.0, 28.0]), 0.85, 0.9), gold, gold]),
                coat(K::Capsule, 80.0, [white; 3]),
                coat(K::Sphere, 1300.0, [tint(100.0, 0.55, 0.52), tint(75.0, 0.45, 0.55), tint(210.0, 0.05, 1.0)]),
                coat(K::Petal, 30.0, [tint(95.0, 0.65, 0.75), tint(55.0, 0.6, 0.8), tint(60.0, 0.15, 0.95)]).petal(Petal { tip: 1.0, widest: 0.3, foot: 0.7, ..flat }),
            ];
            (coats, Show { elevation: 13.0, near: 1.12, height: -0.14, seconds: 26.0, turns: 0.6 * way, back: [tint(205.0, 0.25, 0.62), tint(212.0, 0.5, 0.42)], ..usual })
        }
        World::Galaxy => {
            let (old, young) = (tint(d.range(28.0, 48.0), 0.5, 1.0), if colours == Colours::Any { tint(d.range(195.0, 235.0), 0.5, 1.0) } else { c[0] });
            let cloud = if colours == Colours::Any { tint(d.range(300.0, 345.0), 0.65, 1.0) } else { c[1] };
            let coats = vec![
                coat(K::Sphere, 400.0, [old.shade(0.7); 3]).shines(2.6),
                coat(K::Octahedron, 12.0, [old.shade(0.5), old, Tint { h: old.h - 12.0, s: 0.7, ..old }]).shines(1.5),
                coat(K::Octahedron, 12.0, [old.shade(0.3), white, young]).shines(1.3),
                coat(K::Sphere, 20.0, [cloud, Tint { h: cloud.h + 25.0, ..cloud }, young]).shines(0.9),
                coat(K::Octahedron, 12.0, [old, white, young]).shines(1.0),
            ];
            (coats, Show { elevation: d.range(38.0, 58.0), turns: 0.35 * way, near: 1.12, seconds: 24.0, back: [tint(240.0, 0.7, 0.012), tint(250.0, 0.6, 0.035)], ..usual })
        }
        World::Clockwork => {
            let (brass, steel, copper) = (tint(42.0, 0.62, 0.9), tint(210.0, 0.1, 0.8), tint(18.0, 0.62, 0.85));
            let metals = if colours == Colours::Any { [brass, steel, copper] } else { [c[0], c[1].shade(0.3), c[2]] };
            let coats = vec![
                coat(K::Cube, 12.0, metals),
                coat(K::Ring, 300.0, metals),
                coat(K::Cylinder, 150.0, metals.map(|m| m.shade(-0.12))),
                coat(K::Sphere, 80.0, [tint(350.0, 0.85, 0.8), brass, brass.shade(0.4)]),
                coat(K::Cylinder, 200.0, [brass, steel, copper]),
            ];
            (coats, Show { elevation: 12.0, azimuth: -28.0 * way, turns: 0.15 * way, near: 0.97, seconds: 24.0, back: night(d.range(15.0, 40.0), 0.14), ..usual })
        }
        World::City => {
            let wall = if colours == Colours::Any { tint(d.range(205.0, 250.0), 0.3, 0.42) } else { c[0].shade(-0.3) };
            let walls = [wall, Tint { h: wall.h + 15.0, v: wall.v * 1.35, ..wall }, Tint { s: wall.s * 0.5, v: wall.v * 1.7, ..wall }];
            let coats = vec![
                coat(K::Cube, 12.0, walls),
                coat(K::Cube, 12.0, [tint(40.0, 0.65, 1.0), tint(48.0, 0.4, 1.0), tint(205.0, 0.3, 1.0)]).shines(1.6),
                coat(K::Pyramid, 12.0, walls.map(|w| w.shade(0.3))),
                coat(K::Cylinder, 300.0, [tint(wall.h, 0.3, 0.12), tint(wall.h, 0.2, 0.3), tint(wall.h, 0.2, 0.3)]),
                coat(K::Cone, 40.0, [tint(140.0, 0.6, 0.4), tint(115.0, 0.6, 0.5), tint(90.0, 0.6, 0.5)]),
                coat(K::Cube, 12.0, [tint(0.0, 0.9, 1.0), white, tint(50.0, 0.2, 1.0)]).shines(2.2),
                coat(K::Cylinder, 120.0, walls.map(|w| w.shade(0.2))),
                coat(K::Sphere, 40.0, [tint(0.0, 0.9, 1.0); 3]).shines(3.5),
            ];
            (coats, Show { elevation: 24.0, near: 1.08, seconds: 20.0, turns: 0.5 * way, height: -0.05, back: [tint(wall.h + 60.0, 0.5, 0.2), tint(wall.h, 0.7, 0.07)], ..usual })
        }
        World::Castle => {
            let stone = tint(d.range(25.0, 50.0), d.range(0.06, 0.22), 0.74);
            let stones = [stone.shade(-0.25), stone, stone.shade(0.3)];
            let roof = c[0].shade(-0.1);
            let coats = vec![
                coat(K::Cube, 12.0, stones),
                coat(K::Cylinder, 100.0, stones),
                coat(K::Cone, 100.0, [roof; 3]),
                coat(K::Cube, 12.0, [tint(42.0, 0.6, 1.0); 3]).shines(1.8),
                coat(K::Cube, 12.0, [c[1]; 3]),
                coat(K::Sphere, 1300.0, [tint(105.0, 0.5, 0.5), tint(95.0, 0.5, 0.5), tint(85.0, 0.5, 0.5)]),
                coat(K::Cube, 12.0, [tint(26.0, 0.6, 0.35), tint(35.0, 0.2, 0.6), tint(26.0, 0.6, 0.35)]),
                coat(K::Cone, 50.0, [tint(145.0, 0.55, 0.32), tint(125.0, 0.55, 0.38), tint(100.0, 0.55, 0.42)]),
            ];
            (coats, Show { elevation: 20.0, near: 1.0, turns: 0.5 * way, seconds: 20.0, height: -0.1, azimuth: -190.0 * way, back: [tint(30.0, 0.35, 0.8), tint(212.0, 0.5, 0.5)], ..usual })
        }
        World::Butterflies => {
            let dark = tint(c[0].h, 0.5, 0.1);
            let wing = Petal { tip: -0.15, widest: d.range(0.66, 0.8), foot: 0.14, markings: Markings::Edges, marking_color: dark.rgb(), marking_size: d.range(0.3, 0.6), thickness: 0.014, cup: 0.05, curl: 8.0, ruffle: 0.25, ..flat };
            let coats = vec![
                coat(K::Petal, 420.0, three).petal(wing),
                coat(K::Petal, 420.0, [c[1], c[2], c[0]]).petal(Petal { ruffle: 0.6, markings: d.pick(&[Markings::Edges, Markings::Tips]), ..wing }),
                coat(K::Capsule, 120.0, [dark, dark, dark]),
                coat(K::Cylinder, 60.0, [dark, c[4].shade(0.2), white]),
                coat(K::Capsule, 40.0, [dark; 3]),
            ];
            (coats, Show { elevation: 30.0, turns: 0.35 * way, near: 1.15, seconds: 20.0, back: [tint(c[0].h + 170.0, 0.18, 0.88), tint(c[0].h + 190.0, 0.35, 0.7)], ..usual })
        }
        World::Reef => {
            let sea = d.range(188.0, 212.0);
            let green = tint(d.range(95.0, 150.0), 0.7, 0.55);
            let coats = vec![
                coat(K::Capsule, 60.0, three),
                coat(K::Ring, 100.0, [c[1], c[3], c[0]]),
                coat(K::Sphere, 80.0, [c[2].shade(-0.1), c[4], c[1].shade(0.2)]),
                coat(K::Petal, 40.0, [green, tint(green.h - 25.0, 0.7, 0.65), tint(green.h + 25.0, 0.7, 0.5)]).petal(Petal { tip: 0.8, ..flat }),
                coat(K::Capsule, 50.0, [c[5], c[5].shade(0.3), c[3].shade(0.6)]),
                coat(K::Sphere, 60.0, [green.shade(-0.2), white, tint(0.0, 0.0, 0.03)]),
                coat(K::Sphere, 300.0, [tint(38.0, 0.9, 1.0), tint(205.0, 0.8, 1.0), c[0]]),
                coat(K::Sphere, 1300.0, [tint(42.0, 0.35, 0.75); 3]),
                coat(K::Icosahedron, 20.0, [tint(sea + 15.0, 0.2, 0.35), tint(30.0, 0.2, 0.45), tint(300.0, 0.15, 0.4)]),
                coat(K::Petal, 60.0, [tint(22.0, 0.95, 1.0), tint(48.0, 0.9, 1.0), c[1]]).petal(flat),
            ];
            (coats, Show { elevation: 16.0, near: 1.05, turns: 0.5 * way, seconds: 24.0, height: -0.08, back: [tint(sea + 15.0, 0.85, 0.22), tint(sea, 0.7, 0.6)], ..usual })
        }
        World::Jellyfish => {
            let soft = |c: Tint| Tint { s: c.s * 0.65, v: 1.0, ..c };
            let bells = [soft(c[0]), soft(c[1]), soft(c[2]).shade(0.3)];
            let coats = vec![
                coat(K::Sphere, 80.0, bells).shines(0.45),
                coat(K::Torus, 300.0, [soft(c[3]), soft(c[4]), soft(c[5])]).shines(1.1),
                coat(K::Sphere, 80.0, bells.map(|b| b.shade(0.5))).shines(0.9),
                coat(K::Capsule, 40.0, bells.map(|b| b.shade(0.2))).shines(0.5),
                coat(K::Petal, 60.0, [soft(c[1]), soft(c[2]), soft(c[0])].map(|b| b.shade(0.35))).petal(Petal { ruffle: 0.8, foot: 0.6, tip: 0.0, ..flat }).shines(0.35),
                coat(K::Octahedron, 12.0, [tint(180.0, 0.4, 1.0), white, soft(c[3])]).shines(1.5),
            ];
            (coats, Show { elevation: -4.0, turns: 0.3 * way, near: 1.0, seconds: 24.0, back: night(d.range(205.0, 245.0), 0.24), ..usual })
        }
        World::Kolam => {
            let line = [c[0], c[1], c[2]].map(|c| c.shade(0.1));
            let coats = vec![coat(K::Cylinder, 64.0, line), coat(K::Sphere, 80.0, line), coat(K::Sphere, 80.0, [white; 3]).shines(3.0)];
            // Once round, with the pause at the end, until it faces the camera.
            (coats, Show { elevation: 28.0, climbs: -28.0, turns: 22.0 / 26.0 * way, near: 1.02, seconds: 22.0, back: night(c[0].h + 180.0, 0.12), ..usual })
        }
        World::Cave => {
            let rock = tint(c[0].h + 180.0, 0.25, 0.16);
            let deep = |c: Tint| [Tint { s: c.s.max(0.6), ..c }, Tint { h: c.h + 18.0, s: c.s * 0.8, v: 1.0 }, Tint { h: c.h - 18.0, ..c }.shade(0.4)];
            let (one, two) = (deep(c[0]), deep(c[1]));
            let coats = vec![
                coat(K::Crystal, 20.0, one).shines(0.35),
                coat(K::Crystal, 20.0, two).shines(0.35),
                coat(K::Icosahedron, 20.0, [rock, rock.shade(0.12), Tint { h: rock.h + 30.0, ..rock }]),
                coat(K::Octahedron, 12.0, [white, c[2].shade(0.5), c[3].shade(0.5)]).shines(2.5),
            ];
            (coats, Show { elevation: 6.0, azimuth: -14.0 * way, turns: 0.08 * way, near: 1.0, seconds: 18.0, back: night(c[0].h + 200.0, 0.05), ..usual })
        }
    };
    let wide = REACH * 2.0;
    let count = coats.len() as i32;
    let parts = coats.into_iter().enumerate().map(|(i, c)| {
        let shape = Shape {
            kind: c.kind,
            size_x: wide,
            size_y: wide,
            size_z: wide,
            faces: c.faces,
            shine: c.shine,
            petal: c.petal,
            structure: StructureKind::Scenery,
            structure_depth: 6,
            chance: Chance { share: i as i32, shares: count, ..chance },
            ..Shape::default()
        };
        alone(shape, c.colors)
    });
    let mut p = stage(parts.collect());
    let m = &mut p.material;
    (m.ambient, m.diffuse, m.specular, m.gloss, m.rim) = (0.34, 1.6, 0.35, 0.6, 0.15);
    match world {
        World::Snow => (m.specular, m.gloss, m.rim, m.glow) = (0.9, 0.85, 0.7, 0.25),
        World::Fireworks | World::Galaxy => m.glow = 0.8,
        World::Rangoli | World::City => m.glow = 0.3,
        World::Jellyfish => (m.rim, m.glow) = (0.6, 0.6),
        World::Cave => (m.specular, m.gloss, m.rim, m.glow) = (1.0, 0.9, 0.5, 0.45),
        World::Clockwork => (m.specular, m.gloss, m.diffuse, m.ambient) = (1.4, 0.75, 2.5, 0.42),
        World::Tree | World::Castle | World::Reef => (m.diffuse, m.ambient) = (2.0, 0.46),
        World::Kolam => (m.specular, m.gloss, m.rim, m.diffuse) = (0.9, 0.8, 0.4, 2.0),
        World::Butterflies => (m.ambient, m.specular) = (0.5, 0.25),
        _ => {}
    }
    p.view.background_color = show.back[0].rgb();
    p.view.background_top = show.back[1].rgb();
    if world == World::Kolam {
        // The far side steps back behind the near one.
        p.view.fog = 0.55;
    }
    if let Some((w, h)) = picture {
        (p.view.render_width, p.view.render_height) = (w as f32, h as f32);
    }
    p.camera = Camera { elevation: show.elevation, azimuth: show.azimuth - 90.0, fov: 38.0, center_z: show.height * REACH, ..Camera::default() };
    p.camera.distance = distance(&p, REACH) / show.near;
    let camera = CameraMotion { yaw_turns: show.turns, pitch_delta: show.climbs, ..CameraMotion::default() };
    run(&mut p, show.seconds, 360.0, camera);
    if world.ends() {
        // A moment to look at what has come about.
        run(&mut p, 4.0, 360.0 * 4.0 / show.seconds, CameraMotion { yaw_turns: show.turns * 4.0 / show.seconds, ..CameraMotion::default() });
    } else {
        p.animation.seamless_loop = show.turns.fract() == 0.0;
    }
    p.sanitize();
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    fn new_ones() -> impl Iterator<Item = World> {
        World::ALL.into_iter().map(|w| w.0).filter(|w| !matches!(w, World::Flower | World::Kaleidoscope | World::Planets))
    }

    #[test]
    fn everything_stays_in_the_ball_and_every_layer_shows() {
        for world in new_ones() {
            for seed in 0..12 {
                let layers = scene(world, seed, Colours::Any, None).objects.len() + 1;
                let mut shown = [0; LAYERS];
                let mut all = 0;
                for t in [0.0, 0.13, 0.4, 0.6, 0.7, 0.9, 1.0, 1.2] {
                    let m = moment(world, seed as u32, 6, t);
                    for (i, layer) in m.0.iter().enumerate() {
                        shown[i] += layer.len();
                        all += layer.len();
                        for (a, tag) in layer {
                            assert!(a.is_finite() && (0.0..=1.0).contains(tag), "{world:?} {seed} layer {i} at {t}");
                            assert!(a.translation.length() < 1.25, "{world:?} {seed} layer {i} at {t}: {}", a.translation);
                        }
                    }
                    assert_eq!(m.0, moment(world, seed as u32, 6, t).0, "{world:?}");
                }
                assert!(shown[layers..].iter().all(|n| *n == 0), "{world:?} has more pieces than coats: {shown:?}");
                assert!(all > 800 && all < 8 * 30_000, "{world:?} {seed}: {all}");
            }
        }
    }

    #[test]
    fn worlds_without_an_end_close() {
        for world in new_ones().filter(|w| !w.ends()) {
            for seed in 0..8 {
                let (a, b) = (moment(world, seed, 6, 0.0), moment(world, seed, 6, 1.0));
                for (i, (a, b)) in a.0.iter().zip(&b.0).enumerate() {
                    assert!(a.len().abs_diff(b.len()) <= a.len() / 10 + 2, "{world:?} {seed} layer {i}: {} {}", a.len(), b.len());
                    if a.len() == b.len() {
                        let far = a.iter().zip(b).map(|(a, b)| a.0.translation.distance(b.0.translation)).fold(0.0, f32::max);
                        assert!(far < 0.01, "{world:?} {seed} layer {i}: {far}");
                    }
                }
            }
        }
    }

    #[test]
    fn growing_worlds_begin_with_little_and_then_rest() {
        for world in new_ones().filter(|w| w.ends()) {
            let count = |t: f32| moment(world, 5, 6, t).0.iter().map(Vec::len).sum::<usize>();
            assert!(count(0.02) * 2 < count(1.0) || world == World::Cave, "{world:?} {} {}", count(0.02), count(1.0));
        }
    }

    #[test]
    fn a_clockwork_has_many_wheels() {
        for seed in 0..20 {
            let m = moment(World::Clockwork, seed, 6, 0.137);
            assert!(m.0[2].len() >= 8, "{seed}: {}", m.0[2].len());
        }
    }

    #[test]
    fn a_kolam_is_alike_from_all_sides() {
        assert_eq!((turns(false).0.len(), turns(true).0.len()), (24, 60));
        for seed in 0..12 {
            let points: Vec<Vec3> = moment(World::Kolam, seed, 6, 1.0).0[1].iter().map(|p| p.0.translation.into()).collect();
            let same = |g: &Quat| points.iter().step_by(7).all(|p| points.iter().any(|q| q.distance(*g * *p) < 0.002));
            let football = d_football(seed);
            assert!(turns(football).0.iter().step_by(5).all(same), "{seed}");
        }
    }

    /// Which of the two symmetries this one drew.
    fn d_football(seed: u32) -> bool {
        Dice(mix(seed as u64 ^ (World::Kolam as u64) << 40 ^ 0x5CE4E)).chance(0.45)
    }
}
