//! The row at the top of the window, from the C library (c/ui/header.h). Here is only what it tells, what its buttons
//! do, and the two lists.

use crate::app::App;
use crate::c_controls::Area;
use crate::c_bar::Bars;
use crate::c_menu::Items;
use crate::c_panel::{show, Controls, Pictures, RawPanel};
use crate::c_tip::Tips;
use crate::theme::{is_light, WHITE};
use crate::ui_browser::dropdown;
use crate::ui_perf_layouts as lay;
use eframe::egui::{pos2, vec2, Id, Rect, Response, TextureId, Ui};
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

const EXPORT: u32 = 0;
const PERFORMANCE: u32 = 1;
const EDIT: u32 = 2;

// The controls.
const MODE: u32 = 1;
const LAYOUT: u32 = 2;
const RECORDER: u32 = 3;
const NEW: u32 = 4;
const SAVE: u32 = 5;
const RENDER: u32 = 6;
const PAD: u32 = 8;
const MIDI: u32 = 9;
const ABOUT: u32 = 10;
const PREFERENCES: u32 = 11;
const PANEL: u32 = 14;

// The panels.
const FX: u32 = 0;
const MIX_POINT: u32 = 1;
const SAMPLER: u32 = 2;
const MIXER: u32 = 3;
const REC: u32 = 4;
const GROOVE: u32 = 5;
const PANELS: usize = 6;

const EDIT_BUTTONS: [(&str, &str, f32, f32, f32); 3] = [("new", "edit/newProject.svg", 0.0, 15.0, 17.0), ("save", "edit/saveProject.svg", 35.0, 13.0, 14.0), ("render", "edit/renderAudio.svg", 68.0, 19.0, 14.0)];

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct RawTile {
    kind: u32,
    picture: u32,
    lit: bool,
    there: bool,
    dim: bool,
}

