//! Track analysis: waveform bands, tempo + beat grid, key and loudness.
//! See the individual analysis modules for the reader, filter and model parameters.

use crate::audio::Decoded;
use crate::model::{BeatGrid, Waveform};
use anyhow::Result;
use rustfft::{num_complex::Complex, FftPlanner};

#[derive(Clone, Debug)]
pub struct AnalysisSettings {
    pub bpm_min: f64,
    pub bpm_max: f64,
    pub do_grid: bool,
    pub do_key: bool,
    /// Loudness the auto gain aims for (LUFS).
    pub target_lufs: f64,
    /// Analysis Mode "Dynamic": the grid follows tempo changes (several anchors).
    pub dynamic: bool,
    /// High precision mode at submission. A later request can use different preferences.
    pub hp_mode: u8,
    /// Vocal detection (rekordbox's, `vocal_rb`), Preferences > Analysis > Vocal.
    pub vocal: bool,
    /// Enhanced (beta) key analysis (recordbox's own, `key_nn.rs`): the network's key as well.
    pub key_nn: bool,
    /// Optional second estimate from all twelve transpositions. Implies no
    /// change to the normal key or beat detector.
    pub key_pitch: bool,
}

pub mod mp3_timebase;
pub mod rbcheck;
pub mod rb_reader;
pub mod rb_hp;
pub mod rb_beat1;
pub(crate) mod rb_wave;
#[cfg(test)]
mod quality;

impl Default for AnalysisSettings {
    fn default() -> Self {
        AnalysisSettings { bpm_min: 70.0, bpm_max: 180.0, do_grid: true, do_key: true, target_lufs: -10.0, dynamic: false, hp_mode: rb_hp::current_mode(), vocal: true, key_nn: false, key_pitch: false }
    }
}

pub const BPM_RANGES: [(f64, f64); 10] = [
    (70.0, 180.0),
    (48.0, 95.0),
    (58.0, 115.0),
    (68.0, 135.0),
    (78.0, 155.0),
    (88.0, 175.0),
    (98.0, 195.0),
    (108.0, 215.0),
    (118.0, 235.0),
    (128.0, 255.0),
];

pub struct AnalysisResult {
    pub duration: f64,
    /// Length in sample frames of the file's full (untrimmed) decode; the original counts
    /// waveform frames and beats over this length.
    pub raw_samples: u64,
    pub sample_rate: u32,
    pub bpm: f64,
    pub grid: Option<BeatGrid>,
    pub key: i32,
    pub wave: Waveform,
    pub gain_db: f32,
    /// Linear sample peak of the measured audio (0 when unavailable).
    pub peak: f32,
    /// Vocal levels 0–4 per 1024 samples at 22,050 Hz (`vocal_rb`), when detected.
    pub vocal: Option<Vec<u8>>,
    /// The Enhanced (beta) key, when it was asked for and the model is there (`key` stays the
    /// rekordbox-compatible one).
    pub key_nn: Option<crate::key_nn::NnKey>,
}

/// `PREPDECK_BEAT=own`: use recordbox's own tempo/grid estimator instead of the port of
/// rekordbox's beat library.
pub fn own_beat_engine() -> bool {
    std::env::var("PREPDECK_BEAT").map(|v| v == "own").unwrap_or(false)
}

pub fn analyze_file(path: &str, s: &AnalysisSettings) -> Result<AnalysisResult> {
    analyze_with_grid(path, s, None)
}

/// A grid supplied by a library, an edit or a sample pack is authoritative.
/// Use it for the key and keep the independent waveform filters.
pub(crate) fn analyze_with_grid(path: &str, s: &AnalysisSettings, supplied: Option<&BeatGrid>) -> Result<AnalysisResult> {
    analyze_with_track_grid(path, s, supplied.map(|g| (g, g.first_bpm())))
}

/// For variable-tempo tracks the library BPM can differ from the first beat.
pub(crate) fn analyze_with_track_grid(path: &str, s: &AnalysisSettings, supplied: Option<(&BeatGrid, f64)>) -> Result<AnalysisResult> {
    analyze_track(path, s, supplied.map(|(grid, bpm)| SavedGrid { grid, bpm, search_first: false }))
}

#[derive(Clone, Copy)]
pub(crate) struct SavedGrid<'a> {
    pub grid: &'a BeatGrid,
    pub bpm: f64,
    /// Analyze Track searches first, then uses the saved beats for the key
    /// only if that fresh search returns no beats.
    pub search_first: bool,
}

