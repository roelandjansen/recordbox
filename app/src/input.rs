//! The input of a window for each picture: what the mouse did and the time (c/ui/mouse.h), the keys (c/ui/held.h), and how the
//! window is.

use crate::wake::Again as _;
use crate::c_controls::Point;
use crate::keep::Keep as _;
use crate::gui::{pos2, vec2, Event, EventFilter, Id, Key, Modifiers, MouseWheelUnit, PointerButton, Pos2, Rect, Vec2, ViewportId};
use crate::context::Context;
use crate::ui::Ui;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const MOVE: u32 = 0;
const BUTTON: u32 = 1;
const LEAVE: u32 = 2;
const WHEEL: u32 = 3;
const ZOOM: u32 = 4;

#[repr(C)]
struct RawEvent {
    kind: u32,
    at: Point,
    button: u32,
    pressed: bool,
    by: Point,
    unit: u32,
    sideways: bool,
    zooms: bool,
}

#[repr(C)]
struct Picture {
    time: f64,
    expected: f32,
    at_once: bool,
    page: f32,
}

#[repr(C)]
struct KeyEvent {
    key: u32,
    pressed: bool,
    again: bool,
}

/// The keys that are held.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Keys([u64; 4]);

const SHIFT: u32 = 1;
const CTRL: u32 = 2;
const ALT: u32 = 4;

/// Where the mouse is, and its buttons.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Mouse {
    time: f64,
    passed: f32,
    steady: f32,
    expected: f32,
    here: bool,
    last: Point,
    known: bool,
    at: Point,
    moved: Point,
    speed: Point,
    heading: Point,
    down: u32,
    pressed: u32,
    released: u32,
    clicked: bool,
    held: bool,
    from: Point,
    held_since: f64,
    since_click: f32,
    since_move: f32,
    since_wheel: f32,
    turned: Point,
    scroll: Point,
    zoom: f32,
    goes_on: bool,
}

#[repr(C)]
struct Raw {
    _private: [u8; 0],
}

extern "C" {
    fn mouse_new() -> *mut Raw;
    fn mouse_free(m: *mut Raw);
    fn mouse_begin(m: *mut Raw, p: *const Picture, events: *const RawEvent, count: usize);
    fn mouse_now(m: *const Raw) -> *const Mouse;
    fn held_begin(k: *mut Keys, events: *mut KeyEvent, count: usize);
    fn held_now(k: *const Keys, key: u32) -> bool;
    fn held_match(with: u32, wanted: u32) -> bool;
}

fn place(p: Point) -> Pos2 {
    pos2(p.x, p.y)
}

fn way(p: Point) -> Vec2 {
    vec2(p.x, p.y)
}

impl Mouse {
    /// Where it is, if it is in the window.
    pub fn latest_pos(&self) -> Option<Pos2> {
        self.here.then(|| place(self.last))
    }

    /// The same, but also in the picture in which it leaves the window.
    pub fn interact_pos(&self) -> Option<Pos2> {
        self.known.then(|| place(self.at))
    }

    pub fn delta(&self) -> Vec2 {
        way(self.moved)
    }

    /// Points for each second.
    pub fn velocity(&self) -> Vec2 {
        way(self.speed)
    }

    /// Of length 1, or 0.
    pub fn direction(&self) -> Vec2 {
        way(self.heading)
    }

    pub fn is_still(&self) -> bool {
        self.velocity() == Vec2::ZERO
    }

    /// Where a button went down that still is.
    pub fn press_origin(&self) -> Option<Pos2> {
        self.held.then(|| place(self.from))
    }

    pub fn press_start_time(&self) -> Option<f64> {
        self.held.then_some(self.held_since)
    }

    pub fn any_down(&self) -> bool {
        self.down != 0
    }

    pub fn any_pressed(&self) -> bool {
        self.pressed != 0
    }

    pub fn any_released(&self) -> bool {
        self.released != 0
    }

