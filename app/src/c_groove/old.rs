//! GROOVE CIRCUIT as it was drawn before, for the comparison with the C library. The differences with what was here: Shift
//! turns the knobs slowly, a name that is too long ends in "…", the numbers of a slot only show where there is room, the
//! frame of a slot that takes a part shows over its loop, and Load, Save and the release FX light up as other buttons do.

use super::*;
use crate::c_text::Texts;
use crate::theme::*;
use crate::ui_kit as kit;
use crate::ui_player::{lighten, press_fired};
use egui::StrokeKind;
use crate::gui::old::Painter;
use crate::gui::{vec2, Align2, Color32, Pos2, Stroke};
use crate::gui::{FontId, Sense};

const PANEL: Tc = tc(0x1E1E1E, 0xF0F0F0);
const BTN_FILL: Tc = gr(0x323232);
const OUTLINE: Tc = gr(0x969696);
const GREEN: Color32 = hex(0x00FF00);

/// The boxes that their shapes fill.
const ICONS: [(&str, [f32; 4]); 9] = [
    ("play", [2.0, 1.36, 8.49, 8.64]),
    ("stop", [2.0, 1.5, 9.0, 8.5]),
    ("eject", [1.0, 1.0, 9.0, 9.0]),
    ("left", [2.65, 0.4, 8.85, 11.6]),
    ("right", [3.65, 0.4, 9.85, 11.6]),
    ("load", [0.25, 0.0, 14.25, 12.0]),
    ("save", [0.25, 0.0, 12.25, 12.0]),
    ("capture", [0.27, 0.0, 13.72, 12.5]),
    ("caplen", [0.0, 0.5, 3.0, 2.5]),
];

fn icon(p: &Painter, name: &'static str, dest: Rect, tint: Color32) {
    let bb = ICONS.iter().find(|i| i.0 == name).unwrap().1;
    let (bw, bh) = (bb[2] - bb[0], bb[3] - bb[1]);
    let k = (dest.width() / bw).min(dest.height() / bh);
    fallback_icon(p, name, Rect::from_center_size(dest.center(), vec2(bw, bh) * k), tint);
}

/// Plain shapes for when rekordbox's skin files are not installed.
fn fallback_icon(p: &Painter, name: &str, r: Rect, c: Color32) {
    let s = Stroke::new(1.2_f32, c);
    match name {
        "play" => {
            p.add(crate::gui::old::Shape::convex_polygon(vec![r.left_top(), pos2(r.max.x, r.center().y), r.left_bottom()], c, Stroke::NONE));
        }
        "stop" => {
            p.rect_filled(r, 0.5, c);
        }
        "eject" => {
            p.add(crate::gui::old::Shape::convex_polygon(vec![pos2(r.center().x, r.min.y), pos2(r.max.x, r.min.y + r.height() * 0.62), pos2(r.min.x, r.min.y + r.height() * 0.62)], c, Stroke::NONE));
            p.rect_filled(Rect::from_min_max(pos2(r.min.x, r.max.y - r.height() * 0.19), r.max), 0.0, c);
        }
        "left" => {
            p.add(crate::gui::old::Shape::line(vec![r.right_top(), pos2(r.min.x, r.center().y), r.right_bottom()], s));
        }
        "right" => {
            p.add(crate::gui::old::Shape::line(vec![r.left_top(), pos2(r.max.x, r.center().y), r.left_bottom()], s));
        }
        "pulldown" | "down" => {
            p.add(crate::gui::old::Shape::line(vec![r.left_top(), pos2(r.center().x, r.max.y), r.right_top()], Stroke::new(1.0_f32, c)));
        }
        "up" => {
            p.add(crate::gui::old::Shape::line(vec![r.left_bottom(), pos2(r.center().x, r.min.y), r.right_bottom()], Stroke::new(1.0_f32, c)));
        }
        "caplen" => {
            p.add(crate::gui::old::Shape::convex_polygon(vec![r.left_top(), r.right_top(), pos2(r.center().x, r.max.y)], c, Stroke::NONE));
        }
        "load" => {
            p.rect_stroke(Rect::from_min_max(pos2(r.min.x, r.min.y + 2.0), r.max), 0.0, s, egui::StrokeKind::Inside);
            p.line_segment([r.left_top(), pos2(r.min.x + r.width() * 0.4, r.min.y)], s);
        }
        "save" => {
            p.rect_stroke(r, 0.0, s, egui::StrokeKind::Inside);
            p.rect_stroke(Rect::from_min_max(pos2(r.min.x + 3.0, r.min.y), pos2(r.max.x - 3.0, r.center().y)), 0.0, s, egui::StrokeKind::Inside);
        }
        "capture" => {
            p.rect_stroke(Rect::from_min_max(r.min, pos2(r.max.x - 3.0, r.max.y - 3.0)), 2.0, s, egui::StrokeKind::Inside);
            p.circle_stroke(pos2(r.max.x - 2.0, r.max.y - 2.0), 1.6, s);
        }
        _ => {}
    }
}

