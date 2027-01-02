//! What the app asks of the Linux desktop: opening files and folders, showing a file in the
//! file manager, and a few of the desktop's settings. Connecting code for `c/src/desktop.h`.

use crate::export::c_api::{buf_free, Buf};
use std::ffi::{c_char, c_uint, CStr, CString, OsStr};
use std::mem::zeroed;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::Path;

extern "C" {
    fn desktop_open(target: *const c_char) -> bool;
    fn desktop_show(path: *const c_char) -> bool;
    fn desktop_setting(out: *mut Buf, key: *const c_char) -> bool;
    fn desktop_computer(out: *mut Buf) -> bool;
    fn desktop_font(file: *mut Buf, pattern: *const c_char, families: *const c_char, number: *mut c_uint) -> bool;
}

/// What `f` adds to a buffer; None when it says there is nothing.
fn answer(f: impl FnOnce(*mut Buf) -> bool) -> Option<Vec<u8>> {
    // SAFETY: a buffer of zeros is an empty one; its bytes are copied before it is freed.
    unsafe {
        let mut b: Buf = zeroed();
        let done = f(&mut b);
        let bytes = if b.len == 0 { vec![] } else { std::slice::from_raw_parts(b.data, b.len).to_vec() };
        buf_free(&mut b);
        done.then_some(bytes)
    }
}

/// On a thread of its own, as it waits for another program.
fn beside(what: &OsStr, f: unsafe extern "C" fn(*const c_char) -> bool) {
    // (No file has a 0 in its name.)
    let Ok(what) = CString::new(what.as_bytes()) else { return };
    // SAFETY: the name is there until the call is done.
    std::thread::spawn(move || unsafe { f(what.as_ptr()) });
}

/// Open a file, folder or address with the program the desktop has for it.
pub fn open(target: impl AsRef<OsStr>) {
    beside(target.as_ref(), desktop_open);
}

/// Show a file in the file manager, selected where the file manager can do that; otherwise
/// its folder is opened.
pub fn show_in_folder(file: impl AsRef<Path>) {
    beside(file.as_ref().as_os_str(), desktop_show);
}

/// One of the desktop's interface settings (GNOME and the desktops that share its settings).
fn interface_setting(key: &CStr) -> Option<Vec<u8>> {
    // SAFETY: the name is there during the call.
    answer(|out| unsafe { desktop_setting(out, key.as_ptr()) })
}

/// The desktop is set to a dark appearance.
pub fn dark() -> bool {
    interface_setting(c"color-scheme").is_some_and(|v| v == b"prefer-dark")
}

/// The desktop has interface animations switched off.
pub fn reduce_motion() -> bool {
    interface_setting(c"enable-animations").is_some_and(|v| v == b"false")
}

/// The computer's name.
pub fn computer_name() -> Option<String> {
    // SAFETY: the buffer is there during the call.
    answer(|out| unsafe { desktop_computer(out) }).map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// A font file and the face in it.
pub struct Face {
    pub bytes: Vec<u8>,
    pub index: u32,
}

/// The installed font fontconfig picks for `pattern`; with `families`, only when it is one of
/// those (fontconfig always answers with something).
fn font(pattern: &CStr, families: &CStr) -> Option<Face> {
    let mut index = 0;
    // SAFETY: the names and the number are there during the call.
    let mut file = answer(|out| unsafe { desktop_font(out, pattern.as_ptr(), families.as_ptr(), &mut index) })?;
    // (There is a 0 behind it.)
    file.pop();
    Some(Face { bytes: std::fs::read(std::ffi::OsString::from_vec(file)).ok()?, index })
}

/// Arial, or one of the free fonts with the same letter widths.
pub fn arial(bold: bool) -> Option<Face> {
    font(if bold { c"Arial:bold" } else { c"Arial:regular" }, c"Arial,Liberation Sans,Arimo")
}

/// A font with Japanese letters, for titles the other fonts cannot show.
pub fn japanese() -> Option<Face> {
    font(c"sans-serif:lang=ja", c"")
}