    pub fn any_click(&self) -> bool {
        self.clicked
    }

    pub fn button_down(&self, b: PointerButton) -> bool {
        self.down & 1 << number(b) != 0
    }

    pub fn button_pressed(&self, b: PointerButton) -> bool {
        self.pressed & 1 << number(b) != 0
    }

    pub fn primary_down(&self) -> bool {
        self.button_down(PointerButton::Primary)
    }

    pub fn primary_pressed(&self) -> bool {
        self.button_pressed(PointerButton::Primary)
    }

    pub fn primary_released(&self) -> bool {
        self.released & 1 != 0
    }

    pub fn time_since_last_click(&self) -> f32 {
        self.since_click
    }

    pub fn time_since_last_movement(&self) -> f32 {
        self.since_move
    }
}

/// The input of a window for this picture.
#[derive(Clone)]
pub struct Input {
    pub time: f64,
    /// Since the last picture.
    pub unstable_dt: f32,
    /// The same, but what is expected after a pause.
    pub stable_dt: f32,
    pub predicted_dt: f32,
    pub pointer: Mouse,
    /// What the wheel turned in this picture.
    pub raw_scroll_delta: Vec2,
    /// The same, spread over a few pictures.
    pub smooth_scroll_delta: Vec2,
    pub modifiers: Modifiers,
    /// In the order in which they came; those that somebody took are not there any more.
    pub events: Vec<Event>,
    held: Keys,
    /// The window itself.
    pub screen: Rect,
    /// Where its contents are on the desktop, if that is known.
    pub inner: Option<Rect>,
    pub fullscreen: bool,
    /// The keyboard is for it.
    pub focused: bool,
    /// The user wants to close it.
    pub close: bool,
    /// Files that were dropped on it.
    pub dropped: Vec<PathBuf>,
}

impl Input {
    /// Before the first picture.
    fn new() -> Input {
        // SAFETY: it is not used before `begin` fills it in; all of its fields may be 0.
        let pointer: Mouse = unsafe { std::mem::zeroed() };
        Input {
            time: 0.0,
            unstable_dt: 0.0,
            stable_dt: 0.0,
            predicted_dt: 0.0,
            pointer,
            raw_scroll_delta: Vec2::ZERO,
            smooth_scroll_delta: Vec2::ZERO,
            modifiers: Modifiers::NONE,
            events: vec![],
            held: Keys::default(),
            screen: Rect::from_min_size(Pos2::ZERO, vec2(10_000.0, 10_000.0)),
            inner: None,
            fullscreen: false,
            focused: false,
            close: false,
            dropped: vec![],
        }
    }

    pub fn time_since_last_scroll(&self) -> f32 {
        self.pointer.since_wheel
    }

    /// How much larger things become with the wheel and Ctrl; 1: as they are.
    pub fn zoom_delta(&self) -> f32 {
        self.pointer.zoom
    }

    /// How often it was pressed; while it is held it repeats.
    pub fn num_presses(&self, key: Key) -> usize {
        self.events.iter().filter(|e| matches!(e, Event::Key { key: k, pressed: true, .. } if *k == key)).count()
    }

    pub fn key_pressed(&self, key: Key) -> bool {
        self.num_presses(key) > 0
    }

    /// What was held with the key when it was pressed, the last time in this picture; None if it was not. (`modifiers` is how
    /// it is at the end of the picture, when they can be up again.)
    pub fn pressed_with(&self, key: Key) -> Option<Modifiers> {
        self.events.iter().rev().find_map(|e| if let Event::Key { key: k, pressed: true, modifiers, .. } = e { (*k == key).then_some(*modifiers) } else { None })
    }

    pub fn key_released(&self, key: Key) -> bool {
        self.events.iter().any(|e| matches!(e, Event::Key { key: k, pressed: false, .. } if *k == key))
    }

