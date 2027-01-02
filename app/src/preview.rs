//! Track-list preview playback ("Waveform Preview"): auditions a track from the browser
//! without loading it to the player. Own decode thread and own output stream; nothing is
//! shared with the player's audio engine.

use crate::wake::Again as _;
use crate::audio::Decoded;
use crate::c_sound_out::{SoundOut, SoundOutForm};
use parking_lot::Mutex;
use std::sync::Arc;

#[derive(Default)]
pub struct PvState {
    /// Track being previewed (set as soon as it is asked for, before its audio is decoded).
    pub track: Option<i64>,
    pub audio: Option<Arc<Decoded>>,
    /// Play position in source frames.
    pub pos: f64,
    pub playing: bool,
    pub volume: f32,
    pub gain: f32,
    /// Where to start once the decode finishes (fraction of the track).
    pub pending: Option<f64>,
    pub error: Option<String>,
    /// Bumped on every request, so a decode that finishes late is dropped.
    pub generation: u64,
}

pub struct Preview {
    pub state: Arc<Mutex<PvState>>,
    stream: Option<SoundOut>,
    device: Option<String>,
    pub error: Option<String>,
}

impl Default for Preview {
    fn default() -> Self {
        Preview { state: Arc::new(Mutex::new(PvState { volume: 1.0, gain: 1.0, ..Default::default() })), stream: None, device: None, error: None }
    }
}

/// `struct preview` of c/src/preview.h.
#[repr(C)]
pub(crate) struct Playing {
    pub samples: *const f32,
    pub frames: usize,
    pub rate: u32,
    pub at: f64,
    pub gain: f32,
    pub playing: bool,
}

extern "C" {
    fn preview_fill(p: *mut Playing, out: *mut f32, len: usize, channels: usize, rate: u32);
}

/// Advance the preview by one output buffer, at the device's rate; it stops at the end of the track.
pub fn render(st: &mut PvState, out: &mut [f32], channels: usize, rate: u32) {
    let (samples, frames, sr) = st.audio.as_ref().map_or((std::ptr::null(), 0, 1), |a| (a.samples.as_ptr(), a.frames(), a.sr));
    let mut p = Playing { samples, frames, rate: sr, at: st.pos, gain: st.gain * st.volume, playing: st.playing && st.audio.is_some() };
    // SAFETY: the sound is there during the call, and C fills just this buffer.
    unsafe { preview_fill(&mut p, out.as_mut_ptr(), out.len(), channels, rate) }
    if st.audio.is_some() {
        (st.pos, st.playing) = (p.at, p.playing);
    }
}

impl Preview {
    fn ensure_stream(&mut self, device: Option<&str>) {
        if self.stream.as_ref().is_some_and(|s| !s.lost()) && self.device.as_deref() == device {
            return;
        }
        self.stream = None;
        self.device = device.map(|s| s.to_string());
        let state = self.state.clone();
        let make = |form: SoundOutForm| move |data: &mut [f32]| render(&mut state.lock(), data, form.channels as usize, form.rate);
        match crate::audio::open_or_default(device, 0, 0, make) {
            Ok(s) => {
                self.stream = Some(s);
                self.error = None;
            }
            Err(e) => self.error = Some(e),
        }
    }

    /// Play `track` from `frac` (0–1) of its length. The file is decoded on its own thread the
    /// first time; a click in the track already previewing only moves the position ("Skip").
    pub fn play(&mut self, track: i64, path: &str, frac: f64, gain: f32, device: Option<&str>, ctx: &crate::context::Context) {
        self.ensure_stream(device);
        let mut st = self.state.lock();
        st.error = None;
        st.gain = gain;
        if st.track == Some(track) {
            if let Some(a) = &st.audio {
                st.pos = frac.clamp(0.0, 1.0) * a.frames() as f64;
                st.playing = true;
            } else {
                st.pending = Some(frac);
            }
            return;
        }
        st.generation += 1;
        let gen = st.generation;
        st.track = Some(track);
        st.audio = None;
        st.playing = false;
        st.pos = 0.0;
        st.pending = Some(frac);
        drop(st);
        let state = self.state.clone();
        let path = path.to_string();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let r = crate::audio::decode_file(&path);
            let mut st = state.lock();
            if st.generation != gen {
                return;
            }
            match r {
                Ok(a) => {
                    let f = st.pending.take().unwrap_or(0.0);
                    st.pos = f.clamp(0.0, 1.0) * a.frames() as f64;
                    st.audio = Some(Arc::new(a));
                    st.playing = true;
                }
                Err(e) => {
                    st.track = None;
                    st.error = Some(e.to_string());
                }
            }
            drop(st);
            ctx.again();
        });
    }

    pub fn stop(&mut self) {
        let mut st = self.state.lock();
        st.generation += 1;
        st.playing = false;
        st.track = None;
        st.audio = None;
        st.pending = None;
    }

    /// The previewing track and its position as a fraction of the track (None while decoding).
    pub fn status(&self) -> Option<(i64, Option<f64>)> {
        let mut st = self.state.lock();
        let t = st.track?;
        match &st.audio {
            Some(a) => {
                if !st.playing {
                    // Reached the end.
                    st.track = None;
                    st.audio = None;
                    return None;
                }
                Some((t, Some(st.pos / a.frames().max(1) as f64)))
            }
            None => Some((t, None)),
        }
    }

    pub fn set_volume(&self, v: f32) {
        self.state.lock().volume = v;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_resampled_and_stops_at_the_end() {
        // 1000 frames of a ramp at 22050 Hz played on a 44100 Hz stereo device: 2 output
        // frames per source frame, then silence and playing = false.
        let samples: Vec<f32> = (0..1000).flat_map(|i| [i as f32 / 1000.0, -(i as f32) / 1000.0]).collect();
        let a = Arc::new(Decoded { sr: 22050, samples, raw_frames: 1000, damaged: 0, truncated: false });
        let mut st = PvState { audio: Some(a), playing: true, volume: 0.5, gain: 2.0, pos: 100.0, ..Default::default() };
        let mut out = vec![9.0f32; 400];
        render(&mut st, &mut out, 2, 44100);
        assert!((st.pos - 200.0).abs() < 1e-6);
        assert!((out[0] - 0.1).abs() < 1e-5 && (out[1] + 0.1).abs() < 1e-5);
        // Half-way between source frames 100 and 101.
        assert!((out[2] - 0.1005).abs() < 1e-5);
        let mut out = vec![9.0f32; 4000];
        render(&mut st, &mut out, 2, 44100);
        assert!(!st.playing);
        assert_eq!(*out.last().unwrap(), 0.0);
        // Not playing: silence, position unchanged.
        let p = st.pos;
        let mut out = vec![9.0f32; 16];
        render(&mut st, &mut out, 2, 44100);
        assert!(out.iter().all(|s| *s == 0.0) && st.pos == p);
    }
}
