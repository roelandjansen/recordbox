//! The lower half of a deck in PERFORMANCE beside its pads, from the C library (c/ui/platter.h): the box for loops, and the
//! platter with CUE, PLAY and the tempo. Here is only what they tell and what they do.

use crate::wake::Again as _;
use crate::output::Output as _;
use crate::input::Seen as _;
use crate::app::App;
use crate::c_controls::{Area, Point};
use crate::c_panel::{show_in, Controls, Pictures, RawPanel};
use crate::ui_perf_layouts::Dk;
use crate::gui::{vec2, Color32, Pos2, Rect};
use crate::response::Response;
use crate::ui::Ui;

// The controls of the box.
const LOOP_SIZE: u32 = 1;
const LOOP_HALVE: u32 = 2;
const LOOP_DOUBLE: u32 = 3;
const LOOP_RELOOP: u32 = 4;
const LOOP_IN: u32 = 5;
const LOOP_OUT: u32 = 6;
const LOOP_AUTO: u32 = 7;
const LOOP_MANUAL: u32 = 8;

// Those of the platter.
const PLAY: u32 = 3;
const JOG: u32 = 4;
const BPM: u32 = 5;
const RANGE: u32 = 6;
const SLOWER: u32 = 7;
const FASTER: u32 = 8;
const RESET: u32 = 9;
const SLIP: u32 = 10;
const QUANTIZE: u32 = 11;
const MASTER_TEMPO: u32 = 12;

#[repr(C)]
struct RawBox {
    manual: bool,
    looping: bool,
    beats: *const u8,
    beats_length: usize,
}

#[repr(u32)]
#[derive(Clone, Copy, Debug)]
enum Size {
    Rows,
    Low,
    Columns,
}

impl Size {
    fn of(dk: Dk) -> Self {
        match dk {
            Dk::V2 => Size::Columns,
            Dk::H4 | Dk::V4 => Size::Low,
            _ => Size::Rows,
        }
    }

    fn area(self) -> crate::gui::Vec2 {
        match self {
            Size::Rows => vec2(200.0, 126.0),
            Size::Low => vec2(188.0, 112.0),
            Size::Columns => vec2(222.0, 178.0),
        }
    }
}

