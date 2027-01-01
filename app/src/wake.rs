//! When the next picture is due (c/ui/wake.h). Whatever changes something asks for one; else nothing is drawn.

use crate::style::Styled as _;
use crate::keep::Keep as _;
use crate::context::Context;
use crate::gui::{Id, ViewportId};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[repr(C)]
struct Wake {
    wait: f64,
    again: bool,
    at_once: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Way {
    time: f64,
    at: f32,
    known: bool,
}

extern "C" {
    fn wake_new() -> Wake;
    fn wake_begin(w: *mut Wake) -> bool;
    fn wake_ask(w: *mut Wake, after: f64, picture: f64) -> bool;
    fn wake_go(w: *mut Way, there: bool, time: f64, steady: f32, takes: f32) -> f32;
    fn wake_going(w: *const Way) -> bool;
}

/// How long a picture takes.
const PICTURE: f64 = 1.0 / 60.0;

#[derive(Default)]
struct All {
    windows: HashMap<ViewportId, Wake>,
    /// The first picture of any window.
    due: Option<Instant>,
    /// Ends the waiting for it, as it is sooner now.
    tell: Option<fn()>,
}

impl All {
    fn window(&mut self, id: ViewportId) -> &mut Wake {
        // SAFETY: needs nothing.
        self.windows.entry(id).or_insert_with(|| unsafe { wake_new() })
    }

    /// Returns true if that is sooner than it was.
    fn sooner(&mut self, wait: f64) -> bool {
        // (A very long time means never.)
        let Some(at) = Duration::try_from_secs_f64(wait).ok().and_then(|d| Instant::now().checked_add(d)) else { return false };
        let sooner = self.due.is_none_or(|d| at < d);
        if sooner {
            self.due = Some(at);
        }
        sooner
    }
}

fn all(ctx: &Context) -> Arc<Mutex<All>> {
    ctx.kept(|k| k.get_or(Id::new("wake"), Arc::<Mutex<All>>::default).clone())
}

/// `tell` is called, by any thread, when a picture is due sooner than `wait` said.
/// The first one is due now.
pub fn install(ctx: &Context, tell: fn()) {
    let all = all(ctx);
    let mut all = all.lock();
    all.tell = Some(tell);
    all.due = Some(Instant::now());
}

/// How long it is until the next picture, if one was asked for.
pub fn wait(ctx: &Context) -> Option<Duration> {
    all(ctx).lock().due.map(|d| d.saturating_duration_since(Instant::now()))
}

/// The pictures of all windows are made now.
pub fn start(ctx: &Context) {
    all(ctx).lock().due = None;
}

/// A picture of this window begins. Returns true if it was asked for without a wait.
pub fn begin(ctx: &Context) -> bool {
    let all = all(ctx);
    let mut all = all.lock();
    let w = all.window(ctx.viewport_id());
    // SAFETY: it is a window of wake_new.
    let next = unsafe { wake_begin(w) };
    let at_once = w.at_once;
    if next {
        all.sooner(0.0);
    }
    at_once
}

pub trait Again {
    /// Another picture of this window after that time, unless one comes sooner.
    fn again_after(&self, time: Duration);

    /// (Less than nothing is never.)
    fn again_after_secs(&self, time: f32) {
        if let Ok(time) = Duration::try_from_secs_f32(time) {
            self.again_after(time);
        }
    }

