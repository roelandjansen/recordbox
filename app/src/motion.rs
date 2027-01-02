//! recordbox's own interface motion (not rekordbox's: rekordbox snaps every state change).
//!
//! Time-based easing keyed by widget id. A widget asks for the value to show this frame
//! (`toward` for a 0..1 state such as hover, `tween` for any number that jumps, `follow` for a
//! number that moves continuously); the store remembers where each one was, eases it with
//! wall-clock time (so 60 Hz and 120 Hz look the same), and counts what has not arrived yet.
//! `end_frame` asks for the next frame only while something is still moving, so the app idles
//! at zero repaints. Settled values are exactly the target, so a screen at rest is drawn with
//! exactly the colours and positions it had before this module existed.
//!
//! Levels (Preferences > Advanced > Others > recordbox > Interface motion, stored under the
//! library setting `recordbox_motion`): Full; Reduced (colour and opacity fades stay, shorter;
//! movement, sliding and smooth scrolling go), also chosen when the desktop has animations switched off;
//! Off (every value is its target: the app behaves and draws exactly as before).
//!
//! `--screenshot` runs: Full unless `PREPDECK_SHOT_MOTION=off|reduced|full` says otherwise,
//! and every value snaps to its target from five frames before the picture (`settle`).

use crate::wake::Again as _;
use crate::input::Seen as _;
use crate::gui::{Color32, Id, Rgba};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering::Relaxed};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Level {
    Full = 0,
    Reduced = 1,
    Off = 2,
}

impl Level {
    pub fn from_u8(v: u8) -> Level {
        match v {
            1 => Level::Reduced,
            2 => Level::Off,
            _ => Level::Full,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Level::Full => "Full",
            Level::Reduced => "Reduced",
            Level::Off => "Off",
        }
    }
}

/// What an animation changes: a colour or an opacity (kept, shorter, in Reduced) or a
/// position or size (dropped in Reduced).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Fade,
    Move,
}

// ---- Durations, chosen once (seconds).
/// Hover coming on: quick, so the pointer never waits for it.
pub const HOVER_IN: f32 = 0.07;
/// Hover going off and a press letting go: a little slower, so leaving feels soft.
pub const HOVER_OUT: f32 = 0.16;
/// A press released.
pub const RELEASE: f32 = 0.14;
/// Selection colour, drop-target highlights, read-outs.
pub const FEEDBACK: f32 = 0.11;
/// A row, page or tab becoming selected (going off: `HOVER_OUT`).
pub const SELECT: f32 = 0.066;
/// A control's drawn value travelling to a value set by a click or a reset.
pub const GLIDE: f32 = 0.12;
/// Panels, pages, modes and layouts appearing.
pub const PANEL: f32 = 0.18;
/// Smooth scrolling to a row, eased zoom.
pub const SCROLL: f32 = 0.14;
/// A refused drag going back to where it came from.
pub const SNAP_BACK: f32 = 0.22;

static SETTING: AtomicU8 = AtomicU8::new(0);
static SETTING_LOADED: AtomicBool = AtomicBool::new(false);
static SYSTEM_REDUCE: AtomicBool = AtomicBool::new(false);
static DESKTOP_ASKED: AtomicBool = AtomicBool::new(false);
static LEVEL: AtomicU8 = AtomicU8::new(2);
static SETTLE: AtomicBool = AtomicBool::new(false);
/// Values still moving in the last finished frame (tools and tests read it).
static LAST_ACTIVE: AtomicU32 = AtomicU32::new(0);

/// The level the user chose (before the desktop's setting is applied).
pub fn setting() -> Level {
    Level::from_u8(SETTING.load(Relaxed))
}

pub fn set_setting(l: Level) {
    SETTING.store(l as u8, Relaxed);
}

/// The level in effect this frame.
#[inline]
pub fn level() -> Level {
    Level::from_u8(LEVEL.load(Relaxed))
}

