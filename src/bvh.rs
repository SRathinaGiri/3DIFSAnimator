//! Boxes within boxes, so that a ray of light finds what it hits quickly.

use glam::Vec3;
use rayon::prelude::*;

/// A box, and either two boxes in it (the first follows at once, the other is
/// at `a`) or `b` things to test, from `a` on in the order that was returned.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Node {
    pub low: [f32; 3],
    pub a: u32,
    pub high: [f32; 3],
    pub b: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Bounds {
    pub low: Vec3,
    pub high: Vec3,
}

impl Bounds {
    pub const EMPTY: Self = Self { low: Vec3::MAX, high: Vec3::MIN };

    pub fn of(points: impl IntoIterator<Item = Vec3>) -> Self {
        points.into_iter().fold(Self::EMPTY, |b, p| Self { low: b.low.min(p), high: b.high.max(p) })
    }

    fn with(self, o: Self) -> Self {
        Self { low: self.low.min(o.low), high: self.high.max(o.high) }
    }

    fn middle(&self) -> Vec3 {
        (self.low + self.high) * 0.5
    }

    fn area(&self) -> f32 {
        let d = (self.high - self.low).max(Vec3::ZERO);
        d.x * d.y + d.y * d.z + d.z * d.x
    }
}

const BINS: usize = 12;
/// From here on every split halves, so no ray needs a longer memory than 48.
const HALVE: usize = 26;
const PARALLEL: usize = 4096;

/// The tree over these boxes, with at most `leaf` in one, and the order the
/// boxes are in afterwards. Some nodes at the end of a branch may stay unused.
pub fn build(boxes: &[Bounds], leaf: usize) -> (Vec<Node>, Vec<u32>) {
    let mut order: Vec<u32> = (0..boxes.len() as u32).collect();
    let mut nodes = vec![Node::default(); (boxes.len() * 2).max(2) - 1];
    if !boxes.is_empty() {
        split(boxes, leaf.max(1), &mut order, 0, &mut nodes, 0, 0);
    } else {
        // Nothing can hit it.
        nodes[0] = Node { low: [1.0; 3], high: [-1.0; 3], a: 0, b: 1 };
    }
    (nodes, order)
}

fn split(boxes: &[Bounds], leaf: usize, order: &mut [u32], first: usize, nodes: &mut [Node], base: usize, depth: usize) {
    let n = order.len();
    let one = |i: &u32| boxes[*i as usize];
    let (all, spread) = if n > PARALLEL {
        order.par_iter().map(|i| (one(i), Bounds::of([one(i).middle()]))).reduce(|| (Bounds::EMPTY, Bounds::EMPTY), |a, b| (a.0.with(b.0), a.1.with(b.1)))
    } else {
        order.iter().fold((Bounds::EMPTY, Bounds::EMPTY), |a, i| (a.0.with(one(i)), a.1.with(Bounds::of([one(i).middle()]))))
    };
    nodes[0] = Node { low: all.low.into(), high: all.high.into(), a: first as u32, b: n as u32 };
    if n <= leaf {
        return;
    }
    let size = spread.high - spread.low;
    let axis = if size.x >= size.y && size.x >= size.z { 0 } else if size.y >= size.z { 1 } else { 2 };
    let mut cut = 0;
    if depth < HALVE && size[axis] > 0.0 {
        let bin = |i: &u32| (((one(i).middle()[axis] - spread.low[axis]) / size[axis] * BINS as f32) as usize).min(BINS - 1);
        let mut bins = [(Bounds::EMPTY, 0usize); BINS];
        for i in order.iter() {
            let b = &mut bins[bin(i)];
            *b = (b.0.with(one(i)), b.1 + 1);
        }
        // The cut that rays are likely to pay least for.
        let mut right = [0.0; BINS];
        let mut sum = (Bounds::EMPTY, 0);
        for k in (1..BINS).rev() {
            sum = (sum.0.with(bins[k].0), sum.1 + bins[k].1);
            right[k] = sum.0.area() * sum.1 as f32;
        }
        let mut sum = (Bounds::EMPTY, 0);
        let mut best = f32::INFINITY;
        let mut at = 0;
        for k in 1..BINS {
            sum = (sum.0.with(bins[k - 1].0), sum.1 + bins[k - 1].1);
            let cost = sum.0.area() * sum.1 as f32 + right[k];
            if sum.1 > 0 && sum.1 < n && cost < best {
                (best, at) = (cost, k);
            }
        }
        for i in 0..n {
            if at > 0 && bin(&order[i]) < at {
                order.swap(i, cut);
                cut += 1;
            }
        }
    }
    if cut == 0 || cut == n {
        cut = n / 2;
        order.select_nth_unstable_by(cut, |a, b| one(a).middle()[axis].total_cmp(&one(b).middle()[axis]));
    }
    (nodes[0].a, nodes[0].b) = ((base + 2 * cut) as u32, 0);
    let (left, right) = order.split_at_mut(cut);
    let (l, r) = nodes[1..].split_at_mut(2 * cut - 1);
    let mut a = || split(boxes, leaf, left, first, l, base + 1, depth + 1);
    let mut b = || split(boxes, leaf, right, first + cut, r, base + 2 * cut, depth + 1);
    if n > PARALLEL {
        rayon::join(a, b);
    } else {
        a();
        b();
    }
}

