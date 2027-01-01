//! Lists and pages that are scrolled. How they move and their bar are from the C library (c/ui/area.h); this shows
//! the content and passes the mouse on.

use crate::wake::Again as _;
use crate::input::Seen as _;
use crate::keep::Keep as _;
use crate::c_controls::{area, with_mesh, Area, Paint};
use crate::gui::{Color32, Id, Pos2, Rangef, Rect, Sense, UiBuilder, UiKind, UiStackInfo, Vec2};
use crate::context::Context;
use crate::ui::Ui;
use std::ops::Range;

#[cfg(test)]
mod tests;

/// See struct area.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct Moves {
    at: f32,
    speed: f32,
    moving: bool,
    to: f32,
    starts: f64,
    ends: f64,
    holding: bool,
    held: f32,
    barred: bool,
    large: bool,
}

#[repr(C)]
struct Hand {
    dragged: bool,
    let_go: bool,
    moved: f32,
    speed: f32,
    now: f64,
    passed: f32,
}

#[repr(C)]
struct Rows {
    first: u32,
    end: u32,
}

#[repr(C)]
struct Along {
    from: f32,
    until: f32,
    shown: f32,
    all: f32,
    least: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Span {
    from: f32,
    until: f32,
}

#[repr(C)]
struct Look {
    floats: bool,
    width: f32,
    before: f32,
    after: f32,
}

#[repr(C)]
struct Place {
    content: f32,
    edge: f32,
    visible: f32,
    there: f32,
    wide: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Colors {
    ground: Color32,
    handle: Color32,
}

extern "C" {
    fn area_go(a: *mut Moves, h: *const Hand) -> bool;
    fn area_rows_shown(at: f32, shown: f32, height: f32, gap: f32, count: u32) -> Rows;
    fn area_reveal(a: *mut Moves, start: f32, end: f32, from: f32, until: f32, gap: f32, now: f64) -> bool;
    fn area_wheel(a: *mut Moves, turned: f32, room: f32) -> bool;
    fn area_handle_place(a: *const Moves, b: *const Along) -> Span;
    fn area_pull(a: *mut Moves, b: *const Along, mouse: f32);
    fn area_release(a: *mut Moves);
    fn area_limit(a: *mut Moves, room: f32);
    fn area_bar_use(k: *const Look) -> f32;
    fn area_bar_across(k: *const Look, l: *const Place) -> Span;
    fn area_bar_shown(k: *const Look, c: Colors, used: bool, under: bool, near: f32) -> Colors;
    fn area_bar_draw(p: *const Paint, r: Area, handle: Area, radius: f32, ground: Color32, color: Color32);
}

// SAFETY, for all calls of C here: what they are given lives until they return, and any numbers will do.

#[derive(Clone, Copy, PartialEq)]
enum Bar {
    WhenNeeded,
    Always,
    Never,
}

pub struct ScrollArea {
    /// The direction that it is scrolled in: 0 is across, 1 is down.
    d: usize,
    salt: Id,
    most: f32,
    shrinks: [bool; 2],
    bar: Bar,
    at: Option<f32>,
}

pub struct Shown<R> {
    pub inner: R,
    /// Where the content shows.
    pub inner_rect: Rect,
    pub content_size: Vec2,
    /// How far it is scrolled.
    pub at: f32,
}

/// What has to show, for the area around it.
type Target = [Option<Rangef>; 2];

fn target_id() -> Id {
    Id::new("scroll_target")
}

fn take_target(ctx: &Context) -> Target {
    let pass = ctx.cumulative_pass_nr();
    match ctx.kept(|d| d.take::<(u64, Target)>(target_id())) {
        Some((at, target)) if at == pass => target,
        _ => [None; 2],
    }
}

fn set_target(ctx: &Context, target: Target) {
    let pass = ctx.cumulative_pass_nr();
    ctx.kept(|d| d.set(target_id(), (pass, target)));
}

/// The area around this scrolls until `r` shows.
pub fn reveal(ui: &Ui, r: Rect) {
    set_target(ui.ctx(), [Some(r.x_range()), Some(r.y_range())]);
}

/// How far the area with this id is scrolled, if it was shown before.
pub fn scrolled(ctx: &Context, id: Id) -> Option<f32> {
    ctx.kept(|d| d.get::<Moves>(id)).map(|a| a.at)
}

fn look(ui: &Ui) -> Look {
    let s = &ui.spacing().scroll;
    Look { floats: s.floating, width: s.bar_width, before: s.bar_inner_margin, after: s.bar_outer_margin }
}

impl ScrollArea {
    fn new(d: usize) -> ScrollArea {
        ScrollArea { d, salt: Id::new("scroll_area"), most: f32::INFINITY, shrinks: [true; 2], bar: Bar::WhenNeeded, at: None }
    }

    pub fn vertical() -> ScrollArea {
        ScrollArea::new(1)
    }

