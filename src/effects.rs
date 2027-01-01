//! What an object does beside moving: its tail, wave, force, path and surface.
//!
//! Each has a setting from the start and may get another in any move, which
//! then holds until a later move changes it again.

use crate::ifs::taken_apart;
use crate::path::Track;
use crate::project::*;
use crate::timeline::{ease, segment_span};
use glam::{Affine3A, Quat, Vec3};
use serde::Serialize;
use std::borrow::Cow;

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
    /// Its copies are made as after so many moves,
    pub build: usize,
    /// before that as after so many, and how far they have changed over.
    pub build_was: usize,
    pub built: f32,
    /// The pattern that is on its way out.
    pub pattern_was: Option<Pattern>,
    /// The warp, as strong as it is now.
    pub bend: Bend,
}

/// One way in which the copies of an object are made. While that changes there
/// are two of them.
pub struct Build<'a> {
    pub shape: Cow<'a, Shape>,
    pub tr: Transform,
    /// After how many moves it began.
    pub stage: usize,
    /// How large its copies are.
    pub size: f32,
    /// Tells its copies from those of others: where the pattern goes on, where
    /// the symmetry repeats it, and everywhere.
    pub marks: [u64; 3],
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
    /// Whether a move makes the copies of an object in another way.
    pub fn rebuilds(&self) -> bool {
        self.pattern.is_some() || self.fractal.is_some() || self.symmetry.is_some()
    }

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

