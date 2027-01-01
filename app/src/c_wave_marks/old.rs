//! What is over the waveform of a deck as it was drawn before, for the comparison with the C library. It was only for a time
//! that runs to the right. The differences with what was here: DRUM CAPTURE is not cut off at the strip with zoom, which is
//! over it now, and all parts are in one order.

use super::*;
use crate::c_text::Texts;
use crate::theme::*;
use crate::ui_perf_layouts::arial_b;
use crate::gui::{vec2, Align2, Color32, Stroke};
use crate::gui::{FontId, Sense};

pub fn marks(s: &Marks, ui: &mut Ui, r: Rect) -> u32 {
    let mut used = 0;
    let p = ui.painter().with_clip_rect(r);
    let x_of = |t: f64| r.center().x + ((t - s.wave.position) * s.wave.scale) as f32;
    let there = |s: &Span| s.to > s.from;
    let part = |s: &Span| Rect::from_min_max(pos2(x_of(s.from), r.min.y), pos2(x_of(s.to), r.max.y)).intersect(r);

    if s.cuts && !there(&s.cut) {
        if crate::c_react::at(ui, r, ui.id().with("capnone"), Sense::click()).clicked() {
            used = NO_CUT;
        }
    } else if s.cuts && part(&s.cut).width() > 0.0 {
        p.rect_filled(part(&s.cut), 0.0, Color32::from_rgba_unmultiplied(20, 115, 235, 50));
        if crate::c_react::at(ui, part(&s.cut), ui.id().with("cappick"), Sense::drag()).drag_started() {
            used = CUT;
        }
    }

    for (range, rising) in [(&s.fade_in, true), (&s.fade_out, false)] {
        if !there(range) {
            continue;
        }
        let (xa, xb) = (x_of(range.from), x_of(range.to));
        if xb < r.min.x || xa > r.max.x {
            continue;
        }
        p.rect_filled(Rect::from_min_max(pos2(xa, r.min.y), pos2(xb, r.max.y)), 0.0, BLUE.gamma_multiply(0.18));
        let (ya, yb) = if rising { (r.max.y - 2.0, r.min.y + 2.0) } else { (r.min.y + 2.0, r.max.y - 2.0) };
        p.line_segment([pos2(xa, ya), pos2(xb, yb)], Stroke::new(1.0_f32, BLUE));
        for x in [xa, xb] {
            p.line_segment([pos2(x, r.min.y), pos2(x, r.max.y)], Stroke::new(1.0_f32, BLUE));
        }
    }

    if let Some(b) = &s.slices {
        for k in 0..8usize {
            let (x0, x1) = (x_of(b[k]), x_of(b[k + 1]));
            if x1 < r.min.x || x0 > r.max.x {
                continue;
            }
            let sec = Rect::from_min_max(pos2(x0, r.min.y), pos2(x1, r.max.y));
            let lit = s.slice == Some(k);
            p.rect_filled(sec, 0.0, if lit { Color32::from_rgba_unmultiplied(20, 115, 235, if s.again { 90 } else { 50 }) } else { Color32::from_rgba_unmultiplied(255, 255, 255, if k % 2 == 0 { 16 } else { 8 }) });
            p.line_segment([pos2(x0, r.min.y), pos2(x0, r.max.y)], Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 120)));
            p.write(pos2(x0 + 4.0, r.min.y + 3.0), Align2::LEFT_TOP, format!("{}", k + 1), FontId::proportional(9.0), Color32::from_rgba_unmultiplied(255, 255, 255, 200));
        }
        let xe = x_of(b[8]);
        p.line_segment([pos2(xe, r.min.y), pos2(xe, r.max.y)], Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 120)));
        if let Some(t) = s.behind {
            let x = x_of(t);
            p.line_segment([pos2(x, r.min.y), pos2(x, r.max.y)], Stroke::new(1.5_f32, hex(0xFFD80A)));
        }
    }

    let col = if s.censors { Color32::from_rgba_unmultiplied(147, 133, 14, 110) } else { Color32::from_rgba_unmultiplied(150, 150, 150, 70) };
    for reg in &s.censored {
        let (x0, x1) = (x_of(reg.from), x_of(reg.to));
        if x1 < r.min.x || x0 > r.max.x {
            continue;
        }
        p.rect_filled(Rect::from_min_max(pos2(x0, r.min.y), pos2(x1.max(x0 + 1.0), r.max.y)), 0.0, col);
    }
    if let Some(t) = s.censor_from {
        let x = x_of(t);
        p.line_segment([pos2(x, r.min.y), pos2(x, r.max.y)], Stroke::new(1.5_f32, hex(0x93850E)));
    }

    if there(&s.drums) && part(&s.drums).width() > 0.0 {
        p.rect_filled(part(&s.drums), 0.0, Color32::from_rgba_unmultiplied(0x82, 0x14, 0xEB, 102));
        if crate::c_react::at(ui, part(&s.drums), ui.id().with("gc_capture_drag"), Sense::drag()).drag_started() {
            used = DRUMS;
        }
    }
    used
}

pub fn dragged(ui: &Ui, pp: Pos2, what: Dragged) {
    let lp = ui.painter();
    if what == Dragged::Drums {
        lp.rect_filled(Rect::from_min_size(pp + vec2(10.0, 4.0), vec2(40.0, 14.0)), 2.0, Color32::from_rgba_unmultiplied(0x82, 0x14, 0xEB, 160));
        return;
    }
    let g = Rect::from_center_size(pp, vec2(90.0, 22.0));
    lp.rect_filled(g, 2.0, Color32::from_rgba_unmultiplied(20, 115, 235, 160));
    lp.write(g.center(), Align2::CENTER_CENTER, if what == Dragged::Slicer { "SLICER" } else { "LOOP" }, arial_b(11.0), WHITE.c());
}
