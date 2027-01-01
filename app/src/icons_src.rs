//! Filled pictograms of the browser, drawn on
//! rekordbox's 18 x 18 tile grid: coordinates below are in tile units, so each glyph keeps
//! its proportions at any tile size. `c` is the glyph colour, `bg` the tile's fill (used for
//! the parts cut out of a glyph).

use crate::gui::old::{Painter, Shape};
use crate::gui::{vec2, Color32, Pos2, Rect, Stroke};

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

// ---------------------------------------------------------------- 7.2.19 browser glyphs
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
