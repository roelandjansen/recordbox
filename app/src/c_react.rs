//! What controls do when the mouse or the keyboard is used on them, from the C library (c/ui/react.h): which one is meant,
//! what is a click and what is dragging. C also keeps the places of all controls.

use crate::input::Seen as _;
use crate::keep::Keep as _;
use crate::ui::Ui;
use crate::c_controls::{area, Area, Point};
use crate::focus::Focus;
use crate::gui::{pos2, Event, Key, PointerButton, Sense, ViewportId};
use crate::response::{Now, Response};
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
    whole: Area,
    layer: u64,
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
    fn react_shows(r: *mut RawReact, c: *const Control) -> bool;
    fn react_begin(r: *mut RawReact, time: f64, layers: *const u64, layer_count: usize, events: *const RawEvent, event_count: usize) -> bool;
    fn react_find(r: *const RawReact, id: u64, c: *mut Control) -> bool;
    fn react_to(r: *const RawReact, who: Who) -> Reaction;
    fn react_dragging(r: *const RawReact) -> bool;
    fn react_dragged(r: *const RawReact) -> u64;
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
    asked: Option<crate::gui::Id>,
    pressed: Option<crate::gui::Id>,
    /// The layers that controls are in, by their numbers.
    layers: HashMap<u64, crate::gui::LayerId>,
    /// See `with_those_of_egui`.
    #[cfg(test)]
    egui: bool,
}

/// One for each window.
type Windows = Arc<Mutex<HashMap<ViewportId, Window>>>;

