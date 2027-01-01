//! Fields to type in, and those for numbers: the text, the cursor, undo and what shows, from the C library (c/ui/field.h and
//! c/ui/number.h). egui still says which field has the keyboard.

use crate::input::Seen as _;
use crate::keep::Keep as _;
use crate::c_button::Button;
use crate::c_controls::{self, with_mesh, Area, Face, Faces, Paint, Point};
use crate::c_react;
use crate::c_text::{self, Line, RawField, Texts};
use egui::{self, pos2, response::Flags, vec2, Align, Align2, Color32, Context, CursorIcon, Event, EventFilter, FontId, FontSelection, Id, ImeEvent, Key, Margin, Modifiers, Rect, Response, Sense, Ui, Vec2, ViewportId};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Debug)]
struct Span {
    cursor: usize,
    other: usize,
}

#[repr(C)]
struct Look {
    room: Area,
    size: Point,
    across: u32,
    down: u32,
    open: bool,
    grows: bool,
}

#[repr(C)]
struct View {
    at: Point,
    cursor: f32,
    from: f32,
    to: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Number {
    least: f64,
    most: f64,
    speed: f64,
    pixel: f64,
    decimals: i32,
    most_decimals: i32,
}

// enum field_press
const PRESS: u32 = 0;
const EXTEND: u32 = 1;
const DRAG: u32 = 2;
const WORD: u32 = 3;
const ALL: u32 = 4;

// enum field_key
const LEFT: u32 = 0;
const RIGHT: u32 = 1;
const START: u32 = 2;
const END: u32 = 3;
const BACKSPACE: u32 = 4;
const DELETE: u32 = 5;
const CUT: u32 = 6;
const SELECT_ALL: u32 = 7;
const BACK_LETTER: u32 = 8;
const BACK_WORD: u32 = 9;
const TO_START: u32 = 10;
const TO_END: u32 = 11;
const UNDO: u32 = 12;
const REDO: u32 = 13;

extern "C" {
    fn field_new() -> *mut RawField;
    fn field_free(f: *mut RawField);
    fn field_begin(f: *mut RawField, s: *const u8, length: usize, limit: usize) -> bool;
    fn field_text(f: *const RawField, length: *mut usize) -> *const u8;
    fn field_selected(f: *mut RawField, length: *mut usize) -> *const u8;
    fn field_select(f: *mut RawField, from: usize, to: usize);
    fn field_point(f: *mut RawField, x: f32, how: u32);
    fn field_open(f: *mut RawField, time: f64);
    fn field_key(f: *mut RawField, key: u32, word: bool, shift: bool) -> bool;
    fn field_type(f: *mut RawField, s: *const u8, length: usize) -> bool;
    fn field_compose(f: *mut RawField, s: *const u8, length: usize) -> bool;
    fn field_leave(f: *mut RawField);
    fn field_end(f: *mut RawField, time: f64);
    fn field_place(f: *mut RawField, look: *const Look) -> View;
    fn field_span(f: *const RawField) -> Span;
    fn paint_gradient(p: *const Paint, r: Area, top: Color32, bottom: Color32);
    fn paint_straight(p: *const Paint, a: Point, b: Point, width: f32, color: Color32);
    fn number_whole(least: f64, most: f64, pixel: f64) -> Number;
    fn number_with(least: f64, most: f64, speed: f64, decimals: i32, pixel: f64) -> Number;
    fn number_inside(n: *const Number, value: f64) -> f64;
    fn number_text(n: *const Number, value: f64, text: *mut u8) -> usize;
    fn number_step(n: *const Number, value: f64, steps: i32) -> f64;
    fn number_read(n: *const Number, s: *const u8, length: usize, value: *mut f64) -> bool;
    fn number_slow(n: *mut Number);
    fn number_drag(n: *const Number, exact: *mut f64, moved: f32) -> f64;
}

// SAFETY, for all calls of C here: what they get lives until they return, a field until `State` is dropped, and the texts
// that they give are UTF-8 and are copied at once.

/// A field from one picture to the next.
struct State {
    raw: *mut RawField,
    window: ViewportId,
    /// The number of the last picture that it was in.
    seen: u64,
    /// When the cursor moved, or something was typed.
    touched: f64,
    /// What is typed goes in it.
    open: bool,
    /// Pictures in which the arrow keys may still move the keyboard to a neighbour.
    unsure: u8,
    /// An arrow key came in such a picture.
    back: bool,
}

unsafe impl Send for State {}

impl Drop for State {
    fn drop(&mut self) {
        unsafe { field_free(self.raw) }
    }
}

type States = Arc<Mutex<HashMap<Id, State>>>;

fn states(ctx: &Context) -> States {
    ctx.kept(|d| d.get_or::<States>(Id::new("c_field"), Default::default).clone())
}

/// Something with this id is a field to type in, and shows.
pub fn is_field(ctx: &Context, id: Id) -> bool {
    states(ctx).lock().unwrap().get(&id).is_some_and(|s| ctx.cumulative_pass_nr_for(s.window).saturating_sub(s.seen) <= 1)
}

/// Works with the field `id`, a new one if it was not in the picture before this one: what was typed and undone in a dialog
/// is not for the next time that it opens.
fn with<R>(ctx: &Context, id: Id, f: impl FnOnce(&mut State) -> R) -> R {
    let (window, picture) = (ctx.viewport_id(), ctx.cumulative_pass_nr());
    let all = states(ctx);
    let mut all = all.lock().unwrap();
    if !all.get(&id).is_some_and(|s| s.window == window && picture.saturating_sub(s.seen) <= 1) {
        all.retain(|_, s| ctx.cumulative_pass_nr_for(s.window).saturating_sub(s.seen) <= 1);
        let raw = unsafe { field_new() };
        assert!(!raw.is_null(), "no memory for a field");
        all.insert(id, State { raw, window, seen: picture, touched: 0.0, open: false, unsure: 0, back: false });
    }
    let s = all.get_mut(&id).unwrap();
    s.seen = picture;
    f(s)
}

/// Copies a text that C gives.
fn text_of(get: impl FnOnce(*mut usize) -> *const u8) -> String {
    let mut length = 0;
    let s = get(&mut length);
    unsafe { String::from_utf8_lossy(std::slice::from_raw_parts(s, length)).into_owned() }
}

/// What `event` does to the field `f`; whether its text changed. None: it gives up the keyboard.
fn event(ctx: &Context, f: *mut RawField, event: &Event) -> Option<bool> {
    let key = |k| unsafe { field_key(f, k, false, false) };
    let copy = || {
        let s = text_of(|n| unsafe { field_selected(f, n) });
        if !s.is_empty() {
            ctx.copy_text(s);
        }
    };
    // (Enter comes as a key.)
    let line_break = |s: &str| s == "\n" || s == "\r";
    Some(match event {
        Event::Copy => {
            copy();
            false
        }
        Event::Cut => {
            copy();
            key(CUT)
        }
        Event::Paste(s) if !s.is_empty() => unsafe { field_type(f, s.as_ptr(), s.len()) },
        Event::Text(s) if !s.is_empty() && !line_break(s) => unsafe { field_type(f, s.as_ptr(), s.len()) },
        Event::Ime(ImeEvent::Preedit(s)) if !line_break(s) => unsafe { field_compose(f, s.as_ptr(), s.len()) },
        Event::Ime(ImeEvent::Commit(s)) if !line_break(s) => unsafe { field_type(f, s.as_ptr(), s.len()) },
        Event::Key { key: Key::Enter, pressed: true, modifiers, .. } if crate::input::matches(*modifiers, Modifiers::NONE) => return None,
        Event::Key { key: k, pressed: true, modifiers: m, .. } => {
            let word = m.alt || m.ctrl;
            let moved = |k| unsafe { field_key(f, k, word, m.shift) };
            match k {
                Key::ArrowLeft => moved(LEFT),
                Key::ArrowRight => moved(RIGHT),
                Key::ArrowUp | Key::Home => moved(START),
                Key::ArrowDown | Key::End => moved(END),
                Key::Backspace => moved(BACKSPACE),
                Key::Delete => moved(DELETE),
                Key::A if m.command => key(SELECT_ALL),
                Key::Z if m.command && !m.shift => key(UNDO),
                Key::Y | Key::Z if m.command => key(REDO),
                Key::H if m.ctrl => key(BACK_LETTER),
                Key::W if m.ctrl => key(BACK_WORD),
                Key::U if m.ctrl => key(TO_START),
                Key::K if m.ctrl => key(TO_END),
                _ => false,
            }
        }
        _ => false,
    })
}

/// A field of one line. The names are those of egui's `TextEdit`.
pub struct TextField<'a> {
    text: &'a mut String,
    hint: String,
    hint_color: Option<Color32>,
    hint_size: Option<f32>,
    id: Option<Id>,
    font: Option<FontId>,
    color: Option<Color32>,
    frame: bool,
    margin: Margin,
    interactive: bool,
    width: Option<f32>,
    min_size: Vec2,
    align: Align2,
    grows: bool,
    limit: usize,
    all: bool,
}

