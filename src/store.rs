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

/// A new folder inside `folder` that vanishes with all it holds.
pub struct Workshop(PathBuf);

impl Workshop {
    pub fn new(folder: &Path) -> Result<Self, String> {
        let path = beside(&folder.join("frames"));
        std::fs::create_dir(&path).map_err(|e| said(folder, e))?;
        Ok(Self(path))
    }

    pub fn path(&self) -> &Path {
        &self.0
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
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
