//! Stills, image sequences, GIF and video. Runs on its own thread with its own
//! renderer, so the editor stays responsive.

use crate::kept::{self, Keep, Kept};
use crate::project::Project;
use crate::render::{Gpu, Image, Options, PendingImage, Renderer};
use crate::store::{Draft, Move, Workshop};
use crate::timeline;
use rayon::prelude::*;
use std::collections::VecDeque;
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering::{Relaxed, SeqCst}};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    H264,
    H265,
    Webm,
    ProRes,
    Gif,
    Sequence,
}

impl Format {
    pub const ALL: [Format; 6] = [Format::H264, Format::H265, Format::Webm, Format::ProRes, Format::Gif, Format::Sequence];

    pub fn label(self) -> &'static str {
        match self {
            Format::H264 => "MP4 (H.264)",
            Format::H265 => "MP4 (H.265)",
            Format::Webm => "WebM (VP9)",
            Format::ProRes => "MOV (ProRes 4444)",
            Format::Gif => "Animated GIF",
            Format::Sequence => "PNG sequence",
        }
    }
    pub fn extension(self) -> &'static str {
        match self {
            Format::H264 | Format::H265 => "mp4",
            Format::Webm => "webm",
            Format::ProRes => "mov",
            Format::Gif => "gif",
            Format::Sequence => "png",
        }
    }
    pub fn needs_ffmpeg(self) -> bool {
        !matches!(self, Format::Gif | Format::Sequence)
    }
    pub fn supports_alpha(self) -> bool {
        matches!(self, Format::Webm | Format::ProRes | Format::Sequence | Format::Gif)
    }
}

#[derive(Clone)]
pub struct Job {
    pub project: Project,
    pub format: Format,
    /// Output file, or the folder for an image sequence.
    pub path: PathBuf,
    /// Inclusive frame range.
    pub start: u32,
    pub end: u32,
    pub replace: Replace,
    /// Where finished frames stay until all are done.
    pub keep: Option<Keep>,
}

/// Which files an export may take the place of.
#[derive(Clone, Debug, PartialEq)]
pub enum Replace {
    Any,
    /// Those of these frames, in order, as found by [`in_the_way`]. A single
    /// file counts as its first frame.
    These(Vec<u32>),
}

impl Replace {
    fn allows(&self, frame: u32) -> bool {
        match self {
            Replace::Any => true,
            Replace::These(frames) => frames.binary_search(&frame).is_ok(),
        }
    }
}

#[derive(Default)]
pub struct Progress {
    pub done: AtomicU32,
    pub total: AtomicU32,
    /// Smooth edges had to be left out. See [`COARSER`].
    pub coarser: AtomicBool,
    /// Frames found from an earlier export that was stopped.
    pub found: AtomicU32,
    /// Frames that stay, should this one be stopped.
    pub kept: AtomicU32,
    /// Frames from before that were damaged, and so are drawn again.
    pub damaged: AtomicU32,
    /// Why finished frames cannot be kept, as soon as that is known.
    pub trouble: Mutex<Option<String>>,
    /// Whether it goes on, is cancelled, or is past cancelling.
    phase: AtomicU8,
    /// Set once, when the job ends.
    pub result: Mutex<Option<Result<String, String>>>,
}

impl Progress {
    const CANCELLED: u8 = 1;
    const FINISHING: u8 = 2;

    /// Stop it, unless its files are being put in place already. If this gives
    /// true, no file is touched.
    pub fn cancel(&self) -> bool {
        self.settle(Self::CANCELLED)
    }

    /// Whether it is too late to cancel.
    pub fn finishing(&self) -> bool {
        self.phase.load(SeqCst) == Self::FINISHING
    }

    /// Only the first of the two decisions counts.
    fn settle(&self, phase: u8) -> bool {
        self.phase.compare_exchange(0, phase, SeqCst, SeqCst).is_ok() || self.phase.load(SeqCst) == phase
    }

