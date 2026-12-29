//! PERFORMANCE mode, 2Deck Horizontal: the two enlarged waveforms stacked along the top, deck 1
//! on the left and deck 2 on the right with the mixer between them, and the mixer's
//! headphones / crossfader row along the bottom.
//!
//! Geometry is measured on rekordbox 7.2.19 at 1512 pt (`rekordbox-reference/performance/01`,
//! `stems/14` and `30`) and from its layout code (`checks/re-7.2.19/performance-decks.md`:
//! platter panel, button and font sizes). Positions below are in points from the top-left of
//! the player area (just under the 28 pt top bar).

use crate::c_label::Labels;
use crate::c_field::TextField;
use crate::c_tip::Tips;
use crate::c_menu::RightMenu;
use crate::app::*;
use crate::c_text::Texts;
use crate::theme::*;
use crate::ui_perf_layouts as lay;
use crate::ui_player::{lighten, press_fired, tip};
use eframe::egui;
use egui::{pos2, vec2, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Ui};

/// Height of the stacked waveforms.
const WAVES_H: f32 = 143.0;
/// Width of a deck and x of deck 2 and of the mixer column (at 1512 pt).
const DECK_W: f32 = 700.0;
const MIXER_X: f32 = 705.0;
const MIXER_W: f32 = 104.0;
const DECK2_X: f32 = 812.0;
/// Extra height of the deck area while the stem part buttons are shown.
const STEM_ROW: f32 = 21.0;
/// Extra height while the phrase bar is shown under the overview.
pub const PHRASE_ROW: f32 = 6.0;

/// Deck panels: 0x03000061 (`PlayerPanelL::paint` 0x102282eb4 in PERFORMANCE) D #1E1E1E L #F0F0F0.
const PANEL: Tc = tc(0x1E1E1E, 0xF0F0F0);
const PAD: Tc = gr(0x141414);

pub fn performance(app: &mut App, ui: &mut Ui) {
    // (Once: the per-deck Q and BEAT SYNC rekordbox keeps, deck.rs.)
    app.restore_player_settings();
    lay::shot_tick(app);
    // The vertical layouts, Browse and the layouts without pad and platter.
    if lay::performance_alt(app, ui) {
        return;
    }
    let full = ui.max_rect();
    let p = ui.painter().clone();
    p.rect_filled(full, 0.0, BG);
    let l = full.min.x;
    let t = lay::effect_panels(app, ui, full);
    // Two decks (2Deck Horizontal) or four (4Deck Horizontal: decks 1 and 3 on the left, 2 and
    // 4 on the right, the mixer's four strips between, in rekordbox's order 3, 1, 2, 4).
    // Where the pieces sit: `ui_perf_layouts::frame` (measured at 1512 pt: the waveforms take
    // 142 / 198 pt, a deck is 700 x 227 / 658 x 188 pt, the mixer 106 / 190 pt wide).
    let four = app.deck_count() == 4;
    let cx = full.center().x;
    let _ = (DECK_W, DECK2_X, MIXER_X, MIXER_W, WAVES_H);
    let stems_row = if app.prefs.show_stems { STEM_ROW } else { 0.0 };
    // The sampler panel, when shown, is the last row, under the mixer's bottom row.
    let sampler_h = if app.prefs.perf_sampler { crate::ui_sampler::SAMPLER_H } else { 0.0 };
    app.sampler_poll();
    // MIX POINT LINK: its strip takes the place of the stacked waveforms (horizontal layouts).
    let mpl_h = lay::mpl_strip(app);
    let count = app.deck_count();
    let fr = lay::frame(app, Rect::from_min_max(pos2(l, t), pos2(full.max.x, full.max.y - sampler_h)));

    // ---- the enlarged waveforms, one lane per deck, and the control strip over their left end
    let lanes = if mpl_h > 0.0 {
        crate::ui_mpl::strip(app, ui, Rect::from_min_size(pos2(l, t), vec2(full.width(), mpl_h)));
        Vec::new()
    } else {
        let lanes = lay::waves_h(app, ui, &fr);
        if !lay::layout(app).vertical() {
            crate::ui_mpl::after_waves(app, ui);
        }
        lanes
    };

    // ---- decks
    let mut rects = [Rect::NOTHING; 4];
    for n in 0..count {
        let whole = fr.decks[n as usize];
        rects[n as usize] = whole;
        // (The GROOVE CIRCUIT panel takes the last rows of the deck's rectangle.)
        let dr = Rect::from_min_max(whole.min, pos2(whole.max.x, whole.max.y - lay::groove_row(app)));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(dr).id_salt(("perfdeck", n)));
        child.set_clip_rect(dr.intersect(ui.clip_rect()));
        let is_active = app.px.active == n;
        app.with_deck(n, |app| deck(app, &mut child, dr, n, is_active, stems_row, four));
        app.with_deck(n, |app| crate::ui_player2::drop_to_load(app, ui, dr));
    }

    if lay::groove_row(app) > 0.0 {
        crate::ui_groove::row(app, ui, &rects[..count as usize]);
    }

    // ---- mixer
    if let Some(mr) = fr.mixer {
        crate::c_mixer::show(app, ui, mr, if four { lay::Dk::H4 } else { lay::Dk::H2 });
    }
    if let Some(br) = fr.bottom {
        crate::c_mixer_row::show(app, ui, br, cx);
        if app.prefs.rec.panel {
            crate::c_recorder::strip(app, ui, br);
        }
    }
    if sampler_h > 0.0 {
        crate::ui_sampler::panel(app, ui, Rect::from_min_max(pos2(l, full.max.y - sampler_h), full.max));
    }

    // The deck that was pressed becomes the active one (keyboard shortcuts follow it); the
    // meters are read and the screen keeps repainting while something moves.
    lay::finish(app, ui, full, &rects[..count as usize], &lanes);
}

