//! Reading WAV, AIFF, FLAC, Apple Lossless, MP3, AAC and Ogg Vorbis files: connecting code for `c/src/sound_read.h`.

use anyhow::{anyhow, Result};
use std::ffi::{c_char, c_int, CStr, CString};
use std::mem::zeroed;
use std::path::Path;
use std::ptr::null_mut;

pub const OTHER: c_int = 0;
pub const WAV: c_int = 1;
pub const AIFF: c_int = 2;
pub const FLAC: c_int = 3;
pub const ALAC: c_int = 4;
pub const MP3: c_int = 5;
pub const AAC: c_int = 6;
pub const VORBIS: c_int = 7;

/// What a file says of itself. `frames` is 0 when it does not say that.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoundInfo {
    pub kind: c_int,
    pub rate: u32,
    pub channels: u16,
    pub bits: u16,
    pub frames: u64,
}

#[repr(C)]
struct Reader {
    _private: [u8; 0],
}

extern "C" {
    fn sound_probe(path: *const c_char, info: *mut SoundInfo) -> *const c_char;
    fn sound_open(path: *const c_char, info: *mut SoundInfo, reader: *mut *mut Reader) -> *const c_char;
    fn sound_take(r: *mut Reader, out: *mut f32, room: usize) -> usize;
    fn sound_damaged(r: *const Reader) -> usize;
    fn sound_close(r: *mut Reader);
}

/// Asks C about a file. None for another kind of file.
fn ask(path: &Path, f: impl FnOnce(*const c_char, *mut SoundInfo) -> *const c_char) -> Result<Option<SoundInfo>> {
    use std::os::unix::ffi::OsStrExt;
    let path = CString::new(path.as_os_str().as_bytes())?;
    // SAFETY: a zeroed SoundInfo is valid; what is wrong is a text that stays.
    unsafe {
        let mut info: SoundInfo = zeroed();
        let why = f(path.as_ptr(), &mut info);
        if !why.is_null() {
            return Err(anyhow!("{}", CStr::from_ptr(why).to_string_lossy()));
        }
        Ok((info.kind != OTHER).then_some(info))
    }
}

/// What kind of sound a file has. None when it is none of these kinds, or has something in it that C does not read.
pub fn probe(path: &Path) -> Result<Option<SoundInfo>> {
    ask(path, |path, info| unsafe { sound_probe(path, info) })
}

pub struct Sound {
    pub info: SoundInfo,
    /// Left and right after each other
    pub samples: Vec<f32>,
    pub damaged: usize,
}

/// The whole sound of a file. None for the same files as `probe`.
pub fn read(path: &Path) -> Result<Option<Sound>> {
    const PART: usize = 1 << 16;
    let mut reader = null_mut();
    let Some(info) = ask(path, |path, info| unsafe { sound_open(path, info, &mut reader) })? else { return Ok(None) };
    let mut samples: Vec<f32> = Vec::new();
    // (What the file says is not believed without an end.)
    samples.reserve((info.frames.min(60 * 60 * 48000) as usize + PART) * 2);
    // SAFETY: C writes up to PART frames where there is room for them.
    let damaged = unsafe {
        loop {
            samples.reserve(PART * 2);
            let n = sound_take(reader, samples.as_mut_ptr().add(samples.len()), PART);
            if n == 0 {
                break;
            }
            samples.set_len(samples.len() + n * 2);
        }
        let damaged = sound_damaged(reader);
        sound_close(reader);
        damaged
    };
    Ok(Some(Sound { info, samples, damaged }))
}
