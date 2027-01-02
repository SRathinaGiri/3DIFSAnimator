//! Ready-made materials, palettes, iteration patterns and complete scenes.

use crate::guest::Unfolded;
use crate::project::*;
use glam::Vec3;

pub struct Preset<T: 'static> {
    pub name: &'static str,
    pub about: &'static str,
    pub apply: fn(&mut T),
}

macro_rules! presets {
    ($($name:literal, $about:literal, $apply:expr;)*) => { &[$(Preset { name: $name, about: $about, apply: $apply }),*] };
}

/// Shared starting point so one material never leaks settings into the next.
fn material(m: &mut Material, hollow: bool, color: Rgb, alpha: f32, ambient: f32, diffuse: f32) {
    let d = Material::default();
    *m = Material {
        hollow,
        color,
        alpha,
        ambient,
        diffuse,
        surroundings: m.surroundings,
        shadows: m.shadows,
        ground: m.ground,
        // Lights and gradients are separate choices.
        lights: std::mem::take(&mut m.lights),
        gradient_enabled: m.gradient_enabled,
        gradient_left: m.gradient_left,
        gradient_mid: m.gradient_mid,
        gradient_right: m.gradient_right,
        gradient_speed: m.gradient_speed,
        gradient_source: m.gradient_source,
        gradient_cycles: m.gradient_cycles,
        ..d
    };
}

pub const MATERIALS: &[Preset<Material>] = presets![
    "Default Wire", "Fine blue lines", |m| material(m, true, [54, 166, 255], 90.0, 0.55, 1.35);
    "Gold", "Polished warm metal", |m| { material(m, false, [212, 175, 55], 100.0, 0.40, 1.85); m.specular = 1.1; m.gloss = 0.55; m.rim = 0.2; };
    "Glass Tube", "Pale see-through tubes", |m| { material(m, true, [185, 235, 255], 35.0, 0.72, 1.10); m.wire_thickness = 0.18; };
    "Neon Cyan", "Glowing cyan lines", |m| { material(m, true, [70, 255, 240], 88.0, 0.85, 1.55); m.wire_thickness = 0.14; m.glow = 0.7; };
    "Matte Solid", "Soft neutral clay", |m| material(m, false, [205, 214, 224], 100.0, 0.60, 0.95);
    "Dark Metal", "Gunmetal with sharp highlights", |m| { material(m, false, [95, 105, 120], 100.0, 0.32, 1.45); m.specular = 1.4; m.gloss = 0.7; m.rim = 0.35; };
    "Porcelain", "Glossy white glaze", |m| { material(m, false, [240, 240, 245], 100.0, 0.52, 1.2); m.specular = 0.8; m.gloss = 0.85; m.rim = 0.15; };
    "Crystal", "Translucent facets", |m| { material(m, false, [150, 205, 255], 32.0, 0.6, 1.4); m.specular = 1.6; m.gloss = 0.8; m.rim = 0.9; };
    "Copper Rods", "Solid round metal bars", |m| { material(m, true, [232, 140, 90], 100.0, 0.55, 1.0); m.wire_style = WireStyle::Tubes; m.wire_thickness = 0.12; m.specular = 0.9; m.gloss = 0.6; };
    "Ink Outline", "Flat colour with drawn edges", |m| { material(m, false, [250, 214, 120], 100.0, 0.95, 0.3); m.edges = true; m.wire_thickness = 0.12; };
    "Hologram", "Light adding to light", |m| { material(m, false, [40, 120, 190], 16.0, 0.7, 0.8); m.additive = true; m.rim = 1.4; m.glow = 0.5; };
    "Ember", "Hot glowing wire", |m| { material(m, true, [255, 110, 40], 75.0, 0.8, 1.0); m.additive = true; m.wire_thickness = 0.12; m.glow = 0.9; };
];

pub const PALETTES: &[(&str, [Rgb; 3])] = &[
    ("Classic", [[54, 166, 255], [255, 191, 0], [255, 92, 138]]),
    ("Sunset", [[255, 94, 77], [255, 176, 59], [120, 60, 180]]),
    ("Aurora", [[20, 230, 160], [60, 130, 255], [190, 80, 255]]),
    ("Ocean", [[10, 60, 130], [20, 170, 200], [210, 255, 240]]),
    ("Lava", [[80, 5, 10], [240, 70, 10], [255, 230, 120]]),
    ("Forest", [[20, 70, 40], [110, 180, 60], [240, 230, 130]]),
    ("Candy", [[255, 110, 180], [255, 220, 240], [110, 210, 255]]),
    ("Royal", [[60, 20, 120], [200, 60, 140], [255, 200, 90]]),
    ("Ice", [[230, 250, 255], [120, 190, 240], [40, 70, 160]]),
    ("Mono", [[250, 250, 250], [140, 145, 155], [40, 45, 55]]),
    // From Delirium (MIT, copyright (c) 2026 Brad Stefanov), reduced to three.
    ("Lapis", [[36, 86, 168], [243, 199, 102], [238, 106, 60]]),
    ("Carnival", [[199, 47, 107], [255, 216, 74], [44, 87, 184]]),
    ("Verdigris", [[31, 132, 120], [230, 226, 200], [199, 137, 47]]),
    ("Bronze", [[92, 44, 28], [207, 156, 66], [76, 156, 160]]),
    ("Neon", [[255, 44, 156], [28, 240, 220], [140, 80, 255]]),
    ("Jade", [[24, 92, 80], [64, 208, 160], [232, 72, 48]]),
    ("Dusk", [[108, 60, 168], [240, 88, 168], [255, 212, 136]]),
    ("Rose", [[124, 44, 84], [240, 80, 112], [252, 232, 224]]),
    ("Tropic", [[12, 160, 140], [255, 224, 64], [255, 92, 60]]),
    ("Parchment", [[108, 72, 40], [212, 184, 132], [152, 64, 72]]),
    ("Bone", [[246, 236, 210], [216, 196, 150], [150, 110, 70]]),
];