#[repr(C)]
struct RawHeader {
    mode: u32,
    layout: u32,
    layout_picture: u32,
    about_picture: u32,
    edit_pictures: [u32; 3],
    tiles: [RawTile; PANELS],
    tile_count: u32,
    recorder: bool,
    project: bool,
    pad_editor: bool,
    midi: bool,
    midi_window: bool,
    volume: f32,
    levels: [f32; 2],
    dropouts: f32,
    tips: bool,
    clock: *const u8,
    clock_length: usize,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
struct Use {
    clicked: u32,
    volume: f32,
}

extern "C" {
    fn header_show(p: *mut RawPanel, r: Area, h: *const RawHeader) -> Use;
}

#[derive(Default)]
struct Tile {
    kind: u32,
    picture: Option<TextureId>,
    lit: bool,
    there: bool,
    dim: bool,
}

#[derive(Default)]
struct Header {
    mode: u32,
    layout: u32,
    layout_picture: Option<TextureId>,
    about_picture: Option<TextureId>,
    edit_pictures: [Option<TextureId>; 3],
    tiles: Vec<Tile>,
    recorder: bool,
    project: bool,
    pad_editor: bool,
    /// Whether a controller is connected.
    midi: bool,
    midi_window: bool,
    volume: f32,
    levels: [f32; 2],
    dropouts: f32,
    tips: bool,
    clock: String,
}

impl Header {
    fn show(&self, ui: &Ui) -> (Use, Controls) {
        let mut pictures = Pictures::default();
        let mut tiles = [RawTile::default(); PANELS];
        for (raw, t) in tiles.iter_mut().zip(&self.tiles) {
            *raw = RawTile { kind: t.kind, picture: pictures.add(t.picture), lit: t.lit, there: t.there, dim: t.dim };
        }
        let raw = RawHeader {
            mode: self.mode,
            layout: self.layout,
            layout_picture: pictures.add(self.layout_picture),
            about_picture: pictures.add(self.about_picture),
            edit_pictures: self.edit_pictures.map(|p| pictures.add(p)),
            tiles,
            tile_count: self.tiles.len().min(PANELS) as u32,
            recorder: self.recorder,
            project: self.project,
            pad_editor: self.pad_editor,
            midi: self.midi,
            midi_window: self.midi_window,
            volume: self.volume,
            levels: self.levels,
            dropouts: self.dropouts,
            tips: self.tips,
            clock: self.clock.as_ptr(),
            clock_length: self.clock.len(),
        };
        // SAFETY: the clock lives until it returns.
        show(ui, &pictures, |p, r| unsafe { header_show(p, r, &raw) })
    }
}

/// How many of the last second's audio blocks had to wait for the interface or were dropped, from 0 to 1; a dropped
/// one counts ten times.
fn dropouts(ui: &Ui) -> f32 {
    let now = ui.input(|i| i.time);
    let key = Id::new("audio_dropouts");
    let (t0, waited0, dropped0, shown): (f64, u64, u64, f32) = ui.data(|d| d.get_temp(key)).unwrap_or((now, 0, 0, 0.0));
    let (waited, dropped) = (crate::audio::AUDIO_CONTENDED.load(Relaxed), crate::audio::AUDIO_DROPPED.load(Relaxed));
    if now - t0 < 1.0 {
        if waited0 == 0 && dropped0 == 0 && waited + dropped > 0 {
            ui.data_mut(|d| d.insert_temp(key, (now, waited, dropped, 0.0f32)));
        }
        return shown;
    }
    // About 86 blocks a second at 512 frames and 44.1 kHz.
    let v = ((waited.saturating_sub(waited0) as f32 + 10.0 * dropped.saturating_sub(dropped0) as f32) / (86.0 * (now - t0) as f32)).clamp(0.0, 1.0);
    ui.data_mut(|d| d.insert_temp(key, (now, waited, dropped, v)));
    v
}

/// PREPDECK_SHOT_CLOCK=H:MM stops it, so that screenshots can be compared.
fn clock() -> String {
    static FIXED: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    FIXED.get_or_init(|| std::env::var("PREPDECK_SHOT_CLOCK").ok()).clone().unwrap_or_else(|| chrono::Local::now().format("%-H:%M").to_string())
}

/// The tiles in the order of rekordbox; GROOVE CIRCUIT only while it is enabled.
fn tiles(app: &mut App, ui: &Ui) -> Vec<Tile> {
    let picture = |name: &str, lit: bool| {
        let mut file = format!("globalsection/glb_{name}_{}.svg", if lit { "ON" } else { "OFF" });
        // The Light appearance has other grays in the tile of what is off.
        if !lit && is_light() {
            file.push_str("#swap:282828>C8C8C8,FFFFFF>000000");
        }
        lay::skin(ui.ctx(), &file).map(|t| t.id())
    };
    let mut tiles = vec![];
    for (kind, name, lit) in [
        (FX, "FX", app.prefs.perf_fx),
        (GROOVE, "", app.groove_visible()),
        (MIX_POINT, "mix_point_link", crate::app_hooks::mpl_shown(app)),
        (SAMPLER, "sampler", app.prefs.perf_sampler),
        (MIXER, "mixer", lay::mixer_shown(app)),
        (REC, "rec", app.prefs.rec.panel),
    ] {
        if kind == GROOVE {
            if app.prefs.groove.enable {
                tiles.push(Tile { kind, picture: None, lit, there: true, dim: false });
            }
            continue;
        }
        let there = lay::panel_enabled(app, kind as usize);
        let dim = kind == MIX_POINT && !crate::app_hooks::mpl_available(app);
        tiles.push(Tile { kind, picture: picture(name, lit && there), lit, there, dim });
    }
    tiles
}

/// The louder of what the players and the editor play. (The editor's is taken, so that it falls back.)
fn edit_levels(app: &App) -> [f32; 2] {
    let peak = std::mem::take(&mut crate::edit_audio::EDIT.lock().peak);
    [0, 1].map(|c| app.px.master_db[c].max(20.0 * peak[c].max(1e-6).log10()))
}

fn toggle_panel(app: &mut App, kind: u32) {
    match kind {
        FX => {
            app.prefs.perf_fx = !app.prefs.perf_fx;
            app.save_prefs();
        }
        MIX_POINT => crate::app_hooks::toggle_mpl(app),
        SAMPLER => {
            app.prefs.perf_sampler = !app.prefs.perf_sampler;
            app.save_prefs();
        }
        MIXER => lay::toggle_mixer(app),
        REC => app.rec_toggle_panel(),
        _ => crate::ui_groove::toggle_panel(app),
    }
}

fn mode_list(app: &mut App, ui: &mut Ui, button: &Response) {
    dropdown(ui, button, "modepop", |ui| {
        for (i, name) in ["EXPORT", "PERFORMANCE"].iter().enumerate() {
            if ui.item_on(app.prefs.app_mode == i as u8, *name).clicked() {
                crate::prefs_shell::request_mode(app, i as u8);
                crate::c_list::close(ui.ctx());
            }
        }
        ui.item_on_if(false, false, "LIGHTING").tip_disabled("Not built in recordbox yet.");
        if ui.item_on(crate::ui_edit::is_edit(app), "EDIT").clicked() {
            app.set_app_mode(crate::ui_edit::MODE_EDIT);
            crate::c_list::close(ui.ctx());
        }
    });
}

/// The layouts of the player in EXPORT, each with its mark; the last is only the browser.
fn layout_list(app: &mut App, ui: &mut Ui, button: &Response) {
    dropdown(ui, button, "layout", |ui| {
        let now = app.player_layout();
        for (i, name) in ["1 Player", "2 Players", "Dual Player", "Simple Player", "Full Browser"].iter().enumerate() {
            let item = ui.item_on(now == i as u8, format!("        {name}"));
            crate::c_marks::layout(ui.painter(), pos2(item.rect.min.x + 15.0, item.rect.center().y), i as u8, WHITE.c());
            if item.clicked() {
                app.set_player_layout(i as u8);
                crate::c_list::close(ui.ctx());
            }
        }
    });
}

/// Those of PERFORMANCE.
fn decks_list(app: &mut App, ui: &mut Ui, button: &Response) {
    let row = lay::layout(app).row();
    dropdown(ui, button, "perflayoutpop", |ui| {
        for (i, name) in lay::LAYOUT_NAMES.iter().enumerate() {
            let item = ui.item_on(row == i, format!("        {name}"));
            let at = pos2(item.rect.min.x + 15.0, item.rect.center().y);
            if !lay::skin_at(ui.painter(), lay::LAYOUT_MARKS[i], Rect::from_center_size(at, vec2(18.0, 18.0)), WHITE.c()) {
                crate::c_marks::decks(ui.painter(), at, i, WHITE.c());
            }
            if item.clicked() {
                lay::set_row(app, i);
                crate::c_list::close(ui.ctx());
            }
        }
        ui.line();
        // (rekordbox has this in its View menu.)
        let hidden = app.prefs.perf_lay.hide_platter;
        if ui.item_on(hidden, "        Show / Hide Pad and Platter").clicked() {
            app.prefs.perf_lay.hide_platter = !hidden;
            app.poll_decks();
            app.save_prefs();
            crate::c_list::close(ui.ctx());
        }
    });
}

/// Where the scripted runs find the buttons.
fn tell_places(app: &mut App, ui: &Ui, controls: &Controls) {
    if let Some(r) = controls.get(PANEL + MIX_POINT) {
        app.mixx.mpl.ui.rects.retain(|x| x.0 != "panel");
        app.mixx.mpl.ui.rects.push(("panel".into(), r.rect));
    }
    if let Some(r) = controls.get(MIDI) {
        app.midi.win.at.insert("MIDI".into(), r.rect.center());
    }
    if controls.get(NEW).is_some() {
        for (name, _, x, w, h) in EDIT_BUTTONS {
            app.edit.map.rects.insert(name.into(), Rect::from_min_size(ui.max_rect().min + vec2(165.0 + x, 7.0), vec2(w, h)));
        }
    }
}

pub fn header(app: &mut App, ui: &mut Ui) {
    let mode = if app.performance() { PERFORMANCE } else if crate::ui_edit::is_edit(app) { EDIT } else { EXPORT };
    let midi = app.midi.connected();
    // Without a controller its window closes, as in rekordbox.
    if mode == PERFORMANCE && !midi && app.midi.win.open {
        crate::ui_midi::close(app);
    }
    let decks = lay::layout(app).row();
    let volume = app.player.state.lock().volume;
    let mut h = Header {
        mode,
        layout: if mode == PERFORMANCE { decks as u32 } else { app.player_layout() as u32 },
        about_picture: lay::skin(ui.ctx(), "globalArea_header_info.svg").map(|t| t.id()),
        recorder: app.prefs.rec.panel_export,
        project: app.edit.project.is_some(),
        pad_editor: app.pads.editor_open,
        midi,
        midi_window: app.midi.win.open,
        volume,
        levels: app.px.master_db,
        dropouts: dropouts(ui),
        tips: app.prefs.tooltips,
        clock: clock(),
        ..Default::default()
    };
    if mode == PERFORMANCE {
        h.layout_picture = lay::skin(ui.ctx(), lay::LAYOUT_MARKS[decks]).map(|t| t.id());
        h.tiles = tiles(app, ui);
    }
    if mode == EDIT {
        h.edit_pictures = EDIT_BUTTONS.map(|b| crate::ui_edit_view::skin(app, b.1).map(|t| t.id()));
        h.levels = edit_levels(app);
        if app.analysis_total > 0 || app.edit.job.is_some() || app.edit.loading.is_some() || app.importing.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        }
    }
    let (done, controls) = h.show(ui);
    tell_places(app, ui, &controls);
    if done.volume != volume {
        app.player.state.lock().volume = done.volume;
    }
    match done.clicked {
        RECORDER => app.rec_toggle_panel(),
        NEW => app.edit.queue.push(crate::ui_edit::Cmd::NewProject),
        SAVE => app.edit.queue.push(crate::ui_edit::Cmd::Save),
        RENDER => app.edit.queue.push(crate::ui_edit::Cmd::Render),
        PAD => app.pads.editor_open = !app.pads.editor_open,
        MIDI if app.midi.win.open => crate::ui_midi::close(app),
        MIDI => app.midi.win.open = true,
        ABOUT => app.dialogs.about = true,
        PREFERENCES => app.dialogs.prefs_open = true,
        n if n >= PANEL => toggle_panel(app, n - PANEL),
        _ => {}
    }
    if let Some(button) = controls.get(MODE) {
        mode_list(app, ui, button);
    }
    if let Some(button) = controls.get(LAYOUT) {
        if mode == PERFORMANCE {
            decks_list(app, ui, button);
        } else {
            layout_list(app, ui, button);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_button::tests::{missing, shapes};
    use crate::c_marks;
    use crate::c_text::Texts;
    use crate::theme::{bold, caps, gy, hex, BLUE, BTN, HEADER};
    use crate::ui_feel::{face, hl, hover_fill};
    use eframe::egui::{self, Align2, Context, Event, Modifiers, PointerButton, Pos2, RawInput, Sense, Stroke, ViewportId, ViewportInfo};
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    fn arial_b(height: f32) -> egui::FontId {
        caps(height / 1.1172)
    }

    /// As it was drawn before. (c_marks.rs compares the signs themselves.)
    fn old(h: &Header, ui: &Ui) -> Use {
        let (r, p) = (ui.max_rect(), ui.painter());
        let (rx, ty) = (r.max.x, r.min.y);
        let mut done = Use { clicked: 0, volume: h.volume };
        let mut button = |rect: Rect, id: u32| {
            let resp = ui.interact(rect, ui.id().with(("old", id)), Sense::click());
            if resp.clicked() {
                done.clicked = id;
            }
            resp
        };
        let at = |x: f32, y: f32| pos2(r.min.x + x, r.min.y + y);
        p.rect_filled(r, 0.0, HEADER);
        p.write(at(16.0, 14.0), Align2::LEFT_CENTER, ["EXPORT", "PERFORMANCE", "EDIT"][h.mode as usize], caps(10.3), WHITE.c());
        c_marks::arrow_down(p, at(115.75, 14.5), 1.0, WHITE.c());
        button(Rect::from_min_max(at(8.0, 0.0), pos2(r.min.x + 124.0, r.max.y)), MODE);
        if h.mode != EDIT {
            let b = Rect::from_min_size(at(130.0, 3.0), vec2(50.0, 22.0));
            if let Some(c) = hover_fill(&button(b, LAYOUT), gy(0x1E1E1E)) {
                p.rect_filled(b, 2.0, c);
            }
            if h.mode == EXPORT {
                c_marks::layout(p, at(145.0, 14.0), h.layout as u8, WHITE.c());
            } else {
                c_marks::decks(p, at(145.0, 14.0), h.layout as usize, WHITE.c());
            }
            c_marks::arrow_down(p, at(170.75, 14.5), 1.0, WHITE.c());
        }
        if h.mode == EXPORT {
            let b = Rect::from_min_size(at(310.0, 4.0), vec2(20.0, 20.0));
            let rec = button(b, RECORDER);
            p.rect_filled(b, 2.0, if h.recorder { BLUE.c() } else { hl(&rec, BTN.c(), gy(0x323232)) });
            p.circle_stroke(b.center(), 6.0, Stroke::new(1.0_f32, WHITE.c()));
            p.circle_filled(b.center(), 3.5, WHITE.c());
        }
        if h.mode == EDIT {
            for (i, (_, _, x, w, high)) in EDIT_BUTTONS.into_iter().enumerate() {
                let b = Rect::from_min_size(at(165.0 + x, 7.0), vec2(w, high));
                let gray = hex(0x969696);
                let c = if h.project { face(&button(b.expand(3.0), NEW + i as u32), gray, hex(0xAFAFAF), hex(0x7D7D7D)) } else { gray.gamma_multiply(0.4) };
                p.rect_stroke(b, 1.0, Stroke::new(1.2_f32, c), egui::StrokeKind::Inside);
            }
        }
        if h.mode == PERFORMANCE {
            let mut last_right = r.min.x + 195.0;
            for (i, t) in h.tiles.iter().enumerate() {
                let b = Rect::from_min_size(at(195.0 + 37.0 * i as f32, 4.0), vec2(20.0, 20.0));
                last_right = b.max.x;
                button(b, PANEL + t.kind);
                let c = if t.lit { BLUE } else { BTN };
                p.rect_filled(b, 2.0, c);
                if !t.there {
                    p.rect_filled(b, 2.0, HEADER.gamma_multiply(0.7));
                }
                let c = if !t.there || t.dim { crate::theme::OFF.c() } else if t.lit { crate::theme::ON_ACCENT.c() } else { WHITE.c() };
                let line = |x0, y0, x1, y1, width: f32| p.line_segment([b.min + vec2(x0, y0), b.min + vec2(x1, y1)], Stroke::new(width, c));
                let block = |x, y, w, h| p.rect_filled(Rect::from_min_size(b.min + vec2(x, y), vec2(w, h)), 0.0, c);
                match t.kind {
                    FX => {
                        p.write(b.center(), Align2::CENTER_CENTER, "FX", arial_b(10.0), c);
                    }
                    MIX_POINT => c_marks::link(p, b.center(), c),
                    SAMPLER => (0..9).for_each(|i| {
                        block(4.0 + 4.5 * (i % 3) as f32, 4.0 + 4.5 * (i / 3) as f32, 3.0, 3.0);
                    }),
                    MIXER => (0..3).for_each(|i| {
                        let x = 5.0 + 5.0 * i as f32;
                        line(x, 4.0, x, 16.0, 1.0);
                        block(x - 2.0, if i == 1 { 11.0 } else { 6.0 }, 4.0, 3.0);
                    }),
                    REC => c_marks::record(p, b.center(), c),
                    _ => {
                        line(4.0, 6.0, 15.0, 14.0, 2.0);
                        line(4.0, 14.0, 15.0, 6.0, 2.0);
                    }
                }
            }
            let b = Rect::from_min_size(pos2(last_right + 35.0, ty + 4.0), vec2(40.0, 19.0));
            p.write(pos2(b.center().x + 0.25, ty + 11.0), Align2::CENTER_CENTER, "LINK", arial_b(14.0), WHITE.c());
            p.rect_filled(Rect::from_min_size(pos2(b.min.x, ty + 20.0), vec2(40.0, 2.0)), 0.0, gy(0x292929));
            let pad = button(Rect::from_center_size(pos2(rx - 482.0, ty + 16.0), vec2(30.0, 16.0)), PAD);
            p.write(pos2(rx - 482.0, ty + 15.75), Align2::CENTER_CENTER, "PAD", arial_b(12.0), if h.pad_editor { WHITE.c() } else { hl(&pad, gy(0x343434), gy(0x8C8C8C)) });
            let b = Rect::from_min_size(pos2(rx - 457.0, ty + 8.0), vec2(30.0, 16.0));
            let c = if !h.midi {
                gy(0x363636)
            } else {
                let midi = button(b.expand2(vec2(2.0, 4.0)), MIDI);
                if h.midi_window { BLUE.c() } else { hl(&midi, gy(0xE6E6E6), WHITE.c()) }
            };
            p.write(b.center() + vec2(0.0, 0.5), Align2::CENTER_CENTER, "MIDI", caps(10.7), c);
        }
        let b = Rect::from_min_size(pos2(rx - 404.0, ty + 9.0), vec2(12.0, 14.0));
        button(b.expand(5.0), ABOUT);
        p.circle_filled(b.center(), 7.0, WHITE);
        p.write(b.center(), Align2::CENTER_CENTER, "i", bold(10.0), HEADER.c());
        let b = Rect::from_center_size(pos2(rx - 261.0, ty + 13.0), vec2(14.0, 14.0));
        button(b.expand(4.0), PREFERENCES);
        c_marks::gear(p, b.center(), 1.0, WHITE.c(), HEADER.c());
        let at = pos2(rx - 223.25, ty + 13.75);
        let b = Rect::from_center_size(at, vec2(22.0, 22.0));
        let knob = ui.interact(b, ui.id().with("perfvol"), Sense::click_and_drag());
        if knob.double_clicked() {
            done.volume = 1.0;
        } else if knob.dragged() && knob.drag_delta().y != 0.0 {
            done.volume = (done.volume - knob.drag_delta().y / 100.0).clamp(0.0, 1.0);
        } else if let Some(at) = knob.interact_pointer_pos().filter(|_| knob.clicked()) {
            done.volume = ((at.x - b.min.x) / b.width()).clamp(0.0, 1.0);
        }
        c_marks::knob(p, at, 8.25, 2.5, done.volume, gy(0x323232), BLUE.c(), WHITE.c());
        for c in 0..2 {
            let br = Rect::from_min_size(pos2(rx - 204.0, ty + 9.0 + 6.0 * c as f32), vec2(80.0, 3.0));
            p.rect_filled(br, 0.0, gy(0x323232));
            let db = h.levels[c];
            let f = ((db + 40.0) / 40.0).clamp(0.0, 1.0);
            if f > 0.0 {
                let g = br.width() * f.min(34.0 / 40.0);
                p.rect_filled(Rect::from_min_size(br.min, vec2(g, 3.0)), 0.0, hex(0x2DD728));
                if f > 34.0 / 40.0 {
                    p.rect_filled(Rect::from_min_max(pos2(br.min.x + g, br.min.y), pos2(br.min.x + br.width() * f, br.max.y)), 0.0, if db >= -0.1 { hex(0xF00000) } else { hex(0xFF8C19) });
                }
            }
        }
        let cr = Rect::from_min_size(pos2(rx - 105.0, ty + 13.0), vec2(35.0, 3.0));
        p.rect_filled(cr, 0.0, gy(0x323232));
        if h.dropouts > 0.0 {
            p.rect_filled(Rect::from_min_size(cr.min, vec2((cr.width() * h.dropouts).max(1.0), 3.0)), 0.0, if h.dropouts > 0.8 { hex(0xF00000) } else { BLUE.c() });
        }
        p.write(pos2(rx - 36.25, ty + 14.0), Align2::CENTER_CENTER, &h.clock, arial_b(12.5), WHITE.c());
        done
    }

    fn some(rng: &mut StdRng, mode: u32) -> Header {
        let kinds: &[u32] = if rng.gen() { &[FX, GROOVE, MIX_POINT, SAMPLER, MIXER, REC] } else { &[FX, MIX_POINT, SAMPLER, MIXER, REC] };
        Header {
            mode,
            layout: rng.gen_range(0..5),
            tiles: kinds.iter().map(|&kind| Tile { kind, picture: None, lit: rng.gen(), there: kind == GROOVE || rng.gen(), dim: rng.gen() }).collect(),
            recorder: rng.gen(),
            project: rng.gen_bool(0.8),
            pad_editor: rng.gen(),
            midi: rng.gen(),
            midi_window: rng.gen(),
            volume: [0.0, 1.0, rng.gen()][rng.gen_range(0..3)],
            levels: [0, 1].map(|_| [-120.0, 0.0, rng.gen_range(-45.0..3.0), rng.gen_range(-8.0..0.0)][rng.gen_range(0..4)]),
            dropouts: [0.0, 0.01, 1.0, rng.gen()][rng.gen_range(0..4)],
            clock: ["0:00", "9:41", "23:58"][rng.gen_range(0..3)].into(),
            ..Default::default()
        }
    }

    /// The same mouse on the old and the new one: triangles, letters, clicks, the volume.
    fn same(mode: u32, controls: &[u32]) {
        let (mut clicks, mut turned, mut triangles, mut letters) = (std::collections::BTreeMap::new(), 0, 0, 0);
        for seed in 0..100 {
            let rng = &mut StdRng::seed_from_u64(seed);
            let h = some(rng, mode);
            let (scale, width) = ([1.0, 1.25, 1.5, 2.0][rng.gen_range(0..4)], rng.gen_range(1000.0..1800.0));
            let both = [Context::default(), Context::default()];
            both.iter().for_each(|c| {
                crate::theme::apply(c);
                c.tessellation_options_mut(|o| o.prerasterized_discs = false);
            });
            let mut volumes = [h.volume; 2];
            for step in 0..14 {
                let y = rng.gen_range(2.0..26.0);
                // Half of the time somewhere at the left, and otherwise at the right.
                let mut at = if rng.gen() { pos2(rng.gen_range(0.0..450.0), y) } else { pos2(width - rng.gen_range(0.0..500.0), y) };
                if step % 7 > 4 {
                    at = pos2(width - 223.25 + rng.gen_range(-9.0..9.0), rng.gen_range(5.0..22.0));
                }
                let pressed = |at, pressed| Event::PointerButton { pos: at, button: if step % 5 == 4 { PointerButton::Secondary } else { PointerButton::Primary }, pressed, modifiers: Modifiers::NONE };
                let mut events = vec![vec![Event::PointerMoved(at)], vec![pressed(at, true)], vec![pressed(at, false)]];
                match step % 3 {
                    0 => events.extend([vec![pressed(at, true)], vec![pressed(at, false)]]),
                    1 => {
                        let to = at + vec2(rng.gen_range(-20.0..20.0), rng.gen_range(-60.0..60.0));
                        events.splice(2..2, [vec![Event::PointerMoved(at.lerp(to, 0.4))], vec![Event::PointerMoved(to)]]);
                    }
                    _ => {}
                }
                for (n, events) in events.into_iter().enumerate() {
                    let [a, b] = [0, 1].map(|i| {
                        let input = RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 28.0))),
                            viewports: std::iter::once((ViewportId::ROOT, ViewportInfo { native_pixels_per_point: Some(scale), ..Default::default() })).collect(),
                            time: Some(step as f64 * 2.0 + n as f64 * 0.08),
                            events: events.clone(),
                            ..Default::default()
                        };
                        let mut done = Use { clicked: 0, volume: 0.0 };
                        let now = Header { volume: volumes[i], tiles: vec![], clock: String::new(), ..h };
                        let now = Header { tiles: h.tiles.iter().map(|t| Tile { ..*t }).collect(), clock: h.clock.clone(), ..now };
                        let out = both[i].run(input, |ctx| {
                            egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| done = if i == 0 { old(&now, ui) } else { now.show(ui).0 });
                        });
                        volumes[i] = done.volume;
                        let (flat, letters) = shapes(&both[i], out.shapes, scale);
                        (done, flat, letters)
                    });
                    let what = format!("seed {seed}, step {step}.{n}, mode {}, scale {scale}, width {width}, {at:?}", h.mode);
                    assert!(a.0.clicked == b.0.clicked && (a.0.volume - b.0.volume).abs() < 1e-5, "{:?} {:?} {what}", a.0, b.0);
                    let left = missing(&a.1, &b.1);
                    assert!(a.1.len() == b.1.len() && left.is_empty(), "{} {} {left:?} {what}", a.1.len(), b.1.len());
                    assert_eq!(a.2, b.2, "{what}");
                    if a.0.clicked != 0 {
                        *clicks.entry(a.0.clicked).or_insert(0) += 1;
                    }
                    turned += (a.0.volume != h.volume) as usize;
                    triangles += a.1.len() / 3;
                    letters += a.2.len() / 4;
                }
            }
        }
        println!("clicks {clicks:?}, volume turned {turned} times, {triangles} triangles, {letters} letters");
        // Everything that can be clicked was.
        assert!(controls.iter().chain(&[MODE, ABOUT, PREFERENCES]).all(|n| clicks.contains_key(n)) && turned > 100);
    }

    #[test]
    fn same_in_export() {
        same(EXPORT, &[LAYOUT, RECORDER]);
    }

    #[test]
    fn same_in_performance() {
        same(PERFORMANCE, &[LAYOUT, PAD, MIDI, PANEL + FX, PANEL + MIX_POINT, PANEL + SAMPLER, PANEL + MIXER, PANEL + REC, PANEL + GROOVE]);
    }

    #[test]
    fn same_in_edit() {
        same(EDIT, &[NEW, SAVE, RENDER]);
    }
}