/// A flat text button of the deck (KEY SYNC, MASTER, SLIP, Q, MT, AU, MA ...).
fn flat(ui: &mut Ui, r: Rect, id: &str, label: &str, size: f32, fill: Color32, text: Color32) -> egui::Response {
    let resp = ui.interact(r, ui.id().with(id), Sense::click());
    ui.painter().rect_filled(r, 2.0, crate::ui_feel::hl_if(&resp, fill != BLUE, fill, lighten(fill)));
    ui.painter().write(r.center(), Align2::CENTER_CENTER, label, caps(size), text);
    resp
}

/// One deck: track information, overview, stem part buttons, pads, loop box and the platter
/// panel. `r`: the deck's rectangle. Sizes and places are those of the layout showing
/// (`ui_perf_layouts::deck_geo`, `lower_geo`); `c4` asks for the compact 4-deck sizes.
pub(crate) fn deck(app: &mut App, ui: &mut Ui, r: Rect, n: u8, is_active: bool, stems_row: f32, c4: bool) {
    let p = ui.painter().clone();
    let (x0, y0, w) = (r.min.x, r.min.y, r.width());
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(x0 + x, y0 + y), vec2(w, h));
    let pos = crate::ui_feel::shown_pos(app);
    let dk = lay::dk(c4);
    let g = lay::deck_geo(dk);
    // Rows the View preferences add to the overview: vocal (above it) and phrase (under it).
    let info_h = g.info_h + lay::vocal_row_h(app) + lay::phrase_row_h(app);

    // ---- track information: the grey header; 2 pt of it run down both sides of the overview
    p.rect_filled(at(0.0, 0.0, w, info_h), 0.0, PANEL);
    // ---- overview (the whole track), laid out before the header's buttons so that they win
    // the click where its top reaches under them.
    lay::overview(app, ui, r.min, w, &g, pos);
    if dk == lay::Dk::Browse {
        // (Browse: the header's grey closes the box at the bottom.)
        p.rect_filled(at(0.0, info_h + 3.0, w, 1.0), 0.0, PANEL);
    }

    // The deck's place (the sequencer strip can be dropped on it).
    app.px.sampler.deck_rects[(n as usize).min(3)] = r;
    crate::c_perf_title::show(app, ui, at(0.0, 0.0, w, g.hdr_h), n, dk, is_active, pos);

    // ---- stem part buttons (MUTE / SOLO): an 18 pt row under the overview
    let right = n % 2 == 1;
    if stems_row > 0.0 {
        crate::c_perf_deck::stems(app, ui, at(0.0, info_h + 3.0, w, 18.0), right);
    }
    if !dk.has_lower() {
        return;
    }

    // ---- lower part: pads, loop box and the platter panel. The left decks have the platter
    // at the mixer's side (right) and the tab column at the left; the right decks mirrored.
    let ly = y0 + info_h + 3.0 + stems_row;
    p.rect_filled(Rect::from_min_size(pos2(x0, ly), vec2(w, g.lower_h)), 0.0, PANEL);
    let lo = lay::lower_geo(dk, w, right);
    let o = pos2(x0, ly);
    // Tab column: the pad view's mark and the grid view's.
    let grid_on = app.deck.x.dk.grid_tab;
    if let Some(g) = crate::c_perf_deck::tabs(ui, Rect::from_min_size(pos2(x0 + lo.tabs_x, ly), vec2(28.0, g.lower_h)), grid_on) {
        app.deck.x.dk.grid_tab = g;
    }
    if grid_on {
        // The GRID panel takes the place of the pads and the loop box (`MemoryCuePanel`).
        let pr = lo.pads.translate(o.to_vec2());
        let (x_a, x_b) = if right { (o.x + lo.loop_o.x, pr.max.x + 10.0) } else { (pr.min.x - 10.0, o.x + lo.loop_o.x + 78.0) };
        let mcp = Rect::from_min_max(pos2(x_a, ly), pos2(x_b, ly + g.lower_h));
        lay::grid_panel(app, ui, mcp, n, right, dk);
    } else {
        pads(app, ui, lo.pads.translate(o.to_vec2()), n, c4);
        loop_box(app, ui, o + lo.loop_o.to_vec2(), n, c4);
    }
    platter_panel(app, ui, o + lo.panel_o.to_vec2(), n, is_active, c4);
}

