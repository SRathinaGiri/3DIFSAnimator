//! A whole flower, kaleidoscope or other random world as one object of a scene.
//!
//! Only its code is kept. For drawing it is unfolded: its parts join the scene
//! as objects that sit on every copy of their host, which is not drawn itself.
//! So whatever can be done with an object can be done with a guest.

use crate::project::*;
use crate::timeline::{self, Pose};
use crate::worlds::{Order, REACH, World};
use glam::{Affine3A, Vec3};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::sync::{Arc, Mutex};

/// What an object shows in place of its own shape.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Guest {
    #[serde(flatten)]
    pub order: Order,
    /// Which of them, see [`crate::flower::code`].
    #[serde(with = "code")]
    pub code: u64,
    /// Second of the scene at which its own animation begins.
    pub start: f32,
    /// How fast that runs, where 1 is as in a scene of its own.
    pub speed: f32,
    /// Begin anew at the end, rather than stay as it is.
    pub again: bool,
}
impl Default for Guest {
    fn default() -> Self {
        Self::new(Order::default(), 0)
    }
}

mod code {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(seed: &u64, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&crate::flower::code(*seed))
    }

    pub fn deserialize<'a, D: Deserializer<'a>>(d: D) -> Result<u64, D::Error> {
        let text = String::deserialize(d)?;
        crate::flower::seed(&text).ok_or_else(|| D::Error::custom(format!("\"{text}\" is no code")))
    }
}

/// Where the parts of a guest belong, in a scene that was unfolded.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Within {
    /// The object they show.
    pub host: usize,
    /// From the guest's own space to that of a copy of its host, for parts that
    /// grow on no other part.
    pub place: Option<Affine3A>,
    pub source: ColorSource,
}

/// Radius of an open flower without its stem.
const BLOOM: f32 = 2.4;

impl Guest {
    pub fn new(order: Order, code: u64) -> Self {
        // A flower blooms once; planets go on for ever.
        let again = !order.world.ends() || order.closes;
        Self { order, code, start: 0.0, speed: 1.0, again }
    }

    /// The scene it would be by itself. Kept, as it is asked for in every frame.
    fn scene(&self) -> Arc<Project> {
        type Kept = Vec<((Order, u64), Arc<Project>)>;
        static KEPT: Mutex<Kept> = Mutex::new(vec![]);
        const MOST: usize = 64;
        let key = (self.order.clone(), self.code);
        let lock = || KEPT.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(found) = lock().iter().find(|k| k.0 == key) {
            return found.1.clone();
        }
        let mut made = self.order.make(self.code, None);
        // The stars belong to the sky of a scene, far outside of this.
        let stars = made.objects.iter().position(|o| o.shape.structure == StructureKind::Orbits && o.shape.chance.part == OrbitPart::Stars);
        if let Some(i) = stars {
            made.remove_object(i + 1);
        }
        let made = Arc::new(made);
        let mut kept = lock();
        if kept.len() >= MOST {
            kept.remove(0);
        }
        kept.push((key, made.clone()));
        made
    }

    /// Its own frame at a second of the scene it is in.
    fn frame(&self, of: &Project, second: f32) -> f32 {
        let all = timeline::total_frames(of) as f32;
        let at = ((second - self.start) * self.speed * of.animation.fps).max(0.0);
        let last = all - 1.0;
        if !self.again {
            at.min(last)
        } else if of.animation.seamless_loop {
            at.rem_euclid(all)
        } else {
            // One that does not close rests on its last frame before it jumps.
            at.rem_euclid(all).min(last)
        }
    }

    /// Second of the scene at which it has grown, if it does so once.
    #[cfg(feature = "editor")]
    pub(crate) fn done(&self) -> Option<f32> {
        let of = self.scene();
        (!self.again && self.speed > 0.0).then(|| self.start + timeline::total_frames(&of) as f32 / of.animation.fps / self.speed)
    }

    /// Show it at its best from the start, for a small picture.
    #[cfg(feature = "editor")]
    pub(crate) fn at_its_best(&mut self) {
        let (p, frame) = self.order.portrait(self.code);
        self.speed = self.speed.max(0.05);
        self.start = -(frame as f32) / p.animation.fps / self.speed;
    }
}

