//! What controls do when the mouse or the keyboard is used on them, from the C library (c/ui/react.h): which one is meant,
//! what is a click and what is dragging. egui still keeps the places of all controls and the order of the windows and menus.

use crate::keep::Keep as _;
use crate::c_controls::{Area, Point};
use crate::focus::Focus;
use egui::response::Flags;
use egui::{self, pos2, Event, Key, PointerButton, Response, Sense, ViewportId};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const CLICK: u32 = 1;
const DRAG: u32 = 2;

const MOVE: u32 = 0;
const BUTTON: u32 = 1;
const LEAVE: u32 = 2;
const STOP: u32 = 3;

#[repr(C)]
struct Control {
    id: u64,
    area: Area,
    layer: u32,
    senses: u32,
    enabled: bool,
}

#[repr(C)]
struct RawEvent {
    kind: u32,
    at: Point,
    button: u32,
    pressed: bool,
}

#[repr(C)]
struct Who {
    id: u64,
    senses: u32,
    enabled: bool,
    focused: bool,
    enter: bool,
}

#[repr(C)]
struct Reaction {
    inside: bool,
    hovered: bool,
    held: bool,
    clicked: bool,
    key_clicked: bool,
    drag_started: bool,
    dragged: bool,
    drag_stopped: bool,
    has_at: bool,
    at: Point,
    loses_focus: bool,
}

#[repr(C)]
struct RawReact {
    _private: [u8; 0],
}

extern "C" {
    fn react_new() -> *mut RawReact;
    fn react_free(r: *mut RawReact);
    fn react_begin(r: *mut RawReact, time: f64, controls: *const Control, control_count: usize, events: *const RawEvent, event_count: usize) -> bool;
    fn react_to(r: *const RawReact, who: Who) -> Reaction;
    fn react_dragging(r: *const RawReact) -> bool;
    #[cfg(test)]
    fn react_clicks(r: *const RawReact, button: u32, count: u32) -> bool;
}

struct React(*mut RawReact);

// SAFETY: C keeps nothing outside of it, and only one thread at a time has it.
unsafe impl Send for React {}

impl Drop for React {
    fn drop(&mut self) {
        // SAFETY: made by react_new.
        unsafe { react_free(self.0) }
    }
}

/// What a window has of it.
struct Window {
    react: React,
    focus: Focus,
    /// The control that a key presses in the next picture, and in this one.
    asked: Option<egui::Id>,
    pressed: Option<egui::Id>,
}

/// One for each window.
type Windows = Arc<Mutex<HashMap<ViewportId, Window>>>;

fn window(windows: &mut HashMap<ViewportId, Window>, id: ViewportId) -> &mut Window {
    // SAFETY: react_new makes one, or gives null.
    windows.entry(id).or_insert_with(|| Window { react: React(unsafe { react_new() }), focus: Focus::new(), asked: None, pressed: None })
}

fn senses(s: Sense) -> u32 {
    CLICK * s.senses_click() as u32 + DRAG * s.senses_drag() as u32
}

fn event(e: &Event) -> Option<RawEvent> {
    let new = |kind, at: egui::Pos2, button, pressed| Some(RawEvent { kind, at: Point { x: at.x, y: at.y }, button, pressed });
    match *e {
        Event::PointerMoved(at) => new(MOVE, at, 0, false),
        Event::PointerButton { pos, button, pressed, .. } => {
            let button = match button {
                PointerButton::Primary => 0,
                PointerButton::Secondary => 1,
                PointerButton::Middle => 2,
                PointerButton::Extra1 => 3,
                PointerButton::Extra2 => 4,
            };
            new(BUTTON, pos, button, pressed)
        }
        Event::PointerGone => new(LEAVE, pos2(0.0, 0.0), 0, false),
        Event::Key { key: Key::Escape, pressed: true, .. } => new(STOP, pos2(0.0, 0.0), 0, false),
        _ => None,
    }
}

