//! Stills, image sequences, GIF and video. Runs on its own thread with its own
//! renderer, so the editor stays responsive.

use crate::project::Project;
use crate::render::{Gpu, Image, Options, Renderer};
use crate::store::{Draft, Workshop};
use crate::timeline;
use rayon::prelude::*;
use std::collections::VecDeque;
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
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
}

#[derive(Default)]
pub struct Progress {
    pub done: AtomicU32,
    pub total: AtomicU32,
    pub cancel: AtomicBool,
    /// Set once, when the job ends.
    pub result: Mutex<Option<Result<String, String>>>,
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

// Otherwise one failed export would end the whole program, with all unsaved work.
const _: () = assert!(cfg!(panic = "unwind"), "build without panic = \"abort\"");

pub fn start(gpu: Arc<Gpu>, job: Job) -> Arc<Progress> {
    let progress = Arc::new(Progress::default());
    let shared = progress.clone();
    std::thread::spawn(move || {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(gpu, &job, &shared)))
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

/// Names of the files an image sequence consists of that exist already.
pub fn in_the_way(job: &Job) -> usize {
    if job.format != Format::Sequence {
        return 0;
    }
    let there: std::collections::HashSet<_> = std::fs::read_dir(&job.path).into_iter().flatten().flatten().map(|e| e.file_name()).collect();
    if there.is_empty() || (job.end - job.start) as usize >= MOST_FRAMES {
        return 0;
    }
    (job.start..=job.end).filter(|f| there.contains(std::ffi::OsStr::new(&frame_name(&job.project.view.sequence_pattern, *f)))).count()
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

/// Render the frames in order, keeping one frame in flight on the GPU.
fn frames(gpu: Arc<Gpu>, job: &Job, list: &[(u32, u16)], progress: &Progress, mut sink: impl FnMut((u32, u16), Image) -> Result<(), String>) -> Result<(), String> {
    let mut renderer = Renderer::new(gpu);
    let mut opts = options(&job.project);
    opts.transparent &= job.format.supports_alpha();
    let mut pending = VecDeque::new();
    let mut deliver = |(frame, image): ((u32, u16), crate::render::PendingImage)| {
        sink(frame, image.finish()?)?;
        progress.done.fetch_add(1, Relaxed);
        Ok::<_, String>(())
    };
    for &(frame, long) in list {
        if progress.cancel.load(Relaxed) {
            return Err("cancelled".into());
        }
        let stats = renderer.render_blurred(&job.project, &timeline::pose_at(&job.project, frame), &opts, usize::MAX)?;
        if let Some(e) = stats.mesh_error {
            return Err(format!("imported mesh: {e}"));
        }
        pending.push_back(((frame, long), renderer.begin_read()));
        if pending.len() > 1 {
            deliver(pending.pop_front().expect("just checked"))?;
        }
    }
    pending.into_iter().try_for_each(deliver)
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
    if job.format == Format::Sequence {
        std::fs::create_dir_all(&job.path).map_err(|e| format!("{}: {e}", job.path.display()))?;
        sequence(gpu, job, &list, progress)?;
    } else {
        // Work beside the target so a failed or cancelled export never
        // destroys a file that was already there.
        let (draft, file) = Draft::new(&job.path)?;
        if job.format == Format::Gif {
            gif(gpu, job, &list, progress, file)?;
        } else {
            drop(file);
            video(gpu, job, &list, progress, draft.temporary())?;
        }
        draft.finish()?;
    }
    Ok(format!("{total} frames written to {}", job.path.display()))
}

fn sequence(gpu: Arc<Gpu>, job: &Job, list: &[(u32, u16)], progress: &Progress) -> Result<(), String> {
    let batch = batch(&job.project);
    // Set aside until all are there, so that a cancelled export never leaves
    // old and new pictures mixed.
    let shop = Workshop::new(&job.path)?;
    let name = |f: u32| frame_name(&job.project.view.sequence_pattern, f);
    let mut waiting: Vec<(u32, Image)> = Vec::new();
    let write = |batch: &mut Vec<(u32, Image)>| {
        batch
            .par_iter()
            .try_for_each(|(f, image)| write_png(&shop.path().join(name(*f)), image))
            .map(|_| batch.clear())
    };
    frames(gpu, job, list, progress, |(frame, _), image| {
        waiting.push((frame, image));
        if waiting.len() >= batch { write(&mut waiting) } else { Ok(()) }
    })?;
    write(&mut waiting)?;
    list.iter().try_for_each(|(f, _)| {
        let to = job.path.join(name(*f));
        std::fs::rename(shop.path().join(name(*f)), &to).map_err(|e| format!("{}: {e}", to.display()))
    })
}

fn gif(gpu: Arc<Gpu>, job: &Job, list: &[(u32, u16)], progress: &Progress, file: std::fs::File) -> Result<(), String> {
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
    frames(gpu, job, list, progress, |(_, long), image| {
        waiting.push((long, image));
        if waiting.len() >= batch { flush(&mut waiting) } else { Ok(()) }
    })?;
    flush(&mut waiting)?;
    // Dropping it would hide a full disk.
    let encoder = encoder.ok_or("there were no frames")?;
    encoder.into_inner().map_err(fail)?.flush().map_err(|e| e.to_string())
}

fn video(gpu: Arc<Gpu>, job: &Job, list: &[(u32, u16)], progress: &Progress, path: &Path) -> Result<(), String> {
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
    let rendered = frames(gpu, job, list, progress, |_, image| {
        stdin.write_all(&image.rgba).map_err(|e| {
            broken = true;
            e.to_string()
        })
    });
    drop(stdin);
    if rendered.is_err() && !broken {
        let _ = child.kill();
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    let log = log.join().unwrap_or_default();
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
