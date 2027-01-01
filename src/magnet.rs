//! Objects that pull, push or turn the copies of others.
//!
//! Every copy answers from the place it would have without any magnet, so
//! nothing depends on what came before and nothing is moved twice.

use crate::ifs::{Part, copies_at, directions, number, size_of};
use crate::project::*;
use crate::timeline::{Pose, states};
use glam::{Affine3A, Mat3A, Quat, Vec3A};
use rayon::prelude::*;
use std::collections::HashMap;

/// The most copies of one magnet that have a force of their own.
const MAX_SOURCES: usize = 64;

struct Source {
    at: Vec3A,
    radius: f32,
    strength: f32,
    /// What a swirl goes around.
    axis: Vec3A,
}

/// The force of one object at one moment.
pub struct Field {
    by: usize,
    does: Force,
    reach: f32,
    sources: Vec<Source>,
}

/// Whether an object is a magnet at any time.
pub fn is_magnet(p: &Project, n: usize) -> bool {
    let works = |m: &Magnet| m.does != Force::None && m.strength != 0.0;
    !(n == 0 && p.no_main) && (works(&p.shape_of(n).magnet) || p.steps(n).any(|s| s.magnet.as_ref().is_some_and(works)) || p.start_of(n).now.is_some_and(|w| w.magnets.iter().any(works)))
}

/// Whether a magnet moves an object. It leaves alone what it grows on, what
/// grows on it, and other magnets.
pub fn reaches(p: &Project, magnet: usize, n: usize) -> bool {
    n != magnet && !is_magnet(p, n) && !p.family(magnet).contains(&n) && !p.family(n).contains(&magnet)
}

/// The forces at the moment of a pose.
pub fn fields(p: &Project, pose: &Pose) -> Vec<Field> {
    let magnets = (0..=p.objects.len()).filter(|n| is_magnet(p, *n));
    magnets
        .flat_map(|n| pose.of(n).works(p.shape_of(n)).magnets.map(|m| (n, m)))
        .filter_map(|(n, m)| {
            let (shape, tr) = (p.shape_of(n), pose.of(n));
            let there = 1.0 - tr.absent.max(tr.passing.away);
            let strength = m.strength * (1.0 - tr.rest.clamp(0.0, 1.0)) * there.clamp(0.0, 1.0);
            if strength == 0.0 || m.does == Force::None {
                return None;
            }
            let half = (shape.size_x + shape.size_y + shape.size_z) / 6.0;
            let copies = copies_at(p, pose, n);
            let sources = copies.iter().step_by(copies.len().div_ceil(MAX_SOURCES).max(1));
            let sources = sources
                .map(|c| Source { at: c.at.translation, radius: size_of(&c.at) * half, strength: strength * c.grown * c.there, axis: c.at.matrix3.z_axis.normalize_or(Vec3A::Z) })
                .collect();
            // Pushing backwards is pulling.
            let does = match m.does {
                Force::Pull if strength < 0.0 => Force::Push,
                Force::Push if strength < 0.0 => Force::Pull,
                does => does,
            };
            Some(Field { by: n, does, reach: m.reach, sources })
        })
        .collect()
}

/// The way a shape points: along its longest side, or else upright.
fn pointer(shape: &Shape) -> usize {
    let (x, y, z) = (shape.size_x, shape.size_y, shape.size_z);
    if shape.kind == ShapeKind::Petal || (x > z * 1.01 && x >= y) {
        0
    } else if y > z * 1.01 {
        1
    } else {
        2
    }
}

