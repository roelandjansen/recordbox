//! The two measurements of loudness that were in Rust, to compare the C library with.

use super::Loudness as New;

/// Rust's own library analysis: 16-bit samples of every F-th block of two seconds.
fn library(samples: &[f32], rate: u32) -> (f64, f32) {
    let frames = crate::analysis::analysed_frames(samples.len() / 2);
    let stride = (frames / rate as usize / 30 + 1).min(16);
    r128_blocks::<true>(samples[..frames * 2].chunks(4 * rate as usize).step_by(stride), rate as f64)
}

#[test]
fn the_c_library_measures_as_the_old_code() {
    let mut seed = 5u64;
    let mut rnd = move || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as f32 / (1u64 << 31) as f32
    };
    let mut worst = 0f64;
    for (n, rate) in [44100u32, 48000, 96000, 32000, 22050, 44117, 8000].into_iter().enumerate() {
        for (m, seconds) in [0.0, 0.05, 0.39, 0.4, 0.41, 0.5, 1.7, 9.3, 31.0, 62.5].into_iter().enumerate() {
            // Notes of changing loudness, over full scale at times, with silences, and other sounds in each channel.
            let (mut f, mut amp, mut noise) = (0.0, 0.0, 0.0);
            let frames = (seconds * rate as f64) as usize;
            let x: Vec<f32> = (0..frames).flat_map(|i| {
                if i % (rate as usize / 3) == 0 {
                    (f, amp, noise) = (40.0 * 200f32.powf(rnd()), [0.0, 1e-4, 0.03, 0.3, 0.7, 1.2][(rnd() * 6.0) as usize], rnd() * 0.1);
                }
                let v = (std::f32::consts::TAU * f * i as f32 / rate as f32).sin() * amp;
                [v + (rnd() - 0.5) * noise * amp, v * 0.6 + (rnd() - 0.5) * noise]
            }).collect();
            let mut new = New::new(rate);
            let mut old = Loudness::new(rate);
            for part in x.chunks(2 * (1 + 997 * (n + m))) {
                new.feed(part);
                old.feed(part);
            }
            let whole = r128_blocks::<false>(std::iter::once(&x[..]), rate as f64).0;
            let dec = crate::audio::Decoded { sr: rate, raw_frames: frames, samples: x, damaged: 0, truncated: false };
            let (level, peak) = crate::analysis::loudness_and_peak(&dec);
            let (old_level, old_peak) = if frames == 0 { (f64::NEG_INFINITY, 0.0) } else { library(&dec.samples, rate) };
            assert_eq!(new.peak(), old.peak);
            assert_eq!(peak, old_peak, "{rate} Hz, {seconds} s");
            for (which, a, b) in [("recorder", new.lufs(), old.lufs()), ("library, whole", new.lufs(), whole), ("library", level, old_level)] {
                assert_eq!(a.is_finite(), b.is_finite(), "{rate} Hz, {seconds} s: {a}, {b}");
                if a.is_finite() {
                    if (a - b).abs() > worst {
                        worst = (a - b).abs();
                        println!("{which}, {rate} Hz, {seconds} s: {worst:e} dB");
                    }
                    assert_eq!((-10.0 - a) as f32, (-10.0 - b) as f32);
                }
            }
        }
    }
    println!("largest difference {worst:e} dB");
    // The numbers of the filter are rounded a little differently.
    assert!(worst < 1e-8, "{worst}");
}

/// What both take for 20 minutes of music.
#[test]
#[ignore]
fn loudness_speed() {
    let x: Vec<f32> = (0..2 * 44100 * 1200).map(|i| (i as f32 * 0.01).sin() * 0.3).collect();
    let t = std::time::Instant::now();
    let mut new = New::new(44100);
    new.feed(&x);
    let c = t.elapsed();
    let mut old = Loudness::new(44100);
    let t = std::time::Instant::now();
    old.feed(&x);
    println!("C {c:?} ({}), old {:?} ({})", new.lufs(), t.elapsed(), old.lufs());
}