/// Set the step transform while keeping colour and structure settings.
fn step(p: &mut Project, scale: f32, rotate: [f32; 3], add: [f32; 3], iterations: f32) {
    p.transform = Transform {
        scale_x: scale,
        scale_y: scale,
        scale_z: scale,
        rotate_x: rotate[0],
        rotate_y: rotate[1],
        rotate_z: rotate[2],
        add_x: add[0],
        add_y: add[1],
        add_z: add[2],
        iterations,
        ..p.transform
    };
    p.shape.rule = IterationRule::Repeat;
}

/// How each copy follows from the one before it.
pub const PATTERNS: &[Preset<Project>] = presets![
    "Single", "Just the shape, no repeats", |p| step(p, 1.0, [0.0; 3], [0.0; 3], 1.0);
    "Nested", "Copies shrinking inside each other", |p| step(p, 0.9, [0.0, 0.0, 1.0], [0.0; 3], 12.0);
    "Twist", "Nested copies turning as they shrink", |p| step(p, 0.92, [0.0, 0.0, 11.0], [0.0; 3], 24.0);
    "Tumble", "Turning on all three axes", |p| step(p, 0.93, [9.0, 13.0, 7.0], [0.0; 3], 30.0);
    "Row", "Evenly spaced line", |p| step(p, 1.0, [0.0; 3], [1.3, 0.0, 0.0], 8.0);
    "Tower", "Stacked and slowly turning", |p| step(p, 0.95, [0.0, 0.0, 10.0], [0.0, 0.0, 0.8], 18.0);
    "Staircase", "Climbing round a centre", |p| step(p, 1.0, [0.0, 0.0, 22.0], [1.0, 0.0, 0.35], 26.0);
    "Helix", "A long even coil", |p| step(p, 1.0, [0.0, 0.0, 30.0], [1.4, 0.0, 0.3], 40.0);
    "Nautilus", "Shell-like shrinking spiral", |p| step(p, 0.93, [0.0, 0.0, 24.0], [1.6, 0.0, 0.0], 44.0);
    "Horn", "Curling and tapering", |p| step(p, 0.94, [0.0, 14.0, 6.0], [0.0, 0.0, 0.9], 40.0);
    "Ring", "Closed circle of copies", |p| step(p, 1.0, [0.0, 0.0, 20.0], [1.05, 0.0, 0.0], 18.0);
    "Golden Angle", "Sunflower-style packing", |p| step(p, 0.965, [0.0, 0.0, 137.508], [2.2, 0.0, 0.06], 70.0);
    "Snake", "Turning left, then right", |p| { step(p, 0.98, [0.0, 0.0, 50.0], [1.2, 0.0, 0.0], 24.0); p.shape.rule = IterationRule::Alternate; };
    "Coil Up", "Each turn tighter than the last", |p| { step(p, 0.98, [0.0, 0.0, 6.0], [1.1, 0.0, 0.0], 46.0); p.shape.rule = IterationRule::Accelerate; };
    "Wave", "A ribbon swaying in 3D", |p| { step(p, 0.985, [0.0, 16.0, 22.0], [1.0, 0.0, 0.0], 40.0); p.shape.rule = IterationRule::Wave; };
    "Reflection", "Every step mirrors the next", |p| { step(p, 0.9, [0.0, 12.0, 34.0], [1.2, 0.3, 0.2], 24.0); p.shape.rule = IterationRule::Reflect; };
];

/// Constants with well-known Julia sets, and some that leave the plane.
pub const JULIA_CONSTANTS: &[(&str, [f32; 3])] = &[
    ("Spirals", [-0.4, 0.6, 0.0]),
    ("Dragon", [-0.8, 0.156, 0.0]),
    ("Rabbit", [-0.123, 0.745, 0.0]),
    ("Dendrite", [0.0, 1.0, 0.0]),
    ("Cauliflower", [0.25, 0.0, 0.0]),
    ("Siegel", [-0.391, -0.587, 0.0]),
    ("Quaternion", [-0.45, 0.45, 0.35]),
    ("Coral", [-0.2, 0.55, 0.5]),
];

