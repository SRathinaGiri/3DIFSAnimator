//! The light that glowing trails throw on everything near them.
//!
//! A trail is made of thousands of small pieces, and each of them is a lamp.
//! They are sorted into a tree in which every branch knows the light of all its
//! pieces together, so from afar a whole branch counts as a single lamp.

use crate::bvh::{self, Bounds};
use crate::ifs::Instances;
use crate::project::*;
use crate::timeline::Pose;
use glam::{Vec3, Vec4};
use rayon::prelude::*;

/// The most lamps made in one frame.
const MOST: usize = 120_000;
/// How bright a piece is for its length and width.
const STICK: f32 = 9.0;
/// The same for the surface of an echo.
const BALL: f32 = 2.0;

/// A lamp, or a branch of them, in the order of the tree. See rays.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Glow {
    pub middle: [f32; 3],
    /// How far its lamps reach from the middle. 0 for a single one.
    pub wide: f32,
    pub light: [f32; 3],
    /// Square of the size over which the light is spread out.
    pub soft: f32,
    /// Where to go on when all of this is dealt with.
    pub next: u32,
    pub unused: [u32; 3],
}

#[derive(Clone, Copy)]
struct Lamp {
    at: Vec3,
    light: Vec3,
    soft: f32,
}

/// All the light that trails give off at the moment.
pub fn gather(p: &Project, pose: &Pose, built: &Instances) -> Vec<Glow> {
    let mut lamps: Vec<Lamp> = Vec::new();
    for g in built.groups.iter().filter(|g| g.tail) {
        let shape = p.shape_of(g.object);
        let tail = pose.of(g.object).works(shape).tail;
        if !tail.gives_light() {
            continue;
        }
        let list = &built.list[g.start..g.end];
        let echo = tail.style == TailStyle::Echoes;
        let half = Vec3::new(shape.size_x, shape.size_y, shape.size_z) * 0.5;
        let middle = |i: &crate::ifs::Instance| Vec3::from(i.rows.map(|r| r[3]));
        let around = Bounds::of(list.iter().map(middle));
        let fine = ((around.high - around.low).length() / 150.0).max(1e-4);
        lamps.par_extend(list.par_iter().flat_map_iter(|i| {
            let columns = [0, 1, 2].map(|c| Vec3::from(i.rows.map(|r| r[c])));
            // Dust gives none.
            let light = Vec4::from(i.color).truncate() * i.color[3].clamp(0.0, 1.0) * tail.light * (1.0 - i.burst[0]).max(0.0);
            let at = middle(i);
            let (pieces, along, light, soft) = if echo {
                let r = (columns[0].length() * half.x + columns[1].length() * half.y + columns[2].length() * half.z) / 3.0;
                (1, Vec3::ZERO, light * r * r * BALL, r * r)
            } else {
                let mut by = columns;
                by.sort_by(|a, b| a.length_squared().total_cmp(&b.length_squared()));
                let (wide, long) = (by[0].length(), by[2].length() * 2.0);
                let pieces = (long / fine.max(wide * 4.0)).ceil().clamp(1.0, 12.0);
                let each = long / pieces;
                (pieces as usize, by[2] * 2.0, light * each * wide * STICK, each * each * 0.25 + wide * wide)
            };
            (0..pieces).map(move |k| Lamp { at: at + along * ((k as f32 + 0.5) / pieces as f32 - 0.5), light, soft })
        }));
    }
    lamps.retain(|l| l.at.is_finite() && l.light.is_finite() && l.light.max_element() > 0.0);
    if lamps.len() > MOST {
        // Every so many-th one, brighter in turn.
        let step = lamps.len().div_ceil(MOST);
        lamps = lamps.into_iter().step_by(step).map(|l| Lamp { light: l.light * step as f32, ..l }).collect();
    }
    if lamps.is_empty() { vec![] } else { tree(&lamps) }
}

