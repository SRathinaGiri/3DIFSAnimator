//! Base shapes, imported meshes, and the data the renderer draws from them.

use crate::project::{Markings, Petal, Shape, ShapeKind};
use glam::{FloatExt, Vec2, Vec3, vec2, vec3};
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use std::path::Path;

/// Triangle soup with shared positions, counter-clockwise from outside.
#[derive(Clone, Debug, Default)]
pub struct RawMesh {
    pub points: Vec<Vec3>,
    pub tris: Vec<[u32; 3]>,
    /// How much of the second colour shows at each point; empty for none.
    pub shade: Vec<f32>,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub pos: [f32; 4],
    pub normal: [f32; 4],
}

/// Three vertices per triangle, two positions per feature edge.
#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub edges: Vec<[[f32; 4]; 2]>,
    /// Where all of these are when fully melted; empty if the shape stays.
    pub target: Vec<Vertex>,
    pub edge_target: Vec<[[f32; 4]; 2]>,
}

impl Mesh {
    pub fn triangle_count(&self) -> usize {
        self.vertices.len() / 3
    }
}

impl RawMesh {
    pub(crate) fn polygon(&mut self, ids: &[u32]) {
        for i in 1..ids.len().saturating_sub(1) {
            self.tris.push([ids[0], ids[i], ids[i + 1]]);
        }
    }

