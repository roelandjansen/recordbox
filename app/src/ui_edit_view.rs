//! EDIT mode's screen. Geometry from rekordbox 7.2.19's `resized` functions (spec:
//! checks/re-7.2.19/edit-mode.md sections 1 and 6) and measured on the three captures in
//! `rekordbox-reference/edit/`; rekordbox's own artwork (the pads' PNGs, the icons' SVGs) is
//! read from the installed rekordbox at run time and never copied. With a track loaded there
//! is no capture: the timeline follows the spec's numbers and colours.
//! Its parts are drawn by the C library (c_edit.rs), but for the waveforms themselves.

use crate::app::*;
use crate::c_edit::{self as c, bar, clip, pads, tools, wave, zoom, Look, State};
use crate::c_field::TextField;
use crate::c_bar::{Bar, Bars};
use crate::c_label::{Label, Labels};
use crate::c_menu::{Items, RightMenu};
use crate::c_panel::Controls;
use crate::c_tip::Tips;
use crate::edit_audio::EDIT;
use crate::edit_model::*;
use crate::model::*;
use crate::theme::*;
use crate::ui_edit::*;
use crate::ui_kit as kit;
use eframe::egui;
use egui::{pos2, vec2, Align2, Color32, Pos2, Rect, Response, Sense, Stroke, Ui};
use std::collections::HashMap;

const SKIN: &str = "/Applications/rekordbox 7/rekordbox.app/Contents/Resources/skins/";
const TOOL_OPEN: f32 = 320.0;
const TOOL_CLOSED: f32 = 22.0;
/// A JUCE font "height" in em points (Arial: ascent + descent = 1.117 em).
const fn em(juce: f32) -> f32 {
    juce * 0.895
}

/// Where the controls were drawn this frame (for the scripted pointer run).
pub struct Map {
    pub wave: Rect,
    pub whole: Rect,
    pub tool: Rect,
    pub rects: HashMap<String, Rect>,
}

impl Default for Map {
    fn default() -> Self {
        Map { wave: Rect::NOTHING, whole: Rect::NOTHING, tool: Rect::NOTHING, rects: HashMap::new() }
    }
}

impl Map {
    pub fn at(&self, name: &str) -> Option<Pos2> {
        self.rects.get(name).map(|r| r.center())
    }

    /// Tells where the controls of a part are.
    fn tell(&mut self, controls: &Controls, names: &[(&str, u32)]) {
        for (name, id) in names {
            if let Some(r) = controls.get(*id) {
                self.rects.insert(name.to_string(), r.rect);
            }
        }
    }
}

fn clicked(controls: &Controls, id: u32) -> bool {
    controls.get(id).is_some_and(Response::clicked)
}

// ---------------------------------------------------------------------------- skin assets

/// A texture from rekordbox's skin folder: an SVG as a white shape to tint, a PNG as it is.
pub(crate) fn skin(app: &mut App, name: &str) -> Option<egui::TextureHandle> {
    let key = format!("skin:{name}");
    if let Some(t) = app.textures.get(&key) {
        return t.clone();
    }
    let path = format!("{SKIN}{name}");
    let img = if name.ends_with(".svg") {
        std::fs::read(&path).ok().and_then(|b| egui_extras::image::load_svg_bytes_with_size(&b, Some(egui::SizeHint::Scale(4.0.into()))).ok()).map(|mut ci| {
            for px in ci.pixels.iter_mut() {
                let a = px.a();
                *px = Color32::from_rgba_premultiplied(a, a, a, a);
            }
            ci
        })
    } else {
        image::open(&path).ok().map(|i| {
            let i = i.to_rgba8();
            egui::ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], &i)
        })
    };
    let tex = img.map(|ci| app.ctx.load_texture(&key, ci, egui::TextureOptions::LINEAR));
    app.textures.insert(key, tex.clone());
    tex
}

// ---------------------------------------------------------------------------- the panel

pub fn hides_browser(app: &App) -> bool {
    is_edit(app) && !app.prefs.edit.show_browser
}

/// The editor between the top bar and the browser (or the status bar, when the browser is
/// hidden).
pub fn top_panel(app: &mut App, ctx: &egui::Context) {
    let avail = ctx.available_rect();
    // rekordbox: 291 pt with the browser shown (its top bar is 1 pt taller than recordbox's);
    // the browser draws from one point above its own panel, so this one is a point taller.
    let h = if app.prefs.edit.show_browser { 293.0_f32.min(avail.height()) } else { avail.height() };
    egui::TopBottomPanel::top("edit_panel").exact_height(h).show_separator_line(false).frame(egui::Frame::default().fill(Color32::BLACK)).show(ctx, |ui| panel(app, ui));
    modals(app, ctx);
}

fn panel(app: &mut App, ui: &mut Ui) {
    let full = ui.max_rect();
    let browser = app.prefs.edit.show_browser;
    let o = full.min + vec2(0.0, 1.0);
    let w = full.width();
    // Without the browser rekordbox's panel runs 5 pt under the status bar's top edge (its
    // status bar is that much lower); the BROWSER tab is drawn as far as rekordbox shows it.
    let h = if browser { 291.0 } else { full.max.y - o.y + 5.0 };
    let t = if app.prefs.edit.show_tool { TOOL_OPEN } else { TOOL_CLOSED };
    let l = w - t;
    let tab_r = Rect::from_min_size(o + vec2(2.0, if browser { 261.0 } else { h - 30.0 }), vec2((l - 6.0) / 2.0, 30.0));
    let pad_r = Rect::from_min_size(pos2(o.x + 2.0, tab_r.min.y - 211.0), vec2(l - 6.0, 209.0));
    let lower = if browser { tab_r.min.y - 2.0 } else { pad_r.min.y - 2.0 };
    let player = Rect::from_min_max(o + vec2(2.0, 34.0), pos2(o.x + l - 4.0, lower));
    let tool = Rect::from_min_max(o + vec2(l - 2.0, 34.0), pos2(o.x + l - 2.0 + t, if browser { o.y + h } else { pad_r.max.y }));
    app.edit.map.tool = tool;
    let look = &mut Look::new(app);
    project_bar(app, ui, Rect::from_min_size(o + vec2(2.0, 2.0), vec2(w - 4.0, 30.0)), look);
    player_panel(app, ui, player, look);
    if !browser {
        action_pads(app, ui, pad_r, look);
    }
    // The strip's arrow sits in the middle of the tool area's full height, which with the
    // browser shown reaches down behind it (rekordbox lays the area out as if it were hidden).
    let hidden_pad_bottom = ui.ctx().screen_rect().max.y - 28.0 + 5.0 - 30.0 - 2.0;
    tool_panel(app, ui, tool, (o.y + 34.0 + hidden_pad_bottom) / 2.0 - 0.25, look);
    // BROWSER tab.
    {
        let mut over = ui.new_child(egui::UiBuilder::new().max_rect(tab_r));
        over.set_clip_rect(Rect::from_min_max(full.min, pos2(full.max.x, full.max.y + 2.0)));
        let controls = c::browser(&over, tab_r, full.max.y, browser, app.prefs.tooltips);
        app.edit.map.tell(&controls, &[("browser", 1)]);
        if clicked(&controls, 1) {
            app.edit.queue.push(Cmd::Browser);
        }
    }
    drag_ghost(app, ui);
}

