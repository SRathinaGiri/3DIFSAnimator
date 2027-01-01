//! Lets one shape melt into another.
//!
//! Each of the two is moved towards the same surface half way between them and
//! takes over from the other there, so both ends are the exact shapes and any
//! two shapes fit together, whatever holes they have.

use crate::mesh::{Mesh, Vertex};
use glam::{Vec3, Vec4, Vec4Swizzles, vec3};
use rayon::prelude::*;
use std::collections::HashMap;
use std::f32::consts::PI;

type Corner = (Vec3, Vec4);

/// Directions are sorted into this many cells along each side of a cube.
const CELLS: usize = 12;

/// A shape as seen from its middle.
struct Seen {
    tris: Vec<[Corner; 3]>,
    /// The triangles that may lie in each cell of directions.
    cells: Vec<Vec<u32>>,
    centre: Vec3,
    /// Whether there is something in every direction. Rings and springs have
    /// gaps, and are gathered into a ball instead.
    closed: bool,
    radius: f32,
}

fn cell_of(d: Vec3) -> usize {
    let a = d.abs();
    let (side, u, v, m) = if a.x >= a.y && a.x >= a.z {
        ((d.x < 0.0) as usize, d.y, d.z, a.x)
    } else if a.y >= a.z {
        (2 + (d.y < 0.0) as usize, d.x, d.z, a.y)
    } else {
        (4 + (d.z < 0.0) as usize, d.x, d.y, a.z)
    };
    let at = |w: f32| (((w / m * 0.5 + 0.5) * CELLS as f32) as usize).min(CELLS - 1);
    (side * CELLS + at(u)) * CELLS + at(v)
}

fn cell_centre(i: usize) -> Vec3 {
    let at = |k: usize| (k as f32 + 0.5) / CELLS as f32 * 2.0 - 1.0;
    let (side, u, v) = (i / CELLS / CELLS, at(i / CELLS % CELLS), at(i % CELLS));
    let m = if side % 2 == 0 { 1.0 } else { -1.0 };
    [vec3(m, u, v), vec3(u, m, v), vec3(u, v, m)][side / 2].normalize()
}

/// Points spread evenly over a ball.
fn around(count: usize) -> impl Iterator<Item = Vec3> {
    (0..count).map(move |i| {
        let z = 1.0 - (2.0 * i as f32 + 1.0) / count as f32;
        let (sin, cos) = (i as f32 * PI * (3.0 - 5f32.sqrt())).sin_cos();
        let r = (1.0 - z * z).sqrt();
        vec3(r * cos, r * sin, z)
    })
}

fn area(t: &[Corner; 3]) -> f32 {
    (t[1].0 - t[0].0).cross(t[2].0 - t[0].0).length() * 0.5
}

impl Seen {
    fn new(mesh: &Mesh) -> Self {
        let corner = |v: &Vertex| (Vec3::from_slice(&v.pos), Vec4::from(v.normal));
        let tris: Vec<[Corner; 3]> = mesh.vertices.as_chunks::<3>().0.iter().map(|t| [corner(&t[0]), corner(&t[1]), corner(&t[2])]).collect();
        let whole: f32 = tris.iter().map(area).sum::<f32>().max(1e-12);
        let mean = tris.iter().map(|t| (t[0].0 + t[1].0 + t[2].0) / 3.0 * area(t)).sum::<Vec3>() / whole;
        let mut seen = Self { tris, cells: vec![], centre: Vec3::ZERO, closed: false, radius: 1.0 };
        for centre in [Vec3::ZERO, mean] {
            seen.look_from(centre);
            if seen.closed {
                return seen;
            }
        }
        seen.radius = seen.tris.iter().map(|t| ((t[0].0 + t[1].0 + t[2].0) / 3.0 - mean).length() * area(t)).sum::<f32>() / whole * 0.9;
        seen
    }

    fn look_from(&mut self, centre: Vec3) {
        self.centre = centre;
        let middles: Vec<Vec3> = (0..6 * CELLS * CELLS).map(cell_centre).collect();
        // Half the diagonal of the widest cell, and a little more.
        let wide = 1.5 / CELLS as f32;
        let cones: Vec<(Vec3, f32)> = self
            .tris
            .par_iter()
            .map(|t| {
                let d = t.map(|c| (c.0 - centre).normalize_or_zero());
                let axis = (d[0] + d[1] + d[2]).normalize_or_zero();
                let least = d.iter().map(|d| d.dot(axis)).fold(1.0, f32::min);
                (axis, if least < 0.2 { -1.0 } else { (least.min(1.0).acos() + wide).cos() })
            })
            .collect();
        self.cells = middles.par_iter().map(|m| (0..cones.len() as u32).filter(|i| m.dot(cones[*i as usize].0) >= cones[*i as usize].1 - 1e-5).collect()).collect();
        let looks = 1500;
        let hits: Vec<f32> = around(looks).filter_map(|d| self.outermost(d)).map(|h| h.0).collect();
        self.closed = hits.len() * 1000 >= looks * 995;
        self.radius = hits.iter().sum::<f32>() / hits.len().max(1) as f32;
    }

