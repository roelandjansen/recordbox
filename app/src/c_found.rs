//! Finding music and moved files in folders: connecting code for `c/src/found.h`.

use crate::export::c_api::{text, Buf, Text};
use std::ffi::OsStr;
use std::mem::zeroed;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct FoundFile {
    pub path: Text,
    pub name: Text,
}

#[repr(C)]
pub(crate) struct CFound {
    pub files: *const FoundFile,
    pub count: usize,
    pub memory: Buf,
    pub paths: Buf,
    pub names: Buf,
}

extern "C" {
    fn find_music(f: *mut CFound, places: *const Text, count: usize) -> bool;
    fn find_names(f: *mut CFound, places: *const Text, count: usize) -> bool;
    fn found_named(f: *const CFound, name: Text, first: *mut usize) -> usize;
    fn found_free(f: *mut CFound);
    fn find_lost(paths: *const Text, count: usize, size: u64) -> usize;
}

/// Files that were found, to look up by their names.
pub struct Found(CFound);

// SAFETY: its memory is its own, and is not changed after it was made.
unsafe impl Send for Found {}

fn of_path(p: &Path) -> Text {
    let b = p.as_os_str().as_bytes();
    Text { s: b.as_ptr().cast(), len: b.len() }
}

unsafe fn own(t: Text) -> PathBuf {
    PathBuf::from(OsStr::from_bytes(std::slice::from_raw_parts(t.s.cast(), t.len)))
}

impl Found {
    fn look(places: &[PathBuf], find: unsafe extern "C" fn(*mut CFound, *const Text, usize) -> bool) -> Found {
        let places: Vec<Text> = places.iter().map(|p| of_path(p)).collect();
        // SAFETY: one of zeros is empty; the places are there during the call. (Without memory nothing is found.)
        unsafe {
            let mut f = Found(zeroed());
            find(&mut f.0, places.as_ptr(), places.len());
            f
        }
    }
    /// Every file in these folders.
    pub fn names(folders: &[PathBuf]) -> Found {
        Found::look(folders, find_names)
    }
    fn files(&self, first: usize, count: usize) -> Vec<PathBuf> {
        if count == 0 {
            return vec![];
        }
        // SAFETY: the list has these, and their paths, until it is freed.
        unsafe { std::slice::from_raw_parts(self.0.files.add(first), count).iter().map(|f| own(f.path)).collect() }
    }
    /// Those with this name, whatever its capitals.
    pub fn named(&self, name: &str) -> Vec<PathBuf> {
        let mut first = 0;
        // SAFETY: the name is there during the call.
        let count = unsafe { found_named(&self.0, text(name), &mut first) };
        self.files(first, count)
    }
}

impl Drop for Found {
    fn drop(&mut self) {
        // SAFETY: it is not used after this.
        unsafe { found_free(&mut self.0) }
    }
}

/// The music in files and folders, in the order of their paths.
pub fn music(places: &[PathBuf]) -> Vec<PathBuf> {
    let f = Found::look(places, find_music);
    f.files(0, f.0.count)
}

/// Which of the files with the name of a missing track is that track, when this can be told (`size` 0: not known).
pub fn lost(files: &[PathBuf], size: u64) -> Option<PathBuf> {
    let texts: Vec<Text> = files.iter().map(|p| of_path(p)).collect();
    // SAFETY: the paths are there during the call.
    files.get(unsafe { find_lost(texts.as_ptr(), texts.len(), size) }).cloned()
}