    pub(crate) fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.tris.push([a, b, c]);
        self.tris.push([a, c, d]);
    }

    pub(crate) fn append(&mut self, other: &RawMesh) {
        let base = self.points.len() as u32;
        self.points.extend(&other.points);
        self.tris.extend(other.tris.iter().map(|t| t.map(|i| i + base)));
    }

    pub(crate) fn cuboid(min: Vec3, max: Vec3) -> RawMesh {
        let points = (0..8)
            .map(|i| {
                vec3(
                    if i & 1 == 0 { min.x } else { max.x },
                    if i & 2 == 0 { min.y } else { max.y },
                    if i & 4 == 0 { min.z } else { max.z },
                )
            })
            .collect();
        let mut m = RawMesh { points, tris: vec![], shade: vec![] };
        for [a, b, c, d] in [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]] {
            m.quad(a, b, c, d);
        }
        m
    }

    /// Faces of the convex hull, each an ordered polygon. Meant for the few
    /// dozen points of a regular solid, so brute force is fine.
    fn hull_faces(points: &[Vec3]) -> Vec<Vec<u32>> {
        let n = points.len();
        let mut faces: Vec<(Vec3, Vec<u32>)> = Vec::new();
        for a in 0..n {
            for b in 0..n {
                for c in b + 1..n {
                    if a >= b {
                        continue;
                    }
                    let raw = (points[b] - points[a]).cross(points[c] - points[a]);
                    if raw.length_squared() < 1e-10 {
                        continue;
                    }
                    let mut normal = raw.normalize();
                    if normal.dot(points[a]) < 0.0 {
                        normal = -normal;
                    }
                    let d = normal.dot(points[a]);
                    if points.iter().any(|p| normal.dot(*p) > d + 1e-4) || faces.iter().any(|(m, _)| m.dot(normal) > 0.9999) {
                        continue;
                    }
                    let mut ids: Vec<u32> = (0..n as u32).filter(|&i| (normal.dot(points[i as usize]) - d).abs() < 1e-4).collect();
                    let centre = ids.iter().map(|&i| points[i as usize]).sum::<Vec3>() / ids.len() as f32;
                    let u = (points[ids[0] as usize] - centre).normalize();
                    let v = normal.cross(u);
                    let angle = |i: u32| {
                        let r = points[i as usize] - centre;
                        r.dot(v).atan2(r.dot(u))
                    };
                    ids.sort_by(|&i, &j| angle(i).total_cmp(&angle(j)));
                    faces.push((normal, ids));
                }
            }
        }
        faces.into_iter().map(|f| f.1).collect()
    }

    pub(crate) fn hull(points: Vec<Vec3>) -> RawMesh {
        let faces = Self::hull_faces(&points);
        let mut m = RawMesh { points, tris: vec![], shade: vec![] };
        faces.iter().for_each(|f| m.polygon(f));
        m
    }

    /// Surface of revolution about Z. The profile runs from top to bottom.
    pub(crate) fn lathe(profile: &[Vec2], segments: usize, closed_profile: bool) -> RawMesh {
        let mut m = RawMesh::default();
        for p in profile {
            for s in 0..segments {
                let (sin, cos) = (TAU * s as f32 / segments as f32).sin_cos();
                m.points.push(vec3(p.x * cos, p.x * sin, p.y));
            }
        }
        let n = profile.len();
        for r in 0..if closed_profile { n } else { n - 1 } {
            let (r0, r1) = (r * segments, (r + 1) % n * segments);
            for s in 0..segments {
                let t = (s + 1) % segments;
                m.quad((r0 + s) as u32, (r1 + s) as u32, (r1 + t) as u32, (r0 + t) as u32);
            }
        }
        m
    }

    /// Tube of constant radius along a path, using a rotation-minimising frame.
    fn tube(path: &[Vec3], radius: f32, sides: usize, closed: bool) -> RawMesh {
        let n = path.len();
        let tangent = |i: usize| {
            let (a, b) = if closed { ((i + n - 1) % n, (i + 1) % n) } else { (i.saturating_sub(1), (i + 1).min(n - 1)) };
            (path[b] - path[a]).normalize()
        };
        let mut frames = Vec::with_capacity(n + 1);
        let mut normal = tangent(0).any_orthonormal_vector();
        for i in 0..n + closed as usize {
            let t = tangent(i % n);
            normal = (normal - t * normal.dot(t)).normalize();
            frames.push((t, normal));
        }
        // A closed path returns with some leftover twist; spread it along the way.
        let twist = if closed {
            let (t, end) = frames[n];
            let start = frames[0].1;
            end.cross(start).dot(t).atan2(end.dot(start))
        } else {
            0.0
        };
        let mut m = RawMesh::default();
        for i in 0..n {
            let (t, u) = frames[i];
            let v = t.cross(u);
            for s in 0..sides {
                let (sin, cos) = (TAU * s as f32 / sides as f32 + twist * i as f32 / n as f32).sin_cos();
                m.points.push(path[i] + (u * cos + v * sin) * radius);
            }
        }
        for i in 0..if closed { n } else { n - 1 } {
            let (a, b) = (i * sides, (i + 1) % n * sides);
            for s in 0..sides {
                let t = (s + 1) % sides;
                m.quad((a + s) as u32, (a + t) as u32, (b + t) as u32, (b + s) as u32);
            }
        }
        if !closed {
            let start: Vec<u32> = (0..sides as u32).rev().collect();
            let end: Vec<u32> = (0..sides as u32).map(|s| ((n - 1) * sides) as u32 + s).collect();
            m.polygon(&start);
            m.polygon(&end);
        }
        m
    }

    /// Prism over an outline that is star-shaped around the origin.
    pub(crate) fn extrude(outline: &[Vec2], half: f32) -> RawMesh {
        let n = outline.len() as u32;
        let mut m = RawMesh::default();
        for z in [half, -half] {
            m.points.extend(outline.iter().map(|p| p.extend(z)));
        }
        m.points.push(vec3(0.0, 0.0, half));
        m.points.push(vec3(0.0, 0.0, -half));
        for i in 0..n {
            let j = (i + 1) % n;
            m.tris.push([2 * n, i, j]);
            m.tris.push([2 * n + 1, n + j, n + i]);
            m.quad(i, n + i, n + j, j);
        }
        m
    }

    fn icosphere(subdivisions: u32) -> RawMesh {
        let mut m = Self::hull(icosahedron());
        m.points.iter_mut().for_each(|p| *p = p.normalize() * 0.5);
        for _ in 0..subdivisions {
            let mut mid: HashMap<(u32, u32), u32> = HashMap::new();
            let mut tris = Vec::with_capacity(m.tris.len() * 4);
            for [a, b, c] in std::mem::take(&mut m.tris) {
                let mut half = |i: u32, j: u32| {
                    *mid.entry((i.min(j), i.max(j))).or_insert_with(|| {
                        m.points.push(((m.points[i as usize] + m.points[j as usize]) * 0.5).normalize() * 0.5);
                        m.points.len() as u32 - 1
                    })
                };
                let (ab, bc, ca) = (half(a, b), half(b, c), half(c, a));
                tris.extend([[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]);
            }
            m.tris = tris;
        }
        m
    }

    /// Centre on the bounding box and scale the longest side to 1.
    pub(crate) fn normalized(mut self) -> RawMesh {
        let min = self.points.iter().copied().fold(Vec3::INFINITY, Vec3::min);
        let max = self.points.iter().copied().fold(Vec3::NEG_INFINITY, Vec3::max);
        let scale = 1.0 / (max - min).max_element().max(1e-9);
        self.points.iter_mut().for_each(|p| *p = (*p - (min + max) * 0.5) * scale);
        self
    }

    /// Merge coincident points, drop degenerate triangles, then compute
    /// normals and feature edges.
    fn finish(&self, size: Vec3, smooth: bool) -> Mesh {
        let extent = self.points.iter().map(|p| (*p * size).abs().max_element()).fold(0.0, f32::max).max(1e-9);
        let mut lookup: HashMap<[i32; 3], u32> = HashMap::new();
        let mut points: Vec<Vec3> = Vec::new();
        let mut shade: Vec<f32> = Vec::new();
        let remap: Vec<u32> = self
            .points
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let q = *p * size;
                let key = (q / extent * 1e5).round().as_ivec3().to_array();
                *lookup.entry(key).or_insert_with(|| {
                    points.push(q);
                    shade.push(self.shade.get(i).copied().unwrap_or(0.0));
                    points.len() as u32 - 1
                })
            })
            .collect();
        let mut tris: Vec<[u32; 3]> = Vec::new();
        let mut normals: Vec<Vec3> = Vec::new();
        for t in &self.tris {
            let [a, b, c] = t.map(|i| remap[i as usize]);
            if a == b || b == c || a == c {
                continue;
            }
            let cross = (points[b as usize] - points[a as usize]).cross(points[c as usize] - points[a as usize]);
            if cross.length() <= extent * extent * 1e-10 {
                continue;
            }
            tris.push([a, b, c]);
            normals.push(cross);
        }

        let mut around: Vec<Vec<u32>> = vec![Vec::new(); points.len()];
        let mut edges: HashMap<(u32, u32), Vec<u32>> = HashMap::new();
        for (f, t) in tris.iter().enumerate() {
            for k in 0..3 {
                around[t[k] as usize].push(f as u32);
                let (i, j) = (t[k], t[(k + 1) % 3]);
                edges.entry((i.min(j), i.max(j))).or_default().push(f as u32);
            }
        }

        let crease = 40f32.to_radians().cos();
        let mut mesh = Mesh::default();
        for (f, t) in tris.iter().enumerate() {
            let own = normals[f].normalize();
            for &i in t {
                let normal = if smooth {
                    // Cross products are area-weighted already.
                    let sum: Vec3 = around[i as usize]
                        .iter()
                        .map(|&g| normals[g as usize])
                        .filter(|n| n.normalize().dot(own) > crease)
                        .sum();
                    sum.normalize_or(own)
                } else {
                    own
                };
                mesh.vertices.push(Vertex { pos: points[i as usize].extend(1.0).to_array(), normal: normal.extend(shade[i as usize]).to_array() });
            }
        }
        let mut feature: Vec<(u32, u32)> = edges
            .into_iter()
            .filter(|(_, f)| f.len() != 2 || normals[f[0] as usize].normalize().dot(normals[f[1] as usize].normalize()).abs() < 0.999)
            .map(|(e, _)| e)
            .collect();
        feature.sort_unstable();
        mesh.edges = feature
            .into_iter()
            .map(|(a, b)| [points[a as usize].extend(1.0).to_array(), points[b as usize].extend(1.0).to_array()])
            .collect();
        mesh
    }
}

