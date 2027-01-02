//! What moving copies leave behind: tails, paths, strings and echoes.
//!
//! Every copy has a number that stays the same all through the animation, so
//! it can be looked up at earlier moments and the places joined.

use crate::effects::Works;
use crate::ifs::{Part, copies_count, size_of};
use crate::magnet::felt_at;
use crate::motion::stick;
use crate::project::*;
use crate::timeline::{Film, Pose, total_frames};
use glam::{Affine3A, Vec3, Vec3A};
use rayon::prelude::*;
use std::collections::HashMap;

/// The most pieces one object's tails are made of.
const MAX_STICKS: usize = 60_000;
/// The most copies looked up for one object in one frame, over all moments.
const MAX_LOOKUPS: usize = 2_000_000;
/// Width of a tail compared with the copy that draws it.
const THREAD: f32 = 0.07;
pub const ECHOES: usize = 9;

/// The mesh the pieces of tails are made of, from -1 to 1 each way.
pub fn thread() -> Shape {
    Shape { smooth: false, ..Shape::default() }
}

/// One stick or echo, with its colour position and growth.
pub struct Piece {
    pub at: Affine3A,
    pub t: f32,
    pub grown: f32,
    pub form: f32,
    pub letter: u32,
    pub apart: crate::scatter::Apart,
    pub faded: f32,
    pub there: f32,
    pub id: u64,
}

#[derive(Clone, Copy)]
struct Spot {
    at: Affine3A,
    size: f32,
}

/// The moments to look at, oldest first, ending now. They lie on a fixed grid
/// so that what is drawn stays in place while the tail moves on.
fn moments(p: &Project, works: &Works, now: f32, copies: usize) -> Vec<f32> {
    let tail = &works.tail;
    let total = total_frames(p) as f32;
    let long = if tail.style == TailStyle::Path { now } else { tail.seconds * p.animation.fps };
    // A loop had its tails before it began.
    let from = if p.animation.seamless_loop && tail.style != TailStyle::Path { now - long.min(total) } else { (now - long).max(0.0) };
    // It may have begun later, or be on its way out.
    let from = from.max(works.since).max(now - if tail.style == TailStyle::Path { f32::INFINITY } else { long * works.left }).min(now);
    let most = (MAX_LOOKUPS / copies.max(1)).clamp(8, 480) as f32;
    // Fine enough for a round curve, but never finer than needed.
    let whole = if tail.style == TailStyle::Path { total } else { long };
    let step = match tail.style {
        TailStyle::Strings => long / 40.0,
        _ => (whole / most.min(whole * 2.0).clamp(24.0, 480.0)).max(0.25),
    }
    .max(long / most)
    .max(1e-3);
    let (lo, hi) = ((from / step).ceil() as i64, (now / step).floor() as i64);
    let mut out: Vec<f32> = (lo..=hi).map(|k| k as f32 * step).collect();
    if out.first().is_none_or(|f| f - from > step * 1e-2) {
        out.insert(0, from);
    }
    if out.last().is_none_or(|l| now - l > step * 1e-2) {
        out.push(now);
    }
    out
}

/// Whether a seamless loop really ends where it began, for these copies.
fn closes(first: &HashMap<u64, Spot>, last: &HashMap<u64, Spot>) -> bool {
    first.len() == last.len() && first.iter().all(|(id, a)| last.get(id).is_some_and(|b| a.at.translation.distance(b.at.translation) < 0.05 * a.size.max(0.01)))
}

fn lookup(parts: &[Part], wanted: Option<&HashMap<u64, usize>>) -> HashMap<u64, Spot> {
    parts.iter().filter(|c| wanted.is_none_or(|w| w.contains_key(&c.id))).map(|c| (c.id, Spot { at: c.at, size: size_of(&c.at) })).collect()
}

