//! The editor.

mod effects;
mod export_dialog;
mod filetype;
mod random;
mod motion;
mod music;
mod objects;
mod panels;
#[cfg(debug_assertions)]
mod script;
mod settings;
mod style;
mod text;
mod thumbs;
mod toolbar;
mod viewport;

use crate::export::Progress;
use crate::presets;
use crate::project::*;
use crate::render::{Gpu, Options, Renderer, Stats};
use crate::timeline::{self, Pose};
use crate::graphics;
use crate::store::{self, data_dir};
use eframe::{egui, egui_wgpu, wgpu};
use egui::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use settings::{Settings, files};
use style::*;
use toolbar::After;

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
    Text,
    Pattern,
    Fractal,
    Symmetry,
    Warp,
    Material,
    Colour,
    Light,
    Music,
    View,
}

impl Tab {
    /// Tabs that change one object rather than the whole scene.
    fn edits_object(self) -> bool {
        matches!(self, Tab::Shape | Tab::Text | Tab::Pattern | Tab::Fractal | Tab::Symmetry | Tab::Warp)
    }

    const ALL: [Tab; 14] = [Tab::Scenes, Tab::Random, Tab::Objects, Tab::Shape, Tab::Text, Tab::Pattern, Tab::Fractal, Tab::Symmetry, Tab::Warp, Tab::Material, Tab::Colour, Tab::Light, Tab::Music, Tab::View];

    fn label(self) -> &'static str {
        ["Scenes", "Random", "Objects", "Shape", "Text", "Pattern", "Fractal", "Symmetry", "Warp", "Material", "Colour", "Light", "Music", "View"][self as usize]
    }

    fn help(self) -> &'static str {
        [
            "Finished animations to play with",
            "Flowers, kaleidoscopes, castles and more, never seen before",
            "Grow forms on forms, level after level",
            "The form that gets repeated",
            "Words and numbers as solid letters",
            "How each copy follows from the last",
            "Branch the shape into itself",
            "Repeat or reflect the whole thing",
            "Curved transformations that bend space",
            "What it is made of",
            "Colours across the copies",
            "Four movable lights",
            "Let everything dance to a song",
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
            Tab::Text => {
                let thick = Stroke::new(2.4, color);
                p.line_segment([c + vec2(-8.0, -8.0), c + vec2(8.0, -8.0)], thick);
                p.line_segment([c + vec2(0.0, -8.0), c + vec2(0.0, 9.0)], thick);
                p.line_segment([c + vec2(-3.5, 9.0), c + vec2(3.5, 9.0)], s);
                for x in [-8.0, 8.0] {
                    p.line_segment([c + vec2(x, -8.0), c + vec2(x, -4.5)], s);
                }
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
            Tab::Music => {
                for (x, y) in [(-5.0, 6.0), (6.0, 4.0)] {
                    p.circle_filled(c + vec2(x, y), 3.2, color);
                    p.line_segment([c + vec2(x + 2.4, y), c + vec2(x + 2.4, y - 13.0)], s);
                }
                p.line_segment([c + vec2(-2.6, -7.0), c + vec2(8.4, -9.0)], Stroke::new(3.0, color));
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

/// What dragging in the empty part of the 3D view turns.
#[derive(Clone, Copy, PartialEq)]
enum Turning {
    Scene,
    Object,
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
    /// As it is in its file, or as it began. `None` if it was never kept anywhere.
    saved: Option<Project>,
    /// The work of the time before, to go on with.
    last: Option<(Project, Option<PathBuf>)>,
    undo: Vec<Project>,
    redo: Vec<Project>,

    tab: Tab,
    tool: Tool,
    turning: Turning,
    show: Show,
    /// `None` is the starting pose, `Some(i)` the end of move `i`.
    selected: Option<usize>,
    /// The object being edited: 0 is the main form, n is `project.objects[n - 1]`.
    object: usize,
    /// Objects whose family is folded away in the list.
    folded: std::collections::BTreeSet<usize>,
    /// Objects that are changed together with the chosen one, and which that
    /// was. They are let go once another is chosen.
    also: (usize, std::collections::BTreeSet<usize>),
    /// The object that waits for an answer before it goes with its family.
    deleting: Option<usize>,
    /// Words typed before there is a text.
    words: String,
    font_search: String,
    /// The chosen object just became a text.
    texted: bool,
    /// A new text was asked for.
    wants_text: bool,
    /// Fit the view once the current edit is complete.
    refit: bool,
    grab: Option<viewport::Grab>,
    /// Points the pointer left so far while a path is drawn.
    drawing: Option<Vec<glam::Vec3>>,
    /// The move that gets the drawn path, or none for the start.
    drawing_for: Option<usize>,
    /// The path of a move is open on the right, so its dots are shown.
    bending: bool,
    /// The controls of a tab are shown for a move, not for the start.
    in_move: bool,
    /// Draw on the ground rather than facing the camera.
    draw_flat: bool,
    /// The point of a path that was used last, and where the pointer holds it.
    bend: (usize, Option<egui::Pos2>),
    look: Option<Camera>,
    map: usize,
    light: usize,
    link_scale: bool,

    frame: u32,
    playing: bool,
    play_from: (Instant, u32),
    speaker: music::Speaker,

    state: egui_wgpu::RenderState,
    renderer: Renderer,
    view_texture: Option<(TextureId, wgpu::Texture)>,
    drawn: Option<(Project, Pose, (u32, u32, bool, usize, bool))>,
    /// When the picture was last seen to change.
    changed: Instant,
    /// Whether the card has the memory for a fine picture of this size, and since when.
    fits: Option<((u32, u32, bool, bool), bool, Instant)>,
    /// Bytes on the graphics card for the pictures of the running export.
    job_bytes: u64,
    /// Show the camera's blur while editing, where that is quick enough.
    soft_view: bool,
    /// Something is being dragged.
    busy: bool,
    /// Milliseconds one picture took lately.
    picture_time: f32,
    stats: Stats,
    thumbs: thumbs::Thumbs,
    rng: presets::Rng,
    garden: random::Garden,

    export: export_dialog::State,
    job: Option<Arc<Progress>>,
    message: Option<(String, Instant, bool)>,
    recent: Vec<PathBuf>,
    autosaved: Kept,
    settings: Settings,
    draft: Option<settings::Draft>,
    asking: Option<After>,
    /// Show what can be done next.
    start: bool,
    leaving: bool,
    icon: Option<TextureHandle>,
    /// The view settings last seen, to notice when they are changed by hand.
    habits: View,
    title: String,
    /// Until the first pictures are on the screen.
    starting: Option<(graphics::Starting, u32)>,
    #[cfg(debug_assertions)]
    script: script::Script,
}

/// The work as it is, for when the graphics card is lost in the middle of it.
static LATEST: std::sync::Mutex<Option<(Project, Option<PathBuf>)>> = std::sync::Mutex::new(None);

/// There is no console, so say what went wrong instead of vanishing. In other
/// threads the program goes on, and it is only written down.
pub fn report_panics() {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        before(info);
        if graphics::lost() {
            if let Ok(latest) = LATEST.try_lock()
                && let Some((project, path)) = &*latest
            {
                let _ = Recovery::save(&data_dir(), project, path.as_deref());
            }
            graphics::restart();
        }
        let file = data_dir().join("error.log");
        let _ = std::fs::create_dir_all(data_dir());
        let _ = std::fs::write(&file, format!("IFS Animator {}, {:?}\n{info}\n", env!("CARGO_PKG_VERSION"), graphics::current()));
        if std::thread::current().name() == Some("main") {
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Error)
                .set_title("IFS Animator")
                .set_description(format!("The program has to stop because of an internal error. Your work is offered again at the next start, under \"Continue last work\".\n\n{info}\n\nThis was also written to {}", file.display()))
                .show();
        }
    }));
}

