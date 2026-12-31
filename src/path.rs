//! Smooth curves through drawn points, for forms to travel on.

use crate::project::{PathCurve, PathFace, Route};
use glam::{Mat3, Quat, Vec3, vec3};
use std::cell::RefCell;
use std::f32::consts::{PI, TAU};
use std::rc::Rc;

/// Places looked up between two points.
const FINE: usize = 24;

struct Stop {
    at: Vec3,
    turn: Quat,
    /// Way travelled up to here.
    far: f32,
}

/// A path measured out, so that travel on it is even.
pub struct Track {
    stops: Vec<Stop>,
    closed: bool,
}

/// The smooth line through the points, as many places for each.
pub fn line(points: &[[f32; 3]], closed: bool) -> Vec<Vec3> {
    let p: Vec<Vec3> = points.iter().copied().map(Vec3::from).collect();
    let n = p.len();
    if n < 2 {
        return p;
    }
    let get = |i: isize| -> Vec3 {
        if closed {
            p[i.rem_euclid(n as isize) as usize]
        } else if i < 0 {
            p[0] * 2.0 - p[1]
        } else if i as usize >= n {
            p[n - 1] * 2.0 - p[n - 2]
        } else {
            p[i as usize]
        }
    };
    let legs = if closed { n } else { n - 1 };
    let mut out = Vec::with_capacity(legs * FINE + 1);
    for k in 0..legs as isize {
        let q = [get(k - 1), get(k), get(k + 1), get(k + 2)];
        // Uneven spacing would otherwise make loops where points are close.
        let gap = |a: Vec3, b: Vec3| a.distance(b).sqrt().max(1e-3);
        let (a, b, c) = (gap(q[0], q[1]), gap(q[1], q[2]), gap(q[2], q[3]));
        let m = ((q[1] - q[0]) / a - (q[2] - q[0]) / (a + b)) * b + (q[2] - q[1]);
        let w = ((q[2] - q[1]) / b - (q[3] - q[1]) / (b + c) + (q[3] - q[2]) / c) * b;
        for s in 0..FINE {
            let t = s as f32 / FINE as f32;
            let (t2, t3) = (t * t, t * t * t);
            out.push(q[1] * (2.0 * t3 - 3.0 * t2 + 1.0) + m * (t3 - 2.0 * t2 + t) + q[2] * (3.0 * t2 - 2.0 * t3) + w * (t3 - t2));
        }
    }
    out.push(if closed { p[0] } else { p[n - 1] });
    out
}

/// The same line with its places equally far apart.
fn even(line: Vec<Vec3>) -> Vec<Vec3> {
    let Some(last) = line.len().checked_sub(1) else { return line };
    let mut far = vec![0.0];
    line.windows(2).for_each(|w| far.push(far[far.len() - 1] + w[0].distance(w[1])));
    let count = last.max(240);
    (0..=count)
        .map(|k| {
            let at = far[last] * k as f32 / count as f32;
            let i = far.partition_point(|f| *f <= at).min(last).max(1).min(line.len() - 1);
            let from = i.saturating_sub(1);
            line[from].lerp(line[i], ((at - far[from]) / (far[i] - far[from]).max(1e-9)).clamp(0.0, 1.0))
        })
        .collect()
}

/// Average every turn with its neighbours, so that sharp corners are rounded in time.
fn eased(mut turns: Vec<Quat>, closed: bool, reach: usize) -> Vec<Quat> {
    let last = turns.len() - 1;
    let reach = reach.min(last / 2) as isize;
    for _ in 0..2 {
        for i in 1..=last {
            if turns[i].dot(turns[i - 1]) < 0.0 {
                turns[i] = -turns[i];
            }
        }
        // The way round may end with the opposite sign of the same turn.
        let flip = if turns[last].dot(turns[0]) < 0.0 { -1.0 } else { 1.0 };
        let get = |i: isize| {
            let n = last as isize;
            if (0..=n).contains(&i) {
                turns[i as usize]
            } else if closed {
                turns[i.rem_euclid(n) as usize] * flip
            } else {
                turns[i.clamp(0, n) as usize]
            }
        };
        let mut sum = (-reach..=reach).map(get).fold(Quat::from_xyzw(0.0, 0.0, 0.0, 0.0), |a, b| a + b);
        let mut out = Vec::with_capacity(turns.len());
        for i in 0..=last as isize {
            out.push(if sum.length_squared() > 1e-6 { sum.normalize() } else { turns[i as usize] });
            sum = sum + get(i + reach + 1) - get(i - reach);
        }
        turns = out;
    }
    turns
}

impl Track {
    /// The track of a path, kept for as long as it stays the same.
    pub fn of(path: &Route) -> Option<Rc<Self>> {
        thread_local!(static KEPT: RefCell<Vec<(Route, Option<Rc<Track>>)>> = const { RefCell::new(vec![]) });
        if path.points.len() < 2 {
            return None;
        }
        KEPT.with_borrow_mut(|kept| {
            if let Some((_, t)) = kept.iter().find(|(r, _)| (r.closed, r.face) == (path.closed, path.face) && r.points == path.points) {
                return t.clone();
            }
            let track = Self::new(path).map(Rc::new);
            kept.truncate(7);
            kept.insert(0, (path.clone(), track.clone()));
            track
        })
    }

