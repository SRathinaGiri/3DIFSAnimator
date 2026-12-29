//! Turns a project and a pose into a list of instance transforms.
//!
//! A finished form is `fold * step^i * structure` applied to one base mesh, so
//! only the matrices are ever recomputed; the GPU repeats the mesh.

use crate::equations;
use crate::project::*;
use crate::timeline::Pose;
use glam::{Affine3A, EulerRot, Mat3, Mat3A, Quat, Vec3, Vec3A, vec3};
use rayon::prelude::*;
use std::sync::{Arc, OnceLock};

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Instance {
    /// Rows of the 3x4 object-to-world matrix.
    pub rows: [[f32; 4]; 3],
    pub color: [f32; 4],
    /// Colour of the markings, for shapes that have them.
    pub accent: [f32; 4],
}

pub const MAX_INSTANCES: usize = 400_000;
pub const MAX_TRIANGLES: usize = 12_000_000;

/// Layered Julia sets may outgrow their estimate up to this many copies.
const MIN_LAYERED: usize = 150_000;

pub struct Group {
    /// 0 is the main form, n is `Project::objects[n - 1]`.
    pub object: usize,
    pub start: usize,
    pub end: usize,
}

#[derive(Default)]
pub struct Instances {
    pub list: Vec<Instance>,
    /// Which part of the list belongs to which visible object.
    pub groups: Vec<Group>,
    /// For every object, the space of the first spot it grows from.
    pub frames: Vec<Affine3A>,
    /// Set when depth or iterations were cut to stay within the budget.
    pub limited: bool,
}

/// Rz * Ry * Rx, matching the Qt version.
fn rotation(deg: Vec3) -> Mat3A {
    Mat3A::from_quat(Quat::from_euler(EulerRot::ZYX, deg.z.to_radians(), deg.y.to_radians(), deg.x.to_radians()))
}

fn map(scale: f32, rotation: [f32; 3], offset: [f32; 3]) -> IfsMap {
    IfsMap { scale, rotation, offset }
}

/// The map set behind each named structure.
pub fn structure_maps(kind: StructureKind, custom: &[IfsMap]) -> Vec<IfsMap> {
    let grid = |keep: fn(i32) -> bool| {
        let mut v = Vec::new();
        for x in -1..=1 {
            for y in -1..=1 {
                for z in -1..=1i32 {
                    if keep([x, y, z].iter().filter(|c| **c == 0).count() as i32) {
                        v.push(map(1.0 / 3.0, [0.0; 3], [x, y, z].map(|c: i32| c as f32 * 2.0 / 3.0)));
                    }
                }
            }
        }
        v
    };
    let corners = |scale: f32, at: f32| {
        (0..8).map(move |i| map(scale, [0.0; 3], [0, 1, 2].map(|b| if i >> b & 1 == 0 { -at } else { at })))
    };
    match kind {
        StructureKind::None => vec![],
        StructureKind::Custom => custom.to_vec(),
        StructureKind::Menger => grid(|zeros| zeros < 2),
        StructureKind::Vicsek => grid(|zeros| zeros >= 2),
        StructureKind::Cantor => corners(1.0 / 3.0, 2.0 / 3.0).collect(),
        StructureKind::Sierpinski => crate::mesh::TETRAHEDRON.iter().map(|c| map(0.5, [0.0; 3], (*c * 0.5).to_array())).collect(),
        StructureKind::Octa => [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z]
            .iter()
            .map(|c| map(0.5, [0.0; 3], (*c * 0.5).to_array()))
            .collect(),
        StructureKind::Jerusalem => {
            // Corner cubes of ratio k and edge cubes of ratio k^2, with 2k + k^2 = 1.
            let k = 2f32.sqrt() - 1.0;
            let mut v: Vec<IfsMap> = corners(k, 1.0 - k).collect();
            for axis in 0..3 {
                for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                    let mut o = [0.0; 3];
                    o[(axis + 1) % 3] = a * (1.0 - k * k);
                    o[(axis + 2) % 3] = b * (1.0 - k * k);
                    v.push(map(k * k, [0.0; 3], o));
                }
            }
            v
        }
        StructureKind::AmazingBox => corners(0.45, 0.68)
            .enumerate()
            .map(|(i, m)| IfsMap { rotation: [12.0 + i as f32 * 2.0, 18.0 - i as f32, 10.0 + i as f32 * 1.5], ..m })
            .collect(),
        StructureKind::Tree => (0..4)
            .map(|i| {
                let a = 90.0 * i as f32 + 20.0;
                let (s, c) = a.to_radians().sin_cos();
                map(0.68, [-s * 34.0, c * 34.0, a * 0.5], [c * 0.38, s * 0.38, 1.52])
            })
            .collect(),
        StructureKind::Spiral => vec![map(0.86, [14.0, 0.0, 28.0], [0.0, 0.25, 1.05]), map(0.42, [-55.0, 20.0, 80.0], [0.6, -0.3, 0.7])],
        // Curved maps, placed by `equations`.
        StructureKind::Julia
        | StructureKind::Apollonian
        | StructureKind::Hopf
        | StructureKind::Lorenz
        | StructureKind::Aizawa
        | StructureKind::Thomas
        | StructureKind::Halvorsen
        | StructureKind::Field
        | StructureKind::Falling
        | StructureKind::Orbits => vec![],
    }
}