pub fn run(open: Option<PathBuf>, wanted: Option<graphics::System>, go_on: bool) -> eframe::Result {
    let program = std::env::current_exe().unwrap_or_default();
    let (system, news) = graphics::settle(&program, wanted);
    graphics::record(Some(&data_dir().join("graphics.log")));
    let starting = graphics::Starting::new();
    graphics::guard();
    let mut setup = egui_wgpu::WgpuSetupCreateNew::without_display_handle();
    if let Some(s) = system {
        setup.instance_descriptor.backends = s.backends();
    }
    if system == Some(graphics::System::Software) {
        setup.native_adapter_selector = Some(Arc::new(|all: &[wgpu::Adapter], _: Option<&wgpu::Surface<'_>>| {
            all.iter().find(|a| a.get_info().device_type == wgpu::DeviceType::Cpu).cloned().ok_or_else(|| "Windows cannot draw without a graphics card here".to_owned())
        }));
    }
    if graphics::leaves_out("wait") {
        setup.instance_descriptor.backend_options.dx12.latency_waitable_object = wgpu::Dx12UseFrameLatencyWaitableObject::None;
    }
    setup.power_preference = wgpu::PowerPreference::HighPerformance;
    setup.device_descriptor = Arc::new(crate::render::device_descriptor);
    let mut viewport = ViewportBuilder::default().with_title("IFS Animator").with_inner_size([1440.0, 880.0]).with_min_inner_size([1000.0, 620.0]).with_maximized(true).with_fullscreen(Settings::load().is_some_and(|s| s.full_screen));
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../../assets/window_icon.png")) {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: egui_wgpu::WgpuConfiguration { wgpu_setup: egui_wgpu::WgpuSetup::CreateNew(setup), ..Default::default() },
        ..Default::default()
    };
    eframe::run_native("IFS Animator", options, Box::new(|cc| Ok(Box::new({
        let mut app = App::new(cc, open)?;
        app.starting = Some((starting, 0));
        if graphics::trial().is_some() {
            app.start = false;
            if graphics::leaves_out("nothing") {
                app.project = presets::starter("Bubble World").unwrap_or_default();
                app.project.material.shadows.on = true;
            }
        }
        if go_on {
            app.continue_last();
            app.start = false;
            app.say("The graphics card was reset, so the program started again. Your work is still here.", true);
        }
        if let Some(news) = news {
            app.say(if go_on { format!("{news} Your work is still here.") } else { news }, true);
        }
        app
    }))))
}

