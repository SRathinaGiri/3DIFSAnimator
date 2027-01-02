//! Renders on the real GPU and checks pixels. Skipped where there is none.

use ifs_animator::export::{self, Format, Job, Progress, Replace};
use ifs_animator::project::*;
use ifs_animator::render::{Gpu, Image, Options, Renderer, output_size};
use ifs_animator::timeline::pose_at;

const OPTS: Options = Options { width: 320, height: 180, quality: 100.0, supersample: true, transparent: false, draft: false };

/// One card for all tests, like in the app. Drivers have crashed when many
/// connections were opened at the same moment.
fn renderer() -> Option<Renderer> {
    static GPU: std::sync::OnceLock<Result<std::sync::Arc<Gpu>, String>> = std::sync::OnceLock::new();
    let system = std::env::var("IFS_GRAPHICS").ok().map(|s| ifs_animator::graphics::System::parse(&s).expect("IFS_GRAPHICS names no system"));
    let gpu = GPU.get_or_init(|| Gpu::headless(system)).clone();
    // Where a graphics card is expected, passing without one would mislead.
    if let (Err(e), true) = (&gpu, std::env::var_os("IFS_NEED_GPU").is_some()) {
        panic!("no graphics card: {e}");
    }
    gpu.map(Renderer::new).map_err(|e| eprintln!("skipped: {e}")).ok()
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

#[test]
fn blur_softens_only_what_it_should() {
    let Some(mut r) = renderer() else { return };
    let soft = |r: &mut Renderer, p: &Project, frame: u32| {
        r.render_blurred(p, &pose_at(p, frame), &OPTS, usize::MAX).unwrap();
        r.read().unwrap()
    };
    // Pixels between the colours of the cube and of the background.
    let between = |i: &Image| i.rgba.chunks(4).filter(|c| (20..190).contains(&c[0])).count();
    let mut p = plain();
    // A flat face at the distance the camera looks at.
    p.shape.size_x = 0.001;
    (p.camera.azimuth, p.camera.elevation) = (0.0, 0.0);
    let sharp = shot(&mut r, &p, OPTS);
    p.view.blur.lens = 1.0;
    let focused = soft(&mut r, &p, 0);
    // Not every graphics system can add up light exactly.
    let off = px(&focused, 160, 90).iter().zip([200u8, 100, 50, 255]).map(|(a, b)| a.abs_diff(b)).max().unwrap();
    assert!(off <= if std::env::var("IFS_GRAPHICS").is_ok_and(|g| g == "gl") { 2 } else { 0 }, "{off}");
    assert!(between(&focused) < between(&sharp) + 900, "{} {}", between(&focused), between(&sharp));
    p.view.blur.focus = 0.5;
    assert!(between(&soft(&mut r, &p, 0)) > between(&focused) * 4);

    // Only what moves is smeared, and the last frame has nowhere to go.
    p.view.blur = Blur { motion: 1.0, ..Blur::default() };
    p.animation.fps = 4.0;
    let still = soft(&mut r, &p, 0);
    p.keyframes.items[0].config.camera_motion.pan_y = 4.0;
    assert!(between(&soft(&mut r, &p, 1)) > between(&still) * 4);
    assert!(between(&soft(&mut r, &p, 3)) < between(&still) * 2);

    // Both eyes, see-through background and glow go through the same steps.
    p.view.mode = ViewMode::Parallel;
    p.material.glow = 0.5;
    r.render_blurred(&p, &pose_at(&p, 1), &Options { transparent: true, ..OPTS }, 9).unwrap();
    let i = r.read().unwrap();
    assert_eq!((i.width, px(&i, 0, 0)[3] < 40), (640, true));
}

#[test]
fn copies_melt_into_another_shape() {
    let Some(mut r) = renderer() else { return };
    let becomes = |kind| Keyframe { duration: 1.0, easing: Easing::Linear, config: KeyframeConfig { transform: Transform { becomes: Some(kind), ..Transform::default() }, ..KeyframeConfig::default() } };
    let mut p = plain();
    p.animation.fps = 24.0;
    p.keyframes.items = vec![becomes(ShapeKind::Sphere), becomes(ShapeKind::Torus)];
    p.sanitize();
    let mut covered = |p: &Project, frame: u32| {
        r.render(p, &pose_at(p, frame), &OPTS).unwrap();
        let i = r.read().unwrap();
        (i.rgba.chunks(4).filter(|c| c[0] > 100).count() as f32, i.rgba, r.parts().iter().map(|(m, l, _)| m.triangle_count() * l.len()).sum::<usize>())
    };
    let plainly = |kind| Project { shape: Shape { kind, ..Shape::default() }, ..plain() };
    // Both ends and the stop on the way are exactly the shapes themselves.
    for (frame, kind) in [(0, ShapeKind::Cube), (24, ShapeKind::Sphere), (47, ShapeKind::Torus)] {
        let (a, b) = (covered(&p, frame), covered(&plainly(kind), 0));
        assert!(a.1 == b.1 && a.2 == b.2, "{kind:?}");
    }
    // Nothing jumps on the way, not even where one shape takes over.
    let sizes: Vec<f32> = (0..48).map(|f| covered(&p, f).0).collect();
    for (f, w) in sizes.windows(2).enumerate() {
        assert!((w[0] - w[1]).abs() < sizes[0] * 0.05, "frame {f}: {sizes:?}");
    }
}

#[test]
fn copies_scatter_and_gather() {
    let Some(mut r) = renderer() else { return };
    let step = |scatter, becomes| Keyframe { duration: 1.0, easing: Easing::Linear, config: KeyframeConfig { transform: Transform { scatter, becomes, ..Transform::default() }, ..KeyframeConfig::default() } };
    for way in ScatterWay::ALL {
        let mut p = plain();
        p.animation.fps = 12.0;
        p.transform.flies = Some(Scatter { way: *way, ..Scatter::default() });
        p.camera.distance = 9.0;
        p.keyframes.items = vec![step(1.0, None), step(-1.0, Some(ShapeKind::Sphere))];
        p.sanitize();
        let mut at = |p: &Project, frame: u32| {
            r.render(p, &pose_at(p, frame), &OPTS).unwrap();
            let solid: usize = r.parts().iter().map(|(_, l, _)| l.len()).sum();
            (r.read().unwrap(), solid)
        };
        let whole = |kind| Project { shape: Shape { kind, ..Shape::default() }, camera: p.camera, ..plain() };
        for (frame, kind) in [(0, ShapeKind::Cube), (23, ShapeKind::Sphere)] {
            assert!(at(&p, frame).0.rgba == at(&whole(kind), 0).0.rgba, "{way:?} {kind:?}");
        }
        // The first pieces leave without the rest changing.
        let count = |i: &Image| i.rgba.chunks(4).filter(|c| c[0] > 60).count() as f32;
        let full = count(&at(&p, 0).0);
        let near = count(&at(&p, 1).0);
        assert!((near - full).abs() < full * 0.1, "{way:?}: {near} of {full}");
        // Dust is thin, and reaches further than the cube did.
        let dust = at(&p, 12).0;
        let wide = |i: &Image| (0..320).filter(|x| (0..180).any(|y| px(i, *x, y)[0] > 60)).count();
        assert!(count(&dust) > 100.0 && wide(&dust) > wide(&at(&p, 0).0), "{way:?}: {} {}", count(&dust), wide(&dust));
    }
}

/// One object scatters in one way, gathers, and scatters in another.
#[test]
fn forms_fade_over_what_is_behind_them() {
    let Some(mut r) = renderer() else { return };
    // A green cube in front of a red wall, fading away in a second.
    let scene = |surface: Surface, shadows: bool| {
        let mut p = plain();
        p.shape.surface = surface;
        p.material.shadows.on = shadows;
        p.objects = vec![Object { parent: None, position: [-6.0, 0.0, 0.0], own_colors: true, colors: [[200, 0, 0]; 3], ..Object::default() }];
        let wall = &mut p.objects[0].shape;
        (wall.kind, wall.size_x, wall.size_y, wall.size_z) = (ShapeKind::Cube, 0.2, 40.0, 40.0);
        p.camera = Camera { azimuth: 0.0, elevation: 0.0, center_x: 0.0, center_y: 0.0, center_z: 0.0, ..p.camera };
        p.keyframes.items = vec![Keyframe { duration: 1.0, easing: Easing::Linear, ..Keyframe::default() }];
        p.sanitize();
        p.set_exit(0, 0, Some(Passage { fade: true, ..Passage::CUT }));
        p
    };
    let mut at = |p: &Project, s: f32| {
        r.render(p, &ifs_animator::timeline::pose_between(p, s * (ifs_animator::timeline::total_frames(p) - 1) as f32), &OPTS).unwrap();
        px(&r.read().unwrap(), 160, 90)
    };
    for (surface, shadows) in [(Surface::default(), false), (Surface::default(), true), (Surface { look: Look::Mirror, clear: 0.5, ..Surface::default() }, false)] {
        let p = scene(surface, shadows);
        let [whole, half, gone] = [0.0, 0.5, 0.9995].map(|s| at(&p, s).map(f32::from));
        // Half of each, and nothing of its own inside.
        for c in 0..3 {
            assert!((half[c] - (whole[c] + gone[c]) * 0.5).abs() < 4.0, "{surface:?} {shadows}: {whole:?} {half:?} {gone:?}");
        }
        assert!((whole[1] - gone[1]).abs() > 20.0, "{whole:?} {gone:?}");
    }
    // Lines fade as well.
    let mut p = scene(Surface::default(), false);
    p.material.hollow = true;
    let lit = |i: &Image| i.rgba.iter().map(|v| *v as u64).sum::<u64>();
    let mut sum = |s: f32| {
        p.objects[0].visible = false;
        r.render(&p, &ifs_animator::timeline::pose_between(&p, s * (ifs_animator::timeline::total_frames(&p) - 1) as f32), &OPTS).unwrap();
        lit(&r.read().unwrap())
    };
    let [whole, half, gone] = [0.0, 0.5, 1.0].map(&mut sum);
    assert!(whole > half && half > gone, "{whole} {half} {gone}");
}

#[test]
fn every_move_scatters_in_its_own_way() {
    let Some(mut r) = renderer() else { return };
    let flies = |way| Some(Scatter { way, reach: 0.9, grain: 0.8 });
    let step = |scatter, flies| Keyframe { duration: 1.0, easing: Easing::Linear, config: KeyframeConfig { transform: Transform { scatter, flies, ..Transform::default() }, ..KeyframeConfig::default() } };
    let scene = |moves: Vec<Keyframe>| {
        let mut p = plain();
        p.animation.fps = 12.0;
        p.camera.distance = 9.0;
        p.material.gradient_cycles = 0.0;
        p.keyframes.items = moves;
        p.sanitize();
        p
    };
    let mut at = |p: &Project, frame: u32| {
        r.render(p, &pose_at(p, frame), &OPTS).unwrap();
        r.read().unwrap().rgba
    };
    use ScatterWay::*;
    let (up, down, stay) = (1.0, -1.0, 0.0);
    let mixed = scene(vec![step(up, flies(Burst)), step(down, None), step(up, flies(Fall)), step(down, None)]);
    let one = |way| scene(vec![step(up, flies(way)), step(down, None), step(up, None), step(down, None)]);
    for (frame, way) in [(8, Burst), (14, Burst), (32, Fall), (38, Fall)] {
        assert!(at(&mixed, frame) == at(&one(way), frame), "frame {frame} is not {way:?}");
    }
    assert!(at(&one(Burst), 32) != at(&one(Fall), 32));
    // Changed in the air: no jump where the change begins or ends.
    let veers = scene(vec![step(up, flies(Burst)), step(stay, flies(Wind)), step(stay, None)]);
    let differ = |a: &[u8], b: &[u8]| a.chunks(4).zip(b.chunks(4)).filter(|(a, b)| a[0].abs_diff(b[0]) > 40).count();
    let frames: Vec<Vec<u8>> = (11..=26).map(|f| at(&veers, f)).collect();
    let steps: Vec<usize> = frames.windows(2).map(|w| differ(&w[0], &w[1])).collect();
    let whole = differ(&frames[1], &frames[13]);
    assert!(whole > 200, "the ways look alike: {whole}");
    assert!(steps.iter().all(|s| *s < whole), "a jump: {steps:?} of {whole}");
}

/// A thin wall in front of the camera, with a red cube behind the camera.
#[test]
fn a_form_turns_into_glass_without_a_leap() {
    let Some(mut r) = renderer() else { return };
    for look in [Look::Mirror, Look::Glass] {
        let mut p = wall(Surface::default());
        // Lamps on it too.
        (p.material.diffuse, p.material.specular, p.material.ambient) = (0.6, 1.0, 0.3);
        p.keyframes.items = vec![Keyframe { duration: 1.0, easing: Easing::Linear, ..Keyframe::default() }; 2];
        p.sanitize();
        p.step_mut(0, 1).surface = Some(Surface { look, ..Surface::default() });
        let second = p.animation.fps;
        let mut at = |s: f32| {
            r.render(&p, &ifs_animator::timeline::pose_between(&p, s * second), &OPTS).unwrap();
            r.read().unwrap().rgba
        };
        let [before, began, done] = [0.9, 1.0005, 1.95].map(&mut at);
        let apart = |a: &[u8], b: &[u8]| a.iter().zip(b).map(|(a, b)| a.abs_diff(*b) as u32).max().unwrap();
        assert!(apart(&before, &began) < 8, "{look:?}: {}", apart(&before, &began));
        assert!(apart(&before, &done) > 40, "{look:?}");
    }
}

fn wall(surface: Surface) -> Project {
    let mut p = plain();
    p.camera = Camera { azimuth: 0.0, elevation: 0.0, distance: 6.0, ..Camera::default() };
    p.material.surroundings = 0.0;
    p.material.color = [0, 0, 255];
    p.shape.size_x = 0.2;
    p.shape.surface = surface;
    let mut o = Object { parent: None, size: 1.0, position: [14.0, 0.0, 0.0], own_colors: true, colors: [[255, 0, 0]; 3], ..Object::default() };
    (o.shape.size_x, o.shape.size_y, o.shape.size_z) = (2.0, 6.0, 6.0);
    p.add_object(o);
    p.objects[0].transform.iterations = 1.0;
    p
}

#[test]
fn mirrors_show_what_is_behind_the_camera() {
    let Some(mut r) = renderer() else { return };
    let mut p = wall(Surface { look: Look::Mirror, clear: 1.0, tint: 0.0, ..Surface::default() });
    let c = px(&shot(&mut r, &p, OPTS), 160, 90);
    assert!(c[0] > 250 && c[1] < 5 && c[2] < 5, "{c:?}");
    // Dyed blue nothing of the red is left.
    p.shape.surface.tint = 1.0;
    let c = px(&shot(&mut r, &p, OPTS), 160, 90);
    assert!(c[0] < 5 && c[2] < 5, "{c:?}");
    // Half a mirror keeps half of its own colour.
    p.shape.surface = Surface { clear: 0.5, tint: 0.0, ..p.shape.surface };
    let c = px(&shot(&mut r, &p, OPTS), 160, 90);
    assert!(c[0].abs_diff(127) < 4 && c[2].abs_diff(127) < 4, "{c:?}");
    // It is found where a melting or turned copy really is.
    p.shape.surface.clear = 1.0;
    p.objects[0].turn = [0.0, 0.0, 180.0];
    p.keyframes.items = vec![Keyframe::default()];
    p.keyframes.items[0].config.objects = vec![Transform { becomes: Some(ShapeKind::Sphere), ..Transform::default() }];
    r.render(&p, &pose_at(&p, 12), &OPTS).unwrap();
    let c = px(&r.read().unwrap(), 160, 90);
    assert!(c[0] > 250 && c[2] < 5, "{c:?}");
}

#[test]
fn glass_that_does_not_bend_is_not_seen() {
    let Some(mut r) = renderer() else { return };
    let mut p = wall(Surface { look: Look::Glass, clear: 1.0, tint: 0.0, bend: 1.0, rainbow: 0.0 });
    p.objects[0].position = [-6.0, 0.7, 0.4];
    // Several bodies, side by side and into each other.
    p.transform = Transform { iterations: 4.0, add_x: 0.2, add_y: 0.05, ..Transform::default() };
    let mut without = p.clone();
    without.hide_main = true;
    for transparent in [false, true] {
        let o = Options { transparent, supersample: false, ..OPTS };
        let (a, b) = (shot(&mut r, &p, o), shot(&mut r, &without, o));
        let differ = a.rgba.chunks(4).zip(b.rgba.chunks(4)).filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 6)).count();
        // Edges of what lies behind are not smoothed through glass.
        assert!(differ < 320 * 180 / 80, "{differ} pixels differ");
    }
    // And one that bends moves what is behind it.
    p.shape.surface.bend = 1.6;
    p.shape.kind = ShapeKind::Sphere;
    p.shape.size_x = 2.0;
    p.transform.iterations = 1.0;
    let (a, b) = (shot(&mut r, &p, OPTS), shot(&mut r, &without, OPTS));
    assert!(a.rgba.chunks(4).zip(b.rgba.chunks(4)).filter(|(a, b)| a[0].abs_diff(b[0]) > 60).count() > 500);
}

