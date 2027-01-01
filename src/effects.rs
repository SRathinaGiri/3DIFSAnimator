//! What an object does beside moving: its tail, wave, force, path and surface.
//!
//! Each has a setting from the start and may get another in any move, which
//! then holds until a later move changes it again.

use crate::ifs::taken_apart;
use crate::path::Track;
use crate::project::*;
use crate::timeline::{ease, segment_span, segment_start};
use glam::{Affine3A, Quat, Vec3};
use serde::Serialize;

/// What is in force for one object at one moment.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Works {
    /// Kept as it is, whatever the project says, as in [`Project::hold`].
    pub fixed: bool,
    pub tail: Tail,
    /// The tail shows nothing from before this frame,
    pub since: f32,
    /// and only this part of its length while it goes.
    pub left: f32,
    pub wave: Wave,
    /// The wave before, the frame at which it changed and how far it has.
    pub wave_was: Wave,
    pub wave_from: f32,
    pub wave_much: f32,
    /// A second one only while one force gives way to another.
    pub magnets: [Magnet; 2],
    pub surface: Surface,
    /// The path it is on: 0 for that of its shape, else one of [`Shape::paths`].
    pub route: Option<usize>,
    /// How far it had travelled when it set out on that.
    pub began: f32,
    /// The same for the one before, how far it came there, and how far the copies
    /// have changed over.
    pub route_was: Option<usize>,
    pub came: f32,
    pub over: f32,
    /// Where flying along its paths has brought it, and how that turned it.
    pub at: [f32; 3],
    pub turn: [f32; 4],
    /// Where the path it is on now is drawn from.
    pub base: [f32; 3],
}

impl Shape {
    /// One of its paths, if it leads anywhere.
    pub fn route(&self, number: Option<usize>) -> Option<&Route> {
        let r = match number? {
            0 => &self.path,
            k => self.paths.get(k - 1)?,
        };
        (r.points.len() > 1).then_some(r)
    }
}

impl Transform {
    /// What is in force in this state of an object.
    pub fn works(&self, shape: &Shape) -> Works {
        self.now.unwrap_or_else(|| {
            let mut w = Works::from_start(shape);
            w.ride(shape, self.travel);
            w
        })
    }
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn blend(a: Surface, b: Surface, t: f32) -> Surface {
    let clear = |s: Surface, t: f32| if t <= 0.0 { Surface::default() } else { Surface { clear: s.clear * t, bend: mix(1.0, s.bend, t), rainbow: s.rainbow * t, ..s } };
    match (a.look, b.look) {
        _ if t >= 1.0 => b,
        (x, y) if x == y => Surface { look: x, clear: mix(a.clear, b.clear, t), tint: mix(a.tint, b.tint, t), bend: mix(a.bend, b.bend, t), rainbow: mix(a.rainbow, b.rainbow, t) },
        (_, Look::Plain) => clear(a, 1.0 - t),
        (Look::Plain, _) => clear(b, t),
        // From mirror to glass by way of neither.
        _ if t < 0.5 => clear(a, 1.0 - 2.0 * t),
        _ => clear(b, 2.0 * t - 1.0),
    }
}

impl Works {
    /// As the shape says, before any move.
    fn from_start(shape: &Shape) -> Self {
        Self {
            fixed: false,
            tail: shape.tail,
            since: f32::NEG_INFINITY,
            left: 1.0,
            wave: shape.wave,
            wave_was: shape.wave,
            wave_from: f32::NEG_INFINITY,
            wave_much: 1.0,
            magnets: [shape.magnet, Magnet::default()],
            surface: shape.surface,
            route: Some(0),
            began: 0.0,
            route_was: None,
            came: 0.0,
            over: 1.0,
            at: [0.0; 3],
            turn: Quat::IDENTITY.to_array(),
            base: [0.0; 3],
        }
    }

