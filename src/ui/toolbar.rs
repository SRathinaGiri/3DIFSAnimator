//! The bar along the top, and the questions asked before a project is put away.

use super::settings::files;
use super::{App, Tab, style::*};
use crate::project::*;
use eframe::egui::*;
use std::path::PathBuf;
use std::time::Duration;

/// What to do once the open project is dealt with.
#[derive(Clone)]
pub enum After {
    New,
    Choose,
    Open(PathBuf),
    Version(PathBuf),
    Last,
    Close,
    Exit,
}

#[derive(Clone, Copy)]
enum Icon {
    New,
    Open,
    Save,
    Close,
    Undo,
    Redo,
    Settings,
    Full,
    Export,
}

impl Icon {
    fn paint(self, p: &Painter, c: Pos2, color: Color32) {
        let s = Stroke::new(1.6, color);
        let line = |points: &[(f32, f32)]| {
            p.add(eframe::egui::Shape::line(points.iter().map(|(x, y)| c + vec2(*x, *y)).collect(), s));
        };
        match self {
            Icon::New => {
                line(&[(1.5, -9.0), (-6.5, -9.0), (-6.5, 9.0), (6.5, 9.0), (6.5, -4.0), (1.5, -9.0), (1.5, -4.0), (6.5, -4.0)]);
                line(&[(-3.0, 3.0), (3.0, 3.0)]);
                line(&[(0.0, 0.0), (0.0, 6.0)]);
            }
            Icon::Open => {
                line(&[(-9.0, 7.0), (-9.0, -7.0), (-3.5, -7.0), (-1.5, -4.5), (6.5, -4.5), (6.5, -1.0)]);
                line(&[(-9.0, 7.0), (-5.5, -1.0), (10.0, -1.0), (6.5, 7.0), (-9.0, 7.0)]);
            }
            Icon::Save => {
                line(&[(-8.0, -8.0), (5.0, -8.0), (8.0, -5.0), (8.0, 8.0), (-8.0, 8.0), (-8.0, -8.0)]);
                line(&[(-4.0, -8.0), (-4.0, -3.0), (3.5, -3.0), (3.5, -8.0)]);
                line(&[(-4.5, 8.0), (-4.5, 1.5), (4.5, 1.5), (4.5, 8.0)]);
            }
            Icon::Close => {
                p.rect_stroke(Rect::from_center_size(c, Vec2::splat(16.0)), 3.0, s, StrokeKind::Middle);
                line(&[(-3.5, -3.5), (3.5, 3.5)]);
                line(&[(3.5, -3.5), (-3.5, 3.5)]);
            }
            Icon::Undo | Icon::Redo => {
                let m = if matches!(self, Icon::Undo) { 1.0 } else { -1.0 };
                let arc: Vec<(f32, f32)> = (0..=16)
                    .map(|i| {
                        let a = std::f32::consts::PI * (i as f32 / 16.0 - 0.5);
                        (m * (2.5 + 5.5 * a.cos()), 1.5 + 5.5 * a.sin())
                    })
                    .collect();
                line(&[(m * 2.5, -4.0), (m * -8.0, -4.0)]);
                line(&arc);
                line(&[(m * 2.5, 7.0), (m * -4.0, 7.0)]);
                line(&[(m * -4.0, -8.0), (m * -8.0, -4.0), (m * -4.0, 0.0)]);
            }
            Icon::Settings => {
                for (y, x) in [(-6.0, 3.5), (0.0, -3.5), (6.0, 1.0)] {
                    line(&[(-9.0, y), (9.0, y)]);
                    p.circle(c + vec2(x, y), 2.8, look().panel, s);
                }
            }
            Icon::Full => {
                for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    line(&[(x * 3.0, y * 7.0), (x * 8.0, y * 7.0), (x * 8.0, y * 2.5)]);
                }
            }
            Icon::Export => {
                line(&[(-8.0, 2.0), (-8.0, 8.0), (8.0, 8.0), (8.0, 2.0)]);
                line(&[(0.0, 4.0), (0.0, -8.0)]);
                line(&[(-4.0, -4.0), (0.0, -8.5), (4.0, -4.0)]);
            }
        }
    }
}