/// A plate seen from above, a cube over its middle, and one lamp high above.
fn shelter(surface: Surface) -> Project {
    let mut p = plain();
    p.camera = Camera { azimuth: 0.0, elevation: 60.0, distance: 14.0, ..Camera::default() };
    p.material.color = [200, 200, 200];
    (p.material.ambient, p.material.diffuse) = (0.0, 3.0);
    p.material.lights.iter_mut().for_each(|l| l.enabled = false);
    p.material.lights[0] = Light { enabled: true, color: [255; 3], position: [0.0, 0.0, 10.0] };
    p.material.shadows = Shadows { on: true, softness: 0.0, corners: 0.0, ..Shadows::default() };
    (p.shape.size_x, p.shape.size_y, p.shape.size_z) = (12.0, 12.0, 0.2);
    let mut o = Object { parent: None, size: 1.0, position: [0.0, 0.0, 5.0], ..Object::default() };
    (o.shape.size_x, o.shape.size_y, o.shape.size_z) = (1.6, 1.6, 0.4);
    o.shape.surface = surface;
    p.add_object(o);
    p.objects[0].transform.iterations = 1.0;
    p
}

#[test]
fn shadows_fall_where_light_is_kept_away() {
    let Some(mut r) = renderer() else { return };
    let mut p = shelter(Surface::default());
    // The middle of the plate, hidden from the lamp but not from the camera.
    let at = |r: &mut Renderer, p: &Project| px(&shot(r, p, OPTS), 160, 90)[0] as f32;
    let dark = at(&mut r, &p);
    p.material.shadows.strength = 0.5;
    let half = at(&mut r, &p);
    p.material.shadows.on = false;
    let lit = at(&mut r, &p);
    assert!(dark < 2.0 && lit > 60.0 && (half - lit / 2.0).abs() < 3.0, "{dark} {half} {lit}");
    // Beside it nothing changes.
    p.material.shadows = Shadows { on: true, softness: 0.0, corners: 0.0, ..Shadows::default() };
    let with = shot(&mut r, &p, OPTS);
    p.material.shadows.on = false;
    let without = shot(&mut r, &p, OPTS);
    assert_eq!(px(&with, 100, 120), px(&without, 100, 120));
    // Glass lets light through, dyed; a soft shadow is still dark in its middle.
    let mut g = shelter(Surface { look: Look::Glass, clear: 1.0, tint: 0.0, ..Surface::default() });
    let through = at(&mut r, &g);
    assert!(through > lit * 0.4 && through <= lit, "{through} of {lit}");
    g.objects[0].shape.surface = Surface::default();
    g.material.shadows.softness = 0.1;
    assert!(at(&mut r, &g) < lit * 0.2);
}

