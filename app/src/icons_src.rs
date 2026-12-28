//! Filled pictograms of the browser, drawn on
//! rekordbox's 18 x 18 tile grid: coordinates below are in tile units, so each glyph keeps
//! its proportions at any tile size. `c` is the glyph colour, `bg` the tile's fill (used for
//! the parts cut out of a glyph).

use eframe::egui;
use egui::{vec2, Color32, Painter, Pos2, Rect, Shape, Stroke};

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
}

/// Collapse chevron of the tree area (skin: 6 x 10, a 2.4 pt thick angle).
pub fn chevron(p: &Painter, r: Rect, c: Color32) {
    let (kx, ky) = (r.width() / 6.0, r.height() / 10.0);
    let q = |x: f32, y: f32| r.min + vec2(x * kx, y * ky);
    p.add(Shape::convex_polygon(vec![q(0.0, 0.0), q(6.0, 5.09), q(3.2, 5.09), q(0.0, 2.37)], c, Stroke::NONE));
    p.add(Shape::convex_polygon(vec![q(3.2, 5.09), q(6.0, 5.09), q(0.0, 10.0), q(0.0, 7.82)], c, Stroke::NONE));
}

/// Sub-window glyph (skin: subBrowse_vertical, 16 x 16): a frame whose lower pane is cut out.
pub fn window_split(p: &Painter, r: Rect, c: Color32, bg: Color32) {
    let k = r.width() / 16.0;
    let q = |x: f32, y: f32| r.min + vec2(x, y) * k;
    p.rect_filled(Rect::from_min_max(q(2.0, 3.17), q(14.0, 12.83)), 0.0, c);
    // (rekordbox draws the cut-out as the glyph colour at a quarter strength over the tile:
    // 85 on #1E1E1E, 151 on the lit tile, in references export/08, 14 and 15.)
    p.rect_filled(Rect::from_min_max(q(3.17, 7.0), q(12.83, 11.67)), 0.0, bg.lerp_to_gamma(c, 0.245));
}

/// List glyph of the column-menu and palette tiles (skin: 10 x 10 at 4,4 of an 18 pt tile):
/// three bullets with their rows.
pub fn bullet_rows(p: &Painter, r: Rect, c: Color32) {
    let t = T::new(r);
    for y in [4.0, 7.89, 11.78] {
        t.fill(p, 4.0, y, 6.0, y + 2.22, c);
        t.fill(p, 7.0, y, 14.0, y + 2.22, c);
    }
}

/// "Show the upper part of the artwork" (skin: artworkPart): four bullets with their rows.
pub fn bullet_rows4(p: &Painter, r: Rect, c: Color32) {
    let t = T::new(r);
    for y in [4.0, 6.79, 9.58, 12.37] {
        t.fill(p, 4.0, y, 6.03, y + 1.63, c);
        t.fill(p, 6.88, y, 14.0, y + 1.63, c);
    }
}

/// Column browser: three upright bars.
pub fn columns3(p: &Painter, r: Rect, c: Color32) {
    let t = T::new(r);
    for x in [4.0, 7.75, 11.5] {
        t.fill(p, x, 4.0, x + 2.5, 14.0, c);
    }
}

/// Playlist search tile glyph (skin: playlist_search, 23 x 23): a sheet of rows behind a magnifier.
pub fn playlist_search(p: &Painter, r: Rect, c: Color32, bg: Color32) {
    let q = |x: f32, y: f32| r.min + vec2(x * r.width() / 23.0, y * r.height() / 23.0);
    p.rect_filled(Rect::from_min_max(q(5.0, 4.0), q(15.0, 16.0)), 0.0, c);
    for y in [6.0, 9.0, 12.5] {
        p.rect_filled(Rect::from_min_max(q(6.0, y), q(14.0, y + 1.5)), 0.0, bg);
    }
    p.circle_filled(q(12.44, 13.44), 5.5, bg);
    p.circle_stroke(q(12.44, 13.44), 3.9, Stroke::new(1.1_f32, c));
    p.line_segment([q(15.4, 16.4), q(17.6, 18.6)], Stroke::new(1.2_f32, c));
}

