//! Finished frames of an export. They stay in a folder beside the project until
//! the export is complete, so that one that was stopped can go on from there.

use crate::export::write_png;
use crate::project::Project;
use crate::render::{Image, Options};
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Held open while an export uses a folder.
const IN_USE: &str = "in use";

/// The folder for the frames of a project, which holds one folder for every
/// state of it that was exported.
pub fn folder(project: &Path) -> PathBuf {
    let mut name = project.file_stem().unwrap_or_default().to_os_string();
    name.push(".frames");
    project.with_file_name(name)
}

/// The same for all exports whose pictures are the same. The kind of file and
/// the range of frames do not matter.
pub fn key(p: &Project, o: &Options) -> String {
    let mut p = p.clone();
    p.animation.current_frame = 0.0;
    let dances = p.dances();
    let mut files: Vec<String> = p.shapes_mut().map(|s| s.mesh_path.clone()).collect();
    let v = &mut p.view;
    let song = std::mem::take(&mut v.audio_file);
    files.push(if dances { song } else { String::new() });
    (v.sequence_pattern, v.export_preset) = Default::default();
    (v.preview_quality, v.preview_width, v.preview_height, v.transparent_export) = Default::default();
    // A model or song of the same name may have changed.
    let files: Vec<_> = files.iter().map(|f| std::fs::metadata(f).ok().map(|m| (m.len(), m.modified().ok()))).collect();
    let all = format!("{} {} {o:?} {files:?}", env!("CARGO_PKG_VERSION"), serde_json::to_string(&p).unwrap_or_default());
    // FNV-1a, which stays the same whatever builds the program.
    format!("{:016x}", all.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)))
}

fn number(name: &std::ffi::OsStr) -> Option<u32> {
    let digits = name.to_str()?.strip_suffix(".png")?;
    (digits.len() >= 6 && digits.bytes().all(|b| b.is_ascii_digit())).then(|| digits.parse().ok())?
}

/// The frames in a folder, and how many bytes each takes.
fn frames_in(dir: &Path) -> Vec<(u32, u64)> {
    std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| Some((number(&e.file_name())?, e.metadata().ok()?.len()))).collect()
}

/// How many frames of a range are there already.
pub fn ready(folder: &Path, key: &str, start: u32, end: u32) -> usize {
    frames_in(&folder.join(key)).iter().filter(|f| (start..=end).contains(&f.0)).count()
}

/// Only folders made here, as someone may have put other things beside them.
fn ours(folder: &Path) -> Vec<PathBuf> {
    let made_here = |p: &PathBuf| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.len() >= 16 && n.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-'));
    std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).filter(made_here).collect()
}

/// How many frames there are for all states of a project, and their bytes.
pub fn all(folder: &Path) -> (usize, u64) {
    ours(folder).iter().flat_map(|d| frames_in(d)).fold((0, 0), |(n, bytes), f| (n + 1, bytes + f.1))
}

/// Delete all of them, except those that an export is using.
pub fn forget(folder: &Path) {
    for dir in ours(folder) {
        if let Some(kept) = Kept::take(folder, dir) {
            kept.finish(0, u32::MAX);
        }
    }
}

/// The frames of one export, used by nobody else.
pub struct Kept {
    folder: PathBuf,
    dir: PathBuf,
    lock: Option<File>,
    /// Why a frame could not be kept. No others are tried after that.
    trouble: Mutex<Option<String>>,
}

impl Kept {
    pub fn open(folder: &Path, key: &str) -> Option<Self> {
        // Another export of the same may be running.
        (0..4).find_map(|n| {
            let dir = folder.join(if n == 0 { key.to_owned() } else { format!("{key}-{n}") });
            std::fs::create_dir_all(&dir).ok()?;
            Self::take(folder, dir)
        })
    }

    fn take(folder: &Path, dir: PathBuf) -> Option<Self> {
        let lock = File::options().write(true).create(true).truncate(false).open(dir.join(IN_USE)).ok()?;
        lock.try_lock().ok()?;
        Some(Self { folder: folder.into(), dir, lock: Some(lock), trouble: Mutex::new(None) })
    }

    pub fn file(&self, frame: u32) -> PathBuf {
        self.dir.join(format!("{frame:06}.png"))
    }