    pub fn horizontal() -> ScrollArea {
        ScrollArea::new(0)
    }

    pub fn id_salt(mut self, salt: impl std::hash::Hash) -> Self {
        self.salt = Id::new(salt);
        self
    }

    pub fn max_height(mut self, most: f32) -> Self {
        self.most = most;
        self
    }

    /// Whether it is no larger than its content, across and down.
    pub fn auto_shrink(mut self, shrinks: [bool; 2]) -> Self {
        self.shrinks = shrinks;
        self
    }

    pub fn always_bar(mut self) -> Self {
        self.bar = Bar::Always;
        self
    }

    pub fn no_bar(mut self) -> Self {
        self.bar = Bar::Never;
        self
    }

    /// Scrolls it to there, at once.
    pub fn scroll_to(mut self, at: f32) -> Self {
        self.at = Some(at);
        self
    }

    /// Only shows the rows that can be seen; all are as high.
    pub fn show_rows<R>(self, ui: &mut Ui, height: f32, count: usize, add: impl FnOnce(&mut Ui, Range<usize>) -> R) -> Shown<R> {
        let gap = ui.spacing().item_spacing.y;
        self.show_part(ui, |ui, at, shown| {
            ui.set_height(((height + gap) * count as f32 - gap).max(0.0));
            let rows = unsafe { area_rows_shown(at, shown, height, gap, count as u32) };
            let top = |row: u32| ui.max_rect().top() + row as f32 * (height + gap);
            let r = Rect::from_x_y_ranges(ui.max_rect().x_range(), top(rows.first)..=top(rows.end));
            ui.allocate_new_ui(UiBuilder::new().max_rect(r), |ui| {
                // The ids of what is in a row stay the same.
                ui.skip_ahead_auto_ids(rows.first as usize);
                add(ui, rows.first as usize..rows.end as usize)
            })
            .inner
        })
    }

    pub fn show<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> Shown<R> {
        self.show_part(ui, |ui, _, _| add(ui))
    }

    /// `add` gets how far it is scrolled and how much shows.
    fn show_part<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui, f32, f32) -> R) -> Shown<R> {
        let (d, other) = (self.d, 1 - self.d);
        let ctx = ui.ctx().clone();
        let id = ui.make_persistent_id(self.salt);
        let look = look(ui);
        let enabled = ui.is_enabled();
        let (mut a, before): (Moves, Option<Rect>) = (ctx.kept(|m| m.get(id)).unwrap_or_default(), ctx.kept(|m| m.get(id.with("shown"))));
        a.at = self.at.unwrap_or(a.at);

        // The place of the bar goes from that of the content.
        let mut there = crate::wake::on_its_way(&ctx, id.with("bar"), match self.bar {
            Bar::Never => false,
            Bar::WhenNeeded => a.barred,
            Bar::Always => true,
        });
        let mut bar_use = Vec2::ZERO;
        bar_use[other] = there * unsafe { area_bar_use(&look) };
        let outer = ui.available_rect_before_wrap();
        let mut room = outer.size();
        room[d] = room[d].min(self.most);
        room -= bar_use;
        room[d] = room[d].max(64.0);
        let shown = Rect::from_min_size(outer.min, room);

        // Dragging the content is only for what nothing in it takes, so that is asked for first.
        let (now, passed, moved) = ui.seen(|i| (i.time, i.stable_dt.min(0.1), i.pointer.delta()));
        let mut hand = Hand { dragged: false, let_go: false, moved: moved[d], speed: 0.0, now, passed };
        let start = a.at;
        if let Some(r) = before.filter(|_| enabled && a.large) {
            let resp = crate::c_react::at(ui, r, id.with("area"), Sense::drag() - Sense::FOCUSABLE);
            hand.dragged = resp.dragged();
            hand.let_go = resp.drag_stopped();
            hand.speed = ui.seen(|i| i.pointer.velocity())[d];
        }
        if unsafe { area_go(&mut a, &hand) } {
            ctx.again();
        }

        let mut at = shown.min;
        at[d] -= start;
        let mut inner = ui.new_child(UiBuilder::new().ui_stack_info(UiStackInfo::new(UiKind::ScrollArea)).max_rect(Rect::from_min_size(at, room)));
        let mut clip = ui.clip_rect();
        let margin = ui.visuals().clip_rect_margin;
        clip.min[d] = shown.min[d] - margin;
        clip.max[d] = shown.max[d] + margin;
        clip.max[other] -= bar_use[other];
        inner.set_clip_rect(clip.intersect(ui.clip_rect()));

        let around = take_target(&ctx);
        let result = add(&mut inner, start, room[d]);
        let size = inner.min_size();
        if let Some(t) = take_target(&ctx)[d] {
            let (clip, gap) = (inner.clip_rect(), inner.spacing().item_spacing[d]);
            if unsafe { area_reveal(&mut a, t.min, t.max, clip.min[d], clip.max[d], gap, now) } {
                ctx.again();
            }
        }
        if around.iter().any(Option::is_some) {
            set_target(&ctx, around);
        }

        // As large as the content.
        room[d] = if self.shrinks[d] { room[d].min(size[d]) } else { room[d] };
        room[other] = if self.shrinks[other] { size[other] } else { room[other].max(size[other]) };
        let shown = Rect::from_min_size(shown.min, room);
        let outer = Rect::from_min_size(shown.min, room + bar_use);
        let free = size[d] - room[d];
        a.large = free > 0.0;
        let under = crate::c_layers::mouse_in(ui, outer);
        if enabled && under {
            let turned = ctx.seen(|i| i.smooth_scroll_delta[d]);
            if unsafe { area_wheel(&mut a, turned, free) } {
                // Otherwise one around it would take it too.
                ctx.seen_mut(|i| i.smooth_scroll_delta[d] = 0.0);
            }
        }

        let barred = match self.bar {
            Bar::Never => false,
            Bar::WhenNeeded => a.large,
            Bar::Always => true,
        };
        if barred && there <= 0.0 {
            there = crate::wake::on_its_way(&ctx, id.with("bar"), true);
        }
        if there > 0.0 {
            let along = Along { from: shown.min[d], until: shown.max[d], shown: room[d], all: size[d], least: ui.spacing().scroll.handle_min_length };
            self.bar(ui, id, &mut a, &look, &along, [shown, outer], there, under);
        } else {
            unsafe { area_release(&mut a) };
        }
        unsafe { area_limit(&mut a, free) };
        ui.advance_cursor_after_rect(outer);
        if barred != a.barred {
            ctx.again();
        }
        a.barred = barred;
        ctx.kept(|m| {
            m.set(id, a);
            m.set(id.with("shown"), shown);
        });
        Shown { inner: result, inner_rect: shown, content_size: size, at: a.at }
    }

