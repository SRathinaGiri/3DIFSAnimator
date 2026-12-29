//! The left side: one gallery per topic, with fine controls underneath.

use super::thumbs::{miniature, signature, studio};
use super::{App, Tab, style::*};
use crate::project::*;
use crate::{presets, timeline};
use eframe::egui::*;

const THIRD: usize = 3;
const PICTURE: f32 = 0.72;

const WARP_HELP: [&str; 8] = [
    "Leave space straight",
    "Turn more the higher you go",
    "Roll a straight line up into a circle",
    "Turn most at the centre",
    "Turn space inside out through a sphere",
    "Raise space to a power, as in Julia sets and the Mandelbulb",
    "Rings of waves from the centre",
    "Drift with a flowing current",
];

fn equation_note(kind: StructureKind) -> &'static str {
    match kind {
        StructureKind::Julia => "Points that never escape under q² + c, found by running it backwards. A constant with only a few loose points makes dust.",
        StructureKind::Apollonian => "Every gap between touching spheres is filled with another. Use the Sphere shape.",
        StructureKind::Hopf => "Circles that are all linked, seen from the fourth dimension. Morph turns them through it.",
        StructureKind::Falling => "Pieces that tumble between the mirrors of the Symmetry tab. Every 360° of Morph tips them over once: they fall, settle and make a new pattern.",
        StructureKind::Orbits => "Suns, planets and moons on random orbits. Morph is their clock: after 360° everything is back where it began. Each object shows one part of them.",
        StructureKind::Field => "Upright copies scattered over the ground, like seeds in a sunflower. For forests, cities and crowds.",
        _ => "One endless path that never repeats. Morph makes the copies flow along it.",
    }
}