/// struct platter.
#[repr(C)]
#[derive(Clone, Debug)]
struct Platter {
    loaded: bool,
    ready: bool,
    playing: bool,
    cue_lit: bool,
    angle: f32,
    cue_angle: f32,
    next: f32,
    next_color: Color32,
    bpm: f64,
    percent: f64,
    range: f64,
    follows: bool,
    dim: bool,
    slip: bool,
    quantize: bool,
    master_tempo: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Use {
    clicked: u32,
    cue_pressed: bool,
    cue_held: bool,
}

/// Where things are, from the left top of the panel.
#[repr(C)]
struct Found {
    middle: Point,
    radius: f32,
    cue: Point,
    play: Point,
    range: Point,
    slip: Point,
    quantize: Point,
    master_tempo: Point,
}

extern "C" {
    fn loop_box_show(p: *mut RawPanel, r: Area, b: *const RawBox) -> u32;
    fn platter_show(p: *mut RawPanel, r: Area, size: Size, t: *const Platter) -> Use;
    fn platter_find(size: Size) -> Found;
}

pub(crate) struct Places {
    middle: crate::gui::Vec2,
    radius: f32,
    pub cue: crate::gui::Vec2,
    pub play: crate::gui::Vec2,
    pub range: crate::gui::Vec2,
    pub slip: crate::gui::Vec2,
    pub quantize: crate::gui::Vec2,
    pub master_tempo: crate::gui::Vec2,
}

pub(crate) fn places(dk: Dk) -> Places {
    // SAFETY: it only looks them up.
    let f = unsafe { platter_find(Size::of(dk)) };
    let v = |p: Point| vec2(p.x, p.y);
    Places { middle: v(f.middle), radius: f.radius, cue: v(f.cue), play: v(f.play), range: v(f.range), slip: v(f.slip), quantize: v(f.quantize), master_tempo: v(f.master_tempo) }
}

#[derive(Clone, Debug)]
struct LoopBox {
    manual: bool,
    looping: bool,
    beats: String,
}

impl LoopBox {
    /// Returns the control that was clicked, or 0.
    fn show(&self, ui: &Ui, r: Rect) -> u32 {
        let raw = RawBox { manual: self.manual, looping: self.looping, beats: self.beats.as_ptr(), beats_length: self.beats.len() };
        // SAFETY: `raw` and its text live until it returns.
        show_in(ui, ui.id().with("loop_box"), r, &Pictures::default(), |p, r| unsafe { loop_box_show(p, r, &raw) }).0
    }
}

/// `o`: its left top.
pub(crate) fn loop_box(app: &mut App, ui: &Ui, o: Pos2, n: u8) {
    let looping = app.loop_active().is_some();
    let state = LoopBox { manual: app.px.loop_manual[n as usize], looping, beats: crate::player_ext::beats_text(app.prefs.loop_beats) };
    let loaded = app.deck.track.is_some();
    match state.show(ui, Rect::from_min_size(o, vec2(68.0, 87.0))) {
        LOOP_SIZE if loaded && looping => app.loop_exit(),
        LOOP_SIZE if loaded => app.auto_loop(app.prefs.loop_beats),
        LOOP_HALVE => app.resize_loop(0.5),
        LOOP_DOUBLE => app.resize_loop(2.0),
        LOOP_RELOOP if loaded => app.exit_reloop(),
        LOOP_IN if loaded => app.loop_in_pressed(),
        LOOP_OUT if loaded => app.loop_out_pressed(),
        LOOP_AUTO => app.px.loop_manual[n as usize] = false,
        LOOP_MANUAL => app.px.loop_manual[n as usize] = true,
        _ => {}
    }
}

impl Platter {
    fn of(app: &App, ui: &Ui, n: u8) -> Self {
        let loaded = app.deck.track.is_some();
        let playing = app.playing();
        let rpm = app.platter_rps() * 60.0;
        let next = app.hot_cue_countdown();
        // (It blinks while the track goes on in the background.)
        let blink = app.slip_running() && (ui.seen(|i| i.time) * 2.0) as i64 % 2 == 0;
        Platter {
            loaded,
            ready: app.deck.audio.is_some(),
            playing,
            cue_lit: loaded && (!playing || app.deck.cue_preview),
            angle: crate::deck::platter_angle_deg(crate::ui_feel::shown_pos(app), rpm),
            cue_angle: crate::deck::platter_angle_deg(app.deck.cue_point, rpm),
            next: next.map_or(0.0, |c| c.0),
            next_color: next.map_or(Color32::TRANSPARENT, |c| c.1),
            bpm: if loaded { app.effective_bpm() } else { 0.0 },
            percent: (app.deck_speed() - 1.0) * 100.0,
            range: app.tempo_range() * 100.0,
            follows: app.sync_follower(),
            dim: crate::automix::tempo_dimmed(app, n),
            slip: app.deck.x.slip && !blink,
            quantize: app.prefs.quantize,
            master_tempo: app.deck.x.master_tempo,
        }
    }

