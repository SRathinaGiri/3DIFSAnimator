//! Figurative shapes (a skull, a mushroom, a turret and other parts to build
//! worlds from) and solids given by an equation.
//!
//! The skull's formula and the ideas for the other parts come from Delirium
//! (<https://github.com/snicker02/Delirium>), MIT licence, copyright (c) 2026
//! Brad Stefanov (snicker02). See THIRD-PARTY.md.

use crate::mesh::RawMesh;
use crate::project::ShapeKind;
use glam::{Mat3, Vec2, Vec3, vec2, vec3};
use std::f32::consts::{PI, TAU};

/// Mesh for the shapes in this file, standing along Z and facing +X.
pub fn build(kind: ShapeKind, faces: f32, julia_c: [f32; 3]) -> RawMesh {
    let round = (faces as usize / 6).clamp(8, 96);
    let m = match kind {
        ShapeKind::Skull => {
            // Mouth, eye sockets and teeth need a fine grid to show at all.
            let cells = (faces.sqrt() * 6.0).clamp(20.0, 120.0);
            surface(skull, vec3(-1.25, -0.9, -1.1), vec3(1.05, 0.9, 1.5), 2.6 / cells)
        }
        ShapeKind::Mushroom => mushroom(round),
        ShapeKind::Turret => turret(round),
        ShapeKind::Column => lathe(&[(0.55, 2.0), (0.55, 1.86), (0.36, 1.6), (0.4, 1.52), (0.31, 1.46), (0.35, 0.0), (0.4, -1.42), (0.49, -1.52), (0.46, -1.64), (0.58, -1.74), (0.58, -2.0)], round),
        ShapeKind::Arch => arch(round),
        ShapeKind::Sunburst => sunburst(round),
        ShapeKind::Ammonite => ammonite(round),
        ShapeKind::Mandelbulb => {
            let cells = (faces.sqrt() * 5.0).clamp(18.0, 130.0);
            surface(mandelbulb, Vec3::splat(-1.25), Vec3::splat(1.25), 2.5 / cells)
        }
        ShapeKind::JuliaSolid => {
            let cells = (faces.sqrt() * 5.0).clamp(18.0, 130.0);
            let m = surface(|p| julia(p, Vec3::from(julia_c)), Vec3::splat(-1.7), Vec3::splat(1.7), 3.4 / cells);
            // Some constants leave only dust, thinner than the grid.
            if m.tris.is_empty() { RawMesh::hull(crate::mesh::TETRAHEDRON.to_vec()) } else { m }
        }
        ShapeKind::Gyroid => {
            let cells = (faces.sqrt() * 5.0).clamp(24.0, 110.0);
            surface(gyroid, Vec3::splat(-1.05), Vec3::splat(1.05), 2.1 / cells)
        }
        ShapeKind::Supershape => {
            // Gielis' superformula, once around and once from pole to pole.
            let formula = |a: f32, m: f32, n1: f32, n2: f32| ((m * a / 4.0).cos().abs().powf(n2) + (m * a / 4.0).sin().abs().powf(n2)).powf(-1.0 / n1);
            radial(round, |around, up| {
                let (r1, r2) = (formula(around, 6.0, 2.0, 6.0), formula(up, 4.0, 4.0, 6.0));
                vec3(r1 * around.cos() * r2 * up.cos(), r1 * around.sin() * r2 * up.cos(), r2 * up.sin())
            })
        }
        ShapeKind::Harmonic => radial(round, |around, up| {
            let wave = (up.cos().powi(4) * (4.0 * around).cos() * up.sin() * 3.4).abs();
            vec3(up.cos() * around.cos(), up.cos() * around.sin(), up.sin()) * (0.22 + wave)
        }),
        _ => unreachable!("not a figure"),
    };
    m.normalized()
}