/// Opening the patterns of such words once reset the graphics card, as a single
/// tile took it half a minute.
#[test]
fn glass_over_glass_is_given_up_in_time() {
    // Without a graphics card, Windows never gets such glass with shadows ready.
    if std::env::var("IFS_GRAPHICS").is_ok_and(|g| g == "software") {
        return;
    }
    let Some(mut r) = renderer() else { return };
    let mut p = Project::default();
    p.shape = Shape { kind: ShapeKind::Text, text: Lettering { says: "2027".into(), ..Lettering::default() }, surface: Surface { look: Look::Glass, clear: 0.94, ..Surface::default() }, ..Shape::default() };
    (p.shape.size_x, p.shape.size_y, p.shape.size_z) = (7.8, 7.8, 7.8);
    p.material.hollow = false;
    p.material.shadows.on = true;
    p.transform = Transform { iterations: 8.0, add_x: 1.3, ..Transform::default() };
    p.camera = ifs_animator::presets::frame(&p, &Camera { elevation: 10.0, azimuth: -72.0, ..Camera::default() });
    let o = Options { supersample: true, draft: true, ..OPTS };
    let pose = pose_at(&p, 0);
    // Get everything ready first, which takes its own time.
    r.patience = 1.0;
    r.render(&p, &pose, &o).unwrap();
    r.patience = 400.0;
    let began = std::time::Instant::now();
    let slow = r.render(&p, &pose, &o).unwrap().too_slow;
    assert!(!slow || began.elapsed().as_secs_f32() < 5.0, "{:?}", began.elapsed());
    // The card still works, and without the glass there is a picture at once.
    r.plain = true;
    assert!(!r.render(&p, &pose, &o).unwrap().too_slow);
    let i = r.read().unwrap();
    assert!(i.rgba.chunks(4).any(|c| c[..3] != i.rgba[..3]));
}

