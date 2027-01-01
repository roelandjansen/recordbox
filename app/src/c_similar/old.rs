//! Related Tracks and Track Suggestion as they were drawn before, for the comparison with the C library.

use super::{Row, Top, CRITERIA, LIST, SHOWS, SOURCE, TARGET};
use crate::c_text::Texts;
use crate::theme::*;
use crate::ui_feel::{hl, outside, sel_col};
use egui::StrokeKind;
use crate::gui::old::{Painter, Shape};
use crate::gui::{pos2, vec2, Align2, Color32, Pos2, Rect, Stroke};
use crate::gui::Sense;
use crate::ui::Ui;

const NAME: f32 = 11.5;
const SMALL: f32 = 9.75;

fn atom(p: &Painter, c: Pos2, rx: f32, ry: f32, w: f32, col: Color32) {
    for k in 0..3 {
        let rot = std::f32::consts::FRAC_PI_2 + k as f32 * std::f32::consts::PI / 3.0;
        let pts: Vec<Pos2> = (0..=40)
            .map(|i| {
                let a = i as f32 / 40.0 * std::f32::consts::TAU;
                let (x, y) = (rx * a.cos(), ry * a.sin());
                c + vec2(x * rot.cos() - y * rot.sin(), x * rot.sin() + y * rot.cos())
            })
            .collect();
        p.add(Shape::line(pts, Stroke::new(w, col)));
    }
    p.circle_filled(c, w * 1.1, col);
}

/// Skin subBrows_related_sort_off_btn (12 x 13): an outlined sheet with three rows.
fn sheet(p: &Painter, c: Pos2, col: Color32) {
    let r = Rect::from_center_size(c, vec2(12.0, 13.0));
    p.rect_stroke(r, 2.0, Stroke::new(1.0_f32, col), StrokeKind::Inside);
    for y in [4.0, 6.0, 8.0] {
        p.rect_filled(Rect::from_min_max(r.min + vec2(3.0, y), r.min + vec2(9.0, y + 1.0)), 0.0, col);
    }
}

fn note(p: &Painter, r: Rect, col: Color32) {
    let q = |x: f32, y: f32| r.min + vec2(x, y) * (r.width() / 14.0);
    p.add(Shape::ellipse_filled(q(5.24, 10.45), vec2(2.16, 2.15) * (r.width() / 14.0), col));
    p.rect_filled(Rect::from_min_max(q(5.95, 1.4), q(7.39, 10.38)), 0.0, col);
    p.add(Shape::convex_polygon(vec![q(7.39, 1.4), q(10.85, 3.67), q(10.09, 4.83), q(6.67, 2.59)], col, Stroke::NONE));
}

