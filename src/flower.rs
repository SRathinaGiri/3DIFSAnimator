//! The flower bloomer: every number grows one flower, with its own whorls,
//! petals, colours and opening animation.

use crate::motion::{Dice, mix};
use crate::presets;
use crate::project::*;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// How the petals are coloured.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Colours {
    /// The flower decides for itself.
    #[default]
    Any,
    /// Shades of a single colour.
    One,
    /// Two colours together.
    Two,
    /// A colour of its own for every layer.
    Many,
}
impl Colours {
    pub const ALL: [(Colours, &'static str); 4] =
        [(Colours::Any, "Any"), (Colours::One, "One"), (Colours::Two, "Two"), (Colours::Many, "Many")];
}

/// What stays the same from flower to flower.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wish {
    pub colours: Colours,
    /// Close again at the end, so the animation repeats without a jump.
    pub closes: bool,
}

/// A number never handed out before on this computer: the time in nanoseconds,
/// moved on if it was already used, then scrambled without losing any of it.
pub fn new_seed() -> u64 {
    static LAST: AtomicU64 = AtomicU64::new(0);
    let now = std::time::UNIX_EPOCH.elapsed().map_or(1, |d| d.as_nanos() as u64);
    let next = |last: u64| now.max(last + 1);
    let last = LAST.try_update(Relaxed, Relaxed, |last| Some(next(last))).unwrap_or(0);
    mix(next(last))
}

const LETTERS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// The flower's number in a form that is easy to write down.
pub fn code(seed: u64) -> String {
    let all: String = (0..13).rev().map(|i| LETTERS[(seed >> (i * 5) & 31) as usize] as char).collect();
    format!("{}-{}-{}", &all[..4], &all[4..8], &all[8..])
}

/// The number behind a code. Letters that look like digits are forgiven.
pub fn seed(code: &str) -> Option<u64> {
    let mut n: u64 = 0;
    let mut count = 0;
    for c in code.trim().chars().filter(|c| !matches!(c, '-' | ' ')) {
        let c = match c.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            c => c,
        };
        let v = LETTERS.iter().position(|l| *l as char == c)? as u64;
        n = n.checked_mul(32)?.checked_add(v)?;
        count += 1;
    }
    (count == 13).then_some(n)
}