fn project_bar(app: &mut App, ui: &mut Ui, r: Rect, look: &Look) {
    let loaded = app.edit.project.is_some();
    let cur = app.edit.project.as_ref().map(|p| p.session.quantize).unwrap_or(Quantize::Auto);
    let name = app.edit.project.as_ref().map(|p| p.name()).unwrap_or_else(|| "New Project".into());
    let controls = c::Bar { name, quantize: cur.label(), loaded, playing: loaded && playing(), loops: app.prefs.edit.loop_mode }.show(ui, r, look);
    app.edit.map.tell(&controls, &[("project", bar::PROJECT), ("head", bar::HEAD), ("play", bar::PLAY), ("loop", bar::LOOP), ("quantize", bar::QUANTIZE)]);
    for (id, cmd) in [(bar::HEAD, Cmd::Head), (bar::PLAY, Cmd::PlayPause), (bar::LOOP, Cmd::Loop)] {
        if clicked(&controls, id) {
            app.edit.queue.push(cmd);
        }
    }
    let (Some(project), Some(quantize)) = (controls.get(bar::PROJECT), controls.get(bar::QUANTIZE)) else { return };
    // The recent projects.
    crate::edit_project::prune_recent(&mut app.prefs.edit.recent);
    let recent = app.prefs.edit.recent.clone();
    crate::ui_browser::dropdown(ui, project, "edit_recent", |ui| {
        ui.set_min_width(380.0);
        if recent.is_empty() {
            ui.add_enabled(false, Label::new("No recently used projects"));
        }
        for f in &recent {
            let label = std::path::Path::new(f).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            if ui.item_on(false, label).tip(f.as_str()).clicked() {
                app.edit.queue.push(Cmd::OpenRecent(f.into()));
                crate::c_list::close(ui.ctx());
            }
        }
        ui.line();
        if ui.item_on(false, "Open project…").clicked() {
            app.edit.queue.push(Cmd::OpenProject);
            crate::c_list::close(ui.ctx());
        }
    });
    crate::ui_browser::dropdown(ui, quantize, "edit_quantize", |ui| {
        ui.set_min_width(100.0);
        for (i, v) in [Quantize::Auto, Quantize::One, Quantize::Four].into_iter().enumerate() {
            let r = ui.item_on(cur == v, v.label());
            app.edit.map.rects.insert(format!("quantize{i}"), r.rect);
            if r.clicked() {
                if let Some(p) = app.edit.project.as_mut() {
                    if p.session.quantize != v {
                        p.session.quantize = v;
                        p.session.extra_dirty = true;
                    }
                }
                crate::c_list::close(ui.ctx());
            }
        }
    });
}

fn fmt_len(ms: f64) -> (String, String) {
    let t = (ms / 100.0).floor().max(0.0) as i64;
    (format!("{:02}:{:02}", t / 600, (t / 10) % 60), format!(".{}", t % 10))
}

fn player_panel(app: &mut App, ui: &mut Ui, r: Rect, look: &mut Look) {
    let mut t = c::Track { state: if app.edit.loading.is_some() { State::Loads } else { State::Nothing }, ..Default::default() };
    if let Some(pr) = &app.edit.project {
        let (title, tr) = (pr.track.display_title(), &pr.track);
        t = c::Track {
            state: State::Loaded,
            picture: None,
            about: format!("Track Title: {title}\nArtist: {}\nAlbum: {}", tr.artist, tr.album),
            title,
            key: tr.key_label(app.prefs.key_alnum),
            bpm: format!("{:.2}", pr.session.cur.bpm),
            length: pr.session.cur.len_ms(),
        };
        let path = tr.artwork.clone();
        t.picture = crate::ui_feel::list_artwork(app, &path).map(|p| (p.id(), p.size_vec2()));
    }
    let (whole, d, controls) = t.show(ui, r, look);
    app.edit.map.tell(&controls, &[("eject", c::ARTWORK)]);
    if clicked(&controls, c::ARTWORK) {
        app.edit.queue.push(Cmd::Unload);
    }
    if t.state != State::Loaded {
        app.edit.map.wave = Rect::NOTHING;
        app.edit.map.whole = Rect::NOTHING;
    } else {
        whole_waveform(app, ui, whole);
        if d.height() > 30.0 {
            detail(app, ui, d, look);
        }
    }
    drop_target(app, ui, r);
}