/// Pad modes of `PlayerExt::pad_mode` beyond HOT CUE (0), STEMS (1), BEAT JUMP (2) and
/// BEAT LOOP (3).
pub const PAD_SAMPLER: u8 = 4;
pub const PAD_SEQ_CALL: u8 = 5;

/// The pad area: eight pads in two columns and the pad mode pull-down under them.
pub(crate) fn pads(app: &mut App, ui: &mut Ui, r: Rect, n: u8, c4: bool) {
    if crate::ui_pads::host(app, ui, r, n, c4) {
        return;
    }
    let p = ui.painter().clone();
    let mode = app.px.pad_mode[n as usize];
    let page = app.deck.x.pad_page.min(1);
    let pg = lay::pad_grid(lay::dk(c4), r);
    let pad = |c: usize, row: usize| pg.pad(c, row);
    if mode == 1 {
        crate::c_perf_deck::pads(app, ui, r, lay::dk(c4));
    } else if mode == crate::ui_padfx::PAD_FX {
        let (sy, sh) = if c4 { (81.0, 15.0) } else { (91.5, 17.0) };
        let strip = Rect::from_min_max(pos2(r.min.x + if n % 2 == 0 { 76.0 } else { 0.0 }, r.min.y + sy), pos2(r.max.x - if n % 2 == 0 { 0.0 } else { 76.0 }, r.min.y + sy + sh));
        crate::ui_padfx::pads(app, ui, n, &pad, strip);
    } else if mode == PAD_SAMPLER {
        // SAMPLER: the pads play the slots of the sampler's bank (1-8; the second page 9-16),
        // in the slot's colour with its sample's name. They follow the sequencer's MUTE /
        // ERASE modes, Shift stops, and an empty pad pressed while this deck loops captures
        // the loop (`Sampler.pad.csv`, `deviceSamplerPadSelectedSlot`).
        let bank = app.prefs.sampler.bank.min(3) as usize;
        let shift = ui.input(|i| i.modifiers.shift);
        let released = ui.input(|i| i.pointer.any_released());
        let pads_on = app.sampler_pads();
        for i in 0..8usize {
            let slot = i + 8 * page as usize;
            let idx = bank * 16 + slot;
            let pr = pad(i / 4, i % 4);
            let resp = ui.interact(pr, ui.id().with(("smppad", i)), Sense::click_and_drag());
            let used = slot < pads_on;
            let name = app.prefs.sampler.slots.get(idx).and_then(|s| s.as_ref()).map(|s| s.name.clone()).filter(|_| used);
            let ready = name.is_some() && app.px.sampler.ready(idx);
            let playing = ready && crate::sampler::SAMPLER.lock().as_ref().is_some_and(|e| e.slot_state(slot, bank).0);
            let muted = app.px.sampler.is_muted(idx);
            match &name {
                Some(nm) => {
                    let code = app.sampler_color_code(idx);
                    let col = if playing { hex(crate::sampler_ext::PAD_COLORS[code as usize]) } else { crate::sampler_ext::pad_color(code) };
                    let col = if muted || !ready { col.gamma_multiply(0.45) } else { col };
                    p.rect_filled(pr, 0.0, crate::ui_feel::hl(&resp, col, lighten(col)));
                    p.write(pos2(pr.min.x + 9.0, pr.center().y), Align2::LEFT_CENTER, format!("{}", slot + 1), bold(10.5), gy(0xF4F4F4));
                    p.with_clip_rect(pr).write(pos2(pr.min.x + 26.0, pr.center().y), Align2::LEFT_CENTER, nm, FontId::proportional(10.5), gy(0xF4F4F4));
                }
                None => {
                    p.rect_filled(pr, 0.0, crate::ui_feel::hl_if(&resp, used, gy(0x161616), gy(0x1E1E1E)));
                    p.write(pos2(pr.min.x + 9.0, pr.center().y), Align2::LEFT_CENTER, format!("{}", slot + 1), FontId::proportional(10.5), if used { gy(0x8C8C8C) } else { gy(0x3C3C3C) });
                }
            }
            if press_fired(ui, &resp) && used {
                app.sampler_deck_pad_down(n, slot, shift);
                ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new(("smppad_held", n)), slot));
            }
            if released {
                if let Some(h) = ui.ctx().data_mut(|d| d.remove_temp::<usize>(egui::Id::new(("smppad_held", n)))) {
                    app.sampler_pad_up(h);
                }
            }
        }
    } else if mode == PAD_SEQ_CALL {
        // SEQ. CALL: the eight patterns ("P1".."P8", the name, "<n>Bars"). A press starts the
        // pattern, Shift + press stops it; right-click names it; the cross clears a saved one.
        let shift = ui.input(|i| i.modifiers.shift);
        let (cur, reserved, playing, bars) = match crate::sampler::SAMPLER.lock().as_ref() {
            Some(e) => (e.seq.current(), e.seq.reserved(), e.seq.playing, std::array::from_fn::<u8, 8, _>(|k| e.seq.pattern(k).bars)),
            None => (0, None, false, [1; 8]),
        };
        let blink = (ui.input(|i| i.time) / 0.3) as i64 % 2 == 0;
        for i in 0..8usize {
            let pr = pad(i / 4, i % 4);
            let resp = ui.interact(pr, ui.id().with(("seqpad", i)), Sense::click());
            let saved = app.prefs.sampler.seq.patterns.get(i).is_some_and(|x| x.is_some());
            let lit = (playing && cur == i && reserved.is_none()) || (reserved == Some(i) && blink);
            p.rect_filled(pr, 0.0, if lit { BLUE.c() } else { crate::ui_feel::hl(&resp, gy(0x161616), gy(0x1E1E1E)) });
            let tc = if saved || lit { gy(0xF4F4F4) } else { gy(0x8C8C8C) };
            p.write(pos2(pr.min.x + 9.0, pr.center().y), Align2::LEFT_CENTER, format!("P{}", i + 1), bold(10.5), tc);
            p.with_clip_rect(Rect::from_min_max(pr.min, pos2(pr.max.x - 56.0, pr.max.y))).write(pos2(pr.min.x + 30.0, pr.center().y), Align2::LEFT_CENTER, app.prefs.sampler.seq.name(i), FontId::proportional(10.5), tc);
            p.write(pos2(pr.max.x - 20.0, pr.center().y), Align2::RIGHT_CENTER, if bars[i] == 1 { "1Bar".to_string() } else { format!("{}Bars", bars[i]) }, FontId::proportional(9.5), tc);
            if saved {
                let dr = Rect::from_center_size(pos2(pr.max.x - 9.0, pr.center().y), vec2(12.0, 12.0));
                let dresp = ui.interact(dr, ui.id().with(("seqpad_del", i)), Sense::click());
                let (c, col) = (dr.center(), crate::ui_feel::hl(&dresp, gy(0xA0A0A0), WHITE.c()));
                p.line_segment([c + vec2(-3.0, -3.0), c + vec2(3.0, 3.0)], Stroke::new(1.2_f32, col));
                p.line_segment([c + vec2(-3.0, 3.0), c + vec2(3.0, -3.0)], Stroke::new(1.2_f32, col));
                if dresp.tip("Delete selected sequence").clicked() {
                    app.sampler_seq_delete(i);
                    continue;
                }
            }
            if press_fired(ui, &resp) {
                app.sampler_seq_call(i, shift);
            }
            resp.right_menu(|ui| {
                let mut name = app.prefs.sampler.seq.name(i);
                ui.put_text("Name");
                if ui.add(TextField::new(&mut name).char_limit(32).desired_width(140.0)).changed() {
                    let sq = &mut app.prefs.sampler.seq;
                    sq.names.resize(8, String::new());
                    sq.names[i] = if name.trim() == format!("PATTERN {}", i + 1) { String::new() } else { name.trim().to_string() };
                    app.save_prefs();
                }
            });
        }
    }
    crate::ui_pads::pull_down(app, ui, r, n, c4);
}

