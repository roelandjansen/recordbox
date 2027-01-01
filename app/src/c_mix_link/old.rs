//! MIX POINT LINK as it was drawn before, for the comparison with the C library. The differences with what was here: "MIX
//! IN :" and "MIX OUT :" get smaller letters where there is no room, not narrower ones, and the
//! sign of a cue next to the lane shows its part that is inside, as does the white frame at the end of the longest track.

use super::*;
use crate::c_text::Texts;
use crate::theme::*;
use crate::gui::old::{Painter, Shape};
use crate::gui::{vec2, Align2, Stroke};
use crate::gui::Sense;

const LANE_X: f32 = 100.0;
/// rekordbox's blue of lit skin buttons (0, 125, 225).
const LIT: Color32 = hex(0x007DE1);

/// SILENT (`mpl_silent`, 18 x 18): a ring, a small waveform and a stroke through both.
fn silent_icon(p: &Painter, r: Rect, c: Color32) {
    let o = r.center();
    p.circle_stroke(o, 8.3, Stroke::new(1.0_f32, c));
    for (dx, h) in [(-6.0f32, 3.0f32), (-4.0, 6.0), (-2.0, 3.0), (0.0, 8.0), (2.0, 4.0), (4.0, 9.0), (6.0, 3.0)] {
        p.rect_filled(Rect::from_center_size(o + vec2(dx, 0.5), vec2(1.0, h)), 0.0, c);
    }
    p.rect_filled(Rect::from_center_size(o + vec2(0.0, 0.5), vec2(15.0, 1.0)), 0.0, c);
    p.line_segment([o + vec2(-6.0, -6.0), o + vec2(6.0, 6.0)], Stroke::new(1.0_f32, c));
}

/// Waveform Scrolling (`mpl_move_waveform`, 16 x 8): an arrow with two heads.
fn move_icon(p: &Painter, r: Rect, c: Color32) {
    let o = r.center() - vec2(8.0, 4.0);
    let at = |x: f32, y: f32| o + vec2(x, y);
    p.rect_filled(Rect::from_min_max(at(4.0, 3.0), at(12.0, 5.0)), 0.0, c);
    p.add(Shape::convex_polygon(vec![at(0.0, 4.0), at(4.0, 0.0), at(4.0, 8.0)], c, Stroke::NONE));
    p.add(Shape::convex_polygon(vec![at(16.0, 4.0), at(12.0, 8.0), at(12.0, 0.0)], c, Stroke::NONE));
}

/// A marker button (`mpl_mix_in_*` / `mpl_mix_out_*`, 23 x 23): round at the outer side,
/// with the bracket; lit, it is blue and carries the deck's letter.
fn marker_icon(p: &Painter, r: Rect, out: bool, on: bool, deck: usize) {
    let fill = if on { LIT } else { gy(0x1B1B1B) };
    let fg = if on { Color32::BLACK } else { WHITE.c() };
    let o = r.min;
    let (w, h) = (r.width(), r.height());
    let (round, square) = if out { (r, Rect::from_min_max(o, o + vec2(w / 2.0, h))) } else { (r, Rect::from_min_max(o + vec2(w / 2.0, 0.0), r.max)) };
    p.rect_filled(round, w / 2.0, fill);
    p.rect_filled(square, 0.0, fill);
    // The bracket: 3.5 pt wide, 9.5 pt tall, 1 pt strokes.
    let bx = if out { 6.5 } else { 14.5 };
    let (x0, x1) = (o.x + bx, o.x + bx + 3.5);
    let (y0, y1) = (o.y + 7.5, o.y + 17.0);
    let stem = if out { x1 - 1.0 } else { x0 };
    p.rect_filled(Rect::from_min_max(pos2(stem, y0), pos2(stem + 1.0, y1)), 0.0, fg);
    p.rect_filled(Rect::from_min_max(pos2(x0, y0), pos2(x1, y0 + 1.0)), 0.0, fg);
    p.rect_filled(Rect::from_min_max(pos2(x0, y1 - 1.0), pos2(x1, y1)), 0.0, fg);
    if on {
        let lx = if out { 14.5 } else { 8.5 };
        crate::painter::Painter::of(p).write(o + vec2(lx, 11.5), Align2::CENTER_CENTER, ((b'A' + deck as u8) as char).to_string(), caps(8.0), fg);
    }
}

fn close_icon(p: &Painter, r: Rect, c: Color32) {
    let o = r.center();
    p.line_segment([o + vec2(-3.5, -3.5), o + vec2(3.5, 3.5)], Stroke::new(1.3_f32, c));
    p.line_segment([o + vec2(-3.5, 3.5), o + vec2(3.5, -3.5)], Stroke::new(1.3_f32, c));
}