    fn new(path: &Route) -> Option<Self> {
        let line = even(line(&path.points, path.closed));
        let last = line.len().checked_sub(1)?;
        let mut far = vec![0.0];
        for w in line.windows(2) {
            far.push(far[far.len() - 1] + w[0].distance(w[1]));
        }
        if far[last] < 1e-4 {
            return None;
        }
        let ahead = |i: usize| {
            let (a, b) = match (i, path.closed) {
                (0, true) => (last - 1, 1),
                (0, false) => (0, 1),
                (i, true) if i == last => (last - 1, 1),
                (i, false) if i == last => (last - 1, last),
                (i, _) => (i - 1, i + 1),
            };
            (line[b] - line[a]).normalize_or(Vec3::X)
        };
        let forward = path.face == PathFace::Forward;
        let first = ahead(0);
        let mut up = if first.z.abs() < 0.95 { Vec3::Z } else { Vec3::NEG_X };
        up = (up - first * up.dot(first)).normalize_or(first.any_orthonormal_vector());
        let begun = up;
        let mut before = first;
        let mut ups = Vec::with_capacity(line.len());
        // A closed path goes round twice, to end as it began.
        let rounds = if path.closed && forward { 2 } else { 1 };
        for i in (0..=last).cycle().take((last + 1) * rounds) {
            let t = ahead(i);
            up = Quat::from_rotation_arc(before, t) * up;
            if forward {
                // Upright again little by little, but upside down in a loop.
                let level = Vec3::Z - t * t.z;
                up += level * 0.2 * up.dot(level).max(0.0);
            }
            up = (up - t * up.dot(t)).normalize_or(t.any_orthonormal_vector());
            before = t;
            ups.push(up);
        }
        let mut ups = ups.split_off(ups.len() - line.len());
        if path.closed && !forward {
            // Spread what is left of the turning over the whole way.
            let gap = begun.cross(ups[last]).dot(first).atan2(begun.dot(ups[last]));
            (0..=last).for_each(|i| ups[i] = Quat::from_axis_angle(ahead(i), -gap * far[i] / far[last]) * ups[i]);
        }
        let turn = |i: usize| match path.face {
            PathFace::Still => Quat::IDENTITY,
            PathFace::Forward => Quat::from_mat3(&Mat3::from_cols(ahead(i), ups[i].cross(ahead(i)), ups[i])),
            PathFace::Thread => Quat::from_mat3(&Mat3::from_cols(ups[i], ahead(i).cross(ups[i]), ahead(i))),
        };
        let turns = eased((0..=last).map(turn).collect(), path.closed, last / 40 + 2);
        let stops = turns.into_iter().enumerate().map(|(i, turn)| Stop { at: line[i], turn, far: far[i] }).collect();
        Some(Self { stops, closed: path.closed })
    }

    /// The place and direction after a part of the way, 1 being all of it.
    pub fn at(&self, part: f32) -> (Vec3, Quat) {
        let part = if self.closed && !(0.0..=1.0).contains(&part) { part.rem_euclid(1.0) } else { part.clamp(0.0, 1.0) };
        let far = part * self.stops[self.stops.len() - 1].far;
        let i = self.stops.partition_point(|s| s.far <= far).clamp(1, self.stops.len() - 1);
        let (a, b) = (&self.stops[i - 1], &self.stops[i]);
        let t = ((far - a.far) / (b.far - a.far).max(1e-9)).clamp(0.0, 1.0);
        (a.at.lerp(b.at, t), a.turn.slerp(b.turn, t))
    }
}

/// Points of a ready-made curve that reaches about so far, and whether it closes.
pub fn curve(kind: PathCurve, size: f32) -> (Vec<[f32; 3]>, bool) {
    let round = |n: usize, f: &dyn Fn(f32) -> Vec3| -> Vec<[f32; 3]> { (0..n).map(|i| (f(i as f32 / n as f32 * TAU) * size).to_array()).collect() };
    let along = |n: usize, f: &dyn Fn(f32) -> Vec3| -> Vec<[f32; 3]> { (0..n).map(|i| (f(i as f32 / (n - 1) as f32) * size).to_array()).collect() };
    match kind {
        PathCurve::Circle => (round(8, &|a| vec3(a.cos(), a.sin(), 0.0)), true),
        PathCurve::Eight => (round(12, &|a| vec3(a.sin(), a.sin() * a.cos(), 0.18 * a.cos())), true),
        PathCurve::Spiral => (along(20, &|t| vec3((t * 3.0 * TAU).cos() * (1.0 - 0.55 * t), (t * 3.0 * TAU).sin() * (1.0 - 0.55 * t), t * 1.5 - 0.75)), false),
        PathCurve::Wave => (along(13, &|t| vec3(t * 2.4 - 1.2, 0.0, 0.35 * (t * 2.0 * TAU).sin())), false),
        PathCurve::Loop => (
            along(17, &|t| {
                let a = ((t - 0.25) / 0.5).clamp(0.0, 1.0);
                let run = (t - 0.5) * 2.4 * if (0.25..0.75).contains(&t) { 0.4 } else { 1.0 } + if t < 0.25 { 0.36 } else if t >= 0.75 { -0.36 } else { 0.0 };
                vec3(run + 0.5 * (a * TAU).sin(), 0.3 * (a - 0.5), 0.5 - 0.5 * (a * TAU).cos())
            }),
            false,
        ),
        PathCurve::Heart => (
            round(18, &|a| vec3(a.sin().powi(3), 0.0, (13.0 * a.cos() - 5.0 * (2.0 * a).cos() - 2.0 * (3.0 * a).cos() - (4.0 * a).cos()) / 16.0)),
            true,
        ),
        PathCurve::Knot => (round(24, &|a| vec3(a.sin() + 2.0 * (2.0 * a).sin(), a.cos() - 2.0 * (2.0 * a).cos(), -1.4 * (3.0 * a).sin()) / 3.0), true),
        PathCurve::Rose => (round(40, &|a| vec3(a.cos(), a.sin(), 0.0) * (0.6 + 0.4 * (5.0 * a + PI).cos())), true),
    }
}