#[test]
fn the_ground_shows_shadows_alone() {
    let Some(mut r) = renderer() else { return };
    let mut p = shelter(Surface::default());
    p.hide_main = true;
    p.material.ground = Ground { seen: GroundLook::Shadows, height: 0.0, size: 40.0, ..Ground::default() };
    let clear = Options { transparent: true, ..OPTS };
    let i = shot(&mut r, &p, clear);
    assert!(px(&i, 160, 90)[3] > 240 && px(&i, 160, 90)[0] < 5 && px(&i, 100, 120)[3] < 3, "{:?} {:?}", px(&i, 160, 90), px(&i, 100, 120));
    // A stage has a colour, and from below it is not there.
    p.material.ground.seen = GroundLook::Stage;
    assert!(px(&shot(&mut r, &p, clear), 100, 120)[3] > 250);
    p.camera.elevation = -60.0;
    assert_eq!(px(&shot(&mut r, &p, clear), 100, 120)[3], 0);
    // Mirrors show it too.
    let mut m = wall(Surface { look: Look::Mirror, clear: 1.0, tint: 0.0, ..Surface::default() });
    m.objects.clear();
    let before = px(&shot(&mut r, &m, OPTS), 160, 110);
    m.material.ground = Ground { seen: GroundLook::Stage, height: -0.9, size: 100.0, color: [0, 255, 0] };
    let after = px(&shot(&mut r, &m, OPTS), 160, 110);
    assert!(after[1] > before[1].saturating_add(80), "{before:?} {after:?}");
}