/// All but the lanes. (It moves the view itself.)
pub fn link(s: &Link, ui: &mut Ui, r: Rect) -> (Used, f64) {
    let mut used = Used::default();
    let mut view = s.view;
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    p.rect_filled(r, 0.0, BG);
    let o = r.min;
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(o + vec2(x, y), vec2(w, h));
    // ---- toolbar
    p.rect_filled(at(0.0, 2.0, r.width(), 24.0), 0.0, BG2);
    for (i, (label, mode, x, w)) in [("MIX IN", MODE_IN, 20.0f32, 60.0f32), ("MIX OUT", MODE_OUT, 82.0, 62.0)].into_iter().enumerate() {
        let br = at(x, 6.0, w, 16.0);
        let on = s.sets_out == (mode == MODE_OUT);
        let resp = crate::c_react::at(ui, br, ui.id().with(("mpl_mode", i)), Sense::click());
        p.rect_filled(br, 1.0, if on { BLUE.c() } else { crate::ui_feel::hl(&resp, BTN.c(), gy(0x343434)) });
        p.write(br.center() + vec2(1.0, 0.5), Align2::CENTER_CENTER, label, rb(10.5), if on { Color32::BLACK } else { WHITE.c() });
        if resp.clicked() {
            used.clicked = if mode == MODE_IN { SET_IN } else { SET_OUT };
        }
    }
    for (i, (x, dir)) in [(164.0f32, -1i32), (199.0, 1)].into_iter().enumerate() {
        let br = at(x, 6.0, 25.0, 16.0);
        let resp = crate::c_react::at(ui, br, ui.id().with(("mpl_sel", i)), Sense::click());
        p.rect_filled(br, 2.0, crate::ui_feel::hl(&resp, BTN.c(), gy(0x343434)));
        let c = br.center();
        let s = dir as f32;
        p.add(Shape::line(vec![c + vec2(-1.6 * s - 0.5, -3.1), c + vec2(1.6 * s - 0.5, 0.0), c + vec2(-1.6 * s - 0.5, 3.1)], Stroke::new(1.4_f32, gy(0x969696))));
        if resp.clicked() {
            used.clicked = if dir < 0 { BACK } else { ON };
        }
    }
    for x in [244.0, 344.0, 406.0] {
        p.rect_filled(at(x, 8.0, 1.0, 12.0), 0.0, gy(0x323232));
    }
    // SILENT and EDIT act on the selected deck (or the one holding the MIX IN point).
    let sd = s.can_silence.then_some(());
    let (s_on, e_on) = (s.silent, s.edits);
    let sr = at(264.0, 5.0, 18.0, 18.0);
    let resp = crate::c_react::at(ui, sr, ui.id().with("mpl_silent"), Sense::click());
    silent_icon(&p, sr, if s_on { LIT } else if sd.is_some() { gy(0x969696) } else { gy(0x404040) });
    if resp.clicked() {
        used.clicked = SILENT;
    }
    p.rect_filled(at(287.0, 13.5, 5.0, 1.0), 0.0, gy(0x404040));
    let er = at(297.0, 7.0, 27.0, 12.0);
    let resp = crate::c_react::at(ui, er.expand(2.0), ui.id().with("mpl_edit"), Sense::click());
    p.write(pos2(er.min.x + 1.0, er.center().y + 1.5), Align2::LEFT_CENTER, "EDIT", rb(11.0), if e_on { LIT } else if sd.is_some() { gy(0x969696) } else { gy(0x626262) });
    if resp.clicked() {
        used.clicked = EDIT;
    }
    let mr = at(364.0, 2.0, 22.0, 22.0);
    let resp = crate::c_react::at(ui, mr, ui.id().with("mpl_move"), Sense::click());
    move_icon(&p, mr, if s.moves { LIT } else { gy(0x969696) });
    if resp.clicked() {
        used.clicked = MOVE;
    }
    let lr = at(426.0, 5.0, 104.0, 18.0);
    let (ready, linked) = (s.ready, s.linked);
    let resp = crate::c_react::at(ui, lr, ui.id().with("mpl_link"), Sense::click());
    if linked && !ready {
        p.rect_filled(lr, 2.0, BLUE);
    }
    p.rect_stroke(lr, 2.0, Stroke::new(1.0_f32, if ready { gy(0x969696) } else if linked { BLUE.c() } else { gy(0x434343) }), egui::StrokeKind::Inside);
    p.write(lr.center() + vec2(0.0, 0.5), Align2::CENTER_CENTER, "MIX POINT LINK", rb(11.8), if linked && !ready { Color32::BLACK } else if ready { WHITE.c() } else { gy(0x626262) });
    if resp.clicked() {
        used.clicked = LINK;
    }

    // ---- geometry below the toolbar
    let count = s.deck_count as usize;
    let four = count == 4;
    let up = if s.times { 0.0 } else { 24.0 };
    let (pitch, box_y0, box_h) = if four { (48.0, 77.0 - up, 44.0) } else { (69.0, 81.0 - up, 55.0) };
    let lane_w = (r.width() - LANE_X).max(100.0);
    let span = s.span;
    let pps = lane_w as f64 / span;
    let longest = (0..count).map(|d| s.decks[d].duration).fold(0.0f64, f64::max);

    // ---- overview and time scale

    if longest > 0.0 {
        let ox = o.x + LANE_X;
        let oy = o.y + 31.0;
        let sx = |t: f64| ox + (t / longest) as f32 * lane_w;
        for d in 0..count {
            let dk = &s.decks[d];
            if !dk.there || dk.duration <= 0.0 {
                continue;
            }
            let y = oy + 3.0 + 3.0 * d as f32;
            p.rect_filled(Rect::from_min_max(pos2(ox, y + 0.5), pos2(sx(dk.duration), y + 1.5)), 0.0, gy(0x7D7D7D));
            let mark = |t: f64, c: Color32| {
                let x = sx(t).round();
                p.rect_filled(Rect::from_min_max(pos2(x - 1.0, y), pos2(x + 3.0, y + 3.0)), 0.0, BG);
                p.rect_filled(Rect::from_min_max(pos2(x, y), pos2(x + 2.0, y + 3.0)), 0.0, c);
            };

            for t in [dk.mix_in, dk.mix_out] {
                if t != -1.0 {
                    mark(t, LIT);
                }
            }

            mark(dk.position, WHITE.c());
        }
        // The part of the track the lanes show.
        let v0 = view.clamp(0.0, longest);
        let x0 = sx(v0).min(ox + lane_w - 4.0);
        let w = ((span / longest) as f32 * lane_w).min(lane_w - (x0 - ox)).max(4.0);
        p.rect_stroke(Rect::from_min_size(pos2(x0, oy + 1.0), vec2(w, 16.0)), 0.0, Stroke::new(1.0_f32, WHITE), egui::StrokeKind::Inside);
        // Clicking or dragging on the overview moves the lanes there.
        let orr = Rect::from_min_size(pos2(ox, oy), vec2(lane_w, 18.0));
        let resp = crate::c_react::at(ui, orr, ui.id().with("mpl_overview"), Sense::click_and_drag());
        if let Some(pp) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked()) {
            let t = ((pp.x - ox) / lane_w) as f64 * longest - span / 2.0;
            view = t.clamp(0.0, (longest - span * 0.5).max(0.0));
            used.moved = true;
        }
        // The wheel over the overview or the time labels zooms all lanes together.
        let zr = Rect::from_min_size(pos2(ox, oy), vec2(lane_w, 42.0));
        used.on_times = ui.of_egui().rect_contains_pointer(zr.into());
    }
    if s.times {
        let v0 = view;
        for k in 0..6 {
            let x = o.x + LANE_X + k as f32 * ((lane_w - 3.5) / 6.0);
            let t = (v0 + (x - o.x - LANE_X) as f64 / pps).max(0.0);
            p.rect_filled(Rect::from_min_max(pos2(x, o.y + 62.0), pos2(x + 0.5, o.y + 71.0)), 0.0, gy(0x4A4A4A));
            // (The first label starts on its tick, the others are centred on theirs.)
            p.write(pos2(x + if k == 0 { 0.0 } else { 1.5 }, o.y + 58.5), if k == 0 { Align2::LEFT_CENTER } else { Align2::CENTER_CENTER }, format!("{:02}:{:02}", t.round() as i64 / 60, t.round() as i64 % 60), rb(11.6), gy(0x969696));
        }
    }

    // ---- deck boxes, markers and lanes

    for d in 0..count {
        let by = box_y0 + pitch * d as f32;
        let br = at(1.0, by, 95.0, box_h);
        let sel = s.selected == d as u32 + 1;
        p.rect_filled(br, 0.0, if s.decks[d].free || sel { gy(0x323232) } else { gy(0x323232).gamma_multiply(0.4) });
        if sel {
            p.rect_filled(Rect::from_min_size(br.min, vec2(16.0, box_h)), 0.0, BLUE);
            p.rect_stroke(br, 0.0, Stroke::new(1.0_f32, BLUE), egui::StrokeKind::Inside);
        }
        p.write(pos2(o.x + 9.25, br.center().y + 2.0), Align2::CENTER_CENTER, format!("{}", d + 1), bold(10.5), if sel { Color32::BLACK } else { gy(0x969696) });

        for (which, x, set) in [(MODE_IN, 25.5f32, s.decks[d].mix_in != -1.0), (MODE_OUT, 60.0, s.decks[d].mix_out != -1.0)] {
            let ir = Rect::from_min_size(pos2(o.x + x, br.center().y - 11.5), vec2(24.5, 24.5));
            let resp = crate::c_react::at(ui, ir, ui.id().with(("mpl_mark", d, which)), Sense::click());
            marker_icon(&p, ir, which == MODE_OUT, set, d);
            if resp.clicked() && set {
                used.clicked = if which == MODE_IN { MARK_IN } else { MARK_OUT } + d as u32;
            }
        }
    }
    // ---- readouts and guidance
    let ry = r.max.y - 18.25;

    let grey = gy(0x969696);

    for (label, x, deck, t, which) in [("MIX IN :", 26.0f32, s.mix_in, if s.mix_in > 0 { s.decks[s.mix_in as usize - 1].mix_in } else { -1.0 }, MODE_IN), ("MIX OUT :", 205.5, s.mix_out, if s.mix_out > 0 { s.decks[s.mix_out as usize - 1].mix_out } else { -1.0 }, MODE_OUT)] {
        // (rekordbox's labels are 50 and 55 pt wide and squeeze their text to fit.)
        let (wide, room) = (p.measure(label, rb(11.3), grey).size().x, if which == MODE_IN { 44.0 } else { 50.0 });
        p.write(pos2(o.x + x, ry + 1.0), Align2::LEFT_CENTER, label, rb(if wide > room { 11.3 * (room / wide) } else { 11.3 }), grey);
        if deck > 0 && t != -1.0 {
            let vx = o.x + x + if which == MODE_IN { 50.0 } else { 55.0 };
            p.write(pos2(vx, ry), Align2::LEFT_CENTER, format!("DECK{deck}  {:3}:{:02}", t as i64 / 60, t as i64 % 60), rb(11.6), WHITE.c());
            let cr = Rect::from_min_size(pos2(vx + 84.0, ry - 10.0), vec2(20.0, 20.0));
            let resp = crate::c_react::at(ui, cr, ui.id().with(("mpl_del", which)), Sense::click());
            close_icon(&p, cr, crate::ui_feel::hl(&resp, grey, WHITE.c()));

            if resp.clicked() {
                used.clicked = if which == MODE_IN { CLEAR_IN } else { CLEAR_OUT };
            }
        }
    }
    let g = &s.guide;
    if !g.is_empty() && r.width() > 520.0 {
        let gal = crate::c_text::Line::new(ui.ctx(), g.clone(), rb(10.5), grey, 0.0, r.width() - 410.0);
        p.put(pos2(o.x + 400.0, ry - gal.size().y / 2.0), &gal);
    }
    (used, view)
}