    /// How far the shape reaches in a direction, and the normal there.
    fn outermost(&self, d: Vec3) -> Option<(f32, Vec3)> {
        let mut best: Option<(f32, Vec3)> = None;
        for i in &self.cells[cell_of(d)] {
            let [a, b, c] = &self.tris[*i as usize];
            let (e, f) = (b.0 - a.0, c.0 - a.0);
            let h = d.cross(f);
            let det = e.dot(h);
            if det.abs() < 1e-12 {
                continue;
            }
            let s = self.centre - a.0;
            let u = s.dot(h) / det;
            let q = s.cross(e);
            let v = d.dot(q) / det;
            if u < -1e-4 || v < -1e-4 || u + v > 1.0002 {
                continue;
            }
            let far = f.dot(q) / det;
            if far > 0.0 && best.is_none_or(|b| far > b.0) {
                best = Some((far, (a.1 * (1.0 - u - v) + b.1 * u + c.1 * v).xyz()));
            }
        }
        best
    }

    /// The same, softened: melted shapes have no sharp corners, and the two
    /// halves would never agree on where to put them.
    fn soft_reach(&self, d: Vec3) -> (f32, Vec3) {
        let (u, v) = d.any_orthonormal_pair();
        let mut sum = self.reach(d);
        let rays = 18;
        for k in 0..rays {
            let (sin, cos) = (k as f32 * PI * (3.0 - 5f32.sqrt())).sin_cos();
            let wide = 0.24 * ((k as f32 + 1.0) / rays as f32).sqrt();
            let (r, s) = self.reach((d + (u * cos + v * sin) * wide).normalize());
            sum = (sum.0 + r, sum.1 + s);
        }
        let n = rays as f32 + 1.0;
        (sum.0 / n, sum.1 / n)
    }

    /// How far it reaches, with the slope of the distance across directions.
    fn reach(&self, d: Vec3) -> (f32, Vec3) {
        if !self.closed {
            return (self.radius, Vec3::ZERO);
        }
        let Some((far, n)) = self.outermost(d) else { return (self.radius, Vec3::ZERO) };
        let n = if n.dot(d) < 0.0 { -n } else { n };
        let n = n.normalize_or(d);
        (far, (d - n / n.dot(d).max(0.15)).clamp_length_max(6.0) * far)
    }
}

/// Split triangles until no side is longer than `long`. Whether a side is split
/// depends on that side alone, so neighbours always agree.
fn split(t: [Corner; 3], long: f32, out: &mut Vec<[Corner; 3]>) {
    let mid = |a: Corner, b: Corner| ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5);
    let far = |a: Corner, b: Corner| a.0.distance_squared(b.0) > long * long;
    let cut = [far(t[0], t[1]), far(t[1], t[2]), far(t[2], t[0])];
    let Some(first) = (0..3).find(|k| cut[*k] && (cut == [true; 3] || !cut[(k + 2) % 3])) else {
        out.push(t);
        return;
    };
    let [a, b, c] = [t[first], t[(first + 1) % 3], t[(first + 2) % 3]];
    let ab = mid(a, b);
    match cut.iter().filter(|c| **c).count() {
        1 => [[a, ab, c], [ab, b, c]].into_iter().for_each(|t| split(t, long, out)),
        2 => {
            let bc = mid(b, c);
            [[ab, b, bc], [a, ab, bc], [a, bc, c]].into_iter().for_each(|t| split(t, long, out));
        }
        _ => {
            let (bc, ca) = (mid(b, c), mid(c, a));
            [[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]].into_iter().for_each(|t| split(t, long, out));
        }
    }
}