/// Sub-browser tile glyph as the references show it: a narrow pane beside a wide one.
pub fn side_pane(p: &Painter, r: Rect, c: Color32) {
    let t = T::new(r);
    t.fill(p, 4.0, 4.0, 6.5, 14.0, c);
    t.fill(p, 8.25, 4.0, 14.0, 14.0, c);
}

// ---------------------------------------------------------------- tree glyphs (skins: brows_treeicon_*)
/// Disclosure triangle of a tree row: 8 x 6.5 pt, centred on `c`.
pub fn tree_arrow(p: &Painter, c: Pos2, open: bool, col: Color32) {
    let pts = if open {
        vec![c + vec2(-4.0, -3.25), c + vec2(4.0, -3.25), c + vec2(0.0, 3.25)]
    } else {
        vec![c + vec2(-3.25, -4.0), c + vec2(3.25, 0.0), c + vec2(-3.25, 4.0)]
    };
    p.add(Shape::convex_polygon(pts, col, Stroke::NONE));
}

/// Grid for a glyph of `w` x `h` skin units centred on `c` (1 unit = 1 pt).
struct G(Pos2);
impl G {
    fn at(c: Pos2, w: f32, h: f32) -> G {
        G(c - vec2(w, h) * 0.5)
    }
    fn p(&self, x: f32, y: f32) -> Pos2 {
        self.0 + vec2(x, y)
    }
    fn fill(&self, p: &Painter, x0: f32, y0: f32, x1: f32, y1: f32, c: Color32) {
        p.rect_filled(Rect::from_min_max(self.p(x0, y0), self.p(x1, y1)), 0.0, c);
    }
}

/// All Tracks: an eighth note (11.5 x 13).
pub fn tree_note(p: &Painter, c: Pos2, col: Color32) {
    let g = G::at(c, 11.5, 13.0);
    p.add(Shape::ellipse_filled(g.p(3.0, 10.3), vec2(3.0, 2.6), col));
    g.fill(p, 5.0, 0.0, 6.1, 10.3, col);
    p.add(Shape::line(vec![g.p(5.6, 0.4), g.p(8.2, 2.6), g.p(10.6, 5.2), g.p(8.4, 8.4)], Stroke::new(1.15_f32, col)));
}

/// Folder (12 x 10).
pub fn tree_folder(p: &Painter, c: Pos2, col: Color32) {
    let g = G::at(c, 12.0, 10.0);
    g.fill(p, 0.0, 2.0, 12.0, 10.0, col);
    p.add(Shape::convex_polygon(vec![g.p(1.06, 2.1), g.p(2.0, 0.0), g.p(5.0, 0.0), g.p(6.03, 2.1)], col, Stroke::NONE));
}

/// Playlist (10 x 11): a sheet with four bullet rows cut out.
pub fn tree_list(p: &Painter, c: Pos2, col: Color32, bg: Color32) {
    let g = G::at(c, 10.0, 11.0);
    g.fill(p, 0.0, 0.0, 10.0, 11.0, col);
    for y in [2.0, 4.0, 6.0, 8.0] {
        g.fill(p, 2.0, y, 3.0, y + 1.0, bg);
        g.fill(p, 4.0, y, 8.0, y + 1.0, bg);
    }
}

/// Intelligent playlist (15 x 16): the sheet with a gear over its lower right corner.
pub fn tree_smart(p: &Painter, c: Pos2, col: Color32, bg: Color32) {
    let g = G::at(c, 15.0, 16.0);
    g.fill(p, 0.0, 0.0, 10.0, 11.0, col);
    for y in [2.0, 4.0, 6.0, 8.0] {
        g.fill(p, 2.0, y, 3.0, y + 1.0, bg);
        if y < 3.0 {
            g.fill(p, 4.0, y, 8.0, y + 1.0, bg);
        }
    }
    let gc = g.p(9.5, 10.47);
    p.circle_filled(gc, 6.3, bg);
    for k in 0..4 {
        let a = k as f32 * std::f32::consts::FRAC_PI_4;
        let d = vec2(a.sin(), -a.cos()) * 5.5;
        p.line_segment([gc - d, gc + d], Stroke::new(1.25_f32, col));
    }
    p.circle_filled(gc, 3.7, col);
    p.circle_filled(gc, 2.05, bg);
}

