//! The export window and its background job.

use super::settings::{files, size_row};
use super::{App, style::*};
use crate::export::{self, Format, Job};
use crate::project::{Project, View};
use crate::render::output_size;
use crate::{kept, mesh_export, timeline};
use eframe::egui::*;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};

/// How long what was found on the disk is shown before looking again.
const AGAIN: Duration = Duration::from_millis(500);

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
    /// How everything was when the window opened, for Cancel.
    before: Option<(View, Target, Target, Option<(u32, u32)>)>,
    /// What an earlier export left, and when that was looked up. Doing so reads
    /// the disk, which is too much for every picture of the window.
    left: Option<(Instant, Left)>,
}

#[derive(Clone)]
struct Left {
    folder: PathBuf,
    all: usize,
    bytes: u64,
    ready: usize,
}

/// Every kind of export, by name.
pub fn names() -> Vec<&'static str> {
    Format::ALL.map(Target::Animation).into_iter().chain([Target::Picture, Target::Model]).map(Target::name).collect()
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
        Self { open: false, target, chosen: target, range: None, ffmpeg: None, before: None, left: None }
    }

    pub fn choice(&self) -> &'static str {
        self.chosen.name()
    }

    fn left(&mut self, p: &Project, path: &Path, f: Format, (start, end): (u32, u32)) -> Left {
        if let Some((_, left)) = self.left.as_ref().filter(|l| l.0.elapsed() < AGAIN) {
            return left.clone();
        }
        let folder = kept::folder(path);
        let (all, bytes) = kept::all(&folder);
        let ready = if all > 0 { kept::ready(&folder, &kept::key(p, &export::options_for(p, f)), start, end) } else { 0 };
        let left = Left { folder, all, bytes, ready };
        self.left = Some((Instant::now(), left.clone()));
        left
    }
}

impl App {
    /// Progress in the top bar while a job runs.
    pub(super) fn job_status(&mut self, ui: &mut Ui) {
        let Some(job) = &self.job else { return };
        let finished = job.result.lock().unwrap().take();
        if let Some(result) = finished {
            let job = job.clone();
            self.job = None;
            match result {
                Ok(m) => self.say(m, false),
                Err(e) => {
                    let n = job.kept.load(Relaxed);
                    let stays = if n > 0 { format!(". {n} finished frames are kept: the same export goes on from there") } else { String::new() };
                    if e == "cancelled" { self.say(format!("Export cancelled{stays}"), false) } else { self.say(format!("Export failed: {e}{stays}"), true) }
                }
            }
            return;
        }
        let (done, total) = (job.done.load(Relaxed), job.total.load(Relaxed).max(1));
        let finishing = job.finishing();
        if ui.add_enabled(!finishing, Button::new("Cancel")).on_disabled_hover_text("The files are being put in place").clicked() {
            job.cancel();
        }
        let text = if finishing { "Finishing".to_owned() } else { format!("Exporting {done} / {total}") };
        if let Some(w) = job.warning() {
            ui.label(RichText::new("⚠").color(look().accent)).on_hover_text(w);
        }
        ui.add(ProgressBar::new(done as f32 / total as f32).desired_width(170.0).text(text));
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
    }

    pub(super) fn open_export(&mut self) {
        if !self.export.open {
            let e = &mut self.export;
            e.before = Some((self.project.view.clone(), e.target, e.chosen, e.range));
            e.open = true;
        }
    }

    fn cancel_export(&mut self) {
        self.export.open = false;
        if let Some((view, target, chosen, range)) = self.export.before.take() {
            let v = &mut self.project.view;
            v.adopt(&view);
            (v.transparent_export, v.audio_file) = (view.transparent_export, view.audio_file);
            (self.export.target, self.export.chosen, self.export.range) = (target, chosen, range);
        }
    }

