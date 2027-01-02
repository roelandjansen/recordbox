//! What rekordbox's file readers deliver, where recordbox's decoder (symphonia) differs.
//!
//! rekordbox 7.2.19 reads FLAC with libFLAC (`rbxfrm::FileReadFlac`, 0x1028144b8 …): the
//! timeline is STREAMINFO's total samples, every frame decoded, positions past the end read as
//! silence. `c_sound_read` does the same.
//!
//! MP3s are read with the mpg123 library the installed rekordbox ships (`vocal_rb_mp3`; traced in
//! `rbxfrm::FileReadMp3`: 16-bit output, nothing trimmed, rekordbox's frame table timeline), so
//! every analysis gets the same 16-bit samples rekordbox's does. PREPDECK_MP3=own keeps symphonia.
//!
//! AAC is decoded with symphonia. rekordbox uses Apple's decoder; on the files compared the two were
//! sample-aligned and differed by up to one step of 16 bits (more on some ffmpeg-encoded files).

/// MP3s through rekordbox's mpg123 (installed and loadable, not switched off).
pub fn use_rb_mp3() -> bool {
    std::env::var("PREPDECK_MP3").map(|v| v != "own").unwrap_or(true) && crate::vocal_rb_mp3::library_loads()
}

/// rekordbox's sample rate converter (`rbxfrm::SampleRateConverter` with
/// `f2dsp::SamplingFunctionSRC<Float2>` / `c_src<Float2>`, 0x10284b490, 0x10288b0ec …
/// 0x10288d91c), which its reader puts in front of the analysis for files that are neither
/// 44.1 nor 48 kHz (`CBeatAnalyzeThread::analyze`: a multiple of 8000 Hz goes to 48 kHz,
/// anything else to 44.1 kHz; `ReaderImpl::setReader` adds the converter when the rates differ).
///
/// The converter is a polyphase FIR with 29 taps per phase: L = out/50 phases, M = in/50 input
/// steps; output k (phase p = k mod L) is Σ_j h_p[j] · x[⌊kM/L⌋ − 28 + j] (inputs before the
/// start are 0), accumulated in f32 with fused multiply-adds in the order j = 0, 28, 1, 27 … 13,
/// 15, 14 (`convolute_fine`). The taps come from a Kaiser-windowed sinc of 29·L points designed
/// in double precision (`initIdxAndIrForKaiser`): cut-off fc / max(L, M) of the virtual rate,
/// fc and β from a per-rate table (`SamplingFunctionSRC::init`), the window's Bessel function
/// as a 22-term series, h_p[j] = (float)(L · ir[L·(j + 1 + ⌊Mp/L⌋) − M·p − 1]). The output has
/// as many frames as outputs whose newest input lies inside the track (`calcOutputNum`); the
/// reader feeds zeros past the end. The 28-sample history makes the output lag the input by the
/// filter's half length (14 input samples), as in rekordbox.
pub mod rb_src {
    pub const TAPS: usize = 29;

    pub struct Src {
        pub l: usize,
        pub m: usize,
        pub idx: Vec<usize>,
        pub taps: Vec<[f32; TAPS]>,
    }

    /// (fc, β) of `SamplingFunctionSRC<Float2>::init` for a conversion.
    pub fn params(inr: u32, outr: u32) -> (f64, f64) {
        let c = f64::from_bits;
        match (inr, outr) {
            (44100, 48000) => (c(0x3FE147AE147AE148), 8.0),
            (44100, 96000) | (44100, 88200) => (c(0x3FE28F5C28F5C28F), 10.0),
            (48000, 44100) => (c(0x3FE0A3D70A3D70A4), 8.0),
            (48000, 96000) => (c(0x3FDCCCCCCCCCCCCD), 10.0),
            (96000, 44100) | (88200, 44100) => (c(0x3FE199999999999A), 6.0),
            (96000, 48000) => (c(0x3FDE147AE147AE14), 10.0),
            (44100, 176400) => (c(0x3FDEB851EB851EB8), 9.0),
            (44100, 192000) => (0.48, 9.0),
            _ => (c(0x3FDCCCCCCCCCCCCD), 12.0),
        }
    }

