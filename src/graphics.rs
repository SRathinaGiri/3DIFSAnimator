//! Which graphics system to use. Some drivers crash instead of reporting an
//! error, and nothing inside a program can recover from that. So each system is
//! first tried in a process of its own, and one that crashed is not used again.

use crate::store;
use eframe::wgpu;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::RwLock;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum System {
    Vulkan,
    DirectX,
    OpenGl,
    Metal,
    /// No graphics card at all: Windows draws with the processor.
    Software,
}

/// In the order they are tried. On Windows, DirectX drivers are the ones every
/// other program uses, while some for Vulkan crash as soon as they are loaded.
#[cfg(windows)]
pub const ALL: &[System] = &[System::DirectX, System::Vulkan, System::OpenGl, System::Software];
#[cfg(target_os = "macos")]
pub const ALL: &[System] = &[System::Metal];
#[cfg(not(any(windows, target_os = "macos")))]
pub const ALL: &[System] = &[System::Vulkan, System::OpenGl];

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

/// Settle which system to use. `program` is one that understands [`CHECK`].
/// Also gives what to tell the user, if something went wrong last time.
pub fn settle(program: &Path, wanted: Option<System>) -> (Option<System>, Option<String>) {
    let dir = store::data_dir();
    let crashed = crashes(&dir);
    let wanted = wanted.or_else(|| ["IFS_GRAPHICS", "WGPU_BACKEND"].iter().find_map(|v| System::parse(&std::env::var(v).ok()?)));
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
        format!("The graphics driver stopped the program last time while using {}. It now uses {}. You can change this in Settings.", c.label(), f.label())
    });
    (found, news)
}

/// Try a system in a process of its own.
fn check(program: &Path, system: System) -> bool {
    let mut cmd = Command::new(program);
    cmd.args([CHECK, system.code()]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let Ok(mut child) = cmd.spawn() else { return false };
    let began = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) if began.elapsed() < Duration::from_secs(90) => std::thread::sleep(Duration::from_millis(15)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

/// The other side of [`check`]: draw a small scene and look at it.
pub fn run_check(system: &str) -> Result<(), String> {
    watch_for_crashes(true);
    let system = System::parse(system).ok_or("unknown graphics system")?;
    #[cfg(debug_assertions)]
    if std::env::var("IFS_GRAPHICS_FAIL").is_ok_and(|v| v.split(',').any(|v| System::parse(v) == Some(system))) {
        crash();
    }
    let mut r = crate::render::Renderer::new(crate::render::Gpu::headless(Some(system))?);
    let p = crate::presets::starter("Golden Spiral").ok_or("no scene to draw")?;
    let o = crate::render::Options { width: 64, height: 64, quality: 50.0, supersample: false, transparent: true, draft: true };
    r.render(&p, &crate::timeline::pose_at(&p, 0), &o)?;
    let seen = r.read()?.rgba.chunks_exact(4).filter(|c| c[3] > 100).count();
    if (40..4090).contains(&seen) { Ok(()) } else { Err("the picture is wrong".into()) }
}

/// What a broken driver does.
#[cfg(debug_assertions)]
pub fn crash() -> ! {
    // SAFETY: none, on purpose. Only for trying out what happens then.
    unsafe { std::ptr::null_mut::<u8>().add(8).write_volatile(1) };
    std::process::abort()
}

// ---- Knowing about crashes ----

const NOTE: &str = "graphics-crash.txt";
const STARTING: &str = "graphics-starting-";

/// Exists while the program starts. If the program is gone but this is still
/// there, the start went wrong.
pub struct Starting(Option<(std::fs::File, PathBuf)>);

impl Starting {
    pub fn new() -> Self {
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
            let _ = std::fs::write(store::data_dir().join(NOTE), format!("{}\nIFS Animator {}\nerror {code:#010x} in {file}\n", s.code(), env!("CARGO_PKG_VERSION")));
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
