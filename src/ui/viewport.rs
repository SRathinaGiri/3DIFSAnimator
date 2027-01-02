//! The 3D view: orbiting, zooming, and handles that edit the scene in place.

use super::{App, Show, Tab, Tool, Turning, settings::PREVIEW, style::*};
use crate::project::{Sides, *};
use crate::render::{CameraFrame, Options, output_size};
use crate::timeline;
use eframe::egui::*;
use glam::{Affine3A, EulerRot, Mat3, Quat, Vec3};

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
    /// The line of sight through a place on the screen.
    fn ray(&self, p: Pos2) -> Vec3 {
        let d = (p - self.rect.center()) / (self.rect.height() * 0.5) * self.cam.tan_half;
        (self.cam.forward + self.cam.right * d.x - self.cam.up * d.y).normalize()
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

/// Degrees for each point dragged.
const TURN_SPEED: f32 = 0.35;

/// The angles after another turn on top, chosen close to those before so that a
/// move between the two takes the short way.
fn turned(now: [f32; 3], roll: Quat) -> [f32; 3] {
    let [x, y, z] = now.map(f32::to_radians);
    let q = (roll * Quat::from_euler(EulerRot::ZYX, z, y, x)).normalize();
    let (z, y, x) = q.to_euler(EulerRot::ZYX);
    let e = [x, y, z].map(f32::to_degrees);
    let near = |e: [f32; 3]| -> [f32; 3] { std::array::from_fn(|i| now[i] + (e[i] - now[i] + 180.0).rem_euclid(360.0) - 180.0) };
    let far = |e: &[f32; 3]| (0..3).map(|i| (e[i] - now[i]).powi(2)).sum::<f32>();
    let (a, b) = (near(e), near([e[0] + 180.0, 180.0 - e[1], e[2] + 180.0]));
    if far(&a) <= far(&b) { a } else { b }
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

/// How large to show the whole picture `out`, so that the longer side of one eye
/// measures `size`, as far as there is room.
fn preview_scale(room: Vec2, out: Vec2, eye: f32, size: f32) -> f32 {
    (room.x / out.x).min(room.y / out.y).min(size / eye).max(0.001)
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
        // How a graphics card copes is best seen with the largest picture.
        let size = if crate::graphics::trial().is_some() { f32::INFINITY } else { self.settings.preview.clamp(*PREVIEW.start(), *PREVIEW.end()) };
        let scale = preview_scale(fit.size(), vec2(ow as f32, oh as f32), rw.max(rh), size);
        let rect = Rect::from_center_size(area.center(), vec2(ow as f32, oh as f32) * scale);
        let px = scale * ui.ctx().pixels_per_point();
        let pose = self.current_pose();
        let options = Options {
            width: ((rw * px).round() as u32).max(16),
            height: ((rh * px).round() as u32).max(16),
            quality: v.preview_quality,
            supersample: self.stats.triangles < 2_000_000 && !self.renderer.is_slow(),
            transparent: false,
            draft: true,
        };
        match self.draw_view(ui.ctx(), &pose, options) {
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
        let bending = self.tab == Tab::Objects || (self.bending && self.selected.is_some());
        if !bending || (self.drawing_for.is_some() && self.drawing_for != self.selected) {
            self.drawing = None;
        }
        if handles && bending && self.show == Show::Selection {
            self.magnet_ring(ui, &screen, frame, &pose);
            busy = self.path_handles(ui, &screen, &pose, press, response.clicked());
        } else {
            self.bend.1 = None;
        }
        if busy {
            self.grab = None;
        } else if handles {
            busy = match self.tab {
                Tab::Light => self.light_handles(ui, &screen, press),
                Tab::Fractal if self.project.shape_of(self.object).structure == StructureKind::Custom && self.project.steps(self.object).take(self.selected.map_or(0, |i| i + 1)).all(|s| s.fractal.is_none()) => {
                    self.focused(|app| app.map_handles(ui, &screen, press, response.clicked()))
                }
                Tab::Objects if self.object > 0 && self.show == Show::Selection => self.place_handle(ui, &screen, press),
                _ if self.show == Show::Selection => self.alike(|app| app.step_handle(ui, &screen, press)),
                _ => false,
            };
        } else {
            self.grab = None;
        }
        if !busy && response.clicked() && !self.project.objects.is_empty() && !self.playing && self.project.view.mode == ViewMode::Mono {
            self.pick(&screen, response.interact_pointer_pos(), ui.input(|i| i.modifiers.command));
        }
        if !busy {
            self.alike(|app| app.orbit(ui, &response, &screen));
        }
        self.ball(ui, area, &screen);
        if busy || self.grab.is_some() {
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
        }
        self.view_overlay(ui, area);
    }

    /// How far the chosen magnet is felt.
    fn magnet_ring(&self, ui: &Ui, s: &Screen, at: glam::Affine3A, pose: &timeline::Pose) {
        let shape = self.project.shape_of(self.object);
        let Some(magnet) = pose.of(self.object).works(shape).magnets.into_iter().find(|m| m.does != Force::None) else { return };
        let size = at.matrix3.determinant().abs().cbrt() * (shape.size_x + shape.size_y + shape.size_z) / 6.0;
        let (middle, side) = (Vec3::from(at.translation), s.cam.forward.any_orthonormal_vector());
        let up = s.cam.forward.cross(side);
        let ring: Vec<Pos2> = (0..=72).filter_map(|i| {
            let (y, x) = (i as f32 / 72.0 * std::f32::consts::TAU).sin_cos();
            s.at(middle + (side * x + up * y) * (size + magnet.reach))
        }).collect();
        let line = eframe::egui::Shape::dashed_line(&ring, Stroke::new(1.2, DARK.accent.gamma_multiply(0.6)), 5.0, 5.0);
        ui.painter_at(s.rect).extend(line);
    }

    /// Draw a path by hand, or bend the one there is by its points.
    fn path_handles(&mut self, ui: &Ui, s: &Screen, pose: &timeline::Pose, press: Option<Pos2>, clicked: bool) -> bool {
        let n = self.object;
        let pointer = ui.input(|i| i.pointer.latest_pos());
        let down = ui.input(|i| i.pointer.primary_down());
        let shown = self.shown_path().map(|(of, r)| (of, r.clone()));
        if self.drawing.is_none() && shown.is_none() {
            return false;
        }
        let of = if self.drawing.is_some() { self.drawing_for } else { shown.as_ref().and_then(|s| s.0) };
        let space = self.shown_space(pose, of);
        let painter = ui.painter_at(s.rect);
        let stroke = |points: &[Vec3], color: Color32| {
            for w in points.windows(2) {
                if let (Some(a), Some(b)) = (s.at(w[0]), s.at(w[1])) {
                    painter.line_segment([a, b], Stroke::new(2.0, color));
                }
            }
        };
        if let Some(line) = &mut self.drawing {
            if s.rect.contains(pointer.unwrap_or_default()) {
                ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
            }
            let origin = Vec3::from(space.translation);
            let normal = if self.draw_flat { Vec3::Z } else { s.cam.forward };
            let touch = |p: Pos2| {
                let ray = s.ray(p);
                let far = (origin - s.cam.eye).dot(normal) / ray.dot(normal);
                (far > 0.0 && far < 20.0 * s.cam.eye.distance(origin).max(1.0)).then(|| s.cam.eye + ray * far)
            };
            if let Some(p) = press {
                line.clear();
                line.extend(touch(p));
            }
            if down && !line.is_empty() {
                line.extend(pointer.and_then(touch));
            }
            stroke(line, DARK.accent);
            if !down && !line.is_empty() {
                let back = space.inverse();
                let local: Vec<Vec3> = line.iter().map(|p| back.transform_point3(*p)).collect();
                match crate::path::drawn(&local) {
                    Some((points, closed)) => {
                        self.drawing = None;
                        if let Some(i) = of {
                            self.alike(|app| app.lead(n, i, points, closed));
                        } else {
                            let path = &mut self.project.shape_mut(n).path;
                            let had = path.points.len();
                            (path.points, path.closed) = (points, closed);
                            self.set_off(n, had);
                        }
                    }
                    None => line.clear(),
                }
            }
            return true;
        }

        let Some((_, path)) = shown else { return false };
        let line: Vec<Vec3> = crate::path::line(&path.points, path.closed).into_iter().map(|p| space.transform_point3(p)).collect();
        stroke(&line, DARK.accent.gamma_multiply(0.7));
        let dots: Vec<Option<Pos2>> = path.points.iter().map(|p| s.at(space.transform_point3(Vec3::from(*p)))).collect();
        let near = |q: Pos2| dots.iter().enumerate().filter_map(|(i, d)| d.map(|d| (i, d.distance(q)))).filter(|d| d.1 < 10.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|d| d.0);
        if !down {
            self.bend.1 = None;
        }
        if let Some(i) = press.and_then(near) {
            self.bend = (i, press);
        } else if clicked && let Some(i) = pointer.and_then(near) {
            self.bend = (i, None);
        }
        let hot = pointer.and_then(near);
        for (i, d) in dots.iter().enumerate() {
            let Some(d) = d else { continue };
            let color = if hot == Some(i) { Color32::WHITE } else if i == 0 { AXES[1] } else { DARK.accent };
            painter.circle(*d, if self.bend.0 == i { 6.5 } else { 4.5 }, color, Stroke::new(1.0, DARK.bg));
        }
        if let (i, Some(last)) = self.bend
            && let Some(q) = pointer
        {
            let path = match of {
                None => Some(&mut self.project.shape_mut(n).path),
                // The first dot of a move is where the object stands then.
                Some(k) => self.project.set_out_on(n, k).filter(|_| i > 0),
            };
            if let Some(p) = path.and_then(|r| r.points.get_mut(i)) {
                let at = space.transform_point3(Vec3::from(*p));
                *p = space.inverse().transform_point3(at + s.plane_move(at, q - last)).to_array();
            }
            self.bend.1 = Some(q);
            return true;
        }
        hot.is_some()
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
    fn pick(&mut self, s: &Screen, pointer: Option<Pos2>, more: bool) {
        let Some(pointer) = pointer else { return };
        let built = self.renderer.placed();
        let all = crate::guest::Unfolded::of(&self.project);
        let mut best: Option<(f32, usize)> = None;
        for g in built.groups.iter().filter(|g| !g.tail && g.object <= all.project.objects.len()) {
            let shape = all.project.shape_of(g.object);
            let radius = (shape.size_x + shape.size_y + shape.size_z) / 6.0;
            for i in &built.list[g.start..g.end] {
                let at = Vec3::new(i.rows[0][3], i.rows[1][3], i.rows[2][3]);
                let scale = Vec3::new(i.rows[0][0], i.rows[1][0], i.rows[2][0]).length();
                let depth = (at - s.cam.eye).dot(s.cam.forward);
                let reach = (radius * scale / s.unit(at)).max(4.0);
                if best.is_none_or(|b| depth - radius * scale < b.0) && s.at(at).is_some_and(|p| p.distance(pointer) < reach) {
                    best = Some((depth - radius * scale, all.host(g.object)));
                }
            }
        }
        if let Some((_, object)) = best {
            self.choose(object, more);
        }
    }

    fn map_handles(&mut self, ui: &Ui, s: &Screen, press: Option<Pos2>, clicked: bool) -> bool {
        let shape = &self.project.shape;
        let half = crate::ifs::half_size(shape);
        // The chosen object stands in for the main form here.
        let place = half * timeline::arrived(&self.project, self.selected).transform.spread;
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

    /// Turn, move and zoom the view. Dragging turns the chosen object instead
    /// while "Object" is picked under the ball.
    fn orbit(&mut self, ui: &Ui, r: &Response, s: &Screen) {
        let shift = ui.input(|i| i.modifiers.shift);
        let d = if r.dragged() { r.drag_delta() } else { Vec2::ZERO };
        let pan = r.dragged_by(PointerButton::Secondary) || r.dragged_by(PointerButton::Middle) || (shift && r.dragged());
        // A touchpad pinch arrives as a zoom, two fingers or a wheel as a scroll.
        let (scroll, pinch) = if r.contains_pointer() { ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta())) } else { (0.0, 1.0) };
        if r.double_clicked() {
            self.frame_all();
        }
        let zoom = (scroll * 0.0022).exp() * pinch;
        if d == Vec2::ZERO && zoom == 1.0 {
            return;
        }
        let mut c = self.current_pose().camera;
        if pan {
            let target = Vec3::new(c.center_x, c.center_y, c.center_z);
            let m = -s.plane_move(target, d);
            c.center_x += m.x;
            c.center_y += m.y;
            c.center_z += m.z;
        } else if d != Vec2::ZERO && self.turning == Turning::Object {
            self.turn_object(d, s);
        } else {
            c.azimuth -= d.x * TURN_SPEED;
            c.elevation += d.y * TURN_SPEED;
        }
        c.distance = (c.distance / zoom).clamp(0.1, 900.0);
        self.set_camera(c);
    }

    /// Give the selected pose this camera, or the temporary one while "Look
    /// around" is on.
    fn set_camera(&mut self, c: Camera) {
        let before = self.current_pose().camera;
        if c == before {
            return;
        }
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

    /// Roll the chosen object like a ball under the pointer.
    fn turn_object(&mut self, d: Vec2, s: &Screen) {
        if self.show != Show::Selection || self.playing {
            self.show_selection();
            return;
        }
        // A hidden main form with nothing growing on it has nothing to turn.
        if self.object == 0 && self.project.hide_main && !self.project.objects.iter().any(|o| o.parent == Some(0)) && !self.project.objects.is_empty() {
            self.object = 1;
        }
        let speed = TURN_SPEED.to_radians();
        let roll = Quat::from_axis_angle(s.cam.up, d.x * speed) * Quat::from_axis_angle(s.cam.right, d.y * speed);
        let t = *self.current_pose().of(self.object);
        let now = [t.turn_x, t.turn_y, t.turn_z];
        let n = self.object;
        // An object on another one is turned in the space of the spot it grows on.
        let spot = match n.checked_sub(1).map(|i| &self.project.objects[i]) {
            Some(o) if o.parent.is_some() => {
                let own = Mat3::from(crate::ifs::rotation(now.into()) * crate::ifs::rotation(o.turn.into()));
                let m = Mat3::from(s.frame.matrix3) * own.transpose();
                Quat::from_mat3(&Mat3::from_cols(m.x_axis.normalize_or(Vec3::X), m.y_axis.normalize_or(Vec3::Y), m.z_axis.normalize_or(Vec3::Z)))
            }
            _ => Quat::IDENTITY,
        };
        let roll = if spot.is_finite() { spot.inverse() * roll * spot } else { roll };
        let next = turned(now, roll);
        // Pieces that move as one are turned as one.
        let shape = self.project.shape_of(n);
        let (structure, seed) = (shape.structure, shape.chance.seed);
        let together = crate::equations::moves(structure);
        for i in 0..=self.project.objects.len() {
            let other = self.project.shape_of(i);
            if i == n || (together && other.structure == structure && other.chance.seed == seed) {
                let t = self.transform_of(i);
                t.turn_x += next[0] - now[0];
                t.turn_y += next[1] - now[1];
                t.turn_z += next[2] - now[2];
            }
        }
    }

    /// The ball in the corner: shows which way is which, turns the scene or the
    /// object when dragged, and looks along an axis when its letter is clicked.
    fn ball(&mut self, ui: &mut Ui, area: Rect, s: &Screen) {
        const R: f32 = 46.0;
        let centre = pos2(area.right() - R - 24.0, area.top() + 54.0 + R);
        let r = ui.interact(Rect::from_center_size(centre, Vec2::splat(R * 2.0)), ui.scope_id().with("ball"), Sense::click_and_drag());
        let object = self.turning == Turning::Object;
        let p = ui.painter();
        let lit = r.hovered() || r.dragged();
        p.circle(centre, R, DARK.panel.gamma_multiply(if lit { 0.92 } else { 0.72 }), Stroke::new(if lit { 2.0 } else { 1.0 }, if lit { DARK.accent } else { DARK.line }));
        let mut ends: Vec<(f32, Pos2, usize, bool)> = Vec::new();
        for i in 0..3 {
            let axis = if object { s.frame.transform_vector3(AXIS[i]).normalize_or(AXIS[i]) } else { AXIS[i] };
            for (sign, front) in [(1.0, true), (-1.0, false)] {
                let a = axis * sign;
                ends.push((-a.dot(s.cam.forward), centre + vec2(a.dot(s.cam.right), -a.dot(s.cam.up)) * (R - 13.0), i, front));
            }
        }
        // The nearest are drawn last.
        ends.sort_by(|a, b| a.0.total_cmp(&b.0));
        let pointer = r.hover_pos();
        for (depth, at, i, front) in &ends {
            let color = AXES[*i].gamma_multiply(0.62 + 0.38 * depth.clamp(-1.0, 1.0));
            if *front {
                p.line_segment([centre, *at], Stroke::new(2.0, color));
                p.circle_filled(*at, 8.0, color);
                p.text(*at, Align2::CENTER_CENTER, ["X", "Y", "Z"][*i], FontId::proportional(10.5), DARK.bg);
            } else {
                p.circle(*at, 5.0, DARK.panel, Stroke::new(1.5, color));
            }
            if !object && !r.dragged() && pointer.is_some_and(|q| q.distance(*at) < 9.0) {
                p.circle_stroke(*at, 10.0, Stroke::new(2.0, Color32::WHITE));
            }
        }
        if r.clicked()
            && !object
            && let Some(q) = r.interact_pointer_pos()
            && let Some((_, _, i, front)) = ends.iter().rev().find(|e| e.1.distance(q) < 9.0)
        {
            let mut c = self.current_pose().camera;
            let around = match i {
                0 => 0.0,
                1 => 90.0,
                _ => c.azimuth,
            } + if *i < 2 && !front { 180.0 } else { 0.0 };
            // The short way round.
            c.azimuth += (around - c.azimuth + 180.0).rem_euclid(360.0) - 180.0;
            c.elevation = if *i < 2 { 0.0 } else if *front { 90.0 } else { -90.0 };
            self.set_camera(c);
        }
        let tip = if object { "Drag to turn the chosen object" } else { "Drag to turn the scene. Click a letter to look from that side." };
        let r = r.on_hover_cursor(CursorIcon::Grab).on_hover_text(tip);
        self.orbit(ui, &r, s);

        let row = Rect::from_center_size(centre + vec2(0.0, R + 18.0), vec2(116.0, 24.0));
        ui.scope_builder(UiBuilder::new().max_rect(row), |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (what, name, help) in [
                    (Turning::Scene, "Scene", "Dragging turns the whole scene, by moving the camera around it"),
                    (Turning::Object, "Object", "Dragging turns the chosen object. With a move selected, it turns during that move."),
                ] {
                    // Filled, as the picture behind may be dark in the light theme.
                    let fill = if self.turning == what { look().selection } else { look().card };
                    if ui.add(Button::new(name).fill(fill).min_size(vec2(57.0, 24.0))).on_hover_text(help).clicked() {
                        self.turning = what;
                    }
                }
            });
        });
        let row = row.translate(vec2(0.0, 28.0));
        ui.scope_builder(UiBuilder::new().max_rect(row), |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (name, factor, help) in [("-", 1.0 / 1.2, "Farther away"), ("+", 1.2, "Closer")] {
                    if ui.add(Button::new(RichText::new(name).size(16.0)).min_size(vec2(57.0, 24.0))).on_hover_text(format!("{help}. You can also pinch or scroll.")).clicked() {
                        let mut c = self.current_pose().camera;
                        c.distance = (c.distance / factor).clamp(0.1, 900.0);
                        self.set_camera(c);
                    }
                }
            });
        });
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
        } else if self.stats.preparing {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(300));
            "Preparing shadows, mirrors and glass. This may take a minute…".to_owned()
        } else if self.stats.too_slow {
            "Shown without shadows, mirrors and glass, as they take this graphics card too long here. Fewer copies or no shadows help. Exports draw them, but slowly.".to_owned()
        } else if self.playing || self.show == Show::Frame {
            String::new()
        } else {
            let what = match self.selected {
                None => "the starting pose".to_owned(),
                Some(i) => format!("the end of move {}", i + 1),
            };
            let turns = match self.turning {
                Turning::Scene => "Drag to turn the scene".to_owned(),
                Turning::Object => format!("Drag to turn {}", self.object_name(self.object)),
            };
            format!("Editing {what}.  {turns}, right-drag to move the view, pinch or scroll to zoom.")
        };
        ui.painter().text(area.left_bottom() + vec2(16.0, -12.0), Align2::LEFT_BOTTOM, hint, FontId::proportional(11.5), look().dim);
    }
}