/// Closed solid of revolution, listed from top to bottom.
fn lathe(profile: &[(f32, f32)], segments: usize) -> RawMesh {
    let (first, last) = (profile[0], profile[profile.len() - 1]);
    let ends = |p: (f32, f32)| (p.0 > 0.0).then_some(vec2(0.0, p.1));
    let points: Vec<Vec2> = ends(first).into_iter().chain(profile.iter().map(|p| vec2(p.0, p.1))).chain(ends(last)).collect();
    RawMesh::lathe(&points, segments, false)
}

fn moved(mut m: RawMesh, turn: Mat3, to: Vec3) -> RawMesh {
    m.points.iter_mut().for_each(|p| *p = turn * *p + to);
    m
}

/// Rotation that takes Z to `out`.
fn along(out: Vec3) -> Mat3 {
    let x = out.any_orthonormal_vector();
    Mat3::from_cols(x, out.cross(x), out)
}

fn mushroom(round: usize) -> RawMesh {
    let steps = (round / 4).clamp(3, 10);
    let dome = |u: f32| vec2((u * PI / 2.0).sin(), 1.05 + 0.86 * (u * PI / 2.0).cos());
    let mut profile: Vec<(f32, f32)> = (0..=steps).map(|i| dome(i as f32 / steps as f32)).map(|p| (p.x, p.y)).collect();
    profile.extend([(0.96, 0.95), (0.6, 1.02), (0.24, 1.06), (0.2, 0.7), (0.23, 0.3), (0.34, 0.0)]);
    let mut m = lathe(&profile, round);
    for (u, count, r, shift) in [(0.0, 1, 0.2, 0.0), (0.42, 5, 0.17, 0.0), (0.74, 8, 0.12, 0.4)] {
        for i in 0..count {
            let at = dome(u);
            let a = TAU * (i as f32 + shift) / count as f32;
            let ring = vec3(a.cos(), a.sin(), 0.0);
            let out = (ring * at.x + Vec3::Z * (at.y - 1.05) / 0.86).normalize();
            let spot = lathe(&[(0.0, r * 0.4), (r * 0.75, r * 0.26), (r, -r * 0.5)], (round / 3).max(6));
            m.append(&moved(spot, along(out), ring * at.x + Vec3::Z * at.y));
        }
    }
    m
}

fn turret(round: usize) -> RawMesh {
    let mut m = lathe(
        &[
            (0.0, 3.9), (0.09, 3.3), (0.2, 3.1), (0.74, 2.5), (0.74, 2.4), (0.58, 2.36), (0.6, 1.8), (0.98, 1.76), (0.98, 1.6), (0.8, 1.46),
            (0.86, 0.24), (1.05, 0.16), (1.05, 0.0),
        ],
        round,
    );
    // Battlements and windows give it scale.
    let block = |x: f32, y: f32, z: f32| RawMesh::cuboid(-vec3(x, y, z), vec3(x, y, z));
    for (n, r, z, b) in [(8, 0.9, 1.86, [0.08, 0.17, 0.14]), (6, 0.83, 0.95, [0.07, 0.13, 0.3]), (5, 0.59, 2.1, [0.06, 0.09, 0.14])] {
        for i in 0..n {
            let a = TAU * i as f32 / n as f32;
            m.append(&moved(block(b[0], b[1], b[2]), Mat3::from_rotation_z(a), vec3(a.cos() * r, a.sin() * r, z)));
        }
    }
    m
}

/// A gateway: a square bar up one side, over and down the other.
fn arch(round: usize) -> RawMesh {
    let n = round.max(10);
    let mut path = vec![(vec2(-1.0, 0.0), Vec2::NEG_X)];
    path.extend((0..=n).map(|i| {
        let out = Vec2::from_angle(PI * (1.0 - i as f32 / n as f32));
        (out + vec2(0.0, 1.5), out)
    }));
    path.push((vec2(1.0, 0.0), Vec2::X));
    let mut m = RawMesh::default();
    for (at, out) in &path {
        for (r, x) in [(-0.17, -0.24), (0.17, -0.24), (0.17, 0.24), (-0.17, 0.24)] {
            let p = *at + *out * r;
            m.points.push(vec3(x, p.x, p.y));
        }
    }
    let at = |i: usize, k: usize| (i * 4 + k % 4) as u32;
    for i in 0..path.len() - 1 {
        for k in 0..4 {
            m.quad(at(i, k), at(i, k + 1), at(i + 1, k + 1), at(i + 1, k));
        }
    }
    let end = path.len() - 1;
    m.quad(at(0, 3), at(0, 2), at(0, 1), at(0, 0));
    m.quad(at(end, 0), at(end, 1), at(end, 2), at(end, 3));
    m
}