fn tree(lamps: &[Lamp]) -> Vec<Glow> {
    let boxes: Vec<Bounds> = lamps.par_iter().map(|l| Bounds { low: l.at, high: l.at }).collect();
    let (nodes, order) = bvh::build(&boxes, 1);
    let mut out = vec![Glow::default(); nodes.len()];
    // Children come after their branch, so going backwards they are ready.
    let mut ends = vec![0u32; nodes.len()];
    for at in (0..nodes.len()).rev() {
        let n = &nodes[at];
        let mix = |parts: &mut dyn Iterator<Item = (Vec3, Vec3, f32)>| {
            let parts: Vec<_> = parts.collect();
            let weight = |l: Vec3| l.element_sum().max(1e-20);
            let sum: f32 = parts.iter().map(|p| weight(p.1)).sum();
            let middle = parts.iter().map(|p| p.0 * weight(p.1)).sum::<Vec3>() / sum;
            let soft = parts.iter().map(|p| (p.2 + p.0.distance_squared(middle)) * weight(p.1)).sum::<f32>() / sum;
            (middle, parts.iter().map(|p| p.1).sum::<Vec3>(), soft)
        };
        let (middle, light, soft) = if n.b > 0 {
            ends[at] = at as u32 + 1;
            mix(&mut order[n.a as usize..(n.a + n.b) as usize].iter().map(|i| &lamps[*i as usize]).map(|l| (l.at, l.light, l.soft)))
        } else {
            ends[at] = ends[n.a as usize];
            mix(&mut [at + 1, n.a as usize].into_iter().map(|c| (Vec3::from(out[c].middle), Vec3::from(out[c].light), out[c].soft)))
        };
        let (low, high) = (Vec3::from(n.low), Vec3::from(n.high));
        out[at] = Glow {
            middle: middle.to_array(),
            wide: if n.b > 0 { 0.0 } else { (high - middle).max(middle - low).length() },
            light: light.to_array(),
            soft,
            next: ends[at],
            unused: [0; 3],
        };
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The light at a place, found as the graphics card does.
    fn felt(tree: &[Glow], at: Vec3) -> (Vec3, usize) {
        let (mut i, mut sum, mut steps) = (0, Vec3::ZERO, 0);
        while i < tree.len() {
            let g = tree[i];
            let far = Vec3::from(g.middle).distance_squared(at);
            steps += 1;
            if g.wide * g.wide < 0.1 * far || g.wide == 0.0 {
                sum += Vec3::from(g.light) / (far + g.soft);
                i = g.next as usize;
            } else {
                i += 1;
            }
        }
        (sum, steps)
    }

    #[test]
    fn a_branch_shines_like_all_its_lamps() {
        let lamps: Vec<Lamp> = (0..5000)
            .map(|i| {
                let a = i as f32 * 0.01;
                Lamp { at: Vec3::new(a.cos() * (3.0 + (a * 0.3).sin()), a.sin() * 3.0, (a * 0.17).cos()), light: Vec3::new(1.0, 0.5, (a * 0.1).sin().abs()), soft: 1e-4 }
            })
            .collect();
        let tree = tree(&lamps);
        assert_eq!(tree[0].next as usize, tree.len());
        for at in [Vec3::new(9.0, 2.0, 1.0), Vec3::ZERO, Vec3::new(3.0, 0.5, 2.0), Vec3::new(-2.0, 2.4, 0.1)] {
            let all: Vec3 = lamps.iter().map(|l| l.light / (l.at.distance_squared(at) + l.soft)).sum();
            let (sum, steps) = felt(&tree, at);
            assert!((sum - all).abs().max_element() < all.max_element() * 0.05, "{sum} {all}");
            assert!(steps < 900, "{steps}");
        }
    }

    #[test]
    fn only_trails_that_are_asked_to_give_light() {
        let mut p = Project::default();
        p.shape.tail.style = TailStyle::Tail;
        p.transform = Transform { iterations: 6.0, add_x: 1.0, ..Transform::default() };
        p.keyframes.items[0].config.transform.turn_z = 180.0;
        p.sanitize();
        let light = |p: &Project, frame: u32| {
            let pose = crate::timeline::pose_at(p, frame);
            let built = crate::ifs::build(p, &pose, &[12]);
            gather(p, &pose, &built).first().map_or(0.0, |g| g.light[1])
        };
        assert_eq!(light(&p, 20), 0.0);
        p.shape.tail.light = 1.0;
        assert!(light(&p, 0) == 0.0 && light(&p, 20) > 0.0);
        let once = light(&p, 20);
        p.shape.tail.light = 2.0;
        assert!((light(&p, 20) / once - 2.0).abs() < 1e-3);
        p.shape.tail.style = TailStyle::Echoes;
        assert!(light(&p, 20) > 0.0);
    }
}