impl App {
    /// A gallery tile showing `make`'s scene, live.
    pub(super) fn scene_tile(&mut self, ui: &mut Ui, size: Vec2, key: &str, label: &str, selected: bool, sig: u64, about: &str, make: impl FnOnce() -> Project) -> bool {
        let App { thumbs, state, .. } = self;
        let ctx = ui.ctx().clone();
        let r = tile(ui, size, label, selected, |p, rect, hovered| {
            let picture = thumbs.get(&ctx, state, key, sig, hovered, || {
                let p = make();
                let pose = timeline::pose_at(&p, 0);
                (p, pose)
            });
            if let Some(id) = picture {
                let rounded = epaint::RectShape::filled(rect, 5.0, Color32::WHITE)
                    .with_texture(id, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)));
                p.add(rounded);
            }
        });
        let clicked = r.clicked();
        if !about.is_empty() {
            r.on_hover_text(about);
        }
        clicked
    }

    /// The current shape and material without animation, as a gallery subject.
    fn subject(&self) -> Project {
        let mut p = self.project.clone();
        p.keyframes = Keyframes::default();
        p.objects.clear();
        p.hide_main = false;
        p.material.glow = 0.0;
        p
    }

    pub(super) fn tab_rail(&mut self, ui: &mut Ui) {
        ui.add_space(6.0);
        ui.spacing_mut().item_spacing.y = 2.0;
        let height = (ui.available_height() / Tab::ALL.len() as f32 - 2.0).clamp(38.0, 50.0);
        for tab in Tab::ALL {
            let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
            r.widget_info(|| WidgetInfo::selected(Role::Button, true, self.tab == tab, tab.label()));
            let on = self.tab == tab;
            if on || r.hovered() {
                ui.painter().rect_filled(rect.shrink2(vec2(3.0, 1.0)), 7.0, if on { look().card } else { look().card.gamma_multiply(0.6) });
            }
            let color = if on { look().accent } else { look().dim };
            tab.icon(ui.painter(), rect.center_top() + vec2(0.0, height * 0.38), color);
            ui.painter().text(rect.center_bottom() - vec2(0.0, height * 0.18), Align2::CENTER_CENTER, tab.label(), FontId::proportional(10.5), if on { look().text } else { look().dim });
            if r.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tab.help()).clicked() {
                self.tab = tab;
            }
        }
    }

    pub(super) fn tab_content(&mut self, ui: &mut Ui) {
        ui.add_space(2.0);
        ui.label(RichText::new(self.tab.label()).size(17.0).strong());
        note(ui, self.tab.help());
        ui.add_space(4.0);
        if self.tab.edits_object() {
            self.object_chips(ui);
            self.focused(|app| app.tab_body(ui));
        } else {
            self.tab_body(ui);
        }
        ui.add_space(12.0);
    }

    fn tab_body(&mut self, ui: &mut Ui) {
        match self.tab {
            Tab::Scenes => self.scenes_tab(ui),
            Tab::Random => self.random_tab(ui),
            Tab::Objects => self.objects_tab(ui),
            Tab::Shape => self.shape_tab(ui),
            Tab::Pattern => self.pattern_tab(ui),
            Tab::Fractal => self.fractal_tab(ui),
            Tab::Symmetry => self.symmetry_tab(ui),
            Tab::Warp => self.warp_tab(ui),
            Tab::Material => self.material_tab(ui),
            Tab::Colour => self.colour_tab(ui),
            Tab::Light => self.light_tab(ui),
            Tab::View => self.view_tab(ui),
        }
    }

    fn scenes_tab(&mut self, ui: &mut Ui) {
        if ui.add_sized([ui.available_width(), 30.0], Button::new("Surprise me")).on_hover_text("Build a random scene. Undo brings yours back.").clicked() {
            let p = presets::surprise(&mut self.rng, &self.project);
            self.replace(p, None);
        }
        ui.add_space(2.0);
        grid(ui, 2, 0.6, presets::STARTERS.len(), |ui, size, i| {
            let s = &presets::STARTERS[i];
            let make = || {
                let mut p = presets::starter(s.name).expect("listed");
                // Show the scene as it looks part-way through its animation.
                let pose = timeline::pose_at(&p, timeline::total_frames(&p) / 2);
                // Flights through a scene are shown from the inside.
                let inside = p.keyframes.items.iter().any(|k| k.config.camera_motion.pan_x.abs() > 20.0).then_some((pose.camera, p.view.fog));
                p.hold(&pose);
                let background = p.view.background_color;
                let mut p = miniature(p);
                if let Some(view) = inside {
                    (p.camera, p.view.fog) = view;
                }
                if background != View::default().background_color {
                    p.view.background_color = background;
                }
                p
            };
            if self.scene_tile(ui, size, &format!("scene{i}"), s.name, false, 0, s.about, make) {
                let p = presets::starter(s.name).expect("listed");
                self.begin(p);
                self.play();
            }
        });
    }

    fn shape_tab(&mut self, ui: &mut Ui) {
        let kinds = &ShapeKind::ALL[..ShapeKind::ALL.len() - 1];
        grid(ui, THIRD, PICTURE, kinds.len(), |ui, size, i| {
            let kind = kinds[i];
            let make = || {
                let mut p = Project::default();
                p.shape.kind = kind;
                // A petal lies flat, so tip it towards the viewer.
                let raise = if kind == ShapeKind::Petal { -60.0 } else { 0.0 };
                p.transform = Transform { iterations: 1.0, raise, ..Transform::default() };
                studio(&mut p);
                miniature(p)
            };
            if self.scene_tile(ui, size, &format!("shape{i}"), kind.label(), self.project.shape.kind == kind, 0, "", make) {
                self.project.shape.kind = kind;
            }
        });
        let custom = self.project.shape.kind == ShapeKind::Custom;
        let label = if custom {
            let name = std::path::Path::new(&self.project.shape.mesh_path).file_name().map(|n| n.to_string_lossy().into_owned());
            format!("Imported: {}", name.unwrap_or_else(|| "none".into()))
        } else {
            "Import OBJ or STL...".into()
        };
        if ui.add_sized([ui.available_width(), 26.0], Button::selectable(custom, label)).on_hover_text("Use your own model. You can also drop a file on the window.").clicked()
            && let Some(path) = rfd::FileDialog::new().add_filter("3D mesh", &["obj", "stl"]).pick_file()
        {
            self.import_mesh(path);
        }

        if self.project.shape.kind == ShapeKind::JuliaSolid {
            self.julia_constant(ui);
        }
        if self.project.shape.kind == ShapeKind::Petal {
            self.petal_controls(ui);
        }
        heading(ui, "Proportions");
        let s = &mut self.project.shape;
        let mut all = s.size_x.max(s.size_y).max(s.size_z);
        let before = all;
        if slider(ui, "Size", &mut all, 0.1..=10.0, 2.0, "", "Overall size of the base shape") {
            let k = (all / before).clamp(0.01, 100.0);
            for v in [&mut s.size_x, &mut s.size_y, &mut s.size_z] {
                *v *= k;
            }
        }
        slider(ui, "Width", &mut s.size_x, 0.1..=10.0, 2.0, "", "Size along the red axis");
        slider(ui, "Depth", &mut s.size_y, 0.1..=10.0, 2.0, "", "Size along the green axis");
        slider(ui, "Height", &mut s.size_z, 0.1..=10.0, 2.0, "", "Size along the blue axis");
        heading(ui, "Surface");
        if slider(ui, "Detail", &mut s.faces, 12.0..=1000.0, 144.0, "", "Roundness of curved shapes") {
            s.vertices = s.faces * 2.0 / 3.0;
        }
        ui.checkbox(&mut s.smooth, "Smooth shading");
    }

    fn pattern_tab(&mut self, ui: &mut Ui) {
        let subject = self.subject();
        let sig = signature(&(&subject.shape, &subject.material));
        grid(ui, THIRD, PICTURE, presets::PATTERNS.len(), |ui, size, i| {
            let preset = &presets::PATTERNS[i];
            let make = || {
                let mut p = subject.clone();
                (preset.apply)(&mut p);
                // Copies nested inside a solid would be invisible, and turning
                // a round shape shows nothing, so stand in a wire cube.
                let t = &p.transform;
                if t.iterations > 1.0 && t.add_x == 0.0 && t.add_y == 0.0 && t.add_z == 0.0 {
                    p.shape.kind = ShapeKind::Cube;
                    p.material.hollow = true;
                    p.material.alpha = 100.0;
                }
                miniature(p)
            };
            let mut applied = self.project.clone();
            (preset.apply)(&mut applied);
            let selected = applied.transform == self.project.transform && applied.shape.rule == self.project.shape.rule;
            if self.scene_tile(ui, size, &format!("pattern{i}"), preset.name, selected, sig, preset.about, make) {
                (preset.apply)(&mut self.project);
                self.select(None);
                self.refit = true;
            }
        });

        heading(ui, "Rule from one copy to the next");
        ui.horizontal_wrapped(|ui| {
            for (rule, help) in IterationRule::ALL.iter().zip([
                "The same step every time",
                "Turns one way, then the other",
                "Turns more with every step",
                "Turning swings back and forth",
                "Each copy is a mirror image of the last",
            ]) {
                ui.selectable_value(&mut self.project.shape.rule, *rule, rule.label()).on_hover_text(help);
            }
        });
        ui.checkbox(&mut self.project.animation.smooth_iterations, "Grow new copies smoothly")
            .on_hover_text("When the number of copies is animated, scale each new one in instead of popping");
        ui.add_space(4.0);
        note(ui, "Drag the handles in the 3D view to shape your own pattern, or use the exact values on the right.");
    }

    fn fractal_tab(&mut self, ui: &mut Ui) {
        let subject = self.subject();
        let sig = signature(&(&subject.shape, &subject.material));
        let kinds = StructureKind::ALL;
        grid(ui, THIRD, PICTURE, kinds.len(), |ui, size, i| {
            let kind = kinds[i];
            let make = || {
                let mut p = subject.clone();
                p.transform = Transform { iterations: 1.0, ..Transform::default() };
                p.shape.structure = kind;
                p.shape.fold_mode = FoldMode::None;
                p.shape.structure_depth = if crate::equations::is_equation(kind) { 5 } else { 8 };
                if kind == StructureKind::Orbits {
                    p.shape.chance = Chance { size: 3.0, ..Chance::default() };
                }
                if kind == StructureKind::Custom && p.shape.maps.is_empty() {
                    (presets::MAP_SETS[1].apply)(&mut p.shape);
                }
                miniature(p)
            };
            let selected = self.project.shape.structure == kind;
            if self.scene_tile(ui, size, &format!("fractal{i}"), kind.label().trim_end_matches(" Tetrahedron").trim_end_matches(" Attractor").trim_end_matches(" Spheres"), selected, sig, "", make) {
                let first = self.project.shape.structure == StructureKind::None;
                self.project.shape.structure = kind;
                self.project.join();
                if kind == StructureKind::Custom && self.project.shape.maps.is_empty() {
                    (presets::MAP_SETS[1].apply)(&mut self.project.shape);
                }
                if crate::equations::is_equation(kind) {
                    self.project.shape.structure_depth = self.project.shape.structure_depth.max(6);
                }
                if first && kind != StructureKind::None {
                    self.project.transform.iterations = 1.0;
                }
                self.select(None);
                self.refit = true;
            }
        });
        if self.project.shape.structure == StructureKind::None {
            note(ui, "Pick a fractal to replace the base shape with a branching arrangement of itself.");
            return;
        }
        let mut depth = self.project.shape.structure_depth as f32;
        if slider_with(ui, match self.project.shape.structure { StructureKind::Falling => "Pieces", StructureKind::Orbits => "Planets", _ => "Depth" }, &mut depth, 3.0, "Generations of branching, or how finely an equation is traced. For falling pieces, 8 to each step.", |v| Slider::new(v, 1.0..=12.0).integer()) {
            self.project.shape.structure_depth = depth as i32;
        }
        let t = &mut self.project.transform;
        if self.project.shape.structure == StructureKind::Julia {
            slider(ui, "Layers", &mut t.twist, -30.0..=30.0, 0.0, "°", "Change the constant from one copy to the next. Stack copies upwards with a pattern to build a solid from slices.");
        } else if !crate::equations::is_equation(self.project.shape.structure) {
            slider(ui, "Twist", &mut t.twist, -180.0..=180.0, 0.0, "°", "Turn every branch. Can be animated.");
        }
        slider(ui, "Spread", &mut t.spread, 0.0..=3.0, 1.0, "", "Pull branches apart. Can be animated.");
        let kind = self.project.shape.structure;
        if crate::equations::morphs(kind) {
            slider(ui, "Morph", &mut self.project.transform.morph, -360.0..=360.0, 0.0, "°", "Carries the equation through its shapes. Animate it on the timeline: 360° loops.");
        }
        if crate::equations::is_equation(kind) {
            if kind == StructureKind::Julia {
                self.julia_constant(ui);
            } else if crate::equations::moves(kind) {
                self.chance_controls(ui);
            }
            note(ui, equation_note(kind));
        } else if kind == StructureKind::Custom {
            self.map_editor(ui);
        } else if ui.button("Turn into custom maps").on_hover_text("Copy this fractal's branches so you can drag them around").clicked() {
            let s = &mut self.project.shape;
            s.structure_keep = crate::ifs::keeps_levels(s);
            s.maps = crate::ifs::structure_maps(s.structure, &[]);
            s.structure = StructureKind::Custom;
            self.map = 0;
        }
    }

    fn map_editor(&mut self, ui: &mut Ui) {
        heading(ui, "Branches");
        ui.horizontal_wrapped(|ui| {
            for preset in presets::MAP_SETS {
                if ui.button(preset.name).on_hover_text(preset.about).clicked() {
                    (preset.apply)(&mut self.project.shape);
                    self.map = 0;
                    self.refit = true;
                }
            }
        });
        let shape = &mut self.project.shape;
        ui.checkbox(&mut shape.structure_keep, "Keep every generation").on_hover_text("On for trees and corals, off for dust-like fractals");
        ui.horizontal_wrapped(|ui| {
            for i in 0..shape.maps.len() {
                ui.selectable_value(&mut self.map, i, format!(" {} ", i + 1));
            }
            if shape.maps.len() < 32 && ui.button("+").on_hover_text("Add a branch").clicked() {
                let copy = shape.maps.get(self.map).map(|m| IfsMap { offset: m.offset.map(|v| -v), ..*m }).unwrap_or_default();
                shape.maps.push(copy);
                self.map = shape.maps.len() - 1;
            }
            if shape.maps.len() > 1 && ui.button("-").on_hover_text("Remove this branch").clicked() {
                shape.maps.remove(self.map.min(shape.maps.len() - 1));
            }
        });
        self.map = self.map.min(shape.maps.len().saturating_sub(1));
        if let Some(m) = shape.maps.get_mut(self.map) {
            let [x, y, z] = &mut m.offset;
            xyz(ui, "Place", [x, y, z], 0.01, -20.0..=20.0, "", "Where this branch sits");
            let [x, y, z] = &mut m.rotation;
            xyz(ui, "Turn", [x, y, z], 0.5, -3600.0..=3600.0, "°", "How this branch is turned");
            slider(ui, "Scale", &mut m.scale, 0.05..=1.0, 0.5, "", "Size compared with its parent");
        }
        note(ui, "Drag the numbered branches in the 3D view.");
    }

    fn symmetry_tab(&mut self, ui: &mut Ui) {
        let subject = self.subject();
        let sig = signature(&(&subject.shape, &subject.material, &subject.transform));
        grid(ui, THIRD, PICTURE, FoldMode::ALL.len(), |ui, size, i| {
            let fold = FoldMode::ALL[i];
            let make = || {
                let mut p = subject.clone();
                p.shape.fold_mode = fold;
                // Copies about the centre would coincide, so nudge them out.
                let t = &mut p.transform;
                if t.add_x.abs() + t.add_y.abs() + t.add_z.abs() < 0.3 {
                    (t.add_x, t.add_y, t.add_z) = (1.3, 0.3, 0.5);
                    t.iterations = t.iterations.clamp(4.0, 8.0);
                }
                miniature(p)
            };
            let about = [
                "No symmetry", "Reflected left to right", "Repeated around the vertical axis", "Repeated and reflected, like a kaleidoscope",
                "Repeated above and below", "Reflected on all three axes", "The 12 turns of a tetrahedron", "The 24 turns of a cube",
                "Three mirrors meeting in a corner of a cube, 48 copies", "Three mirrors of a twelve-pointed star, 120 copies",
            ][i];
            if self.scene_tile(ui, size, &format!("fold{i}"), fold.label(), self.project.shape.fold_mode == fold, sig, about, make) {
                self.project.shape.fold_mode = fold;
            }
        });
        if self.project.shape.fold_mode.uses_count() {
            let mut n = self.project.shape.fold_count as f32;
            if slider_with(ui, "Repeats", &mut n, 4.0, "Copies around the axis", |v| Slider::new(v, 2.0..=24.0).integer()) {
                self.project.shape.fold_count = n as i32;
            }
        }
        let t = &self.project.transform;
        if self.project.shape.fold_mode != FoldMode::None && t.add_x.abs() + t.add_y.abs() + t.add_z.abs() < 0.05 {
            note(ui, "Everything is centred, so the copies overlap. Drag the Move handle in the 3D view to open them up.");
        }
    }

    /// The constant of q² + c, with a few famous ones.
    fn julia_constant(&mut self, ui: &mut Ui) {
        heading(ui, "Constant c");
        ui.horizontal_wrapped(|ui| {
            for (name, c) in presets::JULIA_CONSTANTS {
                if ui.selectable_label(self.project.shape.julia_c == *c, *name).clicked() {
                    self.project.shape.julia_c = *c;
                    self.refit = true;
                }
            }
        });
        let [a, b, j] = &mut self.project.shape.julia_c;
        slider(ui, "Real", a, -1.5..=1.0, -0.4, "", "First part of c");
        slider(ui, "Imaginary", b, -1.2..=1.2, 0.6, "", "Second part of c");
        slider(ui, "Third axis", j, -1.0..=1.0, 0.0, "", "Lifts the set out of the plane, into quaternions");
    }

    fn warp_tab(&mut self, ui: &mut Ui) {
        grid(ui, THIRD, PICTURE, Warp::ALL.len(), |ui, size, i| {
            let warp = Warp::ALL[i];
            let make = || {
                // A sheet of tiles shows best what happens to space: branches
                // make the rows and steps the columns.
                let mut p = Project::default();
                p.shape.kind = ShapeKind::RoundedCube;
                (p.shape.size_x, p.shape.size_y, p.shape.size_z, p.shape.faces) = (0.5, 0.5, 0.22, 60.0);
                p.shape.structure = StructureKind::Custom;
                p.shape.structure_depth = 1;
                p.shape.maps = (-4..=4).map(|y| IfsMap { scale: 1.0, rotation: [0.0; 3], offset: [-8.96, y as f32 * 2.24, 0.0] }).collect();
                p.shape.warp = warp;
                p.transform = Transform { add_x: 0.56, iterations: 9.0, warp: if warp == Warp::Power { 0.6 } else { 0.9 }, ..Transform::default() };
                if warp == Warp::Twist {
                    // Twisting acts along the height, so stand the sheet up.
                    p.shape.maps.iter_mut().for_each(|m| m.offset = [-8.96, 0.0, m.offset[1] * 0.5 / 0.22]);
                }
                studio(&mut p);
                miniature(p)
            };
            if self.scene_tile(ui, size, &format!("warp{i}"), warp.label(), self.project.shape.warp == warp, 0, WARP_HELP[i], make) {
                if warp != Warp::None && self.project.transform.warp == 0.0 {
                    self.project.transform.warp = 1.0;
                }
                self.project.shape.warp = warp;
                self.select(None);
                self.refit = true;
            }
        });
        if self.project.shape.warp == Warp::None {
            note(ui, "Moves, turns and scales keep straight lines straight. Pick a warp to curve the space your copies live in.");
            return;
        }
        slider(ui, "Strength", &mut self.project.transform.warp, -3.0..=3.0, 1.0, "", "How strongly space is bent. Can be animated.");
        slider(ui, "Phase", &mut self.project.transform.morph, -360.0..=360.0, 0.0, "°", "Moves the bend along. Can be animated: 360° loops.");
        slider(ui, "Reach", &mut self.project.shape.warp_radius, 0.5..=20.0, 3.0, "", "Distance over which it bends");
        ui.checkbox(&mut self.project.shape.warp_each, "Bend at every step")
            .on_hover_text("Each copy is bent again on the way to the next, so the curve itself is iterated");
        note(ui, "Copies follow the curve and each keeps its own shape, so a warp shows on patterns and fractals rather than on a single solid.");
    }

    fn material_tab(&mut self, ui: &mut Ui) {
        grid(ui, THIRD, PICTURE, presets::MATERIALS.len(), |ui, size, i| {
            let preset = &presets::MATERIALS[i];
            let make = || {
                let mut p = Project::default();
                p.shape.kind = ShapeKind::Dodecahedron;
                p.transform = Transform { scale_x: 0.72, scale_y: 0.72, scale_z: 0.72, rotate_z: 18.0, rotate_x: 12.0, iterations: 3.0, ..Transform::default() };
                presets::apply_material(&mut p.material, preset);
                miniature(p)
            };
            let selected = self.project.material.preset == preset.name;
            if self.scene_tile(ui, size, &format!("material{i}"), preset.name, selected, 0, preset.about, make) {
                presets::apply_material(&mut self.project.material, preset);
            }
        });
        let m = &mut self.project.material;
        let before = m.clone();
        heading(ui, "Drawn as");
        ui.horizontal(|ui| {
            for (name, hollow, style) in [("Solid", false, m.wire_style), ("Lines", true, WireStyle::Lines), ("Tubes", true, WireStyle::Tubes)] {
                let on = m.hollow == hollow && (!hollow || m.wire_style == style);
                if ui.selectable_label(on, name).clicked() {
                    (m.hollow, m.wire_style) = (hollow, style);
                }
            }
            if !m.hollow {
                ui.checkbox(&mut m.edges, "Edges").on_hover_text("Draw the edges on top");
            }
            ui.checkbox(&mut m.additive, "Add light").on_hover_text("Overlaps get brighter, like a hologram");
        });
        color(ui, "Colour", &mut m.color);
        slider(ui, "Opacity", &mut m.alpha, 1.0..=100.0, 90.0, "%", "Lower values show the inside");
        if m.hollow || m.edges {
            slider(ui, "Thickness", &mut m.wire_thickness, 0.01..=1.0, 0.1, "", "Thickness of lines and tubes");
        }
        heading(ui, "Finish");
        slider(ui, "Base light", &mut m.ambient, 0.0..=2.0, 0.55, "", "Light reaching every surface equally");
        slider(ui, "Shading", &mut m.diffuse, 0.0..=4.0, 1.35, "", "How strongly the lights brighten surfaces facing them");
        slider(ui, "Highlights", &mut m.specular, 0.0..=3.0, 0.0, "", "Strength of shiny reflections");
        slider(ui, "Polish", &mut m.gloss, 0.0..=1.0, 0.5, "", "Small sharp highlights or wide soft ones");
        slider(ui, "Rim light", &mut m.rim, 0.0..=2.0, 0.0, "", "Bright outline where surfaces turn away");
        slider(ui, "Glow", &mut m.glow, 0.0..=2.0, 0.0, "", "Light bleeding out of bright areas");
        if *m != before {
            m.preset = "Custom".into();
        }
    }

    fn colour_tab(&mut self, ui: &mut Ui) {
        let m = &mut self.project.material;
        grid(ui, THIRD, 0.34, presets::PALETTES.len() + 1, |ui, size, i| {
            if i == 0 {
                if tile(ui, size, "One colour", !m.gradient_enabled, |p, r, _| {
                    p.rect_filled(r.shrink(3.0), 4.0, Color32::from_rgb(m.color[0], m.color[1], m.color[2]));
                })
                .clicked()
                {
                    m.gradient_enabled = false;
                }
                return;
            }
            let (name, c) = presets::PALETTES[i - 1];
            let on = m.gradient_enabled && [m.gradient_left, m.gradient_mid, m.gradient_right] == c;
            if tile(ui, size, name, on, |p, r, _| gradient_bar(p, r.shrink(3.0), c)).clicked() {
                presets::use_palette(m, name);
            }
        });
        if !m.gradient_enabled {
            color(ui, "Colour", &mut m.color);
        } else {
            let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::hover());
            gradient_bar(ui.painter(), bar, [m.gradient_left, m.gradient_mid, m.gradient_right]);
            ui.columns_const(|[a, b, c]| {
                a.color_edit_button_srgb(&mut m.gradient_left);
                b.vertical_centered(|ui| ui.color_edit_button_srgb(&mut m.gradient_mid));
                c.with_layout(Layout::right_to_left(Align::TOP), |ui| ui.color_edit_button_srgb(&mut m.gradient_right));
            });
            heading(ui, "Spread colours by");
            ui.horizontal_wrapped(|ui| {
                for s in ColorSource::ALL {
                    ui.selectable_value(&mut m.gradient_source, *s, s.label());
                }
            });
            slider(ui, "Balance", &mut m.gradient_speed, 0.25..=4.0, 1.0, "", "Higher values reach the last colour sooner");
            slider(ui, "Cycling", &mut m.gradient_cycles, -5.0..=5.0, 0.0, "x", "Times the colours travel through the form during the animation. Whole numbers loop cleanly.");
        }
        slider(ui, "Hue", &mut self.project.transform.hue, -180.0..=180.0, 0.0, "°", "Rotate all colours. Each move can animate this too.");
    }

    fn light_tab(&mut self, ui: &mut Ui) {
        let side = ui.available_width().min(230.0);
        let (rect, r) = ui.allocate_exact_size(Vec2::splat(side), Sense::click_and_drag());
        let p = ui.painter_at(rect);
        const REACH: f32 = 20.0;
        let (centre, k) = (rect.center(), side * 0.5 / REACH);
        p.rect_filled(rect, 8.0, look().bg);
        for ring in [5.0, 10.0, 15.0, 20.0] {
            p.circle_stroke(centre, ring * k, Stroke::new(1.0, look().line));
        }
        p.rect_filled(Rect::from_center_size(centre, Vec2::splat(12.0)), 2.0, look().accent.gamma_multiply(0.6));
        p.text(rect.left_top() + vec2(8.0, 6.0), Align2::LEFT_TOP, "Seen from above", FontId::proportional(11.0), look().dim);
        let spot = |l: &Light| centre + vec2(l.position[0], -l.position[1]).clamp(Vec2::splat(-REACH), Vec2::splat(REACH)) * k;
        let lights = &mut self.project.material.lights;
        if let Some(at) = r.interact_pointer_pos() {
            if r.drag_started() || r.clicked() {
                let from = ui.input(|i| i.pointer.press_origin()).unwrap_or(at);
                self.light = (0..lights.len()).min_by(|a, b| spot(&lights[*a]).distance(from).total_cmp(&spot(&lights[*b]).distance(from))).unwrap_or(0);
            }
            if r.dragged() {
                let v = (at - centre) / k;
                lights[self.light].position[0] = v.x.clamp(-REACH, REACH);
                lights[self.light].position[1] = -v.y.clamp(-REACH, REACH);
            }
        }
        for (i, l) in lights.iter().enumerate() {
            let c = if l.enabled { Color32::from_rgb(l.color[0], l.color[1], l.color[2]) } else { look().card };
            p.circle(spot(l), 10.0, c, Stroke::new(if i == self.light { 3.0 } else { 1.0 }, if i == self.light { look().accent } else { look().dim }));
            p.text(spot(l), Align2::CENTER_CENTER, i + 1, FontId::proportional(11.0), if l.enabled { DARK.bg } else { look().dim });
        }
        ui.horizontal(|ui| {
            for i in 0..lights.len() {
                ui.selectable_value(&mut self.light, i, format!("Light {}", i + 1));
            }
        });
        let l = &mut lights[self.light];
        ui.checkbox(&mut l.enabled, "On");
        color(ui, "Colour", &mut l.color);
        let [x, y, z] = &mut l.position;
        slider(ui, "Height", z, -30.0..=30.0, 10.0, "", "Height above the scene");
        xyz(ui, "Position", [x, y, z], 0.1, -500.0..=500.0, "", "Exact position");
        if ui.button("Reset lights").clicked() {
            *lights = default_lights();
        }
        note(ui, "Lights in view can also be dragged in the 3D view.");
    }

    fn view_tab(&mut self, ui: &mut Ui) {
        grid(ui, THIRD, 0.42, ViewMode::ALL.len(), |ui, size, i| {
            let mode = ViewMode::ALL[i];
            let about = [
                "Ordinary flat picture", "Side by side, for viewing with crossed eyes", "Side by side, for a viewer or relaxed eyes",
                "Squeezed side by side, for 3D televisions", "One eye above the other", "For coloured 3D glasses", "Alternate rows, for polarised monitors",
            ][i];
            let r = tile(ui, size, mode.label(), self.project.view.mode == mode, |p, r, _| draw_layout(p, r, mode)).on_hover_text(about);
            if r.clicked() {
                self.project.view.mode = mode;
            }
        });
        let camera = self.current_pose().camera;
        let auto = crate::render::auto_convergence(&self.project, &camera);
        let v = &mut self.project.view;
        if v.mode.is_stereo() {
            heading(ui, "Stereo depth");
            if v.mode == ViewMode::Anaglyph {
                ComboBox::from_id_salt("glasses").width(ui.available_width() - 8.0).selected_text(v.anaglyph.label()).show_ui(ui, |ui| {
                    for k in AnaglyphKind::ALL {
                        ui.selectable_value(&mut v.anaglyph, *k, k.label());
                    }
                });
            }
            slider(ui, "Eye distance", &mut v.eye_separation, 0.0..=3.0, 0.5, "", "Larger values give more depth, and more strain");
            slider(ui, "Window", &mut v.stereo_window, -20.0..=20.0, 0.0, "%", "Moves the scene in front of or behind the screen");
            ui.horizontal(|ui| {
                if ui.button("Set automatically").on_hover_text("Put the camera's target exactly on the screen").clicked() {
                    v.stereo_window = auto;
                }
                ui.checkbox(&mut v.stereo_offaxis, "Keep full width").on_hover_text("Shift the lens rather than the picture, so nothing is cut off at the sides");
            });
            if !v.stereo_offaxis {
                ui.checkbox(&mut v.stereo_crop_enabled, "Crop the empty edges");
            }
            ui.checkbox(&mut v.stereo_border_enabled, "White border");
            if v.stereo_border_enabled {
                slider(ui, "Border", &mut v.stereo_border_thickness, 0.1..=10.0, 1.0, "%", "Border thickness");
            }
            ui.checkbox(&mut v.stereo_outline_enabled, "Black outline");
            if v.stereo_outline_enabled {
                slider(ui, "Outline", &mut v.stereo_outline_thickness, 0.1..=10.0, 0.5, "%", "Outline thickness");
            }
        }
        heading(ui, "Background");
        color(ui, if v.background_gradient { "Bottom" } else { "Colour" }, &mut v.background_color);
        ui.checkbox(&mut v.background_gradient, "Fade to a second colour");
        if v.background_gradient {
            color(ui, "Top", &mut v.background_top);
        }
        slider(ui, "Fog", &mut v.fog, 0.0..=1.0, 0.0, "", "Fade distant parts into the background");
        heading(ui, "Preview");
        slider(ui, "Detail", &mut v.preview_quality, 5.0..=300.0, 100.0, "%", "Mesh detail while editing. Exports use their own setting.");
        heading(ui, "New projects");
        note(ui, "New projects and scenes start with the 3D layout, depth, picture size and export format you chose last. A saved project keeps its own.");
        if ui.button("Back to standard settings").on_hover_text("Flat picture, 1920 x 1080. Undo brings yours back.").clicked() {
            v.adopt(&View::default());
        }
    }
}