/// How a `CustomTextButton` shows hover, press and disabled: (opacity, hover highlight).
fn feedback(resp: &crate::response::Response, enabled: bool) -> (f32, f32) {
    if !enabled {
        (0.3, 0.0)
    } else {
        // (recordbox: the press dims on its own frame and lets go softly, the hover fades.)
        let down = resp.is_pointer_button_down_on();
        (1.0 - 0.3 * crate::ui_feel::press(resp), crate::ui_feel::hover_if(resp, !down))
    }
}

fn fade(c: Color32, a: f32) -> Color32 {
    c.gamma_multiply(a)
}

/// A, B, SINGLE, MULTI: a 1 pt outline (#969696, blue when on), white bold text.
fn outline_button(ui: &mut Ui, r: Rect, id: impl std::hash::Hash, label: &str, on: bool, font: FontId) -> crate::response::Response {
    let resp = crate::c_react::at(ui, r, ui.id().with(id), Sense::click());
    let (a, hot) = feedback(&resp, true);
    let p = ui.painter();
    p.rect_stroke(r, 2.0, Stroke::new(1.0_f32, fade(if on { BLUE.c() } else { OUTLINE.c() }, a)), egui::StrokeKind::Inside);
    p.write(r.center(), Align2::CENTER_CENTER, label, font, fade(WHITE.c(), a));
    if hot > 0.0 {
        p.rect_filled(r, 2.0, crate::motion::fade(Color32::from_white_alpha(26), hot));
    }
    resp
}

fn icon_button(ui: &mut Ui, r: Rect, id: impl std::hash::Hash, name: &'static str, at: Rect, enabled: bool) -> crate::response::Response {
    let resp = crate::c_react::at(ui, r, ui.id().with(id), if enabled { Sense::click() } else { Sense::hover() });
    let (a, hot) = feedback(&resp, enabled);
    let p = ui.painter().clone();
    p.rect_filled(r, 2.0, fade(BTN_FILL.c(), a));
    icon(&p, name, at.translate(r.min.to_vec2()), fade(WHITE.c(), a));
    if hot > 0.0 {
        p.rect_filled(r, 2.0, crate::motion::fade(Color32::from_white_alpha(26), hot));
    }
    resp
}