    #[allow(clippy::too_many_arguments)]
    fn bar(&self, ui: &Ui, id: Id, a: &mut Moves, look: &Look, along: &Along, [shown, outer]: [Rect; 2], there: f32, under: bool) {
        let (d, other) = (self.d, 1 - self.d);
        let ctx = ui.ctx();
        let rect = |x: Span, y: Span| {
            let (mut min, mut max) = (Pos2::ZERO, Pos2::ZERO);
            (min[d], max[d], min[other], max[other]) = (x.from, x.until, y.from, y.until);
            Rect::from_min_max(min, max)
        };
        let used_id = id.with("bar_used");
        let mut wide = 1.0;
        if look.floats {
            let mut r = outer;
            r.min[other] = outer.max[other] - there * look.after - look.width;
            let near = under && crate::c_layers::mouse_in(ui, r) || ctx.kept(|m| m.get(used_id)).unwrap_or(false);
            wide = crate::wake::on_its_way(ctx, id.with("bar_wide"), near);
        }
        let place = Place { content: shown.max[other], edge: outer.max[other], visible: ui.clip_rect().max[other], there, wide };
        let across = unsafe { area_bar_across(look, &place) };
        let r = rect(Span { from: along.from, until: along.until }, across);
        let enabled = ui.is_enabled();
        let resp = crate::c_react::at(ui, r, id.with("bar_itself"), if enabled { Sense::click_and_drag() - Sense::FOCUSABLE } else { Sense::hover() });
        let used = resp.hovered() || resp.dragged();
        ctx.kept(|m| m.set(used_id, used));
        match resp.interact_pointer_pos() {
            Some(mouse) => unsafe { area_pull(a, along, mouse[d]) },
            None => unsafe { area_release(a) },
        }
        unsafe { area_limit(a, along.all - along.shown) };
        if !ui.is_rect_visible(r) {
            return;
        }

        let handle = rect(unsafe { area_handle_place(a, along) }, across);
        let v = &ui.visuals().widgets;
        let over = resp.hovered() && ctx.seen(|i| i.pointer.latest_pos()).is_some_and(|p| handle.contains(p));
        let v = if enabled && resp.is_pointer_button_down_on() {
            &v.active
        } else if enabled && over {
            &v.hovered
        } else {
            &v.inactive
        };
        let near = if look.floats && !used { crate::wake::on_its_way(ctx, id.with("bar_near"), under) } else { 1.0 };
        let handle_color = if ui.spacing().scroll.foreground_color { v.fg_stroke.color } else { v.bg_fill };
        let c = unsafe { area_bar_shown(look, Colors { ground: ui.visuals().extreme_bg_color, handle: handle_color }, used, under, near) };
        let mesh = with_mesh(ctx.pixels_per_point(), |p| unsafe { area_bar_draw(&p, area(r), area(handle), v.corner_radius.ne.into(), c.ground, c.handle) }).0;
        ui.painter().mesh(mesh);
    }
}