/// True when anything eases this frame (not Off, not settling for a screenshot).
#[inline]
pub fn on() -> bool {
    LEVEL.load(Relaxed) != Level::Off as u8 && !SETTLE.load(Relaxed)
}

/// True when things may move (Full only).
#[inline]
pub fn moves() -> bool {
    LEVEL.load(Relaxed) == Level::Full as u8 && !SETTLE.load(Relaxed)
}

/// True when recordbox's added feedback (row hover, read-outs, drop glow, cursors) is drawn:
/// any level but Off. Unlike `on`, it stays true while settling, so a screenshot taken with
/// the pointer over something shows the settled feedback.
#[inline]
pub fn extras() -> bool {
    LEVEL.load(Relaxed) != Level::Off as u8
}

/// Whether the desktop asks apps to reduce motion (GNOME: Accessibility > Reduce Animation).
pub fn system_reduce_motion() -> bool {
    SYSTEM_REDUCE.load(Relaxed)
}

/// Values that had not arrived at the end of the last frame.
pub fn last_active() -> u32 {
    LAST_ACTIVE.load(Relaxed)
}

#[repr(C)]
struct Item {
    _private: [u8; 0],
}

/// `struct motion` of c/ui/motion.h: where each value is, and the time of the picture.
#[repr(C)]
pub(crate) struct Motion {
    pub now: f64,
    pub step: f32,
    pub lead: f32,
    pub shown: f64,
    pub shown_step: f64,
    period: f64,
    pub picture: u64,
    pub active: u32,
    items: *mut Item,
    count: usize,
    size: usize,
}

extern "C" {
    fn motion_begin(m: *mut Motion, now: f64, usual: f32);
    fn motion_free(m: *mut Motion);
    fn motion_toward(m: *mut Motion, id: u64, target: f32, rise: f32, fall: f32, kind: u32, level: u32) -> f32;
    fn motion_tween(m: *mut Motion, id: u64, target: f32, time: f32, kind: u32, level: u32) -> f32;
    fn motion_glide(m: *mut Motion, id: u64, target: f32, jump: f32, time: f32, kind: u32, level: u32) -> f32;
    fn motion_follow(m: *mut Motion, id: u64, target: f32, time: f32, near: f32, kind: u32, level: u32) -> f32;
    fn motion_set(m: *mut Motion, id: u64, value: f32);
    fn motion_ease(part: f32) -> f32;
}

impl Default for Motion {
    fn default() -> Motion {
        // SAFETY: one of zeros is a good start.
        unsafe { std::mem::zeroed() }
    }
}

impl Drop for Motion {
    fn drop(&mut self) {
        // SAFETY: it is not used any more.
        unsafe { motion_free(self) }
    }
}

// SAFETY, for all of these: it is a good one from the start, and only C changes its table.
impl Motion {
    pub fn begin(&mut self, now: f64, usual: f32) {
        unsafe { motion_begin(self, now, usual) }
    }
    pub fn toward(&mut self, id: Id, target: f32, rise: f32, fall: f32, kind: Kind, level: Level) -> f32 {
        unsafe { motion_toward(self, id.value(), target, rise, fall, kind as u32, level as u32) }
    }
    pub fn tween(&mut self, id: Id, target: f32, time: f32, kind: Kind, level: Level) -> f32 {
        unsafe { motion_tween(self, id.value(), target, time, kind as u32, level as u32) }
    }
    pub fn glide(&mut self, id: Id, target: f32, jump: f32, time: f32, kind: Kind, level: Level) -> f32 {
        unsafe { motion_glide(self, id.value(), target, jump, time, kind as u32, level as u32) }
    }
    pub fn follow(&mut self, id: Id, target: f32, time: f32, near: f32, kind: Kind, level: Level) -> f32 {
        unsafe { motion_follow(self, id.value(), target, time, near, kind as u32, level as u32) }
    }
    pub fn set(&mut self, id: Id, value: f32) {
        unsafe { motion_set(self, id.value(), value) }
    }
}

