//! The Enhanced key in the C library (c/src/key.h).

use crate::export::c_api::{buf_free, Buf};
use crate::key_nn::NnKey;
use std::ffi::c_uint;
use std::ptr::NonNull;

#[repr(C)]
struct RawDetector {
    _private: [u8; 0],
}

#[repr(C)]
#[derive(Default)]
pub(crate) struct Answer {
    pub key: i32,
    pub sure: f32,
    pub checked: bool,
    pub checked_key: i32,
    pub checked_sure: f32,
}

extern "C" {
    fn key_detector_new(model: *const u8, len: usize, error: *mut Buf) -> *mut RawDetector;
    fn key_detector_free(d: *mut RawDetector);
    fn key_detect(d: *const RawDetector, samples: *const f32, count: usize, channels: c_uint, rate: u32, check: bool, out: *mut Answer) -> bool;
}

pub struct Detector(NonNull<RawDetector>);

// SAFETY: the library only reads a detector after it is made.
unsafe impl Send for Detector {}
unsafe impl Sync for Detector {}

impl Drop for Detector {
    fn drop(&mut self) {
        // SAFETY: it comes from key_detector_new, and nothing uses it any more.
        unsafe { key_detector_free(self.0.as_ptr()) }
    }
}

impl Detector {
    /// From the bytes of the checkpoint (`key_nn::MODEL`).
    pub fn new(model: &[u8]) -> anyhow::Result<Detector> {
        // SAFETY: a buffer of zeros is an empty one; its bytes are used before it is freed. The library reads only
        // the bytes it is given.
        unsafe {
            let mut error: Buf = std::mem::zeroed();
            let d = key_detector_new(model.as_ptr(), model.len(), &mut error);
            let why = if error.len > 0 { String::from_utf8_lossy(std::slice::from_raw_parts(error.data, error.len)).into_owned() } else { String::new() };
            buf_free(&mut error);
            NonNull::new(d).map(Detector).ok_or_else(|| anyhow::anyhow!(why))
        }
    }

    /// The key of interleaved samples; with `check` also the one from 12 transpositions. None when it is too short.
    pub fn detect(&self, samples: &[f32], channels: u32, rate: u32, check: bool) -> Option<NnKey> {
        let mut a = Answer::default();
        let count = samples.len() / channels.max(1) as usize;
        // SAFETY: there are `count` samples for each channel.
        let found = unsafe { key_detect(self.0.as_ptr(), samples.as_ptr(), count, channels, rate, check, &mut a) };
        found.then(|| NnKey { key: a.key, conf: a.sure, pitch: a.checked.then_some((a.checked_key, a.checked_sure)) })
    }
}

/// The steps of it, to compare them with the old ones.
#[cfg(test)]
pub mod steps {
    use super::*;

    #[repr(C)]
    struct Samples {
        data: *mut f32,
        count: usize,
    }

    #[repr(C)]
    struct Spectrum {
        data: *mut f32,
        bands: usize,
        frames: usize,
    }

    #[repr(C)]
    struct RawFilters {
        _private: [u8; 0],
    }

    extern "C" {
        fn key_mono(samples: *const f32, count: usize, channels: c_uint, rate: u32, out: *mut Samples) -> bool;
        fn key_samples_free(s: *mut Samples);
        fn key_detector_filters(d: *const RawDetector) -> *const RawFilters;
        fn key_spectrum(f: *const RawFilters, mono: *const f32, count: usize, wide: bool, out: *mut Spectrum) -> bool;
        fn key_spectrum_free(s: *mut Spectrum);
        fn key_likelihoods(d: *const RawDetector, spectrum: *const f32, frames: usize, out: *mut f64) -> bool;
    }

    pub fn mono(samples: &[f32], channels: u32, rate: u32) -> Vec<f32> {
        // SAFETY: there are `count` samples for each channel; the result is copied before it is freed.
        unsafe {
            let mut out: Samples = std::mem::zeroed();
            assert!(key_mono(samples.as_ptr(), samples.len() / channels as usize, channels, rate, &mut out));
            let v = std::slice::from_raw_parts(out.data, out.count).to_vec();
            key_samples_free(&mut out);
            v
        }
    }

    pub fn spectrum(d: &Detector, mono: &[f32], wide: bool) -> Option<(Vec<f32>, usize)> {
        // SAFETY: as above.
        unsafe {
            let mut out: Spectrum = std::mem::zeroed();
            if !key_spectrum(key_detector_filters(d.0.as_ptr()), mono.as_ptr(), mono.len(), wide, &mut out) {
                return None;
            }
            let v = std::slice::from_raw_parts(out.data, out.bands * out.frames).to_vec();
            let frames = out.frames;
            key_spectrum_free(&mut out);
            Some((v, frames))
        }
    }

    pub fn likelihoods(d: &Detector, spectrum: &[f32], frames: usize) -> Option<[f64; 24]> {
        assert!(spectrum.len() >= 105 * frames);
        let mut out = [0f64; 24];
        // SAFETY: the spectrum has all of its numbers.
        unsafe { key_likelihoods(d.0.as_ptr(), spectrum.as_ptr(), frames, out.as_mut_ptr()) }.then_some(out)
    }
}