#[test]
fn trails_light_what_is_near_them() {
    let Some(mut r) = renderer() else { return };
    // All lamps off. A small ball circles above the roof and leaves a red trail.
    let mut p = shelter(Surface::default());
    p.material.lights[0].enabled = false;
    p.material.shadows.on = false;
    let mut o = Object { parent: None, size: 1.0, own_colors: true, colors: [[255, 0, 0]; 3], ..Object::default() };
    (o.shape.size_x, o.shape.size_y, o.shape.size_z) = (0.4, 0.4, 0.4);
    o.shape.path = Route { points: vec![[0.3, 0.0, 8.0], [0.0, 0.3, 8.0], [-0.3, 0.0, 8.0], [0.0, -0.3, 8.0]], closed: true, ..Route::default() };
    o.shape.tail = Tail { style: TailStyle::Path, width: 4.0, light: 0.0, ..Tail::default() };
    p.add_object(o);
    p.objects[1].transform.iterations = 1.0;
    p.keyframes.items = vec![Keyframe::default()];
    p.keyframes.items[0].config.objects = vec![Transform::default(); 2];
    p.keyframes.items[0].config.objects[1].travel = 1.0;
    p.sanitize();
    // Under the roof, and beside it.
    let mut look = |p: &Project| {
        r.render(p, &pose_at(p, 23), &OPTS).unwrap();
        let i = r.read().unwrap();
        (px(&i, 160, 90), px(&i, 110, 90))
    };
    assert_eq!(look(&p), ([0, 0, 0, 255], [0, 0, 0, 255]));
    p.objects[1].shape.tail.light = 10.0;
    let (under, beside) = look(&p);
    assert!(under[0] > 20 && under[1] == 0 && beside[0] > 10, "{under:?} {beside:?}");
    // With shadows the roof keeps it away from below, but not from the side.
    p.material.shadows.on = true;
    let (dark, still) = look(&p);
    assert!(dark[0] < 3 && still[0].abs_diff(beside[0]) < 3, "{dark:?} {still:?}");
}

