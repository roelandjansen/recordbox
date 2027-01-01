//! A row of the list of tracks as it was drawn before, for the comparison with the C library. Its stars are those of all
//! other lists now, which are a little smaller.

use super::{Analysis, Kind, State, TrackRow};
use crate::c_text::Texts;
use crate::theme::*;
use egui::StrokeKind;
use crate::gui::old::{Painter, Shape};
use crate::gui::{pos2, vec2, Align2, Color32, Pos2, Rect, Stroke};
use crate::gui::FontId;
use crate::ui::Ui;

fn attribute_icon(p: &Painter, o: Pos2, k: f32, col: Color32) {
    let at = |x: f32, y: f32| o + vec2(x * k, y * k);
    for (x0, y0, x1, y1) in [(0.0, 0.0, 2.0, 16.0), (4.0, 4.0, 6.0, 12.0)] {
        p.rect_filled(Rect::from_min_max(at(x0, y0), at(x1, y1)), 0.0, col);
    }
    for pts in [vec![(13.0, 15.0), (9.0, 11.0), (15.0, 5.0), (19.0, 9.0)], vec![(12.0, 3.0), (14.0, 3.0), (14.0, 4.029), (12.0, 5.979)], vec![(8.0, 1.0), (10.0, 1.0), (10.0, 8.0), (8.0, 10.0)], vec![(12.0, 16.0), (8.0, 16.0), (8.0, 12.0)]] {
        p.add(Shape::convex_polygon(pts.into_iter().map(|(x, y)| at(x, y)).collect(), col, Stroke::NONE));
    }
}

fn icon_tag_list(p: &Painter, c: Pos2, col: Color32) {
    let b = Rect::from_min_size(c + vec2(-6.0, -6.0), vec2(9.0, 10.0));
    p.rect_filled(b, 0.0, col);
    for k in 0..3 {
        let y = b.top() + 2.5 + k as f32 * 2.2;
        p.line_segment([pos2(b.left() + 1.8, y), pos2(b.right() - 1.8, y)], Stroke::new(1.0_f32, gy(0x000000)));
    }
    p.add(Shape::line(vec![c + vec2(-1.5, 2.0), c + vec2(1.2, 5.0), c + vec2(6.5, -1.0)], Stroke::new(1.8_f32, col)));
}

fn icon_missing(p: &Painter, c: Pos2) {
    p.add(Shape::convex_polygon(vec![c + vec2(0.0, -5.5), c + vec2(6.0, 5.0), c + vec2(-6.0, 5.0)], CAUTION_TX, Stroke::NONE));
    p.line_segment([c + vec2(0.0, -2.2), c + vec2(0.0, 1.6)], Stroke::new(1.5_f32, WHITE));
    p.circle_filled(c + vec2(0.0, 3.4), 0.9, WHITE);
}

fn icon_unsupported(p: &Painter, c: Pos2) {
    p.circle_stroke(c, 5.0, Stroke::new(1.5_f32, CAUTION_TX));
    p.line_segment([c + vec2(-3.5, 3.5), c + vec2(3.5, -3.5)], Stroke::new(1.5_f32, CAUTION_TX));
}

/// Padlock of a locked row (8 x 10).
fn lock(p: &Painter, c: Pos2, col: Color32, bg: Color32) {
    let g = |x0: f32, y0: f32, x1: f32, y1: f32| Rect::from_min_max(c + vec2(x0 - 4.0, y0 - 5.0), c + vec2(x1 - 4.0, y1 - 5.0));
    p.rect_filled(g(1.5, 0.0, 6.5, 6.0), 2.5, col);
    p.rect_filled(g(2.7, 1.2, 5.3, 6.0), 1.3, bg);
    p.rect_filled(g(0.0, 4.0, 8.0, 10.0), 0.0, col);
    p.rect_filled(g(3.5, 6.0, 4.5, 8.0), 0.0, bg);
}

fn ring(p: &Painter, c: Pos2, rad: f32, from: f32, sweep: f32, s: Stroke) {
    let n = 24;
    let pts: Vec<Pos2> = (0..=n)
        .map(|i| {
            let a = from + sweep * i as f32 / n as f32;
            c + vec2(a.cos(), a.sin()) * rad
        })
        .collect();
    p.add(Shape::line(pts, s));
}

