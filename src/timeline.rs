//! Keyframe evaluation: which transform and camera apply at a given frame.

use crate::effects::{Progress, Works};
use crate::project::{Beat, Pattern, Camera, Easing, KeyframeConfig, MAX_ITERATIONS, Passage, Project, Side, Transform};

/// Fully resolved animated state for one frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Pose {
    pub transform: Transform,
    /// The same for each entry of [`Project::objects`].
    pub objects: Vec<Transform>,
    pub camera: Camera,
    /// Glow the music adds.
    pub flash: f32,
    /// Position in the whole animation, 0..=1.
    pub progress: f32,
    /// The moment in frames, for whatever depends on what came before.
    pub frame: f32,
}

pub fn ease(t: f32, easing: Easing) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t >= 1.0 {
        // At its end every move has arrived, also one that holds until then.
        return 1.0;
    }
    match easing {
        Easing::Linear => t,
        Easing::In => t * t,
        Easing::Out => 1.0 - (1.0 - t) * (1.0 - t),
        Easing::InOut => {
            if t < 0.5 {
                2.0 * t * t
            } else {
                1.0 - (2.0 - 2.0 * t).powi(2) / 2.0
            }
        }
        Easing::Sine => t * t * t * (t * (t * 6.0 - 15.0) + 10.0),
        Easing::Back => {
            let u = t - 1.0;
            1.0 + 2.70158 * u * u * u + 1.70158 * u * u
        }
        Easing::Elastic => {
            if t == 0.0 {
                t
            } else {
                2f32.powf(-10.0 * t) * ((t * 10.0 - 0.75) * std::f32::consts::TAU / 3.0).sin() + 1.0
            }
        }
        Easing::Bounce => {
            let (n, d) = (7.5625, 2.75);
            if t < 1.0 / d {
                n * t * t
            } else if t < 2.0 / d {
                n * (t - 1.5 / d).powi(2) + 0.75
            } else if t < 2.5 / d {
                n * (t - 2.25 / d).powi(2) + 0.9375
            } else {
                n * (t - 2.625 / d).powi(2) + 0.984375
            }
        }
        Easing::Hold => 0.0,
    }
}

pub fn segment_frames(p: &Project, index: usize) -> u32 {
    ((p.keyframes.items[index].duration * p.animation.fps).round() as u32).max(1)
}

pub fn segment_start(p: &Project, index: usize) -> u32 {
    // Nobody lives to see the end of what this cuts off.
    (0..index).fold(0, |all, i| all.saturating_add(segment_frames(p, i)))
}

pub fn total_frames(p: &Project) -> u32 {
    segment_start(p, p.keyframes.items.len()).max(1)
}

/// Segment containing `frame` (the last one past the end).
pub fn segment_at(p: &Project, frame: u32) -> usize {
    let mut start = 0;
    for i in 0..p.keyframes.items.len() {
        start = segment_frames(p, i).saturating_add(start);
        if frame < start {
            return i;
        }
    }
    p.keyframes.items.len() - 1
}

/// The state between two moves, which the next one starts from. Going through
/// the moves one by one keeps long animations quick.
#[derive(Clone)]
struct Between {
    /// How many moves are over.
    index: usize,
    from: u32,
    /// Frames of the whole animation.
    total: u32,
    pose: Pose,
    /// What every object does, without the way it has gone on its last path.
    works: Vec<Works>,
    /// Objects whose warp changes by a move.
    bent: std::sync::Arc<[bool]>,
}

impl Between {
    fn start(p: &Project) -> Self {
        let pose = Pose { transform: p.transform, objects: p.objects.iter().map(|o| o.transform).collect(), camera: p.camera, flash: 0.0, progress: 0.0, frame: 0.0 };
        let all = 0..=p.objects.len();
        Self { index: 0, from: 0, total: total_frames(p), pose, works: all.clone().map(|n| Works::begin(p, n)).collect(), bent: all.map(|n| p.steps(n).any(|s| s.bend.is_some())).collect() }
    }

    fn after(p: &Project, moves: usize) -> Self {
        let mut now = Self::start(p);
        (0..moves).for_each(|_| now.next(p));
        now
    }

    fn next(&mut self, p: &Project) {
        let now = self.done();
        for (n, w) in self.works.iter_mut().enumerate() {
            w.go(p, n, now, self.pose.of(n).travel);
        }
        self.pose = self.pose.then(&p.keyframes.items[self.index].config);
        self.from = self.from.saturating_add(segment_frames(p, self.index));
        self.index += 1;
        self.pose.frame = self.from as f32;
    }

