//! Labels in one line that are cut to their room, with "…" in place of the rest (c/ui/text.h). A tip shows all of it.

use crate::c_menu::{Items, RightMenu};
use crate::c_text::{Keep, Line, Texts};
use crate::c_tip::Tips;
use eframe::egui::{Color32, FontId, Response, Sense, Ui, WidgetInfo, WidgetType};

/// As wide as there is room at most. The right mouse button offers to copy the whole text.
pub fn cut(ui: &mut Ui, text: &str, font: FontId, color: Color32) -> Response {
    let (line, cut) = Line::fit(ui.ctx(), text, font, color, ui.available_width(), Keep::Start);
    let (r, resp) = ui.allocate_exact_size(line.size(), Sense::click());
    let enabled = ui.is_enabled();
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Label, enabled, text));
    if ui.is_rect_visible(r) {
        ui.painter().put(r.min, &line);
    }
    if !text.is_empty() {
        resp.right_menu(|ui| {
            if ui.item("Copy").clicked() {
                ui.ctx().copy_text(text.to_string());
                ui.close_menu();
            }
        });
    }
    if cut {
        resp.tip(text)
    } else {
        resp
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{self, pos2, vec2, Context, Event, Id, LayerId, Order, Rect, RichText, ViewportId, ViewportInfo};
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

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
                        egui::Area::new(Id::new("a")).fixed_pos(pos2(20.0, 20.0)).fade_in(false).show(ctx, |ui| {
                            ui.set_max_width(width);
                            let mut one = |ui: &mut Ui, s: &str| {
                                let r = if i == 0 { ui.add(egui::Label::new(RichText::new(s).size(size)).truncate()) } else { cut(ui, s, FontId::proportional(size), Color32::WHITE) };
                                let tip = LayerId::new(Order::Tooltip, r.id.with(0usize));
                                places.push((r.rect, ctx.memory(|m| m.areas().is_visible(&tip))));
                            };
                            if grid {
                                egui::Grid::new("g").num_columns(1).show(ui, |ui| {
                                    for s in &texts {
                                        one(ui, s);
                                        ui.end_row();
                                    }
                                });
                            } else {
                                texts.iter().for_each(|s| one(ui, s));
                            }
                        });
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
