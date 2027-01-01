//! Labels: texts as they are, and those in one line that are cut to their room. Their letters come from the C library
//! (c/ui/text.h). The right mouse button offers to copy the text; egui's own labels let the mouse select it.

use crate::output::Output as _;
use crate::c_list::in_list;
use crate::c_menu::{in_menu, Items, RightMenu};
use crate::c_text::{Keep, Line, Texts};
use crate::c_tip::Tips;
use crate::gui::{Color32, FontId, Sense, TextWrapMode};
use crate::response::Response;
use crate::ui::{Ui, Widget};

/// For the right mouse button only; the Tab key does not stop here.
fn click() -> Sense {
    Sense::click() - Sense::FOCUSABLE
}

fn offer_copy(resp: &Response, text: &str) {
    if !text.is_empty() {
        resp.right_menu(|ui| {
            if ui.item("Copy").clicked() {
                ui.ctx().copy(text.to_string());
                ui.close_menus();
            }
        });
    }
}

fn show(ui: &mut Ui, line: &Line, sense: Sense) -> Response {
    let (r, resp) = crate::c_react::space(ui, line.size(), sense);
    if ui.is_rect_visible(r) {
        ui.painter().put(r.min, line);
    }
    resp
}

/// A text. Unless told otherwise it is in the usual font and colour, and broken into lines where there is no more room.
#[must_use = "it shows with ui.put_text or ui.add"]
pub struct Label {
    text: String,
    font: Option<FontId>,
    size: Option<f32>,
    color: Option<Color32>,
    strong: bool,
    wrap: bool,
    sense: Option<Sense>,
}

impl Label {
    pub fn new(text: impl Into<String>) -> Label {
        Label { text: text.into(), font: None, size: None, color: None, strong: false, wrap: false, sense: None }
    }

    pub fn font(mut self, font: FontId) -> Label {
        self.font = Some(font);
        self
    }

    /// Of the letters.
    pub fn size(mut self, size: f32) -> Label {
        self.size = Some(size);
        self
    }

    pub fn color(mut self, color: impl Into<Color32>) -> Label {
        self.color = Some(color.into());
        self
    }

    /// Letters that stand out.
    pub fn strong(mut self) -> Label {
        self.strong = true;
        self
    }

    /// Broken into lines also where the texts around it are not, as beside each other or in a table.
    pub fn wrap(mut self) -> Label {
        self.wrap = true;
        self
    }

    /// For something else than copying the text.
    pub fn sense(mut self, sense: Sense) -> Label {
        self.sense = Some(sense);
        self
    }
}

impl<T: Into<String>> From<T> for Label {
    fn from(text: T) -> Label {
        Label::new(text)
    }
}

impl Widget for Label {
    fn ui(self, ui: &mut Ui) -> Response {
        let mut font = self.font.unwrap_or_else(|| ui.style().fonts.body.clone());
        font.size = self.size.unwrap_or(font.size);
        let v = ui.visuals();
        let color = self.color.or(self.strong.then(|| v.strong_text_color())).unwrap_or(v.text_color());
        let room = if self.wrap || ui.wrap_mode() != TextWrapMode::Extend { ui.available_width().max(1.0) } else { 0.0 };
        // (In a table within something centred, egui puts them at the left. There is none in the app.)
        let align = ui.layout().horizontal_placement().to_factor();
        let raised = 1.0 - ui.text_valign().to_factor();
        let line = Line::new(ui.ctx(), self.text.as_str(), font, color, 0.0, room).placed(ui.ctx(), align, raised);
        // In a menu or a list there is nothing worth copying.
        let copy = self.sense.is_none() && !in_menu(ui) && !in_list(ui);
        let resp = show(ui, &line, self.sense.unwrap_or(if copy { click() } else { Sense::hover() }));
        if copy {
            offer_copy(&resp, &self.text);
        }
        resp
    }
}

/// The usual one, in short.
pub trait Labels {
    fn put_text(&mut self, text: impl Into<Label>) -> Response;
}

impl Labels for Ui {
    fn put_text(&mut self, text: impl Into<Label>) -> Response {
        self.add(text.into())
    }
}