#[test]
fn words_can_be_read_and_change() {
    let Some(mut r) = renderer() else { return };
    let mut p = plain();
    p.shape = Shape { kind: ShapeKind::Text, size_x: 4.0, size_y: 4.0, size_z: 4.0, text: Lettering { says: "LI".into(), ..Lettering::default() }, ..Shape::default() };
    // Straight at the front, where the word is read from left to right.
    (p.camera.azimuth, p.camera.elevation) = (-90.0, 0.0);
    let ink = |i: &Image, x: std::ops::Range<u32>, y: std::ops::Range<u32>| y.flat_map(|y| x.clone().map(move |x| (x, y))).filter(|(x, y)| px(i, *x, *y)[0] > 100).count();
    let i = shot(&mut r, &p, OPTS);
    let (left, right) = (ink(&i, 0..160, 0..180), ink(&i, 160..320, 0..180));
    assert!(left > 100 && right > 100, "{left} and {right}");
    // An L is heavier below than above.
    assert!(ink(&i, 0..160, 90..180) * 2 > ink(&i, 0..160, 0..90) * 3);

    // The first letter stays, the second one turns into another.
    let mut step = Transform::default();
    step.says = ifs_animator::letters::Words::new("LO");
    p.keyframes.items = vec![Keyframe { duration: 1.0, config: KeyframeConfig { transform: step, ..KeyframeConfig::default() }, ..Keyframe::default() }];
    let last = ifs_animator::timeline::total_frames(&p) - 1;
    let mut end = p.clone();
    end.keyframes = Keyframes::default();
    end.shape.text.says = "LO".into();
    for quality in [100.0, 20.0] {
        let o = Options { quality, ..OPTS };
        r.render(&p, &pose_at(&p, last), &o).unwrap();
        let changed = r.read().unwrap();
        let want = shot(&mut r, &end, o);
        let off = (0..180).flat_map(|y| (0..320).map(move |x| (x, y))).filter(|(x, y)| px(&changed, *x, *y)[0].abs_diff(px(&want, *x, *y)[0]) > 60).count();
        assert!(off < 400, "{off} pixels differ");
    }

    // The same word written with small balls covers about the same places.
    end.shape = Shape { kind: ShapeKind::Sphere, structure: StructureKind::Writing, structure_depth: 8, ..end.shape };
    let written = shot(&mut r, &end, OPTS);
    end.shape = Shape { kind: ShapeKind::Text, structure: StructureKind::None, ..end.shape };
    let solid = shot(&mut r, &end, OPTS);
    let (a, b) = (ink(&written, 0..320, 0..180), ink(&solid, 0..320, 0..180));
    assert!(a * 10 > b * 6 && a < b * 12 / 10, "{a} of {b}");
}

