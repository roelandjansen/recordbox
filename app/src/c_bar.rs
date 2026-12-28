//! How far something is, that one has to wait, and the lines between items: from the C library (c/ui/bar.h, c/ui/paint.h).

use crate::c_controls::{area, with_mesh, Area, Paint, Point};
use crate::c_react;
use crate::c_text::{Line, Texts};
use eframe::egui::{self, vec2, Color32, Response, Sense, TextStyle, Ui, Vec2, Widget, WidgetInfo, WidgetType};

extern "C" {
    fn bar_draw(p: *const Paint, r: Area, done: f32, back: Color32, fill: Color32);
    fn bar_wait(p: *const Paint, r: Area, time: f64, color: Color32);
    fn paint_straight(p: *const Paint, a: Point, b: Point, width: f32, color: Color32);
}

// SAFETY, for all calls of C here: the mesh lives until they return.

fn draw(ui: &Ui, f: impl FnOnce(*const Paint)) {
    let mesh = with_mesh(ui.ctx().pixels_per_point(), |p| f(&p)).0;
    ui.painter().add(egui::Shape::mesh(mesh));
}

/// How far something is, from 0 to 1, with a text on it.
#[must_use = "it shows with ui.add"]
pub struct Bar {
    done: f32,
    width: Option<f32>,
    text: String,
}

impl Bar {
    pub fn new(done: f32) -> Bar {
        Bar { done: done.clamp(0.0, 1.0), width: None, text: String::new() }
    }

    /// Else as wide as there is room.
    pub fn width(mut self, width: f32) -> Bar {
        self.width = Some(width);
        self
    }

    pub fn text(mut self, text: impl Into<String>) -> Bar {
        self.text = text.into();
        self
    }

    pub fn percent(self) -> Bar {
        let text = format!("{}%", (self.done * 100.0) as usize);
        self.text(text)
    }
}

impl Widget for Bar {
    fn ui(self, ui: &mut Ui) -> Response {
        let width = self.width.unwrap_or_else(|| ui.available_size_before_wrap().x.max(96.0));
        let (r, resp) = c_react::space(ui, vec2(width, ui.spacing().interact_size.y), Sense::hover());
        let enabled = ui.is_enabled();
        resp.widget_info(|| {
            let mut info = WidgetInfo::labeled(WidgetType::ProgressIndicator, enabled, &self.text);
            info.value = Some((self.done as f64 * 100.0).floor());
            info
        });
        if !ui.is_rect_visible(r) {
            return resp;
        }
        let v = ui.visuals();
        draw(ui, |p| unsafe { bar_draw(p, area(r), self.done, v.extreme_bg_color, v.selection.bg_fill) });
        if !self.text.is_empty() {
            let color = v.override_text_color.unwrap_or(v.selection.stroke.color);
            let raised = 1.0 - ui.text_valign().to_factor();
            let line = Line::new(ui.ctx(), self.text, TextStyle::Button.resolve(ui.style()), color, 0.0, 0.0).placed(ui.ctx(), 0.0, raised);
            ui.painter().with_clip_rect(r.intersect(ui.clip_rect())).put(r.left_center() + vec2(ui.spacing().item_spacing.x, -line.size().y / 2.0), &line);
        }
        resp
    }
}

pub trait Bars {
    /// A line between items: across a column, or down in a row.
    fn line(&mut self) -> Response;
    /// Something turns, as one has to wait.
    fn wait(&mut self) -> Response;
}

impl Bars for Ui {
    fn line(&mut self) -> Response {
        const ROOM: f32 = 6.0;
        let across = !self.layout().main_dir().is_horizontal();
        let free = if self.is_sizing_pass() { Vec2::ZERO } else { self.available_size_before_wrap() };
        let (r, resp) = c_react::row(self, if across { vec2(free.x, ROOM) } else { vec2(ROOM, free.y) }, Sense::hover());
        if self.is_rect_visible(r) {
            let line = self.visuals().widgets.noninteractive.bg_stroke;
            let c = r.center();
            let (a, b) = if across { (Point { x: r.min.x, y: c.y }, Point { x: r.max.x, y: c.y }) } else { (Point { x: c.x, y: r.min.y }, Point { x: c.x, y: r.max.y }) };
            draw(self, |p| unsafe { paint_straight(p, a, b, line.width, line.color) });
        }
        resp
    }

