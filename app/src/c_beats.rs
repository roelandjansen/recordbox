//! Tempo and beats with recordbox's own method, in the C library (c/src/beats.h). It is used where the port of
//! rekordbox's beat library finds nothing, for loops of the sampler, and with `PREPDECK_BEAT=own`.

use crate::model::{BeatGrid, GridAnchor};
use std::ptr::null_mut;

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct Anchor {
    pub time: f64,
    pub bpm: f64,
    pub beat: u8,
}

#[repr(C)]
pub(crate) struct Beats {
    pub bpm: f64,
    pub anchors: *mut Anchor,
    pub count: usize,
}

extern "C" {
    fn beats_find(samples: *const f32, count: usize, rate: f64, low: f64, high: f64, follow: bool, out: *mut Beats) -> bool;
    fn beats_free(b: *mut Beats);
}

/// Tempo (BPM of the first anchor) and grid. With `follow` the grid has as many anchors as the tempo needs, as in
/// rekordbox's "Dynamic" Analysis Mode; a steady track has one in any case. (0, None) under four seconds.
pub fn find(mono: &[f32], rate: f64, bpm_min: f64, bpm_max: f64, follow: bool) -> (f64, Option<BeatGrid>) {
    let mut b = Beats { bpm: 0.0, anchors: null_mut(), count: 0 };
    // SAFETY: the samples are there, and the anchors are copied before they are freed.
    unsafe {
        assert!(beats_find(mono.as_ptr(), mono.len(), rate, bpm_min, bpm_max, follow, &mut b), "no memory");
        let grid = (b.count > 0).then(|| BeatGrid {
            anchors: std::slice::from_raw_parts(b.anchors, b.count).iter().map(|a| GridAnchor { time: a.time, bpm: a.bpm, beat: a.beat }).collect(),
            ..Default::default()
        });
        let bpm = b.bpm;
        beats_free(&mut b);
        (bpm, grid)
    }
}

#[cfg(test)]
#[path = "old_beats.rs"]
mod old;

#[cfg(test)]
mod tests {
    use super::*;

    /// Kicks at the given times with hats between them.
    fn clicks(times: &[f64], secs: f64, sr: f64) -> Vec<f32> {
        let n = (secs * sr) as usize;
        let mut v = vec![0f32; n];
        for (k, t) in times.iter().enumerate() {
            let start = (t * sr) as usize;
            let amp = if k % 4 == 0 { 1.0 } else { 0.6 };
            for i in 0..(0.08 * sr) as usize {
                if start + i < n {
                    let env = (-(i as f64) / (0.015 * sr)).exp();
                    v[start + i] += (amp * env * (2.0 * std::f64::consts::PI * 60.0 * i as f64 / sr).sin()) as f32;
                }
            }
            if let Some(next) = times.get(k + 1) {
                let hs = ((t + next) / 2.0 * sr) as usize;
                for i in 0..(0.01 * sr) as usize {
                    if hs + i < n {
                        v[hs + i] += ((i * 7919 % 97) as f32 / 97.0 - 0.5) * 0.2;
                    }
                }
            }
        }
        v
    }

    fn worst_error(grid: &BeatGrid, truth: &[f64], secs: f64, skip: f64) -> f64 {
        let beats = grid.beats(secs);
        truth
            .iter()
            .filter(|t| **t > skip && **t < secs - skip)
            .map(|t| crate::model::nearest_beat(&beats, *t).map(|b| (b.time - t).abs()).unwrap_or(9.0))
            .fold(0.0, f64::max)
    }

    #[test]
    fn steady_track_keeps_one_anchor() {
        let sr = 22050.0;
        let p = 60.0 / 126.0;
        let times: Vec<f64> = (0..).map(|k| 0.2 + k as f64 * p).take_while(|t| *t < 60.0).collect();
        let x = clicks(&times, 60.0, sr);
        let (bpm, g) = find(&x, sr, 70.0, 180.0, true);
        let g = g.unwrap();
        assert_eq!(g.anchors.len(), 1, "anchors {:?}", g.anchors);
        assert!((bpm - 126.0).abs() < 0.05);
    }

