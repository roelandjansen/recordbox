//! The windows of the dialogs, from the C library (c/ui/dialog.h): their sheet, title and cross, where they are and how
//! large. egui still has the layer of each, moves it while it is dragged, and places what is in it.

use crate::wake::Again as _;
use crate::output::Output as _;
use crate::input::Seen as _;
use crate::c_layers::Layer;
use crate::keep::Keep as _;
use crate::c_controls::{area, with_mesh, Area, Paint, Point};
use crate::c_panel::{rect, show_in, Pictures, RawPanel};
use egui::{self, pos2, vec2, Align2, Color32, Context, CursorIcon, Id, Order, Pos2, Rect, Sense, Shape, UiBuilder, UiKind, Vec2};
use crate::ui::Ui;

#[repr(C)]
struct RawDialog {
    title: *const u8,
    title_length: usize,
    ground: Color32,
    margin: f32,
    closes: bool,
    sizes: bool,
}

extern "C" {
    fn dialog_inside(d: *const RawDialog, at: Point) -> Point;
    fn dialog_around(d: *const RawDialog, at: Point, size: Point) -> Area;
    fn dialog_room(d: *const RawDialog, screen: Area) -> Point;
    fn dialog_least(p: *mut RawPanel, d: *const RawDialog) -> f32;
    fn dialog_middle(screen: Area, size: Point) -> Point;
    fn dialog_grip(r: Area, n: u32, sides: *mut u32) -> Area;
    fn dialog_pulled(r: Area, sides: u32, mouse: Point, least: Point, screen: Area) -> Area;
    fn dialog_back_show(p: *const Paint, r: Area, d: *const RawDialog, light: bool);
    fn dialog_show(p: *mut RawPanel, r: Area, d: *const RawDialog, sides: u32, lit: f32) -> bool;
    fn sheet_show(p: *const Paint, r: Area, kind: u32, radius: f32, ground: Color32, light: bool);
}

// SAFETY, for all calls of C here: what they are given lives until they return.

const GRIPS: u32 = 8;
/// What shows of its contents outside of their place, such as the edge of a field.
const OVER: f32 = 3.0;

fn point(x: f32, y: f32) -> Point {
    Point { x, y }
}

fn pos(p: Point) -> Pos2 {
    pos2(p.x, p.y)
}

/// Where a dialog opens.
#[derive(Clone, Copy)]
enum Place {
    /// In the middle, and then where it is moved to.
    Middle,
    At(Pos2),
    /// It stays in the middle, or so much above it.
    Centered(f32),
}

/// A window with a title in the main one. It stays open as long as it is shown.
pub struct Dialog<'a> {
    id: Id,
    title: Option<String>,
    open: Option<&'a mut bool>,
    size: Vec2,
    least: Vec2,
    place: Place,
    order: Order,
    sizes: bool,
    ground: Color32,
    margin: f32,
}

/// What is known of it between two pictures.
#[derive(Clone, Copy)]
struct State {
    /// How large its contents can be: as was asked for, or as they were when that was more.
    room: Vec2,
    contents: Vec2,
    /// How large it was.
    size: Vec2,
    /// Its place was set when its size was known, so when that did not change any more.
    placed: bool,
}