    /// The next move when it is over.
    fn done(&self) -> Progress {
        Progress { index: self.index, from: self.from as f32, linear: 1.0, begun: true, frame: self.from as f32 }
    }

    /// Add to a pose what every object does, also in the next move as far as
    /// that has come.
    fn tell(&self, p: &Project, mut pose: Pose, next: Option<Progress>) -> Pose {
        for (n, works) in self.works.iter().enumerate() {
            let mut works = *works;
            if let Some(next) = next {
                works.go(p, n, next, self.pose.of(n).travel);
            }
            let t = pose.of_mut(n);
            works = works.at(p.shape_of(n), t.travel);
            if self.bent[n] {
                t.warp = works.bend.strength;
            }
            t.now = Some(works);
        }
        pose
    }

    fn state(&self, p: &Project) -> Pose {
        self.tell(p, self.pose.clone(), None)
    }
}

/// The states between all moves, for whoever looks at many moments.
pub struct Film<'a> {
    p: &'a Project,
    all: Vec<Between>,
}

impl<'a> Film<'a> {
    pub fn of(p: &'a Project) -> Self {
        let mut now = Between::start(p);
        let all = (0..p.keyframes.items.len())
            .map(|_| {
                let here = now.clone();
                now.next(p);
                here
            })
            .collect();
        Self { p, all }
    }

    /// The same as [`segment_at`].
    fn during(&self, frame: f32) -> &Between {
        let frame = frame.max(0.0) as u32;
        &self.all[self.all.partition_point(|b| b.from <= frame).max(1) - 1]
    }

    /// The same as [`pose_between`].
    pub fn pose(&self, frame: f32) -> Pose {
        let from = self.during(frame);
        pose_in(self.p, from, progress_from(self.p, from.index, from.from, frame), true, frame, frame)
    }

    /// The same as [`pose_at`].
    pub fn pose_at(&self, frame: u32) -> Pose {
        self.pose(frame.min(self.all[0].total - 1) as f32)
    }
}

/// State at the start of segment `index`, i.e. the base with all earlier steps applied.
pub fn state_before(p: &Project, index: usize) -> Pose {
    Between::after(p, index).state(p)
}

/// The state a move leads to, before anything leaves, or that at the start.
pub fn arrived(p: &Project, index: Option<usize>) -> Pose {
    let Some(i) = index else { return state_before(p, 0) };
    let from = Between::after(p, i);
    let mut step = p.keyframes.items[i].config.clone();
    std::iter::once(&mut step.transform).chain(&mut step.objects).for_each(|t| t.leaves = None);
    from.tell(p, Pose { frame: segment_start(p, i + 1) as f32, ..from.pose.then(&step) }, Some(from.done()))
}

/// Let an object come and go in a move: `linear` is how far that has come, `from`
/// how the object was before and `eyes` the cameras at its start and end.
fn pass(t: &mut Transform, from: &Transform, step: &Transform, linear: f32, easing: Easing, eyes: [&Camera; 2], aspect: f32) {
    let takes = |p: Option<Passage>| p.filter(|p| !p.is_cut()).map_or(0.0, |p| p.part);
    if step.hidden {
        t.absent = 1.0;
        return;
    }
    let (enters, leaves) = step.passages(from.absent);
    let (first, last) = (takes(enters), takes(leaves));
    // Who comes and goes in one move may need more time than there is.
    let crowd = (first + last).max(1.0);
    let (first, last) = (first / crowd, last / crowd);
    t.absent = if enters.is_some() { 0.0 } else { from.absent };
    let eased = |p: &Passage, x: f32| match p.easing.unwrap_or(easing) {
        // Waiting for the next move would mean never to come.
        Easing::Hold => ease(x, Easing::Sine),
        e => ease(x, e),
    };
    if let Some(p) = enters.filter(|p| !p.is_cut()) {
        missing(t, &p, 1.0 - eased(&p, linear / first), -1.0, eyes[0], aspect);
    }
    // Who is just hidden is there to the last picture of the move.
    if let Some(p) = leaves.filter(|p| !p.is_cut()) {
        let gone = (linear - (1.0 - last)) / last;
        if gone > 0.0 {
            missing(t, &p, eased(&p, gone), 1.0, eyes[1], aspect);
        }
    }
}