/// libebur128's K-weighting filter at `sr`: (b, a) of the 4th-order filter, computed with the
/// same constants and operation order as `_ebur128_init` (pre-filter shelf: π·f0, 1/Q, Vb/Q, Vh;
/// high-pass: π·f0, 1/Q).
pub fn ebur128_filter(sr: f64) -> ([f64; 5], [f64; 5]) {
    let c = f64::from_bits;
    let k = (c(0x40b4a4141dbaf1ba) / sr).tan();
    let kq = k * c(0x3ff6a00eda24c22c);
    let k2 = k * k;
    let a0 = 1.0 / (kq + 1.0 + k2);
    let vbk = k * c(0x3ffc7a95abe25caf);
    let vh = c(0x3ff95b9b16bf11c6);
    let pb0 = (vbk + vh + k2) * a0;
    let pb1 = (k2 + k2 + c(0xc0095b9b16bf11c6)) * a0;
    let pb2 = (vh - vbk + k2) * a0;
    let pa1 = (k2 + k2 - 2.0) * a0;
    let pa2 = (1.0 - kq + k2) * a0;
    let k = (c(0x405df39763fa798b) / sr).tan();
    let k2 = k * k;
    let kq = k * c(0x3ffffaa533e0bf11);
    let d = kq + 1.0 + k2;
    let ra1 = (k2 + k2 - 2.0) / d;
    let ra2 = (1.0 - kq + k2) / d;
    let b = [pb0, pb1 - (pb0 + pb0), (pb2 + pb0) - (pb1 + pb1), pb1 - (pb2 + pb2), pb2];
    let a = [1.0, ra1 + pa1, ra1.mul_add(pa1, ra2 + pa2), ra2.mul_add(pa1, ra1 * pa2), ra2 * pa2];
    (b, a)
}

// The filter is libebur128's single 4th-order one, run in double precision in direct form II.

/// Keep the filter running across the selected blocks. For the overlapping
/// 400 ms windows only four earlier sums matter, one every 100 ms. Taking
/// those snapshots leaves the addition order identical to the full prefix sum.
fn r128_blocks<'a, const READER: bool>(input: impl Iterator<Item = &'a [f32]>, sr: f64) -> (f64, f32) {
    if !sr.is_finite() || sr < 5.0 || sr > u32::MAX as f64 {
        return (f64::NEG_INFINITY, 0.0);
    }
    let (b, a) = ebur128_filter(sr);
    let mut st = [[0f64; 5]; 2];
    let mut run = |c: usize, x: f64| -> f64 {
        let v = &mut st[c];
        let v0 = x - (a[1] * v[1] + a[2] * v[2] + a[3] * v[3] + a[4] * v[4]);
        let y = b[0] * v0 + b[1] * v[1] + b[2] * v[2] + b[3] * v[3] + b[4] * v[4];
        v[4] = v[3];
        v[3] = v[2];
        v[2] = v[1];
        v[1] = v0;
        y
    };
    let step = ((sr as usize) + 5) / 10;
    let window = 4 * step;
    let mut blocks = vec![];
    let mut previous = [0.0; 4];
    let (mut energy, mut peak) = (0.0, 0.0f32);
    let (mut remaining, mut ticks) = (step, 0usize);
    for chunk in input {
        let mut samples = &chunk[..chunk.len() & !1];
        while !samples.is_empty() {
            let frames = remaining.min(samples.len() / 2);
            let (span, rest) = samples.split_at(2 * frames);
            for pair in span.chunks_exact(2) {
                let mut power = 0.0;
                for c in 0..2 {
                    let mut x = pair[c];
                    if READER {
                        x = (x * 32768.0).clamp(-32768.0, 32767.0).trunc() / 32768.0;
                        peak = peak.max(x.abs());
                    }
                    let y = run(c, x as f64);
                    power += y * y;
                }
                energy += power;
            }
            samples = rest;
            remaining -= frames;
            if remaining == 0 {
                ticks += 1;
                let index = ticks & 3;
                if ticks >= 4 {
                    blocks.push((energy - previous[index]) / window as f64);
                }
                previous[index] = energy;
                remaining = step;
            }
        }
    }
    let lk = |z: f64| -0.691 + 10.0 * z.max(1e-300).log10();
    blocks.retain(|z| lk(*z) >= -70.0);
    if blocks.is_empty() {
        return (f64::NEG_INFINITY, peak);
    }
    let mean = blocks.iter().sum::<f64>() / blocks.len() as f64;
    blocks.retain(|z| *z >= 0.1 * mean);
    let gated = if blocks.is_empty() { mean } else { blocks.iter().sum::<f64>() / blocks.len() as f64 };
    (lk(gated), peak)
}

