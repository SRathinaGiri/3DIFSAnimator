//! The export window and its background job.

use super::{App, style::*};
use crate::export::{self, Format, Job};
use crate::presets::EXPORT_PRESETS;
use crate::render::output_size;
use crate::{mesh_export, timeline};
use eframe::egui::*;
use std::sync::atomic::Ordering::Relaxed;

#[derive(Clone, Copy, PartialEq)]
enum Target {
    Picture,
    Model,
    Animation(Format),
}

pub struct State {
    pub open: bool,
    target: Target,
    /// The target picked by hand, even if ffmpeg is missing just now.
    chosen: Target,
    /// Frame range, or everything.
    range: Option<(u32, u32)>,
    ffmpeg: Option<bool>,
}

impl Target {
    fn name(self) -> &'static str {
        match self {
            Target::Picture => "Picture",
            Target::Model => "3D model",
            Target::Animation(f) => f.label(),
        }
    }
}

impl State {
    /// `choice` is the name of the format used last.
    pub fn new(choice: &str) -> Self {
        let all = Format::ALL.map(Target::Animation).into_iter().chain([Target::Picture, Target::Model]);
        let target = all.into_iter().find(|t| t.name() == choice).unwrap_or(Target::Animation(Format::H264));
        Self { open: false, target, chosen: target, range: None, ffmpeg: None }
    }

    pub fn choice(&self) -> &'static str {
        self.chosen.name()
    }
}

impl App {
    /// Progress in the top bar while a job runs.
    pub(super) fn job_status(&mut self, ui: &mut Ui) {
        let Some(job) = &self.job else { return };
        let finished = job.result.lock().unwrap().take();
        if let Some(result) = finished {
            self.job = None;
            match result {
                Ok(m) => self.say(m, false),
                Err(e) if e == "cancelled" => self.say("Export cancelled", false),
                Err(e) => self.say(format!("Export failed: {e}"), true),
            }
            return;
        }
        let (done, total) = (job.done.load(Relaxed), job.total.load(Relaxed).max(1));
        if ui.button("Cancel").clicked() {
            job.cancel.store(true, Relaxed);
        }
        ui.add(ProgressBar::new(done as f32 / total as f32).desired_width(170.0).text(format!("Exporting {done} / {total}")));
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
    }

