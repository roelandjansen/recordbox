//! What is over the waveforms of PERFORMANCE as it was drawn before, for the comparison with the C library. The differences
//! with what was here: Matching, Capture and DRUM CAPTURE have signs of their own, where they were rings without the pictures
//! of rekordbox.

use super::*;
use crate::c_marks;
use crate::c_text::Texts;
use crate::theme::*;
use crate::ui_perf_layouts::{arial, arial_b};
use crate::gui::{vec2, Align2, Stroke};
use crate::gui::{FontId, Sense};

pub fn strip(s: &Strip, ui: &mut Ui, area: Rect) -> u32 {
    let mut used = 0;
    let p = ui.painter().clone();
    let (open, page, vertical) = (s.open, s.page, s.across);
    let r = if vertical { Rect::from_min_size(area.min, vec2(area.width(), if open { 28.0 } else { 10.0 })) } else { Rect::from_min_size(area.min, vec2(if open { 32.0 } else { 10.0 }, area.height())) };
    let (w, h) = (r.width(), r.height());
    let at = |x: f32, y: f32, bw: f32, bh: f32| Rect::from_min_size(r.min + vec2(x, y), vec2(bw, bh));
    let icon = |ui: &mut Ui, br: Rect, id: &str, name: &str| -> bool {
        let resp = crate::c_react::at(ui, br.expand(2.0), ui.id().with(("wctl", id)), Sense::click());
        // (White, hovered or not: the arrows peak at #FEFEFE in reference performance/01.)
        let col = WHITE;
            let c = br.center();
            let pt = ui.painter();
            match name {
                "wave_zoom_in.svg" => crate::icons_player::zoom(pt, c, 1.0, col.c(), true),
                "wave_zoom_out.svg" => crate::icons_player::zoom(pt, c, 1.0, col.c(), false),
                "wave_up.svg" => { pt.add(crate::gui::old::Shape::line(vec![c + vec2(4.0, 1.5), c + vec2(0.0, -2.5), c + vec2(-4.0, 1.5)], Stroke::new(1.0_f32, col))); }
                "wave_down.svg" => { pt.add(crate::gui::old::Shape::line(vec![c + vec2(4.0, -1.5), c + vec2(0.0, 2.5), c + vec2(-4.0, -1.5)], Stroke::new(1.0_f32, col))); }
                "wave_left.svg" => { pt.add(crate::gui::old::Shape::line(vec![c + vec2(2.0, -4.0), c + vec2(-2.0, 0.0), c + vec2(2.0, 4.0)], Stroke::new(1.0_f32, col))); }
                "wave_right.svg" => { pt.add(crate::gui::old::Shape::line(vec![c + vec2(-2.0, -4.0), c + vec2(2.0, 0.0), c + vec2(-2.0, 4.0)], Stroke::new(1.0_f32, col))); }
                "wave_matching.svg" => c_marks::link(pt, c, col.c()),
                "wave_cut.svg" => c_marks::scissors(pt, c, col.c()),
                _ => c_marks::capture(pt, Rect::from_center_size(c, vec2(14.0, 13.0)), col.c()),
            }
        resp.clicked()
    };
    if !open {
        // Closed: only the button that opens it again.
        let br = if vertical { at((w - 18.0) / 2.0, h - 10.0, 18.0, 10.0) } else { at(w - 10.0, (h - 18.0) / 2.0, 10.0, 18.0) };
        p.rect_filled(br, 2.0, BTN);
        if icon(ui, br, "show", if vertical { "wave_down.svg" } else { "wave_right.svg" }) {
            used = FOLD;
        }
        return used;
    }
    p.rect_filled(r, 0.0, BG);
    // Page buttons at the strip's ends (previous at the top / left, next at the bottom / right).
    let (prev, next) = if vertical { (at(2.0, 4.0, 10.0, 10.0), at(w - 12.0, 4.0, 10.0, 10.0)) } else { (at(6.0, 2.0, 10.0, 10.0), at(6.0, h - 12.0, 10.0, 10.0)) };
    if icon(ui, prev, "prev", if vertical { "wave_left.svg" } else { "wave_up.svg" }) {
        used = PREVIOUS;
    }
    if icon(ui, next, "next", if vertical { "wave_right.svg" } else { "wave_down.svg" }) {
        used = NEXT;
    }
    // The button that closes the strip: at its inner edge, half way along.
    let hide = if vertical { at((w - 18.0) / 2.0, h - 10.0, 18.0, 10.0) } else { at(w - 10.0, (h - 18.0) / 2.0, 10.0, 18.0) };
    p.rect_filled(hide, 2.0, BTN);
    if icon(ui, hide, "hide", if vertical { "wave_up.svg" } else { "wave_left.svg" }) {
        used = FOLD;
    }
    match page {
        0 => {
            let (zin, rst, zout) = if vertical { let x = (w - 80.0) / 2.0; (at(x, 2.0, 14.0, 14.0), at((w - 18.0) / 2.0, 2.0, 18.0, 14.0), at(x + 66.0, 2.0, 14.0, 14.0)) } else { let y = ((h - 64.0) / 2.0).floor(); (at(4.0, y, 14.0, 14.0), at(2.0, ((h - 14.0) / 2.0).floor(), 18.0, 14.0), at(4.0, y + 50.0, 14.0, 14.0)) };
            if icon(ui, zin, "zin", "wave_zoom_in.svg") {
                used = ZOOM_IN;
            }
            let rresp = crate::c_react::at(ui, rst, ui.id().with(("wctl", "rst")), Sense::click());
            p.write(rst.center(), Align2::CENTER_CENTER, "RST", arial(9.5), WHITE.c());
            if rresp.clicked() {
                used = ZOOM_BACK;
            }
            if icon(ui, zout, "zout", "wave_zoom_out.svg") {
                used = ZOOM_OUT;
            }
        }
        1 => {
            // Matching (2-deck layouts only) and cut: rekordbox's Mix Point Link tools.
            let two = s.pair;
            let cut = if vertical { at(if two { (w - 48.0) / 2.0 + 34.0 } else { (w - 14.0) / 2.0 }, 2.0, 14.0, 14.0) } else { at(4.0, if two { ((h - 44.0) / 2.0).floor() + 30.0 } else { ((h - 14.0) / 2.0).floor() }, 14.0, 14.0) };
            if two {
                // Matching (`UiPlayer::eventLikeButton`): the tracks on decks 1 and 2 are
                // registered as a good match of each other (Related Tracks' Matching), or no
                // longer; lit while they are one.
                let m = if vertical { at((w - 48.0) / 2.0, 2.0, 14.0, 14.0) } else { at(4.0, ((h - 44.0) / 2.0).floor(), 14.0, 14.0) };
                let lit = s.is_match;
                if lit {
                    p.rect_filled(m.expand(2.0), 2.0, BLUE);
                }
                if icon(ui, m, "match", "wave_matching.svg") {
                    used = MATCH;
                }
            }
            // Cut: capture mode, where a loop or the slicer's domain is dragged from the
            // waveform onto a sampler slot; switching it on shows the sampler panel
            // (`MainComponent::notifyCaptureButtonEvent`).
            let on = s.cut;
            if on {
                p.rect_filled(cut.expand(2.0), 2.0, BLUE);
            }
            if icon(ui, cut, "cut", "wave_cut.svg") {
                used = CUT;
            }
        }
        _ => {
            // DRUM CAPTURE (Groove Circuit, ui_groove.rs): a button per deck and the length.
            if !s.drums {
                let c = if vertical { at((w - 14.0) / 2.0, 2.0, 14.0, 14.0) } else { at(4.0, ((h - 14.0) / 2.0).floor(), 14.0, 14.0) };
                if icon(ui, c, "cap", "groovecircuit/gc_capture_length.svg") {
                    used = DRUMS;
                }
            }
        }
    }
    used
}