fn tool(ui: &mut Ui, icon: Icon, label: &str, enabled: bool, tip: &str) -> bool {
    let width = ui.painter().layout_no_wrap(label.into(), FontId::proportional(10.5), look().dim).size().x;
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, r) = ui.allocate_exact_size(vec2((width + 12.0).max(46.0), 46.0), sense);
    r.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
    let color = if !enabled { look().dim.gamma_multiply(0.45) } else { look().text };
    if enabled && r.hovered() {
        ui.painter().rect_filled(rect, 7.0, if r.is_pointer_button_down_on() { look().active } else { look().hover });
    }
    icon.paint(ui.painter(), rect.center() - vec2(0.0, 7.0), color);
    ui.painter().text(rect.center_bottom() - vec2(0.0, 3.0), Align2::CENTER_BOTTOM, label, FontId::proportional(10.5), color);
    r.on_hover_text(tip).clicked()
}

fn divider(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(9.0, 46.0), Sense::hover());
    ui.painter().vline(r.center().x, r.shrink(8.0).y_range(), Stroke::new(1.0, look().line));
}

/// The program's icon, small enough to be drawn without flicker.
pub fn app_icon(ctx: &Context) -> Option<TextureHandle> {
    let i = eframe::icon_data::from_png_bytes(include_bytes!("../../assets/window_icon.png")).ok()?;
    let (n, step) = (64usize, i.width as usize / 64);
    let pixels = (0..n * n)
        .map(|k| {
            // Average premultiplied colours, so the edges do not darken.
            let mut sum = [0u32; 4];
            for (dx, dy) in (0..step * step).map(|d| (d % step, d / step)) {
                let at = (((k / n) * step + dy) * i.width as usize + (k % n) * step + dx) * 4;
                let a = i.rgba[at + 3] as u32;
                (0..3).for_each(|c| sum[c] += i.rgba[at + c] as u32 * a / 255);
                sum[3] += a;
            }
            let [r, g, b, a] = sum.map(|v| (v / (step * step) as u32) as u8);
            Color32::from_rgba_premultiplied(r, g, b, a)
        })
        .collect();
    Some(ctx.load_texture("app icon", ColorImage::new([n, n], pixels), TextureOptions::LINEAR))
}

impl App {
    pub(super) fn name(&self) -> String {
        self.path.as_ref().and_then(|p| p.file_name()).map_or("Untitled".into(), |n| n.to_string_lossy().into_owned())
    }

    /// Whether putting the project away would lose something.
    pub(super) fn unsaved(&self) -> bool {
        match &self.saved {
            None => true,
            Some(s) if self.path.is_none() && s.view != self.project.view => {
                // Picture sizes and the like are not worth a question on their own.
                let mut s = s.clone();
                s.view.adopt(&self.project.view);
                s.view.transparent_export = self.project.view.transparent_export;
                s.view.show_floor = self.project.view.show_floor;
                s != self.project
            }
            Some(s) => *s != self.project,
        }
    }

    /// Put the open project away, asking first if it has unsaved changes.
    pub(super) fn leave(&mut self, after: After) {
        // A half-finished answer must not be replaced by a second question.
        if self.asking.is_some() {
            return;
        }
        if self.unsaved() {
            self.asking = Some(after);
        } else {
            self.go(after);
        }
    }

    fn go(&mut self, after: After) {
        self.start = false;
        match after {
            After::New => self.fresh(),
            After::Choose => {
                if let Some(p) = files(&self.settings.projects).add_filter("IFS project", &["ifs", "json"]).pick_file() {
                    self.open(&p);
                }
            }
            After::Open(p) => self.open(&p),
            After::Version(p) => match Project::load(&p) {
                Ok(project) => {
                    self.put(project, None);
                    self.saved = None;
                }
                Err(e) => self.say(e, true),
            },
            After::Last => self.continue_last(),
            After::Close => {
                self.fresh();
                self.tab = Tab::Scenes;
                self.start = true;
            }
            After::Exit => self.leaving = true,
        }
    }

