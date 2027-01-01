//! A part of a window in which controls get their places, after each other (c/ui/layout.h). It also has what they need: where
//! to draw, in which style, and a number for each.
//!
//! In the tests every one has one of egui with it, and both have to agree after each step.

use crate::c_controls::{area, Area, Point};
use crate::c_panel::rect;
use crate::painter::Painter;
use crate::gui::{pos2, vec2, Align, Direction, Id, LayerId, Layout, Pos2, Rect, Sense, TextWrapMode, UiBuilder, Vec2};
use crate::context::Context;
use crate::response::Response;
use crate::style::{Spacing, Style, Styled as _, Visuals};
use std::hash::Hash;
use std::sync::Arc;

#[repr(C)]
#[derive(Clone, Copy)]
struct Way {
    across: bool,
    wraps: bool,
    fills: bool,
    whole: bool,
    align: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Places {
    way: Way,
    used: Area,
    room: Area,
    next: Area,
}

extern "C" {
    fn layout_new(room: Area, way: Way) -> Places;
    fn layout_left(l: *const Places) -> Area;
    fn layout_left_size(l: *const Places) -> Point;
    fn layout_frame(l: *const Places, size: Point, gap: Point) -> Area;
    fn layout_in(way: *const Way, frame: Area, size: Point) -> Area;
    fn layout_align_in(way: *const Way, r: Area, size: Point) -> Area;
    fn layout_at(l: *const Places) -> Point;
    fn layout_took(l: *mut Places, frame: Area, control: Area, gap: Point);
    fn layout_skip(l: *mut Places, amount: f32);
    fn layout_set_most(l: *mut Places, width: bool, size: f32);
    fn layout_set_least(l: *mut Places, width: bool, size: f32);
    fn layout_include(l: *mut Places, r: Area);
}

// SAFETY, for all of these: C only reads and changes what it is given, and keeps nothing.

fn way(l: &Layout) -> Way {
    assert!(matches!(l.main_dir, Direction::LeftToRight | Direction::TopDown), "only to the right and down");
    let align = match l.cross_align {
        Align::Min => 0,
        Align::Center => 1,
        Align::Max => 2,
    };
    Way { across: l.is_horizontal(), wraps: l.main_wrap, fills: l.cross_justify, whole: l.main_justify, align }
}

fn size(v: Vec2) -> Point {
    Point { x: v.x, y: v.y }
}

/// Something that can be put in it.
pub trait Widget {
    fn ui(self, ui: &mut Ui) -> Response;
}

impl<F: FnOnce(&mut Ui) -> Response> Widget for F {
    fn ui(self, ui: &mut Ui) -> Response {
        self(ui)
    }
}

/// What a part of it gave, and its place.
pub struct Done<R> {
    pub inner: R,
    pub response: Response,
}

pub struct Ui {
    id: Id,
    /// Like `id`, but never the same for two of them.
    unique_id: Id,
    /// For the next control.
    next_id: u64,
    painter: Painter,
    style: Arc<Style>,
    layout: Layout,
    places: Places,
    enabled: bool,
    /// Only to know how large it gets.
    measures: bool,
    #[cfg(test)]
    egui: egui::Ui,
    /// The style that it has now.
    #[cfg(test)]
    told: Option<Arc<Style>>,
}

impl Ui {
    /// The first one of a layer.
    pub fn new(ctx: Context, id: Id, of: UiBuilder) -> Ui {
        #[cfg(test)]
        let egui = egui::Ui::new((*ctx).clone(), id.into(), of.clone().into());
        let room = of.max_rect.unwrap_or_else(|| crate::input::Seen::screen(&ctx));
        let layout = of.layout.unwrap_or_default();
        let style = ctx.own_style();
        let mut ui = Ui {
            id,
            unique_id: id,
            next_id: id.with("auto").value(),
            painter: Painter::new(ctx, of.layer_id.unwrap_or(LayerId::background()), room),
            style,
            layout,
            places: unsafe { layout_new(area(room), way(&layout)) },
            enabled: true,
            measures: of.sizing_pass,
            #[cfg(test)]
            egui,
            #[cfg(test)]
            told: None,
        };
        crate::c_react::ground(&ui, Rect::NOTHING);
        if of.disabled || of.invisible {
            ui.disable();
        }
        if of.invisible {
            ui.painter.set_invisible();
        }
        ui.check();
        ui
    }