/// A scene with the parts of all guests among its objects.
pub struct Unfolded<'a> {
    pub project: Cow<'a, Project>,
    guests: Vec<(Guest, Arc<Project>)>,
}

impl<'a> Unfolded<'a> {
    pub fn of(p: &'a Project) -> Self {
        let hosts: Vec<(usize, Guest)> = (0..=p.objects.len()).filter_map(|n| p.shape_of(n).guest.clone().map(|g| (n, g))).collect();
        if hosts.is_empty() {
            return Self { project: Cow::Borrowed(p), guests: vec![] };
        }
        let mut whole = p.clone();
        let mut guests = vec![];
        for (host, guest) in hosts {
            let scene = guest.scene();
            let shape = p.shape_of(host);
            let reach = if guest.order.world == World::Flower { BLOOM } else { REACH };
            let place = Affine3A::from_scale(Vec3::new(shape.size_x, shape.size_y, shape.size_z) * 0.5 / reach);
            let (seen, first) = (p.is_visible(host), whole.objects.len() + 1);
            let m = &scene.material;
            let seat = Object { parent: None, size: 1.0, own_colors: true, colors: [m.gradient_left, m.gradient_mid, m.gradient_right], shape: scene.shape.clone(), transform: scene.transform, ..Object::default() };
            for part in std::iter::once(&seat).chain(&scene.objects) {
                let within = Within { host, place: part.parent.is_none().then_some(place), source: m.gradient_source };
                let parent = part.parent.map_or(host, |on| first + on);
                whole.objects.push(Object { parent: Some(parent), visible: seen && part.visible, within: Some(within), ..part.clone() });
            }
            if host == 0 { whole.hide_main = true } else { whole.objects[host - 1].visible = false }
            guests.push((guest, scene));
        }
        Self { project: Cow::Owned(whole), guests }
    }

    /// The same moment with what the guests do then.
    pub fn pose(&self, pose: &Pose) -> Pose {
        let mut whole = pose.clone();
        let second = pose.frame / self.project.animation.fps;
        for (guest, scene) in &self.guests {
            let own = timeline::pose_between(scene, guest.frame(scene, second));
            whole.objects.push(own.transform);
            whole.objects.extend(own.objects);
        }
        whole
    }

    /// The object of the scene that a part belongs to.
    pub fn host(&self, object: usize) -> usize {
        self.project.within(object).map_or(object, |w| w.host)
    }
}

impl Project {
    /// Where an object belongs that is part of a guest.
    pub fn within(&self, object: usize) -> Option<&Within> {
        object.checked_sub(1).and_then(|i| self.objects[i].within.as_ref())
    }

