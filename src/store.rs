//! Writing files so that nothing is ever half written, and nothing that was
//! there before is lost by accident.

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// Where settings, unsaved work and earlier versions live.
pub fn data_dir() -> PathBuf {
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

fn said(path: &Path, e: impl std::fmt::Display) -> String {
    format!("{}: {e}", path.display())
}

/// A name beside `path` that nothing has yet, with the same extension.
fn beside(path: &Path) -> PathBuf {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let mut name = format!("{stem}.{}-{}.partial", std::process::id(), COUNT.fetch_add(1, Relaxed));
    if let Some(e) = path.extension() {
        name = format!("{name}.{}", e.to_string_lossy());
    }
    path.with_file_name(name)
}

/// What a name given by [`beside`] stands for, or nothing for other names.
pub fn draft_of(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_str()?;
    let (stem, end) = name.rsplit_once(".partial")?;
    let (stem, number) = stem.rsplit_once('.')?;
    let (process, count) = number.split_once('-')?;
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    (digits(process) && digits(count) && (end.is_empty() || end.starts_with('.'))).then(|| format!("{stem}{end}"))
}

/// Delete a [`Draft`] or [`Workshop`] of a program that was killed. One that
/// holds earlier files of someone stays.
pub fn sweep(path: &Path) {
    if draft_of(path).is_none() {
        return;
    }
    if !path.is_dir() {
        let _ = std::fs::remove_file(path);
    } else if !path.join(EARLIER).exists() {
        for file in std::fs::read_dir(path).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("png"))) {
            let _ = std::fs::remove_file(file);
        }
        // Only if it is empty now.
        let _ = std::fs::remove_dir(path);
    }
}

/// A new file that takes the place of `path` once it is complete, and vanishes
/// if it never is.
pub struct Draft {
    temporary: PathBuf,
    path: PathBuf,
    done: bool,
}