/// Structures whose intermediate generations are part of the picture.
pub fn keeps_levels(shape: &Shape) -> bool {
    match shape.structure {
        StructureKind::Tree | StructureKind::Spiral | StructureKind::AmazingBox => true,
        StructureKind::Custom => shape.structure_keep,
        _ => false,
    }
}

pub fn map_affine(m: &IfsMap, half: Vec3, twist: f32, spread: f32) -> Affine3A {
    let r = rotation(Vec3::from(m.rotation)) * Mat3A::from_rotation_z(twist.to_radians());
    Affine3A { matrix3: r * m.scale, translation: Vec3A::from(Vec3::from(m.offset) * half * spread) }
}

fn branch_count(maps: usize, depth: u32, keep: bool) -> usize {
    let pow = |d| maps.checked_pow(d).unwrap_or(usize::MAX);
    if keep { (0..=depth).fold(0usize, |n, d| n.saturating_add(pow(d))) } else { pow(depth) }
}

/// Every branch transform with a 0..=1 value for branch colouring.
fn branches(maps: &[Affine3A], depth: u32, keep: bool) -> Vec<(Affine3A, f32)> {
    let mut out = Vec::new();
    let mut level = vec![(Affine3A::IDENTITY, 0.0)];
    for d in 0..depth {
        let next: Vec<(Affine3A, f32)> = level
            .iter()
            .flat_map(|(a, tag)| {
                maps.iter().enumerate().map(move |(i, m)| {
                    let own = i as f32 / (maps.len().max(2) - 1) as f32;
                    (*a * *m, if keep { (d + 1) as f32 / depth as f32 } else if d == 0 { own } else { *tag })
                })
            })
            .collect();
        if keep {
            out.append(&mut level);
        }
        level = next;
    }
    out.append(&mut level);
    out
}

/// The three mirrors that meet in one corner and make up a mirrored ball.
pub fn mirrors(mode: FoldMode) -> [Vec3; 3] {
    let half = std::f32::consts::FRAC_1_SQRT_2;
    match mode {
        FoldMode::StarMirrors => {
            // Meeting at 36, 60 and 90 degrees, like the facets of an icosahedron.
            let a = (std::f32::consts::PI / 5.0).cos();
            [Vec3::X, vec3(-a, -0.5, (0.75 - a * a).sqrt()), Vec3::Y]
        }
        _ => [vec3(half, -half, 0.0), vec3(0.0, half, -half), Vec3::Z],
    }
}

/// Every way of looking from mirror to mirror: 48 for a cube, 120 for a star.
fn mirrored(mode: FoldMode) -> &'static [Mat3A] {
    static BOTH: [OnceLock<Vec<Mat3A>>; 2] = [const { OnceLock::new() }; 2];
    BOTH[(mode == FoldMode::StarMirrors) as usize].get_or_init(|| {
        let flips = mirrors(mode).map(|n| {
            let n = Vec3A::from(n);
            Mat3A::from_cols(Vec3A::X - 2.0 * n.x * n, Vec3A::Y - 2.0 * n.y * n, Vec3A::Z - 2.0 * n.z * n)
        });
        let mut all = vec![Mat3A::IDENTITY];
        let mut i = 0;
        while i < all.len() {
            for f in flips {
                let m = all[i] * f;
                if !all.iter().any(|a| a.abs_diff_eq(m, 1e-3)) {
                    all.push(m);
                }
            }
            i += 1;
        }
        all
    })
}

