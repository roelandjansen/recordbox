//! Which control of a window the keyboard is for, from the C library (c/ui/focus.h). `c_react` tells it which controls
//! there are.

use crate::c_controls::{area, Area};
use crate::context::Context;
use crate::gui::{Event, Id, Key, LayerId, Rect};
use crate::response::Response;
use std::collections::HashMap;

const NEXT: u32 = 0;
const BACK: u32 = 1;
const UP: u32 = 2;
const RIGHT: u32 = 3;
const DOWN: u32 = 4;
const LEFT: u32 = 5;
const NONE: u32 = 6;

/// Keys that a control wants for itself: left and right, or up and down.
pub const SIDEWAYS: u32 = 2;
pub const UPRIGHT: u32 = 4;

#[repr(C)]
struct Raw {
    _private: [u8; 0],
}

extern "C" {
    fn focus_new() -> *mut Raw;
    fn focus_free(f: *mut Raw);
    fn focus_begin(f: *mut Raw, keys: *const u32, count: usize);
    fn focus_wants(f: *mut Raw, id: u64, r: Area, reached: bool);
    fn focus_end(f: *mut Raw);
    fn focus_now(f: *const Raw) -> u64;
    fn focus_before(f: *const Raw) -> u64;
    fn focus_ask(f: *mut Raw, id: u64);
    fn focus_leave(f: *mut Raw, id: u64);
    fn focus_keep(f: *mut Raw, id: u64, keep: u32);
}

/// That of one window.
pub struct Focus {
    raw: *mut Raw,
    /// The names of the numbers that C knows.
    ids: HashMap<u64, Id>,
    front: Option<LayerId>,
}

// SAFETY: C keeps nothing outside of it, and only one thread at a time has it.
unsafe impl Send for Focus {}

impl Drop for Focus {
    fn drop(&mut self) {
        // SAFETY: made by focus_new.
        unsafe { focus_free(self.raw) }
    }
}

// SAFETY, for all of these: made by focus_new, and any numbers will do.
impl Focus {
    pub fn new() -> Self {
        let f = unsafe { focus_new() };
        assert!(!f.is_null(), "no memory");
        Focus { raw: f, ids: HashMap::new(), front: None }
    }

    pub fn begin(&mut self, events: &[Event]) {
        if self.ids.len() > 5000 {
            let known = [self.now(), self.before()];
            self.ids.retain(|_, id| known.contains(&Some(*id)));
        }
        let keys: Vec<u32> = events.iter().filter_map(|e| match e {
            Event::Key { key, pressed: true, modifiers, .. } => Some(match key {
                Key::Tab if modifiers.shift => BACK,
                Key::Tab => NEXT,
                Key::ArrowUp => UP,
                Key::ArrowRight => RIGHT,
                Key::ArrowDown => DOWN,
                Key::ArrowLeft => LEFT,
                Key::Escape => NONE,
                _ => return None,
            }),
            _ => None,
        }).collect();
        unsafe { focus_begin(self.raw, keys.as_ptr(), keys.len()) }
    }

    pub fn wants(&mut self, id: Id, r: Rect, reached: bool) {
        self.ids.insert(id.value(), id);
        unsafe { focus_wants(self.raw, id.value(), area(r), reached) }
    }

    pub fn end(&mut self) {
        unsafe { focus_end(self.raw) }
    }

    pub fn now(&self) -> Option<Id> {
        self.ids.get(&unsafe { focus_now(self.raw) }).copied()
    }

    pub fn before(&self) -> Option<Id> {
        self.ids.get(&unsafe { focus_before(self.raw) }).copied()
    }

    pub fn ask(&mut self, id: Id) {
        self.ids.insert(id.value(), id);
        unsafe { focus_ask(self.raw, id.value()) }
    }

    pub fn leave(&mut self, id: Id) {
        unsafe { focus_leave(self.raw, id.value()) }
    }

    pub fn keep(&mut self, id: Id, keep: u32) {
        unsafe { focus_keep(self.raw, id.value(), keep) }
    }
}