/// The controls of the picture before from back to front, and what the mouse did since.
fn begin(ctx: &egui::Context, windows: &Windows) {
    let mut layers = crate::c_layers::all(ctx);
    // (Keeps the order of those of the same kind.)
    layers.sort_by_key(|l| l.order);
    let (time, controls, events, keys) = ctx.viewport(|v| {
        let widgets = &v.prev_pass.widgets;
        let mut controls = Vec::new();
        // Those that no window or menu has are behind the others of their kind.
        let mut all: Vec<egui::LayerId> = widgets.layer_ids().filter(|l| !layers.contains(l)).collect();
        all.append(&mut layers);
        all.sort_by_key(|l| l.order);
        for (n, layer) in all.into_iter().enumerate() {
            controls.extend(widgets.get_layer(layer).map(|w| Control {
                id: w.id.value(),
                area: Area { x0: w.interact_rect.min.x, y0: w.interact_rect.min.y, x1: w.interact_rect.max.x, y1: w.interact_rect.max.y },
                layer: n as u32,
                senses: senses(w.sense),
                enabled: w.enabled,
            }));
        }
        (v.input.time, controls, v.input.raw.events.iter().filter_map(event).collect::<Vec<_>>(), v.input.raw.events.clone())
    });
    let mut windows = windows.lock().unwrap();
    let w = window(&mut windows, ctx.viewport_id());
    w.pressed = w.asked.take();
    w.focus.begin(&keys);
    let r = &w.react;
    if !r.0.is_null() {
        // SAFETY: both lists are as long as is told; C copies what it keeps. Without memory nothing reacts.
        let _ = unsafe { react_begin(r.0, time, controls.as_ptr(), controls.len(), events.as_ptr(), events.len()) };
    }
}

fn windows(ctx: &egui::Context) -> Windows {
    let id = egui::Id::new("c_react");
    if let Some(w) = ctx.kept(|d| d.get::<Windows>(id)) {
        return w;
    }
    // (Those have to know of a new picture first.)
    crate::c_layers::install(ctx);
    let windows = Windows::default();
    ctx.kept(|d| d.set(id, windows.clone()));
    let all = windows.clone();
    ctx.on_begin_pass("c_react", Arc::new(move |ctx| begin(ctx, &all)));
    let all = windows.clone();
    ctx.on_end_pass("c_react", Arc::new(move |ctx| window(&mut all.lock().unwrap(), ctx.viewport_id()).focus.end()));
    begin(ctx, &windows);
    windows
}

/// From now on C follows the mouse in all windows of this context. (Else from the first control on.)
pub fn install(ctx: &egui::Context) {
    windows(ctx);
}

/// Works with what tells which control of this window has the keyboard.
pub fn with_focus<R>(ctx: &egui::Context, f: impl FnOnce(&mut Focus) -> R) -> R {
    let windows = windows(ctx);
    let mut windows = windows.lock().unwrap();
    f(&mut window(&mut windows, ctx.viewport_id()).focus)
}

/// Presses this control in the next picture of this window, as if it was clicked: for keys that belong to a button.
pub fn press_next(ctx: &egui::Context, id: egui::Id) {
    let windows = windows(ctx);
    window(&mut windows.lock().unwrap(), ctx.viewport_id()).asked = Some(id);
}

/// Whether a button is down with which the mouse moved too far for a click.
pub fn dragging(ctx: &egui::Context) -> bool {
    let windows = windows(ctx);
    let windows = windows.lock().unwrap();
    // SAFETY: made by react_new.
    windows.get(&ctx.viewport_id()).is_some_and(|w| !w.react.0.is_null() && unsafe { react_dragging(w.react.0) })
}

/// Whether a control, that is only shown after this, is clicked and dragged.
pub fn used(ctx: &egui::Context, id: egui::Id, sense: Sense) -> (bool, bool) {
    let windows = windows(ctx);
    let windows = windows.lock().unwrap();
    let Some(w) = windows.get(&ctx.viewport_id()).filter(|w| !w.react.0.is_null()) else { return (false, false) };
    // SAFETY: made by react_new.
    let a = unsafe { react_to(w.react.0, Who { id: id.value(), senses: senses(sense), enabled: true, focused: false, enter: false }) };
    (a.clicked, a.dragged)
}

