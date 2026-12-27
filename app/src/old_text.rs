//! The texts of Preferences as egui drew them before c/ui/label.c did: what the test of c_text.rs compares with.

use crate::prefs_font::{pref, pref_bold, Just};
use eframe::egui;
use egui::{pos2, Color32, Rect};

/// Text laid out at JUCE height `h`; lines are `h` apart, and the top of the galley is the
/// font's ascender line, as in a JUCE text box.
pub fn galley(ui: &egui::Ui, s: &str, h: f32, bold: bool, color: Color32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::default();
    let mut f = egui::TextFormat::simple(if bold { pref_bold(h) } else { pref(h) }, color);
    f.line_height = Some(h);
    // egui draws a font at a whole number of pixels from ascender to descender (16.15 pt on
    // a Retina display becomes 32 px instead of 32.3), which would make a line about 1 %
    // short. The difference is put back between the letters (Arial's letters average 0.52 em).
    let px = h * ui.ctx().pixels_per_point();
    if px >= 1.0 {
        f.extra_letter_spacing = (px / px.round() - 1.0) * 0.52 * h * crate::prefs_font::em_per_h();
    }
    job.append(s, 0.0, f);
    job.wrap.max_width = f32::INFINITY;
    ui.painter().layout_job(job)
}

/// What `juce::Font(h).getStringWidth(s)` gives.
pub fn width(ui: &egui::Ui, s: &str, h: f32, bold: bool) -> f32 {
    galley(ui, s, h, bold, Color32::WHITE).size().x
}

/// Height of a galley made by `galley` (its rows are `h` apart, the last one included).
pub fn height(g: &egui::Galley, h: f32) -> f32 {
    g.rows.len().max(1) as f32 * h
}

/// Draws text as `juce::Graphics::drawText(s, r, just)` does at font height `h`; returns the
/// rectangle the text takes.
pub fn draw(ui: &egui::Ui, r: Rect, s: &str, h: f32, bold: bool, color: Color32, just: Just) -> Rect {
    let g = galley(ui, s, h, bold, color);
    let (w, th) = (g.size().x, height(&g, h));
    let x = match just {
        Just::TopLeft | Just::Left => r.min.x,
        Just::Centre => r.center().x - w / 2.0,
        Just::Right | Just::TopRight => r.max.x - w,
    };
    let y = match just {
        Just::TopLeft | Just::TopRight => r.min.y,
        _ => r.center().y - th / 2.0,
    };
    // (Bold text lands half a point above rekordbox's with egui's pixel rounding of the
    // baseline: measured on every heading of the captures.)
    let y = if bold { y + 0.5 } else { y };
    ui.painter().galley(pos2(x, y), g, color);
    Rect::from_min_size(pos2(x, y), egui::vec2(w, th))
}