/// A track dragged from the browser, or a file from the file manager, dropped on the player loads.
fn drop_target(app: &mut App, ui: &mut Ui, r: Rect) {
    let over = ui.ctx().pointer_latest_pos().map(|pp| r.contains(pp)).unwrap_or(false);
    if let Some(ids) = app.drag.clone() {
        if crate::ui_feel::drop_glow(ui, egui::Id::new(("feel_tgt", r.min.x as i32, r.min.y as i32)), r, over, 0.0) {
            ui.painter().rect_stroke(r.shrink(1.0), 0.0, Stroke::new(1.0_f32, WHITE.c()), egui::StrokeKind::Inside);
        }
        if over {
            if ui.input(|i| i.pointer.any_released()) {
                if let Some(id) = ids.first() {
                    load_track(app, *id);
                }
            }
        }
    }
    let files: Vec<std::path::PathBuf> = ui.ctx().input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
    if let Some(f) = files.first().filter(|_| over || app.screenshot.is_some()) {
        ui.ctx().input_mut(|i| i.raw.dropped_files.clear());
        let path = f.to_string_lossy().to_string();
        if f.extension().map(|e| e == crate::edit_project::EXT).unwrap_or(false) {
            app.edit.queue.push(Cmd::OpenRecent(f.clone()));
        } else if let Some(id) = app.db.track_by_path(&path) {
            load_track(app, id);
        } else if crate::audio::has_audio_extension(f) {
            // Not in the collection yet: imported first, then loaded.
            app.load_after_import = Some(path);
            app.import_paths(vec![f.clone()], None);
        }
    }
}

// ---------------------------------------------------------------------------- waveforms

/// Draw the score's waveform over `r`: timeline beats `b0`.. at `ppb` points a beat, each
/// column read from the song where the position score points.
fn score_wave(p: &egui::Painter, r: Rect, s: &ScoreSet, w: &Waveform, mode: u8, b0: f64, ppb: f64, scale: f32, skip_muted: bool) {
    let mut bars = kit::Bars::new();
    let (mid, half) = (r.center().y, r.height() / 2.0);
    let mut detail = crate::ui_wave::Detail::new(w, mode, None);
    let len = s.len();
    let db = 1.0 / ppb;
    let mut x = r.min.x;
    while x < r.max.x {
        let b = b0 + (x - r.min.x) as f64 * db;
        x += 1.0;
        if b < 0.0 {
            continue;
        }
        if b >= len {
            break;
        }
        if skip_muted && s.muted_at(b) {
            continue;
        }
        let Some(sb) = s.song_beat(b) else { continue };
        let (m0, m1) = (s.song_grid.ppq_to_ms(sb), s.song_grid.ppq_to_ms(sb + db));
        if let Some(layers) = detail.at(m0 / 1000., m1 / 1000., r.height() * crate::ui_player::DETAIL_FULL_SCALE, false) {
            for (h, c) in layers {
                let hh = (h * 0.5 * scale).min(half);
                bars.column(x - 0.5, mid - hh, mid + hh, c);
            }
        }
    }
    bars.paint(p);
}

fn whole_waveform(app: &mut App, ui: &mut Ui, r: Rect) {
    let Some(pr) = app.edit.project.as_ref() else { return };
    let s = pr.session.cur.clone();
    app.edit.map.whole = r;
    let len = s.len().max(1.0);
    let ppb = r.width() as f64 / len;
    // The part the enlarged waveform shows.
    let vis = app.edit.map.wave.width().max(0.0) as f64 / app.edit.pt_per_beat() as f64;
    let shows = c::Range { from: app.edit.view_start.max(0.0), to: if vis > 0.0 { (app.edit.view_start + vis).min(len) } else { 0.0 } };
    let view = c::Whole { length: len, play: play_pos(), shows, chosen: pr.session.selection };
    view.back(ui, r);
    if let Some(w) = &pr.wave {
        score_wave(&ui.painter().with_clip_rect(r), r.shrink2(vec2(0.0, 2.0)), &s, w, app.prefs.wave_color, 0.0, ppb, 1.0, true);
    }
    let controls = view.show(ui, r);
    // Click or drag: the play position and the enlarged view go there.
    let Some(resp) = controls.get(1) else { return };
    if let Some(pp) = resp.hover_pos() {
        let b = ((pp.x - r.min.x) as f64 / ppb).clamp(0.0, len);
        let (bar, beat) = s.bar_beat(b.floor() as i64);
        let (m, t) = fmt_len(b * s.beat_ms());
        c::note(ui, pos2(pp.x + 6.0, r.min.y - 14.0), r.max.x, false, &format!("{m}{t}   {bar}.{beat}"));
    }
    if resp.clicked() || resp.dragged() {
        if let Some(pp) = resp.interact_pointer_pos() {
            let b = ((pp.x - r.min.x) as f64 / ppb).clamp(0.0, len);
            seek(app, b);
            let vis = app.edit.map.wave.width().max(1.0) as f64 / app.edit.pt_per_beat() as f64;
            app.edit.view_start = b - vis / 2.0;
        }
    }
}

/// Keep the view inside the timeline (a little room is left before beat 0 and after the end).
fn clamp_view(st: &mut EditState, len: f64, width: f32) {
    let vis = width as f64 / st.pt_per_beat() as f64;
    let lo = -vis * 0.02;
    let hi = (len - vis * 0.5).max(lo);
    st.view_start = st.view_start.clamp(lo, hi);
}

/// Hot cues with their letters, and memory cues.
fn cues(p: &Prepared) -> Vec<crate::c_overview::Cue> {
    let hot = p.hot.iter().map(|c| crate::c_overview::Cue {
        start: c.pos_in,
        end: if c.is_loop() { c.pos_out } else { 0.0 },
        letter: b'A' + c.cue_id.clamp(0, 25) as u8,
        color: hotcue_color(if c.appended.color == 0 { hotcue_default_color(c.cue_id, c.is_loop()) } else { c.appended.color }),
    });
    let memory = p.memory.iter().map(|c| crate::c_overview::Cue { start: c.pos_in, end: 0.0, letter: 0, color: hex(0xFF0000) });
    hot.chain(memory).collect()
}

