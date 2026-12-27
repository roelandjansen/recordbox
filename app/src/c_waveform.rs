//! The app's own waveform in the C library (c/src/waveform.h): 150 columns for each second.

extern "C" {
    fn waveform_columns(count: usize, rate: f64) -> usize;
    fn waveform_make(samples: *const f32, count: usize, rate: f64, out: *mut [u8; 8]);
}

/// Of each column the peaks and the means of all sound and of three bands, as in `model::Waveform`.
pub fn columns(mono: &[f32], rate: f64) -> Vec<[u8; 8]> {
    // SAFETY: there is a place for each column.
    unsafe {
        let mut out = vec![[0u8; 8]; waveform_columns(mono.len(), rate)];
        waveform_make(mono.as_ptr(), mono.len(), rate, out.as_mut_ptr());
        out
    }
}

#[cfg(test)]
#[path = "old_waveform.rs"]
mod old;