    /// One in it, at a place of its own; else where the next control would be.
    pub fn new_child(&mut self, of: UiBuilder) -> Ui {
        #[cfg(test)]
        let egui = self.same().new_child(of.clone().into());
        let mut painter = self.painter.clone();
        if let Some(layer) = of.layer_id {
            painter.set_layer_id(layer);
        }
        if of.invisible {
            painter.set_invisible();
        }
        let room = of.max_rect.unwrap_or_else(|| self.available_rect_before_wrap());
        let mut layout = of.layout.unwrap_or(self.layout);
        let measures = self.measures || of.sizing_pass;
        if measures {
            // As small as it can be.
            layout.cross_justify = false;
            if layout.cross_align == Align::Center {
                layout.cross_align = Align::Min;
            }
        }
        let id = self.id.with(of.id_salt.unwrap_or_else(|| Id::new("child")));
        let unique_id = id.with(self.next_id);
        self.next_id = self.next_id.wrapping_add(1);
        let mut ui = Ui {
            id,
            unique_id,
            next_id: unique_id.value().wrapping_add(1),
            painter,
            style: self.style.clone(),
            layout,
            places: unsafe { layout_new(area(room), way(&layout)) },
            enabled: self.enabled && !of.disabled && !of.invisible,
            measures,
            #[cfg(test)]
            egui,
            #[cfg(test)]
            told: None,
        };
        if of.disabled {
            ui.disable();
        }
        crate::c_react::ground(&ui, Rect::NOTHING);
        ui.check();
        ui
    }

    //
    // What it is
    //

    pub fn ctx(&self) -> &Context {
        self.painter.ctx()
    }

    pub fn id(&self) -> Id {
        self.id
    }

    pub fn unique_id(&self) -> Id {
        self.unique_id
    }

    pub fn layer_id(&self) -> LayerId {
        self.painter.layer_id()
    }

    pub fn painter(&self) -> &Painter {
        &self.painter
    }

    /// Draws only in there.
    pub fn painter_at(&self, r: Rect) -> Painter {
        self.painter.with_clip_rect(r)
    }

    pub fn clip_rect(&self) -> Rect {
        self.painter.clip_rect()
    }

    pub fn set_clip_rect(&mut self, r: Rect) {
        self.painter.set_clip_rect(r);
        #[cfg(test)]
        self.egui.set_clip_rect(r.into());
    }

    pub fn is_visible(&self) -> bool {
        self.painter.is_visible()
    }

    pub fn is_rect_visible(&self, r: Rect) -> bool {
        self.is_visible() && r.intersects(self.clip_rect())
    }