fn detail(app: &mut App, ui: &mut Ui, d: Rect, look: &Look) {
    let Some(pr) = app.edit.project.as_ref() else { return };
    let s = pr.session.cur.clone();
    let sel = pr.session.selection;
    let wave_data = pr.wave.clone();
    let len = s.len();
    let pos = play_pos();
    // While playing the view turns the page when the cursor leaves it.
    {
        let vis = d.width() as f64 / app.edit.pt_per_beat() as f64;
        if playing() && app.edit.gesture == Gesture::None && (pos < app.edit.view_start || pos > app.edit.view_start + vis) {
            app.edit.view_start = pos - vis * 0.1;
        }
    }
    clamp_view(&mut app.edit, len, d.width());
    let ppb = app.edit.pt_per_beat() as f64;
    let v0 = app.edit.view_start;
    // Where a palette entry that is dragged here would be inserted.
    let drop = match app.edit.gesture {
        Gesture::DragPalette(_) => ui.ctx().pointer_latest_pos().filter(|pp| d.contains(*pp)).map(|pp| (v0 + (pp.x - d.min.x) as f64 / ppb).round().clamp(0.0, len)),
        _ => None,
    };
    let view = c::Wave {
        length: len,
        play: pos,
        from: v0,
        scale: ppb,
        bar: s.bar_offset,
        bpm: s.bpm,
        chosen: sel,
        silent: s.mute.iter().filter(|m| m.muted).map(|m| c::Range { from: m.start, to: m.end }).collect(),
        cues: cues(&s.prepared),
        drop,
    };
    let wave = view.back(ui, d);
    app.edit.map.wave = wave;
    if let Some(w) = &wave_data {
        score_wave(&ui.painter().with_clip_rect(d.intersect(ui.clip_rect())), wave, &s, w, app.prefs.wave_color, v0, ppb, 1.0, false);
    }
    let controls = view.show(ui, d);
    wave_input(app, ui, d, wave, &controls, &s, v0, ppb);
    zoom_control(app, ui, Rect::from_min_size(pos2(d.min.x, d.max.y - 38.0), vec2(116.0, 30.0)), look);
}

/// Pointer on the enlarged waveform: click, drag, shift-click, the context menu, the ruler,
/// the wheel.
#[allow(clippy::too_many_arguments)]
fn wave_input(app: &mut App, ui: &mut Ui, d: Rect, wave: Rect, controls: &Controls, s: &ScoreSet, v0: f64, ppb: f64) {
    let (Some(rresp), Some(resp)) = (controls.get(wave::RULER), controls.get(wave::WAVE)) else { return };
    let b_of = |x: f32| v0 + (x - wave.min.x) as f64 / ppb;
    let unit = app.edit.unit();
    let ptr = ui.ctx().pointer_latest_pos();
    let shift = ui.input(|i| i.modifiers.shift);
    // Ruler: drag to scroll.
    if rresp.drag_started() {
        if let Some(pp) = ui.input(|i| i.pointer.press_origin()) {
            app.edit.gesture = Gesture::Scroll { start: v0, x: pp.x };
        }
    }
    if let (Gesture::Scroll { start, x }, Some(pp)) = (app.edit.gesture.clone(), ptr) {
        if rresp.dragged() {
            app.edit.view_start = start - (pp.x - x) as f64 / ppb;
        }
        if rresp.drag_stopped() || !ui.input(|i| i.pointer.any_down()) {
            app.edit.gesture = Gesture::None;
        }
    }
    if resp.clicked() {
        if let Some(pp) = resp.interact_pointer_pos() {
            let b = b_of(pp.x);
            if let Some(pr) = app.edit.project.as_mut() {
                if shift {
                    pr.session.extend_to(b, unit);
                } else {
                    pr.session.select_point(b, unit);
                    let q = pr.session.selection.point().unwrap_or(0.0);
                    seek(app, q);
                }
            }
            sync_engine(app);
        }
    }
    if resp.drag_started_by(egui::PointerButton::Primary) {
        if let Some(pp) = ui.input(|i| i.pointer.press_origin()) {
            let anchor = b_of(pp.x);
            let inside = app.edit.project.as_ref().and_then(|p| p.session.selection.range()).filter(|(a, b)| anchor >= *a && anchor < *b);
            app.edit.gesture = Gesture::Select { anchor, from: pp, inside, moved: false };
        }
    }
    if let (Gesture::Select { anchor, from, inside, .. }, Some(pp)) = (app.edit.gesture.clone(), ptr) {
        if resp.dragged() {
            let outside = pp.y < d.min.y - 6.0 || pp.y > d.max.y + 6.0 || pp.x > wave.max.x + 6.0;
            if let (Some((a, b)), true) = (inside, outside) {
                // The selected range leaves the waveform: it is being carried (to the palette).
                if let Some(pr) = app.edit.project.as_mut() {
                    pr.session.selection = Selection::Range(a, b);
                }
                app.edit.gesture = Gesture::DragSelection;
            } else {
                if let Some(pr) = app.edit.project.as_mut() {
                    pr.session.select_range(anchor, b_of(pp.x.clamp(wave.min.x, wave.max.x)), unit);
                }
                app.edit.gesture = Gesture::Select { anchor, from, inside, moved: true };
                // Dragging past an edge scrolls.
                if pp.x > wave.max.x - 4.0 {
                    app.edit.view_start += 12.0 / ppb;
                } else if pp.x < wave.min.x + 4.0 {
                    app.edit.view_start -= 12.0 / ppb;
                }
                ui.ctx().request_repaint();
            }
            sync_engine(app);
        }
    }
    if resp.drag_stopped() {
        if matches!(app.edit.gesture, Gesture::Select { .. }) {
            app.edit.gesture = Gesture::None;
            // rekordbox moves the play position to the start of what was selected when it
            // is not playing.
            if !playing() {
                if let Some(a) = app.edit.project.as_ref().and_then(|p| p.session.selection.point()) {
                    seek(app, a);
                }
            }
        }
    }
    // Context menu at the clicked beat.
    let ctx_id = egui::Id::new("edit_ctx_beat");
    if resp.secondary_clicked() {
        if let Some(pp) = resp.interact_pointer_pos() {
            ui.ctx().data_mut(|dd| dd.insert_temp(ctx_id, b_of(pp.x)));
        }
    }
    resp.right_menu(|ui| {
        let at: f64 = ui.ctx().data(|dd| dd.get_temp(ctx_id)).unwrap_or(0.0);
        let mut pick: Option<Cmd> = None;
        let mut select_range = false;
        if ui.item("Select the range").clicked() {
            select_range = true;
        }
        for (label, cmd) in [
            ("Add to palette", Cmd::AddToPalette),
            ("Clone", Cmd::Edit(EditCmd::Clone)),
            ("Copy", Cmd::Edit(EditCmd::Copy)),
            ("Cut", Cmd::Edit(EditCmd::Cut)),
            ("Paste", Cmd::Edit(EditCmd::Paste)),
            ("Insert", Cmd::Edit(EditCmd::Insert)),
            ("Delete", Cmd::Edit(EditCmd::Delete)),
            ("Clear", Cmd::Edit(EditCmd::Clear)),
            ("Undo", Cmd::Edit(EditCmd::Undo)),
            ("Redo", Cmd::Edit(EditCmd::Redo)),
        ] {
            if label == "Undo" {
                ui.line();
            }
            if ui.item_if(can(app, &cmd), label).clicked() {
                pick = Some(cmd);
            }
        }
        if select_range {
            // From the selected point to the click; with nothing to start from, the click
            // becomes the point (and the play position, when not playing).
            if let Some(pr) = app.edit.project.as_mut() {
                match pr.session.selection {
                    Selection::Point(a) if (at - a).abs() >= 0.5 => pr.session.select_range(a, at.max(a), unit),
                    _ => {
                        pr.session.select_point(at, unit);
                        let q = pr.session.selection.point().unwrap_or(0.0);
                        if !playing() {
                            seek(app, q);
                        }
                    }
                }
            }
            sync_engine(app);
            ui.close_menu();
        }
        if let Some(c) = pick {
            app.edit.queue.push(c);
            ui.close_menu();
        }
    });
    // A palette entry dropped here is inserted at that beat.
    if let (Gesture::DragPalette(id), Some(pp)) = (app.edit.gesture.clone(), ptr) {
        if d.contains(pp) {
            if ui.input(|i| i.pointer.any_released()) {
                if let Some(pr) = app.edit.project.as_mut() {
                    pr.session.insert_palette(id, b_of(pp.x));
                }
                sync_engine(app);
            }
        }
    }
    // Wheel: sideways scrolls, up and down zooms (as does a pinch), around the pointer.
    if let Some(pp) = ptr.filter(|pp| d.contains(*pp)) {
        let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta()));
        if scroll.x.abs() > scroll.y.abs() && scroll.x != 0.0 {
            app.edit.view_start -= scroll.x as f64 / ppb;
        } else if scroll.y != 0.0 || pinch != 1.0 {
            let acc_id = egui::Id::new("edit_wheel_acc");
            let mut acc: f32 = ui.ctx().data(|dd| dd.get_temp(acc_id)).unwrap_or(0.0);
            acc += scroll.y + (pinch - 1.0) * 200.0;
            let steps = (acc / 40.0).trunc();
            if steps != 0.0 {
                acc -= steps * 40.0;
                let z = (app.edit.zoom as i32 - steps as i32).clamp(1, 15) as usize;
                app.edit.set_zoom(z, pp.x - wave.min.x);
            }
            ui.ctx().data_mut(|dd| dd.insert_temp(acc_id, acc));
        }
    }
}