pub fn top(ui: &mut Ui, r: Rect, m: &Top) -> u32 {
    let mut clicked = 0;
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    p.rect_filled(r, 0.0, BG2);
    let (l, t, right) = (r.min.x, r.min.y, r.max.x);
    for y in [26.0, 53.0] {
        p.rect_filled(Rect::from_min_max(pos2(l, t + y), pos2(right, t + y + 1.0)), 0.0, BG);
    }
    p.rect_filled(Rect::from_min_max(pos2(l, t + 80.0), r.max), 0.0, BG);
    let mut react = |r: Rect, id: u32| {
        let resp = crate::c_react::at(ui, r, ui.id().with((id, m.suggestion)), Sense::click());
        if resp.clicked() {
            clicked = id;
        }
        resp
    };
    let tile = Rect::from_min_size(pos2(l + 11.0, t + 4.0), vec2(18.0, 18.0));
    let tresp = react(Rect::from_min_max(tile.min, pos2(right - 62.0, tile.max.y)), LIST);
    if m.suggestion {
        let st = Rect::from_center_size(tile.center(), vec2(16.0, 16.0));
        p.rect_filled(st, 2.0, hl(&tresp, gy(0x323232), gy(0x3E3E3E)));
        atom(&p, st.center(), 6.0, 2.2, 1.0, WHITE.c());
    } else {
        p.rect_filled(tile, 2.0, hl(&tresp, BTN.c(), gy(0x3A3A3A)));
        crate::c_marks::related(&p, tile, WHITE.c(), BTN.c());
        let gc = pos2(right - 25.5, t + 13.0);
        react(Rect::from_center_size(gc, vec2(20.0, 20.0)), CRITERIA);
        // (Its wheel was drawn a little differently from that of the header.)
        crate::c_marks::gear(&p, gc, 1.0, if m.criteria_open { BLUE.c() } else { WHITE.c() }, BG2.c());
    }
    p.write(pos2(l + 30.5, t + 13.0), Align2::LEFT_CENTER, &m.name, rb(NAME), WHITE.c());
    p.rect_filled(Rect::from_min_max(pos2(right - 60.0, t), pos2(right - 59.0, t + 26.0)), 0.0, BG);
    let all = [(0, "LIST", 10.0, 60.0), (1, "MASTER", 76.0, 60.0), (2, "A", 142.0, 16.0), (3, "B", 164.0, 16.0)];
    for (k, label, x, w) in all.into_iter().take(if m.two { 4 } else { 3 }) {
        let br = Rect::from_min_size(pos2(l + x, t + 32.0), vec2(w, 16.0));
        let resp = react(br, SOURCE + k);
        p.rect_stroke(br, 2.0, Stroke::new(1.0_f32, if m.source == k { BLUE.c() } else { hl(&resp, OFF.c(), gy(0x8C8C8C)) }), StrokeKind::Inside);
        p.write(br.center() + vec2(0.0, 0.5), Align2::CENTER_CENTER, label, rb_bold(if k >= 2 { 9.75 } else { 9.0 }), if k >= 2 { BLUE.c() } else { WHITE.c() });
    }
    note(&p, Rect::from_min_size(pos2(right - 78.5, t + 33.0), vec2(14.0, 14.0)), WHITE.c());
    p.write(pos2(right - 62.0, t + 40.0), Align2::LEFT_CENTER, &m.track, rb(NAME), WHITE.c());
    let tt = Rect::from_min_size(pos2(l + 11.0, t + 58.0), vec2(18.0, 18.0));
    let tr = react(Rect::from_min_max(tt.min, pos2(l + 160.0, tt.max.y)), TARGET);
    p.rect_filled(tt, 2.0, hl(&tr, BTN.c(), gy(0x3A3A3A)));
    for y in [5.0, 8.5, 12.0] {
        p.rect_filled(Rect::from_min_max(tt.min + vec2(4.5, y - 1.0), tt.min + vec2(13.5, y + 1.0)), 0.0, gy(0xC9C9C9));
    }
    p.write(pos2(l + 32.5, t + 67.0), Align2::LEFT_CENTER, &m.target, rb(NAME), WHITE.c());
    let ir = react(Rect::from_min_max(pos2(l + 164.0, t + 58.0), pos2(l + 250.0, t + 76.0)), SHOWS);
    sheet(&p, pos2(l + 174.0, t + 67.0), hl(&ir, DIM.c(), WHITE.c()));
    p.write(pos2(l + 185.0, t + 67.0), Align2::LEFT_CENTER, &m.shows, rb(NAME), WHITE.c());
    clicked
}

pub fn rows(ui: &mut Ui, r: Rect, first: u32, rows: &[Row]) -> Vec<u32> {
    let mut clicked = vec![];
    let p = ui.painter().clone();
    for (n, row) in rows.iter().enumerate() {
        let number = first + n as u32;
        let rr = Rect::from_min_size(pos2(r.min.x, r.min.y + n as f32 * 30.0), vec2(r.width(), 30.0));
        let resp = crate::c_react::at(ui, rr, ui.id().with(number), Sense::click_and_drag());
        if resp.clicked() {
            clicked.push(number);
        }
        let _sel_dark = dark_scope(row.selected);
        p.rect_filled(rr, 0.0, sel_col(resp.id, row.selected, outside(if number % 2 == 1 { BG1 } else { BG2 }), ROW_SEL.c()));
        let ar = Rect::from_min_size(rr.min, vec2(30.0, 30.0));
        match row.picture {
            Some((tex, tint)) => {
                p.image(tex, ar, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
            }
            None => {
                p.rect_filled(ar, 0.0, gy(0x101010));
                p.circle_filled(ar.center(), 10.0, gy(0x1E1E1E));
                p.circle_filled(ar.center(), 2.6, gy(0x101010));
            }
        }
        p.write(pos2(rr.min.x + 35.5, rr.min.y + 8.5), Align2::LEFT_CENTER, &row.title, rb(NAME), if row.missing { DIM.c() } else { WHITE.c() });
        p.write(pos2(rr.min.x + 35.5, rr.min.y + 21.5), Align2::LEFT_CENTER, &row.artist, rb(SMALL), WHITE.c());
        let edge = rr.max.x + 12.0;
        let y = rr.min.y + 22.25;
        p.write(pos2(edge - if row.key.is_empty() { 20.0 } else { 70.0 }, y), Align2::RIGHT_CENTER, &row.value, rb(SMALL), WHITE.c());
        p.write(pos2(edge - 59.5, y), Align2::LEFT_CENTER, &row.key, rb(SMALL), WHITE.c());
        for s in 0..row.stars.map_or(0, |_| 5) {
            let on = row.stars.unwrap() > s;
            // (Its stars were drawn a little differently from those of INFO.)
            crate::c_marks::star(&p, pos2(edge - 98.0 + s as f32 * 14.0, y), on, if on { WHITE.c() } else { OFF.c() });
        }
    }
    clicked
}
