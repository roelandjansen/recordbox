//! Files with sound in them: connecting code for `c/src/sound_file.h`.

use crate::export::c_api::{buf_free, Buf};
use std::mem::zeroed;

#[repr(C)]
pub(crate) struct Sound {
    pub samples: *const i32,
    pub count: usize,
    pub channels: u16,
    pub bits: u16,
    pub rate: u32,
}

extern "C" {
    fn sound_wav(out: *mut Buf, s: *const Sound);
    fn sound_aiff(out: *mut Buf, s: *const Sound);
    fn sound_flac(out: *mut Buf, s: *const Sound, level: i32);
}

#[derive(Clone, Copy)]
pub enum Format {
    Wav,
    Aiff,
    /// 0 (fast) ..= 8 (small)
    Flac(u8),
}

/// The bytes of a file with interleaved samples of `channels` channels at `bits` (16 or 24). FLAC has one or two channels.
pub fn bytes(format: Format, samples: &[i32], channels: u16, bits: u16, rate: u32) -> Vec<u8> {
    assert!(matches!(bits, 16 | 24) && channels > 0 && (channels < 3 || !matches!(format, Format::Flac(_))));
    let s = Sound { samples: samples.as_ptr(), count: samples.len() / channels as usize * channels as usize, channels, bits, rate };
    // SAFETY: the samples are there during the call; the bytes are copied before they are freed.
    unsafe {
        let mut b: Buf = zeroed();
        match format {
            Format::Wav => sound_wav(&mut b, &s),
            Format::Aiff => sound_aiff(&mut b, &s),
            Format::Flac(level) => sound_flac(&mut b, &s, level.into()),
        }
        assert!(!b.failed, "out of memory");
        let out = std::slice::from_raw_parts(b.data, b.len).to_vec();
        buf_free(&mut b);
        out
    }
}