/// Starting points for the custom map editor.
pub const MAP_SETS: &[Preset<Shape>] = presets![
    "Pair", "Two half-size copies", |s| { s.maps = vec![m(0.6, [0., 0., 25.], [0.8, 0., 0.]), m(0.6, [0., 0., -25.], [-0.8, 0., 0.])]; s.structure_keep = true; s.structure_depth = 6; };
    "Triad", "Three arms with a turn", |s| { s.maps = (0..3).map(|i| arm(i, 3, 0.52, 0.85, 0.0, 30.0)).collect(); s.structure_keep = true; s.structure_depth = 5; };
    "Coral", "Uneven bushy growth", |s| { s.maps = vec![m(0.75, [18., 0., 40.], [0.1, 0.1, 1.2]), m(0.55, [-40., 15., 100.], [0.5, 0., 0.9]), m(0.5, [30., -45., 220.], [-0.5, 0.2, 0.8])]; s.structure_keep = true; s.structure_depth = 7; };
    "Snowflake", "Six arms around a hub", |s| { s.maps = (0..6).map(|i| arm(i, 6, 0.38, 1.25, 0.0, 0.0)).collect(); s.structure_keep = true; s.structure_depth = 4; };
    "Crown", "Rising ring of copies", |s| { s.maps = (0..5).map(|i| arm(i, 5, 0.45, 1.0, 0.8, 0.0)).collect(); s.structure_keep = true; s.structure_depth = 4; };
];

fn m(scale: f32, rotation: [f32; 3], offset: [f32; 3]) -> IfsMap {
    IfsMap { scale, rotation, offset }
}

fn arm(i: i32, n: i32, scale: f32, reach: f32, lift: f32, turn: f32) -> IfsMap {
    let a = 360.0 * i as f32 / n as f32;
    let (s, c) = a.to_radians().sin_cos();
    m(scale, [0.0, 0.0, a + turn], [c * reach, s * reach, lift])
}

pub fn apply_material(m: &mut Material, preset: &Preset<Material>) {
    (preset.apply)(m);
    m.preset = preset.name.into();
}

fn use_material(p: &mut Project, name: &str) {
    if let Some(preset) = MATERIALS.iter().find(|m| m.name == name) {
        apply_material(&mut p.material, preset);
    }
}

fn use_pattern(p: &mut Project, name: &str) {
    if let Some(preset) = PATTERNS.iter().find(|m| m.name == name) {
        (preset.apply)(p);
    }
}

pub fn use_palette(m: &mut Material, name: &str) {
    if let Some((_, c)) = PALETTES.iter().find(|c| c.0 == name) {
        m.gradient_enabled = true;
        [m.gradient_left, m.gradient_mid, m.gradient_right] = *c;
    }
}

fn size(p: &mut Project, x: f32, y: f32, z: f32) {
    (p.shape.size_x, p.shape.size_y, p.shape.size_z) = (x, y, z);
}

fn key(p: &mut Project, seconds: f32, easing: Easing, edit: impl FnOnce(&mut KeyframeConfig)) {
    // Replace the untouched default segment, then append.
    if p.keyframes.items.len() == 1 && p.keyframes.items[0] == Keyframe::default() {
        p.keyframes.items.clear();
    }
    let mut k = Keyframe { duration: seconds, easing, ..Keyframe::default() };
    edit(&mut k.config);
    p.keyframes.items.push(k);
}

fn structure(p: &mut Project, kind: ShapeKind, s: StructureKind, depth: i32) {
    p.shape.kind = kind;
    p.shape.structure = s;
    p.shape.structure_depth = depth;
    use_pattern(p, "Single");
}

fn orbit(p: &mut Project, seconds: f32) {
    p.animation.seamless_loop = true;
    key(p, seconds, Easing::Linear, |k| k.camera_motion.yaw_turns = 1.0);
}

