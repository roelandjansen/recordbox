//! Menus: which one is open, where, and what its items look like, from the C library (c/ui/menu.h). egui still has the
//! layer of each menu.

use crate::style::Styled as _;
use crate::wake::Again as _;
use crate::input::Seen as _;
use crate::keep::Keep as _;
use crate::c_button::{Button, Buttons};
use crate::c_controls::{Area, Point};
use crate::c_react;
use crate::c_text::Item;
use crate::gui::{pos2, Align, Color32, Id, Key, LayerId, Layout, Order, Pos2, Rect, Sense, Stroke};
use crate::context::Context;
use crate::response::Response;
use crate::ui::Ui;
use std::cell::RefCell;
use std::sync::{Arc, Mutex};

#[repr(C)]
#[derive(Clone, Copy)]
struct Panel {
    id: u64,
    area: Area,
}

#[repr(C)]
struct Menu {
    panels: [Panel; 16],
    count: u32,
    chosen: bool,
}

#[repr(C)]
struct Mouse {
    at: Point,
    has_at: bool,
    over: bool,
    pressed: bool,
    left_down: bool,
    moving: bool,
    direction: Point,
    escape: bool,
    screen: Area,
}

extern "C" {
    fn menu_title(m: *mut Menu, id: u64, title: Area, clicked: bool, hovered: bool, margin: f32, gap: f32, mouse: *const Mouse);
    fn menu_right(m: *mut Menu, id: u64, hovered: bool, right_clicked: bool, mouse: *const Mouse);
    fn menu_item_opens(m: *mut Menu, level: u32, id: u64, item: Area, hovered: bool, inside: bool, margin: f32, gap: f32, mouse: *const Mouse) -> bool;
    fn menu_panel(m: *const Menu, level: u32, id: u64) -> *const Panel;
    fn menu_drawn(m: *mut Menu, level: u32, area: Area);
    fn menu_end(m: *mut Menu, mouse: *const Mouse);
}

// SAFETY, for all calls of C here: the menu and the mouse live until they return.

type Shared = Arc<Mutex<Menu>>;

/// A panel whose items are being drawn.
struct Drawing {
    menu: Shared,
    level: u32,
    layer: LayerId,
    /// Items so far that open a menu.
    opening: usize,
    /// Something was chosen, so all menus close.
    chosen: bool,
}

thread_local! {
    static DRAWING: RefCell<Vec<Drawing>> = const { RefCell::new(Vec::new()) };
}

fn area(r: Rect) -> Area {
    crate::c_controls::area(r)
}

/// The state of a menu bar, or of all menus of the right button.
fn shared(ctx: &Context, id: Id) -> Shared {
    let none = Panel { id: 0, area: Area { x0: 0.0, y0: 0.0, x1: 0.0, y1: 0.0 } };
    ctx.kept(|d| d.get_or(id.with("c_menu"), || Arc::new(Mutex::new(Menu { panels: [none; 16], count: 0, chosen: false }))).clone())
}

fn right_id() -> Id {
    Id::new("menus of the right button")
}

fn mouse(ctx: &Context) -> Mouse {
    let point = |p: Pos2| Point { x: p.x, y: p.y };
    ctx.seen(|i| {
        let p = &i.pointer;
        Mouse {
            at: point(p.interact_pos().unwrap_or_default()),
            has_at: p.interact_pos().is_some(),
            over: p.latest_pos().is_some(),
            pressed: p.any_pressed(),
            left_down: p.primary_down(),
            moving: !p.is_still(),
            direction: point(p.direction().normalized().to_pos2()),
            escape: i.key_pressed(Key::Escape),
            screen: area(i.screen),
        }
    })
}

/// Around the items of a menu, and between a menu and what opened it.
fn margin_gap(style: &crate::style::Style) -> (f32, f32) {
    (style.spacing.menu_margin.top as f32 + 1.0, style.spacing.menu_spacing)
}