    pub fn key_down(&self, key: Key) -> bool {
        // SAFETY: any number will do.
        unsafe { held_now(&self.held, key as u32) }
    }

    /// Takes the presses of it with these modifiers, and tells how many there were.
    pub fn count_and_consume_key(&mut self, modifiers: Modifiers, key: Key) -> usize {
        let before = self.events.len();
        self.events.retain(|e| !matches!(e, Event::Key { key: k, pressed: true, modifiers: m, .. } if *k == key && matches(*m, modifiers)));
        before - self.events.len()
    }

    pub fn consume_key(&mut self, modifiers: Modifiers, key: Key) -> bool {
        self.count_and_consume_key(modifiers, key) > 0
    }

    /// Without the keys that move the keyboard to another control.
    pub fn filtered_events(&self, filter: &EventFilter) -> Vec<Event> {
        self.events.iter().filter(|e| filter.matches(e)).cloned().collect()
    }
}

fn with_keys(m: Modifiers) -> u32 {
    let on = |is: bool, bit: u32| if is { bit } else { 0 };
    on(m.shift, SHIFT) | on(m.ctrl || m.command, CTRL) | on(m.alt, ALT)
}

/// Is a key with the modifiers `m` the one for a command with `wanted`?
pub fn matches(m: Modifiers, wanted: Modifiers) -> bool {
    // SAFETY: any numbers will do.
    unsafe { held_match(with_keys(m), with_keys(wanted)) }
}

struct Window {
    raw: *mut Raw,
    /// The picture that it is for.
    picture: u64,
    now: Input,
}

// SAFETY: C keeps nothing outside of it, and only one thread at a time has it.
unsafe impl Send for Window {}

impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: made by mouse_new.
        unsafe { mouse_free(self.raw) }
    }
}

type Windows = Arc<Mutex<HashMap<ViewportId, Window>>>;

fn number(b: PointerButton) -> u32 {
    match b {
        PointerButton::Primary => 0,
        PointerButton::Secondary => 1,
        PointerButton::Middle => 2,
        PointerButton::Extra1 => 3,
        PointerButton::Extra2 => 4,
    }
}

fn event(e: &Event) -> Option<RawEvent> {
    let zero = Point { x: 0.0, y: 0.0 };
    let none = RawEvent { kind: 0, at: zero, button: 0, pressed: false, by: zero, unit: 0, sideways: false, zooms: false };
    let point = |x: f32, y: f32| Point { x, y };
    Some(match *e {
        Event::PointerMoved(p) => RawEvent { kind: MOVE, at: point(p.x, p.y), ..none },
        Event::PointerButton { pos: p, button, pressed, .. } => RawEvent { kind: BUTTON, at: point(p.x, p.y), button: number(button), pressed, ..none },
        Event::PointerGone => RawEvent { kind: LEAVE, ..none },
        Event::MouseWheel { unit, delta, modifiers } => {
            let unit = match unit {
                MouseWheelUnit::Point => 0,
                MouseWheelUnit::Line => 1,
                MouseWheelUnit::Page => 2,
            };
            RawEvent { kind: WHEEL, by: point(delta.x, delta.y), unit, sideways: modifiers.shift, zooms: modifiers.command || modifiers.ctrl, ..none }
        }
        Event::Zoom(by) => RawEvent { kind: ZOOM, by: point(by, 0.0), ..none },
        _ => return None,
    })
}