/// Everything the copies of an object trail behind them at a moment.
pub fn behind(p: &Project, pose: &Pose, n: usize, copies: &[Part], room: usize) -> Vec<Piece> {
    let shape = p.shape_of(n);
    let works = pose.of(n).works(shape);
    let tail = &works.tail;
    if tail.style == TailStyle::None || copies.is_empty() || !p.held.is_empty() {
        return vec![];
    }
    let half = Vec3::new(shape.size_x, shape.size_y, shape.size_z).element_product().cbrt() * 0.5;
    let now = pose.frame;
    let total = total_frames(p) as f32;
    let each = copies_count(p, pose, n);
    let film = Film::of(p);
    if tail.style == TailStyle::Echoes {
        let long = tail.seconds * p.animation.fps * works.left;
        let times: Vec<(usize, f32)> = (1..=ECHOES).map(|k| (k, now - long * k as f32 / ECHOES as f32)).collect();
        let loops = p.animation.seamless_loop && closes(&lookup(&felt_at(p, &film.pose(0.0), n), None), &lookup(&felt_at(p, &film.pose(total), n), None));
        let most = room / ECHOES;
        let here = lookup(copies, None);
        // An echo goes with its copy, not as that was before.
        let now_faded: HashMap<u64, f32> = copies.iter().map(|c| (c.id, c.faded)).collect();
        let made: Vec<Vec<Piece>> = times
            .into_par_iter()
            .filter(|(_, t)| *t >= works.since.max(if loops { f32::MIN } else { 0.0 }))
            .map(|(k, t)| {
                let left = 1.0 - k as f32 / (ECHOES + 1) as f32;
                let old = felt_at(p, &film.pose(if t < 0.0 { t.rem_euclid(total) } else { t }), n);
                // One that has not moved would only hide in its copy.
                let moved = |c: &&Part| here.get(&c.id).is_none_or(|h| h.at.translation.distance(c.at.translation) > h.size * half * 0.02 || turned(&h.at, &c.at));
                old.iter()
                    .filter(moved)
                    .take(most)
                    .map(|c| Piece {
                        at: Affine3A { matrix3: c.at.matrix3 * (left.sqrt() * tail.width.min(4.0)), translation: c.at.translation },
                        t: if tail.rainbow { 1.0 - left } else { c.t },
                        grown: c.grown * left,
                        form: c.form,
                        letter: c.letter,
                        apart: c.apart,
                        faded: now_faded.get(&c.id).copied().unwrap_or(c.faded),
                        there: c.there,
                        id: c.id,
                    })
                    .collect()
            })
            .collect();
        return made.into_iter().flatten().collect();
    }

    let times = moments(p, &works, now, each);
    // The largest copies first, in the order they were placed.
    let most = (MAX_STICKS.min(room) / times.len()).max(1);
    let mut order: Vec<usize> = (0..copies.len()).collect();
    if order.len() > most {
        let sizes: Vec<f32> = copies.iter().map(|c| size_of(&c.at)).collect();
        order.sort_by(|a, b| sizes[*b].total_cmp(&sizes[*a]));
        order.truncate(most);
        order.sort_unstable();
    }
    let wanted: HashMap<u64, usize> = order.iter().enumerate().map(|(k, i)| (copies[*i].id, k)).collect();
    let past = |t: f32| lookup(&felt_at(p, &film.pose(t), n), Some(&wanted));
    let loops = times[0] < 0.0 && closes(&past(0.0), &past(total));
    let times: Vec<f32> = if loops { times } else { times.into_iter().filter(|t| *t >= 0.0).collect() };
    let last = times.len() - 1;
    let seen: Vec<HashMap<u64, Spot>> = times
        .par_iter()
        .enumerate()
        .map(|(k, t)| if k == last { lookup(copies, Some(&wanted)) } else { past(if *t < 0.0 { t.rem_euclid(total) } else { *t }) })
        .collect();
    let long = (tail.seconds * p.animation.fps * works.left).max(1e-3);
    let left = |t: f32| if tail.style == TailStyle::Path { 1.0 } else { (1.0 - (now - t) / long).clamp(0.0, 1.0) };
    let age = |t: f32| if tail.style == TailStyle::Path { t / total.max(1.0) } else { 1.0 - left(t) };

    if tail.style == TailStyle::Strings {
        let centre = |t: f32| -> Vec3A {
            let pose = film.pose(if t < 0.0 { t.rem_euclid(total) } else { t });
            p.parent_of(n).and_then(|above| felt_at(p, &pose, above).first().map(|c| c.at.translation)).unwrap_or(Vec3A::ZERO)
        };
        return times
            .par_iter()
            .zip(&seen)
            .flat_map_iter(|(t, seen)| {
                let wide = |s: &Spot| s.size * half * THREAD * 0.35 * tail.width * left(*t).max(0.02).sqrt();
                let mut out = vec![];
                let mut add = |a: Vec3A, b: Vec3A, wide: f32, i: usize| {
                    if a.distance(b) > wide {
                        out.push(Piece { at: stick(a.into(), b.into(), wide, 1.0), t: if tail.rainbow { age(*t) } else { copies[i].t }, grown: 1.0, letter: 0, form: 0.0, apart: copies[i].apart, faded: copies[i].faded, there: copies[i].there, id: copies[i].id ^ t.to_bits() as u64 });
                    }
                };
                if order.len() == 1 {
                    // A single copy hangs on whatever carries it.
                    if let Some(s) = seen.get(&copies[order[0]].id) {
                        add(s.at.translation, centre(*t), wide(s), order[0]);
                    }
                }
                for w in order.windows(2) {
                    let (a, b) = (&copies[w[0]], &copies[w[1]]);
                    // Neighbours in one pattern, or on the next copy of the parent.
                    let alone = |i: usize| (i == 0 || copies[i - 1].kin != copies[i].kin) && copies.get(i + 1).is_none_or(|c| c.kin != copies[i].kin);
                    if (a.kin == b.kin || (alone(w[0]) && alone(w[1])))
                        && let (Some(a), Some(b)) = (seen.get(&a.id), seen.get(&b.id))
                    {
                        add(a.at.translation, b.at.translation, wide(b).min(wide(a)), w[1]);
                    }
                }
                out
            })
            .collect();
    }

    order
        .par_iter()
        .flat_map_iter(|i| {
            let c = &copies[*i];
            let track: Vec<Option<Spot>> = seen.iter().map(|s| s.get(&c.id).copied()).collect();
            let legs: Vec<f32> = track.windows(2).map(|w| if let [Some(a), Some(b)] = w { a.at.translation.distance(b.at.translation) } else { 0.0 }).collect();
            let sum: f32 = legs.iter().sum();
            let mut out = Vec::new();
            for (k, w) in track.windows(2).enumerate() {
                let [Some(a), Some(b)] = w else { continue };
                let wide = |s: &Spot, t: f32| s.size * half * THREAD * tail.width * left(t).max(0.0).sqrt();
                let wide = wide(b, times[k + 1]).max(1e-6);
                // A leap is a copy that began again elsewhere, not a move.
                let others = (sum - legs[k]) / (legs.len() as f32 - 1.0).max(1.0);
                let leap = legs.len() > 8 && legs[k] > others * 12.0 && legs[k] > a.size.max(b.size) * half;
                if legs[k] < b.size * half * 1e-3 || a.size.min(b.size) < 1e-5 || leap {
                    continue;
                }
                let at = stick(a.at.translation.into(), b.at.translation.into(), wide, 1.0 + (wide / legs[k]).min(0.5));
                out.push(Piece { at, t: if tail.rainbow { age(times[k + 1]) } else { c.t }, grown: c.grown, form: 0.0, letter: c.letter, apart: c.apart, faded: c.faded, there: c.there, id: c.id ^ times[k].to_bits() as u64 });
            }
            out
        })
        .collect()
}