    /// What is in force after so many moves, where the last of them has come as
    /// far as `linear` and the object has travelled `travel` in all.
    pub fn after(p: &Project, n: usize, moves: usize, linear: f32, frame: f32, travel: f32) -> Self {
        let (shape, start) = (p.shape_of(n), p.start_of(n));
        if let Some(w) = start.now.filter(|w| w.fixed) {
            return w;
        }
        let mut w = Self::from_start(shape);
        if p.steps(n).any(|s| s.tail.is_some()) {
            // A loop that switches it did not always have it.
            w.since = 0.0;
        }
        let mut far = start.travel;
        for i in 0..moves {
            let (step, key) = (p.step_of(n, i), &p.keyframes.items[i]);
            let linear = if i + 1 == moves { linear } else { 1.0 };
            let t = if linear >= 1.0 { 1.0 } else { ease(linear, key.easing).clamp(0.0, 1.0) };
            (w.left, w.wave_much, w.over) = (1.0, 1.0, 1.0);
            if w.magnets[1].does != Force::None {
                w.magnets = [w.magnets[1], Magnet::default()];
            }
            if let Some(new) = step.tail {
                w.change_tail(new, linear, t, segment_start(p, i) as f32, segment_span(p, i) as f32, frame);
            }
            if let Some(new) = step.wave.filter(|new| *new != w.wave) {
                (w.wave_was, w.wave, w.wave_from, w.wave_much) = (w.wave, new, segment_start(p, i) as f32, linear);
            }
            if let Some(new) = step.magnet {
                let old = w.magnets[0];
                w.magnets = if t >= 1.0 {
                    [new, Magnet::default()]
                } else if old.does == new.does {
                    [Magnet { does: new.does, strength: mix(old.strength, new.strength, t), reach: mix(old.reach, new.reach, t) }, Magnet::default()]
                } else {
                    [Magnet { strength: old.strength * (1.0 - t), ..old }, Magnet { strength: new.strength * t, ..new }]
                };
            }
            if let Some(new) = step.surface {
                w.surface = blend(w.surface, new, t);
            }
            if let Some(new) = step.path {
                w.ride(shape, far);
                (w.route_was, w.came) = (w.route, far - w.began);
                (w.route, w.began, w.over) = ((new > 0).then_some(new), far, t);
                let first = w.flies(shape).map_or(Vec3::ZERO, |track| track.at(0.0).0);
                w.base = (Vec3::from(w.at) - first).to_array();
            }
            far += step.travel;
        }
        w.ride(shape, travel);
        w
    }

    fn change_tail(&mut self, new: Tail, linear: f32, t: f32, from: f32, span: f32, frame: f32) {
        let old = self.tail;
        let mut goes = |t: f32| {
            self.left = 1.0 - t;
            if old.style == TailStyle::Path {
                // The way is taken back from where it began.
                self.since = mix(self.since.max(0.0), frame, t);
            }
        };
        match (old.style, new.style) {
            (a, b) if a == b => {
                self.tail = Tail { seconds: mix(old.seconds, new.seconds, t), width: mix(old.width, new.width, t), shine: mix(old.shine, new.shine, t), light: mix(old.light, new.light, t), ..new }
            }
            (TailStyle::None, _) => (self.tail, self.since) = (new, from),
            _ if linear >= 1.0 || (new.style != TailStyle::None && linear >= 0.5) => (self.tail, self.since) = (new, from + span * 0.5),
            (_, TailStyle::None) => goes(t),
            // One goes before the other comes.
            _ => goes((linear * 2.0).clamp(0.0, 1.0)),
        }
    }

    fn flies(&self, shape: &Shape) -> Option<std::rc::Rc<Track>> {
        shape.route(self.route).filter(|r| r.by == PathWay::Fly).and_then(Track::of)
    }

    /// Go on along the path it is on.
    fn ride(&mut self, shape: &Shape, travel: f32) {
        let Some(track) = self.flies(shape) else { return };
        let (at, turn) = track.at(travel - self.began);
        let turned = turn * track.at(0.0).1.inverse();
        self.at = (Vec3::from(self.base) + at).to_array();
        // It sets off the way it is turned.
        self.turn = (turned * if self.route == Some(0) { Quat::IDENTITY } else { Quat::from_array(self.turn) }).to_array();
    }

    /// Where its paths have brought it.
    pub fn ridden(&self) -> Affine3A {
        Affine3A::from_rotation_translation(Quat::from_array(self.turn), self.at.into())
    }

    /// Whether the copies move one after another now.
    pub fn waves(&self) -> bool {
        self.wave.order != WaveOrder::None || (self.wave_was.order != WaveOrder::None && self.wave_was.flows && self.wave_much < 1.0)
    }