/// Draws the panel that `id` opened at this level, if it is open.
fn panel(from: &Response, menu: &Shared, level: u32, id: Id, add: impl FnOnce(&mut Ui)) {
    // SAFETY: as above; the panel is copied at once.
    let Some(p) = (unsafe { menu_panel(&*menu.lock().unwrap(), level, id.value()).as_ref().copied() }) else { return };
    let ctx = &from.ctx;
    let _appearance = crate::theme::window_scope(ctx);
    crate::c_tip::menu(ctx, from.layer_id);

    let (layer, at) = (LayerId::new(Order::Foreground, id.with("__menu")), pos2(p.area.x0, p.area.y0));
    DRAWING.with_borrow_mut(|d| d.push(Drawing { menu: menu.clone(), level, layer, opening: 0, chosen: false }));
    let place = crate::c_layers::Layer::new(layer.id, layer.order, crate::gui::UiKind::Menu).at(at).width(ctx.own_style().spacing.menu_width).no_clicks();
    let mut measured = false;
    let out = place.show(ctx, |ui| {
        measured = !ui.is_sizing_pass();
        // Buttons in it have no ground or edge of their own until the mouse is on them.
        ui.spacing_mut().button_padding = crate::gui::vec2(2.0, 0.0);
        let w = &mut ui.visuals_mut().widgets;
        w.inactive.weak_bg_fill = Color32::TRANSPARENT;
        for v in [&mut w.active, &mut w.hovered, &mut w.inactive] {
            v.bg_stroke = Stroke::NONE;
        }
        let style = ui.style().clone();
        crate::c_dialog::sheet(ui, &style, |ui| ui.with_layout(Layout::top_down_justified(Align::LEFT), add));
    });
    let chosen = DRAWING.with_borrow_mut(|d| d.pop()).is_some_and(|d| d.chosen);
    // Until its size is known it may have been moved for nothing.
    let r = if measured { out.area } else { Rect::from_min_size(at, out.area.size()) };
    let mut m = menu.lock().unwrap();
    m.chosen |= chosen;
    unsafe { menu_drawn(&mut *m, level, area(r)) };
    if level == 0 {
        unsafe { menu_end(&mut *m, &mouse(ctx)) };
    }
}

/// The menu that `ui` is in, its level, and how many items before this one open a menu.
fn inside(ui: &Ui) -> Option<(Shared, u32)> {
    DRAWING.with_borrow(|d| d.last().filter(|d| d.layer == ui.layer_id()).map(|d| (d.menu.clone(), d.level)))
}

/// Is this in one of our menus?
pub fn in_menu(ui: &Ui) -> bool {
    inside(ui).is_some()
}

/// Shows a menu under `title`, which was drawn already, while it is open.
pub fn under(ui: &Ui, title: &Response, add: impl FnOnce(&mut Ui)) {
    let menu = shared(ui.ctx(), ui.id());
    let (margin, gap) = margin_gap(&ui.ctx().own_style());
    unsafe { menu_title(&mut *menu.lock().unwrap(), title.id.value(), area(title.rect), title.clicked(), title.hovered(), margin, gap, &mouse(ui.ctx())) };
    panel(title, &menu, 0, title.id, add);
}

fn draw(ui: &mut Ui, mut item: Item, wraps: bool) -> Response {
    let spacing = ui.spacing();
    (item.pad, item.gap, item.min_height) = (spacing.button_padding, spacing.item_spacing.x, spacing.interact_size.y);
    item.font = ui.style().fonts.button.clone();
    let room = if wraps { ui.available_width().max(1.0) } else { 0.0 };
    let (r, resp) = c_react::row(ui, item.size(ui.ctx(), room), Sense::click());
    if ui.is_rect_visible(r) {
        let (hovered, pressed) = crate::ui_feel::item(&resp);
        item.draw(ui.painter(), r, room, hovered, pressed);
    }
    resp
}

/// What can be put in a menu.
pub trait Items {
    /// Something to choose. (`close_menus` closes the menu.)
    fn item(&mut self, label: impl Into<String>) -> Response;
    /// One that can only be chosen sometimes.
    fn item_if(&mut self, enabled: bool, label: impl Into<String>) -> Response;
    /// One that shows whether it is what was chosen before. Not only in menus, but in lists too, and as a tab.
    fn item_on(&mut self, on: bool, label: impl Into<String>) -> Response;
    /// The same, that can only be chosen sometimes.
    fn item_on_if(&mut self, enabled: bool, on: bool, label: impl Into<String>) -> Response;
    /// The same, which sets `now` to `value`.
    fn pick<T: PartialEq>(&mut self, now: &mut T, value: T, label: impl Into<String>);
    /// The same, in a color.
    fn item_colored(&mut self, on: bool, label: impl Into<String>, color: Color32) -> Response;
    /// One with its key at the right, that is never broken into lines.
    fn item_key(&mut self, enabled: bool, label: impl Into<String>, key: impl Into<String>) -> Response;
    /// Opens a menu beside it. Where this is not in a menu: a button that opens a menu.
    fn menu(&mut self, label: impl Into<String>, add: impl FnOnce(&mut Ui)) -> Response;
    /// Closes the menu that this is in, and those that opened it.
    fn close_menus(&self);
}

