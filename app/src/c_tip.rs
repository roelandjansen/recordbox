//! Tips, the short texts that show while the mouse rests on something: when and where, and their text, from the C library
//! (c/ui/tip.h). egui still has the layer and the frame of a tip.

use crate::style::Styled as _;
use crate::wake::Again as _;
use crate::input::Seen as _;
use crate::keep::Keep as _;
use crate::c_controls::{self, Area, Point};
use crate::c_text::{Line, Texts};
use crate::gui::{pos2, vec2, Align2, Id, LayerId, Order, Sense, UiKind, Vec2, ViewportId};
use crate::context::Context;
use crate::response::Response;
use crate::ui::Ui;
use std::collections::HashMap;

const MAX: usize = 64;

#[repr(C)]
#[derive(Clone, Copy)]
struct Tip {
    window: u64,
    layer: u64,
    id: u64,
    count: u32,
    area: Area,
    before: bool,
}

#[repr(C)]
#[derive(Clone)]
struct RawTips {
    shown: [Tip; MAX],
    count: u32,
    ever: bool,
    last: f64,
}

#[repr(C)]
struct Mouse {
    time: f64,
    since_click: f32,
    since_move: f32,
    since_scroll: f32,
    still: bool,
    dragging: bool,
    hovered: bool,
    inside: bool,
    delay: f32,
    again: f32,
}

#[repr(C)]
struct Place {
    at: Point,
    right: bool,
    bottom: bool,
    number: u32,
}

extern "C" {
    fn tips_begin(t: *mut RawTips, window: u64);
    fn tips_wanted(t: *const RawTips, window: u64, layer: u64, id: u64, mouse: *const Mouse, wait: *mut f32) -> bool;
    fn tips_menu(t: *mut RawTips, window: u64, layer: u64);
    fn tips_place(t: *mut RawTips, window: u64, layer: u64, id: u64, time: f64, control: Area, size: Point, screen: Area, finger: bool) -> Place;
    fn tips_drawn(t: *mut RawTips, window: u64, id: u64, area: Area);
}

#[derive(Clone)]
struct State {
    raw: RawTips,
    /// The number of the last picture of each window.
    pictures: HashMap<ViewportId, u64>,
}

impl Default for State {
    fn default() -> State {
        let none = Tip { window: 0, layer: 0, id: 0, count: 0, area: Area { x0: 0.0, y0: 0.0, x1: 0.0, y1: 0.0 }, before: false };
        State { raw: RawTips { shown: [none; MAX], count: 0, ever: false, last: 0.0 }, pictures: HashMap::new() }
    }
}

// SAFETY, for all calls of C here: the tips and the mouse live until they return.

/// The tips, with the picture of this window begun, and the window.
fn with<R>(ctx: &Context, f: impl FnOnce(&mut RawTips, u64) -> R) -> R {
    let (window, picture) = (ctx.viewport_id(), ctx.cumulative_pass_nr());
    ctx.kept(|d| {
        let s: &mut State = d.get_or(Id::new("c_tip"), Default::default);
        let last = s.pictures.insert(window, picture).unwrap_or(0);
        // (Twice if there was one without any control that has a tip.)
        for _ in 0..(picture - last.min(picture)).min(2) {
            unsafe { tips_begin(&mut s.raw, window.0.value()) };
        }
        f(&mut s.raw, window.0.value())
    })
}

fn number(layer: LayerId) -> u64 {
    Id::new(layer).value()
}

/// A menu or list of something in this layer is open.
pub fn menu(ctx: &Context, layer: LayerId) {
    with(ctx, |t, window| unsafe { tips_menu(t, window, number(layer)) });
}

fn wanted(r: &Response) -> bool {
    let ctx = &r.ctx;
    let set = ctx.own_style();
    let hovered = if r.enabled() { r.hovered() && ctx.seen(|i| i.pointer.latest_pos().is_some()) } else { crate::c_layers::mouse_on(ctx, r.layer_id, r.rect) };
    let dragging = crate::c_react::dragging(ctx);
    let mouse = ctx.seen(|i| Mouse {
        time: i.time,
        since_click: i.pointer.time_since_last_click(),
        since_move: i.pointer.time_since_last_movement(),
        since_scroll: i.time_since_last_scroll(),
        still: !set.show_tooltips_only_when_still || (i.pointer.is_still() && i.smooth_scroll_delta == Vec2::ZERO),
        dragging,
        hovered,
        inside: i.pointer.latest_pos().is_some_and(|p| r.rect.contains(p)),
        delay: set.tooltip_delay,
        again: set.tooltip_grace_time,
    });
    let mut wait = -1.0;
    let shows = with(ctx, |t, window| unsafe { tips_wanted(t, window, number(r.layer_id), r.id.value(), &mouse, &mut wait) });
    if wait > 0.0 {
        ctx.again_after_secs(wait);
    } else if wait == 0.0 {
        ctx.again();
    }
    shows
}