pub fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rolling_reaches_every_direction_without_jumps() {
        let mut now = [10.0, 80.0, -20.0];
        for step in 0..400 {
            let axis = Vec3::new((step as f32 * 0.31).sin(), (step as f32 * 0.17).cos(), 0.4).normalize();
            let roll = Quat::from_axis_angle(axis, 0.05);
            let next = turned(now, roll);
            let want = Mat3::from_quat(roll) * Mat3::from(crate::ifs::rotation(now.into()));
            assert!(want.abs_diff_eq(Mat3::from(crate::ifs::rotation(next.into())), 1e-3), "step {step}: {now:?} to {next:?}");
            assert!((0..3).all(|i| (next[i] - now[i]).abs() <= 180.0));
            now = next;
        }
    }

    #[test]
    fn the_preview_has_its_own_size() {
        let (room, eye) = (vec2(1900.0, 1000.0), 1920.0);
        let width = |room, out: Vec2, size| (preview_scale(room, out, eye, size) * out.x).round();
        assert_eq!(width(room, vec2(1920.0, 1080.0), 640.0), 640.0);
        // Both eyes side by side: each as large as before.
        assert_eq!(width(room, vec2(3840.0, 1080.0), 640.0), 1280.0);
        // Never larger than the room there is.
        assert_eq!(width(room, vec2(3840.0, 1080.0), 1200.0), 1900.0);
    }
}