    /// What to tell if finished frames cannot be kept.
    pub fn warning(&self) -> Option<String> {
        let why = self.trouble.lock().unwrap_or_else(|e| e.into_inner()).clone()?;
        Some(format!("Finished frames cannot be kept, so this export starts from the beginning if it is stopped: {why}"))
    }

    fn go_on(&self) -> Result<(), String> {
        if self.phase.load(SeqCst) == Self::CANCELLED { Err("cancelled".into()) } else { Ok(()) }
    }

    fn finish(&self) -> Result<(), String> {
        if self.settle(Self::FINISHING) { Ok(()) } else { Err("cancelled".into()) }
    }
}

/// Held while an export sends work to the graphics card.
static TURN: Mutex<()> = Mutex::new(());
/// Until when exports have to wait.
static HOLD: Mutex<Option<Instant>> = Mutex::new(None);

/// Have exports send nothing to the graphics card for a moment, as the window
/// can only change its size while the card is idle. Never for long, as a window
/// that is out of sight may not come around to [`go_on`].
pub fn hold_back() {
    *HOLD.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now() + Duration::from_secs(1));
    // What is being sent just now is let through.
    drop(TURN.lock());
}

pub fn go_on() {
    *HOLD.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// Waits if the window needs the graphics card for itself.
pub fn turn() -> MutexGuard<'static, ()> {
    loop {
        let turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        if HOLD.lock().unwrap_or_else(|e| e.into_inner()).is_none_or(|t| t <= Instant::now()) {
            return turn;
        }
        drop(turn);
        std::thread::sleep(Duration::from_millis(4));
    }
}

pub fn options(p: &Project) -> Options {
    Options {
        width: p.view.render_width as u32,
        height: p.view.render_height as u32,
        quality: p.view.render_quality,
        supersample: p.view.supersample,
        transparent: p.view.transparent_export,
        draft: false,
    }
}

/// The same for a kind of file, which may know no transparency.
pub fn options_for(p: &Project, format: Format) -> Options {
    let o = options(p);
    Options { transparent: o.transparent && format.supports_alpha(), ..o }
}

/// What to tell where [`within_memory`] had to draw more simply.
pub const COARSER: &str = "Extra smooth edges were left out, as the graphics card has too little memory for them at this size";

/// Make sure that the graphics card has the memory for the pictures of an
/// export. Gives the options to draw them with, and whether smooth edges had to
/// go. Running out would end the program, or lose the graphics card.
pub fn within_memory(r: &mut Renderer, p: &Project, pose: &timeline::Pose, o: Options) -> Result<(Options, bool), String> {
    /// More than the forms of nearly every scene take.
    const FORMS: u64 = 256 << 20;
    let pictures = if p.view.blur.is_on() { p.view.blur.samples.max(2) as usize } else { 1 };
    let fits = |m: &crate::graphics::Memory, bytes| crate::graphics::spare_for_export(m, bytes, crate::graphics::has_window());
    if crate::graphics::memory().is_none_or(|m| fits(&m, r.export_bytes(p, &o, pictures).0 + FORMS)) {
        return Ok((o, false));
    }
    // It may get tight, so draw a tiny picture to count the forms exactly.
    r.render(p, pose, &Options { width: 16, height: 16, supersample: false, ..o })?;
    r.let_go();
    let Some(m) = crate::graphics::memory() else { return Ok((o, false)) };
    crate::graphics::note(&format!("export {} x {}: {} MB on the card used, {} allowed, {} in all", o.width, o.height, m.used >> 20, m.budget >> 20, m.size >> 20));
    // What the card could spare if Windows allowed this program all of it.
    let alone = crate::graphics::Memory { budget: m.size, ..m };
    fitted(o, |o| r.export_bytes(p, o, pictures), |bytes| fits(&m, bytes), |bytes| fits(&alone, bytes))
}