/// The input since the picture before.
fn begin(ctx: &Context, w: &mut Window, picture: u64) {
    #[cfg(test)]
    let known = w.picture != u64::MAX || picture == 0;
    w.picture = picture;
    let at_once = crate::wake::begin(ctx);
    #[cfg(test)]
    let at_once = ctx.requested_repaint_last_pass() || at_once;
    let now = &mut w.now;
    let p = ctx.raw_input(|raw| {
        now.screen = raw.screen_rect.unwrap_or(now.screen);
        now.modifiers = raw.modifiers;
        now.focused = raw.focused;
        now.events.clone_from(&raw.events);
        now.dropped.clone_from(&raw.dropped_files);
        let window = &raw.window;
        now.inner = window.inner_rect;
        now.fullscreen = window.fullscreen;
        now.close = window.close;
        Picture { time: raw.time.unwrap_or(now.time + raw.predicted_dt as f64), expected: raw.predicted_dt, at_once, page: now.screen.height() }
    });

    let mouse: Vec<RawEvent> = now.events.iter().filter_map(event).collect();
    // SAFETY: made by mouse_new; the picture and the events live until it returns, and what it gives until the next one.
    let m = unsafe {
        mouse_begin(w.raw, &p, mouse.as_ptr(), mouse.len());
        *mouse_now(w.raw)
    };
    (now.time, now.unstable_dt, now.stable_dt, now.predicted_dt) = (m.time, m.passed, m.steady, m.expected);
    (now.raw_scroll_delta, now.smooth_scroll_delta) = (way(m.turned), way(m.scroll));
    now.pointer = m;

    let mut keys: Vec<KeyEvent> = now.events.iter().filter_map(|e| if let Event::Key { key, pressed, .. } = e { Some(KeyEvent { key: *key as u32, pressed: *pressed, again: false }) } else { None }).collect();
    // SAFETY: the list is as long as is told.
    unsafe { held_begin(&mut now.held, keys.as_mut_ptr(), keys.len()) };
    let repeats = now.events.iter_mut().filter_map(|e| if let Event::Key { repeat, .. } = e { Some(repeat) } else { None });
    repeats.zip(&keys).for_each(|(repeat, k)| *repeat = k.again);
    #[cfg(test)]
    tests::compare(ctx, &w.now, known && ctx.in_both());
}

/// Before the first picture of all there is nothing to look at.
fn started(ctx: &Context) -> bool {
    ctx.has_begun()
}

fn with_window<R>(ctx: &Context, f: impl FnOnce(&mut Window) -> R) -> R {
    let id = Id::new("input");
    let all = ctx.kept(|d| d.get::<Windows>(id)).unwrap_or_else(|| {
        let all = Windows::default();
        ctx.kept(|d| d.set(id, all.clone()));
        // (So that nothing is missed in pictures in which nobody asks.)
        ctx.at_begin(ready);
        ctx.at_end(ended);
        all
    });
    let viewport = ctx.viewport_id();
    let mut all = all.lock().unwrap();
    let w = all.entry(viewport).or_insert_with(|| {
        // SAFETY: it is checked that there is one.
        let raw = unsafe { mouse_new() };
        assert!(!raw.is_null(), "no memory");
        Window { raw, picture: u64::MAX, now: Input::new() }
    });
    // (Somebody asks for the first time in the middle of a picture.)
    if w.picture == u64::MAX && started(ctx) {
        begin(ctx, w, ctx.cumulative_pass_nr());
    }
    f(w)
}

/// A picture has begun. To be called then, before anything else looks; not between two pictures, as another thread may come
/// with a question then, which must not take what is for the next one.
pub fn ready(ctx: &Context) {
    if !started(ctx) {
        return;
    }
    let picture = ctx.cumulative_pass_nr();
    with_window(ctx, |w| {
        if w.picture != picture {
            begin(ctx, w, picture);
        }
    });
}

fn with<R>(ctx: &Context, f: impl FnOnce(&mut Input) -> R) -> R {
    with_window(ctx, |w| f(&mut w.now))
}

/// What came can change something that only shows in the next picture.
fn ended(ctx: &Context) {
    if ctx.seen(|i| i.pointer.goes_on || !i.events.is_empty()) {
        ctx.again();
    }
}

/// From now on C follows the mouse in all windows of this context. (Else from the first time that somebody asks.)
pub fn install(ctx: &Context) {
    with(ctx, |_| ());
}