/// An 18 pt rotary knob for a value 0..100 (step 1): drag up or down, double click for 50.
fn small_knob(ui: &mut Ui, r: Rect, id: impl std::hash::Hash, value: f32, enabled: bool) -> (Option<f32>, crate::response::Response) {
    let resp = crate::c_react::at(ui, r, ui.id().with(id), if enabled { Sense::click_and_drag() } else { Sense::hover() });
    let mut out = None;
    let acc = resp.id.with("acc");
    if resp.double_clicked() {
        out = Some(50.0);
    } else if resp.dragged() {
        // (The fraction of a step a slow drag leaves is kept for the next frame.)
        let mut v: f32 = ui.ctx().kept(|d| d.get(acc)).unwrap_or(value);
        v = (v - resp.drag_delta().y * 100.0 / 150.0).clamp(0.0, 100.0);
        ui.ctx().kept(|d| d.set(acc, v));
        if v.round() != value {
            out = Some(v.round());
        }
    } else if resp.drag_started() || !resp.is_pointer_button_down_on() {
        ui.ctx().kept(|d| d.set(acc, value));
    }
    let v = out.unwrap_or(value) / 100.0;
    let a = if enabled { 1.0 } else { 0.3 };
    let p = ui.painter();
    let c = r.center();
    // 3.927 to 8.639 rad from 12 o'clock, clockwise (the slot knob's rotary range): 270 degrees.
    let ang = |x: f32| (-225.0 + 270.0 * x).to_radians();
    let pts: Vec<Pos2> = (0..=30).map(|i| c + vec2(ang(i as f32 / 30.0).cos(), ang(i as f32 / 30.0).sin()) * 7.0).collect();
    p.add(crate::gui::old::Shape::line(pts, Stroke::new(2.0_f32, fade(if enabled { crate::ui_feel::hot_col(&resp, BTN_FILL.c(), gy(0x464646)) } else { BTN_FILL.c() }, a))));
    let t = ang(v);
    p.line_segment([c + vec2(t.cos(), t.sin()) * 3.5, c + vec2(t.cos(), t.sin()) * 8.0], Stroke::new(1.6_f32, fade(WHITE.c(), a)));
    (out, resp)
}

fn turned(used: &mut Used, id: u32, value: &mut f32, knob: (Option<f32>, crate::response::Response)) {
    if let Some(v) = knob.0 {
        if v != *value {
            used.turned = id;
        }
        *value = v;
    }
    if knob.1.drag_stopped() || knob.1.double_clicked() {
        used.settled = id;
    }
}