pub const STARTERS: &[Preset<Project>] = presets![
    "Default Cube", "Twelve nested wire cubes", |_| {};
    "Golden Spiral", "Five-fold gold blocks unwinding", |p| {
        use_material(p, "Gold");
        p.shape.fold_mode = FoldMode::PolyFold;
        p.shape.fold_count = 5;
        key(p, 4.0, Easing::Linear, |k| {
            k.transform = Transform { scale_x: 0.92, scale_y: 0.92, scale_z: 0.92, rotate_z: 18.0, iterations: 18.0, ..Transform::default() };
            k.camera_motion.zoom_delta = -2.0;
            k.camera_motion.yaw_turns = 0.5;
        });
        p.camera.distance = 8.5;
    };
    "Glass Bloom", "Pale petals opening", |p| {
        use_material(p, "Glass Tube");
        [p.material.gradient_left, p.material.gradient_mid, p.material.gradient_right] = [[185, 235, 255], [255, 160, 220], [120, 255, 210]];
        p.material.gradient_enabled = true;
        p.material.gradient_speed = 1.25;
        p.shape.fold_mode = FoldMode::Symmetry;
        p.shape.fold_count = 6;
        key(p, 3.5, Easing::Linear, |k| {
            k.transform = Transform { scale_x: 0.88, scale_y: 0.88, scale_z: 0.88, rotate_x: 12.0, rotate_z: 14.0, iterations: 16.0, ..Transform::default() };
            k.camera_motion.pitch_delta = 18.0;
            k.camera_motion.yaw_turns = 0.35;
        });
        p.camera.distance = 6.0;
    };
    "Symmetry Burst", "Eight-fold neon tumble", |p| {
        use_material(p, "Neon Cyan");
        [p.material.gradient_left, p.material.gradient_mid, p.material.gradient_right] = [[70, 255, 240], [255, 214, 64], [255, 96, 150]];
        p.material.gradient_enabled = true;
        p.material.gradient_speed = 1.5;
        p.shape.fold_mode = FoldMode::Symmetry;
        p.shape.fold_count = 8;
        key(p, 5.0, Easing::Linear, |k| {
            k.transform = Transform { scale_x: 0.9, scale_y: 0.9, scale_z: 0.9, rotate_x: 8.0, rotate_y: 12.0, rotate_z: 20.0, iterations: 22.0, ..Transform::default() };
            k.camera_motion = CameraMotion { zoom_delta: -1.5, pitch_delta: 10.0, yaw_turns: 0.75, ..CameraMotion::default() };
        });
        p.material.glow = 0.3;
        p.camera.distance = 7.0;
    };
    "Nautilus", "A pearly spiral shell", |p| {
        p.shape.kind = ShapeKind::Sphere;
        size(p, 2.2, 2.6, 2.6);
        use_pattern(p, "Nautilus");
        use_material(p, "Porcelain");
        use_palette(&mut p.material, "Sunset");
        p.camera = Camera { distance: 13.0, elevation: 52.0, center_y: 2.6, center_x: 1.0, ..Camera::default() };
        key(p, 4.0, Easing::Sine, |k| { k.transform.rotate_z = 8.0; k.camera_motion.yaw_turns = 0.25; });
        key(p, 4.0, Easing::Sine, |k| { k.transform.rotate_z = -8.0; k.camera_motion.yaw_turns = -0.25; });
    };
    "Menger Sponge", "The classic hollow cube", |p| {
        structure(p, ShapeKind::Cube, StructureKind::Menger, 3);
        size(p, 5.0, 5.0, 5.0);
        use_material(p, "Matte Solid");
        use_palette(&mut p.material, "Ocean");
        p.material.gradient_source = ColorSource::Radius;
        p.view.show_floor = false;
        p.camera.distance = 11.0;
        orbit(p, 8.0);
    };
    "Sierpinski", "Pyramid of pyramids", |p| {
        structure(p, ShapeKind::Tetrahedron, StructureKind::Sierpinski, 5);
        size(p, 7.0, 7.0, 7.0);
        use_material(p, "Gold");
        use_palette(&mut p.material, "Lava");
        p.material.gradient_source = ColorSource::Height;
        p.camera.distance = 11.0;
        orbit(p, 8.0);
    };
    "Breathing Cubes", "A Jerusalem cube pulling apart", |p| {
        structure(p, ShapeKind::RoundedCube, StructureKind::Jerusalem, 2);
        size(p, 5.0, 5.0, 5.0);
        p.shape.faces = 80.0;
        use_material(p, "Porcelain");
        use_palette(&mut p.material, "Aurora");
        p.material.gradient_source = ColorSource::Radius;
        p.view.show_floor = false;
        p.camera.distance = 14.0;
        key(p, 2.5, Easing::InOut, |k| { k.transform.spread = 1.35; k.transform.twist = 45.0; k.camera_motion.yaw_turns = 0.125; });
        key(p, 2.5, Easing::InOut, |k| { k.transform.spread = 1.0 / 1.35; k.transform.twist = 45.0; k.camera_motion.yaw_turns = 0.125; });
    };
    "Fractal Tree", "Branches swaying in the wind", |p| {
        structure(p, ShapeKind::Cylinder, StructureKind::Tree, 6);
        size(p, 0.35, 0.35, 2.4);
        p.shape.faces = 36.0;
        use_material(p, "Matte Solid");
        use_palette(&mut p.material, "Forest");
        p.material.gradient_source = ColorSource::Depth;
        p.camera = Camera { distance: 9.0, elevation: 8.0, center_z: 1.8, ..Camera::default() };
        p.view.show_floor = false;
        p.view.background_gradient = true;
        key(p, 2.5, Easing::Sine, |k| { k.transform.twist = 22.0; k.camera_motion.yaw_turns = 0.1; });
        key(p, 2.5, Easing::Sine, |k| { k.transform.twist = -22.0; k.camera_motion.yaw_turns = 0.1; });
    };
    "Coral Garden", "Custom maps growing outward", |p| {
        structure(p, ShapeKind::Capsule, StructureKind::Custom, 7);
        (MAP_SETS[2].apply)(&mut p.shape);
        size(p, 0.9, 0.9, 2.0);
        p.shape.faces = 60.0;
        use_material(p, "Porcelain");
        use_palette(&mut p.material, "Candy");
        p.material.gradient_source = ColorSource::Depth;
        p.camera = Camera { distance: 6.0, elevation: 12.0, center_z: 1.5, ..Camera::default() };
        p.view.show_floor = false;
        key(p, 4.0, Easing::Sine, |k| { k.transform.twist = 30.0; k.camera_motion.yaw_turns = 0.3; });
    };
    "DNA", "Twin copper strands", |p| {
        p.shape.kind = ShapeKind::Sphere;
        size(p, 0.9, 0.9, 0.9);
        use_pattern(p, "Helix");
        (p.transform.add_x, p.transform.add_z, p.transform.rotate_z) = (0.72, 0.24, 24.0);
        p.transform.iterations = 46.0;
        use_material(p, "Dark Metal");
        use_palette(&mut p.material, "Royal");
        p.camera = Camera { distance: 15.0, elevation: 6.0, center_x: 0.0, center_z: 5.2, center_y: 0.0, ..Camera::default() };
        p.shape.fold_mode = FoldMode::PolyFold;
        p.shape.fold_count = 2;
        p.view.show_floor = false;
        orbit(p, 6.0);
    };
    "Crystal Cage", "Translucent octahedral lattice", |p| {
        p.shape.kind = ShapeKind::Gem;
        p.shape.fold_mode = FoldMode::Octahedral;
        size(p, 1.5, 1.5, 2.4);
        p.shape.smooth = false;
        step(p, 0.72, [0.0, 18.0, 30.0], [2.1, 0.5, 0.6], 6.0);
        use_material(p, "Crystal");
        use_palette(&mut p.material, "Ice");
        p.view.show_floor = false;
        key(p, 4.0, Easing::InOut, |k| { k.transform.rotate_y = 60.0; k.camera_motion.yaw_turns = 0.5; });
        key(p, 4.0, Easing::InOut, |k| { k.transform.rotate_y = -60.0; k.camera_motion.yaw_turns = 0.5; });
    };
    "Ember Knot", "Glowing knots in a ring", |p| {
        p.shape.kind = ShapeKind::TorusKnot;
        p.shape.faces = 90.0;
        size(p, 5.0, 5.0, 5.0);
        step(p, 0.86, [0.0, 24.0, 16.0], [0.0; 3], 7.0);
        use_material(p, "Hologram");
        p.material.alpha = 30.0;
        use_palette(&mut p.material, "Lava");
        p.view.show_floor = false;
        p.view.background_color = [6, 5, 10];
        p.camera.distance = 8.5;
        orbit(p, 6.0);
    };
    "Sunflower", "Golden-angle seeds", |p| {
        p.shape.kind = ShapeKind::Gem;
        size(p, 0.8, 0.8, 1.2);
        use_pattern(p, "Golden Angle");
        (p.transform.scale_x, p.transform.scale_y, p.transform.scale_z) = (0.975, 0.975, 0.975);
        p.transform.iterations = 120.0;
        p.shape.fold_mode = FoldMode::PolyFold;
        p.shape.fold_count = 3;
        use_material(p, "Gold");
        use_palette(&mut p.material, "Sunset");
        p.camera = Camera { distance: 8.0, elevation: 58.0, ..Camera::default() };
        p.view.show_floor = false;
        key(p, 5.0, Easing::Sine, |k| { k.transform.rotate_z = 4.0; k.camera_motion.yaw_turns = 0.2; });
    };
    "Mobius Dance", "Interlocked one-sided bands", |p| {
        p.shape.kind = ShapeKind::Mobius;
        p.shape.fold_mode = FoldMode::Tetrahedral;
        size(p, 4.6, 4.6, 4.6);
        step(p, 0.8, [40.0, 0.0, 30.0], [0.6, 0.0, 0.0], 3.0);
        use_material(p, "Porcelain");
        use_palette(&mut p.material, "Candy");
        p.view.show_floor = false;
        p.camera.distance = 9.5;
        key(p, 6.0, Easing::InOut, |k| { k.transform.rotate_x = 90.0; k.camera_motion.yaw_turns = 0.5; });
    };
    "Nautilus of Nautiluses", "A shell growing from every pearl, on all sides", |p| {
        *p = starter("Nautilus").expect("listed above");
        p.transform.iterations = 24.0;
        use_material(p, "Porcelain");
        use_palette(&mut p.material, "Sunset");
        let n = p.nest(0, 20_000);
        let o = &mut p.objects[n - 1];
        (o.size, o.own_colors, o.colors) = (0.28, true, PALETTES[2].1);
        p.view.show_floor = false;
        p.camera = Camera { distance: 15.0, elevation: 48.0, ..p.camera };
    };
    "Snow Crystal", "Four levels of gems, each on all sides of the last", |p| {
        p.shape.kind = ShapeKind::Gem;
        size(p, 2.4, 2.4, 2.4);
        use_pattern(p, "Single");
        use_material(p, "Porcelain");
        use_palette(&mut p.material, "Ice");
        p.material.gradient_source = ColorSource::Level;
        for n in 0..4 {
            p.nest(n, 40_000);
            (p.objects[n].size, p.objects[n].distance) = (0.48, 1.35);
        }
        p.view.show_floor = false;
        p.camera = Camera { distance: 8.0, elevation: 24.0, ..Camera::default() };
        orbit(p, 8.0);
    };
    "Flower Worlds", "Planets with rings, moons and gardens", |p| {
        p.shape.kind = ShapeKind::Sphere;
        size(p, 3.0, 3.0, 3.0);
        use_pattern(p, "Single");
        use_material(p, "Matte Solid");
        p.material.specular = 0.35;
        use_palette(&mut p.material, "Ocean");
        let petal = Object {
            sides: Sides::Everywhere, side_count: 24, size: 0.34, own_colors: true, colors: PALETTES[6].1,
            shape: Shape { kind: ShapeKind::Cone, size_x: 0.7, size_y: 1.4, size_z: 0.7, fold_mode: FoldMode::PolyFold, fold_count: 5, ..Shape::default() },
            transform: Transform { scale_x: 0.85, scale_y: 0.85, scale_z: 0.85, rotate_y: -14.0, add_x: 0.55, iterations: 6.0, ..Transform::default() },
            ..Object::default()
        };
        p.add_object(petal);
        let ring = Object {
            sides: Sides::Center, size: 1.0, own_colors: true, colors: PALETTES[1].1, turn: [18.0, 0.0, 0.0],
            shape: Shape { kind: ShapeKind::Gem, size_x: 0.32, size_y: 0.32, size_z: 0.32, fold_mode: FoldMode::PolyFold, fold_count: 36, ..Shape::default() },
            transform: Transform { scale_x: 1.12, scale_y: 1.12, scale_z: 1.12, rotate_z: 5.0, add_x: 3.0, iterations: 3.0, ..Transform::default() },
            ..Object::default()
        };
        p.add_object(ring);
        p.view.show_floor = false;
        p.camera = Camera { distance: 14.0, elevation: 22.0, ..Camera::default() };
        orbit(p, 8.0);
        p.keyframes.items[0].config.objects.resize(2, Transform::default());
        p.keyframes.items[0].config.objects[0].rotate_z = 30.0;
    };
    // The ideas of the first nine come from Delirium's worlds.
    "Skull King", "A bone skull in front of a slowly opening sunburst halo, with a string of gems", |p| *p = cooked(include_str!("../recipes/skull-king.json"));
    "Tower of Babel", "Drums stacked into a tapering tower, ringed with arches and crowned with turrets", |p| *p = cooked(include_str!("../recipes/tower-of-babel.json"));
    "Mushroom Forest", "A forest of mushrooms on a hill, with small ones growing on the caps", |p| *p = cooked(include_str!("../recipes/mushroom-forest.json"));
    "Tiny Planet", "A little world with castles and mushrooms standing on every side, and a ring of moons", |p| *p = cooked(include_str!("../recipes/tiny-planet.json"));
    "Crystal Tunnel", "A flight through ring after ring of crystals", |p| *p = cooked(include_str!("../recipes/crystal-tunnel.json"));
    "Neon Halls", "An endless hall of glowing frames that slowly rolls", |p| *p = cooked(include_str!("../recipes/neon-halls.json"));
    "Brass Clockwork", "Gears on gears, every layer turning against the one below", |p| *p = cooked(include_str!("../recipes/brass-clockwork.json"));
    "Endless Staircase", "Two marble stairs winding round each other, a column under every step", |p| *p = cooked(include_str!("../recipes/endless-staircase.json"));
    "Whirlpool City", "A whole city of towers dragged round by a whirlpool", |p| *p = cooked(include_str!("../recipes/whirlpool-city.json"));
    "Twisted Sponge", "A Menger sponge wrung like a cloth, one way and then the other", |p| *p = cooked(include_str!("../recipes/twisted-sponge.json"));
    "Ice Castle", "An ice castle on a floating island in the snow", |p| *p = cooked(include_str!("../recipes/ice-castle.json"));
    "Julia Flower", "A flower of Julia sets that opens and closes", |p| *p = cooked(include_str!("../recipes/julia-flower.json"));
    "Julia Tower", "Julia sets stacked into a tower, the equation changing a little on every floor", |p| *p = cooked(include_str!("../recipes/julia-tower.json"));
    "Bubble World", "Apollonian packing: spheres filling a sphere, each one touching its neighbours", |p| *p = cooked(include_str!("../recipes/bubble-world.json"));
    "Hopf Fibration", "Linked circles from the fourth dimension, rolling through each other", |p| *p = cooked(include_str!("../recipes/hopf-fibration.json"));
    "Lorenz Butterfly", "The butterfly of chaos theory, drawn in beads", |p| *p = cooked(include_str!("../recipes/lorenz-butterfly.json"));
    "Mandelbulb Garden", "A Mandelbulb with smaller bulbs budding on every side, twice over", |p| *p = cooked(include_str!("../recipes/mandelbulb-garden.json"));
    "New Year 2027", "A row of golden years turns from 2026 to 2027, and the fireworks begin", |p| *p = cooked(include_str!("../recipes/new-year-2027.json"));
    "Words of Words", "A word written with small copies of itself, which then write the next one", |p| *p = cooked(include_str!("../recipes/words-of-words.json"));
];

