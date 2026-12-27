//! The beats as they were found in Rust, to compare the C library with.

use crate::analysis::Biquad;
use crate::model::BeatGrid;
use rustfft::{num_complex::Complex, FftPlanner};

#[path = "old_beats_dynamic.rs"]
pub mod dynamic;

const ONSET_FPS: f64 = 200.0;

struct Onsets {
    all: Vec<f32>,
    low: Vec<f32>,
    fps: f64,
    /// Time of frame 0 (seconds)
    t0: f64,
}

fn onsets(mono: &[f32], sr: f64) -> Onsets {
    let nfft = 1024usize;
    let hop = (sr / ONSET_FPS).round() as usize;
    let fps = sr / hop as f64;
    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(nfft);
    let win: Vec<f32> = (0..nfft).map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / nfft as f32).cos()).collect();
    let nb = nfft / 2;
    let max_bin = ((8000.0 / sr) * nfft as f64) as usize;
    let low_bin = ((160.0 / sr) * nfft as f64).ceil() as usize;
    let mut prev = vec![0f32; nb];
    let mut all = vec![];
    let mut low = vec![];
    let mut buf = vec![Complex::new(0f32, 0f32); nfft];
    let mut start = 0usize;
    while start + nfft <= mono.len() {
        for i in 0..nfft {
            buf[i] = Complex::new(mono[start + i] * win[i], 0.0);
        }
        fft.process(&mut buf);
        let mut fa = 0f32;
        let mut fl = 0f32;
        for b in 1..max_bin.min(nb) {
            let m = (1.0 + 100.0 * buf[b].norm()).ln();
            let d = m - prev[b];
            if d > 0.0 {
                fa += d;
                if b <= low_bin {
                    fl += d;
                }
            }
            prev[b] = m;
        }
        all.push(fa);
        low.push(fl);
        start += hop;
    }
    Onsets { all, low, fps, t0: nfft as f64 / 2.0 / sr }
}

fn normalize(v: &mut [f32]) {
    if v.is_empty() {
        return;
    }
    // Subtract a moving average so that only local peaks remain.
    let w = 16usize;
    let mut out = vec![0f32; v.len()];
    let mut acc = 0f64;
    let mut q = std::collections::VecDeque::new();
    for i in 0..v.len() + w {
        if i < v.len() {
            acc += v[i] as f64;
            q.push_back(v[i]);
        }
        if q.len() > 2 * w + 1 {
            acc -= q.pop_front().unwrap() as f64;
        }
        if i >= w {
            let c = i - w;
            let mean = acc / q.len() as f64;
            out[c] = (v[c] as f64 - mean).max(0.0) as f32;
        }
    }
    let mx = out.iter().cloned().fold(0f32, f32::max).max(1e-9);
    for (a, b) in v.iter_mut().zip(out) {
        *a = b / mx;
    }
}

fn interp(v: &[f32], x: f64) -> f32 {
    if x < 0.0 {
        return 0.0;
    }
    let i = x as usize;
    if i + 1 >= v.len() {
        return 0.0;
    }
    let f = (x - i as f64) as f32;
    v[i] * (1.0 - f) + v[i + 1] * f
}

/// Score of a beat comb with period `p` frames: best phase and its score.
fn comb_score(env: &[f32], p: f64) -> (f64, f64) {
    let steps = (p * 2.0).ceil() as usize;
    let mut best = (0.0, -1.0);
    for s in 0..steps {
        let ph = s as f64 * 0.5;
        let mut x = ph;
        let mut sc = 0f64;
        let mut n = 0;
        while x < env.len() as f64 {
            sc += interp(env, x) as f64;
            n += 1;
            x += p;
        }
        let sc = if n > 0 { sc / n as f64 } else { 0.0 };
        if sc > best.1 {
            best = (ph, sc);
        }
    }
    best
}

