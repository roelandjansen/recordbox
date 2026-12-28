//! The strip below the player's waveform in EXPORT, from the C library (c/ui/strip.h). Here is only what it tells, what
//! its buttons do, and its lists and menus. (For GRID and STEMS see c_strip_grid.rs and c_strip_stems.rs.)

use crate::app::App;
use crate::c_controls::Area;
use crate::c_button::Buttons;
use crate::c_menu::RightMenu;
use crate::c_panel::{show_in, Controls, Pictures, RawPanel};
use crate::model::{Cue, CueKind};
use crate::ui_browser::dropdown;
use eframe::egui::{Color32, Id, Rect, Ui};

pub const CUE_LOOP: u8 = 0;
pub const GRID: u8 = 1;
pub const STEMS: u8 = 2;

const PADS: usize = 8;

// The controls.
const TAB_CUE_LOOP: u32 = 1;
const TAB_GRID: u32 = 2;
const MEMORY: u32 = 3;
const PREVIOUS: u32 = 4;
const NEXT: u32 = 5;
const DELETE: u32 = 6;
const AUTO: u32 = 7;
const MANUAL: u32 = 8;
const SHORTER: u32 = 9;
const LOOP_FIELD: u32 = 10;
const SIZES: u32 = 11;
const LONGER: u32 = 12;
const IN: u32 = 13;
const OUT: u32 = 14;
const RELOOP: u32 = 15;
const OPEN_STEMS: u32 = 16;
pub const QUANTIZE: u32 = 17;
pub const MENU: u32 = 18;
const PAD: u32 = 32;
const CLEAR: u32 = PAD + PADS as u32;
const CLEAR_LAST: u32 = CLEAR + PADS as u32 - 1;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct RawPad {
    color: Color32,
    set: bool,
}

