//! Which graphics system to use. Some drivers crash instead of reporting an
//! error, and nothing inside a program can recover from that. So each system is
//! first tried in a process of its own, and one that crashed is not used again.

use crate::store;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::sync::{Mutex, OnceLock, RwLock};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum System {
    Vulkan,
    DirectX,
    OpenGl,
    Metal,
    /// No graphics card at all: the processor draws.
    Software,
}

/// In the order they are tried. On Windows, DirectX drivers are the ones every
/// other program uses, while some for Vulkan crash as soon as they are loaded.
#[cfg(windows)]
pub const ALL: &[System] = &[System::DirectX, System::Vulkan, System::OpenGl, System::Software];
#[cfg(target_os = "macos")]
pub const ALL: &[System] = &[System::Metal];
#[cfg(not(any(windows, target_os = "macos")))]
pub const ALL: &[System] = &[System::Vulkan, System::OpenGl, System::Software];

/// The argument with which a program tests one system and ends.
pub const CHECK: &str = "--check-graphics";

impl System {
    pub fn label(self) -> &'static str {
        match self {
            System::Vulkan => "Vulkan",
            System::DirectX => "DirectX 12",
            System::OpenGl => "OpenGL",
            System::Metal => "Metal",
            System::Software => "Without a graphics card (slow)",
        }
    }

    fn code(self) -> &'static str {
        match self {
            System::Vulkan => "vulkan",
            System::DirectX => "dx12",
            System::OpenGl => "opengl",
            System::Metal => "metal",
            System::Software => "software",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim().to_lowercase();
        let code = match text.as_str() {
            "gl" => "opengl",
            "directx" => "dx12",
            other => other,
        };
        ALL.iter().copied().find(|s| s.code() == code)
    }

    pub fn backends(self) -> wgpu::Backends {
        match self {
            System::Vulkan => wgpu::Backends::VULKAN,
            System::Software if cfg!(not(windows)) => wgpu::Backends::VULKAN,
            System::DirectX | System::Software => wgpu::Backends::DX12,
            System::OpenGl => wgpu::Backends::GL,
            System::Metal => wgpu::Backends::METAL,
        }
    }
}

/// What is known about this computer.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Known {
    /// Another version of the program may fare better or worse.
    version: String,
    /// Chosen in the settings; none leaves it to the program.
    choice: Option<System>,
    works: Option<System>,
    bad: Vec<System>,
}