    pub fn multiply_opacity(&mut self, by: f32) {
        self.painter.multiply_opacity(by);
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// From now on nothing in it can be used, and it looks like that.
    pub fn disable(&mut self) {
        self.enabled = false;
        if self.is_visible() {
            self.painter.pale(self.style.visuals.fade_out_to_color());
        }
    }

    pub fn is_sizing_pass(&self) -> bool {
        self.measures
    }

    //
    // Style
    //

    pub fn style(&self) -> &Arc<Style> {
        &self.style
    }

    pub fn style_mut(&mut self) -> &mut Style {
        Arc::make_mut(&mut self.style)
    }

    pub fn visuals(&self) -> &Visuals {
        &self.style.visuals
    }

    pub fn visuals_mut(&mut self) -> &mut Visuals {
        &mut self.style_mut().visuals
    }

    pub fn spacing(&self) -> &Spacing {
        &self.style.spacing
    }

    pub fn spacing_mut(&mut self) -> &mut Spacing {
        &mut self.style_mut().spacing
    }

    /// What a text does that is wider than what is left.
    pub fn wrap_mode(&self) -> TextWrapMode {
        let wraps = self.layout.is_vertical() || self.layout.main_wrap;
        self.style.wrap_mode.unwrap_or(if wraps { TextWrapMode::Wrap } else { TextWrapMode::Extend })
    }

    pub fn text_valign(&self) -> Align {
        Align::Center
    }

    //
    // Places
    //

    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    /// What its controls take until now.
    pub fn min_rect(&self) -> Rect {
        rect(self.places.used)
    }

    pub fn min_size(&self) -> Vec2 {
        self.min_rect().size()
    }

    /// What they may take.
    pub fn max_rect(&self) -> Rect {
        rect(self.places.room)
    }

    /// Where the next one can be.
    pub fn cursor(&self) -> Rect {
        rect(self.places.next)
    }

    pub fn next_widget_position(&self) -> Pos2 {
        let at = unsafe { layout_at(&self.places) };
        pos2(at.x, at.y)
    }

    pub fn available_rect_before_wrap(&self) -> Rect {
        rect(unsafe { layout_left(&self.places) })
    }

    pub fn available_size_before_wrap(&self) -> Vec2 {
        self.available_rect_before_wrap().size()
    }

    pub fn available_size(&self) -> Vec2 {
        let s = unsafe { layout_left_size(&self.places) };
        vec2(s.x, s.y)
    }

    pub fn available_width(&self) -> f32 {
        self.available_size().x
    }

    pub fn available_height(&self) -> f32 {
        self.available_size().y
    }

    pub fn set_min_width(&mut self, width: f32) {
        unsafe { layout_set_least(&mut self.places, true, width) };
        #[cfg(test)]
        self.egui.set_min_width(width);
        self.check();
    }

    pub fn set_max_width(&mut self, width: f32) {
        unsafe { layout_set_most(&mut self.places, true, width) };
        #[cfg(test)]
        self.egui.set_max_width(width);
        self.check();
    }

    pub fn set_width(&mut self, width: f32) {
        self.set_min_width(width);
        self.set_max_width(width);
    }

    pub fn set_min_height(&mut self, height: f32) {
        unsafe { layout_set_least(&mut self.places, false, height) };
        #[cfg(test)]
        self.egui.set_min_height(height);
        self.check();
    }

    pub fn set_height(&mut self, height: f32) {
        self.set_min_height(height);
        unsafe { layout_set_most(&mut self.places, false, height) };
        #[cfg(test)]
        self.egui.set_max_height(height);
        self.check();
    }

    pub fn set_min_size(&mut self, size: Vec2) {
        self.set_min_width(size.x);
        self.set_min_height(size.y);
    }

    pub fn expand_to_include_rect(&mut self, r: Rect) {
        unsafe { layout_include(&mut self.places, area(r)) };
        #[cfg(test)]
        self.egui.expand_to_include_rect(r.into());
        self.check();
    }

    pub fn add_space(&mut self, amount: f32) {
        unsafe { layout_skip(&mut self.places, amount) };
        #[cfg(test)]
        self.egui.add_space(amount);
        self.check();
    }

    /// Between two controls.
    fn gap(&self) -> Point {
        size(self.style.spacing.item_spacing)
    }

    fn take_id(&mut self) -> Id {
        let id = self.next_auto_id();
        self.next_id = self.next_id.wrapping_add(1);
        id
    }

    pub fn next_auto_id(&self) -> Id {
        Id::new(self.next_id)
    }

    /// As if so many controls were there, so that those after them keep their numbers.
    pub fn skip_ahead_auto_ids(&mut self, count: usize) {
        self.next_id = self.next_id.wrapping_add(count as u64);
        #[cfg(test)]
        self.egui.skip_ahead_auto_ids(count);
    }

    /// The next place, for something that is drawn there.
    pub fn allocate_space(&mut self, wanted: Vec2) -> (Id, Rect) {
        let gap = self.gap();
        let r = unsafe {
            let frame = layout_frame(&self.places, size(wanted), gap);
            let r = layout_in(&self.places.way, frame, size(wanted));
            layout_took(&mut self.places, frame, r, gap);
            rect(r)
        };
        #[cfg(test)]
        {
            let egui = Rect::from(self.same().allocate_space(wanted.into()).1);
            assert!((egui.min - r.min).length() < 0.05 && (egui.max - r.max).length() < 0.05, "{egui:?} {r:?}");
        }
        self.check();
        (self.take_id(), r)
    }

    /// Something is at `r`, so the next control comes after it.
    pub fn advance_cursor_after_rect(&mut self, r: Rect) -> Id {
        let (r, gap) = (area(r.round_ui()), self.gap());
        unsafe { layout_took(&mut self.places, r, r, gap) };
        #[cfg(test)]
        self.same().advance_cursor_after_rect(rect(r).into());
        self.check();
        self.take_id()
    }

    //
    // Controls
    //

    /// A control at a place of its own.
    pub fn interact(&self, r: Rect, id: Id, sense: Sense) -> Response {
        crate::c_react::at(self, r, id, sense)
    }

    /// The next place, `size` or more.
    pub fn allocate_at_least(&mut self, size: Vec2, sense: Sense) -> (Rect, Response) {
        let (id, r) = self.allocate_space(size);
        (r, self.interact(r, id, sense))
    }

    /// Exactly that size, in the next place.
    pub fn allocate_exact_size(&mut self, wanted: Vec2, sense: Sense) -> (Rect, Response) {
        let (r, resp) = self.allocate_at_least(wanted, sense);
        (rect(unsafe { layout_align_in(&self.places.way, area(r), size(wanted)) }), resp)
    }

    pub fn allocate_rect(&mut self, r: Rect, sense: Sense) -> Response {
        let id = self.advance_cursor_after_rect(r);
        self.interact(r.round_ui(), id, sense)
    }

    /// Whether the mouse is somewhere in it.
    pub fn has_mouse(&self) -> bool {
        crate::c_react::is_over(self.ctx(), self.unique_id)
    }

    pub fn add(&mut self, w: impl Widget) -> Response {
        w.ui(self)
    }

    pub fn add_enabled(&mut self, enabled: bool, w: impl Widget) -> Response {
        if enabled || !self.enabled {
            return self.add(w);
        }
        let painter = self.painter.clone();
        self.disable();
        let resp = self.add(w);
        self.enabled = true;
        self.painter = painter;
        resp
    }

    /// A control that gets all of `r`.
    pub fn put(&mut self, r: Rect, w: impl Widget) -> Response {
        let all = Layout::centered_and_justified(Direction::TopDown);
        self.allocate_new_ui(UiBuilder::new().max_rect(r).layout(all), |ui| ui.add(w)).inner
    }

    pub fn add_sized(&mut self, size: impl Into<Vec2>, w: impl Widget) -> Response {
        let all = Layout::centered_and_justified(self.layout.main_dir);
        self.with_size(size.into(), all, |ui| ui.add(w)).inner
    }

    //
    // Parts
    //

    pub fn allocate_new_ui<R>(&mut self, of: UiBuilder, add: impl FnOnce(&mut Ui) -> R) -> Done<R> {
        let mut part = self.new_child(of);
        let inner = add(&mut part);
        let (r, id, gap) = (part.min_rect(), part.unique_id, self.gap());
        drop(part);
        unsafe { layout_took(&mut self.places, area(r), area(r), gap) };
        #[cfg(test)]
        {
            // (Around its middle, as egui puts an empty one on a 32nd.)
            self.same().allocate_new_ui(UiBuilder::new().max_rect(Rect::from_center_size(r.center(), Vec2::ZERO)).into(), |ui| ui.expand_to_include_rect(r.into()));
            self.same_number();
        }
        self.check();
        Done { inner, response: self.interact(r, id, Sense::hover()) }
    }

    fn with_size<R>(&mut self, wanted: Vec2, layout: Layout, add: impl FnOnce(&mut Ui) -> R) -> Done<R> {
        let r = unsafe {
            let frame = layout_frame(&self.places, size(wanted), self.gap());
            layout_in(&self.places.way, frame, size(wanted))
        };
        self.allocate_new_ui(UiBuilder::new().max_rect(rect(r)).layout(layout), add)
    }

    fn row<R>(&mut self, wraps: bool, add: impl FnOnce(&mut Ui) -> R) -> Done<R> {
        // (There will be something in it that can be clicked.)
        let size = vec2(self.available_size_before_wrap().x, self.style.spacing.interact_size.y);
        self.with_size(size, Layout::left_to_right(Align::Center).with_main_wrap(wraps), add)
    }

    pub fn horizontal<R>(&mut self, add: impl FnOnce(&mut Ui) -> R) -> Done<R> {
        self.row(false, add)
    }

    pub fn horizontal_wrapped<R>(&mut self, add: impl FnOnce(&mut Ui) -> R) -> Done<R> {
        self.row(true, add)
    }

    pub fn with_layout<R>(&mut self, layout: Layout, add: impl FnOnce(&mut Ui) -> R) -> Done<R> {
        self.allocate_new_ui(UiBuilder::new().layout(layout), add)
    }

    pub fn vertical<R>(&mut self, add: impl FnOnce(&mut Ui) -> R) -> Done<R> {
        self.with_layout(Layout::top_down(Align::Min), add)
    }

    /// A row whose controls are at its top; it may take all that is left.
    pub fn horizontal_top<R>(&mut self, add: impl FnOnce(&mut Ui) -> R) -> Done<R> {
        self.with_size(self.available_size_before_wrap(), Layout::left_to_right(Align::Min), add)
    }

    pub fn vertical_centered<R>(&mut self, add: impl FnOnce(&mut Ui) -> R) -> Done<R> {
        self.with_layout(Layout::top_down(Align::Center), add)
    }

    /// A part that counts as one control.
    pub fn scope_builder<R>(&mut self, of: UiBuilder, add: impl FnOnce(&mut Ui) -> R) -> Done<R> {
        let next = self.next_id;
        let mut part = self.new_child(of);
        self.next_id = next;
        #[cfg(test)]
        self.same_number();
        let inner = add(&mut part);
        let r = part.min_rect();
        let response = crate::c_react::ground(&part, r);
        drop(part);
        self.advance_cursor_after_rect(r);
        Done { inner, response }
    }

    pub fn scope<R>(&mut self, add: impl FnOnce(&mut Ui) -> R) -> Done<R> {
        self.scope_builder(UiBuilder::new(), add)
    }

    pub fn push_id<R>(&mut self, id: impl Hash, add: impl FnOnce(&mut Ui) -> R) -> Done<R> {
        self.scope_builder(UiBuilder::new().id_salt(id), add)
    }

    pub fn add_enabled_ui<R>(&mut self, enabled: bool, add: impl FnOnce(&mut Ui) -> R) -> Done<R> {
        self.scope(|ui| {
            if !enabled {
                ui.disable();
            }
            add(ui)
        })
    }

    pub fn make_persistent_id(&self, id: impl Hash) -> Id {
        self.id.with(&id)
    }

    #[cfg(not(test))]
    fn check(&self) {}
}

impl Drop for Ui {
    fn drop(&mut self) {
        // Now its size is known.
        crate::c_react::ground(self, self.min_rect());
    }
}

/// With the one of egui.
#[cfg(test)]
impl Ui {
    fn check(&self) {
        let one = |ui: &egui::Ui| (ui.min_rect(), ui.max_rect(), ui.cursor(), ui.available_rect_before_wrap(), ui.available_size(), ui.next_widget_position());
        let (a, b) = ((self.min_rect(), self.max_rect(), self.cursor(), self.available_rect_before_wrap(), self.available_size(), self.next_widget_position()), one(&self.egui));
        // (An empty part can be a 64th beside that of egui.)
        let near = |a: Pos2, b: Pos2| (a.x == b.x || (a.x - b.x).abs() < 0.04) && (a.y == b.y || (a.y - b.y).abs() < 0.04);
        let all = [(a.0, b.0), (a.1, b.1), (a.2, b.2), (a.3, b.3)].iter().all(|(a, b)| near(a.min, b.min.into()) && near(a.max, b.max.into()));
        assert!(all && near(a.4.to_pos2(), b.4.to_pos2().into()) && near(a.5, b.5.into()), "{a:?}\n{b:?}");
        assert_eq!((self.id, self.unique_id), (self.egui.id().into(), self.egui.unique_id().into()));
    }