/// The same tree around other boxes, for things that moved.
pub fn refit(nodes: &[Node], order: &[u32], boxes: &[Bounds]) -> Vec<Node> {
    fn fit(at: usize, nodes: &[Node], order: &[u32], boxes: &[Bounds], out: &mut [Node]) -> Bounds {
        let n = nodes[at];
        let all = if n.b > 0 {
            order.iter().skip(n.a as usize).take(n.b as usize).fold(Bounds::EMPTY, |a, i| a.with(boxes[*i as usize]))
        } else {
            fit(at + 1, nodes, order, boxes, out).with(fit(n.a as usize, nodes, order, boxes, out))
        };
        out[at] = Node { low: all.low.into(), high: all.high.into(), ..n };
        all
    }
    let mut out = nodes.to_vec();
    fit(0, nodes, order, boxes, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::vec3;

    fn cloud(n: usize, shift: f32) -> Vec<Bounds> {
        (0..n)
            .map(|i| {
                let k = i as f32;
                // Some of them in one and the same place.
                let c = if i % 5 == 0 { Vec3::ONE } else { vec3((k * 1.7).sin(), (k * 2.3).cos(), (k * 0.31).sin()) * (k % 17.0) } + shift;
                Bounds { low: c - 0.1, high: c + 0.1 + (k % 3.0) * 0.1 }
            })
            .collect()
    }

    #[test]
    fn every_box_is_in_the_tree_once() {
        for n in [0, 1, 2, 3, 50, 20_000] {
            let boxes = cloud(n, 0.0);
            let (nodes, order) = build(&boxes, 2);
            let moved = cloud(n, 7.0);
            let again = if n > 0 { refit(&nodes, &order, &moved) } else { vec![] };
            let mut seen = vec![0; n];
            let mut open = vec![(0usize, 0usize)];
            let mut deepest = 0;
            while let Some((at, depth)) = open.pop() {
                deepest = deepest.max(depth);
                let node = nodes[at];
                if node.b == 0 {
                    for child in [at + 1, node.a as usize] {
                        let c = nodes[child];
                        assert!(Vec3::from(c.low).cmpge(node.low.into()).all() && Vec3::from(c.high).cmple(node.high.into()).all());
                        open.push((child, depth + 1));
                    }
                } else if n > 0 {
                    assert!(node.b <= 2);
                    for i in &order[node.a as usize..(node.a + node.b) as usize] {
                        seen[*i as usize] += 1;
                        assert!(boxes[*i as usize].low.cmpge(node.low.into()).all());
                        assert!(moved[*i as usize].high.cmple(again[at].high.into()).all());
                    }
                }
            }
            assert!(seen.iter().all(|s| *s == 1) && deepest < 48, "{n}: {deepest} deep");
        }
    }
}