/// Whether one matrix points clearly another way than the other.
fn turned(a: &Affine3A, b: &Affine3A) -> bool {
    let apart = |x: Vec3A, y: Vec3A| x.normalize_or_zero().dot(y.normalize_or_zero()) < 0.995;
    apart(a.matrix3.x_axis, b.matrix3.x_axis) || apart(a.matrix3.y_axis, b.matrix3.y_axis)
}

/// How many extra copies of its own mesh an object draws as echoes.
pub fn echo_factor(p: &Project, n: usize) -> usize {
    if !p.is_guest(n) && p.trails(n, |t| t.style == TailStyle::Echoes) { ECHOES + 1 } else { 1 }
}


#[cfg(test)]
mod tests {
    use crate::ifs::build;
    use crate::project::*;
    use crate::timeline::{pose_at, total_frames};

    fn moving(style: TailStyle) -> Project {
        let mut p = Project::default();
        p.shape.kind = ShapeKind::Sphere;
        p.shape.tail.style = style;
        p.transform = Transform { iterations: 6.0, add_x: 1.0, rotate_z: 20.0, ..Transform::default() };
        p.keyframes.items = vec![Keyframe { duration: 3.0, ..Keyframe::default() }];
        p.keyframes.items[0].config.transform.turn_z = 180.0;
        p.sanitize();
        p
    }

