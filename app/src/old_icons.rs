//! The icons of the tiles beside the browser as they were drawn before c/ui/icons.h, for its tests.

use crate::gui::old::{Painter, Shape};
use crate::gui::{vec2, Color32, Pos2, Rect, Stroke};

struct T {
    o: Pos2,
    k: f32,
}

impl T {
    fn new(r: Rect) -> T {
        // Glyphs are laid out on an 18-unit square centred in the tile.
        let k = r.width().min(r.height()) / 18.0;
        T { o: r.center() - vec2(9.0, 9.0) * k, k }
    }
    fn p(&self, x: f32, y: f32) -> Pos2 {
        self.o + vec2(x, y) * self.k
    }
    fn rect(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
        Rect::from_min_max(self.p(x0, y0), self.p(x1, y1))
    }
    fn fill(&self, p: &Painter, x0: f32, y0: f32, x1: f32, y1: f32, c: Color32) {
        p.rect_filled(self.rect(x0, y0, x1, y1), 0.0, c);
    }
    fn poly(&self, p: &Painter, pts: &[(f32, f32)], c: Color32) {
        p.add(Shape::convex_polygon(pts.iter().map(|(x, y)| self.p(*x, *y)).collect(), c, Stroke::NONE));
    }
    fn line(&self, p: &Painter, pts: &[(f32, f32)], w: f32, c: Color32) {
        p.add(Shape::line(pts.iter().map(|(x, y)| self.p(*x, *y)).collect(), Stroke::new(w * self.k, c)));
    }
}

/// Collection: a bookmark.
pub fn collection(p: &Painter, r: Rect, c: Color32, bg: Color32) {
    let t = T::new(r);
    // One rectangle with the notch cut out of its foot (two triangles would show a seam).
    t.fill(p, 4.75, 4.0, 13.25, 15.0, c);
    t.poly(p, &[(4.75, 15.2), (9.0, 12.0), (13.25, 15.2)], bg);
}

/// Playlists: a filled sheet with three bullet rows cut out.
pub fn playlist(p: &Painter, r: Rect, c: Color32, bg: Color32) {
    let t = T::new(r);
    t.fill(p, 3.0, 3.0, 15.0, 15.0, c);
    for y in [5.0, 8.0, 11.0] {
        t.fill(p, 5.0, y, 7.0, y + 2.0, bg);
        t.fill(p, 8.0, y, 13.0, y + 2.0, bg);
    }
}

/// Related Tracks: two dots joined by a line.
pub fn related(p: &Painter, r: Rect, c: Color32, _bg: Color32) {
    let t = T::new(r);
    t.line(p, &[(5.0, 13.0), (13.0, 5.0)], 1.5, c);
    p.circle_filled(t.p(12.5, 5.5), 2.5 * t.k, c);
    p.circle_filled(t.p(5.5, 12.5), 2.5 * t.k, c);
}

/// iTunes: a beamed pair of notes.
pub fn itunes(p: &Painter, r: Rect, c: Color32, _bg: Color32) {
    let t = T::new(r);
    p.circle_filled(t.p(6.0, 12.6), 2.1 * t.k, c);
    p.circle_filled(t.p(12.0, 11.4), 2.1 * t.k, c);
    t.fill(p, 6.9, 5.2, 8.1, 12.6, c);
    t.fill(p, 12.9, 4.0, 14.1, 11.4, c);
    t.poly(p, &[(6.9, 4.6), (14.1, 3.2), (14.1, 5.8), (6.9, 7.2)], c);
}

/// rekordbox xml: a sheet with a clipped corner and angle brackets cut out.
pub fn xml(p: &Painter, r: Rect, c: Color32, bg: Color32) {
    let t = T::new(r);
    t.poly(p, &[(7.0, 3.0), (14.0, 3.0), (14.0, 15.0), (4.0, 15.0), (4.0, 6.0)], c);
    t.line(p, &[(7.8, 7.0), (5.35, 9.5), (7.8, 12.0)], 1.2, bg);
    t.line(p, &[(10.2, 7.0), (12.65, 9.5), (10.2, 12.0)], 1.2, bg);
}

/// Explorer: a laptop.
pub fn explorer(p: &Painter, r: Rect, c: Color32, bg: Color32) {
    let t = T::new(r);
    p.rect_filled(t.rect(3.6, 3.5, 14.6, 11.5), 0.3 * t.k, c);
    p.rect_filled(t.rect(4.6, 4.5, 13.6, 10.5), 0.3 * t.k, bg);
    t.poly(p, &[(2.1, 12.5), (15.9, 12.5), (15.3, 14.5), (2.7, 14.5)], c);
}