/// A round boss with rays, lying flat with its face up.
fn sunburst(round: usize) -> RawMesh {
    let rays = 20;
    let outline: Vec<Vec2> = (0..rays * 2)
        .map(|i| Vec2::from_angle(PI * i as f32 / rays as f32) * [1.3, 0.62, 1.0, 0.62][i % 4])
        .collect();
    let mut m = RawMesh::extrude(&outline, 0.05);
    let boss = [(0.0, 0.34), (0.18, 0.3), (0.26, 0.17), (0.5, 0.15), (0.56, 0.24), (0.66, 0.2), (0.68, 0.0), (0.0, -0.08)];
    m.append(&lathe(&boss, round.max(16)));
    m
}

/// A coiled shell standing on its edge.
fn ammonite(round: usize) -> RawMesh {
    let n = (round * 5).clamp(40, 260);
    let sides = (round / 2).clamp(6, 20);
    let mut m = RawMesh::default();
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let a = t * TAU * 2.6;
        let (reach, ribs) = (0.92 * (1.0 - t).powf(1.1) + 0.04, 1.0 + 0.07 * (a * 9.0).sin());
        let thick = (0.03 + 0.27 * (1.0 - t).powf(1.15)) * ribs;
        let out = vec3(0.0, a.cos(), a.sin());
        for s in 0..sides {
            let b = Vec2::from_angle(TAU * s as f32 / sides as f32) * thick;
            m.points.push(out * (reach + b.x) + Vec3::X * b.y);
        }
    }
    for i in 0..n {
        for s in 0..sides {
            let t = (s + 1) % sides;
            let id = |i: usize, s: usize| (i * sides + s) as u32;
            m.quad(id(i, s), id(i + 1, s), id(i + 1, t), id(i, t));
        }
    }
    let start: Vec<u32> = (0..sides as u32).collect();
    let end: Vec<u32> = (0..sides as u32).rev().map(|s| (n * sides) as u32 + s).collect();
    m.polygon(&start);
    m.polygon(&end);
    m
}

// ---- The skull, as a distance field ----