    /// How many frames a copy is behind, or else which part of every move it
    /// waits. `place` tells its place in a wave, from 0 to 1.
    pub fn delay(&self, place: impl Fn(WaveOrder) -> f32, frame: f32, fps: f32) -> (f32, f32) {
        let lag = |w: &Wave| if w.order != WaveOrder::None && w.flows { place(w.order) * w.seconds * fps } else { 0.0 };
        let (was, will) = (lag(&self.wave_was), lag(&self.wave));
        // A copy can wait, but never go back.
        let behind = if will > was { will.min(was + (frame - self.wave_from).max(0.0)) } else { mix(was, will, self.wave_much) };
        (behind, if self.wave.order == WaveOrder::None || self.wave.flows { 0.0 } else { place(self.wave.order) * self.wave.spread })
    }
}

/// Between two places, turned and sized evenly.
pub fn between(a: Affine3A, b: Affine3A, t: f32) -> Affine3A {
    let ((ta, sa, ra), (tb, sb, rb)) = (taken_apart(a.matrix3), taken_apart(b.matrix3));
    Affine3A { matrix3: glam::Mat3A::from_quat(ta.slerp(tb, t)) * (ra * (1.0 - t) + rb * t) * mix(sa, sb, t), translation: a.translation.lerp(b.translation, t) }
}

impl Project {
    /// What every move does to an object.
    pub fn steps(&self, n: usize) -> impl Iterator<Item = &Transform> {
        (0..self.keyframes.items.len()).map(move |i| self.step_of(n, i))
    }

    /// Whether an object leaves something behind at any time, or something like this.
    pub fn trails(&self, n: usize, like: impl Fn(&Tail) -> bool) -> bool {
        std::iter::once(&self.shape_of(n).tail).chain(self.steps(n).filter_map(|s| s.tail.as_ref())).any(|t| t.style != TailStyle::None && like(t))
    }

    /// Whether anything is a mirror or glass at any time.
    pub fn shines(&self) -> bool {
        (0..=self.objects.len()).any(|n| self.shape_of(n).surface.look != Look::Plain || self.steps(n).any(|s| s.surface.is_some_and(|s| s.look != Look::Plain)))
    }

    /// Take away all that copies leave behind.
    pub fn drop_tails(&mut self) {
        self.shapes_mut().for_each(|s| s.tail = Tail::default());
        for k in &mut self.keyframes.items {
            std::iter::once(&mut k.config.transform).chain(&mut k.config.objects).for_each(|t| t.tail = None);
        }
    }

    /// What was said of an object before a move, or from the start.
    pub fn said_before<T>(&self, n: usize, index: usize, what: impl Fn(&Transform) -> Option<T>, start: impl Fn(&Shape) -> T) -> T {
        index.checked_sub(1).and_then(|i| self.last_said(n, i, what)).map_or_else(|| start(self.shape_of(n)), |s| s.1)
    }

    /// The last move up to one that says something about an object, and what.
    pub fn last_said<T>(&self, n: usize, index: usize, what: impl Fn(&Transform) -> Option<T>) -> Option<(usize, T)> {
        (0..=index).rev().find_map(|i| what(self.step_of(n, i)).map(|w| (i, w)))
    }

    /// Put an object on a path of its own from a move on.
    pub fn set_out(&mut self, n: usize, index: usize, route: Route) {
        self.shape_mut(n).paths.push(route);
        let k = self.shape_of(n).paths.len();
        self.step_mut(n, index).path = Some(k);
        self.tidy_paths(n);
    }

    /// The path an object sets out on in a move.
    pub fn set_out_on(&mut self, n: usize, index: usize) -> Option<&mut Route> {
        let k = self.step_of(n, index).path?.checked_sub(1)?;
        self.shape_mut(n).paths.get_mut(k)
    }

    /// The path an object sets out on in a move, to look at.
    pub fn set_out_for(&self, n: usize, index: usize) -> Option<&Route> {
        self.shape_of(n).route(self.step_of(n, index).path.filter(|k| *k > 0))
    }

    /// The path an object is on in a move, or at the start, and the move that led
    /// it there.
    pub fn path_in(&self, n: usize, index: Option<usize>) -> Option<(Option<usize>, &Route)> {
        match index.and_then(|i| self.last_said(n, i, |t| t.path)) {
            None => self.shape_of(n).route(Some(0)).map(|r| (None, r)),
            Some((i, _)) => self.set_out_for(n, i).map(|r| (Some(i), r)),
        }
    }