pub fn tempo_and_grid(mono: &[f32], sr: f64, bpm_min: f64, bpm_max: f64) -> (f64, Option<BeatGrid>) {
    if mono.len() < (sr * 4.0) as usize {
        return (0.0, None);
    }
    let mut o = onsets(mono, sr);
    normalize(&mut o.all);
    normalize(&mut o.low);
    let env: Vec<f32> = o.all.iter().zip(&o.low).map(|(a, l)| a + 0.6 * l).collect();
    let fps = o.fps;

    // 1) Autocorrelation over the allowed range, with harmonics.
    let max_lag = (60.0 * fps / bpm_min * 4.0) as usize + 2;
    let n = env.len();
    let mean = env.iter().map(|v| *v as f64).sum::<f64>() / n as f64;
    let e: Vec<f64> = env.iter().map(|v| *v as f64 - mean).collect();
    let mut ac = vec![0f64; max_lag + 1];
    for lag in 1..=max_lag.min(n - 1) {
        let mut s = 0.0;
        for i in 0..n - lag {
            s += e[i] * e[i + lag];
        }
        ac[lag] = s / (n - lag) as f64;
    }
    let ac_at = |l: f64| -> f64 {
        let i = l as usize;
        if i + 1 >= ac.len() {
            return 0.0;
        }
        let f = l - i as f64;
        ac[i] * (1.0 - f) + ac[i + 1] * f
    };
    let mut cands: Vec<(f64, f64)> = vec![];
    let mut bpm = bpm_min;
    while bpm <= bpm_max {
        let lag = 60.0 * fps / bpm;
        let sc = ac_at(lag) + 0.5 * ac_at(lag * 2.0) + 0.33 * ac_at(lag * 4.0) + 0.25 * ac_at(lag * 0.5);
        // Mild preference for the 110..140 region (estimated), common for dance music.
        let w = (-0.5 * ((bpm / 125.0).log2() / 0.9).powi(2)).exp();
        cands.push((bpm, sc * (0.7 + 0.3 * w)));
        bpm += 0.25;
    }
    cands.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    let coarse = cands.first().map(|c| c.0).unwrap_or(120.0);

    // 2) Refine with a phase-aligned comb on a 0.01 BPM grid.
    let mut best = (coarse, 0.0, -1.0);
    let mut b = coarse - 0.5;
    while b <= coarse + 0.5 {
        let p = 60.0 * fps / b;
        let (ph, sc) = comb_score(&env, p);
        if sc > best.2 {
            best = (b, ph, sc);
        }
        b += 0.01;
    }
    let mut bpm = (best.0 * 100.0).round() / 100.0;
    // Prefer a whole BPM when it explains the beats nearly as well.
    let whole = bpm.round();
    if (whole - bpm).abs() > 1e-6 && (whole - bpm).abs() < 0.35 {
        let (_, sc) = comb_score(&env, 60.0 * fps / whole);
        if sc >= best.2 * 0.97 {
            bpm = whole;
        }
    }
    let period = 60.0 * fps / bpm;
    let (mut phase, _) = comb_score(&env, period);
    // Beats sit on the kick: compare low-band attack on this phase and the half-beat offset.
    let low_at = |ph: f64| -> f64 {
        let mut x = ph;
        let mut s = 0.0;
        while x < o.low.len() as f64 {
            s += interp(&o.low, x) as f64;
            x += period;
        }
        s
    };
    if low_at(phase + period / 2.0) > low_at(phase) * 1.15 {
        phase += period / 2.0;
    }
    // The first kick of a track is almost always on a beat: if it sits on the half-beat
    // of the chosen phase, move the grid by half a beat.
    let lpeak = o.low.iter().cloned().fold(0f32, f32::max).max(1e-6);
    if let Some(f0) = o.low.iter().position(|v| *v > 0.35 * lpeak) {
        // refine to the local maximum just after crossing
        let mut fm = f0;
        for k in f0..(f0 + 6).min(o.low.len()) {
            if o.low[k] > o.low[fm] {
                fm = k;
            }
        }
        let rel = ((fm as f64 - phase) / period).rem_euclid(1.0);
        if (rel - 0.5).abs() < 0.2 {
            phase += period / 2.0;
        }
    }

    // 3) Sub-frame refinement against low-band transients in the time domain.
    let period_s = 60.0 / bpm;
    let mut first = o.t0 + phase / fps;
    first = refine_phase(mono, sr, first, period_s) - phase_lead() / 1000.0;
    // Bring the first beat to the earliest position >= 0.
    first -= (first / period_s).floor() * period_s;

    // 4) Downbeat: which of the 4 beat positions carries the most low-frequency attack.
    let mut sums = [0f64; 4];
    let mut t = first;
    let mut k = 0usize;
    while t < mono.len() as f64 / sr {
        let fi = (t - o.t0) * fps;
        let mut v = 0f64;
        for d in -4..=4 {
            let x = fi + d as f64;
            v = v.max(interp(&o.low, x) as f64 + 0.5 * interp(&o.all, x) as f64);
        }
        // Bar starts often coincide with changes (crashes, new parts): weight 16-beat phrase starts.
        sums[k % 4] += v;
        t += period_s;
        k += 1;
    }
    // Harmony tends to change at the start of a bar: add the chroma change at each beat.
    let times: Vec<f64> = (0..k).map(|i| first + i as f64 * period_s).collect();
    let nov = chroma_novelty(mono, sr, &times);
    let mut hsum = [0f64; 4];
    for (i, v) in nov.iter().enumerate() {
        hsum[i % 4] += v;
    }
    let z = |a: [f64; 4]| -> [f64; 4] {
        let m = a.iter().sum::<f64>() / 4.0;
        let sd = (a.iter().map(|x| (x - m).powi(2)).sum::<f64>() / 4.0).sqrt().max(1e-9);
        [(a[0] - m) / sd, (a[1] - m) / sd, (a[2] - m) / sd, (a[3] - m) / sd]
    };
    let (zl, zh) = (z(sums), z(hsum));
    // Section changes (drops, breakdowns, new parts) land on a bar's first beat.
    let zs = z(structure_votes(mono, sr, &times));
    let ws = structure_weight();
    // DJ edits usually start on a bar: favour the beat where the music starts.
    let mut score: Vec<f64> = (0..4).map(|j| zl[j] * 0.6 + zh[j] + zs[j] * ws).collect();
    let peak = o.low.iter().cloned().fold(0f32, f32::max).max(1e-6);
    if let Some(k0) = times.iter().position(|t| {
        let fi = (t - o.t0) * fps;
        (-4..=4).map(|d| interp(&o.low, fi + d as f64)).fold(0f32, f32::max) > 0.25 * peak
    }) {
        score[k0 % 4] += downbeat_start_bonus();
    }
    let down = (0..4).max_by(|a, b| score[*a].partial_cmp(&score[*b]).unwrap()).unwrap_or(0);
    // Beat number of the first beat so that beat index `down` is a "1".
    let first_beat_no = ((4 - down) % 4) as u8 + 1;
    (bpm, Some(BeatGrid::constant(first, bpm, first_beat_no)))
}

