//! Finished frames of an export. They stay in a folder beside the project until
//! the export is complete, so that one that was stopped can go on from there.
//! A list beside them says what was written here. Nothing else is ever used or
//! deleted, whatever its name.

use crate::export::write_png;
use crate::project::Project;
use crate::render::{Image, Options};
use crate::store;
use std::collections::BTreeSet;
use std::fs::{File, TryLockError};
use std::io::{BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

/// Held open while an export uses a folder.
const IN_USE: &str = "in use";
const LIST: &str = "list.txt";
/// The first line of every list, by which a folder is known.
const OURS: &str = "Finished frames of an export by IFS Animator. They are deleted once it is complete.";

/// Where an export keeps its frames.
#[derive(Clone, Debug)]
pub struct Keep {
    /// See [`folder`].
    pub folder: PathBuf,
    /// One line to find again with [`noted`], or nothing.
    pub note: String,
}

impl From<PathBuf> for Keep {
    fn from(folder: PathBuf) -> Self {
        Self { folder, note: String::new() }
    }
}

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
    let mut files: Vec<String> = p.models_mut().map(|f| f.clone()).collect();
    let v = &mut p.view;
    let song = std::mem::take(&mut v.audio_file);
    files.push(if dances { song } else { String::new() });
    (v.sequence_pattern, v.export_preset) = Default::default();
    (v.preview_quality, v.preview_width, v.preview_height, v.transparent_export) = Default::default();
    // A model or song of the same name may have changed.
    let files: Vec<_> = files.iter().map(|f| std::fs::metadata(f).ok().map(|m| (m.len(), m.modified().ok()))).collect();
    let all = format!("{} {} {o:?} {files:?}", env!("CARGO_PKG_VERSION"), serde_json::to_string(&p).unwrap_or_default());
    mark(&all)
}

/// A short name for a text. FNV-1a, which stays the same whatever builds the program.
pub fn mark(text: &str) -> String {
    format!("{:016x}", text.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)))
}

fn name(frame: u32) -> String {
    format!("{frame:06}.png")
}

/// What was written in a folder, whether it is still there or not.
#[derive(Default)]
struct List {
    frames: BTreeSet<u32>,
    /// Half-written results of the same export, wherever they are.
    drafts: Vec<PathBuf>,
    notes: Vec<String>,
}

impl List {
    /// None if the folder was not made here.
    fn read(dir: &Path) -> Option<Self> {
        let text = std::fs::read(dir.join(LIST)).ok()?;
        let text = String::from_utf8_lossy(&text);
        let mut lines = text.lines();
        if lines.next() != Some(OURS) {
            return None;
        }
        let mut list = Self::default();
        for line in lines {
            if let Some(path) = line.strip_prefix("draft ") {
                list.drafts.push(path.into());
            } else if let Some(note) = line.strip_prefix("note ") {
                list.notes.push(note.into());
            } else if let Some(frame) = line.strip_suffix(".png").and_then(|n| n.parse().ok()).filter(|f| name(*f) == line) {
                list.frames.insert(frame);
            }
        }
        Some(list)
    }

    /// Those frames that are there, and how many bytes each takes.
    fn there(&self, dir: &Path) -> Vec<(u32, u64)> {
        self.frames.iter().filter_map(|f| Some((*f, std::fs::symlink_metadata(dir.join(name(*f))).ok().filter(|m| m.is_file())?.len()))).collect()
    }
}

/// The folders made here, of one key or of all. An export gets one with a number
/// added if another one of the same is running.
fn ours(folder: &Path, key: Option<&str>) -> Vec<(PathBuf, List)> {
    let fits = |p: &PathBuf| {
        let Some((of, more)) = p.file_name().and_then(|n| n.to_str()).and_then(|n| n.split_at_checked(16)) else { return false };
        of.bytes().all(|b| b.is_ascii_hexdigit()) && key.is_none_or(|k| k == of) && (more.is_empty() || more.strip_prefix('-').is_some_and(|n| n.parse::<u32>().is_ok()))
    };
    let mut all: Vec<_> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).filter(fits).filter_map(|p| List::read(&p).map(|l| (p, l))).collect();
    all.sort_by(|a, b| a.0.cmp(&b.0));
    all
}

