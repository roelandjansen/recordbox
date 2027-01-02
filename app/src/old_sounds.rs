//! The demo loops and the preview of a track as they were made before the C library did it, and a comparison.

use crate::demo::DemoSpec;
use crate::preview::PvState;

fn freq(midi: f64) -> f64 {
    440.0 * 2f64.powf((midi - 69.0) / 12.0)
}

pub fn synth(spec: &DemoSpec, sr: u32) -> Vec<f32> {
    let srf = sr as f64;
    let beat = 60.0 / spec.bpm;
    let lead_in = 0.0;
    let total = lead_in + spec.bars as f64 * 4.0 * beat + 1.0;
    let n = (total * srf) as usize;
    let mut l = vec![0f32; n];
    let mut seed: u32 = 12345 + spec.root as u32;
    let mut rnd = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        (seed as f32 / u32::MAX as f32) * 2.0 - 1.0
    };
    let third = if spec.minor { 3 } else { 4 };
    let chord = [0, third, 7];
    let prog: [i32; 4] = if spec.minor { [0, 5, 0, 7] } else { [0, 5, 7, 0] };
    let base = 36 + spec.root as i64;
    let beats = spec.bars * 4;
    for k in 0..beats {
        let t0 = lead_in + k as f64 * beat;
        let s0 = (t0 * srf) as usize;
        let bar = k / 4;
        let section = bar / 8; // 8-bar phrases
        // Kick (skip in a breakdown section for variety).
        let breakdown = section == 1 && spec.bars > 16 && bar % 8 >= 4;
        if !breakdown || (spec.breaks && k % 4 != 1) {
            let amp = if k % 4 == 0 { 1.0 } else { 0.85 };
            for i in 0..(0.25 * srf) as usize {
                let t = i as f64 / srf;
                let f = 50.0 + 90.0 * (-t * 30.0).exp();
                let ph = 2.0 * std::f64::consts::PI * (50.0 * t + 90.0 / 30.0 * (1.0 - (-t * 30.0).exp()));
                let _ = f;
                let env = (-t * 9.0).exp();
                if s0 + i < n {
                    l[s0 + i] += (amp * 0.8 * env * ph.sin()) as f32;
                }
            }
        }
        // Off-beat hat.
        let h0 = ((t0 + beat / 2.0) * srf) as usize;
        for i in 0..(0.04 * srf) as usize {
            let env = (-(i as f64) / (0.008 * srf)).exp() as f32;
            if h0 + i < n {
                l[h0 + i] += rnd() * 0.18 * env;
            }
        }
        // Clap on 2 and 4.
        if k % 2 == 1 && !breakdown {
            for i in 0..(0.12 * srf) as usize {
                let env = (-(i as f64) / (0.03 * srf)).exp() as f32;
                if s0 + i < n {
                    l[s0 + i] += rnd() * 0.22 * env;
                }
            }
        }
        // Bass on off-beat 16ths, following the progression.
        let root = base + prog[bar % 4] as i64;
        let bf = freq(root as f64);
        for sub in [1usize, 2, 3] {
            let st = ((t0 + sub as f64 * beat / 4.0) * srf) as usize;
            for i in 0..(beat / 4.0 * srf * 0.9) as usize {
                let t = i as f64 / srf;
                let env = (-t * 6.0).exp();
                let v = (2.0 * std::f64::consts::PI * bf * t).sin() * 0.5 + (4.0 * std::f64::consts::PI * bf * t).sin() * 0.15;
                if st + i < n {
                    l[st + i] += (v * env * 0.35) as f32;
                }
            }
        }
        // Pad chord, one per bar.
        if k % 4 == 0 {
            for (ci, c) in chord.iter().enumerate() {
                let f = freq((base + 24 + prog[bar % 4] as i64 + *c as i64) as f64);
                let len = (4.0 * beat * srf) as usize;
                for i in 0..len {
                    let t = i as f64 / srf;
                    let env = (t * 8.0).min(1.0) * (1.0 - t / (4.0 * beat)).max(0.0);
                    let v = (2.0 * std::f64::consts::PI * f * t + ci as f64).sin() * 0.06 * env;
                    if s0 + i < n {
                        l[s0 + i] += v as f32;
                    }
                }
            }
        }
    }
    let peak = l.iter().fold(0f32, |m, v| m.max(v.abs())).max(1e-6);
    let mut out = Vec::with_capacity(n * 2);
    for v in l {
        let s = (v / peak * 0.89).tanh();
        out.push(s);
        out.push(s);
    }
    out
}

