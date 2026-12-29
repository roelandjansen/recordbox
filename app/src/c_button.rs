//! Buttons with a text, boxes to tick and radio buttons, as they look outside of Preferences and the dialogs in its look:
//! from the C library (c/ui/button.h). Their colours are those of egui's style.

use crate::c_controls::{self, area, with_mesh, Area, Face, Faces, Paint, Point};
use crate::c_list::face;
use crate::c_react;
use crate::c_text::{draw_with, measure_with, RawText};
use eframe::egui::{self, pos2, style::WidgetVisuals, vec2, Color32, FontId, Rect, Response, Sense, Stroke, TextStyle, TextWrapMode, Ui, Vec2, Widget, WidgetInfo, WidgetType};

#[repr(C)]
struct RawCaption {
    s: *const u8,
    length: usize,
    family: i32,
    size: f32,
    color: Color32,
    raised: f32,
}

#[repr(C)]
struct RawButton {
    caption: RawCaption,
    pad: Point,
    least: Point,
    align: Point,
}

const OFF: u32 = 0;
const ON: u32 = 1;
const PARTLY: u32 = 2;

#[repr(C)]
struct RawTick {
    caption: RawCaption,
    state: u32,
    round: bool,
    size: f32,
    mark: f32,
    gap: f32,
    least: Point,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Mark {
    width: f32,
    color: Color32,
}

#[repr(C)]
struct Marks {
    rest: Mark,
    over: Mark,
    down: Mark,
}

extern "C" {
    fn button_size(t: *mut RawText, scale: f32, b: *const RawButton, room: f32) -> Point;
    fn button_caption(t: *mut RawText, p: *const Paint, b: *const RawButton, r: Area, room: f32) -> Area;
    fn tick_size(t: *mut RawText, scale: f32, k: *const RawTick, room: f32) -> Point;
    fn tick_face(p: *const Paint, k: *const RawTick, r: Area, f: *const Faces, m: *const Marks);
    fn tick_caption(t: *mut RawText, p: *const Paint, k: *const RawTick, r: Area, room: f32) -> Area;
}

// SAFETY, for all calls of C here: the caption, the style and the mesh live until they return.

fn point(v: Vec2) -> Point {
    Point { x: v.x, y: v.y }
}

struct Font {
    id: FontId,
    /// In a row that is not as high as its letters say.
    raised: f32,
}

/// The text, and how it looks where that is not as other buttons.
struct Caption {
    text: String,
    size: Option<f32>,
    color: Option<Color32>,
    strong: bool,
}

impl Caption {
    fn new(text: impl Into<String>) -> Caption {
        Caption { text: text.into(), size: None, color: None, strong: false }
    }

    fn font(&self, ui: &Ui) -> Font {
        let font = TextStyle::Button.resolve(ui.style());
        let id = FontId::new(self.size.unwrap_or(font.size), font.family);
        Font { id, raised: 1.0 - ui.text_valign().to_factor() }
    }

    /// None: as the state of the button says.
    fn own_color(&self, ui: &Ui) -> Option<Color32> {
        self.color.or(self.strong.then(|| ui.visuals().strong_text_color())).or(ui.visuals().override_text_color)
    }

    fn raw(&self, family: i32, font: &Font, color: Color32) -> RawCaption {
        RawCaption { s: self.text.as_ptr(), length: self.text.len(), family, size: font.id.size, color, raised: font.raised }
    }

    /// For the check of what can be read.
    fn note(&self, ui: &Ui, a: Area, color: Color32) {
        crate::contrast::note(ui.painter(), Rect::from_min_max(pos2(a.x0, a.y0), pos2(a.x1, a.y1)), color, &self.text);
    }
}

/// How wide it may be; 0: any width.
fn room(ui: &Ui, wrap: Option<TextWrapMode>) -> f32 {
    if wrap.unwrap_or(ui.wrap_mode()) == TextWrapMode::Extend { 0.0 } else { ui.available_width().max(1.0) }
}

/// A button.
#[must_use = "it shows with ui.add"]
pub struct Button {
    caption: Caption,
    fill: Option<Color32>,
    least: Vec2,
    selected: bool,
    frame: bool,
    small: bool,
    wrap: Option<TextWrapMode>,
    sense: Sense,
}

impl Button {
    pub fn new(text: impl Into<String>) -> Button {
        Button { caption: Caption::new(text), fill: None, least: Vec2::ZERO, selected: false, frame: true, small: false, wrap: None, sense: Sense::click() }
    }