impl Known {
    fn load(dir: &Path) -> Self {
        std::fs::read_to_string(dir.join("graphics.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    fn save(&self, dir: &Path) {
        let _ = std::fs::create_dir_all(dir);
        let _ = store::write(&dir.join("graphics.json"), serde_json::to_string_pretty(self).unwrap_or_default().as_bytes());
    }

    /// The system to use, trying those that nothing is known about yet.
    fn settle(&mut self, version: &str, crashed: &[System], mut works: impl FnMut(System) -> bool) -> Option<System> {
        if self.version != version {
            *self = Self { version: version.into(), choice: self.choice, ..Self::default() };
        }
        for s in crashed {
            if !self.bad.contains(s) {
                self.bad.push(*s);
            }
            self.choice = self.choice.filter(|c| c != s);
            self.works = self.works.filter(|w| w != s);
        }
        if self.choice.or(self.works).is_none() {
            for s in ALL {
                if self.bad.contains(s) {
                    continue;
                }
                if works(*s) {
                    self.works = Some(*s);
                    break;
                }
                self.bad.push(*s);
            }
            if self.works.is_none() {
                // Start over next time, in case the driver was repaired.
                self.bad.clear();
            }
        }
        self.choice.or(self.works)
    }
}

/// The system chosen in the settings, if any.
pub fn choice() -> Option<System> {
    Known::load(&store::data_dir()).choice
}

pub fn choose(choice: Option<System>) {
    let dir = store::data_dir();
    let mut known = Known::load(&dir);
    if known.choice != choice {
        known.choice = choice;
        // A second chance for whatever failed before.
        known.bad.clear();
        known.works = None;
        known.save(&dir);
    }
}

static CURRENT: RwLock<Option<System>> = RwLock::new(None);

/// What this program is using, once that is settled.
pub fn current() -> Option<System> {
    *CURRENT.read().unwrap_or_else(|e| e.into_inner())
}

/// Variables that ask for a graphics system.
const WISHES: [&str; 2] = ["IFS_GRAPHICS", "WGPU_BACKEND"];

/// Settle which system to use. `program` is one that understands [`CHECK`].
/// Also gives what to tell the user, if something went wrong last time.
pub fn settle(program: &Path, wanted: Option<System>) -> (Option<System>, Option<String>) {
    if trial().is_some() {
        *CURRENT.write().unwrap_or_else(|e| e.into_inner()) = wanted;
        return (wanted, None);
    }
    let dir = store::data_dir();
    let crashed = crashes(&dir);
    let wanted = wanted.or_else(|| WISHES.iter().find_map(|v| System::parse(&std::env::var(v).ok()?)));
    let old = Known::load(&dir);
    let mut known = old.clone();
    let found = match wanted {
        Some(w) if crashed.is_empty() => Some(w),
        _ => {
            let found = known.settle(env!("CARGO_PKG_VERSION"), &crashed, |s| check(program, s));
            if known != old {
                known.save(&dir);
            }
            wanted.or(found)
        }
    };
    if let Some(s) = found {
        *CURRENT.write().unwrap_or_else(|e| e.into_inner()) = Some(s);
    }
    watch_for_crashes(false);
    let news = crashed.first().zip(found).filter(|(c, f)| *c != f).map(|(c, f)| {
        format!("The graphics card had trouble with {}, so the program now uses {}. You can change this in Settings.", c.label(), f.label())
    });
    (found, news)
}

/// Try a system in a process of its own.
fn check(program: &Path, system: System) -> bool {
    wait(quiet(program, system)).is_some_and(|s| s.success())
}

fn quiet(program: &Path, system: System) -> Command {
    let mut cmd = Command::new(program);
    cmd.args([CHECK, system.code()]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd
}

/// None if it could not be started or did not end in time.
fn wait(mut cmd: Command) -> Option<std::process::ExitStatus> {
    let mut child = cmd.spawn().ok()?;
    let began = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status),
            Ok(None) if began.elapsed() < Duration::from_secs(60) => std::thread::sleep(Duration::from_millis(15)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

/// The other side of [`check`]: draw what the window draws, and look at it.
pub fn run_check(system: &str) -> Result<(), String> {
    use crate::render::{Gpu, Options, Renderer};
    use crate::{presets::starter, timeline::pose_at};
    watch_for_crashes(true);
    record(None);
    let system = System::parse(system).ok_or("unknown graphics system")?;
    #[cfg(debug_assertions)]
    if std::env::var("IFS_GRAPHICS_FAIL").is_ok_and(|v| v.split(',').any(|v| System::parse(v) == Some(system))) {
        crash();
    }
    let step = |what: &str| note(&format!("trying: {what}"));
    step("open");
    let gpu = Gpu::headless(Some(system))?;
    let draw = |r: &mut Renderer, scene: &str, width, height, supersample| {
        let p = starter(scene).ok_or("no scene to draw")?;
        r.render(&p, &pose_at(&p, 0), &Options { width, height, quality: 100.0, supersample, transparent: true, draft: true })?;
        if lost() { Err("the graphics card was reset".to_owned()) } else { Ok(()) }
    };
    let mut r = Renderer::new(gpu.clone());
    step("a small picture");
    draw(&mut r, "Golden Spiral", 64, 64, false)?;
    let seen = r.read()?.rgba.as_chunks::<4>().0.iter().filter(|c| c[3] > 100).count();
    if !(40..4090).contains(&seen) {
        return Err("the picture is wrong".into());
    }
    if system != System::Software {
        step("a picture as large as the window");
        draw(&mut r, "Golden Spiral", 1280, 720, true)?;
        r.read()?;
        step("glowing lines");
        draw(&mut r, "Symmetry Burst", 1280, 720, true)?;
        r.read()?;
        step("many pictures in a row");
        let mut small = Renderer::new(gpu);
        for scene in crate::presets::STARTERS.iter().take(12) {
            draw(&mut small, scene.name, 176, 128, true)?;
            draw(&mut r, "Default Cube", 1280, 720, true)?;
        }
        small.read()?;
        r.read()?;
    }
    note("everything works");
    Ok(())
}

/// Try every system and say in detail how it went, to find out what is wrong
/// on a computer.
pub fn report(program: &Path) -> String {
    let mut text = format!("IFS Animator {}\n", env!("CARGO_PKG_VERSION"));
    for s in ALL {
        let began = Instant::now();
        let mut cmd = quiet(program, *s);
        // To a file, as a pipe that nobody empties can fill up.
        let path = std::env::temp_dir().join(format!("ifs-report-{}-{}.txt", std::process::id(), s.code()));
        let end = std::fs::File::create(&path).ok().and_then(|f| {
            cmd.stderr(f.try_clone().ok()?).stdout(f);
            wait(cmd)
        });
        let said = std::fs::read_to_string(&path).unwrap_or_default();
        let _ = std::fs::remove_file(&path);
        let end = match end {
            Some(e) if e.success() => "works".to_owned(),
            Some(e) => format!("FAILED, {e}"),
            None => "FAILED, it never ended".into(),
        };
        text += &format!("\n== {}: {end}, {:.1} s\n{said}", s.label(), began.elapsed().as_secs_f32());
    }
    let editor = program.with_file_name("ifs-animator.exe");
    if cfg!(windows) && editor.exists() {
        text += &window_report(&editor);
    }
    text
}

/// What a broken driver does.
#[cfg(debug_assertions)]
pub fn crash() -> ! {
    // SAFETY: none, on purpose. Only for trying out what happens then.
    unsafe { std::ptr::null_mut::<u8>().add(8).write_volatile(1) };
    std::process::abort()
}

#[cfg(debug_assertions)]
pub fn lose(device: &wgpu::Device) {
    use std::ffi::c_void;
    type Ask = unsafe extern "system" fn(*mut c_void, *const [u32; 4], *mut *mut c_void) -> i32;
    // SAFETY: ID3D12Device5::RemoveDevice, which is there for tests like this.
    #[cfg(windows)]
    unsafe {
        let Some(d) = device.as_hal::<wgpu::hal::api::Dx12>() else { return };
        let raw = std::ptr::from_ref(d.raw_device()).cast::<*mut c_void>().read();
        let method = |object: *mut c_void, n: usize| object.cast::<*const *const c_void>().read().add(n).read();
        let (id, mut five) = ([0x8b4f_173b_u32, 0x4b80_2fea, 0x0743_588f, 0x5db9_1a19], std::ptr::null_mut());
        if std::mem::transmute::<*const c_void, Ask>(method(raw, 0))(raw, &id, &mut five) == 0 {
            std::mem::transmute::<*const c_void, unsafe extern "system" fn(*mut c_void)>(method(five, 58))(five);
        }
    }
}

// ---- What the graphics card says ----

/// Whether to write to the console where there is no file.
static SPEAK: AtomicBool = AtomicBool::new(false);
/// Where [`note`] writes.
static BOOK: Mutex<Option<std::fs::File>> = Mutex::new(None);

/// Write down one line for whoever wants to find out what went wrong.
pub fn note(line: &str) {
    use std::io::Write;
    static LINES: AtomicU32 = AtomicU32::new(0);
    // The same complaint may come with every picture.
    if LINES.fetch_add(1, SeqCst) > 300 {
        return;
    }
    match &mut *BOOK.lock().unwrap_or_else(|e| e.into_inner()) {
        Some(f) => drop(writeln!(f, "{line}")),
        None if SPEAK.load(SeqCst) => println!("{line}"),
        None => {}
    }
}

/// Have warnings of the driver and the library around it written down.
pub fn record(file: Option<&Path>) {
    struct Listener;
    impl log::Log for Listener {
        fn enabled(&self, m: &log::Metadata) -> bool {
            m.level() <= log::Level::Warn && ["wgpu", "naga", "egui_wgpu", "eframe"].iter().any(|w| m.target().starts_with(w))
        }
        fn log(&self, r: &log::Record) {
            if self.enabled(r.metadata()) {
                note(&format!("{} {}: {}", r.level(), r.target(), r.args()));
            }
        }
        fn flush(&self) {}
    }
    if let Some(file) = file {
        let _ = file.parent().map(std::fs::create_dir_all);
        let _ = std::fs::rename(file, file.with_extension("old.log"));
        *BOOK.lock().unwrap_or_else(|e| e.into_inner()) = std::fs::File::create(file).ok();
        note(&format!("IFS Animator {}, {:?}", env!("CARGO_PKG_VERSION"), current()));
    } else {
        SPEAK.store(true, SeqCst);
    }
    if log::set_logger(&Listener).is_ok() {
        log::set_max_level(log::LevelFilter::Warn);
    }
}

static LOST: Mutex<Option<Instant>> = Mutex::new(None);
static RESIZE: AtomicBool = AtomicBool::new(false);

/// Whether the window could not take on its new size since this was last asked.
pub fn resize_failed() -> bool {
    RESIZE.swap(false, SeqCst)
}

/// Whether the graphics card was reset or ran out of memory. Nothing can be
/// drawn from then on.
pub fn lost() -> bool {
    lost_for().is_some()
}

fn lost_for() -> Option<Duration> {
    LOST.lock().unwrap_or_else(|e| e.into_inner()).map(|t| t.elapsed())
}

/// Listen for the loss of the graphics card, which is not reported otherwise,
/// and do not stumble over what follows from it.
pub fn listen(device: &wgpu::Device, about: &wgpu::AdapterInfo, wake: impl Fn() + Send + Sync + 'static) {
    let wake = std::sync::Arc::new(wake);
    let again = wake.clone();
    let l = device.limits();
    note(&format!("{} ({:?}, {:?}), driver {} {}, textures {}, buffers {} MB", about.name, about.backend, about.device_type, about.driver, about.driver_info, l.max_texture_dimension_2d, l.max_buffer_size >> 20));
    #[cfg(windows)]
    // SAFETY: only another reference to the device is taken.
    if let Some(d) = unsafe { device.as_hal::<wgpu::hal::api::Dx12>() } {
        *RAW.lock().unwrap_or_else(|e| e.into_inner()) = Some(d.raw_device().clone());
    }
    device.set_device_lost_callback(move |reason, message| {
        if matches!(reason, wgpu::DeviceLostReason::Unknown) {
            note(&format!("LOST the graphics card: {message}"));
            LOST.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Instant::now);
            wake();
        }
    });
    device.on_uncaptured_error(std::sync::Arc::new(move |e: wgpu::Error| {
        // An export kept the card busy just when the window changed its size.
        if format!("{e:?} {e}").contains("reconfiguring the Surface") {
            RESIZE.store(true, SeqCst);
            again();
        } else if !lost() {
            note(&format!("ERROR {e}"));
            panic!("{e}");
        }
    }));
}

/// The device itself, to be asked without the library around it, which may be
/// in the middle of something.
#[cfg(windows)]
static RAW: Mutex<Option<windows::Win32::Graphics::Direct3D12::ID3D12Device>> = Mutex::new(None);

/// Bytes on the graphics card.
#[derive(Clone, Copy, Debug)]
pub struct Memory {
    pub size: u64,
    /// What Windows lets this program have just now.
    pub budget: u64,
    pub used: u64,
}

/// None where that is not known.
pub fn memory() -> Option<Memory> {
    #[cfg(windows)]
    {
        use windows::Win32::Graphics::Dxgi::*;
        let device = RAW.lock().unwrap_or_else(|e| e.into_inner()).clone()?;
        let mut info = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
        // SAFETY: the card is only asked, and `info` lives through the call.
        unsafe {
            let factory: IDXGIFactory4 = CreateDXGIFactory1().ok()?;
            let card: IDXGIAdapter3 = factory.EnumAdapterByLuid(device.GetAdapterLuid()).ok()?;
            card.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut info).ok()?;
            // What Windows allows shrinks once a window is open. But a card that
            // shares the computer's memory has next to none of its own.
            let size = (card.GetDesc().ok()?.DedicatedVideoMemory as u64).max(info.Budget);
            (size > 0).then_some(Memory { size, budget: info.Budget, used: info.CurrentUsage })
        }
    }
    #[cfg(not(windows))]
    None
}

/// Whether the window can take so many more bytes. A GeForce GT 710 with 2 GB was
/// lost as soon as the program used about half of it, so stay well below. What
/// it has already it may `keep` a little longer, or the picture would flicker.
pub fn spare(m: &Memory, more: u64, keep: bool) -> bool {
    let all = m.used + more;
    all <= m.size / 100 * if keep { 45 } else { 40 } && all <= m.budget / 100 * if keep { 95 } else { 85 }
}

/// Whether an export can take so many more bytes. Without a window the same card
/// managed 1300 MB but not 1800, and with one it was fine up to 965 MB. Larger
/// cards were not measured, but have more to spare for the window.
pub fn spare_for_export(m: &Memory, more: u64, window: bool) -> bool {
    let all = m.used + more;
    let part = match window {
        true if m.size < 3 << 30 => 47,
        true => 65,
        false => 75,
    };
    all <= m.size / 100 * part && all <= m.budget
}

/// Whether this program has a window.
pub fn has_window() -> bool {
    BEGAN.get().is_some()
}

/// Have Windows keep track of what the graphics card is doing. It costs some
/// speed, and has to be done before the card is opened.
fn keep_track() {
    #[cfg(windows)]
    {
        use windows::Win32::Graphics::Direct3D12::*;
        let mut found: Option<ID3D12DeviceRemovedExtendedDataSettings> = None;
        // SAFETY: only settings for this program.
        unsafe {
            if D3D12GetDebugInterface(&mut found).is_ok() && let Some(s) = &found {
                s.SetAutoBreadcrumbsEnablement(D3D12_DRED_ENABLEMENT_FORCED_ON);
                s.SetPageFaultEnablement(D3D12_DRED_ENABLEMENT_FORCED_ON);
            }
        }
    }
}

/// Why Windows took the graphics card away, and what it was doing.
fn why() {
    #[cfg(windows)]
    {
        use windows::Win32::Graphics::Direct3D12::*;
        use windows::core::Interface;
        const WORK: [&str; 20] = ["mark", "begin event", "end event", "draw", "draw indexed", "indirect", "compute", "copy buffer", "copy texture", "copy all", "copy tiles", "resolve", "clear colour", "clear access", "clear depth", "barrier", "bundle", "PRESENT", "query", "begin submission"];
        let Some(d) = RAW.lock().ok().and_then(|d| d.clone()) else { return };
        // SAFETY: the device is only asked, and what it lists stays while it lives.
        unsafe {
            if let Err(e) = d.GetDeviceRemovedReason() {
                note(&format!("reason: {e}"));
            }
            let Ok(all) = d.cast::<ID3D12DeviceRemovedExtendedData>() else { return };
            let Ok(found) = all.GetAutoBreadcrumbsOutput() else { return };
            let mut next = found.pHeadAutoBreadcrumbNode;
            let mut shown = 0;
            while let Some(n) = next.as_ref()
                && shown < 6
            {
                next = n.pNext;
                let (count, done) = (n.BreadcrumbCount as usize, if n.pLastBreadcrumbValue.is_null() { 0 } else { *n.pLastBreadcrumbValue as usize });
                if done >= count || n.pCommandHistory.is_null() {
                    continue;
                }
                shown += 1;
                let work = std::slice::from_raw_parts(n.pCommandHistory, count);
                let name = if n.pCommandListDebugNameW.is_null() { String::new() } else { n.pCommandListDebugNameW.to_string().unwrap_or_default() };
                let from = done.saturating_sub(12);
                let list: Vec<String> = work[from..count.min(done + 6)]
                    .iter()
                    .enumerate()
                    .map(|(i, w)| {
                        let what = WORK.get(w.0 as usize).map_or_else(|| format!("#{}", w.0), |w| (*w).to_owned());
                        if from + i == done { format!(">>> {what} <<<") } else { what }
                    })
                    .collect();
                note(&format!("unfinished list {name:?}, {done} of {count} done: {}", list.join(", ")));
            }
            if let Ok(f) = all.GetPageFaultAllocationOutput() && f.PageFaultVA != 0 {
                note(&format!("touched memory that is not there: {:#x}", f.PageFaultVA));
                for (kind, mut next) in [("there", f.pHeadExistingAllocationNode), ("freed", f.pHeadRecentFreedAllocationNode)] {
                    let mut left = 6;
                    while let Some(n) = next.as_ref() && left > 0 {
                        left -= 1;
                        next = n.pNext;
                        let name = if n.ObjectNameW.is_null() { String::new() } else { n.ObjectNameW.to_string().unwrap_or_default() };
                        note(&format!("  {kind}: {name:?}, kind {}", n.AllocationType.0));
                    }
                }
            }
        }
    }
}

/// Parts of the window to leave out, to find out which one a graphics card
/// cannot cope with. None unless this is such a trial.
pub fn trial() -> Option<&'static str> {
    static LEFT_OUT: OnceLock<Option<String>> = OnceLock::new();
    LEFT_OUT.get_or_init(|| std::env::var("IFS_TRIAL").ok()).as_deref()
}

pub fn leaves_out(part: &str) -> bool {
    trial().is_some_and(|t| t.split(',').any(|t| t == part))
}

/// Called with every picture of the window during a trial.
pub fn trial_step() {
    static FRAMES: AtomicU32 = AtomicU32::new(0);
    let n = FRAMES.fetch_add(1, SeqCst);
    if n < 4 || n.is_power_of_two() {
        note(&format!("window picture {n}"));
    }
    let long = if leaves_out("nothing") { 40 } else { 5 };
    if BEGAN.get().is_some_and(|b| b.elapsed() > Duration::from_secs(long)) {
        note("everything works");
        end(0);
    }
}

/// Open the window itself for some seconds, with one part after another left out.
fn window_report(editor: &Path) -> String {
    let mut text = String::new();
    let folder = std::env::temp_dir().join(format!("ifs-trial-{}", std::process::id()));
    for (left_out, about) in [("-", "as it is"), ("thumbs", "no small pictures"), ("view", "no large picture"), ("thumbs,view", "no pictures at all"), ("fine", "coarse large picture"), ("wait", "simple way to show pictures"), ("nothing", "with shadows, up to 40 seconds")] {
        let _ = std::fs::remove_dir_all(&folder);
        let mut cmd = Command::new(editor);
        cmd.args(["--graphics", System::DirectX.code()]).env("IFS_TRIAL", left_out).env("IFS_ANIMATOR_DATA", &folder);
        cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        let end = match wait(cmd) {
            Some(e) if e.success() => "works".to_owned(),
            Some(e) => format!("FAILED, {e}"),
            None => "FAILED, it never ended".into(),
        };
        let said = std::fs::read_to_string(folder.join("graphics.log")).unwrap_or_default();
        let said: String = said.lines().skip(2).map(|l| format!("{l}\n")).collect();
        text += &format!("\n== window, {about}: {end}\n{said}");
    }
    let _ = std::fs::remove_dir_all(&folder);
    text
}

const RESTARTS: &str = "IFS_RESTARTS";
/// The argument with which the program goes on with the work it had.
pub const CONTINUE: &str = "--continue";

/// How often the program had to start itself again.
pub fn restarts() -> u32 {
    std::env::var(RESTARTS).ok().and_then(|n| n.parse().ok()).unwrap_or(0)
}

/// Start the program again, with another graphics system unless this one has
/// worked for long.
pub fn restart() -> ! {
    static ONCE: Mutex<()> = Mutex::new(());
    let _only = ONCE.lock();
    why();
    if trial().is_some() {
        end(1);
    }
    let starting = SINCE.lock().unwrap_or_else(|e| e.into_inner()).is_some();
    let early = BEGAN.get().is_none_or(|b| b.elapsed() < Duration::from_secs(120));
    let blamed = current().filter(|_| starting || early || restarts() > 0);
    if let Some(s) = blamed {
        blame(s, "the graphics card stopped answering");
    }
    note("starting again");
    if restarts() < 5
        && let Ok(program) = std::env::current_exe()
    {
        let _ = successor(&program, std::env::args_os().skip(1), starting, blamed.is_some()).spawn();
    }
    end(1)
}

/// The command that starts the program again.
fn successor(program: &Path, mut args: impl Iterator<Item = std::ffi::OsString>, starting: bool, blamed: bool) -> Command {
    let mut cmd = Command::new(program);
    if starting {
        // Nothing was done yet, so just the same once more.
        while let Some(a) = args.next() {
            if a == "--graphics" {
                args.next();
            } else {
                cmd.arg(a);
            }
        }
    } else {
        cmd.arg(CONTINUE);
    }
    if blamed {
        // Or it would insist on what has just failed.
        WISHES.iter().for_each(|w| {
            cmd.env_remove(w);
        });
    }
    cmd.env(RESTARTS, (restarts() + 1).to_string());
    cmd
}

/// End at once. The ordinary way out unloads the graphics driver, which may
/// hang or crash while its threads are busy.
pub fn end(code: u32) -> ! {
    use std::io::Write;
    let _ = std::io::stdout().flush();
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetCurrentProcess() -> *mut std::ffi::c_void;
            fn TerminateProcess(process: *mut std::ffi::c_void, code: u32) -> i32;
        }
        // SAFETY: both take plain values, and nothing runs after the call.
        unsafe { TerminateProcess(GetCurrentProcess(), code) };
    }
    std::process::exit(code as i32)
}