fn join(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

fn cut(a: f32, b: f32, k: f32) -> f32 {
    -join(-a, b, k)
}

fn ellipsoid(p: Vec3, c: [f32; 3], r: [f32; 3]) -> f32 {
    let (d, r) = (p - Vec3::from(c), Vec3::from(r));
    let (k0, k1) = ((d / r).length(), (d / (r * r)).length());
    if k1 < 1e-9 { -r.min_element() } else { k0 * (k0 - 1.0) / k1 }
}

fn bone(p: Vec3, a: [f32; 3], b: [f32; 3], r0: f32, r1: f32) -> f32 {
    let (a, b) = (Vec3::from(a), Vec3::from(b));
    let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
    (p - a - (b - a) * t).length() - (r0 + (r1 - r0) * t)
}

/// Distance to the surface, negative inside.
fn skull(at: Vec3) -> f32 {
    // Delirium's axes: X across, Y up, Z to the front.
    let p = vec3(at.y.abs(), at.z, at.x);
    let mut d = ellipsoid(p, [0.0, 0.62, -0.18], [0.78, 0.76, 0.95]);
    d = join(d, ellipsoid(p, [0.0, 0.10, 0.36], [0.50, 0.60, 0.42]), 0.2);
    d = cut(d, ellipsoid(p, [0.92, 0.22, 0.42], [0.24, 0.42, 0.40]), 0.15);
    d = join(d, bone(p, [0.0, 0.42, 0.72], [0.46, 0.40, 0.52], 0.075, 0.07), 0.1);
    d = join(d, bone(p, [0.34, -0.06, 0.66], [0.66, 0.02, 0.10], 0.085, 0.06), 0.07);
    d = cut(d, ellipsoid(p, [0.285, 0.19, 0.76], [0.205, 0.195, 0.56]), 0.06);
    d = cut(d, bone(p, [0.02, 0.06, 0.76], [0.075, -0.13, 0.74], 0.05, 0.085), 0.04);
    let q = (p - vec3(0.0, -0.32, 0.50)).abs() - vec3(0.27, 0.15, 0.24) + 0.12;
    d = join(d, q.max(Vec3::ZERO).length() + q.max_element().min(0.0) - 0.12, 0.08);
    // Teeth along an arc.
    let step = 0.165;
    let k = ((p.x.atan2(p.z - 0.40) / step).floor() + 0.5).clamp(0.5, 6.5) * step;
    let (tx, tz) = (k.sin() * 0.315, 0.42 + k.cos() * 0.345);
    d = join(d, bone(p, [tx, -0.40, tz], [tx * 0.97, -0.545, tz * 0.99], 0.042, 0.036), 0.012);
    let mut jaw = bone(p, [0.60, 0.0, 0.02], [0.53, -0.62, 0.12], 0.10, 0.12);
    jaw = join(jaw, bone(p, [0.53, -0.62, 0.12], [0.17, -0.86, 0.60], 0.12, 0.13), 0.06);
    jaw = join(jaw, bone(p, [0.17, -0.86, 0.60], [0.0, -0.86, 0.64], 0.13, 0.13), 0.06);
    jaw = join(jaw, bone(p, [tx * 0.96, -0.70, tz * 0.985], [tx * 0.94, -0.585, tz * 0.98], 0.044, 0.036), 0.015);
    d.min(jaw)
}

/// Mesh the zero level of a field with surface nets: one point per cell that
/// the surface crosses, one quad per crossed grid edge.
fn surface(f: impl Fn(Vec3) -> f32, lo: Vec3, hi: Vec3, cell: f32) -> RawMesh {
    let n = ((hi - lo) / cell).ceil().as_uvec3() + 3;
    let [nx, ny, nz] = n.to_array().map(|v| v as usize);
    let at = |x: usize, y: usize, z: usize| x + nx * (y + ny * z);
    let place = |x: f32, y: f32, z: f32| lo + (vec3(x, y, z) - 1.0) * cell;
    let mut field = vec![0.0f32; nx * ny * nz];
    for (i, v) in field.iter_mut().enumerate() {
        *v = f(place((i % nx) as f32, (i / nx % ny) as f32, (i / nx / ny) as f32));
    }
    let mut m = RawMesh::default();
    let mut ids = vec![u32::MAX; field.len()];
    for z in 0..nz - 1 {
        for y in 0..ny - 1 {
            for x in 0..nx - 1 {
                let corner = |k: usize| field[at(x + (k & 1), y + (k >> 1 & 1), z + (k >> 2))];
                let (mut sum, mut count) = (Vec3::ZERO, 0);
                for k in 0..8usize {
                    for axis in [1usize, 2, 4] {
                        if k & axis != 0 || (corner(k) < 0.0) == (corner(k | axis) < 0.0) {
                            continue;
                        }
                        let t = corner(k) / (corner(k) - corner(k | axis));
                        let part = |bit: usize| if k & bit != 0 { 1.0 } else if axis == bit { t } else { 0.0 };
                        sum += vec3(part(1), part(2), part(4));
                        count += 1;
                    }
                }
                if count > 0 {
                    // Kept off the cell walls, so neighbouring points never coincide.
                    let p = (sum / count as f32).clamp(Vec3::splat(0.04), Vec3::splat(0.96));
                    ids[at(x, y, z)] = m.points.len() as u32;
                    m.points.push(place(x as f32 + p.x, y as f32 + p.y, z as f32 + p.z));
                }
            }
        }
    }
    for z in 1..nz - 1 {
        for y in 1..ny - 1 {
            for x in 1..nx - 1 {
                let inside = field[at(x, y, z)] < 0.0;
                let mut face = |next: usize, a: usize, b: usize, c: usize, d: usize| {
                    if inside != (field[next] < 0.0) {
                        let [a, b, c, d] = [a, b, c, d].map(|i| ids[i]);
                        if inside { m.quad(a, b, c, d) } else { m.quad(d, c, b, a) }
                    }
                };
                face(at(x + 1, y, z), at(x, y - 1, z - 1), at(x, y, z - 1), at(x, y, z), at(x, y - 1, z));
                face(at(x, y + 1, z), at(x - 1, y, z - 1), at(x - 1, y, z), at(x, y, z), at(x, y, z - 1));
                face(at(x, y, z + 1), at(x - 1, y - 1, z), at(x, y - 1, z), at(x, y, z), at(x - 1, y, z));
            }
        }
    }
    m
}

// ---- Equations ----

/// A closed surface given by a point for every longitude and latitude.
fn radial(round: usize, f: impl Fn(f32, f32) -> Vec3) -> RawMesh {
    let (n, rows) = ((round * 4).clamp(24, 240), (round * 2).clamp(12, 120));
    let mut m = RawMesh::default();
    for r in 0..=rows {
        let up = PI * (0.5 - r as f32 / rows as f32);
        // One shared point at each pole.
        m.points.extend((0..n).map(|i| f(if r % rows == 0 { 0.0 } else { TAU * i as f32 / n as f32 }, up) * if r % rows == 0 { Vec3::Z } else { Vec3::ONE }));
    }
    for r in 0..rows {
        for i in 0..n {
            let j = (i + 1) % n;
            m.quad((r * n + i) as u32, ((r + 1) * n + i) as u32, ((r + 1) * n + j) as u32, (r * n + j) as u32);
        }
    }
    m
}

/// Estimated distance to an escape-time set, from the size of the orbit and
/// how fast it grows. Negative for points that stay.
fn escape(mut step: impl FnMut() -> (f32, f32), most: usize) -> f32 {
    let (mut r, mut dr) = (0.0, 1.0);
    for _ in 0..most {
        (r, dr) = step();
        if r > 8.0 {
            break;
        }
    }
    (r.max(1e-6) / 2.0).ln() * r / dr.max(1e-6)
}

fn mandelbulb(c: Vec3) -> f32 {
    let (mut z, mut dr) = (c, 1.0f32);
    escape(
        || {
            let r = z.length().max(1e-6);
            let (up, around) = ((z.z / r).clamp(-1.0, 1.0).asin() * 8.0, z.y.atan2(z.x) * 8.0);
            dr = 8.0 * r.powi(7) * dr + 1.0;
            z = vec3(up.cos() * around.cos(), up.cos() * around.sin(), up.sin()) * r.powi(8) + c;
            (z.length(), dr)
        },
        5,
    )
}

/// The Julia set of q² + c in the space 1, i, j of the quaternions.
fn julia(p: Vec3, c: Vec3) -> f32 {
    let (mut q, mut dr) = (p, 1.0f32);
    escape(
        || {
            dr *= 2.0 * q.length();
            q = vec3(q.x * q.x - q.y * q.y - q.z * q.z, 2.0 * q.x * q.y, 2.0 * q.x * q.z) + c;
            (q.length(), dr)
        },
        9,
    )
}

/// A walled labyrinth, cut to a ball.
fn gyroid(p: Vec3) -> f32 {
    let q = p * 7.0;
    let wall = (q.x.sin() * q.y.cos() + q.y.sin() * q.z.cos() + q.z.sin() * q.x.cos()).abs() - 0.38;
    (wall / 9.0).max(p.length() - 1.0)
}
