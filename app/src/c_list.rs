//! Lists to choose from: which one is open, when it closes, and the look of its field and items, from the C library
//! (c/ui/list.h). egui still has the layer and the frame of the open list, and scrolls it.

use crate::input::Seen as _;
use crate::keep::Keep as _;
use crate::c_controls::{self, Area, Face, Faces, Point};
use crate::c_react;
use crate::c_text::{Item, Line, Texts};
use crate::c_area::ScrollArea;
use crate::style::WidgetVisuals;
use crate::gui::{vec2, AboveOrBelow, Align, Align2, Color32, FontId, Id, Key, Layout, Order, Sense, TextWrapMode, Vec2};
use crate::context::Context;
use crate::response::Response;
use crate::ui::Ui;
use std::cell::Cell;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct List {
    open: [u64; 4],
    count: u32,
    keep: bool,
}

#[repr(C)]
struct Part {
    area: Area,
    under_mouse: bool,
}

#[repr(C)]
struct Input {
    clicked: bool,
    has_at: bool,
    at: Point,
    escape: bool,
    stays: bool,
    field: Part,
    list: Part,
}

extern "C" {
    fn list_open(l: *mut List, around: u64, id: u64);
    fn list_toggle(l: *mut List, around: u64, id: u64);
    fn list_close(l: *mut List, id: u64);
    fn list_close_all(l: *mut List);
    fn list_is_open(l: *const List, id: u64) -> bool;
    fn list_fits_below(top: f32, field_height: f32, height: f32, screen: Area) -> bool;
    fn list_end(l: *mut List, id: u64, input: *const Input);
}

// SAFETY, for all calls of C here: the list and the input live until they return.

fn state<R>(ctx: &Context, f: impl FnOnce(&mut List) -> R) -> R {
    ctx.kept(|d| f(d.get_or(Id::new("c_list"), Default::default)))
}

/// The list that is being drawn, which a field is in.
fn around() -> u64 {
    DRAWING.get().map_or(0, |id| id.value())
}

pub fn open(ctx: &Context, id: Id) {
    state(ctx, |l| unsafe { list_open(l, around(), id.value()) })
}

pub fn toggle(ctx: &Context, id: Id) {
    state(ctx, |l| unsafe { list_toggle(l, around(), id.value()) })
}

/// Closes the list that is being drawn; outside one, all.
pub fn close(ctx: &Context) {
    state(ctx, |l| match around() {
        0 => unsafe { list_close_all(l) },
        id => unsafe { list_close(l, id) },
    })
}

/// Is this in one of these lists?
pub fn in_list(ui: &Ui) -> bool {
    DRAWING.get() == Some(ui.layer_id().id)
}

pub fn is_open(ctx: &Context, id: Id) -> bool {
    state(ctx, |l| unsafe { list_is_open(l, id.value()) })
}

/// Whether one is open, which Escape then closes.
pub fn any_open(ctx: &Context) -> bool {
    state(ctx, |l| l.count > 0)
}

/// What closes a list, besides Escape and `close`.
#[derive(Clone, Copy, PartialEq)]
pub enum Closes {
    /// Any click, so also what was chosen.
    Click,
    /// A click elsewhere only.
    Elsewhere,
}

thread_local! {
    /// The list that is being drawn.
    static DRAWING: Cell<Option<Id>> = const { Cell::new(None) };
}