fn icosahedron() -> Vec<Vec3> {
    let phi = (1.0 + 5f32.sqrt()) / 2.0;
    let mut v = Vec::new();
    for a in [-1.0, 1.0] {
        for b in [-phi, phi] {
            v.extend([vec3(0.0, a, b), vec3(a, b, 0.0), vec3(b, 0.0, a)]);
        }
    }
    v
}

fn dodecahedron() -> Vec<Vec3> {
    let phi = (1.0 + 5f32.sqrt()) / 2.0;
    let mut v: Vec<Vec3> =
        (0..8).map(|i| vec3((i & 1) as f32, (i >> 1 & 1) as f32, (i >> 2 & 1) as f32) * 2.0 - Vec3::ONE).collect();
    for a in [-1.0 / phi, 1.0 / phi] {
        for b in [-phi, phi] {
            v.extend([vec3(0.0, a, b), vec3(a, b, 0.0), vec3(b, 0.0, a)]);
        }
    }
    v
}

pub const TETRAHEDRON: [Vec3; 4] = [
    Vec3::new(0.0, 0.0, 1.0),
    Vec3::new(0.9428, 0.0, -0.3333),
    Vec3::new(-0.4714, 0.8165, -0.3333),
    Vec3::new(-0.4714, -0.8165, -0.3333),
];