fn reaction(resp: &Response) -> Option<Reaction> {
    let ctx = &resp.ctx;
    let windows = windows(ctx);
    let focused = crate::focus::has(ctx, resp.id);
    let enter = focused && ctx.input(|i| i.key_pressed(Key::Space) || i.key_pressed(Key::Enter));
    let who = Who { id: resp.id.value(), senses: senses(resp.sense), enabled: resp.enabled(), focused, enter };
    let windows = windows.lock().unwrap();
    let w = windows.get(&ctx.viewport_id()).filter(|w| !w.react.0.is_null())?;
    // SAFETY: made by react_new.
    let mut a = unsafe { react_to(w.react.0, who) };
    a.key_clicked |= w.pressed == Some(resp.id) && resp.enabled() && resp.sense.senses_click();
    Some(a)
}

/// The same control with what C makes of it.
fn from_c(mut resp: Response) -> Response {
    if resp.enabled() && resp.sense.is_focusable() {
        crate::focus::wants(&resp.ctx, resp.layer_id, resp.id, resp.rect);
    } else {
        with_focus(&resp.ctx, |f| f.leave(resp.id));
    }
    let Some(a) = reaction(&resp) else { return resp };
    let from_egui = (resp.flags, resp.interact_pointer_pos);
    resp.flags.set(Flags::CONTAINS_POINTER, a.inside);
    resp.flags.set(Flags::HOVERED, a.hovered);
    resp.flags.set(Flags::IS_POINTER_BUTTON_DOWN_ON, a.held);
    resp.flags.set(Flags::CLICKED, a.clicked);
    resp.flags.set(Flags::FAKE_PRIMARY_CLICKED, a.key_clicked);
    resp.flags.set(Flags::DRAG_STARTED, a.drag_started);
    resp.flags.set(Flags::DRAGGED, a.dragged);
    resp.flags.set(Flags::DRAG_STOPPED, a.drag_stopped);
    resp.interact_pointer_pos = a.has_at.then(|| pos2(a.at.x, a.at.y));
    if a.loses_focus {
        crate::focus::leave(&resp.ctx, resp.id);
    }
    if cfg!(test) {
        assert_eq!((resp.flags.bits(), resp.interact_pointer_pos), (from_egui.0.bits(), from_egui.1), "{:?} at {:?}", resp.id, resp.rect);
    }
    resp
}

/// Takes the next `size` of space for a control, as `Ui::allocate_exact_size`.
pub fn space(ui: &mut egui::Ui, size: egui::Vec2, sense: Sense) -> (egui::Rect, Response) {
    let (r, resp) = ui.allocate_exact_size(size, sense);
    (r, from_c(resp))
}

/// Takes the next space for a control, `size` or more, as `Ui::allocate_at_least`.
pub fn row(ui: &mut egui::Ui, size: egui::Vec2, sense: Sense) -> (egui::Rect, Response) {
    let (r, resp) = ui.allocate_at_least(size, sense);
    (r, from_c(resp))
}

/// Something that can be clicked too from now on, as `Response::interact`. The Tab key does not stop there, unless it did
/// before.
pub fn clickable(resp: &Response) -> Response {
    from_c(resp.interact(Sense::click() - Sense::FOCUSABLE))
}