pub fn fold_matrices(mode: FoldMode, count: i32) -> Vec<Mat3A> {
    let n = count.max(2);
    let spin = |i: i32| Mat3A::from_rotation_z(std::f32::consts::TAU * i as f32 / n as f32);
    let flip = |x: f32, y: f32, z: f32| Mat3A::from_diagonal(vec3(x, y, z));
    match mode {
        FoldMode::None => vec![Mat3A::IDENTITY],
        FoldMode::Mirror => vec![Mat3A::IDENTITY, flip(-1.0, 1.0, 1.0)],
        FoldMode::PolyFold => (0..n).map(spin).collect(),
        FoldMode::Symmetry => (0..n).flat_map(|i| [spin(i), spin(i) * flip(-1.0, 1.0, 1.0)]).collect(),
        FoldMode::Dihedral => (0..n).flat_map(|i| [spin(i), spin(i) * flip(1.0, -1.0, -1.0)]).collect(),
        FoldMode::Octant => (0..8).map(|i| flip([1.0, -1.0][i & 1], [1.0, -1.0][i >> 1 & 1], [1.0, -1.0][i >> 2])).collect(),
        FoldMode::CubeMirrors | FoldMode::StarMirrors => mirrored(mode).to_vec(),
        FoldMode::Tetrahedral | FoldMode::Octahedral => {
            // Rotations among the signed permutation matrices.
            let axes = [Vec3A::X, Vec3A::Y, Vec3A::Z];
            let mut v = Vec::new();
            for (perm, even) in
                [([0, 1, 2], true), ([1, 2, 0], true), ([2, 0, 1], true), ([0, 2, 1], false), ([2, 1, 0], false), ([1, 0, 2], false)]
            {
                if mode == FoldMode::Tetrahedral && !even {
                    continue;
                }
                for signs in 0..8 {
                    let s = |b: usize| if signs >> b & 1 == 0 { 1.0 } else { -1.0 };
                    let m = Mat3A::from_cols(axes[perm[0]] * s(0), axes[perm[1]] * s(1), axes[perm[2]] * s(2));
                    if m.determinant() > 0.0 {
                        v.push(m);
                    }
                }
            }
            v
        }
    }
}

/// The step applied between iteration `i` and `i + 1`.
fn step(t: &Transform, rule: IterationRule, i: usize) -> Affine3A {
    let mut scale = vec3(t.scale_x, t.scale_y, t.scale_z);
    let mut turn = 1.0;
    match rule {
        IterationRule::Repeat => {}
        IterationRule::Alternate => turn = if i % 2 == 0 { 1.0 } else { -1.0 },
        IterationRule::Accelerate => turn = (i + 1) as f32 * 0.25,
        IterationRule::Wave => turn = (i as f32 * 0.6).sin() * 1.5,
        IterationRule::Reflect => scale.x = -scale.x,
    }
    Affine3A {
        matrix3: rotation(vec3(t.rotate_x, t.rotate_y, t.rotate_z) * turn) * Mat3A::from_diagonal(scale),
        translation: Vec3A::new(t.add_x, t.add_y, t.add_z),
    }
}

fn hue_matrix(deg: f32) -> Mat3 {
    // Rotation about the grey axis.
    Mat3::from_axis_angle(Vec3::ONE.normalize(), deg.to_radians())
}

fn rgb(c: Rgb) -> Vec3 {
    Vec3::from(c.map(|v| v as f32 / 255.0))
}

fn gradient(colors: [Rgb; 3], t: f32) -> Vec3 {
    let [l, c, r] = colors.map(rgb);
    if t <= 0.5 { l.lerp(c, t * 2.0) } else { c.lerp(r, t * 2.0 - 1.0) }
}

fn half_size(s: &Shape) -> Vec3 {
    vec3(s.size_x, s.size_y, s.size_z) * 0.5
}

/// Everything one object repeats, before it is placed in the scene.
struct Form {
    /// Copies of an equation structure, instead of maps.
    cloud: Option<Arc<equations::Cloud>>,
    maps: Vec<Affine3A>,
    folds: Vec<Mat3A>,
    keep: bool,
    depth: u32,
    iterations: usize,
}