/// Take away part of an object in the way of its passage.
fn missing(t: &mut Transform, p: &Passage, much: f32, way: f32, eye: &Camera, aspect: f32) {
    let part = much.clamp(0.0, 1.0);
    let more = |was: f32, by: f32| 1.0 - (1.0 - was) * (1.0 - by);
    t.passing.away = t.passing.away.max(part);
    if p.grow {
        t.absent = more(t.absent, much);
    }
    if p.fade {
        t.passing.fade = more(t.passing.fade, part);
    }
    if p.each {
        t.passing.fewer = more(t.passing.fewer, part);
    }
    t.turn_z += way * p.turn * much;
    if p.fly != Side::None {
        let v = crate::render::CameraFrame::new(eye);
        let high = eye.distance * v.tan_half * 2.2 * p.far;
        // Up is up, unless one looks from there.
        let up = if eye.elevation.to_radians().sin().abs() < 0.85 { glam::Vec3::Z } else { v.up };
        let to = match p.fly {
            Side::None => glam::Vec3::ZERO,
            Side::Left => -v.right * high * aspect.max(0.5),
            Side::Right => v.right * high * aspect.max(0.5),
            Side::Above => up * high,
            Side::Below => -up * high,
            Side::Front => -v.forward * eye.distance * 1.3 * p.far,
            Side::Behind => v.forward * eye.distance * 8.0 * p.far,
        };
        t.passing.off = (glam::Vec3::from(t.passing.off) + to * much).to_array();
    }
    if let Some(dust) = p.dust {
        if part > t.scatter {
            (t.scatter, t.flies, t.flew) = (part, Some(dust), None);
        }
        // All dust at last, which must not vanish with a jerk.
        if !p.grow && !p.fade {
            let x = ((part - 0.6) / 0.4).clamp(0.0, 1.0);
            t.passing.fade = more(t.passing.fade, x * x * (3.0 - 2.0 * x));
        }
    }
    if t.passing.fade > 0.998 {
        t.absent = 1.0;
    }
}

/// The state at the start of every move and at the end of the last one.
pub fn states(p: &Project) -> impl Iterator<Item = Pose> + '_ {
    let mut now = Between::start(p);
    std::iter::once(now.state(p)).chain(std::iter::from_fn(move || {
        (now.index < p.keyframes.items.len()).then(|| {
            now.next(p);
            now.state(p)
        })
    }))
}

impl Pose {
    fn then(&self, step: &KeyframeConfig) -> Pose {
        let still = Transform::default();
        Pose {
            transform: self.transform.then(&step.transform),
            objects: self.objects.iter().enumerate().map(|(i, t)| t.then(step.objects.get(i).unwrap_or(&still))).collect(),
            camera: self.camera.then(&step.camera_motion),
            flash: self.flash,
            progress: self.progress,
            frame: self.frame,
        }
    }

    /// The step of one object, where 0 is the main form.
    pub fn of(&self, object: usize) -> &Transform {
        if object == 0 { &self.transform } else { &self.objects[object - 1] }
    }

    pub fn of_mut(&mut self, object: usize) -> &mut Transform {
        if object == 0 { &mut self.transform } else { &mut self.objects[object - 1] }
    }
}

pub fn pose_at(p: &Project, frame: u32) -> Pose {
    pose_between(p, frame.min(total_frames(p) - 1) as f32)
}

/// How many frames a move takes to arrive.
///
/// Only the final segment lands exactly on its end state: every other end
/// state is the next segment's first frame, and repeating it would stutter.
pub fn segment_span(p: &Project, index: usize) -> u32 {
    let last = index + 1 == p.keyframes.items.len();
    segment_frames(p, index) - (last && !p.animation.seamless_loop) as u32
}

/// How far a move has come at a moment, before easing.
pub fn progress_of(p: &Project, index: usize, frame: f32) -> f32 {
    progress_from(p, index, segment_start(p, index), frame)
}

fn progress_from(p: &Project, index: usize, from: u32, frame: f32) -> f32 {
    let (local, span) = (frame - from as f32, segment_span(p, index) as f32);
    if span == 0.0 { (local >= 0.0) as u32 as f32 } else { (local / span).clamp(0.0, 1.0) }
}