    fn show(&self, ui: &Ui, o: Pos2, size: Size) -> (Use, Controls) {
        // SAFETY: `self` lives until it returns.
        show_in(ui, ui.id().with("platter"), Rect::from_min_size(o, size.area()), &Pictures::default(), |p, r| unsafe { platter_show(p, r, size, self) })
    }
}

/// `o`: its left top. `keys`: the keyboard is for this deck.
pub(crate) fn show(app: &mut App, ui: &mut Ui, o: Pos2, n: u8, dk: Dk, keys: bool) {
    let state = Platter::of(app, ui, n);
    let (done, controls) = state.show(ui, o, Size::of(dk));

    if done.cue_pressed && !app.deck.cue_preview {
        app.cue_down();
    }
    let key_held = keys && app.prefs.key_for("cue").is_some_and(|k| ui.seen(|i| i.key_down(k)));
    if !done.cue_held && app.deck.cue_preview && !key_held && !app.deck.x.wave_cue_held {
        app.cue_up();
    }
    if let Some(jog) = controls.get(JOG) {
        let at = places(dk);
        crate::deck::platter_jog(app, ui, n, jog, o + at.middle, at.radius);
    }
    if let Some(bpm) = controls.get(BPM) {
        drag_bpm(app, ui, bpm);
    }
    for (id, way) in [(SLOWER, -1), (FASTER, 1)] {
        if controls.get(id).is_some_and(|b| crate::c_deck_row::click_or_repeat(ui, b)) {
            app.tempo_step(way);
        }
    }
    match done.clicked {
        PLAY => app.play_pause_synced(),
        RANGE => app.tempo_range_next(),
        RESET => app.tempo_reset(),
        SLIP => app.toggle_slip(),
        QUANTIZE => app.toggle_quantize(),
        MASTER_TEMPO => app.toggle_master_tempo(),
        _ => {}
    }
    if app.slip_running() {
        ui.ctx().again_after(std::time::Duration::from_millis(100));
    }
}

/// Up is faster, 250 points for the whole range (`BpmLabel`).
fn drag_bpm(app: &mut App, ui: &Ui, resp: &Response) {
    if resp.drag_started() {
        let from = ui.seen(|i| i.pointer.press_origin()).map_or(resp.rect.center().y, |p| p.y);
        app.deck.x.dk.bpm_drag = Some((from, app.effective_bpm()));
    }
    if let (true, Some((from, start)), Some(at)) = (resp.dragged(), app.deck.x.dk.bpm_drag, ui.seen(|i| i.pointer.latest_pos())) {
        ui.ctx().cursor(crate::gui::CursorIcon::ResizeVertical);
        app.bpm_drag_to(crate::deck::bpm_drag_value(start, app.current_bpm(), app.tempo_range(), at.y - from));
    }
    if resp.drag_stopped() {
        app.deck.x.dk.bpm_drag = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_deck_side::tests::compare;
    use crate::c_text::Texts;
    use crate::c_tip::Tips;
    use crate::theme::*;
    use crate::ui_feel::{hl, hl_if};
    use crate::ui_perf_layouts::arial_b;
    use crate::ui_player::{lighten, press_fired};
    use crate::gui::{pos2, Align2, Stroke};
    use crate::gui::Sense;
    use rand::rngs::StdRng;
    use rand::Rng;

    const PANEL: Tc = tc(0x1E1E1E, 0xF0F0F0);

    fn flat(ui: &Ui, r: Rect, id: u32, label: &str, on: bool, tip: &str) -> bool {
        let fill = if on { BLUE.c() } else { BTN.c() };
        let resp = crate::c_react::at(ui, r, ui.id().with(id), Sense::click());
        ui.painter().rect_filled(r, 2.0, hl_if(&resp, !on, fill, lighten(fill)));
        ui.painter().write(r.center(), Align2::CENTER_CENTER, label, caps(8.5), WHITE.c());
        resp.tip(tip).clicked()
    }

    /// The box as it was drawn before. (MA did not light up, and MA and AU had no tips.)
    fn old_box(b: &LoopBox, ui: &mut Ui, r: Rect) -> u32 {
        let mut used = 0;
        let p = ui.painter().clone();
        let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(r.min + vec2(x, y), vec2(w, h));
        let (top, left, right) = (at(0.0, 0.0, 68.0, 32.0), at(0.0, 33.5, 33.0, 33.5), at(35.0, 33.5, 33.0, 33.5));
        let mut button = |r: Rect, id: u32, looping: bool, tip: &str, draw: &dyn Fn(Pos2)| {
            let resp = crate::c_react::at(ui, r, ui.id().with(id), Sense::click());
            p.rect_filled(r, 0.0, if looping { LOOP } else { hl(&resp, BTN.c(), lighten(BTN.c())) });
            draw(r.center());
            if resp.tip(tip).clicked() {
                used = id;
            }
        };
        let text = |s: &'static str| {
            let p = p.clone();
            move |c: Pos2| { p.write(c, Align2::CENTER_CENTER, s, caps(9.0), WHITE.c()); }
        };
        if b.manual {
            button(top, LOOP_RELOOP, b.looping, "Reloop/Exit", &text(if b.looping { "EXIT" } else { "RELOOP" }));
            button(left, LOOP_IN, false, "Loop In", &text("IN"));
            button(right, LOOP_OUT, false, "Loop Out", &text("OUT"));
        } else {
            button(top, LOOP_SIZE, b.looping, "Auto Beat Loop", &|c| { p.write(c, Align2::CENTER_CENTER, &b.beats, bold(12.0), WHITE.c()); });
            button(left, LOOP_HALVE, false, "Loop Halve", &|c| crate::icons_player::chevron_left(&p, c, 1.35, WHITE.c()));
            button(right, LOOP_DOUBLE, false, "Loop Double", &|c| crate::icons_player::chevron_right(&p, c, 1.35, WHITE.c()));
        }
        if flat(ui, at(0.0, 69.0, 33.0, 18.0), LOOP_AUTO, "AU", !b.manual, "Loops of a set size") {
            used = LOOP_AUTO;
        }
        let ma = at(35.0, 69.0, 33.0, 18.0);
        let resp = crate::c_react::at(ui, ma, ui.id().with(LOOP_MANUAL), Sense::click());
        p.rect_filled(ma, 2.0, if b.manual { BLUE.c() } else { hl(&resp, gy(0x141414), lighten(gy(0x141414))) });
        if !b.manual {
            p.rect_stroke(ma, 2.0, Stroke::new(1.0_f32, gy(0x505050)), egui::StrokeKind::Inside);
        }
        p.write(ma.center(), Align2::CENTER_CENTER, "MA", caps(8.5), WHITE.c());
        if resp.tip("Loops with IN and OUT").clicked() {
            used = LOOP_MANUAL;
        }
        used
    }

    /// Where things were in the old program: the numbers of rekordbox's `VirtualDeckPanel`, those in the platter from the
    /// corner of its square.
    struct Geo {
        plat: Rect,
        d: f32,
        cue: crate::gui::Vec2,
        play: crate::gui::Vec2,
        btn: f32,
        col_x: f32,
        ys: [f32; 3],
        int_y: f32,
        bpm: Rect,
        tempo: Rect,
        pct_w: f32,
        range_w: f32,
        minus: Rect,
        plus: Rect,
        bpm_f: f32,
        small_f: f32,
    }

    fn geo(size: Size) -> Geo {
        let r = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(x, y), vec2(w, h));
        match size {
            Size::Columns => Geo { plat: r(40.0, 26.0, 150.0, 150.0), d: 140.0, cue: vec2(20.0, 107.0), play: vec2(20.0, 153.0), btn: 36.0, col_x: 190.0, ys: [31.0, 59.0, 153.0], int_y: 31.0, bpm: r(40.0, 53.0, 70.0, 26.0), tempo: r(20.0, 81.0, 42.0, 15.0), pct_w: 16.0, range_w: 40.0, minus: r(55.0, 102.0, 15.0, 15.0), plus: r(80.0, 102.0, 15.0, 15.0), bpm_f: 26.0, small_f: 14.0 },
            Size::Low => Geo { plat: r(45.0, 2.0, 108.0, 108.0), d: 98.0, cue: vec2(20.0, 48.0), play: vec2(20.0, 84.0), btn: 30.0, col_x: 158.0, ys: [7.0, 35.0, 87.0], int_y: 7.0, bpm: r(28.0, 36.0, 54.0, 23.0), tempo: r(18.0, 57.0, 26.0, 11.0), pct_w: 8.0, range_w: 32.0, minus: r(37.0, 70.0, 13.0, 13.0), plus: r(58.0, 70.0, 13.0, 13.0), bpm_f: 20.0, small_f: 10.0 },
            Size::Rows => Geo { plat: r(45.0, 5.0, 120.0, 120.0), d: 110.0, cue: vec2(20.0, 56.0), play: vec2(20.0, 102.0), btn: 36.0, col_x: 170.0, ys: [10.0, 38.0, 102.0], int_y: 10.0, bpm: r(33.0, 41.0, 54.0, 23.0), tempo: r(23.0, 64.0, 26.0, 11.0), pct_w: 8.0, range_w: 32.0, minus: r(43.0, 80.0, 13.0, 13.0), plus: r(64.0, 80.0, 13.0, 13.0), bpm_f: 20.0, small_f: 10.0 },
        }
    }