fn structure_weight() -> f64 {
    std::env::var("PREPDECK_STRUCT_W").ok().and_then(|v| v.parse().ok()).unwrap_or(2.0)
}

/// Votes per beat position (mod 4) from the strongest section changes: per beat, log energy in
/// three bands; novelty = distance between the means of the 8 beats after and the 8 before;
/// the top peaks (at least 4 beats apart) vote for their position, weighted by strength.
fn structure_votes(mono: &[f32], sr: f64, times: &[f64]) -> [f64; 4] {
    let mut votes = [0f64; 4];
    if times.len() < 40 {
        return votes;
    }
    let mut lp = Biquad::new("lp", 200.0, 0.707, sr, 0.0);
    let mut hp = Biquad::new("hp", 2500.0, 0.707, sr, 0.0);
    let mut feats: Vec<[f64; 3]> = Vec::with_capacity(times.len());
    let mut idx = 0usize;
    let n = mono.len();
    for (k, t) in times.iter().enumerate() {
        let end = times.get(k + 1).map(|x| (x * sr) as usize).unwrap_or(n).min(n);
        let start = ((*t * sr) as usize).min(n);
        let mut e = [0f64; 3];
        // keep the filters running continuously
        while idx < start {
            lp.run(mono[idx] as f64);
            hp.run(mono[idx] as f64);
            idx += 1;
        }
        let mut cnt = 0f64;
        while idx < end {
            let x = mono[idx] as f64;
            let l = lp.run(x);
            let h = hp.run(x);
            e[0] += l * l;
            e[1] += (x - l - h).powi(2);
            e[2] += h * h;
            cnt += 1.0;
            idx += 1;
        }
        let c = cnt.max(1.0);
        feats.push([(e[0] / c + 1e-9).ln(), (e[1] / c + 1e-9).ln(), (e[2] / c + 1e-9).ln()]);
    }
    let w: usize = std::env::var("PREPDECK_STRUCT_WIN").ok().and_then(|v| v.parse().ok()).unwrap_or(8);
    let max_peaks: usize = std::env::var("PREPDECK_STRUCT_PEAKS").ok().and_then(|v| v.parse().ok()).unwrap_or(32);
    let mut nov = vec![0f64; feats.len()];
    for i in w..feats.len().saturating_sub(w) {
        let mut d = 0f64;
        for b in 0..3 {
            let after: f64 = feats[i..i + w].iter().map(|f| f[b]).sum::<f64>() / w as f64;
            let before: f64 = feats[i - w..i].iter().map(|f| f[b]).sum::<f64>() / w as f64;
            d += (after - before).powi(2);
        }
        nov[i] = d.sqrt();
    }
    // Strongest peaks, at least 4 beats apart.
    let mut order: Vec<usize> = (0..nov.len()).collect();
    order.sort_by(|a, b| nov[*b].partial_cmp(&nov[*a]).unwrap());
    let mut picked: Vec<usize> = vec![];
    for i in order {
        if nov[i] <= 0.0 || picked.len() >= max_peaks {
            break;
        }
        if picked.iter().all(|p| p.abs_diff(i) >= 4) {
            picked.push(i);
        }
    }
    for p in picked {
        votes[p % 4] += nov[p];
    }
    votes
}