fn zoom_control(app: &mut App, ui: &mut Ui, r: Rect, look: &Look) {
    let z = c::Zoom { open: app.edit.zoom_ctrl_open, closer: app.edit.zoom > 1, farther: app.edit.zoom < 15 };
    let controls = z.show(ui, r, look);
    app.edit.map.tell(&controls, &[("zoom_in", zoom::CLOSER), ("zoom_rst", zoom::RESET), ("zoom_out", zoom::FARTHER)]);
    for (id, cmd) in [(zoom::CLOSER, Cmd::ZoomIn), (zoom::RESET, Cmd::ZoomReset), (zoom::FARTHER, Cmd::ZoomOut)] {
        if clicked(&controls, id) {
            app.edit.queue.push(cmd);
        }
    }
    if clicked(&controls, zoom::FOLD) {
        app.edit.zoom_ctrl_open = !z.open;
    }
}

// ---------------------------------------------------------------------------- action pads

/// What the pads do, in the order of the C library, with the names for the scripted run.
const PADS: [(&str, Cmd); c::PADS] = [
    ("beat1", Cmd::Select(SelectCmd::ByBeat(1))),
    ("beat2", Cmd::Select(SelectCmd::ByBeat(2))),
    ("beat4", Cmd::Select(SelectCmd::ByBeat(4))),
    ("beat8", Cmd::Select(SelectCmd::ByBeat(8))),
    ("beat16", Cmd::Select(SelectCmd::ByBeat(16))),
    ("beat32", Cmd::Select(SelectCmd::ByBeat(32))),
    ("beat64", Cmd::Select(SelectCmd::ByBeat(64))),
    ("beat128", Cmd::Select(SelectCmd::ByBeat(128))),
    ("half", Cmd::Select(SelectCmd::Half)),
    ("double", Cmd::Select(SelectCmd::Double)),
    ("cancel", Cmd::Select(SelectCmd::Cancel)),
    ("clone", Cmd::Edit(EditCmd::Clone)),
    ("copy", Cmd::Edit(EditCmd::Copy)),
    ("paste", Cmd::Edit(EditCmd::Paste)),
    ("insert", Cmd::Edit(EditCmd::Insert)),
    ("delete", Cmd::Edit(EditCmd::Delete)),
    ("clear", Cmd::Edit(EditCmd::Clear)),
    ("undo", Cmd::Edit(EditCmd::Undo)),
    ("redo", Cmd::Edit(EditCmd::Redo)),
];

fn action_pads(app: &mut App, ui: &mut Ui, r: Rect, look: &Look) {
    let controls = c::Pads { lengths: app.prefs.edit.pad_tab > 0, enabled: std::array::from_fn(|i| can(app, &PADS[i].1)) }.show(ui, r, look);
    app.edit.map.tell(&controls, &[("tab_beat", pads::TAB), ("tab_select", pads::TAB + 1)]);
    for (i, (name, cmd)) in PADS.into_iter().enumerate() {
        let id = pads::PAD + i as u32;
        app.edit.map.tell(&controls, &[(name, id)]);
        if clicked(&controls, id) {
            app.edit.queue.push(cmd);
        }
    }
    for i in 0..2 {
        if clicked(&controls, pads::TAB + i) {
            app.prefs.edit.pad_tab = i as u8;
            app.save_prefs();
        }
    }
}

