//! The layers of a window: dialogs, menus, lists and tips. Where they are and which is before which other is from the C
//! library (c/ui/layers.h); this makes room for what is in them.

use crate::style::Styled as _;
use crate::wake::Again as _;
use crate::input::Seen as _;
use crate::c_controls::{area, Area, Point};
use crate::c_panel::rect;
use crate::c_react;
use crate::keep::Keep as _;
use egui::{vec2, Align2, Context, Id, LayerId, Order, Pos2, Rect, Sense, UiBuilder, UiKind, UiStackInfo, Vec2, ViewportId};
use crate::response::Response;
use crate::ui::Ui;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct RawLayer {
    id: u64,
    kind: u32,
}

/// See struct layer_ask.
#[repr(C)]
struct Ask {
    layer: RawLayer,
    at: Point,
    corner: Point,
    middle: bool,
    stays: bool,
    size: Point,
    window: Area,
    time: f64,
    picture: f32,
    fade: f32,
    touched: bool,
    pressed: bool,
    mouse: Point,
}

#[repr(C)]
struct Place {
    area: Area,
    measures: bool,
    raised: bool,
    shows: f32,
}

#[repr(C)]
struct Raw {
    _private: [u8; 0],
}

extern "C" {
    fn layers_new() -> *mut Raw;
    fn layers_free(l: *mut Raw);
    fn layers_begin(l: *mut Raw, back: RawLayer, window: Area);
    fn layers_place(l: *mut Raw, a: *const Ask) -> Place;
    fn layers_drawn(l: *mut Raw, id: u64, size: Point) -> Area;
    fn layers_end(l: *mut Raw);
    fn layers_find(l: *const Raw, id: u64, area: *mut Area) -> bool;
    fn layers_under(l: *const Raw, at: Point, found: *mut RawLayer) -> bool;
    fn layers_get(l: *const Raw, n: usize, a: *mut RawLayer) -> bool;
}

/// Those of one window.
struct Window {
    raw: *mut Raw,
    /// The names of the numbers that C knows.
    names: HashMap<u64, LayerId>,
}

// SAFETY: C keeps nothing outside of it, and only one thread at a time has it.
unsafe impl Send for Window {}

impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: made by layers_new.
        unsafe { layers_free(self.raw) }
    }
}

type Windows = Arc<Mutex<HashMap<ViewportId, Window>>>;

// SAFETY, for all calls of C here: the layers were made by layers_new, and what they are given lives until they return.

fn window(all: &mut HashMap<ViewportId, Window>, id: ViewportId) -> &mut Window {
    all.entry(id).or_insert_with(|| {
        let raw = unsafe { layers_new() };
        assert!(!raw.is_null(), "no memory");
        Window { raw, names: HashMap::new() }
    })
}

fn point(x: f32, y: f32) -> Point {
    Point { x, y }
}

pub fn raw(l: LayerId) -> RawLayer {
    RawLayer { id: l.id.value(), kind: l.order as u32 }
}

fn begin(ctx: &Context, all: &Windows) {
    crate::input::ready(ctx);
    let (screen, back) = (ctx.screen(), LayerId::background());
    let mut all = all.lock().unwrap();
    let w = window(&mut all, ctx.viewport_id());
    w.names.insert(back.id.value(), back);
    unsafe { layers_begin(w.raw, raw(back), area(screen)) };
}

fn with<R>(ctx: &Context, f: impl FnOnce(&mut Window) -> R) -> R {
    within(ctx, ctx.viewport_id(), f)
}

fn within<R>(ctx: &Context, window_id: ViewportId, f: impl FnOnce(&mut Window) -> R) -> R {
    let id = Id::new("c_layers");
    let all = ctx.kept(|d| d.get::<Windows>(id)).unwrap_or_else(|| {
        let all = Windows::default();
        ctx.kept(|d| d.set(id, all.clone()));
        let of = all.clone();
        ctx.on_begin_pass("c_layers", Arc::new(move |ctx| begin(ctx, &of)));
        let of = all.clone();
        ctx.on_end_pass("c_layers", Arc::new(move |ctx| unsafe { layers_end(window(&mut of.lock().unwrap(), ctx.viewport_id()).raw) }));
        begin(ctx, &all);
        all
    });
    let mut all = all.lock().unwrap();
    f(window(&mut all, window_id))
}