    /// It, with the style that this one has now.
    fn same(&mut self) -> &mut egui::Ui {
        if !self.told.as_ref().is_some_and(|t| Arc::ptr_eq(t, &self.style)) {
            // (While this is kept too, the style is copied before it is changed.)
            self.told = Some(self.style.clone());
            self.style.to_egui(self.egui.style_mut());
        }
        &mut self.egui
    }

    /// One less: what egui counts where this does not.
    fn same_number(&mut self) {
        self.egui.skip_ahead_auto_ids(usize::MAX);
        assert_eq!(self.next_auto_id(), self.egui.next_auto_id().into());
    }

    /// A control of egui, as this one has it.
    pub fn control_of_egui(&self, r: Rect, id: Id, sense: Sense) -> egui::Response {
        let clip = self.clip_rect();
        let of = UiBuilder::new().layer_id(self.layer_id()).max_rect(Rect::from_min_size(Pos2::ZERO, Vec2::ZERO));
        let mut ui = egui::Ui::new((**self.ctx()).clone(), id.with("of egui").into(), if self.enabled { of.into() } else { of.disabled().into() });
        ui.set_clip_rect(clip.into());
        ui.interact(r.into(), id.into(), sense.into())
    }

    /// For rows of a long list, from number `first` on, that each keep their number.
    pub fn within_rows<R>(of: &mut egui::Ui, first: usize, add: impl FnOnce(&mut Ui) -> R) -> R {
        of.skip_ahead_auto_ids(0usize.wrapping_sub(first));
        Ui::within(of, |ui| {
            ui.skip_ahead_auto_ids(first);
            add(ui)
        })
    }

