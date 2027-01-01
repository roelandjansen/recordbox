//! The column browser as it was drawn before, for the comparison with the C library.

use super::Row;
use crate::c_text::Texts;
use crate::theme::*;
use crate::gui::{pos2, vec2, Align2, Rect, Stroke};
use crate::gui::Sense;
use crate::ui::Ui;

pub fn head(ui: &Ui, r: Rect) {
    let p = ui.painter().with_clip_rect(ui.clip_rect());
    p.rect_filled(r, 0.0, BG1);
    let w = r.width() / 3.0;
    for (i, name) in ["Genre", "Artist", "Album"].iter().enumerate() {
        let cr = Rect::from_min_size(pos2(r.min.x + w * i as f32, r.min.y), vec2(w, r.height()));
        if i > 0 {
            p.line_segment([pos2(cr.min.x, cr.min.y), pos2(cr.min.x, cr.max.y)], Stroke::new(1.0_f32, BG));
        }
        let hr = Rect::from_min_size(cr.min, vec2(w, 14.0));
        p.rect_filled(hr, 0.0, BG2);
        p.write(pos2(hr.min.x + 6.0, hr.center().y), Align2::LEFT_CENTER, *name, rb(11.0), WHITE.c());
    }
}

pub fn rows(ui: &mut Ui, r: Rect, first: usize, rows: &[Row]) -> Option<usize> {
    let mut pick = None;
    for (n, row) in rows.iter().enumerate() {
        let rr = Rect::from_min_size(r.min + vec2(0.0, 16.0 * n as f32), vec2(r.width(), 16.0));
        let resp = crate::c_react::at(ui, rr, ui.id().with(first + n), Sense::click());
        // (The white of a chosen one was black in Light.)
        let _dark = dark_scope(row.chosen);
        if row.chosen {
            ui.painter().rect_filled(rr, 0.0, BLUE);
        } else if let Some(c) = crate::ui_feel::hover_fill(&resp, BG2) {
            ui.painter().rect_filled(rr, 0.0, c);
        }
        let color = if row.chosen { WHITE.c() } else { TEXT.c() };
        let at = ui.painter().write(pos2(rr.min.x + 6.0, rr.center().y), Align2::LEFT_CENTER, &row.name, rb(11.0), color);
        ui.painter().write(pos2(at.max.x, rr.center().y), Align2::LEFT_CENTER, format!(" ({})", row.tracks), rb(11.0), color);
        if resp.clicked() {
            pick = Some(first + n);
        }
    }
    pick
}