/// Shows the list `id` next to `field` while it is open; at least as wide as that.
pub fn show(ui: &Ui, id: Id, field: &Response, side: AboveOrBelow, closes: Closes, add: impl FnOnce(&mut Ui)) {
    let ctx = ui.ctx();
    if !is_open(ctx, id) {
        return;
    }
    crate::c_tip::menu(ctx, ui.layer_id());
    let around = DRAWING.replace(Some(id));
    let (layer, rect) = popup(ui, id, field, side, add);
    DRAWING.set(around);
    let part = |r: Option<&Response>, area| Part { area: c_controls::area(area), under_mouse: r.is_some_and(|r| r.contains_pointer() || r.hovered()) };
    let (clicked, at, escape) = ctx.seen(|i| (i.pointer.any_click(), i.pointer.interact_pos(), i.key_pressed(Key::Escape)));
    let p = at.unwrap_or_default();
    let input = Input {
        clicked,
        has_at: at.is_some(),
        at: Point { x: p.x, y: p.y },
        escape,
        stays: closes == Closes::Elsewhere,
        field: part(Some(field), field.interact_rect),
        list: part(layer.as_ref(), rect),
    };
    state(ctx, |l| unsafe { list_end(l, id.value(), &input) });
}

/// Its sheet, at least as wide as the field.
fn popup(ui: &Ui, id: Id, field: &Response, side: AboveOrBelow, add: impl FnOnce(&mut Ui)) -> (Option<Response>, crate::gui::Rect) {
    #[cfg(test)]
    if crate::old_controls::POPUP.get() {
        ui.ctx().memory_mut(|m| m.open_popup(id.into()));
        egui::popup::popup_above_or_below_widget(ui.of_egui(), id.into(), field, side.into(), egui::PopupCloseBehavior::IgnoreClicks, |ui| Ui::within(ui, add));
        ui.ctx().memory_mut(|m| m.close_popup());
        return (ui.ctx().read_response(id.with("move").into()).map(Response::from), ui.ctx().memory(|m| m.area_rect(egui::Id::from(id))).unwrap_or(egui::Rect::NOTHING));
    }
    let (at, corner) = match side {
        AboveOrBelow::Above => (field.rect.left_top(), Align2::LEFT_BOTTOM),
        AboveOrBelow::Below => (field.rect.left_bottom(), Align2::LEFT_TOP),
    };
    let style = ui.style().clone();
    let width = (field.rect.width() - 2.0 * crate::c_dialog::sheet_margin(ui)).max(0.0);
    let shown = crate::c_layers::Layer::new(id, Order::Foreground).corner_at(corner, at).width(width).show(ui.ctx(), |ui| {
        crate::c_dialog::sheet(ui, &style, |ui| {
            ui.with_layout(Layout::top_down_justified(Align::LEFT), |ui| {
                ui.set_min_width(width);
                add(ui)
            })
        })
    });
    (Some(shown.resp), shown.area)
}

pub(crate) fn face(v: &WidgetVisuals, there: bool) -> Face {
    Face { there, fill: v.weak_bg_fill, edge: v.bg_stroke.color, edge_width: v.bg_stroke.width, radius: v.corner_radius.nw as f32, grow: v.expansion }
}

/// An item of a list, or a tab: with a face when it is the selected one or under the mouse.
pub(crate) fn item(ui: &mut Ui, on: bool, label: String, font: Option<FontId>, color: Color32) -> Response {
    let spacing = ui.spacing();
    let font = font.unwrap_or_else(|| ui.style().fonts.button.clone());
    let color = if color == Color32::TRANSPARENT { ui.visuals().override_text_color.unwrap_or(color) } else { color };
    let item = Item { label, font, color, pad: spacing.button_padding, min_height: spacing.interact_size.y, ..Default::default() };
    let room = if ui.wrap_mode() == TextWrapMode::Extend { 0.0 } else { ui.available_width().max(1.0) };
    let (r, resp) = c_react::row(ui, item.size(ui.ctx(), room), Sense::click());
    if ui.is_rect_visible(r) {
        let (hovered, pressed) = crate::ui_feel::item(&resp);
        let v = ui.visuals();
        let look = |w: &WidgetVisuals, there| {
            let f = face(w, there);
            if on { Face { fill: v.selection.bg_fill, ..f } } else { f }
        };
        let faces = Faces { rest: look(&v.widgets.inactive, on), over: look(&v.widgets.hovered, true), down: look(&v.widgets.active, true), hovered, pressed };
        c_controls::face(ui.painter(), r, &faces);
        item.text(ui.painter(), r, room);
    }
    resp
}

