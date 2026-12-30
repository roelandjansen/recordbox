//! GROOVE CIRCUIT of PERFORMANCE and DRUM CAPTURE, after rekordbox 7.2.19: what is around the panels, which are in
//! c_groove.rs. `DJDeck::setBounds` (0x1022893a8, its two layout lambdas 0x1022930dc / 0x102293768) puts each deck's
//! `GrooveCircuitView` under the deck's pads, 1 pt in from the deck's sides and 52 pt high, and
//! `PlayerPanelL::getPlayerHeight` (0x10228a2d0) makes the player 53 pt taller per row of decks.
//!
//! The capture area on the waveform: `drawDrumCaptureAreaGL` 0x102126b20.

use crate::app::*;
use crate::c_field::TextField;
use crate::groove::{self, DECKS, ROWS, SLOTS};
use crate::theme::*;
use crate::ui_kit as kit;
use eframe::egui;
use egui::{pos2, vec2, Align2, Color32, Pos2, Rect, Sense, Stroke, Ui};

/// The panel's height.
const PANEL_H: f32 = 53.0;

/// The top bar's button pressed: show or hide the panel.
pub fn toggle_panel(app: &mut App) {
    if !app.groove_available() {
        app.toast_err("GROOVE CIRCUIT needs [Preferences] > [Extensions] > [STEMS] > \"Enable the STEMS Function\" and \"Enable the GROOVE CIRCUIT Function\".");
        return;
    }
    app.prefs.groove.panel = !app.prefs.groove.panel;
    app.save_prefs();
}

/// All decks' panels (each at the bottom of its deck's rectangle), the capture area on
/// the waveforms, drops from the file manager and the preset windows. Called once per frame after the
/// decks are drawn.
pub fn row(app: &mut App, ui: &mut Ui, decks: &[Rect]) {
    if !app.groove_visible() {
        return;
    }
    for (n, dr) in decks.iter().enumerate().take(DECKS) {
        let r = Rect::from_min_max(pos2(dr.min.x, dr.max.y - PANEL_H), dr.max);
        app.gc.panel_rects[n] = Rect::from_min_max(pos2(r.min.x + 1.0, r.min.y + 1.0), pos2(r.max.x - 1.0, r.max.y));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r).id_salt(("groove", n)));
        child.set_clip_rect(r.intersect(ui.clip_rect()));
        crate::c_groove::panel(app, &mut child, r, n);
        dropped_on_slots(app, &child, r, n);
    }
    // No slot accepted the release. A later click must not replay that drag.
    if !ui.input(|i| i.pointer.primary_down()) {
        app.gc.drag_capture = None;
    }
    capture_area(app, ui);
    dropped_files(app, ui);
    dialogs(app, ui.ctx());
    if (0..DECKS).any(|d| groove::ENGINES[d].lock().as_deref().is_some_and(|e| e.sounding || e.any_played())) || app.gc.capture_on.is_some() {
        ui.ctx().request_repaint();
    }
}

/// The capture area, or a track from the browser or a deck, let go over a slot of deck `deck`.
fn dropped_on_slots(app: &mut App, ui: &Ui, panel: Rect, deck: usize) {
    let bank = app.gc.set.decks[deck].bank.min(1) as usize;
    for row in 0..ROWS {
        let r = crate::c_groove::slot_place(panel, row);
        let (over, idx) = (ui.rect_contains_pointer(r), row + ROWS * bank);
        if over && ui.input(|i| i.pointer.primary_released()) {
            if let Some(clip) = app.gc.drag_capture.take() {
                app.capture_clip(deck, idx, clip);
            }
        }
        let Some(ids) = app.drag.clone() else { continue };
        if crate::ui_feel::drop_glow(ui, egui::Id::new(("feel_tgt", r.min.x as i32, r.min.y as i32)), r, over, 0.0) {
            ui.painter().rect_stroke(r, 0.0, Stroke::new(2.0_f32, BLUE), egui::StrokeKind::Inside);
        }
        if over && ui.input(|i| i.pointer.any_released()) {
            if let Some(id) = ids.first() {
                app.groove_load_track(deck, idx, *id);
            }
        }
    }
}