/// Device (8 x 14): a USB stick.
pub fn tree_device(p: &Painter, c: Pos2, col: Color32, bg: Color32) {
    let g = G::at(c, 8.0, 14.0);
    g.fill(p, 0.0, 6.0, 8.0, 14.0, col);
    g.fill(p, 1.0, 0.0, 7.0, 5.0, col);
    g.fill(p, 2.0, 1.0, 3.0, 3.0, bg);
    g.fill(p, 5.0, 1.0, 6.0, 3.0, bg);
}

/// Padlock of a locked row (8 x 10).
pub fn tree_lock(p: &Painter, c: Pos2, col: Color32, bg: Color32) {
    let g = G::at(c, 8.0, 10.0);
    p.rect_filled(Rect::from_min_max(g.p(1.5, 0.0), g.p(6.5, 6.0)), 2.5, col);
    p.rect_filled(Rect::from_min_max(g.p(2.7, 1.2), g.p(5.3, 6.0)), 1.3, bg);
    g.fill(p, 0.0, 4.0, 8.0, 10.0, col);
    g.fill(p, 3.5, 6.0, 4.5, 8.0, bg);
}

/// Track filter funnel (skin: brows_filter, 10 x 10).
pub fn funnel(p: &Painter, c: Pos2, col: Color32) {
    let g = G::at(c, 10.0, 10.0);
    p.add(Shape::convex_polygon(vec![g.p(0.0, 0.0), g.p(10.0, 0.0), g.p(6.0, 4.8), g.p(4.0, 4.8)], col, Stroke::NONE));
    p.add(Shape::convex_polygon(vec![g.p(4.0, 4.6), g.p(6.0, 4.6), g.p(6.0, 10.0), g.p(4.0, 8.0)], col, Stroke::NONE));
}

/// Rating star (skins: rating_on / rating_off, 12 x 11): filled, or a thin outline. The
/// skin's star has an outer radius of 5.83 and an inner one of 2.27 and sits 0.67 below the
/// box centre.
pub fn star(p: &Painter, c: Pos2, filled: bool, col: Color32) {
    let cc = c + vec2(0.0, 0.67);
    let pt = |i: usize, r: f32| {
        let a = (-90.0 + 36.0 * i as f32).to_radians();
        cc + vec2(a.cos(), a.sin()) * r
    };
    if filled {
        let inner: Vec<Pos2> = (0..5).map(|i| pt(2 * i + 1, 2.27)).collect();
        p.add(Shape::convex_polygon(inner.clone(), col, Stroke::NONE));
        for i in 0..5 {
            p.add(Shape::convex_polygon(vec![inner[(i + 4) % 5], pt(2 * i, 5.83), inner[i]], col, Stroke::NONE));
        }
    } else {
        let pts: Vec<Pos2> = (0..10).map(|i| pt(i, if i % 2 == 0 { 5.7 } else { 2.2 })).collect();
        p.add(Shape::closed_line(pts, Stroke::new(0.75_f32, col)));
    }
}

/// Sort arrow of a column header (skins: sortUp / sortDown), in a 12 pt box centred on `c`.
pub fn sort_arrow(p: &Painter, c: Pos2, up: bool, col: Color32) {
    let s = if up { 1.0 } else { -1.0 };
    let st = Stroke::new(1.2_f32, col);
    p.line_segment([c + vec2(0.0, -5.0 * s), c + vec2(0.0, 5.4 * s)], st);
    p.add(Shape::line(vec![c + vec2(-3.6, -1.2 * s), c + vec2(0.0, -4.8 * s), c + vec2(3.6, -1.2 * s)], st));
}