impl<'a> Dialog<'a> {
    /// Two that can be open at once need another `id` if their titles are the same.
    pub fn new(title: impl Into<String>) -> Dialog<'a> {
        let title = title.into();
        Dialog {
            id: Id::new(&title),
            title: Some(title),
            open: None,
            size: vec2(340.0, 420.0),
            least: vec2(96.0, 32.0),
            place: Place::Middle,
            order: Order::Middle,
            sizes: false,
            ground: crate::theme::BG2.c(),
            margin: crate::theme::DIALOG_MARGIN,
        }
    }

    pub fn id(mut self, id: Id) -> Self {
        self.id = id;
        self
    }

    /// Without the bar at the top.
    pub fn no_title(mut self) -> Self {
        self.title = None;
        self
    }

    /// It has a cross that sets this to false.
    pub fn open(mut self, open: &'a mut bool) -> Self {
        self.open = Some(open);
        self
    }

    /// How much room its contents have at first. It is as large as they are.
    pub fn size(mut self, size: impl Into<Vec2>) -> Self {
        self.size = size.into();
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.size.x = width;
        self
    }

    /// Its edges can be pulled, until its contents are this small.
    pub fn sizes(mut self, least: impl Into<Vec2>) -> Self {
        (self.sizes, self.least) = (true, least.into());
        self
    }

    pub fn at(mut self, at: Pos2) -> Self {
        self.place = Place::At(at);
        self
    }

    /// It stays in the middle of the window, or so much above it.
    pub fn centered(mut self, above: f32) -> Self {
        self.place = Place::Centered(above);
        self
    }

    /// Over the other dialogs.
    pub fn on_top(mut self) -> Self {
        self.order = Order::Foreground;
        self
    }

    /// Over the lists too.
    pub fn over_all(mut self) -> Self {
        self.order = Order::Tooltip;
        self
    }

    /// Its contents fill it, on this ground.
    pub fn flat(mut self, ground: Color32) -> Self {
        (self.ground, self.margin) = (ground, 0.0);
        self
    }

    pub fn show<R>(self, ctx: &Context, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
        if self.open.as_deref() == Some(&false) {
            return None;
        }
        let sizes = self.sizes && !matches!(self.place, Place::Centered(_));
        let title = self.title.as_deref();
        let raw = RawDialog { title: title.map_or(std::ptr::null(), |t| t.as_ptr()), title_length: title.map_or(0, str::len), ground: self.ground, margin: self.margin, closes: self.open.is_some(), sizes };
        let (id, kept) = (self.id, self.id.with("dialog"));
        let screen = area(ctx.screen());
        let last = crate::c_layers::area_of(ctx, id);
        let mut state = ctx.kept(|d| d.get::<State>(kept)).unwrap_or(State { room: self.size, contents: Vec2::ZERO, size: Vec2::ZERO, placed: false });
        let around = |at: Pos2, size: Vec2| rect(unsafe { dialog_around(&raw, point(at.x, at.y), point(size.x, size.y)) });

        // Which edges the mouse is on, and pulls.
        let grip = |r: Rect, n: u32| {
            let mut sides = 0;
            let a = unsafe { dialog_grip(area(r), n, &mut sides) };
            (rect(a), sides)
        };
        let grip_id = |n: u32| id.with(("grip", n));
        let (mut over, mut pulls) = (0, false);
        for n in 0..if sizes { GRIPS } else { 0 } {
            let r = crate::c_react::used(ctx, grip_id(n), Sense::drag());
            if r.dragged || (r.hovered && !pulls) {
                (over, pulls) = (grip(Rect::ZERO, n).1, r.dragged);
            }
        }

        let mut layer = Layer::new(id, self.order, UiKind::Window).moves().stays();
        match (self.place, last) {
            (Place::Centered(above), _) => layer = layer.in_the_middle(vec2(0.0, -above)),
            (_, Some(last)) if state.placed => {
                if let (true, Some(mouse)) = (pulls, ctx.seen(|i| i.pointer.interact_pos())) {
                    let least = around(Pos2::ZERO, self.least).size();
                    let to = rect(unsafe { dialog_pulled(area(last), over, point(mouse.x, mouse.y), point(least.x, least.y), screen) });
                    state.room = to.size() - around(Pos2::ZERO, Vec2::ZERO).size();
                    layer = layer.at(to.min);
                }
            }
            (Place::At(at), _) => layer = layer.at(at),
            (_, last) => {
                let size = last.map_or(self.size, |r| r.size());
                layer = layer.at(pos(unsafe { dialog_middle(screen, point(size.x, size.y)) }));
            }
        }
        let size = last.map_or(Vec2::ZERO, |r| r.size());
        state.placed |= last.is_some() && size == state.size;
        state.size = size;
        if !state.placed {
            ctx.again();
        }
        let lit = crate::ui_feel::near_amt(id.with("grips"), over != 0);

        let mut closed = false;
        let done = layer.show(ctx, |ui| {
            let at = ui.max_rect().min;
            if sizes {
                let r = Rect::from_min_size(at, last.map_or(Vec2::ZERO, |r| if pulls { around(at, state.room).size() } else { r.size() }));
                (0..GRIPS).for_each(|n| {
                    crate::c_react::at(ui, grip(r, n).0, grip_id(n), Sense::drag() - Sense::FOCUSABLE);
                });
                if let Some(cursor) = cursor(over) {
                    ctx.cursor(cursor);
                }
            }
            let ground = ui.painter().add(Shape::Noop);
            let nowhere = Rect::from_min_size(at, Vec2::ZERO);
            let bar = show_in(ui, id.with("bar"), nowhere, &Pictures::default(), |p, _| unsafe { dialog_least(p, &raw) }).0;
            let most = unsafe { dialog_room(&raw, screen) };
            if !pulls {
                state.room = state.room.max(state.contents);
            }
            state.room = state.room.max(self.least).max(vec2(bar, 0.0)).min(vec2(most.x, most.y));

            let inside = pos(unsafe { dialog_inside(&raw, point(at.x, at.y)) });
            let mut contents = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(inside, state.room)));
            contents.set_clip_rect(Rect::from_min_size(inside, state.room.max(state.contents)).expand(OVER).intersect(ui.clip_rect()));
            let done = add(&mut contents);
            state.contents = contents.min_size();

            let r = around(at, state.contents.max(vec2(bar.min(state.room.x), 0.0)));
            let light = crate::theme::is_light();
            ui.painter().set(ground, Shape::mesh(with_mesh(ctx.pixels_per_point(), |p| unsafe { dialog_back_show(&p, area(r), &raw, light) }).0));
            ui.advance_cursor_after_rect(r);
            closed = show_in(ui, id.with("bar"), r, &Pictures::default(), |p, r| unsafe { dialog_show(p, r, &raw, over, lit) }).0;
            done
        });
        ctx.kept(|d| d.set(kept, state));
        if let (true, Some(open)) = (closed, self.open) {
            *open = false;
        }
        Some(done.inner)
    }
}

