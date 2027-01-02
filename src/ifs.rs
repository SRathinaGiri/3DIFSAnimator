//! Turns a project and a pose into a list of instance transforms.
//!
//! A finished form is `fold * step^i * structure` applied to one base mesh, so
//! only the matrices are ever recomputed; the GPU repeats the mesh.

use crate::effects::{Build, Works};
use crate::equations;
use crate::letters::{self, Crowd, Words};
use crate::magnet;
use crate::path::Track;
use crate::scatter::Apart;
use crate::project::*;
use crate::tails;
use crate::timeline::{Clock, Film, Pose};
use glam::{Affine3A, EulerRot, Mat3, Mat3A, Quat, Vec3, Vec3A, vec3};
use rayon::prelude::*;
use std::collections::HashSet;
use std::sync::{Arc, OnceLock};

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Instance {
    /// Rows of the 3x4 object-to-world matrix.
    pub rows: [[f32; 4]; 3],
    pub color: [f32; 4],
    /// Colour of the markings, for shapes that have them, and how far the shape
    /// has melted towards the target of its mesh.
    pub accent: [f32; 4],
    /// How far it is scattered, its seed and [`ScatterWay`], the reach, and the
    /// rounds of drifting so far. All zero for a whole copy.
    pub burst: [f32; 4],
    /// The middle of the whole form, and the size of its pieces.
    pub middle: [f32; 4],
    /// Another [`ScatterWay`] the pieces change over to plus how far they have,
    /// then its reach, the height of its middle and its size of pieces. All zero
    /// if there is none.
    pub veer: [f32; 4],
    /// Twice the number of its [`crate::project::Look`] plus how clear it is, then
    /// tint, rainbow and bend. Below 0 for trails that give light.
    pub surface: [f32; 4],
    /// First how much of it is left while it fades; 1 if it does not.
    pub left: [f32; 4],
}

pub const MAX_INSTANCES: usize = 400_000;
pub const MAX_TRIANGLES: usize = 12_000_000;

/// Layered Julia sets may outgrow their estimate up to this many copies.
const MIN_LAYERED: usize = 150_000;

pub struct Group {
    /// 0 is the main form, n is `Project::objects[n - 1]`.
    pub object: usize,
    /// The mesh its copies are drawn with, one of [`looks`].
    pub mesh: usize,
    /// Trails rather than the copies themselves.
    pub tail: bool,
    pub start: usize,
    pub end: usize,
}

/// A shape and, if that is a text, what it says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    pub kind: ShapeKind,
    pub says: Words,
    /// A single letter, as large as in its line.
    pub letter: bool,
}

impl Face {
    fn plain(kind: ShapeKind) -> Self {
        Self { kind, says: Words::NONE, letter: false }
    }

    /// The shape to build a mesh from.
    pub fn shape(&self, of: &Shape) -> Shape {
        let mut s = Shape { kind: self.kind, ..of.clone() };
        if self.kind == ShapeKind::Text {
            s.text.says = self.says.text().into();
            s.text.cut = if self.letter { LetterCut::Letters } else { LetterCut::Whole };
        }
        s
    }
}

/// One stage of an object, letter by letter.
struct Scene {
    /// Nothing for a blank.
    faces: Vec<Option<Face>>,
    /// Place and size of each letter, for a shape of size 1.
    spots: Vec<(Vec3, f32)>,
}

/// Who plays the part of each copy, all through the animation. Shapes other
/// than text have a single letter: themselves.
struct Cast {
    cut: LetterCut,
    scenes: Vec<Scene>,
}

impl Cast {
    fn of(p: &Project, n: usize) -> Self {
        let l = &p.shape_of(n).text;
        let mut cut = LetterCut::Whole;
        let mut scenes: Vec<Scene> = vec![];
        for stage in p.forms_of(n) {
            let scene = match scenes.last() {
                _ if stage.kind == ShapeKind::Text => {
                    let set = letters::layout(l, stage.says);
                    let face = |c: &letters::Letter| (!c.gap).then_some(Face { kind: stage.kind, says: c.text, letter: true });
                    match l.cut {
                        LetterCut::Whole => Scene { faces: vec![(!set.letters.is_empty()).then_some(Face { kind: stage.kind, says: stage.says, letter: false })], spots: vec![(Vec3::ZERO, 1.0)] },
                        LetterCut::Letters => {
                            cut = l.cut;
                            let k = set.scale(l.thick);
                            let (faces, spots) = set.letters.iter().filter(|c| !c.gap).map(|c| (face(c), (vec3(c.at.x - set.middle.x, 0.0, c.at.y - set.middle.y) * k, k))).unzip();
                            Scene { faces, spots }
                        }
                        LetterCut::Turns => {
                            cut = l.cut;
                            let faces: Vec<_> = set.letters.iter().map(face).collect();
                            Scene { spots: vec![(Vec3::ZERO, LETTER); faces.len()], faces }
                        }
                    }
                }
                // Every letter of a text turns into the shape that follows.
                Some(last) => Scene { faces: last.faces.iter().map(|f| f.map(|_| Face::plain(stage.kind))).collect(), spots: last.spots.clone() },
                None => Scene { faces: vec![Some(Face::plain(stage.kind))], spots: vec![(Vec3::ZERO, 1.0)] },
            };
            scenes.push(scene);
        }
        Self { cut, scenes }
    }

    /// How many letters stand side by side in every copy.
    fn count(&self) -> usize {
        if self.cut == LetterCut::Letters { self.scenes.iter().map(|s| s.faces.len()).max().unwrap_or(1).max(1) } else { 1 }
    }

    /// The scene before a place along the stages, the one after, and how far on.
    fn between(&self, form: f32) -> (usize, usize, f32) {
        let last = self.scenes.len() - 1;
        let form = form.clamp(0.0, last as f32);
        let k = (form as usize).min(last.saturating_sub(1));
        (k, (k + 1).min(last), form - k as f32)
    }

    fn role(&self, scene: usize, letter: usize) -> Option<(Face, Vec3, f32)> {
        let s = &self.scenes[scene];
        let i = if self.cut == LetterCut::Turns { letter % s.faces.len().max(1) } else { letter };
        let (at, size) = *s.spots.get(i)?;
        Some(((*s.faces.get(i)?)?, at, size))
    }

    /// Place and size of a letter, if it is there.
    fn spot(&self, form: f32, letter: usize) -> Option<(Vec3, f32)> {
        let (a, b, t) = self.between(form);
        let (p, r, q, s) = match (self.role(a, letter), self.role(b, letter)) {
            (Some(a), Some(b)) => (a.1, a.2, b.1, b.2),
            (Some(a), None) => (a.1, a.2, a.1, 0.0),
            (None, Some(b)) => (b.1, 0.0, b.1, b.2),
            (None, None) => return None,
        };
        let size = r + (s - r) * t;
        (size > 1e-4).then_some((p.lerp(q, t), size))
    }

    /// Where in its line a letter is, from 0 to 1.
    fn along(&self, form: f32, letter: usize) -> f32 {
        let (a, b, t) = self.between(form);
        let part = |s: usize| (letter as f32 / self.scenes[s].faces.len().saturating_sub(1).max(1) as f32).min(1.0);
        part(a) + (part(b) - part(a)) * t
    }

    /// What a letter is before and after a change.
    fn faces(&self, scene: usize, letter: usize) -> Option<(Face, Face)> {
        let next = (scene + 1).min(self.scenes.len() - 1);
        match (self.role(scene, letter), self.role(next, letter)) {
            (Some(a), Some(b)) => Some((a.0, b.0)),
            (Some(a), None) | (None, Some(a)) => Some((a.0, a.0)),
            (None, None) => None,
        }
    }

    /// The letters that differ from one another in a scene and the next one.
    fn letters(&self, scene: usize) -> usize {
        let long = |i: usize| self.scenes[i].faces.len().max(1);
        let (a, b) = (long(scene), long((scene + 1).min(self.scenes.len() - 1)));
        if self.cut != LetterCut::Turns || a == b {
            return a.max(b);
        }
        (1..=b).map(|k| a * k).find(|n| n % b == 0).unwrap_or(a * b).min(MAX_ITERATIONS as usize)
    }
}

/// The most meshes that may melt into one another.
const MOST_LOOKS: usize = 160;

/// Size of a letter that has a copy to itself, so that wide ones fit as well.
const LETTER: f32 = 0.75;

/// A mesh that copies may be drawn with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeshLook {
    /// The object, or one past the last for the pieces of tails.
    pub object: usize,
    pub face: Face,
    /// The one it can melt half way into.
    pub into: Option<Face>,
    /// Made of small pieces that can fly apart.
    pub broken: bool,
}

/// Every mesh a project needs: one for each object, the pieces of tails, then
/// whatever the objects melt through.
pub fn looks(p: &Project) -> Vec<MeshLook> {
    let objects = p.objects.len() + 1;
    let casts: Vec<Cast> = (0..objects).map(|n| Cast::of(p, n)).collect();
    let still = |object: usize, face: Face| MeshLook { object, face, into: None, broken: false };
    let first = |c: &Cast| c.scenes[0].faces.iter().flatten().next().copied().unwrap_or(Face::plain(ShapeKind::Cube));
    let mut all: Vec<MeshLook> = casts.iter().enumerate().map(|(n, c)| still(n, first(c))).collect();
    all.push(still(objects, Face::plain(tails::thread().kind)));
    for (object, cast) in casts.iter().enumerate() {
        for scene in 0..cast.scenes.len() {
            for (a, b) in (0..cast.letters(scene)).filter_map(|i| cast.faces(scene, i)) {
                let melting = [MeshLook { into: Some(b), ..still(object, a) }, MeshLook { into: Some(a), ..still(object, b) }];
                // Beyond some hundred, letters are swapped rather than melted.
                let melts = a != b && all.len() < MOST_LOOKS;
                for look in [still(object, a), still(object, b)].into_iter().chain(melting.into_iter().filter(|_| melts)) {
                    if !all.contains(&look) {
                        all.push(look);
                    }
                }
            }
        }
        if p.scattered_by(object).is_some() {
            let own: Vec<MeshLook> = all.iter().filter(|l| l.object == object && l.into.is_none()).map(|l| MeshLook { broken: true, ..*l }).collect();
            all.extend(own);
        }
    }
    all
}