fn draw(r: &Response, text: String) {
    let ctx = &r.ctx;
    let (time, screen) = ctx.seen(|i| (i.time, i.screen));
    // Which tip of this control it is says how large it was, so that is asked first.
    let place = |size: Vec2| with(ctx, |t, window| unsafe { tips_place(t, window, number(r.layer_id), r.id.value(), time, c_controls::area(r.rect), Point { x: size.x, y: size.y }, c_controls::area(screen), false) });
    let id = r.id.with(place(Vec2::ZERO).number as usize);
    let size = crate::c_layers::area_of(ctx, id).map_or(vec2(64.0, 32.0), |r| r.size());
    let p = place(size);
    let corner = match (p.right, p.bottom) {
        (false, false) => Align2::LEFT_TOP,
        (false, true) => Align2::LEFT_BOTTOM,
        (true, _) => Align2::RIGHT_TOP,
    };
    let width = ctx.own_style().spacing.tooltip_width;
    let layer = crate::c_layers::Layer::new(id, Order::Tooltip, UiKind::Popup).corner_at(corner, pos2(p.at.x, p.at.y)).width(width).no_clicks();
    let area = layer.show(ctx, |ui| crate::c_dialog::sheet(ui, &ctx.own_style(), |ui| words(ui, text, width))).area;
    with(ctx, |t, window| unsafe { tips_drawn(t, window, r.id.value(), c_controls::area(area)) });
}

fn words(ui: &mut Ui, text: String, width: f32) {
    ui.set_max_width(width);
    let line = Line::new(ui.ctx(), text.as_str(), ui.style().fonts.body.clone(), ui.visuals().text_color(), 0.0, ui.available_width());
    let (r, _) = ui.allocate_exact_size(line.size(), Sense::hover());
    ui.painter().put(r.min, &line);
}

pub trait Tips {
    /// Shows this text while the mouse rests on it. More than one are placed around each other.
    fn tip(self, text: impl Into<String>) -> Self;
    /// The same, only while it is not enabled; `tip` is only for while it is.
    fn tip_disabled(self, text: impl Into<String>) -> Self;
}

impl Tips for Response {
    fn tip(self, text: impl Into<String>) -> Response {
        if self.enabled() && wanted(&self) {
            draw(&self, text.into());
        }
        self
    }