/// Loop size with halve / double, and AU (auto beat loop) or MA (manual: IN, OUT, RELOOP/EXIT).
pub(crate) fn loop_box(app: &mut App, ui: &mut Ui, o: Pos2, n: u8, c4: bool) {
    let p = ui.painter().clone();
    let loaded = app.deck.track.is_some();
    let looping = app.loop_active().is_some();
    let manual = app.px.loop_manual[n as usize];
    // (size box, arrows' top and height, AU/MA's top and height): 2-deck or 4-deck layout.
    // (Measured in all four layouts: 68 x 32, the arrows 34 pt down and 33 pt tall, AU / MA
    // 69 pt down and 18 pt tall.)
    let _ = c4;
    let (sh, ay, ah, by, bh) = (32.0, 33.5, 33.5, 69.0, 18.0);
    let size_r = Rect::from_min_size(o, vec2(68.0, sh));
    let lr = Rect::from_min_size(o + vec2(0.0, ay), vec2(33.0, ah));
    let rr = Rect::from_min_size(o + vec2(35.0, ay), vec2(33.0, ah));
    if manual {
        let re = ui.interact(size_r, ui.id().with("reloop"), Sense::click());
        p.rect_filled(size_r, 0.0, if looping { LOOP } else { crate::ui_feel::hl(&re, BTN.c(), lighten(BTN.c())) });
        p.write(size_r.center(), Align2::CENTER_CENTER, if looping { "EXIT" } else { "RELOOP" }, caps(9.0), WHITE.c());
        if tip(re, app, "Reloop/Exit").clicked() && loaded {
            app.exit_reloop();
        }
        let li = ui.interact(lr, ui.id().with("loopin"), Sense::click());
        p.rect_filled(lr, 0.0, crate::ui_feel::hl(&li, BTN.c(), lighten(BTN.c())));
        p.write(lr.center(), Align2::CENTER_CENTER, "IN", caps(9.0), WHITE.c());
        if tip(li, app, "Loop In").clicked() && loaded {
            app.loop_in_pressed();
        }
        let lo = ui.interact(rr, ui.id().with("loopout"), Sense::click());
        p.rect_filled(rr, 0.0, crate::ui_feel::hl(&lo, BTN.c(), lighten(BTN.c())));
        p.write(rr.center(), Align2::CENTER_CENTER, "OUT", caps(9.0), WHITE.c());
        if tip(lo, app, "Loop Out").clicked() && loaded {
            app.loop_out_pressed();
        }
    } else {
        let sz = ui.interact(size_r, ui.id().with("loopsize"), Sense::click());
        p.rect_filled(size_r, 0.0, if looping { LOOP } else { crate::ui_feel::hl(&sz, BTN.c(), lighten(BTN.c())) });
        p.write(size_r.center(), Align2::CENTER_CENTER, crate::player_ext::beats_text(app.prefs.loop_beats), bold(12.0), WHITE.c());
        if tip(sz, app, "Auto Beat Loop").clicked() && loaded {
            if looping {
                app.loop_exit();
            } else {
                app.auto_loop(app.prefs.loop_beats);
            }
        }
        let hl = ui.interact(lr, ui.id().with("loophalf"), Sense::click());
        p.rect_filled(lr, 0.0, crate::ui_feel::hl(&hl, BTN.c(), lighten(BTN.c())));
        crate::icons_player::chevron_left(&p, lr.center(), 1.35, WHITE.c());
        if tip(hl, app, "Loop Halve").clicked() {
            app.resize_loop(0.5);
        }
        let dl = ui.interact(rr, ui.id().with("loopdouble"), Sense::click());
        p.rect_filled(rr, 0.0, crate::ui_feel::hl(&dl, BTN.c(), lighten(BTN.c())));
        crate::icons_player::chevron_right(&p, rr.center(), 1.35, WHITE.c());
        if tip(dl, app, "Loop Double").clicked() {
            app.resize_loop(2.0);
        }
    }
    let au = Rect::from_min_size(o + vec2(0.0, by), vec2(33.0, bh));
    let ma = Rect::from_min_size(o + vec2(35.0, by), vec2(33.0, bh));
    if flat(ui, au, "loopau", "AU", 8.5, if manual { BTN.c() } else { BLUE.c() }, WHITE.c()).clicked() {
        app.px.loop_manual[n as usize] = false;
    }
    let mresp = ui.interact(ma, ui.id().with("loopma"), Sense::click());
    p.rect_filled(ma, 2.0, if manual { BLUE.c() } else { PAD.c() });
    if !manual {
        p.rect_stroke(ma, 2.0, Stroke::new(1.0_f32, gy(0x505050)), egui::StrokeKind::Inside);
    }
    p.write(ma.center(), Align2::CENTER_CENTER, "MA", caps(8.5), WHITE.c());
    if mresp.clicked() {
        app.px.loop_manual[n as usize] = true;
    }
}

