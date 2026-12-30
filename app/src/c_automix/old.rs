//! The Automix playlist as it was drawn before, for the comparison with the C library.

use super::{Head, Row, CLEAR, SAVE, SETTINGS, START};
use crate::c_text::Texts;
use crate::theme::*;
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Painter, Rect, Sense, Shape, Stroke, Ui};

const EMPTY: &str = "Drag and drop the playlist from Tree View";

type Columns = [(&'static str, f32, bool); 7];

fn columns(width: f32) -> Columns {
    let flex = (width - 34.0 - 22.0 - 56.0 - 48.0 - 40.0 - 12.0).max(120.0);
    [("#", 34.0, true), ("", 22.0, false), ("Track Title", (flex * 0.6).round(), false), ("Artist", (flex * 0.4).round(), false), ("BPM", 56.0, true), ("Time", 48.0, true), ("Key", 40.0, false)]
}

/// Start / Stop (`autoMixPlay_btn`): a ring with the Automix arrow; grey ring and glyph when
/// stopped, rekordbox's blue (0, 125, 225) while Automix runs.
fn play_icon(p: &Painter, r: Rect, on: bool) {
    let c = r.center();
    let (ring, glyph) = if on { (BEAT_BLUE.c(), BEAT_BLUE.c()) } else { (gy(0x4B4B4B), gy(0x969696)) };
    p.circle_stroke(c, 10.5, Stroke::new(1.0_f32, ring));
    let o = r.min;
    // The two loops and the arrow head (skin coordinates, 22 x 22).
    for cx in [7.25f32, 11.9] {
        p.circle_stroke(o + vec2(cx, 11.0), 2.3, Stroke::new(1.8_f32, glyph));
    }
    p.add(Shape::convex_polygon(vec![o + vec2(12.56, 5.01), o + vec2(18.99, 11.0), o + vec2(12.56, 16.99)], glyph, Stroke::NONE));
}

/// Clear (`playListClear_btn`, 17 x 16): a list sheet with a crossed disc at its corner.
fn clear_icon(p: &Painter, r: Rect, c: Color32, bg: Color32) {
    let o = r.center() - vec2(8.5, 8.0);
    p.rect_filled(Rect::from_min_max(o + vec2(0.0, 4.0), o + vec2(13.0, 16.0)), 0.0, c);
    for y in [6.0f32, 9.0, 12.0] {
        p.rect_filled(Rect::from_min_max(o + vec2(2.0, y), o + vec2(4.0, y + 2.0)), 0.0, bg);
        p.rect_filled(Rect::from_min_max(o + vec2(5.0, y), o + vec2(11.0, y + 2.0)), 0.0, bg);
    }
    p.circle_filled(o + vec2(12.0, 5.0), 5.6, bg);
    p.circle_filled(o + vec2(12.0, 5.0), 5.0, c);
    for (a, b) in [((9.5, 2.5), (14.5, 7.5)), ((14.5, 2.5), (9.5, 7.5))] {
        p.line_segment([o + vec2(a.0, a.1), o + vec2(b.0, b.1)], Stroke::new(1.4_f32, bg));
    }
}

/// Save (`save_btn`, 13 x 13): a floppy disk.
fn save_icon(p: &Painter, r: Rect, c: Color32, bg: Color32) {
    let o = r.center() - vec2(6.5, 6.5);
    p.add(Shape::convex_polygon(vec![o, o + vec2(11.0, 0.0), o + vec2(13.0, 2.7), o + vec2(13.0, 13.0), o + vec2(0.0, 13.0)], c, Stroke::NONE));
    p.rect_filled(Rect::from_min_max(o + vec2(2.0, 0.0), o + vec2(11.0, 5.0)), 0.0, bg);
    p.rect_filled(Rect::from_min_max(o + vec2(6.0, 0.0), o + vec2(9.0, 3.0)), 0.0, c);
    p.rect_filled(Rect::from_min_max(o + vec2(2.0, 7.0), o + vec2(11.0, 11.0)), 0.0, bg);
}

pub fn head(m: &Head, ui: &mut Ui, r: Rect) -> u32 {
    let mut clicked = 0;
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    p.rect_filled(r, 0.0, BG);
    let bar = Rect::from_min_max(r.min, pos2(r.max.x, r.min.y + 26.0));
    p.rect_filled(bar, 0.0, BG2);
    let title = format!("Automix ({} {}) ", m.count, if m.count == 1 { "Track" } else { "Tracks" });
    let g = p.measure(title, FontId::proportional(11.5), WHITE.c());
    let tw = g.size().x.min((bar.width() - 200.0).max(40.0));
    p.with_clip_rect(Rect::from_min_max(bar.min, pos2(bar.min.x + 10.0 + tw, bar.max.y))).put(pos2(bar.min.x + 10.0, bar.center().y - g.size().y / 2.0), &g);
    let x0 = bar.min.x + (bar.width() - 168.0).max(tw + 17.0);
    for dx in [-20.0f32, 40.0] {
        p.rect_filled(Rect::from_min_size(pos2(x0 + dx, bar.min.y), vec2(1.0, bar.height())), 0.0, BG);
    }
    let mut button = |r: Rect, id: u32| {
        let resp = ui.interact(r, ui.id().with(id), Sense::click());
        if resp.clicked() {
            clicked = id;
        }
        crate::ui_feel::hl(&resp, gy(0x969696), WHITE.c())
    };
    let play = Rect::from_min_size(pos2(x0, bar.min.y + 2.0), vec2(22.0, 22.0));
    button(play, START);
    play_icon(&p, play, m.running);
    let small = |dx: f32| Rect::from_min_size(pos2(x0 + dx, bar.min.y + 3.0), vec2(20.0, 20.0));
    clear_icon(&p, small(60.0), button(small(60.0), CLEAR), BG2.c());
    save_icon(&p, small(100.0), button(small(100.0), SAVE), BG2.c());
    // (Its wheel was drawn a little differently from that of the header.)
    crate::c_marks::gear(&p, small(140.0).center(), 1.0, button(small(140.0), SETTINGS), BG2.c());

    let body = Rect::from_min_max(pos2(r.min.x, bar.max.y + 4.0), r.max);
    let hr = Rect::from_min_size(body.min, vec2(body.width(), 13.5));
    p.rect_filled(hr, 0.0, BG2);
    let mut x = hr.min.x;
    for (c, w, right) in columns(body.width()) {
        if right {
            p.write(pos2(x + w - 6.0, hr.center().y), Align2::RIGHT_CENTER, c, FontId::proportional(11.0), WHITE.c());
        } else {
            p.write(pos2(x + 5.0, hr.center().y), Align2::LEFT_CENTER, c, FontId::proportional(11.0), WHITE.c());
        }
        p.line_segment([pos2(x + w - 0.5, hr.min.y + 1.0), pos2(x + w - 0.5, hr.max.y - 1.0)], Stroke::new(1.0_f32, BG));
        x += w;
    }
    if m.count == 0 {
        p.write(body.center(), Align2::CENTER_CENTER, EMPTY, FontId::proportional(12.0), DIM.c());
    }
    clicked
}

pub fn rows(ui: &mut Ui, r: Rect, rows: &[Row], height: f32, font: FontId) -> Vec<u32> {
    let mut clicked = vec![];
    let cols = columns(r.width());
    for (n, row) in rows.iter().enumerate() {
        let rr = Rect::from_min_size(pos2(r.min.x, r.min.y + n as f32 * height), vec2(r.width(), height));
        if ui.interact(rr, ui.id().with(row.number), Sense::click()).clicked() {
            clicked.push(row.number);
        }
        let _sel_dark = dark_scope(row.selected);
        ui.painter().rect_filled(rr, 0.0, if row.selected { ROW_SEL } else if (row.number - 1) % 2 == 0 { BG1 } else { BG2 });
        let number = row.number.to_string();
        let [title, artist, bpm, time, key] = &row.texts;
        let mut x = rr.min.x;
        for (ci, (v, (_, w, right))) in [&number, "", title, artist, bpm, time, key].into_iter().zip(cols).enumerate() {
            let cr = Rect::from_min_size(pos2(x, rr.min.y), vec2(w, rr.height()));
            let p = ui.painter().with_clip_rect(cr.shrink2(vec2(3.0, 0.0)));
            let color = if row.missing { OFF.c() } else { TEXT.c() };
            if ci == 1 {
                if let Some((d, active)) = row.deck {
                    let br = Rect::from_center_size(cr.center(), vec2(13.0, 11.0));
                    p.rect_filled(br, 1.5, if active { BLUE.c() } else { gy(0x505050) });
                    p.write(br.center(), Align2::CENTER_CENTER, format!("{d}"), caps(8.0), WHITE.c());
                }
            } else if right {
                p.write(pos2(cr.max.x - 6.0, cr.center().y), Align2::RIGHT_CENTER, v, font.clone(), color);
            } else {
                p.write(pos2(cr.min.x + 6.0, cr.center().y), Align2::LEFT_CENTER, v, font.clone(), color);
            }
            x += w;
        }
    }
    clicked
}