/// Devices: a USB plug seen from the front.
pub fn device(p: &Painter, r: Rect, c: Color32, bg: Color32) {
    let t = T::new(r);
    p.rect_filled(t.rect(5.0, 3.0, 13.0, 8.0), 0.4 * t.k, c);
    t.fill(p, 6.5, 5.0, 8.0, 6.5, bg);
    t.fill(p, 10.0, 5.0, 11.5, 6.5, bg);
    t.fill(p, 4.0, 8.0, 5.0, 16.0, c);
    t.fill(p, 13.0, 8.0, 14.0, 16.0, c);
}

/// Histories: a note inside an anticlockwise arrow.
pub fn history(p: &Painter, r: Rect, c: Color32, _bg: Color32) {
    let t = T::new(r);
    let (cx, cy, rad) = (9.5, 9.2, 5.2);
    let pts: Vec<(f32, f32)> = (0..=28)
        .map(|i| {
            let a = std::f32::consts::PI * (1.0 + 1.75 * i as f32 / 28.0);
            (cx + rad * a.cos(), cy + rad * a.sin())
        })
        .collect();
    t.line(p, &pts, 1.3, c);
    t.poly(p, &[(2.3, 8.7), (6.7, 8.7), (4.55, 11.45)], c);
    t.fill(p, 9.0, 6.5, 10.0, 10.9, c);
    t.line(p, &[(9.9, 7.1), (11.0, 7.4), (11.8, 8.3)], 1.2, c);
    p.add(Shape::ellipse_filled(t.p(8.5, 10.8), vec2(1.5, 1.2) * t.k, c));
}

/// Recordings: a dot in a ring.
pub fn recording(p: &Painter, r: Rect, c: Color32, _bg: Color32) {
    let t = T::new(r);
    p.circle_stroke(t.p(9.0, 9.0), 5.4 * t.k, Stroke::new(1.2 * t.k, c));
    p.circle_filled(t.p(9.0, 9.0), 3.6 * t.k, c);
}

/// Hot Cue Bank Lists: three pads with their rows.
pub fn hot_cue_bank(p: &Painter, r: Rect, c: Color32, _bg: Color32) {
    let t = T::new(r);
    for y in [4.0, 8.0, 12.0] {
        t.fill(p, 3.0, y, 6.0, y + 3.0, c);
        t.fill(p, 8.0, y + 1.0, 15.0, y + 2.0, c);
    }
}

/// My Tag: a label with its eyelet.
pub fn mytag(p: &Painter, r: Rect, c: Color32, bg: Color32) {
    let t = T::new(r);
    t.poly(p, &[(13.6, 4.45), (14.05, 9.35), (7.4, 16.0), (2.05, 10.65), (8.7, 4.0)], c);
    p.circle_filled(t.p(11.05, 7.0), 1.5 * t.k, bg);
}

/// Information: an "i" cut out of a disc.
pub fn info(p: &Painter, r: Rect, c: Color32, bg: Color32) {
    let t = T::new(r);
    p.circle_filled(t.p(9.0, 9.0), 6.0 * t.k, c);
    p.circle_filled(t.p(9.0, 5.75), 1.25 * t.k, bg);
    t.fill(p, 8.0, 8.0, 10.0, 13.0, bg);
}

/// Sub-browser: a window whose right half is cut out.
pub fn sub_browser(p: &Painter, r: Rect, c: Color32, bg: Color32) {
    let t = T::new(r);
    t.fill(p, 3.0, 4.0, 15.0, 14.0, c);
    t.fill(p, 9.0, 5.0, 14.0, 13.0, bg);
}

/// Matching (skin: track-suggestion): a folder with an atom cut out of it.
pub fn matching(p: &Painter, r: Rect, c: Color32, bg: Color32) {
    let t = T::new(r);
    t.fill(p, 2.0, 4.5, 16.0, 15.5, c);
    t.poly(p, &[(2.0, 2.5), (6.5, 2.5), (8.0, 4.5), (2.0, 4.5)], c);
    for k in 0..3 {
        let rot = std::f32::consts::FRAC_PI_2 + k as f32 * std::f32::consts::PI / 3.0;
        let pts: Vec<(f32, f32)> = (0..=32)
            .map(|i| {
                let a = i as f32 / 32.0 * std::f32::consts::TAU;
                let (x, y) = (4.75 * a.cos(), 1.75 * a.sin());
                (8.75 + x * rot.cos() - y * rot.sin(), 10.25 + x * rot.sin() + y * rot.cos())
            })
            .collect();
        t.line(p, &pts, 0.95, bg);
    }
    p.circle_filled(t.p(8.75, 10.25), 0.9 * t.k, bg);
}