pub fn groove<'a>(s: &Groove<'a>, ui: &mut Ui, place: Rect) -> (Used, Groove<'a>) {
    let mut now = s.clone();
    let mut used = Used::default();
    let p = ui.painter().clone();
    p.rect_filled(place, 0.0, gy(0x141414));
    let r = Rect::from_min_max(place.min + vec2(1.0, 1.0), pos2(place.max.x - 1.0, place.max.y));
    p.rect_filled(r, 0.0, PANEL);
    let w = r.width().floor() as i32;
    let at = |x: i32, y: i32, w: i32, h: i32| Rect::from_min_size(pos2(r.min.x + x as f32, r.min.y + y as f32), vec2(w as f32, h as f32));
    if outline_button(ui, at(10, 4, 18, 18), "bankA", "A", !s.second_bank, caps(9.0)).clicked() {
        used.clicked = BANK;
    }
    if outline_button(ui, at(30, 4, 18, 18), "bankB", "B", s.second_bank, caps(9.0)).clicked() {
        used.clicked = BANK_B;
    }
    let slot_w = ((w - 98) / 4).max(40);
    for row in 0..ROWS {
        slot(&mut now, &mut used, ui, at(58 + row as i32 * (slot_w + 10), 4, slot_w, 18), row);
    }
    let v9 = (w - 377) / 3;
    if outline_button(ui, at(10, 30, 60, 18), "single", "SINGLE", !s.multi, caps(9.0)).clicked() {
        used.clicked = SINGLE;
    }
    if outline_button(ui, at(72, 30, 60, 18), "multi", "MULTI", s.multi, caps(9.0)).clicked() {
        used.clicked = MULTI;
    }
    p.write(at(v9 + 132, 30, 33, 18).left_center(), Align2::LEFT_CENTER, "GAIN", caps(9.0), WHITE.c());
    let knob = small_knob(ui, at(v9 + 165, 30, 18, 18), "gain", now.gain, true);
    turned(&mut used, GAIN, &mut now.gain, knob);
    for (x, name, id) in [(2 * v9 + 183, "load", LOAD), (2 * v9 + 206, "save", SAVE)] {
        if icon_button(ui, at(x, 30, 18, 18), name, name, Rect::from_min_size(pos2(2.0, 3.0), vec2(14.0, 12.0)), true).clicked() {
            used.clicked = id;
        }
    }
    let fr = at(3 * v9 + 224, 30, 90, 18);
    let name_r = Rect::from_min_size(fr.min, vec2(73.0, 18.0));
    let arrow_r = Rect::from_min_size(pos2(fr.max.x - 16.0, fr.min.y), vec2(16.0, 18.0));
    let nresp = crate::c_react::at(ui, name_r, ui.id().with("rfx"), Sense::click_and_drag());
    used.held = nresp.is_pointer_button_down_on();
    let lit = used.held;
    let half = |r: Rect, inner: Rect, c: Color32| {
        p.rect_filled(r, 2.0, c);
        p.rect_filled(inner, 0.0, c);
    };
    let bright = |resp: &crate::response::Response| crate::motion::mix(BTN_FILL.c(), lighten(BTN_FILL.c()), crate::ui_feel::hot(resp));
    half(name_r, Rect::from_min_max(pos2(name_r.max.x - 3.0, name_r.min.y), name_r.max), if lit { BTN_FILL.c() } else { bright(&nresp) });
    if lit {
        p.rect_stroke(name_r, 2.0, Stroke::new(1.0_f32, BLUE), StrokeKind::Inside);
    }
    p.write(name_r.center(), Align2::CENTER_CENTER, s.effect, caps(9.0), WHITE.c());
    let aresp = crate::c_react::at(ui, arrow_r, ui.id().with("rfxsel"), Sense::click());
    half(arrow_r, Rect::from_min_max(arrow_r.min, pos2(arrow_r.min.x + 3.0, arrow_r.max.y)), crate::motion::mix(BTN_FILL.c(), lighten(BTN_FILL.c()), crate::ui_feel::hover(&aresp)));
    crate::c_marks::arrow_down(&p, arrow_r.center(), 0.85, WHITE.c());
    if aresp.clicked() {
        used.clicked = EFFECT_LIST;
    }
    let (dn, up) = (at(3 * v9 + 323, 30, 12, 18), at(3 * v9 + 355, 30, 12, 18));
    let chev = Rect::from_min_size(pos2(3.0, 4.0), vec2(6.0, 10.0));
    for (rr, name, id) in [(dn, "left", SHORTER), (up, "right", LONGER)] {
        let resp = crate::c_react::at(ui, rr, ui.id().with(("rfxbeat", id)), Sense::click());
        let (a, hot) = feedback(&resp, true);
        icon(&p, name, chev.translate(rr.min.to_vec2()), fade(WHITE.c(), a));
        if hot > 0.0 {
            p.rect_filled(rr, 2.0, crate::motion::fade(Color32::from_white_alpha(26), hot));
        }
        if resp.clicked() {
            used.clicked = id;
        }
    }
    p.write(Rect::from_min_max(dn.right_top(), up.left_bottom()).center(), Align2::CENTER_CENTER, s.length.as_str(), caps(10.0), WHITE.c());
    now.rest = 0.0;
    (used, now)
}