/// The arrow of a field.
#[derive(Clone, Copy, PartialEq)]
pub enum Arrow {
    Triangle,
    /// Of Preferences and the dialogs.
    Hook,
    /// The same, of a list that does nothing.
    HookDim,
}

/// A field that shows what was chosen, and opens a list.
pub struct Field {
    id: Id,
    width: f32,
    height: Option<f32>,
    text: String,
    font: Option<FontId>,
    color: Color32,
    arrow: Arrow,
}

impl Field {
    pub fn new(id: impl std::hash::Hash) -> Field {
        Field { id: Id::new(id), width: 0.0, height: None, text: String::new(), font: None, color: Color32::TRANSPARENT, arrow: Arrow::Triangle }
    }

    /// At least this wide.
    pub fn width(mut self, width: f32) -> Field {
        self.width = width;
        self
    }

    /// How high the list can be before it scrolls.
    pub fn height(mut self, height: f32) -> Field {
        self.height = Some(height);
        self
    }

    pub fn selected_text(mut self, text: impl Into<String>) -> Field {
        self.text = text.into();
        self
    }

    pub fn font(mut self, font: FontId, color: Color32) -> Field {
        (self.font, self.color) = (Some(font), color);
        self
    }

    pub fn arrow(mut self, arrow: Arrow) -> Field {
        self.arrow = arrow;
        self
    }

    pub fn show_ui(self, ui: &mut Ui, add: impl FnOnce(&mut Ui)) -> Response {
        ui.horizontal(|ui| self.show(ui, ui.make_persistent_id(self.id), add)).inner
    }

