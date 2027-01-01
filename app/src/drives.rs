//! Finding the mounted USB drives and SD cards, and disconnecting them: connecting code for
//! `c/src/mounts.h`.
//!
//! Filesystems carry the names the export knows them by ("msdos" = FAT32, "exfat", "hfs",
//! "apfs"), because its naming and size rules go by those names.

use crate::export::c_api::{buf_free, given, text, Buf, Text};
use std::mem::zeroed;
use std::path::PathBuf;

/// A mounted drive that can be used as a device.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drive {
    pub root: String,
    pub name: String,
    pub fs: String,
}

#[repr(C)]
pub(crate) struct Mount {
    pub device: Text,
    pub point: Text,
    pub fs: Text,
    pub source: Text,
    pub read_only: bool,
}

#[repr(C)]
pub(crate) struct CDrive {
    pub root: Text,
    pub name: Text,
    pub fs: Text,
}

#[repr(C)]
pub(crate) struct Mounts {
    pub list: *const Mount,
    pub count: usize,
    pub memory: Buf,
    pub text: Buf,
}

#[repr(C)]
pub(crate) struct Drives {
    pub mounts: Mounts,
    pub drives: Buf,
    pub folders: Buf,
}

extern "C" {
    fn drives_find(d: *mut Drives) -> bool;
    fn drives_free(d: *mut Drives);
    fn drives_eject(root: Text, error: *mut Buf) -> bool;
}

/// What is in a buffer, as a list of `T`.
unsafe fn all<T>(b: &Buf) -> &[T] {
    if b.len == 0 { &[] } else { std::slice::from_raw_parts(b.data.cast(), b.len / std::mem::size_of::<T>()) }
}

fn with_drives<T>(f: impl FnOnce(&Drives) -> T) -> T {
    // SAFETY: what was found is there until it is freed; `f` copies what it gives back.
    unsafe {
        let mut d: Drives = zeroed();
        // (Without memory there are none.)
        drives_find(&mut d);
        let out = f(&d);
        drives_free(&mut d);
        out
    }
}

pub fn list() -> Vec<Drive> {
    // SAFETY: the list and its texts are there during the call.
    let own = |t| unsafe { given(t) }.into_owned();
    with_drives(|d| unsafe { all::<CDrive>(&d.drives) }.iter().map(|x| Drive { root: own(x.root), name: own(x.name), fs: own(x.fs) }).collect())
}

/// Folders where drives are mounted for the user, whatever their filesystem.
pub fn mounted_folders() -> Vec<PathBuf> {
    with_drives(|d| unsafe { all::<Text>(&d.folders) }.iter().map(|t| PathBuf::from(unsafe { given(*t) }.into_owned())).collect())
}

/// Unmounts every partition of the disk behind `root`, so that it can be pulled out. This
/// waits until all of it is written.
pub fn eject(root: &str) -> Result<(), String> {
    // SAFETY: the message is copied before it is freed.
    unsafe {
        let mut error: Buf = zeroed();
        let done = drives_eject(text(root), &mut error);
        let why = String::from_utf8_lossy(all(&error)).into_owned();
        buf_free(&mut error);
        if done { Ok(()) } else { Err(why) }
    }
}