fn slot(now: &mut Groove, used: &mut Used, ui: &mut Ui, r: Rect, n: usize) {
    let id = n as u32;
    let (names, capturing, catching, loading) = (now.names, now.capturing, now.catching, now.loading);
    let s = &mut now.slots[n];
    let p = ui.painter().clone();
    let (w, h) = (r.width(), r.height());
    let body = Rect::from_min_max(r.min, pos2(r.max.x - 2.0, r.max.y));
    p.rect_filled(r, 0.0, BG);
    let resp = crate::c_react::at(ui, r, ui.id().with(("slot", n)), Sense::click());
    let near = crate::c_panel::mouse_near(ui, r);
    if s.playing && s.level > -60.0 {
        let k = ((s.level + 40.0) / 40.0).clamp(0.0, 1.0);
        p.rect_filled(Rect::from_min_max(pos2(r.max.x - 2.0, r.max.y - h * k), r.max), 0.0, if s.level > -1.0 { hex(0xE63737) } else { GREEN });
    }
    if !near || loading || capturing {
        if let (Some(wave), Some(_)) = (s.wave, s.name) {
            let wr = Rect::from_min_max(body.min, pos2(body.max.x, body.max.y - 3.0));
            let len = wave.len().max(1);
            let mut mesh = kit::Bars::new();
            let cols = wr.width().floor().max(1.0) as usize;
            for x in 0..cols {
                let v = wave[(x * len / cols).min(len - 1)] as f32 / 255.0;
                let hh = (v * wr.height()).max(1.0);
                mesh.column(wr.min.x + x as f32 + 0.5, wr.center().y - hh / 2.0, wr.center().y + hh / 2.0, hex(0x1E8CFF));
            }
            mesh.paint(&p);
            if (1..=32).contains(&s.beats) {
                for b in 0..s.beats {
                    let x = (b as f32 / s.beats as f32 * (body.width() - 2.0)).floor().clamp(0.0, body.width() - 2.0);
                    p.rect_filled(Rect::from_min_size(pos2(body.min.x + x, r.max.y - 3.0), vec2(2.0, 2.0)), 0.0, WHITE);
                }
            }
            p.rect_filled(wr, 0.0, Color32::from_black_alpha(77));
        }
        if s.playing {
            p.rect_filled(Rect::from_min_size(pos2(body.min.x, r.max.y - 2.0), vec2(body.width() * s.played.clamp(0.0, 1.0), 2.0)), 0.0, GREEN);
        }
        if let (true, Some(name)) = (names, s.name) {
            p.write(pos2(r.min.x + 4.0, r.min.y + 8.0), Align2::LEFT_CENTER, name, bold(9.0), WHITE.c());
        }
    } else {
        used.open = id + 1;
        let pr = Rect::from_min_size(r.min + vec2(4.0, 2.0), vec2(24.0, 14.0));
        let presp = crate::c_react::at(ui, pr, ui.id().with(("play", n)), if s.ready { Sense::click() } else { Sense::hover() });
        let (a, hot) = feedback(&presp, s.ready);
        p.rect_filled(pr, 2.0, fade(BTN_FILL.c(), a));
        p.rect_stroke(pr.shrink(0.5), 2.0, Stroke::new(1.0_f32, fade(GREEN, a)), StrokeKind::Middle);
        icon(&p, if s.playing || s.waiting { "stop" } else { "play" }, Rect::from_min_size(pr.min + vec2(8.0, 3.0), vec2(8.0, 8.0)), fade(WHITE.c(), a));
        if hot > 0.0 {
            p.rect_filled(pr, 2.0, crate::motion::fade(Color32::from_white_alpha(26), hot));
        }
        if press_fired(ui, &presp) && s.ready {
            used.clicked = PLAY + id;
        }
        let er = Rect::from_min_size(pos2(pr.max.x + 2.0, pr.min.y), vec2(16.0, 14.0));
        if icon_button(ui, er, ("eject", n), "eject", Rect::from_min_size(pos2(4.0, 3.0), vec2(8.0, 8.0)), s.ready).clicked() {
            used.clicked = EJECT + id;
        }
        let room = (w - 46.0 - 54.0).max(0.0);
        let kr = Rect::from_min_size(pos2(r.min.x + 46.0 + (room / 2.0).floor(), r.min.y), vec2(18.0, 18.0));
        let shown = format!("{} dB", groove::knob_text(s.gain));
        let knob = small_knob(ui, kr, ("slotgain", n), s.gain, s.ready);
        let knob = (knob.0, knob.1.tip(shown));
        turned(used, SLOT_GAIN + id, &mut s.gain, knob);
        let bpm_r = Rect::from_min_size(pos2(r.max.x - 35.0, r.min.y + 4.0), vec2(17.0, 11.0));
        let beat_r = Rect::from_min_size(pos2(r.max.x - 15.0, r.min.y + 4.0), vec2(12.0, 11.0));
        if s.name.is_some() && s.ready && bpm_r.min.x >= kr.max.x {
            if s.bpm > 0.0 {
                p.write(bpm_r.center(), Align2::CENTER_CENTER, format!("{:.0}", s.bpm), bold(9.0), WHITE.c());
                p.line_segment([pos2(r.max.x - 15.5, r.min.y + 5.0), pos2(r.max.x - 15.5, r.min.y + 14.0)], Stroke::new(1.0_f32, WHITE));
                p.write(beat_r.center(), Align2::CENTER_CENTER, format!("{}", s.beats), bold(9.0), WHITE.c());
            }
            let info = ui.interact(Rect::from_min_max(bpm_r.min, beat_r.max), ui.id().with(("slotinfo", n)), Sense::hover());
            info.tip(format!("Track title: {}\nBPM: {:.0}\nNumber of beats: {}", s.name.unwrap_or_default(), s.bpm, s.beats));
        }
    }
    if capturing {
        p.rect_stroke(r, 0.0, Stroke::new(1.0_f32, BLUE), StrokeKind::Inside);
        if press_fired(ui, &resp) {
            used.clicked = super::SLOT + id;
        }
    }
    let caught = crate::ui_feel::appear(ui.id().with(("feel_gccap", n)), catching && near);
    if caught > 0.0 {
        p.rect_stroke(r, 0.0, Stroke::new(2.0_f32, crate::motion::fade(hex(0x8214EB), caught)), StrokeKind::Inside);
    }
}