/// Find the offset that best aligns predicted beats with the steepest rise of the
/// low-passed amplitude envelope (median over the track).
fn downbeat_start_bonus() -> f64 {
    std::env::var("PREPDECK_DB_BONUS").ok().and_then(|v| v.parse().ok()).unwrap_or(3.0)
}

/// Fraction of the steepest rise that marks the start of a kick's attack.
const ATTACK_FRACTION: f32 = 0.85;
fn attack_fraction() -> f32 {
    std::env::var("PREPDECK_ATTACK").ok().and_then(|v| v.parse().ok()).unwrap_or(ATTACK_FRACTION)
}

/// Low-pass of the envelope the phase is refined on; 0 = the full band. rekordbox marks the
/// broadband onset of the kick (measured: full band 1.3 ms median against its grids, 150 Hz 5.8 ms
/// and about 24 ms late).
fn refine_hz() -> f64 {
    std::env::var("PREPDECK_REFINE_HZ").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0)
}
fn phase_lead() -> f64 {
    std::env::var("PREPDECK_PHASE_LEAD").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0)
}
fn refine_back() -> isize {
    std::env::var("PREPDECK_REFINE_BACK").ok().and_then(|v| v.parse().ok()).unwrap_or(12)
}

fn refine_phase(mono: &[f32], sr: f64, first: f64, period: f64) -> f64 {
    let hz = refine_hz();
    let mut lp1 = Biquad::new("lp", hz.max(1.0), 0.707, sr, 0.0);
    let mut lp2 = Biquad::new("lp", hz.max(1.0), 0.707, sr, 0.0);
    let ms = (sr / 1000.0) as usize;
    let mut env = Vec::with_capacity(mono.len() / ms + 1);
    let mut acc = 0f32;
    for (i, &x) in mono.iter().enumerate() {
        let y = if hz > 0.0 { lp2.run(lp1.run(x as f64)).abs() as f32 } else { x.abs() };
        acc = acc.max(y);
        if (i + 1) % ms == 0 {
            env.push(acc);
            acc = 0.0;
        }
    }
    let mut offsets = vec![];
    let mut t = first;
    let dur = mono.len() as f64 / sr;
    while t < dur - 0.1 {
        let c = (t * sr / ms as f64) as isize;
        let mut best = (0isize, 0f32);
        for d in -40isize..=40 {
            let i = c + d;
            if i < 2 || i as usize + 1 >= env.len() {
                continue;
            }
            let rise = env[i as usize + 1] - env[i as usize - 2];
            if rise > best.1 {
                best = (d, rise);
            }
        }
        if best.1 > 0.02 {
            // Use where the attack starts, not where it is steepest.
            let rise_at = |d: isize| -> f32 {
                let i = c + d;
                if i < 2 || i as usize + 1 >= env.len() {
                    return 0.0;
                }
                env[i as usize + 1] - env[i as usize - 2]
            };
            let mut start = best.0;
            for d in (best.0 - refine_back()).max(-40)..best.0 {
                if rise_at(d) >= attack_fraction() * best.1 {
                    start = d;
                    break;
                }
            }
            offsets.push(start);
        }
        t += period;
    }
    if offsets.len() < 8 {
        return first;
    }
    offsets.sort();
    let med = offsets[offsets.len() / 2];
    first + med as f64 * ms as f64 / sr
}

/// Cosine distance between the pitch-class profile of each beat and the previous beat.
fn chroma_novelty(mono: &[f32], sr: f64, times: &[f64]) -> Vec<f64> {
    let nfft = 4096usize;
    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(nfft);
    let win: Vec<f32> = (0..nfft).map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / nfft as f32).cos()).collect();
    let mut buf = vec![Complex::new(0f32, 0f32); nfft];
    let mut prev: Option<[f64; 12]> = None;
    let mut out = Vec::with_capacity(times.len());
    for &t in times {
        let start = ((t + 0.03) * sr) as usize;
        if start + nfft > mono.len() {
            out.push(0.0);
            continue;
        }
        for i in 0..nfft {
            buf[i] = Complex::new(mono[start + i] * win[i], 0.0);
        }
        fft.process(&mut buf);
        let mut c = [0f64; 12];
        for b in 1..nfft / 2 {
            let f = b as f64 * sr / nfft as f64;
            if !(90.0..=2000.0).contains(&f) {
                continue;
            }
            let midi = 69.0 + 12.0 * (f / 440.0).log2();
            let pc = (midi.round() as i64).rem_euclid(12) as usize;
            c[pc] += buf[b].norm() as f64;
        }
        let n = c.iter().map(|x| x * x).sum::<f64>().sqrt().max(1e-9);
        for x in c.iter_mut() {
            *x /= n;
        }
        let v = match prev {
            Some(p) => 1.0 - (0..12).map(|i| p[i] * c[i]).sum::<f64>(),
            None => 0.0,
        };
        out.push(v);
        prev = Some(c);
    }
    out
}

