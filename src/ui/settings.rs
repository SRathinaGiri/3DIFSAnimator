//! Choices that outlive a project, and the window to change them.

use super::{App, THEMES, data_dir, export_dialog, filetype, style::*};
use crate::export::Format;
use crate::graphics;
use crate::presets::EXPORT_PRESETS;
use crate::project::*;
use eframe::egui::*;
use std::path::{Path, PathBuf};

/// How small and large the preview can be made.
pub const PREVIEW: std::ops::RangeInclusive<f32> = 240.0..=2400.0;

/// What new projects and exports start with, and how the program behaves.
#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Settings {
    pub view: View,
    pub grid: bool,
    /// Longer side of the preview on screen, in points and for one eye.
    pub preview: f32,
    /// Name of the export format.
    pub export: String,
    pub fps: f32,
    /// Choices made while working become the new defaults.
    pub follow: bool,
    /// Start with the last project instead of a new one.
    pub start_last: bool,
    pub full_screen: bool,
    /// Where the file windows open. Empty leaves it to the system.
    pub projects: String,
    pub exports: String,
    /// The file the last project was saved to, as versions up to 1.5 kept it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last: Option<PathBuf>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            view: View::default(),
            grid: true,
            preview: 640.0,
            export: String::new(),
            fps: 24.0,
            follow: true,
            start_last: false,
            full_screen: false,
            projects: String::new(),
            exports: String::new(),
            last: None,
        }
    }
}
impl Settings {
    pub fn path() -> PathBuf {
        data_dir().join("settings.json")
    }

    pub fn load() -> Option<Self> {
        Self::load_from(&data_dir())
    }

    pub fn load_from(dir: &Path) -> Option<Self> {
        serde_json::from_str(&std::fs::read_to_string(dir.join("settings.json")).ok()?).ok()
    }

    pub fn save(&self) {
        let _ = std::fs::create_dir_all(data_dir());
        let _ = crate::store::write(&Self::path(), serde_json::to_string_pretty(self).unwrap_or_default().as_bytes());
    }
}

/// A file window that opens in the chosen folder, if there is one.
pub fn files(folder: &str) -> rfd::FileDialog {
    let dialog = rfd::FileDialog::new();
    if Path::new(folder).is_dir() { dialog.set_directory(folder) } else { dialog }
}

/// The settings window's own copy, so that Cancel can forget it.
pub struct Draft {
    settings: Settings,
    theme: ThemePreference,
    /// Change the open project as well.
    here: bool,
    opens: filetype::State,
    /// None leaves it to the program.
    graphics: Option<graphics::System>,
}

/// Picture size: a list of common ones and two numbers.
pub fn size_row(ui: &mut Ui, v: &mut View) {
    let is = |v: &View, p: &(&str, ViewMode, u32, u32)| (v.mode, v.render_width as u32, v.render_height as u32) == (p.1, p.2, p.3);
    let now = EXPORT_PRESETS.iter().find(|p| is(v, p)).map_or("Custom", |p| p.0);
    ui.horizontal(|ui| {
        ComboBox::from_id_salt("preset").width(170.0).selected_text(now).show_ui(ui, |ui| {
            for (name, mode, w, h) in EXPORT_PRESETS {
                if ui.selectable_label(*name == now, *name).clicked() {
                    v.export_preset = (*name).into();
                    (v.mode, v.render_width, v.render_height) = (*mode, *w as f32, *h as f32);
                }
            }
        });
        let a = ui.add(DragValue::new(&mut v.render_width).range(16.0..=8192.0).max_decimals(0).speed(4.0));
        ui.label("x");
        let b = ui.add(DragValue::new(&mut v.render_height).range(16.0..=8192.0).max_decimals(0).speed(4.0));
        if a.changed() || b.changed() {
            v.export_preset = "Custom".into();
        }
        if v.mode.is_stereo() {
            ui.label(RichText::new("per eye").color(look().dim));
        }
    });
}

fn label(ui: &mut Ui, text: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(82.0, 20.0), Sense::hover());
    ui.painter().text(rect.left_center(), Align2::LEFT_CENTER, text, FontId::proportional(12.5), look().dim);
}

