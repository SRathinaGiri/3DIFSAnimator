//! The 3D view: orbiting, zooming, and handles that edit the scene in place.

use super::{App, Show, Tab, Tool, style::*};
use crate::project::{Sides, *};
use crate::render::{CameraFrame, Options, output_size};
use crate::timeline;
use eframe::egui::*;
use glam::{Affine3A, Vec3};

/// A change in the handle's own space.
pub enum Delta {
    Move(Vec3),
    /// Degrees about an axis.
    Turn(usize, f32),
    Scale(Vec3),
}

pub struct Grab {
    /// 0..=2 for an axis, 3 for the centre handle.
    axis: usize,
    last: Pos2,
}

struct Screen {
    cam: CameraFrame,
    rect: Rect,
    /// The space being edited: the first spot the chosen object grows from.
    frame: Affine3A,
}

impl Screen {
    fn at(&self, p: Vec3) -> Option<Pos2> {
        self.cam.project(p, self.rect.width(), self.rect.height()).map(|(x, y, _)| self.rect.min + vec2(x, y))
    }
    fn local(&self, p: Vec3) -> Option<Pos2> {
        self.at(self.frame.transform_point3(p))
    }
    /// World length of one screen point at the depth of `p`.
    fn unit(&self, p: Vec3) -> f32 {
        let depth = (p - self.cam.eye).dot(self.cam.forward).max(0.01);
        depth * self.cam.tan_half * 2.0 / self.rect.height()
    }
    fn plane_move(&self, p: Vec3, d: Vec2) -> Vec3 {
        (self.cam.right * d.x - self.cam.up * d.y) * self.unit(p)
    }
}

fn distance_to_line(p: Pos2, line: &[Pos2]) -> f32 {
    line.windows(2)
        .map(|w| {
            let (a, d) = (w[0], w[1] - w[0]);
            let t = ((p - a).dot(d) / d.length_sq().max(1e-6)).clamp(0.0, 1.0);
            p.distance(a + d * t)
        })
        .fold(f32::INFINITY, f32::min)
}

const AXIS: [Vec3; 3] = [Vec3::X, Vec3::Y, Vec3::Z];