/// Unit-sized mesh for a built-in shape. `faces` and `vertices` are the detail
/// targets the Qt version used, interpreted the same way.
fn builtin(shape: &Shape, faces: f32, vertices: f32) -> RawMesh {
    let (kind, julia_c) = (shape.kind, shape.julia_c);
    let round = (faces as usize / 3).clamp(12, 512);
    let major = (faces as usize / 6).clamp(12, 256);
    let minor = (vertices as usize / 12).clamp(8, 96);
    let smooth_path = (faces as usize).clamp(48, 800);
    let ring = |n: usize, r: f32| (0..n).map(move |i| Vec2::from_angle(TAU * i as f32 / n as f32) * r);
    let circle = |c: Vec2, r: f32, n: usize| (0..n).map(move |i| c + Vec2::from_angle(-TAU * i as f32 / n as f32) * r).collect::<Vec<_>>();

    match kind {
        ShapeKind::Cube | ShapeKind::Custom => RawMesh::cuboid(Vec3::splat(-0.5), Vec3::splat(0.5)),
        ShapeKind::Plane => RawMesh::cuboid(vec3(-0.5, -0.5, -0.04), vec3(0.5, 0.5, 0.04)),
        ShapeKind::Cylinder => RawMesh::lathe(&[vec2(0.0, 0.5), vec2(0.5, 0.5), vec2(0.5, -0.5), vec2(0.0, -0.5)], round, false),
        ShapeKind::Cone => RawMesh::lathe(&[vec2(0.0, 0.5), vec2(0.5, -0.5), vec2(0.0, -0.5)], round, false),
        ShapeKind::Prism => RawMesh::extrude(&ring(6, 0.5).collect::<Vec<_>>(), 0.5),
        ShapeKind::Crystal => {
            let mut p: Vec<Vec3> = [-0.5, 0.25].into_iter().flat_map(|z| ring(6, 0.5).map(move |v| v.extend(z))).collect();
            p.push(vec3(0.0, 0.0, 0.5));
            RawMesh::hull(p)
        }
        ShapeKind::Sphere => RawMesh::icosphere(((faces.max(20.0) / 20.0).log2().round() as u32).clamp(1, 5)),
        ShapeKind::Capsule => {
            let arc = (minor / 2).max(4);
            let mut profile: Vec<Vec2> = Vec::new();
            for (offset, from) in [(0.25, 0.0), (-0.25, PI / 2.0)] {
                for i in 0..=arc {
                    let a = from + PI / 2.0 * i as f32 / arc as f32;
                    let r = if (i == 0 && offset > 0.0) || (i == arc && offset < 0.0) { 0.0 } else { a.sin() };
                    profile.push(vec2(r * 0.25, offset + a.cos() * 0.25));
                }
            }
            RawMesh::lathe(&profile, major, false)
        }
        ShapeKind::Torus => RawMesh::lathe(&circle(vec2(0.35, 0.0), 0.15, minor), major, true),
        ShapeKind::Ring => RawMesh::lathe(&[vec2(0.5, 0.12), vec2(0.5, -0.12), vec2(0.4, -0.12), vec2(0.4, 0.12)], round, true),
        ShapeKind::Tetrahedron => RawMesh::hull(TETRAHEDRON.map(|p| p * 0.5).to_vec()),
        ShapeKind::Octahedron => {
            RawMesh::hull([Vec3::X, Vec3::Y, Vec3::Z].iter().flat_map(|a| [*a * 0.5, *a * -0.5]).collect())
        }
        ShapeKind::Icosahedron => RawMesh::hull(icosahedron()).normalized(),
        ShapeKind::Dodecahedron => RawMesh::hull(dodecahedron()).normalized(),
        ShapeKind::Pyramid => {
            let mut p: Vec<Vec3> = [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)].map(|(x, y)| vec3(x, y, -0.35)).to_vec();
            p.push(vec3(0.0, 0.0, 0.45));
            RawMesh::hull(p)
        }
        ShapeKind::Gem => {
            let mut p: Vec<Vec3> = ring(8, 0.3).map(|v| v.extend(0.3)).collect();
            p.extend(ring(8, 0.5).map(|v| v.rotate(Vec2::from_angle(PI / 8.0)).extend(0.1)));
            p.push(vec3(0.0, 0.0, -0.5));
            RawMesh::hull(p)
        }
        ShapeKind::Stellated => {
            let points = dodecahedron();
            let faces = RawMesh::hull_faces(&points);
            let mut m = RawMesh { points, tris: vec![], shade: vec![] };
            for f in faces {
                let centre = f.iter().map(|&i| m.points[i as usize]).sum::<Vec3>() / f.len() as f32;
                m.points.push(centre * 2.1);
                let apex = m.points.len() as u32 - 1;
                for i in 0..f.len() {
                    m.tris.push([apex, f[i], f[(i + 1) % f.len()]]);
                }
            }
            m.normalized()
        }
        ShapeKind::RoundedCube => {
            let mut m = RawMesh::icosphere(((faces.max(20.0) / 20.0).log2().round() as u32).clamp(2, 5));
            for p in &mut m.points {
                let d = *p * 2.0;
                let norm = (d.x.powi(6) + d.y.powi(6) + d.z.powi(6)).powf(1.0 / 6.0);
                *p = d / norm * 0.5;
            }
            m
        }
        ShapeKind::Frame => {
            let (h, t) = (0.5, 0.09);
            let mut m = RawMesh::default();
            for axis in 0..3 {
                for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                    let mut c = [0.0; 3];
                    c[(axis + 1) % 3] = a * (h - t / 2.0);
                    c[(axis + 2) % 3] = b * (h - t / 2.0);
                    let mut e = [t / 2.0; 3];
                    // Only one axis owns the corners, so bars never overlap.
                    e[axis] = if axis == 0 { h } else { h - t };
                    if axis == 1 {
                        e[1] = h - t;
                    }
                    let (c, e) = (Vec3::from(c), Vec3::from(e));
                    m.append(&RawMesh::cuboid(c - e, c + e));
                }
            }
            m
        }
        ShapeKind::TorusKnot => {
            let path: Vec<Vec3> = (0..smooth_path)
                .map(|i| {
                    let t = TAU * i as f32 / smooth_path as f32;
                    let r = 2.0 + (3.0 * t).cos();
                    vec3(r * (2.0 * t).cos(), r * (2.0 * t).sin(), -(3.0 * t).sin())
                })
                .collect();
            RawMesh::tube(&path, 0.42, minor, true).normalized()
        }
        ShapeKind::Spring => {
            let path: Vec<Vec3> = (0..=smooth_path)
                .map(|i| {
                    let t = i as f32 / smooth_path as f32;
                    let (s, c) = (t * TAU * 4.0).sin_cos();
                    vec3(c * 0.4, s * 0.4, t - 0.5)
                })
                .collect();
            RawMesh::tube(&path, 0.07, minor, false).normalized()
        }
        ShapeKind::Mobius => {
            // A thin closed solid: one tube whose rectangular section makes a half turn.
            let n = smooth_path;
            let section = [vec2(-0.16, -0.012), vec2(0.16, -0.012), vec2(0.16, 0.012), vec2(-0.16, 0.012)];
            let mut m = RawMesh::default();
            for i in 0..n {
                let a = TAU * i as f32 / n as f32;
                let radial = vec3(a.cos(), a.sin(), 0.0);
                for p in section {
                    let q = p.rotate(Vec2::from_angle(a / 2.0));
                    m.points.push(radial * (0.34 + q.x) + Vec3::Z * q.y);
                }
            }
            for i in 0..n {
                // After a half turn, corner k meets corner k + 2.
                let (shift, next) = if i + 1 == n { (2, 0) } else { (0, i + 1) };
                for k in 0..4 {
                    let l = (k + 1) % 4;
                    let at = |ring: usize, k: usize| (ring * 4 + k % 4) as u32;
                    m.quad(at(i, k), at(next, k + shift), at(next, l + shift), at(i, l));
                }
            }
            m.normalized()
        }
        ShapeKind::Skull
        | ShapeKind::Mushroom
        | ShapeKind::Turret
        | ShapeKind::Column
        | ShapeKind::Arch
        | ShapeKind::Sunburst
        | ShapeKind::Ammonite
        | ShapeKind::Mandelbulb
        | ShapeKind::JuliaSolid
        | ShapeKind::Gyroid
        | ShapeKind::Supershape
        | ShapeKind::Harmonic => crate::figures::build(kind, faces, julia_c),
        ShapeKind::Petal => petal(&shape.petal, faces),
        ShapeKind::Text => crate::letters::solid(&shape.text, faces),
        ShapeKind::Star => {
            let outline: Vec<Vec2> = (0..10)
                .map(|i| Vec2::from_angle(PI / 2.0 + PI * i as f32 / 5.0) * if i % 2 == 0 { 0.5 } else { 0.21 })
                .collect();
            RawMesh::extrude(&outline, 0.12)
        }
        ShapeKind::Gear => {
            let teeth = 12;
            let outline: Vec<Vec2> = (0..teeth)
                .flat_map(|i| {
                    [(0.0, 0.38), (0.12, 0.5), (0.38, 0.5), (0.5, 0.38)]
                        .map(|(a, r)| Vec2::from_angle(TAU * (i as f32 + a) / teeth as f32) * r)
                })
                .collect();
            RawMesh::extrude(&outline, 0.12)
        }
        ShapeKind::Heart => {
            let n = round.max(32);
            let outline: Vec<Vec2> = (0..n)
                .map(|i| {
                    let t = -TAU * i as f32 / n as f32;
                    let y = 13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos();
                    vec2(16.0 * t.sin().powi(3), y + 2.0) / 32.0
                })
                .collect();
            RawMesh::extrude(&outline, 0.14)
        }
        ShapeKind::Cross => {
            let (a, b) = (0.5, 0.17);
            let mut m = RawMesh::cuboid(Vec3::splat(-b), Vec3::splat(b));
            m.tris.clear();
            // Six arms without their inner caps, which would be hidden inside.
            for axis in 0..3 {
                for sign in [-1.0f32, 1.0] {
                    let mut min = Vec3::splat(-b);
                    let mut max = Vec3::splat(b);
                    if sign > 0.0 {
                        min[axis] = b;
                        max[axis] = a;
                    } else {
                        min[axis] = -a;
                        max[axis] = -b;
                    }
                    let mut arm = RawMesh::cuboid(min, max);
                    let points = arm.points.clone();
                    arm.tris.retain(|t| !t.iter().all(|&i| (points[i as usize][axis] - sign * b).abs() < 1e-6));
                    m.append(&arm);
                }
            }
            m
        }
    }
}