    pub fn trouble(&self) -> Option<String> {
        self.trouble.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// True if it is stored now.
    pub fn put(&self, frame: u32, image: &Image) -> bool {
        if self.trouble().is_some() {
            return false;
        }
        let stored = write_png(&self.file(frame), image);
        if let Err(e) = &stored {
            self.trouble.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(|| e.clone());
        }
        stored.is_ok()
    }

    /// A frame that is complete and of the right size.
    pub fn get(&self, frame: u32, (width, height): (u32, u32)) -> Option<Image> {
        let mut reader = png::Decoder::new(BufReader::new(File::open(self.file(frame)).ok()?)).read_info().ok()?;
        let i = reader.info();
        if (i.width, i.height, i.color_type, i.bit_depth) != (width, height, png::ColorType::Rgba, png::BitDepth::Eight) {
            return None;
        }
        let mut rgba = vec![0; reader.output_buffer_size()?];
        reader.next_frame(&mut rgba).ok()?;
        // The end holds a check that nothing is missing.
        reader.finish().ok()?;
        Some(Image { width, height, rgba })
    }

    /// These are no longer needed.
    pub fn finish(self, start: u32, end: u32) {
        for (frame, _) in frames_in(&self.dir) {
            if (start..=end).contains(&frame) {
                let _ = std::fs::remove_file(self.file(frame));
            }
        }
    }
}

impl Drop for Kept {
    fn drop(&mut self) {
        // Folders only go once they are empty.
        self.lock = None;
        let _ = std::fs::remove_file(self.dir.join(IN_USE));
        let _ = std::fs::remove_dir(&self.dir);
        let _ = std::fs::remove_dir(&self.folder);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_stay_until_they_are_done_with() {
        let root = std::env::temp_dir().join(format!("ifs-kept-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let folder = folder(&root.join("My film.ifs"));
        assert!(folder.ends_with("My film.frames"));
        let image = Image { width: 2, height: 1, rgba: vec![1, 2, 3, 255, 9, 8, 7, 0] };
        let key = key(&Project::default(), &crate::export::options(&Project::default()));
        let kept = Kept::open(&folder, &key).unwrap();
        assert!((3..6).all(|f| kept.put(f, &image)));
        // A second export of the same gets a folder of its own.
        let other = Kept::open(&folder, &key).unwrap();
        assert!(other.get(3, (2, 1)).is_none());
        drop((other, kept));

        assert_eq!((ready(&folder, &key, 0, 9), ready(&folder, &key, 4, 4), all(&folder).0), (3, 1, 3));
        let kept = Kept::open(&folder, &key).unwrap();
        assert_eq!(kept.get(3, (2, 1)).unwrap().rgba, image.rgba);
        assert!(kept.get(3, (4, 4)).is_none() && kept.get(6, (2, 1)).is_none());
        // Cut off, as when the power fails.
        let whole = std::fs::read(kept.file(4)).unwrap();
        for cut in [0, 20, whole.len() - 14, whole.len() - 3] {
            std::fs::write(kept.file(4), &whole[..cut]).unwrap();
            assert!(kept.get(4, (2, 1)).is_none(), "{cut}");
        }
        kept.finish(3, 4);
        assert_eq!(all(&folder).0, 1);

        // Nothing but what was made here is ever deleted.
        std::fs::write(folder.join("mine.png"), "mine").unwrap();
        std::fs::write(folder.join(&key).join("mine.txt"), "mine").unwrap();
        forget(&folder);
        assert_eq!(all(&folder).0, 0);
        assert!(folder.join("mine.png").exists() && folder.join(&key).join("mine.txt").exists());
        std::fs::remove_file(folder.join("mine.png")).unwrap();
        std::fs::remove_file(folder.join(&key).join("mine.txt")).unwrap();
        forget(&folder);
        assert!(!folder.exists());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn only_what_shows_counts() {
        let p = crate::presets::starter("DNA").unwrap();
        let of = |p: &Project| key(p, &crate::export::options(p));
        let mut q = p.clone();
        q.animation.current_frame = 7.0;
        q.view.sequence_pattern = "other_{frame}".into();
        q.view.audio_file = "song.mp3".into();
        assert_eq!(of(&p), of(&q));
        let saved: Project = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(of(&p), of(&saved));
        let changes: [fn(&mut Project); 5] = [|p| p.view.render_width += 2.0, |p| p.camera.fov += 1.0, |p| p.view.supersample ^= true, |p| p.view.fog += 0.1, |p| p.view.transparent_export ^= true];
        for change in changes {
            let mut q = p.clone();
            change(&mut q);
            assert_ne!(of(&p), of(&q));
        }
    }
}