/// One K-weighted channel of the loudness measurement (BS.1770 as libebur128 sets it up).
struct KFilter {
    b: [f64; 5],
    a: [f64; 5],
    v: [[f64; 5]; 2],
}

impl KFilter {
    fn new(rate: f64) -> KFilter {
        let k = (std::f64::consts::PI * 1681.974450955533 / rate).tan();
        let (vh, q) = (10f64.powf(3.999843853973347 / 20.0), 0.7071752369554196);
        let vb = vh.powf(0.4996667741545416);
        let a0 = 1.0 + k / q + k * k;
        let pb = [(vh + vb * k / q + k * k) / a0, 2.0 * (k * k - vh) / a0, (vh - vb * k / q + k * k) / a0];
        let pa = [1.0, 2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0];
        let k = (std::f64::consts::PI * 38.13547087602444 / rate).tan();
        let q = 0.5003270373238773;
        let rb = [1.0, -2.0, 1.0];
        let ra = [1.0, 2.0 * (k * k - 1.0) / (1.0 + k / q + k * k), (1.0 - k / q + k * k) / (1.0 + k / q + k * k)];
        KFilter {
            b: [pb[0] * rb[0], pb[0] * rb[1] + pb[1] * rb[0], pb[0] * rb[2] + pb[1] * rb[1] + pb[2] * rb[0], pb[1] * rb[2] + pb[2] * rb[1], pb[2] * rb[2]],
            a: [pa[0] * ra[0], pa[0] * ra[1] + pa[1] * ra[0], pa[0] * ra[2] + pa[1] * ra[1] + pa[2] * ra[0], pa[1] * ra[2] + pa[2] * ra[1], pa[2] * ra[2]],
            v: [[0.0; 5]; 2],
        }
    }
    fn run(&mut self, c: usize, x: f64) -> f64 {
        let v = &mut self.v[c];
        v[0] = x - self.a[1] * v[1] - self.a[2] * v[2] - self.a[3] * v[3] - self.a[4] * v[4];
        let y = self.b[0] * v[0] + self.b[1] * v[1] + self.b[2] * v[2] + self.b[3] * v[3] + self.b[4] * v[4];
        v[4] = v[3];
        v[3] = v[2];
        v[2] = v[1];
        v[1] = v[0];
        y
    }
}

/// Integrated loudness (EBU R128: 400 ms windows every 100 ms, absolute gate -70 LUFS,
/// relative gate -10 LU) and sample peak, fed in pieces so a three-hour file never has to be
/// in memory.
pub struct Loudness {
    k: KFilter,
    step: usize,
    acc: f64,
    n: usize,
    steps: std::collections::VecDeque<f64>,
    blocks: Vec<f64>,
    pub peak: f32,
}

impl Loudness {
    pub fn new(rate: u32) -> Loudness {
        Loudness { k: KFilter::new(rate as f64), step: (rate as usize + 5) / 10, acc: 0.0, n: 0, steps: Default::default(), blocks: vec![], peak: 0.0 }
    }
    pub fn feed(&mut self, interleaved: &[f32]) {
        for f in interleaved.chunks_exact(2) {
            self.peak = self.peak.max(f[0].abs()).max(f[1].abs());
            let (l, r) = (self.k.run(0, f[0] as f64), self.k.run(1, f[1] as f64));
            self.acc += l * l + r * r;
            self.n += 1;
            if self.n == self.step {
                self.steps.push_back(self.acc);
                (self.acc, self.n) = (0.0, 0);
                if self.steps.len() == 4 {
                    self.blocks.push(self.steps.iter().sum::<f64>() / (4 * self.step) as f64);
                    self.steps.pop_front();
                }
            }
        }
    }
    pub fn lufs(&self) -> f64 {
        let lk = |z: f64| -0.691 + 10.0 * z.max(1e-300).log10();
        let abs: Vec<f64> = self.blocks.iter().copied().filter(|z| lk(*z) >= -70.0).collect();
        if abs.is_empty() {
            return f64::NEG_INFINITY;
        }
        let mean = abs.iter().sum::<f64>() / abs.len() as f64;
        let gated: Vec<f64> = abs.into_iter().filter(|z| *z >= 0.1 * mean).collect();
        if gated.is_empty() { lk(mean) } else { lk(gated.iter().sum::<f64>() / gated.len() as f64) }
    }
}