/// The same without those that an export is using now.
fn free(folder: &Path, key: Option<&str>) -> Vec<(PathBuf, List)> {
    let in_use = |dir: &Path| File::options().write(true).open(dir.join(IN_USE)).is_ok_and(|f| matches!(f.try_lock(), Err(TryLockError::WouldBlock)));
    ours(folder, key).into_iter().filter(|d| !in_use(&d.0)).collect()
}

/// How many frames of a range are there already.
pub fn ready(folder: &Path, key: &str, start: u32, end: u32) -> usize {
    let all: BTreeSet<u32> = free(folder, Some(key)).iter().flat_map(|(dir, list)| list.there(dir)).map(|f| f.0).collect();
    all.range(start..=end.max(start)).count()
}

/// How many frames there are for all states of a project, and their bytes.
pub fn all(folder: &Path) -> (usize, u64) {
    free(folder, None).iter().flat_map(|(dir, list)| list.there(dir)).fold((0, 0), |(n, bytes), f| (n + 1, bytes + f.1))
}

/// What an export that was stopped has noted after `start`, and how many frames
/// it has left.
pub fn noted(folder: &Path, start: &str) -> Option<(String, usize)> {
    free(folder, None).iter().find_map(|(dir, list)| {
        let note = list.notes.iter().find_map(|n| n.strip_prefix(start))?;
        Some((note.to_owned(), list.there(dir).len())).filter(|n| n.1 > 0)
    })
}

/// Delete all of them, except those that an export is using.
pub fn forget(folder: &Path) {
    for (dir, _) in ours(folder, None) {
        if let Ok(Some(held)) = Held::take(dir) {
            held.remove(0, u32::MAX);
        }
    }
    let _ = std::fs::remove_dir(folder);
}

fn said(path: &Path, e: impl std::fmt::Display) -> String {
    format!("{}: {e}", path.display())
}

/// One folder that nobody else uses meanwhile.
struct Held {
    dir: PathBuf,
    _lock: File,
    list: Mutex<List>,
}

impl Held {
    /// None if it is in use.
    fn take(dir: PathBuf) -> Result<Option<Self>, String> {
        let path = dir.join(IN_USE);
        let lock = File::options().write(true).create(true).truncate(false).open(&path).map_err(|e| said(&path, e))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return Ok(None),
            Err(TryLockError::Error(e)) => return Err(said(&path, e)),
        }
        // Whoever had it may have deleted it just now.
        if !path.exists() {
            return Ok(None);
        }
        let list = List::read(&dir).unwrap_or_default();
        // Nobody works on these any more.
        list.drafts.iter().for_each(|d| store::sweep(d));
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            if store::draft_of(&e.path()).is_some_and(|of| list.frames.iter().any(|f| of == name(*f))) {
                store::sweep(&e.path());
            }
        }
        Ok(Some(Self { dir, _lock: lock, list: Mutex::new(list) }))
    }

    fn list(&self) -> MutexGuard<'_, List> {
        self.list.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Add a line, which is on the disk when this returns.
    fn add(&self, line: &str) -> Result<(), String> {
        let path = self.dir.join(LIST);
        let whole = std::fs::read(&path).is_ok_and(|all| all.ends_with(b"\n"));
        // The last line may have been cut off by a power cut.
        let line = format!("{}{line}\n", if whole { "" } else { "\n" });
        let mut file = File::options().append(true).open(&path).map_err(|e| said(&path, e))?;
        file.write_all(line.as_bytes()).and_then(|_| file.sync_data()).map_err(|e| said(&path, e))
    }

    fn remove(&self, start: u32, end: u32) {
        let mut list = self.list();
        for (frame, _) in list.there(&self.dir) {
            if (start..=end).contains(&frame) {
                let _ = std::fs::remove_file(self.dir.join(name(frame)));
            }
        }
        list.frames = list.there(&self.dir).iter().map(|f| f.0).collect();
        let lines: Vec<String> = [OURS.to_owned()].into_iter().chain(list.notes.iter().map(|n| format!("note {n}"))).chain(list.frames.iter().map(|f| name(*f))).collect();
        let _ = store::write(&self.dir.join(LIST), (lines.join("\n") + "\n").as_bytes());
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        if self.list().there(&self.dir).is_empty() {
            let _ = std::fs::remove_file(self.dir.join(LIST));
            let _ = std::fs::remove_file(self.dir.join(IN_USE));
            // Only once it is empty.
            let _ = std::fs::remove_dir(&self.dir);
        }
    }
}