/// A control at a place of its own, as `Ui::interact`.
pub fn at(ui: &egui::Ui, r: egui::Rect, id: egui::Id, sense: Sense) -> Response {
    from_c(ui.interact(r, id, sense))
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{vec2, Modifiers, Order, Pos2, Rect, Vec2};
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    const SIZE: Vec2 = vec2(300.0, 200.0);

    /// A key of a dialog presses its button once, in the next picture, and only if it can be used.
    #[test]
    fn presses_the_next_time() {
        let ctx = egui::Context::default();
        let show = |enabled: bool| {
            let mut all = [false; 2];
            let _ = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    if !enabled {
                        ui.disable();
                    }
                    all = [0, 1].map(|n| {
                        let r = ui.interact(Rect::from_min_size(pos2(20.0 + 50.0 * n as f32, 20.0), vec2(40.0, 20.0)), egui::Id::new(n), Sense::click());
                        reaction(&r).unwrap().key_clicked
                    });
                });
            });
            all
        };
        assert_eq!(show(true), [false, false]);
        press_next(&ctx, egui::Id::new(1));
        assert_eq!([show(true), show(true)], [[false, true], [false, false]]);
        press_next(&ctx, egui::Id::new(0));
        assert_eq!([show(false), show(true)], [[false, false], [false, false]]);
    }

    /// Something on the screen: its layer, place, what it senses, and whether it is enabled.
    #[derive(Clone, Copy)]
    struct Thing {
        id: egui::Id,
        layer: usize,
        rect: Rect,
        sense: Sense,
        enabled: bool,
    }

    /// Some lie across others, some are thin, some are far smaller than the reach of the mouse.
    fn thing(rng: &mut StdRng, n: usize) -> Thing {
        let side = |rng: &mut StdRng| match rng.gen_range(0..4) {
            0 => rng.gen_range(1..8) as f32,
            1 => rng.gen_range(8..30) as f32,
            2 => rng.gen_range(30..80) as f32,
            _ => rng.gen_range(80..300) as f32 + 0.5,
        };
        let sense = [Sense::hover(), Sense::click(), Sense::click(), Sense::drag(), Sense::click_and_drag()][rng.gen_range(0..5)];
        Thing {
            id: egui::Id::new(("thing", n)),
            layer: rng.gen_range(0..4),
            // (Whole numbers, so that edges meet.)
            rect: Rect::from_min_size(pos2(rng.gen_range(-10..290) as f32, rng.gen_range(-10..190) as f32), vec2(side(rng), side(rng))),
            sense,
            enabled: rng.gen_range(0..8) != 0,
        }
    }

    /// Where the mouse goes: near, just at what is still a click, to an edge of a thing, or anywhere.
    fn next_place(rng: &mut StdRng, from: Pos2, things: &[Thing]) -> Pos2 {
        match rng.gen_range(0..6) {
            0 | 1 => from + vec2(rng.gen_range(-3..4) as f32, rng.gen_range(-3..4) as f32),
            2 => from + vec2(6.0, 0.0),
            3 if !things.is_empty() => {
                let r = things[rng.gen_range(0..things.len())].rect;
                [r.min, r.max, r.center(), r.left_top() - vec2(5.0, 0.0), r.right_center() + vec2(2.0, 0.0), r.center_bottom()][rng.gen_range(0..6)]
            }
            _ => pos2(rng.gen_range(-20.0..320.0), rng.gen_range(-20.0..220.0)),
        }
    }

    fn show(ctx: &egui::Context, things: &[Thing], order: &[usize]) -> Vec<Response> {
        let mut all = Vec::new();
        let mut layer = |ui: &mut egui::Ui, n: usize| {
            ui.set_clip_rect(Rect::from_min_size(pos2(0.0, 0.0), SIZE));
            for t in things.iter().filter(|t| t.layer == n) {
                ui.scope_builder(egui::UiBuilder::new().id_salt(t.id), |ui| {
                    if !t.enabled {
                        ui.disable();
                    }
                    all.push(ui.interact(t.rect, t.id, t.sense));
                });
            }
        };
        egui::CentralPanel::default().show(ctx, |ui| layer(ui, 0));
        for &n in order {
            let kind = if n == 3 { Order::Foreground } else { Order::Middle };
            crate::c_layers::Layer::new(egui::Id::new(("layer", n)), kind, egui::UiKind::GenericArea).at(pos2(20.0 * n as f32, 10.0)).width(100.0).show(ctx, |ui| layer(ui, n));
        }
        all
    }

    /// Plays the same mouse and keys to egui and to C, on screens full of things that lie across each other.
    #[test]
    fn same_as_egui() {
        let mut seen = [0usize; 13];
        for seed in 0..600 {
            let mut rng = StdRng::seed_from_u64(seed);
            let ctx = egui::Context::default();
            install(&ctx);
            let mut things: Vec<Thing> = (0..rng.gen_range(1..14)).map(|n| thing(&mut rng, n)).collect();
            let mut at = pos2(50.0, 50.0);
            let mut down = [false; 5];
            let mut time = 1.0;
            for step in 0..150 {
                // Now and then something comes, goes, moves or is switched off, also while it is held.
                match rng.gen_range(0..40) {
                    0 => things.push(thing(&mut rng, 100 + step)),
                    1 if things.len() > 1 => {
                        things.swap_remove(rng.gen_range(0..things.len()));
                    }
                    2 => {
                        let n = rng.gen_range(0..things.len());
                        things[n].enabled = !things[n].enabled;
                    }
                    3 => {
                        let n = rng.gen_range(0..things.len());
                        things[n].rect = things[n].rect.translate(vec2(7.0, 3.0));
                    }
                    _ => {}
                }
                let mut events = Vec::new();
                for _ in 0..[0, 1, 1, 1, 2, 3, 5][rng.gen_range(0..7)] {
                    match rng.gen_range(0..20) {
                        0..=8 => {
                            at = next_place(&mut rng, at, &things);
                            events.push(Event::PointerMoved(at));
                        }
                        9..=16 => {
                            // (Mostly the left button.)
                            let n = [0, 0, 0, 0, 0, 1, 1, 2, 3, 4][rng.gen_range(0..10)];
                            down[n] = !down[n];
                            let button = [PointerButton::Primary, PointerButton::Secondary, PointerButton::Middle, PointerButton::Extra1, PointerButton::Extra2][n];
                            events.push(Event::PointerButton { pos: at, button, pressed: down[n], modifiers: Modifiers::NONE });
                        }
                        17 => events.push(Event::PointerGone),
                        n => {
                            let key = if n == 18 { Key::Escape } else { [Key::Space, Key::Enter][rng.gen_range(0..2)] };
                            events.push(Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
                        }
                    }
                }
                time += [0.0, 0.008, 0.016, 0.1, 0.25, 0.9][rng.gen_range(0..6)];
                let focus = things[rng.gen_range(0..things.len())].id;
                if rng.gen_range(0..5) == 0 {
                    crate::focus::ask(&ctx, focus);
                }
                let order = if rng.gen_range(0..2) == 0 { [1, 2, 3] } else { [2, 3, 1] };
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), SIZE)), time: Some(time), events, ..Default::default() };
                let _ = ctx.run(input, |ctx| {
                    let had = ctx.memory(|m| m.focused());
                    for resp in show(ctx, &things, &order) {
                        // egui took the focus away already, so C is asked as if it were still there.
                        let what = format!("seed {seed}, step {step}, {:?} at {:?}", resp.id, resp.rect);
                        let focused = had == Some(resp.id);
                        let enter = ctx.input(|i| i.key_pressed(Key::Space) || i.key_pressed(Key::Enter));
                        let who = Who { id: resp.id.value(), senses: senses(resp.sense), enabled: resp.enabled(), focused, enter };
                        let windows = windows(ctx);
                        let windows = windows.lock().unwrap();
                        let raw = windows[&ctx.viewport_id()].react.0;
                        // SAFETY: made by react_new.
                        let a = unsafe { react_to(raw, who) };
                        let clicks = |n, count| unsafe { react_clicks(raw, n, count) };
                        let has = |f| resp.flags.contains(f);
                        let lost = focused && !ctx.memory(|m| m.has_focus(resp.id));
                        let both = [
                            ("inside", a.inside, has(Flags::CONTAINS_POINTER)),
                            ("hovered", a.hovered, resp.hovered()),
                            ("held", a.held, resp.is_pointer_button_down_on()),
                            ("clicked", a.clicked, has(Flags::CLICKED)),
                            ("key clicked", a.key_clicked, has(Flags::FAKE_PRIMARY_CLICKED)),
                            ("drag started", a.drag_started, resp.drag_started()),
                            ("dragged", a.dragged, resp.dragged()),
                            ("drag stopped", a.drag_stopped, resp.drag_stopped()),
                            ("left click", a.clicked && (1..4).any(|n| clicks(0, n)), resp.clicked_by(PointerButton::Primary)),
                            ("right click", a.clicked && (1..4).any(|n| clicks(1, n)), resp.clicked_by(PointerButton::Secondary)),
                            ("double click", a.clicked && clicks(0, 2), resp.double_clicked()),
                            ("triple click", a.clicked && clicks(0, 3), resp.triple_clicked()),
                            ("focus lost", a.loses_focus, lost),
                        ];
                        for (n, (name, c, egui)) in both.into_iter().enumerate() {
                            assert_eq!(c, egui, "{name}, {what}");
                            seen[n] += egui as usize;
                        }
                        assert_eq!(a.has_at.then(|| pos2(a.at.x, a.at.y)), resp.interact_pointer_pos(), "{what}");
                    }
                });
            }
        }
        // Each of them happened often enough to say something.
        println!("{seen:?}");
        assert!(seen.iter().all(|&n| n > 100), "{seen:?}");
    }
}
