//! Keyframe evaluation: which transform and camera apply at a given frame.

use crate::project::{Camera, Easing, KeyframeConfig, Project, Transform};

/// Fully resolved animated state for one frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Pose {
    pub transform: Transform,
    /// The same for each entry of [`Project::objects`].
    pub objects: Vec<Transform>,
    pub camera: Camera,
    /// Position in the whole animation, 0..=1.
    pub progress: f32,
}

pub fn ease(t: f32, easing: Easing) -> f32 {
    let t = t.clamp(0.0, 1.0);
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
            if t == 0.0 || t == 1.0 {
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
    (0..index).map(|i| segment_frames(p, i)).sum()
}

pub fn total_frames(p: &Project) -> u32 {
    segment_start(p, p.keyframes.items.len()).max(1)
}

/// Segment containing `frame` (the last one past the end).
pub fn segment_at(p: &Project, frame: u32) -> usize {
    let mut start = 0;
    for i in 0..p.keyframes.items.len() {
        start += segment_frames(p, i);
        if frame < start {
            return i;
        }
    }
    p.keyframes.items.len() - 1
}

/// State at the start of segment `index`, i.e. the base with all earlier steps applied.
pub fn state_before(p: &Project, index: usize) -> Pose {
    let start = Pose {
        transform: p.transform,
        objects: p.objects.iter().map(|o| o.transform).collect(),
        camera: p.camera,
        progress: 0.0,
    };
    p.keyframes.items[..index].iter().fold(start, |s, k| s.then(&k.config))
}

impl Pose {
    fn then(&self, step: &KeyframeConfig) -> Pose {
        let still = Transform::default();
        Pose {
            transform: self.transform.then(&step.transform),
            objects: self.objects.iter().enumerate().map(|(i, t)| t.then(step.objects.get(i).unwrap_or(&still))).collect(),
            camera: self.camera.then(&step.camera_motion),
            progress: self.progress,
        }
    }

    /// The step of one object, where 0 is the main form.
    pub fn of(&self, object: usize) -> &Transform {
        if object == 0 { &self.transform } else { &self.objects[object - 1] }
    }
}

pub fn pose_at(p: &Project, frame: u32) -> Pose {
    let index = segment_at(p, frame);
    let last = index + 1 == p.keyframes.items.len();
    let from = state_before(p, index);
    let key = &p.keyframes.items[index];
    let to = from.then(&key.config);

    // Only the final segment lands exactly on its end state: every other end
    // state is the next segment's first frame, and repeating it would stutter.
    let frames = segment_frames(p, index);
    let local = frame.saturating_sub(segment_start(p, index)).min(frames - 1);
    let span = if last && !p.animation.seamless_loop { frames - 1 } else { frames };
    let linear = if span == 0 { 1.0 } else { local as f32 / span as f32 };
    let t = ease(linear, key.easing);

    let blend = |a: &Transform, b: &Transform| {
        let mut transform = a.lerp(b, t);
        transform.iterations = transform.iterations.clamp(1.0, crate::project::MAX_ITERATIONS as f32);
        if !p.animation.smooth_iterations {
            transform.iterations = transform.iterations.round();
        }
        transform
    };
    let total = total_frames(p);
    let denom = if p.animation.seamless_loop { total } else { (total - 1).max(1) };
    Pose {
        transform: blend(&from.transform, &to.transform),
        objects: from.objects.iter().zip(&to.objects).map(|(a, b)| blend(a, b)).collect(),
        camera: from.camera.lerp(&to.camera, t),
        progress: (frame as f32 / denom as f32).min(1.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Keyframe;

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
        assert_eq!(first.transform, p.transform);
        let boundary = pose_at(&p, 10);
        assert!((boundary.transform.rotate_z - 91.0).abs() < 1e-4);
        assert!((boundary.transform.scale_x - 0.45).abs() < 1e-5);
        assert!((boundary.camera.azimuth - 395.0).abs() < 1e-3);
        let end = pose_at(&p, 29);
        assert!((end.transform.rotate_z - 101.0).abs() < 1e-4);
        assert_eq!(end.progress, 1.0);
    }

    #[test]
    fn motion_is_even_across_a_cut() {
        let mut p = two_segments();
        p.keyframes.items[1] = p.keyframes.items[0].clone();
        let r = |f| pose_at(&p, f).transform.rotate_z;
        assert!(((r(10) - r(9)) - (r(5) - r(4))).abs() < 1e-3);
    }

    #[test]
    fn easings_hit_their_ends() {
        for &e in Easing::ALL {
            assert!(ease(0.0, e).abs() < 1e-5, "{e:?}");
            let end = if e == Easing::Hold { 0.0 } else { 1.0 };
            assert!((ease(1.0, e) - end).abs() < 1e-4, "{e:?}");
        }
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