/// As wide as there is room at most, with "…" in place of the rest. A tip shows all of it.
pub fn cut(ui: &mut Ui, text: &str, font: FontId, color: Color32) -> Response {
    let (line, cut) = Line::fit(ui.ctx(), text, font, color, ui.available_width(), Keep::Start);
    let resp = show(ui, &line, click());
    offer_copy(&resp, text);
    if cut {
        resp.tip(text)
    } else {
        resp
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::Old;
    use egui::{self, pos2, vec2, Event, Id, LayerId, Order, Rect, RichText, ViewportId, ViewportInfo};
    use crate::context::Context;
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    /// The labels that are not cut: random ones in rows, columns and tables. Their places, letters, and what the mouse and the Tab key do.
    #[test]
    fn plain_ones_as_egui() {
        const TEXTS: [&str; 7] = ["", "PRESET", "Tracks you play for about a minute are listed here by day.", "Été à Zürich – l'été", "漢字かなの長い文、これは", " two \nlines ", "AVAVAVAVAVAVAVAV/AVAVAVAVAV-AVAVAV"];
        const SIZES: [Option<f32>; 4] = [None, None, Some(6.0), Some(24.0)];
        const FAMILIES: [Option<&str>; 3] = [None, None, Some("inter-bold")];
        let (mut letters, mut hovered, mut rows) = (0, 0, 0);
        for seed in 0..std::env::var("LABEL_SEEDS").map_or(400, |s| s.parse().unwrap()) {
            let rng = &mut StdRng::seed_from_u64(seed);
            let both = [Context::default(), Context::default()];
            let (width, scale) = (rng.gen_range(20.0..400.0f32), [1.0, 1.25, 1.5, 2.0][rng.gen_range(0..4)]);
            let (dialog, plain, layout, enabled) = (rng.gen(), rng.gen(), rng.gen_range(0..7), rng.gen_range(0..4) != 0);
            let own = Color32::from_rgb(200, 90, 30);
            let all: Vec<_> = (0..4).map(|_| (TEXTS[rng.gen_range(0..7)], SIZES[rng.gen_range(0..4)], FAMILIES[rng.gen_range(0..3)], rng.gen_range(0..3) == 0, rng.gen_range(0..4) == 0, rng.gen_range(0..4) == 0)).collect();
            let mouse = pos2(rng.gen_range(20.0..200.0), rng.gen_range(20.0..150.0));
            let [a, b] = [0, 1].map(|i| {
                crate::theme::apply(&both[i]);
                let mut seen = vec![];
                let mut drawn = vec![];
                for step in 0..4 {
                    let events = match step {
                        1 => vec![Event::PointerMoved(mouse)],
                        2 => vec![Event::Key { key: egui::Key::Tab, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }],
                        _ => vec![],
                    };
                    let input = egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1500.0, 3000.0))),
                        viewports: std::iter::once((ViewportId::ROOT, ViewportInfo { native_pixels_per_point: Some(scale), ..Default::default() })).collect(),
                        time: Some(step as f64),
                        events,
                        ..Default::default()
                    };
                    seen.clear();
                    let out = both[i].run(input, |ctx| {
                        egui::Area::new(Id::new("a")).fixed_pos(pos2(20.0, 20.0)).fade_in(false).show(ctx, |ui| {
                            Ui::within(ui, |ui| {
                            ui.set_max_width(width);
                            if dialog {
                                crate::ui_kit::apply_style(ui);
                            }
                            if plain {
                                ui.visuals_mut().override_text_color = None;
                            }
                            if !enabled {
                                ui.disable();
                            }
                            let one = |ui: &mut Ui, n: usize| {
                                let (s, size, family, color, strong, wrap) = all[n];
                                let font = family.map(|f| FontId::new(13.0, egui::FontFamily::Name(f.into())));
                                if i == 1 {
                                    let l = Label { font, size, color: color.then_some(own), strong, wrap, ..Label::new(s) };
                                    return ui.add(l);
                                }
                                let mut t = RichText::new(s);
                                if let Some(f) = font {
                                    t = t.font(f);
                                }
                                if let Some(size) = size {
                                    t = t.size(size);
                                }
                                if color {
                                    t = t.color(own);
                                }
                                if strong {
                                    t = t.strong();
                                }
                                let l = egui::Label::new(t);
                                ui.add(Old(if wrap { l.wrap() } else { l }))
                            };
                            let each = |ui: &mut Ui| (0..4).map(|n| one(ui, n)).collect::<Vec<_>>();
                            seen = match layout {
                                0 => each(ui),
                                1 => ui.horizontal(each).inner,
                                2 => ui.vertical_centered(each).inner,
                                3 => ui.with_layout(egui::Layout::top_down(egui::Align::Max), each).inner,
                                4 => ui.horizontal_top(each).inner,
                                5 => (0..4).map(|n| ui.add_sized([300.0, 22.0], |ui: &mut Ui| one(ui, n))).collect(),
                                _ => ui.egui(|ui| egui::Grid::new("g").show(ui, |ui| {
                                    (0..4).map(|n| {
                                        let r = Ui::within(ui, |ui| one(ui, n));
                                        if n % 2 == 1 {
                                            ui.end_row();
                                        }
                                        r
                                    }).collect()
                                }).inner),
                            };
                            });
                        });
                    });
                    drawn = crate::c_button::tests::shapes(&both[i], out.shapes, scale).1;
                }
                (seen, drawn, crate::focus::either(&both[i], i == 1))
            });
            let what = || format!("seed {seed}, layout {layout}, width {width}, scale {scale}, dialog {dialog}, plain {plain}, {all:?}");
            assert!(!a.0.iter().any(|r| Some(r.id) == a.2) && !b.0.iter().any(|r| Some(r.id) == b.2), "{:?} {:?} {:?} {}", a.2, b.2, b.0.iter().map(|r| r.id).collect::<Vec<_>>(), what());
            for (n, (a, b)) in a.0.iter().zip(&b.0).enumerate() {
                assert!((a.rect.min - b.rect.min).length() < 0.05 && (a.rect.max - b.rect.max).length() < 0.05, "{n}: {:?} {:?} {}", a.rect, b.rect, what());
                assert!(a.id == b.id && a.hovered() == b.hovered(), "{n}: {}", what());
                hovered += a.hovered() as usize;
                rows += (a.rect.height() > 30.0) as usize;
            }
            let near = |v: &(i32, i32, [u8; 4]), l: &[(i32, i32, [u8; 4])]| l.iter().any(|w| (v.0 - w.0).abs() <= 2 && (v.1 - w.1).abs() <= 2 && v.2 == w.2);
            let only = |l: &[(i32, i32, [u8; 4])], o: &[(i32, i32, [u8; 4])]| l.iter().find(|v| !near(v, o)).copied();
            // (In a layout that is filled, egui spreads the words of all but the last line. The app has only short texts there.)
            if layout == 5 && a.0.iter().any(|r| r.rect.height() > 22.5) {
                continue;
            }
            let left = [only(&a.1, &b.1), only(&b.1, &a.1)];
            assert!(left == [None, None], "{left:?} {:?} {}", a.0.iter().map(|r| r.rect).collect::<Vec<_>>(), what());
            letters += a.1.len() / 4;
        }
        println!("{letters} letters, {hovered} hovered, {rows} with more lines");
        assert!(letters > 20_000 && hovered > 50 && rows > 300);
    }

    /// The labels of egui and these: their places, those after them, and whether a tip shows.
    #[test]
    fn same_as_egui() {
        const TEXTS: [&str; 7] = ["", "3:45", "/home/someone/Music/A folder with a long name/01 Track.flac", "Été à Zürich – l'été", "漢字かなの長い文、これは", "two\nlines", "AVAVAVAVAVAVAVAV"];
        let (mut tips, mut all, mut other) = (0, 0, 0);
        for seed in 0..400 {
            let rng = &mut StdRng::seed_from_u64(seed);
            let both = [Context::default(), Context::default()];
            let (width, size) = (rng.gen_range(8.0..300.0f32), [11.0, 11.5, 13.0][rng.gen_range(0..3)]);
            let scale = [1.0, 1.25, 1.5, 2.0][rng.gen_range(0..4)];
            let texts: Vec<&str> = (0..4).map(|_| TEXTS[rng.gen_range(0..7)]).collect();
            let grid = rng.gen();
            let [a, b] = [0, 1].map(|i| {
                crate::theme::apply(&both[i]);
                let mut places = vec![];
                for step in 0..8 {
                    let events = if step == 1 { vec![Event::PointerMoved(pos2(24.0, 27.0))] } else { vec![] };
                    let input = egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 400.0))),
                        viewports: std::iter::once((ViewportId::ROOT, ViewportInfo { native_pixels_per_point: Some(scale), ..Default::default() })).collect(),
                        time: Some(step as f64),
                        events,
                        ..Default::default()
                    };
                    places.clear();
                    let _ = both[i].run(input, |ctx| {
                        let all = |ui: &mut Ui| {
                            ui.set_max_width(width);
                            let mut one = |ui: &mut Ui, s: &str| {
                                let r = if i == 0 { ui.add(Old(egui::Label::new(RichText::new(s).size(size)).truncate())) } else { cut(ui, s, FontId::proportional(size), Color32::WHITE) };
                                let tip = LayerId::new(Order::Tooltip, r.id.with(0usize));
                                places.push((r.rect, if i == 0 { ctx.memory(|m| m.areas().is_visible(&tip)) } else { crate::c_layers::shows(ctx, tip.id) }));
                            };
                            if grid {
                                ui.egui(|ui| egui::Grid::new("g").num_columns(1).show(ui, |ui| {
                                    for s in &texts {
                                        Ui::within(ui, |ui| one(ui, s));
                                        ui.end_row();
                                    }
                                }));
                            } else {
                                texts.iter().for_each(|s| one(ui, s));
                            }
                        };
                        if i == 0 {
                            egui::Area::new(Id::new("a")).fixed_pos(pos2(20.0, 20.0)).fade_in(false).show(ctx, |ui| Ui::within(ui, all));
                        } else {
                            crate::c_layers::Layer::new(Id::new("a"), Order::Middle, egui::UiKind::GenericArea).at(pos2(20.0, 20.0)).show(ctx, all);
                        }
                    });
                }
                places
            });
            for ((a, b), s) in a.iter().zip(&b).zip(&texts) {
                // (egui gives nearly equal sizes the height of the first one: a pixel, which moves the labels below.)
                let room = 1.0 / scale + 0.04;
                let near = (a.0.min.x - b.0.min.x).abs() < 0.04 && (a.0.height() - b.0.height()).abs() < room && (a.0.min.y - b.0.min.y).abs() < 4.0 * room;
                let same = (a.0.width() - b.0.width()).abs() < room;
                other += !same as usize;
                assert!(near && (same || b.0.width() < width + 1.04) && a.1 == b.1, "seed {seed}, {s:?}, width {width}, size {size}, scale {scale}: {a:?} {b:?}");
                tips += a.1 as usize;
                all += 1;
            }
        }
        assert!(all == 1600 && tips > 100 && other < 30, "{all} {tips} {other}");
    }

    #[test]
    fn keeps_the_right_end() {
        let ctx = Context::default();
        crate::theme::apply(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            let path = "/home/someone/Müsic/Recordings of today";
            let fit = |room, keep| Line::fit(ctx, path, FontId::proportional(12.0), Color32::WHITE, room, keep);
            let (all, cut) = fit(1000.0, Keep::End);
            assert!(!cut && all.text() == path);
            for room in 20..200 {
                let (end, cut) = fit(room as f32, Keep::End);
                assert!(cut && path.ends_with(end.text().strip_prefix('…').unwrap()) && end.size().x <= room as f32 + 1.0);
                let (start, cut) = fit(room as f32, Keep::Start);
                assert!(cut && path.starts_with(start.text().strip_suffix('…').unwrap()) && start.size().x <= room as f32 + 1.0);
            }
        });
    }
}