fn fitted(o: Options, needs: impl Fn(&Options) -> (u64, bool), fits: impl Fn(u64) -> bool, fits_alone: impl Fn(u64) -> bool) -> Result<(Options, bool), String> {
    let (bytes, fine) = needs(&o);
    if fits(bytes) {
        return Ok((o, false));
    }
    let plain = Options { supersample: false, ..o };
    let least = needs(&plain).0;
    if fine && fits(least) {
        return Ok((plain, true));
    }
    if fits_alone(least) {
        return Err(format!("Windows leaves this program too little memory on the graphics card just now for pictures of {} x {}. Close other programs that use the card and try again, or choose a smaller size", o.width, o.height));
    }
    Err(format!("pictures of {} x {} need about {} MB on the graphics card, which is more than it can spare. Choose a smaller size", o.width, o.height, least >> 20))
}

// Otherwise one failed export would end the whole program, with all unsaved work.
const _: () = assert!(cfg!(panic = "unwind"), "build without panic = \"abort\"");

pub fn start(gpu: Arc<Gpu>, job: Job) -> Arc<Progress> {
    let progress = Arc::new(Progress::default());
    let shared = progress.clone();
    std::thread::spawn(move || {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(gpu.for_another_thread()?, &job, &shared)))
            .unwrap_or_else(|_| Err("the export stopped unexpectedly".into()));
        *shared.result.lock().unwrap() = Some(result);
    });
    progress
}

pub fn ffmpeg() -> Option<PathBuf> {
    let name = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };
    let beside = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.to_path_buf()));
    let path = std::env::var_os("PATH").unwrap_or_default();
    beside.into_iter().chain(std::env::split_paths(&path)).map(|d| d.join(name)).find(|p| p.is_file())
}

pub fn write_png(path: &Path, image: &Image) -> Result<(), String> {
    let (draft, file) = Draft::new(path)?;
    let write = move || -> Result<(), Box<dyn std::error::Error>> {
        let mut out = BufWriter::new(file);
        let mut enc = png::Encoder::new(&mut out, image.width, image.height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::Fast);
        let mut w = enc.write_header()?;
        w.write_image_data(&image.rgba)?;
        w.finish()?;
        Ok(out.flush()?)
    };
    write().map_err(|e| format!("{}: {e}", path.display()))?;
    draft.finish()
}

/// Expand `{frame}` or `{frame:04d}`, the notation the Qt version stored.
pub fn frame_name(pattern: &str, frame: u32) -> String {
    let mut name = match (pattern.find("{frame"), pattern.find('}')) {
        (Some(a), Some(b)) if b > a => {
            let width = pattern[a + 6..b].trim_matches(|c: char| !c.is_ascii_digit()).parse().unwrap_or(0usize).min(12);
            format!("{}{:0width$}{}", &pattern[..a], frame, &pattern[b + 1..])
        }
        _ => format!("{}_{frame:04}", pattern.trim_end_matches(".png")),
    };
    // A pattern names files inside the chosen folder, nothing else.
    name = name.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_");
    if !name.to_lowercase().ends_with(".png") {
        name.push_str(".png");
    }
    name
}

/// More than a day of animation, and more than anyone waits for.
const MOST_FRAMES: usize = 2_500_000;