    fn tip_disabled(self, text: impl Into<String>) -> Response {
        if !self.enabled() && wanted(&self) {
            draw(&self, text.into());
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Pos2, Rect};
    use crate::gui::{Event, Modifiers, PointerButton};
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    const SIZE: Vec2 = vec2(420.0, 260.0);
    const TEXTS: [&str; 5] = ["Displays the PAD mode.", "é", "Switch MERGE FX on or off. Shift-click to cancel.\nTwo lines.", "Keyboard shortcuts, columns and this computer's devices and folders are kept. They stay as they are, also when the other settings are set back to what they were at first.", "On/Off"];

    /// The tips and the controls: which, and where.
    type Seen = Vec<(String, Rect)>;

    struct Thing {
        area: Rect,
        enabled: bool,
        tips: Vec<(usize, bool)>,
        clicks: bool,
        opens: bool,
    }

    fn thing(rng: &mut StdRng) -> Thing {
        let at = pos2(rng.gen_range(0.0..SIZE.x - 20.0), rng.gen_range(0.0..SIZE.y - 10.0));
        Thing {
            area: Rect::from_min_size(at, vec2(rng.gen_range(20.0..160.0), rng.gen_range(10.0..90.0))),
            enabled: rng.gen_range(0..4) != 0,
            tips: (0..rng.gen_range(1..3)).map(|_| (rng.gen_range(0..TEXTS.len()), rng.gen_range(0..5) != 0)).collect(),
            clicks: rng.gen(),
            opens: rng.gen_range(0..4) == 0,
        }
    }

    fn put(ui: &mut Ui, n: usize, t: &Thing, old: bool, seen: &mut Seen) {
        let resp = ui.scope(|ui| {
            if !t.enabled {
                ui.disable();
            }
            ui.interact(t.area, Id::new(("thing", n)), if t.clicks { Sense::click_and_drag() } else { Sense::hover() })
        });
        let mut resp = resp.inner;
        for (text, enabled) in &t.tips {
            let text = TEXTS[*text];
            resp = match (old, enabled) {
                (true, true) => resp.egui.on_hover_text(text).into(),
                (true, false) => resp.egui.on_disabled_hover_text(text).into(),
                (false, true) => resp.tip(text),
                (false, false) => resp.tip_disabled(text),
            };
        }
        if t.opens {
            let list = Id::new(("list", n));
            if resp.clicked() {
                crate::c_list::toggle(ui.ctx(), list);
            }
            crate::c_list::show(ui, list, &resp, egui::AboveOrBelow::Below, crate::c_list::Closes::Elsewhere, |ui| {
                let item = ui.add(crate::ui::Old(egui::Label::new("in the list")));
                seen.push(("in the list".into(), item.rect));
                if old {
                    item.egui.on_hover_text("tip of the item");
                } else {
                    item.tip("tip of the item");
                }
            });
        }
    }

    fn picture(ctx: &Context, all: &[Thing], old: bool, some: usize) -> Seen {
        let mut seen = Seen::new();
        crate::ui::panel(ctx, |ui| {
            for (n, t) in all[..some].iter().enumerate() {
                put(ui, n, t, old, &mut seen);
            }
            ui.egui(|ui| egui::ScrollArea::vertical().max_height(40.0).show(ui, |ui| ui.allocate_space(vec2(30.0, 200.0))));
        });
        let over = |ui: &mut Ui| {
            let r = ui.allocate_space(vec2(100.0, 60.0)).1;
            put(ui, 10, &Thing { area: r, enabled: true, tips: vec![(0, true)], clicks: true, opens: false }, old, &mut seen);
        };
        if old {
            egui::Area::new(Id::new("over")).fixed_pos(pos2(150.0, 100.0)).show(ctx, |ui| Ui::within(ui, over));
        } else {
            crate::c_layers::Layer::new(Id::new("over"), Order::Middle, UiKind::GenericArea).at(pos2(150.0, 100.0)).show(ctx, over);
        }
        // The tips: every area that was drawn for one.
        for n in 0..11 {
            for k in 0..2usize {
                let id = Id::new(("thing", n)).with(k);
                if if old { ctx.memory(|m| m.areas().is_visible(&LayerId::new(Order::Tooltip, id))) } else { crate::c_layers::shows(ctx, id) } {
                    seen.push((format!("tip {n} {k}"), crate::c_layers::area_of(ctx, id).unwrap()));
                }
            }
        }
        seen
    }

    /// egui's tips and these with the same mouse: the same ones show, in the same places, and egui is asked to look again as soon.
    #[test]
    fn same_as_egui() {
        let (mut shown, mut two) = (0, 0);
        for seed in 0..120 {
            let rng = &mut StdRng::seed_from_u64(seed);
            let all: Vec<Thing> = (0..8).map(|_| thing(rng)).collect();
            let both = [Context::default(), Context::default()];
            for ctx in &both {
                crate::theme::apply(ctx);
            }
            let (mut at, mut time, mut down, mut some) = (pos2(0.0, 0.0), 0.0, false, 8);
            let mut before = 0;
            let mut fresh = false;
            for step in 0..200 {
                let mut events = Vec::new();
                // (In the picture in which a layer is only measured, egui takes a guess of its place for the mouse; here it has none yet.)
                match if fresh || step < 2 { 39 } else { rng.gen_range(0..40) } {
                    0 => events.push(Event::PointerGone),
                    1 => events.push(Event::MouseWheel { unit: crate::gui::MouseWheelUnit::Point, delta: vec2(0.0, rng.gen_range(-60.0..60.0)), modifiers: Modifiers::NONE }),
                    2 => some = rng.gen_range(0..9),
                    3..=8 => {
                        let to = all[rng.gen_range(0..8)].area;
                        at = pos2(rng.gen_range(to.min.x..to.max.x), rng.gen_range(to.min.y..to.max.y));
                        events.push(Event::PointerMoved(at));
                    }
                    9 | 10 => {
                        at += vec2(rng.gen_range(-5.0..5.0), rng.gen_range(-5.0..5.0));
                        events.push(Event::PointerMoved(at));
                    }
                    11..=13 => {
                        down = !down;
                        events.push(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: down, modifiers: Modifiers::NONE });
                    }
                    _ => {}
                }
                time += [0.016, 0.05, 0.1, 0.6][rng.gen_range(0..4)];
                let [a, b] = [0, 1].map(|i| {
                    let input = crate::gui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)), time: Some(time), events: events.clone(), ..Default::default() };
                    let mut seen = Seen::new();
                    let out = both[i].run(input, |ctx| {
                        crate::old_controls::POPUP.set(i == 0);
                        seen = picture(ctx, &all, i == 0, some);
                        crate::old_controls::POPUP.set(false);
                    });
                    (seen, out.viewport_output[&egui::ViewportId::ROOT].repaint_delay)
                });
                let near = |a: &(String, Rect), b: &(String, Rect)| a.0 == b.0 && (a.1.min - b.1.min).length() < 0.01 && (a.1.max - b.1.max).length() < 0.01;
                let same = a.0.len() == b.0.len() && a.0.iter().zip(&b.0).all(|(a, b)| near(a, b)) && a.1 == b.1;
                assert!(same, "seed {seed}, step {step}, {events:?}: {a:?} {b:?}");
                let tips = a.0.iter().filter(|s| s.0.starts_with("tip")).count();
                let layers = tips + a.0.iter().filter(|s| s.0 == "in the list").count();
                fresh = layers != before;
                before = layers;
                shown += (tips > 0) as usize;
                two += (tips > 1) as usize;
            }
        }
        assert!(shown > 2000 && two > 200, "{shown} {two}");
    }
}