/// rekordbox's `VirtualDeckPanel`: the play mode, CUE and PLAY/PAUSE, the platter with BPM,
/// tempo and tempo range, and SLIP / Q / MT. `o`: the panel's top-left. Its numbers for the
/// layout showing: `ui_perf_layouts::platter_geo` (platter 120, 150 or 108 pt).
pub(crate) fn platter_panel(app: &mut App, ui: &mut Ui, o: Pos2, n: u8, is_active: bool, c4: bool) {
    let p = ui.painter().clone();
    let loaded = app.deck.track.is_some();
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(o + vec2(x, y), vec2(w, h));
    let pg = lay::platter_geo(lay::dk(c4));
    let (col_x, ys, d) = (pg.col_x, pg.ys, pg.d);
    // Play mode: INT (internal) only.
    let int_r = at(0.0, pg.int_y, 40.0, 20.0);
    let int = ui.interact(int_r, ui.id().with("playmode"), Sense::hover());
    p.rect_filled(int_r, 2.0, BTN);
    p.write(pos2(int_r.min.x + 6.0, int_r.center().y), Align2::LEFT_CENTER, "INT", caps(8.5), WHITE.c());
    crate::c_marks::arrow_down(&p, pos2(int_r.max.x - 9.0, int_r.center().y + 0.5), 1.0, WHITE.c());
    let _ = int.tip("INTERNAL: the deck plays from the software. (DVS modes are not built in recordbox.)");
    crate::ui_player2::cue_play(app, ui, o + pg.cue_c, o + pg.play_c, (pg.btn - 3.0) / 2.0, is_active);

    // Platter: rings as fractions of d = its size less 10 (rekordbox: outer ring 1.0, body
    // 0.936, blue ring 0.8, inner disc 0.764).
    let pq = o + pg.plat.min.to_vec2();
    let c = pq + pg.plat.size() / 2.0;
    let playing = app.playing();
    let pos = crate::ui_feel::shown_pos(app);
    // (The outer ring is the turning part: on a loaded deck it is white with a gap behind
    // the red marker.)
    p.circle_filled(c, d / 2.0, if loaded { WHITE.c() } else { gy(0x2A2A2A) });
    p.circle_filled(c, 0.93636 * d / 2.0, PANEL);
    // The turn as rekordbox draws it (`VirtualDeckComp::drawCurrentCuePosition` /
    // `drawTextures`): frac(ms x rpm / 60000) x 360 degrees, less 44.041, from 3 o'clock
    // clockwise; the outer ring has a 15 degree gap there and the red mark sits on it; the
    // cue point is an 8 degree mark on the ring (measured on reference 01: gap 25.5-40.5
    // degrees at 0.3 s, red mark centred at 33 degrees, 0.855 of the ring's radius).
    let rpm = app.platter_rps() * 60.0;
    let deg = crate::deck::platter_angle_deg(pos, rpm);
    // (One mesh per wedge: separate anti-aliased slices left see-through seams.)
    let wedge = |a0: f32, a1: f32, r0: f32, r1: f32, col: Color32| {
        let n = ((a1 - a0) / 1.0).ceil().max(1.0) as u32;
        let mut mesh = egui::Mesh::default();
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
        p.add(egui::Shape::mesh(mesh));
    };
    if loaded {
        let (r0, r1) = (0.93 * d / 2.0, d / 2.0 + 1.0);
        let cue_deg = crate::deck::platter_angle_deg(app.deck.cue_point, rpm);
        wedge(cue_deg - 4.0, cue_deg + 4.0, r0, r1, hex(0xEB870F));
        wedge(deg - 7.5, deg + 7.5, r0, r1, PANEL.c());
    }
    p.circle_filled(c, 0.8 * d / 2.0, if loaded { BLUE.c() } else { hex(0x143C6E) });
    p.circle_filled(c, 0.76364 * d / 2.0, if loaded { BG.c() } else { gy(0x0F0F0F) });
    if loaded {
        // The red mark of the turning platter image, on the band between the blue ring and
        // the outer ring.
        let a = deg.to_radians();
        let m = c + vec2(a.cos(), a.sin()) * (0.855 * d / 2.0);
        let (u, v) = (vec2(a.cos(), a.sin()) * 0.027 * d, vec2(-a.sin(), a.cos()) * 0.027 * d);
        p.add(egui::Shape::convex_polygon(vec![m - u - v, m + u - v, m + u + v, m - u + v], hex(0xE61E1E), Stroke::NONE));
    }
    // (The jog: touch, scratch, drag to another deck, the hot cue countdown; `deck.rs`.)
    crate::deck::platter_hook(app, ui, n, c, d / 2.0);
    let plat = ui.interact(Rect::from_center_size(c, vec2(0.76 * d, 0.76 * d)), ui.id().with("platter"), Sense::hover());
    let bpm = if loaded { app.effective_bpm() } else { 0.0 };
    let tcol = if loaded { gy(0xE0E0E0) } else { gy(0x3C3C3C) };
    let whole = format!("{}", bpm.floor() as i64);
    let frac = format!(".{:02}", ((bpm - bpm.floor()) * 100.0).round().min(99.0) as i64);
    // BPM: Arial Bold, the hundredths smaller, centred in its box.
    let g = p.measure(if loaded { whole } else { "00".into() }, lay::arial_b(pg.bpm_f * 0.94), tcol);
    let g2 = p.measure(if loaded { frac } else { ".00".into() }, lay::arial_b(pg.bpm_f * if loaded { 0.68 } else { 0.94 }), tcol);
    let tw = g.size().x + g2.size().x;
    let bb = pg.bpm.translate(pq.to_vec2());
    let bx = bb.center().x - tw / 2.0;
    let (h1, h2) = (g.size().y, g2.size().y);
    let by = bb.center().y - h1 / 2.0;
    p.put(pos2(bx, by), &g);
    p.put(pos2(bx + g.size().x, by + (h1 - h2) * 0.82), &g2);
    // BPM drag (`BpmLabel`): up is faster, 250 pixels for the whole tempo range, 0.02 BPM
    // steps; not on a sync follower (`updateTempoAndTakeOverVisible`).
    if loaded && !app.sync_follower() {
        let dr = ui.interact(bb, ui.id().with(("bpmdrag", n)), Sense::drag());
        if dr.drag_started() {
            let y = ui.input(|i| i.pointer.press_origin().map(|p| p.y)).unwrap_or(bb.center().y);
            app.deck.x.dk.bpm_drag = Some((y, app.effective_bpm()));
        }
        if let (true, Some((y0, start)), Some(pp)) = (dr.dragged(), app.deck.x.dk.bpm_drag, ui.input(|i| i.pointer.latest_pos())) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
            let own = app.current_bpm();
            let v = crate::deck::bpm_drag_value(start, own, app.tempo_range(), pp.y - y0);
            app.bpm_drag_to(v);
        }
        if dr.drag_stopped() {
            app.deck.x.dk.bpm_drag = None;
        }
    }
    // Tempo in percent (one decimal, half away from zero) and the range; a click on the
    // range steps it (±6, ±10, ±16, WIDE).
    let pct = (app.deck_speed() - 1.0) * 100.0;
    // (Dimmed while Automix brings the tempo back: automix.rs `tempo_dimmed`.)
    let tdim = if crate::automix::tempo_dimmed(app, n) { 0.3 } else { 1.0 };
    let shown = ((pct.abs() + 0.005) * 10.0).floor() / 10.0;
    let sign = if pct < -0.05 { "-" } else if pct > 0.05 { "+" } else { "" };
    let tr = pg.tempo.translate(pq.to_vec2());
    let small = lay::arial_b(pg.small_f + if pg.small_f > 12.0 { 1.5 } else { 0.5 });
    p.write(pos2(tr.max.x + pg.pct_w, tr.center().y), Align2::RIGHT_CENTER, format!("{sign}{shown:.1}%"), small.clone(), if loaded { gy(0x969696).gamma_multiply(tdim) } else { gy(0x3C3C3C) });
    let range = app.tempo_range() * 100.0;
    let rl = if !loaded { "± 0".to_string() } else if range >= 100.0 { "WIDE".to_string() } else { format!("±{range:.0}") };
    let rr = Rect::from_min_size(pos2(tr.max.x + pg.pct_w + 4.0, tr.min.y - 1.0), vec2(pg.range_w, tr.height() + 2.0));
    let rresp = ui.interact(rr, ui.id().with("temporange"), Sense::click());
    p.write(pos2(rr.min.x + 1.0, tr.center().y), Align2::LEFT_CENTER, rl, small, if loaded { hex(0xE6461E).gamma_multiply(tdim) } else { gy(0x3C3C3C) });
    if tip(rresp, app, "Tempo Range").clicked() {
        app.tempo_range_next();
    }
    // Tempo − / + and RESET appear inside the platter under the pointer.
    let inside = loaded && (plat.hovered() || ui.rect_contains_pointer(Rect::from_center_size(c, vec2(0.8 * d, 0.8 * d))));
    // (recordbox: the signs fade in and out with the pointer; motion Off: they pop as before.)
    let shown = crate::ui_feel::appear(ui.id().with("tsigns"), inside);
    if !inside && shown > 0.0 {
        let (minus, plus) = (pg.minus.translate(pq.to_vec2()), pg.plus.translate(pq.to_vec2()));
        crate::icons_player::tempo_sign(&p, minus.center(), false, WHITE.gamma_multiply(tdim * shown));
        crate::icons_player::tempo_sign(&p, plus.center(), true, WHITE.gamma_multiply(tdim * shown));
    }
    if inside {
        let tdim = tdim * shown;
        let minus = pg.minus.translate(pq.to_vec2());
        let plus = pg.plus.translate(pq.to_vec2());
        let reset = Rect::from_min_max(pos2(minus.max.x, minus.min.y), pos2(plus.min.x, plus.max.y));
        let mr = ui.interact(minus, ui.id().with("tminus"), Sense::click());
        crate::icons_player::tempo_sign(&p, minus.center(), false, WHITE.gamma_multiply(tdim));
        let held = mr.is_pointer_button_down_on() && repeat(ui, &mr);
        if tip(mr, app, "Tempo -").clicked() || held {
            app.tempo_step(-1);
        }
        let pr = ui.interact(plus, ui.id().with("tplus"), Sense::click());
        crate::icons_player::tempo_sign(&p, plus.center(), true, WHITE.gamma_multiply(tdim));
        let held = pr.is_pointer_button_down_on() && repeat(ui, &pr);
        if tip(pr, app, "Tempo +").clicked() || held {
            app.tempo_step(1);
        }
        let rs = ui.interact(reset, ui.id().with("treset"), Sense::click());
        let ra = crate::ui_feel::hover(&rs);
        if ra > 0.0 {
            p.write(pos2(reset.center().x, reset.max.y + 6.0), Align2::CENTER_CENTER, "RESET", caps(7.0), crate::motion::fade(WHITE.c(), ra));
        }
        if tip(rs, app, "Tempo Reset").clicked() {
            app.tempo_reset();
        }
    }
    let _ = playing;

    // SLIP, Q, MT: 30 x 18 each.
    // SLIP: lit when on; blinks (500 ms) while the track runs on in the background.
    let slip_on = app.deck.x.slip;
    let blink = slip_on && app.slip_running() && (ui.input(|i| i.time) * 2.0) as i64 % 2 == 0;
    if app.slip_running() {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
    }
    if tip(flat(ui, at(col_x, ys[0], 30.0, 18.0), "slip", "SLIP", 8.5, if slip_on && !blink { BLUE.c() } else { BTN.c() }, WHITE.c()), app, "Slip").clicked() {
        app.toggle_slip();
    }
    let q = app.prefs.quantize;
    if tip(flat(ui, at(col_x, ys[1], 30.0, 18.0), "quant", "Q", 8.5, if q { BLUE.c() } else { BTN.c() }, WHITE.c()), app, "Quantize").clicked() {
        app.toggle_quantize();
    }
    let mt = app.deck.x.master_tempo;
    if tip(flat(ui, at(col_x, ys[2], 30.0, 18.0), "mt", "MT", 8.5, if mt { BLUE.c() } else { BTN.c() }, WHITE.c()), app, "Master Tempo").clicked() {
        app.toggle_master_tempo();
    }
    let _ = n;
}