/// The frames of an export whose files exist already.
pub fn in_the_way(job: &Job) -> Result<Vec<u32>, String> {
    let fail = |path: &Path, e: std::io::Error| format!("{}: {e}", path.display());
    if job.format != Format::Sequence {
        return Ok(if job.path.try_exists().map_err(|e| fail(&job.path, e))? { vec![job.start] } else { vec![] });
    }
    let empty = match std::fs::read_dir(&job.path) {
        Ok(mut all) => all.next().is_none(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => true,
        Err(e) => return Err(fail(&job.path, e)),
    };
    if empty || (job.end - job.start) as usize >= MOST_FRAMES {
        return Ok(vec![]);
    }
    // Ask for each one, as only the disk knows which names are the same to it.
    let there = (job.start..=job.end).into_par_iter().filter_map(|f| {
        let path = job.path.join(frame_name(&job.project.view.sequence_pattern, f));
        path.try_exists().map_err(|e| fail(&path, e)).map(|there| there.then_some(f)).transpose()
    });
    there.collect()
}

/// Which frames to draw, and for a GIF how long each is shown, in hundredths of
/// a second. A GIF shows at most 50 pictures a second, so that faster
/// animations leave some out rather than slow down.
fn schedule(format: Format, start: u32, end: u32, fps: f32) -> Vec<(u32, u16)> {
    let count = (end - start) as u64 + 1;
    if format != Format::Gif {
        return (start..=end).map(|f| (f, 0)).collect();
    }
    let fps = fps.max(0.01) as f64;
    let shown = if fps > 50.0 { ((count as f64 * 50.0 / fps).round() as u64).max(1) } else { count };
    let speed = fps.min(50.0);
    let tick = |n: u64| (n as f64 * 100.0 / speed).round() as u64;
    (0..shown)
        .map(|n| {
            let frame = if shown == count { n } else { ((n as f64 * fps / 50.0).round() as u64).min(count - 1) };
            (start + frame as u32, (tick(n + 1) - tick(n)).min(u16::MAX as u64) as u16)
        })
        .collect()
}

/// How many pictures may wait to be packed. Large ones fill the memory fast.
fn batch(p: &Project) -> usize {
    const ROOM: u64 = 256 << 20;
    let (w, h) = crate::render::output_size(&p.view, p.view.render_width as u32, p.view.render_height as u32);
    let fits = ROOM / (w as u64 * h as u64 * 4).max(1);
    rayon::current_num_threads().clamp(2, 8).min(fits.max(1) as usize)
}

/// What is done with frames besides the `sink`.
struct Way<'a> {
    /// The file or folder that is being written meanwhile.
    draft: &'a Path,
    /// Called from other threads for frames that should be kept but could not be.
    missed: &'a (dyn Fn(u32, &Image) -> Result<(), String> + Sync),
}

