//! Where the pieces of a scattered copy are. The graphics card does the same in
//! `scene.wgsl`; this is for sorting them and for saving 3D models. Keep the
//! two alike.

use crate::ifs::Instance;
use crate::project::{Scatter, ScatterWay, Transform};
use glam::{Quat, UVec3, Vec2, Vec3, uvec3, vec3};
use std::f32::consts::TAU;

/// How one piece has left its place.
pub struct Flight {
    pub shift: Vec3,
    pub scale: f32,
    pub turn: Quat,
}

fn chance(v: UVec3) -> Vec3 {
    let mix = |v: UVec3| {
        let x = v.x.wrapping_add(v.y.wrapping_mul(v.z));
        let y = v.y.wrapping_add(v.z.wrapping_mul(x));
        let z = v.z.wrapping_add(x.wrapping_mul(y));
        uvec3(x, y, z)
    };
    let step = |a: u32| a.wrapping_mul(1664525).wrapping_add(1013904223);
    let v = mix(uvec3(step(v.x), step(v.y), step(v.z)));
    let v = mix(uvec3(v.x ^ v.x >> 16, v.y ^ v.y >> 16, v.z ^ v.z >> 16));
    vec3((v.x >> 8) as f32, (v.y >> 8) as f32, (v.z >> 8) as f32) / 16777216.0
}

/// How far a copy has come apart, and in what way.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Apart {
    /// From 0 for whole to 1.
    pub much: f32,
    pub flight: Scatter,
    /// Another way the pieces are changing over to, and how far they have.
    pub then: Option<(Scatter, f32)>,
}

impl Apart {
    pub fn of(t: &Transform) -> Self {
        match t.flew.filter(|_| t.veered < 1.0) {
            Some(old) => Self { much: t.scatter, flight: old, then: Some((t.flight(), t.veered)) },
            None => Self { much: t.scatter, flight: t.flight(), then: None },
        }
    }

    /// Of a copy and what carries it, the one that has gone further.
    pub fn or_more(self, other: Self) -> Self {
        if other.much > self.much { other } else { self }
    }

    /// The three rows of [`Instance`] about it, for a form with this middle and
    /// size. `rounds` is how often the pieces have drifted around.
    pub fn rows(&self, (middle, wide): (Vec3, f32), seed: u32, grain: f32, rounds: f32) -> [[f32; 4]; 3] {
        // What falls needs the ground instead of the middle.
        let height = |s: &Scatter| if s.way == ScatterWay::Fall { middle.z - wide } else { middle.z };
        let s = &self.flight;
        let veer = self.then.map_or([0.0; 4], |(s, much)| [s.way as u32 as f32 + much.clamp(1e-3, 0.999), wide * s.reach, height(&s), s.grain * grain]);
        [[self.much, (seed * 8 + s.way as u32) as f32, wide * s.reach, rounds], [middle.x, middle.y, height(s), s.grain * grain], veer]
    }
}

/// The flight of a piece whose place is `at`.
pub fn flight(i: &Instance, at: Vec3, piece: u32) -> Flight {
    let [amount, code, wide, cycles] = i.burst;
    let [cx, cy, cz, grain] = i.middle;
    let seed = code as u32 >> 3;
    let now = one_way(amount, cycles, code as u32 & 7, wide, vec3(cx, cy, cz), grain, at, seed, piece);
    let [other, wide, cz, grain] = i.veer;
    let axis = (chance(uvec3(piece, seed, 2)) * 2.0 - 1.0 + 1e-4).normalize();
    let done = |(shift, scale, angle)| Flight { shift, scale, turn: Quat::from_axis_angle(axis, angle) };
    if other <= 0.0 {
        return done(now);
    }
    let then = one_way(amount, cycles, other as u32, wide, vec3(cx, cy, cz), grain, at, seed, piece);
    let much = other.fract();
    let mix = |a: f32, b: f32| a + (b - a) * much;
    done((now.0.lerp(then.0, much), mix(now.1, then.1), mix(now.2, then.2)))
}