    pub(super) fn export_window(&mut self, ctx: &Context) {
        if !self.export.open {
            self.export.ffmpeg = None;
            self.export.left = None;
            return;
        }
        let ffmpeg = *self.export.ffmpeg.get_or_insert_with(|| export::ffmpeg().is_some());
        let last = timeline::total_frames(&self.project) - 1;
        let mut answer = None;
        let closed = dialog(ctx, "Export", 430.0, |ui| {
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
                size_row(ui, v);
                let (w, h) = output_size(v, v.render_width as u32, v.render_height as u32);
                note(ui, &format!("{}: {w} x {h} pixels", v.mode.label()));
                ui.checkbox(&mut v.supersample, "Extra smooth edges").on_hover_text("Draw at double size, then reduce");
                let alpha = target == Target::Picture || matches!(target, Target::Animation(f) if f.supports_alpha());
                if alpha {
                    ui.checkbox(&mut v.transparent_export, "Transparent background");
                }
            }
            if target != Target::Model && v.blur.is_on() {
                note(ui, &format!("Camera blur is on: each frame is blended from {} pictures, so this takes longer. Change it in the View tab.", v.blur.samples));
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
                            && let Some(p) = rfd::FileDialog::new().add_filter("Music", &super::music::FILES).pick_file()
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
            let busy = self.job.is_some();
            if let (Target::Animation(f), Some(path), false) = (target, &self.path, busy) {
                let (start, end) = self.export.range.unwrap_or((0, last));
                let Left { folder, all, bytes, ready } = self.export.left(&self.project, path, f, (start, end));
                ui.ctx().request_repaint_after(AGAIN);
                if all > 0 {
                    heading(ui, "From an export that was stopped");
                    let size = format!("{all} finished frames take {} MB", bytes.div_ceil(1 << 20));
                    note(ui, &if ready > 0 { format!("{ready} of {} frames are ready and will be used. {size}.", end - start + 1) } else { format!("{size}. They do not fit, as the scene, size or quality is another one now.") });
                    if ui.button("Delete these frames").on_hover_text("An export then starts from the beginning").clicked()
                        && rfd::MessageDialog::new()
                            .set_level(rfd::MessageLevel::Warning)
                            .set_title("Delete these frames?")
                            .set_description(format!("This deletes {all} finished frames ({} MB) from\n{}\n\nOther files in that folder stay.", bytes.div_ceil(1 << 20), folder.display()))
                            .set_buttons(rfd::MessageButtons::YesNo)
                            .show()
                            == rfd::MessageDialogResult::Yes
                    {
                        kept::forget(&folder);
                        self.export.left = None;
                    }
                }
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| answer = buttons(ui, "Save...", !busy));
        });
        match answer {
            Some(true) => self.start_export(),
            Some(false) => self.cancel_export(),
            None if closed => self.cancel_export(),
            None => {}
        }
    }

    fn start_export(&mut self) {
        let stem = self.path.as_ref().and_then(|p| p.file_stem()).map_or("animation".to_owned(), |s| s.to_string_lossy().into_owned());
        let dialog = files(&self.settings.exports);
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
        self.keep(&self.project);
        let (start, end) = self.export.range.unwrap_or((0, timeline::total_frames(&self.project) - 1));
        let mut job = Job { project: self.project.clone(), format, path, start, end, replace: export::Replace::Any, keep: None };
        // A scene never saved has no folder of its own yet.
        job.keep = Some(kept::folder(self.path.as_ref().unwrap_or(&job.path)).into());
        let there = match export::in_the_way(&job) {
            Ok(there) => there,
            Err(e) => return self.say(format!("Export failed: {e}"), true),
        };
        // For a single file, choosing its name has asked already.
        if format == Format::Sequence
            && !there.is_empty()
            && rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Warning)
                .set_title("Replace pictures?")
                .set_description(format!("This folder already holds {} of these pictures. Replace them?", there.len()))
                .set_buttons(rfd::MessageButtons::YesNo)
                .show()
                != rfd::MessageDialogResult::Yes
        {
            return;
        }
        job.replace = export::Replace::These(there);
        self.free_picture();
        let p = &job.project;
        self.job_bytes = self.renderer.picture_bytes(&export::options(p), p.view.blur.is_on(), p.view.mode.is_stereo());
        self.job = Some(export::start(self.renderer.gpu.clone(), job));
        self.export.open = false;
    }

    /// Leave the memory of the graphics card to an export. What was drawn last
    /// stays on screen.
    fn free_picture(&mut self) {
        self.renderer.let_go();
        self.fits = None;
    }

    /// Stills are quick enough to do right away, with a renderer of their own.
    fn export_still(&mut self, path: &std::path::Path, picture: bool) -> Result<String, String> {
        self.free_picture();
        let mut renderer = crate::render::Renderer::new(self.renderer.gpu.clone());
        let mut options = export::options(&self.project);
        if !picture {
            (options.width, options.height) = (16, 16);
        }
        let pose = self.current_pose();
        let mut coarser = false;
        if picture {
            (options, coarser) = export::within_memory(&mut renderer, &self.project, &pose, options)?;
        }
        let stats = if picture { renderer.render_blurred(&self.project, &pose, &options, usize::MAX)? } else { renderer.render(&self.project, &pose, &options)? };
        if let Some(e) = stats.mesh_error {
            return Err(e);
        }
        if picture {
            export::write_png(path, &renderer.read()?)?;
            let remark = if coarser { format!(". {}", export::COARSER) } else { String::new() };
            Ok(format!("Saved {}{remark}", path.display()))
        } else {
            let n = mesh_export::save(path, &renderer.parts())?;
            Ok(format!("Saved {} triangles to {}", super::viewport::thousands(n), path.display()))
        }
    }
}
