//! The editor.

mod export_dialog;
mod random;
mod motion;
mod objects;
mod panels;
#[cfg(debug_assertions)]
mod script;
mod style;
mod thumbs;
mod viewport;

use crate::export::Progress;
use crate::presets;
use crate::project::*;
use crate::render::{Gpu, Options, Renderer, Stats};
use crate::timeline::{self, Pose};
use eframe::{egui, egui_wgpu, wgpu};
use egui::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use style::*;

const HISTORY_LIMIT: usize = 200;
const VERSIONS_KEPT: usize = 50;
const THEMES: [(ThemePreference, &str); 3] =
    [(ThemePreference::Dark, "Dark"), (ThemePreference::Light, "Light"), (ThemePreference::System, "Same as the system")];

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Scenes,
    Random,
    Objects,
    Shape,
    Pattern,
    Fractal,
    Symmetry,
    Warp,
    Material,
    Colour,
    Light,
    View,
}

impl Tab {
    /// Tabs that change one object rather than the whole scene.
    fn edits_object(self) -> bool {
        matches!(self, Tab::Shape | Tab::Pattern | Tab::Fractal | Tab::Symmetry | Tab::Warp)
    }

    const ALL: [Tab; 12] = [Tab::Scenes, Tab::Random, Tab::Objects, Tab::Shape, Tab::Pattern, Tab::Fractal, Tab::Symmetry, Tab::Warp, Tab::Material, Tab::Colour, Tab::Light, Tab::View];

