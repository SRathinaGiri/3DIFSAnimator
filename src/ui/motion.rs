//! The timeline at the bottom and the pose inspector on the right.

use super::{App, Show, style::*};
use crate::project::*;
use crate::timeline;
use eframe::egui::*;

const MIN_BLOCK: f32 = 46.0;

impl App {
    fn add_move(&mut self, at: usize, item: Keyframe) {
        self.project.keyframes.items.insert(at, item);
        self.project.sanitize();
        self.select(Some(at));
    }

    pub(super) fn delete_move(&mut self) {
        if let Some(i) = self.selected
            && self.project.keyframes.items.len() > 1
        {
            self.project.remove_move(i);
            self.select(i.checked_sub(1));
        }
    }

    pub(super) fn timeline_panel(&mut self, ui: &mut Ui) {
        let total = timeline::total_frames(&self.project);
        ui.horizontal(|ui| {
            if ui.add_sized([72.0, 26.0], Button::new(RichText::new(if self.playing { "Pause" } else { "Play" }).strong())).on_hover_text("Space").clicked() {
                self.toggle_play();
            }
            if ui.button("To start").on_hover_text("Home").clicked() {
                self.scrub(0);
            }
            let fps = self.project.animation.fps;
            ui.label(RichText::new(format!("{:.2} s", self.frame as f32 / fps)).monospace());
            ui.label(RichText::new(format!("frame {} of {total}", self.frame + 1)).color(look().dim).size(12.0));
            ui.separator();
            ui.add(DragValue::new(&mut self.project.animation.fps).range(1.0..=120.0).speed(0.2).max_decimals(0).suffix(" fps"));
            ui.checkbox(&mut self.project.animation.seamless_loop, "Seamless loop")
                .on_hover_text("Skip the repeated last frame, for animations that end where they began");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let count = self.project.keyframes.items.len();
                if let Some(i) = self.selected {
                    if ui.add_enabled(count > 1, Button::new("Delete")).clicked() {
                        self.delete_move();
                    }
                    if ui.button("Duplicate").clicked() {
                        self.add_move(i + 1, self.project.keyframes.items[i].clone());
                    }
                    if ui.button("Reverse").on_hover_text("Add a move that undoes this one, so the animation returns").clicked() {
                        self.add_move(i + 1, reversed(&self.project.keyframes.items[i]));
                    }
                    if ui.add_enabled(i + 1 < count, Button::new(">")).on_hover_text("Move later").clicked() {
                        self.project.keyframes.items.swap(i, i + 1);
                        self.select(Some(i + 1));
                    }
                    if ui.add_enabled(i > 0, Button::new("<")).on_hover_text("Move earlier").clicked() {
                        self.project.keyframes.items.swap(i, i - 1);
                        self.select(Some(i - 1));
                    }
                }
            });
        });

        let (rect, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
        let start_w = 86.0;
        let add_w = 74.0;
        let ruler_h = 20.0;
        let row = Rect::from_min_max(rect.min + vec2(0.0, ruler_h), rect.max);
        let track = Rect::from_min_max(row.min + vec2(start_w + 8.0, 0.0), row.max - vec2(add_w + 8.0, 0.0));

        // Short moves keep a grabbable width; the rest share what is left by duration.
        let durations: Vec<f32> = self.project.keyframes.items.iter().map(|k| k.duration).collect();
        let sum: f32 = durations.iter().sum();
        let floor = MIN_BLOCK.min(track.width() / durations.len() as f32);
        let spare = (track.width() - floor * durations.len() as f32).max(0.0);
        let mut x = track.left();
        let blocks: Vec<Rect> = durations
            .iter()
            .map(|d| {
                let w = floor + spare * d / sum;
                let r = Rect::from_min_size(pos2(x, track.top()), vec2(w, track.height()));
                x += w;
                r
            })
            .collect();
        let starts: Vec<u32> = (0..=durations.len()).map(|i| timeline::segment_start(&self.project, i)).collect();
        let x_of = |frame: u32| {
            let i = starts[1..].iter().position(|s| frame < *s).unwrap_or(blocks.len() - 1);
            let t = (frame - starts[i]) as f32 / (starts[i + 1] - starts[i]) as f32;
            blocks[i].left() + blocks[i].width() * t.min(1.0)
        };

        // Ruler and scrubbing.
        let ruler = Rect::from_min_max(pos2(track.left(), rect.top()), pos2(track.right(), track.top()));
        let scrub = ui.interact(ruler.expand2(vec2(6.0, 0.0)), ui.scope_id().with("ruler"), Sense::click_and_drag());
        if let Some(p) = scrub.interact_pointer_pos() {
            let i = blocks.iter().position(|b| p.x < b.right()).unwrap_or(blocks.len() - 1);
            let t = ((p.x - blocks[i].left()) / blocks[i].width()).clamp(0.0, 1.0);
            let frame = starts[i] as f32 + t * (starts[i + 1] - starts[i]) as f32;
            self.scrub((frame.round() as u32).min(total - 1));
        }
        let painter = ui.painter().clone();
        painter.rect_filled(Rect::from_min_max(ruler.left_center() - vec2(0.0, 2.0), ruler.right_center() + vec2(0.0, 2.0)), 2.0, look().line);
        let mut seconds = 0.0;
        for (b, d) in blocks.iter().zip(&durations) {
            seconds += d;
            painter.text(pos2(b.right(), ruler.center().y), Align2::CENTER_CENTER, format!("{seconds:.1}"), FontId::proportional(10.0), look().dim);
        }

        // Starting pose.
        let start_rect = Rect::from_min_size(row.min, vec2(start_w, row.height()));
        if self.block(ui, start_rect, None, "Start") {
            self.select(None);
        }

        for (i, b) in blocks.iter().enumerate() {
            let b = b.shrink2(vec2(2.0, 0.0));
            let label = format!("Move {}", i + 1);
            if self.block(ui, b, Some(i), &label) {
                self.select(Some(i));
            }
            // Drag the right edge to change the duration.
            let edge = Rect::from_center_size(b.right_center(), vec2(10.0, b.height()));
            let r = ui.interact(edge, ui.scope_id().with(("edge", i)), Sense::drag()).on_hover_and_drag_cursor(CursorIcon::ResizeHorizontal);
            if r.dragged() {
                let k = &mut self.project.keyframes.items[i];
                k.duration = (k.duration * (1.0 + r.drag_delta().x / 140.0)).clamp(0.1, 600.0);
            }
            if r.hovered() || r.dragged() {
                painter.rect_filled(Rect::from_center_size(b.right_center(), vec2(3.0, b.height() - 8.0)), 1.5, look().accent);
            }
        }

        let add = Rect::from_min_size(pos2(track.right() + 8.0, row.top()), vec2(add_w, row.height()));
        if ui.put(add, Button::new(RichText::new("+ Move").size(13.0))).on_hover_text("Add a move after the last one, then pose it in the 3D view").clicked() {
            self.add_move(durations.len(), Keyframe { duration: 2.0, easing: Easing::InOut, ..Keyframe::default() });
        }

        let x = if self.show == Show::Selection && !self.playing {
            self.selected.map_or(track.left(), |i| blocks.get(i).map_or(track.right(), |b| b.right()))
        } else {
            x_of(self.frame.min(total - 1))
        };
        painter.line_segment([pos2(x, ruler.center().y), pos2(x, track.bottom())], Stroke::new(2.0, look().strong));
        painter.circle_filled(pos2(x, ruler.center().y), 6.0, look().strong);
    }

    /// One pose on the timeline: its picture, name and easing curve.
    fn block(&mut self, ui: &mut Ui, rect: Rect, index: Option<usize>, label: &str) -> bool {
        let r = ui.interact(rect, ui.scope_id().with(("pose", index)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
        let on = self.selected == index && !self.playing && self.show == Show::Selection;
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 7.0, if r.hovered() { look().hover } else { look().card });

        let pose = timeline::state_before(&self.project, index.map_or(0, |i| i + 1));
        let q = &self.project;
        let sig = super::thumbs::signature(&(&q.shape, &q.objects, q.hide_main, &q.material, &pose.transform, &pose.objects, &pose.camera, q.view.background_color));
        let picture_w = (rect.height() * 1.375).min(rect.width());
        let picture = Rect::from_min_size(rect.right_top() - vec2(picture_w, 0.0), vec2(picture_w, rect.height()));
        let project = &self.project;
        let make = || {
            let mut q = project.clone();
            q.hold(&pose);
            let mut q = super::thumbs::miniature(q);
            if q.view.background_color == look().picture {
                let [r, g, b, _] = look().card.to_array();
                q.view.background_color = [r, g, b];
            }
            (q, pose)
        };
        let key = index.map_or("pose-start".to_owned(), |i| format!("pose{i}"));
        if let Some(id) = self.thumbs.get(ui.ctx(), &self.state, &key, sig, false, make) {
            // Fill the block, trimming the picture's sides if it is narrow.
            let u = 0.5 * picture.width() / (picture.height() * 1.375).max(1.0);
            let uv = Rect::from_min_max(pos2(0.5 - u, 0.0), pos2(0.5 + u, 1.0));
            p.add(epaint::RectShape::filled(picture.shrink(2.0), 5.0, Color32::WHITE).with_texture(id, uv));
        }
        if let Some(i) = index {
            let k = &self.project.keyframes.items[i];
            let space = Rect::from_min_max(rect.min + vec2(10.0, 24.0), pos2(picture.left() - 8.0, rect.max.y - 10.0));
            if space.width() > 24.0 {
                curve(&p, space, k.easing, Stroke::new(1.8, look().accent.gamma_multiply(0.8)));
            }
        }
        if index.is_none() {
            p.rect_filled(Rect::from_min_size(rect.min + vec2(3.0, 3.0), vec2(40.0, 19.0)), 4.0, look().card.gamma_multiply(0.85));
        }
        let name = p.text(rect.left_top() + vec2(8.0, 5.0), Align2::LEFT_TOP, label, FontId::proportional(11.5), look().text);
        if let Some(i) = index {
            let seconds = format!("{:.1} s", self.project.keyframes.items[i].duration);
            p.text(name.right_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, seconds, FontId::proportional(10.5), look().dim);
        }
        let stroke = if on { Stroke::new(2.0, look().accent) } else { Stroke::new(1.0, look().line) };
        p.rect_stroke(rect, 7.0, stroke, StrokeKind::Inside);
        r.clicked()
    }

    pub(super) fn pose_panel(&mut self, ui: &mut Ui) {
        ui.add_space(2.0);
        ui.label(RichText::new(self.selected.map_or("Start".to_owned(), |i| format!("Move {}", i + 1))).size(17.0).strong());
        note(ui, if self.selected.is_none() { "How the animation begins" } else { "What changes during this move" });
        self.object_chips(ui);
        self.focused(|app| app.pose_controls(ui));
        ui.add_space(12.0);
    }

    fn pose_controls(&mut self, ui: &mut Ui) {
        let selected = self.selected;
        let before = (self.project.transform, self.project.camera, self.project.keyframes.items.clone());
        let fractal = self.project.shape.structure != StructureKind::None;
        let warped = self.project.shape.warp != Warp::None;
        let morphs = warped || crate::equations::morphs(self.project.shape.structure);
        let folds = self.project.shape.fold_mode == FoldMode::PolyFold || self.project.shape.kind == ShapeKind::Petal;
        let link = &mut self.link_scale;

        if let Some(i) = selected {
            let k = &mut self.project.keyframes.items[i];
            heading(ui, "Timing");
            slider_with(ui, "Length", &mut k.duration, 1.0, "Seconds this move takes", |v| {
                Slider::new(v, 0.1..=30.0).logarithmic(true).suffix(" s").max_decimals(1).clamping(SliderClamping::Never)
            });
            grid(ui, 5, 0.6, Easing::ALL.len(), |ui, size, n| {
                let e = Easing::ALL[n];
                let name = ["Even", "Start slow", "End slow", "Both", "Smooth", "Over", "Spring", "Bounce", "Hold"][n];
                let r = tile(ui, size, "", k.easing == e, |p, r, hover| {
                    let room = Rect::from_min_max(r.min + vec2(6.0, 8.0), r.max + vec2(-6.0, 5.0));
                    curve(p, room, e, Stroke::new(1.8, if hover || k.easing == e { look().accent } else { look().dim }));
                });
                if r.on_hover_text(name).clicked() {
                    k.easing = e;
                }
            });
        }

        let base = selected.is_none();
        let t = match selected {
            None => &mut self.project.transform,
            Some(i) => &mut self.project.keyframes.items[i].config.transform,
        };
        heading(ui, if base { "Each copy, compared with the last" } else { "Change to each copy" });
        if base {
            slider_with(ui, "Copies", &mut t.iterations, 12.0, "How many times the shape repeats", |v| {
                Slider::new(v, 1.0..=200.0).logarithmic(true).integer().clamping(SliderClamping::Never)
            });
        } else {
            slider_with(ui, "Add copies", &mut t.iterations, 0.0, "Copies gained or lost during this move", |v| {
                Slider::new(v, -60.0..=60.0).integer().clamping(SliderClamping::Never)
            });
        }
        if *link {
            let mut s = t.scale_x;
            if slider(ui, "Scale", &mut s, 0.5..=1.5, if base { 0.9 } else { 1.0 }, "x", "Below 1 each copy shrinks, above 1 it grows") {
                let k = if t.scale_x.abs() > 1e-3 { s / t.scale_x } else { 1.0 };
                t.scale_x = s;
                t.scale_y *= k;
                t.scale_z *= k;
            }
        } else {
            xyz(ui, "Scale", [&mut t.scale_x, &mut t.scale_y, &mut t.scale_z], 0.003, -5.0..=5.0, "", "Size of each copy compared with the last");
        }
        xyz(ui, "Turn", [&mut t.rotate_x, &mut t.rotate_y, &mut t.rotate_z], 0.3, -36000.0..=36000.0, "°", "Rotation added by each copy");
        xyz(ui, "Move", [&mut t.add_x, &mut t.add_y, &mut t.add_z], 0.01, -100.0..=100.0, "", "Distance from one copy to the next");
        ui.checkbox(link, "Keep proportions when scaling");
        if folds || t.raise != 0.0 || t.raise_step != 0.0 {
            slider(ui, "Raise", &mut t.raise, -90.0..=90.0, 0.0, "°", "Lift every copy from lying flat to upright. Opens and closes a flower.");
            slider(ui, "Raise more", &mut t.raise_step, -30.0..=30.0, 0.0, "°", "Extra lift from one copy to the next. No copy goes past upright.");
        }
        if fractal && !base {
            slider(ui, "Twist", &mut t.twist, -180.0..=180.0, 0.0, "°", "Turn every branch of the fractal");
            slider(ui, "Spread", &mut t.spread, 0.0..=3.0, 1.0, "x", "Pull branches apart or together");
        }
        if warped {
            slider(ui, "Warp", &mut t.warp, -3.0..=3.0, if base { 1.0 } else { 0.0 }, "", "Strength of the curved transformation");
        }
        if morphs {
            slider(ui, "Morph", &mut t.morph, -720.0..=720.0, 0.0, "°", "Carries the equation through its shapes. 360° comes back to the start.");
        }
        if !base {
            slider(ui, "Hue", &mut t.hue, -360.0..=360.0, 0.0, "°", "Shift the colours during this move");
        }

        heading(ui, if base { "Camera" } else { "Camera movement" });
        match selected {
            None => {
                let c = &mut self.project.camera;
                slider_with(ui, "Distance", &mut c.distance, 12.0, "How far away the camera is", |v| {
                    Slider::new(v, 0.5..=200.0).logarithmic(true).max_decimals(1).clamping(SliderClamping::Never)
                });
                slider(ui, "Around", &mut c.azimuth, -180.0..=180.0, 35.0, "°", "Angle around the scene");
                slider(ui, "Above", &mut c.elevation, -90.0..=90.0, 20.0, "°", "Angle above the ground");
                slider(ui, "Lens", &mut c.fov, 10.0..=120.0, 60.0, "°", "Small is telephoto, large is wide-angle");
                xyz(ui, "Look at", [&mut c.center_x, &mut c.center_y, &mut c.center_z], 0.02, -500.0..=500.0, "", "Point the camera is aimed at");
            }
            Some(i) => {
                let m = &mut self.project.keyframes.items[i].config.camera_motion;
                let mut orbit = m.yaw_turns * 360.0;
                if slider(ui, "Orbit", &mut orbit, -720.0..=720.0, 0.0, "°", "How far to travel around the scene. 360° is a full circle.") {
                    m.yaw_turns = orbit / 360.0;
                }
                slider(ui, "Tilt", &mut m.pitch_delta, -90.0..=90.0, 0.0, "°", "Rise above or sink below");
                slider(ui, "Zoom", &mut m.zoom_delta, -20.0..=20.0, 0.0, "", "Negative moves closer");
                slider(ui, "Lens", &mut m.fov_delta, -60.0..=60.0, 0.0, "°", "Widen or narrow the view");
                xyz(ui, "Travel", [&mut m.pan_x, &mut m.pan_y, &mut m.pan_z], 0.02, -1000.0..=1000.0, "", "Shift the point the camera looks at");
                if ui.button("Keep the camera still").clicked() {
                    *m = CameraMotion::default();
                }
            }
        }
        // Edits here are about the selected pose, so bring it into view.
        if before != (self.project.transform, self.project.camera, self.project.keyframes.items.clone()) {
            self.show_selection();
        }
    }
}