/// A thin curved leaf with its foot at x = -0.5, closed along the rim.
fn petal(p: &Petal, faces: f32) -> RawMesh {
    let long = (faces.sqrt() as usize).clamp(6, 90);
    let wide = (long * 2 / 3).clamp(4, 60).next_multiple_of(2);
    // The rim from foot to tip, as a share of the greatest width.
    let bend = 0.5f32.ln() / p.widest.ln();
    let sharp = if p.tip > 0.0 { 0.55 + 1.05 * p.tip } else { 0.55 + 0.15 * p.tip };
    let width = |u: f32| {
        let s = u.powf(bend);
        let arch = (PI * s).sin().max(0.0);
        if s < 0.5 { p.foot + (1.0 - p.foot) * arch } else { arch.powf(sharp) }
    };
    let ease = |a: f32, b: f32, v: f32| {
        let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    // The midline is an arc that bends more towards the tip.
    let heading = |u: f32| p.curl.to_radians() * u.powf(1.4);
    let mut spine = vec![Vec2::ZERO];
    const STEPS: usize = 256;
    for i in 0..STEPS {
        let last = spine[i];
        spine.push(last + Vec2::from_angle(heading((i as f32 + 0.5) / STEPS as f32)) / STEPS as f32);
    }
    let along = |u: f32| {
        let at = u.clamp(0.0, 1.0) * STEPS as f32;
        let i = (at as usize).min(STEPS - 1);
        spine[i].lerp(spine[i + 1], at - i as f32)
    };

    let mut m = RawMesh::default();
    let columns = 2 * wide;
    for i in 0..=long {
        // Closer rows towards the tip, where the outline turns fastest.
        let u = (i as f32 / long as f32 * PI / 2.0).sin().lerp(i as f32 / long as f32, 0.4);
        let w = if i == long { 0.0 } else { width(u) };
        for c in 0..columns {
            // Once around: over the top from side to side, back underneath.
            let (v, side) = if c < wide { (c as f32 / wide as f32 * 2.0 - 1.0, 1.0) } else { (1.0 - (c - wide) as f32 / wide as f32 * 2.0, -1.0) };
            let y = v * w;
            let notch = (-p.tip).max(0.0) * 0.3 * (-(y / 0.3).powi(2)).exp() * ease(0.45, 1.0, u);
            let spot = along(u - notch);
            let up = Vec2::from_angle(heading(u - notch) + PI / 2.0);
            let wave = (p.waves * PI * u * 2.0 + if v > 0.0 { 0.0 } else { 1.9 }).sin();
            let lift = 0.45 * p.cup * y * y + 0.13 * p.ruffle * wave * y.abs().powi(3).min(1.0) * ease(0.1, 0.5, u)
                - 0.012 * (-(y / 0.08).powi(2)).exp() * w;
            // Thickest in the middle, vanishing at the rim.
            let body = 0.5 * p.thickness * (1.0 - v * v).max(0.0).sqrt() * (u / 0.06).min(1.0).sqrt() * ease(0.0, 0.12, 1.0 - u).max(if i == long { 0.0 } else { 0.05 });
            let at = spot + up * (lift + side * body);
            m.points.push(vec3(at.x - 0.5, y * 0.5, at.y));

            let size = p.marking_size;
            let shown = match p.markings {
                Markings::Plain => 0.0,
                Markings::Throat => 1.0 - ease(size * 0.45, size * 0.95 + 0.05, u),
                Markings::Tips => ease(0.95 - size * 0.9, 1.0 - size * 0.35, u),
                Markings::Edges => ease(0.95 - size * 0.8, 1.0 - size * 0.3, v.abs().max(u.powi(3))),
                Markings::Stripe => (1.0 - ease(size * 0.25, size * 0.6 + 0.06, y.abs() / w.max(0.3))) * (1.0 - ease(0.75, 1.0, u)),
                Markings::Veins => ((v * PI * 3.0).cos() * 0.5 + 0.5).powi(2) * (1.0 - ease(size * 0.6, size + 0.1, u)),
            };
            m.shade.push(shown);
        }
    }
    for i in 0..long {
        let (a, b) = (i * columns, (i + 1) * columns);
        for c in 0..columns {
            let d = (c + 1) % columns;
            m.quad((a + c) as u32, (b + c) as u32, (b + d) as u32, (a + d) as u32);
        }
    }
    m
}

/// Build the drawable mesh for a project shape at a detail percentage.
pub fn build(shape: &Shape, quality: f32) -> Result<Mesh, String> {
    let factor = (quality / 100.0).max(0.05);
    let raw = if shape.kind == ShapeKind::Custom {
        if shape.mesh_path.is_empty() {
            return Err("no mesh file chosen".into());
        }
        import(Path::new(&shape.mesh_path))?
    } else {
        builtin(shape, (shape.faces * factor).max(12.0), (shape.vertices * factor).max(12.0))
    };
    let mesh = raw.finish(vec3(shape.size_x, shape.size_y, shape.size_z), shape.smooth);
    if mesh.vertices.is_empty() { Err("the mesh has no usable triangles".into()) } else { Ok(mesh) }
}

const MAX_IMPORT_TRIANGLES: usize = 1_000_000;
/// As many as that many triangles can use.
const MAX_IMPORT_POINTS: usize = 3 * MAX_IMPORT_TRIANGLES;
const MAX_IMPORT_BYTES: u64 = 512 << 20;

/// Stop as soon as a mesh has too many triangles, before they take up memory.
fn within_limit(count: usize) -> Result<(), String> {
    if count > MAX_IMPORT_TRIANGLES { Err(format!("the mesh has more than {MAX_IMPORT_TRIANGLES} triangles, which is the limit")) } else { Ok(()) }
}

/// Three numbers and nothing else.
fn point<'a>(mut words: impl Iterator<Item = &'a str>) -> Option<Vec3> {
    let mut next = || words.next()?.parse().ok();
    Some(vec3(next()?, next()?, next()?))
}