    fn label(self) -> &'static str {
        ["Scenes", "Random", "Objects", "Shape", "Pattern", "Fractal", "Symmetry", "Warp", "Material", "Colour", "Light", "View"][self as usize]
    }

    fn help(self) -> &'static str {
        [
            "Finished animations to play with",
            "New flowers, kaleidoscopes and planets, never seen before",
            "Grow forms on forms, level after level",
            "The form that gets repeated",
            "How each copy follows from the last",
            "Branch the shape into itself",
            "Repeat or reflect the whole thing",
            "Curved transformations that bend space",
            "What it is made of",
            "Colours across the copies",
            "Four movable lights",
            "Flat or stereo 3D, and the backdrop",
        ][self as usize]
    }

    fn icon(self, p: &Painter, c: Pos2, color: Color32) {
        let s = Stroke::new(1.6, color);
        let ring = |n: usize, r: f32, a0: f32| -> Vec<Pos2> {
            (0..n).map(|i| c + Vec2::angled(a0 + std::f32::consts::TAU * i as f32 / n as f32) * r).collect()
        };
        let up = -std::f32::consts::FRAC_PI_2;
        match self {
            Tab::Scenes => {
                for (x, y) in [(-5.0, -5.0), (5.0, -5.0), (-5.0, 5.0), (5.0, 5.0)] {
                    p.rect_stroke(Rect::from_center_size(c + vec2(x, y), Vec2::splat(7.5)), 1.5, s, StrokeKind::Middle);
                }
            }
            Tab::Random => {
                for q in ring(5, 6.2, up) {
                    p.circle_stroke(q, 4.0, s);
                }
                p.circle_filled(c, 2.6, color);
            }
            Tab::Objects => {
                p.circle_stroke(c, 5.0, s);
                for q in ring(4, 9.5, up) {
                    p.circle_filled(q, 2.6, color);
                }
            }
            Tab::Shape => {
                let hex = ring(6, 10.0, up);
                for i in [1, 3, 5] {
                    p.line_segment([c, hex[i]], s);
                }
                p.add(egui::Shape::closed_line(hex, s));
            }
            Tab::Pattern => {
                let spiral = (0..50).map(|i| c + Vec2::angled(i as f32 * 0.28) * (i as f32 * 0.21)).collect();
                p.add(egui::Shape::line(spiral, s));
            }
            Tab::Fractal => {
                let big = ring(3, 11.0, up);
                let mid = |a: Pos2, b: Pos2| a + (b - a) * 0.5;
                p.add(egui::Shape::closed_line(vec![mid(big[0], big[1]), mid(big[1], big[2]), mid(big[2], big[0])], s));
                p.add(egui::Shape::closed_line(big, s));
            }
            Tab::Symmetry => {
                for (i, q) in ring(6, 10.0, up).into_iter().enumerate() {
                    p.line_segment([c, q], s);
                    if i % 2 == 0 {
                        p.circle_filled(q, 2.4, color);
                    }
                }
            }
            Tab::Warp => {
                for y in [-6.0, 0.0, 6.0] {
                    let wave = (0..=16).map(|i| c + vec2(i as f32 * 1.25 - 10.0, y + 2.6 * (i as f32 * 0.45).sin())).collect();
                    p.add(egui::Shape::line(wave, s));
                }
            }
            Tab::Material => {
                p.circle_stroke(c, 9.5, s);
                p.circle_filled(c + vec2(-3.0, -3.5), 2.6, color);
            }
            Tab::Colour => {
                for (i, q) in ring(3, 4.5, up).into_iter().enumerate() {
                    p.circle(q, 6.0, color.gamma_multiply(0.18 + 0.2 * i as f32), s);
                }
            }
            Tab::Light => {
                p.circle_filled(c, 4.0, color);
                for i in 0..8 {
                    let d = Vec2::angled(std::f32::consts::TAU * i as f32 / 8.0);
                    p.line_segment([c + d * 7.0, c + d * 10.5], s);
                }
            }
            Tab::View => {
                for x in [-5.5, 5.5] {
                    p.circle_stroke(c + vec2(x, 0.0), 4.8, s);
                }
                p.line_segment([c - vec2(1.0, 1.5), c + vec2(1.0, -1.5)], s);
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Move,
    Turn,
    Scale,
}

/// What the viewport displays.
#[derive(Clone, Copy, PartialEq)]
enum Show {
    /// The animation at the playhead.
    Frame,
    /// The exact pose being edited: the start, or the end of a move.
    Selection,
}

pub struct App {
    project: Project,
    path: Option<PathBuf>,
    /// The project as of the last undo step.
    committed: Project,
    undo: Vec<Project>,
    redo: Vec<Project>,

    tab: Tab,
    tool: Tool,
    show: Show,
    /// `None` is the starting pose, `Some(i)` the end of move `i`.
    selected: Option<usize>,
    /// The object being edited: 0 is the main form, n is `project.objects[n - 1]`.
    object: usize,
    /// Fit the view once the current edit is complete.
    refit: bool,
    grab: Option<viewport::Grab>,
    look: Option<Camera>,
    map: usize,
    light: usize,
    link_scale: bool,

    frame: u32,
    playing: bool,
    play_from: (Instant, u32),

    state: egui_wgpu::RenderState,
    renderer: Renderer,
    view_texture: Option<(TextureId, wgpu::Texture)>,
    drawn: Option<(Project, Pose, (u32, u32, bool))>,
    stats: Stats,
    thumbs: thumbs::Thumbs,
    rng: presets::Rng,
    garden: random::Garden,

    export: export_dialog::State,
    job: Option<Arc<Progress>>,
    message: Option<(String, Instant, bool)>,
    recent: Vec<PathBuf>,
    autosaved: (Instant, Project),
    settings: Settings,
    /// The view settings last seen, to notice when they are changed by hand.
    habits: View,
    title: String,
    #[cfg(debug_assertions)]
    script: script::Script,
}

/// What new projects start with: the choices made last.
#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Settings {
    view: View,
    grid: bool,
    /// Name of the export format.
    export: String,
}
impl Default for Settings {
    fn default() -> Self {
        Self { view: View::default(), grid: true, export: String::new() }
    }
}
impl Settings {
    fn path() -> PathBuf {
        data_dir().join("settings.json")
    }

    fn save(&self) {
        let _ = std::fs::create_dir_all(data_dir());
        let _ = std::fs::write(Self::path(), serde_json::to_string_pretty(self).unwrap_or_default());
    }
}

/// Where autosave, recent files and earlier versions live.
fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("IFS_ANIMATOR_DATA") {
        return dir.into();
    }
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share")))
    };
    base.unwrap_or_else(std::env::temp_dir).join("IFS Animator")
}

pub fn run(open: Option<PathBuf>) -> eframe::Result {
    let mut setup = egui_wgpu::WgpuSetupCreateNew::without_display_handle();
    setup.power_preference = wgpu::PowerPreference::HighPerformance;
    setup.device_descriptor = Arc::new(crate::render::device_descriptor);
    let mut viewport = ViewportBuilder::default().with_title("IFS Animator").with_inner_size([1440.0, 880.0]).with_min_inner_size([1000.0, 620.0]).with_maximized(true);
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../../assets/window_icon.png")) {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: egui_wgpu::WgpuConfiguration { wgpu_setup: egui_wgpu::WgpuSetup::CreateNew(setup), ..Default::default() },
        ..Default::default()
    };
    eframe::run_native("IFS Animator", options, Box::new(|cc| Ok(Box::new(App::new(cc, open)?))))
}