    /// In the next place of one of egui.
    pub fn within<R>(of: &mut egui::Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
        let egui = of.new_child(egui::UiBuilder::new());
        let (used, room, next) = (egui.min_rect(), egui.max_rect(), egui.cursor());
        let layout = Layout::from(*egui.layout());
        let mut ui = Ui {
            id: egui.id().into(),
            unique_id: egui.unique_id().into(),
            next_id: egui.unique_id().value().wrapping_add(1),
            painter: Painter::of(egui.painter()),
            style: Style::of_egui(egui.style()).into(),
            layout,
            places: Places { way: way(&layout), used: area(used.into()), room: area(room.into()), next: area(next.into()) },
            enabled: egui.is_enabled(),
            measures: egui.is_sizing_pass(),
            egui,
            told: None,
        };
        ui.check();
        let out = add(&mut ui);
        let r = ui.min_rect();
        drop(ui);
        of.advance_cursor_after_rect(r.into());
        out
    }

    /// Something of egui in it.
    pub fn egui<R>(&mut self, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
        let (enabled, clip) = (self.enabled, self.clip_rect());
        let ui = self.same();
        ui.set_clip_rect(clip.into());
        let mut out = None;
        // (That makes it enabled again.)
        ui.add_enabled(enabled, |ui: &mut egui::Ui| {
            out = Some(add(ui));
            ui.response()
        });
        let (used, room, next) = (ui.min_rect(), ui.max_rect(), ui.cursor());
        self.places = Places { used: area(used.into()), room: area(room.into()), next: area(next.into()), ..self.places };
        let now = self.egui.next_auto_id();
        self.next_id = (0..100_000).map(|n| self.next_id.wrapping_add(n)).find(|n| Id::new(*n) == now.into()).expect("more controls than that");
        out.unwrap()
    }
}

/// A window with a panel of egui.
#[cfg(test)]
pub fn panel<R>(ctx: &Context, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::CentralPanel::default().show(ctx, |ui| Ui::within(ui, add)).inner
}

/// The same, without an edge.
#[cfg(test)]
pub fn bare_panel<R>(ctx: &Context, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| Ui::within(ui, add)).inner
}

/// A control of egui.
#[cfg(test)]
pub struct Old<W>(pub W);

#[cfg(test)]
impl<W: egui::Widget> Widget for Old<W> {
    fn ui(self, ui: &mut Ui) -> Response {
        ui.egui(|ui| ui.add(self.0)).into()
    }
}

/// Only the tests use these.
#[cfg(test)]
impl Ui {
    pub fn of_egui(&self) -> &egui::Ui {
        &self.egui
    }