#[repr(C)]
struct RawStrip {
    tab: u32,
    pads: [RawPad; PADS],
    automatic: bool,
    looping: bool,
    loop_start: bool,
    can_reloop: bool,
    moves: u32,
    blink: bool,
    beats: *const u8,
    beats_length: usize,
    stems: bool,
    quantize: bool,
    tips: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Use {
    clicked: u32,
    pressed: u32,
}

extern "C" {
    fn strip_show(p: *mut RawPanel, r: Area, s: *const RawStrip) -> Use;
}

#[derive(Clone, Debug, Default)]
struct Strip {
    tab: u8,
    pads: [RawPad; PADS],
    automatic: bool,
    looping: bool,
    loop_start: bool,
    can_reloop: bool,
    /// The end of the loop that the arrow keys move: 1 the start, 2 the end.
    moves: u8,
    blink: bool,
    beats: f64,
    stems: bool,
    quantize: bool,
    tips: bool,
}

impl Strip {
    fn show(&self, ui: &Ui, r: Rect) -> (Use, Controls) {
        let beats = crate::player_ext::beats_text(self.beats);
        let raw = RawStrip {
            tab: self.tab as u32,
            pads: self.pads,
            automatic: self.automatic,
            looping: self.looping,
            loop_start: self.loop_start,
            can_reloop: self.can_reloop,
            moves: self.moves as u32,
            blink: self.blink,
            beats: beats.as_ptr(),
            beats_length: beats.len(),
            stems: self.stems,
            quantize: self.quantize,
            tips: self.tips,
        };
        // SAFETY: `raw` and its text live until it returns.
        show_in(ui, panel_id(ui), r, &Pictures::default(), |p, r| unsafe { strip_show(p, r, &raw) })
    }
}

/// The same for what the tabs show, as some buttons are in more than one of them.
pub fn panel_id(ui: &Ui) -> Id {
    ui.id().with("strip")
}

/// `r` begins where the waveform does, and is as wide.
pub fn show(app: &mut App, ui: &mut Ui, r: Rect) {
    let cue = |slot: usize| app.deck.cues.iter().find(|c| c.kind == CueKind::Hot && c.slot == slot as i32).cloned();
    let cues: [Option<Cue>; PADS] = std::array::from_fn(cue);
    let looping = app.loop_active().is_some();
    let state = Strip {
        tab: app.deck.ctrl_tab,
        pads: std::array::from_fn(|n| cues[n].as_ref().map_or_else(RawPad::default, |c| RawPad { color: crate::theme::hotcue_color(c.color), set: true })),
        automatic: app.prefs.loop_auto,
        looping,
        loop_start: app.deck.loop_in.is_some(),
        can_reloop: app.deck.last_loop.is_some(),
        moves: app.deck.x.loop_adjust,
        blink: (ui.input(|i| i.time) * 2.5) as i64 % 2 == 0,
        beats: app.prefs.loop_beats,
        stems: app.prefs.show_stems,
        quantize: app.prefs.quantize,
        tips: app.prefs.tooltips,
    };
    let (done, controls) = state.show(ui, r);
    if state.tab == CUE_LOOP && !state.automatic && state.moves != 0 {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
    }

    if done.pressed > 0 {
        let slot = done.pressed as usize - 1;
        if !ui.input(|i| i.modifiers.shift) {
            app.hot_cue_down(slot as i32);
        } else if let Some(c) = &cues[slot] {
            app.delete_cue(c.id);
        }
    }
    if controls.get(PAD).is_some() && app.deck.hot_preview.is_some() && ui.input(|i| i.pointer.primary_released()) {
        app.hot_cue_up();
    }
    match done.clicked {
        TAB_CUE_LOOP => app.deck.ctrl_tab = CUE_LOOP,
        TAB_GRID => app.deck.ctrl_tab = GRID,
        MEMORY => app.memory_set(),
        PREVIOUS => app.memory_jump(-1),
        NEXT => app.memory_jump(1),
        DELETE => app.memory_delete_current(),
        AUTO => app.prefs.loop_auto = true,
        MANUAL => app.prefs.loop_auto = false,
        SHORTER => app.resize_loop(0.5),
        LOOP_FIELD if looping => app.loop_exit(),
        LOOP_FIELD => app.auto_loop(state.beats),
        LONGER => app.resize_loop(2.0),
        IN => app.loop_in_pressed(),
        OUT => app.loop_out_pressed(),
        RELOOP => app.exit_reloop(),
        OPEN_STEMS => app.deck.ctrl_tab = STEMS,
        QUANTIZE => {
            app.prefs.quantize = !state.quantize;
            app.save_prefs();
        }
        CLEAR..=CLEAR_LAST => {
            if let Some(c) = &cues[(done.clicked - CLEAR) as usize] {
                app.delete_cue(c.id);
            }
        }
        _ => {}
    }

    for (pad, c) in (PAD..).zip(&cues) {
        if let (Some(pad), Some(c)) = (controls.get(pad), c) {
            pad.right_menu(|ui| crate::ui_player::hot_cue_menu(app, ui, c));
        }
    }
    if let Some(sizes) = controls.get(SIZES) {
        dropdown(ui, sizes, "lsizepop", |ui| crate::ui_player2::loop_size_menu(app, ui));
    }
    if let Some(button) = controls.get(MENU) {
        dropdown(ui, button, "strippop", |ui| menu(app, ui));
    }
}

fn menu(app: &mut App, ui: &mut Ui) {
    let clear = |app: &mut App, kind: CueKind| {
        let ids: Vec<i64> = app.deck.cues.iter().filter(|c| c.kind == kind).map(|c| c.id).collect();
        ids.into_iter().for_each(|id| app.delete_cue(id));
    };
    if ui.push("Clear all hot cues").clicked() {
        clear(app, CueKind::Hot);
    }
    if ui.push("Clear all memory cues").clicked() {
        clear(app, CueKind::Memory);
    }
    if ui.push("Memory cues from hot cues").clicked() {
        let hot: Vec<Cue> = app.deck.cues.iter().filter(|c| c.kind == CueKind::Hot).cloned().collect();
        for h in hot {
            if !app.deck.cues.iter().any(|c| c.kind == CueKind::Memory && (c.start - h.start).abs() < 0.001) {
                let mut c = Cue { id: 0, kind: CueKind::Memory, slot: -1, color: 0, ..h };
                app.snapshot_cues();
                if let Ok(id) = app.db.save_cue(&c) {
                    c.id = id;
                    app.deck.cues.push(c);
                }
            }
        }
        if let Some(t) = app.deck.track {
            app.refresh_cue_counts(t);
        }
    }
    crate::ui_player2::strip_menu_extra(app, ui);
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::c_button::tests::{missing, shapes};
    use crate::c_text::Texts;
    use crate::icons_player as icons;
    use crate::theme::*;
    use crate::ui_feel::{hl, hover_rect};
    use crate::ui_player::{button, icon_button, press_fired, seg_button, sx};
    use eframe::egui::{self, pos2, vec2, Align2, Context, Event, FontId, Key, Modifiers, PointerButton, Pos2, RawInput, Response, Sense, Stroke, ViewportId, ViewportInfo};
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};
    use std::cell::RefCell;