/// What a crash or a closed window leaves for the next start. The work and the
/// file it belongs to are written as one, so that they can never be mixed up.
#[derive(serde::Serialize, serde::Deserialize)]
struct Recovery {
    version: u32,
    path: Option<PathBuf>,
    project: serde_json::Value,
}

impl Recovery {
    fn save(dir: &Path, project: &Project, path: Option<&Path>) -> Result<(), String> {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let project = serde_json::from_str(&project.to_json()).map_err(|e| e.to_string())?;
        let all = Recovery { version: 1, path: path.map(Path::to_path_buf), project };
        store::write(&dir.join("recovery.json"), serde_json::to_string_pretty(&all).map_err(|e| e.to_string())?.as_bytes())
    }

    fn load(dir: &Path) -> Option<(Project, Option<PathBuf>)> {
        if let Ok(text) = std::fs::read_to_string(dir.join("recovery.json")) {
            let all: Self = serde_json::from_str(&text).ok()?;
            return Some((Project::from_json(&all.project.to_string()).ok()?, all.path));
        }
        // Up to 1.5 the two were kept apart, so the name may be another one's.
        // Trust it only where the file holds the same work.
        let project = Project::load(&dir.join("autosave.json")).ok()?;
        let path = Settings::load_from(dir).and_then(|s| s.last).filter(|p| Project::load(p).is_ok_and(|q| q == project));
        Some((project, path))
    }
}

/// What was written down last, and when to do so again.
struct Kept {
    at: Instant,
    wait: Duration,
    project: Project,
    path: Option<PathBuf>,
}

impl Kept {
    const PAUSE: Duration = Duration::from_secs(20);

    fn new(project: Project) -> Self {
        Self { at: Instant::now(), wait: Self::PAUSE, project, path: None }
    }

    /// Write down what changed. After a failure it waits longer every time.
    fn update(&mut self, dir: &Path, project: &Project, path: Option<&Path>) -> Result<(), String> {
        self.at = Instant::now();
        if self.project == *project && self.path.as_deref() == path {
            return Ok(());
        }
        if let Err(e) = Recovery::save(dir, project, path) {
            self.wait = (self.wait * 2).min(Duration::from_secs(300));
            return Err(e);
        }
        *self = Self { path: path.map(Path::to_path_buf), ..Self::new(project.clone()) };
        Ok(())
    }
}