thread_local! {
    static STORE: RefCell<Motion> = RefCell::default();
}

/// What counts in this picture: nothing moves while settling for a screenshot.
fn effective() -> Level {
    if on() { level() } else { Level::Off }
}

/// Start of a frame (main.rs, before anything is drawn). `shot`: the frame number of a
/// `--screenshot` run and whether its picture is about to be taken.
pub fn begin_frame(ctx: &crate::context::Context, db: &crate::db::Db, shot: Option<(u32, bool)>) {
    let (now, dt) = ctx.seen(|i| (i.time, i.stable_dt));
    if !SETTING_LOADED.swap(true, Relaxed) {
        let v = db.setting("recordbox_motion").and_then(|s| s.trim().parse::<u8>().ok()).unwrap_or(0);
        SETTING.store(v.min(2), Relaxed);
    }
    STORE.with(|s| s.borrow_mut().begin(now, dt));
    if shot.is_none() && !DESKTOP_ASKED.swap(true, Relaxed) {
        // Asked once, off the interface thread: it starts a program.
        std::thread::spawn(|| SYSTEM_REDUCE.store(crate::desktop::reduce_motion(), Relaxed));
    }
    let mut l = setting();
    if let Some((_, settle)) = shot {
        l = shot_level();
        SETTLE.store(settle, Relaxed);
    } else {
        SETTLE.store(false, Relaxed);
        if l == Level::Full && SYSTEM_REDUCE.load(Relaxed) {
            l = Level::Reduced;
        }
    }
    LEVEL.store(l as u8, Relaxed);
}

static LAST_CPU_US: AtomicU32 = AtomicU32::new(0);

/// main.rs, first thing in `update`: how long the last frame took on the CPU, not counting the wait
/// for the display (our update, tessellation and painting).
pub fn frame_cpu(secs: Option<f32>) {
    LAST_CPU_US.store(secs.map_or(0, |s| (s * 1e6) as u32), Relaxed);
}

/// The last frame's CPU time in ms, without the time it waited for the display (tools read it).
pub fn last_cpu_ms() -> f32 {
    LAST_CPU_US.load(Relaxed) as f32 / 1000.0
}

/// The display clock (seconds): advances by whole refresh periods per frame.
pub fn display_time() -> f64 {
    STORE.with(|s| s.borrow().shown)
}

/// How far the display clock moved this frame (0 on the first frame after idling).
pub fn display_step() -> f64 {
    STORE.with(|s| s.borrow().shown_step)
}

/// End of a frame: the one place that asks for another frame while something moves.
pub fn end_frame(ctx: &crate::context::Context) {
    let active = STORE.with(|s| s.borrow().active);
    LAST_ACTIVE.store(active, Relaxed);
    if active > 0 {
        ctx.again();
    }
}

fn shot_level() -> Level {
    static L: std::sync::OnceLock<Level> = std::sync::OnceLock::new();
    *L.get_or_init(|| match std::env::var("PREPDECK_SHOT_MOTION").as_deref() {
        Ok("off") => Level::Off,
        Ok("reduced") => Level::Reduced,
        _ => Level::Full,
    })
}

/// A 0..1 state shown eased: `rise` seconds going up, `fall` coming down (a part of the way
/// takes that part of the time). Unseen ids start at their target.
pub fn toward(id: Id, target: f32, rise: f32, fall: f32, kind: Kind) -> f32 {
    STORE.with(|s| s.borrow_mut().toward(id, target, rise, fall, kind, effective()))
}

/// A value that jumps (a click, a reset, a new scroll target) shown travelling to it over
/// `dur` seconds; a new target mid-way starts from where the value is drawn.
pub fn tween(id: Id, target: f32, dur: f32, kind: Kind) -> f32 {
    STORE.with(|s| s.borrow_mut().tween(id, target, dur, kind, effective()))
}