// ---------------------------------------------------------------------------- tool area

fn tool_panel(app: &mut App, ui: &mut Ui, r: Rect, glyph_y: f32, look: &Look) {
    let open = app.prefs.edit.show_tool;
    let count = app.edit.project.as_ref().map(|p| p.session.palettes.len()).unwrap_or(0);
    let del = app.edit.palette_delete && count > 0;
    // The selected range carried here from the waveform becomes an entry.
    let carried = open && app.edit.gesture == Gesture::DragSelection;
    let over = carried && ui.ctx().pointer_latest_pos().map(|pp| r.contains(pp)).unwrap_or(false);
    let (body, controls) = c::Tools { open, filled: count > 0, deletes: del, takes: over, arrow: glyph_y }.show(ui, r, look);
    app.edit.map.tell(&controls, &[("tool_strip", tools::FOLD), ("trash", tools::TRASH)]);
    if clicked(&controls, tools::FOLD) {
        app.prefs.edit.show_tool = !open;
        app.save_prefs();
    }
    if !open {
        return;
    }
    if clicked(&controls, tools::TRASH) {
        app.edit.palette_delete = !del;
    }
    // Rows, then the "+" button; scrolls when there are more than fit.
    let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(body));
    cui.set_clip_rect(body.intersect(ui.clip_rect()));
    egui::ScrollArea::vertical().id_salt("edit_palette").auto_shrink([false, false]).show(&mut cui, |ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        ui.add_space(2.0);
        let ids: Vec<u32> = app.edit.project.as_ref().map(|p| p.session.palettes.iter().map(|c| c.id).collect()).unwrap_or_default();
        for (i, id) in ids.into_iter().enumerate() {
            let (row, _) = ui.allocate_exact_size(vec2(body.width(), 82.0), Sense::hover());
            palette_row(app, ui, Rect::from_min_size(row.min + vec2(2.0, 0.0), vec2(body.width() - 4.0, 80.0)), id, i, del, look);
        }
        let (row, _) = ui.allocate_exact_size(vec2(body.width(), 34.0), Sense::hover());
        let can_add = can(app, &Cmd::AddToPalette);
        let controls = c::add(ui, row, can_add, app.prefs.tooltips);
        app.edit.map.tell(&controls, &[("palette_add", 1)]);
        if clicked(&controls, 1) && can_add {
            app.edit.queue.push(Cmd::AddToPalette);
        }
    });
    if carried && ui.input(|i| i.pointer.any_released()) {
        if over {
            app.edit.queue.push(Cmd::AddToPalette);
        }
        app.edit.gesture = Gesture::None;
    }
}

fn palette_row(app: &mut App, ui: &mut Ui, r: Rect, id: u32, index: usize, del: bool, look: &Look) {
    let Some(pr) = app.edit.project.as_ref() else { return };
    let Some(entry) = pr.session.palettes.iter().find(|c| c.id == id).cloned() else { return };
    let at = {
        let e = EDIT.lock();
        e.pal_playing(id).then(|| e.pal_of(id).map(|k| e.pals[k].pos).unwrap_or(0.0))
    };
    if at.is_some() {
        ui.ctx().request_repaint();
    }
    let length = entry.clip.len().max(1.0);
    let renaming = app.edit.renaming.clone().filter(|(rid, _)| *rid == id);
    let row = c::Clip { id, name: entry.name.clone(), length, at, deletes: del, named: renaming.is_some() };
    let wr = row.back(ui, r, look);
    let ppb = wr.width() as f64 / length;
    if let Some(w) = &pr.wave {
        score_wave(&ui.painter().with_clip_rect(wr.intersect(ui.clip_rect())), wr, &entry.clip, w, app.prefs.wave_color, 0.0, ppb, 1.2, true);
    }
    let controls = row.show(ui, r, look);
    for (name, n) in [("pal_wave", clip::WAVE), ("pal_play", clip::PLAY), ("pal_name", clip::NAME), ("pal_del", clip::DELETE)] {
        app.edit.map.tell(&controls, &[(&format!("{name}{index}"), n)]);
    }
    if let Some(wresp) = controls.get(clip::WAVE) {
        if let Some(pp) = wresp.interact_pointer_pos().filter(|_| wresp.clicked()) {
            palette_play(app, id, Some(((pp.x - wr.min.x) as f64 / ppb).floor()));
        }
        if wresp.drag_started_by(egui::PointerButton::Primary) {
            app.edit.gesture = Gesture::DragPalette(id);
        }
    }
    if app.edit.gesture == Gesture::DragPalette(id) && !ui.input(|i| i.pointer.any_down()) {
        app.edit.gesture = Gesture::None;
    }
    if clicked(&controls, clip::PLAY) {
        palette_play(app, id, None);
    }
    let name = controls.get(clip::NAME);
    if let (Some((rid, mut text)), Some(name)) = (renaming, name) {
        let resp = ui.put(name.rect, TextField::new(&mut text).font(rb(em(13.0))).margin(vec2(2.0, 0.0)));
        if !resp.has_focus() && !resp.lost_focus() {
            resp.request_focus();
        }
        let done = resp.lost_focus();
        let cancelled = ui.input(|i| i.key_pressed(egui::Key::Escape));
        if done {
            if !cancelled && !text.trim().is_empty() {
                if let Some(pr) = app.edit.project.as_mut() {
                    pr.session.rename_palette(rid, text.trim());
                }
            }
            app.edit.renaming = None;
        } else {
            app.edit.renaming = Some((rid, text));
        }
    } else if name.is_some_and(Response::double_clicked) {
        app.edit.renaming = Some((id, entry.name.clone()));
    }
    if clicked(&controls, clip::DELETE) {
        palette_remove(app, id);
    }
    // (Its waveform and its name lie over it.)
    for on in [clip::ROW, clip::WAVE, clip::NAME].iter().filter_map(|n| controls.get(*n)) {
        on.right_menu(|ui| {
            if ui.item("Copy").clicked() {
                if let Some(pr) = app.edit.project.as_mut() {
                    pr.session.copy_palette(id);
                }
                ui.close_menu();
            }
        });
    }
}

