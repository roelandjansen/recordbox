//! How values went to their targets before the C library did it, and a comparison of the two.

use crate::gui::{Id, IdMap};
use crate::motion::{Kind, Level};
use std::cell::{Cell, RefCell};

const MAX: f32 = 0.25;

thread_local! {
    static LEVEL: Cell<Level> = const { Cell::new(Level::Full) };
    static STORE: RefCell<Store> = RefCell::new(Store { map: IdMap::default(), now: 0.0, dt: 1.0 / 60.0, lead: 1.0 / 60.0, frame: 0, active: 0, disp: 0.0, disp_step: 0.0, period: 1.0 / 120.0 });
}

fn on() -> bool {
    LEVEL.get() != Level::Off
}

fn level() -> Level {
    LEVEL.get()
}

#[derive(Clone, Copy)]
struct Anim {
    from: f32,
    to: f32,
    t0: f64,
    dur: f32,
    seen: u64,
}

struct Store {
    map: IdMap<Anim>,
    now: f64,
    dt: f32,
    lead: f32,
    frame: u64,
    active: u32,
    /// The display clock: where the frame being built will be shown (see `display_time`).
    disp: f64,
    disp_step: f64,
    period: f64,
}

/// The frame clock: the measured interval since the last frame, or (after idling, when there
/// was no last frame to measure from) the predicted one, never more than a 60 Hz frame. The
/// first frame of a change shows that much progress.
fn step_clock(s: &mut Store, now: f64, stable_dt: f32) {
    let gap = (now - s.now) as f32;
    s.now = now;
    s.dt = if gap > 0.0 && gap <= 0.1 { gap } else { stable_dt.clamp(0.0, 1.0 / 60.0) };
    s.lead = s.dt.min(1.0 / 60.0);
    s.frame += 1;
    s.active = 0;
    // The display clock. Frames are started unevenly (measured with the bench: about a third
    // 0-4 ms apart, a third 8 ms, a third 12-15 ms at 120 Hz), while the display shows them one
    // refresh apart. Each frame advances this clock by whole refresh periods (at least one),
    // so something that moves with it moves by the same step every frame; it is pulled back
    // onto real time when it drifts by more than two periods.
    let g = gap as f64;
    if gap > 0.0 && gap <= 0.1 {
        s.period += (g.min(1.0 / 24.0) - s.period) * 0.02;
        // One period per frame; more only when the frame is late by over 1.4 periods (a frame
        // really missed), back onto real time when the clock got ahead of it.
        let mut next = s.disp + s.period;
        let e = now - next;
        if e > 1.4 * s.period {
            next += (e / s.period).round() * s.period;
        }
        if (next - now).abs() > 2.5 * s.period {
            next = now;
        }
        s.disp_step = next - s.disp;
        s.disp = next;
    } else {
        s.disp_step = 0.0;
        s.disp = now;
    }
}

/// Seconds an animation of `kind` takes at the current level (0 = jump).
fn scaled(dur: f32, kind: Kind) -> f32 {
    if !on() {
        return 0.0;
    }
    match (level(), kind) {
        (Level::Full, _) => dur.min(MAX),
        (Level::Reduced, Kind::Fade) => (dur * 0.7).min(MAX),
        _ => 0.0,
    }
}

#[inline]
fn ease_out(p: f32) -> f32 {
    let q = 1.0 - p;
    1.0 - q * q * q
}

#[inline]
fn ease_in_out(p: f32) -> f32 {
    if p < 0.5 {
        4.0 * p * p * p
    } else {
        let q = -2.0 * p + 2.0;
        1.0 - q * q * q / 2.0
    }
}

fn sample(a: &Anim, now: f64) -> (f32, bool) {
    if a.dur <= 0.0 {
        return (a.to, true);
    }
    let p = ((now - a.t0) as f32 / a.dur).clamp(0.0, 1.0);
    if p >= 1.0 {
        (a.to, true)
    } else {
        (a.from + (a.to - a.from) * ease_out(p), false)
    }
}

