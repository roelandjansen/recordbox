//! MIX POINT LINK (c_mix_link.rs): how high it is, the waveforms in it, and Preferences > Controller > MIX POINT LINK.

use crate::app::*;
use crate::mpl::*;
use crate::ui_kit as kit;
use eframe::egui;
use egui::{pos2, vec2, Painter, Rect, Sense, Ui};

/// Where the strip's controls were last drawn (the scripted run aims at these), and the
/// lanes' scroll positions (seconds at the left edge, per deck).
#[derive(Default, Clone)]
pub struct StripMap {
    pub rects: Vec<(String, Rect)>,
    pub view: [f64; 4],
    /// (deck, x of time 0, pt per second) of each lane as drawn.
    pub lanes: [Option<(Rect, f64, f64)>; 4],
}

impl StripMap {
    pub fn rect(&self, name: &str) -> Option<Rect> {
        self.rects.iter().find(|x| x.0 == name).map(|x| x.1)
    }
}

const HELP_SYNC: &str = "When using the BEAT SYNC function, the MIX POINT LINK function can be executed by automatically changing the SYNC setting from BEAT SYNC to BPM SYNC for tracks without a constant BPM.\nWhen this option is not selected, the MIX POINT LINK synchronization may be canceled when a track does not have a constant BPM.";

fn shown(app: &App) -> bool {
    app.mixx.mpl.shown && app.performance() && app.prefs.mixx.mpl.enable
}

/// Height of MIX POINT LINK, or 0 when it is hidden.
pub fn strip_height(app: &App) -> f32 {
    if shown(app) { crate::c_mix_link::height(app.deck_count().into(), app.prefs.mixx.mpl.show_time_scale) } else { 0.0 }
}

/// After the stacked waveforms are drawn: the ranges Automix fades over, on decks 1 and 2.
pub fn after_waves(app: &mut App, ui: &mut Ui) {
    for d in 0..2 {
        crate::ui_automix::wave_overlay(app, ui, d);
    }
}

/// One lane's waveform: the deck's track from `v0` seconds on, `pps` pt per second.
pub fn lane_wave(app: &App, p: &Painter, lr: Rect, d: usize, v0: f64, pps: f64, four: bool) {
    let dk = app.deck_of(d as u8);
    let Some(w) = dk.wave.as_ref() else { return };
    let mid = lr.center().y;
    let full = lr.height() - if four { 18.0 } else { 30.0 };
    let mut detail = crate::ui_wave::Detail::new(w, app.prefs.wave_color, Some(dk));
    detail.paint(p, crate::ui_wave::Lane {
        range: lr.min.x..lr.max.x, baseline: mid, vertical: false, half: false, down: false,
        full, duration: dk.duration, pps, zero: f64::from(lr.min.x) - v0 * pps,
    });
}

/// Preferences > Controller > MIX POINT LINK (reference preferences/12).
pub fn prefs_page(app: &mut App, ui: &mut Ui) {
    use kit::{card, radio, separator, sub, toggle};
    let before = app.prefs.mixx.mpl.clone();
    let (band, _) = ui.allocate_exact_size(vec2(ui.available_width().min(kit::CARD_W), 43.0), Sense::hover());
    let mut head = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(pos2(band.min.x + 20.0, band.min.y + 19.5), pos2(band.max.x, band.max.y + 8.0))).layout(egui::Layout::left_to_right(egui::Align::Min)));
    kit::toggle_raw(&mut head, &mut app.prefs.mixx.mpl.enable, "Enable MIX POINT LINK Function");
    let m = &mut app.prefs.mixx.mpl;
    card(ui, "MIX IN/MIX OUT", |ui| {
        sub(ui, "Default MIX POINT Setting");
        if radio(ui, m.default_type == MODE_IN, "MIX IN") {
            m.default_type = MODE_IN;
        }
        if radio(ui, m.default_type != MODE_IN, "MIX OUT") {
            m.default_type = MODE_OUT;
        }
        separator(ui);
        kit::indent(ui, 84.0);
        toggle(ui, &mut m.auto_change, "Automatically switches between MIX IN/MIX OUT");
    });
    card(ui, "Time scale", |ui| {
        toggle(ui, &mut m.show_time_scale, "Display time");
    });
    card(ui, "Grids display", |ui| {
        toggle(ui, &mut m.show_grid, "Display grids");
        ui.add_space(1.0);
        separator(ui);
        toggle(ui, &mut m.grid_when_enlarged, "Display only when waveform is enlarged");
    });
    kit::card_help(ui, "Automatic BEAT/BPM SYNC Setting", Some(HELP_SYNC), |ui| {
        toggle(ui, &mut m.bpm_sync_auto, "Automatically changes the BEAT/BPM SYNC setting");
    });
    card(ui, "Zoom range", |ui| {
        toggle(ui, &mut m.zoom_out_limit, "Automatically limits the zoom out range");
    });
    if app.prefs.mixx.mpl != before {
        app.save_prefs();
    }
}