/// Render the frames in order, keeping one frame in flight on the GPU. Those kept
/// from an earlier export are taken from there. Gives the folder with all of
/// them, if they are kept, which the `sink` is told too.
fn frames(gpu: Arc<Gpu>, job: &Job, list: &[(u32, u16)], progress: &Progress, way: Way, mut sink: impl FnMut((u32, u16), Arc<Image>, bool) -> Result<(), String>) -> Result<Option<Kept>, String> {
    let mut renderer = Renderer::new(gpu);
    let mut opts = options_for(&job.project, job.format);
    let film = timeline::Film::of(&job.project);
    if let Some(first) = list.first() {
        let coarser;
        (opts, coarser) = within_memory(&mut renderer, &job.project, &film.pose_at(first.0), opts)?;
        progress.coarser.store(coarser, Relaxed);
    }
    let trouble = |why: String| {
        progress.trouble.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert(why);
    };
    let kept = job.keep.as_ref().and_then(|keep| Kept::open(keep, &kept::key(&job.project, &opts)).map_err(trouble).ok());
    if let Some(kept) = &kept {
        kept.working_on(way.draft);
    }
    let lost: Mutex<Option<String>> = Mutex::new(None);
    let size = crate::render::output_size(&job.project.view, opts.width, opts.height);
    enum Next {
        Drawn(PendingImage),
        Found(Image),
    }
    std::thread::scope(|s| {
        // Packing takes time, so others do it. Few may wait, as they are large.
        let (store, packs) = std::sync::mpsc::sync_channel::<(u32, Arc<Image>)>(2);
        let packs = Arc::new(Mutex::new(packs));
        for _ in 0..if kept.is_some() { batch(&job.project).min(4) } else { 0 } {
            let (packs, kept, lost, missed) = (packs.clone(), kept.as_ref().expect("just checked"), &lost, way.missed);
            s.spawn(move || {
                let next = || packs.lock().unwrap_or_else(|e| e.into_inner()).recv();
                while let Ok((frame, image)) = next() {
                    if kept.put(frame, &image) {
                        progress.kept.fetch_add(1, Relaxed);
                        continue;
                    }
                    kept.trouble().into_iter().for_each(trouble);
                    if let Err(e) = missed(frame, &image) {
                        lost.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert(e);
                    }
                }
            });
        }
        // So that `store` fails instead of waiting, should they all be gone.
        drop(packs);
        let mut pending = VecDeque::new();
        let mut deliver = |(frame, image): ((u32, u16), Next)| {
            let (image, drawn) = match image {
                Next::Drawn(image) => (Arc::new(image.finish()?), true),
                Next::Found(image) => (Arc::new(image), false),
            };
            // Even when cancelled, as it is finished.
            if drawn && kept.is_some() {
                let _ = store.send((frame.0, image.clone()));
            }
            progress.go_on()?;
            sink(frame, image, kept.is_some())?;
            progress.done.fetch_add(1, Relaxed);
            Ok::<_, String>(())
        };
        for &(frame, long) in list {
            progress.go_on()?;
            let next = match kept.as_ref().and_then(|k| k.get(frame, size)) {
                Some(image) => {
                    progress.found.fetch_add(1, Relaxed);
                    progress.kept.fetch_add(1, Relaxed);
                    Next::Found(image)
                }
                None => {
                    let damaged = kept.as_ref().is_some_and(|k| k.file(frame).is_some());
                    progress.damaged.fetch_add(damaged as u32, Relaxed);
                    let stats = renderer.render_blurred(&job.project, &film.pose_at(frame), &opts, usize::MAX)?;
                    if let Some(e) = stats.mesh_error {
                        return Err(format!("imported mesh: {e}"));
                    }
                    Next::Drawn(renderer.begin_read())
                }
            };
            pending.push_back(((frame, long), next));
            if pending.len() > 1 {
                deliver(pending.pop_front().expect("just checked"))?;
            }
        }
        pending.into_iter().try_for_each(deliver)
    })?;
    if let Some(e) = lost.into_inner().unwrap_or_else(|e| e.into_inner()) {
        return Err(e);
    }
    Ok(kept)
}

/// Run a job to completion. Returns a message describing what was written.
pub fn run(gpu: Arc<Gpu>, job: &Job, progress: &Progress) -> Result<String, String> {
    if job.end < job.start {
        return Err("the frame range is empty".into());
    }
    // The editor may listen to other songs meanwhile.
    let _song = crate::music::Hold::new(&job.project.view.audio_file);
    crate::music::ready(&job.project)?;
    if (job.end - job.start) as usize >= MOST_FRAMES {
        return Err(format!("{} frames are too many for one export; choose a part of the animation", job.end as u64 - job.start as u64 + 1));
    }
    let list = schedule(job.format, job.start, job.end, job.project.animation.fps);
    let total = list.len() as u32;
    progress.total.store(total, Relaxed);
    let kept = if job.format == Format::Sequence {
        std::fs::create_dir_all(&job.path).map_err(|e| format!("{}: {e}", job.path.display()))?;
        sequence(gpu, job, &list, progress)?
    } else {
        // Work beside the target so a failed or cancelled export never
        // destroys a file that was already there.
        let (draft, file) = Draft::new(&job.path)?;
        let kept = if job.format == Format::Gif {
            gif(gpu, job, &list, progress, draft.temporary(), file)?
        } else {
            drop(file);
            video(gpu, job, &list, progress, draft.temporary())?
        };
        progress.finish()?;
        if job.replace.allows(job.start) { draft.finish()? } else { draft.finish_new()? }
        kept
    };
    let mut remark = if progress.coarser.load(Relaxed) { format!(". {COARSER}") } else { String::new() };
    let found = progress.found.load(Relaxed);
    if found > 0 {
        remark = format!(", {found} of them from before{remark}");
    }
    let damaged = progress.damaged.load(Relaxed);
    if damaged > 0 {
        remark += &format!(". {damaged} from before were damaged and drawn again");
    }
    if let Some(e) = &*progress.trouble.lock().unwrap_or_else(|e| e.into_inner()) {
        remark += &format!(". Finished frames could not be kept meanwhile: {e}");
    }
    if let Some(kept) = kept {
        kept.finish(job.start, job.end);
    }
    Ok(format!("{total} frames written to {}{remark}", job.path.display()))
}