static BEGAN: OnceLock<Instant> = OnceLock::new();
/// Since when the program is starting, while it is.
static SINCE: Mutex<Option<Instant>> = Mutex::new(None);

/// Restart the program if it hangs while starting, or cannot go on by itself
/// after the graphics card was lost.
pub fn guard() {
    if trial().is_some() {
        keep_track();
    }
    let _ = BEGAN.set(Instant::now());
    std::thread::spawn(|| {
        loop {
            std::thread::sleep(Duration::from_millis(500));
            let stuck = SINCE.lock().unwrap_or_else(|e| e.into_inner()).is_some_and(|s| s.elapsed() > Duration::from_secs(45));
            if stuck {
                note("the program hangs while starting");
            }
            if stuck || lost_for().is_some_and(|t| t > Duration::from_secs(8)) {
                restart();
            }
        }
    });
}

// ---- Knowing about crashes ----

fn blame(s: System, what: &str) {
    let _ = std::fs::write(store::data_dir().join(NOTE), format!("{}\nIFS Animator {}\n{what}\n", s.code(), env!("CARGO_PKG_VERSION")));
}

const NOTE: &str = "graphics-crash.txt";
const STARTING: &str = "graphics-starting-";

/// Exists while the program starts. If the program is gone but this is still
/// there, the start went wrong.
pub struct Starting(Option<(std::fs::File, PathBuf)>);