/// From now on C knows the layers of all windows of this context. (Else from the first one on.)
pub fn install(ctx: &Context) {
    with(ctx, |_| ());
}

/// Where this layer is, or last was.
pub fn area_of(ctx: &Context, id: Id) -> Option<Rect> {
    let mut r = area(Rect::ZERO);
    let found = with(ctx, |w| unsafe { layers_find(w.raw, id.value(), &mut r) }).then(|| rect(r));
    // (The tests compare with some of egui's.)
    #[cfg(test)]
    let found = found.or_else(|| ctx.memory(|m| m.area_rect(id)));
    found
}

/// Whether one showed in this picture or the one before.
#[cfg(test)]
pub fn shows(ctx: &Context, id: Id) -> bool {
    let now = ctx.cumulative_pass_nr();
    ctx.kept(|k| k.get::<u64>(id.with("seen"))).is_some_and(|n| n + 1 >= now)
}

/// The front layer there.
pub fn under(ctx: &Context, at: Pos2) -> Option<LayerId> {
    let mut a = RawLayer::default();
    with(ctx, |w| (unsafe { layers_under(w.raw, point(at.x, at.y), &mut a) }).then(|| w.names[&a.id]))
}

/// All layers from back to front.
pub fn all(ctx: &Context) -> Vec<LayerId> {
    all_in(ctx, ctx.viewport_id())
}

pub fn all_in(ctx: &Context, window: ViewportId) -> Vec<LayerId> {
    within(ctx, window, |w| {
        let mut list = vec![];
        let mut a = RawLayer::default();
        while unsafe { layers_get(w.raw, list.len(), &mut a) } {
            list.push(w.names[&a.id]);
        }
        list
    })
}

/// Whether the mouse is in this part of a layer, and no other layer covers it there.
pub fn mouse_on(ctx: &Context, layer: LayerId, r: Rect) -> bool {
    let at = ctx.seen(|i| i.pointer.interact_pos());
    at.is_some_and(|at| r.is_positive() && r.contains(at) && under(ctx, at) == Some(layer))
}

/// The same for the layer that `ui` is in, as far as it shows there.
pub fn mouse_in(ui: &Ui, r: Rect) -> bool {
    mouse_on(ui.ctx(), ui.layer_id(), ui.clip_rect().intersect(r))
}

enum At {
    /// This corner of it is there.
    Corner(Align2, Pos2),
    Middle(Vec2),
    /// Where it was.
    Stays,
}

pub struct Layer {
    id: Id,
    order: Order,
    kind: UiKind,
    at: At,
    size: Vec2,
    sense: Sense,
}

pub struct Shown<R> {
    pub inner: R,
    pub area: Rect,
    /// Its ground.
    pub resp: Response,
}