/// Move directions until they cover the whole ball evenly, keeping neighbours
/// together. Seen along any axis, an even cover has as much at every height.
fn spread(d: &mut [Vec3], weight: &[f32], tris: &[[u32; 3]]) {
    let rounds = if d.len() > 50_000 { 40 } else { 160 };
    let whole: f32 = weight.iter().sum::<f32>().max(1e-12);
    for (k, axis) in around(rounds * 7).step_by(7).enumerate() {
        let heights: Vec<f32> = d.par_iter().map(|d| d.dot(axis)).collect();
        let mut order: Vec<u32> = (0..d.len() as u32).collect();
        order.par_sort_unstable_by(|a, b| heights[*a as usize].total_cmp(&heights[*b as usize]));
        let mut before = 0.0;
        for i in order {
            let i = i as usize;
            let z = (before + weight[i] * 0.5) / whole * 2.0 - 1.0;
            before += weight[i];
            let h = heights[i];
            let z = (h + (z - h) * 0.6).clamp(-1.0, 1.0);
            let flat = (d[i] - axis * h).normalize_or(axis.any_orthonormal_vector());
            d[i] = (flat * (1.0 - z * z).max(0.0).sqrt() + axis * z).normalize_or(axis);
        }
        if k * 5 < rounds * 4 {
            let mut sum = vec![(Vec3::ZERO, 0.0); d.len()];
            for t in tris {
                let all = d[t[0] as usize] + d[t[1] as usize] + d[t[2] as usize];
                for i in t {
                    let s = &mut sum[*i as usize];
                    *s = (s.0 + all, s.1 + 3.0);
                }
            }
            d.iter_mut().zip(sum).for_each(|(d, (s, n))| *d = d.lerp(s / f32::max(n, 1.0), 0.4).normalize_or(*d));
        }
    }
}

/// The same mesh in about so many pieces, or more if it has more triangles.
pub fn broken(mesh: &Mesh, pieces: usize) -> Mesh {
    let corner = |v: &Vertex| (Vec3::from_slice(&v.pos), Vec4::from(v.normal));
    let whole: Vec<[Corner; 3]> = mesh.vertices.as_chunks::<3>().0.iter().map(|t| [corner(&t[0]), corner(&t[1]), corner(&t[2])]).collect();
    let (tris, long) = refined(&whole, pieces);
    let mut out = Mesh::default();
    for (p, n) in tris.into_iter().flatten() {
        out.vertices.push(Vertex { pos: p.extend(1.0).to_array(), normal: n.xyz().normalize_or_zero().extend(n.w).to_array() });
    }
    for [a, b] in mesh.edges.iter().map(|e| e.map(|p| Vec3::from_slice(&p))) {
        let parts = (a.distance(b) / long * 3.0).ceil().clamp(1.0, 64.0) as usize;
        let at = |k: usize| a.lerp(b, k as f32 / parts as f32).extend(1.0).to_array();
        out.edges.extend((0..parts).map(|k| [at(k), at(k + 1)]));
    }
    out
}

/// Split into about so many triangles. Also gives the longest side left.
fn refined(tris: &[[Corner; 3]], triangles: usize) -> (Vec<[Corner; 3]>, f32) {
    let whole: f32 = tris.iter().map(area).sum();
    let mut long = (whole * 4.0 / triangles.max(1) as f32).sqrt().max(1e-6);
    loop {
        let mut out = vec![];
        tris.iter().for_each(|t| split(*t, long, &mut out));
        // Long thin triangles come apart into far too many.
        if out.len() <= tris.len() + triangles * 3 {
            return (out, long);
        }
        long *= 1.3;
    }
}

