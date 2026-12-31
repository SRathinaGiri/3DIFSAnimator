//! Where the pieces of a scattered copy are. The graphics card does the same in
//! `scene.wgsl`; this is for sorting them and for saving 3D models. Keep the
//! two alike.

use crate::ifs::Instance;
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

/// The flight of a piece whose place is `at`.
pub fn flight(i: &Instance, at: Vec3, piece: u32) -> Flight {
    let [amount, code, wide, cycles] = i.burst;
    let [cx, cy, cz, grain] = i.middle;
    let (way, seed) = (code as u32 & 7, code as u32 >> 3);
    let h = chance(uvec3(piece, seed, 1));
    let g = chance(uvec3(piece, seed, 2));
    let u = h * 2.0 - 1.0;
    let from = at - vec3(cx, cy, cz);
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
    Flight { shift, scale: 1.0 + (grain - 1.0) * t, turn: Quat::from_axis_angle((g * 2.0 - 1.0 + 1e-4).normalize(), spin) }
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
                let i = Instance { rows: [[0.0; 4]; 3], color: [0.0; 4], accent: [0.0; 4], burst: [amount, (9 * 8 + way) as f32, 2.0, cycles], middle: [0.0, 0.0, 0.0, 0.5], surface: [0.0; 4] };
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
}