/// Keep a copy among the earlier versions, unless it is there already.
fn keep_version(dir: &Path, project: &Project) -> Result<(), String> {
    let versions = versions_in(dir);
    if versions.first().and_then(|p| Project::load(p).ok()).as_ref() == Some(project) {
        return Ok(());
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    // Always later than the last one, also within a second or when the clock was wrong.
    let newest = versions.first().and_then(|p| p.file_stem()?.to_str()?.parse::<u64>().ok()).map_or(0, |s| s.saturating_add(1));
    let seconds = std::time::UNIX_EPOCH.elapsed().map(|d| d.as_secs()).unwrap_or(0).max(newest);
    project.save(&dir.join(format!("{seconds:012}.json")))?;
    for old in versions.iter().skip(VERSIONS_KEPT - 1) {
        let _ = std::fs::remove_file(old);
    }
    Ok(())
}

/// Newest first.
fn versions_in(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|d| d.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json") && p.file_stem().is_some_and(|s| s.to_string_lossy().bytes().all(|b| b.is_ascii_digit()))).collect())
        .unwrap_or_default();
    files.sort_by(|a, b| b.cmp(a));
    files
}

/// Milliseconds the editor may stand still for shadows, mirrors and glass. What
/// takes longer is drawn coarser, and if that does not help, without them.
const PATIENCE: f32 = 1000.0;
/// How long nothing may change before they are drawn, where they take long.
const SETTLED: Duration = Duration::from_millis(400);

impl App {
    fn new(cc: &eframe::CreationContext, open: Option<PathBuf>) -> Result<Self, String> {
        let state = cc.wgpu_render_state.clone().ok_or("this program needs a graphics driver with DirectX 12, Vulkan or Metal")?;
        let ctx = cc.egui_ctx.clone();
        graphics::listen(&state.device, &state.adapter.get_info(), move || ctx.request_repaint());
        let gpu = Gpu::new(state.device.clone(), state.queue.clone());
        let dir = data_dir();
        let theme = std::fs::read_to_string(dir.join("theme.txt")).unwrap_or_default();
        let theme = THEMES.into_iter().find(|t| t.1 == theme.trim());
        style::install(&cc.egui_ctx, theme.map_or(ThemePreference::Dark, |t| t.0));
        let last = Recovery::load(&dir);
        let first_run = last.is_none() && !Settings::path().exists();
        let recent = std::fs::read_to_string(dir.join("recent.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<Vec<PathBuf>>(&t).ok())
            .unwrap_or_default()
            .into_iter()
            .filter(|p| p.exists())
            .collect();
        let seed = std::time::UNIX_EPOCH.elapsed().map(|d| d.as_nanos() as u64).unwrap_or(1);
        // Without settings yet, the last project shows what is liked.
        let settings = Settings::load().unwrap_or_else(|| Settings { view: last.as_ref().map(|(p, _)| p.view.habits()).unwrap_or_default(), ..Settings::default() });
        settings.save();
        let project = Project::default();
        let mut app = Self {
            habits: project.view.habits(),
            export: export_dialog::State::new(&settings.export),
            settings,
            draft: None,
            asking: None,
            start: false,
            leaving: false,
            icon: toolbar::app_icon(&cc.egui_ctx),
            committed: project.clone(),
            autosaved: Kept::new(project.clone()),
            frame: 0,
            saved: Some(project.clone()),
            last,
            project,
            path: None,
            undo: vec![],
            redo: vec![],
            tab: Tab::Scenes,
            tool: Tool::Move,
            turning: Turning::Scene,
            show: Show::Selection,
            selected: None,
            object: 0,
            folded: Default::default(),
            also: Default::default(),
            deleting: None,
            words: "2027".into(),
            font_search: String::new(),
            texted: false,
            wants_text: false,
            refit: false,
            grab: None,
            drawing: None,
            drawing_for: None,
            bending: false,
            in_move: false,
            draw_flat: true,
            bend: (0, None),
            look: None,
            map: 0,
            light: 0,
            link_scale: true,
            playing: false,
            play_from: (Instant::now(), 0),
            speaker: Default::default(),
            state,
            renderer: {
                let mut r = Renderer::new(gpu.clone());
                r.hurried = true;
                r
            },
            view_texture: None,
            drawn: None,
            changed: Instant::now(),
            fits: None,
            job_bytes: 0,
            soft_view: true,
            busy: false,
            picture_time: 10.0,
            stats: Stats::default(),
            thumbs: thumbs::Thumbs::new(gpu),
            rng: presets::Rng(seed),
            garden: random::Garden::default(),
            job: None,
            message: None,
            recent,
            title: String::new(),
            starting: None,
            #[cfg(debug_assertions)]
            script: script::Script::from_env(),
        };
        if let Some((p, _)) = &app.last {
            app.keep(p);
        }
        match open {
            Some(path) => {
                app.fresh();
                app.open(&path);
            }
            None if first_run => app.begin(presets::starter("Nautilus").unwrap_or_default()),
            None if app.settings.start_last && app.last.is_some() => app.continue_last(),
            None => app.fresh(),
        }
        app.forget_steps();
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
        project.animation.fps = self.settings.fps;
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
        self.replace(project, None);
    }

    /// Start over with a new project.
    fn fresh(&mut self) {
        let mut p = Project::default();
        p.view.show_floor = self.settings.grid;
        self.begin(p);
        self.forget_steps();
        self.tab = Tab::Scenes;
    }

    /// Swap in a project from a file. The steps of the old one end here, so
    /// that Undo cannot bring it back under the new one's file name.
    fn put(&mut self, project: Project, path: Option<PathBuf>) {
        self.replace(project, path);
        self.forget_steps();
    }

    fn forget_steps(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.committed = self.project.clone();
    }

    /// Go on with what was open when the program was last closed.
    fn continue_last(&mut self) {
        let Some((project, path)) = self.last.clone() else { return };
        let path = path.filter(|p| p.exists());
        // Only what is in the file counts as saved.
        let mut saved = path.as_ref().and_then(|p| Project::load(p).ok());
        if let Some(s) = &mut saved {
            s.sanitize();
        }
        self.put(project, path);
        self.saved = saved;
        self.renderer.reload_mesh();
    }

    /// Remember view and export choices as they are made.
    fn learn(&mut self) {
        let habits = self.project.view.habits();
        let export = self.export.choice();
        if (habits != self.habits || export != self.settings.export)
            && self.settings.follow
            && !self.export.open
        {
            self.settings.view = habits.clone();
            self.settings.export = export.to_owned();
            self.settings.save();
            self.habits = habits;
        }
    }

    /// Swap in another project. Undo brings the old one back.
    fn replace(&mut self, project: Project, path: Option<PathBuf>) {
        self.keep(&self.project);
        self.project = project;
        self.project.sanitize();
        self.saved = Some(self.project.clone());
        self.export.open = false;
        self.habits = self.project.view.habits();
        self.thumbs.outdate("pose");
        self.path = path;
        self.selected = None;
        self.object = 0;
        self.folded.clear();
        self.also.1.clear();
        self.deleting = None;
        self.look = None;
        self.map = 0;
        self.playing = false;
        self.frame = 0;
        self.show = Show::Selection;
    }

    fn open(&mut self, path: &Path) {
        match Project::load(path) {
            Ok(p) => {
                self.put(p, Some(path.to_path_buf()));
                self.renderer.reload_mesh();
                self.remember(path);
            }
            Err(e) => self.say(format!("Could not open {e}"), true),
        }
    }

    /// False if nothing was saved.
    fn save(&mut self, choose: bool) -> bool {
        let path = match (&self.path, choose) {
            (Some(p), false) => Some(p.clone()),
            _ => {
                let stem = self.path.as_ref().and_then(|p| p.file_stem()).map_or("animation".into(), |s| s.to_string_lossy().into_owned());
                files(&self.settings.projects).add_filter("IFS project", &["ifs"]).set_file_name(format!("{stem}.ifs")).save_file()
            }
        };
        let Some(path) = path else { return false };
        match self.project.save(&path) {
            Ok(()) => {
                self.say(format!("Saved {}", path.display()), false);
                self.remember(&path);
                self.path = Some(path);
                self.saved = Some(self.project.clone());
                true
            }
            Err(e) => {
                self.say(format!("Could not save {e}"), true);
                false
            }
        }
    }

    fn remember(&mut self, path: &Path) {
        self.recent.retain(|p| p != path);
        self.recent.insert(0, path.to_path_buf());
        self.recent.truncate(10);
        let dir = data_dir();
        let _ = std::fs::create_dir_all(&dir);
        let _ = store::write(&dir.join("recent.json"), serde_json::to_string_pretty(&self.recent).unwrap_or_default().as_bytes());
    }

    fn versions() -> Vec<PathBuf> {
        versions_in(&data_dir().join("history"))
    }

    /// Keep a copy of the current project before it is replaced or exported.
    fn keep(&self, project: &Project) {
        if let Err(e) = keep_version(&data_dir().join("history"), project) {
            eprintln!("no copy was kept: {e}");
        }
    }

    fn autosave(&mut self) {
        if let Err(e) = self.autosaved.update(&data_dir(), &self.project, self.path.as_deref()) {
            self.say(format!("Your work could not be backed up, so please save it: {e}"), true);
        }
    }

    fn import_mesh(&mut self, path: PathBuf) {
        match crate::mesh::import(&path) {
            Ok(_) => {
                // The Shape tab calls this with the chosen object in the main form's place.
                (self.project.shape.kind, self.project.shape.guest) = (ShapeKind::Custom, None);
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
            self.folded.clear();
            self.also.1.clear();
            self.deleting = None;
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
        self.transform_of(self.object)
    }

    /// The part of an object's transform that belongs to the pose being edited.
    fn transform_of(&mut self, object: usize) -> &mut Transform {
        match (self.selected, object.checked_sub(1)) {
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

    /// The objects changed together with the chosen one, if they are there in
    /// the selected move.
    fn others(&self) -> Vec<usize> {
        let (of, also) = &self.also;
        also.iter().copied().filter(|n| *of == self.object && *n != self.object && self.project.listed().contains(n) && self.project.eye(*n, self.selected)).collect()
    }

    /// Choose an object, or with `more` add it to the chosen ones or take it out.
    fn choose(&mut self, n: usize, more: bool) {
        let mut all = self.others();
        if !more {
            (self.object, all) = (n, vec![]);
        } else if n == self.object {
            // Another one takes the lead.
            let Some(next) = all.pop() else { return };
            self.object = next;
        } else if let Some(at) = all.iter().position(|o| *o == n) {
            all.remove(at);
        } else if self.project.eye(n, self.selected) {
            all.push(self.object);
            self.object = n;
        }
        self.also = (self.object, all.into_iter().collect());
        self.map = 0;
    }

    /// Let an edit of the chosen object change the same settings of the others.
    fn alike<R>(&mut self, edit: impl FnOnce(&mut Self) -> R) -> R {
        let others = self.others();
        if others.is_empty() {
            return edit(self);
        }
        let (object, selected) = (self.object, self.selected);
        let start = self.project.start_of(object).absent;
        let before = *self.selected_transform();
        let waited = selected.map_or((false, false), |i| self.project.waits(object, i));
        let own_path = |app: &Self| selected.and_then(|i| Some((app.project.step_of(object, i).path? > 0, app.project.set_out_for(object, i).cloned())));
        let path = own_path(self);
        let own_fractal = |app: &Self| selected.and_then(|i| app.project.step_of(object, i).fractal.map(|k| (k > 0).then(|| Fractal::of(&app.project.shape_after(object, i + 1)))));
        let fractal = own_fractal(self);
        let result = edit(self);
        if (self.object, self.selected) != (object, selected) {
            return result;
        }
        let after = *self.selected_transform();
        let now = own_path(self);
        if let Some(i) = selected.filter(|_| path != now) {
            for n in &others {
                match &now {
                    Some((true, Some(route))) => self.project.set_out(*n, i, route.clone()),
                    other => {
                        self.project.step_mut(*n, i).path = other.as_ref().map(|_| 0);
                        self.project.tidy_paths(*n);
                    }
                }
            }
        }
        let now = own_fractal(self);
        if let Some(i) = selected.filter(|_| fractal != now) {
            for n in &others {
                if let Some(Some(f)) = &now {
                    self.project.set_fractal(*n, i, f.clone());
                } else {
                    self.project.step_mut(*n, i).fractal = now.as_ref().map(|_| 0);
                    self.project.tidy_fractals(*n);
                }
            }
        }
        let after_waits = selected.map_or((false, false), |i| self.project.waits(object, i));
        if let Some(i) = selected.filter(|_| waited != after_waits && waited != (false, false)) {
            // What only waited was taken away.
            others.iter().for_each(|n| self.project.drop_waiting(*n, i));
            return result;
        }
        let began = self.project.start_of(object).absent != start;
        if let Some(i) = selected.filter(|_| before.enters != after.enters || began) {
            let (was, now) = (before.enters.unwrap_or_default(), after.enters.unwrap_or_default());
            for n in &others {
                let own = self.project.entry_of(*n, i);
                let all = self.project.step_of(*n, i).enters.is_none();
                self.project.set_entry(*n, i, if all { Passage { less: own.less, ..now } } else { own.with_changes(&was, &now) });
            }
        }
        if let Some(i) = selected.filter(|_| before.leaves != after.leaves) {
            for n in &others {
                let own = self.project.step_of(*n, i).leaves;
                let now = after.leaves.map(|now| own.zip(before.leaves).map_or(now, |(p, was)| p.with_changes(&was, &now)));
                self.project.set_exit(*n, i, now);
            }
        }
        for n in others {
            let t = self.transform_of(n);
            *t = t.with_changes(&before, &after);
        }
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
            pose = timeline::arrived(&self.project, self.selected);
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
        self.follow_sound();
    }

    /// Whether the graphics card has the memory to draw at double size.
    fn fine_fits(&mut self, o: &Options, blurred: bool) -> bool {
        let stereo = self.project.view.mode.is_stereo();
        let key = (o.width, o.height, blurred, stereo);
        // Other programs and exports come and go, so ask again now and then.
        let before = self.fits.filter(|f| f.0 == key);
        if let Some((_, fits, _)) = before.filter(|f| f.2.elapsed().as_secs() < 1) {
            return fits;
        }
        let fits = graphics::memory().is_none_or(|m| {
            let mut more = self.renderer.picture_bytes(o, blurred, stereo);
            // An export has all its memory once the first picture is done.
            if self.job.as_ref().is_some_and(|j| j.done.load(std::sync::atomic::Ordering::Relaxed) == 0) {
                more += self.job_bytes;
            }
            let others = graphics::Memory { used: m.used.saturating_sub(self.renderer.held_bytes()), ..m };
            graphics::spare(&others, more, before.is_some_and(|f| f.1))
        });
        self.fits = Some((key, fits, Instant::now()));
        fits
    }

    /// The same picture, coarser if the light in it would take too long.
    fn quick_enough(&self, mut o: Options) -> Options {
        if self.renderer.plain {
            return o;
        }
        if self.renderer.ray_time(&o) > PATIENCE {
            o.supersample = false;
        }
        let time = self.renderer.ray_time(&o);
        if time > PATIENCE {
            // In steps, so that it does not take another size every time.
            let part = (PATIENCE / time * 8.0).floor().max(1.0) / 8.0;
            (o.width, o.height) = ((o.width as f32 * part) as u32, (o.height as f32 * part) as u32);
        }
        o
    }

    /// Render the viewport picture, if anything it shows has changed.
    fn draw_view(&mut self, ctx: &Context, pose: &Pose, mut o: Options) -> Result<Option<TextureId>, String> {
        if graphics::leaves_out("view") {
            return Ok(None);
        }
        o.supersample &= !graphics::leaves_out("fine");
        // As many pictures as fit in a short wait, a shorter one while dragging.
        let patience = if self.playing || !self.soft_view || !self.project.view.blur.is_on() { 0.0 } else if self.busy { 60.0 } else { 300.0 };
        let cost = self.picture_time + self.stats.triangles as f32 / 500_000.0;
        let most = ((patience / cost) as usize).min(32);
        let most = if most < 6 { 1 } else { most.next_power_of_two().min(32) };
        let still = self.drawn.as_ref().is_some_and(|(p, q, _)| q == pose && *p == self.project);
        let resized = self.drawn.as_ref().is_some_and(|d| (d.2.0, d.2.1) != (o.width, o.height));
        if resized || (!still && self.drawn.is_some()) {
            self.changed = Instant::now();
        }
        // Where shadows, mirrors and glass take long, they wait until all is still.
        let slow = self.renderer.ray_time(&o) > 250.0;
        let most = if slow { 1 } else { most };
        let plain = slow && self.drawn.is_some() && (self.playing || self.busy || self.changed.elapsed() < SETTLED);
        if plain {
            ctx.request_repaint_after(SETTLED);
        }
        o.supersample = o.supersample && self.fine_fits(&o, most > 1);
        let key = (o.width, o.height, o.supersample, most, plain);
        let same = still && self.drawn.as_ref().is_some_and(|d| d.2 == key);
        if !same {
            if graphics::trial().is_some() {
                graphics::note(&format!("large picture {}x{}, fine {}, memory {:?} MB", o.width, o.height, o.supersample, graphics::memory().map(|m| (m.size >> 20, m.used >> 20))));
            }
            let began = Instant::now();
            self.renderer.plain = plain;
            self.renderer.patience = PATIENCE;
            let full = o;
            o = self.quick_enough(full);
            self.stats = if most > 1 { self.renderer.render_blurred(&self.project, pose, &o, most)? } else { self.renderer.render(&self.project, pose, &o)? };
            if self.stats.too_slow {
                // Now it is known how slow, so take what it can do.
                self.renderer.patience = (PATIENCE - began.elapsed().as_secs_f32() * 1000.0).max(PATIENCE * 0.3);
                self.stats = self.renderer.render(&self.project, pose, &self.quick_enough(full))?;
            }
            if self.stats.too_slow {
                // Far too slow in any size, so the picture goes without.
                self.renderer.plain = true;
                self.stats = Stats { too_slow: true, ..self.renderer.render(&self.project, pose, &full)? };
            }
            // Averaged, so that one slow picture does not make it flicker.
            self.picture_time += (began.elapsed().as_secs_f32() * 1000.0 / most as f32 - self.picture_time) * 0.3;
            self.drawn = (!self.stats.preparing).then(|| (self.project.clone(), pose.clone(), key));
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
                    e if music::FILES.contains(&e) => {
                        self.project.view.audio_file = path.to_string_lossy().into_owned();
                        self.project.music.start = 0.0;
                        self.tab = Tab::Music;
                    }
                    "obj" | "stl" => self.focused(|app| app.import_mesh(path)),
                    _ => self.leave(After::Open(path)),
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
            self.leave(After::Choose);
        }
        if pressed(M::COMMAND, Key::N) {
            self.leave(After::New);
        }
        if pressed(M::COMMAND, Key::W) {
            self.leave(After::Close);
        }
        if pressed(M::COMMAND, Key::Comma) {
            self.open_settings(ctx);
        }
        if pressed(M::COMMAND, Key::E) {
            self.open_export();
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

    fn set_theme(&mut self, ctx: &Context, theme: ThemePreference, name: &str) {
        ctx.set_theme(theme);
        let saved = std::fs::create_dir_all(data_dir()).map_err(|e| e.to_string()).and_then(|_| store::write(&data_dir().join("theme.txt"), name.as_bytes()));
        if let Err(e) = saved {
            self.say(format!("The theme could not be remembered: {e}"), true);
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        crate::export::go_on();
        if graphics::lost() {
            self.autosave();
            graphics::restart();
        }
        if style::follow(&ctx) {
            self.thumbs.outdate("");
        }
        self.shortcuts(&ctx);
        // A deleted main form cannot be the chosen object.
        self.object = self.object.max(*self.project.listed().start());
        self.advance(&ctx);
        let held = ctx.input(|i| i.pointer.any_down());
        self.busy = held;
        self.thumbs.begin_frame(held || self.playing);

        let bar = |fill| Frame::new().fill(fill).inner_margin(Margin::symmetric(12, 6));
        Panel::top("top").exact_size(58.0).frame(bar(look().panel)).show(ui, |ui| self.top_bar(ui));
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
        self.settings_window(&ctx);
        self.start_window(&ctx);
        self.ask_window(&ctx);
        self.delete_window(&ctx);
        self.guard_exit(&ctx);

        self.project.sanitize();
        // One undo step per finished gesture, not per mouse movement.
        if !held && !ctx.egui_wants_keyboard_input() {
            self.commit();
            self.learn();
        }
        if self.autosaved.at.elapsed() > self.autosaved.wait {
            self.autosave();
        }
        if self.starting.as_mut().is_some_and(|s| {
            s.1 += 1;
            s.1 > 5
        }) {
            self.starting = None;
        } else if self.starting.is_some() {
            ctx.request_repaint();
        }
        let title = format!("{}{} - IFS Animator", if self.unsaved() { "*" } else { "" }, self.name());
        if title != self.title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.title = title;
        }
        if let Ok(mut latest) = LATEST.lock()
            && latest.as_ref().is_none_or(|(p, f)| *f != self.path || *p != self.project)
        {
            *latest = Some((self.project.clone(), self.path.clone()));
        }
        if graphics::lost() {
            self.autosave();
            graphics::restart();
        }
        if graphics::resize_failed()
            && let Some(mut c) = frame.wgpu_surface_config()
        {
            // The window is painted right after this, and sized anew before that if
            // anything about it has changed. Zero and one mean the same here.
            crate::export::hold_back();
            c.desired_maximum_frame_latency = Some(if c.desired_maximum_frame_latency == Some(1) { 0 } else { 1 });
            frame.set_wgpu_surface_config(c);
        }
        if graphics::trial().is_some() {
            graphics::trial_step();
            ctx.request_repaint();
        }
        #[cfg(debug_assertions)]
        {
            self.leaving |= self.script.after_frame(&ctx, &self.state.device);
        }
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
            job.cancel();
            // A moment to clean up what is half finished.
            let began = Instant::now();
            let most = Duration::from_secs(if job.finishing() { 60 } else { 4 });
            while job.result.lock().is_ok_and(|r| r.is_none()) && began.elapsed() < most {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ifs-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn named(size: f32) -> Project {
        let mut p = Project::default();
        p.shape.size_x = size;
        p
    }

    #[test]
    fn recovered_work_keeps_its_own_name() {
        let dir = folder("recovery");
        let (a, b) = (named(1.5), named(2.5));
        let (at, bt) = (dir.join("a.ifs"), dir.join("b.ifs"));
        let mut kept = Kept::new(Project::default());
        kept.update(&dir, &a, Some(&at)).unwrap();
        assert_eq!(Recovery::load(&dir), Some((a.clone(), Some(at.clone()))));
        // Saved under another name without a change.
        kept.update(&dir, &a, Some(&bt)).unwrap();
        assert_eq!(Recovery::load(&dir), Some((a.clone(), Some(bt.clone()))));
        // It cannot be written: the old pair stays together, and it tries again.
        let file = dir.join("recovery.json");
        std::fs::rename(&file, dir.join("aside")).unwrap();
        std::fs::create_dir(&file).unwrap();
        assert!(kept.update(&dir, &b, Some(&at)).is_err());
        assert!(kept.wait > Kept::PAUSE);
        std::fs::remove_dir(&file).unwrap();
        std::fs::rename(dir.join("aside"), &file).unwrap();
        assert_eq!(Recovery::load(&dir), Some((a, Some(bt))));
        kept.update(&dir, &b, Some(&at)).unwrap();
        assert_eq!((Recovery::load(&dir), kept.wait), (Some((b, Some(at))), Kept::PAUSE));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn work_of_older_versions_gets_a_name_only_if_it_fits() {
        let dir = folder("older");
        let (a, b) = (named(1.5), named(2.5));
        let file = dir.join("b.ifs");
        b.save(&file).unwrap();
        a.save(&dir.join("autosave.json")).unwrap();
        std::fs::write(dir.join("settings.json"), serde_json::to_string(&Settings { last: Some(file.clone()), ..Settings::default() }).unwrap()).unwrap();
        assert_eq!(Recovery::load(&dir), Some((a, None)));
        b.save(&dir.join("autosave.json")).unwrap();
        assert_eq!(Recovery::load(&dir), Some((b, Some(file))));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn versions_of_one_second_are_all_kept() {
        let dir = folder("versions");
        for n in 0..VERSIONS_KEPT + 3 {
            keep_version(&dir, &named(1.0 + n as f32 * 0.1)).unwrap();
        }
        let all = versions_in(&dir);
        assert_eq!(all.len(), VERSIONS_KEPT);
        assert_eq!(Project::load(&all[0]).unwrap(), named(1.0 + (VERSIONS_KEPT + 2) as f32 * 0.1));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