    #[test]
    fn tempo_step_gets_a_second_anchor() {
        let sr = 22050.0;
        let mut times = vec![];
        let mut t = 0.25;
        while t < 40.0 {
            times.push(t);
            t += 60.0 / 120.0;
        }
        while t < 80.0 {
            times.push(t);
            t += 60.0 / 132.0;
        }
        let x = clicks(&times, 80.0, sr);
        let (_, g) = find(&x, sr, 70.0, 180.0, true);
        let g = g.unwrap();
        assert!(g.anchors.len() >= 2, "anchors {:?}", g.anchors);
        assert!((g.anchors[0].bpm - 120.0).abs() < 0.3, "{:?}", g.anchors);
        assert!((g.anchors.last().unwrap().bpm - 132.0).abs() < 0.3, "{:?}", g.anchors);
        let err = worst_error(&g, &times, 80.0, 3.0);
        assert!(err < 0.03, "worst beat error {err}");
    }

    #[test]
    fn tempo_ramp_is_followed() {
        let sr = 22050.0;
        let mut times = vec![];
        let mut t = 0.3;
        while t < 90.0 {
            times.push(t);
            let bpm = 110.0 + 20.0 * (t / 90.0);
            t += 60.0 / bpm;
        }
        let x = clicks(&times, 90.0, sr);
        let (_, g) = find(&x, sr, 70.0, 180.0, true);
        let g = g.unwrap();
        assert!(g.anchors.len() >= 4, "anchors {}", g.anchors.len());
        let err = worst_error(&g, &times, 90.0, 3.0);
        assert!(err < 0.03, "worst beat error {err}");
    }

}

#[cfg(test)]
mod real_files {
    /// PREPDECK_GT = tsv whose first column is an audio path: how many anchors does Dynamic
    /// mode give each (steady dance tracks should keep one)?
    #[test]
    #[ignore]
    fn dynamic_anchor_census() {
        let Ok(f) = std::env::var("PREPDECK_GT") else { return };
        let n: usize = std::env::var("PREPDECK_N").ok().and_then(|v| v.parse().ok()).unwrap_or(20);
        let text = std::fs::read_to_string(f).unwrap();
        let (mut one, mut many) = (0, 0);
        for p in text.lines().filter_map(|l| l.split('\t').next()).step_by(5).take(n) {
            let Ok(dec) = crate::audio::decode_file(p) else { continue };
            let mono = dec.mono();
            let (bpm, g) = super::find(&mono, dec.sr as f64, 70.0, 180.0, true);
            let a = g.map(|g| g.anchors).unwrap_or_default();
            if a.len() <= 1 {
                one += 1;
            } else {
                many += 1;
                eprintln!("{} anchors, first bpm {bpm:.2}: {:?} :: {p}", a.len(), a.iter().map(|x| (x.time as i64, x.bpm)).take(8).collect::<Vec<_>>());
            }
        }
        eprintln!("one tempo: {one}, several: {many}");
    }
}

#[cfg(test)]
mod compared {
    use super::*;

    struct Random(u64);

    impl Random {
        fn next(&mut self) -> f64 {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (self.0 >> 33) as f64 / (1u64 << 31) as f64
        }
        fn between(&mut self, a: f64, b: f64) -> f64 {
            a + (b - a) * self.next()
        }
    }

    /// Music of a kind: kicks, hats, and a bass and chords that change with the bars; parts without some of
    /// them; and a tempo that is steady, jumps, or drifts. Beats are up to 5 ms off.
    fn music(r: &mut Random, rate: f64, seconds: f64, kind: usize) -> Vec<f32> {
        let n = (rate * seconds) as usize;
        let mut v: Vec<f32> = (0..n).map(|_| (r.next() as f32 - 0.5) * 0.004).collect();
        let mut add = |at: f64, length: f64, wave: &mut dyn FnMut(f64) -> f64| {
            let first = (at.max(0.0) * rate) as usize;
            for i in first..(first + (length * rate) as usize).min(n) {
                v[i] += wave((i - first) as f64 / rate) as f32;
            }
        };
        let mut bpm = r.between(72.0, 176.0);
        if kind % 2 == 0 {
            bpm = bpm.round();
        }
        let (mut t, tau) = (r.between(0.0, 1.0), std::f64::consts::TAU);
        let (mut kick, mut hat, mut chord) = (true, true, 110.0);
        for beat in 0.. {
            if t >= seconds {
                break;
            }
            let period = 60.0 / bpm;
            if beat % 32 == 0 {
                (kick, hat) = (r.next() > 0.25, r.next() > 0.3);
                if kind % 3 == 1 && r.next() > 0.5 {
                    bpm = r.between(80.0, 170.0);
                }
            }
            if beat % 4 == 0 {
                chord = 110.0 * 2f64.powf((r.next() * 12.0).floor() / 12.0);
            }
            if kind % 3 == 2 {
                bpm *= 1.0 + r.between(-0.001, 0.002);
            }
            let (at, loud, f) = (t + r.between(-0.005, 0.005), if beat % 4 == 0 { 0.8 } else { 0.6 }, chord);
            if kick {
                add(at, 0.15, &mut |x| loud * (-x / 0.05).exp() * (tau * 55.0 * x).sin());
            }
            if hat {
                add(at + period / 2.0, 0.03, &mut |x| 0.2 * (-x / 0.01).exp() * (r.next() - 0.5));
            }
            add(at, period, &mut |x| 0.05 * ((tau * f * x).sin() + (tau * f * 1.26 * x).sin() + (tau * f * 1.5 * x).sin()));
            t += period;
        }
        v
    }