/// Magnifier with its scope triangle (skin: searchSelect, 25 x 14).
pub fn search_select(p: &Painter, r: Rect, col: Color32) {
    let k = r.width() / 25.0;
    let q = |x: f32, y: f32| r.min + vec2(x, y) * k;
    p.circle_stroke(q(4.98, 5.5), 4.25 * k, Stroke::new(1.7 * k, col));
    p.line_segment([q(8.3, 8.8), q(12.0, 12.5)], Stroke::new(2.1 * k, col));
    p.add(Shape::convex_polygon(vec![q(17.58, 4.98), q(24.4, 4.98), q(21.0, 9.37)], col, Stroke::NONE));
}

// ---------------------------------------------------------------- 7.2.19 browser glyphs
/// An atom: three orbits 60 degrees apart around a dot, centred on `c` (`rx` x `ry` orbits).
pub fn atom(p: &Painter, c: Pos2, rx: f32, ry: f32, w: f32, col: Color32) {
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

/// CUE Analysis Playlist (skin brows_treeicon_cuplaylist, 12 x 13): a sheet with two rows
/// whose lower right corner gives way to a downward triangle.
pub fn tree_cue_list(p: &Painter, c: Pos2, col: Color32) {
    let g = G::at(c, 12.0, 13.0);
    // Frame: top, left, and what is left of the bottom and right edges.
    g.fill(p, 0.86, 1.36, 9.43, 3.07, col);
    g.fill(p, 0.86, 1.36, 1.71, 11.64, col);
    g.fill(p, 8.57, 1.36, 9.43, 5.89, col);
    g.fill(p, 0.86, 9.93, 5.3, 11.64, col);
    // Rows.
    g.fill(p, 1.71, 4.36, 8.57, 5.64, col);
    g.fill(p, 1.71, 6.93, 3.57, 8.64, col);
    p.add(Shape::convex_polygon(vec![g.p(4.75, 6.91), g.p(11.17, 6.91), g.p(7.96, 12.48)], col, Stroke::NONE));
}

/// Skin brws_list_pathsystem_pulldown (10 x 16): an up and a down angle.
pub fn path_pulldown(p: &Painter, r: Rect, c: Color32) {
    let q = |x: f32, y: f32| r.min + vec2(x * r.width() / 10.0, y * r.height() / 16.0);
    p.add(Shape::convex_polygon(vec![q(5.09, 0.0), q(10.0, 6.0), q(7.82, 6.0), q(5.09, 2.79)], c, Stroke::NONE));
    p.add(Shape::convex_polygon(vec![q(5.09, 0.0), q(5.09, 2.79), q(2.37, 6.0), q(0.0, 6.0)], c, Stroke::NONE));
    p.add(Shape::convex_polygon(vec![q(4.91, 16.0), q(0.0, 10.0), q(2.18, 10.0), q(4.91, 13.21)], c, Stroke::NONE));
    p.add(Shape::convex_polygon(vec![q(4.91, 16.0), q(4.91, 13.21), q(7.63, 10.0), q(10.0, 10.0)], c, Stroke::NONE));
}

/// Skin brows_treeicon_add_btn (12 x 12): a disc with a plus cut out.
pub fn plus_disc(p: &Painter, c: Pos2, col: Color32, bg: Color32) {
    p.circle_filled(c, 6.0, col);
    p.rect_filled(Rect::from_center_size(c, vec2(8.0, 2.0)), 0.0, bg);
    p.rect_filled(Rect::from_center_size(c, vec2(2.0, 8.0)), 0.0, bg);
}

/// Skin brws_tree_addIcon (11 x 11): a #969696 disc with a 1 pt #191919 cross 7 pt long
/// (My Tag's "Create a new My Tag." button).
pub fn add_disc11(p: &Painter, c: Pos2, col: Color32) {
    p.circle_filled(c, 5.5, col);
    let x = crate::theme::gy(0x191919);
    p.rect_filled(Rect::from_center_size(c, vec2(7.0, 1.0)), 0.0, x);
    p.rect_filled(Rect::from_center_size(c, vec2(1.0, 7.0)), 0.0, x);
}

/// Skin brws_setting (14 x 14): a gear with eight teeth and a round hole.
pub fn gear(p: &Painter, c: Pos2, col: Color32, bg: Color32) {
    p.circle_filled(c, 5.6, col);
    for k in 0..8 {
        let a = k as f32 * std::f32::consts::FRAC_PI_4;
        let (dx, dy) = (a.cos(), a.sin());
        let (nx, ny) = (-dy, dx);
        let tip = c + vec2(dx, dy) * 7.0;
        let base = c + vec2(dx, dy) * 5.0;
        p.add(Shape::convex_polygon(vec![base + vec2(nx, ny) * 1.9, tip + vec2(nx, ny) * 1.6, tip - vec2(nx, ny) * 1.6, base - vec2(nx, ny) * 1.9], col, Stroke::NONE));
    }
    p.circle_filled(c, 3.5, bg);
}

/// Skin subBrows_related_note_icon (14 x 14): an eighth note.
pub fn sub_note(p: &Painter, r: Rect, col: Color32) {
    let q = |x: f32, y: f32| r.min + vec2(x, y) * (r.width() / 14.0);
    p.add(Shape::ellipse_filled(q(5.24, 10.45), vec2(2.16, 2.15) * (r.width() / 14.0), col));
    p.rect_filled(Rect::from_min_max(q(5.95, 1.4), q(7.39, 10.38)), 0.0, col);
    p.add(Shape::convex_polygon(vec![q(7.39, 1.4), q(10.85, 3.67), q(10.09, 4.83), q(6.67, 2.59)], col, Stroke::NONE));
}

/// Skin subBrows_related_sort_off_btn (12 x 13): an outlined sheet with three rows.
pub fn sub_sort(p: &Painter, c: Pos2, col: Color32) {
    let r = Rect::from_center_size(c, vec2(12.0, 13.0));
    p.rect_stroke(r, 2.0, Stroke::new(1.0_f32, col), egui::StrokeKind::Inside);
    for y in [4.0, 6.0, 8.0] {
        p.rect_filled(Rect::from_min_max(r.min + vec2(3.0, y), r.min + vec2(9.0, y + 1.0)), 0.0, col);
    }
}

/// Skin brws_refresh (12 x 16): two curved arrows chasing each other.
pub fn refresh(p: &Painter, c: Pos2, col: Color32) {
    let arc = |from: f32, to: f32| -> Vec<Pos2> { (0..=14).map(|i| { let a = from + (to - from) * i as f32 / 14.0; c + vec2(4.9 * a.cos(), 4.9 * a.sin()) }).collect() };
    use std::f32::consts::PI;
    p.add(Shape::line(arc(-0.25 * PI, 0.55 * PI), Stroke::new(1.7_f32, col)));
    p.add(Shape::line(arc(0.75 * PI, 1.55 * PI), Stroke::new(1.7_f32, col)));
    // Arrow heads: lower one points left at the bottom, upper one points right at the top.
    p.add(Shape::convex_polygon(vec![c + vec2(2.3, 2.0), c + vec2(2.3, 8.0), c + vec2(-2.2, 5.0)], col, Stroke::NONE));
    p.add(Shape::convex_polygon(vec![c + vec2(-2.3, -2.0), c + vec2(-2.3, -8.0), c + vec2(2.2, -5.0)], col, Stroke::NONE));
}

/// Skin checkbox_on's tick, scaled to a `size` pt box centred on `c`.
pub fn tick(p: &Painter, c: Pos2, size: f32, col: Color32) {
    let k = size / 10.0;
    let q = |x: f32, y: f32| c + vec2(x - 5.0, y - 5.0) * k;
    p.add(Shape::convex_polygon(vec![q(2.0, 4.72), q(4.04, 6.5), q(4.04, 8.0), q(2.0, 6.05)], col, Stroke::NONE));
    p.add(Shape::convex_polygon(vec![q(4.04, 6.5), q(8.0, 2.0), q(8.0, 3.57), q(4.04, 8.0)], col, Stroke::NONE));
}