/// The preset name window ("Drum Preset name") and the delete question.
fn dialogs(app: &mut App, ctx: &egui::Context) {
    if let Some((id, deck, mut name)) = app.gc.name_dialog.clone() {
        let mut done: Option<bool> = None;
        kit::dialog(ctx, "Drum Preset name").default_width(300.0).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ctx, |ui| {
            kit::apply_style(ui);
            let te = ui.add(TextField::new(&mut name).desired_width(280.0));
            if !te.has_focus() && !te.lost_focus() {
                te.request_focus();
            }
            let left = te.lost_focus();
            let (enter, escape) = ui.input(|i| (left && i.key_pressed(egui::Key::Enter), left && i.key_pressed(egui::Key::Escape)));
            match kit::dialog_buttons(ui, &["OK", "Cancel"]) {
                Some(0) => done = Some(true),
                Some(_) => done = Some(false),
                None if enter => done = Some(true),
                // (The field takes the keyboard back, so that the button never gets it.)
                None if escape => done = Some(false),
                None => {}
            }
        });
        match done {
            Some(true) => {
                match id {
                    Some(id) => app.groove_preset_rename(id, &name),
                    None => {
                        app.groove_preset_save_new(deck, &name);
                    }
                }
                app.gc.name_dialog = None;
            }
            Some(false) => app.gc.name_dialog = None,
            None => app.gc.name_dialog = Some((id, deck, name)),
        }
    }
    if let Some(id) = app.gc.confirm_delete {
        let mut done: Option<bool> = None;
        kit::dialog(ctx, "recordbox").default_width(340.0).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ctx, |ui| {
            kit::apply_style(ui);
            kit::message(ui, "Are you sure you want to delete this item?");
            match kit::dialog_buttons(ui, &["OK", "Cancel"]) {
                Some(0) => done = Some(true),
                Some(_) => done = Some(false),
                None => {}
            }
        });
        if let Some(yes) = done {
            if yes {
                app.groove_preset_delete(id);
            }
            app.gc.confirm_delete = None;
        }
    }
}

/// A file dropped from the file manager onto a slot loads there. The files are left where they are for
/// the sampler panel and the browser (which take them into the collection, as rekordbox
/// registers a dropped file before it loads it); the window is told the pointer's place only
/// with its next move, so they wait for that.
fn dropped_files(app: &mut App, ui: &mut Ui) {
    let now = ui.input(|i| i.time);
    let files: Vec<std::path::PathBuf> = ui.ctx().input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
    if !files.is_empty() {
        app.gc.dropped = Some((files, now));
    }
    let Some((files, t0)) = app.gc.dropped.clone() else { return };
    let moved = ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::PointerMoved(_))));
    if !moved && now - t0 <= 0.6 {
        ui.ctx().request_repaint();
        return;
    }
    app.gc.dropped = None;
    let Some(pp) = ui.ctx().pointer_latest_pos().filter(|_| moved) else { return };
    let hit = (0..DECKS).flat_map(|d| (0..ROWS).map(move |r| (d, r))).find(|(d, r)| app.gc.panel_rects[*d].contains(pp) && app.gc.slot_rects[*d][*r].contains(pp));
    if let Some((d, r)) = hit {
        let bank = app.gc.set.decks[d].bank.min(1) as usize;
        match crate::importer::collect_audio(&files).into_iter().find(|f| f.is_file()) {
            Some(f) => {
                let name = f.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                app.groove_load_file(d, r + ROWS * bank, f.to_string_lossy().to_string(), name, 0.0, 0.0);
            }
            None => app.toast_err("This file cannot be loaded into the DRUM SWAP SLOT."),
        }
    }
}