impl Form {
    fn new(shape: &Shape, tr: &Transform) -> Self {
        let half = half_size(shape);
        let maps: Vec<Affine3A> =
            structure_maps(shape.structure, &shape.maps).iter().map(|m| map_affine(m, half, tr.twist, tr.spread)).collect();
        Self {
            folds: fold_matrices(shape.fold_mode, shape.fold_count),
            keep: keeps_levels(shape),
            cloud: equations::is_equation(shape.structure).then(|| equations::cloud(shape, tr, shape.structure_depth, 0)),
            depth: if maps.is_empty() && !equations::is_equation(shape.structure) { 0 } else { shape.structure_depth.max(1) as u32 },
            iterations: (tr.iterations.clamp(1.0, MAX_ITERATIONS as f32) - 1e-4).ceil().max(1.0) as usize,
            maps,
        }
    }

    fn per_iteration(&self) -> usize {
        let branches = self.cloud.as_ref().map_or_else(|| branch_count(self.maps.len(), self.depth, self.keep), |c| c.len());
        branches.saturating_mul(self.folds.len())
    }

    fn count(&self) -> usize {
        self.per_iteration().saturating_mul(self.iterations)
    }

    /// Give up depth first, then iterations.
    fn trim(&mut self, budget: usize, shape: &Shape, tr: &Transform) {
        while self.depth > 1 && self.count() > budget {
            self.depth -= 1;
            if self.cloud.is_some() {
                self.cloud = Some(equations::cloud(shape, tr, self.depth as i32, 0));
            }
        }
        if self.count() > budget {
            self.iterations = (budget / self.per_iteration()).max(1);
        }
    }

    /// Transform, colour position and growth of every copy, iteration by iteration.
    fn copies(&self, shape: &Shape, tr: &Transform, source: ColorSource) -> Vec<Part> {
        let spread_out = |cloud: &equations::Cloud| -> Vec<(Affine3A, f32)> {
            let half = half_size(shape);
            let half = if equations::moves(shape.structure) { Vec3::splat(half.max_element()) } else { half };
            let half = Vec3A::from(half) * tr.spread;
            cloud.iter().map(|(a, t)| (Affine3A { matrix3: a.matrix3, translation: a.translation * half }, *t)).collect()
        };
        let mut branch = match &self.cloud {
            None => branches(&self.maps, self.depth, self.keep),
            Some(cloud) => spread_out(cloud),
        };
        let (each, whole) = (shape.warp != Warp::None && shape.warp_each, shape.warp != Warp::None && !shape.warp_each);
        let mut torn = vec![false; branch.len()];
        // Julia layers with a constant of their own.
        let layered = shape.structure == StructureKind::Julia && tr.twist != 0.0 && !each;
        if layered {
            // Work the slices out side by side; the loop below finds them ready.
            (1..self.iterations).into_par_iter().for_each(|i| drop(equations::cloud(shape, tr, self.depth as i32, i)));
        }
        // Slices differ in size, so hold the total to what was promised.
        let most = self.count();
        let iter_f = tr.iterations.clamp(1.0, MAX_ITERATIONS as f32);
        let mut out = Vec::with_capacity(self.count());
        let mut current = Affine3A::IDENTITY;
        for i in 0..self.iterations {
            let lift = (tr.raise + tr.raise_step * i as f32).clamp(-90.0, 90.0);
            let lifted = Affine3A::from_rotation_y(-lift.to_radians());
            // The newest iteration grows in while its count is fractional.
            let grown = (iter_f - i as f32).clamp(0.0, 1.0);
            if layered && i > 0 {
                branch = spread_out(&equations::cloud(shape, tr, self.depth as i32, i));
                torn = vec![false; branch.len()];
            }
            for (f, fold) in self.folds.iter().enumerate() {
                for ((b, tag), torn) in branch.iter().zip(&torn) {
                    if *torn {
                        continue;
                    }
                    let a = if lift == 0.0 { current * *b } else { current * lifted * *b };
                    let mut at = Affine3A { matrix3: *fold * a.matrix3 * grown, translation: *fold * a.translation };
                    if whole {
                        let Some(bent) = equations::warped(&at, shape, tr, 12.0) else { continue };
                        at = bent;
                    }
                    let t = match source {
                        ColorSource::Depth => *tag,
                        ColorSource::Fold => f as f32 / (self.folds.len().max(2) - 1) as f32,
                        _ => i as f32 / (iter_f - 1.0).max(1e-3),
                    };
                    out.push(Part { at, t, grown });
                }
            }
            let step = step(tr, shape.rule, i);
            if each {
                // Not linear, so the steps cannot be gathered into one matrix.
                branch.par_iter_mut().zip(&mut torn).for_each(|((b, _), torn)| match equations::warped(&(step * *b), shape, tr, 2.0) {
                    Some(bent) if !*torn => *b = bent,
                    _ => *torn = true,
                });
            } else {
                current = current * step;
            }
        }
        out.truncate(most.max(MIN_LAYERED));
        out
    }
}

