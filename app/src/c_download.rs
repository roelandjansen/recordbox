//! Files from the internet: connecting code for `c/src/download.h`.

use crate::export::c_api::{buf_free, Buf};
use std::ffi::{c_char, c_void, CString};
use std::io::{Error, Read, Result};
use std::marker::PhantomData;
use std::mem::zeroed;
use std::sync::atomic::AtomicBool;

#[repr(C)]
struct RawDownload {
    _private: [u8; 0],
}

extern "C" {
    fn download_open(url: *const c_char, stop: *const AtomicBool, why: *mut Buf) -> *mut RawDownload;
    fn download_size(d: *const RawDownload) -> u64;
    fn download_read(d: *mut RawDownload, out: *mut c_void, room: usize, why: *mut Buf) -> isize;
    fn download_close(d: *mut RawDownload);
}

/// A file that is being fetched. Reading ends with an error when `stop` becomes true, or when the file stops before its end.
pub struct Download<'a> {
    raw: *mut RawDownload,
    stop: PhantomData<&'a AtomicBool>,
}

/// What `f` gives, or the reason that it wrote down.
fn or_why<T>(f: impl FnOnce(*mut Buf) -> Option<T>) -> Result<T> {
    // SAFETY: a zeroed buffer is an empty one; its text is copied before it is freed.
    unsafe {
        let mut why: Buf = zeroed();
        let done = f(&mut why);
        let text = if why.len == 0 { "out of memory".into() } else { String::from_utf8_lossy(std::slice::from_raw_parts(why.data, why.len)).into_owned() };
        buf_free(&mut why);
        done.ok_or_else(|| Error::other(text))
    }
}

impl Download<'_> {
    /// `url` has to begin with https.
    pub fn open<'a>(url: &str, stop: &'a AtomicBool) -> Result<Download<'a>> {
        let url = CString::new(url)?;
        // SAFETY: `stop` is there as long as the download. An AtomicBool is an atomic_bool of C.
        let raw = or_why(|why| unsafe { Some(download_open(url.as_ptr(), stop, why)).filter(|d| !d.is_null()) })?;
        Ok(Download { raw, stop: PhantomData })
    }

    /// 0 when it is not known.
    pub fn size(&self) -> u64 {
        // SAFETY: it is there until it is dropped.
        unsafe { download_size(self.raw) }
    }
}

impl Read for Download<'_> {
    fn read(&mut self, out: &mut [u8]) -> Result<usize> {
        // SAFETY: C writes no more than there is room for.
        or_why(|why| usize::try_from(unsafe { download_read(self.raw, out.as_mut_ptr().cast(), out.len(), why) }).ok())
    }
}

impl Drop for Download<'_> {
    fn drop(&mut self) {
        // SAFETY: it is used no more.
        unsafe { download_close(self.raw) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_download_says_why_it_does_not_work() {
        let no = AtomicBool::new(false);
        let why = |url, stop| Download::open(url, stop).err().unwrap().to_string();
        assert_eq!(why("http://localhost/", &no), "the address is not valid");
        assert_eq!(why("https://localhost:1/", &AtomicBool::new(true)), "stopped");
    }

    /// The model for the key, as the app fetches it. It needs the internet.
    #[test]
    #[ignore = "needs the internet"]
    fn the_key_model_is_fetched() {
        let no = AtomicBool::new(false);
        let m = &crate::key_nn::MODEL;
        let mut file = vec![];
        let mut d = Download::open(m.url, &no).unwrap();
        assert_eq!(d.size(), m.size);
        d.read_to_end(&mut file).unwrap();
        let mut h = crate::export::files::Hash::new();
        h.add(&file);
        assert_eq!(crate::export::files::hex(h.end()), m.sha256);
    }
}
