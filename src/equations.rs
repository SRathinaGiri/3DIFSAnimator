//! Figures from famous equations, and curved (non-linear) transformations.
//!
//! Everything here still ends up as affine copies: a curved map is replaced, at
//! each copy, by its best linear match there (its derivative). Small copies
//! follow the curve closely, and drawing, picking and mesh export need not know.

use crate::motion;
use crate::project::{FoldMode, Shape, StructureKind, Transform, Warp};
use glam::{Affine3A, IVec3, Mat3, Mat3A, Vec2, Vec3, Vec3Swizzles, Vec4, vec3, vec4};
use std::collections::{HashSet, VecDeque};
use std::f32::consts::{PI, TAU};
use std::hash::{BuildHasherDefault, Hasher};
use std::sync::{Arc, Mutex, OnceLock};

/// Copies in a box of half-size 1, each with a 0..=1 value for colouring.
pub type Cloud = Vec<(Affine3A, f32)>;

pub fn is_equation(kind: StructureKind) -> bool {
    use StructureKind::*;
    matches!(kind, Julia | Apollonian | Hopf | Lorenz | Aizawa | Thomas | Halvorsen | Field | Falling | Orbits | Writing | Scenery)
}

/// Whether animating `morph` changes this structure.
pub fn morphs(kind: StructureKind) -> bool {
    is_equation(kind) && !matches!(kind, StructureKind::Apollonian | StructureKind::Field | StructureKind::Writing)
}

/// Whether the copies of this structure move about in a ball, whatever the
/// proportions of the shape.
pub fn moves(kind: StructureKind) -> bool {
    matches!(kind, StructureKind::Falling | StructureKind::Orbits | StructureKind::Scenery)
}

type Key = (StructureKind, i32, [u32; 4], Option<([u32; 8], FoldMode, i32)>);

/// The copies of an equation structure. Recent results are remembered. The
/// Writing structure is not made here, as it depends on what the moves say.
///
/// `layer` counts iterations: in a Julia set every layer turns the constant by
/// `twist`, so stacked layers become slices of one solid.
pub fn cloud(shape: &Shape, tr: &Transform, depth: i32, layer: usize) -> Arc<Cloud> {
    static RECENT: Mutex<VecDeque<(Key, Arc<Cloud>)>> = Mutex::new(VecDeque::new());
    let kind = shape.structure;
    let c = if kind == StructureKind::Julia { shape.julia_c } else { [0.0; 3] };
    let morph = if morphs(kind) { tr.morph } else { 0.0 } + if kind == StructureKind::Julia { tr.twist * layer as f32 } else { 0.0 };
    let key = (kind, depth, [c[0], c[1], c[2], morph].map(f32::to_bits), moves(kind).then(|| {
        let c = &shape.chance;
        ([c.seed, c.share as u32, c.shares as u32, c.part as u32, c.world as u32, c.size.to_bits(), c.trail.to_bits(), c.fades as u32], shape.fold_mode, shape.fold_count)
    }));
    if let Some(found) = RECENT.lock().unwrap().iter().find(|e| e.0 == key) {
        return found.1.clone();
    }
    let made = Arc::new(match kind {
        StructureKind::Julia => julia(Vec3::from(turned(c, morph)), depth),
        StructureKind::Apollonian => apollonian(depth),
        StructureKind::Field => field(depth),
        StructureKind::Hopf => hopf(depth, morph.to_radians()),
        StructureKind::Falling => motion::falling(shape, depth, morph),
        StructureKind::Orbits => motion::orbits(shape, depth, morph),
        StructureKind::Scenery => crate::scenery::cloud(shape, depth, morph),
        _ => attractor(kind, depth, morph),
    });
    let mut recent = RECENT.lock().unwrap();
    while recent.len() >= 12 && recent.iter().map(|e| e.1.len()).sum::<usize>() > 400_000 {
        recent.pop_front();
    }
    recent.push_back((key, made.clone()));
    made
}

/// Move the constant round the origin, the classic way to animate a Julia set.
fn turned(c: [f32; 3], degrees: f32) -> [f32; 3] {
    let v = Vec2::new(c[0], c[1]).rotate(Vec2::from_angle(degrees.rem_euclid(360.0).to_radians()));
    [v.x, v.y, c[2]]
}

/// Derivative of a map at a point, by central differences.
fn derivative(f: impl Fn(Vec3) -> Vec3, p: Vec3) -> Mat3 {
    let h = 2e-3 * p.abs().max_element().max(0.5);
    let along = |a: Vec3| (f(p + a * h) - f(p - a * h)) / (2.0 * h);
    Mat3::from_cols(along(Vec3::X), along(Vec3::Y), along(Vec3::Z))
}