#[derive(Clone, Copy)]
struct Part {
    at: Affine3A,
    t: f32,
    grown: f32,
}

/// Outward directions for each way of growing on a parent.
fn directions(o: &Object) -> Vec<Vec3> {
    let n = o.side_count.max(2);
    let ring = |i: i32| std::f32::consts::TAU * i as f32 / n as f32;
    match o.sides {
        Sides::Center => vec![Vec3::ZERO],
        Sides::Top => vec![Vec3::Z],
        Sides::Ends => vec![Vec3::Z, Vec3::NEG_Z],
        Sides::All => vec![Vec3::Z, Vec3::X, Vec3::Y, Vec3::NEG_X, Vec3::NEG_Y, Vec3::NEG_Z],
        Sides::Around => (0..n).map(|i| vec3(ring(i).cos(), ring(i).sin(), 0.0)).collect(),
        Sides::Corners => (0..8).map(|i| vec3([1.0, -1.0][i & 1], [1.0, -1.0][i >> 1 & 1], [1.0, -1.0][i >> 2]).normalize()).collect(),
        // Evenly scattered over a sphere by the golden angle.
        Sides::Everywhere => (0..n)
            .map(|i| {
                let z = 1.0 - (2 * i + 1) as f32 / n as f32;
                let (s, c) = (i as f32 * 2.399_963).sin_cos();
                vec3(c, s, 0.0) * (1.0 - z * z).sqrt() + Vec3::Z * z
            })
            .collect(),
    }
}

/// Where an object sits on one copy of its parent, in that copy's space.
fn placements(o: &Object, parent_half: Vec3) -> Vec<Affine3A> {
    let turn = rotation(Vec3::from(o.turn)) * o.size;
    directions(o)
        .into_iter()
        .map(|d| {
            if d == Vec3::ZERO {
                return Affine3A { matrix3: turn, translation: Vec3A::ZERO };
            }
            // X points outward and Z stays as upright as it can.
            let up = if d.z.abs() > 0.99 { Vec3::NEG_X * d.z.signum() } else { Vec3::Z };
            let y = up.cross(d).normalize();
            let out = Mat3A::from_cols(d.into(), y.into(), d.cross(y).into());
            // Distance to the surface of the ellipsoid inside the parent's box.
            let surface = 1.0 / (d / parent_half).length();
            Affine3A { matrix3: out * turn, translation: (d * surface * o.distance).into() }
        })
        .collect()
}

fn standing(o: &Object) -> Affine3A {
    Affine3A { matrix3: rotation(Vec3::from(o.turn)) * o.size, translation: Vec3::from(o.position).into() }
}

/// Size of an object while it grows in or shrinks away. The main form always
/// stays, whatever object's motion it may be standing in for.
fn presence(pose: &Pose, n: usize) -> f32 {
    if n == 0 { 1.0 } else { (1.0 - pose.of(n).absent).max(0.0) }
}

/// How many copies of each object the scene asks for, before any limit.
pub fn requested_copies(p: &Project, pose: &Pose) -> Vec<usize> {
    let mut asked: Vec<usize> = Vec::with_capacity(p.objects.len() + 1);
    for n in 0..=p.objects.len() {
        let own = Form::new(p.shape_of(n), pose.of(n)).count();
        let places = p.parent_of(n).map_or(1, |parent| {
            let o = &p.objects[n - 1];
            asked[parent].div_ceil(o.every.max(1) as usize).saturating_mul(directions(o).len())
        });
        asked.push(if presence(pose, n) < 1e-3 { 0 } else { own.saturating_mul(places) });
    }
    asked
}

/// Split the budget: small requests are met and the large ones share the rest.
fn shares(asked: &[usize], budget: &[usize]) -> Vec<usize> {
    let cost: Vec<f64> = asked.iter().zip(budget).map(|(a, b)| *a as f64 / *b as f64).collect();
    if cost.iter().sum::<f64>() <= 1.0 {
        return asked.to_vec();
    }
    let mut order: Vec<usize> = (0..asked.len()).collect();
    order.sort_by(|a, b| cost[*a].total_cmp(&cost[*b]));
    let mut out = vec![0; asked.len()];
    let mut left = 1.0;
    for (done, i) in order.iter().enumerate() {
        let share = cost[*i].min(left / (asked.len() - done) as f64);
        left -= share;
        out[*i] = if share >= cost[*i] { asked[*i] } else { ((share * budget[*i] as f64) as usize).max(1) };
    }
    out
}