    /// The converter for `inr` → `outr` Hz; None where rekordbox's refuses (rates outside
    /// 8000 … 200,000 Hz or not multiples of 50).
    pub fn new(inr: u32, outr: u32) -> Option<Src> {
        if !(8000..=200_000).contains(&inr) || !(8000..=200_000).contains(&outr) || inr % 50 != 0 || outr % 50 != 0 {
            return None;
        }
        let (fc, beta) = params(inr, outr);
        let l = (outr / 50) as usize;
        let m = (inr / 50) as usize;
        let fcn = fc / l.max(m) as f64;
        let n = TAPS * l;
        let half = -((if (n as i32) < 0 { n as i32 + 1 } else { n as i32 }) >> 1);
        let two_pi_fc = fcn * f64::from_bits(0x401921fb54442d18);
        let pi = f64::from_bits(0x400921fb54442d18);
        let step = {
            let r = 1.0 / (n as f64 - 1.0);
            r + r
        };
        let hb = beta * 0.5;
        // 1 / (k!)², k = 0 … 21 (exact factorials).
        let inv_f2: Vec<f64> = (0..22)
            .map(|k: u32| {
                let mut f = 1.0f64;
                for i in 2..=k {
                    f *= i as f64;
                }
                1.0 / (f * f)
            })
            .collect();
        let mut ir = vec![0f64; n];
        for (i, v) in ir.iter_mut().enumerate() {
            let t = half + i as i32;
            let sinc = if t == 0 { fcn + fcn } else { (two_pi_fc * t as f64).sin() / (t as f64 * pi) };
            let u = i as f64 * step;
            let um1 = u + -1.0;
            let sq = u.mul_add(um1, -um1);
            let x = (1.0 - sq).sqrt() * hb;
            let (mut ix, mut ib) = (0f64, 0f64);
            let mut e = 0f64;
            for k in 0..22 {
                let p = e + e;
                ix = inv_f2[k].mul_add(x.powf(p), ix);
                ib = inv_f2[k].mul_add(hb.powf(p), ib);
                e += 1.0;
            }
            *v = ix * sinc / ib;
        }
        let idx: Vec<usize> = (0..l).map(|p| m * p / l).collect();
        let lf = l as f64;
        let taps = (0..l)
            .map(|p| {
                let mut h = [0f32; TAPS];
                for (j, t) in h.iter_mut().enumerate() {
                    let k = l + l * (j + idx[p]) - m * p - 1;
                    *t = (ir[k] * lf * 1.0) as f32;
                }
                h
            })
            .collect();
        Some(Src { l, m, idx, taps })
    }

    impl Src {
        /// Frames out for `n_in` frames in (`calcOutputNum` on a fresh converter): every k with
        /// ⌊kM/L⌋ < n_in.
        pub fn out_len(&self, n_in: usize) -> usize {
            (n_in * self.l).div_ceil(self.m)
        }

        /// Converts interleaved stereo (as the reader's floats) from the start of a track.
        pub fn run(&self, x: &[f32]) -> Vec<f32> {
            let n_in = x.len() / 2;
            let n_out = self.out_len(n_in);
            let mut out = vec![0f32; 2 * n_out];
            let at = |n: i64, c: usize| -> f32 {
                if n < 0 || n as usize >= n_in {
                    0.0
                } else {
                    x[2 * n as usize + c]
                }
            };
            for k in 0..n_out {
                let p = k % self.l;
                let base = ((k / self.l) * self.m + self.idx[p]) as i64 - 28;
                let h = &self.taps[p];
                for c in 0..2 {
                    let mut acc = 0f32;
                    for j in 0..14 {
                        acc = h[j].mul_add(at(base + j as i64, c), acc);
                        acc = h[28 - j].mul_add(at(base + 28 - j as i64, c), acc);
                    }
                    acc = h[14].mul_add(at(base + 14, c), acc);
                    out[2 * k + c] = acc;
                }
            }
            out
        }
    }
}