/// A 0..1 state shown eased: `rise` seconds going up, `fall` coming down (a part of the way
/// takes that part of the time). Unseen ids start at their target.
pub fn toward(id: Id, target: f32, rise: f32, fall: f32, kind: Kind) -> f32 {
    STORE.with(|s| {
        let mut s = s.borrow_mut();
        let (now, lead, frame) = (s.now, s.lead, s.frame);
        let a = s.map.entry(id).or_insert(Anim { from: target, to: target, t0: now, dur: 0.0, seen: frame });
        a.seen = frame;
        if a.to != target {
            let (cur, _) = sample(a, now);
            let d = if target > cur { scaled(rise, kind) } else { scaled(fall, kind) };
            *a = Anim { from: cur, to: target, t0: now - lead as f64, dur: d * (target - cur).abs().min(1.0), seen: frame };
        } else if !on() {
            a.dur = 0.0;
        }
        let (v, done) = sample(a, now);
        if !done {
            s.active += 1;
        }
        v
    })
}

/// A value that jumps (a click, a reset, a new scroll target) shown travelling to it over
/// `dur` seconds; a new target mid-way starts from where the value is drawn.
pub fn tween(id: Id, target: f32, dur: f32, kind: Kind) -> f32 {
    STORE.with(|s| {
        let mut s = s.borrow_mut();
        let (now, lead, frame) = (s.now, s.lead, s.frame);
        let a = s.map.entry(id).or_insert(Anim { from: target, to: target, t0: now, dur: 0.0, seen: frame });
        a.seen = frame;
        if a.to != target {
            let (cur, _) = sample(a, now);
            *a = Anim { from: cur, to: target, t0: now - lead as f64, dur: scaled(dur, kind), seen: frame };
        } else if !on() {
            a.dur = 0.0;
        }
        let (v, done) = sample(a, now);
        if !done {
            s.active += 1;
        }
        v
    })
}

/// Like `tween`, but a change smaller than `jump` is followed at once (a drag tracks the
/// pointer exactly; only a jump, such as a click on the track, glides).
pub fn glide(id: Id, target: f32, jump: f32, dur: f32, kind: Kind) -> f32 {
    STORE.with(|s| {
        let mut s = s.borrow_mut();
        let (now, lead, frame) = (s.now, s.lead, s.frame);
        let a = s.map.entry(id).or_insert(Anim { from: target, to: target, t0: now, dur: 0.0, seen: frame });
        a.seen = frame;
        if a.to != target {
            let (cur, done) = sample(a, now);
            if (target - a.to).abs() >= jump {
                *a = Anim { from: cur, to: target, t0: now - lead as f64, dur: scaled(dur, kind), seen: frame };
            } else if done {
                *a = Anim { from: target, to: target, t0: now, dur: 0.0, seen: frame };
            } else {
                // A small move while gliding: keep gliding, to the new place.
                a.to = target;
            }
        } else if !on() {
            a.dur = 0.0;
        }
        let (v, done) = sample(a, now);
        if !done {
            s.active += 1;
        }
        v
    })
}

/// A value that moves on its own every frame, shown with frame-rate independent exponential
/// smoothing (`tau` seconds to cover 63 % of the way); it arrives exactly once it is within
/// `eps`.
pub fn follow(id: Id, target: f32, tau: f32, eps: f32, kind: Kind) -> f32 {
    STORE.with(|s| {
        let mut s = s.borrow_mut();
        let (now, dt, frame) = (s.now, s.dt, s.frame);
        let a = s.map.entry(id).or_insert(Anim { from: target, to: target, t0: now, dur: 0.0, seen: frame });
        let tau = scaled(tau, kind);
        let gap = (frame - a.seen).max(1);
        a.seen = frame;
        if tau <= 0.0 || gap > 2 {
            a.from = target;
        } else {
            let k = 1.0 - (-dt / tau).exp();
            a.from += (target - a.from) * k;
            if (target - a.from).abs() <= eps {
                a.from = target;
            }
        }
        a.to = target;
        let v = a.from;
        if v != target {
            s.active += 1;
        }
        v
    })
}