/// Load a Wavefront OBJ or an STL file and fit it into a unit cube.
pub fn import(path: &Path) -> Result<RawMesh, String> {
    let fail = |e: std::io::Error| format!("{}: {e}", path.display());
    let size = std::fs::metadata(path).map_err(fail)?.len();
    if size > MAX_IMPORT_BYTES {
        return Err(format!("the file has {} MB; the limit is {} MB", size >> 20, MAX_IMPORT_BYTES >> 20));
    }
    let bytes = std::fs::read(path).map_err(fail)?;
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let mesh = match ext.as_str() {
        "obj" => parse_obj(&String::from_utf8_lossy(&bytes))?,
        "stl" => parse_stl(&bytes)?,
        _ => return Err("only OBJ and STL meshes can be imported".into()),
    };
    if mesh.tris.is_empty() {
        return Err("the file contains no triangles".into());
    }
    if mesh.points.iter().any(|p| !p.is_finite()) {
        return Err("the file contains invalid coordinates".into());
    }
    Ok(mesh.normalized())
}

fn parse_obj(text: &str) -> Result<RawMesh, String> {
    let mut m = RawMesh::default();
    for (n, line) in text.lines().enumerate() {
        let mut words = line.split('#').next().unwrap_or("").split_whitespace();
        match words.next() {
            Some("v") => {
                if m.points.len() == MAX_IMPORT_POINTS {
                    return Err(format!("the mesh has more than {MAX_IMPORT_POINTS} points, which is the limit"));
                }
                // Colours may follow.
                m.points.push(point(words).ok_or_else(|| format!("bad vertex on line {}", n + 1))?);
            }
            Some("f") => {
                let count = m.points.len() as i64;
                let ids: Option<Vec<u32>> = words
                    .map(|w| {
                        let i: i64 = w.split('/').next()?.parse().ok()?;
                        let i = if i < 0 { count + i } else { i - 1 };
                        (0..count).contains(&i).then_some(i as u32)
                    })
                    .collect();
                let ids = ids.ok_or_else(|| format!("bad face on line {}", n + 1))?;
                within_limit(m.tris.len() + ids.len().saturating_sub(2))?;
                m.polygon(&ids);
            }
            _ => {}
        }
    }
    Ok(m)
}

