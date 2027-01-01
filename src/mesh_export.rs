//! Writes the current form as real geometry for other 3D tools or printing.

use crate::ifs::Instance;
use crate::mesh::Mesh;
use glam::{Vec3, Vec4};
use std::io::{BufWriter, Write};
use std::path::Path;

/// Each object's mesh with its copies, and the number of its first triangle
/// among those of all meshes. How a triangle scatters depends on that.
pub type Part<'a> = (&'a Mesh, &'a [Instance], u32);
type Parts<'a> = &'a [Part<'a>];

/// Format is taken from the extension: `.stl`, `.obj` or `.ply`.
pub fn save(path: &Path, parts: Parts) -> Result<usize, String> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    if !matches!(ext.as_str(), "stl" | "obj" | "ply") {
        return Err("choose a file name ending in .stl, .obj or .ply".into());
    }
    let count = parts.iter().map(|(m, list, _)| m.triangle_count() * list.len()).sum();
    if count > u32::MAX as usize / 3 {
        return Err("this is too much for one model file".into());
    }
    crate::store::write_with(path, |file| {
        let mut w = BufWriter::with_capacity(1 << 20, file);
        match ext.as_str() {
            "stl" => write_stl(&mut w, parts, count)?,
            "obj" => write_obj(&mut w, parts)?,
            _ => write_ply(&mut w, parts, count)?,
        }
        w.flush()
    })?;
    Ok(count)
}

/// World-space triangles, rewound where a mirrored copy turned them inside out.
fn triangles<'a>(parts: Parts<'a>) -> impl Iterator<Item = ([Vec3; 3], [Vec4; 3])> + 'a {
    parts.iter().flat_map(|(mesh, list, first)| list.iter().map(move |i| (*mesh, i, *first))).flat_map(|(mesh, i, first)| {
        let rows = i.rows.map(Vec4::from);
        let [x, y, z] = rows.map(|r| r.truncate());
        let mirrored = x.dot(y.cross(z)) < 0.0;
        let melted = if mesh.target.is_empty() { 0.0 } else { i.accent[3] };
        mesh.vertices.as_chunks::<3>().0.iter().enumerate().map(move |(n, t)| {
            let p = |k: usize| {
                let v = Vec4::from(t[k].pos);
                let v = if melted > 0.0 { v.lerp(mesh.target[n * 3 + k].pos.into(), melted) } else { v };
                Vec3::new(rows[0].dot(v), rows[1].dot(v), rows[2].dot(v))
            };
            let c = |k: usize| Vec4::from(i.color).lerp(i.accent.into(), t[k].normal[3] * (1.0 - melted));
            let order = if mirrored { [0, 2, 1] } else { [0, 1, 2] };
            (crate::scatter::moved(i, order.map(p), first + n as u32), order.map(c))
        })
    })
}

fn write_stl(w: &mut impl Write, parts: Parts, count: usize) -> std::io::Result<()> {
    let mut header = [0u8; 80];
    header[..12].copy_from_slice(b"IFS Animator");
    w.write_all(&header)?;
    w.write_all(&(count as u32).to_le_bytes())?;
    for (t, _) in triangles(parts) {
        let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
        w.write_all(bytemuck::cast_slice(&[n, t[0], t[1], t[2]]))?;
        w.write_all(&[0, 0])?;
    }
    Ok(())
}

fn write_obj(w: &mut impl Write, parts: Parts) -> std::io::Result<()> {
    writeln!(w, "# IFS Animator")?;
    for (n, (t, c)) in triangles(parts).enumerate() {
        for (p, c) in t.into_iter().zip(c) {
            writeln!(w, "v {} {} {} {:.4} {:.4} {:.4}", p.x, p.y, p.z, c.x, c.y, c.z)?;
        }
        writeln!(w, "f {} {} {}", n * 3 + 1, n * 3 + 2, n * 3 + 3)?;
    }
    Ok(())
}