    fn pieces(p: &Project, frame: u32) -> usize {
        let b = build(p, &pose_at(p, frame), &vec![12; p.objects.len() + 1]);
        assert!(b.list.iter().all(|i| i.rows.iter().flatten().all(|v| v.is_finite())));
        b.list.len() - b.groups[0].end
    }

    #[test]
    fn tails_follow_what_moves() {
        for style in [TailStyle::Tail, TailStyle::Path, TailStyle::Strings, TailStyle::Echoes] {
            let p = moving(style);
            let end = total_frames(&p) - 1;
            // Only the threads that hang there right now.
            assert_eq!(pieces(&p, 0), if style == TailStyle::Strings { 5 } else { 0 }, "{style:?} before anything moved");
            assert!(pieces(&p, end) > 20, "{style:?}");
            assert!(pieces(&p, end / 4) <= pieces(&p, end), "{style:?}");
            // Nothing trails behind what stands still.
            let mut still = p.clone();
            still.keyframes.items[0].config.transform = Transform::default();
            if style != TailStyle::Strings {
                assert_eq!(pieces(&still, end), 0, "{style:?} at rest");
            }
        }
        assert_eq!(pieces(&moving(TailStyle::None), 9), 0);
    }

    #[test]
    fn a_closed_loop_has_its_tails_from_the_start() {
        let mut p = moving(TailStyle::Tail);
        p.animation.seamless_loop = true;
        assert_eq!(pieces(&p, 0), 0, "half a turn does not close");
        p.keyframes.items[0].config.transform.turn_z = 360.0;
        assert!(pieces(&p, 0) > 20);
    }

    #[test]
    fn objects_let_go_little_by_little() {
        let mut p = moving(TailStyle::None);
        p.add_object(Object { sides: Sides::Top, takes_moves: false, takes_turn: false, takes_size: false, ..Object::default() });
        p.keyframes.items.push(p.keyframes.items[0].clone());
        p.keyframes.items.push(p.keyframes.items[0].clone());
        p.sanitize();
        let mut bound = p.clone();
        (bound.objects[0].takes_moves, bound.objects[0].takes_turn, bound.objects[0].takes_size) = (true, true, true);
        p.set_grip(1, Some(1), Some(2));
        assert_eq!(p.grip_of(1), (Some(1), Some(2)));
        let place = |p: &Project, f: u32| {
            let b = build(p, &pose_at(p, f), &[12, 12]);
            let g = b.groups.iter().find(|g| g.object == 1).unwrap();
            b.list[g.start..g.end].iter().map(|i| glam::Vec3::from([0, 1, 2].map(|r| i.rows[r][3]))).collect::<Vec<_>>()
        };
        let apart = |a: &[glam::Vec3], b: &[glam::Vec3]| a.iter().zip(b).map(|(a, b)| a.distance(*b)).fold(0.0, f32::max);
        let third = total_frames(&p) / 3;
        // Just like one that follows until it lets go, and once it holds on again.
        for f in [0, third / 2, third, third * 3 - 1] {
            assert!(apart(&place(&p, f), &place(&bound, f)) < 0.02, "frame {f}");
        }
        assert!(apart(&place(&p, third * 2 - 1), &place(&bound, third * 2 - 1)) > 0.5);
        // Never a jump: no step is much longer than those of the parent.
        let steps = |p: &Project| (1..third * 3).map(|f| apart(&place(p, f), &place(p, f - 1))).fold(0.0, f32::max);
        assert!(steps(&p) < steps(&bound) * 3.0, "{} {}", steps(&p), steps(&bound));
    }
}