    /// Another picture at once.
    fn again(&self) {
        self.again_after(Duration::ZERO);
    }
}

impl Again for Context {
    fn again_after(&self, time: Duration) {
        // (The tests compare with egui.)
        #[cfg(test)]
        self.request_repaint_after(time);
        let all = all(self);
        let mut all = all.lock();
        let w = all.window(self.viewport_id());
        // SAFETY: it is a window of wake_new.
        let sooner = unsafe { wake_ask(w, time.as_secs_f64(), PICTURE) };
        let wait = w.wait;
        if sooner && all.sooner(wait) {
            let tell = all.tell;
            drop(all);
            if let Some(tell) = tell {
                tell();
            }
        }
    }
}

/// How far `id` is on its way between not there, 0, and there, 1; at first it is where it should be.
pub fn on_its_way(ctx: &Context, id: Id, there: bool) -> f32 {
    use crate::input::Seen as _;
    let (time, steady) = ctx.seen(|i| (i.time, i.stable_dt));
    let takes = ctx.own_style().animation_time;
    let (at, going) = ctx.kept(|k| {
        let way = k.get_or(id.with("way"), Way::default);
        // SAFETY: it lives until both return.
        unsafe { (wake_go(way, there, time, steady, takes), wake_going(way)) }
    });
    if going {
        ctx.again();
    }
    at
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::Seen as _;
    use crate::gui::{pos2, vec2};
    use crate::gui::{Event, MouseWheelUnit, RawInput};
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

    #[test]
    fn same_as_egui() {
        let mut seen = [0usize; 4];
        for seed in 0..100 {
            let rng = &mut StdRng::seed_from_u64(seed);
            let ctx = Context::default();
            crate::input::install(&ctx);
            let (mut time, mut there) = (1.0, false);
            for step in 0..200 {
                let events = match rng.gen_range(0..12) {
                    0 => vec![Event::PointerMoved(pos2(rng.gen_range(0.0..100.0), 5.0))],
                    1 => vec![Event::MouseWheel { unit: MouseWheelUnit::Line, delta: vec2(0.0, 1.0), modifiers: Default::default() }],
                    2 => vec![Event::Text("a".into())],
                    _ => vec![],
                };
                let ask = [None, None, None, Some(0), Some(5), Some(100), Some(800)][rng.gen_range(0..7)];
                there ^= rng.gen_range(0..12) == 0;
                time += [0.016, 0.016, 0.03, 0.5][rng.gen_range(0..4)];
                let known = step > 0;
                let out = ctx.run(RawInput { time: Some(time), events, ..Default::default() }, |ctx| {
                    if let Some(ms) = ask {
                        ctx.again_after(Duration::from_millis(ms));
                    }
                    let at_once = all(ctx).lock().windows[&ViewportId::ROOT].at_once;
                    assert!(!known || at_once == ctx.requested_repaint_last_pass(), "seed {seed}, step {step}");
                    let (a, b) = (on_its_way(ctx, Id::new("x"), there), ctx.animate_bool_responsive(Id::new("x").into(), there));
                    assert!((a - b).abs() < 1e-5, "seed {seed}, step {step}: {a} {b}");
                    seen[0] += at_once as usize;
                    seen[1] += (a > 0.0 && a < 1.0) as usize;
                });
                let (a, b) = (all(&ctx).lock().windows[&ViewportId::ROOT].wait, out.viewport_output[&crate::gui::ViewportId::ROOT.into()].repaint_delay);
                assert!(if b == Duration::MAX { a.is_infinite() } else { (a - b.as_secs_f64()).abs() < 1e-6 }, "seed {seed}, step {step}: {a} {b:?}");
                seen[2] += a.is_infinite() as usize;
                seen[3] += (a > 0.0 && a.is_finite()) as usize;
            }
        }
        println!("{seen:?}");
        assert!(seen.iter().all(|n| *n > 500), "{seen:?}");
    }

    /// Whoever waits is told when it is sooner, by any thread, and only then.
    #[test]
    fn tells_who_waits() {
        static TOLD: AtomicUsize = AtomicUsize::new(0);
        let ctx = Context::default();
        install(&ctx, || {
            TOLD.fetch_add(1, Relaxed);
        });
        let picture = || {
            start(&ctx);
            let _ = ctx.run(RawInput::default(), |ctx| ctx.seen(|_| ()));
            TOLD.swap(0, Relaxed)
        };
        (0..3).for_each(|_| _ = picture());
        assert_eq!(wait(&ctx), None);
        let ask = |ms| {
            let other = ctx.clone();
            std::thread::spawn(move || other.again_after(Duration::from_millis(ms))).join().unwrap();
            TOLD.swap(0, Relaxed)
        };
        assert_eq!(ask(10_000), 1);
        assert!(wait(&ctx).is_some_and(|w| w > Duration::from_secs(5)));
        assert_eq!((ask(20_000), ask(3_000), ask(0), ask(0)), (0, 1, 1, 0));
        assert_eq!(wait(&ctx), Some(Duration::ZERO));
        // One more after that, and then none.
        picture();
        assert_eq!(wait(&ctx), Some(Duration::ZERO));
        picture();
        assert_eq!(wait(&ctx), None);
    }
}
