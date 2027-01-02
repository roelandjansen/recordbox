//! New files that get their name when they are complete: connecting code for `c/src/files.h`.

use crate::export::c_api::{buf_free, text, Buf, Text};
use std::ffi::{c_char, c_int, c_void, CString, OsString};
use std::fs::File;
use std::io::{Error, Result};
use std::mem::zeroed;
use std::os::fd::FromRawFd;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

extern "C" {
    fn files_open_partial(path: *const c_char, partial: *mut Buf) -> c_int;
    fn files_save_new(path: *mut Buf, base: Text, end: Text, data: *const c_void, len: usize) -> bool;
}

/// Calls C with an empty buffer that gets a path.
fn with_path<T>(f: impl FnOnce(*mut Buf) -> Result<T>) -> Result<(T, PathBuf)> {
    // SAFETY: zeros are an empty buffer; its bytes are copied before it is freed.
    unsafe {
        let mut b: Buf = zeroed();
        let done = f(&mut b);
        let path = if b.len == 0 { vec![] } else { std::slice::from_raw_parts(b.data, b.len).to_vec() };
        buf_free(&mut b);
        Ok((done?, OsString::from_vec(path).into()))
    }
}

/// A file that is being written beside its place. It is gone again when it is dropped before [`Partial::keep`].
pub struct Partial {
    pub file: File,
    path: PathBuf,
}

impl Partial {
    /// For the file that is to be at `path`.
    pub fn new(path: &Path) -> Result<Partial> {
        let name = CString::new(path.as_os_str().as_bytes())?;
        let (file, path) = with_path(|b| unsafe {
            let fd = files_open_partial(name.as_ptr(), b);
            // (The reason is asked for before anything else can change it.)
            if fd < 0 { Err(Error::last_os_error()) } else { Ok(File::from_raw_fd(fd)) }
        })?;
        Ok(Partial { file, path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Puts it in its place, also when there is a file.
    pub fn keep(mut self, path: &Path) -> Result<()> {
        std::fs::rename(&self.path, path)?;
        self.path.clear();
        Ok(())
    }
}

impl Drop for Partial {
    fn drop(&mut self) {
        if !self.path.as_os_str().is_empty() {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

/// Writes a new file `base``end`, or `base`(1)`end` and so on when there is one; nothing is replaced.
pub fn save_new(base: &Path, end: &str, data: &[u8]) -> Result<PathBuf> {
    let base = base.as_os_str().as_bytes();
    let base = Text { s: base.as_ptr().cast(), len: base.len() };
    with_path(|b| if unsafe { files_save_new(b, base, text(end), data.as_ptr().cast(), data.len()) } { Ok(()) } else { Err(Error::last_os_error()) }).map(|(_, path)| path)
}
