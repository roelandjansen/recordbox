//! Legibility check for the screenshots (`PREPDECK_CONTRAST=<file.tsv>` with `--screenshot`):
//! every text run of the frame that is saved, with its colour and its rectangle in points, so
//! that a script can measure the contrast against the pixels behind it in the saved picture
//! (`checks/ui-compare/light-2026-11-28/tools/contrast.py`).

use eframe::egui;

/// Writes one line per text shape: layer, x0, y0, x1, y1 (points, clipped), colour #RRGGBBAA,
/// text (tabs and line breaks replaced by spaces).
pub fn dump(ctx: &egui::Context, path: &str) {
    let mut order: Vec<egui::LayerId> = vec![egui::LayerId::background()];
    order.extend(ctx.memory(|m| m.layer_ids().collect::<Vec<_>>()).into_iter().filter(|l| *l != egui::LayerId::background()));
    let mut out = String::from("layer\tx0\ty0\tx1\ty1\tcolour\ttext\n");
    // (The areas, back to front, so that text under a window or pop-up can be left out.)
    for id in &order {
        if let Some(r) = ctx.memory(|m| m.area_rect(id.id)) {
            out.push_str(&format!("#area {}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t\t\n", id.short_debug_format(), r.min.x, r.min.y, r.max.x, r.max.y));
        }
    }
    ctx.graphics(|g| {
        for id in &order {
            let Some(list) = g.get(*id) else { continue };
            for cs in list.all_entries() {
                collect(&cs.shape, cs.clip_rect, id, &mut out);
            }
        }
    });
    DRAWN.with_borrow(|(of, list)| {
        for (id, r, color, text) in list.iter().filter(|_| *of == ctx.cumulative_pass_nr()) {
            line(id, *r, *color, text, &mut out);
        }
    });
    let _ = std::fs::write(path, out);
}

fn line(id: &egui::LayerId, r: egui::Rect, color: egui::Color32, text: &str, out: &mut String) {
    if r.width() < 1.0 || r.height() < 1.0 || text.trim().is_empty() {
        return;
    }
    let [r8, g8, b8, a8] = color.to_srgba_unmultiplied();
    let text: String = text.chars().map(|ch| if ch == '\t' || ch == '\n' { ' ' } else { ch }).take(60).collect();
    out.push_str(&format!("{}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t#{r8:02X}{g8:02X}{b8:02X}{a8:02X}\t{text}\n", id.short_debug_format(), r.min.x, r.min.y, r.max.x, r.max.y));
}

fn collect(shape: &egui::Shape, clip: egui::Rect, id: &egui::LayerId, out: &mut String) {
    match shape {
        egui::Shape::Vec(v) => v.iter().for_each(|s| collect(s, clip, id, out)),
        egui::Shape::Text(t) => {
            let r = t.galley.rect.translate(t.pos.to_vec2()).intersect(clip);
            let sec = t.galley.job.sections.first().map(|s| s.format.color).unwrap_or(t.fallback_color);
            let c = t.override_text_color.unwrap_or(if sec == egui::Color32::PLACEHOLDER { t.fallback_color } else { sec });
            line(id, r, c.gamma_multiply(t.opacity_factor), t.galley.text(), out);
        }
        _ => {}
    }
}

/// A text that C draws: (its layer, where, clipped, its colour, the text).
type Drawn = (egui::LayerId, egui::Rect, egui::Color32, String);
thread_local! { static DRAWN: std::cell::RefCell<(u64, Vec<Drawn>)> = const { std::cell::RefCell::new((0, Vec::new())) }; }

pub fn wanted() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("PREPDECK_CONTRAST").is_some())
}

/// egui gets only triangles of the texts that C draws, so these are told here.
pub fn note(p: &egui::Painter, r: egui::Rect, color: egui::Color32, text: &str) {
    if !wanted() {
        return;
    }
    let pass = p.ctx().cumulative_pass_nr();
    DRAWN.with_borrow_mut(|(of, list)| {
        if *of != pass {
            *of = pass;
            list.clear();
        }
        list.push((p.layer_id(), r.intersect(p.clip_rect()), color, text.to_owned()));
    });
}