/// What the forces do to something at a place, as a change to put before it.
fn change(fields: &[&Field], at: &Affine3A, pointer: usize) -> Affine3A {
    let x = at.translation;
    let mut shift = Vec3A::ZERO;
    let mut total = 0f32;
    let mut spin = Quat::IDENTITY;
    let (mut facing, mut faces) = (Vec3A::ZERO, 0f32);
    let mut swell = 0f32;
    for f in fields {
        for s in &f.sources {
            let away = x - s.at;
            let far = away.length();
            let edge = s.radius + f.reach;
            if far >= edge {
                continue;
            }
            let strong = s.strength.abs();
            let u = far / edge;
            let soft = (1.0 - u * u).powi(2);
            match f.does {
                Force::None => {}
                Force::Pull => {
                    // They gather on its surface and never go inside.
                    let gap = far - s.radius;
                    if gap > 0.0 {
                        let w = strong * (1.0 - (gap / f.reach).powi(2)).powi(2);
                        shift -= away / far * gap * w;
                        total += w;
                    }
                }
                Force::Push => {
                    // An empty room around it, at least as large as itself. The
                    // direction turns softly for what lies right in the middle.
                    let room = (strong * (s.radius / edge).max(0.5)).min(0.9);
                    let w = (1.0 - u).powf((1.0 / room.max(0.01)).min(2.0));
                    shift += away / (far * far + (0.08 * edge).powi(2)).sqrt() * edge * room * w;
                    total += w;
                }
                Force::Swirl => {
                    let turn = Quat::from_axis_angle(s.axis.into(), s.strength * std::f32::consts::PI * soft);
                    shift += turn * away - away;
                    total += strong * soft;
                    spin = turn * spin;
                }
                Force::Face => {
                    let w = strong * soft;
                    facing -= away.normalize_or_zero() * w * s.strength.signum();
                    faces += w;
                }
                Force::Swell => swell += s.strength * soft,
            }
        }
    }
    // Several at once share their pull, or they would throw it past themselves.
    let to = x + shift / total.max(1.0);
    let mut turn = spin;
    if faces > 0.0 {
        let points = (spin * at.matrix3.col(pointer)).normalize_or_zero();
        let to = facing.normalize_or_zero();
        if points != Vec3A::ZERO && to != Vec3A::ZERO {
            turn = Quat::IDENTITY.slerp(Quat::from_rotation_arc(points.into(), to.into()), faces.min(1.0)) * turn;
        }
    }
    let size = 1.0 + if swell > 0.0 { 2.0 * swell.min(1.5) } else { 0.98 * swell.max(-1.0) };
    let matrix3 = Mat3A::from_quat(turn) * size;
    Affine3A { matrix3, translation: to - matrix3 * x }
}

/// The parent an object is one piece with: there is just one of it on every
/// copy, like the cap on a mushroom, so the two must not be torn apart.
fn carrier(p: &Project, n: usize) -> Option<usize> {
    let above = p.parent_of(n)?;
    let (o, s) = (&p.objects[n - 1], p.shape_of(n));
    let alone = s.structure == StructureKind::None && s.fold_mode == FoldMode::None && directions(o).len() == 1;
    let same = || (0..=p.objects.len()).filter(|m| is_magnet(p, *m)).all(|m| reaches(p, m, n) == reaches(p, m, above));
    let single = || states(p).all(|s| s.of(n).iterations <= 1.0);
    let same_build = p.steps(n).all(|s| !s.rebuilds());
    (alone && same_build && o.takes_moves && same() && single()).then_some(above)
}

/// The change to every one of these copies of an object. `placed` are the
/// copies of earlier objects, where they are known.
fn changes(p: &Project, pose: &Pose, fields: &[Field], n: usize, parts: &[Part], placed: &[Vec<Part>]) -> Vec<Affine3A> {
    if let Some(above) = carrier(p, n) {
        let found;
        let on = match placed.get(above) {
            Some(on) => on,
            None => {
                found = copies_at(p, pose, above);
                &found
            }
        };
        let with: HashMap<u64, Affine3A> = on.iter().map(|c| number(c.id, 0)).zip(changes(p, pose, fields, above, on, placed)).collect();
        return parts.iter().map(|c| with.get(&c.kin).copied().unwrap_or(Affine3A::IDENTITY)).collect();
    }
    let felt: Vec<&Field> = fields.iter().filter(|f| reaches(p, f.by, n)).collect();
    if felt.is_empty() {
        return vec![Affine3A::IDENTITY; parts.len()];
    }
    let pointer = pointer(p.shape_of(n));
    parts.par_iter().map(|c| change(&felt, &c.at, pointer)).collect()
}

/// Where the copies of an object end up under all forces.
pub(crate) fn moved(p: &Project, pose: &Pose, fields: &[Field], n: usize, mut parts: Vec<Part>, placed: &[Vec<Part>]) -> Vec<Part> {
    if !fields.is_empty() && fields.iter().any(|f| reaches(p, f.by, n)) {
        let all = changes(p, pose, fields, n, &parts, placed);
        parts.iter_mut().zip(all).for_each(|(c, change)| c.at = change * c.at);
        parts.retain(|c| c.at.is_finite());
    }
    parts
}