fn attribute_icons(t: &TrackRow, p: &Painter, cell: Rect) {
    let (edited, ty) = (t.status.edited, t.status.sampler);
    let col = hex(0x959595);
    let mut x = if edited && ty > 0 { cell.min.x + 0.5 } else if edited { cell.center().x - 7.0 } else { cell.center().x - 5.5 };
    let cy = cell.center().y;
    if edited {
        attribute_icon(p, pos2(x, cy - 6.0), 0.75, col);
        x += 16.0;
    }
    match ty {
        1 => {
            let o = pos2(x, cy - 4.5);
            p.add(Shape::convex_polygon(vec![o + vec2(5.195, 0.0), o + vec2(9.996, 4.5), o + vec2(5.195, 8.996)], col, Stroke::NONE));
            p.rect_filled(Rect::from_min_max(o + vec2(0.0, 4.0), o + vec2(5.2, 5.0)), 0.0, col);
        }
        2 => {
            let o = pos2(x, cy - 4.0);
            p.rect_stroke(Rect::from_min_max(o + vec2(3.0, 1.5), o + vec2(10.8, 6.4)), 1.4, Stroke::new(1.4_f32, col), StrokeKind::Middle);
            p.add(Shape::convex_polygon(vec![o + vec2(3.05, 0.87), o + vec2(5.7, 4.93), o + vec2(0.4, 4.93)], col, Stroke::NONE));
        }
        _ => {}
    }
}

fn status_cell(t: &TrackRow, ui: &Ui, r: Rect) {
    let p = ui.painter().with_clip_rect(r);
    let a = Rect::from_min_size(r.min, vec2(30.0, r.height()));
    let b = Rect::from_min_max(pos2((r.max.x - 30.0).max(a.max.x), r.min.y), r.max);
    for x in [a.max.x, b.min.x] {
        p.rect_filled(Rect::from_min_max(pos2(x - 1.0, r.min.y), pos2(x, r.max.y)), 0.0, BG);
    }
    attribute_icons(t, &p.with_clip_rect(a), a);
    let p = p.with_clip_rect(b);
    let cy = b.center().y;
    let s = &t.status;
    let paired = matches!(s.analysis, Analysis::Locked | Analysis::Done);
    let right = pos2(b.min.x + if paired { 21.5 } else { 14.5 }, cy);
    match s.state {
        State::Unsupported => icon_unsupported(&p, right),
        State::Missing => icon_missing(&p, right),
        State::LoadedDeck => {
            p.write(right, Align2::CENTER_CENTER, s.deck.to_string(), rb_bold(10.5), WHITE.c());
        }
        State::Loaded => {
            p.add(Shape::convex_polygon(vec![right + vec2(-3.5, -4.0), right + vec2(-3.5, 4.0), right + vec2(3.5, 0.0)], WHITE.c(), Stroke::NONE));
        }
        State::Analyzing => {
            let ic = pos2(b.min.x + 7.0, cy);
            ring(&p, ic, 4.6, 0.0, std::f32::consts::TAU, Stroke::new(1.4_f32, gy(0x4A4A4A)));
            ring(&p, ic, 4.6, s.turn, std::f32::consts::TAU * (0.15 + 0.85 * s.progress), Stroke::new(1.6_f32, BLUE));
            p.write(pos2(b.min.x + 13.0, cy), Align2::LEFT_CENTER, format!("{}%", (s.progress * 100.0) as i32), FontId::proportional(8.0), DIM2.c());
        }
        State::Tagged => icon_tag_list(&p, right, gy(0xA0A0A0)),
        State::Cued => {
            let (x, size) = if paired { (13.0, 7.8) } else { (4.0, 10.2) };
            p.write(pos2(b.min.x + x, cy + 0.6), Align2::LEFT_CENTER, "CUE", rb(size), DIM.c());
        }
        State::AtRest => {}
    }
    let occupied = s.state != State::AtRest;
    let left = pos2(b.min.x + if occupied { 7.5 } else { 14.5 }, cy - 0.5);
    match s.analysis {
        _ if s.state == State::Analyzing => {}
        Analysis::Locked => lock(&p, left, DIM.c(), BG.c()),
        Analysis::Done => crate::c_marks::star(&p, left, true, WHITE.c()),
        Analysis::Not if !occupied => {
            p.circle_stroke(left, 4.6, Stroke::new(1.3_f32, gy(0x787878)));
            p.circle_filled(left, 1.2, gy(0x787878));
        }
        _ => {}
    }
}