    /// Of the letters.
    pub fn size(mut self, size: f32) -> Button {
        self.caption.size = Some(size);
        self
    }

    /// Of the letters.
    pub fn color(mut self, color: impl Into<Color32>) -> Button {
        self.caption.color = Some(color.into());
        self
    }

    /// Letters that stand out.
    pub fn strong(mut self) -> Button {
        self.caption.strong = true;
        self
    }

    /// Behind the letters, also under the mouse.
    pub fn fill(mut self, color: impl Into<Color32>) -> Button {
        self.fill = Some(color.into());
        self
    }

    pub fn min_size(mut self, size: Vec2) -> Button {
        self.least = size;
        self
    }

    /// Lit, as something that is on.
    pub fn selected(mut self, on: bool) -> Button {
        self.selected = on;
        self
    }

    /// Without: only the letters.
    pub fn frame(mut self, frame: bool) -> Button {
        self.frame = frame;
        self
    }

    /// As high as its letters.
    pub fn small(mut self) -> Button {
        self.small = true;
        self
    }

    /// Never broken into lines.
    pub fn in_one_line(mut self) -> Button {
        self.wrap = Some(TextWrapMode::Extend);
        self
    }

    pub fn sense(mut self, sense: Sense) -> Button {
        self.sense = sense;
        self
    }

    fn look(&self, ui: &Ui, w: &WidgetVisuals) -> Face {
        let mut f = face(w, self.frame || self.selected);
        if self.selected {
            let s = &ui.visuals().selection;
            f = Face { fill: s.bg_fill, edge: s.stroke.color, edge_width: s.stroke.width, radius: 0.0, grow: 0.0, ..f };
        }
        if !self.frame && !self.selected {
            (f.edge_width, f.radius, f.grow) = (0.0, 0.0, 0.0);
        }
        if let Some(c) = self.fill {
            (f.fill, f.there) = (c, true);
        }
        f
    }
}

impl Widget for Button {
    fn ui(self, ui: &mut Ui) -> Response {
        let spacing = ui.spacing();
        let mut pad = if self.frame { spacing.button_padding } else { Vec2::ZERO };
        let mut least = self.least;
        if self.small {
            pad.y = 0.0;
        } else {
            least.y = least.y.max(spacing.interact_size.y);
        }
        let room = room(ui, self.wrap);
        let font = self.caption.font(ui);
        // Where the caption goes when there is more room than it needs.
        let align = ui.layout().align_size_within_rect(Vec2::ZERO, Rect::from_min_size(pos2(0.0, 0.0), vec2(1.0, 1.0))).min;
        let raw = |family, color| RawButton { caption: self.caption.raw(family, &font, color), pad: point(pad), least: point(least), align: Point { x: align.x, y: align.y } };
        let size = measure_with(ui.ctx(), &font.id.family, |t, family| unsafe { button_size(t, ui.ctx().pixels_per_point(), &raw(family, Color32::WHITE), room) });

        let (r, resp) = c_react::row(ui, vec2(size.x, size.y), self.sense);
        let enabled = ui.is_enabled();
        resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, &self.caption.text));
        if ui.is_rect_visible(r) {
            let (hovered, pressed) = crate::ui_feel::item(&resp);
            let w = &ui.visuals().widgets;
            let faces = Faces { rest: self.look(ui, &w.inactive), over: self.look(ui, &w.hovered), down: self.look(ui, &w.active), hovered, pressed };
            c_controls::face(ui.painter(), r, &faces);
            if !self.caption.text.is_empty() {
                let color = self.caption.own_color(ui).unwrap_or(ui.style().interact(&resp).text_color());
                let at = draw_with(ui.painter(), &font.id.family, |t, p, family| unsafe { button_caption(t, p, &raw(family, color), area(r), room) });
                self.caption.note(ui, at, color);
            }
        }
        resp
    }
}

enum What<'a> {
    Check(&'a mut bool),
    Radio(bool),
}

/// A box to tick, or a radio button, with a text beside it.
#[must_use = "it shows with ui.add"]
pub struct Tick<'a> {
    what: What<'a>,
    caption: Caption,
    partly: bool,
}