fn write_ply(w: &mut impl Write, parts: Parts, count: usize) -> std::io::Result<()> {
    write!(
        w,
        "ply\nformat binary_little_endian 1.0\nelement vertex {}\nproperty float x\nproperty float y\nproperty float z\n\
         property uchar red\nproperty uchar green\nproperty uchar blue\nelement face {count}\n\
         property list uchar int vertex_indices\nend_header\n",
        count * 3
    )?;
    for (t, c) in triangles(parts) {
        for (p, c) in t.into_iter().zip(c) {
            let rgb = [c.x, c.y, c.z].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
            w.write_all(bytemuck::bytes_of(&p))?;
            w.write_all(&rgb)?;
        }
    }
    for n in 0..count as i32 {
        w.write_all(&[3])?;
        w.write_all(bytemuck::cast_slice(&[n * 3, n * 3 + 1, n * 3 + 2]))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{FoldMode, Project};

    /// One triangle with a colour of its own at every corner, at 1:1 and mirrored.
    fn painted() -> (Mesh, Vec<Instance>) {
        let corner = |x: f32, y: f32, much: f32| crate::mesh::Vertex { pos: [x, y, 0.5, 1.0], normal: [0.0, 0.0, 1.0, much] };
        let mesh = Mesh { vertices: vec![corner(0.0, 0.0, 0.0), corner(1.0, 0.0, 0.5), corner(0.0, 1.0, 1.0)], ..Mesh::default() };
        let copy = |x: f32| Instance { rows: [[x, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]], color: [1.0, 0.0, 0.0, 1.0], accent: [0.0, 1.0, 0.0, 0.0], left: [1.0, 0.0, 0.0, 0.0], burst: [0.0; 4], middle: [0.0; 4], veer: [0.0; 4], surface: [0.0; 4] };
        (mesh, vec![copy(1.0), copy(-1.0)])
    }

    #[test]
    fn obj_has_one_colour_for_every_corner() {
        let (mesh, list) = painted();
        let mut out = Vec::new();
        write_obj(&mut out, &[(&mesh, &list[..], 0)]).unwrap();
        let text = String::from_utf8(out).unwrap();
        let rows: Vec<Vec<f32>> = text.lines().filter_map(|l| l.strip_prefix("v ")).map(|l| l.split(' ').map(|n| n.parse().unwrap()).collect()).collect();
        let [a, b, c] = [[0.0, 0.0, 0.5, 1.0, 0.0, 0.0], [1.0, 0.0, 0.5, 0.5, 0.5, 0.0], [0.0, 1.0, 0.5, 0.0, 1.0, 0.0]];
        let mut mirrored = b;
        mirrored[0] = -1.0;
        assert_eq!(rows, [a, b, c, a, c, mirrored]);
        assert_eq!(text.lines().filter(|l| l.starts_with("f ")).collect::<Vec<_>>(), ["f 1 2 3", "f 4 5 6"]);
    }

    #[test]
    fn pieces_fly_as_they_do_on_screen() {
        let (mesh, mut list) = painted();
        list.iter_mut().for_each(|i| (i.burst, i.middle) = ([0.6, 8.0, 2.0, 0.0], [0.0, 0.0, 0.0, 0.5]));
        // The screen counts the triangles of all meshes in a row.
        for first in [0, 4711] {
            let saved: Vec<_> = triangles(&[(&mesh, &list[..], first)]).map(|t| t.0).collect();
            let place = [Vec3::new(0.0, 0.0, 0.5), Vec3::new(1.0, 0.0, 0.5), Vec3::new(0.0, 1.0, 0.5)];
            assert_eq!(saved[0], crate::scatter::moved(&list[0], place, first));
        }
    }

    #[test]
    fn mirrored_copies_stay_solid() {
        let mut p = Project::default();
        p.shape.fold_mode = FoldMode::Mirror;
        p.transform.add_x = 3.0;
        p.transform.iterations = 2.0;
        let mesh = crate::mesh::build(&p.shape, 100.0).unwrap();
        let list = crate::ifs::build(&p, &crate::timeline::pose_at(&p, 0), &[12]).list;
        let volume: f32 = triangles(&[(&mesh, &list[..], 0)]).map(|(t, _)| t[0].dot(t[1].cross(t[2])) / 6.0).sum();
        // Two cubes of side 2 and two scaled by 0.9.
        assert!((volume - (16.0 + 16.0 * 0.729)).abs() < 1e-2, "{volume}");

        let path = std::env::temp_dir().join(format!("ifs-animator-test-{}.stl", std::process::id()));
        assert_eq!(save(&path, &[(&mesh, &list[..], 0)]).unwrap(), 48);
        assert_eq!(std::fs::metadata(&path).unwrap().len(), 84 + 48 * 50);
        assert_eq!(crate::mesh::import(&path).unwrap().tris.len(), 48);
        std::fs::remove_file(&path).unwrap();
    }
}