impl Draft {
    pub fn new(path: &Path) -> Result<(Self, File), String> {
        for _ in 0..100 {
            let temporary = beside(path);
            match File::options().write(true).create_new(true).open(&temporary) {
                Ok(file) => return Ok((Self { temporary, path: path.into(), done: false }, file)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(said(path, e)),
            }
        }
        Err(said(path, "no free name for a temporary file"))
    }

    /// Where it is meanwhile, for other programs to write to.
    pub fn temporary(&self) -> &Path {
        &self.temporary
    }

    /// The same, but never in the place of a file that is there already.
    pub fn finish_new(self) -> Result<(), String> {
        claim(&self.path)?;
        let path = self.path.clone();
        self.finish().inspect_err(|_| {
            let _ = std::fs::remove_file(path);
        })
    }

    /// Every handle has to be closed by now.
    pub fn finish(mut self) -> Result<(), String> {
        std::fs::rename(&self.temporary, &self.path).map_err(|e| said(&self.path, e))?;
        self.done = true;
        Ok(())
    }
}

impl Drop for Draft {
    fn drop(&mut self) {
        if !self.done {
            let _ = std::fs::remove_file(&self.temporary);
        }
    }
}

fn appeared(path: &Path) -> String {
    said(path, "this file has appeared in the meantime and was not replaced. Export again to decide about it")
}

/// Take a name that nothing has yet, with an empty file. Only one can succeed.
fn claim(path: &Path) -> Result<(), String> {
    match File::options().write(true).create_new(true).open(path) {
        Ok(_) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Err(appeared(path)),
        Err(e) => Err(said(path, e)),
    }
}

/// Write a whole file, or leave the old one as it was.
pub fn write(path: &Path, data: &[u8]) -> Result<(), String> {
    write_with(path, |f| f.write_all(data))
}

pub fn write_with(path: &Path, fill: impl FnOnce(&mut File) -> std::io::Result<()>) -> Result<(), String> {
    let (draft, mut file) = Draft::new(path)?;
    fill(&mut file).and_then(|_| file.sync_all()).map_err(|e| said(path, e))?;
    drop(file);
    draft.finish()
}

/// Where a [`Workshop`] puts files aside that are being replaced.
const EARLIER: &str = "earlier files";

/// A new folder inside `folder` that vanishes with all it holds.
pub struct Workshop(PathBuf);

/// A finished file inside a [`Workshop`], and where it belongs.
pub struct Move {
    pub from: PathBuf,
    pub to: PathBuf,
    /// Whether it may take the place of a file that is there.
    pub replace: bool,
}

impl Workshop {
    pub fn new(folder: &Path) -> Result<Self, String> {
        let path = beside(&folder.join("frames"));
        std::fs::create_dir(&path).map_err(|e| said(folder, e))?;
        Ok(Self(path))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// Bring all files to their places, or leave everything as it was. Should
    /// even that fail, the folder stays, with the earlier files in it.
    pub fn publish(self, moves: &[Move]) -> Result<(), String> {
        self.publish_with(moves, |from, to| std::fs::rename(from, to))
    }

    fn publish_with(self, moves: &[Move], mut rename: impl FnMut(&Path, &Path) -> std::io::Result<()>) -> Result<(), String> {
        // What can be known before anything is touched.
        for m in moves {
            match std::fs::symlink_metadata(&m.to) {
                Ok(there) if there.is_dir() => return Err(said(&m.to, "a folder has this name")),
                Ok(_) if !m.replace => return Err(appeared(&m.to)),
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(said(&m.to, e)),
                _ => {}
            }
        }
        let old = self.0.join(EARLIER);
        std::fs::create_dir(&old).map_err(|e| said(&old, e))?;
        // Earlier files that were set aside, and new ones that are in place.
        enum Done {
            Aside(PathBuf, PathBuf),
            Placed(PathBuf),
        }
        let mut done = Vec::new();
        let mut all = || {
            for (n, m) in moves.iter().enumerate() {
                if m.replace && std::fs::symlink_metadata(&m.to).is_ok() {
                    // Windows may know it by the same name in other letters.
                    let name = m.to.canonicalize().ok().and_then(|p| Some(p.file_name()?.to_owned())).filter(|p| m.to.file_name().is_some_and(|q| p.to_string_lossy().to_lowercase() == q.to_string_lossy().to_lowercase()));
                    let was = name.map_or(m.to.clone(), |name| m.to.with_file_name(name));
                    let aside = old.join(format!("{n} {}", was.file_name().unwrap_or_default().to_string_lossy()));
                    rename(&was, &aside).map_err(|e| said(&was, e))?;
                    done.push(Done::Aside(aside, was));
                }
                claim(&m.to)?;
                done.push(Done::Placed(m.to.clone()));
                rename(&m.from, &m.to).map_err(|e| said(&m.to, e))?;
            }
            Ok(())
        };
        let Err(why) = all() else { return Ok(()) };
        let mut stuck = false;
        for step in done.into_iter().rev() {
            stuck |= match step {
                Done::Placed(new) => std::fs::remove_file(new).is_err(),
                Done::Aside(aside, was) => rename(&aside, &was).is_err(),
            };
        }
        if !stuck {
            return Err(why);
        }
        let left = old.display().to_string();
        std::mem::forget(self);
        Err(format!("{why}. Not everything could be put back: the earlier files are in {left}"))
    }
}

impl Drop for Workshop {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_complete_files_replace_others() {
        let dir = std::env::temp_dir().join(format!("ifs-store-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.ifs");
        for name in ["a.ifs", "a.tmp", "a.partial.ifs"] {
            std::fs::write(dir.join(name), "mine").unwrap();
        }
        let failed = write_with(&path, |f| f.write_all(b"half").and(Err(std::io::Error::other("full"))));
        assert!(failed.unwrap_err().contains("full"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "mine");
        write(&path, b"new").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");
        assert_eq!(std::fs::read_to_string(dir.join("a.tmp")).unwrap(), "mine");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 3, "something was left behind");
        let (draft, file) = Draft::new(&path).unwrap();
        drop(file);
        assert!(draft.finish_new().unwrap_err().contains("not replaced"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 3, "something was left behind");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Every file in a folder with what it holds; folders hold nothing.
    fn all_in(dir: &Path) -> Vec<(String, String)> {
        let mut all: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap()).map(|e| (e.file_name().into_string().unwrap(), std::fs::read_to_string(e.path()).unwrap_or_default())).collect();
        all.sort();
        all
    }

    #[test]
    fn many_files_are_replaced_together_or_not_at_all() {
        let dir = std::env::temp_dir().join(format!("ifs-publish-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // The second one is new, the others are there; the first in other letters,
        // which makes it another file except on Windows.
        for name in [if cfg!(windows) { "A0.PNG" } else { "a0.png" }, "a2.png", "a3.png"] {
            std::fs::write(dir.join(name), format!("old {name}")).unwrap();
        }
        let before = all_in(&dir);
        let ready = |replace: [bool; 4]| {
            let shop = Workshop::new(&dir).unwrap();
            let moves: Vec<Move> = (0..4).map(|n| Move { from: shop.path().join(format!("{n}")), to: dir.join(format!("a{n}.png")), replace: replace[n] }).collect();
            moves.iter().for_each(|m| std::fs::write(&m.from, "new").unwrap());
            (shop, moves)
        };
        let yes = [true, false, true, true];
        // Seven renames in all. Whichever fails, everything is as before.
        for bad in 0..7 {
            let (shop, moves) = ready(yes);
            let mut n = 0;
            let failed = shop.publish_with(&moves, |from, to| {
                n += 1;
                if n == bad + 1 { Err(std::io::Error::other("no")) } else { std::fs::rename(from, to) }
            });
            assert!(failed.is_err(), "{bad}");
            assert_eq!(all_in(&dir), before, "{bad}");
        }
        // One that nobody agreed to replace, and a folder in the way.
        let (shop, moves) = ready([true, false, true, false]);
        assert!(shop.publish(&moves).unwrap_err().contains("not replaced"));
        assert_eq!(all_in(&dir), before);
        std::fs::create_dir(dir.join("a1.png")).unwrap();
        let (shop, moves) = ready(yes);
        assert!(shop.publish(&moves).unwrap_err().contains("folder"));
        std::fs::remove_dir(dir.join("a1.png")).unwrap();
        assert_eq!(all_in(&dir), before);
        // Where nothing can be put back, nothing is lost either.
        let (shop, moves) = ready(yes);
        let mut n = 0;
        let failed = shop.publish_with(&moves, |from, to| {
            n += 1;
            if n > 3 { Err(std::io::Error::other("no")) } else { std::fs::rename(from, to) }
        });
        assert!(failed.unwrap_err().contains("earlier files are in"));
        let left = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).find(|p| p.is_dir()).unwrap();
        assert_eq!(all_in(&left.join("earlier files")).len(), 1);
        let kept = &all_in(&left.join("earlier files"))[0].1;
        assert!(kept.starts_with("old A0") || kept.starts_with("old a0"));
        std::fs::remove_dir_all(&left).unwrap();

        let (shop, moves) = ready(yes);
        shop.publish(&moves).unwrap();
        let after = all_in(&dir);
        assert!(after.iter().all(|f| f.1 == "new") && after.len() == 4, "{after:?}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