    // As it was drawn before.

    fn tab_button(ui: &mut Ui, rect: Rect, id: &str, label: &str, active: bool) -> Response {
        let r = ui.interact(rect, ui.id().with(id), Sense::click());
        ui.painter().rect_filled(rect, 0.0, if active { BG2 } else { BG });
        ui.painter().write(rect.center() + vec2(0.0, -0.25), Align2::CENTER_CENTER, label, caps(8.8), WHITE.c());
        r
    }

    /// MEMORY-style raised button with a bold caps label.
    pub fn bold_button(ui: &mut Ui, rect: Rect, id: &str, label: &str) -> Response {
        let r = ui.interact(rect, ui.id().with(id), Sense::click());
        ui.painter().rect_filled(rect, 2.0, crate::ui_feel::face(&r, BTN.c(), crate::ui_player::lighten(BTN.c()), BG2.c()));
        ui.painter().write(rect.center(), Align2::CENTER_CENTER, label, caps(8.8), WHITE.c());
        r
    }

    /// Also: the pad that was clicked with the right button.
    fn old(st: &Strip, ui: &mut Ui, s: Rect) -> (Use, u32) {
        let done = RefCell::new((Use::default(), 0));
        let click = |r: Response, id: u32| {
            if r.clicked() {
                done.borrow_mut().0.clicked = id;
            }
        };
        let p = ui.painter().clone();
        let mut open = st.tab;
        p.rect_filled(Rect::from_min_max(pos2(s.min.x + 83.0, s.min.y), s.max), 0.0, BG2);
        let tab1 = Rect::from_min_max(pos2(s.min.x + 3.0, s.min.y), pos2(s.min.x + 83.0, s.min.y + 24.0));
        let tab2 = Rect::from_min_max(pos2(s.min.x + 3.0, s.min.y + 24.0), pos2(s.min.x + 83.0, s.max.y));
        let r = tab_button(ui, tab1, "tab_cue", "CUE/LOOP", open == CUE_LOOP);
        let first = r.clicked();
        click(r, TAB_CUE_LOOP);
        let r = tab_button(ui, tab2, "tab_grid", "GRID", open == GRID);
        if first {
            open = CUE_LOOP;
        } else if r.clicked() {
            open = GRID;
        }
        click(r, TAB_GRID);
        let y = s.min.y + 24.0;
        let at = |x: f32, w: f32| Rect::from_center_size(pos2(sx(s, x), y), vec2(w, 20.0));
        if open != CUE_LOOP {
            return done.into_inner();
        }
        for slot in 0..8 {
            let r = Rect::from_center_size(pos2(sx(s, 421.0 + slot as f32 * 33.0), y), vec2(28.0, 28.0));
            let cue = st.pads[slot];
            let resp = ui.interact(r, ui.id().with(("pad", slot)), Sense::click_and_drag());
            p.rect_filled(r, 1.0, hl(&resp, gy(0x0F0F0F), gy(0x1A1A1A)));
            let tc = if cue.set {
                p.rect_filled(Rect::from_center_size(r.center() - vec2(0.5, 0.5), vec2(15.0, 15.0)), 0.0, cue.color);
                Color32::BLACK
            } else {
                OFF.c()
            };
            p.write(r.center() + vec2(-0.3, -1.1), Align2::CENTER_CENTER, ((b'A' + slot as u8) as char).to_string(), FontId::proportional(13.0), tc);
            if press_fired(ui, &resp) {
                done.borrow_mut().0.pressed = slot as u32 + 1;
            }
            if cue.set {
                if resp.secondary_clicked() {
                    done.borrow_mut().1 = slot as u32 + 1;
                }
                let xr = Rect::from_center_size(pos2(r.max.x - 4.5, r.min.y + 4.5), vec2(10.0, 10.0));
                let xresp = ui.interact(xr, ui.id().with(("padclr", slot)), Sense::click());
                let xa = hover_rect(ui, xresp.id, r.expand(2.0), true);
                if xa > 0.0 {
                    p.rect_filled(xr, 2.0, crate::motion::fade(hl(&xresp, gy(0x323232), gy(0x505050)), xa));
                    let (c, h, line) = (xr.center(), 2.5, Stroke::new(1.5_f32, crate::motion::fade(WHITE.c(), xa)));
                    p.line_segment([c + vec2(-h, -h), c + vec2(h, h)], line);
                    p.line_segment([c + vec2(-h, h), c + vec2(h, -h)], line);
                }
                click(xresp, CLEAR + slot as u32);
            }
        }
        let btn = BTN.c();
        click(bold_button(ui, at(726.0, 60.0), "mem", "MEMORY"), MEMORY);
        click(icon_button(ui, at(771.0, 20.0), "memprev", Some(btn), |p, r, c| icons::mem_tri(p, r.center() + vec2(-5.0, 0.0), -1.0, c)), PREVIOUS);
        click(icon_button(ui, at(796.0, 20.0), "memnext", Some(btn), |p, r, c| icons::mem_tri(p, r.center() + vec2(5.0, 0.0), 1.0, c)), NEXT);
        click(icon_button(ui, at(821.0, 20.0), "memdel", Some(btn), |p, r, c| icons::cross(p, r.center(), 10.0, 1.3, c)), DELETE);
        click(seg_button(ui, at(879.5, 37.0), "au", "AU", st.automatic), AUTO);
        click(seg_button(ui, at(918.5, 37.0), "ma", "MA", !st.automatic), MANUAL);
        let orange = LOOP;
        if st.automatic {
            click(icon_button(ui, at(952.0, 20.0), "lhalf", Some(btn), |p, r, c| icons::chevron_left(p, r.center(), 1.25, c)), SHORTER);
            let field = at(999.0, 70.0);
            let label = crate::player_ext::beats_text(st.beats);
            click(button(ui, field, "lbeat", &label, if st.looping { orange.gamma_multiply(0.7) } else { btn }, WHITE.c(), 11.0), LOOP_FIELD);
            let dr = Rect::from_min_max(pos2(field.max.x - 14.0, field.min.y), field.max);
            let dresp = ui.interact(dr, ui.id().with("lsize"), Sense::click());
            let fa = hover_rect(ui, dresp.id, field, true);
            if fa > 0.0 {
                crate::c_marks::arrow_down(&p, dr.center(), 0.9, crate::motion::fade(hl(&dresp, DIM.c(), WHITE.c()), fa));
            }
            click(dresp, SIZES);
            click(icon_button(ui, at(1046.0, 20.0), "ldouble", Some(btn), |p, r, c| icons::chevron_right(p, r.center(), 1.25, c)), LONGER);
        } else {
            let fill = |on: bool, moves: bool| match (moves, st.blink, on) {
                (true, true, _) => orange,
                (true, false, _) => orange.gamma_multiply(0.4),
                (_, _, true) => orange.gamma_multiply(0.7),
                _ => btn,
            };
            click(button(ui, at(960.5, 37.0), "lin", "IN", fill(st.looping || st.loop_start, st.moves == 1), WHITE.c(), 9.5), IN);
            click(button(ui, at(999.5, 37.0), "lout", "OUT", fill(st.looping, st.moves == 2), WHITE.c(), 9.5), OUT);
            click(button(ui, at(1055.0, 70.0), "lre", "RELOOP/EXIT", btn, if st.looping || st.can_reloop { WHITE.c() } else { OFF.c() }, 9.5), RELOOP);
        }
        if st.stems {
            click(seg_button(ui, at(1165.0, 46.0), "stems_btn", "STEMS", false), OPEN_STEMS);
        }
        click(seg_button(ui, at(1222.5, 33.0), "quant", "Q", st.quantize), QUANTIZE);
        let r = Rect::from_center_size(pos2(sx(s, 1259.5), y - 0.5), vec2(21.0, 21.0));
        click(icon_button(ui, r, "stripmenu", Some(btn), |p, r, c| icons::menu(p, r.center(), 1.625, c)), MENU);
        done.into_inner()
    }