pub(crate) fn analyze_track(path: &str, s: &AnalysisSettings, saved: Option<SavedGrid>) -> Result<AnalysisResult> {
    let (dec, mp3) = crate::audio::decode_for_analysis(path)?;
    // The voice detector must hear the same packet boundaries as every
    // other analyser. Decoding the file again can restore a pending MP3 tail.
    let mut r = analyze_pcm(&dec, s, mp3, saved);
    if s.key_nn && s.do_key {
        r.key_nn = crate::key_nn::detect_with_pitch(path, &dec, s.key_pitch);
    }
    Ok(r)
}

/// Analyze Key uses the same file reader and stereo detector as a full
/// analysis. It never builds a waveform, measures gain or separates stems.
pub(crate) fn analyze_key_file(path: &str, s: &AnalysisSettings, supplied: Option<(&BeatGrid, f64)>) -> Result<(i32, Option<crate::key_nn::NnKey>)> {
    let (orig, _) = crate::audio::decode_for_analysis(path)?;
    let key = {
        let conv = rb_reader::for_analysis(&orig);
        saved_grid_key(conv.as_ref().unwrap_or(&orig), supplied)
    };
    let nn = if s.key_nn { crate::key_nn::detect_with_pitch(path, &orig, s.key_pitch) } else { None };
    Ok((key, nn))
}

/// Key-only analysis uses the saved beat numbers and whole milliseconds.
/// Without beats, the reference detector takes the whole-track result.
fn saved_grid_key(dec: &Decoded, supplied: Option<(&BeatGrid, f64)>) -> i32 {
    let (grid, bpm) = supplied.map_or((None, 0.), |(g, bpm)| (Some(g), bpm));
    crate::key::detect_key_stereo(&dec.samples, dec.sr, bpm, grid)
}

pub fn analyze_decoded(orig: &Decoded, s: &AnalysisSettings) -> AnalysisResult {
    analyze_pcm(orig, s, false, None)
}

fn analyze_pcm(orig: &Decoded, s: &AnalysisSettings, mp3: bool, saved: Option<SavedGrid>) -> AnalysisResult {
    // Files at rates other than 44.1 / 48 kHz are analysed after rekordbox's own converter, as
    // rekordbox's reader delivers them (analysis/rb_reader.rs).
    let conv = rb_reader::for_analysis(orig);
    let dec = conv.as_ref().unwrap_or(orig);
    let mono = dec.mono();
    let sr = dec.sr as f64;
    let mut wave = waveform(&mono, sr);
    let saved = saved.filter(|prior| !prior.grid.is_empty());
    let supplied = saved.filter(|prior| !prior.search_first);
    wave.measured = rb_wave::measure(dec, mp3 && conv.is_none(), s.do_grid && supplied.is_none()).map(std::sync::Arc::new);
    let rb_beat1::TempoAnalysis { bpm, grid, key_beats } = if let Some(prior) = supplied {
        let bpm = if prior.bpm > 0. { prior.bpm } else { prior.grid.first_bpm() };
        rb_beat1::TempoAnalysis::plain((bpm, Some(prior.grid.clone())))
    } else {
        fresh_tempo(dec, &mono, s)
    };
    drop(mono);
    let key = if !s.do_key {
        -1
    } else if supplied.is_some() || grid.is_none() {
        saved_grid_key(dec, saved.map(|prior| (prior.grid, prior.bpm)))
    } else if let Some(windows) = key_beats {
        crate::key::detect_key_beats(&dec.samples, dec.sr, bpm, &windows)
    } else {
        crate::key::detect_key_stereo(&dec.samples, dec.sr, bpm, grid.as_ref())
    };
    let (lufs, peak) = loudness_and_peak(dec);
    // No measurement stays unavailable (NaN), never a usable 0 dB or an infinite gain.
    let gain_db = if lufs.is_finite() { (s.target_lufs - lufs).clamp(-24.0, 24.0) as f32 } else { f32::NAN };
    let vocal = if s.vocal { crate::vocal_rb::analyse(dec) } else { None };
    AnalysisResult { duration: orig.duration(), raw_samples: orig.raw_frames as u64, sample_rate: orig.sr, bpm, grid, key, wave, gain_db, peak, vocal, key_nn: None }
}