pub fn capture(s: &Capture, ui: &mut Ui, area: Rect) -> u32 {
    let p = ui.painter().clone();
    let o = area.min;
    let h = area.height().floor() as i32;
    let at = |x: i32, y: i32, w: i32, hh: i32| Rect::from_min_size(pos2(o.x + x as f32, o.y + y as f32), vec2(w as f32, hh as f32));
    let mut clicked = 0;
    let lane = h / s.decks.max(1) as i32;
    for n in 0..s.decks {
        let r = at(4, (lane - 14) / 2 + n as i32 * lane, 14, 14);
        let resp = crate::c_react::at(ui, r, ui.id().with(("gccap", n)), Sense::click());
        let (a, hot) = feedback(&resp, true);
        icon(&p, "capture", Rect::from_min_size(r.min, vec2(14.0, 13.0)), fade(if s.on == n + 1 { BLUE.c() } else { WHITE.c() }, a));
        if hot > 0.0 {
            p.rect_filled(r, 2.0, crate::motion::fade(Color32::from_white_alpha(26), hot));
        }
        if resp.clicked() {
            clicked = CAPTURE_DECK + n;
        }
    }
    let lr = at(4, (h - 14) / 2, 14, 14);
    let resp = crate::c_react::at(ui, lr, ui.id().with("gccaplen"), Sense::click());
    let (a, hot) = feedback(&resp, true);
    p.rect_stroke(lr, 2.0, Stroke::new(1.0_f32, fade(gy(0x646464), a)), StrokeKind::Inside);
    p.write(lr.center() - vec2(0.5, 0.5), Align2::CENTER_CENTER, format!("{}", s.beats), FontId::proportional(8.0), fade(WHITE.c(), a));
    icon(&p, "caplen", Rect::from_min_size(lr.min + vec2(10.0, 11.0), vec2(3.0, 2.0)), fade(WHITE.c(), a));
    if hot > 0.0 {
        p.rect_filled(lr, 2.0, crate::motion::fade(Color32::from_white_alpha(26), hot));
    }
    if resp.clicked() {
        clicked = CAPTURE_LENGTH;
    }
    clicked
}