/// Tag List: a sheet of rows with a tick.
pub fn tag_list(p: &Painter, r: Rect, c: Color32, bg: Color32) {
    let t = T::new(r);
    t.fill(p, 3.0, 3.0, 13.0, 14.0, c);
    for y in [5.0, 7.0, 9.0] {
        t.fill(p, 5.0, y, 6.0, y + 1.0, bg);
        t.fill(p, 7.0, y, 11.0, y + 1.0, bg);
    }
    t.line(p, &[(6.6, 11.2), (10.7, 15.0), (16.3, 8.6)], 2.6, bg);
    t.line(p, &[(7.2, 11.6), (10.7, 14.8), (15.8, 8.9)], 1.3, c);
}

/// Library sync mark (skin: syncManager, 18 x 12): two half-circle arrows.
pub fn sync_arrows(p: &Painter, r: Rect, c: Color32) {
    let k = r.width() / 18.0;
    let q = |x: f32, y: f32| r.min + vec2(x, y) * k;
    let arc = |a0: f32, a1: f32| -> Vec<Pos2> {
        (0..=14).map(|i| { let a = (a0 + (a1 - a0) * i as f32 / 14.0).to_radians(); q(9.03 + 5.25 * a.cos(), 6.0 + 5.25 * a.sin()) }).collect()
    };
    p.add(Shape::line(arc(-175.0, -62.0), Stroke::new(1.1 * k, c)));
    p.add(Shape::line(arc(5.0, 118.0), Stroke::new(1.1 * k, c)));
    p.add(Shape::convex_polygon(vec![q(11.9, 5.75), q(16.3, 5.75), q(14.1, 3.3)], c, Stroke::NONE));
    p.add(Shape::convex_polygon(vec![q(1.75, 6.25), q(6.15, 6.25), q(3.95, 8.7)], c, Stroke::NONE));
}

/// The strip tile's glyph: 3 x 3 squares.
pub fn sampler(p: &Painter, r: Rect, c: Color32, _bg: Color32) {
    let k = r.width().min(r.height()) / 18.0;
    let o = r.center() - vec2(9.0, 9.0) * k;
    for gy in 0..3 {
        for gx in 0..3 {
            p.rect_filled(Rect::from_min_size(o + vec2(2.0 + 5.0 * gx as f32, 2.0 + 5.0 * gy as f32) * k, vec2(4.0, 4.0) * k), 0.0, c);
        }
    }
}

/// The Automix glyph of the strip tile: two rings that pass through each other.
pub fn automix(p: &Painter, r: Rect, c: Color32, _bg: Color32) {
    let k = r.width().min(r.height()) / 18.0;
    for dx in [-2.6f32, 2.6] {
        let o = r.center() + vec2(dx * k, 0.0);
        let pts: Vec<Pos2> = (0..=28).map(|i| { let a = i as f32 / 28.0 * std::f32::consts::TAU; o + vec2(a.cos() * 3.7 * k, a.sin() * 3.3 * k) }).collect();
        p.add(Shape::line(pts, Stroke::new(1.5 * k, c)));
    }
}

/// The tile itself: 18 pt, 1.5 pt corners, a 1 pt grey border; the selected one is blue with
/// a white border. `hovered` (0..1): how much the edge lightens. Returns the fill the glyph's
/// cut-outs should use.
pub fn tile_t(p: &Painter, r: Rect, on: bool, hovered: f32, enabled: bool, panel: Color32) -> Color32 {
    let blue = crate::theme::BLUE;
    if on {
        p.rect_filled(r, 1.5, blue);
        p.rect_stroke(r, 1.5, Stroke::new(1.0_f32, Color32::WHITE), egui::StrokeKind::Inside);
        blue.c().into()
    } else {
        let edge = if !enabled {
            Color32::from_rgb(0x3A, 0x3A, 0x3A)
        } else if hovered > 0.0 {
            crate::motion::mix(Color32::from_rgb(0x64, 0x64, 0x64), Color32::from_rgb(0x8C, 0x8C, 0x8C), hovered)
        } else {
            Color32::from_rgb(0x64, 0x64, 0x64).into()
        };
        p.rect_stroke(r, 1.5, Stroke::new(1.0_f32, edge), egui::StrokeKind::Inside);
        panel
    }
}