/// Tempo and grid exactly as `analyze_decoded` makes them. `mono` = `dec.mono()`.
pub fn tempo_and_grid_for(dec: &Decoded, mono: &[f32], s: &AnalysisSettings) -> (f64, Option<BeatGrid>) {
    fresh_tempo(dec, mono, s).playback()
}

fn fresh_tempo(dec: &Decoded, mono: &[f32], s: &AnalysisSettings) -> rb_beat1::TempoAnalysis {
    use rb_beat1::TempoAnalysis;
    if !s.do_grid {
        return TempoAnalysis::plain((0., None));
    }
    rb_hp::dispatch(dec, s, || {
        if !own_beat_engine() {
            if let Some(mut tempo) = rb_beat1::tempo_for_analysis(&dec.samples, dec.sr, s.dynamic, s.bpm_min, s.bpm_max) {
                // Normal's final phase check is local to a fresh beat job.
                // Supplied grids, Dynamic and HP use their own timing.
                if !s.dynamic && s.hp_mode == 0 {
                    tempo.correct_phase(dec);
                }
                return tempo;
            }
        }
        let sr = dec.sr as f64;
        TempoAnalysis::plain(if s.dynamic {
            crate::c_beats::find(mono, sr, s.bpm_min, s.bpm_max, true)
        } else {
            tempo_and_grid(mono, sr, s.bpm_min, s.bpm_max)
        })
    })
}