/// For the edges that the mouse is on.
fn cursor(sides: u32) -> Option<CursorIcon> {
    Some(match sides {
        0 => return None,
        1 | 2 => CursorIcon::ResizeHorizontal,
        4 | 8 => CursorIcon::ResizeVertical,
        5 | 10 => CursorIcon::ResizeNwSe,
        _ => CursorIcon::ResizeNeSw,
    })
}

/// The middle of the cross of a window with this inside, for a scripted click.
pub fn cross(inside: Rect, margin: f32) -> Pos2 {
    let half = (18.0 + 2.0 * margin) / 2.0;
    pos2(inside.max.x + margin - half, inside.min.y - margin - 1.0 - half)
}

/// The sheet of a list or a tip, as large as what is on it, in the colours of `style`.
pub(crate) fn sheet<R>(ui: &mut Ui, style: &egui::Style, add: impl FnOnce(&mut Ui) -> R) -> R {
    let v = &style.visuals;
    let (fill, light, radius) = (v.window_fill, !v.dark_mode, v.menu_corner_radius.nw as f32);
    let margin = sheet_margin(ui);
    let ground = ui.painter().add(Shape::Noop);
    let room = ui.available_rect_before_wrap();
    let inside = Rect::from_min_max(room.min + Vec2::splat(margin), room.max - Vec2::splat(margin));
    let mut contents = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(inside.min, inside.max.max(inside.min))));
    let done = add(&mut contents);
    let r = contents.min_rect().expand(margin);
    let mesh = with_mesh(ui.ctx().pixels_per_point(), |p| unsafe { sheet_show(&p, area(r), 0, radius, fill, light) }).0;
    ui.painter().set(ground, Shape::mesh(mesh));
    ui.advance_cursor_after_rect(r);
    done
}

