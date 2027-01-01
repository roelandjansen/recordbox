//! The PAD EDITOR as it was drawn before, for the comparison with the C library. The difference with what was here: a click on
//! TEMPLATES is none while it cannot be used.

use super::*;
use crate::c_text::Texts;
use crate::gui::old::Painter;
use crate::gui::{pos2, Align2, Color32, Pos2, Stroke};
use crate::gui::FontId;

const W: f32 = 640.0;
const TAB_H: f32 = 30.0;
const BG: u32 = 0x323232;
const STRIP: u32 = 0x000000;
const FILL: u32 = 0x191919;
const OUTLINE: u32 = 0x969696;
const LABEL: u32 = 0xC8C8C8;
const ON: u32 = 0x1473EB;

fn arial(size: f32) -> FontId {
    FontId::proportional(size * 0.87)
}

fn triangle_down(p: &Painter, c: Pos2, w: f32, h: f32, col: Color32) {
    p.add(crate::gui::old::Shape::convex_polygon(vec![pos2(c.x - w / 2.0, c.y - h / 2.0), pos2(c.x + w / 2.0, c.y - h / 2.0), pos2(c.x, c.y + h / 2.0)], col, Stroke::NONE));
}

pub fn editor(s: &Editor, ui: &mut Ui, rect: Rect) -> Used {
    let mut used = Used::default();
    let o = rect.min;
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(o + vec2(x, y), vec2(w, h));
    let p = ui.painter().clone();
    p.rect_filled(rect, 0.0, hex(BG));
    p.rect_filled(Rect::from_min_size(o, vec2(W, TAB_H)), 0.0, hex(STRIP));
    for (k, name) in ["ASSIGN 1", "ASSIGN 2"].iter().enumerate() {
        let tr = at(124.0 * k as f32, 0.0, 124.0, TAB_H);
        let resp = crate::c_react::at(ui, tr, ui.id().with(("petab", k)), Sense::click());
        let front = k as u32 == s.tab;
        p.rect_filled(tr, 0.0, if front { hex(BG) } else { hex(FILL) });
        p.write(tr.center(), Align2::CENTER_CENTER, *name, arial(TAB_H * 0.45), if front { Color32::WHITE } else { hex(LABEL) });
        if resp.clicked() {
            used.clicked = TAB + k as u32;
        }
    }
    p.write(o + vec2(25.0, 54.0 + 7.5), Align2::LEFT_CENTER, "PERFORMANCE MODE", arial(12.0), hex(LABEL));
    p.write(o + vec2(25.0, 171.0 + 7.5), Align2::LEFT_CENTER, "PERFORMANCE PADS", arial(12.0), hex(LABEL));
    for i in 0..8usize {
        let br = at(25.0 + 150.0 * (i % 4) as f32, 86.0 + 35.0 * (i / 4) as f32, 140.0, 25.0);
        let resp = crate::c_react::at(ui, br, ui.id().with(("pemode", i)), Sense::click());
        let on = i as u32 == s.mode;
        p.rect_filled(br, 0.0, hex(FILL));
        p.rect_stroke(br, 0.0, Stroke::new(1.0_f32, if on { hex(ON) } else { hex(OUTLINE) }), egui::StrokeKind::Inside);
        let col = if on { hex(ON) } else { hex(LABEL) };
        p.with_clip_rect(br).write(br.min + vec2(10.0, br.height() / 2.0), Align2::LEFT_CENTER, &s.modes[i], arial(14.0), col);
        let arrow = Rect::from_min_size(br.min + vec2(122.0, 4.0), vec2(10.0, 16.0));
        triangle_down(&p, arrow.center(), 7.0, 4.0, col);
        if resp.clicked() {
            used = Used { clicked: MODE + i as u32, list: resp.interact_pointer_pos().is_some_and(|pp| pp.x >= br.min.x + 110.0) };
        }
    }
    let tr = at(25.0, 203.0, 140.0, 30.0);
    p.rect_filled(tr, 2.0, hex(FILL));
    let tcol = if s.own { hex(LABEL) } else { hex(0x646464) };
    p.write(tr.min + vec2(10.0, tr.height() / 2.0), Align2::LEFT_CENTER, "TEMPLATES", arial(14.0), tcol);
    triangle_down(&p, tr.min + vec2(127.0, 15.0), 10.0, 4.0, tcol);
    if s.own && crate::c_react::at(ui, tr, ui.id().with("petemplates"), Sense::click()).clicked() {
        used.clicked = TEMPLATES;
    }
    for k in 0..16usize {
        let pr = at(25.0 + 150.0 * (k % 4) as f32, 243.0 + 80.0 * (k / 4) as f32, 140.0, 70.0);
        p.rect_filled(pr, 2.0, hex(FILL));
        let pc = p.with_clip_rect(pr);
        pc.write(pr.min + vec2(10.0, 14.5), Align2::LEFT_CENTER, &s.pads[k][0], arial(14.0), hex(LABEL));
        pc.write(pr.min + vec2(10.0, 45.0), Align2::LEFT_CENTER, &s.pads[k][1], arial(12.0), Color32::WHITE);
        if s.own {
            let ar = Rect::from_min_size(pr.min + vec2(122.0, 6.0), vec2(10.0, 16.0));
            triangle_down(&p, ar.center(), 7.0, 4.0, hex(LABEL));
            if crate::c_react::at(ui, pr, ui.id().with(("pepad", k)), Sense::click()).clicked() {
                used.clicked = PAD + k as u32;
            }
        }
    }
    used
}