/// The frames of one export, used by nobody else.
pub struct Kept {
    folder: PathBuf,
    /// All that was left by others of the same. New frames go to the first.
    held: Vec<Held>,
    /// Why a frame could not be kept. No others are tried after that.
    trouble: Mutex<Option<String>>,
}

impl Kept {
    pub fn open(keep: &Keep, key: &str) -> Result<Self, String> {
        let folder = &keep.folder;
        let mut held: Vec<Held> = ours(folder, Some(key)).into_iter().filter_map(|(dir, _)| Held::take(dir).ok()?).collect();
        if held.is_empty() {
            std::fs::create_dir_all(folder).map_err(|e| said(folder, e))?;
            held.push(Self::make(folder, key)?);
        }
        let kept = Self { folder: folder.clone(), held, trouble: Mutex::new(None) };
        let first = &kept.held[0];
        if !keep.note.is_empty() && !first.list().notes.contains(&keep.note) {
            first.add(&format!("note {}", keep.note))?;
            first.list().notes.push(keep.note.clone());
        }
        Ok(kept)
    }

    /// A new folder. Another export of the same may be running, and one that is
    /// there but not ours is left alone.
    fn make(folder: &Path, key: &str) -> Result<Held, String> {
        for n in 0..100 {
            let dir = folder.join(if n == 0 { key.to_owned() } else { format!("{key}-{n}") });
            match std::fs::create_dir(&dir) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(said(&dir, e)),
            }
            if let Some(held) = Held::take(dir.clone())? {
                store::write(&dir.join(LIST), format!("{OURS}\n").as_bytes())?;
                return Ok(held);
            }
        }
        Err(said(folder, "too many exports are running"))
    }

    /// Where a frame is, if it is there. It may be damaged.
    pub fn file(&self, frame: u32) -> Option<PathBuf> {
        self.files(frame).next()
    }

    fn files(&self, frame: u32) -> impl Iterator<Item = PathBuf> {
        self.held.iter().filter(move |h| h.list().frames.contains(&frame)).map(move |h| h.dir.join(name(frame))).filter(|p| p.is_file())
    }

    pub fn trouble(&self) -> Option<String> {
        self.trouble.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Note a half-written result, so that the next export of the same can clear
    /// it away should this one be killed.
    pub fn working_on(&self, draft: &Path) {
        let path = std::path::absolute(draft).ok();
        if let Some(path) = path.as_deref().and_then(Path::to_str).filter(|p| !p.contains(['\n', '\r'])) {
            let _ = self.held[0].add(&format!("draft {path}"));
        }
    }

    /// True if it is stored now.
    pub fn put(&self, frame: u32, image: &Image) -> bool {
        if self.trouble().is_some() {
            return false;
        }
        let first = &self.held[0];
        let path = first.dir.join(name(frame));
        let store = || {
            let mut list = first.list();
            if !list.frames.contains(&frame) {
                if path.exists() {
                    return Err(said(&path, "a file that is not from this program has this name"));
                }
                // Listed first, so that nothing is ever there that is not listed.
                first.add(&name(frame))?;
                list.frames.insert(frame);
            }
            drop(list);
            write_png(&path, image)
        };
        store().map_err(|e| self.trouble.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert(e).len()).is_ok()
    }

    /// A frame that is complete and of the right size.
    pub fn get(&self, frame: u32, size: (u32, u32)) -> Option<Image> {
        self.files(frame).find_map(|path| read(&path, size))
    }

    /// These are no longer needed.
    pub fn finish(self, start: u32, end: u32) {
        self.held.iter().for_each(|h| h.remove(start, end));
    }
}