fn folder(ui: &mut Ui, name: &str, value: &mut String) {
    ui.horizontal(|ui| {
        label(ui, name);
        if ui.button("Choose...").clicked()
            && let Some(p) = files(value).pick_folder()
        {
            *value = p.to_string_lossy().into_owned();
        }
        if value.is_empty() {
            ui.label(RichText::new("The folder used last").color(look().dim));
        } else {
            if ui.button("Clear").clicked() {
                value.clear();
            }
            ui.add(Label::new(value.as_str()).truncate()).on_hover_text(value.as_str());
        }
    });
}

impl App {
    pub(super) fn open_settings(&mut self, ctx: &Context) {
        if self.draft.is_none() {
            self.draft = Some(Draft {
                settings: self.settings.clone(),
                theme: ctx.options(|o| o.theme_preference),
                here: true,
                opens: filetype::state(),
                graphics: graphics::choice(),
            });
        }
    }

    pub(super) fn settings_window(&mut self, ctx: &Context) {
        let Some(mut d) = self.draft.take() else { return };
        let mut answer = None;
        let mut trouble = None;
        let closed = dialog(ctx, "Settings", 470.0, |ui| {
            ScrollArea::vertical().max_height(ui.ctx().content_rect().height() - 190.0).show(ui, |ui| {
                ui.set_width(462.0);
                let s = &mut d.settings;
                heading(ui, "Folders");
                folder(ui, "Projects", &mut s.projects);
                folder(ui, "Exports", &mut s.exports);

                heading(ui, "Pictures and videos");
                ui.horizontal(|ui| {
                    label(ui, "Format");
                    let names = export_dialog::names();
                    let now = if names.contains(&s.export.as_str()) { s.export.clone() } else { Format::H264.label().into() };
                    ComboBox::from_id_salt("format").width(170.0).selected_text(now).show_ui(ui, |ui| {
                        for n in names {
                            ui.selectable_value(&mut s.export, n.to_owned(), n);
                        }
                    });
                });
                ui.horizontal(|ui| {
                    label(ui, "3D layout");
                    ComboBox::from_id_salt("layout").width(170.0).selected_text(s.view.mode.label()).show_ui(ui, |ui| {
                        for m in ViewMode::ALL {
                            if ui.selectable_value(&mut s.view.mode, *m, m.label()).changed() {
                                s.view.export_preset = "Custom".into();
                            }
                        }
                    });
                });
                ui.horizontal(|ui| {
                    label(ui, "Size");
                    size_row(ui, &mut s.view);
                });
                slider_with(ui, "Speed", &mut s.fps, 24.0, "Pictures per second in new projects", |v| Slider::new(v, 1.0..=120.0).integer().suffix(" fps"));
                slider(ui, "Mesh detail", &mut s.view.render_quality, 5.0..=300.0, 100.0, "%", "Roundness of curved shapes in exports");
                ui.checkbox(&mut s.view.supersample, "Extra smooth edges").on_hover_text("Draw at double size, then reduce");
                if s.view.mode.is_stereo() {
                    slider(ui, "Eye distance", &mut s.view.eye_separation, 0.0..=3.0, 0.5, "", "Larger values give more depth, and more strain");
                }

                heading(ui, "While working");
                slider(ui, "Detail", &mut s.view.preview_quality, 5.0..=300.0, 100.0, "%", "Roundness of curved shapes in the 3D view. Lower is faster.");
                slider_with(ui, "Preview size", &mut s.preview, 640.0, "The longer side of the picture in the middle of the window. With both eyes side by side it is twice as wide.", |v| Slider::new(v, PREVIEW).integer().step_by(10.0));
                ui.checkbox(&mut s.grid, "Show the grid in new projects");
                ui.checkbox(&mut s.follow, "Remember what I choose while working")
                    .on_hover_text("The 3D layout, picture size, quality and format chosen last become the settings above. Turn this off to keep them fixed.");
                ui.checkbox(&mut d.here, "Use changed picture settings in the open project too");

                heading(ui, "The program");
                ui.horizontal(|ui| {
                    label(ui, "Starts with");
                    ui.radio_value(&mut s.start_last, false, "A new project");
                    ui.radio_value(&mut s.start_last, true, "The last project");
                });
                ui.horizontal(|ui| {
                    label(ui, "Theme");
                    for (theme, name) in THEMES {
                        ui.radio_value(&mut d.theme, theme, name);
                    }
                });
                ui.horizontal(|ui| {
                    label(ui, "Graphics");
                    let name = |g: Option<graphics::System>| g.map_or("Automatic", |g| g.label());
                    ComboBox::from_id_salt("graphics").width(170.0).selected_text(name(d.graphics)).show_ui(ui, |ui| {
                        for g in std::iter::once(None).chain(graphics::ALL.iter().copied().map(Some)) {
                            ui.selectable_value(&mut d.graphics, g, name(g));
                        }
                    })
                    .response
                    .on_hover_text("Try another one if the program crashes or draws wrong pictures");
                    if let Some(now) = graphics::current() {
                        ui.label(RichText::new(format!("now {}; changes need a restart", now.label())).color(look().dim));
                    }
                });
                ui.checkbox(&mut s.full_screen, "Start in full screen").on_hover_text("F11 switches it on and off");

                if cfg!(windows) {
                    heading(ui, "Project files");
                    let (text, button) = match d.opens {
                        filetype::State::Ours => ("Double-clicking an .ifs file opens this program.", "Stop that"),
                        filetype::State::OtherCopy => ("Double-clicking an .ifs file opens another copy of this program.", "Use this copy"),
                        filetype::State::No => ("Double-click an .ifs file to open it here:", "Open .ifs files with this program"),
                    };
                    ui.horizontal(|ui| {
                        ui.label(text);
                        if ui.button(button).on_hover_text("Changes Windows right away, for your account only").clicked() {
                            let r = if d.opens == filetype::State::Ours { filetype::unregister() } else { filetype::register() };
                            trouble = r.err();
                            d.opens = filetype::state();
                        }
                    });
                }
                note(ui, &format!("Automatic copies of your work are kept in {}", data_dir().display()));
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Back to standard").on_hover_text("Everything above except the folders. Nothing changes until you press Save.").clicked() {
                    let old = std::mem::take(&mut d.settings);
                    d.settings = Settings { projects: old.projects, exports: old.exports, last: old.last, ..Settings::default() };
                    d.theme = ThemePreference::Dark;
                    d.graphics = None;
                }
                answer = buttons(ui, "Save", true);
            });
        });
        if let Some(e) = trouble {
            self.say(format!("Windows did not accept the change: {e}"), true);
        }
        match answer {
            Some(true) => self.apply_settings(ctx, d),
            Some(false) => {}
            None if closed => {}
            None => self.draft = Some(d),
        }
    }

    fn apply_settings(&mut self, ctx: &Context, d: Draft) {
        let changed = d.settings.view != self.settings.view;
        // A new project nobody has touched should look like the new settings.
        let untouched = self.path.is_none() && !self.unsaved();
        // Saving a file meanwhile may have moved the last project.
        self.settings = Settings { last: self.settings.last.take(), ..d.settings };
        self.settings.view = self.settings.view.habits();
        if changed && (d.here || untouched) {
            self.project.view.adopt(&self.settings.view);
        }
        if untouched {
            self.project.view.show_floor = self.settings.grid;
            self.project.animation.fps = self.settings.fps;
            self.project.sanitize();
            self.saved = Some(self.project.clone());
        }
        self.habits = self.project.view.habits();
        self.export = export_dialog::State::new(&self.settings.export);
        self.settings.save();
        graphics::choose(d.graphics);
        if let Some((theme, name)) = THEMES.into_iter().find(|t| t.0 == d.theme)
            && theme != ctx.options(|o| o.theme_preference)
        {
            self.set_theme(ctx, theme, name);
        }
        if self.message.as_ref().is_none_or(|m| !m.2) {
            self.say("Settings saved", false);
        }
    }
}