impl<'a> Tick<'a> {
    /// A click switches `on`.
    pub fn new(on: &'a mut bool, text: impl Into<String>) -> Tick<'a> {
        Tick { what: What::Check(on), caption: Caption::new(text), partly: false }
    }

    /// One of several, of which one is on.
    pub fn radio(on: bool, text: impl Into<String>) -> Tick<'a> {
        Tick { what: What::Radio(on), caption: Caption::new(text), partly: false }
    }

    /// Of the letters.
    pub fn size(mut self, size: f32) -> Tick<'a> {
        self.caption.size = Some(size);
        self
    }

    /// Of the letters.
    pub fn color(mut self, color: impl Into<Color32>) -> Tick<'a> {
        self.caption.color = Some(color.into());
        self
    }

    /// Shows that it is on for some of the things that it is about, but not for all.
    pub fn partly(mut self, partly: bool) -> Tick<'a> {
        self.partly = partly;
        self
    }
}

impl Widget for Tick<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let Tick { what, caption, partly } = self;
        let spacing = ui.spacing();
        let (width, mark, gap, least) = (spacing.icon_width, spacing.icon_width_inner, spacing.icon_spacing, spacing.interact_size);
        let room = room(ui, None);
        let font = caption.font(ui);
        let round = matches!(what, What::Radio(_));
        let raw = |family, color, state| RawTick { caption: caption.raw(family, &font, color), state, round, size: width, mark, gap, least: point(least) };
        let size = measure_with(ui.ctx(), &font.id.family, |t, family| unsafe { tick_size(t, ui.ctx().pixels_per_point(), &raw(family, Color32::WHITE, OFF), room) });

        let (r, mut resp) = c_react::space(ui, vec2(size.x, size.y), Sense::click());
        let on = match what {
            What::Radio(on) => on,
            What::Check(on) => {
                if resp.clicked() {
                    *on = !*on;
                    resp.mark_changed();
                }
                *on
            }
        };
        let enabled = ui.is_enabled();
        resp.widget_info(|| match (round, partly) {
            (true, _) => WidgetInfo::selected(WidgetType::RadioButton, enabled, on, &caption.text),
            (false, true) => WidgetInfo::labeled(WidgetType::Checkbox, enabled, &caption.text),
            (false, false) => WidgetInfo::selected(WidgetType::Checkbox, enabled, on, &caption.text),
        });
        if ui.is_rect_visible(r) {
            let (hovered, pressed) = crate::ui_feel::item(&resp);
            let w = &ui.visuals().widgets;
            let look = |w: &WidgetVisuals| Face { fill: w.bg_fill, ..face(w, true) };
            let line = |s: Stroke| Mark { width: s.width, color: s.color };
            let faces = Faces { rest: look(&w.inactive), over: look(&w.hovered), down: look(&w.active), hovered, pressed };
            let marks = Marks { rest: line(w.inactive.fg_stroke), over: line(w.hovered.fg_stroke), down: line(w.active.fg_stroke) };
            let state = if partly { PARTLY } else if on { ON } else { OFF };
            let mesh = with_mesh(ui.ctx().pixels_per_point(), |p| unsafe { tick_face(&p, &raw(0, Color32::WHITE, state), area(r), &faces, &marks) }).0;
            ui.painter().add(egui::Shape::mesh(mesh));
            if !caption.text.is_empty() {
                let color = caption.own_color(ui).unwrap_or(ui.style().interact(&resp).text_color());
                let at = draw_with(ui.painter(), &font.id.family, |t, p, family| unsafe { tick_caption(t, p, &raw(family, color, state), area(r), room) });
                caption.note(ui, at, color);
            }
        }
        resp
    }
}

/// The usual ones, in short.
pub trait Buttons {
    fn push(&mut self, text: impl Into<String>) -> Response;
    /// As high as its letters.
    fn push_small(&mut self, text: impl Into<String>) -> Response;
    /// A box to tick.
    fn tick(&mut self, on: &mut bool, text: impl Into<String>) -> Response;
    /// A radio button.
    fn choice(&mut self, on: bool, text: impl Into<String>) -> Response;
}

impl Buttons for Ui {
    fn push(&mut self, text: impl Into<String>) -> Response {
        self.add(Button::new(text))
    }

    fn push_small(&mut self, text: impl Into<String>) -> Response {
        self.add(Button::new(text).small())
    }

    fn tick(&mut self, on: &mut bool, text: impl Into<String>) -> Response {
        self.add(Tick::new(on, text))
    }