    /// The platter as it was drawn before.
    fn old_platter(t: &Platter, ui: &mut Ui, o: Pos2, size: Size) -> Use {
        let mut done = Use::default();
        let p = ui.painter().clone();
        let pg = geo(size);
        let d = pg.d;
        let int_r = Rect::from_min_size(o + vec2(0.0, pg.int_y), vec2(40.0, 20.0));
        let int = ui.interact(int_r, ui.id().with("playmode"), Sense::hover());
        p.rect_filled(int_r, 2.0, BTN);
        p.write(pos2(int_r.min.x + 6.0, int_r.center().y), Align2::LEFT_CENTER, "INT", caps(8.5), WHITE.c());
        crate::c_marks::arrow_down(&p, pos2(int_r.max.x - 9.0, int_r.center().y + 0.5), 1.0, WHITE.c());
        let mut tips = vec![(int, "INTERNAL: the deck plays from the software. (DVS modes are not built in recordbox.)")];
        let around = |c: crate::gui::Vec2| Rect::from_center_size(o + c, vec2(pg.btn + 2.0, pg.btn + 2.0));
        let cr = crate::c_react::at(ui, around(pg.cue), ui.id().with("cuebtn"), Sense::click_and_drag());
        crate::ui_feel::round_face(&p, o + pg.cue, pg.btn, t.cue_lit, t.loaded, &cr, true);
        done.cue_pressed = press_fired(ui, &cr);
        done.cue_held = cr.is_pointer_button_down_on();
        tips.push((cr, "Set a Cue point if you click during pause.\nMove to the Cue point if you click during playback."));
        let pr = crate::c_react::at(ui, around(pg.play), ui.id().with("playbtn"), Sense::click());
        crate::ui_feel::round_face(&p, o + pg.play, pg.btn, t.playing, true, &pr, false);
        let mut click = |on: bool, id: u32| {
            if on {
                done.clicked = id;
            }
        };
        click(pr.clicked(), PLAY);
        tips.push((pr, "Play/Pause"));

        let pq = o + pg.plat.min.to_vec2();
        let c = pq + pg.plat.size() / 2.0;
        p.circle_filled(c, d / 2.0, if t.loaded { WHITE.c() } else { gy(0x2A2A2A) });
        p.circle_filled(c, 0.93636 * d / 2.0, PANEL);
        let deg = t.angle;
        let wedge = |a0: f32, a1: f32, r0: f32, r1: f32, col: Color32| {
            let n = ((a1 - a0) / 1.0).round().max(1.0) as u32;
            let mut mesh = crate::gui::Mesh::default();
            for i in 0..=n {
                let b = (a0 + (a1 - a0) * i as f32 / n as f32).to_radians();
                mesh.colored_vertex(c + vec2(b.cos(), b.sin()) * r0, col);
                mesh.colored_vertex(c + vec2(b.cos(), b.sin()) * r1, col);
                if i > 0 {
                    let k = 2 * i;
                    mesh.add_triangle(k - 2, k - 1, k);
                    mesh.add_triangle(k - 1, k + 1, k);
                }
            }
            p.add(crate::gui::old::Shape::mesh(mesh));
        };
        if t.loaded {
            let (r0, r1) = (0.93 * d / 2.0, d / 2.0 + 1.0);
            wedge(t.cue_angle - 4.0, t.cue_angle + 4.0, r0, r1, hex(0xEB870F));
            wedge(deg - 7.5, deg + 7.5, r0, r1, PANEL.c());
        }
        p.circle_filled(c, 0.8 * d / 2.0, if t.loaded { BLUE.c() } else { hex(0x143C6E) });
        p.circle_filled(c, 0.76364 * d / 2.0, if t.loaded { BG.c() } else { gy(0x0F0F0F) });
        if t.loaded {
            let a = deg.to_radians();
            let m = c + vec2(a.cos(), a.sin()) * (0.855 * d / 2.0);
            let (u, v) = (vec2(a.cos(), a.sin()) * 0.027 * d, vec2(-a.sin(), a.cos()) * 0.027 * d);
            p.add(crate::gui::old::Shape::convex_polygon(vec![m - u - v, m + u - v, m + u + v, m - u + v], hex(0xE61E1E), Stroke::NONE));
        }
        if t.next > 0.0 {
            // (Up to 60 pieces, and from the exact place instead of the one that is drawn.)
            let steps = (t.next / 6.0).ceil().clamp(1.0, 47.0) as usize;
            let pts: Vec<Pos2> = (0..=steps).map(|i| deg.to_radians() + (t.next.to_radians() * i as f32 / steps as f32)).map(|a| c + vec2(a.cos(), a.sin()) * (d / 2.0 - 1.5)).collect();
            p.add(crate::gui::old::Shape::line(pts, Stroke::new(2.0_f32, t.next_color)));
        }
        if t.ready {
            crate::c_react::at(ui, Rect::from_center_size(c, vec2(d, d)), ui.id().with("platterjog"), Sense::drag());
        }
        let plat = ui.interact(Rect::from_center_size(c, vec2(0.76 * d, 0.76 * d)), ui.id().with("platter"), Sense::hover());
        let bpm = t.bpm;
        let tcol = if t.loaded { gy(0xE0E0E0) } else { gy(0x3C3C3C) };
        let whole = format!("{}", bpm.floor() as i64);
        let frac = format!(".{:02}", ((bpm - bpm.floor()) * 100.0).round().min(99.0) as i64);
        let g = p.measure(if t.loaded { whole } else { "00".into() }, arial_b(pg.bpm_f * 0.94), tcol);
        let g2 = p.measure(if t.loaded { frac } else { ".00".into() }, arial_b(pg.bpm_f * if t.loaded { 0.68 } else { 0.94 }), tcol);
        let tw = g.size().x + g2.size().x;
        let bb = pg.bpm.translate(pq.to_vec2());
        let bx = bb.center().x - tw / 2.0;
        let (h1, h2) = (g.size().y, g2.size().y);
        let by = bb.center().y - h1 / 2.0;
        p.put(pos2(bx, by), &g);
        p.put(pos2(bx + g.size().x, by + (h1 - h2) * 0.82), &g2);
        if t.loaded && !t.follows {
            crate::c_react::at(ui, bb, ui.id().with("bpmdrag"), Sense::drag());
        }
        let pct = t.percent;
        let tdim = if t.dim { 0.3 } else { 1.0 };
        let shown = ((pct.abs() + 0.005) * 10.0).floor() / 10.0;
        let sign = if pct < -0.05 { "-" } else if pct > 0.05 { "+" } else { "" };
        let tr = pg.tempo.translate(pq.to_vec2());
        let small = arial_b(pg.small_f + if pg.small_f > 12.0 { 1.5 } else { 0.5 });
        p.write(pos2(tr.max.x + pg.pct_w, tr.center().y), Align2::RIGHT_CENTER, format!("{sign}{shown:.1}%"), small.clone(), if t.loaded { gy(0x969696).gamma_multiply(tdim) } else { gy(0x3C3C3C) });
        let range = t.range;
        let rl = if !t.loaded { "± 0".to_string() } else if range >= 100.0 { "WIDE".to_string() } else { format!("±{range:.0}") };
        let rr = Rect::from_min_size(pos2(tr.max.x + pg.pct_w + 4.0, tr.min.y - 1.0), vec2(pg.range_w, tr.height() + 2.0));
        let rresp = crate::c_react::at(ui, rr, ui.id().with("temporange"), Sense::click());
        p.write(pos2(rr.min.x + 1.0, tr.center().y), Align2::LEFT_CENTER, rl, small, if t.loaded { hex(0xE6461E).gamma_multiply(tdim) } else { gy(0x3C3C3C) });
        click(rresp.clicked(), RANGE);
        tips.push((rresp, "Tempo Range"));
        let inside = t.loaded && (plat.hovered() || crate::c_panel::mouse_near(ui, Rect::from_center_size(c, vec2(0.8 * d, 0.8 * d))));
        let shown = crate::ui_feel::state_amt(ui.id().with("tsigns"), inside);
        // (A tip can cover the platter, so they come after this, as they do now.)
        for (r, text) in tips {
            let _ = r.tip(text);
        }
        let (minus, plus) = (pg.minus.translate(pq.to_vec2()), pg.plus.translate(pq.to_vec2()));
        if shown > 0.0 {
            crate::icons_player::tempo_sign(&p, minus.center(), false, WHITE.gamma_multiply(tdim * shown));
            crate::icons_player::tempo_sign(&p, plus.center(), true, WHITE.gamma_multiply(tdim * shown));
        }
        if inside {
            let reset = Rect::from_min_max(pos2(minus.max.x, minus.min.y), pos2(plus.min.x, plus.max.y));
            let mr = crate::c_react::at(ui, minus, ui.id().with("tminus"), Sense::click());
            click(mr.tip("Tempo -").clicked(), SLOWER);
            let pr = crate::c_react::at(ui, plus, ui.id().with("tplus"), Sense::click());
            click(pr.tip("Tempo +").clicked(), FASTER);
            let rs = crate::c_react::at(ui, reset, ui.id().with("treset"), Sense::click());
            let ra = crate::ui_feel::hover(&rs);
            if ra > 0.0 {
                p.write(pos2(reset.center().x, reset.max.y + 6.0), Align2::CENTER_CENTER, "RESET", caps(7.0), crate::motion::fade(WHITE.c(), ra));
            }
            click(rs.tip("Tempo Reset").clicked(), RESET);
        }
        for (i, (id, label, on, tip)) in [(SLIP, "SLIP", t.slip, "Slip"), (QUANTIZE, "Q", t.quantize, "Quantize"), (MASTER_TEMPO, "MT", t.master_tempo, "Master Tempo")].into_iter().enumerate() {
            click(flat(ui, Rect::from_min_size(o + vec2(pg.col_x, pg.ys[i]), vec2(30.0, 18.0)), id, label, on, tip), id);
        }
        done
    }