/// What is being carried under the pointer: the selected range, or a palette entry.
fn drag_ghost(app: &mut App, ui: &mut Ui) {
    let label = match &app.edit.gesture {
        Gesture::DragSelection => app.edit.project.as_ref().and_then(|p| p.session.selection.range()).map(|(a, b)| readout(b - a, 120.0).1),
        Gesture::DragPalette(id) => app.edit.project.as_ref().and_then(|p| p.session.palettes.iter().find(|c| c.id == *id)).map(|c| c.name.clone()),
        _ => None,
    };
    let (Some(label), Some(pp)) = (label, ui.ctx().pointer_latest_pos()) else { return };
    c::note(ui, pp + vec2(17.0, 9.0), f32::INFINITY, true, &label);
    if !ui.input(|i| i.pointer.any_down()) {
        app.edit.gesture = Gesture::None;
    }
    ui.ctx().request_repaint();
}

// ---------------------------------------------------------------------------- dialogs

fn modals(app: &mut App, ctx: &egui::Context) {
    let Some(modal) = app.edit.modal.take() else { return };
    // Everything behind a dialog is out of reach while it is up.
    egui::Area::new(egui::Id::new("edit_modal_shade")).order(egui::Order::Middle).fixed_pos(pos2(0.0, 0.0)).show(ctx, |ui| {
        let r = ctx.screen_rect();
        ui.allocate_response(r.size(), Sense::click_and_drag());
        ui.painter().rect_filled(r, 0.0, Color32::from_black_alpha(110));
    });
    let centre = |w: egui::Window<'static>| w.anchor(Align2::CENTER_CENTER, vec2(0.0, -40.0)).order(egui::Order::Foreground).resizable(false);
    let mut keep = Some(modal);
    match keep.take().unwrap() {
        Modal::SavePrompt(what) => {
            let mut hit = None;
            centre(kit::dialog(ctx, "recordbox")).show(ctx, |ui| {
                kit::apply_style(ui);
                ui.set_min_width(340.0);
                kit::message(ui, "Save changes made to the project?");
                hit = dialog_buttons(app, ui, &["Yes", "No", "Cancel"]);
            });
            match hit {
                Some(0) => {
                    save_project(app, false, Some(what));
                }
                Some(1) => {
                    // The changes are dropped: nothing asks again on the way out.
                    if let Some(p) = app.edit.project.as_mut() {
                        p.session.mark_saved();
                    }
                    run_pending(app, what);
                }
                Some(_) => {}
                None => keep = Some(Modal::SavePrompt(what)),
            }
        }
        Modal::Alert { title, text } => {
            let mut hit = None;
            centre(kit::dialog(ctx, title.clone())).show(ctx, |ui| {
                kit::apply_style(ui);
                ui.set_min_width(380.0);
                ui.set_max_width(520.0);
                kit::message(ui, &text);
                hit = dialog_buttons(app, ui, &["OK"]);
            });
            if hit.is_none() {
                keep = Some(Modal::Alert { title, text });
            }
        }
        Modal::ConfirmNewer(path, data) => {
            let mut hit = None;
            centre(kit::dialog(ctx, "recordbox")).show(ctx, |ui| {
                kit::apply_style(ui);
                ui.set_max_width(520.0);
                kit::message(ui, "This project file may not operate correctly since its format had been updated.\nUse of the latest version of rekordbox is recommended.\nOpen the file?");
                hit = dialog_buttons(app, ui, &["OK", "Cancel"]);
            });
            match hit {
                Some(0) => open_data(app, path, *data),
                Some(_) => {}
                None => keep = Some(Modal::ConfirmNewer(path, data)),
            }
        }
        Modal::RenderTip { save_as, then, mut dont_show } => {
            let mut hit = None;
            centre(kit::dialog(ctx, "recordbox")).show(ctx, |ui| {
                kit::apply_style(ui);
                ui.set_max_width(520.0);
                kit::message(ui, "Press the [Render audio files] button to add the edited track to the library.");
                ui.add_space(10.0);
                kit::checkbox(ui, &mut dont_show, "Do not show this popup again.");
                hit = dialog_buttons(app, ui, &["OK"]);
            });
            if hit.is_some() {
                if dont_show {
                    app.prefs.edit.no_render_tip = true;
                    app.save_prefs();
                }
                // The tip has been shown: the save goes on to the save panel.
                app.edit.modal = Some(Modal::RenderTip { save_as, then: None, dont_show });
                save_project(app, save_as, then);
                if matches!(app.edit.modal, Some(Modal::RenderTip { .. })) {
                    app.edit.modal = None;
                }
                return;
            }
            keep = Some(Modal::RenderTip { save_as, then, dont_show });
        }
        Modal::ConfirmStop => {
            let mut hit = None;
            centre(kit::dialog(ctx, "recordbox")).show(ctx, |ui| {
                kit::apply_style(ui);
                kit::message(ui, "Are you sure you want to stop playing and switch to EDIT mode?");
                hit = dialog_buttons(app, ui, &["OK", "Cancel"]);
            });
            match hit {
                Some(0) => enter(app),
                Some(_) => {}
                None => keep = Some(Modal::ConfirmStop),
            }
        }
        Modal::Render(dlg) => keep = render_dialog(app, ctx, dlg),
        Modal::Rendering => {
            let mut cancel = false;
            let progress = app.edit.job.as_ref().map(|j| j.0.progress.load(std::sync::atomic::Ordering::Relaxed) as f32 / 1000.0).unwrap_or(1.0);
            centre(kit::dialog(ctx, "Rendering")).show(ctx, |ui| {
                kit::apply_style(ui);
                ui.set_min_width(340.0);
                ui.add(Bar::new(progress).width(340.0).percent());
                cancel = dialog_buttons(app, ui, &["Cancel"]).is_some();
            });
            if cancel {
                if let Some((j, _, _)) = &app.edit.job {
                    j.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                }
            }
            if app.edit.job.is_some() {
                keep = Some(Modal::Rendering);
                ctx.request_repaint_after(std::time::Duration::from_millis(50));
            }
        }
    }
    // (A handler above may have put up the next dialog.)
    if app.edit.modal.is_none() {
        app.edit.modal = keep;
    }
}