// ------------------------------------------------------------------------------------------
// Filters
// ------------------------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    pub fn new(kind: &str, f: f64, q: f64, sr: f64, gain_db: f64) -> Biquad {
        let w = 2.0 * std::f64::consts::PI * f / sr;
        let (sn, cs) = (w.sin(), w.cos());
        let alpha = sn / (2.0 * q);
        let a = 10f64.powf(gain_db / 40.0);
        let (b0, b1, b2, a0, a1, a2) = match kind {
            "lp" => ((1.0 - cs) / 2.0, 1.0 - cs, (1.0 - cs) / 2.0, 1.0 + alpha, -2.0 * cs, 1.0 - alpha),
            "hp" => ((1.0 + cs) / 2.0, -(1.0 + cs), (1.0 + cs) / 2.0, 1.0 + alpha, -2.0 * cs, 1.0 - alpha),
            "hs" => {
                let sq = 2.0 * a.sqrt() * alpha;
                (
                    a * ((a + 1.0) + (a - 1.0) * cs + sq),
                    -2.0 * a * ((a - 1.0) + (a + 1.0) * cs),
                    a * ((a + 1.0) + (a - 1.0) * cs - sq),
                    (a + 1.0) - (a - 1.0) * cs + sq,
                    2.0 * ((a - 1.0) - (a + 1.0) * cs),
                    (a + 1.0) - (a - 1.0) * cs - sq,
                )
            }
            _ => (1.0, 0.0, 0.0, 1.0, 0.0, 0.0),
        };
        Biquad { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: a1 / a0, a2: a2 / a0, z1: 0.0, z2: 0.0 }
    }
    #[inline]
    pub fn run(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

// ------------------------------------------------------------------------------------------
// Waveform: 150 frames per second, peak of full / low / mid / high bands.
// ------------------------------------------------------------------------------------------

pub fn waveform(mono: &[f32], sr: f64) -> Waveform {
    Waveform { frames: crate::c_waveform::columns(mono, sr), measured: None }
}

// ------------------------------------------------------------------------------------------
// Tempo and beat grid
// ------------------------------------------------------------------------------------------

/// Tempo and a grid of that one tempo, with recordbox's own method (c/src/beats.h).
pub fn tempo_and_grid(mono: &[f32], sr: f64, bpm_min: f64, bpm_max: f64) -> (f64, Option<BeatGrid>) {
    crate::c_beats::find(mono, sr, bpm_min, bpm_max, false)
}

/// Recompute a grid's BPM by tapping intervals etc. is UI work; this helper fits a constant
/// tempo for "Analyze from current position" style edits.
pub fn shift_grid(g: &BeatGrid, seconds: f64) -> BeatGrid {
    let mut shifted = BeatGrid::with_listed(g.anchors.iter().map(|a| crate::model::GridAnchor { time: a.time + seconds, ..*a }).collect(), g.current_list().unwrap_or_default().iter().map(|&(t, b, n)| (t + seconds, b, n)).collect());
    shifted.bar_origin = g.bar_origin;
    shifted
}

// ------------------------------------------------------------------------------------------
// Key detection: chroma profile correlated with major/minor key templates.
// ------------------------------------------------------------------------------------------

const MAJOR: [f64; 12] = [6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88];
const MINOR: [f64; 12] = [6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17];

pub fn detect_key(mono: &[f32], sr: f64) -> i32 {
    // Downsample by an integer factor to ~11 kHz with a simple low-pass.
    let factor = ((sr / 11025.0).round() as usize).max(1);
    let mut lp1 = Biquad::new("lp", 4000.0, 0.707, sr, 0.0);
    let mut lp2 = Biquad::new("lp", 4000.0, 0.707, sr, 0.0);
    let mut ds = Vec::with_capacity(mono.len() / factor + 1);
    for (i, &x) in mono.iter().enumerate() {
        let y = lp2.run(lp1.run(x as f64));
        if i % factor == 0 {
            ds.push(y as f32);
        }
    }
    let dsr = sr / factor as f64;
    let nfft = 8192usize;
    let hop = 4096usize;
    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(nfft);
    let win: Vec<f32> = (0..nfft).map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / nfft as f32).cos()).collect();
    // Bin -> pitch class weights (55 Hz .. 1760 Hz).
    let mut map: Vec<(usize, usize, f32)> = vec![];
    for b in 1..nfft / 2 {
        let f = b as f64 * dsr / nfft as f64;
        if !(55.0..=1760.0).contains(&f) {
            continue;
        }
        let midi = 69.0 + 12.0 * (f / 440.0).log2();
        let nearest = midi.round();
        let dev = (midi - nearest).abs();
        if dev > 0.35 {
            continue;
        }
        let pc = (nearest as i64).rem_euclid(12) as usize;
        let w = (1.0 - dev / 0.35) as f32;
        // Emphasise bass/mid register where harmony lives.
        let reg = if f < 220.0 { 1.4 } else if f < 900.0 { 1.0 } else { 0.6 };
        map.push((b, pc, w * reg));
    }
    let mut chroma = [0f64; 12];
    let mut buf = vec![Complex::new(0f32, 0f32); nfft];
    let mut start = 0;
    while start + nfft <= ds.len() {
        for i in 0..nfft {
            buf[i] = Complex::new(ds[start + i] * win[i], 0.0);
        }
        fft.process(&mut buf);
        let mut frame = [0f64; 12];
        let mut tot = 0.0;
        for &(b, pc, w) in &map {
            let m = buf[b].norm() as f64;
            frame[pc] += (m * w as f64).sqrt();
            tot += m;
        }
        if tot > 1e-3 {
            let s: f64 = frame.iter().sum();
            for k in 0..12 {
                chroma[k] += frame[k] / s.max(1e-9);
            }
        }
        start += hop;
    }
    if chroma.iter().sum::<f64>() <= 0.0 {
        return -1;
    }
    let corr = |prof: &[f64; 12], root: usize| -> f64 {
        let xm = chroma.iter().sum::<f64>() / 12.0;
        let ym = prof.iter().sum::<f64>() / 12.0;
        let (mut num, mut dx, mut dy) = (0.0, 0.0, 0.0);
        for i in 0..12 {
            let x = chroma[(i + root) % 12] - xm;
            let y = prof[i] - ym;
            num += x * y;
            dx += x * x;
            dy += y * y;
        }
        num / (dx * dy).sqrt().max(1e-12)
    };
    let mut best = (-2.0, 0usize, false);
    for root in 0..12 {
        let a = corr(&MAJOR, root);
        if a > best.0 {
            best = (a, root, false);
        }
        let b = corr(&MINOR, root);
        if b > best.0 {
            best = (b, root, true);
        }
    }
    crate::model::key_from_pitch(best.1 as i32, best.2)
}

// ------------------------------------------------------------------------------------------
// Loudness (ITU-R BS.1770 style: K-weighting, 400 ms blocks, absolute + relative gating)
// ------------------------------------------------------------------------------------------

/// Integrated loudness (LUFS) as rekordbox's library analysis measures it (rekordbox-rea
/// reports/loudness-and-auto-gain.md and loudness-analysis-feed.md): the file is read in
/// two-second blocks and only every F-th block is measured, F = min(16, floor(D / 30) + 1)
/// for D whole seconds; samples are truncated to 16 bits; the selected blocks run through one
/// continuous EBU R128 measurement (K-weighting, 400 ms windows every 100 ms, absolute gate
/// -70 LUFS, relative gate -10 LU, both inclusive). Negative infinity when there is too
/// little audio.
pub fn loudness(dec: &Decoded) -> f64 {
    loudness_and_peak(dec).0
}