/// How far a piece is off in one way of flying, its size, and how far it has
/// turned.
#[allow(clippy::too_many_arguments)]
fn one_way(amount: f32, cycles: f32, way: u32, wide: f32, middle: Vec3, grain: f32, at: Vec3, seed: u32, piece: u32) -> (Vec3, f32, f32) {
    let h = chance(uvec3(piece, seed, 1));
    let g = chance(uvec3(piece, seed, 2));
    let u = h * 2.0 - 1.0;
    let from = at - middle;
    let wind = vec3(0.93, 0.28, 0.24);
    let order = match way {
        0 => h.x,
        1 => 0.5 * h.x + 0.5 * (from.length() / wide).clamp(0.0, 1.0),
        2 => 0.3 * h.x + 0.7 * (0.5 - 0.5 * from.dot(wind) / wide).clamp(0.0, 1.0),
        _ => 0.3 * h.x + 0.7 * (from.z / (2.0 * wide)).clamp(0.0, 1.0),
    };
    let t = (amount * 1.6 - order * 0.6).clamp(0.0, 1.0);
    let t = t * t * (3.0 - 2.0 * t);
    let turn = cycles * TAU;
    let often = 1.0 + (g.x * 3.0).floor();
    let drift = (Vec3::splat(turn * often) + u * 3.0).map(f32::sin) * wide * 0.05 * t;
    let shift = match way {
        0 => {
            let out = (from + u * 0.25 * wide + 1e-6).normalize();
            (out * (0.35 + h.y) + u * 0.3) * wide * t + drift
        }
        1 => {
            let flat = Vec2::new(u.x, u.y);
            let p = from.truncate() + flat / flat.length().max(1e-3) * wide * 0.4 * t;
            let (sin, cos) = (t * (2.5 + 2.5 * h.x) + t * turn * (1.0 + (g.x > 0.5) as u32 as f32)).sin_cos();
            let p = Vec2::new(p.x * cos - p.y * sin, p.x * sin + p.y * cos) * (1.0 + t * (0.3 + 0.9 * h.y));
            (p - from.truncate()).extend(u.z * wide * 0.5 * t) + drift
        }
        2 => {
            let ripple = (t * 5.0 + h.z * 6.0).sin() * wide * 0.12 * t;
            (wind * (0.5 + 1.6 * h.y) + u * vec3(0.35, 0.35, 0.45)) * wide * t + vec3(0.0, ripple, ripple) + drift
        }
        _ => vec3(u.x * 0.35 * wide * t, u.y * 0.35 * wide * t, h.z * h.z * wide * 0.12 * t - from.z * t * t),
    };
    let spin = t * (2.0 + 6.0 * g.y) + if way == 3 { 0.0 } else { t * turn * often };
    (shift, 1.0 + (grain - 1.0) * t, spin)
}

/// Move the corners of a piece along.
pub fn moved(i: &Instance, t: [Vec3; 3], piece: u32) -> [Vec3; 3] {
    if i.burst[0] <= 0.0 {
        return t;
    }
    let middle = (t[0] + t[1] + t[2]) / 3.0;
    let f = flight(i, middle, piece);
    t.map(|p| middle + f.shift + f.turn * (p - middle) * f.scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pieces_leave_and_return() {
        for way in 0..4u32 {
            let at = |amount: f32, cycles: f32| {
                let i = Instance { rows: [[0.0; 4]; 3], color: [0.0; 4], accent: [0.0; 4], left: [1.0, 0.0, 0.0, 0.0], burst: [amount, (9 * 8 + way) as f32, 2.0, cycles], middle: [0.0, 0.0, 0.0, 0.5], veer: [0.0; 4], surface: [0.0; 4] };
                (0..200).map(|n| flight(&i, vec3(1.0, 0.5, 0.8), n)).collect::<Vec<_>>()
            };
            assert!(at(1e-6, 0.3).iter().all(|f| f.shift.length() < 1e-3 && (f.scale - 1.0).abs() < 1e-3), "{way}");
            let gone = at(1.0, 0.0);
            assert!(gone.iter().all(|f| f.shift.is_finite() && f.shift.length() < 8.0 && f.scale == 0.5), "{way}");
            assert!(gone.iter().map(|f| f.shift.length()).sum::<f32>() / 200.0 > 0.6, "{way}");
            // Whatever drifts is back where it began after whole rounds.
            assert!(gone.iter().zip(at(1.0, 2.0)).all(|(a, b)| a.shift.distance(b.shift) < 1e-2), "{way}");
        }
    }
    #[test]
    fn a_change_of_way_begins_and_ends_without_a_jump() {
        let form = (vec3(1.0, 2.0, 3.0), 2.5);
        let of = |way, reach, grain| Scatter { way, reach, grain };
        for (a, b) in [(ScatterWay::Burst, ScatterWay::Fall), (ScatterWay::Fall, ScatterWay::Swirl), (ScatterWay::Swirl, ScatterWay::Wind)] {
            let (a, b) = (of(a, 0.6, 0.9), of(b, 1.4, 0.3));
            let fly = |apart: Apart, n: u32| {
                let [burst, middle, veer] = apart.rows(form, 77, 1.0, 0.4);
                flight(&Instance { rows: [[0.0; 4]; 3], color: [0.0; 4], accent: [0.0; 4], burst, middle, veer, surface: [0.0; 4], left: [1.0, 0.0, 0.0, 0.0] }, vec3(1.5, 2.5, 3.8), n)
            };
            let plain = |flight| Apart { much: 0.8, flight, then: None };
            let veering = |much| Apart { then: Some((b, much)), ..plain(a) };
            for n in 0..100 {
                let near = |x: Flight, y: Flight, most: f32| x.shift.distance(y.shift) < most && (x.scale - y.scale).abs() < most && x.turn.angle_between(y.turn) < most * 2.0;
                assert!(near(fly(veering(0.0), n), fly(plain(a), n), 0.02), "{a:?} {n}");
                assert!(near(fly(veering(1.0), n), fly(plain(b), n), 0.02), "{b:?} {n}");
            }
            let far = (0..100).map(|n| fly(plain(a), n).shift.distance(fly(plain(b), n).shift)).sum::<f32>() / 100.0;
            assert!(far > 0.3, "these ways are hardly different: {far}");
        }
    }
}