/// A warp on its way to another. One of another kind straightens out first.
fn bent(a: Bend, b: Bend, linear: f32, t: f32) -> Bend {
    match (a.warp, b.warp) {
        _ if linear >= 1.0 => b,
        (x, y) if (x, a.warp_each) == (y, b.warp_each) => Bend { strength: mix(a.strength, b.strength, t), warp_radius: mix(a.warp_radius, b.warp_radius, t), ..b },
        (Warp::None, _) => Bend { strength: b.strength * t, ..b },
        (_, Warp::None) => Bend { strength: a.strength * (1.0 - t), ..a },
        _ if linear < 0.5 => Bend { strength: a.strength * (1.0 - 2.0 * linear), ..a },
        _ => Bend { strength: b.strength * (2.0 * linear - 1.0), ..b },
    }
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

/// How far a move has come.
#[derive(Clone, Copy)]
pub(crate) struct Progress {
    pub index: usize,
    /// The frame it starts in.
    pub from: f32,
    /// Its part that is over, before easing.
    pub linear: f32,
    /// A copy in a wave may have to wait before the move begins for it.
    pub begun: bool,
    pub frame: f32,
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
            build: 0,
            build_was: 0,
            built: 1.0,
            pattern_was: None,
            bend: Bend::of(shape, 0.0),
        }
    }

    /// What is in force before any move.
    pub(crate) fn begin(p: &Project, n: usize) -> Self {
        let (shape, start) = (p.shape_of(n), p.start_of(n));
        if let Some(w) = start.now.filter(|w| w.fixed) {
            return w;
        }
        let mut w = Self::from_start(shape);
        if p.steps(n).any(|s| s.tail.is_some()) {
            // A loop that switches it did not always have it.
            w.since = 0.0;
        }
        w.bend.strength = start.warp;
        w
    }

    /// Add one more move that has come as far as `step.linear`. The object had
    /// travelled `far` before it.
    pub(crate) fn go(&mut self, p: &Project, n: usize, now: Progress, far: f32) {
        let w = self;
        if w.fixed {
            return;
        }
        let Progress { index: i, from, linear, begun, frame } = now;
        let (shape, step, key) = (p.shape_of(n), p.step_of(n, i), &p.keyframes.items[i]);
        let t = ease(linear, key.easing).clamp(0.0, 1.0);
        (w.left, w.wave_much, w.over, w.built) = (1.0, 1.0, 1.0, 1.0);
        let (linear_change, change) = if step.change == Change::Cut { let on = begun as u32 as f32; (on, on) } else { (linear, t) };
        if step.rebuilds() {
            (w.build_was, w.build, w.built) = (w.build, i + 1, change);
        }
        match step.bend {
            Some(new) => w.bend = bent(w.bend, Bend { strength: new.strength + step.warp, ..new }, linear_change, change),
            None => w.bend.strength += step.warp * t,
        }
        if w.magnets[1].does != Force::None {
            w.magnets = [w.magnets[1], Magnet::default()];
        }
        if let Some(new) = step.tail {
            w.change_tail(new, linear, t, from, segment_span(p, i) as f32, frame);
        }
        if let Some(new) = step.wave.filter(|new| *new != w.wave) {
            (w.wave_was, w.wave, w.wave_from, w.wave_much) = (w.wave, new, from, linear);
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
    }

    /// The same where the object has travelled so far in all.
    pub(crate) fn at(mut self, shape: &Shape, travel: f32) -> Self {
        if !self.fixed {
            self.ride(shape, travel);
        }
        self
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

    /// The shape of an object with its rule, fractal and symmetry as they are
    /// after so many moves.
    pub fn shape_after(&self, n: usize, moves: usize) -> Cow<'_, Shape> {
        let base = self.shape_of(n);
        let mut shape = Cow::Borrowed(base);
        for s in self.steps(n).take(moves).filter(|s| s.rebuilds()) {
            let shape = shape.to_mut();
            if let Some(p) = &s.pattern {
                shape.rule = p.rule;
            }
            if let Some(y) = s.symmetry {
                (shape.fold_mode, shape.fold_count) = (y.fold_mode, y.fold_count);
            }
            if let Some(k) = s.fractal {
                k.checked_sub(1).and_then(|k| base.fractals.get(k)).cloned().unwrap_or_else(|| Fractal::of(base)).onto(shape);
            }
        }
        shape
    }

    /// After which moves the copies of an object are made in another way, with 0
    /// for the start.
    pub fn stages(&self, n: usize) -> Vec<usize> {
        std::iter::once(0).chain(self.steps(n).enumerate().filter(|(_, s)| s.rebuilds()).map(|(i, _)| i + 1)).collect()
    }

    /// How the copies of an object are made in this state, the newest way last.
    pub fn builds(&self, n: usize, tr: &Transform) -> Vec<Build<'_>> {
        let w = tr.works(self.shape_of(n));
        let build = |stage: usize, size: f32| {
            let mut shape = self.shape_after(n, stage);
            if w.bend != Bend::of(&shape, w.bend.strength) {
                w.bend.onto(shape.to_mut());
            }
            let old = w.pattern_was.filter(|_| stage != w.build);
            let last = |what: fn(&Transform) -> bool, salt: usize| self.steps(n).take(stage).enumerate().filter(|(_, s)| what(s)).last().map_or(0, |(i, _)| crate::ifs::number(i as u64 + 1, salt));
            let marks = [last(|s| s.pattern.is_some(), 11), last(|s| s.symmetry.is_some(), 12), last(|s| s.fractal.is_some(), 13)];
            Build { shape, tr: old.map_or(*tr, |p| p.onto(tr)), stage, size, marks }
        };
        // Each goes slowly while the other is small.
        let t = w.built;
        [(w.build_was, 1.0 - t * t), (w.build, 1.0 - (1.0 - t) * (1.0 - t))].into_iter().filter(|(_, size)| *size > crate::ifs::Part::SPECK).map(|(stage, size)| build(stage, size)).collect()
    }

    /// An object as it is made in this state, to keep it so. Of two ways the one
    /// that shows more.
    pub(crate) fn as_built(&self, n: usize, tr: &Transform) -> (Shape, Transform) {
        let w = tr.works(self.shape_of(n));
        let all = self.builds(n, tr);
        let Build { shape, tr, .. } = all.into_iter().reduce(|a, b| if a.size > b.size { a } else { b }).expect("there is always one");
        let now = Works { fixed: true, tail: Tail::default(), build: 0, build_was: 0, built: 1.0, pattern_was: None, ..w };
        (shape.into_owned(), Transform { now: Some(now), ..tr })
    }

    /// The fractal of an object from a move on.
    pub fn set_fractal(&mut self, n: usize, index: usize, fractal: Fractal) {
        self.shape_mut(n).fractals.push(fractal);
        self.step_mut(n, index).fractal = Some(self.shape_of(n).fractals.len());
        self.tidy_fractals(n);
    }

    /// The same as [`Self::tidy_paths`] for fractals.
    pub(crate) fn tidy_fractals(&mut self, n: usize) {
        if self.shape_of(n).fractals.is_empty() && self.steps(n).all(|s| s.fractal.is_none_or(|k| k == 0)) {
            return;
        }
        let old = std::mem::take(&mut self.shape_mut(n).fractals);
        let mut kept = vec![];
        for i in 0..self.keyframes.items.len() {
            let step = self.step_mut(n, i);
            if let Some(k) = step.fractal.filter(|k| *k > 0) {
                step.fractal = old.get(k - 1).map(|f| {
                    kept.push(f.clone());
                    kept.len()
                });
            }
        }
        self.shape_mut(n).fractals = kept;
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

    fn sizes(p: &Project, frame: f32) -> Vec<f32> {
        let b = build(p, &pose_between(p, frame), &vec![12; p.objects.len() + 1]);
        b.list.iter().map(|i| glam::Vec3::from_slice(&i.rows[0][..3]).length()).collect()
    }

    #[test]
    fn a_new_pattern_grows_while_the_old_one_goes() {
        let mut p = still(3);
        p.transform = Transform { iterations: 4.0, add_x: 2.0, ..Transform::default() };
        let ring = Pattern { rotate_z: 60.0, add_y: 3.0, iterations: 6.0, ..Pattern::default() };
        p.keyframes.items[1].config.transform.pattern = Some(ring);
        p.sanitize();
        let whole = sizes(&p, 0.0)[0];
        let all = |f: f32| (sizes(&p, f).len(), sizes(&p, f).iter().all(|s| (s - whole).abs() < whole * 1e-3));
        assert_eq!((all(5.0), all(10.0)), ((4, true), (4, true)));
        // Only the first copy stays in its place.
        let half = sizes(&p, 15.0);
        assert_eq!((half.len(), half.iter().filter(|s| (*s - whole).abs() < whole * 1e-3).count()), (9, 1), "{half:?}");
        assert!(half.iter().all(|s| *s > whole * 0.5 && *s <= whole * 1.001));
        assert_eq!((all(20.0), all(29.0)), ((6, true), (6, true)));
        // Nothing jumps on the way.
        let sum = |f: f32| sizes(&p, f).iter().sum::<f32>();
        assert!((10..20).all(|f| (sum(f as f32 + 1.0) - sum(f as f32)).abs() < whole * 1.5));
        // At once is at once, from its first picture, and later moves start from the new one.
        p.keyframes.items[1].config.transform.change = Change::Cut;
        p.keyframes.items[2].config.transform.iterations = 2.0;
        assert_eq!((sizes(&p, 9.9).len(), sizes(&p, 10.0).len(), sizes(&p, 29.0).len()), (4, 6, 8));
        // Even where a move has a single picture, and next to another cut.
        p.keyframes.items[1].duration = 0.1;
        let third = Transform { pattern: Some(Pattern { iterations: 8.0, add_x: 1.0, ..Pattern::default() }), change: Change::Cut, ..Transform::default() };
        p.keyframes.items[2].config.transform = third;
        assert_eq!([9.0, 10.0, 11.0, 12.0].map(|f| sizes(&p, f).len()), [4, 6, 8, 8]);
        p.keyframes.items[0].config.transform = Transform { pattern: Some(ring), ..third };
        assert_eq!((sizes(&p, 0.0).len(), state_before(&p, 0).transform.iterations), (6, 4.0));
        p.animation.seamless_loop = true;
        assert_eq!((sizes(&p, 0.0).len(), sizes(&p, 20.0).len()), (6, 8));
        // In a wave each copy changes when its time has come.
        p.shape.wave = Wave { order: WaveOrder::Outward, ..Wave::default() };
        p.keyframes.items = vec![Keyframe { duration: 1.0, ..Keyframe::default() }; 2];
        p.keyframes.items[1].config.transform = Transform { pattern: Some(Pattern { add_z: 2.0, iterations: 4.0, ..Pattern::default() }), change: Change::Cut, ..Transform::default() };
        p.sanitize();
        let risen = |f: f32| build(&p, &pose_between(&p, f), &[12]).list.iter().filter(|i| i.rows[2][3] > 1.0).count();
        assert_eq!((risen(10.0), risen(19.9)), (0, 3));
        assert!((1..3).contains(&risen(13.0)), "{}", risen(13.0));
    }

    #[test]
    fn fractals_and_symmetry_change_in_any_order() {
        let mut p = still(4);
        p.add_object(Object { parent: Some(0), ..Object::default() });
        p.objects[0].transform.iterations = 1.0;
        let sponge = Fractal { structure: StructureKind::Menger, structure_depth: 1, ..Fractal::default() };
        p.set_fractal(0, 0, sponge.clone());
        p.step_mut(0, 1).symmetry = Some(Symmetry { fold_mode: FoldMode::PolyFold, fold_count: 3 });
        p.step_mut(0, 2).fractal = Some(0);
        p.step_mut(0, 3).symmetry = Some(Symmetry { fold_mode: FoldMode::None, fold_count: 3 });
        p.sanitize();
        let count = |f: f32| sizes(&p, f).len();
        let (one, many) = (count(0.0), count(10.0));
        // One on every side of each cube.
        assert_eq!((one, many), (7, 140));
        assert_eq!((count(20.0), count(30.0), count(39.0)), (420, 21, 7));
        // What grows on it is on both.
        assert!(count(5.0) > many && count(5.0) <= many + one);
        // Saved and loaded it is the same, and unused ones are let go.
        let again = Project::from_json(&p.to_json()).unwrap();
        assert_eq!((again.shape_after(0, 1).structure, &again.shape.fractals), (StructureKind::Menger, &vec![sponge]));
        p.step_mut(0, 0).fractal = None;
        p.sanitize();
        assert!(p.shape.fractals.is_empty());
        // Held still, it stays as it is at that moment.
        let mut held = again.clone();
        held.hold(&pose_between(&again, 10.0));
        assert_eq!(sizes(&held, 0.0).len(), many);
    }

    #[test]
    fn a_wave_changes_copies_one_after_another() {
        let mut p = still(2);
        p.transform = Transform { iterations: 8.0, add_x: 2.0, ..Transform::default() };
        p.shape.wave = Wave { order: WaveOrder::Outward, ..Wave::default() };
        p.add_object(Object { parent: Some(0), ..Object::default() });
        p.objects[0].transform.iterations = 1.0;
        p.keyframes.items[1].config.transform.pattern = Some(Pattern { add_z: 2.0, iterations: 12.0, ..Pattern::default() });
        p.sanitize();
        for f in 0..=19 {
            let b = build(&p, &pose_between(&p, f as f32), &[12, 12]);
            assert!(!b.limited && b.list.len() >= 8 * 7, "{f}: {}", b.list.len());
        }
        assert_eq!((sizes(&p, 10.0).len(), sizes(&p, 19.0).len()), (8 * 7, 12 * 7));
    }

    #[test]
    fn a_warp_straightens_out_before_another() {
        let mut p = still(3);
        p.shape.warp = Warp::Twist;
        p.transform.warp = 2.0;
        p.keyframes.items[1].config.transform.bend = Some(Bend { warp: Warp::Flow, strength: 1.0, ..Bend::of(&p.shape, 1.0) });
        p.keyframes.items[2].config.transform.warp = 0.5;
        p.sanitize();
        let at = |f: f32| {
            let t = pose_between(&p, f).transform;
            let b = t.works(&p.shape).bend;
            assert_eq!(t.warp, b.strength);
            (b.warp, b.strength)
        };
        assert_eq!((at(10.0), at(12.5), at(17.5), at(20.0)), ((Warp::Twist, 2.0), (Warp::Twist, 1.0), (Warp::Flow, 0.5), (Warp::Flow, 1.0)));
        assert_eq!(at(29.0), (Warp::Flow, 1.5));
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