/// The rate rekordbox's analysis reads a file at (`CBeatAnalyzeThread::analyze`): 44.1 and 48 kHz
/// as they are, multiples of 8000 Hz at 48 kHz, anything else at 44.1 kHz.
pub fn analysis_rate(sr: u32) -> u32 {
    if sr == 44100 || sr == 48000 {
        sr
    } else if sr % 8000 == 0 {
        48000
    } else {
        44100
    }
}

/// The audio rekordbox's analysis gets for a decoded file at another rate than 44.1 / 48 kHz:
/// converted to the analysis rate with rekordbox's converter (None when no conversion is due,
/// or with PREPDECK_RBSRC=own).
pub fn for_analysis(dec: &crate::audio::Decoded) -> Option<crate::audio::Decoded> {
    let to = analysis_rate(dec.sr);
    if to == dec.sr || std::env::var("PREPDECK_RBSRC").map(|v| v == "own").unwrap_or(false) {
        return None;
    }
    let src = rb_src::new(dec.sr, to)?;
    let samples = src.run(&dec.samples);
    let frames = samples.len() / 2;
    Some(crate::audio::Decoded { sr: to, samples, raw_frames: frames, damaged: dec.damaged, truncated: dec.truncated })
}

#[cfg(test)]
mod src_tests {
    /// The port against rekordbox's own converter run by the oracle harness `rbsrc.c` (calls
    /// `SamplingFunctionSRC<Float2>` in the 7.2.19 slice the way `SampleRateConverter::fileRead`
    /// drives it). PREPDECK_SRC_IN = f32 stereo input, PREPDECK_SRC_OUT = '|'-separated
    /// "in_rate:out_rate:oracle_output.f32". Run with --ignored --nocapture.
    #[test]
    #[ignore]
    fn src_against_oracle() {
        let (Ok(inp), Ok(outs)) = (std::env::var("PREPDECK_SRC_IN"), std::env::var("PREPDECK_SRC_OUT")) else { return };
        let rd = |p: &str| -> Vec<f32> { std::fs::read(p).unwrap().chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect() };
        let x = rd(&inp);
        for o in outs.split('|') {
            let mut it = o.splitn(3, ':');
            let (a, b, f) = (it.next().unwrap().parse::<u32>().unwrap(), it.next().unwrap().parse::<u32>().unwrap(), it.next().unwrap());
            let want = rd(f);
            let got = super::rb_src::new(a, b).unwrap().run(&x);
            let same = got.iter().zip(&want).filter(|(p, q)| p.to_bits() == q.to_bits()).count();
            let maxd = got.iter().zip(&want).map(|(p, q)| (p - q).abs()).fold(0f32, f32::max);
            eprintln!("SRC {a} -> {b}: frames {} (oracle {}), bit-identical {same}/{}, max difference {maxd:e}", got.len() / 2, want.len() / 2, want.len());
        }
    }
}

#[cfg(test)]
mod src_beat {
    /// For each PREPDECK_AUDIO file ('|'-separated): the standard beat analysis of what this
    /// application's reader path gives (rekordbox's converter port to the analysis rate, one
    /// frame less), as "SRCBEAT <rate> <bpm×100> <first beat sample> <first beat number> <beats>"
    /// for comparison with the original converter + original beat analyser (scratch script).
    #[test]
    #[ignore]
    fn src_beat_check() {
        let Ok(list) = std::env::var("PREPDECK_AUDIO") else { return };
        for p in list.split('|') {
            let d = crate::audio::decode_file(p).unwrap();
            let conv = super::for_analysis(&d);
            let a = conv.as_ref().unwrap_or(&d);
            let (bpm, grid) = crate::analysis::rb_beat1::tempo_and_grid(&a.samples, a.sr, false, 70.0, 180.0).unwrap();
            let g = grid.unwrap();
            let first = g.anchors[0];
            eprintln!("SRCBEAT {} {} {:.3} {} frames {} :: {p}", a.sr, (bpm * 100.0).round(), first.time * 1000.0, first.beat, a.samples.len() / 2);
        }
    }
}