/// A new folder for one test.
fn folder(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("ifs-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn names(dir: &std::path::Path) -> Vec<String> {
    let mut all: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    all.sort();
    all
}

/// One second of a turning cube, small enough to be quick.
fn second() -> Project {
    let mut p = plain();
    (p.view.render_width, p.view.render_height) = (64.0, 64.0);
    p.animation.fps = 12.0;
    p.keyframes.items.truncate(1);
    p.keyframes.items[0].duration = 1.0;
    p.keyframes.items[0].config.transform.rotate_z = 90.0;
    p
}

#[test]
fn everything_can_be_exported() {
    let Some(mut r) = renderer() else { return };
    let (dir, p) = (folder("exports"), second());
    let job = |format, name: &str| Job { project: p.clone(), format, path: dir.join(name), start: 0, end: 11, replace: Replace::Any, keep: None };
    let progress = Progress::default();
    export::run(r.gpu.clone(), &job(Format::Gif, "a.gif"), &progress).unwrap();
    assert_eq!((progress.done.into_inner(), progress.total.into_inner()), (12, 12));
    assert!(std::fs::read(dir.join("a.gif")).unwrap().ends_with(&[0x3b]), "the GIF has no end");
    export::run(r.gpu.clone(), &job(Format::Sequence, "frames"), &Progress::default()).unwrap();
    assert_eq!(names(&dir.join("frames")).len(), 12);
    export::write_png(&dir.join("a.png"), &shot(&mut r, &p, OPTS)).unwrap();
    // One cube: 80 bytes, a number, and 12 triangles of 50 bytes.
    ifs_animator::mesh_export::save(&dir.join("a.stl"), &r.parts()).unwrap();
    assert_eq!(std::fs::metadata(dir.join("a.stl")).unwrap().len(), 84 + 12 * 50);
    assert_eq!(names(&dir), ["a.gif", "a.png", "a.stl", "frames"], "something was left behind");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// With OpenGL the one who had to wait for the other once ended the program.
#[test]
fn the_window_goes_on_during_an_export() {
    let Some(mut window) = renderer() else { return };
    let dir = folder("beside");
    let mut p = wall(Surface { look: Look::Glass, ..Surface::default() });
    // Not more, as all tests share the card.
    (p.view.render_width, p.view.render_height, p.view.supersample) = (960.0, 540.0, false);
    p.sanitize();
    let progress = export::start(window.gpu.clone(), Job { project: p.clone(), format: Format::Sequence, path: dir.join("frames"), start: 0, end: 2, replace: Replace::Any, keep: None });
    window.hurried = true;
    let result = loop {
        window.render(&p, &pose_at(&p, 0), &OPTS).unwrap();
        // Like a window, which waits for the screen.
        window.read().unwrap();
        if let Some(r) = progress.result.lock().unwrap().take() {
            break r;
        }
    };
    result.unwrap();
    // Both draw the same, each in its own size.
    let whole = export_picture(&dir.join("frames/frame_0000.png"));
    window.hurried = false;
    let here = shot(&mut window, &p, Options { width: 960, height: 540, supersample: false, ..OPTS });
    let apart = whole.iter().zip(&here.rgba).filter(|(a, b)| a.abs_diff(**b) > 8).count();
    assert!(whole.len() == here.rgba.len() && apart < whole.len() / 1000, "{apart} of {}", whole.len());
    std::fs::remove_dir_all(&dir).unwrap();
}

fn export_picture(path: &std::path::Path) -> Vec<u8> {
    let mut r = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).unwrap())).read_info().unwrap();
    let mut all = vec![0; r.output_buffer_size().unwrap()];
    r.next_frame(&mut all).unwrap();
    all
}