    fn choice(&mut self, on: bool, text: impl Into<String>) -> Response {
        self.add(Tick::radio(on, text))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use egui::{epaint, Context, Event, Key, Modifiers, PointerButton, Pos2, RichText};
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    const SIZE: Vec2 = vec2(460.0, 2000.0);
    const TEXTS: [&str; 6] = ["RESET", "", "Fill empty slots from this track", "é", "Click on the waveform for PLAY and CUE", "two\nlines"];

    #[derive(Clone, Debug)]
    struct Thing {
        /// 0 to 5: a button; 6: a small one; 7 and 8: to tick; 9: a radio button.
        kind: u32,
        text: usize,
        size: Option<f32>,
        color: Option<Color32>,
        strong: bool,
        fill: Option<Color32>,
        least: Vec2,
        selected: bool,
        frame: bool,
        enabled: bool,
        wide: bool,
        partly: bool,
        on: bool,
    }

    fn thing(rng: &mut StdRng) -> Thing {
        Thing {
            kind: rng.gen_range(0..10),
            text: rng.gen_range(0..TEXTS.len()),
            size: [None, None, Some(6.0), Some(24.0)][rng.gen_range(0..4)],
            color: [None, None, Some(Color32::from_rgb(200, 90, 30))][rng.gen_range(0..3)],
            strong: rng.gen_range(0..5) == 0,
            fill: [None, None, None, Some(Color32::from_rgb(20, 60, 230))][rng.gen_range(0..4)],
            least: [Vec2::ZERO, Vec2::ZERO, vec2(120.0, 16.0), vec2(0.0, 40.0)][rng.gen_range(0..4)],
            selected: rng.gen_range(0..6) == 0,
            frame: rng.gen_range(0..6) != 0,
            enabled: rng.gen_range(0..6) != 0,
            wide: rng.gen_range(0..6) == 0,
            partly: rng.gen_range(0..4) == 0,
            on: rng.gen(),
        }
    }

    fn put(ui: &mut Ui, t: &mut Thing, old: bool) -> Response {
        let s = TEXTS[t.text];
        let rich = || {
            let mut r = RichText::new(s);
            if let Some(size) = t.size {
                r = r.size(size);
            }
            if let Some(c) = t.color {
                r = r.color(c);
            }
            r
        };
        let resp = match (t.kind, old) {
            (0..=5, true) => {
                let mut b = egui::Button::new(if t.strong { rich().strong() } else { rich() }).min_size(t.least);
                if t.selected {
                    b = b.selected(true);
                }
                if let Some(c) = t.fill {
                    b = b.fill(c);
                }
                if !t.frame {
                    b = b.frame(false);
                }
                if t.wide {
                    b = b.wrap_mode(TextWrapMode::Extend);
                }
                ui.add_enabled(t.enabled, b)
            }
            (0..=5, false) => {
                let mut b = Button::new(s).min_size(t.least).selected(t.selected).frame(t.frame);
                (b.caption.size, b.caption.color, b.caption.strong, b.fill) = (t.size, t.color, t.strong, t.fill);
                ui.add_enabled(t.enabled, if t.wide { b.in_one_line() } else { b })
            }
            (6, true) => ui.small_button(s),
            (6, false) => ui.push_small(s),
            (7 | 8, true) => {
                let text = rich();
                ui.add_enabled(t.enabled, egui::Checkbox::new(&mut t.on, text).indeterminate(t.partly))
            }
            (7 | 8, false) => {
                let mut k = Tick::new(&mut t.on, s).partly(t.partly);
                (k.caption.size, k.caption.color) = (t.size, t.color);
                ui.add_enabled(t.enabled, k)
            }
            (_, true) => ui.radio(t.on, s),
            (_, false) => ui.choice(t.on, s),
        };
        if t.kind == 9 && resp.clicked() {
            t.on = !t.on;
        }
        resp
    }

    /// Rows and columns as in the app: next to each other, broken into rows, below each other, in the middle, in a table, at a place.
    fn show(ctx: &Context, all: &mut [Thing], old: bool, dialog: bool, plain: bool) -> Vec<Response> {
        let mut seen = vec![];
        egui::CentralPanel::default().show(ctx, |ui| {
            if dialog {
                crate::ui_kit::apply_style(ui);
            }
            if plain {
                ui.visuals_mut().override_text_color = None;
            }
            let mut n = 0;
            let mut two = |ui: &mut Ui| {
                for t in &mut all[n..n + 2] {
                    seen.push(put(ui, t, old));
                }
                n += 2;
            };
            ui.horizontal(&mut two);
            ui.horizontal_wrapped(&mut two);
            ui.scope(&mut two);
            ui.vertical_centered(&mut two);
            ui.vertical_centered_justified(&mut two);
            egui::Grid::new("g").show(ui, &mut two);
            ui.allocate_ui(vec2(90.0, 10.0), &mut two);
            let (mut last, places) = (n, [Rect::from_min_size(pos2(300.0, 300.0), vec2(140.0, 20.0)), Rect::from_min_size(pos2(300.0, 330.0), vec2(140.0, 60.0))]);
            for r in places {
                let t = &mut all[last];
                seen.push(ui.put(r, |ui: &mut Ui| put(ui, t, old)));
                last += 1;
            }
        });
        seen
    }

    /// The triangles of all but the letters, and the corners of the letters, sorted.
    /// Triangles without a picture, and the corners of letters.
    pub(crate) fn shapes(ctx: &Context, shapes: Vec<epaint::ClippedShape>, scale: f32) -> (Vec<epaint::Vertex>, Vec<(i32, i32, [u8; 4])>) {
        shapes_in(ctx, shapes, scale, false)
    }

    /// The same; `cut`: only what shows, as some of them are cut off at an edge.
    pub(crate) fn shapes_in(ctx: &Context, shapes: Vec<epaint::ClippedShape>, scale: f32, cut: bool) -> (Vec<epaint::Vertex>, Vec<(i32, i32, [u8; 4])>) {
        let (mut all, mut letters) = (vec![], vec![]);
        for p in ctx.tessellate(shapes, scale) {
            let epaint::Primitive::Mesh(m) = p.primitive else { continue };
            let flat = |v: &epaint::Vertex| v.uv == epaint::WHITE_UV;
            for t in m.indices.chunks(3) {
                let mut t = [0, 1, 2].map(|i| m.vertices[t[i] as usize]);
                if cut {
                    // (egui leaves out what is outside but for its soft edge.)
                    let all = Rect::from_points(&t.map(|v| v.pos));
                    let least = if p.clip_rect.contains_rect(all) { 0.0 } else { 0.5 / scale + 0.05 };
                    if all.intersect(p.clip_rect).size().min_elem() < least {
                        continue;
                    }
                    t.iter_mut().for_each(|v| v.pos = p.clip_rect.clamp(v.pos));
                }
                if t.iter().all(flat) {
                    all.extend(t);
                } else {
                    letters.extend(t.map(|v| ((v.pos.x * 50.0).round() as i32, (v.pos.y * 50.0).round() as i32, v.color.to_array())));
                }
            }
        }
        letters.sort();
        letters.dedup();
        (all, letters)
    }

    /// The vertices of `b` that `a` does not have.
    pub(crate) fn missing(a: &[epaint::Vertex], b: &[epaint::Vertex]) -> Vec<epaint::Vertex> {
        let cell = |p: Pos2| ((p.x * 8.0).floor() as i32, (p.y * 8.0).floor() as i32);
        let mut cells = std::collections::HashMap::<(i32, i32), Vec<_>>::new();
        a.iter().for_each(|v| cells.entry(cell(v.pos)).or_default().push(v));
        let there = |v: &epaint::Vertex| {
            let c = cell(v.pos);
            (-1..=1).any(|x| (-1..=1).any(|y| cells.get(&(c.0 + x, c.1 + y)).is_some_and(|c| c.iter().any(|w| w.color == v.color && (w.pos - v.pos).length() < 0.03))))
        };
        b.iter().filter(|v| !there(v)).copied().collect()
    }

    #[test]
    fn same_as_egui() {
        let (mut clicked, mut hovered, mut drawn, mut letters) = (0, 0, 0, 0);
        for seed in 0..std::env::var("BUTTON_SEEDS").map_or(150, |s| s.parse().unwrap()) {
            let rng = &mut StdRng::seed_from_u64(seed);
            let mut things = [(); 2].map(|_| vec![]);
            things[0] = (0..16).map(|_| thing(rng)).collect::<Vec<Thing>>();
            things[1] = things[0].clone();
            let (dialog, plain, scale) = (rng.gen(), rng.gen(), [1.0, 1.25, 1.5, 2.0][rng.gen_range(0..4)]);
            let both = [Context::default(), Context::default()];
            for ctx in &both {
                crate::theme::apply(ctx);
                ctx.tessellation_options_mut(|o| o.prerasterized_discs = false);
            }
            let (mut at, mut down, mut time) = (pos2(0.0, 0.0), false, 0.0);
            let mut places: Vec<Rect> = vec![];
            for step in 0..60 {
                let mut events = vec![];
                match rng.gen_range(0..12) {
                    0 => events.push(Event::PointerGone),
                    1 => events.push(Event::Key { key: [Key::Tab, Key::Space][rng.gen_range(0..2)], physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }),
                    2..=5 if !places.is_empty() => {
                        let r = places[rng.gen_range(0..places.len())];
                        at = pos2(rng.gen_range(r.min.x..=r.max.x), rng.gen_range(r.min.y..=r.max.y));
                        events.push(Event::PointerMoved(at));
                    }
                    6..=10 => {
                        down = !down;
                        events.push(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: down, modifiers: Modifiers::NONE });
                    }
                    _ => {}
                }
                // Once with these events, and once more when nothing moves any more.
                for events in [events, vec![]] {
                    time += 0.1;
                    let still = events.is_empty();
                    let [a, b] = [0, 1].map(|i| {
                        let input = egui::RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)),
                            viewports: std::iter::once((egui::ViewportId::ROOT, egui::ViewportInfo { native_pixels_per_point: Some(scale), ..Default::default() })).collect(),
                            time: Some(time),
                            events: events.clone(),
                            ..Default::default()
                        };
                        let mut seen = vec![];
                        let out = both[i].run(input, |ctx| seen = show(ctx, &mut things[i], i == 0, dialog, plain));
                        (seen, shapes(&both[i], out.shapes, scale))
                    });
                    let what = |n: usize| format!("seed {seed}, step {step}, dialog {dialog}, plain {plain}, scale {scale}, {n}: {:?}, {} {}", things[0][n], a.0[n].rect, b.0[n].rect);
                    for (n, (x, y)) in a.0.iter().zip(&b.0).enumerate() {
                        assert!((x.rect.min - y.rect.min).length() < 0.04 && (x.rect.max - y.rect.max).length() < 0.04, "{}", what(n));
                        assert!(x.id == y.id && (x.clicked(), x.hovered(), x.is_pointer_button_down_on(), x.has_focus(), x.changed()) == (y.clicked(), y.hovered(), y.is_pointer_button_down_on(), y.has_focus(), y.changed()), "{}", what(n));
                        assert!(things[0][n].on == things[1][n].on);
                        clicked += x.clicked() as usize;
                        hovered += x.hovered() as usize;
                        // How it eases is not compared.
                        crate::motion::set(y.id.with("feel_h"), y.hovered() as u8 as f32);
                        crate::motion::set(y.id.with("feel_p"), (y.is_pointer_button_down_on() || y.has_focus()) as u8 as f32);
                    }
                    if still && step > 1 {
                        assert_eq!(a.1.0.len(), b.1.0.len(), "{}", what(0));
                        for (x, y) in a.1.0.iter().zip(&b.1.0) {
                            assert!((x.pos - y.pos).length() < 0.05 && x.color == y.color, "{x:?} {y:?} {}", what((0..16).find(|n| a.0[*n].rect.expand(3.0).contains(x.pos)).unwrap_or(0)));
                        }
                        drawn += a.1.0.len() / 3;
                        let near = |v: &(i32, i32, [u8; 4]), l: &[(i32, i32, [u8; 4])]| l.iter().any(|w| (v.0 - w.0).abs() <= 2 && (v.1 - w.1).abs() <= 2 && v.2 == w.2);
                        let only = |l: &[(i32, i32, [u8; 4])], o: &[(i32, i32, [u8; 4])]| l.iter().find(|v| !near(v, o)).copied();
                        if a.1 .1 != b.1 .1 {
                            let left = only(&a.1 .1, &b.1 .1).or(only(&b.1 .1, &a.1 .1));
                            assert!(left.is_none(), "{left:?} {}", what(0));
                        }
                        letters += a.1 .1.len() / 4;
                    }
                    places = a.0.iter().map(|r| r.rect).collect();
                }
            }
        }
        println!("{clicked} clicks, {hovered} hovered, {drawn} triangles, {letters} letters");
        assert!(clicked > 200 && hovered > 2000 && drawn > 1_000_000);
    }
}