/// A scene kept as a recipe file; these double as examples for writing others.
fn cooked(recipe: &str) -> Project {
    crate::recipe::cook(recipe).expect("built-in recipes are tested").project
}

pub fn starter(name: &str) -> Option<Project> {
    let preset = STARTERS.iter().find(|s| s.name.eq_ignore_ascii_case(name))?;
    let mut p = Project::default();
    (preset.apply)(&mut p);
    p.sanitize();
    Some(p)
}

pub const EXPORT_PRESETS: &[(&str, ViewMode, u32, u32)] = &[
    ("Mono 1080p", ViewMode::Mono, 1920, 1080),
    ("Mono 4K", ViewMode::Mono, 3840, 2160),
    ("Square 1080", ViewMode::Mono, 1080, 1080),
    ("Vertical 1080x1920", ViewMode::Mono, 1080, 1920),
    ("Stereo Full SBS 1080p", ViewMode::Parallel, 1920, 1080),
    ("Stereo HSBS 1080p", ViewMode::HalfSbs, 1920, 1080),
    ("Anaglyph 1080p", ViewMode::Anaglyph, 1920, 1080),
];

/// Small deterministic generator (xorshift), plenty for shuffling presets.
pub struct Rng(pub u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.max(1);
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 16
    }
    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * (self.next() % 10_000) as f32 / 10_000.0
    }
    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.next() as usize % items.len()]
    }
}