/// A held button repeats every 50 ms after 0.4 s.
fn repeat(ui: &Ui, resp: &egui::Response) -> bool {
    ui.ctx().request_repaint();
    let key = resp.id.with("repeat");
    let now = ui.input(|i| i.time);
    let held = ui.input(|i| i.pointer.press_start_time()).map(|s| now - s).unwrap_or(0.0);
    if held > 0.4 {
        let last = ui.ctx().data(|d| d.get_temp::<f64>(key)).unwrap_or(0.0);
        if now - last >= 0.05 {
            ui.ctx().data_mut(|d| d.insert_temp(key, now));
            return true;
        }
    }
    false
}

/// A rotary knob 24 pt across: drag up or down to turn (a full sweep over 150 pt), double
/// click for `reset`. Returns the new value when it changed.
pub(crate) fn knob(ui: &mut Ui, c: Pos2, id: impl std::hash::Hash, value: f32, reset: f32, colour: Color32) -> Option<f32> {
    let p = ui.painter().clone();
    let r = Rect::from_center_size(c, vec2(24.0, 24.0));
    let resp = ui.interact(r, ui.id().with(id), Sense::click_and_drag());
    let mut out = None;
    if resp.double_clicked() {
        out = Some(reset);
    } else if resp.dragged() {
        let dy = crate::ui_feel::knob_dy(ui, &resp);
        if dy != 0.0 {
            out = Some((value - dy / 150.0).clamp(0.0, 1.0));
        }
    }
    let v = out.unwrap_or(value);
    // rekordbox's knob: a 3 pt ring of 20 pt across, open at the bottom, and its skin's
    // 2 x 5 pt pointer from the ring's outer edge inwards.
    let ring = crate::ui_feel::hot_col(&resp, gy(0x323232), gy(0x464646));
    crate::ui_feel::grab_cursor(&resp);
    crate::ui_feel::knob_readout(ui, &resp, c, v, reset);
    let v = crate::ui_feel::knob_shown(&resp, v);
    crate::c_marks::knob(&p, c, 8.5, 3.0, v, ring, ring, colour);
    out
}