impl Starting {
    pub fn new() -> Self {
        *SINCE.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
        Self::within(&store::data_dir(), current())
    }

    fn within(dir: &Path, system: Option<System>) -> Self {
        let make = || {
            use std::io::Write;
            let path = dir.join(format!("{STARTING}{}-{}", system?.code(), std::process::id()));
            std::fs::create_dir_all(dir).ok()?;
            let mut file = std::fs::File::create(&path).ok()?;
            file.write_all(b"The program is starting.").ok()?;
            file.lock().ok()?;
            Some((file, path))
        };
        Self(make())
    }
}

impl Default for Starting {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Starting {
    fn drop(&mut self) {
        *SINCE.lock().unwrap_or_else(|e| e.into_inner()) = None;
        if let Some((file, path)) = self.0.take() {
            drop(file);
            let _ = std::fs::remove_file(path);
        }
    }
}

/// The systems that have crashed since this was last asked.
fn crashes(dir: &Path) -> Vec<System> {
    let mut found = vec![];
    let note = dir.join(NOTE);
    if let Ok(text) = std::fs::read_to_string(&note) {
        found.extend(text.lines().next().and_then(System::parse));
        // Kept for whoever wants to find out why.
        let _ = std::fs::rename(&note, dir.join("graphics-crash-last.txt"));
    }
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some((system, _)) = name.strip_prefix(STARTING).and_then(|r| r.split_once('-')) else { continue };
        // Locked means that program is still starting.
        let over = std::fs::File::open(entry.path()).is_ok_and(|f| f.try_lock().is_ok());
        if over && std::fs::remove_file(entry.path()).is_ok() {
            found.extend(System::parse(system));
        }
    }
    found.dedup();
    found
}