/// A line drawn by hand, as a few points. Also whether it came back to its start.
pub fn drawn(stroke: &[Vec3]) -> Option<(Vec<[f32; 3]>, bool)> {
    let mut s = stroke.to_vec();
    s.dedup_by(|a, b| a.distance(*b) < 1e-5);
    if s.len() < 3 {
        return None;
    }
    // A hand trembles.
    for _ in 0..4 {
        s = (0..s.len()).map(|i| if i == 0 || i + 1 == s.len() { s[i] } else { (s[i - 1] + s[i] * 2.0 + s[i + 1]) / 4.0 }).collect();
    }
    let mut far = vec![0.0];
    s.windows(2).for_each(|w| far.push(far[far.len() - 1] + w[0].distance(w[1])));
    let long = far[far.len() - 1];
    let wide = s.iter().map(|p| p.distance(s[0])).fold(0.0, f32::max);
    if wide < 1e-3 {
        return None;
    }
    let closed = s[0].distance(s[s.len() - 1]) < 0.15 * wide;
    let n = ((long / wide * 6.0) as usize).clamp(4, 40);
    let count = if closed { n } else { n + 1 };
    let points = (0..count).map(|k| {
        let at = long * k as f32 / n as f32;
        let i = far.partition_point(|f| *f <= at).clamp(1, far.len() - 1);
        s[i - 1].lerp(s[i], ((at - far[i - 1]) / (far[i] - far[i - 1]).max(1e-9)).clamp(0.0, 1.0)).to_array()
    });
    Some((points.collect(), closed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn travel_is_even_and_smooth() {
        for kind in PathCurve::ALL {
            for face in PathFace::ALL {
                let (points, closed) = curve(*kind, 3.0);
                let t = Track::new(&Route { points, closed, face: *face, ..Route::default() }).unwrap();
                let all: Vec<_> = (0..=400).map(|i| t.at(i as f32 / 400.0)).collect();
                let steps: Vec<f32> = all.windows(2).map(|w| w[0].0.distance(w[1].0)).collect();
                let mean = steps.iter().sum::<f32>() / 400.0;
                assert!(steps.iter().all(|s| *s < mean * 1.05 && *s > mean * 0.8), "{kind:?}");
                let most = all.windows(2).map(|w| w[0].1.angle_between(w[1].1)).fold(0.0, f32::max);
                assert!(most < 0.35, "{kind:?} {face:?} turns by {most}");
                if closed {
                    assert!(all[0].0.distance(all[400].0) < 1e-3 && all[0].1.angle_between(all[400].1) < 0.15, "{kind:?} {face:?}");
                    assert!(t.at(1.25).0.distance(t.at(0.25).0) < 1e-3);
                }
            }
        }
        let flat = Route { points: curve(PathCurve::Circle, 2.0).0, closed: true, ..Route::default() };
        let (at, turn) = Track::new(&flat).unwrap().at(0.25);
        // A quarter round: at the far side in Y, heading for -X, still upright.
        assert!(at.distance(vec3(0.0, 2.0, 0.0)) < 0.05 && (turn * Vec3::X).distance(Vec3::NEG_X) < 0.05 && (turn * Vec3::Z).distance(Vec3::Z) < 0.01);
        assert!(Track::new(&Route { points: vec![[1.0; 3]; 3], ..Route::default() }).is_none());
    }

    #[test]
    fn a_stroke_becomes_a_path() {
        let ring: Vec<Vec3> = (0..200).map(|i| vec3((i as f32 / 200.0 * TAU).cos(), (i as f32 / 200.0 * TAU).sin(), 0.0)).collect();
        let (points, closed) = drawn(&ring).unwrap();
        assert!(closed && (12..=24).contains(&points.len()), "{}", points.len());
        let (points, closed) = drawn(&ring[..100]).unwrap();
        assert!(!closed && Vec3::from(points[points.len() - 1]).distance(ring[99]) < 1e-3);
        assert!(drawn(&ring[..2]).is_none());
    }
}