/// The part of the track a capture would take, shaded on the waveform of the deck DRUM
/// CAPTURE is on: #8214EB at 40 %, from the playing position.
fn capture_area(app: &mut App, ui: &mut Ui) {
    let Some(deck) = app.gc.capture_on else { return };
    let Some(selection) = app.groove_selection(deck) else { return };
    let (a, b) = (selection.start, selection.end);
    let Some((r, pos, pps)) = app.deck_of(deck).detail_map else { return };
    let x = |t: f64| r.center().x + ((t - pos) * pps) as f32;
    let clip = Rect::from_min_max(pos2(r.min.x + 28.0, r.min.y), r.max);
    let area = Rect::from_min_max(pos2(x(a), r.min.y), pos2(x(b), r.max.y)).intersect(clip);
    if area.width() > 0.0 {
        ui.painter().with_clip_rect(clip).rect_filled(area, 0.0, Color32::from_rgba_unmultiplied(0x82, 0x14, 0xEB, 102));
        // The area can be dragged onto a DRUM SWAP slot, which captures it
        // (`DrumSwapSlot::itemDroppedFromWave`).
        let resp = ui.interact(area, ui.id().with(("gc_capture_drag", deck)), Sense::drag());
        if resp.drag_started() {
            if std::env::var_os("PREPDECK_SHOT_PLAYER").is_some() {
                eprintln!("gctest: picked range {a:.9}..{b:.9}");
            }
            app.gc.drag_capture = Some(selection);
        }
    }
    if app.gc.drag_capture.is_some() {
        if let Some(pp) = ui.ctx().pointer_latest_pos() {
            let lp = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("gc_capture_ghost")));
            lp.rect_filled(Rect::from_min_size(pp + vec2(10.0, 4.0), vec2(40.0, 14.0)), 2.0, Color32::from_rgba_unmultiplied(0x82, 0x14, 0xEB, 160));
        }
        if !ui.input(|i| i.pointer.any_down() || i.pointer.any_released()) {
            app.gc.drag_capture = None;
        }
    }
}

// ------------------------------------------------------------------------------- per frame, and the scripted run

fn shot_flags() -> Vec<String> {
    std::env::var("PREPDECK_SHOT_PLAYER").map(|v| v.split(',').map(|s| s.trim().to_string()).collect()).unwrap_or_default()
}

/// Called at the start of every frame, in every mode: Groove Circuit's housekeeping, and with
/// `--screenshot` the switches for looking at the panel:
///
/// - `PREPDECK_SHOT_VIEW=perfgroove` (or `perfgroove4` for 4Deck Horizontal): PERFORMANCE
///   mode with the panel shown;
/// - `PREPDECK_SHOT_PLAYER=gchover` / `gcplay` / `gccapture`: the pointer over slot 2 of
///   deck 1; slot 1 playing; the DRUM CAPTURE page with capture on for deck 1;
/// - `PREPDECK_SHOT_PLAYER=gctest` with `PREPDECK_BENCH=<frames>` (so that deck 1 plays):
///   the scripted pointer run, which presses every control and prints the state after each
///   step (lines starting "gctest:").
pub fn frame_hook(app: &mut App, raw: &mut egui::RawInput) {
    if let Some((_, frame)) = app.screenshot.clone() {
        shot_events(app, frame, raw);
    }
    app.groove_poll();
}

/// The middle of deck 1's DRUM CAPTURE area on its waveform (for the scripted run).
fn cap_c(app: &App) -> Pos2 {
    let Some(clip) = app.groove_selection(0) else { return Pos2::ZERO };
    let (a, b) = (clip.start, clip.end);
    let Some((r, pos, pps)) = app.deck_of(0).detail_map else { return Pos2::ZERO };
    let x = |t: f64| r.center().x + ((t - pos) * pps) as f32;
    let xa = x(a).max(r.min.x + 30.0);
    let xb = x(b).min(r.max.x);
    pos2((xa + xb) / 2.0, r.center().y)
}