/// Set a value at once (a press shows on its own frame).
pub fn set(id: Id, v: f32) {
    STORE.with(|s| {
        let mut s = s.borrow_mut();
        let (now, frame) = (s.now, s.frame);
        s.map.insert(id, Anim { from: v, to: v, t0: now, dur: 0.0, seen: frame });
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::{self as new, Motion};
    use rand::{rngs::StdRng, Rng, SeedableRng};

    /// The same pictures with both: even and uneven ones, some after standing still, with the level changed on the way.
    #[test]
    fn values_go_as_before() {
        let mut r = StdRng::seed_from_u64(5);
        let mut m = Motion::default();
        let (mut t, mut moving) = (3.0f64, 0);
        let mut targets = vec![0.0f32; 300];
        for picture in 0..6000 {
            t += match r.gen_range(0..40) {
                0 => r.gen_range(0.1..5.0),
                1 => 0.0,
                2..=9 => r.gen_range(0.0..0.05),
                _ => 1.0 / 120.0 + r.gen_range(-0.004..0.004),
            };
            let usual = r.gen_range(0.0..0.03);
            if r.gen_range(0..300) == 0 {
                LEVEL.set([Level::Full, Level::Full, Level::Reduced, Level::Off][r.gen_range(0..4)]);
            }
            STORE.with(|s| {
                let mut s = s.borrow_mut();
                step_clock(&mut s, t, usual);
                if s.frame % 240 == 0 {
                    let f = s.frame;
                    s.map.retain(|_, a| f.saturating_sub(a.seen) < 1200);
                }
            });
            m.begin(t, usual);
            let now = STORE.with(|s| {
                let s = s.borrow();
                (s.now, s.dt, s.lead, s.disp, s.disp_step)
            });
            assert_eq!(now, (m.now, m.step, m.lead, m.shown, m.shown_step), "picture {picture}");
            for i in 0..targets.len() {
                // (Some are not asked for in a while, and new ones come.)
                if (picture / 700 + i) % 5 == 0 || r.gen_range(0..8) == 0 {
                    continue;
                }
                let id = Id::new(("old_motion", i, picture / 2000 * (i % 2)));
                let kind = if i % 4 < 2 { Kind::Fade } else { Kind::Move };
                let way = i % 5;
                if r.gen_range(0..20) == 0 {
                    targets[i] = if way == 0 { [0.0, 1.0, 0.5][r.gen_range(0..3)] } else { r.gen_range(-50.0..50.0) };
                } else if r.gen_range(0..10) == 0 {
                    targets[i] += if way == 0 { 0.0 } else { r.gen_range(-3.0..3.0) };
                }
                let (to, l) = (targets[i], level());
                let time = r.gen_range(0.0..0.4);
                let (a, b) = match way {
                    0 => (toward(id, to, time, 0.16, kind), m.toward(id, to, time, 0.16, kind, l)),
                    1 => (tween(id, to, time, kind), m.tween(id, to, time, kind, l)),
                    2 => (glide(id, to, 4.0, time, kind), m.glide(id, to, 4.0, time, kind, l)),
                    3 => (follow(id, to, time, 0.01, kind), m.follow(id, to, time, 0.01, kind, l)),
                    _ => {
                        if r.gen_range(0..9) == 0 {
                            set(id, to + 1.0);
                            m.set(id, to + 1.0);
                        }
                        (tween(id, to, time, kind), m.tween(id, to, time, kind, l))
                    }
                };
                assert_eq!(a.to_bits(), b.to_bits(), "picture {picture}, {i}: {a} and {b}");
            }
            let active = STORE.with(|s| s.borrow().active);
            assert_eq!(active, m.active, "picture {picture}");
            moving += active as usize;
        }
        assert!(moving > 50_000, "{moving}");
        for i in -10..=110 {
            let p = i as f32 / 100.0;
            assert_eq!(new::ease(p), ease_in_out(p.clamp(0.0, 1.0)));
        }
    }
}