/// Read the level meters from the audio thread about every 36 ms: a higher peak shows at
/// once, otherwise the level falls 2 dB per reading.
pub(crate) fn read_meters(app: &mut App, ui: &Ui) {
    let now = ui.input(|i| i.time);
    let key = egui::Id::new("perf_meter_time");
    let last = ui.ctx().data(|d| d.get_temp::<f64>(key)).unwrap_or(0.0);
    let dt = (now - last) as f32;
    if dt < 0.036 {
        return;
    }
    ui.ctx().data_mut(|d| d.insert_temp(key, now));
    let dt = dt.min(0.5);
    let act = app.px.active as usize;
    let _ = act;
    for n in 0..4usize {
        let peak = std::mem::take(&mut app.player.decks[n].lock().peak);
        for c in 0..2 {
            app.px.mix[n].shown_db[c] = crate::mixer::meter_fall(app.px.mix[n].shown_db[c], peak[c], dt);
        }
    }
    let mp = crate::audio::take_master_peak();
    for c in 0..2 {
        app.px.master_db[c] = crate::mixer::meter_fall(app.px.master_db[c], mp[c], dt);
    }
    let moving = app.px.master_db.iter().chain(app.px.mix.iter().flat_map(|m| m.shown_db.iter())).any(|d| *d > -100.0);
    if moving {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(36));
    }
}