impl<'a> TextField<'a> {
    pub fn new(text: &'a mut String) -> TextField<'a> {
        TextField { text, hint: String::new(), hint_color: None, hint_size: None, id: None, font: None, color: None, frame: true, margin: Margin::symmetric(4, 2), interactive: true, width: None, min_size: Vec2::ZERO, align: Align2::LEFT_TOP, grows: false, limit: 0, all: false }
    }

    /// Shows while the field is empty.
    pub fn hint_text(mut self, text: impl Into<String>) -> Self {
        self.hint = text.into();
        self
    }

    pub fn hint_look(mut self, color: Color32, size: Option<f32>) -> Self {
        (self.hint_color, self.hint_size) = (Some(color), size);
        self
    }

    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    pub fn font(mut self, font: FontId) -> Self {
        self.font = Some(font);
        self
    }

    pub fn text_color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    pub fn frame(mut self, frame: bool) -> Self {
        self.frame = frame;
        self
    }

    pub fn margin(mut self, margin: impl Into<Margin>) -> Self {
        self.margin = margin.into();
        self
    }

    pub fn interactive(mut self, interactive: bool) -> Self {
        self.interactive = interactive;
        self
    }

    pub fn desired_width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn horizontal_align(mut self, align: Align) -> Self {
        self.align.0[0] = align;
        self
    }

    pub fn vertical_align(mut self, align: Align) -> Self {
        self.align.0[1] = align;
        self
    }

    /// The most letters that can be typed.
    pub fn char_limit(mut self, limit: usize) -> Self {
        self.limit = limit;
        self
    }

    /// All of it is selected as the field is opened, so that typing replaces it.
    pub fn select_all(mut self) -> Self {
        self.all = true;
        self
    }

    fn show(self, ui: &mut Ui) -> Response {
        let ctx = ui.ctx().clone();
        let background = ui.painter().add(egui::Shape::Noop);
        let font = self.font.unwrap_or_else(|| FontSelection::default().resolve(ui.style()));
        let v = ui.visuals();
        let color = self.color.or(v.override_text_color).unwrap_or_else(|| v.widgets.inactive.text_color());
        let shown = if self.grows { self.text.as_str() } else { "" };
        let least = Line::new(&ctx, shown, font.clone(), color, 0.0, 0.0).size();
        let line = c_text::line_height(&ctx, &font);
        let room = (ui.available_width() - self.margin.sum().x).max(24.0);
        let width = self.width.unwrap_or(ui.spacing().text_edit_width);
        let wanted = if ui.layout().horizontal_justify() { room } else { width.min(room) };
        let size = (vec2(wanted.max(least.x), least.y.max(line)) + self.margin.sum()).max(self.min_size);
        let (auto_id, outer) = ui.allocate_space(size);
        let rect = outer - self.margin;
        let id = self.id.unwrap_or(auto_id);
        // The arrow keys belong to the field only after a picture with the keyboard: until then egui gives it to a neighbour.
        if with(&ctx, id, |s| std::mem::take(&mut s.back)) && crate::focus::now(&ctx).is_some_and(|f| f != id) {
            crate::focus::ask(&ctx, id);
            with(&ctx, id, |s| s.unsure = 2);
        }

        let sense = if self.interactive { Sense::click_and_drag() } else { Sense::hover() };
        let mut resp = c_react::at(ui, outer, id, sense);
        resp.intrinsic_size = Some(vec2(width, size.y));
        // (The space bar is for the text.)
        resp.flags -= Flags::FAKE_PRIMARY_CLICKED;
        let time = ctx.seen(|i| i.time);
        let before = self.text.clone();
        let has_keys = || self.interactive && crate::focus::has(&ctx, id);

        let (view, size, moved, touched) = with(&ctx, id, |s| {
            let f = s.raw;
            unsafe { field_begin(f, self.text.as_ptr(), self.text.len(), self.limit) };
            let mut size = c_text::measure_field(&ctx, f, &font);

            // The mouse.
            let start = unsafe { field_span(f) };
            if self.interactive {
                if resp.hovered() {
                    ctx.output_mut(|o| o.mutable_text_under_cursor = true);
                    ctx.set_cursor_icon(CursorIcon::Text);
                }
                let (pressed, shift) = ctx.seen(|i| (i.pointer.any_pressed(), i.modifiers.shift));
                let how = if resp.double_clicked() {
                    Some(WORD)
                } else if resp.triple_clicked() {
                    Some(ALL)
                } else if resp.hovered() && pressed {
                    Some(if shift { EXTEND } else { PRESS })
                } else {
                    resp.dragged().then_some(DRAG)
                };
                if let (Some(how), Some(at)) = (how, ctx.seen(|i| i.pointer.interact_pos())) {
                    unsafe { field_point(f, at.x - rect.min.x, how) };
                }
                if how.is_some() || resp.clicked() {
                    crate::focus::ask(&ctx, id);
                    s.touched = time;
                }
            }

            // The keyboard.
            if has_keys() {
                let filter = EventFilter { horizontal_arrows: true, vertical_arrows: true, tab: false, escape: false };
                crate::focus::keep(&ctx, id, crate::focus::SIDEWAYS | crate::focus::UPRIGHT);
                unsafe { field_open(f, time) };
                if self.all && !s.open {
                    unsafe { field_select(f, 0, self.text.chars().count()) };
                }
                if !s.open {
                    s.unsure = 2;
                }
                s.open = true;
                let mut changed = false;
                for e in &ctx.seen(|i| i.filtered_events(&filter)) {
                    match event(&ctx, f, e) {
                        Some(c) => changed |= c,
                        None => {
                            crate::focus::leave(&ctx, id);
                            break;
                        }
                    }
                }
                unsafe { field_end(f, time) };
                if changed {
                    *self.text = text_of(|n| unsafe { field_text(f, n) });
                    if *self.text != before {
                        resp.mark_changed();
                    }
                    size = c_text::measure_field(&ctx, f, &font);
                }
            }
            if !has_keys() {
                unsafe { field_leave(f) };
                s.open = false;
            }

            if has_keys() && s.unsure > 0 {
                s.unsure -= 1;
                s.back = arrow_pressed(&ctx);
            }
            let moved = resp.changed() || unsafe { field_span(f) } != start;
            if moved {
                s.touched = time;
            }
            let place = |a: Align| match a {
                Align::Min => 0,
                Align::Center => 1,
                Align::Max => 2,
            };
            let look = Look { room: c_controls::area(rect), size: Point { x: size.x, y: size.y }, across: place(self.align.x()), down: place(self.align.y()), open: has_keys(), grows: self.grows };
            let view = unsafe { field_place(f, &look) };
            let painter = ui.painter_at(rect.expand(1.0));
            if ui.is_rect_visible(rect) {
                // It moves to whole pixels with the letters.
                let scale = ctx.pixels_per_point();
                let (x, y) = ((view.at.x * scale).round() / scale - view.at.x, (view.at.y * scale).round() / scale);
                let selection = Area { x0: view.from + x, y0: y, x1: view.to + x, y1: y + size.y };
                if look.open && view.to > view.from {
                    let fill = ui.visuals().selection.bg_fill;
                    painter.add(egui::Shape::mesh(with_mesh(ctx.pixels_per_point(), |p| unsafe { paint_gradient(&p, selection, fill, fill) }).0));
                }
                crate::contrast::note(&painter, Rect::from_min_size(pos2(view.at.x, view.at.y), size), color, self.text);
                c_text::draw_field(&painter, f, &font, color, pos2(view.at.x, view.at.y));
            }
            (view, size, moved, s.touched)
        });

        // What was just typed made it longer.
        let more = size - rect.size();
        if self.grows && more.max_elem() > 0.0 {
            ui.allocate_rect(Rect::from_min_size(outer.max, more), Sense::hover());
        }

        let open = has_keys();
        if ui.is_rect_visible(rect) {
            let painter = ui.painter_at(rect.expand(1.0));
            if self.text.is_empty() && !self.hint.is_empty() {
                let font = FontId { size: self.hint_size.unwrap_or(font.size), ..font };
                let hint = painter.measure(self.hint, font, self.hint_color.or(ui.visuals().override_text_color).unwrap_or(ui.visuals().weak_text_color()));
                let at = self.align.align_size_within_rect(hint.size(), rect).intersect(rect).min;
                painter.put(at, &hint);
            }
            if open {
                // A little more than the line.
                let cursor = Rect::from_min_max(pos2(view.cursor, view.at.y), pos2(view.cursor, view.at.y + size.y.max(line))).expand(1.5);
                if moved {
                    crate::c_area::reveal(ui, cursor + self.margin);
                }
                if ctx.seen(|i| i.focused) {
                    draw_cursor(ui, &painter, cursor, (time - touched) as f32);
                }
                let to_screen = ctx.layer_transform_to_global(ui.layer_id()).unwrap_or_default();
                ctx.output_mut(|o| o.ime = Some(egui::output::IMEOutput { rect: to_screen * rect, cursor_rect: to_screen * cursor }));
            }
            if self.frame {
                let v = ui.visuals();
                let w = ui.style().interact(&resp);
                let line = if open { v.selection.stroke } else { w.bg_stroke };
                let f = Face { there: true, fill: v.extreme_bg_color, edge: line.color, edge_width: line.width, radius: w.corner_radius.nw as f32, grow: w.expansion };
                ui.painter().set(background, egui::Shape::mesh(c_controls::face_mesh(ctx.pixels_per_point(), outer, &Faces { rest: f, over: f, down: f, hovered: 0.0, pressed: 0.0 })));
            }
        }
        resp.rect = rect;
        resp
    }
}

/// An arrow key, and nothing that takes the keyboard elsewhere on purpose.
pub fn arrow_pressed(ctx: &Context) -> bool {
    use egui::Key::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp, Tab};
    ctx.seen(|i| [ArrowDown, ArrowLeft, ArrowRight, ArrowUp].iter().any(|k| i.key_pressed(*k)) && !i.key_pressed(Tab) && !i.pointer.any_pressed())
}