/// Draw a move/turn/scale handle and report how it was dragged this frame.
/// The flag tells whether the pointer is busy with the handle.
fn gizmo(ui: &Ui, s: &Screen, origin: Vec3, tool: Tool, use_axis: [bool; 3], grab: &mut Option<Grab>, press: Option<Pos2>) -> (Option<Delta>, bool) {
    let origin = s.frame.transform_point3(origin);
    let axes = AXIS.map(|a| s.frame.transform_vector3(a).normalize_or(a));
    let to_local = |v: Vec3| s.frame.matrix3.inverse() * v;
    let mirrored = s.frame.matrix3.determinant() < 0.0;
    let Some(centre) = s.at(origin) else {
        *grab = None;
        return (None, false);
    };
    let unit = s.unit(origin);
    let size = unit * 78.0;
    let lines: Vec<Vec<Pos2>> = axes
        .iter()
        .zip(use_axis)
        .map(|(a, used)| {
            if !used {
                vec![]
            } else if tool == Tool::Turn {
                let u = a.any_orthonormal_vector();
                let v = a.cross(u);
                (0..=48)
                    .filter_map(|i| {
                        let (sin, cos) = (std::f32::consts::TAU * i as f32 / 48.0).sin_cos();
                        s.at(origin + (u * cos + v * sin) * size)
                    })
                    .collect()
            } else {
                [Some(centre), s.at(origin + *a * size)].into_iter().flatten().collect()
            }
        })
        .collect();

    let pick = |p: Pos2| -> Option<usize> {
        if tool != Tool::Turn && p.distance(centre) < 11.0 {
            return Some(3);
        }
        (0..3).map(|i| (i, distance_to_line(p, &lines[i]))).filter(|h| h.1 < 8.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|h| h.0)
    };
    let pointer = ui.input(|i| i.pointer.latest_pos());
    if let Some(p) = press {
        *grab = pick(p).map(|axis| Grab { axis, last: p });
    }
    if !ui.input(|i| i.pointer.primary_down()) {
        *grab = None;
    }
    let hot = match grab {
        Some(g) => Some(g.axis),
        None => pointer.filter(|p| s.rect.contains(*p)).and_then(pick),
    };

    let mut delta = None;
    if let (Some(g), Some(p)) = (grab.as_mut(), pointer)
        && p != g.last
    {
        let d = p - g.last;
        delta = match (tool, g.axis) {
            (Tool::Move, 3) => Some(Delta::Move(to_local(s.plane_move(origin, d)))),
            (Tool::Scale, 3) => Some(Delta::Scale(Vec3::splat((1.0 + (d.x - d.y) * 0.004).clamp(0.5, 2.0)))),
            (Tool::Turn, axis) => {
                let (a, b) = (g.last - centre, p - centre);
                let mut turn = b.angle() - a.angle();
                turn = (turn + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                // Screen Y points down, and an axis pointing away turns the other way.
                let facing = if (axes[axis.min(2)].dot(s.cam.forward) < 0.0) != mirrored { -1.0 } else { 1.0 };
                Some(Delta::Turn(axis.min(2), turn.to_degrees() * facing))
            }
            (_, axis) => lines[axis].get(1).map(|end| {
                let dir = *end - centre;
                let along = d.dot(dir) / dir.length_sq().max(60.0);
                if tool == Tool::Move {
                    Delta::Move(to_local(axes[axis] * along * size))
                } else {
                    Delta::Scale(Vec3::ONE + AXIS[axis] * along.clamp(-0.5, 0.5))
                }
            }),
        };
        g.last = p;
    }

    let painter = ui.painter_at(s.rect);
    for i in 0..3 {
        let on = hot == Some(i);
        let color = if on { Color32::WHITE } else { AXES[i] };
        painter.add(eframe::egui::Shape::line(lines[i].clone(), Stroke::new(if on { 4.0 } else { 2.5 }, color)));
        if let (Some(end), true) = (lines[i].last(), tool != Tool::Turn) {
            if tool == Tool::Move {
                painter.circle_filled(*end, 6.0, color);
            } else {
                painter.rect_filled(Rect::from_center_size(*end, Vec2::splat(11.0)), 2.0, color);
            }
        }
    }
    if tool != Tool::Turn {
        painter.circle(centre, 6.0, if hot == Some(3) { DARK.accent } else { Color32::WHITE }, Stroke::new(1.0, DARK.bg));
    }
    (delta, hot.is_some())
}

impl App {
    pub(super) fn viewport(&mut self, ui: &mut Ui) {
        let area = ui.available_rect_before_wrap();
        ui.painter().rect_filled(area, 0.0, look().bg);
        let response = ui.interact(area, ui.scope_id().with("view"), Sense::click_and_drag());

        // Fit the output shape into the available area.
        let v = &self.project.view;
        let (rw, rh) = (v.render_width.max(1.0), v.render_height.max(1.0));
        let (ow, oh) = output_size(v, rw as u32, rh as u32);
        let fit = area.shrink(10.0);
        let scale = (fit.width() / ow as f32).min(fit.height() / oh as f32).max(0.001);
        let rect = Rect::from_center_size(area.center(), vec2(ow as f32, oh as f32) * scale);
        let px = scale * ui.ctx().pixels_per_point();
        let pose = self.current_pose();
        let options = Options {
            width: ((rw * px).round() as u32).max(16),
            height: ((rh * px).round() as u32).max(16),
            quality: v.preview_quality,
            supersample: self.stats.triangles < 2_000_000,
            transparent: false,
        };
        match self.draw_view(&pose, options) {
            Ok(Some(id)) => {
                ui.painter().image(id, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
            Ok(None) => {}
            Err(e) => {
                ui.painter().text(area.center(), Align2::CENTER_CENTER, e, FontId::proportional(14.0), look().text);
            }
        }
        ui.painter().rect_stroke(rect, 2.0, Stroke::new(1.0, look().line), StrokeKind::Outside);

        let frame = self.renderer.placed().frames.get(self.object).copied().unwrap_or(Affine3A::IDENTITY);
        let screen = Screen { cam: CameraFrame::new(&pose.camera), rect, frame };
        let press = response.drag_started_by(PointerButton::Primary).then(|| ui.input(|i| i.pointer.press_origin())).flatten();
        let handles = !self.playing && self.project.view.mode == ViewMode::Mono && self.look.is_none();
        let mut busy = false;
        if handles {
            busy = match self.tab {
                Tab::Light => self.light_handles(ui, &screen, press),
                Tab::Fractal if self.project.shape_of(self.object).structure == StructureKind::Custom => {
                    self.focused(|app| app.map_handles(ui, &screen, press, response.clicked()))
                }
                Tab::Objects if self.object > 0 && self.show == Show::Selection => self.place_handle(ui, &screen, press),
                _ if self.show == Show::Selection => self.step_handle(ui, &screen, press),
                _ => false,
            };
        } else {
            self.grab = None;
        }
        if !busy && response.clicked() && !self.project.objects.is_empty() && !self.playing && self.project.view.mode == ViewMode::Mono {
            self.pick(&screen, response.interact_pointer_pos());
        }
        if !busy {
            self.orbit(ui, &response, &screen);
        }
        if busy || self.grab.is_some() {
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
        }
        self.view_overlay(ui, area);
    }

    fn step_handle(&mut self, ui: &Ui, s: &Screen, press: Option<Pos2>) -> bool {
        let t = *self.current_pose().of(self.object);
        let origin = Vec3::new(t.add_x, t.add_y, t.add_z);
        let (delta, busy) = gizmo(ui, s, origin, self.tool, [true; 3], &mut self.grab, press);
        let step = self.selected_transform();
        match delta {
            Some(Delta::Move(d)) => {
                step.add_x += d.x;
                step.add_y += d.y;
                step.add_z += d.z;
            }
            Some(Delta::Turn(axis, deg)) => *[&mut step.rotate_x, &mut step.rotate_y, &mut step.rotate_z][axis] += deg,
            Some(Delta::Scale(f)) => {
                step.scale_x *= f.x;
                step.scale_y *= f.y;
                step.scale_z *= f.z;
            }
            None => {}
        }
        busy
    }

    /// Handles for where an object stands on its parent, or in the scene.
    fn place_handle(&mut self, ui: &Ui, s: &Screen, press: Option<Pos2>) -> bool {
        let object = &self.project.objects[self.object - 1];
        let alone = object.parent.is_none();
        let centred = !alone && object.sides == Sides::Center;
        let mut s = Screen { cam: s.cam, rect: s.rect, frame: s.frame };
        if alone {
            // Move along the scene's axes, whichever way the object is turned.
            s.frame = Affine3A::from_translation(Vec3::from(object.position));
        }
        let axes = match self.tool {
            Tool::Move if centred => return false,
            Tool::Move => [true, alone, alone],
            _ => [true; 3],
        };
        let (delta, busy) = gizmo(ui, &s, Vec3::ZERO, self.tool, axes, &mut self.grab, press);
        let reach = object.parent.map(|p| {
            let shape = self.project.shape_of(p);
            shape.size_x.max(shape.size_y).max(shape.size_z) * 0.5
        });
        let o = &mut self.project.objects[self.object - 1];
        match delta {
            Some(Delta::Move(d)) => match reach {
                Some(reach) => o.distance += d.x * o.size / reach.max(0.01),
                None => (0..3).for_each(|i| o.position[i] += d[i]),
            },
            Some(Delta::Turn(axis, deg)) => o.turn[axis] += deg,
            Some(Delta::Scale(f)) => o.size *= 1.0 + (f - Vec3::ONE).to_array().into_iter().max_by(|a, b| a.abs().total_cmp(&b.abs())).unwrap_or(0.0),
            None => {}
        }
        busy
    }

    /// Choose the object whose copy is under the pointer.
    fn pick(&mut self, s: &Screen, pointer: Option<Pos2>) {
        let Some(pointer) = pointer else { return };
        let built = self.renderer.placed();
        let mut best: Option<(f32, usize)> = None;
        for g in &built.groups {
            let shape = self.project.shape_of(g.object);
            let radius = (shape.size_x + shape.size_y + shape.size_z) / 6.0;
            for i in &built.list[g.start..g.end] {
                let at = Vec3::new(i.rows[0][3], i.rows[1][3], i.rows[2][3]);
                let scale = Vec3::new(i.rows[0][0], i.rows[1][0], i.rows[2][0]).length();
                let depth = (at - s.cam.eye).dot(s.cam.forward);
                let reach = (radius * scale / s.unit(at)).max(4.0);
                if best.is_none_or(|b| depth - radius * scale < b.0) && s.at(at).is_some_and(|p| p.distance(pointer) < reach) {
                    best = Some((depth - radius * scale, g.object));
                }
            }
        }
        if let Some((_, object)) = best {
            self.object = object;
        }
    }

    fn map_handles(&mut self, ui: &Ui, s: &Screen, press: Option<Pos2>, clicked: bool) -> bool {
        let shape = &self.project.shape;
        let half = Vec3::new(shape.size_x, shape.size_y, shape.size_z) * 0.5;
        // The chosen object stands in for the main form here.
        let place = half * timeline::state_before(&self.project, self.selected.map_or(0, |i| i + 1)).transform.spread;
        let at = |m: &IfsMap| Vec3::from(m.offset) * place;
        let painter = ui.painter_at(s.rect);
        let pointer = ui.input(|i| i.pointer.latest_pos());
        for (i, m) in shape.maps.iter().enumerate() {
            let Some(p) = s.local(at(m)) else { continue };
            let selected = i == self.map;
            // Outline of the copy this map makes.
            let affine = crate::ifs::map_affine(m, half, 0.0, 1.0);
            let corners: Vec<Option<Pos2>> = (0..8)
                .map(|c| {
                    let k = Vec3::new((c & 1) as f32, (c >> 1 & 1) as f32, (c >> 2) as f32) * 2.0 - Vec3::ONE;
                    s.local(at(m) + Vec3::from(affine.matrix3 * glam::Vec3A::from(k * half)))
                })
                .collect();
            let stroke = Stroke::new(if selected { 2.0 } else { 1.0 }, if selected { DARK.accent } else { DARK.dim.gamma_multiply(0.6) });
            for c in 0..8 {
                for bit in [1, 2, 4] {
                    if c & bit == 0
                        && let (Some(a), Some(b)) = (corners[c], corners[c | bit])
                    {
                        painter.line_segment([a, b], stroke);
                    }
                }
            }
            if !selected {
                painter.circle(p, 7.0, DARK.card, Stroke::new(2.0, DARK.accent));
                painter.text(p, Align2::CENTER_CENTER, i + 1, FontId::proportional(10.0), DARK.text);
                if clicked && pointer.is_some_and(|q| q.distance(p) < 12.0) {
                    self.map = i;
                    return true;
                }
            }
        }
        let Some(m) = shape.maps.get(self.map).copied() else { return false };
        let (delta, busy) = gizmo(ui, s, at(&m), self.tool, [true; 3], &mut self.grab, press);
        let m = &mut self.project.shape.maps[self.map];
        match delta {
            Some(Delta::Move(d)) => {
                for i in 0..3 {
                    m.offset[i] += d[i] / if place[i].abs() < 1e-3 { 1.0 } else { place[i] };
                }
            }
            Some(Delta::Turn(axis, deg)) => m.rotation[axis] += deg,
            Some(Delta::Scale(f)) => m.scale *= 1.0 + (f - Vec3::ONE).to_array().into_iter().max_by(|a, b| a.abs().total_cmp(&b.abs())).unwrap_or(0.0),
            None => {}
        }
        busy
    }

    fn light_handles(&mut self, ui: &Ui, s: &Screen, press: Option<Pos2>) -> bool {
        let painter = ui.painter_at(s.rect);
        let pointer = ui.input(|i| i.pointer.latest_pos());
        let mut hot = false;
        for i in 0..self.project.material.lights.len() {
            let l = self.project.material.lights[i];
            let Some(p) = s.at(Vec3::from(l.position)) else { continue };
            let c = Color32::from_rgb(l.color[0], l.color[1], l.color[2]);
            let near = pointer.is_some_and(|q| q.distance(p) < 14.0);
            painter.circle(p, 9.0, if l.enabled { c } else { DARK.card }, Stroke::new(if self.light == i { 3.0 } else { 1.0 }, if self.light == i { DARK.accent } else { DARK.dim }));
            painter.text(p, Align2::CENTER_CENTER, i + 1, FontId::proportional(10.0), if l.enabled { DARK.bg } else { DARK.text });
            hot |= near;
            if press.is_some_and(|q| q.distance(p) < 14.0) {
                self.light = i;
                self.grab = Some(Grab { axis: 3, last: press.unwrap_or(p) });
            }
        }
        if !ui.input(|i| i.pointer.primary_down()) {
            self.grab = None;
        }
        if let (Some(g), Some(p)) = (&mut self.grab, pointer) {
            let l = &mut self.project.material.lights[self.light];
            let at = Vec3::from(l.position);
            l.position = (at + s.plane_move(at, p - g.last)).to_array();
            g.last = p;
            return true;
        }
        hot
    }

    /// Orbit, pan and zoom. Edits the selected pose's camera, or a temporary
    /// one while "Look around" is on.
    fn orbit(&mut self, ui: &Ui, r: &Response, s: &Screen) {
        let shift = ui.input(|i| i.modifiers.shift);
        let d = r.drag_delta();
        let pan = r.dragged_by(PointerButton::Secondary) || r.dragged_by(PointerButton::Middle) || (shift && r.dragged());
        let zoom = if r.contains_pointer() { ui.input(|i| i.smooth_scroll_delta.y) } else { 0.0 };
        if r.double_clicked() {
            self.frame_all();
        }
        if (d == Vec2::ZERO || !r.dragged()) && zoom == 0.0 {
            return;
        }
        let before = self.current_pose().camera;
        let mut c = before;
        if d != Vec2::ZERO && r.dragged() {
            if pan {
                let target = Vec3::new(c.center_x, c.center_y, c.center_z);
                let m = -s.plane_move(target, d);
                c.center_x += m.x;
                c.center_y += m.y;
                c.center_z += m.z;
            } else {
                c.azimuth -= d.x * 0.35;
                c.elevation += d.y * 0.35;
            }
        }
        c.distance = (c.distance * (-zoom * 0.0022).exp()).clamp(0.1, 900.0);
        if let Some(look) = &mut self.look {
            *look = c;
            return;
        }
        // Changing the camera means changing the selected pose, so show it.
        if self.show != Show::Selection {
            self.show_selection();
            return;
        }
        match self.selected {
            None => self.project.camera = c,
            Some(i) => {
                let m = &mut self.project.keyframes.items[i].config.camera_motion;
                m.zoom_delta += c.distance - before.distance;
                m.pitch_delta += c.elevation - before.elevation;
                m.yaw_turns += (c.azimuth - before.azimuth) / 360.0;
                m.pan_x += c.center_x - before.center_x;
                m.pan_y += c.center_y - before.center_y;
                m.pan_z += c.center_z - before.center_z;
            }
        }
    }

    fn view_overlay(&mut self, ui: &mut Ui, area: Rect) {
        let bar = Rect::from_min_size(area.min + vec2(14.0, 12.0), vec2(area.width() - 28.0, 28.0));
        ui.scope_builder(UiBuilder::new().max_rect(bar), |ui| {
            ui.horizontal(|ui| {
                for (tool, name, key, help) in [
                    (Tool::Move, "Move", "W", "Drag the arrows to set the distance between copies"),
                    (Tool::Turn, "Turn", "E", "Drag the rings to set how much each copy turns"),
                    (Tool::Scale, "Scale", "R", "Drag the boxes to make each copy grow or shrink"),
                ] {
                    if ui.selectable_label(self.tool == tool, name).on_hover_text(format!("{help} ({key})")).clicked() {
                        self.tool = tool;
                    }
                }
                ui.separator();
                if ui.button("Fit").on_hover_text("Frame the whole form (F, or double-click the view)").clicked() {
                    self.frame_all();
                }
                let looking = self.look.is_some();
                if ui.selectable_label(looking, "Look around").on_hover_text("Orbit freely without changing the animation's camera").clicked() {
                    self.look = if looking { None } else { Some(self.current_pose().camera) };
                }
                if ui.checkbox(&mut self.project.view.show_floor, "Grid").changed() {
                    self.settings.grid = self.project.view.show_floor;
                    self.settings.save();
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let s = &self.stats;
                    let mut text = format!("{} copies   {} triangles", thousands(s.instances), thousands(s.triangles));
                    if s.limited {
                        text += "   (trimmed to stay fast)";
                    }
                    ui.label(RichText::new(text).size(11.5).color(look().dim));
                });
            });
        });
        let hint = if let Some(e) = &self.stats.mesh_error {
            format!("Imported mesh: {e}")
        } else if self.playing || self.show == Show::Frame {
            String::new()
        } else {
            let what = match self.selected {
                None => "the starting pose".to_owned(),
                Some(i) => format!("the end of move {}", i + 1),
            };
            format!("Editing {what}.  Drag to orbit, right-drag to pan, scroll to zoom.")
        };
        ui.painter().text(area.left_bottom() + vec2(16.0, -12.0), Align2::LEFT_BOTTOM, hint, FontId::proportional(11.5), look().dim);
    }
}

pub fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}