    /// Whether an object is a flower, kaleidoscope or planetarium.
    pub fn is_guest(&self, object: usize) -> bool {
        self.shape_of(object).guest.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ifs::{Instances, build};
    use crate::timeline::pose_between;

    fn host(world: World, code: u64) -> Object {
        let guest = Guest::new(Order { world, ..Order::default() }, code);
        let mut o = Object { parent: None, size: 1.0, ..Object::default() };
        o.shape = Shape { guest: Some(guest), size_x: 4.0, size_y: 4.0, size_z: 4.0, ..Shape::default() };
        o
    }

    fn scene(objects: Vec<Object>) -> Project {
        let mut p = Project { hide_main: true, no_main: true, objects, ..Project::default() };
        p.keyframes.items[0].duration = 10.0;
        p.sanitize();
        p
    }

    fn drawn(p: &Project, frame: f32) -> Instances {
        let u = Unfolded::of(p);
        build(&u.project, &u.pose(&pose_between(p, frame)), &vec![100; u.project.objects.len() + 1])
    }

    fn places(b: &Instances) -> Vec<Vec3> {
        b.list.iter().map(|i| Vec3::from(i.rows.map(|r| r[3]))).collect()
    }

    #[test]
    fn a_guest_looks_as_in_a_scene_of_its_own() {
        for (world, reach) in [(World::Flower, BLOOM), (World::Kaleidoscope, REACH), (World::Planets, REACH)] {
            let p = scene(vec![host(world, 7)]);
            let own = p.objects[0].shape.guest.as_ref().unwrap().scene();
            for second in [0.0, 1.5, 6.0] {
                let alone = build(&own, &pose_between(&own, second * own.animation.fps), &vec![100; own.objects.len() + 1]);
                let here = drawn(&p, second * p.animation.fps);
                assert_eq!(alone.list.len(), here.list.len(), "{world:?}");
                for (a, b) in alone.list.iter().zip(&here.list) {
                    for (r, s) in a.rows.iter().flatten().zip(b.rows.iter().flatten()) {
                        assert!((r * 2.0 / reach - s).abs() < 1e-3, "{world:?} at {second}: {r} {s}");
                    }
                    assert!(a.color.iter().zip(&b.color).take(3).all(|(x, y)| (x - y).abs() < 1e-3), "{world:?}: {:?} {:?}", a.color, b.color);
                }
            }
        }
    }

    #[test]
    fn a_pattern_repeats_the_whole_guest_and_an_exit_takes_it_away() {
        let mut p = scene(vec![host(World::Flower, 3)]);
        let one = places(&drawn(&p, 200.0));
        (p.objects[0].transform.iterations, p.objects[0].transform.add_x) = (3.0, 10.0);
        let row = places(&drawn(&p, 200.0));
        assert_eq!(row.len(), one.len() * 3);
        for by in [0.0, 10.0, 20.0] {
            assert!(one.iter().all(|a| row.iter().any(|b| b.distance(*a + Vec3::X * by) < 1e-3)));
        }
        p.objects[0].transform.absent = 1.0;
        assert!(drawn(&p, 200.0).list.is_empty());
        p.objects[0].transform.absent = 0.0;
        p.objects[0].visible = false;
        assert!(drawn(&p, 200.0).list.is_empty());
    }

    #[test]
    fn a_guest_keeps_its_own_time() {
        let p = scene(vec![host(World::Planets, 5)]);
        let with = |change: fn(&mut Guest)| {
            let mut q = p.clone();
            change(q.objects[0].shape.guest.as_mut().unwrap());
            q
        };
        let same = |a: &Instances, b: &Instances| a.list.len() == b.list.len() && places(a).iter().zip(places(b)).all(|(a, b)| a.distance(b) < 1e-2);
        assert!(same(&drawn(&with(|g| g.start = 2.0), 72.0), &drawn(&p, 24.0)));
        assert!(same(&drawn(&with(|g| g.start = 2.0), 30.0), &drawn(&p, 0.0)));
        assert!(same(&drawn(&with(|g| g.speed = 2.0), 24.0), &drawn(&p, 48.0)));
        assert!(!same(&drawn(&p, 24.0), &drawn(&p, 48.0)));
        // Frozen scenes show the moment they were frozen at.
        let mut q = p.clone();
        q.hold(&pose_between(&p, 100.0));
        assert!(same(&drawn(&q, 0.0), &drawn(&p, 100.0)));
    }

    #[test]
    fn many_guests_fit_and_keep_their_hosts_apart() {
        let all = (0..MAX_OBJECTS as u64).map(|i| Object { position: [i as f32 * 5.0, 0.0, 0.0], ..host(World::ALL[i as usize].0, i) }).collect();
        let p = scene(all);
        assert_eq!(Project::from_json(&p.to_json()).unwrap(), p);
        let u = Unfolded::of(&p);
        let b = drawn(&p, 100.0);
        for g in &b.groups {
            let at = (u.host(g.object) - 1) as f32 * 5.0;
            assert!(places(&b)[g.start..g.end].iter().all(|v| (v.x - at).abs() < 4.0));
        }
    }

    #[test]
    fn a_magnet_moves_the_whole_guest() {
        let mut p = scene(vec![host(World::Flower, 3), Object { parent: None, position: [6.0, 0.0, 0.0], ..Object::default() }]);
        let before = places(&drawn(&p, 200.0));
        p.objects[1].shape.magnet = Magnet { does: Force::Push, strength: 1.0, reach: 12.0 };
        let after = places(&drawn(&p, 200.0));
        let flower: Vec<usize> = (0..before.len()).filter(|i| before[*i].x < 4.0).collect();
        let way = after[flower[0]] - before[flower[0]];
        assert!(way.length() > 0.1 && flower.len() > 5);
        assert!(flower.iter().all(|i| (after[*i] - before[*i]).distance(way) < 1e-2));
    }
}