impl Items for Ui {
    fn close_menus(&self) {
        DRAWING.with_borrow_mut(|d| d.iter_mut().filter(|d| d.layer == self.layer_id()).for_each(|d| d.chosen = true));
    }

    fn item(&mut self, label: impl Into<String>) -> Response {
        self.item_if(true, label)
    }

    fn item_if(&mut self, enabled: bool, label: impl Into<String>) -> Response {
        if inside(self).is_none() {
            // In a list or a pane, where it looks like other buttons.
            return self.add_enabled(enabled, Button::new(label));
        }
        self.add_enabled(enabled, |ui: &mut Ui| draw(ui, Item { label: label.into(), ..Default::default() }, true))
    }

    fn item_on(&mut self, on: bool, label: impl Into<String>) -> Response {
        self.item_colored(on, label, Color32::TRANSPARENT)
    }

    fn item_colored(&mut self, on: bool, label: impl Into<String>, color: Color32) -> Response {
        if inside(self).is_none() {
            return crate::c_list::item(self, on, label.into(), None, color);
        }
        draw(self, Item { label: label.into(), selected: on, color, ..Default::default() }, true)
    }

    fn item_on_if(&mut self, enabled: bool, on: bool, label: impl Into<String>) -> Response {
        self.add_enabled(enabled, |ui: &mut Ui| ui.item_on(on, label))
    }

    fn pick<T: PartialEq>(&mut self, now: &mut T, value: T, label: impl Into<String>) {
        if self.item_on(*now == value, label).clicked() {
            *now = value;
        }
    }

    fn item_key(&mut self, enabled: bool, label: impl Into<String>, key: impl Into<String>) -> Response {
        self.add_enabled(enabled, |ui: &mut Ui| draw(ui, Item { label: label.into(), key: key.into(), ..Default::default() }, false))
    }

    fn menu(&mut self, label: impl Into<String>, add: impl FnOnce(&mut Ui)) -> Response {
        let Some((menu, level)) = inside(self) else {
            let resp = self.push(label);
            under(self, &resp, add);
            return resp;
        };
        let number = DRAWING.with_borrow_mut(|d| {
            let d = d.last_mut().unwrap();
            d.opening += 1;
            d.opening - 1
        });
        let id = self.id().with(number);
        let open = unsafe { !menu_panel(&*menu.lock().unwrap(), level + 1, id.value()).is_null() };
        let resp = draw(self, Item { label: label.into(), arrow: true, open, ..Default::default() }, true);
        let (margin, gap) = margin_gap(self.style());
        let over = self.has_mouse();
        let on_its_way = unsafe { menu_item_opens(&mut *menu.lock().unwrap(), level, id.value(), area(resp.rect), resp.hovered(), over, margin, gap, &mouse(self.ctx())) };
        if on_its_way {
            self.ctx().again();
        }
        panel(&resp, &menu, level + 1, id, add);
        resp
    }
}

/// Menus of the right button.
pub trait RightMenu {
    /// Shows this menu when it is clicked with the right button.
    fn right_menu(&self, add: impl FnOnce(&mut Ui));
    fn right_menu_open(&self) -> bool;
}

impl RightMenu for Response {
    fn right_menu(&self, add: impl FnOnce(&mut Ui)) {
        let menu = shared(&self.ctx, right_id());
        // (That alone is no reason for the Tab key to stop here.)
        let resp = c_react::clickable(self);
        unsafe { menu_right(&mut *menu.lock().unwrap(), self.id.value(), resp.hovered(), resp.secondary_clicked(), &mouse(&self.ctx)) };
        panel(self, &menu, 0, self.id, add);
    }

