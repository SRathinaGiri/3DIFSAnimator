//! Renders on the real GPU and checks pixels. Skipped where there is none.

use ifs_animator::project::*;
use ifs_animator::render::{Gpu, Image, Options, Renderer, output_size};
use ifs_animator::timeline::pose_at;

const OPTS: Options = Options { width: 320, height: 180, quality: 100.0, supersample: true, transparent: false };

fn renderer() -> Option<Renderer> {
    Gpu::headless().map(Renderer::new).map_err(|e| eprintln!("skipped: {e}")).ok()
}

fn shot(r: &mut Renderer, p: &Project, o: Options) -> Image {
    r.render(p, &pose_at(p, 0), &o).unwrap();
    r.read().unwrap()
}

fn px(i: &Image, x: u32, y: u32) -> [u8; 4] {
    let at = ((y * i.width + x) * 4) as usize;
    i.rgba[at..at + 4].try_into().unwrap()
}

/// One big flat-lit cube: ambient 1 and no lights, so its colour is exact.
fn plain() -> Project {
    let mut p = Project::default();
    p.transform = Transform { iterations: 1.0, ..Transform::default() };
    p.view.show_floor = false;
    p.view.background_color = [10, 20, 30];
    p.material = Material { hollow: false, alpha: 100.0, color: [200, 100, 50], ambient: 1.0, diffuse: 0.0, ..Material::default() };
    p.camera.distance = 5.0;
    p
}

#[test]
fn colours_are_exact() {
    let Some(mut r) = renderer() else { return };
    let mut p = plain();
    let i = shot(&mut r, &p, OPTS);
    assert_eq!((i.width, i.height), (320, 180));
    assert_eq!(px(&i, 160, 90), [200, 100, 50, 255]);
    assert_eq!(px(&i, 2, 2), [10, 20, 30, 255]);

    let clear = shot(&mut r, &p, Options { transparent: true, ..OPTS });
    assert_eq!(px(&clear, 2, 2)[3], 0);
    assert_eq!(px(&clear, 160, 90), [200, 100, 50, 255]);

    // Two half-opaque walls over the background, blended in order.
    p.material.alpha = 50.0;
    let i = shot(&mut r, &p, OPTS);
    let want = [200.0f32, 100.0, 50.0].iter().zip([10.0, 20.0, 30.0]).map(|(c, b)| c * 0.75 + b * 0.25);
    for (got, want) in px(&i, 160, 90).iter().zip(want) {
        assert!((*got as f32 - want).abs() <= 2.0, "{got} vs {want}");
    }
}

#[test]
fn far_copies_never_cover_near_ones() {
    let Some(mut r) = renderer() else { return };
    let mut p = plain();
    // A red cube in front of a blue one, along the view direction.
    p.camera = Camera { azimuth: 0.0, elevation: 0.0, distance: 10.0, ..Camera::default() };
    p.transform.iterations = 2.0;
    p.transform.add_x = -4.0;
    p.material.gradient_enabled = true;
    (p.material.gradient_left, p.material.gradient_right) = ([255, 0, 0], [0, 0, 255]);
    for alpha in [100.0, 99.0] {
        p.material.alpha = alpha;
        let c = px(&shot(&mut r, &p, OPTS), 160, 90);
        assert!(c[0] > 240 && c[2] < 10, "alpha {alpha}: {c:?}");
    }
}

#[test]
fn stereo_layouts() {
    let Some(mut r) = renderer() else { return };
    let mut p = plain();
    p.view.stereo_offaxis = false;
    p.view.stereo_window = 10.0; // 16 px at this size
    let expect = [
        (ViewMode::Mono, (320, 180)), (ViewMode::Cross, (608, 180)), (ViewMode::Parallel, (608, 180)),
        (ViewMode::HalfSbs, (304, 180)), (ViewMode::OverUnder, (304, 360)), (ViewMode::Anaglyph, (288, 180)), (ViewMode::Interlaced, (288, 180)),
    ];
    for (mode, size) in expect {
        p.view.mode = mode;
        assert_eq!(output_size(&p.view, 320, 180), size, "{mode:?}");
        let i = shot(&mut r, &p, OPTS);
        assert_eq!((i.width, i.height), size, "{mode:?}");
        // Cropping must leave no black strip at the sides.
        assert_eq!(px(&i, 0, 5)[1], 20, "{mode:?} left edge");
        assert_eq!(px(&i, i.width - 1, 5)[1], 20, "{mode:?} right edge");
    }
}