/// A centred row of dialog buttons; each one's place is noted for the scripted run
/// ("dlg_yes", "dlg_ok" ...).
fn dialog_buttons(app: &mut App, ui: &mut Ui, labels: &[&str]) -> Option<usize> {
    let mut hit = None;
    ui.add_space(14.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let w: f32 = labels.len() as f32 * 96.0 + (labels.len().saturating_sub(1)) as f32 * 8.0;
        ui.add_space(((ui.available_width() - w) / 2.0).max(0.0));
        for (i, l) in labels.iter().enumerate() {
            let r = ui.add(kit::btn(*l).min_size(vec2(96.0, 24.0)));
            app.edit.map.rects.insert(format!("dlg_{}", l.to_lowercase()), r.rect);
            if r.clicked() {
                hit = Some(i);
            }
        }
    });
    hit
}

/// "Render Audio": track and artist names, where the file goes, the format and its one
/// setting, and whether to show the result in the collection. Rendering is free here.
fn render_dialog(app: &mut App, ctx: &egui::Context, mut dlg: RenderDlg) -> Option<Modal> {
    let mut go = false;
    let mut close = false;
    let dir = render_dir(app);
    kit::dialog(ctx, "Render Audio").anchor(Align2::CENTER_CENTER, vec2(0.0, -40.0)).order(egui::Order::Foreground).resizable(false).show(ctx, |ui| {
        kit::apply_style(ui);
        ui.set_min_width(520.0);
        ui.put_text(Label::new("Render Audio").font(kit::inter_bold(em(22.0))).color(WHITE));
        ui.add_space(10.0);
        let label = |ui: &mut Ui, s: &str| {
            ui.add_sized([150.0, 22.0], kit::text(s, em(16.0)).color(hex(0xC8C8C8)));
        };
        egui::Grid::new("edit_render_grid").num_columns(2).spacing(vec2(10.0, 8.0)).show(ui, |ui| {
            label(ui, "Track");
            ui.add(TextField::new(&mut dlg.track).desired_width(340.0));
            ui.end_row();
            label(ui, "Artist");
            ui.add(TextField::new(&mut dlg.artist).desired_width(340.0));
            ui.end_row();
            label(ui, "Location of Files");
            ui.horizontal(|ui| {
                let mut shown = dir.to_string_lossy().to_string();
                ui.add_enabled(false, TextField::new(&mut shown).desired_width(262.0));
                if ui.add(kit::btn("Browse").min_size(vec2(70.0, 22.0))).clicked() {
                    let mut d = rfd::FileDialog::new();
                    if dir.is_dir() {
                        d = d.set_directory(&dir);
                    }
                    if let Some(f) = d.pick_folder() {
                        app.prefs.edit.render_dir = f.to_string_lossy().to_string();
                        app.save_prefs();
                    }
                }
            });
            ui.end_row();
            label(ui, "File Format");
            let e = &mut app.prefs.edit;
            let cur = e.render_format.min(3) as usize;
            kit::combo_plain("edit_render_format").width(140.0).selected_text(crate::edit_render::FORMATS[cur].0).show_ui(ui, |ui| {
                for (i, (name, _)) in crate::edit_render::FORMATS.iter().enumerate() {
                    ui.pick(&mut e.render_format, i as u8, *name);
                }
            });
            ui.end_row();
            match e.render_format {
                1 | 2 => {
                    label(ui, "Sampling Rate");
                    let text = |r: u32| if r == 48000 { "48 kHz" } else { "44.1 kHz" };
                    kit::combo_plain("edit_render_rate").width(140.0).selected_text(text(e.render_rate)).show_ui(ui, |ui| {
                        for r in crate::edit_render::RATES {
                            ui.pick(&mut e.render_rate, r, text(r));
                        }
                    });
                }
                3 => {
                    label(ui, "Bitrate");
                    kit::combo_plain("edit_render_bps").width(140.0).selected_text(format!("{} kbps", e.render_aac_bps / 1000)).show_ui(ui, |ui| {
                        for r in crate::edit_render::AAC_RATES {
                            ui.pick(&mut e.render_aac_bps, r, format!("{} kbps", r / 1000));
                        }
                    });
                }
                _ => {
                    label(ui, "Compression Levels");
                    let text = |l: u8| match l {
                        8 => "8 Most Compression (Smallest File)".to_string(),
                        0 => "0 Least Compression (Largest File)".to_string(),
                        n => n.to_string(),
                    };
                    kit::combo_plain("edit_render_flac").width(260.0).selected_text(text(e.render_flac_level)).show_ui(ui, |ui| {
                        for l in (0..=8u8).rev() {
                            ui.pick(&mut e.render_flac_level, l, text(l));
                        }
                    });
                }
            }
            ui.end_row();
        });
        ui.add_space(8.0);
        kit::checkbox(ui, &mut app.prefs.edit.render_show, "Show track in collection after render");
        ui.add_space(6.0);
        ui.put_text(kit::text("Note: It may take longer to render audio files in the EDIT mode.", 11.5).color(hex(0x969696)));
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.add_space((ui.available_width() - 208.0).max(0.0) / 2.0);
            let ok = !dlg.track.trim().is_empty();
            let r = ui.add_enabled(ok, kit::btn("Render").min_size(vec2(100.0, 30.0)));
            app.edit.map.rects.insert("dlg_render".into(), r.rect);
            go = r.clicked();
            close = ui.add(kit::btn("Cancel").min_size(vec2(100.0, 30.0))).clicked();
        });
    });
    if go {
        app.save_prefs();
        start_render(app, dlg);
        return None;
    }
    if close {
        app.save_prefs();
        return None;
    }
    Some(Modal::Render(dlg))
}