    pub fn allocate_ui<R>(&mut self, size: Vec2, add: impl FnOnce(&mut Ui) -> R) -> Done<R> {
        self.with_size(size, self.layout, add)
    }

    pub fn vertical_centered_justified<R>(&mut self, add: impl FnOnce(&mut Ui) -> R) -> Done<R> {
        self.with_layout(Layout::top_down(Align::Center).with_cross_justify(true), add)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    /// Anything that changes where things go, in parts of parts. Every step compares with egui (`check`).
    fn fill(ui: &mut Ui, rng: &mut StdRng, depth: u32, done: &mut [usize; 16]) {
        for _ in 0..rng.gen_range(1..7) {
            let size = vec2(rng.gen_range(0..90) as f32 * 0.75, rng.gen_range(0..40) as f32 * 0.5);
            let side = |rng: &mut StdRng| rng.gen_range(0..300) as f32 * 0.7;
            let n = rng.gen_range(if depth < 3 { 0..16 } else { 0..8 });
            done[n] += 1;
            match n {
                0 | 1 => _ = ui.allocate_exact_size(size, Sense::click()),
                2 => ui.add_space(size.y - 3.0),
                3 => ui.set_width(side(rng)),
                4 => ui.set_min_size(vec2(side(rng), size.y)),
                // (Whole numbers: a part that is not on the 32nds of egui is rounded on its side of the comparison.)
                5 => ui.spacing_mut().item_spacing = (size * 0.1).round(),
                6 => _ = ui.advance_cursor_after_rect(Rect::from_min_size(ui.cursor().min, size)),
                7 => ui.set_height(side(rng)),
                8 => _ = ui.horizontal(|ui| fill(ui, rng, depth + 1, done)),
                9 => _ = ui.horizontal_wrapped(|ui| fill(ui, rng, depth + 1, done)),
                10 => _ = ui.vertical_centered(|ui| fill(ui, rng, depth + 1, done)),
                11 => {
                    let align = [Align::Min, Align::Center, Align::Max][rng.gen_range(0..3)];
                    let layout = if rng.gen() { Layout::top_down(align) } else { Layout::left_to_right(align) };
                    ui.with_layout(layout.with_cross_justify(rng.gen()), |ui| fill(ui, rng, depth + 1, done));
                }
                12 => _ = ui.add_enabled_ui(rng.gen(), |ui| fill(ui, rng, depth + 1, done)),
                13 => {
                    let r = Rect::from_min_size(pos2(side(rng), side(rng)), size);
                    ui.put(r, |ui: &mut Ui| ui.allocate_exact_size(size * 0.5, Sense::hover()).1);
                }
                14 => _ = ui.add_sized(size, |ui: &mut Ui| ui.allocate_at_least(size * 0.8, Sense::click()).1),
                _ => {
                    let of = UiBuilder::new().max_rect(Rect::from_min_size(pos2(side(rng), side(rng)), size));
                    let of = if rng.gen() { of.sizing_pass().invisible() } else { of };
                    fill(&mut ui.new_child(of), rng, depth + 1, done);
                }
            }
        }
    }

    #[test]
    fn same_places_as_egui() {
        let mut done = [0; 16];
        for seed in 0..1500 {
            let rng = &mut StdRng::seed_from_u64(seed);
            let ctx = Context::default();
            for _ in 0..2 {
                let _ = ctx.run(crate::gui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0))), ..Default::default() }, |ctx| {
                    let mut ui = Ui::new(ctx.clone(), Id::new("all"), UiBuilder::new());
                    fill(&mut ui, rng, 0, &mut done);
                });
            }
        }
        assert!(done.iter().all(|n| *n > 300), "{done:?}");
    }
}