pub trait Seen {
    /// Looks at the input of this window. Within `f` it is locked, so `f` must not come here again.
    fn seen<R>(&self, f: impl FnOnce(&Input) -> R) -> R;
    /// To take something of it, so that nobody else uses it in this picture.
    fn seen_mut<R>(&self, f: impl FnOnce(&mut Input) -> R) -> R;
    /// The window itself.
    fn screen(&self) -> Rect {
        self.seen(|i| i.screen)
    }

    /// Where the mouse is, if it is in the window.
    fn mouse(&self) -> Option<Pos2> {
        self.seen(|i| i.pointer.latest_pos())
    }
}

impl Seen for Context {
    fn seen<R>(&self, f: impl FnOnce(&Input) -> R) -> R {
        with(self, |i| f(i))
    }

    fn seen_mut<R>(&self, f: impl FnOnce(&mut Input) -> R) -> R {
        with(self, f)
    }
}

impl Seen for Ui {
    fn seen<R>(&self, f: impl FnOnce(&Input) -> R) -> R {
        self.ctx().seen(f)
    }

    fn seen_mut<R>(&self, f: impl FnOnce(&mut Input) -> R) -> R {
        self.ctx().seen_mut(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui::Rect;
    use crate::gui::RawInput;
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    fn in_egui(events: &[Event]) -> Vec<egui::Event> {
        events.iter().cloned().map(Into::into).collect()
    }

    /// In all tests: egui makes the same of it. `known`: C knows what was before.
    pub(super) fn compare(ctx: &Context, own: &Input, known: bool) {
        if !known {
            return;
        }
        let near = |a: f32, b: f32| a == b || (a - b).abs() <= 1e-3 * (1.0 + a.abs());
        let close = |a: Vec2, b: Vec2| near(a.x, b.x) && near(a.y, b.y);
        ctx.input(|i| {
            assert_eq!((&i.events, Rect::from(i.screen_rect), i.focused), (&in_egui(&own.events), own.screen, own.focused));
            assert!(Key::ALL.iter().all(|k| i.key_down((*k).into()) == own.key_down(*k)));
            let window = i.viewport();
            assert_eq!((window.inner_rect.map(Into::into), window.fullscreen, window.close_requested()), (own.inner, Some(own.fullscreen), own.close));
            let (a, b) = (&i.pointer, &own.pointer);
            assert_eq!((i.time, i.unstable_dt, i.stable_dt, i.predicted_dt, i.modifiers.into()), (own.time, own.unstable_dt, own.stable_dt, own.predicted_dt, own.modifiers));
            assert_eq!((a.latest_pos().map(Into::into), a.interact_pos().map(Into::into), a.delta().into()), (b.latest_pos(), b.interact_pos(), b.delta()));
            assert_eq!((a.press_origin().map(Into::into), a.press_start_time(), a.is_still()), (b.press_origin(), b.press_start_time(), b.is_still()));
            assert_eq!((a.any_pressed(), a.any_released(), a.any_click(), a.any_down()), (b.any_pressed(), b.any_released(), b.any_click(), b.any_down()));
            for n in [PointerButton::Primary, PointerButton::Secondary, PointerButton::Middle, PointerButton::Extra1, PointerButton::Extra2] {
                let e = n.into();
                assert_eq!((a.button_down(e), a.button_pressed(e), a.button_released(e)), (b.button_down(n), b.button_pressed(n), b.released & 1 << number(n) != 0), "{n:?}");
            }
            assert!(close(a.velocity().into(), b.velocity()) && close(a.direction().into(), b.direction()), "{:?} {:?} {:?} {:?}", a.velocity(), b.velocity(), a.direction(), b.direction());
            let since = |x: [f32; 3], y: [f32; 3]| x.iter().zip(&y).all(|(a, b)| near(*a, *b));
            let (x, y) = ([a.time_since_last_click(), a.time_since_last_movement(), i.time_since_last_scroll()], [b.time_since_last_click(), b.time_since_last_movement(), own.time_since_last_scroll()]);
            assert!(since(x, y), "{x:?} {y:?}");
            assert!(close(i.raw_scroll_delta.into(), own.raw_scroll_delta) && close(i.smooth_scroll_delta.into(), own.smooth_scroll_delta) && near(i.zoom_delta(), own.zoom_delta()), "{:?} {:?} {:?} {:?} {} {}", i.raw_scroll_delta, own.raw_scroll_delta, i.smooth_scroll_delta, own.smooth_scroll_delta, i.zoom_delta(), own.zoom_delta());
        });
    }

    /// Others, such as the thread for MIDI, may ask at any time. It is for the next picture what comes after that.
    #[test]
    fn asked_between_pictures() {
        let ctx = Context::default();
        let (at, modifiers) = (pos2(7.0, 8.0), Modifiers::NONE);
        ctx.seen(|i| assert_eq!(i.time, 0.0));
        install(&ctx);
        for n in 1..5 {
            let events = vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: n % 2 == 1, modifiers }];
            let _ = ctx.run(RawInput { time: Some(n as f64), events, ..Default::default() }, |ctx| {
                ctx.seen(|i| assert_eq!((i.time, i.pointer.any_pressed(), i.pointer.any_released()), (n as f64, n % 2 == 1, n % 2 == 0)));
            });
            let other = ctx.clone();
            assert_eq!(std::thread::spawn(move || other.seen(|i| i.time)).join().unwrap(), n as f64);
        }
    }

