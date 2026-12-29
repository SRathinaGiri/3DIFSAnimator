//! Draws contact sheets for looking at, on request:
//! `cargo test --test gallery -- --ignored`, with GALLERY set to a folder.

use ifs_animator::{export, presets, project::*, render::*, timeline};

fn sheet(name: &str, scenes: Vec<Project>) {
    let dir = std::env::var("GALLERY").expect("GALLERY names a folder");
    let mut r = Renderer::new(Gpu::headless().unwrap());
    for (i, mut p) in scenes.into_iter().enumerate() {
        (p.view.render_width, p.view.render_height, p.view.show_floor) = (400.0, 300.0, false);
        p.sanitize();
        p.camera = presets::frame(&p, &p.camera);
        r.render(&p, &timeline::pose_at(&p, 0), &export::options(&p)).unwrap();
        export::write_png(&std::path::Path::new(&dir).join(format!("{name}{i:02}.png")), &r.read().unwrap()).unwrap();
    }
}

fn base() -> Project {
    let mut p = Project::default();
    p.transform = Transform { iterations: 1.0, ..Transform::default() };
    presets::apply_material(&mut p.material, presets::MATERIALS.iter().find(|m| m.name == "Porcelain").unwrap());
    presets::use_palette(&mut p.material, "Sunset");
    p
}

#[test]
#[ignore = "writes pictures"]
fn new_shapes() {
    let from = ShapeKind::ALL.iter().position(|k| *k == ShapeKind::Skull).unwrap();
    let kinds = &ShapeKind::ALL[from..ShapeKind::ALL.len() - 1];
    sheet("shape", kinds.iter().map(|k| { let mut p = base(); p.shape.kind = *k; p }).collect());
}

#[test]
#[ignore = "writes pictures"]
fn equations() {
    let mut scenes = vec![];
    for (kind, c) in [StructureKind::Apollonian, StructureKind::Hopf, StructureKind::Lorenz, StructureKind::Aizawa, StructureKind::Thomas, StructureKind::Halvorsen]
        .map(|k| (k, [0.0; 3])).into_iter().chain(presets::JULIA_CONSTANTS.iter().map(|c| (StructureKind::Julia, c.1)))
    {
        let mut p = base();
        p.shape = Shape { kind: ShapeKind::Sphere, structure: kind, structure_depth: 9, julia_c: c, size_x: 5.0, size_y: 5.0, size_z: 5.0, ..Shape::default() };
        p.material.gradient_source = ColorSource::Depth;
        p.camera.elevation = if kind == StructureKind::Julia { 65.0 } else { 20.0 };
        scenes.push(p);
    }
    sheet("eq", scenes);
}

#[test]
#[ignore = "writes pictures"]
fn warps() {
    let mut scenes = vec![];
    for each in [false, true] {
        for warp in &Warp::ALL[1..] {
            let mut p = base();
            p.shape = Shape { kind: ShapeKind::RoundedCube, structure: StructureKind::Menger, structure_depth: 2, size_x: 4.0, size_y: 4.0, size_z: 4.0, warp: *warp, faces: 60.0, ..Shape::default() };
            p.transform.warp = 1.0;
            if each {
                p.shape = Shape { kind: ShapeKind::Sphere, warp: *warp, warp_each: true, ..Shape::default() };
                p.transform = Transform { scale_x: 0.95, scale_y: 0.95, scale_z: 0.95, rotate_z: 20.0, rotate_x: 5.0, add_x: 1.2, iterations: 60.0, warp: 0.5, ..Transform::default() };
            }
            scenes.push(p);
        }
    }
    sheet("warp", scenes);
}

#[test]
#[ignore = "writes pictures"]
fn julia_layers() {
    let mut scenes = vec![];
    for (c, twist) in [([-0.4, 0.6, 0.0], 3.0), ([-0.8, 0.156, 0.0], 1.5), ([0.285, 0.01, 0.0], 5.0), ([-0.123, 0.745, 0.0], 4.0)] {
        let mut p = base();
        p.shape = Shape { kind: ShapeKind::Sphere, structure: StructureKind::Julia, structure_depth: 9, julia_c: c, size_x: 5.0, size_y: 5.0, size_z: 5.0, ..Shape::default() };
        p.transform = Transform { twist, add_z: 0.09, scale_x: 0.985, scale_y: 0.985, scale_z: 0.985, iterations: 40.0, ..Transform::default() };
        p.camera.elevation = 35.0;
        scenes.push(p);
    }
    sheet("zlayer", scenes);
}