/// Like `tween`, but a change smaller than `jump` is followed at once (a drag tracks the
/// pointer exactly; only a jump, such as a click on the track, glides).
pub fn glide(id: Id, target: f32, jump: f32, dur: f32, kind: Kind) -> f32 {
    STORE.with(|s| s.borrow_mut().glide(id, target, jump, dur, kind, effective()))
}

/// A value that moves on its own every frame, shown with frame-rate independent exponential
/// smoothing (`tau` seconds to cover 63 % of the way); it arrives exactly once it is within
/// `eps`.
pub fn follow(id: Id, target: f32, tau: f32, eps: f32, kind: Kind) -> f32 {
    STORE.with(|s| s.borrow_mut().follow(id, target, tau, eps, kind, effective()))
}

/// Set a value at once (a press shows on its own frame).
pub fn set(id: Id, v: f32) {
    STORE.with(|s| s.borrow_mut().set(id, v))
}

/// The frame's time (seconds).
pub fn now() -> f64 {
    STORE.with(|s| s.borrow().now)
}

/// One frame's worth of time for the first step of a change (see `motion_begin`).
pub fn frame_lead() -> f32 {
    STORE.with(|s| s.borrow().lead)
}

/// Count something drawn this frame that is still moving outside the store (keeps frames
/// coming until it ends).
pub fn keep_alive() {
    STORE.with(|s| s.borrow_mut().active += 1);
}

/// Ease-in-out of a 0..1 progress, for callers that draw their own timeline.
pub fn ease(p: f32) -> f32 {
    // SAFETY: it only counts.
    unsafe { motion_ease(p) }
}

/// `a` to `b` by `t` in linear light (the endpoints are returned exactly).
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    if t <= 0.0 || a == b {
        return a;
    }
    if t >= 1.0 {
        return b;
    }
    let (x, y) = (Rgba::from(a).to_array(), Rgba::from(b).to_array());
    let l = |i: usize| x[i] + (y[i] - x[i]) * t;
    Color32::from(Rgba::from_rgba_premultiplied(l(0), l(1), l(2), l(3)))
}

/// A colour with its opacity multiplied by `t` (linear, premultiplied; exact at 0 and 1).
pub fn fade(c: Color32, t: f32) -> Color32 {
    if t >= 1.0 {
        c
    } else if t <= 0.0 {
        Color32::TRANSPARENT
    } else {
        c.linear_multiply(t)
    }
}