#[test]
fn exports_that_fail_leave_everything_as_it_was() {
    let Some(r) = renderer() else { return };
    let dir = folder("cancelled");
    std::fs::create_dir(dir.join("frames")).unwrap();
    for name in ["a.gif", "a.mp4", "a.partial.gif", "frames/frame_0000.png"] {
        std::fs::write(dir.join(name), "mine").unwrap();
    }
    let run = |p: Project, format, name: &str, cancel: bool| {
        let progress = Progress::default();
        assert!(!cancel || progress.cancel());
        export::run(r.gpu.clone(), &Job { project: p, format, path: dir.join(name), start: 0, end: 11, replace: Replace::Any, keep: None }, &progress).unwrap_err()
    };
    assert_eq!(run(second(), Format::Gif, "a.gif", true), "cancelled");
    assert_eq!(run(second(), Format::Sequence, "frames", true), "cancelled");
    // Fails for want of the song, or of ffmpeg where there is none.
    let mut p = second();
    p.view.audio_file = "no such song.mp3".into();
    run(p, Format::H264, "a.mp4", false);
    assert_eq!(names(&dir), ["a.gif", "a.mp4", "a.partial.gif", "frames"]);
    assert_eq!(names(&dir.join("frames")), ["frame_0000.png"]);
    for name in ["a.gif", "a.mp4", "a.partial.gif", "frames/frame_0000.png"] {
        assert_eq!(std::fs::read_to_string(dir.join(name)).unwrap(), "mine", "{name}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The same pictures, whether an export was stopped on the way or not.
#[test]
fn a_stopped_export_goes_on() {
    let Some(r) = renderer() else { return };
    let dir = folder("resumed");
    let p = ifs_animator::presets::starter("DNA").map(|mut p| {
        (p.view.render_width, p.view.render_height) = (160.0, 90.0);
        p
    });
    let p = p.unwrap();
    let keep = ifs_animator::kept::folder(&dir.join("film.ifs"));
    let job = |p: &Project, format, name: &str, keep: Option<&std::path::PathBuf>| Job { project: p.clone(), format, path: dir.join(name), start: 0, end: 23, replace: Replace::Any, keep: keep.cloned().map(Into::into) };
    export::run(r.gpu.clone(), &job(&p, Format::Sequence, "whole", None), &Progress::default()).unwrap();
    // Stopped after a few, whenever that is.
    let progress = export::start(r.gpu.clone(), job(&p, Format::Gif, "a.gif", Some(&keep)));
    while progress.done.load(std::sync::atomic::Ordering::Relaxed) < 5 {
        std::thread::yield_now();
    }
    assert!(progress.cancel());
    while progress.result.lock().unwrap().is_none() {
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let n = ifs_animator::kept::all(&keep).0;
    assert!(n >= 5 && n == progress.kept.load(std::sync::atomic::Ordering::Relaxed) as usize, "{n}");
    assert_eq!(names(&dir), ["film.frames", "whole"]);
    // Another scene does not take them.
    let mut other = p.clone();
    other.view.fog += 0.2;
    let progress = Progress::default();
    export::run(r.gpu.clone(), &job(&other, Format::Gif, "b.gif", Some(&keep)), &progress).unwrap();
    assert_eq!((progress.found.into_inner(), ifs_animator::kept::all(&keep).0), (0, n));
    // Another kind of file does.
    let progress = Progress::default();
    export::run(r.gpu.clone(), &job(&p, Format::Sequence, "rest", Some(&keep)), &progress).unwrap();
    assert_eq!((progress.found.into_inner() as usize, progress.done.into_inner()), (n, 24));
    for name in names(&dir.join("whole")) {
        // Two drawings of the same may differ by a step.
        let (a, b) = (export_picture(&dir.join("whole").join(&name)), export_picture(&dir.join("rest").join(&name)));
        assert!(a.len() == b.len() && a.iter().zip(&b).all(|(a, b)| a.abs_diff(*b) <= 2), "{name}");
    }
    assert_eq!(names(&dir), ["b.gif", "rest", "whole"], "something was left behind");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Whenever an export is cancelled, it either leaves the old file or completes.
#[test]
fn late_cancelling_is_honest() {
    let Some(r) = renderer() else { return };
    let dir = folder("late");
    let mut p = second();
    (p.view.render_width, p.view.render_height) = (640.0, 480.0);
    let mut formats = vec![(Format::Gif, "a.gif"), (Format::Sequence, "frames")];
    if export::ffmpeg().is_some() {
        formats.push((Format::H264, "a.mp4"));
    }
    std::fs::create_dir(dir.join("frames")).unwrap();
    for (format, name) in formats {
        let file = if format == Format::Sequence { dir.join("frames/frame_0000.png") } else { dir.join(name) };
        for wait in [0, 5, 60] {
            std::fs::write(&file, "mine").unwrap();
            let progress = export::start(r.gpu.clone(), Job { project: p.clone(), format, path: dir.join(name), start: 0, end: 0, replace: Replace::Any, keep: None });
            // The only picture has just been handed over.
            while progress.done.load(std::sync::atomic::Ordering::Relaxed) == 0 {
                assert!(progress.result.lock().unwrap().is_none(), "{name} ended early");
                std::thread::yield_now();
            }
            std::thread::sleep(std::time::Duration::from_millis(wait));
            let stopped = progress.cancel();
            let result = loop {
                if let Some(r) = progress.result.lock().unwrap().take() {
                    break r;
                }
                std::thread::sleep(std::time::Duration::from_millis(2));
            };
            assert_eq!(result.is_err(), stopped, "{name} after {wait} ms: {result:?}");
            assert_eq!(std::fs::read(&file).unwrap() == b"mine", stopped, "{name} after {wait} ms");
            let left = std::fs::read_dir(&dir).unwrap().chain(std::fs::read_dir(dir.join("frames")).unwrap()).filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().contains("partial")).count();
            assert_eq!(left, 0, "{name} left something behind");
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn files_nobody_agreed_to_replace_stay() {
    let Some(r) = renderer() else { return };
    let dir = folder("agreed");
    for name in ["FRAME_0001.PNG", "a.gif"] {
        std::fs::write(dir.join(name), "mine").unwrap();
    }
    let job = |format, path: std::path::PathBuf, replace| Job { project: second(), format, path, start: 0, end: 2, replace, keep: None };
    let frames = |replace| job(Format::Sequence, dir.clone(), replace);
    let there = export::in_the_way(&frames(Replace::Any)).unwrap();
    // Whether these names are the same is up to the disk.
    assert_eq!(there, if dir.join("frame_0001.png").exists() { vec![1] } else { vec![] });
    assert_eq!(export::in_the_way(&job(Format::Gif, dir.join("a.gif"), Replace::Any)).unwrap(), [0]);
    assert_eq!(export::in_the_way(&job(Format::Gif, dir.join("b.gif"), Replace::Any)).unwrap(), Vec::<u32>::new());
    std::fs::write(dir.join("frame_0001.png"), "mine").unwrap();
    let run = |job: Job| export::run(r.gpu.clone(), &job, &Progress::default());
    let before = names(&dir);
    assert!(run(frames(Replace::These(vec![0]))).unwrap_err().contains("not replaced"));
    assert!(run(job(Format::Gif, dir.join("a.gif"), Replace::These(vec![]))).unwrap_err().contains("not replaced"));
    assert_eq!(names(&dir), before);
    assert_eq!(std::fs::read(dir.join("frame_0001.png")).unwrap(), b"mine");
    assert_eq!(std::fs::read(dir.join("a.gif")).unwrap(), b"mine");
    run(frames(Replace::These(vec![1]))).unwrap();
    assert!(std::fs::read(dir.join("frame_0001.png")).unwrap().starts_with(b"\x89PNG"));
    std::fs::remove_dir_all(&dir).unwrap();
}