    /// Keep one path for every move that has one, in their order.
    pub(crate) fn tidy_paths(&mut self, n: usize) {
        if self.shape_of(n).paths.is_empty() && self.steps(n).all(|s| s.path.is_none_or(|k| k == 0)) {
            return;
        }
        let old = std::mem::take(&mut self.shape_mut(n).paths);
        let mut kept = vec![];
        for i in 0..self.keyframes.items.len() {
            let step = self.step_mut(n, i);
            if let Some(k) = step.path.filter(|k| *k > 0) {
                step.path = old.get(k - 1).map(|r| {
                    kept.push(r.clone());
                    kept.len()
                });
            }
        }
        self.shape_mut(n).paths = kept;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ifs::build;
    use crate::timeline::{pose_between, state_before};
    use glam::vec3;

    /// One copy and so many moves of 10 frames that do nothing yet.
    fn still(moves: usize) -> Project {
        let mut p = Project::default();
        p.transform = Transform { iterations: 1.0, ..Transform::default() };
        p.animation.fps = 10.0;
        p.keyframes.items = vec![Keyframe { duration: 1.0, easing: Easing::Linear, ..Keyframe::default() }; moves];
        p.sanitize();
        p
    }

    fn works(p: &Project, frame: f32) -> Works {
        pose_between(p, frame).transform.works(&p.shape)
    }

    fn place(p: &Project, frame: f32) -> Vec3 {
        build(p, &pose_between(p, frame), &[12]).list[0].rows.map(|r| r[3]).into()
    }

    fn straight(to: [f32; 3]) -> Route {
        Route { points: vec![[0.0; 3], to], ..Route::default() }
    }

    #[test]
    fn an_effect_holds_until_a_move_changes_it() {
        let mut p = still(4);
        let pull = Magnet { does: Force::Pull, strength: 0.6, reach: 2.0 };
        p.step_mut(0, 1).magnet = Some(pull);
        p.step_mut(0, 3).magnet = Some(Magnet::default());
        let at = |i| state_before(&p, i).transform.works(&p.shape).magnets[0].does;
        assert_eq!([0, 1, 2, 3, 4].map(at), [Force::None, Force::None, Force::Pull, Force::Pull, Force::None]);
        assert!(crate::magnet::is_magnet(&p, 0));
        assert_eq!(p.last_said(0, 2, |t| t.magnet), Some((1, pull)));
        // One force fades while the other grows.
        p.step_mut(0, 2).magnet = Some(Magnet { does: Force::Push, ..pull });
        let m = works(&p, 25.0).magnets;
        assert_eq!((m[0].does, m[1].does), (Force::Pull, Force::Push));
        assert!((m[0].strength - 0.3).abs() < 0.01 && (m[1].strength - 0.3).abs() < 0.01);
    }

    #[test]
    fn a_tail_begins_with_its_move_and_is_drawn_in() {
        let mut p = still(3);
        p.keyframes.items.iter_mut().for_each(|k| k.config.transform.turn_z = 90.0);
        p.transform = Transform { iterations: 3.0, add_x: 1.0, ..Transform::default() };
        p.step_mut(0, 1).tail = Some(Tail { style: TailStyle::Path, ..Tail::default() });
        p.step_mut(0, 2).tail = Some(Tail::default());
        let pieces = |frame: f32| build(&p, &pose_between(&p, frame), &[12]).groups.iter().filter(|g| g.tail).map(|g| g.end - g.start).sum::<usize>();
        assert_eq!(pieces(8.0), 0);
        let (early, late) = (pieces(12.0), pieces(19.0));
        assert!(0 < early && early < late, "{early} {late}");
        assert_eq!(works(&p, 15.0).since, 10.0);
        assert!(works(&p, 25.0).since > 12.0);
        assert_eq!(pieces(29.0), 0);
        assert!(p.needs_history());
    }

    #[test]
    fn a_new_path_begins_where_the_object_is() {
        let mut p = still(4);
        p.shape.path = straight([4.0, 0.0, 0.0]);
        p.step_mut(0, 0).travel = 1.0;
        // Its dots are far away, but it goes along from where it stands.
        p.set_out(0, 1, Route { points: vec![[9.0, 9.0, 0.0], [9.0, 12.0, 0.0]], ..Route::default() });
        p.step_mut(0, 1).travel = 1.0;
        p.step_mut(0, 2).path = Some(0);
        p.step_mut(0, 2).add_x = 1.0;
        p.sanitize();
        for (frame, want) in [(0.0, [0.0, 0.0, 0.0]), (10.0, [4.0, 0.0, 0.0]), (15.0, [4.0, 1.5, 0.0]), (20.0, [4.0, 3.0, 0.0]), (35.0, [4.0, 3.0, 0.0])] {
            let at = place(&p, frame);
            assert!(at.distance(want.into()) < 0.02, "{frame}: {at}");
        }
        let mut q = p.clone();
        q.hold(&pose_between(&p, 20.0));
        assert!(place(&q, 0.0).distance(vec3(4.0, 3.0, 0.0)) < 0.02);
    }

    #[test]
    fn copies_change_over_to_a_parade_and_back() {
        let mut p = still(3);
        p.transform = Transform { iterations: 4.0, add_z: 1.0, ..Transform::default() };
        p.set_out(0, 1, Route { by: PathWay::Parade, gap: 0.2, ..straight([10.0, 0.0, 0.0]) });
        p.step_mut(0, 1).travel = 0.9;
        p.step_mut(0, 2).path = Some(0);
        let all = |frame: f32| build(&p, &pose_between(&p, frame), &[12]).list.iter().map(|i| Vec3::from(i.rows.map(|r| r[3]))).collect::<Vec<_>>();
        let (start, middle, strung, end) = (all(9.9), all(15.0), all(19.99), all(30.0));
        assert_eq!(start, end);
        assert!(strung.iter().all(|v| v.z.abs() < 0.02) && strung[0].x > 8.9, "{strung:?}");
        // No leap where it begins.
        assert!(all(10.1).iter().zip(&start).all(|(a, b)| a.distance(*b) < 0.3));
        assert!(middle[3].z > 0.5 && middle[3].z < 2.5);
    }

    #[test]
    fn a_wave_switched_on_never_goes_back() {
        let mut p = still(3);
        p.transform = Transform { iterations: 5.0, add_x: 1.0, ..Transform::default() };
        p.keyframes.items.iter_mut().for_each(|k| k.config.transform.add_z = 1.0);
        p.step_mut(0, 1).wave = Some(Wave { order: WaveOrder::Outward, flows: true, seconds: 0.5, ..Wave::default() });
        p.step_mut(0, 2).wave = Some(Wave::default());
        let top = |f: usize| build(&p, &pose_between(&p, f as f32 * 0.5), &[12]).list[4].rows[2][3];
        let all: Vec<f32> = (0..60).map(top).collect();
        assert!(all.windows(2).all(|w| w[1] >= w[0] - 1e-3), "{all:?}");
        assert!(works(&p, 25.0).waves() && !works(&p, 5.0).waves());
        assert!((top(60) - 12.0).abs() < 0.02);
    }

    #[test]
    fn a_surface_changes_by_way_of_neither() {
        let mut p = still(3);
        p.shape.surface.look = Look::Mirror;
        p.step_mut(0, 1).surface = Some(Surface { look: Look::Glass, ..Surface::default() });
        let s = |f| works(&p, f).surface;
        assert_eq!([s(10.5).look, s(19.5).look], [Look::Mirror, Look::Glass]);
        assert_eq!(s(15.0).look, Look::Plain);
        assert!(s(14.9).clear < 0.03 && s(15.1).clear < 0.03 && s(19.9).clear > 0.8);
        assert!(p.shines());
    }

    #[test]
    fn every_move_keeps_a_path_of_its_own() {
        let mut p = still(3);
        p.set_out(0, 2, straight([1.0, 0.0, 0.0]));
        p.set_out(0, 0, straight([2.0, 0.0, 0.0]));
        assert_eq!((p.step_of(0, 0).path, p.step_of(0, 2).path), (Some(1), Some(2)));
        assert_eq!(p.shape.paths[0].points[1][0], 2.0);
        // A copied move may be changed alone, and nothing stays behind.
        let k = p.keyframes.items[0].clone();
        p.keyframes.items.insert(1, k);
        p.sanitize();
        p.set_out_on(0, 1).unwrap().points[1][0] = 7.0;
        assert_eq!(p.shape.paths.iter().map(|r| r.points[1][0]).collect::<Vec<_>>(), [2.0, 7.0, 1.0]);
        p.keyframes.items.truncate(1);
        p.sanitize();
        assert_eq!(p.shape.paths.len(), 1);
    }
}