/// A light hash for grid cells; these sets are rebuilt on every frame.
#[derive(Default)]
struct CellHash(u64);
impl Hasher for CellHash {
    fn finish(&self) -> u64 {
        self.0 ^ self.0 >> 29
    }
    fn write(&mut self, bytes: &[u8]) {
        bytes.iter().for_each(|b| self.write_i32(*b as i32));
    }
    fn write_i32(&mut self, v: i32) {
        self.0 = (self.0.rotate_left(23) ^ v as u32 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
}
type Quick = BuildHasherDefault<CellHash>;

// ---- Julia sets ----

/// Square root in the space 1, i, j of the quaternions, which it never leaves.
fn sqrt(q: Vec3) -> Vec3 {
    let r = q.length();
    let across = Vec2::new(q.y, q.z);
    // Whichever part is larger is computed without cancellation.
    if q.x >= 0.0 {
        let real = ((r + q.x) * 0.5).sqrt().max(1e-9);
        return (across / (2.0 * real)).extend(real).zxy();
    }
    let side = ((r - q.x) * 0.5).sqrt();
    (across.normalize_or(Vec2::X) * side).extend(across.length() / (2.0 * side)).zxy()
}

/// q² + c run backwards: each point has two origins, ±√(q - c), so the Julia
/// set is an iterated function system of two curved maps.
///
/// Followed blindly, points crowd at the tips. So space is cut into fine cells
/// and only the first visit to a cell leads on, which spreads them evenly.
fn julia(c: Vec3, depth: i32) -> Cloud {
    const REACH: f32 = 1.5;
    const MOST_VISITS: usize = 250_000;
    let bead = 0.2 * 0.75f32.powi(depth);
    let cell = |p: Vec3, size: f32| (p / size).round().as_ivec3();
    // The larger fixed point repels, so it always lies on the set.
    let d = sqrt(vec3(0.25, 0.0, 0.0) - c);
    let half = vec3(0.5, 0.0, 0.0);
    let start = if (half + d).length() >= (half - d).length() { half + d } else { half - d };
    let mut visited: HashSet<IVec3, Quick> = HashSet::default();
    visited.insert(cell(start, bead * 0.25));
    let mut filled: HashSet<IVec3, Quick> = HashSet::default();
    let mut queue = VecDeque::from([(start, 0.0f32)]);
    let mut out = Cloud::new();
    while let Some((q, tag)) = queue.pop_front() {
        if filled.insert(cell(q, bead * 0.8)) {
            out.push((facing(q, bead * 0.75 / REACH, q / REACH), tag));
            if out.len() >= 60_000 {
                break;
            }
        }
        let root = sqrt(q - c);
        for (i, w) in [root, -root].into_iter().enumerate() {
            if visited.len() < MOST_VISITS && visited.insert(cell(w, bead * 0.25)) {
                queue.push_back((w, (tag + i as f32) * 0.5));
            }
        }
    }
    out
}

// ---- Apollonian packing ----

/// Spheres filling the gaps between touching spheres, by Soddy's rule: of five
/// that touch each other, one can be swapped for its mirror image.
fn apollonian(depth: i32) -> Cloud {
    let smallest = 0.5 * 0.7f32.powi(depth) as f64;
    let r = 6f64.sqrt() - 2.0;
    // (curvature, curvature * centre), with the enclosing sphere inside out.
    let mut first = [[-1.0, 0.0, 0.0, 0.0]; 5];
    for (s, corner) in first[1..].iter_mut().zip(crate::mesh::TETRAHEDRON) {
        let c = corner.as_dvec3().normalize() * (1.0 - r) / r;
        *s = [1.0 / r, c.x, c.y, c.z];
    }
    let key = |s: &[f64; 4]| [s[1] / s[0], s[2] / s[0], s[3] / s[0], 1.0 / s[0]].map(|v| (v * 1e4).round() as i32);
    let mut seen: HashSet<[i32; 4]> = first[1..].iter().map(key).collect();
    let mut spheres: Vec<([f64; 4], u32)> = first[1..].iter().map(|s| (*s, 0)).collect();
    let mut queue = VecDeque::from([(first, 5usize, 0u32)]);
    while let Some((set, last, level)) = queue.pop_front() {
        for i in (0..5).filter(|i| *i != last) {
            let mut new = set;
            for k in 0..4 {
                let others: f64 = (0..5).filter(|j| *j != i).map(|j| set[j][k]).sum();
                new[i][k] = others - set[i][k];
            }
            if new[i][0] <= 0.0 || 1.0 / new[i][0] < smallest || spheres.len() >= 60_000 {
                continue;
            }
            if seen.insert(key(&new[i])) {
                spheres.push((new[i], level + 1));
                queue.push_back((new, i, level + 1));
            }
        }
    }
    let deepest = spheres.iter().map(|s| s.1).max().unwrap_or(1).max(1) as f32;
    spheres
        .iter()
        .map(|(s, level)| {
            let r = 1.0 / s[0];
            let at = vec3((s[1] * r) as f32, (s[2] * r) as f32, (s[3] * r) as f32);
            (Affine3A { matrix3: Mat3A::IDENTITY * r as f32, translation: at.into() }, *level as f32 / deepest)
        })
        .collect()
}

// ---- Hopf fibration ----

/// Linked circles: a 4D sphere's fibres seen from its pole. `turn` spins it in
/// the fourth dimension and comes back after a full circle.
fn hopf(depth: i32, turn: f32) -> Cloud {
    const REACH: f32 = 3.4;
    let around = 4 + depth * 2;
    let beads = 36 + depth * 8;
    let mut out = Cloud::new();
    for (ring, tilt) in [0.55f32, 1.05, 1.57].into_iter().enumerate() {
        for i in 0..around {
            let a = TAU * (i as f32 + ring as f32 * 0.5) / around as f32;
            let point = |t: f32| {
                // One fibre on the unit sphere in 4D.
                let q = vec4((tilt / 2.0).cos() * (t + a).cos(), (tilt / 2.0).cos() * (t + a).sin(), (tilt / 2.0).sin() * t.cos(), (tilt / 2.0).sin() * t.sin());
                let (s, c) = turn.sin_cos();
                let q = Vec4::new(q.x, q.y * c - q.z * s, q.y * s + q.z * c, q.w);
                q.truncate() / (1.0 - q.w).max(0.05)
            };
            for b in 0..beads {
                let t = TAU * b as f32 / beads as f32;
                let (p, ahead) = (point(t), point(t + 0.01));
                if p.length() > REACH * 1.6 {
                    continue;
                }
                let step = (ahead - p).length() / 0.01 * TAU / beads as f32;
                out.push((facing(ahead - p, step / REACH * 0.62, p / REACH), (ring as f32 + i as f32 / around as f32) / 3.0));
            }
        }
    }
    out
}

/// A copy whose X axis points along `ahead`, as upright as possible.
fn facing(ahead: Vec3, size: f32, at: Vec3) -> Affine3A {
    let x = ahead.normalize_or(Vec3::X);
    let y = Vec3::Z.cross(x).normalize_or(Vec3::Y);
    Affine3A { matrix3: Mat3A::from_cols(x.into(), y.into(), x.cross(y).into()) * size, translation: at.into() }
}

// ---- Field ----

fn field_count(depth: i32) -> usize {
    (12.0 * 1.6f32.powi(depth)) as usize
}

/// Size of a middling thing in a field compared with the whole field.
pub fn field_share(depth: i32) -> f32 {
    0.8 / (field_count(depth) as f32).sqrt()
}

/// Upright copies spread over the ground like the seeds of a sunflower (Vogel's
/// formula), of slightly different sizes but all standing at one level.
fn field(depth: i32) -> Cloud {
    let count = field_count(depth);
    let fair = field_share(depth);
    (0..count)
        .map(|i| {
            let out = ((i as f32 + 0.5) / count as f32).sqrt();
            let (s, c) = (i as f32 * PI * (3.0 - 5f32.sqrt())).sin_cos();
            // Any fixed but irregular number between 0 and 1.
            let chance = (i as f32 * 0.754_877_7 + 0.3).fract();
            let size = fair * (0.7 + 0.6 * chance);
            (Affine3A { matrix3: Mat3A::from_diagonal(Vec3::splat(size)), translation: vec3(out * c, out * s, size - fair).into() }, chance)
        })
        .collect()
}

// ---- Strange attractors ----

fn flow(kind: StructureKind, p: Vec3) -> Vec3 {
    let Vec3 { x, y, z } = p;
    match kind {
        StructureKind::Lorenz => vec3(10.0 * (y - x), x * (28.0 - z) - y, x * y - 8.0 / 3.0 * z),
        StructureKind::Aizawa => vec3(
            (z - 0.7) * x - 3.5 * y,
            3.5 * x + (z - 0.7) * y,
            0.6 + 0.95 * z - z * z * z / 3.0 - (x * x + y * y) * (1.0 + 0.25 * z) + 0.1 * z * x * x * x,
        ),
        StructureKind::Thomas => vec3(y.sin(), z.sin(), x.sin()) - p * 0.19,
        _ => vec3(-1.4 * x - 4.0 * y - 4.0 * z - y * y, -1.4 * y - 4.0 * z - 4.0 * x - z * z, -1.4 * z - 4.0 * x - 4.0 * y - x * x),
    }
}

/// Follow the flow for a set distance, in steps short enough to stay accurate.
fn travel(kind: StructureKind, mut p: Vec3, mut distance: f32, longest: f32) -> Vec3 {
    while distance > 1e-6 {
        let v = flow(kind, p);
        let step = distance.min(longest);
        let dt = (step / v.length().max(1e-4)).min(0.05);
        let k2 = flow(kind, p + v * dt * 0.5);
        let k3 = flow(kind, p + k2 * dt * 0.5);
        let k4 = flow(kind, p + k3 * dt);
        let next = p + (v + (k2 + k3) * 2.0 + k4) * dt / 6.0;
        distance -= (next - p).length().max(1e-5);
        p = next;
    }
    p
}

/// Centre and half-size of an attractor, and a point on it.
fn extent(kind: StructureKind) -> (Vec3, f32, Vec3) {
    static KNOWN: [OnceLock<(Vec3, f32, Vec3)>; 4] = [const { OnceLock::new() }; 4];
    use StructureKind::*;
    let (slot, rough) = match kind {
        Lorenz => (0, 25.0),
        Aizawa => (1, 1.5),
        Thomas => (2, 4.0),
        _ => (3, 10.0),
    };
    *KNOWN[slot].get_or_init(|| {
        let mut p = travel(kind, vec3(0.6, 0.1, 0.2), rough * 40.0, rough * 0.02);
        let start = p;
        let (mut lo, mut hi) = (p, p);
        for _ in 0..6000 {
            p = travel(kind, p, rough * 0.1, rough * 0.02);
            (lo, hi) = (lo.min(p), hi.max(p));
        }
        ((lo + hi) * 0.5, (hi - lo).max_element() * 0.5, start)
    })
}

/// Beads threaded on one long path. Morph slides them along it, eight beads
/// for each full turn, so whole turns loop.
fn attractor(kind: StructureKind, depth: i32, morph: f32) -> Cloud {
    let (centre, half, start) = extent(kind);
    let count = (70.0 * 1.62f32.powi(depth)) as usize;
    let size = 1.05 / (count as f32).sqrt();
    let gap = size * 1.35 * half;
    let slide = (morph / 360.0 * 8.0).rem_euclid(8.0);
    let mut p = travel(kind, start, slide * gap, half * 0.02);
    (0..count)
        .map(|i| {
            let part = (facing(flow(kind, p), size, (p - centre) / half), (i as f32 + slide) / (count + 8) as f32);
            p = travel(kind, p, gap, half * 0.02);
            part
        })
        .collect()
}

// ---- Curved transformations ----

/// Bend space. `amount` 0 changes nothing; lengths are in units of `radius`.
fn bend(kind: Warp, amount: f32, phase: f32, p: Vec3) -> Vec3 {
    let spin = |p: Vec3, a: f32| Vec2::new(p.x, p.y).rotate(Vec2::from_angle(a)).extend(p.z);
    match kind {
        Warp::None => p,
        Warp::Twist => spin(p, amount * PI * 0.5 * p.z + phase),
        Warp::Swirl => spin(p, amount * PI * (-p.x * p.x - p.y * p.y).exp() + phase),
        Warp::Bend => {
            // The X axis rolls up into a circle.
            if amount.abs() < 1e-3 {
                return p;
            }
            let (r, a) = (1.0 / amount - p.z, p.x * amount);
            vec3(a.sin() * r, p.y, 1.0 / amount - a.cos() * r)
        }
        Warp::Inversion => {
            // Invert in a sphere, shift, invert back: angles never change.
            let b = vec3(phase.sin(), 0.0, phase.cos()) * amount * 0.5;
            let square = p.length_squared();
            (p - b * square) / (1.0 - 2.0 * b.dot(p) + b.length_squared() * square).max(1e-3)
        }
        Warp::Power => {
            // The squaring of Julia and Mandelbulb: radius to a power, angles multiplied.
            let n = 1.0 + amount;
            let r = p.length().max(1e-4);
            let (around, up) = (p.y.atan2(p.x) * n + phase, (p.z / r).clamp(-1.0, 1.0).asin() * n);
            vec3(up.cos() * around.cos(), up.cos() * around.sin(), up.sin()) * r.powf(n)
        }
        Warp::Ripple => p + Vec3::Z * (0.25 * amount * (Vec2::new(p.x, p.y).length() * TAU - phase).sin()),
        Warp::Flow => {
            let q = p * 2.6 + phase;
            p + vec3((q.y + 0.7 * q.z.cos()).sin(), (q.z + 0.7 * q.x.cos()).sin(), (q.x + 0.7 * q.y.cos()).sin()) * 0.3 * amount
        }
    }
}

/// Carry a copy through the shape's warp, or drop it where space tears.
pub fn warped(a: &Affine3A, shape: &Shape, tr: &Transform, most: f32) -> Option<Affine3A> {
    let radius = shape.warp_radius;
    let f = |p: Vec3| bend(shape.warp, tr.warp, if is_equation(shape.structure) { 0.0 } else { tr.morph.to_radians() }, p / radius) * radius;
    let p = Vec3::from(a.translation);
    let d = derivative(f, p);
    let stretch = d.x_axis.length().max(d.y_axis.length()).max(d.z_axis.length());
    (stretch.is_finite() && stretch < most).then(|| Affine3A { matrix3: Mat3A::from(d) * a.matrix3, translation: f(p).into() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Quat;

    fn shape(structure: StructureKind) -> Shape {
        Shape { structure, ..Shape::default() }
    }

    #[test]
    fn julia_points_stay_bounded_when_iterated() {
        let c = Vec3::from(Shape::default().julia_c);
        let beads = julia(c, 9);
        assert!(beads.len() > 200, "{}", beads.len());
        // Points of a Julia set never escape; allow for rounding.
        let square = |q: Vec3| vec3(q.x * q.x - q.y * q.y - q.z * q.z, 2.0 * q.x * q.y, 2.0 * q.x * q.z);
        for (a, _) in &beads {
            let mut q = Vec3::from(a.translation) * 1.5;
            for _ in 0..6 {
                q = square(q) + c;
            }
            assert!(q.length() < 2.1, "{q}");
        }
    }

    #[test]
    fn packed_spheres_touch_but_never_overlap() {
        let s = apollonian(5);
        assert!(s.len() > 80, "{}", s.len());
        let ball = |a: &Affine3A| (Vec3::from(a.translation), a.matrix3.x_axis.length());
        for (i, a) in s.iter().enumerate() {
            let (p, r) = ball(&a.0);
            assert!(p.length() + r < 1.001);
            for b in &s[i + 1..] {
                let (q, t) = ball(&b.0);
                assert!(p.distance(q) > r + t - 1e-3);
            }
        }
    }

    #[test]
    fn every_equation_fits_its_box() {
        for &kind in StructureKind::ALL.iter().filter(|k| is_equation(**k)) {
            if kind == StructureKind::Scenery {
                // Each world has tests of its own.
                continue;
            }
            let c = cloud(&shape(kind), &Transform::default(), 8, 0);
            assert!(c.len() > if kind == StructureKind::Orbits { 7 } else { 40 }, "{kind:?} {}", c.len());
            assert!(c.iter().all(|(a, t)| a.is_finite() && a.translation.abs().max_element() < 1.7 && (0.0..=1.0).contains(t)), "{kind:?}");
            if morphs(kind) && kind != StructureKind::Falling {
                let turn = cloud(&shape(kind), &Transform { morph: 360.0, ..Transform::default() }, 8, 0);
                let far = c.iter().zip(turn.iter()).map(|(a, b)| a.0.translation.distance(b.0.translation)).fold(0.0, f32::max);
                assert!(far < 0.02, "{kind:?} does not loop: {far}");
            }
        }
    }

    #[test]
    fn warps_start_from_nothing() {
        let a = Affine3A::from_scale_rotation_translation(Vec3::splat(0.5), Quat::from_rotation_y(0.4), vec3(1.0, 2.0, -0.5));
        for &warp in Warp::ALL {
            let mut s = shape(StructureKind::None);
            s.warp = warp;
            assert!(warped(&a, &s, &Transform::default(), 12.0).unwrap().abs_diff_eq(a, 5e-3), "{warp:?}");
            let moved = warped(&a, &s, &Transform { warp: 1.0, ..Transform::default() }, 12.0);
            assert!(warp == Warp::None || !moved.unwrap().abs_diff_eq(a, 0.02), "{warp:?}");
        }
        // Inversion keeps angles, so copies stay undistorted.
        let mut s = shape(StructureKind::None);
        s.warp = Warp::Inversion;
        let m = warped(&a, &s, &Transform { warp: 0.8, ..Transform::default() }, 12.0).unwrap().matrix3;
        assert!((m.x_axis.length() - m.y_axis.length()).abs() < 2e-3 && m.x_axis.dot(m.y_axis).abs() < 2e-3);
    }
}