/// The time of one copy in a wave, which starts its moves later than others.
#[derive(Clone, Copy, Default)]
pub struct Clock {
    /// Part of every move that passes before this copy starts. It then hurries
    /// to arrive with the others.
    pub wait: f32,
    /// Frames it is behind all the time instead.
    pub behind: f32,
    /// Frames after which it hears the music.
    pub echo: f32,
}

impl Clock {
    /// When a move begins for this copy, and how long it takes, in frames.
    pub fn window(&self, p: &Project, index: usize) -> (f32, f32) {
        self.window_from(p, index, segment_start(p, index))
    }

    fn window_from(&self, p: &Project, index: usize, from: u32) -> (f32, f32) {
        let span = segment_span(p, index) as f32;
        (from as f32 + span * self.wait + self.behind, span * (1.0 - self.wait))
    }

    /// How far a move has come for this copy, before easing.
    pub fn progress(&self, p: &Project, index: usize, frame: f32) -> f32 {
        self.part(self.window(p, index), frame)
    }

    fn part(&self, (from, long): (f32, f32), frame: f32) -> f32 {
        if long <= 0.0 { (frame >= from) as u32 as f32 } else { ((frame - from) / long).clamp(0.0, 1.0) }
    }

    /// The state this copy is in at a moment.
    pub fn pose(&self, film: &Film, frame: f32) -> Pose {
        let p = film.p;
        if self.behind == 0.0 {
            let from = film.during(frame);
            let window = self.window_from(p, from.index, from.from);
            return pose_in(p, from, self.part(window, frame), frame >= window.0, frame, frame - self.echo);
        }
        let then = frame - self.behind;
        // A loop has been going on forever.
        let then = if p.animation.seamless_loop { then.rem_euclid(total_frames(p) as f32) } else { then.max(0.0) };
        let from = film.during(then);
        Pose { frame, ..pose_in(p, from, progress_from(p, from.index, from.from, then), true, then, then - self.echo) }
    }
}

/// The state at any moment, also between two frames. For many moments use a [`Film`].
pub fn pose_between(p: &Project, frame: f32) -> Pose {
    let from = Between::after(p, segment_at(p, frame.max(0.0) as u32));
    pose_in(p, &from, progress_from(p, from.index, from.from, frame), true, frame, frame)
}

/// Add what the music does at a frame.
fn dance(p: &Project, pose: &mut Pose, frame: f32) {
    if !p.dances() {
        return;
    }
    let Some(song) = crate::music::of(&p.view.audio_file) else { return };
    let now = crate::music::Moment { second: crate::music::second(&p.animation, p.music.start, frame), song: &song };
    pose.flash = now.of(&p.music.glow);
    pose.camera.distance = (pose.camera.distance * (1.0 - 0.4 * now.of(&p.music.zoom))).max(pose.camera.distance * 0.1);
    for n in 0..=p.objects.len() {
        let shape = p.shape_of(n);
        let d = &shape.dance;
        if !d.is_on() {
            continue;
        }
        let t = pose.of_mut(n);
        let build = t.now.map_or(0, |w| w.build);
        // While one pattern gives way to another, both dance.
        let mut old = t.now.and_then(|w| w.pattern_was).map(|p| p.onto(t));
        t.beat = Beat { size: now.of(&d.size).max(-0.99), pulse: now.of(&d.pulse).max(-0.99), jump: now.of(&d.jump) };
        if d.grow.amount != 0.0 {
            // What is there without music, and the rest by how loud it is.
            let part = d.grow.amount.clamp(0.0, 1.0);
            for t in std::iter::once(&mut *t).chain(&mut old) {
                t.iterations = (t.iterations * (1.0 - part + now.of(&d.grow))).clamp(1.0, MAX_ITERATIONS as f32);
            }
        }
        let open = (1.0 + now.of(&d.open)).max(0.0);
        [&mut t.add_x, &mut t.add_y, &mut t.add_z, &mut t.spread].into_iter().for_each(|v| *v *= open);
        let curl = 20.0 * now.of(&d.curl);
        t.rotate_z += curl;
        if let (Some(mut o), Some(w)) = (old, &mut t.now) {
            [&mut o.add_x, &mut o.add_y, &mut o.add_z].into_iter().for_each(|v| *v *= open);
            o.rotate_z += curl;
            w.pattern_was = w.pattern_was.map(|p| Pattern::of(&o, p.rule));
        }
        if !crate::equations::is_equation(p.shape_after(n, build).structure) {
            t.twist += curl;
        }
        if d.spin.amount != 0.0 {
            t.turn_z += 360.0 * d.spin.amount * (song.sum(d.spin.to, now.second) - song.sum(d.spin.to, p.music.start));
        }
        t.hue += 180.0 * now.of(&d.hue);
        t.scatter = (t.scatter + now.of(&d.scatter)).clamp(0.0, 1.0);
    }
}