/// `from`, ready to melt half way towards `to`. Asks for about so many
/// triangles, but never drops any that `from` has.
pub fn towards(from: &Mesh, to: &Mesh, triangles: usize) -> Mesh {
    let (a, b) = rayon::join(|| Seen::new(from), || Seen::new(to));
    let (tris, long) = refined(&a.tris, triangles);

    let key = |p: Vec3| (p + 0.0).to_array().map(f32::to_bits);
    let mut lookup: HashMap<[u32; 3], u32> = HashMap::new();
    let (mut points, mut weight) = (vec![], vec![]);
    let ids: Vec<[u32; 3]> = tris
        .iter()
        .map(|t| {
            let share = area(t) / 3.0;
            t.map(|(p, n)| {
                let i = *lookup.entry(key(p)).or_insert_with(|| {
                    points.push((p, n.xyz()));
                    weight.push(0.0);
                    points.len() as u32 - 1
                });
                weight[i as usize] += share;
                i
            })
        })
        .collect();
    let mut dirs: Vec<Vec3> = points.iter().map(|(p, n)| (*p - a.centre).try_normalize().unwrap_or(n.normalize_or(Vec3::Z))).collect();
    if !a.closed {
        spread(&mut dirs, &weight, &ids);
    }
    let centre = (a.centre + b.centre) * 0.5;
    let half: Vec<(Vec3, Vec3)> = dirs
        .par_iter()
        .map(|d| {
            let look = |s: &Seen| if points.len() > 60_000 { s.reach(*d) } else { s.soft_reach(*d) };
            let ((r, s), (q, t)) = (look(&a), look(&b));
            let far = (r + q) * 0.5;
            (centre + *d * far, (*d - (s + t) * 0.5 / far.max(1e-9)).normalize_or(*d))
        })
        .collect();

    let mut mesh = Mesh::default();
    for (t, i) in tris.iter().zip(&ids) {
        for ((p, n), i) in t.iter().zip(i) {
            let (q, m) = half[*i as usize];
            mesh.vertices.push(Vertex { pos: p.extend(1.0).to_array(), normal: n.xyz().normalize_or(m).extend(n.w).to_array() });
            // Markings fade on the way.
            mesh.target.push(Vertex { pos: q.extend(1.0).to_array(), normal: m.extend(0.0).to_array() });
        }
    }
    let mut lines: Vec<[Vec3; 2]> = from.edges.iter().map(|e| e.map(|p| Vec3::from_slice(&p))).collect();
    while let Some([p, q]) = lines.pop() {
        if p.distance_squared(q) > long * long {
            let m = (p + q) * 0.5;
            lines.extend([[p, m], [m, q]]);
        } else if let (Some(i), Some(j)) = (lookup.get(&key(p)), lookup.get(&key(q))) {
            mesh.edges.push([p, q].map(|p| p.extend(1.0).to_array()));
            mesh.edge_target.push([*i, *j].map(|i| half[i as usize].0.extend(1.0).to_array()));
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{Shape, ShapeKind};

    fn mesh(kind: ShapeKind) -> Mesh {
        crate::mesh::build(&Shape { kind, ..Shape::default() }, 100.0).unwrap()
    }

    #[test]
    fn every_shape_can_melt() {
        let ball = mesh(ShapeKind::Sphere);
        for kind in ShapeKind::ALL.iter().filter(|k| **k != ShapeKind::Custom) {
            let own = mesh(*kind);
            for (a, b) in [(&own, &ball), (&ball, &own)] {
                let m = towards(a, b, 400);
                assert_eq!((m.vertices.len(), m.edges.len()), (m.target.len(), m.edge_target.len()), "{kind:?}");
                assert!(m.triangle_count() >= a.triangle_count() && m.edges.len() >= a.edges.len(), "{kind:?}");
                assert!(m.triangle_count() < a.triangle_count() + 1201, "{kind:?}: {}", m.triangle_count());
                for v in &m.target {
                    let (p, n) = (Vec3::from_slice(&v.pos), Vec3::from_slice(&v.normal));
                    assert!(p.is_finite() && p.length() < 2.0 && (n.length() - 1.0).abs() < 1e-3, "{kind:?}: {p} {n}");
                }
            }
        }
    }

    #[test]
    fn gaps_are_known() {
        let wrong: Vec<_> = ShapeKind::ALL.iter().filter(|k| !matches!(k, ShapeKind::Custom | ShapeKind::Text) && Seen::new(&mesh(**k)).closed == k.has_gaps()).collect();
        assert!(wrong.is_empty(), "{wrong:?}");
    }

    #[test]
    fn both_halves_meet() {
        // Corners of a cube reach 1.73 and the ball 1, so half way is 1.37, less
        // what softening takes away.
        let (cube, ball) = (mesh(ShapeKind::Cube), mesh(ShapeKind::Sphere));
        for m in [towards(&cube, &ball, 3000), towards(&ball, &cube, 3000)] {
            let far = |d: Vec3| {
                let v = m.target.iter().max_by(|a, b| Vec3::from_slice(&a.pos).normalize().dot(d).total_cmp(&Vec3::from_slice(&b.pos).normalize().dot(d))).unwrap();
                Vec3::from_slice(&v.pos).length()
            };
            assert!((far(Vec3::X) - 1.0).abs() < 0.05, "{}", far(Vec3::X));
            assert!((1.15..1.37).contains(&far(Vec3::ONE.normalize())), "{}", far(Vec3::ONE.normalize()));
        }
        // A ring gathers into a ball without holes.
        let m = towards(&mesh(ShapeKind::Torus), &ball, 3000);
        for d in around(60) {
            let near = m.target.iter().map(|v| Vec3::from_slice(&v.pos).normalize().dot(d)).fold(-1.0, f32::max);
            assert!(near > 0.93, "{near} towards {d}");
        }
    }
}