    fn wait(&mut self) -> Response {
        let (r, resp) = c_react::space(self, Vec2::splat(self.spacing().interact_size.y), Sense::hover());
        resp.widget_info(|| WidgetInfo::new(WidgetType::ProgressIndicator));
        if self.is_rect_visible(r) {
            self.ctx().request_repaint();
            let (time, color) = (self.input(|i| i.time), self.visuals().strong_text_color());
            draw(self, |p| unsafe { bar_wait(p, area(r), time, color) });
        }
        resp
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_button::tests::shapes;
    use egui::{pos2, Context, Rect, RawInput, ViewportId, ViewportInfo};
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    /// Bars, lines and what turns, at random times: the same places, triangles and letters as egui's.
    #[test]
    fn same_as_egui() {
        let (mut drawn, mut letters) = (0, 0);
        for seed in 0..300 {
            let rng = &mut StdRng::seed_from_u64(seed);
            let (scale, time) = ([1.0, 1.25, 1.5, 2.0][rng.gen_range(0..4)], rng.gen_range(0.0..100.0));
            let (dialog, plain, side, height) = (rng.gen(), rng.gen(), rng.gen(), [14.0, 18.0, 20.0, 23.0][rng.gen_range(0..4)]);
            let done = [0.0, rng.gen_range(0.0..1.0), rng.gen_range(0.0..1.0), 1.0][rng.gen_range(0..4)];
            let width = rng.gen_range(20.0..400.0);
            let [a, b] = [true, false].map(|old| {
                let ctx = Context::default();
                crate::theme::apply(&ctx);
                let mut seen = vec![];
                let mut picture = Default::default();
                for _ in 0..2 {
                    let input = RawInput {
                        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(3000.0, 500.0))),
                        viewports: std::iter::once((ViewportId::ROOT, ViewportInfo { native_pixels_per_point: Some(scale), ..Default::default() })).collect(),
                        time: Some(time),
                        ..Default::default()
                    };
                    let out = ctx.run(input, |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            if dialog {
                                crate::ui_kit::apply_style(ui);
                            }
                            if plain {
                                ui.visuals_mut().override_text_color = None;
                            }
                            ui.spacing_mut().interact_size.y = height;
                            ui.set_max_width(width);
                            let all = |ui: &mut Ui| {
                                if old {
                                    let mut all = vec![ui.add(if side { egui::ProgressBar::new(done).desired_width(width) } else { egui::ProgressBar::new(done) }.text("12 / 34  (22 remaining)")), ui.separator()];
                                    all.push(ui.add(egui::ProgressBar::new(done).desired_width(width / 2.0).show_percentage()));
                                    all.extend([ui.separator(), ui.spinner(), ui.add(egui::ProgressBar::new(done).desired_width(60.0))]);
                                    all
                                } else {
                                    let mut all = vec![ui.add(if side { Bar::new(done).width(width) } else { Bar::new(done) }.text("12 / 34  (22 remaining)")), ui.line()];
                                    all.push(ui.add(Bar::new(done).width(width / 2.0).percent()));
                                    all.extend([ui.line(), ui.wait(), ui.add(Bar::new(done).width(60.0))]);
                                    all
                                }
                            };
                            seen = if side { ui.horizontal(all).inner } else { all(ui) };
                        });
                    });
                    picture = shapes(&ctx, out.shapes, scale);
                }
                (seen, picture)
            });
            let what = || format!("seed {seed}, scale {scale}, time {time}, done {done}, width {width}, height {height}, side {side}");
            for (n, (x, y)) in a.0.iter().zip(&b.0).enumerate() {
                assert!(x.id == y.id && (x.rect.min - y.rect.min).length() < 0.04 && (x.rect.max - y.rect.max).length() < 0.04, "{n}: {:?} {:?} {}", x.rect, y.rect, what());
            }
            let first = a.1 .0.iter().zip(&b.1 .0).position(|(x, y)| (x.pos - y.pos).length() > 0.05 || x.color != y.color);
            assert!(a.1 .0.len() == b.1 .0.len(), "{} {} {:?} {:?} {:?} {:?} {}", a.1 .0.len(), b.1 .0.len(), first, first.map(|n| (a.1 .0[n], b.1 .0[n])), a.0.iter().map(|r| r.rect).collect::<Vec<_>>(), 0, what());
            for (x, y) in a.1 .0.iter().zip(&b.1 .0) {
                assert!((x.pos - y.pos).length() < 0.05 && x.color == y.color, "{x:?} {y:?} {}", what());
            }
            assert!(a.1 .1.len() == b.1 .1.len() && a.1 .1.iter().zip(&b.1 .1).all(|(x, y)| (x.0 - y.0).abs() <= 2 && (x.1 - y.1).abs() <= 2 && x.2 == y.2), "letters, {}", what());
            drawn += a.1 .0.len() / 3;
            letters += a.1 .1.len() / 4;
        }
        println!("{drawn} triangles, {letters} letters");
        assert!(drawn > 50_000 && letters > 3000);
    }
}