/// Around what is on it, with its edge.
pub(crate) fn sheet_margin(ui: &Ui) -> f32 {
    ui.spacing().menu_margin.top as f32 + 1.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_button::tests::{missing, shapes_in};
    use egui::{Event, Frame, PointerButton, RawInput, RichText, Stroke, ViewportId, ViewportInfo};
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    const SIZE: Vec2 = vec2(700.0, 500.0);

    #[derive(Debug, Clone)]
    struct Case {
        title: Option<&'static str>,
        closes: bool,
        margin: f32,
        contents: Vec2,
        above: f32,
    }

    fn contents(ui: &mut Ui, size: Vec2) -> Rect {
        let (r, _) = ui.allocate_exact_size(size, Sense::hover());
        ui.painter().rect_filled(r, 0.0, Color32::GREEN);
        r
    }

    /// As it was: egui's window.
    fn old(ctx: &Context, c: &Case, open: &mut bool) -> Option<Rect> {
        ctx.all_styles_mut(|s| s.visuals.window_highlight_topmost = false);
        let frame = Frame::window(&ctx.style()).fill(crate::theme::BG2.c()).stroke(Stroke::new(1.0_f32, crate::theme::WIN_EDGE)).inner_margin(c.margin).corner_radius(crate::theme::DIALOG_RADIUS);
        let title = RichText::new(c.title.unwrap_or("none")).font(crate::ui_kit::inter_bold(13.0)).color(Color32::from_rgb(0xB3, 0xB3, 0xB4));
        let w = egui::Window::new(title).collapsible(false).resizable(false).title_bar(c.title.is_some()).frame(frame).anchor(Align2::CENTER_CENTER, vec2(0.0, -c.above));
        let w = if c.closes { w.open(open) } else { w };
        w.show(ctx, |ui| Ui::within(ui, |ui| contents(ui, c.contents)))?.inner
    }

    fn new(ctx: &Context, c: &Case, open: &mut bool) -> Option<Rect> {
        let d = Dialog::new(c.title.unwrap_or("none")).centered(c.above);
        let mut d = if c.title.is_some() { d } else { d.no_title() };
        d.margin = c.margin;
        let d = if c.closes { d.open(open) } else { d };
        d.show(ctx, |ui| contents(ui, c.contents))
    }

    #[test]
    fn window_as_before() {
        let mut closed = 0;
        for seed in 0..60 {
            let rng = &mut StdRng::seed_from_u64(seed);
            let title = [Some("Property"), Some("Delete Hot Cue Bank List"), Some(" "), None][rng.gen_range(0..4)];
            let c = Case {
                title,
                closes: title.is_some() && rng.gen(),
                margin: [0.0, 16.0][rng.gen_range(0..2)],
                contents: vec2(rng.gen_range(20..600) as f32, rng.gen_range(20..380) as f32),
                above: [0.0, 40.0][rng.gen_range(0..2)],
            };
            let scale = [1.0, 1.25, 1.5, 2.0][rng.gen_range(0..4)];
            let both = [Context::default(), Context::default()];
            both.iter().for_each(crate::theme::apply);
            let mut cross = None;
            for n in 0..12 {
                let click = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() };
                let events = match (n, cross) {
                    (8, Some(at)) => vec![Event::PointerMoved(at)],
                    (9, Some(at)) => vec![click(at, true)],
                    (10, Some(at)) => vec![click(at, false)],
                    _ => vec![],
                };
                let [a, b] = [0, 1].map(|i| {
                    let input = RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)),
                        viewports: std::iter::once((ViewportId::ROOT, ViewportInfo { native_pixels_per_point: Some(scale), ..Default::default() })).collect(),
                        time: Some(n as f64 * 0.1),
                        events: events.clone(),
                        ..Default::default()
                    };
                    let (mut open, mut r) = (true, None);
                    let out = both[i].run(input, |ctx| r = if i == 0 { old(ctx, &c, &mut open) } else { new(ctx, &c, &mut open) });
                    let (flat, letters) = shapes_in(&both[i], out.shapes, scale, false);
                    (open, r, flat, letters)
                });
                let what = format!("seed {seed}, picture {n}, scale {scale}, {c:?}");
                assert_eq!((a.0, a.1), (b.0, b.1), "{what}");
                // (Under the mouse the cross lights up in its own way.)
                if n < 8 {
                    assert!(a.2.len() == b.2.len() && missing(&a.2, &b.2).is_empty(), "{} {} {:?} {what}", a.2.len(), b.2.len(), missing(&a.2, &b.2));
                    assert_eq!(a.3, b.3, "{what}");
                }
                closed += !a.0 as u32;
                if let (true, Some(r)) = (c.closes, a.1) {
                    let top = r.min.y - c.margin - 1.0;
                    let bar = 18.0 + 2.0 * c.margin;
                    cross = Some(pos2(both[0].memory(|m| m.area_rect(Id::new(c.title.unwrap()))).unwrap().max.x - 1.0 - bar / 2.0, top - bar / 2.0));
                }
            }
        }
        assert!(closed > 5, "{closed}");
    }

    /// Its first size is a guess, and its place must not be.
    #[test]
    fn opens_in_the_middle() {
        for size in [vec2(200.0, 90.0), vec2(520.0, 380.0)] {
            let ctx = Context::default();
            crate::theme::apply(&ctx);
            for _ in 0..6 {
                let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)), ..Default::default() };
                let _ = ctx.run(input, |ctx| {
                    Dialog::new("middle").size(vec2(340.0, 200.0)).sizes(vec2(50.0, 50.0)).show(ctx, |ui| contents(ui, size));
                });
            }
            let r = crate::c_layers::area_of(&ctx, Id::new("middle")).unwrap();
            assert!((r.center() - (SIZE / 2.0).to_pos2()).length() < 1.5, "{r:?}");
        }
    }
}