/// A new scene built from compatible random choices. Output settings are kept.
pub fn surprise(rng: &mut Rng, keep: &Project) -> Project {
    let mut p = Project { view: keep.view.clone(), ..Project::default() };
    let kinds = &ShapeKind::ALL[..ShapeKind::ALL.len() - 1]; // not the imported mesh
    p.shape.kind = *rng.pick(kinds);
    let s = rng.range(1.2, 2.6);
    size(&mut p, s, s * rng.range(0.6, 1.2), s * rng.range(0.6, 1.4));
    // Skip "Single" unless a fractal provides the copies.
    let pattern = &PATTERNS[1 + rng.next() as usize % (PATTERNS.len() - 1)];
    (pattern.apply)(&mut p);
    if rng.range(0.0, 1.0) < 0.35 {
        p.shape.structure = *rng.pick(&StructureKind::ALL[1..StructureKind::Field as usize]);
        p.shape.structure_depth = 2;
        p.transform.iterations = p.transform.iterations.min(10.0);
        p.shape.faces = 60.0;
    }
    if rng.range(0.0, 1.0) < 0.6 {
        p.shape.fold_mode = *rng.pick(&FoldMode::ALL[1..=FoldMode::Octahedral as usize]);
        p.shape.fold_count = 3 + (rng.next() % 6) as i32;
    }
    apply_material(&mut p.material, rng.pick(MATERIALS));
    let palette = rng.pick(PALETTES).0;
    use_palette(&mut p.material, palette);
    let (turn, yaw, tilt) = (rng.range(-25.0, 25.0), rng.range(-0.5, 0.5), rng.range(-15.0, 25.0));
    key(&mut p, 3.0, Easing::InOut, |k| {
        k.transform.rotate_z = turn;
        k.camera_motion.yaw_turns = yaw;
        k.camera_motion.pitch_delta = tilt;
    });
    key(&mut p, 3.0, Easing::InOut, |k| {
        k.transform.rotate_z = -turn;
        k.camera_motion.yaw_turns = yaw;
        k.camera_motion.pitch_delta = -tilt;
    });
    p.camera = frame(&p, &p.camera);
    p.sanitize();
    p
}

