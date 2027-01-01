//! CUE, PLAY and, in the Dual Player, jumps, A-GAIN and the switches of the bands of each of two decks in EXPORT, from the C
//! library (c/ui/deck_side.h). Here is only what it tells, what its buttons do, the knob and the list of the jumps.

use crate::input::Seen as _;
use crate::app::App;
use crate::c_controls::Area;
use crate::c_panel::{show_in, Controls, Pictures, RawPanel};
use crate::player_ext::{gain_angle, jump_label, GAIN_RANGE_DB};
use crate::gui::{Rect};
use crate::response::Response;
use crate::ui::Ui;

const BANDS: usize = 3;

// The controls.
const PLAY: u32 = 2;
const BACK: u32 = 3;
const FORWARD: u32 = 4;
const LENGTH: u32 = 5;
const GAIN: u32 = 6;
const HIGH: u32 = 7;
const LOW: u32 = HIGH + BANDS as u32 - 1;

#[repr(C)]
struct RawSide {
    lower: bool,
    dual: bool,
    loaded: bool,
    playing: bool,
    cue_lit: bool,
    jump: *const u8,
    jump_length: usize,
    gain: f64,
    gain_angle: f32,
    off: [bool; BANDS],
    tips: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Use {
    clicked: u32,
    cue_pressed: bool,
    cue_held: bool,
}

extern "C" {
    fn deck_side_show(p: *mut RawPanel, r: Area, d: *const RawSide) -> Use;
}

#[derive(Clone, Debug)]
struct Side {
    /// The second deck.
    lower: bool,
    dual: bool,
    loaded: bool,
    playing: bool,
    cue_lit: bool,
    /// How far the jumps are, such as "4Beats".
    jump: String,
    /// In dB.
    gain: f32,
    /// The highs, the mids and the lows.
    off: [bool; BANDS],
    tips: bool,
}

impl Side {
    fn show(&self, ui: &Ui, r: Rect) -> (Use, Controls) {
        let raw = RawSide {
            lower: self.lower,
            dual: self.dual,
            loaded: self.loaded,
            playing: self.playing,
            cue_lit: self.cue_lit,
            jump: self.jump.as_ptr(),
            jump_length: self.jump.len(),
            gain: self.gain.into(),
            gain_angle: gain_angle(self.gain),
            off: self.off,
            tips: self.tips,
        };
        // SAFETY: `raw` and its text live until it returns.
        show_in(ui, ui.id().with("deck_side"), r, &Pictures::default(), |p, r| unsafe { deck_side_show(p, r, &raw) })
    }
}

/// `r` is that of both decks, and `n` which of them this is. `keys`: it is the one for the keyboard. Returns how many beats
/// it jumped.
pub fn show(app: &mut App, ui: &mut Ui, r: Rect, n: u8, dual: bool, keys: bool) -> Option<f64> {
    let (loaded, playing) = (app.deck.track.is_some(), app.playing());
    let state = Side {
        lower: n == 1,
        dual,
        loaded,
        playing,
        cue_lit: loaded && (!playing || app.deck.cue_preview),
        jump: jump_label(app.prefs.beat_jump, app.prefs.beat_jump_bars),
        gain: app.gain_db(),
        off: std::array::from_fn(|n| app.deck.x.eq_kill[BANDS - 1 - n]),
        tips: app.prefs.tooltips,
    };
    let (done, controls) = state.show(ui, r);
    if done.cue_pressed && !app.deck.cue_preview {
        app.cue_down();
    }
    let key_held = keys && app.prefs.key_for("cue").is_some_and(|k| ui.seen(|i| i.key_down(k)));
    if !done.cue_held && app.deck.cue_preview && !key_held && !app.deck.x.wave_cue_held {
        app.cue_up();
    }
    let mut jumped = None;
    match done.clicked {
        PLAY => app.play_pause_synced(),
        BACK => jumped = Some(-app.prefs.beat_jump),
        FORWARD => jumped = Some(app.prefs.beat_jump),
        band @ HIGH..=LOW => app.toggle_eq_kill((LOW - band) as usize),
        _ => {}
    }
    if let Some(beats) = jumped {
        app.beat_jump(beats);
    }
    if let Some(length) = controls.get(LENGTH) {
        crate::ui_browser::dropdown(ui, length, "bjpop", |ui| crate::ui_player2::jump_size_menu(app, ui));
    }
    if let (true, Some(knob)) = (loaded, controls.get(GAIN)) {
        turn_gain(app, knob, state.gain);
    }
    jumped
}

fn turn_gain(app: &mut App, knob: &Response, gain: f32) {
    let y = knob.interact_pointer_pos().map(|at| at.y);
    if knob.drag_started() {
        app.deck.x.gain_drag = y.map(|y| (y, gain));
    }
    if let (true, Some((from, before)), Some(y)) = (knob.dragged(), app.deck.x.gain_drag, y) {
        // 100 points of travel are all of its range.
        app.set_gain_db(before + (from - y) * (2.0 * GAIN_RANGE_DB / 100.0), false);
    }
    if knob.drag_stopped() {
        app.deck.x.gain_drag = None;
        let gain = app.gain_db();
        app.set_gain_db(gain, true);
    }
    if knob.double_clicked() {
        app.set_gain_db(0.0, true);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::c_button::tests::{missing, shapes_in};
    use crate::c_text::Texts;
    use crate::theme::*;
    use crate::ui_player::{icon_button, lighten, press_fired};
    use egui::{self, pos2, vec2, Align2, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Sense, Stroke, Vec2, ViewportId, ViewportInfo};
    use crate::context::Context;
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    /// As it was drawn before.
    fn old(d: &Side, ui: &mut Ui, full: Rect) -> Use {
        let mut done = Use::default();
        let p = ui.painter().clone();
        let (l, t) = (full.min.x, full.min.y);
        let mut cue_play = |ui: &mut Ui, cue_c: Pos2, play_c: Pos2, rad: f32| {
            let size = vec2(rad * 2.0 + 5.0, rad * 2.0 + 5.0);
            let cr = crate::c_react::at(ui, Rect::from_center_size(cue_c, size), ui.id().with("cuebtn"), Sense::click_and_drag());
            let dia = rad * 2.0 + 3.0;
            crate::ui_feel::round_face(&p, cue_c, dia, d.cue_lit, d.loaded, &cr, true);
            done.cue_pressed = press_fired(ui, &cr);
            done.cue_held = cr.is_pointer_button_down_on();
            let pr = crate::c_react::at(ui, Rect::from_center_size(play_c, size), ui.id().with("playbtn"), Sense::click());
            crate::ui_feel::round_face(&p, play_c, dia, d.playing, true, &pr, false);
            if pr.clicked() {
                done.clicked = PLAY;
            }
        };
        if !d.dual {
            let (cue_y, play_y) = if !d.lower { (57.0, 107.0) } else { (273.0, 323.0) };
            cue_play(ui, pos2(l + 38.0, t + cue_y), pos2(l + 38.0, t + play_y), 18.5);
            return done;
        }
        let (cue_y, play_y, jump_y) = if !d.lower { (48.0, 86.0, 112.0) } else { (290.0, 328.0, 211.0) };
        cue_play(ui, pos2(l + 35.0, t + cue_y), pos2(l + 35.0, t + play_y), 14.5);
        let tile = |x: f32| Rect::from_min_size(pos2(l + x, t + jump_y), vec2(25.0, 22.0));
        if icon_button(ui, tile(8.0), "bjl", Some(BTN.c()), |p, r, c| crate::icons_player::chevron_left(p, r.center(), 1.35, c)).clicked() {
            done.clicked = BACK;
        }
        if icon_button(ui, tile(37.0), "bjr", Some(BTN.c()), |p, r, c| crate::icons_player::chevron_right(p, r.center(), 1.35, c)).clicked() {
            done.clicked = FORWARD;
        }
        let bj_rect = Rect::from_min_size(pos2(l + 8.0, t + jump_y + 26.0), vec2(54.0, 27.0));
        let r = crate::c_react::at(ui, bj_rect, ui.id().with("bjsize"), Sense::click());
        p.rect_filled(bj_rect, 0.0, crate::ui_feel::hl(&r, BTN.c(), lighten(BTN.c())));
        p.write(pos2(bj_rect.center().x, bj_rect.min.y + 8.7), Align2::CENTER_CENTER, &d.jump, bold(9.0), WHITE.c());
        crate::c_marks::arrow_down(&p, pos2(bj_rect.center().x + 0.75, bj_rect.min.y + 20.5), 1.0, WHITE.c());
        if r.clicked() {
            done.clicked = LENGTH;
        }
        let cx = l + 97.0;
        let (db_y, knob_y, name_y, eq_y) = if !d.lower { (29.8, 47.5, 64.0, 79.0) } else { (309.8, 328.0, 344.0, 241.0) };
        let db = d.gain;
        let dim = if d.loaded { gy(0x686868) } else { gy(0x454545) };
        p.write(pos2(cx, t + db_y), Align2::CENTER_CENTER, format!("{db:.1}dB"), bold(9.0), dim);
        p.write(pos2(cx, t + name_y), Align2::CENTER_CENTER, "A-GAIN", bold(9.0), dim);
        let kc = pos2(cx, t + knob_y);
        crate::c_react::at(ui, Rect::from_center_size(kc, vec2(26.0, 26.0)), ui.id().with("again"), Sense::click_and_drag());
        crate::icons_player::gain_knob(&p, kc, gain_angle(db), d.loaded);
        for (i, name) in ["HIGH", "MID", "LOW"].iter().enumerate() {
            let r = Rect::from_min_size(pos2(l + 79.0, t + eq_y + i as f32 * 20.0), vec2(36.0, 16.0));
            let resp = crate::c_react::at(ui, r, ui.id().with(("eqkill", i)), Sense::click());
            p.rect_filled(r, 2.0, crate::ui_feel::hl(&resp, BTN.c(), lighten(BTN.c())));
            if d.off[i] {
                p.rect_stroke(r, 2.0, Stroke::new(1.0_f32, BLUE), egui::StrokeKind::Inside);
            }
            p.write(r.center(), Align2::CENTER_CENTER, *name, caps(8.8), WHITE.c());
            if resp.clicked() {
                done.clicked = HIGH + i as u32;
            }
        }
        done
    }

    fn some(rng: &mut StdRng, dual: bool, lower: bool) -> Side {
        Side {
            lower,
            dual,
            loaded: rng.gen_bool(0.7),
            playing: rng.gen(),
            cue_lit: rng.gen(),
            jump: ["1/4Beat", "4Beats", "16Bars"][rng.gen_range(0..3)].into(),
            gain: if rng.gen_bool(0.2) { 0.0 } else { rng.gen_range(-14.0..14.0) },
            off: rng.gen(),
            tips: false,
        }
    }

    /// Gives both functions the same mouse and keys, near `aims`, and compares triangles, letters and what they return.
    /// (For c_decks.rs and c_simple.rs too.)
    pub fn compare<S: std::fmt::Debug, R: PartialEq + std::fmt::Debug + Clone>(seed: u64, size: Vec2, aims: &[Vec2], some: impl Fn(&mut StdRng) -> S, old: impl Fn(&S, &mut Ui, Rect) -> R, new: impl Fn(&S, &mut Ui, Rect) -> R) -> Vec<R> {
        compare_in(seed, size, aims, false, some, old, new)
    }

    /// The same; `cut`: some parts are cut off at an edge, and only what shows counts.
    pub fn compare_in<S: std::fmt::Debug, R: PartialEq + std::fmt::Debug + Clone>(seed: u64, size: Vec2, aims: &[Vec2], cut: bool, some: impl Fn(&mut StdRng) -> S, old: impl Fn(&S, &mut Ui, Rect) -> R, new: impl Fn(&S, &mut Ui, Rect) -> R) -> Vec<R> {
        let rng = &mut StdRng::seed_from_u64(seed);
        let mut now = some(rng);
        let mut all = Vec::new();
        let scale = [1.0, 1.25, 1.5, 2.0][rng.gen_range(0..4)];
        let r = Rect::from_min_size(pos2(rng.gen_range(0.0..20.0), rng.gen_range(0.0..30.0)), size);
        let both = [Context::default(), Context::default()];
        both.iter().for_each(|c| {
            crate::theme::apply(c);
            c.tessellation_options_mut(|o| o.prerasterized_discs = false);
        });
        for step in 0..12 {
            if step % 3 == 2 {
                now = some(rng);
            }
            let at = r.min + aims[rng.gen_range(0..aims.len())] + vec2(rng.gen_range(-15.0..15.0), rng.gen_range(-12.0..12.0));
            let to = at + vec2(rng.gen_range(-30.0..30.0), rng.gen_range(-30.0..30.0));
            let click = |at, pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            let key = |key, pressed| vec![Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE }];
            let events = match step % 4 {
                0 => vec![vec![Event::PointerMoved(at)], vec![click(at, true), click(at, false)], vec![click(at, true)], vec![click(at, false)], vec![]],
                1 => vec![vec![Event::PointerMoved(at)], vec![click(at, true)], vec![Event::PointerMoved(to)], vec![], vec![click(to, false)], vec![]],
                2 => (0..rng.gen_range(1..12)).flat_map(|_| [key(Key::Tab, true), key(Key::Tab, false)]).chain([key(Key::Enter, true), key(Key::Enter, false)]).collect(),
                _ => vec![vec![Event::PointerMoved(at)], vec![click(at, true)], vec![], vec![click(at, false)], vec![]],
            };
            for (n, events) in events.into_iter().enumerate() {
                let [a, b] = [0, 1].map(|i| {
                    let input = RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size + vec2(30.0, 45.0))),
                        viewports: std::iter::once((ViewportId::ROOT, ViewportInfo { native_pixels_per_point: Some(scale), ..Default::default() })).collect(),
                        time: Some(step as f64 * 2.0 + n as f64 * 0.05),
                        events: events.clone(),
                        ..Default::default()
                    };
                    let mut done = None;
                    let out = both[i].run(input, |ctx| {
                        crate::ui::bare_panel(ctx, |ui| done = Some(if i == 0 { old(&now, ui, r) } else { new(&now, ui, r) }));
                    });
                    let (flat, letters) = shapes_in(&both[i], out.shapes, scale, cut);
                    (done, flat, letters)
                });
                let what = format!("seed {seed}, step {step}.{n}, scale {scale}, {r:?}, {at:?}, {now:?}");
                assert_eq!(a.0, b.0, "{what}");
                let mut left = missing(&a.1, &b.1);
                if cut {
                    // (Whether a very thin one counts as cut off depends on rounding, so their number does not.)
                    left.extend(missing(&b.1, &a.1));
                }
                assert!(!a.1.is_empty() && (cut || a.1.len() == b.1.len()) && left.is_empty(), "{} {} {left:?} {what}", a.1.len(), b.1.len());
                assert_eq!(a.2, b.2, "{what}");
                all.extend(a.0);
            }
        }
        all
    }

    #[test]
    fn same_as_before() {
        let mut all = Vec::new();
        for seed in 0..160 {
            let (dual, lower) = (seed % 4 != 0, seed % 3 == 0);
            let aims: Vec<Vec2> = match (dual, lower) {
                (false, false) => vec![vec2(38.0, 57.0), vec2(38.0, 107.0)],
                (false, true) => vec![vec2(38.0, 273.0), vec2(38.0, 323.0)],
                (true, false) => [(35, 48), (35, 86), (20, 123), (50, 123), (35, 152), (97, 47), (97, 87), (97, 107), (97, 127)].map(|a| vec2(a.0 as f32, a.1 as f32)).into(),
                (true, true) => [(35, 290), (35, 328), (20, 222), (50, 222), (35, 251), (97, 328), (97, 249), (97, 269), (97, 289)].map(|a| vec2(a.0 as f32, a.1 as f32)).into(),
            };
            all.extend(compare(seed, vec2(300.0, 375.0), &aims, |rng| some(rng, dual, lower), old, |s, ui, r| s.show(ui, r).0));
        }
        let count = |f: &dyn Fn(&Use) -> bool| all.iter().filter(|u| f(u)).count();
        println!("{} pictures, CUE {}, held {}", all.len(), count(&|u| u.cue_pressed), count(&|u| u.cue_held));
        assert!([PLAY, BACK, FORWARD, LENGTH].into_iter().chain(HIGH..=LOW).all(|n| count(&|u| u.clicked == n) > 5) && count(&|u| u.cue_held) > 50);
    }
}