/// [`copies_at`], as they are seen.
pub(crate) fn felt_at(p: &Project, pose: &Pose, n: usize) -> Vec<Part> {
    moved(p, pose, &fields(p, pose), n, copies_at(p, pose, n), &[])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timeline::state_before;

    /// A row of 21 spheres along X, one apart, and a small magnet above its start.
    fn row(does: Force, strength: f32) -> Project {
        let mut p = Project::default();
        p.shape.kind = ShapeKind::Sphere;
        (p.shape.size_x, p.shape.size_y, p.shape.size_z) = (0.4, 0.4, 0.4);
        p.transform = Transform { iterations: 21.0, add_x: 1.0, ..Transform::default() };
        let mut o = Object { parent: None, size: 1.0, position: [10.0, 0.0, 1.0], ..Object::default() };
        (o.shape.size_x, o.shape.size_y, o.shape.size_z) = (1.0, 1.0, 1.0);
        o.shape.magnet = Magnet { does, strength, reach: 4.0 };
        p.add_object(o);
        p
    }

    fn seen(p: &Project, n: usize) -> Vec<Part> {
        felt_at(p, &state_before(p, 0), n)
    }

    const MAGNET: Vec3A = Vec3A::new(10.0, 0.0, 1.0);

    #[test]
    fn forces_do_what_they_say() {
        let free = seen(&row(Force::None, 1.0), 0);
        let far = |c: &Part| c.at.translation.distance(MAGNET);
        for does in [Force::Pull, Force::Push, Force::Swirl, Force::Face, Force::Swell] {
            for strength in [0.3, 1.0] {
                let now = seen(&row(does, strength), 0);
                assert_eq!(now.len(), 21);
                for (a, b) in free.iter().zip(&now) {
                    assert!(b.at.is_finite());
                    if far(a) >= 4.5 {
                        assert!(a.at.abs_diff_eq(b.at, 1e-5), "{does:?} reaches too far");
                        continue;
                    }
                    match does {
                        Force::Pull => assert!(far(b) < far(a) && far(b) >= 0.499),
                        Force::Push => assert!(far(b) > far(a)),
                        Force::Swirl => assert!((far(b) - far(a)).abs() < 1e-3),
                        _ => assert!((far(b) - far(a)).abs() < 1e-5),
                    }
                    if does == Force::Swell {
                        assert!(size_of(&b.at) > size_of(&a.at));
                    }
                }
                // Nobody overtakes a neighbour.
                if matches!(does, Force::Pull | Force::Push) {
                    assert!(now.windows(2).all(|w| w[0].at.translation.x < w[1].at.translation.x), "{does:?} {strength}");
                }
            }
        }
        let c = seen(&row(Force::Face, 1.0), 0)[10];
        assert!(c.at.matrix3.z_axis.normalize().dot(Vec3A::Z) > 0.99);
        assert!(seen(&row(Force::Pull, -1.0), 0)[9].at.abs_diff_eq(seen(&row(Force::Push, 1.0), 0)[9].at, 1e-5));
    }

    #[test]
    fn forces_begin_softly_and_can_rest() {
        // Coming nearer in small steps never makes a copy jump.
        for does in [Force::Pull, Force::Push, Force::Swirl, Force::Face, Force::Swell] {
            let mut p = row(does, 1.0);
            let mut last: Option<Vec<Part>> = None;
            for i in 0..=800 {
                p.objects[0].position = [10.3, 0.0, 8.0 - i as f32 * 0.02];
                let now = seen(&p, 0);
                if let Some(last) = &last {
                    let jump = last.iter().zip(&now).map(|(a, b)| a.at.translation.distance(b.at.translation)).fold(0.0, f32::max);
                    assert!(jump < 0.3, "{does:?} jumps {jump} at step {i}");
                }
                last = Some(now);
            }
        }
        let mut p = row(Force::Pull, 1.0);
        let free = seen(&row(Force::None, 1.0), 0);
        p.objects[0].transform.rest = 1.0;
        assert!(free.iter().zip(seen(&p, 0)).all(|(a, b)| a.at == b.at));
    }

    #[test]
    fn families_and_pairs_stay_together() {
        let mut p = row(Force::Pull, 1.0);
        // One cap on every sphere, and a ring of spikes on every sphere.
        p.add_object(Object { parent: Some(0), sides: Sides::Top, ..Object::default() });
        p.add_object(Object { parent: Some(0), sides: Sides::Around, ..Object::default() });
        p.add_object(Object { parent: Some(1), sides: Sides::Top, ..Object::default() });
        for o in &mut p.objects {
            o.transform.iterations = 1.0;
        }
        let pose = state_before(&p, 0);
        let (balls, caps) = (seen(&p, 0), seen(&p, 2));
        let (free, loose) = (copies_at(&p, &pose, 0), copies_at(&p, &pose, 2));
        assert_eq!(caps.len(), 21);
        for i in 0..21 {
            let gap = |a: &Part, b: &Part| a.at.translation - b.at.translation;
            assert!(gap(&caps[i], &balls[i]).distance(gap(&loose[i], &free[i])) < 1e-4);
        }
        assert!(carrier(&p, 2) == Some(0) && carrier(&p, 3).is_none());
        assert!(reaches(&p, 1, 3) && !reaches(&p, 1, 4) && !reaches(&p, 1, 1));
        // What a magnet grows on does not feel it.
        p.objects[0].parent = Some(0);
        assert!(!reaches(&p, 1, 0));
    }
}
