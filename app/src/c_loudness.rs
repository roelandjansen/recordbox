//! The loudness of music (EBU R128) in the C library (c/src/loudness.h).

use std::ptr::NonNull;

#[repr(C)]
struct Raw {
    _private: [u8; 0],
}

extern "C" {
    fn loudness_new(rate: u32) -> *mut Raw;
    fn loudness_free(l: *mut Raw);
    fn loudness_feed(l: *mut Raw, samples: *const f32, frames: usize) -> bool;
    fn loudness_level(l: *const Raw) -> f64;
    fn loudness_peak(l: *const Raw) -> f32;
}

/// Integrated loudness and sample peak of interleaved stereo, fed in pieces so a three-hour file never has to be
/// in memory.
pub struct Loudness(NonNull<Raw>);

impl Loudness {
    pub fn new(rate: u32) -> Loudness {
        // SAFETY: any rate will do.
        Loudness(NonNull::new(unsafe { loudness_new(rate) }).expect("no memory"))
    }

    pub fn feed(&mut self, interleaved: &[f32]) {
        // SAFETY: there are this many pairs of samples.
        assert!(unsafe { loudness_feed(self.0.as_ptr(), interleaved.as_ptr(), interleaved.len() / 2) }, "no memory");
    }

    /// In LUFS; negative infinity for silence and for too little audio.
    pub fn lufs(&self) -> f64 {
        // SAFETY: it comes from loudness_new, as below.
        unsafe { loudness_level(self.0.as_ptr()) }
    }

    /// The largest sample, linear.
    pub fn peak(&self) -> f32 {
        unsafe { loudness_peak(self.0.as_ptr()) }
    }
}

impl Drop for Loudness {
    fn drop(&mut self) {
        unsafe { loudness_free(self.0.as_ptr()) }
    }
}

#[cfg(test)]
#[path = "old_loudness.rs"]
mod old;