/// The frames rekordbox's analysis reads of a track `frames` long: `CBeatAnalyzeThread::analyze`
/// (0x1001528c4) takes the reader's length minus one as the total for every analyser (beat,
/// key, vocal, loudness, phrase), so the last frame is never read.
pub fn analysed_frames(frames: usize) -> usize {
    frames.saturating_sub(1)
}

/// Loudness as [`loudness`] plus the linear sample peak of the same measured (16-bit
/// truncated, block-sampled) samples, as rekordbox measures both together.
pub fn loudness_and_peak(dec: &Decoded) -> (f64, f32) {
    let rate = dec.sr as usize;
    let frames = dec.frames();
    if rate == 0 || frames == 0 {
        return (f64::NEG_INFINITY, 0.0);
    }
    let frames = analysed_frames(frames);
    let stride = (frames / rate / 30 + 1).min(16);
    let mut measured = crate::c_loudness::Loudness::new(dec.sr);
    let mut block = Vec::with_capacity(4 * rate);
    for samples in dec.samples[..frames * 2].chunks(4 * rate).step_by(stride) {
        block.clear();
        block.extend(samples.iter().map(|x| (x * 32768.0).clamp(-32768.0, 32767.0).trunc() / 32768.0));
        measured.feed(&block);
    }
    (measured.lufs(), measured.peak())
}

#[cfg(test)]
mod loudness_tests {
    use super::*;

    fn tone(secs: f64, sr: u32, amp: f32) -> Decoded {
        let n = (secs * sr as f64) as usize;
        let samples: Vec<f32> = (0..n).flat_map(|i| {
            let v = amp * (2.0 * std::f32::consts::PI * 997.0 * i as f32 / sr as f32).sin();
            [v, v]
        }).collect();
        Decoded { sr, samples, raw_frames: n, damaged: 0, truncated: false }
    }

    #[test]
    fn steady_tone_and_block_sampling() {
        // A steady tone measures the same whether every block or every 16th is fed.
        let short = loudness(&tone(20.0, 44100, 0.1));
        let long = loudness(&tone(500.0, 44100, 0.1));
        assert!((short - long).abs() < 0.05, "{short} vs {long}");
        // 997 Hz at amplitude 0.1 in both channels: mean square 0.005 per channel, summed
        // -20 dB, minus 0.691, plus K-weighting's small gain near 1 kHz: about -20.3 LUFS.
        assert!(short > -20.8 && short < -19.8, "{short}");
        // The sample peak comes with it (16-bit truncated, so just under 0.1).
        let (_, pk) = loudness_and_peak(&tone(20.0, 44100, 0.1));
        assert!(pk > 0.0995 && pk <= 0.1, "{pk}");
        // Silence and too-short audio have no loudness.
        assert!(loudness(&tone(10.0, 44100, 0.0)).is_infinite());
        assert!(loudness(&tone(0.2, 48000, 0.1)).is_infinite());
        // rekordbox's gain for it: -10 - L.
        assert!(((-10.0 - short) - (-10.0 - long)).abs() < 0.05);
    }