/// The state when the move after `between` has come so far, before easing. It may
/// not have `begun` yet for a copy that waits. The music is that of the frame
/// `heard`.
fn pose_in(p: &Project, between: &Between, linear: f32, begun: bool, frame: f32, heard: f32) -> Pose {
    let (index, from) = (between.index, &between.pose);
    let key = &p.keyframes.items[index];
    let to = from.then(&key.config);
    let t = ease(linear, key.easing);

    let blend = |a: &Transform, b: &Transform| {
        let mut transform = a.lerp(b, t);
        transform.iterations = transform.iterations.clamp(1.0, crate::project::MAX_ITERATIONS as f32);
        if !p.animation.smooth_iterations {
            transform.iterations = transform.iterations.round();
        }
        transform
    };
    // A pattern of this move is there from its beginning.
    let set = |n: usize, a: &Transform| p.step_of(n, index).pattern.map_or(*a, |q| q.onto(a));
    let total = between.total;
    let denom = if p.animation.seamless_loop { total } else { (total - 1).max(1) };
    let mut pose = Pose {
        transform: blend(&set(0, &from.transform), &to.transform),
        objects: from.objects.iter().zip(&to.objects).enumerate().map(|(i, (a, b))| blend(&set(i + 1, a), b)).collect(),
        camera: from.camera.lerp(&to.camera, t),
        flash: 0.0,
        progress: (frame / denom as f32).min(1.0),
        frame,
    };
    for n in 0..=p.objects.len() {
        let step = p.step_of(n, index);
        if step.hidden || step.passages(from.of(n).absent) != (None, None) {
            let aspect = p.view.render_width / p.view.render_height.max(1.0);
            pass(pose.of_mut(n), from.of(n), step, linear, key.easing, [&from.camera, &to.camera], aspect);
        }
    }
    let mut pose = between.tell(p, pose, Some(Progress { index, from: between.from as f32, linear, begun, frame }));
    for n in (0..=p.objects.len()).filter(|n| p.step_of(*n, index).pattern.is_some()) {
        // The old one goes on with what the move does until it is gone.
        let (a, rule) = (from.of(n), p.shape_after(n, index).rule);
        let old = blend(a, &a.then(&Transform { pattern: None, ..*p.step_of(n, index) }));
        if let Some(w) = &mut pose.of_mut(n).now {
            w.pattern_was = Some(Pattern::of(&old, rule));
        }
    }
    dance(p, &mut pose, heard);
    pose
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{Keyframe, Passing, Scatter, ScatterWay};

    #[test]
    fn objects_come_and_go_in_their_own_way_and_time() {
        let mut p = Project::default();
        p.animation.fps = 10.0;
        p.keyframes.items = vec![Keyframe { duration: 4.0, easing: Easing::Linear, ..Keyframe::default() }; 2];
        // The last move ends with the last picture, one before the first again.
        let at = |p: &Project, s: f32| {
            let from = 4.0 * (p.keyframes.items.len() - 1) as f32;
            *pose_between(p, if s < from { s * 10.0 } else { from * 10.0 + (s - from) / 4.0 * 39.0 }).of(0)
        };
        // Fading takes the first quarter, and only once.
        p.set_entry(0, 0, Passage { fade: true, turn: 180.0, part: 0.25, ..Passage::CUT });
        assert_eq!((at(&p, 0.0).absent, at(&p, 1.01).passing, at(&p, 3.0).passing), (1.0, Passing::default(), Passing::default()));
        let half = at(&p, 0.5);
        assert!((half.passing.fade - 0.5).abs() < 1e-4 && (half.turn_z + 90.0).abs() < 1e-2 && at(&p, 1.0).turn_z.abs() < 1e-3, "{half:?}");
        // Going takes the last half of the next move, with a pace of its own.
        p.set_exit(0, 1, Some(Passage { grow: true, fly: Side::Right, part: 0.5, easing: Some(Easing::In), ..Passage::CUT }));
        assert_eq!((at(&p, 5.99).absent, at(&p, 5.99).passing.off), (0.0, [0.0; 3]));
        let (near, far) = (at(&p, 7.0), at(&p, 7.99));
        let long = |t: &Transform| glam::Vec3::from(t.passing.off).length();
        assert!(near.absent > 0.0 && near.absent < 0.4 && long(&near) < long(&far) * 0.4 && far.absent > 0.98, "{near:?} {far:?}");
        // To the right is to the right of the camera, and out of the picture.
        let view = crate::render::CameraFrame::new(&p.camera);
        assert!(view.right.dot(glam::Vec3::from(far.passing.off)) > p.camera.distance * view.tan_half * 1.5);
        // Both in one move share it if they ask for more than there is.
        p.keyframes.items.pop();
        p.set_entry(0, 0, Passage { fade: true, ..Passage::CUT });
        p.set_exit(0, 0, Some(Passage { each: true, ..Passage::CUT }));
        assert!((at(&p, 1.0).passing.fade - 0.5).abs() < 1e-4 && at(&p, 2.0).passing.away < 1e-4 && (at(&p, 3.0).passing.fewer - 0.5).abs() < 1e-4);
        // Dust flies its own way and does not vanish with a jerk.
        let dust = Scatter { way: ScatterWay::Fall, ..Scatter::default() };
        p.set_exit(0, 0, Some(Passage { dust: Some(dust), ..Passage::CUT }));
        let t = at(&p, 3.9);
        assert!(p.scatters(0) && t.scatter > 0.9 && t.flies == Some(dust) && t.passing.fade > 0.8, "{t:?}");
        // All of it is kept in the file.
        let again = Project::from_json(&p.to_json()).unwrap();
        assert_eq!(again.step_of(0, 0), p.step_of(0, 0));
    }

    fn two_segments() -> Project {
        let mut p = Project::default();
        p.animation.fps = 10.0;
        let mut a = Keyframe::default();
        a.config.transform.rotate_z = 90.0;
        a.config.transform.scale_x = 0.5;
        a.config.camera_motion.yaw_turns = 1.0;
        let mut b = Keyframe { duration: 2.0, ..Keyframe::default() };
        b.config.transform.rotate_z = 10.0;
        p.keyframes.items = vec![a, b];
        p
    }

    #[test]
    fn segments_accumulate() {
        let p = two_segments();
        assert_eq!(total_frames(&p), 30);
        assert_eq!((segment_at(&p, 9), segment_at(&p, 10), segment_at(&p, 999)), (0, 1, 1));
        let first = pose_at(&p, 0);
        assert_eq!(Transform { now: None, ..first.transform }, p.transform);
        let boundary = pose_at(&p, 10);
        assert!((boundary.transform.rotate_z - 91.0).abs() < 1e-4);
        assert!((boundary.transform.scale_x - 0.45).abs() < 1e-5);
        assert!((boundary.camera.azimuth - 395.0).abs() < 1e-3);
        let end = pose_at(&p, 29);
        assert!((end.transform.rotate_z - 101.0).abs() < 1e-4);
        assert_eq!(end.progress, 1.0);
    }

    #[test]
    fn states_in_a_row_are_the_same_as_one_by_one() {
        let p = two_segments();
        assert_eq!(states(&p).collect::<Vec<_>>(), (0..=2).map(|i| state_before(&p, i)).collect::<Vec<_>>());
    }

    #[test]
    fn endless_animations_do_not_overflow() {
        let mut p = two_segments();
        p.animation.fps = 240.0;
        p.keyframes.items = vec![Keyframe { duration: 600.0, ..Keyframe::default() }; 29_827];
        p.sanitize();
        assert_eq!(total_frames(&p), u32::MAX);
        assert_eq!(segment_at(&p, u32::MAX), 29_826);
        assert_eq!(segment_start(&p, 2), 288_000);
    }

    #[test]
    fn motion_is_even_across_a_cut() {
        let mut p = two_segments();
        p.keyframes.items[1] = p.keyframes.items[0].clone();
        let r = |f| pose_at(&p, f).transform.rotate_z;
        assert!(((r(10) - r(9)) - (r(5) - r(4))).abs() < 1e-3);
    }

    #[test]
    fn a_last_move_that_holds_arrives_with_everything() {
        use crate::project::{Look, Surface};
        let mut p = two_segments();
        let k = &mut p.keyframes.items[1];
        (k.easing, k.config.camera_motion.pan_x) = (Easing::Hold, 2.0);
        k.config.transform = Transform { turn_z: 90.0, surface: Some(Surface { look: Look::Glass, tint: 0.9, ..Surface::default() }), ..Transform::default() };
        p.sanitize();
        let last = total_frames(&p) - 1;
        let look = |f: u32| {
            let at = pose_at(&p, f);
            (at.transform.turn_z, at.camera.center_x, at.transform.works(&p.shape).surface.look)
        };
        let before = state_before(&p, 1);
        assert_eq!(look(last - 1), (before.transform.turn_z, before.camera.center_x, Look::Plain));
        assert_eq!(look(last), (before.transform.turn_z + 90.0, before.camera.center_x + 2.0, Look::Glass));
    }

    #[test]
    fn a_film_shows_the_same_as_single_moments() {
        for scene in ["DNA", "Crystal Cage", "Words of Words", "New Year 2027"] {
            let p = crate::presets::starter(scene).unwrap();
            let film = Film::of(&p);
            for i in 0..40 {
                let f = total_frames(&p) as f32 * i as f32 / 39.0;
                assert!(film.pose(f) == pose_between(&p, f), "{scene} {f}");
                assert!(film.pose_at(f as u32 + 1) == pose_at(&p, f as u32 + 1), "{scene} {f}");
            }
            assert!(states(&p).enumerate().all(|(i, s)| s == Pose { ..state_before(&p, i) }), "{scene}");
        }
    }

    #[test]
    fn easings_hit_their_ends() {
        for &e in Easing::ALL {
            assert!(ease(0.0, e).abs() < 1e-5, "{e:?}");
            assert!((ease(1.0, e) - 1.0).abs() < 1e-4, "{e:?}");
        }
        assert_eq!(ease(0.999, Easing::Hold), 0.0);
    }

    #[test]
    fn music_comes_on_top_of_the_moves() {
        let file = "a song for the timeline";
        let song = crate::music::pretend(file, 12.0, 100.0);
        let mut p = two_segments();
        p.animation.fps = 100.0;
        let still = pose_at(&p, 130);
        p.view.audio_file = file.into();
        assert_eq!(pose_at(&p, 130), still);
        let d = &mut p.shape.dance;
        (d.size.amount, d.size.to, d.pulse.amount, d.jump.amount, d.spin.amount, d.curl.amount) = (0.5, crate::project::MusicPart::Beat, 1.0, 2.0, 0.5, 1.0);
        p.music.zoom.amount = 0.5;
        let beat = (song.beats[2] * 100.0).round() as u32;
        let (on, off) = (pose_at(&p, beat), pose_at(&p, beat + 50));
        assert!(on.transform.beat.pulse > 0.4 && off.transform.beat.pulse < 0.25 * on.transform.beat.pulse, "{:?} {:?}", on.transform.beat, off.transform.beat);
        assert!((on.transform.beat.jump - 4.0 * on.transform.beat.size).abs() < 1e-4);
        assert!(on.camera.distance < p.camera.distance);
        // It only ever turns onward, and starts where it was.
        let turns: Vec<f32> = (0..300).map(|f| pose_at(&p, f).transform.turn_z).collect();
        assert!(turns[0] == 0.0 && turns[299] > 20.0 && turns.windows(2).all(|w| w[1] >= w[0] && w[1] - w[0] < 2.0));
        // Beginning later in the song is the same as waiting.
        let mut q = p.clone();
        q.music.start = 0.5;
        assert_eq!(pose_at(&q, beat - 50).transform.beat, on.transform.beat);
        // Poses that are edited stay still, and so does a scene that is held.
        assert_eq!(state_before(&p, 1).transform.beat, crate::project::Beat::default());
        q.hold(&on);
        assert_eq!((pose_at(&q, 0).transform.beat, q.dances()), (on.transform.beat, false));
    }

    #[test]
    fn seamless_loop_never_repeats_the_first_frame() {
        let mut p = Project::default();
        p.keyframes.items[0].config.camera_motion.yaw_turns = 1.0;
        p.animation.seamless_loop = true;
        let last = pose_at(&p, total_frames(&p) - 1).camera.azimuth;
        assert!((last - (35.0 + 360.0 * 23.0 / 24.0)).abs() < 1e-2);
    }
}