/// Tails stay where their copies have been, so framing the copies will do.
fn without_tails(p: &Project) -> Project {
    let mut p = p.clone();
    p.drop_tails();
    // Who flies in from outside the picture need not be seen there.
    for k in &mut p.keyframes.items {
        for t in std::iter::once(&mut k.config.transform).chain(&mut k.config.objects) {
            [&mut t.enters, &mut t.leaves].into_iter().flatten().for_each(|p| p.fly = Side::None);
        }
    }
    p
}

/// Aim and move the camera so the whole form at the first frame is in view.
pub fn frame(p: &Project, camera: &Camera) -> Camera {
    let (mut lo, mut hi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    let p = without_tails(p);
    let all = Unfolded::of(&p);
    let pose = all.pose(&crate::timeline::pose_at(&p, 0));
    let p = &*all.project;
    let looks = crate::ifs::looks(p);
    let built = crate::ifs::build(p, &pose, &vec![1; p.objects.len() + 1]);
    for (half, i) in built.groups.iter().flat_map(|g| {
        let half = crate::ifs::half_of_look(p, &looks[g.mesh]);
        built.list[g.start..g.end].iter().map(move |i| (half, i))
    }) {
        let (centre, axes) = axes(half, &i.rows);
        let reach = axes[0].abs() + axes[1].abs() + axes[2].abs();
        lo = lo.min(centre - reach);
        hi = hi.max(centre + reach);
    }
    if !lo.is_finite() || !hi.is_finite() {
        return *camera;
    }
    let centre = (lo + hi) * 0.5;
    // The box corner is a loose bound for these forms, so pull in a little.
    let radius = (hi - lo).length() * 0.5 * 0.85;
    let aspect = (p.view.render_width / p.view.render_height).min(1.0);
    let distance = (radius / ((camera.fov.to_radians() * 0.5).sin() * aspect)).clamp(0.5, 900.0);
    Camera { center_x: centre.x, center_y: centre.y, center_z: centre.z, distance, ..*camera }
}

/// Lay the ground under everything the animation shows, wide enough for it.
pub fn lay_ground(p: &mut Project) {
    const FRAMES: u32 = 9;
    let last = crate::timeline::total_frames(p) - 1;
    let plain = without_tails(p);
    let all = Unfolded::of(&plain);
    let q = &*all.project;
    let looks = crate::ifs::looks(q);
    let (mut low, mut wide) = (f32::INFINITY, 0.0f32);
    for n in 0..FRAMES {
        let pose = all.pose(&crate::timeline::pose_at(&plain, last * n / (FRAMES - 1)));
        let built = crate::ifs::build(q, &pose, &vec![1; q.objects.len() + 1]);
        for g in &built.groups {
            let (kind, half) = (looks[g.mesh].face.kind, crate::ifs::half_of_look(q, &looks[g.mesh]));
            for i in &built.list[g.start..g.end] {
                let (centre, axes) = axes(half, &i.rows);
                let down = Vec3::from(axes.map(|a| a.z));
                low = low.min(centre.z - if is_boxy(kind) { down.abs().element_sum() } else { down.length() });
                wide = wide.max(centre.truncate().length() + axes.iter().map(|a| a.length()).fold(0.0, f32::max));
            }
        }
    }
    if low.is_finite() && wide > 0.0 {
        // A hair lower, or faces that lie on it would flicker.
        p.material.ground.height = low - 0.0015 * wide;
        p.material.ground.size = wide * 3.5;
    }
}

/// One strong lamp from the side, as shadows are clearest then.
pub fn sunlight(m: &mut Material) {
    m.lights = default_lights();
    m.lights.iter_mut().skip(1).for_each(|l| l.enabled = false);
    m.lights[0] = Light { enabled: true, color: [255, 240, 214], position: [6.0, -5.0, 9.0] };
    (m.ambient, m.diffuse) = (0.35, 3.6);
}

/// Lamps turned down, so that what glows can light the scene.
pub fn night(m: &mut Material) {
    (m.ambient, m.diffuse, m.glow) = (0.1, 0.4, m.glow.max(0.4));
}

/// Whether a shape reaches into the corners of its box.
fn is_boxy(kind: ShapeKind) -> bool {
    use ShapeKind::*;
    matches!(kind, Cube | RoundedCube | Frame | Plane | Cylinder | Prism | Column | Arch | Gear | Pyramid | Turret | Text)
}

/// Centre and half axes of one copy.
fn axes(half: Vec3, rows: &[[f32; 4]; 3]) -> (Vec3, [Vec3; 3]) {
    let column = |c: usize, by: f32| Vec3::new(rows[0][c], rows[1][c], rows[2][c]) * by;
    (column(3, 1.0), [column(0, half.x), column(1, half.y), column(2, half.z)])
}

/// The closest camera that keeps the form in the picture from every angle the
/// animation shows it, before any zoom or travel. Slower but tighter than `frame`.
pub fn frame_animation(p: &Project) -> Camera {
    const FRAMES: u32 = 7;
    const MOST: usize = 4000;
    let plain = without_tails(p);
    let all = Unfolded::of(&plain);
    let p = &*all.project;
    let looks = crate::ifs::looks(p);
    let last = crate::timeline::total_frames(p) - 1;
    let directions: Vec<Vec3> = (0..90)
        .map(|i| {
            let z = 1.0 - (2 * i + 1) as f32 / 90.0;
            let (s, c) = (i as f32 * 2.399_963).sin_cos();
            Vec3::new(c, s, 0.0) * (1.0 - z * z).sqrt() + Vec3::Z * z
        })
        .collect();
    // For each moment, the outermost points of the form and the camera angles.
    let moments: Vec<(Vec<Vec3>, Camera)> = (0..FRAMES)
        .map(|n| {
            let pose = all.pose(&crate::timeline::pose_at(&plain, last * n / (FRAMES - 1)));
            let built = crate::ifs::build(p, &pose, &vec![1; p.objects.len() + 1]);
            let mut outer = vec![(f32::MIN, Vec3::ZERO); directions.len()];
            for g in &built.groups {
                let (boxy, half) = (is_boxy(looks[g.mesh].face.kind), crate::ifs::half_of_look(p, &looks[g.mesh]));
                let list = &built.list[g.start..g.end];
                for i in list.iter().step_by(list.len().div_ceil(MOST).max(1)) {
                    let (centre, axes) = axes(half, &i.rows);
                    for (d, best) in directions.iter().zip(&mut outer) {
                        let along = Vec3::from(axes.map(|a| a.dot(*d)));
                        let pick = if boxy { along.signum() } else { along.normalize_or_zero() };
                        let at = centre + axes[0] * pick.x + axes[1] * pick.y + axes[2] * pick.z;
                        if at.dot(*d) > best.0 {
                            *best = (at.dot(*d), at);
                        }
                    }
                }
            }
            (outer.into_iter().filter(|o| o.0 > f32::MIN).map(|o| o.1).collect(), pose.camera)
        })
        .collect();
    let all = || moments.iter().flat_map(|m| &m.0);
    if all().next().is_none() {
        return p.camera;
    }
    let (lo, hi) = all().fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
    let centre = (lo + hi) * 0.5;
    let aspect = p.view.render_width / p.view.render_height;
    let seen = |distance: f32| {
        moments.iter().all(|(points, camera)| {
            let view = crate::render::CameraFrame::new(&Camera { center_x: centre.x, center_y: centre.y, center_z: centre.z, distance, ..*camera });
            points.iter().all(|v| view.project(*v, aspect, 1.0).is_some_and(|(x, y, _)| (0.05..=0.95).contains(&(x / aspect)) && (0.05..=0.95).contains(&y)))
        })
    };
    let (mut near, mut far) = (0.05, 1000.0);
    for _ in 0..30 {
        let middle = f32::sqrt(near * far);
        if seen(middle) { far = middle } else { near = middle }
    }
    Camera { center_x: centre.x, center_y: centre.y, center_z: centre.z, distance: far, ..p.camera }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starters_survive_saving() {
        for s in STARTERS {
            let p = starter(s.name).unwrap();
            assert_eq!(Project::from_json(&p.to_json()).unwrap(), p, "{}", s.name);
            let pose = crate::timeline::pose_at(&p, 0);
            let built = crate::ifs::build(&p, &pose, &vec![100; p.objects.len() + 1]);
            assert!(!built.list.is_empty() && !built.limited, "{}", s.name);
        }
    }

    #[test]
    fn surprises_are_valid() {
        let mut rng = Rng(42);
        for _ in 0..200 {
            let p = surprise(&mut rng, &Project::default());
            let mut q = p.clone();
            q.sanitize();
            assert_eq!(p, q);
        }
    }
}