fn with<R>(ctx: &Context, f: impl FnOnce(&mut Focus) -> R) -> R {
    crate::c_react::with_focus(ctx, f)
}

/// The control of this window that has the keyboard.
pub fn now(ctx: &Context) -> Option<Id> {
    with(ctx, |f| f.now())
}

pub fn has(ctx: &Context, id: Id) -> bool {
    now(ctx) == Some(id)
}

pub fn ask(ctx: &Context, id: Id) {
    with(ctx, |f| f.ask(id));
    #[cfg(test)]
    ctx.memory_mut(|m| m.request_focus(id.into()));
}

pub fn leave(ctx: &Context, id: Id) {
    with(ctx, |f| f.leave(id));
    #[cfg(test)]
    ctx.memory_mut(|m| m.surrender_focus(id.into()));
}

/// The control wants these keys (SIDEWAYS, UPRIGHT) itself while it has the keyboard, so that they do not go to another.
pub fn keep(ctx: &Context, id: Id, keys: u32) {
    with(ctx, |f| f.keep(id, keys));
    #[cfg(test)]
    ctx.memory_mut(|m| m.set_focus_lock_filter(id.into(), egui::EventFilter { tab: false, escape: false, horizontal_arrows: keys & SIDEWAYS != 0, vertical_arrows: keys & UPRIGHT != 0 }));
}

/// Until the next picture, the Tab and arrow keys stay in this layer and those in front of it.
pub fn stay_in(ctx: &Context, layer: Option<LayerId>) {
    with(ctx, |f| f.front = layer);
}

/// A control of `layer` that can have the keyboard; `c_react` says so for all of its own.
pub fn wants(ctx: &Context, layer: LayerId, id: Id, r: Rect) {
    with(ctx, |f| {
        let reached = f.front.is_none_or(|top| layer == top || layer.order > top.order);
        f.wants(id, r, reached)
    });
}

pub trait Keys {
    fn has_keys(&self) -> bool;
    /// It got them since the picture before.
    fn got_keys(&self) -> bool;
    /// It had them in the picture before.
    fn lost_keys(&self) -> bool;
    fn ask_keys(&self);
}

impl Keys for Response {
    fn has_keys(&self) -> bool {
        has(&self.ctx, self.id)
    }

    fn got_keys(&self) -> bool {
        with(&self.ctx, |f| f.now() == Some(self.id) && f.before() != Some(self.id))
    }

    fn lost_keys(&self) -> bool {
        with(&self.ctx, |f| f.now() != Some(self.id) && f.before() == Some(self.id))
    }

    fn ask_keys(&self) {
        ask(&self.ctx, self.id);
    }
}

/// For comparisons with egui: what egui says, or else C.
#[cfg(test)]
pub fn either(ctx: &Context, own: bool) -> Option<Id> {
    if own { now(ctx) } else { ctx.memory(|m| m.focused()).map(Into::into) }
}