#[test]
fn window_shift_and_offaxis_agree() {
    // Shifting the projection must move each eye exactly as shifting the image does.
    let Some(mut r) = renderer() else { return };
    let mut p = plain();
    p.view.mode = ViewMode::Parallel;
    p.view.stereo_window = 10.0;
    p.view.stereo_crop_enabled = false;
    let mut centres = vec![];
    for offaxis in [false, true] {
        p.view.stereo_offaxis = offaxis;
        let i = shot(&mut r, &p, OPTS);
        assert_eq!(i.width, 640);
        for eye in 0..2 {
            let hits: Vec<u32> = (0..320).filter(|x| px(&i, eye * 320 + x, 90)[0] > 150).collect();
            centres.push((hits[0] + hits[hits.len() - 1]) as i32);
        }
    }
    assert!((centres[0] - centres[2]).abs() <= 2 && (centres[1] - centres[3]).abs() <= 2, "{centres:?}");
    // Parallel cameras: the left eye sees the object further right.
    p.view.stereo_window = 0.0;
    let i = shot(&mut r, &p, OPTS);
    let first = |eye: u32| (0..320).find(|x| px(&i, eye * 320 + x, 90)[0] > 150).unwrap();
    assert!(first(0) > first(1));
}

#[test]
fn stereo_frame_lines() {
    let Some(mut r) = renderer() else { return };
    let mut p = plain();
    p.view.mode = ViewMode::Parallel;
    p.view.stereo_border_enabled = true;
    p.view.stereo_border_thickness = 5.0; // 9 px: white, black, white
    let i = shot(&mut r, &p, OPTS);
    let row: Vec<u8> = [1, 4, 7, 12].iter().map(|x| px(&i, *x, 90)[0]).collect();
    assert_eq!(row, [255, 0, 255, 10]);
}

#[test]
fn every_scene_draws_something() {
    let Some(mut r) = renderer() else { return };
    for s in ifs_animator::presets::STARTERS {
        let mut p = ifs_animator::presets::starter(s.name).unwrap();
        p.view.show_floor = false;
        let i = shot(&mut r, &p, Options { transparent: true, ..OPTS });
        let drawn = i.rgba.chunks(4).filter(|c| c[3] > 20).count() as f32 / (320.0 * 180.0);
        assert!(drawn > 0.02, "{} fills only {drawn}", s.name);
    }
}

#[test]
fn many_copies_use_simpler_meshes() {
    let Some(mut r) = renderer() else { return };
    let mut p = plain();
    p.shape.kind = ShapeKind::Sphere;
    let full = r.render(&p, &pose_at(&p, 0), &OPTS).unwrap();
    assert_eq!(full.triangles, 1280);
    p.shape.structure = StructureKind::Menger;
    p.shape.structure_depth = 3;
    let s = r.render(&p, &pose_at(&p, 0), &OPTS).unwrap();
    assert_eq!(s.instances, 8000);
    assert!(!s.limited && s.triangles <= 4_000_000, "{s:?}");
    // Back to one copy, back to full detail.
    p.shape.structure = StructureKind::None;
    assert_eq!(r.render(&p, &pose_at(&p, 0), &OPTS).unwrap().triangles, 1280);
}

#[test]
fn every_object_draws_its_own_mesh() {
    let Some(mut r) = renderer() else { return };
    let mut p = plain();
    p.camera = Camera { azimuth: 0.0, elevation: 0.0, distance: 10.0, ..Camera::default() };
    // A flat tile seen edge-on in the middle, a cube standing to one side.
    p.shape.kind = ShapeKind::Plane;
    p.shape.size_z = 0.01;
    let cube = Shape { size_y: 3.0, ..Shape::default() };
    p.add_object(Object { parent: None, size: 1.0, position: [0.0, 3.0, 0.0], own_colors: true, colors: [[0, 200, 0]; 3], shape: cube, ..Object::default() });
    let green = |i: &Image| (0..i.width * i.height).filter(|n| { let c = px(i, n % i.width, n / i.width); c[1] > 60 && c[0] < 40 }).count();
    // The cube's face covers 3 x 2 units at 9 units from the camera.
    let unit = 180.0 / (2.0 * (30f32.to_radians()).tan() * 9.0);
    let face = 3.0 * 2.0 * unit * unit;
    for alpha in [100.0, 60.0] {
        p.material.alpha = alpha;
        let n = green(&shot(&mut r, &p, OPTS)) as f32;
        assert!(n > face * 0.95 && n < face * 1.3, "alpha {alpha}: {n} pixels, face {face}");
    }
    p.material.alpha = 100.0;
    p.material.hollow = true;
    let n = green(&shot(&mut r, &p, OPTS)) as f32;
    assert!(n > 100.0 && n < face * 0.5, "wire: {n}");
    p.objects[0].visible = false;
    assert_eq!(green(&shot(&mut r, &p, OPTS)), 0);
}