    #[test]
    fn box_as_before() {
        let mut used = [0; 9];
        for seed in 0..120 {
            let aims = [(34.0, 16.0), (16.0, 50.0), (51.0, 50.0), (16.0, 78.0), (51.0, 78.0)].map(|(x, y)| vec2(x, y));
            let some = |rng: &mut StdRng| LoopBox { manual: rng.gen(), looping: rng.gen_bool(0.4), beats: ["1/64", "1/2", "4", "512"][rng.gen_range(0..4)].into() };
            for n in compare(seed, vec2(68.0, 87.0), &aims, some, |s, ui, r| old_box(s, ui, r), |s, ui, r| s.show(ui, r)) {
                used[n as usize] += 1;
            }
        }
        println!("{used:?}");
        assert!(used.iter().all(|n| *n > 10));
    }

    fn platter_as_before(size: Size) {
        let (mut used, mut cues, mut held) = ([0; 13], 0, 0);
        for seed in 0..100 {
            let g = geo(size);
            let inside = |r: Rect| g.plat.min.to_vec2() + r.center().to_vec2();
            let col = |i: usize| vec2(g.col_x + 15.0, g.ys[i] + 9.0);
            let found = platter_places_of(size);
            let aims = [g.cue, g.play, inside(g.bpm), found, inside(g.minus), inside(g.plus), inside(g.minus.union(g.plus)), col(0), col(1), col(2), vec2(20.0, g.int_y + 10.0), g.plat.center().to_vec2() + vec2(g.d * 0.45, 0.0)];
            let some = |rng: &mut StdRng| {
                let loaded = rng.gen_bool(0.8);
                Platter {
                    loaded,
                    ready: loaded && rng.gen(),
                    playing: rng.gen(),
                    cue_lit: rng.gen(),
                    angle: rng.gen_range(-45.0..316.0),
                    cue_angle: rng.gen_range(-45.0..316.0),
                    next: if loaded && rng.gen_bool(0.4) { rng.gen_range(0.1..359.0) } else { 0.0 },
                    next_color: hex(0x28E214),
                    bpm: rng.gen_range(4000..30000) as f64 / 100.0,
                    percent: if rng.gen_bool(0.3) { 0.0 } else { rng.gen_range(-100.0..100.0) },
                    range: [6.0, 10.0, 16.0, 100.0][rng.gen_range(0..4)],
                    follows: rng.gen_bool(0.3),
                    dim: rng.gen_bool(0.2),
                    slip: rng.gen(),
                    quantize: rng.gen(),
                    master_tempo: rng.gen(),
                }
            };
            for u in compare(seed, size.area(), &aims, some, |s, ui, r| old_platter(s, ui, r.min, size), |s, ui, r| s.show(ui, r.min, size).0) {
                used[u.clicked as usize] += 1;
                cues += u.cue_pressed as usize;
                held += u.cue_held as usize;
            }
        }
        println!("{size:?}: {used:?}, CUE {cues}, held {held}");
        assert!([PLAY, RANGE, SLOWER, FASTER, RESET, SLIP, QUANTIZE, MASTER_TEMPO].iter().all(|n| used[*n as usize] > 2) && cues > 20 && held > 20);
    }

    fn platter_places_of(size: Size) -> crate::gui::Vec2 {
        let f = unsafe { platter_find(size) };
        vec2(f.range.x, f.range.y)
    }

    #[test]
    fn rows_as_before() {
        platter_as_before(Size::Rows);
    }

    #[test]
    fn low_as_before() {
        platter_as_before(Size::Low);
    }

    #[test]
    fn columns_as_before() {
        platter_as_before(Size::Columns);
    }
}