#[cfg(not(windows))]
fn watch_for_crashes(_quiet: bool) {}

/// Have Windows call [`noted`] when the program does something forbidden, which
/// safe Rust does not, so that it is the driver's doing.
#[cfg(windows)]
fn watch_for_crashes(quiet: bool) {
    use std::ffi::c_void;
    #[repr(C)]
    struct Record {
        code: u32,
        flags: u32,
        next: *mut Record,
        address: *mut c_void,
    }
    #[repr(C)]
    struct Pointers {
        record: *mut Record,
        context: *mut c_void,
    }
    type Filter = unsafe extern "system" fn(*mut Pointers) -> i32;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetUnhandledExceptionFilter(filter: Option<Filter>) -> *mut c_void;
        fn SetErrorMode(mode: u32) -> u32;
        fn GetModuleHandleExW(flags: u32, address: *const c_void, module: *mut *mut c_void) -> i32;
        fn GetModuleFileNameW(module: *mut c_void, name: *mut u16, size: u32) -> u32;
    }
    unsafe extern "system" fn noted(p: *mut Pointers) -> i32 {
        // SAFETY: Windows passes valid pointers, and only plain values are read.
        let (code, module) = unsafe {
            let r = &*(*p).record;
            let (mut module, mut name) = (std::ptr::null_mut(), [0u16; 260]);
            // FROM_ADDRESS | UNCHANGED_REFCOUNT
            let n = if GetModuleHandleExW(6, r.address, &mut module) != 0 { GetModuleFileNameW(module, name.as_mut_ptr(), 260) } else { 0 };
            (r.code, String::from_utf16_lossy(&name[..n as usize]))
        };
        if let Some(s) = current().filter(|_| code != 0xc000_00fd) {
            let file = module.rsplit('\\').next().unwrap_or_default();
            blame(s, &format!("error {code:#010x} in {file}"));
        }
        0 // Go on as usual.
    }
    unsafe extern "system" fn silent(_: *mut Pointers) -> i32 {
        1 // End without a message.
    }
    // SAFETY: both functions live as long as the program.
    unsafe {
        if quiet {
            SetErrorMode(3); // No windows about crashes.
        }
        SetUnhandledExceptionFilter(Some(if quiet { silent } else { noted }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_system_that_crashes_is_passed_over() {
        let mut k = Known::default();
        let mut tried = vec![];
        let first = ALL[0];
        assert_eq!(k.settle("1", &[], |s| { tried.push(s); s != first }), ALL.get(1).copied());
        assert_eq!(tried, ALL[..ALL.len().min(2)]);
        if ALL.len() < 3 {
            // Too few to go on.
            return;
        }
        // Known from now on, until it crashes too.
        assert_eq!(k.settle("1", &[], |_| panic!("tried again")), Some(ALL[1]));
        assert_eq!(k.settle("1", &[ALL[1]], |s| s == ALL[2]), Some(ALL[2]));
        // Another version tries everything anew.
        assert_eq!(k.settle("2", &[], |_| true), Some(first));
        // A choice counts, unless it crashed.
        k.choice = Some(ALL[1]);
        assert_eq!(k.settle("2", &[], |_| panic!("not needed")), Some(ALL[1]));
        assert_eq!(k.settle("2", &[ALL[1]], |_| true), Some(first));
        assert_eq!(k.choice, None);
        // Nothing works: left to chance, and tried again the next time.
        assert_eq!(Known::default().settle("1", &[], |_| false), None);
    }

    #[test]
    fn large_pictures_stay_within_the_card() {
        let mb = |n: u64| n << 20;
        // Measured on a card with 2 GB: 728 MB in all worked, 1000 MB did not.
        let card = |size, budget, used| Memory { size: mb(size), budget: mb(budget), used: mb(used) };
        assert!(spare(&card(2048, 1706, 173), mb(555), false));
        assert!(!spare(&card(2048, 1706, 173), mb(827), false) && !spare(&card(2048, 1706, 173), mb(827), true));
        assert!(spare(&card(8192, 7000, 173), mb(2000), false));
        // Close to the limit nothing changes, whichever way it was.
        assert!(!spare(&card(2048, 1706, 173), mb(690), false) && spare(&card(2048, 1706, 173), mb(690), true));
        // Other programs need the memory.
        assert!(!spare(&card(2048, 500, 173), mb(555), true));

        // Exports with smooth edges: Full HD, 2560x1440 and 4K.
        let [hd, qhd, uhd] = [443, 788, 1772].map(mb);
        let small = card(2007, 1706, 173);
        assert!(spare_for_export(&small, hd, true) && !spare_for_export(&small, qhd, true));
        assert!(spare_for_export(&card(2007, 1706, 50), qhd, false) && !spare_for_export(&card(2007, 1706, 50), uhd, false));
        assert!(spare_for_export(&card(4096, 3500, 173), uhd, true) && spare_for_export(&card(8192, 7300, 173), uhd, true));
        assert!(!spare_for_export(&card(8192, 1000, 173), uhd, true));
    }

    #[test]
    fn what_failed_is_not_asked_for_again() {
        let args = || ["a.ifs", "--graphics", "dx12", "--continue"].map(std::ffi::OsString::from).into_iter();
        let removed = |c: &Command| c.get_envs().filter(|e| e.1.is_none()).map(|e| e.0.to_string_lossy().into_owned()).collect::<Vec<_>>();
        let given = |c: &Command| c.get_args().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>();
        let c = successor(Path::new("a.exe"), args(), true, true);
        assert_eq!(given(&c), ["a.ifs", "--continue"]);
        assert_eq!(removed(&c), ["IFS_GRAPHICS", "WGPU_BACKEND"]);
        // It ran well for long, so it is as good as any.
        let c = successor(Path::new("a.exe"), args(), false, false);
        assert_eq!(given(&c), [CONTINUE]);
        assert!(removed(&c).is_empty());
        assert!(c.get_envs().any(|e| e.0 == RESTARTS && e.1.is_some()));
    }

    #[test]
    fn a_start_that_never_ended_is_noticed() {
        let dir = std::env::temp_dir().join(format!("ifs-starting-{}", std::process::id()));
        let s = Starting::within(&dir, Some(ALL[0]));
        assert_eq!(crashes(&dir), []);
        drop(s);
        assert_eq!(crashes(&dir), []);
        std::fs::write(dir.join(format!("{STARTING}{}-1", ALL[0].code())), "x").unwrap();
        std::fs::write(dir.join(NOTE), format!("{}\nmore", ALL[0].code())).unwrap();
        assert_eq!(crashes(&dir), [ALL[0]]);
        assert_eq!(crashes(&dir), []);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