    pub(super) fn export_window(&mut self, ctx: &Context) {
        if !self.export.open {
            self.export.ffmpeg = None;
            return;
        }
        let ffmpeg = *self.export.ffmpeg.get_or_insert_with(|| export::ffmpeg().is_some());
        let last = timeline::total_frames(&self.project) - 1;
        let mut open = true;
        let mut go = false;
        Window::new("Export").open(&mut open).collapsible(false).resizable(false).default_width(430.0).anchor(Align2::CENTER_CENTER, vec2(0.0, -20.0)).show(ctx, |ui| {
            ui.set_width(430.0);
            let targets: Vec<(Target, &str, &str)> = [(Target::Picture, "Picture", "PNG of this frame"), (Target::Model, "3D model", "STL, OBJ or PLY")]
                .into_iter()
                .chain(Format::ALL.map(|f| {
                    let about = match f {
                        Format::H264 => "Plays everywhere",
                        Format::H265 => "Smaller file",
                        Format::Webm => "For the web",
                        Format::ProRes => "For editing",
                        Format::Gif => "Loops anywhere",
                        Format::Sequence => "One file per frame",
                    };
                    (Target::Animation(f), f.label(), about)
                }))
                .collect();
            for row in targets.chunks(4) {
                ui.columns(4, |cols| {
                    for (ui, (target, name, about)) in cols.iter_mut().zip(row) {
                        let missing = matches!(target, Target::Animation(f) if f.needs_ffmpeg()) && !ffmpeg;
                        let text = format!("{}\n{about}", name.replace(" (", "\n("));
                        let b = Button::selectable(self.export.target == *target, RichText::new(text).size(11.5)).min_size(vec2(102.0, 54.0)).wrap();
                        if ui.add_enabled(!missing, b).on_disabled_hover_text("Needs ffmpeg").clicked() {
                            self.export.target = *target;
                            self.export.chosen = *target;
                        }
                    }
                });
            }
            if !ffmpeg {
                note(ui, "Video needs ffmpeg, which was not found. Install it or put ffmpeg.exe next to this program. The other formats work without it.");
                if matches!(self.export.target, Target::Animation(f) if f.needs_ffmpeg()) {
                    self.export.target = Target::Animation(Format::Gif);
                }
            }

            let target = self.export.target;
            let v = &mut self.project.view;
            if target != Target::Model {
                heading(ui, "Size");
                ui.horizontal(|ui| {
                    ComboBox::from_id_salt("preset").width(170.0).selected_text(&v.export_preset).show_ui(ui, |ui| {
                        for (name, mode, w, h) in EXPORT_PRESETS {
                            if ui.selectable_label(v.export_preset == *name, *name).clicked() {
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
                let (w, h) = output_size(v, v.render_width as u32, v.render_height as u32);
                note(ui, &format!("{}: {w} x {h} pixels", v.mode.label()));
                ui.checkbox(&mut v.supersample, "Extra smooth edges").on_hover_text("Draw at double size, then reduce");
                let alpha = target == Target::Picture || matches!(target, Target::Animation(f) if f.supports_alpha());
                if alpha {
                    ui.checkbox(&mut v.transparent_export, "Transparent background");
                }
            }
            slider(ui, "Mesh detail", &mut v.render_quality, 5.0..=300.0, 100.0, "%", "Roundness of curved shapes in the export");

            if let Target::Animation(f) = target {
                heading(ui, "Frames");
                let mut all = self.export.range.is_none();
                ui.horizontal(|ui| {
                    if ui.checkbox(&mut all, "Whole animation").changed() {
                        self.export.range = if all { None } else { Some((0, last)) };
                    }
                    if let Some((a, b)) = &mut self.export.range {
                        *b = (*b).min(last);
                        *a = (*a).min(*b);
                        // Shown counting from 1, like the timeline.
                        let (mut from, mut to) = (*a + 1, *b + 1);
                        ui.add(DragValue::new(&mut from).range(1..=to));
                        ui.label("to");
                        ui.add(DragValue::new(&mut to).range(from..=last + 1));
                        (*a, *b) = (from - 1, to - 1);
                    }
                });
                if f == Format::Sequence {
                    ui.horizontal(|ui| {
                        ui.label("File names");
                        ui.text_edit_singleline(&mut v.sequence_pattern);
                    });
                }
                if f.needs_ffmpeg() {
                    ui.horizontal(|ui| {
                        if ui.button("Add music...").clicked()
                            && let Some(p) = rfd::FileDialog::new().add_filter("Audio", &["mp3", "wav", "m4a", "aac", "flac", "ogg", "opus"]).pick_file()
                        {
                            v.audio_file = p.to_string_lossy().into_owned();
                        }
                        if !v.audio_file.is_empty() {
                            let name = std::path::Path::new(&v.audio_file).file_name().unwrap_or_default().to_string_lossy().into_owned();
                            ui.add(Label::new(name).truncate());
                            if ui.button("Remove").clicked() {
                                v.audio_file.clear();
                            }
                        }
                    });
                }
            }
            ui.add_space(8.0);
            let busy = self.job.is_some();
            let b = Button::new(RichText::new("Choose where to save...").strong().color(look().on_accent)).fill(look().accent).min_size(vec2(430.0, 32.0));
            go = ui.add_enabled(!busy, b).on_disabled_hover_text("Another export is still running").clicked();
        });
        self.export.open = open;
        if go {
            self.start_export();
        }
    }

    fn start_export(&mut self) {
        let stem = self.path.as_ref().and_then(|p| p.file_stem()).map_or("animation".to_owned(), |s| s.to_string_lossy().into_owned());
        let dialog = rfd::FileDialog::new();
        self.project.sanitize();
        let format = match self.export.target {
            Target::Animation(f) => f,
            Target::Picture | Target::Model => {
                let picture = self.export.target == Target::Picture;
                let dialog = if picture {
                    dialog.add_filter("PNG", &["png"]).set_file_name(format!("{stem}.png"))
                } else {
                    dialog.add_filter("STL (3D printing)", &["stl"]).add_filter("OBJ (with colours)", &["obj"]).add_filter("PLY (with colours)", &["ply"]).set_file_name(format!("{stem}.stl"))
                };
                if let Some(path) = dialog.save_file() {
                    let result = self.export_still(&path, picture);
                    self.export.open = false;
                    match result {
                        Ok(m) => self.say(m, false),
                        Err(e) => self.say(format!("Export failed: {e}"), true),
                    }
                }
                return;
            }
        };
        let path = if format == Format::Sequence {
            dialog.pick_folder()
        } else {
            dialog.add_filter(format.label(), &[format.extension()]).set_file_name(format!("{stem}.{}", format.extension())).save_file()
        };
        let Some(path) = path else { return };
        self.keep_version();
        let (start, end) = self.export.range.unwrap_or((0, timeline::total_frames(&self.project) - 1));
        let job = Job { project: self.project.clone(), format, path, start, end };
        self.job = Some(export::start(self.renderer.gpu.clone(), job));
        self.export.open = false;
    }

    /// Stills are quick enough to do right away, with a renderer of their own.
    fn export_still(&mut self, path: &std::path::Path, picture: bool) -> Result<String, String> {
        let mut renderer = crate::render::Renderer::new(self.renderer.gpu.clone());
        let mut options = export::options(&self.project);
        if !picture {
            (options.width, options.height) = (16, 16);
        }
        let stats = renderer.render(&self.project, &self.current_pose(), &options)?;
        if let Some(e) = stats.mesh_error {
            return Err(e);
        }
        if picture {
            export::write_png(path, &renderer.read()?)?;
            Ok(format!("Saved {}", path.display()))
        } else {
            let n = mesh_export::save(path, &renderer.parts())?;
            Ok(format!("Saved {} triangles to {}", super::viewport::thousands(n), path.display()))
        }
    }
}