fn sequence(gpu: Arc<Gpu>, job: &Job, list: &[(u32, u16)], progress: &Progress) -> Result<Option<Kept>, String> {
    let batch = batch(&job.project);
    // Set aside until all are there, so that a cancelled export never leaves
    // old and new pictures mixed.
    let shop = Workshop::new(&job.path)?;
    let name = |f: u32| frame_name(&job.project.view.sequence_pattern, f);
    let mut waiting: Vec<(u32, Arc<Image>)> = Vec::new();
    let write = |batch: &mut Vec<(u32, Arc<Image>)>| {
        batch
            .par_iter()
            .try_for_each(|(f, image)| write_png(&shop.path().join(name(*f)), image))
            .map(|_| batch.clear())
    };
    let missed = |f: u32, image: &Image| write_png(&shop.path().join(name(f)), image);
    let kept = frames(gpu, job, list, progress, Way { draft: shop.path(), missed: &missed }, |(frame, _), image, kept| {
        // It is packed once to be kept, which will do for this as well.
        if !kept {
            waiting.push((frame, image));
        }
        if waiting.len() >= batch { write(&mut waiting) } else { Ok(()) }
    })?;
    write(&mut waiting)?;
    if let Some(kept) = &kept {
        list.par_iter().try_for_each(|(f, _)| {
            progress.go_on()?;
            let to = shop.path().join(name(*f));
            if to.exists() {
                return Ok(());
            }
            let from = kept.file(*f).ok_or_else(|| format!("{}: frame {f} has disappeared", job.path.display()))?;
            // The same file under two names needs no room. Not every disk can do that.
            std::fs::hard_link(&from, &to).or_else(|_| std::fs::copy(&from, &to).map(drop)).map_err(|e| format!("{}: {e}", to.display()))
        })?;
    }
    progress.finish()?;
    let moves: Vec<Move> = list.iter().map(|(f, _)| Move { from: shop.path().join(name(*f)), to: job.path.join(name(*f)), replace: job.replace.allows(*f) }).collect();
    shop.publish(&moves)?;
    Ok(kept)
}

fn gif(gpu: Arc<Gpu>, job: &Job, list: &[(u32, u16)], progress: &Progress, path: &Path, file: std::fs::File) -> Result<Option<Kept>, String> {
    let fail = |e: gif::EncodingError| e.to_string();
    let mut encoder: Option<gif::Encoder<BufWriter<std::fs::File>>> = None;
    let batch = batch(&job.project);
    let mut waiting: Vec<(u16, Image)> = Vec::new();
    let mut file = Some(file);
    let mut flush = |waiting: &mut Vec<(u16, Image)>| -> Result<(), String> {
        let encoded: Vec<gif::Frame> = waiting
            .par_drain(..)
            .map(|(long, mut image)| {
                let mut frame = gif::Frame::from_rgba_speed(image.width as u16, image.height as u16, &mut image.rgba, 10);
                frame.delay = long;
                frame.dispose = gif::DisposalMethod::Background;
                frame
            })
            .collect();
        for frame in encoded {
            if encoder.is_none() {
                let mut e = gif::Encoder::new(BufWriter::new(file.take().expect("only once")), frame.width, frame.height, &[]).map_err(fail)?;
                e.set_repeat(gif::Repeat::Infinite).map_err(fail)?;
                encoder = Some(e);
            }
            encoder.as_mut().expect("created above").write_frame(&frame).map_err(fail)?;
        }
        Ok(())
    };
    let kept = frames(gpu, job, list, progress, Way { draft: path, missed: &|_, _| Ok(()) }, |(_, long), image, _| {
        waiting.push((long, Arc::unwrap_or_clone(image)));
        if waiting.len() >= batch { flush(&mut waiting) } else { Ok(()) }
    })?;
    flush(&mut waiting)?;
    // Dropping it would hide a full disk.
    let encoder = encoder.ok_or("there were no frames")?;
    encoder.into_inner().map_err(fail)?.flush().map_err(|e| e.to_string())?;
    Ok(kept)
}