fn read(path: &Path, (width, height): (u32, u32)) -> Option<Image> {
    let mut reader = png::Decoder::new(BufReader::new(File::open(path).ok()?)).read_info().ok()?;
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

impl Drop for Kept {
    fn drop(&mut self) {
        self.held.clear();
        // Only once it is empty.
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
        let keep = Keep::from(folder.clone());
        let kept = Kept::open(&keep, &key).unwrap();
        assert!((3..6).all(|f| kept.put(f, &image)));
        // A second export of the same gets a folder of its own.
        let other = Kept::open(&keep, &key).unwrap();
        assert!(other.get(3, (2, 1)).is_none());
        drop((other, kept));

        assert_eq!((ready(&folder, &key, 0, 9), ready(&folder, &key, 4, 4), all(&folder).0), (3, 1, 3));
        let kept = Kept::open(&keep, &key).unwrap();
        assert_eq!(kept.get(3, (2, 1)).unwrap().rgba, image.rgba);
        assert!(kept.get(3, (4, 4)).is_none() && kept.get(6, (2, 1)).is_none());
        // Cut off, as when the power fails.
        let whole = std::fs::read(kept.file(4).unwrap()).unwrap();
        for cut in [0, 20, whole.len() - 14, whole.len() - 3] {
            std::fs::write(kept.file(4).unwrap(), &whole[..cut]).unwrap();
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
        // Without its list the folder is not ours any more.
        assert_eq!(std::fs::read_dir(folder.join(&key)).unwrap().count(), 1);
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// An empty folder for one test.
    fn room(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("ifs-kept-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    const KEY: &str = "0123456789abcdef";

    fn dot(n: u8) -> Image {
        Image { width: 1, height: 1, rgba: vec![n, 0, 0, 255] }
    }

    #[test]
    fn frames_of_two_exports_at_once_all_count() {
        for first_ends_first in [true, false] {
            let root = room("two");
            let folder = folder(&root.join("film.ifs"));
            let keep = Keep::from(folder.clone());
            let a = Kept::open(&keep, KEY).unwrap();
            let b = Kept::open(&keep, KEY).unwrap();
            assert!((0..3).all(|f| a.put(f, &dot(1))) && (2..8).all(|f| b.put(f, &dot(2))));
            // What is in use is nobody else's.
            assert_eq!((all(&folder).0, ready(&folder, KEY, 0, 9)), (0, 0));
            if first_ends_first {
                drop(a);
                assert_eq!(ready(&folder, KEY, 0, 9), 3);
                drop(b);
            } else {
                drop(b);
                assert_eq!(ready(&folder, KEY, 0, 9), 6);
                drop(a);
            }
            assert_eq!((all(&folder).0, ready(&folder, KEY, 0, 9), ready(&folder, KEY, 7, 7)), (9, 8, 1));
            let c = Kept::open(&keep, KEY).unwrap();
            assert!((0..8).all(|f| c.get(f, (1, 1)).is_some()) && c.get(8, (1, 1)).is_none());
            // One that is damaged in one place may be whole in the other.
            std::fs::write(c.file(2).unwrap(), "cut off").unwrap();
            assert_eq!(c.get(2, (1, 1)).unwrap().rgba[0], 2);
            c.finish(0, 9);
            assert!(!folder.exists());
            std::fs::remove_dir_all(&root).unwrap();
        }
    }

    #[test]
    fn pictures_of_others_are_left_alone() {
        let root = room("others");
        let folder = root.join("manual.frames");
        let dir = folder.join(KEY);
        std::fs::create_dir_all(&dir).unwrap();
        write_png(&dir.join("000123.png"), &dot(7)).unwrap();
        forget(&folder);
        assert_eq!((all(&folder).0, ready(&folder, KEY, 0, 999)), (0, 0));
        // An export of that name goes elsewhere.
        let keep = Keep::from(folder.clone());
        let kept = Kept::open(&keep, KEY).unwrap();
        assert!(kept.get(123, (1, 1)).is_none() && kept.put(123, &dot(1)));
        // One put among the frames is neither used, nor replaced, nor deleted.
        let mine = folder.join(format!("{KEY}-1")).join("000200.png");
        write_png(&mine, &dot(9)).unwrap();
        assert!(kept.get(200, (1, 1)).is_none() && !kept.put(200, &dot(1)));
        assert!(kept.trouble().unwrap().contains("not from this program"));
        drop(kept);
        assert_eq!(all(&folder).0, 1);
        forget(&folder);
        assert_eq!(all(&folder).0, 0);
        assert!(mine.exists() && dir.join("000123.png").exists());
        assert_eq!(std::fs::read_dir(mine.parent().unwrap()).unwrap().count(), 1);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn what_a_killed_export_left_is_cleared_away() {
        let root = room("killed");
        let keep = Keep { folder: folder(&root.join("film.ifs")), note: "recipe 12 A B".into() };
        let kept = Kept::open(&keep, KEY).unwrap();
        assert!(kept.put(1, &dot(1)));
        let (film, foreign) = (root.join("film.20996-0.partial.mp4"), root.join("film.20996-1.partial.mp4"));
        let (shop, busy) = (root.join("frames.20996-2.partial"), root.join("frames.20996-3.partial"));
        for dir in [&shop, &busy] {
            std::fs::create_dir(dir).unwrap();
            std::fs::write(dir.join("frame_0001.png"), "new").unwrap();
        }
        // It was putting the pictures in place, so this holds earlier ones.
        std::fs::create_dir(busy.join("earlier files")).unwrap();
        let own = root.join("my film.mp4");
        for f in [&film, &foreign, &own] {
            std::fs::write(f, "half").unwrap();
        }
        [&film, &shop, &busy, &own].into_iter().for_each(|f| kept.working_on(f));
        let inside = kept.file(1).unwrap().with_file_name("000001.20996-4.partial.png");
        std::fs::write(&inside, "half").unwrap();
        // The power went off in the middle of a line.
        let list = inside.with_file_name(LIST);
        let text = std::fs::read_to_string(&list).unwrap();
        drop(kept);
        std::fs::write(&list, text + "00000").unwrap();

        assert_eq!(noted(&keep.folder, "recipe 12 "), Some(("A B".into(), 1)));
        assert_eq!(noted(&keep.folder, "recipe 13 "), None);
        let kept = Kept::open(&keep, KEY).unwrap();
        // While it runs, another one of the same does not go on from it.
        assert_eq!(noted(&keep.folder, "recipe 12 "), None);
        assert!(!film.exists() && !shop.exists() && !inside.exists());
        assert!(foreign.exists() && busy.join("frame_0001.png").exists() && own.exists());
        assert!(kept.put(2, &dot(2)));
        drop(kept);
        assert_eq!(all(&keep.folder).0, 2);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn it_is_said_where_nothing_can_be_kept() {
        let root = room("nowhere");
        let folder = root.join("film.frames");
        std::fs::write(&folder, "a file").unwrap();
        assert!(Kept::open(&folder.into(), KEY).is_err_and(|e| e.contains("film.frames")));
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