fn shot_events(app: &mut App, frame: u32, raw: &mut egui::RawInput) {
    let view = std::env::var("PREPDECK_SHOT_VIEW").unwrap_or_default();
    if !view.starts_with("perfgroove") {
        return;
    }
    let flags = shot_flags();
    let has = |f: &str| flags.iter().any(|x| x == f);
    let test = has("gctest");
    if frame == 0 {
        app.prefs.app_mode = 1;
        app.prefs.show_stems = true;
        app.prefs.perf_four = view == "perfgroove4";
        app.prefs.groove.enable = true;
        app.prefs.rb.groove_circuit = true;
        // (The scripted run opens the panel itself, with the top bar's button.)
        app.prefs.groove.panel = !test;
        app.prefs.perf_fx = false;
        app.prefs.perf_sampler = false;
    }
    let slot_c = |app: &App, row: usize| app.gc.slot_rects[0][row].center();
    if !test {
        // The states for the pictures.
        if frame == 100 && (has("gcplay") || has("gchover")) {
            let d = app.px.active as usize;
            if !app.player.decks[d].lock().playing {
                app.play_pause();
            }
            if !app.px.muted {
                app.toggle_mute();
            }
        }
        if frame == 104 && has("gcplay") {
            app.groove_slot_play(app.px.active as usize, 0);
        }
        if has("gchover") && frame >= 100 {
            raw.events.push(egui::Event::PointerMoved(slot_c(app, 1)));
        }
        if frame == 100 && has("gccapture") {
            app.gc.page = 2;
            app.gc.capture_len = 8;
            app.groove_capture_toggle(0);
        }
        return;
    }

    // ---- the scripted run
    const START: u32 = 150;
    const SPAN: u32 = 36;
    if frame == 130 {
        if has("gcreal") {
            // Offline only. Fail visibly if the explicitly requested test model is absent.
            let audio = app.player.decks[0].lock().audio.clone();
            let model = crate::stems::spec("htdemucs").filter(|m| crate::stems::model_ready(m));
            if let (Some(audio), Some(m)) = (audio, model) {
                match crate::stems::separate(m, &audio.samples, audio.sr, &mut |_| true) {
                    Ok(st) => {
                        eprintln!("gctest: separated {} frames with {}", st.len, m.id);
                        app.player.decks[0].lock().stems = Some(std::sync::Arc::new(st));
                    }
                    Err(e) => eprintln!("gctest: separation failed: {e}"),
                }
            } else {
                eprintln!("gctest: missing local model or audio");
            }
        } else {
            fake_stems(app, 0);
        }
    }
    if frame < START {
        return;
    }
    let i = ((frame - START) / SPAN) as usize;
    let f = (frame - START) % SPAN;
    let panel = app.gc.panel_rects[0];
    let w = panel.width().floor();
    let v9 = ((w as i32 - 377) / 3) as f32;
    let pp = |x: f32, y: f32| pos2(panel.min.x + x, panel.min.y + y);
    let play = |app: &App, row: usize| app.gc.slot_rects[0][row].min + vec2(16.0, 9.0);
    let eject = |app: &App, row: usize| app.gc.slot_rects[0][row].min + vec2(38.0, 9.0);
    let slot_knob = |app: &App, row: usize| {
        let r = app.gc.slot_rects[0][row];
        pos2(r.min.x + 46.0 + ((r.width() - 100.0) / 2.0).floor() + 9.0, r.min.y + 9.0)
    };
    let wy = crate::menus::BAR_H + 28.0;
    let top = pos2(242.0, crate::menus::BAR_H + 14.0);
    // (kind, name, from, to). Kinds: 'c' click (press on frame 3, release on 12), 'h' the same
    // with the state printed while it is held, 'd' drag, 'x' a call, 'w' wait, 'f' file drop.
    let steps: Vec<(char, &str, Pos2, Pos2)> = vec![
        ('c', "top bar: GROOVE CIRCUIT button (show the panel)", top, Pos2::ZERO),
        ('w', "wait (the factory kit is unpacked and read)", Pos2::ZERO, Pos2::ZERO),
        ('w', "wait", Pos2::ZERO, Pos2::ZERO),
        ('x', "CALL load: the deck's own track from the collection into slot A4 (what a drag from the browser does)", Pos2::ZERO, Pos2::ZERO),
        ('f', "DROP: a file from the file manager on slot A3", slot_c(app, 2), Pos2::ZERO),
        ('w', "wait (the files are read)", Pos2::ZERO, Pos2::ZERO),
        ('c', "slot A1: Play", play(app, 0), Pos2::ZERO),
        ('w', "wait (A1 plays on the deck's beat; SINGLE mutes the deck's DRUMS)", Pos2::ZERO, Pos2::ZERO),
        ('c', "slot A2: Play (SINGLE: A1 stops when A2 starts)", play(app, 1), Pos2::ZERO),
        ('w', "wait", Pos2::ZERO, Pos2::ZERO),
        ('c', "MULTI (all clips stop, the DRUMS come back)", pp(102.0, 39.0), Pos2::ZERO),
        ('c', "slot A1: Play", play(app, 0), Pos2::ZERO),
        ('c', "slot A2: Play (MULTI: both play, the DRUMS stay)", play(app, 1), Pos2::ZERO),
        ('w', "wait", Pos2::ZERO, Pos2::ZERO),
        ('c', "slot A2: Play again (stops it)", play(app, 1), Pos2::ZERO),
        ('c', "SINGLE (all clips stop)", pp(40.0, 39.0), Pos2::ZERO),
        ('c', "slot A1: Play", play(app, 0), Pos2::ZERO),
        ('w', "wait", Pos2::ZERO, Pos2::ZERO),
        ('h', "DRUM RELEASE FX held (VINYL BRAKE)", pp(3.0 * v9 + 224.0 + 36.0, 39.0), Pos2::ZERO),
        ('c', "release FX beat up", pp(3.0 * v9 + 361.0, 39.0), Pos2::ZERO),
        ('c', "release FX beat down", pp(3.0 * v9 + 329.0, 39.0), Pos2::ZERO),
        ('c', "release FX beat down", pp(3.0 * v9 + 329.0, 39.0), Pos2::ZERO),
        ('c', "release FX pull-down opened", pp(3.0 * v9 + 224.0 + 82.0, 39.0), Pos2::ZERO),
        ('c', "release FX pull-down: second item (ECHO)", pp(3.0 * v9 + 224.0 + 74.0 + 40.0, 39.0 + 9.0 + 14.0 + 24.0), Pos2::ZERO),
        ('h', "DRUM RELEASE FX held (the chosen one)", pp(3.0 * v9 + 224.0 + 36.0, 39.0), Pos2::ZERO),
        ('d', "DRUM SWAP GAIN knob up", pp(v9 + 174.0, 39.0), pp(v9 + 174.0, 39.0 - 30.0)),
        ('d', "slot A1 GAIN knob down", slot_knob(app, 0), slot_knob(app, 0) + vec2(0.0, 30.0)),
        ('c', "BANK B", pp(39.0, 13.0), Pos2::ZERO),
        ('c', "waveform column: previous page (zoom to DRUM CAPTURE)", pos2(11.0, wy + 7.0), Pos2::ZERO),
        ('c', "DRUM CAPTURE length (4 -> 8)", pos2(11.0, wy + 71.0), Pos2::ZERO),
        ('c', "DRUM CAPTURE length (8 -> 16)", pos2(11.0, wy + 71.0), Pos2::ZERO),
        ('c', "DRUM CAPTURE length (16 -> 32)", pos2(11.0, wy + 71.0), Pos2::ZERO),
        ('c', "DRUM CAPTURE length (32 -> 4)", pos2(11.0, wy + 71.0), Pos2::ZERO),
        ('c', "DRUM CAPTURE on for deck 1", pos2(11.0, wy + 35.0), Pos2::ZERO),
        ('c', "slot B1 pressed: 4 beats of the DRUMS part are captured into it", slot_c(app, 0), Pos2::ZERO),
        ('c', "slot B1: Play (the captured loop)", play(app, 0), Pos2::ZERO),
        ('w', "wait", Pos2::ZERO, Pos2::ZERO),
        ('c', "slot B1: Eject while it plays (Eject Lock)", eject(app, 0), Pos2::ZERO),
        ('c', "slot B1: Play again (stops it)", play(app, 0), Pos2::ZERO),
        ('c', "slot B1: Eject", eject(app, 0), Pos2::ZERO),
        ('c', "DRUM CAPTURE on for deck 1 (for the drag)", pos2(11.0, wy + 35.0), Pos2::ZERO),
        ('d', "drag the DRUM CAPTURE area from deck 1's waveform onto slot B3 (it captures there)", cap_c(app), slot_c(app, 2)),
        ('w', "wait (the captured file is read)", Pos2::ZERO, Pos2::ZERO),
        ('x', "CALL capture: Original track, 8 beats, into slot B2", Pos2::ZERO, Pos2::ZERO),
        ('c', "BANK A", pp(19.0, 13.0), Pos2::ZERO),
        ('x', "CALL preset: Save as New Preset \"Set one\", then eject A2 and load the preset back", Pos2::ZERO, Pos2::ZERO),
        ('c', "Save Drum Preset menu opened", pp(2.0 * v9 + 215.0, 39.0), Pos2::ZERO),
        ('c', "(menu closed by a click on the panel)", pp(v9 + 140.0, 26.0), Pos2::ZERO),
        ('c', "slot A1: Play", play(app, 0), Pos2::ZERO),
        ('w', "wait", Pos2::ZERO, Pos2::ZERO),
        ('x', "CALL deck: pause deck 1 (its clips stop)", Pos2::ZERO, Pos2::ZERO),
        ('c', "slot A1: Play on the stopped deck (rekordbox: plays at once, unsynced)", play(app, 0), Pos2::ZERO),
        ('w', "wait (A1 sounds while the deck stands)", Pos2::ZERO, Pos2::ZERO),
        ('x', "CALL deck: play deck 1", Pos2::ZERO, Pos2::ZERO),
        ('w', "wait (A1 goes on when the deck starts)", Pos2::ZERO, Pos2::ZERO),
        ('c', "slot A1: Play", play(app, 0), Pos2::ZERO),
        ('w', "wait", Pos2::ZERO, Pos2::ZERO),
        ('c', "top bar: GROOVE CIRCUIT button (hide the panel: everything stops)", top, Pos2::ZERO),
        ('c', "top bar: GROOVE CIRCUIT button (show it again for the picture)", top, Pos2::ZERO),
    ];
    let Some((kind, name, a, b)) = steps.get(i).copied() else { return };
    let button = |pos: Pos2, pressed: bool| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    if i == 1 && f == 30 {
        // Without the factory kit the first slots have the track of the deck.
        if let Some(id) = app.deck_of(0).track {
            for slot in (0..2).filter(|s| app.groove_slot(0, *s).is_none()).collect::<Vec<_>>() {
                app.groove_load_track(0, slot, id);
            }
        }
    }
    match kind {
        'w' => {
            // (About 0.6 s, so that what plays in real time gets somewhere.)
            std::thread::sleep(std::time::Duration::from_millis(16));
            if f == 0 {
                raw.events.push(egui::Event::PointerMoved(pos2(900.0, 500.0)));
            }
        }
        'x' => {
            if f == 3 {
                if name.starts_with("CALL load") {
                    if let Some(id) = app.deck_of(0).track {
                        app.groove_load_track(0, 3, id);
                    }
                } else if name.starts_with("CALL capture") {
                    app.prefs.groove.capture_stem = 2;
                    app.gc.capture_len = 8;
                    app.gc.capture_on = Some(0);
                    let ok = app.groove_capture(0, 5);
                    app.prefs.groove.capture_stem = 1;
                    app.gc.capture_len = 4;
                    eprintln!("gctest:   capture of the original track returned {ok}");
                } else if name.starts_with("CALL preset") {
                    let id = app.groove_preset_save_new(0, "Set one");
                    app.groove_eject(0, 1, true);
                    eprintln!("gctest:   saved preset {:?}; A2 ejected: {}", id.is_some(), app.groove_slot(0, 1).is_none());
                    if let Some(id) = id {
                        app.groove_preset_load(0, id);
                    }
                } else if name.starts_with("CALL deck") {
                    app.with_deck(0, |a| a.play_pause());
                }
            }
        }
        'f' => match f {
            3 => {
                // A factory sample as the dropped file (it is not in the collection), or without it the track of deck 1.
                let f = groove::factory_dir().join("4-Floor Breaks Kit").join("Techno1.wav");
                let own = || app.deck_of(0).track.and_then(|id| app.track(id)).map(|t| t.path.clone().into());
                let f = if f.is_file() { f } else { own().unwrap_or(f) };
                raw.dropped_files.push(egui::DroppedFile { path: Some(f), ..Default::default() });
            }
            5 => raw.events.push(egui::Event::PointerMoved(a)),
            _ => {}
        },
        _ => match f {
            0 => raw.events.push(egui::Event::PointerMoved(a)),
            3 => raw.events.push(button(a, true)),
            4..=11 if kind == 'd' => {
                let k = (f - 3) as f32 / 8.0;
                raw.events.push(egui::Event::PointerMoved(a + (b - a) * k));
            }
            12 => raw.events.push(button(if kind == 'd' { b } else { a }, false)),
            _ => {}
        },
    }
    if kind == 'h' && f == 11 {
        eprintln!("gctest: {name} (while held): {}", state_line(app));
    }
    if f == 30 {
        eprintln!("gctest: {name}: {}", state_line(app));
    }
    if i + 1 == steps.len() && f == 31 {
        eprintln!("gctest: done ({} steps)", steps.len());
    }
}

