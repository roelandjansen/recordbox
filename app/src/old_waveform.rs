//! The waveform as it was made in Rust, to compare the C library with.

use crate::analysis::Biquad;
use crate::model::{Waveform, WAVE_FPS};

#[test]
fn the_c_library_makes_the_same_waveform() {
    let mut seed = 3u64;
    let mut rnd = move || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as f32 / (1u64 << 31) as f32
    };
    let mut compared = 0;
    for rate in [44100.0, 48000.0, 96000.0, 192000.0, 22050.0, 44117.0, 81500.0, 11025.0, 8000.0, 100.0] {
        for seconds in [0.0, 0.0001, 0.006, 0.0068, 1.0, 7.77, 20.0] {
            let (mut f, mut amp, mut noise) = (0.0, 0.0, 0.0);
            // Notes of changing loudness, over full scale at times, with silences.
            let mut x: Vec<f32> = (0..(seconds * rate) as usize).map(|i| {
                if i % (rate as usize / 4) == 0 {
                    (f, amp, noise) = (30.0 * 400f32.powf(rnd()), [0.0, 1e-4, 0.03, 0.3, 0.9, 1.4][(rnd() * 6.0) as usize], rnd());
                }
                ((std::f32::consts::TAU * f * i as f32 / rate as f32).sin() + (rnd() - 0.5) * noise) * amp
            }).collect();
            for bad in [None, Some(f32::NAN), Some(f32::INFINITY)] {
                if let (Some(v), Some(place)) = (bad, x.last_mut()) {
                    *place = v;
                }
                let new = super::columns(&x, rate);
                assert!(new == waveform(&x, rate).frames, "{rate} Hz, {seconds} s, {bad:?}");
                compared += new.len();
            }
        }
    }
    println!("{compared} columns are the same");
}

/// What both take for 20 minutes of music.
#[test]
#[ignore]
fn waveform_speed() {
    let x: Vec<f32> = (0..44100 * 1200).map(|i| (i as f32 * 0.01).sin() * 0.3).collect();
    let t = std::time::Instant::now();
    let new = super::columns(&x, 44100.0);
    let c = t.elapsed();
    let t = std::time::Instant::now();
    assert!(new == waveform(&x, 44100.0).frames);
    println!("C {c:?}, old {:?}", t.elapsed());
}

const LOW_CUT: f64 = 200.0;
const HIGH_CUT: f64 = 2500.0;

fn waveform(mono: &[f32], sr: f64) -> Waveform {
    let hop = sr / WAVE_FPS;
    let n = (mono.len() as f64 / hop).ceil() as usize;
    let mut lp1 = Biquad::new("lp", LOW_CUT, 0.707, sr, 0.0);
    let mut lp2 = Biquad::new("lp", LOW_CUT, 0.707, sr, 0.0);
    let mut hp1 = Biquad::new("hp", HIGH_CUT, 0.707, sr, 0.0);
    let mut hp2 = Biquad::new("hp", HIGH_CUT, 0.707, sr, 0.0);
    let mut mh = Biquad::new("hp", LOW_CUT, 0.707, sr, 0.0);
    let mut ml = Biquad::new("lp", HIGH_CUT, 0.707, sr, 0.0);
    // Keep just the current column's peaks and sums. The six filters
    // retain their history across the column boundaries.
    let mut start = 0;
    let mut frames = Vec::with_capacity(n);
    for i in 1..=n {
        // Locate the first sample in the next column. Reapply the
        // original division at the boundary for fractional hops.
        let mut end = ((i as f64 * hop) as usize).min(mono.len());
        if end < mono.len() && (end as f64) / hop < i as f64 {
            end += 1;
        }
        let mut peak = [0f64; 4];
        let mut sq = [0f64; 4];
        for &x in &mono[start..end] {
            let x = f64::from(x);
            let lo = lp2.run(lp1.run(x));
            let hi = hp2.run(hp1.run(x));
            let mi = ml.run(mh.run(x));
            for (k, v) in [x, lo, mi, hi].into_iter().enumerate() {
                peak[k] = peak[k].max(v.abs());
                sq[k] += v * v;
            }
        }
        let mut o = [0u8; 8];
        for k in 0..4 {
            o[k] = ((peak[k] as f32).min(1.0) * 255.0).round() as u8;
            let rms = (sq[k] / (end - start).max(1) as f64).sqrt();
            o[4 + k] = (rms * 510.0).round().min(255.0) as u8;
        }
        frames.push(o);
        start = end;
    }
    Waveform { frames, measured: None }
}