    fn compare(x: &[f32], rate: f64, low: f64, high: f64, what: &str) -> usize {
        let mut anchors = 0;
        for follow in [false, true] {
            let new = find(x, rate, low, high, follow);
            let was = if follow { old::dynamic::tempo_and_grid_dynamic(x, rate, low, high) } else { old::tempo_and_grid(x, rate, low, high) };
            let (a, b) = (new.1.map(|g| g.anchors).unwrap_or_default(), was.1.map(|g| g.anchors).unwrap_or_default());
            assert_eq!((new.0, a.len()), (was.0, b.len()), "{what}, follow {follow}: {a:?}, {b:?}");
            for (a, b) in a.iter().zip(&b) {
                assert!((a.time - b.time).abs() < 1e-5 && a.bpm == b.bpm && a.beat == b.beat, "{what}, follow {follow}: {a:?}, {b:?}");
            }
            anchors += a.len();
        }
        anchors
    }

    #[test]
    fn the_c_library_finds_the_same_beats() {
        let next = std::sync::atomic::AtomicUsize::new(0);
        let anchors = std::sync::atomic::AtomicUsize::new(0);
        let count = std::env::var("PREPDECK_BEATS").ok().and_then(|v| v.parse().ok()).unwrap_or(24);
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if i >= count {
                        break;
                    }
                    let mut r = Random(i as u64 + 1);
                    let rate = [44100.0, 48000.0, 22050.0, 44100.0, 32000.0][i % 5];
                    let seconds = r.between(4.5, 90.0);
                    let x = music(&mut r, rate, seconds, i);
                    let n = compare(&x, rate, 70.0, 180.0, &format!("track {i}, {rate} Hz, {seconds} s"));
                    anchors.fetch_add(n, std::sync::atomic::Ordering::Relaxed);
                });
            }
        });
        println!("{count} tracks, {anchors:?} anchors");
    }

    #[test]
    fn music_without_beats_gives_the_same_too() {
        let mut r = Random(99);
        let noise: Vec<f32> = (0..44100 * 20).map(|_| r.next() as f32 - 0.5).collect();
        let tone: Vec<f32> = (0..44100 * 20).map(|i| (i as f32 * 0.03).sin()).collect();
        for (x, what) in [(&vec![0.0; 44100 * 20], "silence"), (&noise, "noise"), (&tone, "a tone")] {
            for n in [0, 1000, 44100 * 4 - 1, 44100 * 4, x.len()] {
                compare(&x[..n], 44100.0, 70.0, 180.0, &format!("{n} samples of {what}"));
            }
        }
        compare(&noise, 44100.0, 48.0, 95.0, "slow noise");
        assert!(find(&noise, 0.0, 70.0, 180.0, true).1.is_none());
        assert!(find(&noise, f64::NAN, 70.0, 180.0, true).1.is_none());
        assert!(find(&noise, 44100.0, 0.0, 180.0, true).1.is_none());
    }

    /// What both take for six minutes of music.
    #[test]
    #[ignore]
    fn beats_speed() {
        let x = music(&mut Random(7), 44100.0, 360.0, 1);
        for follow in [false, true] {
            let t = std::time::Instant::now();
            find(&x, 44100.0, 70.0, 180.0, follow);
            let c = t.elapsed();
            let t = std::time::Instant::now();
            if follow { old::dynamic::tempo_and_grid_dynamic(&x, 44100.0, 70.0, 180.0) } else { old::tempo_and_grid(&x, 44100.0, 70.0, 180.0) };
            println!("follow {follow}: C {c:?}, old {:?}", t.elapsed());
        }
    }
}