/// The blinking line; `since`: seconds since it moved.
fn draw_cursor(ui: &Ui, p: &egui::Painter, r: Rect, since: f32) {
    let look = &ui.visuals().text_cursor;
    let cycle = look.on_duration + look.off_duration;
    let at = since.max(0.0) % cycle;
    if !look.blink || at < look.on_duration {
        let x = r.center().x;
        let (a, b) = (Point { x, y: r.min.y }, Point { x, y: r.max.y });
        p.add(egui::Shape::mesh(with_mesh(p.ctx().pixels_per_point(), |paint| unsafe { paint_straight(&paint, a, b, look.stroke.width, look.stroke.color) }).0));
    }
    if look.blink {
        ui.ctx().request_repaint_after_secs(if at < look.on_duration { look.on_duration - at } else { cycle - at });
    }
}

impl egui::Widget for TextField<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        self.show(ui)
    }
}

/// A number that is dragged with the mouse, or clicked and typed.
pub struct NumberField<'a, N> {
    value: &'a mut N,
    least: f64,
    most: f64,
    speed: f64,
    decimals: Option<i32>,
    suffix: &'a str,
}

impl<'a, N: egui::emath::Numeric> NumberField<'a, N> {
    pub fn new(value: &'a mut N, range: std::ops::RangeInclusive<N>) -> Self {
        NumberField { value, least: range.start().to_f64(), most: range.end().to_f64(), speed: 1.0, decimals: None, suffix: "" }
    }