/// Hue in degrees, the others 0..1.
pub(crate) fn hsv(h: f32, s: f32, v: f32) -> Rgb {
    let (s, v) = (s.clamp(0.0, 1.0), v.clamp(0.0, 1.0));
    [5.0, 3.0, 1.0].map(|n| {
        let k = (n + h.rem_euclid(360.0) / 60.0) % 6.0;
        ((v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0).round() as u8
    })
}

/// A colour as the flower mixes it.
#[derive(Clone, Copy)]
pub(crate) struct Tint {
    pub h: f32,
    pub s: f32,
    pub v: f32,
}
impl Tint {
    pub fn rgb(self) -> Rgb {
        hsv(self.h, self.s, self.v)
    }
    /// Lighter for positive amounts, deeper for negative ones.
    pub fn shade(self, by: f32) -> Tint {
        if by > 0.0 {
            Tint { h: self.h, s: self.s * (1.0 - 0.75 * by), v: self.v + (1.0 - self.v) * by }
        } else {
            Tint { h: self.h, s: (self.s - 0.25 * by).min(1.0), v: self.v * (1.0 + 0.6 * by) }
        }
    }
}

/// The open flower at rest, for a small picture.
#[cfg(feature = "editor")]
pub(crate) fn whole(seed: u64, colours: Colours) -> (Project, u32) {
    let p = grow(seed, Wish { colours, closes: false });
    let last = crate::timeline::total_frames(&p) - 1;
    (p, last)
}

/// The petal every layer varies.
fn petal(d: &mut Dice) -> Petal {
    Petal {
        tip: match d.count(0, 9) {
            0..=1 => d.range(-1.0, -0.4),
            2..=5 => d.range(-0.1, 0.4),
            _ => d.range(0.4, 1.0),
        },
        widest: d.range(0.38, 0.8),
        foot: d.range(0.08, 0.45),
        cup: d.range(-0.25, 1.1),
        curl: d.range(-85.0, 80.0),
        ruffle: if d.chance(0.45) { d.range(0.25, 1.0) } else { 0.0 },
        waves: d.range(2.0, 7.0),
        thickness: d.range(0.012, 0.06),
        ..Petal::default()
    }
}

fn varied(d: &mut Dice, p: &Petal) -> Petal {
    Petal {
        tip: p.tip + d.range(-0.2, 0.2),
        widest: p.widest + d.range(-0.08, 0.08),
        cup: p.cup + d.range(-0.2, 0.25),
        curl: p.curl + d.range(-22.0, 28.0),
        ruffle: if p.ruffle > 0.0 { p.ruffle + d.range(-0.2, 0.2) } else { 0.0 },
        waves: p.waves + d.range(-1.0, 1.0),
        thickness: p.thickness * d.range(0.6, 1.6),
        ..*p
    }
}

/// A part of the flower, and how it moves when it opens.
struct Part {
    object: Object,
    /// How far past upright it starts, so that it opens later.
    late: f32,
    /// How far it nods while the open flower rests.
    sway: f32,
}

/// Put a shape's foot instead of its middle at the centre of the flower, or
/// `out` halves of its length away.
fn footed(shape: &mut Shape, out: f32, roll: f32) {
    shape.structure = StructureKind::Custom;
    shape.structure_depth = 1;
    shape.maps = vec![IfsMap { scale: 1.0, rotation: [roll, 0.0, 0.0], offset: [out, 0.0, 0.0] }];
}

fn part(shape: Shape, transform: Transform, z: f32, turn: f32, colors: [Rgb; 3]) -> Object {
    Object { parent: None, size: 1.0, position: [0.0, 0.0, z], turn: [0.0, 0.0, turn], own_colors: true, colors, shape, transform, ..Object::default() }
}

/// Grow the flower that belongs to a number. The same number and wish always
/// give the same flower.
pub fn grow(seed: u64, wish: Wish) -> Project {
    grow_for(seed, wish, None)
}

/// The same, framed for a picture of the given size.
pub fn grow_for(seed: u64, wish: Wish, picture: Option<(u32, u32)>) -> Project {
    // Scrambled, so that neighbouring numbers are not neighbouring flowers.
    let d = &mut Dice(mix(seed ^ 0x5EED_F10E));
    let mut base = petal(d);

    // Colours: every layer has one for its petals and one for their markings.
    let decided = [Colours::One, Colours::Two, Colours::Many][d.count(0, 2) as usize];
    let plan = if wish.colours == Colours::Any { decided } else { wish.colours };
    let mut hue = d.range(0.0, 360.0);
    // Leaves are green already, so petals are less often.
    if (70.0..160.0).contains(&hue) && d.chance(0.7) {
        hue = (hue + 180.0) % 360.0;
    }
    let first = Tint { h: hue, s: d.range(0.5, 1.0), v: d.range(0.72, 1.0) };
    // Now and then a pale, nearly white flower.
    let first = if d.chance(0.12) { Tint { s: d.range(0.04, 0.18), v: 0.98, ..first } } else { first };
    let second = Tint { h: first.h + d.range(45.0, 315.0), s: d.range(0.6, 1.0), v: d.range(0.75, 1.0) };
    let (hue_step, shade_from, shade_to) = (d.range(28.0, 150.0) * d.sign(), d.range(-0.7, -0.15), d.range(0.2, 0.7));
    let (inward, split) = (d.sign(), d.chance(0.5));
    let markings = Markings::ALL[d.count(0, Markings::ALL.len() as i32 - 1) as usize];
    let tints = |i: usize, layers: usize| -> (Tint, Tint) {
        let t = i as f32 / (layers.max(2) - 1) as f32;
        let shade = (shade_from + (shade_to - shade_from) * t) * inward;
        match plan {
            Colours::Any | Colours::One => (first.shade(shade), first.shade(if shade > 0.1 { -0.75 } else { 0.8 })),
            // Either layer about layer, or the second colour marks the first.
            Colours::Two if split => if i.is_multiple_of(2) { (first, second) } else { (second, first) },
            Colours::Two => (first.shade(shade * 0.6), second),
            Colours::Many => {
                let own = Tint { h: first.h + hue_step * i as f32, s: first.s.max(0.55), ..first };
                (own, Tint { h: own.h + hue_step, ..own }.shade(0.3))
            }
        }
    };
    // A gradient or a second colour needs a marking to show within a petal.
    let markings = if plan != Colours::Many && markings == Markings::Plain { Markings::Throat } else { markings };

    // Petals that curl far down would hide the flower's heart.
    base.curl = base.curl.max(-60.0);

    let mut parts: Vec<Part> = vec![];
    let mut blossom = |d: &mut Dice, p: Petal, length: f32, fold: i32, crowd: f32, t: Transform, z: f32, colors: (Tint, Tint), copies_to: Tint, late: f32| {
        // Wide enough to meet its neighbours, whatever their number.
        let room = std::f32::consts::TAU * length * p.widest / fold as f32;
        let width = (room * crowd).clamp(0.14 * length, 1.15 * length);
        let mut shape = Shape {
            kind: ShapeKind::Petal,
            petal: Petal { markings: p.markings, marking_color: colors.1.rgb(), marking_size: d.range(0.35, 0.85), ..p },
            size_x: length,
            size_y: width,
            size_z: length,
            faces: 500.0,
            fold_mode: FoldMode::PolyFold,
            fold_count: fold.max(2),
            ..Shape::default()
        };
        if fold < 2 {
            shape.fold_mode = FoldMode::None;
        }
        // A slight roll lets each petal slip under the next one.
        footed(&mut shape, 1.0, d.range(-14.0, 14.0));
        let middle = Tint { h: colors.0.h, s: (colors.0.s + copies_to.s) / 2.0, v: (colors.0.v + copies_to.v) / 2.0 };
        let colors = [colors.0, if plan == Colours::One { middle } else { colors.0 }, copies_to].map(Tint::rgb);
        parts.push(Part { object: part(shape, t, z, d.range(0.0, 360.0), colors), late, sway: d.range(3.0, 8.0) });
    };

    let (hub, heart);
    if d.chance(0.38) {
        // One long spiral of petals, each turned from the last by its own angle.
        let arms = [1, 1, 1, 2, 2, 3, 5][d.count(0, 6) as usize];
        let total = d.count(22, 64);
        let copies = (total / arms).max(6) as f32;
        let (smallest, low, high) = (d.range(0.22, 0.5), d.range(-12.0, 20.0), d.range(48.0, 82.0));
        let scale = smallest.powf(1.0 / copies);
        // Not a simple share of a full turn, or the petals would stack up in rows.
        let turn = d.range(0.13, 0.87) * 360.0 / arms as f32;
        let turn = if arms == 1 && d.chance(0.35) { 137.508 } else { turn };
        let t = Transform { scale_x: scale, scale_y: scale, scale_z: scale, rotate_z: turn, add_z: 0.35 / copies, iterations: copies, raise: low, raise_step: (high - low) / copies, ..Transform::default() };
        let (a, b) = tints(0, 2);
        let end = tints(1, 2).0;
        let (count, crowd) = (d.count(5, 11), d.range(0.8, 1.35));
        let p = Petal { markings, ..base };
        // Petal width follows from how many would fill one round.
        blossom(d, p, 2.0, count, crowd, t, 0.0, (a, b), end, 0.0);
        let shape = &mut parts[0].object.shape;
        (shape.fold_count, shape.fold_mode) = (arms.max(2), if arms > 1 { FoldMode::PolyFold } else { FoldMode::None });
        (hub, heart) = (d.range(0.1, 0.24) * smallest * 2.0 + 0.08, high);
    } else {
        // Whorls, each with its own symmetry.
        let layers = d.count(2, 5) as usize;
        let (mut length, mut raise) = (2.0f32, d.range(-12.0, 30.0));
        let (reach, climb) = (d.range(0.62, 0.9), d.range(0.7, 1.2) * (72.0 - raise) / layers as f32);
        for i in 0..layers {
            let fold = match d.count(0, 9) {
                0..=6 => d.count(3, 9),
                7..=8 => d.count(8, 14),
                _ => d.count(14, 24),
            };
            let mut p = if d.chance(0.2) { petal(d) } else { varied(d, &base) };
            p.markings = if d.chance(0.75) { markings } else { Markings::ALL[d.count(0, 5) as usize] };
            // Up to three petals from every arm, fanned by a random angle.
            let copies = [1, 1, 2, 2, 3][d.count(0, 4) as usize];
            let shrink = d.range(0.72, 0.93);
            let turn = d.range(0.22, 0.78) * 360.0 / fold as f32 * d.sign();
            let t = Transform { scale_x: shrink, scale_y: shrink, scale_z: shrink, rotate_z: turn, add_z: 0.03, iterations: copies as f32, raise, raise_step: d.range(3.0, 11.0), ..Transform::default() };
            let colors = tints(i, layers);
            let next = colors.0.shade(d.range(-0.3, 0.45));
            let crowd = d.range(0.65, 1.5);
            blossom(d, p, length, fold, crowd, t, 0.07 * i as f32, colors, next, 55.0 * i as f32 / layers as f32);
            length *= (reach * d.range(0.85, 1.12)).min(0.96);
            raise = (raise + climb * d.range(0.6, 1.2)).min(80.0);
        }
        (hub, heart) = (d.range(0.1, 0.24), raise);
    }

    // The heart: a dome of florets, a ring of stamens, or both.
    let gold = Tint { h: d.range(28.0, 56.0), s: d.range(0.6, 1.0), v: d.range(0.55, 1.0) };
    let core = match plan {
        Colours::One => first.shade(if d.chance(0.5) { 0.55 } else { -0.7 }),
        Colours::Two => if d.chance(0.5) { second.shade(0.3) } else { first.shade(-0.6) },
        _ => gold,
    };
    let top = 0.12 + hub * 0.45;
    let (florets, stamens) = [(true, false), (false, true), (true, true)][d.count(0, 2) as usize];
    if florets {
        let kind = [ShapeKind::Sphere, ShapeKind::Cone, ShapeKind::Gem, ShapeKind::Capsule][d.count(0, 3) as usize];
        let wide = hub * 1.75;
        let shape = Shape { kind, structure: StructureKind::Field, structure_depth: d.count(4, 6), size_x: wide, size_y: wide, size_z: wide * d.range(1.0, 2.2), faces: 60.0, ..Shape::default() };
        let still = Transform { iterations: 1.0, ..Transform::default() };
        parts.push(Part { object: part(shape, still, top, 0.0, [core.shade(0.25).rgb(); 3]), late: 0.0, sway: 0.0 });
    }
    if stamens {
        let (fold, rows) = (d.count(5, 12), d.count(1, 3));
        let (length, raise) = (d.range(0.35, 0.75) + hub, (heart + d.range(-25.0, 5.0)).clamp(38.0, 78.0));
        let t = Transform { scale_x: 0.86, scale_y: 0.86, scale_z: 0.86, rotate_z: d.range(0.3, 0.7) * 360.0 / fold as f32, iterations: rows as f32, raise, raise_step: 9.0, ..Transform::default() };
        let turn = d.range(0.0, 360.0);
        let bead = d.range(0.06, 0.12);
        for (size, kind, tint) in [([length, 0.022, 0.022], ShapeKind::Cylinder, core.shade(0.6)), ([bead * 1.5, bead, bead], ShapeKind::Sphere, core)] {
            // The Cylinder stands along Z, so a stretched sphere makes the thread.
            let kind = if kind == ShapeKind::Cylinder { ShapeKind::RoundedCube } else { kind };
            let mut shape = Shape { kind, size_x: size[0], size_y: size[1], size_z: size[2], faces: 80.0, fold_mode: FoldMode::PolyFold, fold_count: fold, ..Shape::default() };
            footed(&mut shape, if size[0] == length { 1.0 } else { (2.0 * length / size[0]).min(20.0) }, 0.0);
            parts.push(Part { object: part(shape, t, top * 0.6, turn, [tint.rgb(); 3]), late: 30.0, sway: 5.0 });
        }
    }

    // Green parts below, so it can also be looked at from the side.
    let green = Tint { h: d.range(85.0, 150.0), s: d.range(0.5, 0.85), v: d.range(0.32, 0.6) };
    let leaf = |d: &mut Dice, length: f32, width: f32, fold: i32| {
        let p = Petal { tip: 1.0, widest: d.range(0.35, 0.5), foot: 0.15, cup: 0.35, curl: d.range(-55.0, 20.0), ruffle: d.range(0.0, 0.4), thickness: 0.03, markings: Markings::Stripe, marking_color: green.shade(0.45).rgb(), marking_size: 0.25, ..Petal::default() };
        let mut s = Shape { kind: ShapeKind::Petal, petal: p, size_x: length, size_y: width, size_z: length, faces: 400.0, fold_mode: FoldMode::PolyFold, fold_count: fold, ..Shape::default() };
        footed(&mut s, 1.0, 0.0);
        s
    };
    let single = |raise: f32| Transform { iterations: 1.0, raise, ..Transform::default() };
    if d.chance(0.65) {
        let (length, slim, fold) = (d.range(0.8, 1.7), d.range(0.3, 0.5), d.count(3, 7));
        let shape = leaf(d, length, length * slim, fold);
        let raise = d.range(-35.0, 5.0);
        parts.push(Part { object: part(shape, single(raise), -0.1, d.range(0.0, 360.0), [green.rgb(); 3]), late: -8.0, sway: 3.0 });
    }
    let stem = d.chance(0.45);
    if stem {
        let (step, copies) = (-0.16, d.range(15.0, 22.0).floor());
        let lean = d.range(0.4, 2.0);
        let t = Transform { rotate_x: lean * d.sign(), rotate_y: lean * d.range(-1.0, 1.0), add_z: step, iterations: copies, ..Transform::default() };
        let shape = Shape { kind: ShapeKind::Cylinder, size_x: 0.13, size_y: 0.13, size_z: 0.18, faces: 60.0, ..Shape::default() };
        parts.push(Part { object: part(shape, t, -0.1, 0.0, [green.shade(-0.1).rgb(); 3]), late: 0.0, sway: 0.0 });
        // The leaves start inside the stem, not too far down where it leans away.
        let (length, slim) = (d.range(1.3, 2.1), d.range(0.25, 0.42));
        let fold = d.count(2, 3);
        let shape = leaf(d, length, length * slim, fold);
        let raise = d.range(15.0, 45.0);
        parts.push(Part { object: part(shape, single(raise), step * copies * 0.45, d.range(0.0, 360.0), [green.shade(0.1).rgb(); 3]), late: -30.0, sway: 4.0 });
    }

    // The main form is the seat of the petals, a green knob under the bud.
    let mut p = Project::default();
    p.shape = Shape { kind: ShapeKind::Sphere, size_x: hub * 2.0, size_y: hub * 2.0, size_z: hub * 1.5, faces: 1300.0, ..Shape::default() };
    p.transform = Transform { iterations: 1.0, ..Transform::default() };
    presets::apply_material(&mut p.material, presets::MATERIALS.iter().find(|m| m.name == "Porcelain").expect("listed"));
    let m = &mut p.material;
    (m.gradient_enabled, m.gradient_source) = (true, ColorSource::Iteration);
    [m.gradient_left, m.gradient_mid, m.gradient_right] = [green.shade(-0.15).rgb(); 3];
    (m.ambient, m.diffuse) = (0.3, 1.75);
    m.specular = d.range(0.05, 0.45);
    m.gloss = d.range(0.3, 0.8);
    m.rim = d.range(0.05, 0.3);
    if d.chance(0.25) {
        m.glow = d.range(0.1, 0.4);
    }
    // A quiet backdrop, away from the colour of the petals.
    let far = Tint { h: first.h + d.range(130.0, 230.0), s: d.range(0.25, 0.65), v: d.range(0.03, 0.09) };
    p.view.show_floor = false;
    p.view.background_gradient = true;
    p.view.background_color = far.rgb();
    p.view.background_top = Tint { v: far.v + d.range(0.08, 0.2), ..far }.rgb();

    // Open, rest for a moment and, if wanted, close again.
    let (open, rest) = (d.range(5.5, 7.5), d.range(2.5, 3.5));
    let orbit = d.range(70.0, 130.0) * d.sign();
    let mut opening = KeyframeConfig::default();
    let mut resting = KeyframeConfig::default();
    for Part { mut object, late, sway } in parts {
        let t = &mut object.transform;
        let folds = object.shape.kind != ShapeKind::Cylinder && t.raise != 0.0;
        let mut a = Transform::default();
        let mut b = Transform::default();
        if folds {
            let closed = 88.0 + late;
            a.raise = t.raise - closed;
            t.raise = closed;
            b.raise = sway;
            // It unfurls: the petals of an arm fan out while they fall.
            if t.iterations > 1.0 && t.iterations <= 3.0 {
                a.rotate_z = t.rotate_z * 0.7;
                t.rotate_z *= 0.3;
            }
            b.raise_step = -t.raise_step * 0.12;
        }
        if object.shape.kind != ShapeKind::Cylinder {
            t.absent = 0.6;
            a.absent = -0.6;
        }
        opening.objects.push(a);
        resting.objects.push(b);
        p.objects.push(object);
    }
    opening.camera_motion.yaw_turns = orbit / 360.0;
    resting.camera_motion.yaw_turns = orbit * 0.4 / 360.0;
    let key = |duration: f32, config: &KeyframeConfig| Keyframe { duration, easing: Easing::Sine, config: config.clone() };
    p.keyframes.items = vec![key(open, &opening), key(rest, &resting)];
    let low = if stem { d.range(26.0, 46.0) } else { d.range(42.0, 72.0) };
    p.camera = Camera { elevation: low, azimuth: d.range(-180.0, 180.0), fov: 35.0, ..Camera::default() };
    if let Some((w, h)) = picture {
        (p.view.render_width, p.view.render_height) = (w as f32, h as f32);
    }
    p.sanitize();
    p.camera = presets::frame_animation(&p);
    // Start close to the bud and draw back as it opens.
    let back = p.camera.distance * 0.45;
    p.camera.distance -= back;
    let whole = [p.camera.center_x, p.camera.center_y, p.camera.center_z];
    const BUD: f32 = 0.35;
    (p.camera.center_x, p.camera.center_y, p.camera.center_z) = (0.0, 0.0, BUD);
    let (first, second) = p.keyframes.items.split_at_mut(1);
    let m = &mut first[0].config.camera_motion;
    (m.zoom_delta, m.pitch_delta) = (back, d.range(-8.0, 8.0));
    (m.pan_x, m.pan_y, m.pan_z) = (whole[0], whole[1], whole[2] - BUD);
    if wish.closes {
        let (a, b) = (&first[0].config, &second[0].config);
        let objects = a.objects.iter().zip(&b.objects).map(|(a, b)| Transform {
            raise: -a.raise - b.raise,
            raise_step: -b.raise_step,
            rotate_z: -a.rotate_z,
            absent: -a.absent,
            ..Transform::default()
        });
        let turned = a.camera_motion.yaw_turns + b.camera_motion.yaw_turns;
        let camera_motion = CameraMotion { zoom_delta: -back, pitch_delta: -a.camera_motion.pitch_delta, yaw_turns: turned.signum() - turned, pan_x: -whole[0], pan_y: -whole[1], pan_z: BUD - whole[2], ..CameraMotion::default() };
        let config = KeyframeConfig { objects: objects.collect(), camera_motion, ..KeyframeConfig::default() };
        p.keyframes.items.push(key(open * 0.9, &config));
        p.animation.seamless_loop = true;
    }
    p.sanitize();
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timeline::{pose_at, state_before, total_frames};

    fn wishes() -> impl Iterator<Item = Wish> + Clone {
        Colours::ALL.into_iter().flat_map(|c| [false, true].map(|closes| Wish { colours: c.0, closes }))
    }

    #[test]
    fn numbers_never_repeat_and_codes_bring_them_back() {
        let mut seen = std::collections::HashSet::new();
        for _ in 0..100_000 {
            assert!(seen.insert(new_seed()));
        }
        for s in seen.into_iter().take(1000).chain([0, u64::MAX]) {
            assert_eq!(seed(&code(s)), Some(s));
            assert_eq!(seed(&code(s).to_lowercase().replace('-', "")), Some(s));
        }
        assert_eq!(seed("rose"), None);
        assert_eq!(seed("ZZZZ-ZZZZ-ZZZZZ"), None);
    }

    #[test]
    fn every_flower_is_valid_and_different() {
        let mut seen = std::collections::HashSet::new();
        for (i, wish) in (0..240).zip(wishes().cycle()) {
            let p = grow(mix(i), wish);
            assert_eq!(p, grow(mix(i), wish));
            assert_eq!(Project::from_json(&p.to_json()).unwrap(), p, "flower {i}");
            assert!(p.objects.len() <= MAX_OBJECTS, "flower {i}");
            assert!(seen.insert(p.to_json()));
            let built = crate::ifs::build(&p, &pose_at(&p, total_frames(&p) - 1), &vec![800; p.objects.len() + 1]);
            assert!(!built.limited && built.list.len() > 10, "flower {i}");
            if wish.closes {
                let end = state_before(&p, 3);
                for (o, t) in p.objects.iter().zip(&end.objects) {
                    assert!((o.transform.raise - t.raise).abs() < 1e-3 && (o.transform.rotate_z - t.rotate_z).abs() < 1e-3);
                    assert!((o.transform.absent - t.absent).abs() < 1e-5 && (o.transform.raise_step - t.raise_step).abs() < 1e-4);
                }
                assert!((end.camera.distance - p.camera.distance).abs() < 1e-3);
                assert!(((end.camera.azimuth - p.camera.azimuth).abs() - 360.0).abs() < 0.01);
            }
        }
    }

    #[test]
    fn one_colour_stays_one_colour() {
        for i in 0..60 {
            let p = grow(mix(i), Wish { colours: Colours::One, closes: false });
            let hue = |c: Rgb| {
                let [r, g, b] = c.map(|v| v as f32);
                (3f32.sqrt() * (g - b)).atan2(2.0 * r - g - b).to_degrees()
            };
            let petals: Vec<f32> = p.objects.iter().filter(|o| o.shape.kind == ShapeKind::Petal && o.shape.petal.markings != Markings::Stripe).flat_map(|o| o.colors).filter(|c| c.iter().max().unwrap() - c.iter().min().unwrap() > 60).map(hue).collect();
            for h in &petals {
                let off = (h - petals[0] + 540.0).rem_euclid(360.0) - 180.0;
                assert!(off.abs() < 12.0, "flower {i}: {petals:?}");
            }
        }
    }
}
