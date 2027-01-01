//! Legibility check for the screenshots (`PREPDECK_CONTRAST=<file.tsv>` with `--screenshot`):
//! every text run of the frame that is saved, with its colour and its rectangle in points, so
//! that a script can measure the contrast against the pixels behind it in the saved picture
//! (`checks/ui-compare/light-2026-11-28/tools/contrast.py`).


/// Writes one line per text: layer, x0, y0, x1, y1 (points, clipped), colour #RRGGBBAA,
/// text (tabs and line breaks replaced by spaces).
pub fn dump(ctx: &crate::context::Context, path: &str) {
    let mut order: Vec<crate::gui::LayerId> = vec![crate::gui::LayerId::background()];
    order.extend(crate::c_layers::all(ctx).into_iter().filter(|l| *l != crate::gui::LayerId::background()));
    let mut out = String::from("layer\tx0\ty0\tx1\ty1\tcolour\ttext\n");
    // (The areas, back to front, so that text under a window or pop-up can be left out.)
    for id in &order {
        if let Some(r) = crate::c_layers::area_of(ctx, id.id) {
            out.push_str(&format!("#area {}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t\t\n", id.short_debug_format(), r.min.x, r.min.y, r.max.x, r.max.y));
        }
    }
    DRAWN.with_borrow(|(of, list)| {
        for (id, r, color, text) in list.iter().filter(|_| *of == ctx.cumulative_pass_nr()) {
            line(id, *r, *color, text, &mut out);
        }
    });
    let _ = std::fs::write(path, out);
}

fn line(id: &crate::gui::LayerId, r: crate::gui::Rect, color: crate::gui::Color32, text: &str, out: &mut String) {
    if r.width() < 1.0 || r.height() < 1.0 || text.trim().is_empty() {
        return;
    }
    let [r8, g8, b8, a8] = color.to_srgba_unmultiplied();
    let text: String = text.chars().map(|ch| if ch == '\t' || ch == '\n' { ' ' } else { ch }).take(60).collect();
    out.push_str(&format!("{}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t#{r8:02X}{g8:02X}{b8:02X}{a8:02X}\t{text}\n", id.short_debug_format(), r.min.x, r.min.y, r.max.x, r.max.y));
}

/// A text that C draws: (its layer, where, clipped, its colour, the text).
type Drawn = (crate::gui::LayerId, crate::gui::Rect, crate::gui::Color32, String);
thread_local! { static DRAWN: std::cell::RefCell<(u64, Vec<Drawn>)> = const { std::cell::RefCell::new((0, Vec::new())) }; }

pub fn wanted() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("PREPDECK_CONTRAST").is_some())
}

/// Only triangles are drawn, so the texts are told here.
pub fn note(p: &crate::painter::Painter, r: crate::gui::Rect, color: crate::gui::Color32, text: &str) {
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
