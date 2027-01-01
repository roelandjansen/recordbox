//! Simple vector icons drawn with the painter, in the line style of the original's skin
//! (1.2–1.6 pt strokes, rounded). Each draws inside `r` with colour `c`.

use crate::gui::old::{Painter, Shape};
use crate::gui::{vec2, Color32, Pos2, Rect, Stroke};

fn s(c: Color32, w: f32) -> Stroke {
    Stroke::new(w, c)
}

fn poly(p: &Painter, pts: &[Pos2], c: Color32, w: f32) {
    p.add(Shape::line(pts.to_vec(), s(c, w)));
}

pub fn cross(p: &Painter, r: Rect, c: Color32, w: f32) {
    let m = r.center();
    let h = r.height().min(r.width()) * 0.26;
    p.line_segment([m + vec2(-h, -h), m + vec2(h, h)], s(c, w));
    p.line_segment([m + vec2(-h, h), m + vec2(h, -h)], s(c, w));
}
pub fn vinyl(p: &Painter, r: Rect) {
    let m = r.center();
    let rad = r.height().min(r.width()) * 0.42;
    p.circle_filled(m, rad, crate::theme::gy(0x1C1C1C));
    for k in [0.85, 0.7, 0.55] {
        p.circle_stroke(m, rad * k, Stroke::new(1.0_f32, crate::theme::gy(0x282828)));
    }
    p.circle_filled(m, rad * 0.18, crate::theme::gy(0x0C0C0C));
}
pub fn sync(p: &Painter, r: Rect, c: Color32) {
    let m = r.center();
    let rad = r.height().min(r.width()) * 0.3;
    for (start, flip) in [(0.3f32, 1.0f32), (3.44, -1.0)] {
        let mut pts = vec![];
        for i in 0..=10 {
            let a = start + i as f32 * 0.26;
            pts.push(m + vec2(a.cos(), a.sin()) * rad);
        }
        poly(p, &pts, c, 1.4);
        let t = *pts.last().unwrap();
        poly(p, &[t + vec2(-3.0 * flip, 0.0), t, t + vec2(0.0, -3.0 * flip)], c, 1.3);
    }
}
