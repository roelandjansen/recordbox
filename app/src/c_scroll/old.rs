//! The scroll bar as it was drawn before, for the comparison with the C library.

use super::Scroll;
use crate::theme::*;
use crate::gui::{pos2, vec2, Rect};
use crate::gui::Sense;
use crate::ui::Ui;

pub fn show(s: &Scroll, ui: &mut Ui, r: Rect) {
    let track = Rect::from_min_max(pos2(r.min.x, r.min.y + s.top), pos2(r.max.x, r.min.y + s.top + s.shown));
    let p = ui.painter();
    p.rect_filled(Rect::from_min_max(r.min, pos2(r.max.x, r.min.y + s.top)), 0.0, BG2);
    p.rect_filled(track, 0.0, gy(0x000000));
    p.rect_filled(Rect::from_min_max(pos2(r.min.x + 1.0, r.max.y - 11.0), pos2(r.min.x + 11.0, r.max.y - 1.0)), 0.0, SCROLL);
    if s.all > s.shown + 0.5 {
        let len = (track.height() * s.shown / s.all).max(16.0).min(track.height());
        let y0 = track.min.y + (track.height() - len) * (s.at / (s.all - s.shown).max(1.0)).clamp(0.0, 1.0);
        let thumb = Rect::from_min_size(pos2(track.min.x + 2.0, y0), vec2(8.0, len));
        let resp = crate::c_react::at(ui, track, ui.id().with("list_vbar"), Sense::drag());
        let hot = crate::motion::mix(gy(0x323232), gy(0x4A4A4A), crate::ui_feel::hot(&resp));
        ui.painter().rect_filled(thumb, 2.0, if resp.dragged() { gy(0x5A5A5A) } else { hot });
    }
}