/// For the scripted run: give deck `d` a DRUMS part without running the separation model
/// (the first 90 s of the track at half level as DRUMS; the other parts silent), so that the
/// run does not depend on the model being downloaded.
fn fake_stems(app: &mut App, d: usize) {
    let Some(audio) = app.player.decks[d].lock().audio.clone() else { return };
    let sr = crate::stems::htdemucs::SAMPLE_RATE as f64;
    let len = ((audio.duration().min(90.0)) * sr) as usize;
    if len < 4 {
        return;
    }
    let mut data = vec![0.0f32; len * 8];
    let frames = audio.frames();
    for i in 0..len {
        let j = ((i as f64 * audio.sr as f64 / sr) as usize).min(frames - 1);
        data[i] = audio.samples[j * 2] * 0.5;
        data[len + i] = audio.samples[j * 2 + 1] * 0.5;
    }
    app.player.decks[d].lock().stems = Some(std::sync::Arc::new(crate::stems::Stems { len, data }));
    eprintln!("gctest: deck {} given a stand-in DRUMS part ({} s) for the run", d + 1, len as f64 / sr);
}

/// Deck 1's Groove Circuit in one line.
fn state_line(app: &App) -> String {
    let d = 0usize;
    let set = &app.gc.set.decks[d];
    let names: Vec<String> = (0..SLOTS)
        .filter_map(|i| app.groove_slot(d, i).map(|s| format!("{}{}={}({:.0}bpm,{}b{}{})", if i < 4 { 'A' } else { 'B' }, i % 4 + 1, s.name, s.bpm, groove::loop_beats(s.length.max(0) as usize, s.samplingrate, s.bpm), if s.gain != 50.0 { format!(",gain{}", s.gain) } else { String::new() }, if app.groove_ready(d, i) { "" } else { ",reading" })))
        .collect();
    let (rows, cut, fx): (Vec<String>, bool, bool) = match groove::ENGINES[d].lock().as_deref() {
        Some(e) => (
            (0..ROWS)
                .filter_map(|r| {
                    let st = e.row_state(r);
                    match (st.playing, st.pending) {
                        (Some(b), _) => Some(format!("{}{} playing {:.0}%", if b == 0 { 'A' } else { 'B' }, r + 1, st.progress * 100.0)),
                        (None, Some(b)) => Some(format!("{}{} waiting for the beat", if b == 0 { 'A' } else { 'B' }, r + 1)),
                        _ => None,
                    }
                })
                .collect(),
            e.cut,
            e.fx_active(),
        ),
        None => (vec![], false, false),
    };
    let (playing, drums_on, stems) = {
        let s = app.player.decks[d].lock();
        (s.playing, s.stem_on[0], s.stems.is_some())
    };
    format!(
        "panel {} | deck playing {playing} stems {stems} DRUMS {} (auto-mute {}) engine cuts drums {cut} | {} bank {} | slots [{}] | rows [{}] | GAIN {} | RFX {} {} held {} active {fx} | capture {:?} len {} page {} | presets {:?} | toasts {:?}",
        if app.groove_visible() { "shown" } else { "hidden" },
        if drums_on { "on" } else { "MUTED" },
        app.gc.auto[d].on,
        if set.multi { "MULTI" } else { "SINGLE" },
        if set.bank == 0 { 'A' } else { 'B' },
        names.join(", "),
        rows.join(", "),
        app.gc.gain[d],
        groove::RFX_NAMES[set.fx_type.min(2) as usize],
        groove::beat_text(set.fx_beats[set.fx_type.min(2) as usize]),
        app.gc.rfx_held[d],
        app.gc.capture_on,
        app.gc.capture_len,
        app.gc.page,
        app.gc.set.presets.iter().map(|p| (p.name.clone(), p.tracks.iter().filter(|t| t.is_some()).count())).collect::<Vec<_>>(),
        app.toasts.iter().map(|t| t.text.clone()).collect::<Vec<_>>(),
    )
}