    fn right_menu_open(&self) -> bool {
        let menu = shared(&self.ctx, right_id());
        let m = menu.lock().unwrap();
        // SAFETY: as above.
        unsafe { !menu_panel(&*m, 0, self.id.value()).is_null() }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::ui::Old;
    use egui::{vec2, Align2, Area as Place, Vec2};
    use crate::gui::{Event, Modifiers, PointerButton};
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    const SIZE: Vec2 = vec2(520.0, 330.0);

    /// The bar as it was before c_menubar.rs: titles next to each other over the whole width.
    pub(crate) fn bar(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
        ui.horizontal(|ui| {
            ui.spacing_mut().button_padding = egui::vec2(2.0, 0.0);
            ui.set_min_size(egui::vec2(ui.available_width(), ui.spacing().interact_size.y));
            add(ui)
        });
    }

    /// A title in a `bar`, and its menu.
    pub(crate) fn title(ui: &mut Ui, label: impl Into<String>, add: impl FnOnce(&mut Ui)) {
        let resp = draw(ui, Item { label: label.into(), ..Default::default() }, false);
        under(ui, &resp, add);
    }

    /// Something to put in a menu.
    enum Entry {
        One(String, bool),
        On(String),
        Line,
        More(String, Vec<Entry>),
    }

    fn entries(rng: &mut StdRng, depth: usize, n: &mut usize) -> Vec<Entry> {
        (0..rng.gen_range(1..7))
            .map(|_| {
                *n += 1;
                let label = format!("{n} {}", ["Cut", "Set Hot Cue A", "Remove from the playlist", "Track Type"][rng.gen_range(0..4)]);
                match rng.gen_range(0..8) {
                    0 => Entry::Line,
                    1 => Entry::On(label),
                    2..=4 if depth < 3 => Entry::More(label, entries(rng, depth + 1, n)),
                    _ => Entry::One(label, rng.gen_range(0..5) != 0),
                }
            })
            .collect()
    }

    /// What was drawn or done: a label, where, and whether it was chosen.
    type Seen = Vec<(String, Rect, bool)>;

    fn show(ui: &mut Ui, all: &[Entry], old: bool, seen: &mut Seen) {
        for e in all {
            match e {
                Entry::Line => {
                    ui.egui(|ui| ui.separator());
                }
                Entry::One(label, on) => {
                    let resp = if old { ui.add_enabled(*on, Old(egui::Button::new(label))) } else { ui.item_if(*on, label) };
                    seen.push((label.clone(), resp.rect, resp.clicked()));
                    if resp.clicked() {
                        if old { ui.egui(|ui| ui.close_menu()) } else { ui.close_menus() }
                    }
                }
                Entry::On(label) => {
                    // (Chosen without closing the menu.)
                    let resp = if old { ui.egui(|ui| ui.selectable_label(true, label)).into() } else { ui.item_on(true, label) };
                    seen.push((label.clone(), resp.rect, resp.clicked()));
                }
                Entry::More(label, more) => {
                    let mut inner = Vec::new();
                    let resp = if old { ui.egui(|ui| ui.menu_button(label, |ui| Ui::within(ui, |ui| show(ui, more, old, &mut inner)))).response.into() } else { ui.menu(label, |ui| show(ui, more, old, &mut inner)) };
                    seen.push((label.clone(), resp.rect, resp.clicked()));
                    seen.append(&mut inner);
                }
            }
        }
    }

    /// A menu bar, two things for the right button that touch, and a pane over them with a button that opens a menu.
    fn picture(ctx: &Context, menus: &[Vec<Entry>], old: bool) -> Seen {
        let mut seen = Vec::new();
        crate::ui::panel(ctx, |ui| {
            let titles = |ui: &mut Ui| {
                for (i, m) in menus[..3].iter().enumerate() {
                    let name = ["File", "View", "Track"][i];
                    if old {
                        ui.egui(|ui| ui.menu_button(name, |ui| Ui::within(ui, |ui| show(ui, m, old, &mut seen))));
                    } else {
                        title(ui, name, |ui| show(ui, m, old, &mut seen));
                    }
                }
            };
            if old {
                ui.egui(|ui| egui::menu::bar(ui, |ui| Ui::within(ui, titles)));
            } else {
                bar(ui, titles);
            }
            for (i, m) in menus[3..5].iter().enumerate() {
                let r = Rect::from_min_size(pos2(20.0 + 150.0 * i as f32, 60.0), vec2(150.0, 200.0));
                let resp = ui.interact(r, Id::new(("thing", i)), if i == 0 { Sense::hover() } else { Sense::click() });
                let open = if old { resp.context_menu_opened() } else { resp.right_menu_open() };
                seen.push((format!("thing {i}"), resp.rect, open));
                if old {
                    resp.context_menu(|ui| Ui::within(ui, |ui| show(ui, m, old, &mut seen)));
                } else {
                    resp.right_menu(|ui| show(ui, m, old, &mut seen));
                }
            }
        });
        Place::new(Id::new("pane")).order(Order::Middle).anchor(Align2::RIGHT_BOTTOM, vec2(-30.0, -60.0)).show(ctx, |ui| Ui::within(ui, |ui| {
            if old {
                ui.egui(|ui| ui.menu_button("More", |ui| Ui::within(ui, |ui| show(ui, &menus[5], old, &mut seen))));
            } else {
                ui.menu("More", |ui| show(ui, &menus[5], old, &mut seen));
            }
        }));
        seen
    }

    /// Where the mouse goes: often to something that was drawn, or a little further.
    fn next_place(rng: &mut StdRng, from: Pos2, seen: &Seen) -> Pos2 {
        match rng.gen_range(0..8) {
            0..=3 if !seen.is_empty() => {
                let r = seen[rng.gen_range(0..seen.len())].1;
                pos2(rng.gen_range(r.min.x..=r.max.x), rng.gen_range(r.min.y..=r.max.y))
            }
            4 | 5 => from + vec2(rng.gen_range(-12.0..25.0), rng.gen_range(-12.0..12.0)),
            6 => pos2(rng.gen_range(0.0..200.0), rng.gen_range(0.0..30.0)),
            _ => pos2(rng.gen_range(0.0..SIZE.x), rng.gen_range(0.0..SIZE.y)),
        }
    }

    /// egui's menus and these with the same mouse: the same ones are open, in the same places, and the same is chosen.
    #[test]
    fn same_as_egui() {
        // (Else a submenu of egui takes the mouse from the item that opens it, for a picture.)
        crate::c_layers::GUESSES.set(true);
        let mut deepest = 0;
        let mut chosen = 0;
        for seed in 0..120 {
            let rng = &mut StdRng::seed_from_u64(seed);
            let mut n = 0;
            let menus: Vec<Vec<Entry>> = (0..6).map(|_| entries(rng, 0, &mut n)).collect();
            let both = [Context::default(), Context::default()];
            for ctx in &both {
                crate::theme::apply(ctx);
            }
            let (mut at, mut time) = (pos2(0.0, 0.0), 0.0);
            let (mut down, mut seen) = ([false; 2], Seen::new());
            for step in 0..200 {
                let mut events = Vec::new();
                for _ in 0..rng.gen_range(0..3) {
                    match rng.gen_range(0..40) {
                        0 => events.push(Event::PointerGone),
                        1 => events.push(Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }),
                        2..=19 => {
                            at = next_place(rng, at, &seen);
                            events.push(Event::PointerMoved(at));
                        }
                        k => {
                            let b = (k % 3 == 0) as usize;
                            down[b] = !down[b];
                            let button = [PointerButton::Primary, PointerButton::Secondary][b];
                            events.push(Event::PointerButton { pos: at, button, pressed: down[b], modifiers: Modifiers::NONE });
                        }
                    }
                }
                time += [0.016, 0.05, 0.3][rng.gen_range(0..3)];
                let [a, b] = [0, 1].map(|i| {
                    let input = crate::gui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)), time: Some(time), events: events.clone(), ..Default::default() };
                    let mut seen = Seen::new();
                    // (The last pass counts, if there are more.)
                    let _ = both[i].run(input, |ctx| seen = picture(ctx, &menus, i == 0));
                    seen
                });
                let other = (0..a.len().max(b.len())).find(|i| a.get(*i) != b.get(*i));
                assert!(other.is_none(), "seed {seed}, step {step}, {events:?}: {:?} {:?}", a.get(other.unwrap()), b.get(other.unwrap()));
                chosen += a.iter().filter(|s| s.2).count();
                deepest = deepest.max(a.len());
                seen = a;
            }
        }
        assert!(chosen > 300 && deepest > 12, "{chosen} {deepest}");
    }
}