    /// Hold back the window's closing while there is something to ask.
    pub(super) fn guard_exit(&mut self, ctx: &Context) {
        if ctx.input(|i| i.viewport().close_requested()) && !self.leaving {
            if self.unsaved() {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.asking = Some(After::Exit);
            } else {
                self.leaving = true;
            }
        } else if self.leaving {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }

    pub(super) fn ask_window(&mut self, ctx: &Context) {
        let Some(after) = self.asking.clone() else { return };
        let mut answer = None;
        let closed = dialog(ctx, "Save changes?", 380.0, |ui| {
            ui.add_space(4.0);
            ui.label(format!("\"{}\" has changes that are not saved yet.", self.name()));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.add(Button::new("Don't save").min_size(vec2(96.0, 30.0))).clicked() {
                    answer = Some(After::New);
                }
                match buttons(ui, "Save", true) {
                    Some(true) => answer = Some(After::Last),
                    Some(false) => self.asking = None,
                    None => {}
                }
            });
        });
        if closed {
            self.asking = None;
        }
        match answer {
            // "Don't save"
            Some(After::New) => {
                self.asking = None;
                self.go(after);
            }
            // "Save"
            Some(_) if self.save(false) => {
                self.asking = None;
                self.go(after);
            }
            _ => {}
        }
    }

    /// What to do next, after closing a project.
    pub(super) fn start_window(&mut self, ctx: &Context) {
        if !self.start {
            return;
        }
        let mut next = None;
        let mut cancel = false;
        let closed = dialog(ctx, "What next?", 380.0, |ui| {
            let wide = |ui: &mut Ui, text: &str| ui.add(Button::new(text).min_size(vec2(380.0, 32.0))).clicked();
            if wide(ui, "New project") {
                next = Some(After::New);
            }
            if wide(ui, "Open a project...") {
                next = Some(After::Choose);
            }
            if !self.recent.is_empty() {
                heading(ui, "Recent projects");
                for p in self.recent.iter().take(6) {
                    let name = p.file_name().unwrap_or_default().to_string_lossy();
                    if ui.add(Button::new(name).frame(false)).on_hover_text(p.display().to_string()).clicked() {
                        next = Some(After::Open(p.clone()));
                    }
                }
            }
            note(ui, "Or pick one of the scenes on the left.");
            ui.add_space(4.0);
            ui.allocate_ui_with_layout(vec2(380.0, 30.0), Layout::right_to_left(Align::Center), |ui| {
                cancel = ui.add(Button::new("Cancel").min_size(vec2(84.0, 30.0))).clicked();
            });
        });
        if closed || cancel {
            self.start = false;
        }
        if let Some(next) = next {
            self.leave(next);
        }
    }

    fn file_menu(&mut self, ui: &mut Ui) {
        let item = |ui: &mut Ui, text: &str, keys: &str| {
            let hit = ui.add(Button::new(text).shortcut_text(keys)).clicked();
            if hit {
                ui.close();
            }
            hit
        };
        if item(ui, "New", "Ctrl+N") {
            self.leave(After::New);
        }
        if item(ui, "Open...", "Ctrl+O") {
            self.leave(After::Choose);
        }
        let mut chosen = None;
        ui.menu_button("Recent projects", |ui| {
            if self.recent.is_empty() {
                ui.weak("Nothing yet");
            }
            for p in &self.recent {
                let name = p.file_name().unwrap_or_default().to_string_lossy();
                if ui.button(name).on_hover_text(p.display().to_string()).clicked() {
                    chosen = Some(After::Open(p.clone()));
                }
            }
        });
        if ui.add_enabled(self.last.is_some(), Button::new("Continue last work")).on_hover_text("What was open when the program was closed").clicked() {
            chosen = Some(After::Last);
        }
        ui.separator();
        if item(ui, "Save", "Ctrl+S") {
            self.save(false);
        }
        if item(ui, "Save as...", "Ctrl+Shift+S") {
            self.save(true);
        }
        if item(ui, "Export...", "Ctrl+E") {
            self.open_export();
        }
        ui.menu_button("Earlier versions", |ui| {
            let now = std::time::SystemTime::now();
            let versions = Self::versions();
            if versions.is_empty() {
                ui.weak("Nothing yet");
            }
            ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                for p in versions {
                    let age = std::fs::metadata(&p).and_then(|m| m.modified()).ok().and_then(|t| now.duration_since(t).ok());
                    let minutes = age.map_or(0, |a| a.as_secs() / 60);
                    let label = match minutes {
                        0 => "Just now".to_owned(),
                        1..=59 => format!("{minutes} min ago"),
                        60..=1439 => format!("{} h ago", minutes / 60),
                        _ => format!("{} days ago", minutes / 1440),
                    };
                    if ui.button(label).clicked() {
                        chosen = Some(After::Version(p));
                    }
                }
            });
        });
        ui.separator();
        if item(ui, "Settings...", "Ctrl+,") {
            self.open_settings(ui.ctx());
        }
        if item(ui, "Close project", "Ctrl+W") {
            self.leave(After::Close);
        }
        if item(ui, "Exit", "Alt+F4") {
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        }
        if let Some(c) = chosen {
            ui.close();
            self.leave(c);
        }
    }

    pub(super) fn top_bar(&mut self, ui: &mut Ui) {
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if let Some(icon) = &self.icon {
                ui.image((icon.id(), Vec2::splat(34.0))).on_hover_text(concat!("IFS Animator ", env!("CARGO_PKG_VERSION")));
            }
            ui.add_space(4.0);
            ui.menu_button("File", |ui| self.file_menu(ui)).response.on_hover_text("Recent projects, earlier versions and more");
            divider(ui);
            if tool(ui, Icon::New, "New", true, "Start a new project (Ctrl+N)") {
                self.leave(After::New);
            }
            if tool(ui, Icon::Open, "Open", true, "Open a project (Ctrl+O). Those from the Qt version open too.") {
                self.leave(After::Choose);
            }
            if tool(ui, Icon::Save, "Save", true, "Save the project (Ctrl+S)") {
                self.save(false);
            }
            if tool(ui, Icon::Close, "Close", true, "Close the project (Ctrl+W)") {
                self.leave(After::Close);
            }
            divider(ui);
            if tool(ui, Icon::Undo, "Undo", !self.undo.is_empty() || self.project != self.committed, "Ctrl+Z") {
                self.step_history(true);
            }
            if tool(ui, Icon::Redo, "Redo", !self.redo.is_empty(), "Ctrl+Y") {
                self.step_history(false);
            }
            divider(ui);
            if tool(ui, Icon::Settings, "Settings", true, "Folders, picture size, theme and more (Ctrl+,)") {
                self.open_settings(ui.ctx());
            }
            let full = ui.input(|i| i.viewport().fullscreen.unwrap_or(false));
            if tool(ui, Icon::Full, if full { "Window" } else { "Full screen" }, true, "Switch full screen on and off (F11)") {
                ui.ctx().send_viewport_cmd(ViewportCommand::Fullscreen(!full));
            }
            divider(ui);
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (rect, r) = ui.allocate_exact_size(vec2(122.0, 40.0), Sense::click());
                r.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Export"));
                let fill = if r.hovered() { look().accent.gamma_multiply(0.85) } else { look().accent };
                ui.painter().rect_filled(rect, 8.0, fill);
                Icon::Export.paint(ui.painter(), rect.left_center() + vec2(24.0, 0.0), look().on_accent);
                ui.painter().text(rect.left_center() + vec2(44.0, 0.0), Align2::LEFT_CENTER, "Export", FontId::proportional(16.0), look().on_accent);
                if r.on_hover_text("Make a video, GIF, picture or 3D model (Ctrl+E)").clicked() {
                    self.open_export();
                }
                self.job_status(ui);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| self.status(ui));
            });
        });
    }

    /// The project's name, or the latest news.
    fn status(&mut self, ui: &mut Ui) {
        if let Some((text, since, error)) = &self.message {
            let age = since.elapsed().as_secs_f32();
            let life = if *error { 12.0 } else { 6.0 };
            if age < life {
                let color = if *error { look().bad } else { look().good };
                ui.add(Label::new(RichText::new(text).color(color)).truncate()).on_hover_text(text);
                ui.ctx().request_repaint_after(Duration::from_secs_f32(life - age));
                return;
            }
            self.message = None;
        }
        let mark = if self.unsaved() { "  (not saved)" } else { "" };
        ui.add(Label::new(RichText::new(format!("{}{mark}", self.name())).color(look().dim)).truncate());
    }
}