/// The move that takes the scene back to where `k` started.
fn reversed(k: &Keyframe) -> Keyframe {
    let m = &k.config.camera_motion;
    let inverse = |v: f32| if v.abs() < 1e-4 { 1.0 } else { 1.0 / v };
    let undo = |t: &Transform| Transform {
        scale_x: inverse(t.scale_x),
        scale_y: inverse(t.scale_y),
        scale_z: inverse(t.scale_z),
        rotate_x: -t.rotate_x,
        rotate_y: -t.rotate_y,
        rotate_z: -t.rotate_z,
        add_x: -t.add_x,
        add_y: -t.add_y,
        add_z: -t.add_z,
        iterations: -t.iterations,
        twist: -t.twist,
        spread: inverse(t.spread),
        hue: -t.hue,
        warp: -t.warp,
        morph: -t.morph,
        absent: -t.absent,
        raise: -t.raise,
        raise_step: -t.raise_step,
    };
    let camera_motion = CameraMotion {
        zoom_delta: -m.zoom_delta,
        pitch_delta: -m.pitch_delta,
        yaw_turns: -m.yaw_turns,
        pan_x: -m.pan_x,
        pan_y: -m.pan_y,
        pan_z: -m.pan_z,
        fov_delta: -m.fov_delta,
    };
    let objects = k.config.objects.iter().map(undo).collect();
    Keyframe { config: KeyframeConfig { transform: undo(&k.config.transform), objects, camera_motion }, ..*k }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reversed_move_returns_to_the_start() {
        let mut p = crate::presets::starter("Symmetry Burst").unwrap();
        let back = reversed(&p.keyframes.items[0]);
        p.keyframes.items.push(back);
        let timeline::Pose { transform: t, camera: c, .. } = timeline::state_before(&p, 2);
        assert!((t.rotate_z - p.transform.rotate_z).abs() < 1e-3);
        assert!((t.scale_x - p.transform.scale_x).abs() < 1e-5);
        assert_eq!(t.iterations, p.transform.iterations);
        assert!((c.azimuth - p.camera.azimuth).abs() < 1e-3 && (c.distance - p.camera.distance).abs() < 1e-4);
    }
}
