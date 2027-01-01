//! The row above the list of tracks as it was drawn before, for the comparison with the C library.

use super::{ListTitle, ART_PART, FOLDERS, SCOPE, TARGET, TRAFFIC};
use crate::c_text::Texts;
use crate::theme::*;
use crate::ui_feel::hl;
use egui::StrokeKind;
use crate::gui::old::{Painter, Shape};
use crate::gui::{pos2, vec2, Align2, Color32, CornerRadius, Rect, Stroke};
use crate::gui::Sense;
use crate::ui::Ui;

pub struct Places {
    pub title_w: f32,
    pub gx: f32,
    pub search: Rect,
}

impl Places {
    pub fn of(bar: Rect, sub: bool) -> Places {
        let (lead, group, tail, smin, smax) = if sub { (36.0, 55.5, 24.0, 183.0, 216.0) } else { (49.0, 253.0, 20.0, 98.0, 212.0) };
        let title_w = (bar.width() - (lead + group + 20.0 + smin + tail)).clamp(125.0, 340.0);
        let search_w = (bar.width() - title_w - lead - group - 20.0 - tail).clamp(smin, smax);
        let gx = if search_w >= smax { bar.max.x - tail - smax - 20.0 - group } else { bar.min.x + title_w + lead };
        let sx0 = gx + group + 20.0;
        Places { title_w, gx, search: Rect::from_min_max(pos2(sx0, bar.min.y + 1.0), pos2((sx0 + search_w).min(bar.max.x), bar.max.y - 1.0)) }
    }
}

/// Skin searchSelect: a 25 x 14 pt magnifier with its scope triangle.
fn search_select(p: &Painter, r: Rect, col: Color32) {
    let q = |x: f32, y: f32| r.min + vec2(x, y);
    p.circle_stroke(q(4.98, 5.5), 4.25, Stroke::new(1.7_f32, col));
    p.line_segment([q(8.3, 8.8), q(12.0, 12.5)], Stroke::new(2.1_f32, col));
    p.add(Shape::convex_polygon(vec![q(17.58, 4.98), q(24.4, 4.98), q(21.0, 9.37)], col, Stroke::NONE));
}

fn path_pulldown(p: &Painter, r: Rect, c: Color32) {
    let q = |x: f32, y: f32| r.min + vec2(x, y);
    p.add(Shape::convex_polygon(vec![q(5.09, 0.0), q(10.0, 6.0), q(7.82, 6.0), q(5.09, 2.79)], c, Stroke::NONE));
    p.add(Shape::convex_polygon(vec![q(5.09, 0.0), q(5.09, 2.79), q(2.37, 6.0), q(0.0, 6.0)], c, Stroke::NONE));
    p.add(Shape::convex_polygon(vec![q(4.91, 16.0), q(0.0, 10.0), q(2.18, 10.0), q(4.91, 13.21)], c, Stroke::NONE));
    p.add(Shape::convex_polygon(vec![q(4.91, 16.0), q(4.91, 13.21), q(7.63, 10.0), q(10.0, 10.0)], c, Stroke::NONE));
}

/// (Its corners, of which only the outer ones are round, were drawn in one piece.)
fn half(p: &Painter, r: Rect, inner: Rect) {
    p.rect_filled(r, 2.0, BTN);
    p.rect_filled(inner, CornerRadius::ZERO, BTN);
}