#[cfg(test)]
thread_local! {
    /// As egui: in the picture in which a layer is only measured, the mouse finds what is in it at a place that is a guess.
    pub static GUESSES: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

impl Layer {
    /// In the upper left corner of the window, until it is told where.
    pub fn new(id: Id, order: Order, kind: UiKind) -> Layer {
        // (The Tab key does not stop at the ground.)
        let sense = Sense::click() - Sense::FOCUSABLE;
        Layer { id, order, kind, at: At::Corner(Align2::LEFT_TOP, Pos2::ZERO), size: vec2(f32::NAN, f32::NAN), sense }
    }

    pub fn at(self, at: Pos2) -> Self {
        self.corner_at(Align2::LEFT_TOP, at)
    }

    pub fn corner_at(mut self, corner: Align2, at: Pos2) -> Self {
        self.at = At::Corner(corner, at);
        self
    }

    /// In the middle of the window, and this much further.
    pub fn in_the_middle(mut self, further: Vec2) -> Self {
        self.at = At::Middle(further);
        self.sense = Sense::click() - Sense::FOCUSABLE;
        self
    }

    /// Where it was the last time.
    pub fn stays(mut self) -> Self {
        self.at = At::Stays;
        self
    }

    /// The mouse can drag it by its ground.
    pub fn moves(mut self) -> Self {
        self.sense = Sense::drag() - Sense::FOCUSABLE;
        self
    }

    /// Its ground takes no clicks.
    pub fn no_clicks(mut self) -> Self {
        self.sense = Sense::hover();
        self
    }

    /// The room that there is for what is in it, for as long as its size is not known.
    pub fn width(mut self, width: f32) -> Self {
        self.size.x = width;
        self
    }


    pub fn show<R>(self, ctx: &Context, add: impl FnOnce(&mut Ui) -> R) -> Shown<R> {
        let layer = LayerId::new(self.order, self.id);
        let ground = self.id.with("move");
        let c_react::Used { clicked, dragged, .. } = c_react::used(ctx, ground, self.sense);
        let screen = ctx.screen();
        let style = ctx.own_style();
        let usual = style.spacing.default_area_size;
        let or = |v: f32, usual: f32| if v.is_nan() { usual } else { v };
        let (corner, mut at) = match self.at {
            At::Corner(corner, at) => (corner, at.to_vec2()),
            At::Middle(further) => (Align2::LEFT_TOP, further),
            At::Stays => (Align2::LEFT_TOP, Vec2::ZERO),
        };
        let (time, picture, mouse, pressed, moved) = ctx.seen(|i| (i.time, i.predicted_dt, i.pointer.interact_pos(), i.pointer.any_pressed(), i.pointer.delta()));
        if dragged {
            at += moved;
        }
        let m = mouse.unwrap_or_default();
        let ask = Ask {
            layer: raw(layer),
            at: point(at.x, at.y),
            corner: point(corner.x().to_factor(), corner.y().to_factor()),
            middle: matches!(self.at, At::Middle(_)),
            stays: matches!(self.at, At::Stays),
            size: point(or(self.size.x, usual.x), or(self.size.y, usual.y)),
            window: area(screen),
            time,
            picture,
            fade: style.animation_time,
            touched: clicked || dragged,
            pressed: pressed && mouse.is_some(),
            mouse: point(m.x, m.y),
        };
        let place = with(ctx, |w| {
            w.names.insert(self.id.value(), layer);
            unsafe { layers_place(w.raw, &ask) }
        });
        if place.raised {
            // (The tests compare with layers of egui.)
            #[cfg(test)]
            ctx.memory_mut(|m| m.areas_mut().move_to_top(layer));
            ctx.again();
        }

        let mut of = UiBuilder::new().ui_stack_info(UiStackInfo::new(self.kind)).layer_id(layer).max_rect(rect(place.area));
        if place.measures {
            of = of.sizing_pass().invisible();
        }
        let mut ui = Ui::new(ctx.clone(), self.id, of);
        // Nothing of it shows outside of the window, and before its size is known nothing at all: then the mouse finds nothing in it.
        ui.set_clip_rect(if place.measures { Rect::NOTHING } else { screen });
        ui.multiply_opacity(place.shows);
        if place.shows < 1.0 {
            ctx.again();
        }
        let mut resp = c_react::at(&ui, rect(place.area), ground, self.sense);
        #[cfg(test)]
        if GUESSES.get() {
            ui.set_clip_rect(screen);
        }
        let inner = add(&mut ui);
        let size = ui.min_size();
        #[cfg(test)]
        ctx.kept(|k| k.set(self.id.with("seen"), ctx.cumulative_pass_nr()));
        let r = rect(with(ctx, |w| unsafe { layers_drawn(w.raw, self.id.value(), point(size.x, size.y)) }));
        (resp.rect, resp.interact_rect) = (r, r);
        if r != rect(place.area) && !place.measures {
            // For the mouse of the next picture: as large as it is now. (It senses what it did; egui warns if that is said twice.)
            c_react::at(&ui, r, ground, Sense::hover());
        }
        if place.measures {
            // It was probably in the wrong place.
            ctx.again();
        }
        Shown { inner, area: r, resp }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_button::tests::shapes;
    use egui::{pos2, Color32, Event, Modifiers, PointerButton, RawInput, ViewportInfo};
    use rand::{rngs::StdRng, Rng, SeedableRng};

    const SIZE: Vec2 = vec2(500.0, 400.0);

    #[derive(Clone, Copy, Debug)]
    enum Where {
        At(Align2, Pos2),
        Middle(Vec2),
        /// Somewhere at first, then where it was dragged.
        Moves(Pos2),
    }

    #[derive(Clone, Copy, Debug)]
    struct One {
        order: Order,
        place: Where,
        size: Vec2,
        width: Option<f32>,
        clicks: bool,
        shows: bool,
    }

    fn one(rng: &mut StdRng, inside: bool) -> One {
        let at = pos2(rng.gen_range(-60.0..520.0), rng.gen_range(-60.0..420.0));
        let corner = [Align2::LEFT_TOP, Align2::LEFT_BOTTOM, Align2::RIGHT_TOP, Align2::CENTER_BOTTOM][rng.gen_range(0..4)];
        let size = vec2(rng.gen_range(20.0..300.0), rng.gen_range(20.0..200.0));
        let room = Rect::from_min_size(Pos2::ZERO, SIZE - size);
        let by = vec2(corner.x().to_factor() * size.x, corner.y().to_factor() * size.y);
        let at = if inside { room.clamp(at - by) + by } else { at };
        let place = [Where::At(corner, at), Where::Middle(vec2(0.0, rng.gen_range(-40.0..10.0))), Where::Moves(at)][rng.gen_range(0..3)];
        One {
            order: [Order::Middle, Order::Middle, Order::Foreground, Order::Tooltip][rng.gen_range(0..4)],
            place,
            size,
            width: (rng.gen_range(0..2) == 0).then(|| rng.gen_range(30.0..400.0)),
            clicks: matches!(place, Where::Moves(_)) || rng.gen_range(0..3) > 0,
            shows: rng.gen_range(0..4) > 0,
        }
    }

    fn contents(ui: &mut Ui, n: usize, size: Vec2) {
        let (r, _) = ui.allocate_exact_size(size, Sense::hover());
        ui.painter().rect_filled(r, 0.0, [Color32::RED, Color32::GREEN, Color32::BLUE, Color32::GOLD, Color32::WHITE][n]);
    }

    fn egui_one(ctx: &Context, id: Id, n: usize, a: &One) -> (Rect, bool) {
        let mut area = egui::Area::new(id).order(a.order);
        area = match a.place {
            Where::At(corner, at) => area.pivot(corner).fixed_pos(at),
            Where::Middle(further) => area.anchor(Align2::CENTER_CENTER, further),
            Where::Moves(at) if ctx.memory(|m| m.area_rect(id)).is_none() => area.current_pos(at),
            Where::Moves(_) => area,
        };
        if let Some(w) = a.width {
            area = area.default_width(w);
        }
        if !a.clicks {
            area = area.sense(Sense::hover());
        }
        let r = area.show(ctx, |ui| Ui::within(ui, |ui| contents(ui, n, a.size))).response;
        (r.rect, r.hovered())
    }

    fn own_one(ctx: &Context, id: Id, n: usize, a: &One) -> (Rect, bool) {
        let layer = Layer::new(id, a.order, UiKind::GenericArea);
        let layer = match a.place {
            Where::At(corner, at) => layer.corner_at(corner, at),
            Where::Middle(further) => layer.in_the_middle(further),
            Where::Moves(at) if area_of(ctx, id).is_none() => layer.moves().at(at),
            Where::Moves(_) => layer.moves().stays(),
        };
        let layer = if let Some(w) = a.width { layer.width(w) } else { layer };
        let layer = if a.clicks { layer } else { layer.no_clicks() };
        let r = layer.show(ctx, |ui| contents(ui, n, a.size));
        (r.area, r.resp.hovered())
    }

    /// Five layers that come and go, and are clicked and dragged: egui's and these are in the same places and order.
    #[test]
    fn same_as_egui() {
        let (mut moved, mut swaps, mut over) = (0, 0, [0; 6]);
        for seed in 0..150 {
            let rng = &mut StdRng::seed_from_u64(seed);
            let both = [Context::default(), Context::default()];
            // (egui takes one that it moves into the window for where it was asked to be, when it looks for the mouse.)
            let inside = seed % 3 > 0;
            let mut all: Vec<One> = (0..5).map(|_| one(rng, inside)).collect();
            let scale = [1.0, 1.5, 2.0][rng.gen_range(0..3)];
            let (mut at, mut down, mut time) = (Pos2::ZERO, false, 0.0);
            let mut before = vec![];
            let (mut calm, mut showed) = (false, vec![]);
            let mut fresh = false;
            for step in 0..150 {
                let mut events = vec![];
                // (In the picture in which a layer is only measured, egui takes a guess of its place for the mouse; here it has none yet.)
                match if fresh { 13 } else { rng.gen_range(0..14) } {
                    0..=3 => {
                        at = pos2(rng.gen_range(0.0..500.0), rng.gen_range(0.0..400.0));
                        events.push(Event::PointerMoved(at));
                    }
                    4..=6 => {
                        at += vec2(rng.gen_range(-30.0..30.0), rng.gen_range(-30.0..30.0));
                        events.push(Event::PointerMoved(at));
                    }
                    7..=10 if inside => {
                        down = !down;
                        events.push(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: down, modifiers: Modifiers::NONE });
                    }
                    11 => {
                        let n = rng.gen_range(0..5);
                        all[n].shows = !all[n].shows;
                    }
                    12 if !inside => all[rng.gen_range(0..5)].size = vec2(rng.gen_range(20.0..600.0), rng.gen_range(20.0..200.0)),
                    _ => {}
                }
                time += [0.016, 0.03, 0.2][rng.gen_range(0..3)];
                let probe = pos2(rng.gen_range(0.0..500.0), rng.gen_range(0.0..400.0));
                let [a, b] = [0, 1].map(|i| {
                    let input = RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)),
                        viewports: std::iter::once((ViewportId::ROOT, ViewportInfo { native_pixels_per_point: Some(scale), ..Default::default() })).collect(),
                        time: Some(time),
                        events: events.clone(),
                        ..Default::default()
                    };
                    let (mut places, mut top) = (vec![], [None; 2]);
                    let out = both[i].run(input, |ctx| {
                        if i == 1 {
                            install(ctx);
                        }
                        places = all.iter().enumerate().filter(|(_, a)| a.shows).map(|(n, a)| if i == 0 { egui_one(ctx, Id::new(n), n, a) } else { own_one(ctx, Id::new(n), n, a) }).collect();
                        top = [probe, at].map(|p| if i == 0 { ctx.layer_id_at(p) } else { under(ctx, p) });
                    });
                    let order = if i == 0 { both[i].memory(|m| m.layer_ids().collect()) } else { super::all(&both[i]) };
                    (places, top, order, shapes(&both[i], out.shapes, scale).0)
                });
                let what = format!("seed {seed}, step {step}, scale {scale}, {events:?}, {all:?}");
                let same = a.0.len() == b.0.len() && a.0.iter().zip(&b.0).all(|(a, b)| a.0 == b.0 && (a.1 == b.1 || !inside || !calm));
                assert!(same && a.1 == b.1, "{:?} {:?} {what}", (&a.0, a.1), (&b.0, b.1));
                // (While one is dragged, egui looks for the mouse where it was.)
                let places: Vec<_> = all.iter().filter(|a| a.shows).map(|a| a.size).zip(a.0.iter().map(|r| r.0)).collect();
                calm = places == showed;
                fresh = places.len() != showed.len();
                showed = places;
                assert_eq!(a.2, b.2, "{what}");
                // egui still draws them, in its own order.
                assert_eq!(both[1].memory(|m| m.layer_ids().collect::<Vec<_>>()), b.2, "{what}");
                assert_eq!(a.3, b.3, "{what}");
                moved += a.0.iter().filter(|r| r.1).count() * down as usize;
                swaps += (before != a.2) as usize;
                before = a.2;
                over[a.1[0].map_or(5, |l| (0..5).position(|n| Id::new(n) == l.id).unwrap_or(5))] += 1;
            }
        }
        println!("{moved} held, {swaps} changes of the order, over {over:?}");
        assert!(moved > 500 && swaps > 500 && over.iter().all(|&n| n > 300), "{moved} {swaps} {over:?}");
    }
}