    fn show(&self, ui: &mut Ui, id: Id, add: impl FnOnce(&mut Ui)) -> Response {
        let list = id.with("popup");
        let ctx = ui.ctx().clone();
        let opened = is_open(&ctx, list);
        let height = crate::c_layers::area_of(&ctx, list).map_or(100.0, |r| r.height());
        let below = unsafe { list_fits_below(ui.next_widget_position().y, ui.spacing().interact_size.y, height, c_controls::area(ctx.screen())) };
        let side = if below { AboveOrBelow::Below } else { AboveOrBelow::Above };

        let (pad, icon, gap, min_height) = (ui.spacing().button_padding, Vec2::splat(ui.spacing().icon_width), ui.spacing().icon_spacing, ui.spacing().interact_size.y);
        let width = if self.width > 0.0 { self.width } else { ui.spacing().combo_width };
        let mut room = ui.available_rect_before_wrap();
        room.set_height(room.height().max(min_height));
        let mut inner = ui.new_child(crate::gui::UiBuilder::new().max_rect(room.shrink2(pad)));
        let font = self.font.clone().unwrap_or_else(|| ui.style().fonts.button.clone());
        let color = if self.color == Color32::TRANSPARENT { ui.visuals().override_text_color.unwrap_or(ui.visuals().text_color()) } else { self.color };
        let wrap = if ui.wrap_mode() == TextWrapMode::Extend { 0.0 } else { (inner.available_width() - gap - icon.x).max(1.0) };
        let text = Line::new(&ctx, self.text.clone(), font, color, 0.0, wrap);
        let (_, place) = inner.allocate_space(vec2((text.size().x + gap + icon.x).max(width - 2.0 * pad.x), text.size().y.max(icon.y)));
        let mut all = inner.min_rect().expand2(pad);
        all.set_height(all.height().max(min_height));

        let resp = c_react::at(ui, all, id, Sense::click());
        if ui.is_rect_visible(all) {
            let (hovered, pressed) = crate::ui_feel::item(&resp);
            let w = &ui.visuals().widgets;
            let now = if opened { &w.open } else { resp.look(ui.style()) };
            let faces = if opened { Faces { rest: face(now, true), over: face(now, true), down: face(now, true), hovered, pressed } } else { Faces { rest: face(&w.inactive, true), over: face(&w.hovered, true), down: face(&w.active, true), hovered, pressed } };
            c_controls::face(ui.painter(), all, &faces);
            let at = Align2::RIGHT_CENTER.align_size_within_rect(icon, place).expand(now.expansion);
            match self.arrow {
                Arrow::Triangle => c_controls::triangle(ui.painter(), at, !below, now.fg_stroke.color),
                a => c_controls::arrow(ui.painter(), at, pad.x, ui.is_enabled(), a == Arrow::HookDim),
            }
            ui.painter().put(Align2::LEFT_CENTER.align_size_within_rect(text.size(), place).min, &text);
        }
        ui.advance_cursor_after_rect(all);

        if resp.clicked() {
            toggle(&ctx, list);
        }
        let most = self.height.unwrap_or(ui.spacing().combo_height);
        show(ui, list, &resp, side, Closes::Click, |ui| {
            ScrollArea::vertical().max_height(most).show(ui, |ui| {
                // The list gets as wide as its items.
                ui.style_mut().wrap_mode = Some(TextWrapMode::Extend);
                add(ui)
            });
        });
        resp
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::Old;
    use crate::c_menu::Items;
    use egui::{pos2, Pos2, Rect, RichText};
    use crate::gui::{Event, Modifiers, PointerButton};
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    const SIZE: Vec2 = vec2(520.0, 330.0);

    /// What was drawn or done: a label, where, and whether it was chosen or open.
    type Seen = Vec<(String, Rect, bool)>;

    struct Choice {
        width: f32,
        height: Option<f32>,
        value: String,
        bold: bool,
        entries: Vec<(String, bool, bool)>,
    }

    fn choice(rng: &mut StdRng) -> Choice {
        const NAMES: [&str; 5] = ["Off", "44100 Hz", "Same Key", "Remove from the playlist", "é"];
        Choice {
            width: [0.0, 64.0, 130.0, 240.0][rng.gen_range(0..4)],
            height: [None, Some(60.0)][rng.gen_range(0..2)],
            value: NAMES[rng.gen_range(0..5)].repeat(rng.gen_range(1..3)),
            bold: rng.gen(),
            entries: (0..rng.gen_range(0..14)).map(|i| (format!("{i} {}", NAMES[rng.gen_range(0..5)]), rng.gen_range(0..4) == 0, rng.gen_range(0..5) != 0)).collect(),
        }
    }

    fn entries(ui: &mut Ui, c: &Choice, old: bool, closes: bool, seen: &mut Seen) {
        for (label, on, enabled) in &c.entries {
            let resp = if old { ui.add_enabled(*enabled, Old(egui::SelectableLabel::new(*on, label))) } else { ui.item_on_if(*enabled, *on, label) };
            seen.push((label.clone(), resp.rect, resp.clicked()));
            if resp.clicked() && closes {
                if old {
                    ui.ctx().memory_mut(|m| m.close_popup());
                } else {
                    close(ui.ctx());
                }
            }
        }
    }

    fn field(ui: &mut Ui, n: usize, c: &Choice, old: bool, seen: &mut Seen) {
        let mut inner = Seen::new();
        let font = crate::ui_kit::inter_bold(13.0);
        let resp = if old {
            let text = RichText::new(&c.value);
            let mut f = egui::ComboBox::from_id_salt(n).selected_text(if c.bold { text.font(font.into()) } else { text });
            if c.width > 0.0 {
                f = f.width(c.width);
            }
            if let Some(h) = c.height {
                f = f.height(h);
            }
            ui.egui(|ui| f.show_ui(ui, |ui| Ui::within(ui, |ui| entries(ui, c, old, false, &mut inner)))).response.into()
        } else {
            let mut f = Field::new(n).width(c.width).selected_text(&c.value);
            if c.bold {
                f = f.font(font, Color32::WHITE);
            }
            if let Some(h) = c.height {
                f = f.height(h);
            }
            f.show_ui(ui, |ui| entries(ui, c, old, false, &mut inner))
        };
        seen.push((format!("field {n}"), resp.rect, resp.clicked()));
        seen.append(&mut inner);
    }

    /// Fields on two rows, one low; two things that open a list on a click; two tabs.
    fn picture(ctx: &Context, all: &[Choice], old: bool, shown: bool) -> Seen {
        let mut seen = Vec::new();
        crate::ui::panel(ctx, |ui| {
            for (row, y) in [10.0, 270.0].into_iter().enumerate() {
                let r = Rect::from_min_size(pos2(10.0, y), vec2(500.0, 30.0));
                let mut ui = ui.new_child(crate::gui::UiBuilder::new().max_rect(r).layout(crate::gui::Layout::left_to_right(egui::Align::Center)));
                if row == 1 {
                    crate::ui_kit::apply_style(&mut ui);
                }
                for n in 0..2 {
                    if shown || n == 0 {
                        field(&mut ui, row * 2 + n, &all[row * 2 + n], old, &mut seen);
                    }
                }
                let after = ui.add(Old(egui::Label::new("after")));
                seen.push(("after".into(), after.rect, false));
            }
            for n in 4..6 {
                let resp = ui.interact(Rect::from_min_size(pos2(40.0 + 200.0 * (n - 4) as f32, 120.0), vec2(90.0, 24.0)), Id::new(("thing", n)), Sense::click());
                let id = Id::new(("list", n));
                let side = if n == 4 { AboveOrBelow::Below } else { AboveOrBelow::Above };
                let mut inner = Seen::new();
                let add = |ui: &mut Ui| {
                    ui.set_min_width(60.0);
                    entries(ui, &all[n], old, n == 4, &mut inner);
                };
                if old {
                    if resp.clicked() {
                        ui.ctx().memory_mut(|m| m.toggle_popup(id.into()));
                    }
                    let closes = if n == 4 { egui::PopupCloseBehavior::CloseOnClickOutside } else { egui::PopupCloseBehavior::CloseOnClick };
                    ui.egui(|ui| egui::popup::popup_above_or_below_widget(ui, id.into(), &resp, side.into(), closes, |ui| Ui::within(ui, add)));
                } else {
                    if resp.clicked() {
                        toggle(ui.ctx(), id);
                    }
                    show(ui, id, &resp, side, if n == 4 { Closes::Elsewhere } else { Closes::Click }, add);
                }
                seen.push((format!("thing {n}"), resp.rect, resp.hovered()));
                seen.append(&mut inner);
            }
        });
        seen
    }

    fn next_place(rng: &mut StdRng, seen: &Seen) -> Pos2 {
        if seen.is_empty() || rng.gen_range(0..5) == 0 {
            return pos2(rng.gen_range(0.0..SIZE.x), rng.gen_range(0.0..SIZE.y));
        }
        // (Mostly to an item, if a list is open.)
        let items: Vec<Rect> = seen.iter().filter(|s| !["field", "thing", "after"].iter().any(|n| s.0.starts_with(n))).map(|s| s.1).collect();
        let r = if !items.is_empty() && rng.gen_range(0..3) > 0 { items[rng.gen_range(0..items.len())] } else { seen[rng.gen_range(0..seen.len())].1 };
        pos2(rng.gen_range(r.min.x..=r.max.x), rng.gen_range(r.min.y..=r.max.y))
    }

    /// egui's lists and these with the same mouse: the same one is open, in the same place, and the same is chosen.
    #[test]
    fn same_as_egui() {
        let (mut chosen, mut open) = (0, 0);
        for seed in 0..120 {
            let rng = &mut StdRng::seed_from_u64(seed);
            let mut all: Vec<Choice> = (0..6).map(|_| choice(rng)).collect();
            // (These have to fit: egui looks for the mouse where a list was asked to be, see `moved_into_the_window`.)
            all[4].entries.truncate(3);
            all[5].entries.truncate(2);
            let both = [Context::default(), Context::default()];
            for ctx in &both {
                crate::theme::apply(ctx);
            }
            let (mut at, mut time, mut down, mut shown) = (pos2(0.0, 0.0), 0.0, false, true);
            let mut seen = Seen::new();
            let mut fresh = false;
            for step in 0..200 {
                let mut events = Vec::new();
                // (In the picture in which a layer is only measured, egui takes a guess of its place for the mouse; here it has none yet.)
                for _ in 0..if fresh { 0 } else { rng.gen_range(0..3) } {
                    match rng.gen_range(0..40) {
                        0 => events.push(Event::PointerGone),
                        1 => events.push(Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }),
                        2 => events.push(Event::MouseWheel { unit: crate::gui::MouseWheelUnit::Point, delta: vec2(0.0, rng.gen_range(-60.0..60.0)), modifiers: Modifiers::NONE }),
                        3 => shown = !shown,
                        4..=16 => {
                            at = next_place(rng, &seen);
                            events.push(Event::PointerMoved(at));
                        }
                        _ => {
                            down = !down;
                            events.push(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: down, modifiers: Modifiers::NONE });
                        }
                    }
                }
                time += [0.016, 0.05, 0.3][rng.gen_range(0..3)];
                let [a, b] = [0, 1].map(|i| {
                    let input = crate::gui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)), time: Some(time), events: events.clone(), ..Default::default() };
                    let mut seen = Seen::new();
                    // (The last pass counts, if there are more.)
                    let _ = both[i].run(input, |ctx| seen = picture(ctx, &all, i == 0, shown));
                    seen
                });
                let near = |a: &(String, Rect, bool), b: &(String, Rect, bool)| a.0 == b.0 && (a.2 == b.2 || fresh && a.0.starts_with("thing")) && (a.1.min - b.1.min).length() < 0.01 && (a.1.max - b.1.max).length() < 0.01;
                let other = (0..a.len().max(b.len())).find(|i| !matches!((a.get(*i), b.get(*i)), (Some(a), Some(b)) if near(a, b)));
                assert!(other.is_none(), "seed {seed}, step {step}, {events:?}: {:?} {:?}", a.get(other.unwrap()), b.get(other.unwrap()));
                chosen += a.iter().filter(|s| s.2 && !s.0.starts_with("field") && !s.0.starts_with("thing")).count();
                open += (a.len() > 8) as usize;
                fresh = a.len() != seen.len();
                seen = a;
            }
        }
        assert!(chosen > 200 && open > 3000, "{chosen} {open}");
    }

    /// Fields in a list, as in the settings of MERGE FX: the outer one stays while something is chosen in the inner ones.
    #[test]
    fn a_list_in_a_list() {
        let ctx = Context::default();
        crate::theme::apply(&ctx);
        let (mut time, mut now) = (0.0, [0usize; 2]);
        let mut click = |at: Option<Pos2>, escape: bool| -> (Seen, [usize; 2]) {
            let button = |pressed| Event::PointerButton { pos: at.unwrap(), button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            let mut steps = vec![vec![], vec![]];
            if let Some(at) = at {
                steps = vec![vec![Event::PointerMoved(at)], vec![button(true)], vec![button(false)], vec![], vec![]];
            } else if escape {
                steps[0].push(Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
            }
            let mut seen = Seen::new();
            for events in steps {
                time += 0.05;
                let input = crate::gui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)), time: Some(time), events, ..Default::default() };
                let _ = ctx.run(input, |ctx| {
                    seen.clear();
                    crate::ui::panel(ctx, |ui| {
                        let gear = ui.interact(Rect::from_min_size(pos2(20.0, 20.0), vec2(300.0, 20.0)), Id::new("gear"), Sense::click());
                        if gear.clicked() {
                            toggle(ui.ctx(), Id::new("panel"));
                        }
                        show(ui, Id::new("panel"), &gear, AboveOrBelow::Below, Closes::Elsewhere, |ui| {
                            seen.push(("panel".into(), ui.max_rect(), false));
                            for (n, chosen) in now.iter_mut().enumerate() {
                                let mut inner = Seen::new();
                                let field = Field::new(n).width(100.0).selected_text("x").show_ui(ui, |ui| {
                                    for i in 0..5 {
                                        let resp = ui.item_on(*chosen == i, format!("item {i}"));
                                        inner.push((format!("{n} item {i}"), resp.rect, false));
                                        if resp.clicked() {
                                            *chosen = i;
                                        }
                                    }
                                });
                                seen.push((format!("field {n}"), field.rect, false));
                                seen.append(&mut inner);
                            }
                        });
                    });
                });
            }
            (seen, now)
        };
        let place = |seen: &Seen, what: &str| seen.iter().find(|s| s.0 == what).map(|s| s.1.center());
        let gear = Some(pos2(30.0, 30.0));
        let (seen, _) = click(gear, false);
        // (Twice, as what is in front changes with each click.)
        for round in 1..3 {
            for n in [0, 1] {
                let (open, _) = click(place(&seen, &format!("field {n}")), false);
                let item = place(&open, &format!("{n} item {round}"));
                assert!(item.is_some() && place(&open, "panel").is_some(), "{open:?}");
                let (after, now) = click(item, false);
                assert_eq!(now[n], round);
                assert!(place(&after, "panel").is_some() && place(&after, &format!("{n} item 0")).is_none(), "{after:?}");
            }
        }
        // The free part of the panel closes only what is open in it.
        click(place(&seen, "field 0"), false);
        let (seen, _) = click(Some(place(&seen, "field 0").unwrap() + vec2(150.0, 0.0)), false);
        assert!(place(&seen, "panel").is_some() && place(&seen, "0 item 0").is_none(), "{seen:?}");
        // Escape closes one at a time.
        click(place(&seen, "field 1"), false);
        let (one, _) = click(None, true);
        assert!(place(&one, "panel").is_some() && place(&one, "1 item 0").is_none(), "{one:?}");
        assert!(click(None, true).0.is_empty());
        // Elsewhere: both.
        let (seen, _) = click(gear, false);
        click(place(&seen, "field 1"), false);
        assert!(click(Some(pos2(500.0, 300.0)), false).0.is_empty());
    }

    /// A list that is too long for its place moves up, and all of it is still the list for the mouse.
    #[test]
    fn moved_into_the_window() {
        let ctx = Context::default();
        crate::theme::apply(&ctx);
        let (mut time, mut chosen) = (0.0, vec![]);
        let mut click = |at: Pos2| {
            let button = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            let mut items = vec![];
            for events in [vec![Event::PointerMoved(at)], vec![button(true)], vec![button(false)], vec![], vec![]] {
                time += 0.05;
                let input = crate::gui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)), time: Some(time), events, ..Default::default() };
                let _ = ctx.run(input, |ctx| {
                    items.clear();
                    crate::ui::panel(ctx, |ui| {
                        let thing = crate::c_react::at(ui, Rect::from_min_size(pos2(40.0, 200.0), vec2(90.0, 24.0)), Id::new("thing"), Sense::click());
                        if thing.clicked() {
                            toggle(ui.ctx(), Id::new("list"));
                        }
                        show(ui, Id::new("list"), &thing, AboveOrBelow::Below, Closes::Elsewhere, |ui| {
                            for i in 0..8 {
                                let resp = ui.item_on(false, format!("item {i}"));
                                items.push(resp.rect);
                                if resp.clicked() {
                                    chosen.push(i);
                                }
                            }
                        });
                    });
                });
            }
            (items, chosen.clone())
        };
        let (items, _) = click(pos2(50.0, 210.0));
        assert!(items.len() == 8 && items[0].max.y < 200.0 && items[7].max.y < SIZE.y, "{items:?}");
        let (open, now) = click(items[0].center());
        assert!(open.len() == 8 && now == [0], "{now:?}");
        assert!(click(pos2(400.0, 30.0)).0.is_empty());
    }
}