/// The mesh for a letter at a place along the stages of an object, and how far
/// it has melted.
fn look_at(looks: &[MeshLook], object: usize, cast: &Cast, letter: usize, form: f32, scattered: bool) -> (usize, f32) {
    let (k, _, t) = cast.between(form);
    let Some((a, b)) = cast.faces(k, letter) else { return (object, 0.0) };
    let (face, into, melted) = if t < 0.5 { (a, b, 2.0 * t) } else { (b, a, 2.0 - 2.0 * t) };
    let into = (a != b && melted > 1e-4).then_some(into);
    let find = |into: Option<Face>| looks.iter().position(|l| *l == MeshLook { object, face, into, broken: scattered && into.is_none() });
    let Some(mesh) = find(into) else { return (find(None).unwrap_or(object), 0.0) };
    (mesh, if into.is_some() { melted } else { 0.0 })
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
pub fn rotation(deg: Vec3) -> Mat3A {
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
        | StructureKind::Orbits
        | StructureKind::Writing
        | StructureKind::Scenery => vec![],
    }
}

/// Structures whose intermediate generations are part of the picture.
pub fn keeps_levels(shape: &Shape) -> bool {
    all_levels(shape.structure, shape.structure_keep)
}

fn all_levels(structure: StructureKind, keep: bool) -> bool {
    match structure {
        StructureKind::Tree | StructureKind::Spiral | StructureKind::AmazingBox => true,
        StructureKind::Custom => keep,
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
        IterationRule::Alternate => turn = if i.is_multiple_of(2) { 1.0 } else { -1.0 },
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

/// Half the box of a whole shape, all letters of a text together.
pub fn half_size(s: &Shape) -> Vec3 {
    let half = vec3(s.size_x, s.size_y, s.size_z) * 0.5;
    match s.text.cut {
        _ if s.kind != ShapeKind::Text => half,
        LetterCut::Turns => half_of_copy(s) * LETTER,
        _ => half * letters::layout(&s.text, Words::new(&s.text.says)).proportions(s.text.thick),
    }
}

/// Half the box around a mesh that is drawn.
pub fn half_of_look(p: &Project, look: &MeshLook) -> Vec3 {
    if look.object > p.objects.len() {
        return Vec3::splat(0.5);
    }
    let s = p.shape_of(look.object);
    let half = vec3(s.size_x, s.size_y, s.size_z) * 0.5;
    if look.face.kind != ShapeKind::Text {
        return half;
    }
    let set = letters::layout(&s.text, look.face.says);
    if !look.face.letter {
        return half * set.proportions(s.text.thick);
    }
    half * vec3(set.size.x, s.text.thick, set.size.y + 2.0 * (set.middle.y - 0.5).abs())
}

/// Half the box around the mesh of one copy, before it is placed.
pub fn half_of_copy(s: &Shape) -> Vec3 {
    if s.kind != ShapeKind::Text || s.text.cut == LetterCut::Whole {
        return half_size(s);
    }
    vec3(s.size_x * 0.85, s.size_y * s.text.thick, s.size_z) * 0.5
}

/// Everything one object repeats in one way, before it is placed in the scene.
struct Form<'a> {
    of: Build<'a>,
    /// Whether copies were left out as there are too many.
    trimmed: bool,
    /// Copies of an equation structure, instead of maps.
    cloud: Option<Arc<equations::Cloud>>,
    /// Pieces that write a text, which `cloud` then shows at one moment.
    crowd: Option<Arc<Crowd>>,
    cast: Arc<Cast>,
    maps: Vec<Affine3A>,
    folds: Vec<Mat3A>,
    keep: bool,
    depth: u32,
    iterations: usize,
}

impl<'a> Form<'a> {
    fn new(p: &'a Project, n: usize, of: Build<'a>) -> Self {
        let (shape, tr) = (&*of.shape, &of.tr);
        let half = half_size(shape);
        let maps: Vec<Affine3A> =
            structure_maps(shape.structure, &shape.maps).iter().map(|m| map_affine(m, half, tr.twist, tr.spread)).collect();
        let mut made = Self {
            folds: fold_matrices(shape.fold_mode, shape.fold_count),
            keep: keeps_levels(shape),
            cloud: None,
            crowd: None,
            cast: Arc::new(Cast::of(p, n)),
            depth: if maps.is_empty() && !equations::is_equation(shape.structure) { 0 } else { shape.structure_depth.max(1) as u32 },
            iterations: (tr.iterations.clamp(1.0, MAX_ITERATIONS as f32) - 1e-4).ceil().max(1.0) as usize,
            maps,
            trimmed: false,
            of,
        };
        made.fill(p, n);
        made
    }

    /// Work out the copies of an equation or a text for the current depth.
    fn fill(&mut self, p: &Project, n: usize) {
        let (shape, tr) = (&*self.of.shape, &self.of.tr);
        if shape.structure == StructureKind::Writing {
            let mut texts: Vec<Words> = p.forms_of(n).iter().map(|s| s.says).collect();
            if texts.iter().all(|t| *t == texts[0]) {
                texts.truncate(1);
            }
            let half = half_size(shape) / vec3(shape.size_x, shape.size_y, shape.size_z);
            let crowd = letters::crowd(&shape.text, &texts, self.depth as i32, half.z / half.x);
            let place = |((at, size), along): ((Vec3, f32), &f32)| (Affine3A { matrix3: Mat3A::IDENTITY * size, translation: at.into() }, *along);
            self.cloud = Some(Arc::new(crowd.at(tr.form).zip(&crowd.along).map(place).collect()));
            self.crowd = Some(crowd);
        } else if equations::is_equation(shape.structure) {
            self.cloud = Some(equations::cloud(shape, tr, self.depth as i32, 0));
        }
    }

    /// What a letter does to the copy it stands in for.
    fn letter(&self, half: Vec3, form: f32, letter: usize) -> Option<Affine3A> {
        let (at, size) = self.cast.spot(form, letter)?;
        Some(Affine3A { matrix3: Mat3A::IDENTITY * size, translation: (at * half * 2.0).into() })
    }

    fn per_iteration(&self) -> usize {
        let branches = self.cloud.as_ref().map_or_else(|| branch_count(self.maps.len(), self.depth, self.keep), |c| c.len());
        branches.saturating_mul(self.folds.len()).saturating_mul(self.cast.count())
    }

    fn count(&self) -> usize {
        self.per_iteration().saturating_mul(self.iterations)
    }

    /// Give up depth first, then iterations.
    fn trim(&mut self, budget: usize, p: &Project, n: usize) {
        let before = self.iterations;
        while self.depth > 1 && self.count() > budget {
            self.depth -= 1;
            self.fill(p, n);
        }
        if self.count() > budget {
            self.iterations = (budget / self.per_iteration()).max(1);
        }
        self.trimmed = self.iterations != before;
    }

    /// Transform, colour position and growth of every copy whose place in the
    /// running order is wanted, iteration by iteration.
    fn copies_of(&self, source: ColorSource, run: &Run, wanted: &dyn Fn(f32) -> bool) -> Vec<Part> {
        let (shape, tr) = (&*self.of.shape, &self.of.tr);
        let [goes_on, repeats, always] = self.of.marks;
        let spread_out = |cloud: &equations::Cloud| -> Vec<(Affine3A, f32)> {
            let half = match shape.structure {
                k if equations::moves(k) => Vec3::splat(half_size(shape).max_element()),
                StructureKind::Writing => vec3(shape.size_x, shape.size_y, shape.size_z) * 0.5,
                _ => half_size(shape),
            };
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
        let all = vec3(shape.size_x, shape.size_y, shape.size_z) * 0.5;
        let letters = self.cast.count();
        // One letter after another, where they are all that repeats.
        let spelt = run.through == Through::Letters || (letters > 1 && self.iterations == 1 && branch.len() == 1);
        // The letters look the same in every copy, except when they take turns.
        let turns = self.cast.cut == LetterCut::Turns;
        let set: Vec<Option<Affine3A>> = if turns { vec![] } else { (0..letters).map(|l| self.letter(all, tr.form, l)).collect() };
        let works = tr.works(shape);
        let strung = |number| shape.route(number).filter(|r| r.by != PathWay::Fly).and_then(|r| Some((Track::of(r)?, r)));
        let (path, path_was) = (strung(works.route), if works.over < 1.0 { strung(works.route_was) } else { None });
        for i in 0..self.iterations {
            let along = |(track, path): &(std::rc::Rc<Track>, &Route), travel: f32| {
                let (i, last, gap) = (i as f32, iter_f - 1.0, path.gap);
                let (part, size) = if last <= 0.0 {
                    (travel, 1.0)
                } else if path.by == PathWay::Grow {
                    // One after another, each where it stays.
                    (i / last, (travel * last - i + 1.0).clamp(0.0, 1.0))
                } else {
                    let part = travel - i * gap;
                    let edge = |from: f32| (1.0 + from / gap.max(1e-3)).clamp(0.0, 1.0);
                    (part, if path.closed { 1.0 } else { edge(part) * edge(1.0 - part) })
                };
                let (at, turn) = track.at(part);
                // On a path the step only turns and sizes the copies.
                (Affine3A::from_scale_rotation_translation(Vec3::splat(size), turn, at) * Affine3A::from_mat3(current.matrix3.into()), size)
            };
            let ride = path.as_ref().map(|r| along(r, tr.travel - works.began));
            let was = path_was.as_ref().map(|r| along(r, works.came));
            let (place, size) = if works.over < 1.0 && (ride.is_some() || was.is_some()) {
                let (a, b) = (was.unwrap_or((current, 1.0)), ride.unwrap_or((current, 1.0)));
                (crate::effects::between(a.0, b.0, works.over), a.1 + (b.1 - a.1) * works.over)
            } else {
                ride.unwrap_or((current, 1.0))
            };
            if size < 1e-3 {
                current *= step(tr, shape.rule, i);
                continue;
            }
            let lift = (tr.raise + tr.raise_step * i as f32).clamp(-90.0, 90.0);
            let lifted = Affine3A::from_rotation_y(-lift.to_radians());
            // The newest iteration grows in while its count is fractional.
            let grown = (iter_f - i as f32).clamp(0.0, 1.0);
            if layered && i > 0 {
                branch = spread_out(&equations::cloud(shape, tr, self.depth as i32, i));
                torn = vec![false; branch.len()];
            }
            for (f, fold) in self.folds.iter().enumerate() {
                for (b_i, ((b, tag), torn)) in branch.iter().zip(&torn).enumerate() {
                    // A piece that no letter needs now.
                    if *torn || (self.crowd.is_some() && b.matrix3.x_axis.x < 1e-5) {
                        continue;
                    }
                    let whole_copy = if lift == 0.0 { place * *b } else { place * lifted * *b };
                    for l in 0..letters {
                        let far = self.cast.along(tr.form, l);
                        let order = match run.through {
                            Through::Copies => i as f32,
                            Through::Branches => tag * run.length,
                            Through::Folds => f as f32,
                            Through::Letters => l as f32,
                        } * run.stretch;
                        if !wanted(order) {
                            continue;
                        }
                        let l = if turns { i + b_i } else { l };
                        let Some(letter) = (if turns { self.letter(all, tr.form, l) } else { set[l] }) else { continue };
                        let a = whole_copy * letter;
                        let mut at = Affine3A { matrix3: *fold * a.matrix3 * (grown * (1.0 + tr.beat.pulse)), translation: *fold * a.translation };
                        if whole {
                            let Some(bent) = equations::warped(&at, shape, tr, 12.0) else { continue };
                            at = bent;
                        }
                        let t = match source {
                            ColorSource::Fold => f as f32 / (self.folds.len().max(2) - 1) as f32,
                            _ if spelt => far,
                            _ if self.crowd.is_some() && self.iterations == 1 => *tag,
                            ColorSource::Depth => *tag,
                            _ => i as f32 / (iter_f - 1.0).max(1e-3),
                        };
                        let id = (i as u64) << 40 | (f as u64) << 32 | (b_i as u64) << 9 | if turns { 0 } else { l as u64 };
                        let id = id ^ always ^ if i > 0 { goes_on } else { 0 } ^ if f > 0 { repeats } else { 0 };
                        out.push(Part { at, t, grown, id, kin: 0, order, form: tr.form, apart: Apart::of(tr), letter: l as u32, faded: 0.0, there: 1.0 });
                    }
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
                current *= step;
            }
        }
        out.truncate(most.max(MIN_LAYERED));
        out
    }
}

/// All ways in which the copies of an object are made at one moment: two while
/// a move changes that, or else one.
struct Forms<'a> {
    all: Vec<Form<'a>>,
    /// What they had to keep to, if that was not enough.
    budget: Option<usize>,
}

impl<'a> Forms<'a> {
    fn new(p: &'a Project, n: usize, tr: &Transform) -> Self {
        Self { all: p.builds(n, tr).into_iter().map(|b| Form::new(p, n, b)).collect(), budget: None }
    }

    /// How many copies an object asks for.
    fn asked(p: &'a Project, pose: &Pose, n: usize) -> usize {
        let mut tr = *pose.of(n);
        let mut works = tr.works(p.shape_of(n));
        // In a wave some have changed over and others have not.
        if works.build != works.build_was && waves_now(p, pose, n) && crate::timeline::segment_at(p, pose.frame.max(0.0) as u32) <= works.build {
            works.built = 0.5;
            tr.now = Some(works);
        }
        Self::new(p, n, &tr).count()
    }

    fn count(&self) -> usize {
        self.all.iter().fold(0, |sum, f| sum.saturating_add(f.count()))
    }

    fn trim(&mut self, budget: usize, p: &Project, n: usize) {
        if let [one] = &mut self.all[..] {
            one.trim(budget, p, n);
        } else {
            let asked: Vec<usize> = self.all.iter().map(Form::count).collect();
            let share = shares(&asked, &vec![budget; asked.len()]);
            self.all.iter_mut().zip(share).for_each(|(f, share)| f.trim(share.max(1), p, n));
        }
        self.budget = Some(budget);
    }

    /// As a limit for other moments: only a trimmed number of copies counts.
    fn at_most(mut self) -> Self {
        self.all.iter_mut().filter(|f| !f.trimmed).for_each(|f| f.iterations = MAX_ITERATIONS as usize);
        self
    }

    /// Keep to the limit of another moment.
    fn hold_to(&mut self, limit: &Forms, p: &Project, n: usize) {
        for own in &mut self.all {
            let Some(form) = limit.all.iter().find(|f| f.of.stage == own.of.stage) else {
                if let Some(budget) = limit.budget {
                    own.trim(budget, p, n);
                }
                continue;
            };
            if own.depth != form.depth {
                own.depth = form.depth;
                if form.crowd.is_some() { own.fill(p, n) } else { own.cloud.clone_from(&form.cloud) }
            }
            own.iterations = own.iterations.min(form.iterations);
        }
    }

    /// Every copy whose place in the running order is wanted.
    fn copies(&self, source: ColorSource, runs: &Runs, wanted: &dyn Fn(f32) -> bool) -> Vec<Part> {
        let made = |f: &Form| f.copies_of(source, &runs.at(f.of.stage), wanted);
        let [old, new] = &self.all[..] else {
            return self.all.last().map_or(vec![], |f| {
                let mut all = made(f);
                if f.of.size < 1.0 {
                    all.iter_mut().for_each(|c| c.shrink(f.of.size));
                }
                all
            });
        };
        // What is in the same place before and after just stays there.
        let place = |c: &Part| [c.at.translation, c.at.matrix3.x_axis, c.at.matrix3.z_axis].map(|v| (v * 4096.0).round().as_ivec3().to_array());
        let (before, mut after) = (made(old), made(new));
        let mut there: std::collections::HashMap<_, usize> = before.iter().enumerate().map(|(i, c)| (place(c), i)).collect();
        let mut stays = vec![false; before.len()];
        for c in &mut after {
            match there.remove(&place(c)) {
                Some(i) => {
                    stays[i] = true;
                    c.t = before[i].t + (c.t - before[i].t) * new.of.size;
                }
                None => c.shrink(new.of.size),
            }
        }
        let goes = before.into_iter().zip(stays).filter(|(_, stays)| !stays);
        after.extend(goes.map(|(mut c, _)| {
            c.shrink(old.of.size);
            c
        }));
        after
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Part {
    pub at: Affine3A,
    pub t: f32,
    pub grown: f32,
    /// The same copy has the same number at every moment.
    pub id: u64,
    /// Shared by the copies that grow from one spot.
    pub kin: u64,
    /// Its place in the order in which a wave runs through the copies.
    pub order: f32,
    /// See [`Transform::form`].
    pub form: f32,
    /// How it is scattered, or what carries it if that is more.
    pub apart: Apart,
    /// Which letter of a text it is.
    pub letter: u32,
    /// How much it has faded, from 0 to 1.
    pub faded: f32,
    /// Its size while it comes or goes one after another; 1 once it is there.
    pub there: f32,
}

impl Part {
    /// The smallest a missing copy gets, as others may still count on it.
    pub(crate) const SPECK: f32 = 1e-4;

    fn shrink(&mut self, size: f32) {
        let size = size.max(Self::SPECK);
        self.at.matrix3 *= size;
        self.there *= size;
    }

    /// Fade with its object and wait for its turn to come or go, where `last`
    /// is the place of the last copy.
    fn passing(mut self, by: &Passing, last: f32) -> Self {
        self.faded = 1.0 - (1.0 - self.faded) * (1.0 - by.fade);
        if by.fewer > 0.0 {
            let there = ((1.0 - by.fewer) * (last + 1.0) - self.order).clamp(Self::SPECK, 1.0);
            self.at.matrix3 *= there;
            self.there *= there;
        }
        self
    }
}

/// A place an object grows from.
struct Spot {
    at: Affine3A,
    grown: f32,
    id: u64,
    order: f32,
    apart: Apart,
    faded: f32,
    there: f32,
}

pub(crate) fn number(of: u64, step: usize) -> u64 {
    let x = (of ^ (step as u64 + 1)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^ x >> 29
}

/// Outward directions for each way of growing on a parent.
pub(crate) fn directions(o: &Object) -> Vec<Vec3> {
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
fn placements(o: &Object, parent_half: Vec3, whole: Affine3A) -> Vec<Affine3A> {
    let turn = whole.matrix3 * rotation(Vec3::from(o.turn)) * o.size;
    directions(o)
        .into_iter()
        .map(|d| {
            if d == Vec3::ZERO {
                return Affine3A { matrix3: turn, translation: whole.translation };
            }
            // X points outward and Z stays as upright as it can.
            let up = if d.z.abs() > 0.99 { Vec3::NEG_X * d.z.signum() } else { Vec3::Z };
            let y = up.cross(d).normalize();
            let out = Mat3A::from_cols(d.into(), y.into(), d.cross(y).into());
            // Distance to the surface of the ellipsoid inside the parent's box.
            let surface = 1.0 / (d / parent_half).length();
            Affine3A { matrix3: out * turn, translation: Vec3A::from(d * surface * o.distance) + out * whole.translation }
        })
        .collect()
}

fn standing(o: &Object, whole: Affine3A) -> Affine3A {
    Affine3A { matrix3: whole.matrix3 * rotation(Vec3::from(o.turn)) * o.size, translation: Vec3A::from(o.position) + whole.translation }
}

/// Size of an object while it grows in or shrinks away.
fn presence(pose: &Pose, n: usize) -> f32 {
    (1.0 - pose.of(n).absent).max(0.0)
}

/// Whether nothing of an object is there, as the eyes of the editor see it.
fn gone(pose: &Pose, n: usize) -> bool {
    pose.of(n).absent > crate::project::GONE
}

/// The copies of a parent an object grows on.
fn used(p: &Project, n: usize, parent: &[Part]) -> Vec<Part> {
    let every = if n == 0 { 1 } else { p.objects[n - 1].every.max(1) as usize };
    parent.iter().step_by(every).copied().collect()
}

/// How much of an object and all it grows on is there.
fn carried(p: &Project, pose: &Pose, n: usize) -> f32 {
    presence(pose, n) * p.parent_of(n).map_or(1.0, |a| carried(p, &seen(p, pose, n), a))
}

/// Size of the first copy of an object.
fn first_size(p: &Project, pose: &Pose, n: usize) -> f32 {
    let tr = pose.of(n);
    let mut forms = Forms::new(p, n, tr);
    forms.all.drain(..forms.all.len() - 1);
    (forms.all[0].iterations, forms.all[0].of.size) = (1, 1.0);
    let own = forms.copies(ColorSource::Iteration, &Runs::default(), &|_| true).first().map_or(1.0, |c| size_of(&c.at));
    let spot = n.checked_sub(1).map_or(1.0, |i| p.objects[i].size);
    own * spot * p.parent_of(n).map_or(1.0, |a| first_size(p, pose, a))
}

pub(crate) fn size_of(a: &Affine3A) -> f32 {
    a.matrix3.determinant().abs().cbrt()
}

/// A matrix as a turn, a size, and whatever stretch or mirroring is left.
pub(crate) fn taken_apart(m: Mat3A) -> (Quat, f32, Mat3A) {
    let size = m.determinant().abs().cbrt();
    let x = m.x_axis.normalize_or(Vec3A::X);
    let y = (m.y_axis - x * m.y_axis.dot(x)).normalize_or(x.any_orthonormal_vector());
    // A mirrored one is seen as turned, with its Y axis the other way.
    let y = if m.determinant() < 0.0 { -y } else { y };
    let turn = Mat3A::from_cols(x, y, x.cross(y));
    (Quat::from_mat3a(&turn), size, turn.transpose() * m * (1.0 / size.max(1e-12)))
}

/// The pose in which an object sees the ones it grows on.
fn seen(p: &Project, pose: &Pose, n: usize) -> Pose {
    if n == 0 || p.objects[n - 1].takes_moves { pose.clone() } else { p.ties_of(n, pose.frame).seen }
}

/// What the running order of an object's own copies counts.
#[derive(Clone, Copy, Default, PartialEq)]
enum Through {
    #[default]
    Copies,
    Branches,
    Folds,
    Letters,
}

#[derive(Clone, Copy)]
struct Run {
    through: Through,
    /// The place of the last one.
    length: f32,
    /// All ways in which an object is made take equally long.
    stretch: f32,
}

/// That of every way in which an object is made, by [`Build::stage`].
#[derive(Default)]
struct Runs {
    all: Vec<(usize, Run)>,
    /// The place of the last copy in any of them.
    length: f32,
}

impl Runs {
    /// The same all through the animation, so that no copy changes its place.
    fn of(p: &Project, n: usize) -> Self {
        let (shape, start) = (p.shape_of(n), p.start_of(n));
        let letters = Cast::of(p, n).count();
        let mut now = Stage { most: start.iterations.max(1.0), fractal: (shape.structure, &shape.maps, shape.structure_depth, shape.structure_keep), symmetry: Symmetry::of(shape) };
        let mut all = vec![];
        let (mut stage, mut state) = (0, *start);
        for (i, step) in p.steps(n).enumerate() {
            state.absent = 0.0;
            state.iterations = state.then(step).iterations;
            if step.rebuilds() {
                all.push((stage, now.run(letters)));
                (stage, now.most) = (i + 1, step.pattern.map_or(1.0, |q| q.iterations));
                if let Some(y) = step.symmetry {
                    now.symmetry = y;
                }
                if let Some(k) = step.fractal {
                    now.fractal = k.checked_sub(1).and_then(|k| shape.fractals.get(k)).map_or((shape.structure, &shape.maps, shape.structure_depth, shape.structure_keep), |f| (f.structure, &f.maps, f.structure_depth, f.structure_keep));
                }
            }
            now.most = now.most.max(state.iterations);
        }
        all.push((stage, now.run(letters)));
        let length = all.iter().map(|r| r.1.length).fold(0.0, f32::max);
        all.iter_mut().filter(|r| r.1.length > 0.0).for_each(|(_, r)| r.stretch = length / r.length);
        Self { all, length }
    }

    fn at(&self, stage: usize) -> Run {
        self.all.iter().find(|r| r.0 == stage).map_or(Run { through: Through::Copies, length: 0.0, stretch: 1.0 }, |r| r.1)
    }

    /// The place of the last copy when counting on from the parent's.
    fn last(&self, p: &Project, n: usize) -> f32 {
        self.length + p.parent_of(n).map_or(0.0, |a| Self::of(p, a).last(p, a))
    }
}

/// What decides how the copies follow each other in one way of making them.
struct Stage<'a> {
    /// The most copies it ever has.
    most: f32,
    /// Its kind, branches, depth and whether all levels are kept.
    fractal: (StructureKind, &'a [IfsMap], i32, bool),
    symmetry: Symmetry,
}

impl Stage<'_> {
    fn run(&self, letters: usize) -> Run {
        let most = self.most.min(MAX_ITERATIONS as f32);
        let (structure, maps, depth, keep) = self.fractal;
        let run = |through, length| Run { through, length, stretch: 1.0 };
        if letters > 1 && most <= 1.0 && structure == StructureKind::None {
            return run(Through::Letters, letters as f32 - 1.0);
        } else if most > 1.0 {
            return run(Through::Copies, most.ceil() - 1.0);
        } else if equations::is_equation(structure) {
            return run(Through::Branches, 24.0);
        }
        let maps = structure_maps(structure, maps).len();
        if maps > 0 {
            run(Through::Branches, if all_levels(structure, keep) { depth.max(1) as f32 } else { maps.max(2) as f32 - 1.0 })
        } else {
            run(Through::Folds, fold_matrices(self.symmetry.fold_mode, self.symmetry.fold_count).len() as f32 - 1.0)
        }
    }
}

/// Whether an object has copies that could move one after another.
pub fn has_order(p: &Project, n: usize) -> bool {
    Runs::of(p, n).last(p, n) > 0.0
}

/// The copies of a wave, each in the state of its own time. A wave runs on
/// from the copies of a parent into those of the child. `form` holds the limits
/// on depth and copies, `kept` the spots there is room for.
fn waving(p: &Project, pose: &Pose, n: usize, parent: &[Part], forms: &Forms, source: ColorSource, kept: Option<&HashSet<u64>>) -> Vec<Part> {
    /// Moments looked at; longer orders share them.
    const MOMENTS: f32 = 256.0;
    let shape = p.shape_of(n);
    let works = pose.of(n).works(shape);
    let runs = Runs::of(p, n);
    let total = runs.last(p, n);
    let costly = forms.all.iter().any(|f| f.cloud.is_some() && f.crowd.is_none());
    let last = total.ceil().clamp(1.0, MOMENTS);
    let bucket = |order: f32| if total > 0.0 { (order / total * last).round().clamp(0.0, last) as usize } else { 0 };
    let has_parent = p.parent_of(n).is_some();
    let sides = if n == 0 { 1 } else { directions(&p.objects[n - 1]).len() };
    let loose = n > 0 && !p.objects[n - 1].takes_moves;

    // Which places on the parent lead to each moment.
    let mut starts: Vec<f32> = if has_parent { parent.iter().map(|c| c.order).collect() } else { vec![0.0] };
    starts.sort_by(f32::total_cmp);
    starts.dedup();
    // Later in the order is never an earlier moment.
    let meets = |orders: &[f32], order: f32, b: usize| orders.get(orders.partition_point(|o| bucket(o + order) < b)).is_some_and(|o| bucket(o + order) == b);
    let film = Film::of(p);
    let made: Vec<Vec<(usize, Part)>> = (0..=last as usize)
        .into_par_iter()
        .map(|b| {
            let u = b as f32 / last;
            let place = |order| match order {
                WaveOrder::None => 0.0,
                WaveOrder::Outward => u,
                WaveOrder::Inward => 1.0 - u,
                WaveOrder::Middle => (2.0 * u - 1.0).abs(),
                WaveOrder::Scattered => (number(b as u64, 77) >> 40) as f32 / (1u64 << 24) as f32,
            };
            let mut clock = Clock::default();
            (clock.behind, clock.wait) = works.delay(place, pose.frame, p.animation.fps);
            if p.ripples(n) {
                let u = if works.wave.order == WaveOrder::None { u } else { place(works.wave.order) };
                clock.echo = u * shape.dance.ripple * p.animation.fps;
            }
            let mut then = clock.pose(&film, pose.frame);
            let presence = presence(&then, n);
            if gone(&then, n) {
                return vec![];
            }
            if costly {
                // Too costly to work out for every moment.
                let now = *pose.of(n);
                let t = then.of_mut(n);
                (t.twist, t.morph) = (now.twist, now.morph);
            }
            let tr = *then.of(n);
            let mut own = Forms::new(p, n, &tr);
            own.hold_to(forms, p, n);
            let copies = own.copies(source, &runs, &|order| meets(&starts, order, b));
            if copies.is_empty() {
                return vec![];
            }
            let ties = loose.then(|| p.ties_by(n, pose.frame, &clock).seen);
            let old = ties.as_ref().and_then(|seen| p.parent_of(n).map(|a| used(p, n, &copies_at(p, seen, a))));
            let mut orders: Vec<f32> = copies.iter().map(|c| c.order).collect();
            orders.dedup();
            orders.sort_by(f32::total_cmp);
            orders.dedup();
            let now = old.as_deref().unwrap_or(parent).iter().enumerate().filter(|(_, c)| meets(&orders, c.order, b));
            let (places, on): (Vec<usize>, Vec<Part>) = now.map(|(i, c)| (i, *c)).unzip();
            let spots = spots(p, &then, n, &on, ties.as_ref());
            let mut out = vec![];
            for (k, s) in spots.iter().enumerate().filter(|(_, s)| kept.is_none_or(|k| k.contains(&s.id))) {
                let k = places.get(k / sides).map_or(0, |i| i * sides) + k % sides;
                let at = Affine3A { matrix3: s.at.matrix3 * presence, ..s.at };
                for c in copies.iter().filter(|c| bucket(s.order + c.order) == b) {
                    out.push((k, Part { at: at * c.at, t: c.t, grown: c.grown * s.grown, id: c.id, kin: s.id, order: s.order + c.order, form: c.form, letter: c.letter, apart: c.apart.or_more(s.apart), faded: s.faded, there: s.there * c.there }.passing(&tr.passing, total)));
                }
            }
            out
        })
        .collect();
    let mut all: Vec<(usize, Part)> = made.into_iter().flatten().filter(|c| c.1.at.is_finite()).collect();
    // Back in the usual order, spot by spot.
    all.par_sort_by_key(|(k, c)| (*k, c.id));
    all.truncate(MAX_INSTANCES);
    all.into_iter().map(|(_, c)| Part { id: number(c.kin, c.id as usize), ..c }).collect()
}

/// Whether the copies of an object move one after another at this moment.
fn waves_now(p: &Project, pose: &Pose, n: usize) -> bool {
    p.waves(n) && (p.ripples(n) || pose.of(n).works(p.shape_of(n)).waves())
}

/// The space the path of an object is drawn in.
pub fn path_space(p: &Project, pose: &Pose, n: usize, moved: bool) -> Affine3A {
    let mut p = p.clone();
    if n > 0 {
        (p.objects[n - 1].turn, p.objects[n - 1].size) = ([0.0; 3], 1.0);
    }
    let mut pose = pose.clone();
    let t = pose.of_mut(n);
    (t.turn_x, t.turn_y, t.turn_z) = (0.0, 0.0, 0.0);
    let works = t.works(p.shape_of(n));
    t.now = Some(Works { at: if moved { works.base } else { [0.0; 3] }, turn: Quat::IDENTITY.to_array(), ..works });
    let on = p.parent_of(n).map_or(vec![], |a| copies_at(&p, &seen(&p, &pose, n), a));
    spots(&p, &pose, n, &on, None).first().map_or(Affine3A::IDENTITY, |s| s.at)
}

/// Every spot an object grows from, given the copies of its parent it
/// grows on and the state it sees them in, where that is not the usual.
fn spots(p: &Project, pose: &Pose, n: usize, parent: &[Part], seen_in: Option<&Pose>) -> Vec<Spot> {
    let mut spots = spots_at_rest(p, pose, n, parent, seen_in);
    // Who flies in or out does so wherever it is turned.
    let off = Vec3A::from(pose.of(n).passing.off);
    if off != Vec3A::ZERO {
        spots.iter_mut().for_each(|s| s.at.translation += off);
    }
    spots
}

fn spots_at_rest(p: &Project, pose: &Pose, n: usize, parent: &[Part], seen_in: Option<&Pose>) -> Vec<Spot> {
    let tr = pose.of(n);
    let whole = tr.works(p.shape_of(n)).ridden() * Affine3A::from_mat3(rotation(vec3(tr.turn_x, tr.turn_y, tr.turn_z)).into());
    let whole = if tr.beat == Beat::default() {
        whole
    } else {
        let centred = n == 0 || p.parent_of(n).is_none() || p.objects[n - 1].sides == Sides::Center;
        let up = if centred { Vec3A::Z } else { Vec3A::X };
        Affine3A { matrix3: whole.matrix3 * (1.0 + tr.beat.size), translation: whole.translation + up * tr.beat.jump * p.shape_of(n).size_z }
    };
    let Some(above) = p.parent_of(n) else {
        let at = if n == 0 { whole } else { standing(&p.objects[n - 1], whole) };
        return vec![Spot { at, grown: 1.0, id: 0, order: 0.0, apart: Apart::default(), faded: 0.0, there: 1.0 }];
    };
    let o = &p.objects[n - 1];
    let sides = match o.within.and_then(|w| w.place) {
        Some(place) => vec![place * standing(o, whole)],
        None => placements(o, half_of_copy(p.shape_of(above)), whole),
    };
    let on = parent.iter();
    let along = |c: &Part| if o.takes_moves { c.apart } else { Apart::default() };
    let loose = 1.0 - tr.grip.clamp(0.0, 1.0);
    if (o.takes_turn && o.takes_size) || loose == 0.0 {
        return on.flat_map(|c| sides.iter().enumerate().map(move |(i, s)| Spot { at: c.at * *s, grown: c.grown, id: number(c.id, i), order: c.order, apart: along(c), faded: c.faded, there: c.there })).collect();
    }
    let fixed = (!o.takes_size).then(|| first_size(p, &p.ties_of(n, pose.frame).start, above) * carried(p, seen_in.unwrap_or(&seen(p, pose, n)), above));
    on.flat_map(|c| {
        let (mut turn, mut size, rest) = taken_apart(c.at.matrix3);
        if let Some(f) = fixed {
            // Sizes change in steps of equal proportion.
            size = size.max(1e-9).powf(1.0 - loose) * (f * c.grown * c.there).max(1e-9).powf(loose);
        }
        if !o.takes_turn {
            turn = turn.slerp(Quat::IDENTITY, loose);
        }
        // Evenly stretched the more it has let go.
        let rest = rest * (1.0 - loose) + Mat3A::IDENTITY * loose;
        let own = Mat3A::from_quat(turn) * rest * size;
        sides.iter().enumerate().map(move |(i, s)| Spot { at: Affine3A { matrix3: own * s.matrix3, translation: (c.at * *s).translation }, grown: c.grown, id: number(c.id, i), order: c.order, apart: along(c), faded: c.faded, there: c.there })
    })
    .collect()
}

/// Every copy of one object, whatever else is in the scene.
pub(crate) fn copies_at(p: &Project, pose: &Pose, n: usize) -> Vec<Part> {
    let above = p.parent_of(n).map_or(vec![], |a| used(p, n, &copies_at(p, &seen(p, pose, n), a)));
    let presence = presence(pose, n);
    let waves = waves_now(p, pose, n);
    if gone(pose, n) && !waves {
        return vec![];
    }
    let mut spots = spots(p, pose, n, &above, None);
    spots.truncate(MAX_INSTANCES);
    let tr = pose.of(n);
    let mut forms = Forms::new(p, n, tr);
    forms.trim((MAX_INSTANCES / spots.len().max(1)).max(1), p, n);
    if waves {
        return waving(p, pose, n, &above, &forms.at_most(), ColorSource::Iteration, None);
    }
    let runs = Runs::of(p, n);
    let copies = forms.copies(ColorSource::Iteration, &runs, &|_| true);
    let last = runs.last(p, n);
    let one = |s: &Spot| {
        let (at, grown, id, from, apart, faded, there) = (Affine3A { matrix3: s.at.matrix3 * presence, ..s.at }, s.grown, s.id, s.order, s.apart, s.faded, s.there);
        copies.iter().map(move |c| Part { at: at * c.at, t: c.t, grown: c.grown * grown, id: number(id, c.id as usize), kin: id, order: from + c.order, form: c.form, letter: c.letter, apart: c.apart.or_more(apart), faded, there: there * c.there }.passing(&tr.passing, last)).filter(|c| c.at.is_finite())
    };
    spots.par_iter().flat_map_iter(one).collect()
}

/// How many copies [`copies_at`] would make.
pub(crate) fn copies_count(p: &Project, pose: &Pose, n: usize) -> usize {
    if gone(pose, n) {
        return 0;
    }
    let own = Forms::asked(p, pose, n);
    let Some(above) = p.parent_of(n) else { return own };
    let o = &p.objects[n - 1];
    let on = copies_count(p, &seen(p, pose, n), above);
    own.saturating_mul(on.div_ceil(o.every.max(1) as usize)).saturating_mul(directions(o).len()).min(MAX_INSTANCES)
}

/// How many copies of each object the scene asks for, before any limit.
pub fn requested_copies(p: &Project, pose: &Pose) -> Vec<usize> {
    let mut asked: Vec<usize> = Vec::with_capacity(p.objects.len() + 1);
    for n in 0..=p.objects.len() {
        let own = Forms::asked(p, pose, n);
        let places = p.parent_of(n).map_or(1, |parent| {
            let o = &p.objects[n - 1];
            let on = if o.takes_moves { asked[parent] } else { copies_count(p, &seen(p, pose, n), parent) };
            on.div_ceil(o.every.max(1) as usize).saturating_mul(directions(o).len())
        });
        asked.push(if gone(pose, n) { 0 } else { own.saturating_mul(places) });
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

/// A copy on its way to the graphics card.
#[derive(Clone, Copy)]
struct Raw {
    at: Affine3A,
    /// Its place in the colours.
    t: f32,
    grown: f32,
    /// First its place along the shapes, then how far it has melted.
    form: f32,
    letter: u32,
    apart: Apart,
    faded: f32,
    seed: u32,
    /// Size of its pieces compared with the others.
    grain: f32,
}

/// The middle of a form and how far it reaches from there.
fn span(all: &[Part], half: f32) -> (Vec3, f32) {
    let middle = all.iter().map(|c| c.at.translation).sum::<Vec3A>() / all.len().max(1) as f32;
    let far = all.iter().map(|c| c.at.translation.distance(middle) + size_of(&c.at) * half).fold(0.0, f32::max);
    (middle.into(), far.max(1e-3))
}

fn seed(id: u64) -> u32 {
    (number(id, 5) >> 44) as u32
}

/// Put copies with the same mesh together, and turn the place along the shapes
/// into how far each has melted.
fn sort_out(raw: &mut Vec<Raw>, start: usize, object: usize, cast: &Cast, looks: &[MeshLook], hollow: bool, tail: bool) -> Vec<Group> {
    if cast.scenes.len() < 2 && cast.scenes[0].faces.len() < 2 && raw[start..].iter().all(|r| r.apart.much <= 0.0) {
        raw[start..].iter_mut().for_each(|r| r.form = 0.0);
        return vec![Group { object, mesh: object, tail, start, end: raw.len() }];
    }
    let ramp = |from: f32, x: f32| {
        let t = ((x - from) / (1.0 - from)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let mut made: Vec<(usize, Raw)> = Vec::with_capacity(raw.len());
    for r in raw.drain(start..) {
        let (mesh, melted) = look_at(looks, object, cast, r.letter as usize, r.form, r.apart.much > 0.0);
        // Among dust, the pieces of both shapes trade places by size.
        let trade = if r.apart.much > 0.0 { ramp(0.6, melted) } else { 0.0 };
        made.push((mesh, Raw { form: melted, grain: 1.0 - 0.3 * trade, ..r }));
        // The other shape comes in before it takes over: lines fade in, and
        // what has gaps is filled from inside.
        let MeshLook { face, into: Some(into), .. } = looks[mesh] else { continue };
        let (size, seen) = if hollow { (1.0, ramp(0.6, melted)) } else { (ramp(0.3, melted) * 0.99, (face.kind.has_gaps() || r.apart.much > 0.0) as u32 as f32) };
        if size * seen > 0.01
            && let Some(other) = looks.iter().position(|l| *l == MeshLook { object, face: into, into: Some(face), broken: false })
        {
            let at = Affine3A { matrix3: r.at.matrix3 * size, translation: r.at.translation };
            made.push((other, Raw { at, grown: r.grown * seen, form: 1.0, grain: 0.7 * trade, ..r }));
        }
    }
    made.sort_by_key(|m| m.0);
    raw.extend(made.iter().map(|m| m.1));
    let mut at = start;
    made.chunk_by(|a, b| a.0 == b.0)
        .map(|c| {
            let g = Group { object, mesh: c[0].0, tail, start: at, end: at + c.len() };
            at = g.end;
            g
        })
        .collect()
}

/// Place every copy of every object. `mesh_triangles` holds the triangle count
/// of each object's mesh, which decides how many copies are affordable.
pub fn build(p: &Project, pose: &Pose, mesh_triangles: &[usize]) -> Instances {
    let objects = p.objects.len() + 1;
    let m = &p.material;
    let budget: Vec<usize> = (0..objects)
        .map(|n| if p.is_visible(n) { MAX_INSTANCES.min(MAX_TRIANGLES / (mesh_triangles[n] * tails::echo_factor(p, n)).max(1)).max(1) } else { MAX_INSTANCES })
        .collect();
    let share = shares(&requested_copies(p, pose), &budget);
    let deepest = (0..objects).map(|n| p.level_of(n)).max().unwrap_or(0).max(1);

    let mut limited = false;
    let mut placed: Vec<Vec<Part>> = Vec::with_capacity(objects);
    let mut frames = Vec::with_capacity(objects);
    let mut raw: Vec<Raw> = Vec::new();
    // The middle and size of everything that comes apart.
    let mut spans: Vec<(Vec3, f32)> = Vec::with_capacity(objects);
    let looks = looks(p);
    let fields = magnet::fields(p, pose);
    let mut groups: Vec<Group> = Vec::new();
    // Parts of it that have their place in the colours already: tails whose
    // colours run along them, and guests.
    let mut along: Vec<std::ops::Range<usize>> = Vec::new();
    for n in 0..objects {
        let (shape, tr) = (p.shape_of(n), pose.of(n));
        let cast = Cast::of(p, n);
        let source = p.within(n).map_or(m.gradient_source, |w| w.source);
        let mut forms = Forms::new(p, n, tr);
        let mut spots = match p.parent_of(n) {
            None => spots(p, pose, n, &[], None),
            Some(parent) if p.objects[n - 1].takes_moves => spots(p, pose, n, &used(p, n, &placed[parent]), None),
            Some(parent) => spots(p, pose, n, &used(p, n, &copies_at(p, &seen(p, pose, n), parent)), None),
        };
        frames.push(spots.first().map_or(Affine3A::IDENTITY, |s| s.at));
        let waves = waves_now(p, pose, n);
        let presence = presence(pose, n);
        if waves {
            // Every copy comes and goes in its own time.
        } else if gone(pose, n) {
            spots.clear();
        } else if presence != 1.0 {
            spots.iter_mut().for_each(|s| s.at.matrix3 *= presence);
        }
        let asked = spots.len().saturating_mul(forms.count());
        let mut kept = None;
        if asked > share[n] && share[n] > 0 {
            // Shed the smallest spots and the last copies about equally.
            limited = true;
            let keep = (spots.len() as f64 * (share[n] as f64 / asked as f64).sqrt()).ceil() as usize;
            let keep = keep.clamp(1, share[n].min(spots.len()));
            if keep < spots.len() {
                let size = |s: &Spot| s.at.matrix3.determinant().abs();
                spots.sort_by(|a, b| size(b).total_cmp(&size(a)));
                spots.truncate(keep);
                kept = Some(spots.iter().map(|s| s.id).collect::<HashSet<u64>>());
            }
            forms.trim((share[n] / keep).max(1), p, n);
        }
        let sane = |at: &Affine3A| {
            let r = at.matrix3;
            let size = r.x_axis.length_squared() + r.y_axis.length_squared() + r.z_axis.length_squared();
            at.is_finite() && (1e-12..=1e12).contains(&size) && at.translation.length_squared() <= 1e12
        };
        let all: Vec<Part> = if waves {
            let parent = p.parent_of(n).map_or(vec![], |a| used(p, n, &placed[a]));
            let mut all = waving(p, pose, n, &parent, &forms.at_most(), source, kept.as_ref());
            all.retain(|c| sane(&c.at));
            all
        } else {
            let runs = Runs::of(p, n);
            let copies = forms.copies(source, &runs, &|_| true);
            let last = runs.last(p, n);
            spots
            .par_iter()
            .flat_map_iter(|spot| {
                copies.iter().filter_map(move |c| {
                    let at = spot.at * c.at;
                    sane(&at).then_some(Part { at, t: c.t, grown: c.grown * spot.grown, id: number(spot.id, c.id as usize), kin: spot.id, order: spot.order + c.order, form: c.form, letter: c.letter, apart: c.apart.or_more(spot.apart), faded: spot.faded, there: spot.there * c.there }.passing(&tr.passing, last))
                })
            })
            .collect()
        };
        // What grows on it starts from its undisturbed place.
        placed.push(all);
        if p.is_guest(n) {
            // But its own parts go wherever it is seen.
            placed[n] = magnet::moved(p, pose, &fields, n, placed[n].clone(), &placed);
        }
        let felt;
        let all = if fields.is_empty() || p.is_guest(n) || p.within(n).is_some() {
            &placed[n]
        } else {
            felt = magnet::moved(p, pose, &fields, n, placed[n].clone(), &placed);
            &felt
        };
        let colour = |at: &Affine3A, t: f32| match source {
            ColorSource::Height => at.translation.z,
            ColorSource::Radius => at.translation.length(),
            ColorSource::Level => p.level_of(n) as f32 / deepest as f32,
            _ => t,
        };
        if p.is_visible(n) {
            let start = raw.len();
            raw.extend(all.iter().filter(|c| c.there > 2.0 * Part::SPECK).map(|c| Raw { at: c.at, t: colour(&c.at, c.t), grown: c.grown, form: c.form, letter: c.letter, apart: c.apart, faded: c.faded, seed: seed(c.id), grain: 1.0 }));
            groups.extend(sort_out(&mut raw, start, n, &cast, &looks, m.hollow, false));
            if p.within(n).is_some() {
                along.push(start..raw.len());
            }
        }
        let tail = tr.works(shape).tail;
        let echo = tail.style == TailStyle::Echoes;
        // A guest has no mesh of its own that echoes could show.
        if tail.style != TailStyle::None && !(n == 0 && p.no_main) && !(echo && p.is_guest(n)) {
            let room = if echo { MAX_INSTANCES.min(MAX_TRIANGLES / mesh_triangles[n].max(1)) } else { MAX_INSTANCES };
            let start = raw.len();
            let rainbow = tail.rainbow;
            raw.extend(tails::behind(p, pose, n, all, room).into_iter().filter(|c| c.there > 2.0 * Part::SPECK).map(|c| Raw { at: c.at, t: if rainbow { c.t } else { colour(&c.at, c.t) }, grown: c.grown, form: c.form, letter: c.letter, apart: c.apart, faded: c.faded, seed: seed(c.id), grain: 1.0 }));
            if echo {
                groups.extend(sort_out(&mut raw, start, n, &cast, &looks, m.hollow, true));
            } else {
                groups.push(Group { object: n, mesh: objects, tail: true, start, end: raw.len() });
            }
            if rainbow {
                along.push(start..raw.len());
            }
        }
        spans.push(if p.scatters(n) { span(all, half_of_copy(shape).max_element()) } else { (Vec3::ZERO, 1.0) });
    }

    if matches!(m.gradient_source, ColorSource::Height | ColorSource::Radius) {
        let measured = |i: usize| !along.iter().any(|a| a.contains(&i));
        let (lo, hi) = raw.iter().enumerate().filter(|(i, _)| measured(*i)).fold((f32::MAX, f32::MIN), |(lo, hi), (_, r)| (lo.min(r.t), hi.max(r.t)));
        let range = if hi - lo > 1e-5 { hi - lo } else { f32::INFINITY };
        raw.par_iter_mut().enumerate().filter(|(i, _)| measured(*i)).for_each(|(_, r)| r.t = (r.t - lo) / range);
    }

    let alpha = m.alpha / 100.0;
    let phase = m.gradient_cycles * pose.progress;
    let seconds = p.keyframes.items.iter().map(|k| k.duration).sum::<f32>();
    // Whole rounds, so that a loop closes.
    let drifted = (seconds / 10.0).round().max(1.0) * pose.progress;
    let mut list = Vec::with_capacity(raw.len());
    for g in &groups {
        let within = p.within(g.object);
        let own = g.object.checked_sub(1).map(|i| &p.objects[i]).filter(|o| o.own_colors).map(|o| o.colors);
        let colors = own.or(m.gradient_enabled.then_some([m.gradient_left, m.gradient_mid, m.gradient_right]));
        // The main hue turns everything; an object's own hue comes on top.
        let degrees = pose.transform.hue + if g.object == 0 { 0.0 } else { pose.of(g.object).hue } + within.filter(|w| w.host > 0).map_or(0.0, |w| pose.of(w.host).hue);
        let (speed, phase) = if within.is_some() { (1.0, 0.0) } else { (m.gradient_speed, phase) };
        let hue = hue_matrix(degrees);
        let turned = |c: Vec3| if degrees == 0.0 { c } else { (hue * c).clamp(Vec3::ZERO, Vec3::ONE) };
        let form = p.shape_of(g.object);
        let works = pose.of(g.object).works(form);
        let shine = 1.0 + if g.mesh == objects { works.tail.shine } else { form.shine };
        let accent = turned(rgb(p.shape_of(g.object).petal.marking_color));
        let form_apart = p.scattered_by(g.object).map(|by| spans[by]);
        // Made of glass or mirrors as a whole.
        let hosts = within.map(|w| pose.of(w.host).works(p.shape_of(w.host)).surface).filter(|s| s.look != Look::Plain);
        let s = hosts.as_ref().unwrap_or(&works.surface);
        let surface = if g.tail && works.tail.gives_light() { [-works.tail.light.min(1.0), 0.0, 0.0, 0.0] } else if s.look == Look::Plain || g.mesh == objects { [0.0; 4] } else { [s.look as u32 as f32 * 2.0 + s.clear.min(0.999), s.tint, s.rainbow * 0.08, s.bend] };
        list.par_extend(raw[g.start..g.end].par_iter().map(|piece| {
            let Raw { at: a, t, grown, form: melted, .. } = piece;
            let color = if let Some(colors) = colors {
                let mut t = t.clamp(0.0, 1.0).powf(1.0 / speed);
                if phase != 0.0 {
                    // There-and-back so the gradient cycles without a seam.
                    t = 1.0 - (2.0 * (t * 0.5 + phase).rem_euclid(1.0) - 1.0).abs();
                }
                gradient(colors, t)
            } else {
                rgb(m.color)
            };
            let (r, t) = (Mat3::from(a.matrix3).transpose(), a.translation);
            let [burst, middle, veer] = form_apart.map_or([[0.0; 4]; 3], |span| piece.apart.rows(span, piece.seed, piece.grain, drifted));
            Instance {
                rows: [r.x_axis.extend(t.x).to_array(), r.y_axis.extend(t.y).to_array(), r.z_axis.extend(t.z).to_array()],
                color: (turned(color) * shine).extend(alpha * grown * (1.0 - piece.faded)).to_array(),
                accent: accent.extend(*melted).to_array(),
                burst,
                middle,
                veer,
                surface,
                left: [1.0 - piece.faded, 0.0, 0.0, 0.0],
            }
        }));
    }
    Instances { list, groups, frames, limited }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timeline::state_before;
    use crate::timeline::pose_at;

    fn at(i: &Instance) -> Vec3 {
        Vec3::new(i.rows[0][3], i.rows[1][3], i.rows[2][3])
    }

    fn count(p: &Project) -> usize {
        build(p, &pose_at(p, 0), &[12]).list.len()
    }

    #[test]
    fn copies_come_one_by_one_and_take_along_what_grows_on_them() {
        let mut p = Project::default();
        p.transform = Transform { iterations: 4.0, add_x: 3.0, ..Transform::default() };
        p.objects = vec![Object { parent: Some(0), takes_size: false, ..Object::default() }];
        p.keyframes.items = vec![Keyframe { duration: 1.0, easing: Easing::Linear, ..Keyframe::default() }];
        p.sanitize();
        let full = build(&p, &pose_at(&p, 0), &[12, 12]);
        p.set_entry(0, 0, Passage { each: true, ..Passage::CUT });
        p.sanitize();
        let at = |p: &Project, f: f32| build(p, &crate::timeline::pose_between(p, f * (crate::timeline::total_frames(p) - 1) as f32), &[12, 12]);
        let of = |b: &Instances, n: usize| b.groups.iter().filter(|g| g.object == n).map(|g| g.end - g.start).sum::<usize>();
        let half = at(&p, 0.499);
        assert_eq!((of(&full, 0), of(&half, 0)), (4, 2));
        assert_eq!(of(&half, 1) * 2, of(&full, 1));
        // Small ones are as bright as the others.
        assert!(at(&p, 0.45).list.iter().all(|i| i.color[3] == full.list[0].color[3]));
        assert!((super::tests::at(&half.list[0]) - super::tests::at(&full.list[0])).length() < 1e-4);
        // A wave goes through them all the same.
        p.shape.wave.order = WaveOrder::Outward;
        assert!(of(&at(&p, 0.3), 0) < 4);
        // Fading and flying reach what grows there too.
        p.shape.wave.order = WaveOrder::None;
        p.set_entry(0, 0, Passage { fade: true, fly: Side::Above, ..Passage::CUT });
        let half = at(&p, 0.5);
        assert!(half.list.iter().all(|i| (i.left[0] - 0.5).abs() < 1e-3) && half.list.len() == full.list.len());
        let off = super::tests::at(&half.list[0]) - super::tests::at(&full.list[0]);
        let last = half.list.len() - 1;
        assert!(off.z > 1.0 && (super::tests::at(&half.list[last]) - super::tests::at(&full.list[last]) - off).length() < 1e-3);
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
    fn a_beat_runs_through_the_copies() {
        let file = "a song for the copies";
        let song = crate::music::pretend(file, 12.0, 60.0);
        let mut p = Project::default();
        p.transform = Transform { iterations: 9.0, add_x: 2.0, ..Transform::default() };
        (p.animation.fps, p.keyframes.items[0].duration, p.view.audio_file) = (100.0, 10.0, file.into());
        (p.shape.dance.pulse.amount, p.shape.dance.pulse.fade) = (1.0, 0.1);
        let sizes = |p: &Project, second: f32| -> Vec<f32> { copies_at(p, &pose_at(p, (second * 100.0).round() as u32), 0).iter().map(|c| size_of(&c.at)).collect() };
        let peak = |s: &[f32]| (0..9).max_by(|a, b| s[*a].total_cmp(&s[*b])).unwrap();
        let beat = song.beats[2];
        let all = sizes(&p, beat);
        assert!(all.len() == 9 && all.iter().all(|s| *s > 1.4 && (s - all[0]).abs() < 1e-3), "{all:?}");
        p.shape.dance.ripple = 0.8;
        for i in [0, 3, 8] {
            let now = sizes(&p, beat + i as f32 * 0.1);
            assert_eq!(peak(&now), i, "{now:?}");
        }
        // Rising copies come and go, but a part always stays.
        p.shape.dance = Dance::default();
        p.shape.dance.grow.amount = 0.5;
        let counts: Vec<usize> = (0..60).map(|i| sizes(&p, 1.0 + i as f32 * 0.05).len()).collect();
        assert!(counts.iter().all(|c| (4..=9).contains(c)) && counts.iter().max() > counts.iter().min(), "{counts:?}");
    }

    #[test]
    fn forms_follow_their_path() {
        let mut p = Project::default();
        let points: Vec<[f32; 3]> = (0..5).map(|i| [i as f32 * 2.0, 0.0, 0.0]).collect();
        p.shape.path = Route { points, gap: 0.1, ..Route::default() };
        p.transform = Transform { iterations: 5.0, add_x: 0.3, travel: 0.5, ..Transform::default() };
        let look = |p: &Project| -> Vec<Vec3> { copies_at(p, &state_before(p, 0), 0).iter().map(|c| c.at.translation.into()).collect() };
        let near = |a: &[Vec3], b: &[f32]| a.len() == b.len() && a.iter().zip(b).all(|(a, x)| a.distance(vec3(*x, 0.0, 0.0)) < 0.02);
        // Halfway, everything together.
        let still = look(&Project { shape: Shape { path: Route::default(), ..p.shape.clone() }, ..p.clone() });
        let flown = look(&p);
        assert!(still.len() == 5 && still.iter().zip(&flown).all(|(a, b)| (*a + Vec3::X * 4.0).distance(*b) < 0.02), "{flown:?}");
        // Half the copies are out, and the next is about to be.
        p.shape.path.by = PathWay::Grow;
        assert!(near(&look(&p), &[0.0, 2.0, 4.0]), "{:?}", look(&p));
        p.shape.path.by = PathWay::Parade;
        assert!(near(&look(&p), &[4.0, 3.2, 2.4, 1.6, 0.8]), "{:?}", look(&p));
        // Those that have not set out yet are not there.
        p.transform.travel = 0.15;
        assert!(look(&p).len() <= 3);
        // A child's path starts from its own spot, whatever its parent does.
        p.shape.path = Route::default();
        p.objects.push(Object { parent: Some(0), ..Object::default() });
        let pose = state_before(&p, 0);
        let spot = path_space(&p, &pose, 1, false);
        p.objects[0].shape.path.points = vec![[0.0; 3], [1.0, 0.0, 0.0]];
        assert!(path_space(&p, &pose, 1, false).abs_diff_eq(spot, 1e-4));
    }

    #[test]
    fn a_whole_turn_carries_everything() {
        let mut p = Project::default();
        p.transform.add_x = 1.0;
        p.shape.fold_mode = FoldMode::PolyFold;
        p.add_object(Object::default());
        let mut alone = Object { parent: None, position: [3.0, 0.0, 0.0], ..Object::default() };
        alone.transform.turn_z = 90.0;
        p.add_object(alone);
        let before = build(&p, &pose_at(&p, 0), &[12, 12, 12]);
        p.transform.turn_x = 90.0;
        let after = build(&p, &pose_at(&p, 0), &[12, 12, 12]);
        for (a, b) in before.list.iter().zip(&after.list).take(before.groups[2].start) {
            let (a, b) = (at(a), at(b));
            assert!((vec3(a.x, -a.z, a.y) - b).length() < 1e-3, "{a:?} {b:?}");
        }
        // A separate object stays where it is and turns on the spot.
        let own = &after.list[after.groups[2].start];
        assert!((at(own) - vec3(3.0, 0.0, 0.0)).length() < 1e-4 && own.rows[1][0] > 0.1);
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
            assert!(placements(&p.objects[0], Vec3::ONE, Affine3A::IDENTITY).iter().all(|a| (a.matrix3.determinant() - 0.125).abs() < 1e-4));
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
    fn a_child_can_stop_following_its_parent() {
        use crate::timeline::state_before;
        // Three shrinking, turning copies that travel, turn and shrink in a move.
        let mut p = Project::default();
        p.transform = Transform { iterations: 3.0, scale_x: 0.5, scale_y: 0.5, scale_z: 0.5, rotate_z: 30.0, add_x: 4.0, ..Transform::default() };
        p.keyframes.items[0].config.transform = Transform { add_x: 2.0, turn_z: 90.0, ..Transform::default() };
        p.add_object(Object { sides: Sides::Top, size: 0.5, shape: Shape { kind: ShapeKind::Cone, ..Shape::default() }, ..Object::default() });
        // On the child, always following it.
        p.add_object(Object { parent: Some(1), sides: Sides::Top, size: 0.5, ..Object::default() });
        let look = |p: &Project, pose: &Pose, n: usize| -> Vec<(Vec3, Mat3)> {
            let r = build(p, pose, &[1; 3]);
            let g = r.groups.iter().find(|g| g.object == n).unwrap();
            r.list[g.start..g.end].iter().map(|i| (at(i), Mat3::from_cols_array_2d(&[0, 1, 2].map(|c| [0, 1, 2].map(|r| i.rows[r][c]))))).collect()
        };
        let size = |m: &Mat3| m.determinant().abs().cbrt();
        let near = |a: f32, b: f32| assert!((a - b).abs() < 1e-4, "{a} {b}");
        let ends = [0, 1].map(|i| state_before(&p, i));
        let usual = ends.each_ref().map(|e| look(&p, e, 1));
        for part in 0..3 {
            let mut q = p.clone();
            let o = &mut q.objects[0];
            [&mut o.takes_turn, &mut o.takes_size, &mut o.takes_moves].into_iter().enumerate().for_each(|(i, t)| *t = i != part);
            assert!(!q.follows(1) && q.follows(2) && q.needs_history() && !p.needs_history());
            assert_eq!(requested_copies(&q, &ends[1]), requested_copies(&p, &ends[1]));
            for (e, usual) in ends.iter().zip(&usual) {
                let now = look(&q, e, 1);
                assert_eq!(now.len(), 3);
                for (i, (n, u)) in now.iter().zip(usual).enumerate() {
                    let place = if part == 2 { &look(&p, &ends[0], 1)[i] } else { u };
                    assert!(n.0.distance(place.0) < 1e-4, "{part} {i}");
                    near(size(&n.1), if part == 1 { size(&usual[0].1) } else { size(&place.1) });
                    let turn = n.1.x_axis.normalize().dot(place.1.x_axis.normalize());
                    let across = n.1.y_axis.normalize().dot(place.1.y_axis.normalize());
                    if part == 0 {
                        // All alike, as the first one of the unturned start.
                        assert!((n.1.y_axis.normalize() - usual_start(&p).y_axis.normalize()).length() < 1e-4);
                    } else {
                        near(turn, 1.0);
                        near(across, 1.0);
                    }
                }
                // What grows on it still follows it.
                for (c, n) in look(&q, e, 2).iter().zip(&now) {
                    near(size(&c.1), size(&n.1) * 0.5);
                }
            }
            // Freezing a later pose keeps the look.
            let mut still = q.clone();
            still.hold(&ends[1]);
            let (a, b) = (look(&still, &state_before(&still, 0), 1), look(&q, &ends[1], 1));
            assert!(a.iter().zip(&b).all(|(a, b)| a.0.distance(b.0) < 1e-4 && a.1.abs_diff_eq(b.1, 1e-4)));
            assert_eq!(Project::from_json(&q.to_json()).unwrap(), q);
        }
        fn usual_start(p: &Project) -> Mat3 {
            let i = build(p, &state_before(p, 0), &[1; 3]);
            let i = &i.list[i.groups[1].start];
            Mat3::from_cols_array_2d(&[0, 1, 2].map(|c| [0, 1, 2].map(|r| i.rows[r][c])))
        }
        // One that arrives later stays where its parent is then.
        p.objects[0].takes_moves = false;
        p.keyframes.items.push(p.keyframes.items[0].clone());
        p.set_stay(1, Some(1), None);
        let (then, end) = (state_before(&p, 1), state_before(&p, 2));
        let main = build(&p, &then, &[1; 3]).list[1];
        assert!(look(&p, &end, 1)[1].0.truncate().distance(at(&main).truncate()) < 1e-4);
        // A parent that shrinks away takes equal-sized children along, but not free ones.
        p.objects[0].takes_moves = true;
        p.objects[0].takes_size = false;
        p.objects[1].takes_size = false;
        let mut half = end.clone();
        half.objects[0].absent = 0.5;
        near(size(&look(&p, &half, 2)[0].1), size(&look(&p, &end, 2)[0].1) * 0.5);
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

    #[test]
    fn a_wave_runs_through_the_copies() {
        use crate::timeline::total_frames;
        let mut p = Project::default();
        p.transform = Transform { iterations: 8.0, add_x: 1.0, ..Transform::default() };
        p.keyframes.items = vec![Keyframe { duration: 2.0, ..Keyframe::default() }; 2];
        for k in &mut p.keyframes.items {
            k.config.transform.turn_z = 90.0;
        }
        let kid = Object { sides: Sides::Top, takes_turn: false, takes_size: false, takes_moves: false, ..Object::default() };
        p.add_object(kid);
        p.sanitize();
        let places = |p: &Project, f: u32, n: usize| {
            let b = build(p, &pose_at(p, f), &[12, 12]);
            let g = b.groups.iter().find(|g| g.object == n).unwrap();
            b.list[g.start..g.end].iter().map(at).collect::<Vec<_>>()
        };
        let angle = |v: &Vec3| v.y.atan2(v.x).to_degrees();
        let (half, all) = (total_frames(&p) / 2, total_frames(&p));
        for order in [WaveOrder::Outward, WaveOrder::Inward, WaveOrder::Middle, WaveOrder::Scattered] {
            let mut w = p.clone();
            w.shape.wave.order = order;
            // Every move begins and ends in the same poses.
            for f in [0, half, all - 1] {
                for (a, b) in places(&w, f, 0).iter().zip(places(&p, f, 0)) {
                    assert!((*a - b).length() < 1e-3, "{order:?} frame {f}: {a} {b}");
                }
            }
            let turns: Vec<f32> = places(&w, half / 3, 0)[1..].iter().map(angle).collect();
            match order {
                WaveOrder::Outward => assert!(turns.windows(2).all(|t| t[0] >= t[1]) && turns[0] > turns[6] + 10.0, "{turns:?}"),
                WaveOrder::Inward => assert!(turns.windows(2).all(|t| t[0] <= t[1]) && turns[6] > turns[0] + 10.0, "{turns:?}"),
                _ => {}
            }
        }
        // One that always lags is never done, except in a loop that closes.
        let mut w = p.clone();
        (w.shape.wave.order, w.shape.wave.flows) = (WaveOrder::Outward, true);
        assert!(angle(&places(&w, half, 0)[7]) < angle(&places(&w, half, 0)[1]) - 10.0);

        // Objects let go of their parent one after another, without a jump.
        let mut w = p.clone();
        w.set_grip(1, Some(1), None);
        w.objects[0].shape.wave.order = WaveOrder::Outward;
        let mut bound = p.clone();
        (bound.objects[0].takes_turn, bound.objects[0].takes_size, bound.objects[0].takes_moves) = (true, true, true);
        let (free, held) = (places(&w, half + half / 2, 1), places(&bound, half + half / 2, 1));
        assert_eq!(free.len(), 8);
        assert!((free[7] - held[7]).length() < 0.35 && (free[3] - held[3]).length() > 0.2, "{free:?} {held:?}");
        for f in 1..all {
            for (a, b) in places(&w, f, 1).iter().zip(places(&w, f - 1, 1)) {
                assert!((*a - b).length() < 1.2, "frame {f}: {a} {b}");
            }
        }
    }
}