/// Store the chosen level in the library database.
pub fn save_setting(db: &crate::db::Db, l: Level) {
    set_setting(l);
    db.set_setting("recordbox_motion", &(l as u8).to_string());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The level is one global: the tests that set it run one at a time.
    static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn frame(ctx: &crate::context::Context, t: f64, f: impl FnOnce()) {
        let raw = crate::gui::RawInput { time: Some(t), predicted_dt: 1.0 / 120.0, ..Default::default() };
        let mut f = Some(f);
        let _ = ctx.run(raw, |ctx| {
            let (now, dt) = ctx.input(|i| (i.time, i.stable_dt));
            STORE.with(|s| s.borrow_mut().begin(now, dt));
            if let Some(f) = f.take() {
                f();
            }
        });
    }

    #[test]
    fn hover_eases_and_settles_exactly() {
        let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        LEVEL.store(Level::Full as u8, Relaxed);
        SETTLE.store(false, Relaxed);
        let ctx = crate::context::Context::default();
        let id = Id::new("t_hover");
        let mut v = 0.0;
        frame(&ctx, 0.0, || v = toward(id, 0.0, HOVER_IN, HOVER_OUT, Kind::Fade));
        assert_eq!(v, 0.0);
        frame(&ctx, 1.0, || v = toward(id, 1.0, HOVER_IN, HOVER_OUT, Kind::Fade));
        assert!(v > 0.0 && v < 1.0, "first frame shows some progress: {v}");
        frame(&ctx, 1.03, || v = toward(id, 1.0, HOVER_IN, HOVER_OUT, Kind::Fade));
        assert!(v > 0.5 && v < 1.0, "{v}");
        frame(&ctx, 1.2, || v = toward(id, 1.0, HOVER_IN, HOVER_OUT, Kind::Fade));
        assert_eq!(v, 1.0);
        // Off: always the target.
        LEVEL.store(Level::Off as u8, Relaxed);
        frame(&ctx, 1.21, || v = toward(id, 0.0, HOVER_IN, HOVER_OUT, Kind::Fade));
        assert_eq!(v, 0.0);
        LEVEL.store(Level::Full as u8, Relaxed);
    }

    #[test]
    fn reduced_keeps_fades_and_drops_moves() {
        let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        LEVEL.store(Level::Reduced as u8, Relaxed);
        SETTLE.store(false, Relaxed);
        let ctx = crate::context::Context::default();
        let (a, b) = (Id::new("t_fade"), Id::new("t_move"));
        let (mut f, mut m) = (0.0, 0.0);
        frame(&ctx, 0.0, || {
            toward(a, 0.0, 0.1, 0.1, Kind::Fade);
            tween(b, 0.0, 0.1, Kind::Move);
        });
        frame(&ctx, 0.5, || {
            f = toward(a, 1.0, 0.1, 0.1, Kind::Fade);
            m = tween(b, 50.0, 0.1, Kind::Move);
        });
        assert!(f < 1.0);
        assert_eq!(m, 50.0);
        LEVEL.store(Level::Full as u8, Relaxed);
    }

    #[test]
    fn glide_tracks_small_moves_exactly() {
        let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        LEVEL.store(Level::Full as u8, Relaxed);
        SETTLE.store(false, Relaxed);
        let ctx = crate::context::Context::default();
        let id = Id::new("t_glide");
        let mut v = 0.0;
        frame(&ctx, 0.0, || v = glide(id, 10.0, 4.0, GLIDE, Kind::Move));
        frame(&ctx, 0.01, || v = glide(id, 11.0, 4.0, GLIDE, Kind::Move));
        assert_eq!(v, 11.0, "a drag step is followed at once");
        frame(&ctx, 0.02, || v = glide(id, 40.0, 4.0, GLIDE, Kind::Move));
        assert!(v > 11.0 && v < 40.0, "a jump glides: {v}");
        frame(&ctx, 0.5, || v = glide(id, 40.0, 4.0, GLIDE, Kind::Move));
        assert_eq!(v, 40.0);
    }

    #[test]
    fn follow_is_frame_rate_independent() {
        let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        LEVEL.store(Level::Full as u8, Relaxed);
        SETTLE.store(false, Relaxed);
        let run = |hz: f64| {
            let ctx = crate::context::Context::default();
            let id = Id::new(("t_follow", hz as i32));
            let mut v = 0.0;
            frame(&ctx, 0.0, || v = follow(id, 0.0, 0.03, 0.01, Kind::Move));
            let n = (0.05 * hz) as i32;
            for k in 1..=n {
                frame(&ctx, k as f64 / hz, || v = follow(id, 100.0, 0.03, 0.01, Kind::Move));
            }
            v
        };
        let (a, b) = (run(60.0), run(120.0));
        assert!((a - b).abs() < 3.0, "60 Hz {a} vs 120 Hz {b}");
    }

    #[test]
    fn mix_is_exact_at_the_ends_and_linear_between() {
        let (a, b) = (Color32::from_rgb(0x28, 0x28, 0x28), Color32::from_rgb(0x3C, 0x3C, 0x3C));
        assert_eq!(mix(a, b, 0.0), a);
        assert_eq!(mix(a, b, 1.0), b);
        let m = mix(Color32::BLACK, Color32::WHITE, 0.5);
        // Half way in linear light is #BCBCBC in sRGB, not #808080.
        assert!((m.r() as i32 - 0xBC).abs() <= 1, "{m:?}");
    }
}