/// What is over the waveform of a deck.
pub fn lane(s: &Lane, ui: &mut Ui, lr: Rect) -> LaneUsed {
    let mut used = LaneUsed::default();
    let p = ui.painter().clone();
    let (v0, pps, four) = (s.view, s.scale, s.small);
        let lp = p.with_clip_rect(Rect::from_min_max(pos2(lr.min.x - 3.0, lr.min.y), lr.max).intersect(ui.clip_rect()));
        let x_of = |t: f64| lr.min.x + ((t - v0) * pps) as f32;
        let t_of = |x: f32| v0 + (x - lr.min.x) as f64 / pps;

        let (top, bot) = (lr.min.y + 1.5, lr.max.y - 1.5);
        // Beats: a small grey mark at both edges; bars red, joined by a white line.

        {

            for b in &s.beats {
                let x = x_of(b.at).round();
                if b.bar {
                    lp.rect_filled(Rect::from_min_max(pos2(x, top + 5.0), pos2(x + 1.0, bot - 5.0)), 0.0, WHITE);
                    lp.add(Shape::convex_polygon(vec![pos2(x - 2.5, top), pos2(x + 3.5, top), pos2(x + 0.5, top + 4.0)], hex(0xE01010), Stroke::NONE));
                    lp.add(Shape::convex_polygon(vec![pos2(x - 2.5, bot), pos2(x + 3.5, bot), pos2(x + 0.5, bot - 4.0)], hex(0xE01010), Stroke::NONE));
                } else {
                    for (y0, y1, cap) in [(top, top + 3.5, top), (bot - 3.5, bot, bot - 1.0)] {
                        lp.rect_filled(Rect::from_min_max(pos2(x, y0), pos2(x + 1.0, y1)), 0.0, gy(0x808080));
                        lp.rect_filled(Rect::from_min_max(pos2(x - 1.0, cap), pos2(x + 2.0, cap + 1.0)), 0.0, gy(0x808080));
                    }
                }
            }
        }
        // SILENT: the muted stretch, from the start of the track to the end point.

        if s.silent != -1.0 {
            let xe = x_of(s.silent);
            lp.rect_filled(Rect::from_min_max(pos2(x_of(0.0), lr.min.y + 6.0), pos2(xe, lr.max.y - 6.0)), 0.0, Color32::from_black_alpha(150));
            lp.rect_filled(Rect::from_min_max(pos2(xe - 0.5, lr.min.y + 6.0), pos2(xe + 0.5, lr.max.y - 6.0)), 0.0, gy(0x969696));
        }
        // Cues: hot cues in their colour and memory cues in red along the top, the current
        // cue in orange at the bottom.
        let mut cue_x: Vec<(f32, f64)> = vec![];
        for c in &s.cues {
            let x = x_of(c.at);
            if x < lr.min.x - 8.0 || x > lr.max.x + 8.0 {
                continue;
            }
            let col = c.color;
            lp.add(Shape::convex_polygon(vec![pos2(x - 4.0, top), pos2(x + 4.0, top), pos2(x, top + 7.0)], col, Stroke::NONE));
            cue_x.push((x, c.at));
        }
        let xc = x_of(s.cue);
        lp.add(Shape::convex_polygon(vec![pos2(xc - 6.5, bot + 1.0), pos2(xc + 6.5, bot + 1.0), pos2(xc, bot - 9.0)], CUE_MARK, Stroke::NONE));
        cue_x.push((xc, s.cue));
        // The MIX points: a 2 pt line in the markers' blue with the bracket at its head.
        for (t, out) in [(s.mix_in, false), (s.mix_out, true)] {
            if t == -1.0 {
                continue;
            }
            let x = x_of(t).round();
            lp.rect_filled(Rect::from_min_max(pos2(x - 1.0, lr.min.y), pos2(x + 1.0, lr.max.y)), 0.0, LIT);
            let tag = Rect::from_min_size(pos2(if out { x - 13.0 } else { x + 1.0 }, lr.min.y), vec2(12.0, 12.0));
            lp.rect_filled(tag, 0.0, LIT);
            lp.write(tag.center(), Align2::CENTER_CENTER, if out { "]" } else { "[" }, caps(9.0), Color32::BLACK);
        }
        // The playhead.
        let xp = x_of(s.position).round();
        lp.rect_filled(Rect::from_min_max(pos2(xp, lr.min.y), pos2(xp + 1.0, lr.max.y)), 0.0, gy(0x717171));
        // A linked MIX IN deck counts its bars from the MIX IN point
        // (`operateWaveViewSetMixPointBeatCountMode`, set by `doMixPointLinkStart`): "-1.2Bars"
        // three beats before it, in the beat count's blue, ending 2 pt left of the playhead.
        if !s.bars.is_empty() {

            lp.write(pos2(xp as f32 - 2.0, lr.min.y + 9.0), Align2::RIGHT_CENTER, &s.bars, crate::ui_perf_layouts::arial_b(if four { 11.0 } else { 13.0 }), crate::theme::BEAT_BLUE.c());
        }
        // Clicks and drags.
        let resp = crate::c_react::at(ui, lr, ui.id().with("mpl_lane"), Sense::click_and_drag());
        if s.moves {
            if resp.dragged() {
                used.moved = resp.drag_delta().x;
            }
        } else if resp.clicked() {
            if let Some(pp) = resp.interact_pointer_pos() {
                // On a cue marker the cue's own time is taken.
                let near_edge = pp.y < top + 9.0 || pp.y > bot - 10.0;
                let hit = cue_x.iter().filter(|(x, _)| near_edge && (pp.x - x).abs() <= 6.0).min_by(|a, b| (pp.x - a.0).abs().partial_cmp(&(pp.x - b.0).abs()).unwrap());
                match hit {
                    Some((_, t)) => (used.clicked, used.on_cue, used.at) = (true, true, *t),
                    None => (used.clicked, used.at) = (true, t_of(pp.x)),
                }
            }
        }
    used
}