pub fn show(t: &ListTitle, ui: &mut Ui, bar: Rect) -> u32 {
    let mut clicked = 0;
    let p = ui.painter().with_clip_rect(bar.intersect(ui.clip_rect()));
    p.rect_filled(bar, 0.0, BG2);
    let l = Places::of(bar, t.sub);
    let mut react = |r: Rect, id: u32| {
        let resp = crate::c_react::at(ui, r.intersect(bar), ui.id().with(id), Sense::click());
        if resp.clicked() {
            clicked = id;
        }
        resp
    };
    p.write(pos2(bar.min.x + 10.0, bar.center().y), Align2::LEFT_CENTER, &t.title, rb(10.5), WHITE.c());
    let end = bar.min.x + l.title_w;
    p.rect_filled(Rect::from_min_max(pos2(end, bar.min.y), pos2(end + 1.0, bar.max.y)), 0.0, BG);
    if t.folders {
        let ar = Rect::from_center_size(pos2(end - 51.0, bar.center().y), vec2(10.0, 16.0));
        path_pulldown(&p, ar, hl(&react(ar.expand(4.0), FOLDERS), OFF.c(), DIM.c()));
    }
    if !t.sub && !t.idle {
        let pa = Rect::from_min_max(pos2(l.gx, bar.min.y + 5.0), pos2(l.gx + 80.0, bar.min.y + 21.0));
        let left = Rect::from_min_max(pa.min, pos2(pa.max.x - 16.5, pa.max.y));
        let right = Rect::from_min_max(pos2(pa.max.x - 16.0, pa.min.y), pa.max);
        half(&p, left, Rect::from_min_max(pos2(left.max.x - 3.0, left.min.y), left.max));
        half(&p, right, Rect::from_min_max(right.min, pos2(right.min.x + 3.0, right.max.y)));
        if t.traffic {
            p.rect_stroke(left, 2.0, Stroke::new(1.0_f32, BLUE), StrokeKind::Inside);
            for (y0, y1, x) in [(0.0, 1.0, 3.0), (15.0, 16.0, 3.0), (0.0, 16.0, 1.0)] {
                p.rect_filled(Rect::from_min_max(pos2(left.max.x - x, left.min.y + y0), pos2(left.max.x, left.min.y + y1)), 0.0, BLUE);
            }
        }
        p.write(pos2(pa.min.x + 7.0, pa.center().y), Align2::LEFT_CENTER, &t.target, rb_bold(9.75), WHITE.c());
        let c = pos2(pa.max.x - 8.0, pa.center().y + 0.5);
        p.add(Shape::line(vec![c + vec2(-3.6, -1.8), c + vec2(0.0, 1.8), c + vec2(3.6, -1.8)], Stroke::new(1.0_f32, WHITE)));
        react(left, TRAFFIC);
        react(right, TARGET);
    }
    let tiles = [if t.sub { 9.0 } else { 109.0 }, if t.sub { 46.5 } else { 147.0 }, 206.0, 244.0];
    for (i, dx) in tiles.into_iter().enumerate().take(if t.sub { 2 } else { 4 }) {
        let vr = Rect::from_center_size(pos2(l.gx + dx, bar.center().y), vec2(18.0, 18.0));
        if vr.max.x > bar.max.x {
            continue;
        }
        let (edge, color) = if t.idle {
            (if t.lit[i] { hex(0x1B385B) } else { gy(0x2E2E2E) }, gy(0x616161))
        } else {
            let resp = react(vr, ART_PART + i as u32);
            (if t.lit[i] { TILE_ON.c() } else { hl(&resp, OFF.c(), gy(0x8C8C8C)) }, WHITE.c())
        };
        p.rect_stroke(vr, 1.5, Stroke::new(1.0_f32, edge), StrokeKind::Inside);
        sign(&p, vr, i, color);
    }
    if !t.idle {
        let sr = l.search;
        p.rect_filled(sr, 0.0, BG);
        search_select(&p, Rect::from_min_size(pos2(sr.min.x + 9.0, sr.min.y + 5.5), vec2(25.0, 14.0)), OFF.c());
        react(Rect::from_min_max(sr.min, pos2(sr.min.x + 35.0, sr.max.y)), SCOPE);
    }
    clicked
}

/// One of the signs, on a grid of 18 x 18.
fn sign(p: &Painter, r: Rect, view: usize, c: Color32) {
    let fill = |x0: f32, y0: f32, x1: f32, y1: f32| {
        p.rect_filled(Rect::from_min_max(r.min + vec2(x0, y0), r.min + vec2(x1, y1)), 0.0, c);
    };
    match view {
        0 => [4.0, 6.79, 9.58, 12.37].iter().for_each(|y| {
            fill(4.0, *y, 6.03, y + 1.63);
            fill(6.88, *y, 14.0, y + 1.63);
        }),
        1 => [4.0, 7.89, 11.78].iter().for_each(|y| {
            fill(4.0, *y, 6.0, y + 2.22);
            fill(7.0, *y, 14.0, y + 2.22);
        }),
        2 => [4.0, 7.75, 11.5].iter().for_each(|x| fill(*x, 4.0, x + 2.5, 14.0)),
        _ => {
            fill(4.0, 4.0, 6.5, 14.0);
            fill(8.25, 4.0, 14.0, 14.0);
        }
    }
}
