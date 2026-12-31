//! Opening `.ifs` files with a double-click in Windows.
//!
//! Everything is written for the current user only, so no administrator rights
//! are needed and other people on the computer are not affected.

/// Which program Windows starts for our files.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    /// This very program.
    Ours,
    /// Another copy of it, perhaps one that was moved or deleted.
    OtherCopy,
    No,
}

#[cfg(windows)]
mod imp {
    use super::State;
    use std::ffi::c_void;

    const KIND: &str = "IFSAnimator.Project";
    const USER: isize = 0x8000_0001_u32 as i32 as isize;
    const TEXT: u32 = 1;

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegSetKeyValueW(key: isize, sub: *const u16, name: *const u16, kind: u32, data: *const c_void, bytes: u32) -> i32;
        fn RegGetValueW(key: isize, sub: *const u16, name: *const u16, flags: u32, kind: *mut u32, data: *mut c_void, bytes: *mut u32) -> i32;
        fn RegDeleteKeyValueW(key: isize, sub: *const u16, name: *const u16) -> i32;
        fn RegDeleteTreeW(key: isize, sub: *const u16) -> i32;
    }
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHChangeNotify(event: i32, flags: u32, a: *const c_void, b: *const c_void);
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    fn path(key: &str) -> Vec<u16> {
        wide(&format!("Software\\Classes\\{key}"))
    }

    fn set(key: &str, value: &str) -> Result<(), String> {
        let (key, value) = (path(key), wide(value));
        // SAFETY: both strings end in a zero and outlive the call.
        let code = unsafe { RegSetKeyValueW(USER, key.as_ptr(), std::ptr::null(), TEXT, value.as_ptr().cast(), value.len() as u32 * 2) };
        if code == 0 { Ok(()) } else { Err(std::io::Error::from_raw_os_error(code).to_string()) }
    }

    fn get(key: &str) -> Option<String> {
        let key = path(key);
        let mut buffer = [0u16; 2048];
        let mut bytes = std::mem::size_of_val(&buffer) as u32;
        // SAFETY: the size passed is that of the buffer. 2 asks for text only.
        let code = unsafe { RegGetValueW(USER, key.as_ptr(), std::ptr::null(), 2, std::ptr::null_mut(), buffer.as_mut_ptr().cast(), &mut bytes) };
        (code == 0).then(|| String::from_utf16_lossy(&buffer[..(bytes as usize / 2).saturating_sub(1)]))
    }

    fn command() -> Option<String> {
        Some(format!("\"{}\" \"%1\"", std::env::current_exe().ok()?.display()))
    }

    fn refresh() {
        // SAFETY: tells Explorer that file types changed; takes no pointers.
        unsafe { SHChangeNotify(0x0800_0000, 0, std::ptr::null(), std::ptr::null()) };
    }

    pub fn state() -> State {
        if get(".ifs").as_deref() != Some(KIND) {
            return State::No;
        }
        match get(&format!("{KIND}\\shell\\open\\command")) {
            None => State::No,
            Some(c) if command().is_some_and(|own| own.eq_ignore_ascii_case(&c)) => State::Ours,
            Some(_) => State::OtherCopy,
        }
    }

    pub fn register() -> Result<(), String> {
        let command = command().ok_or("this program cannot tell where it is")?;
        let icon = format!("\"{}\",0", std::env::current_exe().map_err(|e| e.to_string())?.display());
        set(KIND, "IFS Animator project")?;
        set(&format!("{KIND}\\DefaultIcon"), &icon)?;
        set(&format!("{KIND}\\shell\\open\\command"), &command)?;
        set(".ifs", KIND)?;
        refresh();
        Ok(())
    }

    pub fn unregister() -> Result<(), String> {
        // Leave the ending alone if another program has taken it over.
        if get(".ifs").as_deref() == Some(KIND) {
            let key = path(".ifs");
            // SAFETY: the string ends in a zero and outlives the call.
            unsafe { RegDeleteKeyValueW(USER, key.as_ptr(), std::ptr::null()) };
        }
        let key = path(KIND);
        // SAFETY: the string ends in a zero and outlives the call.
        let code = unsafe { RegDeleteTreeW(USER, key.as_ptr()) };
        refresh();
        if code == 0 || code == 2 { Ok(()) } else { Err(std::io::Error::from_raw_os_error(code).to_string()) }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn state() -> super::State {
        super::State::No
    }
    pub fn register() -> Result<(), String> {
        Err("this works on Windows only".into())
    }
    pub fn unregister() -> Result<(), String> {
        Ok(())
    }
}

pub use imp::*;
