//! PERFORMANCE mode, 2Deck Horizontal: the two enlarged waveforms stacked along the top, deck 1
//! on the left and deck 2 on the right with the mixer between them, and the mixer's
//! headphones / crossfader row along the bottom.
//!
//! Geometry is measured on rekordbox 7.2.19 at 1512 pt (`rekordbox-reference/performance/01`,
//! `stems/14` and `30`) and from its layout code (`checks/re-7.2.19/performance-decks.md`:
//! platter panel, button and font sizes). Positions below are in points from the top-left of
//! the player area (just under the 28 pt top bar).

use crate::wake::Again as _;
use crate::input::Seen as _;
use crate::keep::Keep as _;
use crate::app::*;
use crate::c_draw::Draw;
use crate::theme::*;
use crate::ui_perf_layouts as lay;

use crate::gui::{pos2, vec2, Rect};
use crate::ui::Ui;
#[cfg(test)]
use crate::gui::{Color32, Pos2};
#[cfg(test)]
use crate::gui::Sense;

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
    p.fill(full, 0.0, BG);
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
        crate::c_mix_link::strip(app, ui, Rect::from_min_size(pos2(l, t), vec2(full.width(), mpl_h)));
        Vec::new()
    } else {
        lay::waves_h(app, ui, &fr)
    };

    // ---- decks
    let mut rects = [Rect::NOTHING; 4];
    for n in 0..count {
        let whole = fr.decks[n as usize];
        rects[n as usize] = whole;
        // (The GROOVE CIRCUIT panel takes the last rows of the deck's rectangle.)
        let dr = Rect::from_min_max(whole.min, pos2(whole.max.x, whole.max.y - lay::groove_row(app)));
        let mut child = ui.new_child(crate::gui::UiBuilder::new().max_rect(dr).id_salt(("perfdeck", n)));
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
        crate::c_sampler::panel(app, ui, Rect::from_min_max(pos2(l, full.max.y - sampler_h), full.max));
    }

    // The deck that was pressed becomes the active one (keyboard shortcuts follow it); the
    // meters are read and the screen keeps repainting while something moves.
    lay::finish(app, ui, full, &rects[..count as usize], &lanes);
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
    p.fill(at(0.0, 0.0, w, info_h), 0.0, PANEL);
    // ---- overview (the whole track), laid out before the header's buttons so that they win
    // the click where its top reaches under them.
    crate::c_overview::deck(app, ui, r.min, w, &g, pos);
    if dk == lay::Dk::Browse {
        // (Browse: the header's grey closes the box at the bottom.)
        p.fill(at(0.0, info_h + 3.0, w, 1.0), 0.0, PANEL);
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
    p.fill(Rect::from_min_size(pos2(x0, ly), vec2(w, g.lower_h)), 0.0, PANEL);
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
        crate::c_perf_grid::show(app, ui, mcp, right, dk);
    } else {
        pads(app, ui, lo.pads.translate(o.to_vec2()), n, c4);
        crate::c_platter::loop_box(app, ui, o + lo.loop_o.to_vec2(), n);
    }
    crate::c_platter::show(app, ui, o + lo.panel_o.to_vec2(), n, dk, is_active);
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
    let dk = lay::dk(c4);
    let form = crate::c_play_pads::Form::of(dk);
    match app.px.pad_mode[n as usize] {
        1 => crate::c_perf_deck::pads(app, ui, r, dk),
        crate::ui_padfx::PAD_FX => {
            // Beside the button for the modes.
            let (y, h) = if dk == lay::Dk::V2 { (164.5, 17.0) } else if c4 { (81.0, 15.0) } else { (91.5, 17.0) };
            let x = if n % 2 == 0 { r.min.x + 76.0 } else { r.max.x - 76.0 - 126.0 };
            crate::c_play_pads::pad_fx(app, ui, r, Rect::from_min_size(pos2(x, r.min.y + y), vec2(126.0, h)), n, form);
        }
        PAD_SAMPLER => crate::c_play_pads::sampler(app, ui, r, n, form),
        PAD_SEQ_CALL => crate::c_play_pads::sequence_call(app, ui, r, form),
        _ => {}
    }
    crate::ui_pads::pull_down(app, ui, r, n, c4);
}

#[cfg(test)]
/// A rotary knob 24 pt across: drag up or down to turn (a full sweep over 150 pt), double
/// click for `reset`. Returns the new value when it changed.
pub(crate) fn knob(ui: &mut Ui, c: Pos2, id: impl std::hash::Hash, value: f32, reset: f32, colour: Color32) -> Option<f32> {
    let p = ui.painter().clone();
    let r = Rect::from_center_size(c, vec2(24.0, 24.0));
    let resp = crate::c_react::at(ui, r, ui.id().with(id), Sense::click_and_drag());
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
    let now = ui.seen(|i| i.time);
    let key = crate::gui::Id::new("perf_meter_time");
    let last = ui.ctx().kept(|d| d.get::<f64>(key)).unwrap_or(0.0);
    let dt = (now - last) as f32;
    if dt < 0.036 {
        return;
    }
    ui.ctx().kept(|d| d.set(key, now));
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
        ui.ctx().again_after(std::time::Duration::from_millis(36));
    }
}