impl App {
    fn new(cc: &eframe::CreationContext, open: Option<PathBuf>) -> Result<Self, String> {
        let state = cc.wgpu_render_state.clone().ok_or("this program needs a graphics driver with DirectX 12, Vulkan or Metal")?;
        let gpu = Gpu::new(state.device.clone(), state.queue.clone());
        let dir = data_dir();
        let theme = std::fs::read_to_string(dir.join("theme.txt")).unwrap_or_default();
        let theme = THEMES.into_iter().find(|t| t.1 == theme.trim());
        style::install(&cc.egui_ctx, theme.map_or(ThemePreference::Dark, |t| t.0));
        let first_run = !dir.join("autosave.json").exists();
        let project = Project::load(&dir.join("autosave.json"))
            .unwrap_or_else(|_| if first_run { presets::starter("Nautilus").unwrap_or_default() } else { Project::default() });
        let recent = std::fs::read_to_string(dir.join("recent.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<Vec<PathBuf>>(&t).ok())
            .unwrap_or_default()
            .into_iter()
            .filter(|p| p.exists())
            .collect();
        let seed = std::time::UNIX_EPOCH.elapsed().map(|d| d.as_nanos() as u64).unwrap_or(1);
        // Without settings yet, the last project shows what is liked.
        let settings: Settings = std::fs::read_to_string(Settings::path())
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_else(|| Settings { view: project.view.habits(), ..Settings::default() });
        let mut app = Self {
            habits: project.view.habits(),
            export: export_dialog::State::new(&settings.export),
            settings,
            committed: project.clone(),
            autosaved: (Instant::now(), project.clone()),
            frame: 0,
            project,
            path: None,
            undo: vec![],
            redo: vec![],
            tab: Tab::Scenes,
            tool: Tool::Move,
            show: Show::Selection,
            selected: None,
            object: 0,
            refit: false,
            grab: None,
            look: None,
            map: 0,
            light: 0,
            link_scale: true,
            playing: false,
            play_from: (Instant::now(), 0),
            state,
            renderer: Renderer::new(gpu.clone()),
            view_texture: None,
            drawn: None,
            stats: Stats::default(),
            thumbs: thumbs::Thumbs::new(gpu),
            rng: presets::Rng(seed),
            garden: random::Garden::default(),
            job: None,
            message: None,
            recent,
            title: String::new(),
            #[cfg(debug_assertions)]
            script: script::Script::from_env(),
        };
        if let Some(path) = open {
            app.open(&path);
        }
        Ok(app)
    }

    // ---- Document ----

    fn say(&mut self, text: impl Into<String>, error: bool) {
        self.message = Some((text.into(), Instant::now(), error));
    }

    /// Swap in a new project or built-in scene, watched and exported the way
    /// the last one was.
    fn begin(&mut self, mut project: Project) {
        let view = &self.settings.view;
        let framed_wide = project.view.render_width >= project.view.render_height;
        project.view.adopt(view);
        // Scenes are framed for a wide picture; a tall one needs more distance,
        // except on a flight through the inside.
        let inside = project.keyframes.items.iter().any(|k| k.config.camera_motion.pan_x.abs() > 20.0);
        let aspect = view.render_width / view.render_height.max(1.0);
        if aspect < 1.0 && framed_wide && !inside {
            project.camera.distance /= aspect;
        }
        // The right depth depends on how far away the scene is.
        if view.mode.is_stereo() && view.stereo_window != 0.0 {
            project.view.stereo_window = crate::render::auto_convergence(&project, &project.camera);
        }
        project.sanitize();
        self.replace(project, None);
    }

    /// Remember view and export choices as they are made.
    fn learn(&mut self) {
        let habits = self.project.view.habits();
        let export = self.export.choice();
        if habits != self.habits || export != self.settings.export {
            self.settings.view = habits.clone();
            self.settings.export = export.to_owned();
            self.settings.save();
            self.habits = habits;
        }
    }

    /// Swap in another project. Undo brings the old one back.
    fn replace(&mut self, project: Project, path: Option<PathBuf>) {
        self.keep_version();
        self.project = project;
        self.habits = self.project.view.habits();
        self.thumbs.outdate("pose");
        self.path = path;
        self.selected = None;
        self.object = 0;
        self.look = None;
        self.map = 0;
        self.playing = false;
        self.frame = 0;
        self.show = Show::Selection;
    }

    fn open(&mut self, path: &Path) {
        match Project::load(path) {
            Ok(p) => {
                self.replace(p, Some(path.to_path_buf()));
                self.renderer.reload_mesh();
                self.remember(path);
            }
            Err(e) => self.say(format!("Could not open {e}"), true),
        }
    }

    fn save(&mut self, choose: bool) {
        let path = match (&self.path, choose) {
            (Some(p), false) => Some(p.clone()),
            _ => rfd::FileDialog::new().add_filter("IFS project", &["json"]).set_file_name("animation.json").save_file(),
        };
        let Some(path) = path else { return };
        match self.project.save(&path) {
            Ok(()) => {
                self.say(format!("Saved {}", path.display()), false);
                self.remember(&path);
                self.path = Some(path);
            }
            Err(e) => self.say(format!("Could not save {e}"), true),
        }
    }

    fn remember(&mut self, path: &Path) {
        self.recent.retain(|p| p != path);
        self.recent.insert(0, path.to_path_buf());
        self.recent.truncate(10);
        let dir = data_dir();
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("recent.json"), serde_json::to_string_pretty(&self.recent).unwrap_or_default());
    }

    fn versions() -> Vec<PathBuf> {
        let mut files: Vec<PathBuf> = std::fs::read_dir(data_dir().join("history"))
            .map(|d| d.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect())
            .unwrap_or_default();
        files.sort_by(|a, b| b.cmp(a));
        files
    }

    /// Keep a copy of the current project before it is replaced or exported.
    fn keep_version(&self) {
        let versions = Self::versions();
        if versions.first().and_then(|p| Project::load(p).ok()).as_ref() == Some(&self.project) {
            return;
        }
        let dir = data_dir().join("history");
        let _ = std::fs::create_dir_all(&dir);
        let seconds = std::time::UNIX_EPOCH.elapsed().map(|d| d.as_secs()).unwrap_or(0);
        let _ = self.project.save(&dir.join(format!("{seconds:012}.json")));
        for old in versions.iter().skip(VERSIONS_KEPT - 1) {
            let _ = std::fs::remove_file(old);
        }
    }

    fn autosave(&mut self) {
        if self.autosaved.1 != self.project {
            let _ = std::fs::create_dir_all(data_dir());
            let _ = self.project.save(&data_dir().join("autosave.json"));
            self.autosaved.1 = self.project.clone();
        }
        self.autosaved.0 = Instant::now();
    }

    fn import_mesh(&mut self, path: PathBuf) {
        match crate::mesh::import(&path) {
            Ok(_) => {
                // The Shape tab calls this with the chosen object in the main form's place.
                self.project.shape.kind = ShapeKind::Custom;
                self.project.shape.mesh_path = path.to_string_lossy().into_owned();
                self.renderer.reload_mesh();
                self.tab = Tab::Shape;
            }
            Err(e) => self.say(format!("Could not import {}: {e}", path.display()), true),
        }
    }

    fn step_history(&mut self, back: bool) {
        self.commit();
        let (from, to) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        if let Some(p) = from.pop() {
            to.push(std::mem::replace(&mut self.project, p));
            self.committed = self.project.clone();
            self.habits = self.project.view.habits();
            let moves = self.project.keyframes.items.len();
            self.selected = self.selected.map(|i| i.min(moves - 1));
            self.object = self.object.min(self.project.objects.len());
        }
    }

    /// Record an undo step if anything changed.
    fn commit(&mut self) {
        if self.project != self.committed {
            self.undo.push(std::mem::replace(&mut self.committed, self.project.clone()));
            if self.undo.len() > HISTORY_LIMIT {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
    }

    // ---- Poses and playback ----

    fn selected_transform(&mut self) -> &mut Transform {
        match (self.selected, self.object.checked_sub(1)) {
            (None, None) => &mut self.project.transform,
            (None, Some(o)) => &mut self.project.objects[o].transform,
            (Some(i), None) => &mut self.project.keyframes.items[i].config.transform,
            (Some(i), Some(o)) => &mut self.project.keyframes.items[i].config.objects[o],
        }
    }

    /// Run an edit with the chosen object standing in for the main form.
    fn focused<R>(&mut self, edit: impl FnOnce(&mut Self) -> R) -> R {
        let object = self.object;
        self.project.swap_with_main(object);
        let before = self.project.shape.clone();
        let result = edit(self);
        self.project.keep_together(&before);
        self.project.swap_with_main(object);
        result
    }

    fn select(&mut self, which: Option<usize>) {
        self.selected = which;
        self.show_selection();
    }

    fn show_selection(&mut self) {
        self.playing = false;
        self.show = Show::Selection;
        let last = timeline::total_frames(&self.project) - 1;
        self.frame = self.selected.map_or(0, |i| timeline::segment_start(&self.project, i + 1).min(last));
    }

    fn current_pose(&self) -> Pose {
        let mut pose = timeline::pose_at(&self.project, self.frame);
        if self.show == Show::Selection && !self.playing {
            let progress = pose.progress;
            pose = timeline::state_before(&self.project, self.selected.map_or(0, |i| i + 1));
            pose.progress = progress;
        }
        if let Some(look) = self.look {
            pose.camera = look;
        }
        pose
    }

    /// Fit the form in view by moving the camera of the pose being edited.
    fn frame_all(&mut self) {
        let mut p = self.project.clone();
        let pose = self.current_pose();
        p.hold(&pose);
        let c = presets::frame(&p, &pose.camera);
        if self.look.is_some() {
            self.look = Some(c);
            return;
        }
        self.show_selection();
        match self.selected {
            None => self.project.camera = c,
            Some(i) => {
                let before = timeline::state_before(&self.project, i).camera;
                let m = &mut self.project.keyframes.items[i].config.camera_motion;
                m.zoom_delta = c.distance - before.distance;
                (m.pan_x, m.pan_y, m.pan_z) = (c.center_x - before.center_x, c.center_y - before.center_y, c.center_z - before.center_z);
            }
        }
    }

    fn play(&mut self) {
        let last = timeline::total_frames(&self.project) - 1;
        if self.frame >= last {
            self.frame = 0;
        }
        self.playing = true;
        self.show = Show::Frame;
        self.play_from = (Instant::now(), self.frame);
    }

    fn toggle_play(&mut self) {
        if self.playing {
            self.playing = false;
        } else {
            self.play();
        }
    }

    fn advance(&mut self, ctx: &Context) {
        let total = timeline::total_frames(&self.project);
        self.frame = self.frame.min(total - 1);
        if !self.playing && self.show == Show::Selection {
            // Editing a length moves the selected pose in time.
            self.frame = self.selected.map_or(0, |i| timeline::segment_start(&self.project, i + 1).min(total - 1));
        }
        if self.playing {
            let fps = self.project.animation.fps as f64;
            let elapsed = self.play_from.0.elapsed().as_secs_f64() * fps;
            self.frame = ((self.play_from.1 as f64 + elapsed) as u64 % total as u64) as u32;
            let wait = (1.0 - elapsed.fract()) / fps;
            ctx.request_repaint_after(Duration::from_secs_f64(wait.max(0.001)));
        }
    }

    /// Render the viewport picture, if anything it shows has changed.
    fn draw_view(&mut self, pose: &Pose, o: Options) -> Result<Option<TextureId>, String> {
        let key = (o.width, o.height, o.supersample);
        let same = self.drawn.as_ref().is_some_and(|(p, q, k)| *k == key && q == pose && *p == self.project);
        if !same {
            self.stats = self.renderer.render(&self.project, pose, &o)?;
            self.drawn = Some((self.project.clone(), pose.clone(), key));
            if let Some(out) = self.renderer.output()
                && self.view_texture.as_ref().is_none_or(|(_, t)| t != out)
            {
                let view = out.create_view(&Default::default());
                let mut r = self.state.renderer.write();
                let device = &self.state.device;
                let id = match &self.view_texture {
                    Some((id, _)) => {
                        r.update_egui_texture_from_wgpu_texture(device, &view, wgpu::FilterMode::Linear, *id);
                        *id
                    }
                    None => r.register_native_texture(device, &view, wgpu::FilterMode::Linear),
                };
                self.view_texture = Some((id, out.clone()));
            }
        }
        Ok(self.view_texture.as_ref().map(|t| t.0))
    }

    // ---- Window ----

    fn shortcuts(&mut self, ctx: &Context) {
        for file in ctx.input(|i| i.raw.dropped_files.clone()) {
            {
                let path = file.path().to_path_buf();
                match path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase().as_str() {
                    "obj" | "stl" => self.focused(|app| app.import_mesh(path)),
                    _ => self.open(&path),
                }
            }
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F11)) {
            let full = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(!full));
        }
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        use egui::{Key, Modifiers as M};
        let pressed = |m: M, k: Key| ctx.input_mut(|i| i.consume_key(m, k));
        if pressed(M::COMMAND | M::SHIFT, Key::Z) || pressed(M::COMMAND, Key::Y) {
            self.step_history(false);
        }
        if pressed(M::COMMAND, Key::Z) {
            self.step_history(true);
        }
        if pressed(M::COMMAND | M::SHIFT, Key::S) {
            self.save(true);
        }
        if pressed(M::COMMAND, Key::S) {
            self.save(false);
        }
        if pressed(M::COMMAND, Key::O) {
            self.choose_and_open();
        }
        if pressed(M::COMMAND, Key::E) {
            self.export.open = true;
        }
        if pressed(M::NONE, Key::Space) {
            self.toggle_play();
        }
        if pressed(M::NONE, Key::F) {
            self.frame_all();
        }
        for (k, tool) in [(Key::W, Tool::Move), (Key::E, Tool::Turn), (Key::R, Tool::Scale)] {
            if pressed(M::NONE, k) {
                self.tool = tool;
            }
        }
        if pressed(M::NONE, Key::Delete) {
            self.delete_move();
        }
        let last = timeline::total_frames(&self.project) - 1;
        for (k, to) in [
            (Key::ArrowLeft, self.frame.saturating_sub(1)),
            (Key::ArrowRight, (self.frame + 1).min(last)),
            (Key::Home, 0),
            (Key::End, last),
        ] {
            if pressed(M::NONE, k) {
                self.scrub(to);
            }
        }
    }

    fn scrub(&mut self, frame: u32) {
        self.playing = false;
        self.show = Show::Frame;
        self.frame = frame;
    }

    fn choose_and_open(&mut self) {
        if let Some(path) = rfd::FileDialog::new().add_filter("IFS project", &["json"]).pick_file() {
            self.open(&path);
        }
    }

    fn set_theme(&mut self, ctx: &Context, theme: ThemePreference, name: &str) {
        ctx.set_theme(theme);
        let saved = std::fs::create_dir_all(data_dir()).and_then(|_| std::fs::write(data_dir().join("theme.txt"), name));
        if let Err(e) = saved {
            self.say(format!("The theme could not be remembered: {e}"), true);
        }
    }

    fn top_bar(&mut self, ui: &mut Ui) {
        ui.horizontal_centered(|ui| {
            ui.label(RichText::new("IFS Animator").size(15.0).strong());
            ui.add_space(8.0);
            ui.menu_button("File", |ui| {
                if ui.button("New").clicked() {
                    let mut p = Project::default();
                    p.view.show_floor = self.settings.grid;
                    self.begin(p);
                    ui.close();
                }
                if ui.add(Button::new("Open...").shortcut_text("Ctrl+O")).clicked() {
                    ui.close();
                    self.choose_and_open();
                }
                if ui.add(Button::new("Save").shortcut_text("Ctrl+S")).clicked() {
                    ui.close();
                    self.save(false);
                }
                if ui.add(Button::new("Save as...").shortcut_text("Ctrl+Shift+S")).clicked() {
                    ui.close();
                    self.save(true);
                }
                ui.separator();
                let mut chosen = None;
                ui.menu_button("Recent projects", |ui| {
                    if self.recent.is_empty() {
                        ui.weak("Nothing yet");
                    }
                    for p in &self.recent {
                        let name = p.file_name().unwrap_or_default().to_string_lossy();
                        if ui.button(name).on_hover_text(p.display().to_string()).clicked() {
                            chosen = Some(p.clone());
                        }
                    }
                });
                if let Some(p) = chosen.take() {
                    self.open(&p);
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
                                chosen = Some(p);
                            }
                        }
                    });
                });
                if let Some(p) = chosen {
                    match Project::load(&p) {
                        Ok(project) => self.replace(project, None),
                        Err(e) => self.say(e, true),
                    }
                    ui.close();
                }
            })
            .response
            .on_hover_text("Projects from the Qt version open too");
            if ui.add_enabled(!self.undo.is_empty() || self.project != self.committed, Button::new("Undo")).on_hover_text("Ctrl+Z").clicked() {
                self.step_history(true);
            }
            if ui.add_enabled(!self.redo.is_empty(), Button::new("Redo")).on_hover_text("Ctrl+Y").clicked() {
                self.step_history(false);
            }
            ui.menu_button("Theme", |ui| {
                let now = ui.ctx().options(|o| o.theme_preference);
                for (theme, label) in THEMES {
                    if ui.radio(now == theme, label).clicked() {
                        self.set_theme(ui.ctx(), theme, label);
                        ui.close();
                    }
                }
            })
            .response
            .on_hover_text("Dark or light. Your pictures and videos stay the same.");
            let full = ui.input(|i| i.viewport().fullscreen.unwrap_or(false));
            if ui.button(if full { "Leave full screen" } else { "Full screen" }).on_hover_text("F11").clicked() {
                ui.ctx().send_viewport_cmd(ViewportCommand::Fullscreen(!full));
            }
            if let Some((text, since, error)) = &self.message {
                let age = since.elapsed().as_secs_f32();
                let life = if *error { 12.0 } else { 6.0 };
                if age < life {
                    ui.add_space(12.0);
                    let color = if *error { look().bad } else { look().good };
                    ui.add(Label::new(RichText::new(text).color(color)).truncate());
                    ui.ctx().request_repaint_after(Duration::from_secs_f32(life - age));
                } else {
                    self.message = None;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let button = Button::new(RichText::new("Export").strong().color(look().on_accent)).fill(look().accent).min_size(vec2(84.0, 28.0));
                if ui.add(button).on_hover_text("Save a picture, video, GIF or 3D model (Ctrl+E)").clicked() {
                    self.export.open = true;
                }
                self.job_status(ui);
            });
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if style::follow(&ctx) {
            self.thumbs.outdate("");
        }
        self.shortcuts(&ctx);
        self.advance(&ctx);
        let held = ctx.input(|i| i.pointer.any_down());
        self.thumbs.begin_frame(held || self.playing);

        let bar = |fill| Frame::new().fill(fill).inner_margin(Margin::symmetric(12, 6));
        Panel::top("top").exact_size(42.0).frame(bar(look().panel)).show(ui, |ui| self.top_bar(ui));
        Panel::bottom("motion").exact_size(150.0).frame(bar(look().panel)).show(ui, |ui| self.timeline_panel(ui));
        Panel::left("tabs").exact_size(66.0).resizable(false).frame(Frame::new().fill(look().bg)).show(ui, |ui| self.tab_rail(ui));
        Panel::left("gallery").exact_size(312.0).resizable(false).frame(Frame::new().fill(look().panel).inner_margin(Margin::symmetric(10, 6))).show(ui, |ui| {
            ScrollArea::vertical().id_salt(self.tab as usize).auto_shrink(false).show(ui, |ui| {
                ui.set_width(284.0);
                self.tab_content(ui);
                if std::mem::take(&mut self.refit) {
                    self.frame_all();
                }
            });
        });
        Panel::right("pose").exact_size(272.0).resizable(false).frame(Frame::new().fill(look().panel).inner_margin(Margin::symmetric(10, 6))).show(ui, |ui| {
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.set_width(246.0);
                self.pose_panel(ui);
            });
        });
        CentralPanel::default().frame(Frame::new().fill(look().bg)).show(ui, |ui| self.viewport(ui));
        self.export_window(&ctx);

        self.project.sanitize();
        // One undo step per finished gesture, not per mouse movement.
        if !held && !ctx.egui_wants_keyboard_input() {
            self.commit();
            self.learn();
        }
        if self.autosaved.0.elapsed() > Duration::from_secs(20) {
            self.autosave();
        }
        let name = self.path.as_ref().and_then(|p| p.file_name()).map_or("Untitled".into(), |n| n.to_string_lossy().into_owned());
        let title = format!("{name} - IFS Animator");
        if title != self.title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.title = title;
        }
        #[cfg(debug_assertions)]
        self.script.after_frame(&ctx);
    }

    #[cfg(debug_assertions)]
    fn raw_input_hook(&mut self, _: &Context, input: &mut RawInput) {
        self.script.feed(input);
    }

    /// Shows through hairline gaps between the panels.
    fn clear_color(&self, _: &Visuals) -> [f32; 4] {
        look().line.to_normalized_gamma_f32()
    }

    fn on_exit(&mut self) {
        self.autosave();
        if let Some(job) = &self.job {
            job.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }
}