fn draw_layout(p: &Painter, r: Rect, mode: ViewMode) {
    let (left, right) = (Color32::from_rgb(230, 90, 90), Color32::from_rgb(80, 200, 220));
    let frame = r.shrink2(vec2(r.width() * 0.12, 4.0));
    let ball = |p: &Painter, r: Rect, shift: f32, c: Color32| {
        p.rect_filled(r, 2.0, DARK.bg);
        p.circle_filled(r.center() + vec2(shift, 0.0), r.height() * 0.28, c);
    };
    let half = |i: f32| Rect::from_min_size(frame.min + vec2(frame.width() * 0.5 * i, 0.0), vec2(frame.width() * 0.5 - 1.0, frame.height()));
    match mode {
        ViewMode::Mono => ball(p, frame, 0.0, DARK.text),
        ViewMode::Cross | ViewMode::Parallel => {
            let (a, b) = if mode == ViewMode::Cross { (right, left) } else { (left, right) };
            ball(p, half(0.0), 0.0, a);
            ball(p, half(1.0), 0.0, b);
        }
        ViewMode::HalfSbs => {
            for (i, c) in [(0.0, left), (1.0, right)] {
                p.rect_filled(half(i), 2.0, DARK.bg);
                p.rect_filled(Rect::from_center_size(half(i).center(), vec2(frame.height() * 0.28, frame.height() * 0.6)), 4.0, c);
            }
        }
        ViewMode::OverUnder => {
            for (i, c) in [(0.0, left), (1.0, right)] {
                let h = frame.height() * 0.5;
                ball(p, Rect::from_min_size(frame.min + vec2(0.0, h * i), vec2(frame.width(), h - 1.0)), 0.0, c);
            }
        }
        ViewMode::Anaglyph => {
            p.rect_filled(frame, 2.0, DARK.bg);
            p.circle_filled(frame.center() - vec2(4.0, 0.0), frame.height() * 0.28, left.gamma_multiply(0.7));
            p.circle_filled(frame.center() + vec2(4.0, 0.0), frame.height() * 0.28, right.gamma_multiply(0.6));
        }
        ViewMode::Interlaced => {
            let rows = 8;
            for i in 0..rows {
                let h = frame.height() / rows as f32;
                let line = Rect::from_min_size(frame.min + vec2(0.0, h * i as f32), vec2(frame.width(), h - 1.0));
                p.rect_filled(line, 0.0, if i % 2 == 0 { left } else { right }.gamma_multiply(0.7));
            }
        }
    }
}