    #[test]
    fn loudness_keeps_gate_history_across_uneven_input() {
        for rate in [44100, 48000, 44117] {
            let d = tone(3.4, rate, 0.125);
            let measure = |size: usize| {
                let mut l = crate::c_loudness::Loudness::new(rate);
                d.samples.chunks(size).for_each(|c| l.feed(c));
                l.lufs()
            };
            let whole = measure(d.samples.len());
            assert!(whole.is_finite());
            for size in [2, 2050, 16384, 2 * rate as usize] {
                assert!((measure(size) - whole).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn loudness_uses_complete_windows_and_both_channel_peaks() {
        let mut d = tone(0.4, 48000, 0.1);
        assert_eq!(loudness(&d), f64::NEG_INFINITY);
        d.samples[1] = (12345.875 / 32768.) as f32;
        d.samples.extend_from_slice(&[1., -1.]); // reader stops one frame early
        let (level, peak) = loudness_and_peak(&d);
        assert!(level.is_finite());
        assert_eq!(peak, 12345. / 32768.);
        d.samples[0] = -1.1;
        assert_eq!(loudness_and_peak(&d).1, 1.);
    }

    #[test]
    fn only_selected_blocks_count() {
        // 100 s: F = 4, so blocks 0, 4, 8, ... (2 s each) are measured. A loud section placed
        // only in unselected blocks does not change the result.
        let mut d = tone(100.0, 44100, 0.05);
        let sr = 44100usize;
        for blk in [1usize, 2, 3] {
            for i in blk * 2 * sr..(blk + 1) * 2 * sr {
                d.samples[2 * i] *= 10.0;
                d.samples[2 * i + 1] *= 10.0;
            }
        }
        let base = loudness(&tone(100.0, 44100, 0.05));
        assert!((loudness(&d) - base).abs() < 0.01);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn click_track(bpm: f64, secs: f64, sr: f64, offset: f64) -> Vec<f32> {
        let n = (secs * sr) as usize;
        let mut v = vec![0f32; n];
        let p = 60.0 / bpm;
        let mut t = offset;
        let mut k = 0;
        while t < secs {
            let start = (t * sr) as usize;
            let amp = if k % 4 == 0 { 1.0 } else { 0.6 };
            for i in 0..(0.08 * sr) as usize {
                if start + i < n {
                    let env = (-(i as f64) / (0.015 * sr)).exp();
                    v[start + i] += (amp * env * (2.0 * std::f64::consts::PI * 60.0 * i as f64 / sr).sin()) as f32;
                }
            }
            t += p;
            k += 1;
        }
        // hats on offbeats
        let mut t = offset + p / 2.0;
        while t < secs {
            let start = (t * sr) as usize;
            for i in 0..(0.01 * sr) as usize {
                if start + i < n {
                    let noise = ((i * 7919 % 97) as f32 / 97.0 - 0.5) * 0.2;
                    v[start + i] += noise;
                }
            }
            t += p;
        }
        v
    }

    #[test]
    fn detects_tempo_and_phase() {
        for &(bpm, off) in &[(128.0, 0.31), (122.0, 0.05), (140.0, 0.2), (174.0, 0.12)] {
            let sr = 44100.0;
            let x = click_track(bpm, 40.0, sr, off);
            let (got, grid) = tempo_and_grid(&x, sr, 70.0, 180.0);
            assert!((got - bpm).abs() < 0.02, "bpm {bpm} got {got}");
            let g = grid.unwrap();
            let first = g.anchors[0].time;
            let p = 60.0 / bpm;
            let err = ((first - off) / p - ((first - off) / p).round()).abs() * p;
            assert!(err < 0.012, "phase err {err} for {bpm}");
            // the loud beat is the downbeat
            let beats = g.beats(40.0);
            let b1 = beats.iter().find(|b| (b.time - off).abs() < 0.02).unwrap();
            assert_eq!(b1.beat, 1, "downbeat for {bpm}");
        }
    }

    #[test]
    fn detects_key_of_chord() {
        let sr = 22050.0;
        let n = (sr * 10.0) as usize;
        // A minor triad: A3 C4 E4 with octaves
        let freqs = [220.0, 261.63, 329.63, 110.0, 440.0];
        let x: Vec<f32> = (0..n)
            .map(|i| freqs.iter().map(|f| (2.0 * std::f64::consts::PI * f * i as f64 / sr).sin() as f32 * 0.15).sum())
            .collect();
        let k = detect_key(&x, sr);
        assert_eq!(crate::model::key_name(k, false), "Am");
    }
}

#[cfg(test)]
mod real_files {
    #[test]
    #[ignore]
    fn analyze_env_files() {
        let list = std::env::var("PREPDECK_AUDIO").unwrap_or_default();
        for p in list.split('|').filter(|s| !s.is_empty()) {
            let t0 = std::time::Instant::now();
            match super::analyze_file(p, &Default::default()) {
                Ok(r) => {
                    let g = r.grid.unwrap();
                    eprintln!("{:.1}s bpm {:.2} first {:.3} beat {} key {} gain {:.1} dur {:.1} :: {}", t0.elapsed().as_secs_f64(), r.bpm, g.anchors[0].time, g.anchors[0].beat, crate::model::key_name(r.key, false) + "/" + &crate::model::key_alnum(r.key), r.gain_db, r.duration, p.rsplit('/').next().unwrap());
                }
                Err(e) => eprintln!("ERR {e} :: {p}"),
            }
        }
    }
}

#[cfg(test)]
mod decode_probe {
    /// Writes the first 30 s of each decoded file (left channel, f32 LE) to PREPDECK_DUMP_PCM so
    /// the start offset can be compared with another decoder. PREPDECK_AUDIO = paths joined by '|'.
    #[test]
    #[ignore]
    fn dump_decoded_head() {
        let Ok(dir) = std::env::var("PREPDECK_DUMP_PCM") else { return };
        let list = std::env::var("PREPDECK_AUDIO").unwrap_or_default();
        for (i, p) in list.split('|').filter(|s| !s.is_empty()).enumerate() {
            let Ok(d) = crate::audio::decode_file(p) else { continue };
            let n = (d.sr as usize * 30).min(d.frames());
            let bytes: Vec<u8> = d.samples.chunks_exact(2).take(n).flat_map(|c| c[0].to_le_bytes()).collect();
            std::fs::write(format!("{dir}/{i}.f32"), bytes).unwrap();
            eprintln!("{i}\t{}\t{}\t{:?}\t{p}", d.frames(), d.raw_frames, crate::audio::mp3_timing_class(p));
        }
    }
}

#[cfg(test)]
mod ground_truth {
    /// Compare analysis with reference grids: PREPDECK_GT = tsv of "path\tbeat,bpm100,ms;..."
    #[test]
    #[ignore]
    fn compare_reference_grids() {
        let Ok(f) = std::env::var("PREPDECK_GT") else { return };
        let text = std::fs::read_to_string(f).unwrap();
        let rows: Vec<(String, Vec<(u8, f64, f64)>)> = text
            .lines()
            .filter_map(|l| {
                let (p, b) = l.split_once('\t')?;
                let beats = b.split(';').filter_map(|x| {
                    let v: Vec<f64> = x.split(',').filter_map(|n| n.parse().ok()).collect();
                    (v.len() == 3).then(|| (v[0] as u8, v[1] / 100.0, v[2] / 1000.0))
                }).collect();
                Some((p.to_string(), beats))
            })
            .collect();
        let results = std::sync::Mutex::new(vec![]);
        let chunks: Vec<_> = rows.chunks((rows.len() / 8).max(1)).collect();
        std::thread::scope(|s| {
            for ch in chunks {
                let results = &results;
                s.spawn(move || {
                    for (p, beats) in ch {
                        let Ok(r) = super::analyze_file(p, &Default::default()) else { continue };
                        let Some(g) = r.grid else { continue };
                        let (rb, rbpm, rt) = beats[0];
                        let period = 60.0 / rbpm;
                        let mine = g.anchors[0].time;
                        let mut d = (mine - rt) / period;
                        d -= d.round();
                        let phase_ms = d * period * 1000.0;
                        // downbeat: reference time of a "1"
                        let ref_one = rt + ((5 - rb as i32) % 4) as f64 * period;
                        let mine_beats = g.beats(30.0);
                        let near = crate::model::nearest_beat(&mine_beats, ref_one).map(|b| b.beat).unwrap_or(0);
                        results.lock().unwrap().push((p.rsplit('/').next().unwrap().to_string(), rbpm, r.bpm, phase_ms, near == 1));
                    }
                });
            }
        });
        let res = results.into_inner().unwrap();
        let n = res.len() as f64;
        let bpm_ok = res.iter().filter(|r| (r.1 - r.2).abs() < 0.02).count();
        let bpm_oct = res.iter().filter(|r| (r.1 - r.2).abs() >= 0.02).collect::<Vec<_>>();
        let ph: Vec<f64> = res.iter().filter(|r| (r.1 - r.2).abs() < 0.02).map(|r| r.3).collect();
        let mut abs: Vec<f64> = ph.iter().map(|x| x.abs()).collect();
        abs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let mean = ph.iter().sum::<f64>() / ph.len().max(1) as f64;
        let down = res.iter().filter(|r| r.4).count();
        eprintln!("tracks {n}  bpm exact {bpm_ok}  downbeat {down}");
        let mut sg = ph.clone();
        sg.sort_by(|a, b| a.partial_cmp(b).unwrap());
        eprintln!("phase median signed {:.1} ms", sg.get(sg.len() / 2).unwrap_or(&0.0));
        eprintln!("phase mean {mean:.1} ms, median |err| {:.1} ms, 90% {:.1} ms, within 5ms {}", abs.get(abs.len() / 2).unwrap_or(&0.0), abs.get(abs.len() * 9 / 10).unwrap_or(&0.0), abs.iter().filter(|x| **x <= 5.0).count());
        for r in bpm_oct {
            eprintln!("  BPM ref {:.2} mine {:.2} :: {}", r.1, r.2, r.0);
        }
        for r in res.iter().filter(|r| (r.1 - r.2).abs() < 0.02 && r.3.abs() > 0.0) {
            eprintln!("  phase {:.1} ms :: {}", r.3, r.0);
        }
    }
}

#[cfg(test)]
mod edge_input_tests {
    use super::*;

    #[test]
    fn waveform_keeps_peaks_and_energy_across_columns_and_a_one_sample_tail() {
        // Captured from the original per-sample accumulator. Adjacent
        // impulses straddle a boundary with filter history on both sides.
        for (sr, expected) in [
            (44100, [
                [255, 2, 38, 154, 37, 3, 10, 30],
                [96, 1, 18, 172, 11, 1, 4, 20],
                [64, 0, 2, 38, 128, 0, 3, 77],
            ]),
            (48000, [
                [255, 2, 35, 160, 36, 2, 9, 30],
                [96, 1, 16, 170, 11, 1, 4, 19],
                [64, 0, 1, 40, 128, 0, 3, 80],
            ]),
        ] {
            let n = sr / 150;
            let mut pcm = vec![0.; 2 * n + 1];
            pcm[0] = 1.;
            pcm[n - 1] = -0.75;
            pcm[n] = 0.375;
            pcm[2 * n] = 0.25;
            assert_eq!(waveform(&pcm, sr as f64).frames, expected);
        }
        assert!(waveform(&[], 44100.).frames.is_empty());
    }

    #[test]
    fn waveform_fractional_boundary_uses_the_original_sample_clock() {
        // Here 63 * hop rounds to an integer, but 34230 / hop is just
        // under 63. An unconditional ceil would move the impulse right.
        let mut pcm = vec![0.; 34232];
        pcm[34230] = 1.;
        let wave = waveform(&pcm, 81500.);
        assert_eq!(&wave.frames[62..], &[
            [255, 0, 2, 194, 22, 0, 0, 17],
            [0, 0, 8, 105, 0, 0, 15, 211],
        ]);
    }

    fn dec(samples: Vec<f32>) -> Decoded {
        let n = samples.len() / 2;
        Decoded { sr: 44100, samples, raw_frames: n, damaged: 0, truncated: false }
    }

    /// Silence, a single frame, an impulse and antiphase stereo analyse without panicking and
    /// without inventing tempo, key or loudness.
    #[test]
    fn degenerate_inputs() {
        let s = AnalysisSettings::default();
        let silent = analyze_decoded(&dec(vec![0.0; 44100 * 2 * 10]), &s);
        assert!(silent.gain_db.is_nan(), "silence has no loudness");
        assert!(silent.key < 0, "silence has no key");
        let one = analyze_decoded(&dec(vec![0.1, 0.1]), &s);
        assert!(one.gain_db.is_nan() && one.duration < 0.001);
        let mut imp = vec![0.0f32; 44100 * 2 * 5];
        imp[44100] = 1.0;
        imp[44101] = 1.0;
        let r = analyze_decoded(&dec(imp), &s);
        assert!(r.duration > 4.9);
        // Antiphase: the mono mix cancels, but loudness (per channel) does not.
        let anti: Vec<f32> = (0..44100 * 10).flat_map(|i| { let v = 0.1 * (i as f32 * 0.142).sin(); [v, -v] }).collect();
        let a = analyze_decoded(&dec(anti), &s);
        assert!(a.gain_db.is_finite());
    }
}

/// Process CPU seconds and peak resident bytes for the offline benchmark tests.
#[cfg(test)]
pub(crate) fn process_usage() -> (f64, i64) {
    let mut usage = std::mem::MaybeUninit::<libc::rusage>::uninit();
    // SAFETY: getrusage fills this platform's rusage on success.
    assert_eq!(unsafe { libc::getrusage(libc::RUSAGE_SELF, usage.as_mut_ptr()) }, 0);
    let usage = unsafe { usage.assume_init() };
    let seconds = |t: libc::timeval| t.tv_sec as f64 + t.tv_usec as f64 * 1e-6;
    (seconds(usage.ru_utime) + seconds(usage.ru_stime), usage.ru_maxrss)
}