/// Like `either`: whether this one has the keyboard, and whether it just lost it.
#[cfg(test)]
pub fn both(r: &Response, own: bool) -> (bool, bool) {
    if own { (r.has_keys(), r.lost_keys()) } else { (r.has_focus(), r.lost_focus()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui::{pos2, vec2};
    use crate::gui::Sense;
    use crate::gui::Modifiers;
    use rand::{rngs::StdRng, Rng, SeedableRng};

    /// Any controls and keys: in each picture the same one has the keyboard as with egui.
    #[test]
    fn like_egui() {
        let (mut moves, mut taken) = ([0; 7], 0);
        for seed in 0..150 {
            let mut rng = StdRng::seed_from_u64(seed);
            let ctx = Context::default();
            let mut own = Focus::new();
            let n = rng.gen_range(1..14);
            let grid = rng.gen_range(0..2) == 0;
            let mut places: Vec<Rect> = (0..n).map(|k| {
                if grid {
                    // (Not quite in line: of two that are as near, egui takes any.)
                    Rect::from_min_size(pos2((k % 4) as f32 * 60.0 + 0.37 * k as f32, (k / 4) as f32 * 25.0), vec2(50.0, 20.0))
                } else {
                    Rect::from_min_size(pos2(rng.gen_range(0.0..500.0), rng.gen_range(0.0..300.0)), vec2(rng.gen_range(5.0..120.0), rng.gen_range(5.0..60.0)))
                }
            }).collect();
            let id = |k: usize| Id::new(("control", k));
            let mut hidden = usize::MAX;
            for step in 0..120 {
                let mut events = vec![];
                for _ in 0..[0, 0, 1, 1, 1, 2][rng.gen_range(0..6)] {
                    let k = rng.gen_range(0..7);
                    let key = [Key::Tab, Key::Tab, Key::ArrowUp, Key::ArrowRight, Key::ArrowDown, Key::ArrowLeft, Key::Escape][k];
                    // (Escape less often.)
                    if k < 6 || rng.gen_range(0..3) == 0 {
                        events.push((k, Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: if k == 1 { Modifiers::SHIFT } else { Modifiers::NONE } }));
                    }
                }
                if rng.gen_range(0..12) == 0 {
                    hidden = rng.gen_range(0..n * 2);
                }
                if rng.gen_range(0..20) == 0 {
                    let k = rng.gen_range(0..n);
                    places[k] = places[k].translate(vec2(rng.gen_range(-40.0..40.0), rng.gen_range(-40.0..40.0)));
                }
                let asks = (rng.gen_range(0..15) == 0).then(|| rng.gen_range(0..n));
                let leaves = (rng.gen_range(0..25) == 0).then(|| rng.gen_range(0..n));
                let keeps = (rng.gen_range(0..4) == 0).then(|| (rng.gen_range(0..n), rng.gen_range(0..16u32)));
                let when = rng.gen_range(0..n);
                let list: Vec<Event> = events.iter().map(|e| e.1.clone()).collect();
                let input = crate::gui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(700.0, 500.0))), events: list.clone(), ..Default::default() };
                let was = own.now();
                own.begin(&list);
                let _ = ctx.run(input, |ctx| {
                    let ui = crate::ui::Ui::new(ctx.clone(), Id::new("all"), crate::gui::UiBuilder::new());
                    for k in 0..n {
                        if k == when {
                            if let Some(a) = asks {
                                ctx.memory_mut(|m| m.request_focus(id(a).into()));
                                own.ask(id(a));
                            }
                            if let Some(l) = leaves {
                                ctx.memory_mut(|m| m.surrender_focus(id(l).into()));
                                own.leave(id(l));
                            }
                            if let Some((c, keep)) = keeps {
                                let filter = egui::EventFilter { tab: keep & 1 != 0, horizontal_arrows: keep & SIDEWAYS != 0, vertical_arrows: keep & UPRIGHT != 0, escape: keep & 8 != 0 };
                                ctx.memory_mut(|m| m.set_focus_lock_filter(id(c).into(), filter));
                                own.keep(id(c), keep);
                            }
                        }
                        if k == hidden {
                            continue;
                        }
                        let r = ui.interact(places[k], id(k), Sense::click());
                        own.wants(id(k), places[k], true);
                        let ours = (own.now() == Some(id(k)), own.before() == Some(id(k)) && own.now() != Some(id(k)));
                        assert_eq!((r.has_focus(), r.lost_focus()), ours, "seed {seed}, step {step}, {k}, {list:?}");
                    }
                });
                own.end();
                let egui = ctx.memory(|m| m.focused()).map(Id::from);
                assert_eq!(egui, own.now(), "seed {seed}, step {step}, {list:?}");
                if own.now() != was {
                    events.iter().for_each(|e| moves[e.0] += 1);
                }
                taken += own.now().is_some() as usize;
            }
        }
        println!("{moves:?} moves, {taken} pictures with it");
        assert!(moves.iter().all(|&n| n > 100) && taken > 5000, "{moves:?} {taken}");
    }
}