pub fn render(st: &mut PvState, out: &mut [f32], channels: usize, rate: u32) {
    for s in out.iter_mut() {
        *s = 0.0;
    }
    if !st.playing || channels == 0 {
        return;
    }
    let Some(a) = st.audio.clone() else { return };
    let frames = a.frames();
    let step = a.sr as f64 / rate.max(1) as f64;
    let g = st.gain * st.volume;
    for fr in out.chunks_mut(channels) {
        let i = st.pos.floor() as usize;
        if i + 1 >= frames {
            st.playing = false;
            break;
        }
        let t = (st.pos - i as f64) as f32;
        let l = a.samples[2 * i] * (1.0 - t) + a.samples[2 * i + 2] * t;
        let r = a.samples[2 * i + 1] * (1.0 - t) + a.samples[2 * i + 3] * t;
        match fr.len() {
            1 => fr[0] = 0.5 * (l + r) * g,
            _ => {
                fr[0] = l * g;
                fr[1] = r * g;
            }
        }
        st.pos += step;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::Decoded;
    use crate::{demo, preview};
    use rand::{rngs::StdRng, Rng, SeedableRng};
    use std::sync::Arc;

    #[test]
    fn demo_loops_sound_as_before() {
        let more = [DemoSpec { name: "short".into(), bpm: 97.3, root: 11, minor: false, breaks: false, bars: 3 }, DemoSpec { name: "Breaks".into(), bpm: 174.0, root: 4, minor: true, breaks: true, bars: 17 }];
        for (d, rate) in demo::demos().into_iter().zip([44100, 44100, 22050, 44100]).chain(more.into_iter().zip([48000, 8000])) {
            let (old, new) = (synth(&d, rate), demo::synth(&d, rate));
            assert_eq!(old.len(), new.len(), "{}", d.name);
            // (The powers of both languages need not end in the same bit.)
            let most = old.iter().zip(&new).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
            assert!(most < 1e-6, "{}: {most}", d.name);
        }
    }

    #[test]
    fn previews_sound_as_before() {
        let mut r = StdRng::seed_from_u64(3);
        for _ in 0..400 {
            let frames = [0, 1, 2, r.gen_range(3..3000)][r.gen_range(0..4)];
            let samples: Vec<f32> = (0..2 * frames).map(|_| r.gen_range(-1.0..1.0)).collect();
            let audio = Arc::new(Decoded { sr: [44100, 22050, 96000, 48000][r.gen_range(0..4)], samples, raw_frames: frames, damaged: 0, truncated: false });
            let start = || PvState { audio: Some(audio.clone()), playing: true, volume: 0.7, gain: 1.3, ..Default::default() };
            let (mut a, mut b) = (start(), start());
            a.pos = r.gen_range(0.0..1.1) * frames as f64;
            b.pos = a.pos;
            let (channels, rate) = (r.gen_range(0..7), [44100, 48000, 0, 192000][r.gen_range(0..4)]);
            for _ in 0..8 {
                // (Also lengths that are no whole number of frames.)
                let mut x = vec![9.0f32; r.gen_range(0..800)];
                let mut y = x.clone();
                render(&mut a, &mut x, channels, rate);
                preview::render(&mut b, &mut y, channels, rate);
                assert!(x == y && a.pos == b.pos && a.playing == b.playing, "{frames} frames, {channels} channels, {rate}");
            }
        }
    }
}