fn window(windows: &mut HashMap<ViewportId, Window>, id: ViewportId) -> &mut Window {
    // SAFETY: react_new makes one, or gives null.
    windows.entry(id).or_insert_with(|| Window { react: React(unsafe { react_new() }), focus: Focus::new(), asked: None, pressed: None, layers: HashMap::new(), #[cfg(test)] egui: false })
}

fn senses(s: Sense) -> u32 {
    CLICK * s.senses_click() as u32 + DRAG * s.senses_drag() as u32
}

fn event(e: &Event) -> Option<RawEvent> {
    let new = |kind, at: crate::gui::Pos2, button, pressed| Some(RawEvent { kind, at: Point { x: at.x, y: at.y }, button, pressed });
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

/// The controls of the picture before, and what the mouse did since.
fn begin(ctx: &crate::context::Context, windows: &Windows) {
    crate::input::ready(ctx);
    let layers: Vec<u64> = crate::c_layers::all(ctx).iter().map(|l| l.id.value()).collect();
    let (time, events, keys) = ctx.seen(|i| (i.time, i.events.iter().filter_map(event).collect::<Vec<_>>(), i.events.clone()));
    let mut windows = windows.lock().unwrap();
    let w = window(&mut windows, ctx.viewport_id());
    w.pressed = w.asked.take();
    w.focus.begin(&keys);
    #[cfg(test)]
    let layers = with_those_of_egui(ctx, w).unwrap_or(layers);
    let r = &w.react;
    if !r.0.is_null() {
        // SAFETY: both lists are as long as is told; C copies what it keeps. Without memory nothing reacts.
        let _ = unsafe { react_begin(r.0, time, layers.as_ptr(), layers.len(), events.as_ptr(), events.len()) };
    }
}

/// The tests compare with controls of egui: where there are some that C does not know, it gets all of egui's list. Gives the layers then.
#[cfg(test)]
fn with_those_of_egui(ctx: &crate::context::Context, w: &mut Window) -> Option<Vec<u64>> {
    let order: Vec<crate::gui::LayerId> = ctx.memory(|m| m.layer_ids().map(Into::into).collect());
    ctx.viewport(|v| {
        let widgets = &v.prev_pass.widgets;
        let mut layers: Vec<crate::gui::LayerId> = widgets.layer_ids().map(Into::into).collect();
        layers.sort_by_key(|l| (l.order, order.iter().position(|o| o == l).map_or(0, |n| n + 1)));
        let all = || layers.iter().flat_map(|l| widgets.get_layer(egui::LayerId::from(*l)));
        // SAFETY, for these: made by react_new, and C copies what it is given.
        let known = |w: &egui::WidgetRect, r: &React| !w.sense.interactive() && !w.sense.is_focusable() || unsafe { react_find(r.0, w.id.value(), &mut control(w)) };
        if !w.egui && all().any(|e| !known(e, &w.react)) {
            w.egui = true;
            unsafe { react_begin(w.react.0, v.input.time, std::ptr::null(), 0, std::ptr::null(), 0) };
        }
        w.egui.then(|| {
            all().for_each(|e| assert!(unsafe { react_shows(w.react.0, &control(e)) }));
            layers.iter().map(|l| l.id.value()).collect()
        })
    })
}

#[cfg(test)]
fn control(w: &egui::WidgetRect) -> Control {
    Control { id: w.id.value(), area: area(w.interact_rect.into()), whole: area(w.rect.into()), layer: w.layer_id.id.value(), senses: senses(w.sense.into()), enabled: w.enabled }
}

fn windows(ctx: &crate::context::Context) -> Windows {
    let id = crate::gui::Id::new("c_react");
    if let Some(w) = ctx.kept(|d| d.get::<Windows>(id)) {
        return w;
    }
    // (Those have to know of a new picture first.)
    crate::input::install(ctx);
    crate::output::install(ctx);
    crate::c_layers::install(ctx);
    let windows = Windows::default();
    ctx.kept(|d| d.set(id, windows.clone()));
    let all = windows.clone();
    ctx.at_begin(move |ctx| begin(ctx, &all));
    let all = windows.clone();
    ctx.at_end(move |ctx| window(&mut all.lock().unwrap(), ctx.viewport_id()).focus.end());
    begin(ctx, &windows);
    windows
}

/// From now on C follows the mouse in all windows of this context. (Else from the first control on.)
pub fn install(ctx: &crate::context::Context) {
    windows(ctx);
}

/// Works with what tells which control of this window has the keyboard.
pub fn with_focus<R>(ctx: &crate::context::Context, f: impl FnOnce(&mut Focus) -> R) -> R {
    let windows = windows(ctx);
    let mut windows = windows.lock().unwrap();
    f(&mut window(&mut windows, ctx.viewport_id()).focus)
}

/// Presses this control in the next picture of this window, as if it was clicked: for keys that belong to a button.
pub fn press_next(ctx: &crate::context::Context, id: crate::gui::Id) {
    let windows = windows(ctx);
    window(&mut windows.lock().unwrap(), ctx.viewport_id()).asked = Some(id);
}

/// Whether a button is down with which the mouse moved too far for a click.
pub fn dragging(ctx: &crate::context::Context) -> bool {
    let windows = windows(ctx);
    let windows = windows.lock().unwrap();
    // SAFETY: made by react_new.
    windows.get(&ctx.viewport_id()).is_some_and(|w| !w.react.0.is_null() && unsafe { react_dragging(w.react.0) })
}

/// The number of the control that is being dragged.
pub fn dragged(ctx: &crate::context::Context) -> Option<u64> {
    let windows = windows(ctx);
    let windows = windows.lock().unwrap();
    let w = windows.get(&ctx.viewport_id()).filter(|w| !w.react.0.is_null())?;
    // SAFETY: made by react_new.
    Some(unsafe { react_dragged(w.react.0) }).filter(|id| *id != 0)
}

#[derive(Default)]
pub struct Used {
    pub clicked: bool,
    pub dragged: bool,
    pub hovered: bool,
}

/// What the mouse does with a control that is only shown after this.
pub fn used(ctx: &crate::context::Context, id: crate::gui::Id, sense: Sense) -> Used {
    let windows = windows(ctx);
    let windows = windows.lock().unwrap();
    let Some(w) = windows.get(&ctx.viewport_id()).filter(|w| !w.react.0.is_null()) else { return Used::default() };
    // SAFETY: made by react_new.
    let a = unsafe { react_to(w.react.0, Who { id: id.value(), senses: senses(sense), enabled: true, focused: false, enter: false }) };
    Used { clicked: a.clicked, dragged: a.dragged, hovered: a.hovered }
}

fn reaction(resp: &Response) -> Option<(Reaction, [bool; 4])> {
    let ctx = &resp.ctx;
    let windows = windows(ctx);
    let focused = crate::focus::has(ctx, resp.id);
    let enter = focused && ctx.seen(|i| i.key_pressed(Key::Space) || i.key_pressed(Key::Enter));
    let who = Who { id: resp.id.value(), senses: senses(resp.sense), enabled: resp.enabled(), focused, enter };
    let windows = windows.lock().unwrap();
    let w = windows.get(&ctx.viewport_id()).filter(|w| !w.react.0.is_null())?;
    // SAFETY: made by react_new.
    let mut a = unsafe { react_to(w.react.0, who) };
    a.key_clicked |= w.pressed == Some(resp.id) && resp.enabled() && resp.sense.senses_click();
    // The left and the right button; twice and three times with the left one.
    let clicks = |button, count| a.clicked && unsafe { react_clicks(w.react.0, button, count) };
    let any = |button| (1..=3).any(|n| clicks(button, n));
    let all = [any(0), any(1), clicks(0, 2), clicks(0, 3)];
    Some((a, all))
}

/// C gets to know where it is, for the next picture.
fn shows(resp: &Response) {
    let windows = windows(&resp.ctx);
    let mut windows = windows.lock().unwrap();
    let w = window(&mut windows, resp.ctx.viewport_id());
    w.layers.insert(resp.layer_id.id.value(), resp.layer_id);
    #[cfg(test)]
    if w.egui {
        return;
    }
    if !w.react.0.is_null() {
        let c = Control { id: resp.id.value(), area: area(resp.interact_rect), whole: area(resp.rect), layer: resp.layer_id.id.value(), senses: senses(resp.sense), enabled: resp.enabled() };
        // SAFETY: made by react_new; C copies it. Without memory it does not react.
        let _ = unsafe { react_shows(w.react.0, &c) };
    }
}

/// Where a control is.
pub struct Found {
    pub layer_id: crate::gui::LayerId,
    pub rect: crate::gui::Rect,
}

/// In this picture, or if it did not show in it yet, in the one before.
pub fn find(ctx: &crate::context::Context, id: crate::gui::Id) -> Option<Found> {
    let windows = windows(ctx);
    let windows = windows.lock().unwrap();
    let w = windows.get(&ctx.viewport_id()).filter(|w| !w.react.0.is_null())?;
    let nowhere = area(crate::gui::Rect::ZERO);
    let mut c = Control { id: 0, area: nowhere, whole: nowhere, layer: 0, senses: 0, enabled: false };
    // SAFETY: made by react_new.
    let found = unsafe { react_find(w.react.0, id.value(), &mut c) };
    found.then(|| w.layers.get(&c.layer).map(|l| Found { layer_id: *l, rect: crate::c_panel::rect(c.whole) })).flatten()
}

/// What is near the mouse in egui's list, and what C has of it.
#[cfg(test)]
fn lists(ctx: &crate::context::Context) -> String {
    let near: Vec<egui::WidgetRect> = ctx.viewport(|v| {
        let at = v.input.pointer.interact_pos().unwrap_or_default();
        let widgets = &v.prev_pass.widgets;
        widgets.layer_ids().flat_map(|l| widgets.get_layer(l)).filter(|w| w.interact_rect.expand(6.0).contains(at)).copied().collect()
    });
    let c: Vec<_> = near.iter().map(|w| (find(ctx, w.id.into()).map(|f| f.rect), w.layer_id, w.id, w.interact_rect, w.sense, w.enabled)).collect();
    let meant = ctx.interaction_snapshot(|i| format!("{:?} {:?}", i.hovered, i.contains_pointer));
    format!("{meant}\n{:?} {:?}\n{c:#?}", ctx.seen(|i| (i.time, i.pointer.latest_pos())), crate::c_layers::all(ctx))
}

/// The same control with what C makes of it.
fn from_c(mut resp: Response) -> Response {
    shows(&resp);
    if resp.enabled() && resp.sense.is_focusable() {
        crate::focus::wants(&resp.ctx, resp.layer_id, resp.id, resp.rect);
    } else {
        with_focus(&resp.ctx, |f| f.leave(resp.id));
    }
    let Some((a, [left, right, twice, thrice])) = reaction(&resp) else { return resp };
    resp.now = Now {
        inside: a.inside,
        hovered: a.hovered,
        held: a.held,
        left,
        right,
        twice,
        thrice,
        key: a.key_clicked,
        drag_started: a.drag_started,
        dragged: a.dragged,
        drag_stopped: a.drag_stopped,
        ..resp.now
    };
    resp.at = a.has_at.then(|| pos2(a.at.x, a.at.y));
    if a.loses_focus {
        crate::focus::leave(&resp.ctx, resp.id);
    }
    #[cfg(test)]
    assert_eq!((resp.now, resp.at), (Now::of(&resp.egui), resp.egui.interact_pointer_pos.map(Into::into)), "{:?} at {:?} {}", resp.id, resp.rect, lists(&resp.ctx));
    resp
}

/// The control as it is when nothing happens to it.
fn still(ui: &Ui, r: crate::gui::Rect, id: crate::gui::Id, sense: Sense) -> Response {
    #[cfg(test)]
    {
        use egui::response::Flags;
        let flags = if ui.is_enabled() { Flags::ENABLED } else { Flags::empty() };
        egui::Response { ctx: (**ui.ctx()).clone(), layer_id: ui.layer_id().into(), id: id.into(), rect: r.into(), interact_rect: ui.clip_rect().intersect(r).into(), sense: sense.into(), flags, interact_pointer_pos: None, intrinsic_size: None }.into()
    }
    #[cfg(not(test))]
    Response { ctx: ui.ctx().clone(), layer_id: ui.layer_id(), id, rect: r, interact_rect: ui.clip_rect().intersect(r), sense, now: Now { enabled: ui.is_enabled(), ..Now::default() }, at: None }
}

/// The ground of `ui`, as large as it is known by now. The mouse goes through it.
pub fn ground(ui: &Ui, r: crate::gui::Rect) -> Response {
    let resp = still(ui, r, ui.unique_id(), Sense::hover());
    shows(&resp);
    resp
}

/// Whether the mouse is somewhere in this ground or control, as it was in the picture before.
pub fn is_over(ctx: &crate::context::Context, id: crate::gui::Id) -> bool {
    let windows = windows(ctx);
    let windows = windows.lock().unwrap();
    let Some(w) = windows.get(&ctx.viewport_id()).filter(|w| !w.react.0.is_null()) else { return false };
    // SAFETY: made by react_new.
    unsafe { react_to(w.react.0, Who { id: id.value(), senses: 0, enabled: true, focused: false, enter: false }) }.inside
}

/// Takes the next `size` of space for a control, as `Ui::allocate_exact_size`.
pub fn space(ui: &mut Ui, size: crate::gui::Vec2, sense: Sense) -> (crate::gui::Rect, Response) {
    ui.allocate_exact_size(size, sense)
}

/// Takes the next space for a control, `size` or more, as `Ui::allocate_at_least`.
pub fn row(ui: &mut Ui, size: crate::gui::Vec2, sense: Sense) -> (crate::gui::Rect, Response) {
    ui.allocate_at_least(size, sense)
}

/// Something that can be clicked too from now on. The Tab key does not stop there, unless it did before.
pub fn clickable(resp: &Response) -> Response {
    let sense = resp.sense | (Sense::click() - Sense::FOCUSABLE);
    if sense == resp.sense {
        return resp.clone();
    }
    #[cfg(test)]
    return from_c(resp.egui.interact(sense.into()).into());
    #[cfg(not(test))]
    from_c(Response { sense, ..resp.clone() })
}

/// A control at a place of its own.
pub fn at(ui: &Ui, r: crate::gui::Rect, id: crate::gui::Id, sense: Sense) -> Response {
    let resp = still(ui, r, id, sense);
    #[cfg(test)]
    let resp = {
        let egui = ui.control_of_egui(r, id, sense);
        assert_eq!((resp.layer_id, resp.rect, resp.interact_rect, resp.enabled()), (egui.layer_id.into(), egui.rect.into(), egui.interact_rect.into(), egui.enabled()));
        Response::from(egui)
    };
    from_c(resp)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::response::Flags;
    use crate::gui::{vec2, Pos2, Rect, Vec2};
    use crate::gui::Order;
    use crate::gui::Modifiers;
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    const SIZE: Vec2 = vec2(300.0, 200.0);

    /// A key of a dialog presses its button once, in the next picture, and only if it can be used.
    #[test]
    fn presses_the_next_time() {
        let ctx = crate::context::Context::default();
        let show = |enabled: bool| {
            let mut all = [false; 2];
            let _ = ctx.run(Default::default(), |ctx| {
                crate::ui::panel(ctx, |ui| {
                    if !enabled {
                        ui.disable();
                    }
                    all = [0, 1].map(|n| {
                        let r = ui.control_of_egui(Rect::from_min_size(pos2(20.0 + 50.0 * n as f32, 20.0), vec2(40.0, 20.0)), crate::gui::Id::new(n), Sense::click());
                        reaction(&r.into()).unwrap().0.key_clicked
                    });
                });
            });
            all
        };
        assert_eq!(show(true), [false, false]);
        press_next(&ctx, crate::gui::Id::new(1));
        assert_eq!([show(true), show(true)], [[false, true], [false, false]]);
        press_next(&ctx, crate::gui::Id::new(0));
        assert_eq!([show(false), show(true)], [[false, false], [false, false]]);
    }

    /// Something on the screen: its layer, place, what it senses, and whether it is enabled.
    #[derive(Clone, Copy)]
    struct Thing {
        id: crate::gui::Id,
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
            id: crate::gui::Id::new(("thing", n)),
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

    /// `own`: C is told of them; else it reads them from egui.
    fn show(ctx: &crate::context::Context, things: &[Thing], order: &[usize], own: bool) -> Vec<Response> {
        let mut all = Vec::new();
        let mut layer = |ui: &mut crate::ui::Ui, n: usize| {
            ui.set_clip_rect(Rect::from_min_size(pos2(0.0, 0.0), SIZE));
            for t in things.iter().filter(|t| t.layer == n) {
                ui.scope_builder(crate::gui::UiBuilder::new().id_salt(t.id), |ui| {
                    if !t.enabled {
                        ui.disable();
                    }
                    all.push(if own { at(ui, t.rect, t.id, t.sense) } else { ui.control_of_egui(t.rect, t.id, t.sense).into() });
                });
            }
        };
        crate::ui::panel(ctx, |ui| layer(ui, 0));
        for &n in order {
            let kind = if n == 3 { Order::Foreground } else { Order::Middle };
            crate::c_layers::Layer::new(crate::gui::Id::new(("layer", n)), kind).at(pos2(20.0 * n as f32, 10.0)).width(100.0).show(ctx, |ui| layer(ui, n));
        }
        all
    }

    /// Plays the same mouse and keys to egui and to C, on screens full of things that lie across each other.
    #[test]
    fn same_as_egui() {
        let mut seen = [0usize; 13];
        for seed in 0..600 {
            let mut rng = StdRng::seed_from_u64(seed);
            let ctx = crate::context::Context::default();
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
                let input = crate::gui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), SIZE)), time: Some(time), events, ..Default::default() };
                let _ = ctx.run(input, |ctx| {
                    let had = ctx.memory(|m| m.focused());
                    for resp in show(ctx, &things, &order, seed % 2 == 0) {
                        let resp = resp.egui;
                        // egui took the focus away already, so C is asked as if it were still there.
                        let what = format!("seed {seed}, step {step}, {:?} at {:?}", resp.id, resp.rect);
                        let focused = had == Some(resp.id);
                        let enter = ctx.input(|i| i.key_pressed(crate::gui::Key::Space.into()) || i.key_pressed(crate::gui::Key::Enter.into()));
                        let who = Who { id: resp.id.value(), senses: senses(resp.sense.into()), enabled: resp.enabled(), focused, enter };
                        let windows = windows(ctx);
                        let windows = windows.lock().unwrap();
                        let own = !windows[&ctx.viewport_id()].egui;
                        assert!(seed % 2 == 1 || own);
                        if seed % 2 == 1 && own {
                            // (Only things that cannot be clicked, which C was not told of.)
                            continue;
                        }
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
                            ("left click", a.clicked && (1..4).any(|n| clicks(0, n)), resp.clicked_by(crate::gui::PointerButton::Primary.into())),
                            ("right click", a.clicked && (1..4).any(|n| clicks(1, n)), resp.clicked_by(crate::gui::PointerButton::Secondary.into())),
                            ("double click", a.clicked && clicks(0, 2), resp.double_clicked()),
                            ("triple click", a.clicked && clicks(0, 3), resp.triple_clicked()),
                            ("focus lost", a.loses_focus, lost),
                        ];
                        for (n, (name, c, egui)) in both.into_iter().enumerate() {
                            assert_eq!(c, egui, "{name}, {what}");
                            seen[n] += egui as usize;
                        }
                        assert_eq!(a.has_at.then(|| pos2(a.at.x, a.at.y)), resp.interact_pointer_pos().map(Into::into), "{what}");
                    }
                });
            }
        }
        // Each of them happened often enough to say something.
        println!("{seen:?}");
        assert!(seen.iter().all(|&n| n > 100), "{seen:?}");
    }
}