pub fn row(t: &TrackRow, ui: &mut Ui, rr: Rect) {
    ui.painter().rect_filled(rr, 0.0, t.ground);
    if t.edge {
        ui.painter().rect_stroke(rr, 0.0, Stroke::new(1.0_f32, hex(0x27567A)), StrokeKind::Inside);
    }
    let font = if t.bold { rb_bold(t.size) } else { rb(t.size) };
    let col = if t.missing { CAUTION_TX } else { TEXT.c() };
    let mut x = rr.min.x;
    for (i, c) in t.cells.iter().enumerate() {
        let r = Rect::from_min_size(pos2(x, rr.min.y), vec2(c.width, rr.height()));
        let p = ui.painter().with_clip_rect(r.shrink2(vec2(3.0, 0.0)));
        let left = pos2(r.min.x + 5.0, r.center().y);
        match c.kind {
            Kind::Nothing => {}
            Kind::Text => {
                p.write(left, Align2::LEFT_CENTER, &c.text, font.clone(), col);
            }
            Kind::Number => {
                p.write(pos2(r.max.x - 4.5, r.center().y), Align2::RIGHT_CENTER, &c.text, font.clone(), col);
            }
            Kind::Order => {
                p.write(pos2(r.min.x + 5.5, r.center().y), Align2::LEFT_CENTER, &c.text, font.clone(), col);
            }
            Kind::Fits => {
                ui.painter().rect_filled(Rect::from_min_max(pos2(r.min.x, r.min.y + 1.0), pos2(r.max.x - 1.0, r.max.y - 1.0)), 0.0, Color32::from_rgb(0x00, 0xFF, 0x00));
                p.write(left, Align2::LEFT_CENTER, &c.text, font.clone(), Color32::BLACK);
            }
            Kind::Status => status_cell(t, ui, r),
            Kind::Artwork => artwork(t, ui, &p, r, i),
            Kind::Stars => {
                for s in 0..5 {
                    crate::c_marks::star(&p, pos2(r.min.x + 14.0 + s as f32 * 16.0, r.center().y), t.stars > s, TEXT.c());
                }
            }
            Kind::Color => {
                if t.color != Color32::TRANSPARENT {
                    p.rect_filled(Rect::from_center_size(r.center(), vec2(12.0, 8.0)), 1.0, t.color);
                }
            }
        }
        x += c.width;
        if t.lines {
            ui.painter().rect_filled(Rect::from_min_max(pos2(x - 1.0, rr.min.y), pos2(x, rr.max.y)), 0.0, SCROLL);
        }
    }
}

fn artwork(t: &TrackRow, ui: &Ui, p: &Painter, r: Rect, i: usize) {
    if t.no_artwork {
        ui.painter().with_clip_rect(Rect::from_min_max(r.min, pos2(r.max.x - 1.0, r.max.y))).circle_filled(pos2(r.center().x - 0.5, r.min.y + 26.5), 24.5, if t.odd { gy(0x242424) } else { gy(0x1E1E1E) });
    }
    if let Some((tex, tint)) = t.picture {
        let cell = r.shrink2(vec2(0.0, 0.5));
        if t.whole {
            let s = cell.height().min(cell.width());
            p.image(tex, Rect::from_center_size(cell.center(), vec2(s, s)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
        } else {
            let band = (cell.height() / cell.width()).min(1.0);
            p.image(tex, cell, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, band)), tint);
        }
    }
    let a = if t.button { crate::ui_feel::near_amt(ui.id().with(("old", i)), t.plays || ui.of_egui().rect_contains_pointer(r.into())) } else { 0.0 };
    if a > 0.0 {
        let c = pos2(r.min.x + 10.0, r.center().y);
        let pp = ui.painter();
        let aw = crate::motion::fade(WHITE.c(), a);
        pp.circle_filled(c, 6.5, crate::motion::fade(Color32::from_black_alpha(190), a));
        pp.circle_stroke(c, 5.8, Stroke::new(1.0_f32, aw));
        if t.plays {
            pp.rect_filled(Rect::from_center_size(c, vec2(4.2, 4.2)), 0.0, aw);
        } else {
            pp.add(Shape::convex_polygon(vec![c + vec2(-1.8, -3.0), c + vec2(3.2, 0.0), c + vec2(-1.8, 3.0)], aw, Stroke::NONE));
        }
    }
}