pub fn lane(ui: &Ui, lane: Rect, letters: &[Letter], label: &str) {
    let p = ui.painter().with_clip_rect(lane.intersect(ui.clip_rect()));
    for l in letters {
        if l.x < lane.min.x - 6.0 || l.x > lane.max.x + 6.0 {
            continue;
        }
        let lr = Rect::from_min_size(pos2(l.x - 5.5, lane.min.y + 1.0), vec2(11.0, 11.0));
        p.rect_filled(lr, 0.0, l.color);
        p.write(lr.center(), Align2::CENTER_CENTER, (l.letter as char).to_string(), FontId::proportional(10.0), Color32::BLACK);
    }
    // The beat count: ends 2 pt left of the playhead, at the top of the lane.
    p.write(pos2(lane.center().x - 2.0, lane.min.y + 8.0), Align2::RIGHT_CENTER, label, arial_b(16.4), BEAT_BLUE.c());
}

fn number_color(loaded: bool) -> Color32 {
    if loaded { hex(0x969696) } else { hex(0x323232) }
}

pub fn numbers(ui: &Ui, wa: Rect, decks: &[(u8, bool, String, Vec<Letter>)]) {
    let p = ui.painter();
    let lanes = crate::ui_perf_layouts::h_lanes(wa, 4);
    for (i, lane) in lanes.iter().enumerate() {
        let col = number_color(decks[i].1);
        p.rect_filled(Rect::from_min_max(pos2(wa.min.x, lane.min.y), pos2(lane.min.x, lane.max.y)), 0.0, WAVE_BG);
        p.rect_filled(Rect::from_min_max(pos2(lane.max.x, lane.min.y), pos2(wa.max.x, lane.max.y)), 0.0, WAVE_BG);
        for x in [wa.min.x + 6.0, wa.max.x - 6.0] {
            p.write(pos2(x, lane.center().y), Align2::CENTER_CENTER, format!("{}", decks[i].0 + 1), arial_b(13.0), col);
        }
    }
}

pub fn columns(ui: &Ui, wa: Rect, decks: &[(u8, bool, String, Vec<Letter>)]) {
    let p = ui.painter();
    let four = decks.len() == 4;
    for (i, (n, loaded, label, _)) in decks.iter().enumerate() {
        // The beat count under the lane: rekordbox's labels are 64 pt wide at 31 and 153 pt
        // (2 decks), 55 pt wide at 0, 58, 124 and 182 pt (4 decks), 12 pt above the bottom.
        let (lx, lw) = if four { ([0.0, 58.0, 124.0, 182.0][i], 55.0) } else { ([31.0, 153.0][i], 64.0) };
        p.write(pos2(wa.min.x + lx + lw / 2.0, wa.max.y - 6.5), Align2::CENTER_CENTER, label, arial_b(if four { 8.5 } else { 9.0 }), BEAT_BLUE.c());
        if four && (i == 0 || i == 3) {
            p.write(pos2(wa.min.x + if i == 0 { 35.0 } else { 213.0 }, wa.min.y + 9.0), Align2::CENTER_CENTER, format!("{}", n + 1), arial_b(13.0), number_color(*loaded));
        }
    }
}
