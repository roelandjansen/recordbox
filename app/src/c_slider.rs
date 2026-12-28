//! Sliders with a round knob on a rail, from the C library (c/ui/slider.h). (Those of Preferences look as rekordbox's: see
//! ui_kit::slider.)

use crate::c_controls::{area, with_mesh, Area, Face, Faces, Paint};
use crate::c_field::NumberField;
use crate::c_label::Labels;
use crate::c_list::face;
use crate::c_react;
use eframe::egui::{self, emath::Numeric, style::WidgetVisuals, vec2, Color32, EventFilter, Key, Response, Sense, TextStyle, Ui, Widget, WidgetInfo};
use std::ops::RangeInclusive;

#[repr(C)]
struct RawSlider {
    least: f64,
    most: f64,
    step: f64,
    area: Area,
}

#[repr(C)]
struct Look {
    rail: Color32,
    rail_height: f32,
    rail_radius: f32,
    knob: Faces,
}

extern "C" {
    fn slider_nearest(s: *const RawSlider, value: f64) -> f64;
    fn slider_value(s: *const RawSlider, x: f32, near: f32) -> f64;
    fn slider_speed(s: *const RawSlider, value: f64) -> f64;
    fn slider_keys(s: *const RawSlider, value: f64, times: i32) -> f64;
    fn slider_draw(p: *const Paint, s: *const RawSlider, value: f64, look: *const Look);
}

// SAFETY, for all calls of C here: the slider, its look and the mesh live until they return.

#[must_use = "it shows with ui.add"]
pub struct Slider<'a, N> {
    value: &'a mut N,
    least: f64,
    most: f64,
    step: f64,
    /// Beside the number.
    suffix: &'a str,
    text: &'a str,
    number: bool,
}

impl<'a, N: Numeric> Slider<'a, N> {
    pub fn new(value: &'a mut N, range: RangeInclusive<N>) -> Slider<'a, N> {
        let step = if N::INTEGRAL { 1.0 } else { 0.0 };
        Slider { value, least: range.start().to_f64(), most: range.end().to_f64(), step, suffix: "", text: "", number: true }
    }

    pub fn step(mut self, step: f64) -> Self {
        self.step = step;
        self
    }

    /// After the number.
    pub fn suffix(mut self, suffix: &'a str) -> Self {
        self.suffix = suffix;
        self
    }

    /// At the right of it all.
    pub fn text(mut self, text: &'a str) -> Self {
        self.text = text;
        self
    }

    /// Without the number beside it.
    pub fn only_slider(mut self) -> Self {
        self.number = false;
        self
    }

    fn set(&mut self, s: &RawSlider, value: f64) -> f64 {
        *self.value = N::from_f64(unsafe { slider_nearest(s, value) });
        self.value.to_f64()
    }

    fn show(mut self, ui: &mut Ui) -> Response {
        let height = crate::c_text::line_height(ui.ctx(), &TextStyle::Body.resolve(ui.style())).max(ui.spacing().interact_size.y);
        let (r, mut resp) = c_react::space(ui, vec2(ui.spacing().slider_width, height), Sense::drag());
        let s = RawSlider { least: self.least, most: self.most, step: self.step, area: area(r) };
        let old = self.value.to_f64().clamp(self.least, self.most);
        let mut value = self.set(&s, old);

        if let Some(at) = resp.interact_pointer_pos() {
            let near = ui.input(|i| i.aim_radius());
            value = self.set(&s, unsafe { slider_value(&s, at.x, near) });
        }
        if resp.has_focus() {
            // The arrow keys do not go to the next control.
            ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, EventFilter { horizontal_arrows: true, ..Default::default() }));
            let times = ui.input(|i| i.num_presses(Key::ArrowRight) as i32 - i.num_presses(Key::ArrowLeft) as i32);
            if times != 0 {
                value = self.set(&s, unsafe { slider_keys(&s, value, times) });
            }
        }
        if ui.is_rect_visible(r) {
            let (hovered, pressed) = crate::ui_feel::item(&resp);
            let w = &ui.visuals().widgets;
            let knob = |w: &WidgetVisuals| Face { fill: w.bg_fill, edge: w.fg_stroke.color, edge_width: w.fg_stroke.width, ..face(w, true) };
            let look = Look {
                rail: w.inactive.bg_fill,
                rail_height: ui.spacing().slider_rail_height,
                rail_radius: w.inactive.corner_radius.nw as f32,
                knob: Faces { rest: knob(&w.inactive), over: knob(&w.hovered), down: knob(&w.active), hovered, pressed },
            };
            let mesh = with_mesh(ui.ctx().pixels_per_point(), |p| unsafe { slider_draw(&p, &s, value, &look) }).0;
            ui.painter().add(egui::Shape::mesh(mesh));
        }
        if value != old {
            resp.mark_changed();
        }
        let enabled = ui.is_enabled();
        resp.widget_info(|| WidgetInfo::slider(enabled, value, self.text));