fn parse_stl(bytes: &[u8]) -> Result<RawMesh, String> {
    let mut m = RawMesh::default();
    let count = bytes.get(80..84).map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize);
    // Binary files may also begin with "solid", so trust the length instead.
    if let Some(count) = count
        && bytes.len() as u64 == 84 + count as u64 * 50
    {
        within_limit(count)?;
        for record in bytes[84..].as_chunks::<50>().0 {
            let f = |i: usize| f32::from_le_bytes(record[i..i + 4].try_into().unwrap());
            for v in 0..3 {
                m.points.push(vec3(f(12 + v * 12), f(16 + v * 12), f(20 + v * 12)));
            }
        }
    } else {
        let text = std::str::from_utf8(bytes).map_err(|_| "damaged STL file".to_string())?;
        let mut whole = true;
        for (n, line) in text.lines().enumerate() {
            let mut words = line.split_whitespace();
            match words.next() {
                Some("vertex") => {
                    m.points.push(point(&mut words).filter(|_| words.next().is_none()).ok_or_else(|| format!("bad vertex on line {}", n + 1))?);
                    within_limit(m.points.len() / 3)?;
                }
                Some("endloop" | "endfacet") => whole &= m.points.len().is_multiple_of(3),
                _ => {}
            }
        }
        if !whole || !m.points.len().is_multiple_of(3) {
            return Err("damaged STL file: a triangle is incomplete".into());
        }
    }
    m.tris = (0..m.points.len() as u32 / 3).map(|t| [t * 3, t * 3 + 1, t * 3 + 2]).collect();
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn volume(m: &Mesh) -> f32 {
        let p = |i: usize| Vec3::from_slice(&m.vertices[i].pos[..3]);
        (0..m.triangle_count()).map(|t| p(t * 3).dot(p(t * 3 + 1).cross(p(t * 3 + 2))) / 6.0).sum()
    }

    #[test]
    fn every_shape_is_a_solid_facing_outward() {
        for &kind in ShapeKind::ALL.iter().filter(|k| **k != ShapeKind::Custom) {
            let shape = Shape { kind, size_x: 1.0, size_y: 1.0, size_z: 1.0, ..Shape::default() };
            let m = build(&shape, 100.0).unwrap();
            assert!(volume(&m) > 0.01, "{kind:?} volume {}", volume(&m));
            assert!(!m.edges.is_empty(), "{kind:?} has no edges");
            // Closed: directed edges cancel out.
            let mut open: HashMap<([i32; 3], [i32; 3]), i32> = HashMap::new();
            let key = |v: &Vertex| Vec3::from_slice(&v.pos[..3]).map(|c| (c * 1e4).round()).as_ivec3().to_array();
            for t in m.vertices.chunks(3) {
                for k in 0..3 {
                    let (a, b) = (key(&t[k]), key(&t[(k + 1) % 3]));
                    *open.entry(if a < b { (a, b) } else { (b, a) }).or_default() += if a < b { 1 } else { -1 };
                }
            }
            assert!(open.values().all(|v| *v == 0), "{kind:?} is not closed");
            for v in &m.vertices {
                assert!(v.pos[..3].iter().all(|c| c.abs() <= 0.5001), "{kind:?} leaves the unit box: {:?}", v.pos);
                assert!((Vec3::from_slice(&v.normal[..3]).length() - 1.0).abs() < 1e-3, "{kind:?} normal");
            }
        }
    }

    #[test]
    fn known_solids() {
        let count = |kind| {
            let m = build(&Shape { kind, ..Shape::default() }, 100.0).unwrap();
            (m.triangle_count(), m.edges.len())
        };
        assert_eq!(count(ShapeKind::Cube), (12, 12));
        assert_eq!(count(ShapeKind::Tetrahedron), (4, 6));
        assert_eq!(count(ShapeKind::Octahedron), (8, 12));
        assert_eq!(count(ShapeKind::Icosahedron), (20, 30));
        assert_eq!(count(ShapeKind::Dodecahedron), (36, 30));
        assert_eq!(count(ShapeKind::Sphere).0, 1280);
    }

    #[test]
    fn imports_obj_and_rejects_bad_files() {
        let m = parse_obj("v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nf 1/1 2/2 3/3 -1\n").unwrap();
        assert_eq!(m.tris.len(), 2);
        assert!(parse_obj("v 0 0 0\nf 1 2 3\n").is_err());
        // Notes may follow anything, and lines are still counted right.
        let noted = "# three\nv 0 0 0 # one\nv 1 0 0#two\n  v 1 1 0\n\nf 1/1/1 2//2 -1 # face\n#f 9 9 9\n";
        assert_eq!(parse_obj(noted).unwrap().tris, [[0, 1, 2]]);
        assert!(parse_obj("# a\nv 0 0 0\nf 1 1 x # face\n").unwrap_err().contains("line 3"));
        assert!(parse_obj("v 0 0 0\nf 1 1 #1\n").unwrap().tris.is_empty());
        let ascii = "solid a\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 1 0\nendloop\nendfacet\nendsolid";
        assert_eq!(parse_stl(ascii.as_bytes()).unwrap().tris.len(), 1);
        assert!(parse_stl(&[0xff; 60]).is_err());
        // Cut off in the middle, or with something else among the numbers.
        let cut = ascii.replace("endsolid", "facet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0");
        assert!(parse_stl(cut.as_bytes()).unwrap_err().contains("incomplete"));
        assert!(parse_stl(ascii.replace("vertex 1 0 0", "vertex 1 x 0 0").as_bytes()).is_err());
        assert!(parse_obj("v 0 0 x 0\n").is_err());
        assert_eq!(parse_obj("v 0 0 0 0.5 0.5 0.5\n").unwrap().points.len(), 1);
        // One polygon just within the limit, and one just over it.
        for (corners, fine) in [(MAX_IMPORT_TRIANGLES + 2, true), (MAX_IMPORT_TRIANGLES + 3, false)] {
            let face = "v 0 0 0\nf".to_owned() + &" 1".repeat(corners);
            assert_eq!(parse_obj(&face).is_ok(), fine);
        }
        // Points nothing is made of take memory all the same.
        let dots = "v 0 0 0\n".repeat(MAX_IMPORT_POINTS);
        assert!(parse_obj(&dots).is_ok());
        assert!(parse_obj(&(dots + "v 0 0 0\n")).unwrap_err().contains("points"));
    }
}