    /// Ctrl and F, down and up again in one picture, as on a slow moment.
    #[test]
    fn a_short_press_keeps_its_modifiers() {
        let ctrl = Modifiers { ctrl: true, command: true, ..Modifiers::NONE };
        let key = |key, pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: ctrl };
        let input = RawInput { events: vec![key(Key::F, true), key(Key::F, false)], modifiers: Modifiers::NONE, ..Default::default() };
        let _ = Context::default().run(input, |ctx| {
            assert_eq!(ctx.seen(|i| (i.pressed_with(Key::F), i.pressed_with(Key::A), i.modifiers.command)), (Some(ctrl), None, false));
        });
    }

    /// Commands find and take their keys as with egui.
    #[test]
    fn takes_keys_like_egui() {
        let some = |n: usize| [Modifiers::SHIFT, Modifiers::ALT, Modifiers { ctrl: true, command: true, ..Modifiers::NONE }].iter().enumerate().filter(|(i, _)| n >> i & 1 != 0).fold(Modifiers::NONE, |a, (_, m)| a | *m);
        let asked = [Modifiers::NONE, Modifiers::SHIFT, Modifiers::ALT, Modifiers::COMMAND, Modifiers::CTRL, Modifiers::COMMAND | Modifiers::SHIFT, Modifiers::CTRL | Modifiers::ALT];
        for (n, wanted) in (0..8).flat_map(|n| asked.map(|w| (n, w))) {
            let m = some(n);
            assert_eq!(matches(m, wanted), egui::Modifiers::from(m).matches_logically(wanted.into()), "{m:?} {wanted:?}");
            let key = |key, pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: m };
            let events = vec![key(Key::A, true), Event::Text("a".into()), key(Key::B, true), key(Key::A, true), key(Key::A, false), key(Key::Tab, true)];
            let _ = Context::default().run(RawInput { events, ..Default::default() }, |ctx| {
                let filter = EventFilter { horizontal_arrows: true, ..Default::default() };
                let own = ctx.seen_mut(|i| (i.num_presses(Key::A), i.count_and_consume_key(wanted, Key::A), i.consume_key(wanted, Key::C), i.key_pressed(Key::A), i.key_released(Key::A), in_egui(&i.events), in_egui(&i.filtered_events(&filter))));
                let (wanted, filter) = (egui::Modifiers::from(wanted), egui::EventFilter::from(filter));
                let egui = ctx.input_mut(|i| (i.num_presses(egui::Key::A), i.count_and_consume_key(wanted, egui::Key::A), i.consume_key(wanted, egui::Key::C), i.key_pressed(egui::Key::A), i.key_released(egui::Key::A), i.events.clone(), i.filtered_events(&filter)));
                assert_eq!(own, egui);
            });
        }
    }

    /// Anything that a mouse can do, in any order; `compare` looks at each picture.
    #[test]
    fn same_as_egui() {
        let mut seen = [0usize; 9];
        for seed in 0..200 {
            let rng = &mut StdRng::seed_from_u64(seed);
            let ctx = Context::default();
            install(&ctx);
            let (mut at, mut time) = (pos2(50.0, 50.0), 1.0);
            for _ in 0..200 {
                let modifiers = [Modifiers::NONE, Modifiers::NONE, Modifiers::SHIFT, Modifiers::COMMAND, Modifiers::CTRL, Modifiers::ALT][rng.gen_range(0..6)];
                let events = (0..[0, 1, 1, 2, 4][rng.gen_range(0..5)]).map(|_| match rng.gen_range(0..15) {
                    0..=3 => {
                        at += vec2(rng.gen_range(-9.0..9.0), rng.gen_range(-9.0..9.0));
                        Event::PointerMoved(at)
                    }
                    4 => {
                        at = pos2(rng.gen_range(0.0..300.0), rng.gen_range(0.0..200.0));
                        Event::PointerMoved(at)
                    }
                    5..=8 => {
                        let button = [PointerButton::Primary, PointerButton::Primary, PointerButton::Secondary, PointerButton::Middle, PointerButton::Extra1, PointerButton::Extra2][rng.gen_range(0..6)];
                        Event::PointerButton { pos: at, button, pressed: rng.gen(), modifiers }
                    }
                    9 => Event::PointerGone,
                    10 if rng.gen_range(0..4) == 0 => Event::Zoom(rng.gen_range(0.8..1.2)),
                    12.. => {
                        let key = [Key::A, Key::Tab, Key::Enter, Key::F35][rng.gen_range(0..4)];
                        Event::Key { key, physical_key: None, pressed: rng.gen(), repeat: false, modifiers }
                    }
                    _ => {
                        let unit = [MouseWheelUnit::Point, MouseWheelUnit::Line, MouseWheelUnit::Line, MouseWheelUnit::Page][rng.gen_range(0..4)];
                        Event::MouseWheel { unit, delta: vec2(rng.gen_range(-5.0..5.0), rng.gen_range(-5.0..5.0)), modifiers }
                    }
                });
                let events = events.collect();
                time += [0.0, 0.004, 0.016, 0.016, 0.1, 0.9][rng.gen_range(0..6)];
                let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(300.0, 200.0))), time: (seed % 5 > 0).then_some(time), modifiers, events, ..Default::default() };
                let again = rng.gen();
                let _ = ctx.run(input, |ctx| {
                    if again {
                        ctx.again();
                    }
                    ctx.seen(|i| {
                        let p = &i.pointer;
                        let what = [p.any_click(), p.any_down() && !p.any_pressed(), !p.is_still(), p.latest_pos() != p.interact_pos(), i.raw_scroll_delta == Vec2::ZERO && i.smooth_scroll_delta != Vec2::ZERO, i.zoom_delta() != 1.0, i.stable_dt != i.predicted_dt, i.key_down(Key::F35), i.events.iter().any(|e| matches!(e, Event::Key { repeat: true, .. }))];
                        what.iter().zip(&mut seen).for_each(|(w, n)| *n += *w as usize);
                    });
                });
            }
        }
        println!("{seen:?}");
        assert!(seen.iter().all(|n| *n > 500), "{seen:?}");
    }
}