        if self.number {
            let mut typed = value;
            let mut field = NumberField::new(&mut typed, self.least..=self.most).speed(unsafe { slider_speed(&s, value) }).suffix(self.suffix);
            if N::INTEGRAL {
                field = field.decimals(0);
            }
            let number = ui.add(field);
            if typed != value {
                self.set(&s, typed);
            }
            // While it is typed in, the number stands for all of it.
            resp = if number.gained_focus() || number.has_focus() || number.lost_focus() { number.union(resp) } else { resp.union(number) };
        }
        if !self.text.is_empty() {
            ui.put_text(self.text);
        }
        resp
    }
}

impl<N: Numeric> Widget for Slider<'_, N> {
    fn ui(self, ui: &mut Ui) -> Response {
        let all = ui.horizontal(|ui| self.show(ui));
        all.inner | all.response
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_button::tests::shapes;
    use egui::{pos2, Context, Event, Modifiers, PointerButton, Rect, RawInput, ViewportId, ViewportInfo};
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    #[derive(Clone, Copy, Debug, PartialEq)]
    struct Values(u8, f32, f64, f64);

    fn show(ui: &mut Ui, v: &mut Values, old: bool) -> Vec<Response> {
        ui.spacing_mut().interact_size.y = 18.0;
        let mut all = vec![];
        if old {
            all.push(ui.add(egui::Slider::new(&mut v.0, 0..=5)));
            all.push(ui.add(egui::Slider::new(&mut v.1, -20.0..=-5.0).suffix(" LUFS").text("Reference loudness")));
            ui.spacing_mut().slider_width = 70.0;
            all.push(ui.add(egui::Slider::new(&mut v.2, 0.0..=16.0).step_by(1.0).show_value(false)));
            all.push(ui.add_enabled(false, egui::Slider::new(&mut v.3, 0.25..=1234.5)));
        } else {
            all.push(ui.add(Slider::new(&mut v.0, 0..=5)));
            all.push(ui.add(Slider::new(&mut v.1, -20.0..=-5.0).suffix(" LUFS").text("Reference loudness")));
            ui.spacing_mut().slider_width = 70.0;
            all.push(ui.add(Slider::new(&mut v.2, 0.0..=16.0).step(1.0).only_slider()));
            all.push(ui.add_enabled(false, Slider::new(&mut v.3, 0.25..=1234.5)));
        }
        all
    }

    /// The same mouse and arrow keys on egui's sliders and on these.
    #[test]
    fn same_as_egui() {
        let (mut changes, mut keys, mut drawn, mut letters) = (0, 0, 0, 0);
        for seed in 0..200 {
            let rng = &mut StdRng::seed_from_u64(seed);
            let first = Values(rng.gen_range(0..9), rng.gen_range(-22.0..-3.0), rng.gen_range(-1.0..17.0), rng.gen_range(0.0..1300.0));
            let mut values = [first; 2];
            let (dialog, scale) = (rng.gen(), [1.0, 1.25, 1.5, 2.0][rng.gen_range(0..4)]);
            let both = [Context::default(), Context::default()];
            for ctx in &both {
                crate::theme::apply(ctx);
                ctx.tessellation_options_mut(|o| o.prerasterized_discs = false);
            }
            let (mut at, mut down, mut time) = (pos2(0.0, 0.0), false, 0.0);
            let mut places: Vec<Rect> = vec![];
            let mut row = 0;
            let mut own: Vec<egui::Id> = vec![];
            for step in 0..80 {
                let mut events = vec![];
                match rng.gen_range(0..10) {
                    0..=4 if !places.is_empty() => {
                        if !down {
                            row = rng.gen_range(0..places.len());
                        }
                        let r = places[row];
                        // The rail; dragged also beyond it.
                        let beyond = if down { 30.0 } else { 0.0 };
                        at = pos2(rng.gen_range(r.min.x - beyond..=r.min.x + 70.0 + beyond), rng.gen_range(r.min.y..=r.max.y));
                        events.push(Event::PointerMoved(at));
                    }
                    5..=6 => {
                        down = !down;
                        events.push(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: down, modifiers: Modifiers::NONE });
                    }
                    // (Not with the Tab key, as in between are the fields, which egui leaves with an older text at times.)
                    7 if !own.is_empty() => {
                        let id = own[rng.gen_range(0..3)];
                        both.iter().for_each(|ctx| ctx.memory_mut(|m| m.request_focus(id)));
                    }
                    _ => {
                        for _ in 0..rng.gen_range(1..4) {
                            events.push(Event::Key { key: [Key::ArrowLeft, Key::ArrowRight][rng.gen_range(0..2)], physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
                        }
                    }
                }
                let before = values;
                for events in [events, vec![]] {
                    time += 0.1;
                    let still = events.is_empty();
                    let [a, b] = [0, 1].map(|i| {
                        let input = RawInput {
                            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 300.0))),
                            viewports: std::iter::once((ViewportId::ROOT, ViewportInfo { native_pixels_per_point: Some(scale), ..Default::default() })).collect(),
                            time: Some(time),
                            events: events.clone(),
                            ..Default::default()
                        };
                        let mut seen = vec![];
                        let out = both[i].run(input, |ctx| {
                            egui::CentralPanel::default().show(ctx, |ui| {
                                if dialog {
                                    crate::ui_kit::apply_style(ui);
                                }
                                seen = show(ui, &mut values[i], i == 0);
                            });
                        });
                        (seen, shapes(&both[i], out.shapes, scale), both[i].memory(|m| m.focused()))
                    });
                    let what = || format!("seed {seed}, step {step}, scale {scale}, dialog {dialog}, {events:?}, {before:?} -> {values:?}");
                    assert!(values[0] == values[1] && a.2 == b.2, "{:?} {:?}, ids {:?}, {}", a.2, b.2, b.0.iter().map(|r| r.id).collect::<Vec<_>>(), what());
                    for (n, (x, y)) in a.0.iter().zip(&b.0).enumerate() {
                        assert!((x.rect.min - y.rect.min).length() < 0.04 && (x.rect.max - y.rect.max).length() < 0.04, "{n}: {:?} {:?} {}", x.rect, y.rect, what());
                        assert!((x.id, x.hovered(), x.changed(), x.dragged(), x.has_focus()) == (y.id, y.hovered(), y.changed(), y.dragged(), y.has_focus()), "{n}: {}", what());
                        changes += x.changed() as usize;
                        keys += (x.changed() && events.iter().any(|e| matches!(e, Event::Key { .. }))) as usize;
                    }
                    // How it eases is not compared.
                    for y in &b.0 {
                        if let Some(own) = both[1].read_response(y.id) {
                            crate::motion::set(y.id.with("feel_h"), own.hovered() as u8 as f32);
                            crate::motion::set(y.id.with("feel_p"), (own.is_pointer_button_down_on() || own.has_focus()) as u8 as f32);
                        }
                    }
                    if still && step > 1 {
                        let same = a.1 .0.len() == b.1 .0.len() && a.1 .0.iter().zip(&b.1 .0).all(|(x, y)| (x.pos - y.pos).length() < 0.05 && x.color == y.color);
                        assert!(same, "triangles, {} {} {:?} {:?} {}", a.1 .0.len(), b.1 .0.len(), a.1 .0.iter().zip(&b.1 .0).find(|(x, y)| (x.pos - y.pos).length() > 0.05 || x.color != y.color), b.0.iter().map(|r| (r.id, r.has_focus(), r.rect, both[1].read_response(r.id).map(|o| o.rect))).collect::<Vec<_>>(), what());
                        drawn += 1;
                        assert!(a.1 .1.iter().zip(&b.1 .1).all(|(x, y)| (x.0 - y.0).abs() <= 2 && (x.1 - y.1).abs() <= 2 && x.2 == y.2) && a.1 .1.len() == b.1 .1.len(), "letters, {}", what());
                        letters += a.1 .1.len() / 4;
                    }
                    places = a.0.iter().map(|r| r.rect).collect();
                    if step == 0 {
                        own = b.0.iter().map(|r| r.id).collect();
                    }
                }
            }
        }
        println!("{changes} changes, {keys} of them by keys, {drawn} pictures with the same triangles, {letters} letters");
        assert!(changes > 1000 && keys > 100 && drawn > 3000);
    }
}