    /// For each point that the mouse moves. Whole numbers have their own.
    pub fn speed(mut self, speed: f64) -> Self {
        self.speed = speed;
        self
    }

    /// Always this many; otherwise as many as are of use at that speed.
    pub fn decimals(mut self, decimals: i32) -> Self {
        self.decimals = Some(decimals);
        self
    }

    pub fn suffix(mut self, suffix: &'a str) -> Self {
        self.suffix = suffix;
        self
    }
}

impl<N: egui::emath::Numeric> egui::Widget for NumberField<'_, N> {
    fn ui(self, ui: &mut Ui) -> Response {
        let pixel = 1.0 / ui.ctx().pixels_per_point() as f64;
        let mut n = unsafe {
            if N::INTEGRAL { number_whole(self.least, self.most, pixel) } else { number_with(self.least, self.most, self.speed, self.decimals.unwrap_or(-1), pixel) }
        };
        let ctx = ui.ctx().clone();
        // The same one while it is typed in.
        let id = ui.next_auto_id();
        let still = n;
        if ctx.is_being_dragged(id) && ctx.seen(|i| i.modifiers.shift_only()) {
            unsafe { number_slow(&mut n) };
        }
        let shown = |v: f64| {
            // NUMBER_TEXT
            let mut text = [0; 64];
            let length = unsafe { number_text(&n, v, text.as_mut_ptr()) };
            String::from_utf8_lossy(&text[..length]).into_owned()
        };
        let read = |s: &str| {
            let mut v = 0.0;
            unsafe { number_read(&n, s.as_ptr(), s.len(), &mut v) }.then_some(v)
        };
        crate::focus::wants(&ctx, ui.layer_id(), id, ui.max_rect());
        let open = crate::focus::has(&ctx, id);
        let old = self.value.to_f64();
        let mut value = unsafe { number_inside(&n, old) };
        let steps = if open { ctx.seen_mut(|i| i.count_and_consume_key(Modifiers::NONE, Key::ArrowUp) as i32 - i.count_and_consume_key(Modifiers::NONE, Key::ArrowDown) as i32) } else { 0 };
        if steps != 0 {
            value = unsafe { number_step(&still, value, steps) };
            ctx.kept(|d| d.take::<String>(id));
        }

        let style = ui.style().drag_value_text_style.clone();
        let mut resp = if open {
            let mut text = ctx.kept(|d| d.take::<String>(id)).unwrap_or_else(|| shown(value));
            if !is_field(&ctx, id) {
                // All of it is selected, so that typing replaces it.
                with(&ctx, id, |s| unsafe {
                    field_begin(s.raw, text.as_ptr(), text.len(), 0);
                    field_select(s.raw, 0, text.chars().count());
                });
            }
            let layout = *ui.layout();
            let mut field = TextField::new(&mut text).horizontal_align(layout.horizontal_align()).vertical_align(layout.vertical_align()).margin(ui.spacing().button_padding).id(id).desired_width(ui.spacing().interact_size.x).font(style.resolve(ui.style()));
            (field.grows, field.min_size) = (true, ui.spacing().interact_size);
            let resp = field.show(ui);
            if let Some(v) = resp.changed().then(|| read(&text)).flatten() {
                value = v;
            }
            ctx.kept(|d| d.set(id, text));
            resp
        } else {
            // What was typed the last time.
            ctx.kept(|d| d.take::<String>(id));
            let label = shown(value) + self.suffix;
            let button = Button::new(label).in_one_line().sense(Sense::click_and_drag()).min_size(ui.spacing().interact_size);
            let icon = if value <= self.least {
                CursorIcon::ResizeEast
            } else if value < self.most {
                CursorIcon::ResizeHorizontal
            } else {
                CursorIcon::ResizeWest
            };
            let resp = ui.add(button).on_hover_cursor(icon);
            if ctx.seen(|i| i.pointer.any_pressed() || i.pointer.any_released()) {
                ctx.kept(|d| d.take::<f64>(id));
            }
            if resp.clicked() {
                // It opens anew, also if it was open until now.
                states(&ctx).lock().unwrap().remove(&id);
                crate::focus::ask(&ctx, id);
            } else if resp.dragged() {
                ctx.set_cursor_icon(icon);
                let moved = resp.drag_delta();
                // Up and to the right makes it larger.
                let moved = moved.x - moved.y;
                if moved != 0.0 {
                    let mut exact = ctx.kept(|d| d.get::<f64>(id)).unwrap_or(value);
                    value = unsafe { number_drag(&n, &mut exact, moved) };
                    ctx.kept(|d| d.set(id, exact));
                }
            }
            resp
        };
        if value != old {
            *self.value = N::from_f64(value);
            resp.mark_changed();
        }
        resp
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{epaint, PointerButton, Pos2};
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    const SIZE: Vec2 = vec2(700.0, 80.0);

    struct Thing {
        room: Rect,
        font: f32,
        margin: Margin,
        frame: bool,
        across: Align,
        down: Align,
        limit: usize,
        interactive: bool,
        put: bool,
    }

    fn thing(rng: &mut StdRng, x: f32) -> Thing {
        Thing {
            room: Rect::from_min_size(pos2(x, 20.0), vec2(rng.gen_range(40.0..170.0), rng.gen_range(16.0..30.0))),
            font: [10.5, 12.0, 16.0][rng.gen_range(0..3)],
            margin: [Margin::symmetric(4, 2), Margin::ZERO, Margin::symmetric(3, 1)][rng.gen_range(0..3)],
            frame: rng.gen(),
            across: [Align::Min, Align::Center, Align::Max][rng.gen_range(0..3)],
            down: [Align::Min, Align::Center][rng.gen_range(0..2)],
            limit: [0, 0, 12][rng.gen_range(0..3)],
            interactive: rng.gen_range(0..8) != 0,
            put: rng.gen_range(0..4) != 0,
        }
    }

    /// The numbers in fields: a whole one, one with two decimals, and one with as many as it needs.
    #[derive(Clone, PartialEq, Debug)]
    struct Values {
        texts: Vec<String>,
        whole: u32,
        two: f32,
        any: f64,
    }

    fn show(ui: &mut Ui, all: &[Thing], v: &mut Values, old: bool) -> (Vec<([i32; 4], bool, bool, bool)>, Vec<Id>, Option<Id>) {
        let (mut seen, mut ids) = (Vec::new(), Vec::new());
        let round = |r: Rect| [r.min.x, r.min.y, r.max.x, r.max.y].map(|v| (v * 50.0).round() as i32);
        for (t, text) in all.iter().zip(&mut v.texts) {
            let font = FontId::proportional(t.font);
            let before = text.clone();
            let r = if old {
                // (By itself egui draws it a pixel higher or lower than what is typed, at some scales.)
                let hint = egui::text::LayoutJob::simple_singleline("hint".into(), font.clone(), ui.visuals().override_text_color.unwrap_or(ui.visuals().weak_text_color()));
                let f = egui::TextEdit::singleline(text).font(font).margin(t.margin).frame(t.frame).horizontal_align(t.across).vertical_align(t.down).interactive(t.interactive).hint_text(hint).desired_width(60.0);
                let f = if t.limit > 0 { f.char_limit(t.limit) } else { f };
                if t.put { ui.put(t.room, f) } else { ui.allocate_new_ui(egui::UiBuilder::new().max_rect(t.room), |ui| ui.add(f)).inner }
            } else {
                let f = TextField::new(text).font(font).margin(t.margin).frame(t.frame).horizontal_align(t.across).vertical_align(t.down).interactive(t.interactive).hint_text("hint").desired_width(60.0).char_limit(t.limit);
                if t.put { ui.put(t.room, f) } else { ui.allocate_new_ui(egui::UiBuilder::new().max_rect(t.room), |ui| ui.add(f)).inner }
            };
            // (egui also says so when nothing was there to be deleted.)
            assert!(r.changed() || *text == before);
            assert!(old || r.changed() == (*text != before));
            seen.push((round(r.rect), *text != before, crate::focus::both(&r, !old).0, crate::focus::both(&r, !old).1));
        }
        let at = |x: f32| Rect::from_min_size(pos2(x, 20.0), vec2(60.0, 20.0));
        let mut number = |x: f32, n: usize, w: &mut dyn FnMut(&mut Ui) -> Response| {
            let r = ui.allocate_new_ui(egui::UiBuilder::new().max_rect(at(x)).id_salt(n), |ui| w(ui)).inner;
            ids.push(r.id);
            seen.push((round(r.rect), false, crate::focus::both(&r, !old).0, crate::focus::both(&r, !old).1));
        };
        if old {
            number(530.0, 1, &mut |ui| ui.add(egui::DragValue::new(&mut v.whole).range(0..=999).suffix(" ★")));
            number(590.0, 2, &mut |ui| ui.add(egui::DragValue::new(&mut v.two).range(0.0..=499.0).speed(0.25).fixed_decimals(2)));
            number(645.0, 3, &mut |ui| ui.add(egui::DragValue::new(&mut v.any).range(1.0..=50.0).speed(0.5).suffix("%")));
        } else {
            number(530.0, 1, &mut |ui| ui.add(NumberField::new(&mut v.whole, 0..=999).suffix(" ★")));
            number(590.0, 2, &mut |ui| ui.add(NumberField::new(&mut v.two, 0.0..=499.0).speed(0.25).decimals(2)));
            number(645.0, 3, &mut |ui| ui.add(NumberField::new(&mut v.any, 1.0..=50.0).speed(0.5).suffix("%")));
        }
        (seen, ids, crate::focus::either(ui.ctx(), !old))
    }

    /// The corners of all triangles that show, in the order of their places; and those of all others too.
    fn drawn(ctx: &Context, out: &mut egui::FullOutput) -> [Vec<(i32, i32, Color32)>; 2] {
        let mut all = [Vec::new(), Vec::new()];
        for p in ctx.tessellate(std::mem::take(&mut out.shapes), out.pixels_per_point) {
            let epaint::Primitive::Mesh(m) = p.primitive else { panic!() };
            for t in m.indices.chunks(3).filter(|t| t.iter().any(|i| m.vertices[*i as usize].color != Color32::TRANSPARENT)) {
                let place = Rect::from_points(&t.iter().map(|i| m.vertices[*i as usize].pos).collect::<Vec<_>>());
                let shows = p.clip_rect.shrink(0.1).intersects(place);
                let corners = t.iter().map(|i| &m.vertices[*i as usize]).map(|v| ((v.pos.x * 50.0).round() as i32, (v.pos.y * 50.0).round() as i32, v.color));
                all[1].extend(corners.clone());
                if shows {
                    all[0].extend(corners);
                }
            }
        }
        for l in &mut all {
            l.sort_by_key(|v| (v.0, v.1, v.2.to_array()));
            // (Of a rectangle, either pair of corners can be in both triangles.)
            l.dedup();
        }
        all
    }

    fn typed(rng: &mut StdRng) -> String {
        ["a", "B", " ", "7", "-", "★", "two words", "x_1", ".", "0"][rng.gen_range(0..10)].into()
    }

    fn a_key(rng: &mut StdRng) -> Event {
        let ctrl = rng.gen_range(0..3) == 0;
        let m = Modifiers { ctrl, command: ctrl, shift: rng.gen_range(0..3) == 0, alt: rng.gen_range(0..12) == 0, mac_cmd: false };
        use Key::*;
        let key = match rng.gen_range(0..30) {
            0 => Enter,
            1 => Tab,
            2 => Escape,
            n => [ArrowLeft, ArrowRight, ArrowLeft, ArrowRight, ArrowUp, ArrowDown, Home, End, Backspace, Delete, A, H, K, U, W, Y, Z, Z][n % 18],
        };
        Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: if [Enter, Tab, Escape].contains(&key) { Modifiers::NONE } else { m } }
    }

    #[test]
    fn blinks_as_egui() {
        let both = [Context::default(), Context::default()];
        both.iter().for_each(crate::theme::apply);
        let mut texts = [String::new(), String::new()];
        let mut lines = 0;
        for step in 0..200 {
            let events = if step % 47 == 3 { vec![Event::Text("a".into())] } else { vec![] };
            let [a, b] = [0, 1].map(|i| {
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)), time: Some(0.07 * step as f64), events: events.clone(), ..Default::default() };
                let mut out = both[i].run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let r = if i == 0 { ui.add(egui::TextEdit::singleline(&mut texts[i])) } else { ui.add(TextField::new(&mut texts[i])) };
                        crate::focus::ask(&r.ctx, r.id);
                    });
                });
                (drawn(&both[i], &mut out)[0].len(), out.viewport_output[&ViewportId::ROOT].repaint_delay)
            });
            assert!(a.0 == b.0 && (a.1.as_secs_f32() - b.1.as_secs_f32()).abs() < 0.001, "{step}: {a:?} {b:?}");
            lines += a.0;
        }
        assert!(lines > 0 && texts[1].len() == 5);
    }

    /// An arrow key just when the field opens leaves the keyboard in the field, also where there is something to go to; egui's own field loses it.
    #[test]
    fn keeps_the_keyboard() {
        let mut lost = 0;
        for (hit, own) in (0..6).flat_map(|h| [(h, false), (h, true)]) {
            let ctx = Context::default();
            crate::theme::apply(&ctx);
            let mut text = String::from("Demo Tracks");
            let (mut asked, mut has) = (false, false);
            for step in 0..12 {
                let key = |pressed| Event::Key { key: Key::ArrowDown, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
                let events = if step == hit || step == hit + 1 { vec![key(true), key(false)] } else { vec![] };
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)), time: Some(0.05 * step as f64), events, ..Default::default() };
                let _ = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let r = Rect::from_min_size(pos2(5.0, 5.0), vec2(120.0, 20.0));
                        let r = if own { ui.put(r, TextField::new(&mut text)) } else { ui.put(r, egui::TextEdit::singleline(&mut text)) };
                        if step > 0 && !asked {
                            crate::focus::ask(&r.ctx, r.id);
                            asked = !own || !arrow_pressed(ctx);
                        }
                        has = crate::focus::both(&r, own).0;
                        assert!(!own || !crate::focus::both(&r, own).1, "{hit} {step}");
                        let below = ui.put(Rect::from_min_size(pos2(5.0, 40.0), vec2(120.0, 20.0)), egui::Button::new("below"));
                        crate::focus::wants(ctx, below.layer_id, below.id, below.rect);
                    });
                });
            }
            assert!(has || !own, "{hit}");
            lost += !has as u32;
        }
        assert!(lost > 0);
    }

    /// The same is typed, clicked and dragged in egui's fields and in these: the same texts, numbers and triangles.
    #[test]
    fn same_as_egui() {
        let (mut edits, mut selected, mut numbers, mut copied, mut asides) = (0, 0, 0, 0, 0);
        let last: u64 = std::env::var("FIELD_SEEDS").map_or(60, |s| s.parse().unwrap());
        for seed in last - 60..last {
            let rng = &mut StdRng::seed_from_u64(seed);
            let all: Vec<Thing> = (0..3).map(|i| thing(rng, 5.0 + 175.0 * i as f32)).collect();
            let start = ["", "A title - part_2 (★ mix)", "Some longer words that do not fit into any of the fields"].map(String::from).to_vec();
            let mut values = [0, 1].map(|_| Values { texts: start.clone(), whole: if seed % 2 == 0 { 1999 } else { 500 }, two: 124.0, any: 6.0 });
            let both = [Context::default(), Context::default()];
            let scale = [1.0, 1.0, 1.5, 2.0][rng.gen_range(0..4)];
            for ctx in &both {
                crate::theme::apply(ctx);
                // (See blinks_as_egui: egui starts again also when a key had nothing to delete.)
                ctx.style_mut(|s| s.visuals.text_cursor.blink = false);
            }
            let (mut at, mut time, mut down, mut composing, mut shift) = (pos2(0.0, 30.0), 0.0, false, 0, false);
            let (mut rounded, mut focus, mut reached) = (false, None, false);
            for step in 0..200 {
                let mut events = Vec::new();
                let button = |pos, pressed, shift| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers { shift, ..Default::default() } };
                if composing > 0 {
                    composing -= 1;
                    let s = ["k", "ka", "★"][rng.gen_range(0..3)].to_string();
                    match composing {
                        3 => events.push(Event::Ime(ImeEvent::Enabled)),
                        0 => events.extend([Event::Ime(ImeEvent::Commit(s)), Event::Ime(ImeEvent::Disabled)]),
                        _ => events.push(Event::Ime(ImeEvent::Preedit(s))),
                    }
                } else {
                    match rng.gen_range(0..40) {
                        0..=3 => {
                            at.x = rng.gen_range(0.0..SIZE.x);
                            events.push(Event::PointerMoved(at));
                        }
                        4..=7 => {
                            at.x += rng.gen_range(-30.0..30.0);
                            events.push(Event::PointerMoved(at));
                        }
                        8..=12 => {
                            down = !down;
                            shift = rng.gen_range(0..4) == 0;
                            events.push(button(at, down, shift));
                        }
                        13 if !down => {
                            for _ in 0..rng.gen_range(1..4) {
                                events.extend([button(at, true, false), button(at, false, false)]);
                            }
                            // (egui looks at a picture's clicks at once, so each gets one of its own.)
                            events.truncate(2);
                        }
                        14..=17 => events.push(Event::Text(typed(rng))),
                        18 => events.push(Event::Paste(typed(rng))),
                        19 => events.push(Event::Copy),
                        20 => events.push(Event::Cut),
                        21 if !down => {
                            composing = 4;
                            events.push(Event::Key { key: Key::ArrowRight, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
                        }
                        22..=35 => events.push(a_key(rng)),
                        _ => {}
                    }
                }
                // (So that the next picture shows it as it opens.)
                if std::mem::take(&mut reached) {
                    events.retain(|e| matches!(e, Event::PointerMoved(_) | Event::PointerButton { .. }));
                }
                // (egui goes beyond the limits for one picture, and rounds steps to nothing.)
                let v = &values[1];
                if v.whole == 0 || v.whole >= 999 || v.two < 0.25 || v.two > 498.0 || v.any < 1.5 || v.any > 49.5 || rounded {
                    events.retain(|e| !matches!(e, Event::Key { key: Key::ArrowUp | Key::ArrowDown, .. }));
                }
                // (An arrow key just when a field opens: see keeps_the_keyboard.)
                if crate::focus::now(&both[1]).is_some_and(|id| states(&both[1]).lock().unwrap().get(&id).is_none_or(|s| !s.open || s.unsure > 0)) {
                    events.retain(|e| !matches!(e, Event::Key { key: Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight, .. }));
                }
                time += [0.016, 0.05, 0.1, 0.6, 1.1][rng.gen_range(0..5)];
                let before = values[1].clone();
                let [a, b] = [0, 1].map(|i| {
                    let modifiers = Modifiers { shift: down && shift, ..Default::default() };
                    let viewports = std::iter::once((ViewportId::ROOT, egui::ViewportInfo { native_pixels_per_point: Some(scale), ..Default::default() })).collect();
                    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)), time: Some(time), events: events.clone(), modifiers, viewports, ..Default::default() };
                    let (mut seen, mut ids, mut focused) = (Vec::new(), Vec::new(), None);
                    let mut out = both[i].run(input, |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| (seen, ids, focused) = show(ui, &all, &mut values[i], i == 0));
                    });
                    let copies: Vec<String> = out.platform_output.commands.iter().filter_map(|c| if let egui::OutputCommand::CopyText(t) = c { Some(t.clone()) } else { None }).collect();
                    let [drawn, hidden] = drawn(&both[i], &mut out);
                    (seen, copies, out.viewport_output[&ViewportId::ROOT].repaint_delay, out.platform_output.cursor_icon, drawn, ids, focused, hidden)
                });
                let what = format!("seed {seed}, step {step}, scale {scale}, {events:?}");
                let spans = || both[0].memory(|m| m.focused()).map(|id| (egui::text_edit::TextEditState::load(&both[0], id).and_then(|s| s.cursor.char_range()).map(|r| (r.primary.index, r.secondary.index)), states(&both[1]).lock().unwrap().get(&id).map(|s| unsafe { field_span(s.raw) })));
                if std::env::var("TRACE").is_ok_and(|s| s == seed.to_string()) { eprintln!("T {step} t{time:.2} {events:?} {:?}", spans()); }
                // Reached with the keyboard, a number of egui has the cursor where it was the last time; here all is selected.
                let now = b.6.filter(|id| b.5.contains(id) && is_field(&both[1], *id));
                let first = now.filter(|_| now != focus).map(|id| unsafe { field_span(states(&both[1]).lock().unwrap()[&id].raw) });
                focus = now;
                if let Some(s) = first {
                    let text = both[1].kept(|d| d.get::<String>(now.unwrap())).unwrap_or_default();
                    let mut state = egui::text_edit::TextEditState::load(&both[0], now.unwrap()).unwrap_or_default();
                    let range = egui::text::CCursorRange::two(egui::text::CCursor::new(s.other), egui::text::CCursor::new(s.cursor));
                    state.cursor.set_char_range(Some(range));
                    // (Nor is what was undone there the last time of any use.)
                    let mut undo = egui::util::undoer::Undoer::default();
                    undo.feed_state(time, &(range, text.clone()));
                    state.set_undoer(undo);
                    state.store(&both[0], now.unwrap());
                    both[0].kept(|d| d.set(now.unwrap(), text));
                    values[0] = values[1].clone();
                    rounded = true;
                    continue;
                }
                assert_eq!(values[0], values[1], "{what}, before: {before:?}");
                let places = a.0.iter().zip(&b.0).all(|(a, b)| (a.1, a.2, a.3) == (b.1, b.2, b.3) && a.0.iter().zip(&b.0).all(|(a, b)| a.abs_diff(*b) <= 2));
                assert!(places && (&a.1, a.3) == (&b.1, b.3), "{what}: {:?} {:?}", (&a.0, &a.1, a.3), (&b.0, &b.1, b.3));
                let near = |a: &(i32, i32, Color32), b: &(i32, i32, Color32)| (a.0 - b.0).abs() <= 2 && (a.1 - b.1).abs() <= 2 && a.2 == b.2;
                // Half way between two pixels, a text and its cursor can be in either.
                let pixel = (50.0 / scale).round() as i32;
                let without = |l: &[(i32, i32, Color32)], o: &[(i32, i32, Color32)]| l.iter().filter(|v| !o.iter().any(|w| near(v, w))).copied().collect::<Vec<_>>();
                let (left, right) = if a.4 == b.4 { (vec![], vec![]) } else { (without(&a.4, &b.4), without(&b.4, &a.4)) };
                let beside = |l: &[(i32, i32, Color32)], o: &[(i32, i32, Color32)]| l.iter().all(|a| o.iter().any(|b| (a.0 - b.0).abs() <= pixel + 1 && (a.1 - b.1).abs() <= 2 && a.2 == b.2));
                let cursor = !left.is_empty() && beside(&left, &b.7) && beside(&right, &a.7);
                asides += cursor as usize;
                let other = if cursor { None } else { left.first().or(right.first()) };
                if other.is_some() {
                    eprintln!("egui {left:?}\nours {right:?}");
                }
                assert!(a.4.len().abs_diff(b.4.len()) <= 8 && other.is_none(), "{what}: {} {} corners, {other:?}, {values:?}, {:?}", a.4.len(), b.4.len(), spans());
                // (A number takes the arrow keys. egui does not see that here, and asks for one more picture.)
                let took = b.2.is_zero() && events.iter().any(|e| matches!(e, Event::Key { key: Key::ArrowUp | Key::ArrowDown, pressed: true, .. }));
                assert!(took || (a.2.as_secs_f32() - b.2.as_secs_f32()).abs() < 0.001, "{what}: {:?} {:?}", a.2, b.2);
                let next = crate::focus::now(&both[1]).and_then(|id| b.5.iter().position(|i| *i == id));
                // (One that was just reached is not open yet.)
                let just = next.is_some() && crate::focus::now(&both[1]) != now;
                rounded = just || next == Some(0) || (scale == 2.0 && next == Some(2));
                reached = just;
                edits += (before.texts != values[1].texts) as usize;
                numbers += (before.whole != values[1].whole || before.two != values[1].two || before.any != values[1].any) as usize;
                copied += b.1.len();
                selected += states(&both[1]).lock().unwrap().values().map(|s| unsafe { field_span(s.raw) }).filter(|s| s.cursor != s.other).count();
            }
        }
        println!("{edits} edits, {selected} selections, {numbers} numbers, {copied} copies, {asides} pictures with a text or cursor a pixel aside");
        assert!(edits > 500 && selected > 2000 && numbers > 100 && copied > 30, "{edits} {selected} {numbers} {copied}");
        assert!(asides < 120, "{asides}");
    }

    #[test]
    fn typing_replaces_all() {
        let ctx = Context::default();
        crate::theme::apply(&ctx);
        let mut text = String::from("128.00");
        // As the tempo of a deck does it: it asks for the keys itself.
        let mut show = |events: Vec<Event>, text: &mut String| {
            let input = egui::RawInput { events, ..Default::default() };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let r = ui.add(TextField::new(text).id(Id::new("tempo")).select_all());
                    if crate::focus::both(&r, true) == (false, false) {
                        crate::focus::ask(&r.ctx, r.id);
                    }
                });
            });
        };
        let enter = || vec![Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }];
        show(vec![], &mut text);
        show(vec![], &mut text);
        for s in ["1", "3", "1.5"] {
            show(vec![Event::Text(s.into())], &mut text);
        }
        assert_eq!(text, "131.5");
        // And so it is the next time.
        show(enter(), &mut text);
        show(vec![], &mut text);
        show(vec![Event::Text("90".into())], &mut text);
        show(vec![Event::Text(".2".into())], &mut text);
        assert_eq!(text, "90.2");
    }
}