/// Place every copy of every object. `mesh_triangles` holds the triangle count
/// of each object's mesh, which decides how many copies are affordable.
pub fn build(p: &Project, pose: &Pose, mesh_triangles: &[usize]) -> Instances {
    let objects = p.objects.len() + 1;
    let m = &p.material;
    let budget: Vec<usize> = (0..objects)
        .map(|n| if p.is_visible(n) { MAX_INSTANCES.min(MAX_TRIANGLES / mesh_triangles[n].max(1)).max(1) } else { MAX_INSTANCES })
        .collect();
    let share = shares(&requested_copies(p, pose), &budget);
    let deepest = (0..objects).map(|n| p.level_of(n)).max().unwrap_or(0).max(1);

    let mut limited = false;
    let mut placed: Vec<Vec<Part>> = Vec::with_capacity(objects);
    let mut frames = Vec::with_capacity(objects);
    // (copy, colour position) of everything drawn.
    let mut raw: Vec<(Affine3A, f32, f32)> = Vec::new();
    let mut groups = Vec::new();
    for n in 0..objects {
        let (shape, tr) = (p.shape_of(n), pose.of(n));
        let mut form = Form::new(shape, tr);
        // Every spot this object grows from.
        let mut spots: Vec<(Affine3A, f32)> = match p.parent_of(n) {
            None => vec![(if n == 0 { Affine3A::IDENTITY } else { standing(&p.objects[n - 1]) }, 1.0)],
            Some(parent) => {
                let o = &p.objects[n - 1];
                let sides = placements(o, half_size(p.shape_of(parent)));
                let on = placed[parent].iter().step_by(o.every.max(1) as usize);
                on.flat_map(|c| sides.iter().map(move |s| (c.at * *s, c.grown))).collect()
            }
        };
        frames.push(spots.first().map_or(Affine3A::IDENTITY, |s| s.0));
        let presence = presence(pose, n);
        if presence < 1e-3 {
            spots.clear();
        } else if presence != 1.0 {
            spots.iter_mut().for_each(|s| s.0.matrix3 *= presence);
        }
        let asked = spots.len().saturating_mul(form.count());
        if asked > share[n] {
            // Shed the smallest spots and the last copies about equally.
            limited = true;
            let keep = (spots.len() as f64 * (share[n] as f64 / asked as f64).sqrt()).ceil() as usize;
            let keep = keep.clamp(1, share[n].min(spots.len()));
            if keep < spots.len() {
                let size = |s: &(Affine3A, f32)| s.0.matrix3.determinant().abs();
                spots.sort_by(|a, b| size(b).total_cmp(&size(a)));
                spots.truncate(keep);
            }
            form.trim((share[n] / keep).max(1), shape, tr);
        }
        let copies = form.copies(shape, tr, m.gradient_source);
        let all: Vec<Part> = spots
            .par_iter()
            .flat_map_iter(|(spot, parent_grown)| {
                copies.iter().filter_map(move |c| {
                    let at = *spot * c.at;
                    let r = at.matrix3;
                    let size = r.x_axis.length_squared() + r.y_axis.length_squared() + r.z_axis.length_squared();
                    let sane = at.is_finite() && (1e-12..=1e12).contains(&size) && at.translation.length_squared() <= 1e12;
                    sane.then_some(Part { at, t: c.t, grown: c.grown * parent_grown })
                })
            })
            .collect();
        if p.is_visible(n) {
            let start = raw.len();
            raw.extend(all.iter().map(|c| {
                let t = match m.gradient_source {
                    ColorSource::Height => c.at.translation.z,
                    ColorSource::Radius => c.at.translation.length(),
                    ColorSource::Level => p.level_of(n) as f32 / deepest as f32,
                    _ => c.t,
                };
                (c.at, t, c.grown)
            }));
            groups.push(Group { object: n, start, end: raw.len() });
        }
        placed.push(all);
    }

    if matches!(m.gradient_source, ColorSource::Height | ColorSource::Radius) {
        let (lo, hi) = raw.iter().fold((f32::MAX, f32::MIN), |(lo, hi), r| (lo.min(r.1), hi.max(r.1)));
        let range = if hi - lo > 1e-5 { hi - lo } else { f32::INFINITY };
        raw.par_iter_mut().for_each(|r| r.1 = (r.1 - lo) / range);
    }

    let alpha = m.alpha / 100.0;
    let phase = m.gradient_cycles * pose.progress;
    let mut list = Vec::with_capacity(raw.len());
    for g in &groups {
        let own = g.object.checked_sub(1).map(|i| &p.objects[i]).filter(|o| o.own_colors).map(|o| o.colors);
        let colors = own.or(m.gradient_enabled.then_some([m.gradient_left, m.gradient_mid, m.gradient_right]));
        // The main hue turns everything; an object's own hue comes on top.
        let degrees = pose.transform.hue + if g.object == 0 { 0.0 } else { pose.of(g.object).hue };
        let hue = hue_matrix(degrees);
        let turned = |c: Vec3| if degrees == 0.0 { c } else { (hue * c).clamp(Vec3::ZERO, Vec3::ONE) };
        let shine = 1.0 + p.shape_of(g.object).shine;
        let accent = turned(rgb(p.shape_of(g.object).petal.marking_color)).extend(1.0).to_array();
        list.par_extend(raw[g.start..g.end].par_iter().map(|(a, t, grown)| {
            let color = if let Some(colors) = colors {
                let mut t = t.clamp(0.0, 1.0).powf(1.0 / m.gradient_speed);
                if phase != 0.0 {
                    // There-and-back so the gradient cycles without a seam.
                    t = 1.0 - (2.0 * (t * 0.5 + phase).rem_euclid(1.0) - 1.0).abs();
                }
                gradient(colors, t)
            } else {
                rgb(m.color)
            };
            let (r, t) = (Mat3::from(a.matrix3).transpose(), a.translation);
            Instance {
                rows: [r.x_axis.extend(t.x).to_array(), r.y_axis.extend(t.y).to_array(), r.z_axis.extend(t.z).to_array()],
                color: (turned(color) * shine).extend(alpha * grown).to_array(),
                accent,
            }
        }));
    }
    Instances { list, groups, frames, limited }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timeline::pose_at;

    fn at(i: &Instance) -> Vec3 {
        Vec3::new(i.rows[0][3], i.rows[1][3], i.rows[2][3])
    }

    fn count(p: &Project) -> usize {
        build(p, &pose_at(p, 0), &[12]).list.len()
    }

    #[test]
    fn matches_the_qt_recurrence() {
        let mut p = Project::default();
        p.transform = Transform {
            scale_x: 0.9, scale_y: 0.8, scale_z: 1.1, rotate_x: 10.0, rotate_y: 20.0, rotate_z: 30.0,
            add_x: 1.0, add_y: 2.0, add_z: 3.0, iterations: 6.0, ..Transform::default()
        };
        let list = build(&p, &pose_at(&p, 0), &[12]).list;
        // geometry.py: t' = step * t + add, with step = Rz Ry Rx * diag(scale).
        let (d, s) = ([10f32, 20.0, 30.0].map(f32::to_radians), vec3(0.9, 0.8, 1.1));
        let step = Mat3::from_rotation_z(d[2]) * Mat3::from_rotation_y(d[1]) * Mat3::from_rotation_x(d[0]) * Mat3::from_diagonal(s);
        let mut t = Vec3::ZERO;
        for inst in &list {
            assert!((at(inst) - t).length() < 1e-4, "{:?} vs {t:?}", at(inst));
            t = step * t + vec3(1.0, 2.0, 3.0);
        }
        assert_eq!(list.len(), 6);
    }

    #[test]
    fn copies_multiply() {
        let mut p = Project::default();
        p.transform.iterations = 2.0;
        for (fold, n) in [
            (FoldMode::None, 1), (FoldMode::Mirror, 2), (FoldMode::PolyFold, 4), (FoldMode::Symmetry, 8),
            (FoldMode::Dihedral, 8), (FoldMode::Octant, 8), (FoldMode::Tetrahedral, 12), (FoldMode::Octahedral, 24),
            (FoldMode::CubeMirrors, 48), (FoldMode::StarMirrors, 120),
        ] {
            p.shape.fold_mode = fold;
            assert_eq!(count(&p), n * 2, "{fold:?}");
        }
        p.shape.fold_mode = FoldMode::None;
        p.transform.iterations = 1.0;
        p.shape.structure_depth = 2;
        for (s, n) in [
            (StructureKind::Sierpinski, 16), (StructureKind::Menger, 400), (StructureKind::Jerusalem, 400),
            (StructureKind::Cantor, 64), (StructureKind::Vicsek, 49), (StructureKind::Octa, 36), (StructureKind::Tree, 21),
        ] {
            p.shape.structure = s;
            assert_eq!(count(&p), n, "{s:?}");
        }
    }

    #[test]
    fn budget_is_respected() {
        let mut p = Project::default();
        p.shape.structure = StructureKind::Menger;
        p.shape.structure_depth = 12;
        p.shape.fold_mode = FoldMode::Symmetry;
        p.shape.fold_count = 64;
        p.transform.iterations = 400.0;
        let r = build(&p, &pose_at(&p, 0), &[1280]);
        assert!(r.limited && !r.list.is_empty() && r.list.len() * 1280 <= MAX_TRIANGLES);
    }

    #[test]
    fn runaway_scales_do_not_reach_the_gpu() {
        let mut p = Project::default();
        p.transform.scale_x = 5.0;
        p.transform.iterations = 400.0;
        let r = build(&p, &pose_at(&p, 0), &[12]);
        assert!(!r.list.is_empty());
        assert!(r.list.iter().all(|i| i.rows.iter().flatten().all(|v| v.is_finite() && v.abs() < 1e7)));
    }

    #[test]
    fn fractional_iterations_grow() {
        let mut p = Project::default();
        p.transform.iterations = 2.25;
        let list = build(&p, &pose_at(&p, 0), &[12]).list;
        assert_eq!(list.len(), 3);
        assert!((list[2].color[3] - 0.9 * 0.25).abs() < 1e-3);
    }

    #[test]
    fn objects_grow_on_every_side_of_every_copy() {
        let mut p = Project::default();
        p.shape.kind = ShapeKind::Sphere;
        p.transform = Transform { iterations: 3.0, add_x: 10.0, ..Transform::default() };
        let child = Object { size: 0.5, transform: Transform { iterations: 2.0, add_x: 1.0, ..Transform::default() }, ..Object::default() };
        p.add_object(child.clone());
        let pose = pose_at(&p, 0);
        assert_eq!(requested_copies(&p, &pose), [3, 36]);
        let r = build(&p, &pose, &[12, 12]);
        assert_eq!(r.list.len(), 39);
        // On the unit sphere, then half a unit further out, around each copy.
        for (n, i) in r.list[3..].iter().enumerate() {
            let centre = Vec3::X * 10.0 * (n / 12) as f32;
            let want = if n % 2 == 0 { 1.0 } else { 1.5 };
            assert!(((at(i) - centre).length() - want).abs() < 1e-4, "{n}: {:?}", at(i));
        }
        assert!((r.frames[1].translation - Vec3A::Z).length() < 1e-5);

        for (sides, n) in [(Sides::Top, 1), (Sides::Ends, 2), (Sides::Around, 6), (Sides::Corners, 8), (Sides::Everywhere, 6), (Sides::Center, 1)] {
            p.objects[0].sides = sides;
            assert_eq!(requested_copies(&p, &pose)[1], 3 * n * 2, "{sides:?}");
            assert!(placements(&p.objects[0], Vec3::ONE).iter().all(|a| (a.matrix3.determinant() - 0.125).abs() < 1e-4));
        }
        // A third level, on every second copy of the second.
        p.objects[0] = child.clone();
        p.add_object(Object { parent: Some(1), every: 2, ..child });
        assert_eq!(requested_copies(&p, &pose_at(&p, 0)), [3, 36, 18 * 12]);
        // Hidden objects still carry their children.
        p.hide_main = true;
        let r = build(&p, &pose_at(&p, 0), &[12; 3]);
        assert_eq!((r.list.len(), r.groups[0].object), (36 + 216, 1));
    }

    #[test]
    fn deep_nesting_stays_within_budget() {
        let mut p = crate::presets::starter("Nautilus").unwrap();
        for n in 0..5 {
            p.nest(n, usize::MAX);
        }
        let r = build(&p, &pose_at(&p, 0), &[320; 6]);
        assert!(r.limited);
        assert_eq!(r.groups.len(), 6);
        assert!(r.groups.iter().all(|g| g.end > g.start));
        assert!(r.list.len() <= MAX_INSTANCES && r.list.len() * 320 <= MAX_TRIANGLES, "{}", r.list.len());
    }
}