fn video(gpu: Arc<Gpu>, job: &Job, list: &[(u32, u16)], progress: &Progress, path: &Path) -> Result<Option<Kept>, String> {
    let exe = ffmpeg().ok_or("video export needs ffmpeg. Install it, or put ffmpeg.exe next to this program. GIF and PNG sequence work without it.")?;
    let v = &job.project.view;
    let (w, h) = crate::render::output_size(v, v.render_width as u32, v.render_height as u32);
    let mut cmd = Command::new(exe);
    cmd.args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba"]);
    cmd.args(["-s", &format!("{w}x{h}"), "-r", &job.project.animation.fps.to_string(), "-i", "-"]);
    let audio = v.audio_file.trim();
    if !audio.is_empty() {
        if !Path::new(audio).is_file() {
            return Err(format!("the audio file {audio} was not found"));
        }
        // Silence pads short audio; -shortest then trims to the picture.
        let from = crate::music::second(&job.project.animation, job.project.music.start, job.start as f32);
        cmd.args(["-ss", &from.to_string(), "-i", audio, "-map", "0:v", "-map", "1:a", "-af", "apad", "-shortest"]);
    }
    // Chroma-subsampled formats need even dimensions.
    cmd.args(["-vf", "pad=ceil(iw/2)*2:ceil(ih/2)*2:color=black@0,scale=out_color_matrix=bt709:out_range=tv"]);
    cmd.args(["-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-color_range", "tv"]);
    match job.format {
        Format::H265 => cmd.args(["-c:v", "libx265", "-crf", "20", "-pix_fmt", "yuv420p", "-tag:v", "hvc1", "-x265-params", "log-level=error"]),
        Format::Webm => cmd.args(["-c:v", "libvpx-vp9", "-crf", "24", "-b:v", "0", "-row-mt", "1", "-pix_fmt", if v.transparent_export { "yuva420p" } else { "yuv420p" }]),
        Format::ProRes => cmd.args(["-c:v", "prores_ks", "-profile:v", "4444", "-pix_fmt", if v.transparent_export { "yuva444p10le" } else { "yuv444p10le" }]),
        _ => cmd.args(["-c:v", "libx264", "-crf", "17", "-preset", "medium", "-pix_fmt", "yuv420p"]),
    };
    if !audio.is_empty() {
        cmd.args(["-c:a", match job.format { Format::Webm => "libopus", Format::ProRes => "pcm_s16le", _ => "aac" }]);
    }
    if job.format.extension() == "mp4" {
        cmd.args(["-movflags", "+faststart"]);
    }
    cmd.arg(path).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = cmd.spawn().map_err(|e| format!("could not start ffmpeg: {e}"))?;
    let mut stderr = child.stderr.take().expect("piped");
    let log = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stderr.read_to_string(&mut text);
        text
    });
    let mut stdin = child.stdin.take().expect("piped");
    let mut broken = false;
    let rendered = frames(gpu, job, list, progress, Way { draft: path, missed: &|_, _| Ok(()) }, |_, image, _| {
        stdin.write_all(&image.rgba).map_err(|e| {
            broken = true;
            e.to_string()
        })
    });
    drop(stdin);
    if rendered.is_err() && !broken {
        let _ = child.kill();
    }
    // It may have much left to do, and can still be cancelled.
    let status = loop {
        if let Some(s) = child.try_wait().map_err(|e| e.to_string())? {
            break s;
        }
        if progress.go_on().is_err() {
            let _ = child.kill();
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    let log = log.join().unwrap_or_default();
    progress.go_on()?;
    if broken || (rendered.is_ok() && !status.success()) {
        return Err(format!("ffmpeg failed: {}", log.lines().last().unwrap_or("no details given")));
    }
    rendered
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exports_wait_while_the_window_changes_its_size() {
        hold_back();
        let began = Instant::now();
        let waits = std::thread::spawn(move || drop(turn()));
        std::thread::sleep(Duration::from_millis(100));
        assert!(!waits.is_finished());
        go_on();
        waits.join().unwrap();
        assert!(began.elapsed() < Duration::from_millis(900));
        // Not for ever, should nobody say when to go on.
        hold_back();
        drop(turn());
    }

    #[test]
    fn a_gif_lasts_as_long_as_the_animation() {
        for (fps, start, count) in [(24.0, 0, 24), (29.97, 7, 90), (50.0, 0, 50), (60.0, 0, 60), (60.0, 31, 61), (120.0, 3, 240), (240.0, 0, 1)] {
            let list = schedule(Format::Gif, start, start + count - 1, fps);
            let (long, want) = (list.iter().map(|l| l.1 as f32).sum::<f32>(), count as f32 * 100.0 / fps);
            assert!((long - want).abs() <= 1.01 || list.len() == 1, "{fps} fps: {long} for {want}");
            assert!(list.iter().all(|l| l.1 >= 2 && (start..start + count).contains(&l.0)), "{fps}");
            assert!(list.windows(2).all(|w| w[0].0 < w[1].0) && list[0].0 == start);
            assert!(fps > 50.0 || list.len() == count as usize);
        }
        assert_eq!(schedule(Format::H264, 5, 9, 120.0).len(), 5);
    }

    #[test]
    fn exports_stay_within_the_memory() {
        let o = Options { width: 3840, height: 2160, quality: 100.0, supersample: true, transparent: false, draft: false };
        let needs = |o: &Options| if o.supersample { (1800, true) } else { (450, false) };
        let with = |room: u64| fitted(o, needs, |bytes| bytes <= room, |bytes| bytes <= 420);
        assert!(with(2000).is_ok_and(|(o, coarser)| o.supersample && !coarser));
        assert!(with(1000).is_ok_and(|(o, coarser)| !o.supersample && coarser && o.width == 3840));
        assert!(!with(430).unwrap_err().contains("other programs"));
        // Another size alone may be no help when others have taken the memory.
        let busy = fitted(o, needs, |bytes| bytes <= 100, |bytes| bytes <= 1000).unwrap_err();
        assert!(busy.contains("Close other programs"), "{busy}");
        // Where they were never drawn smoother, there is nothing to leave out.
        assert!(fitted(o, |_| (1800, false), |bytes| bytes <= 1000, |bytes| bytes <= 1000).is_err());
    }

    #[test]
    fn only_the_first_decision_counts() {
        let p = Progress::default();
        assert!(p.go_on().is_ok() && p.cancel() && p.cancel());
        assert!(p.finish().is_err() && p.go_on().is_err() && !p.finishing());
        let p = Progress::default();
        assert!(p.finish().is_ok() && !p.cancel() && p.finishing() && p.go_on().is_ok());
    }

    #[test]
    fn large_pictures_do_not_pile_up() {
        let mut p = Project::default();
        (p.view.render_width, p.view.render_height) = (8192.0, 8192.0);
        assert_eq!(batch(&p), 1);
        (p.view.render_width, p.view.render_height) = (320.0, 180.0);
        assert!(batch(&p) >= 2);
    }

    #[test]
    fn sequence_names() {
        assert_eq!(frame_name("frame_{frame:04d}.png", 7), "frame_0007.png");
        assert_eq!(frame_name("a{frame}", 12), "a12.png");
        assert_eq!(frame_name("shot.png", 3), "shot_0003.png");
        assert_eq!(frame_name("../x/{frame:02d}.png", 3), ".._x_03.png");
    }
}