    fn some(rng: &mut StdRng) -> Strip {
        Strip {
            tab: [CUE_LOOP, CUE_LOOP, CUE_LOOP, CUE_LOOP, GRID, STEMS][rng.gen_range(0..6)],
            pads: std::array::from_fn(|_| RawPad { color: hotcue_color(rng.gen_range(0..64)), set: rng.gen() }),
            automatic: rng.gen(),
            looping: rng.gen(),
            loop_start: rng.gen(),
            can_reloop: rng.gen(),
            moves: rng.gen_range(0..3),
            blink: rng.gen(),
            beats: crate::player_ext::LOOP_SIZES[rng.gen_range(0..crate::player_ext::LOOP_SIZES.len())],
            stems: rng.gen(),
            quantize: rng.gen(),
            tips: false,
        }
    }

    /// The same mouse on the old and the new one: triangles, letters, and what was done.
    #[test]
    fn same_as_before() {
        let (mut clicks, mut pressed, mut menus, mut triangles, mut letters) = (std::collections::BTreeMap::new(), [0; PADS], 0, 0, 0);
        // The middles of the controls on the grid of 1220, to aim at; the rest is by chance.
        let aims = [421, 454, 487, 520, 553, 586, 619, 652, 726, 771, 796, 821, 879, 918, 952, 961, 980, 999, 1028, 1046, 1055, 1165, 1222, 1259];
        for seed in 0..150 {
            let rng = &mut StdRng::seed_from_u64(seed);
            let mut now = some(rng);
            let (scale, width) = ([1.0, 1.25, 1.5, 2.0][rng.gen_range(0..4)], rng.gen_range(900.0..1700.0));
            let r = Rect::from_min_size(pos2(80.0, 10.0), vec2(width, 48.0));
            let both = [Context::default(), Context::default()];
            both.iter().for_each(|c| {
                crate::theme::apply(c);
                c.tessellation_options_mut(|o| o.prerasterized_discs = false);
            });
            for step in 0..14 {
                if step % 4 == 3 {
                    now = Strip { tab: now.tab, ..some(rng) };
                }
                let y = r.min.y + if rng.gen() { rng.gen_range(10.0..38.0) } else { rng.gen_range(0.0..48.0) };
                let x = if rng.gen_range(0..5) == 0 { rng.gen_range(0.0..86.0) } else { (aims[rng.gen_range(0..aims.len())] - 80) as f32 * width / 1220.0 + rng.gen_range(-14.0..14.0) };
                let at = pos2(r.min.x + x, y);
                let button = if step % 5 == 4 { PointerButton::Secondary } else { PointerButton::Primary };
                let click = |at, pressed| Event::PointerButton { pos: at, button, pressed, modifiers: Modifiers::NONE };
                let events = match step % 4 {
                    // In one moment, dragged away with the button down, and with the keyboard.
                    0 => vec![vec![Event::PointerMoved(at)], vec![click(at, true), click(at, false)], vec![]],
                    1 => {
                        let to = at + vec2(rng.gen_range(-60.0..60.0), rng.gen_range(-30.0..30.0));
                        vec![vec![Event::PointerMoved(at)], vec![click(at, true)], vec![Event::PointerMoved(to)], vec![], vec![click(to, false)]]
                    }
                    2 => {
                        let key = |key, pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
                        vec![vec![Event::PointerMoved(at)], vec![key(Key::Tab, true)], vec![key(Key::Tab, false)], vec![key(Key::Enter, true)], vec![key(Key::Enter, false)]]
                    }
                    _ => vec![vec![Event::PointerMoved(at)], vec![click(at, true)], vec![], vec![click(at, false)], vec![]],
                };
                for (n, events) in events.into_iter().enumerate() {
                    let [a, b] = [0, 1].map(|i| {
                        let input = RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width + 120.0, 70.0))),
                            viewports: std::iter::once((ViewportId::ROOT, ViewportInfo { native_pixels_per_point: Some(scale), ..Default::default() })).collect(),
                            time: Some(step as f64 * 2.0 + n as f64 * 0.05),
                            events: events.clone(),
                            ..Default::default()
                        };
                        let mut done = Default::default();
                        let out = both[i].run(input, |ctx| {
                            egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
                                done = if i == 0 {
                                    old(&now, ui, r)
                                } else {
                                    let (done, controls) = now.show(ui, r);
                                    let menu = (0..PADS).find(|&n| now.pads[n].set && controls.get(PAD + n as u32).is_some_and(|r| r.secondary_clicked()));
                                    (done, menu.map_or(0, |n| n as u32 + 1))
                                };
                            });
                        });
                        let (flat, letters) = shapes(&both[i], out.shapes, scale);
                        (done, flat, letters)
                    });
                    let what = format!("seed {seed}, step {step}.{n}, scale {scale}, width {width}, {at:?}, {now:?}");
                    assert_eq!(a.0, b.0, "{what}");
                    let left = missing(&a.1, &b.1);
                    assert!(a.1.len() == b.1.len() && left.is_empty(), "{} {} {left:?} {what}", a.1.len(), b.1.len());
                    assert_eq!(a.2, b.2, "{what}");
                    let (done, menu) = a.0;
                    if done.clicked != 0 {
                        *clicks.entry(done.clicked).or_insert(0) += 1;
                    }
                    if done.pressed != 0 {
                        pressed[done.pressed as usize - 1] += 1;
                    }
                    match done.clicked {
                        TAB_CUE_LOOP => now.tab = CUE_LOOP,
                        TAB_GRID => now.tab = GRID,
                        _ => {}
                    }
                    menus += (menu != 0) as usize;
                    triangles += a.1.len() / 3;
                    letters += a.2.len() / 4;
                }
            }
        }
        println!("clicks {clicks:?}, pads {pressed:?}, menus {menus}, {triangles} triangles, {letters} letters");
        // Everything that can be clicked was.
        assert!((TAB_CUE_LOOP..=MENU).chain(CLEAR..=CLEAR_LAST).all(|n| clicks.contains_key(&n)) && pressed.iter().all(|&n| n > 0) && menus > 5);
    }
}
