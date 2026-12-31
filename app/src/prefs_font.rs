//! The face and text metrics of rekordbox's Preferences window.
//!
//! The face: measured on the 7.2.19 captures (`rekordbox-reference/preferences`), the window's
//! text is Arial, regular and bold. Rendered at the size JUCE gives it, a card heading
//! ("Memory Cue Call Lock", "Deck track information display") correlates 0.97 with Arial Bold
//! and 0.53 with Inter Bold, and line widths agree with Arial within 1 px in 900 where Inter
//! is 3 % too narrow. The binary names only "Arial" besides the system faces, which agrees.
//!
//! The size: JUCE's `Font(h)` is `h` points from ascender to descender, not `h` points per em.
//! Arial's ascender and descender are 1854 and 434 of 2048 units, so its em size is
//! `h * 2048 / 2288`. rekordbox's sizes in the code are 20 (card headings, bold), 18 (sub
//! headings, bold), 16 (labels, dropdown values), 14 (slider end labels) and 0.85 x the row
//! height for the captions of switches, radio buttons and check boxes (16.15 in a 19 pt row).
//!
//! Arial, or a free font of the same widths (Liberation Sans, Arimo), is used where installed.
//! Without it the bundled Inter stands in, at the size that gives the same height.

use eframe::egui;
use egui::{pos2, Color32, FontId, Rect};
use std::sync::atomic::{AtomicBool, Ordering};

static ARIAL: AtomicBool = AtomicBool::new(false);

/// Registers the families "pref" and "pref-bold" (called from `theme::apply`, which has
/// registered the fonts).
pub fn install(fonts: &mut egui::FontDefinitions) {
    let mut ok = true;
    for (fam, face, fallback) in [("pref", "arial", "inter"), ("pref-bold", "arial-bold", "inter-bold")] {
        let mut list = vec![];
        if fonts.font_data.contains_key(face) {
            list.push(face.to_owned());
        } else {
            ok = false;
        }
        list.extend(fonts.families.get(&egui::FontFamily::Name(fallback.into())).cloned().unwrap_or_default());
        fonts.families.insert(egui::FontFamily::Name(fam.into()), list);
    }
    ARIAL.store(ok, Ordering::Relaxed);
}

/// Em size per point of JUCE font height.
pub(crate) fn em_per_h() -> f32 {
    if ARIAL.load(Ordering::Relaxed) { 2048.0 / 2288.0 } else { 2048.0 / 2480.0 }
}

/// The regular face at JUCE font height `h`.
pub fn pref(h: f32) -> FontId {
    FontId::new(h * em_per_h(), egui::FontFamily::Name("pref".into()))
}

/// The bold face at JUCE font height `h`.
pub fn pref_bold(h: f32) -> FontId {
    FontId::new(h * em_per_h(), egui::FontFamily::Name("pref-bold".into()))
}

/// Where JUCE puts text in its box (`juce::Justification`: 9, 33, 36, 34, 10).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Just {
    TopLeft,
    Left,
    Centre,
    Right,
    TopRight,
}

/// The width `s` takes at JUCE height `h`, and `h` for each of its lines.
pub fn size(ui: &egui::Ui, s: &str, h: f32, bold: bool) -> egui::Vec2 {
    crate::c_text::size(ui.ctx(), s, h, bold)
}

/// What `juce::Font(h).getStringWidth(s)` gives.
pub fn width(ui: &egui::Ui, s: &str, h: f32, bold: bool) -> f32 {
    size(ui, s, h, bold).x
}

/// Draws text as `juce::Graphics::drawText(s, r, just)` does at font height `h`; returns the
/// rectangle the text takes.
pub fn draw(ui: &egui::Ui, r: Rect, s: &str, h: f32, bold: bool, color: Color32, just: Just) -> Rect {
    crate::c_text::draw(ui.painter(), r, s, h, bold, color, just)
}

/// A `juce::Label` at `r`: the text sits inside its 1 pt (top, bottom) and 5 pt (left, right)
/// border.
pub fn label(ui: &egui::Ui, r: Rect, s: &str, h: f32, bold: bool, color: Color32, just: Just) -> Rect {
    draw(ui, Rect::from_min_max(pos2(r.min.x + 5.0, r.min.y + 1.0), pos2(r.max.x - 5.0, r.max.y - 1.0)), s, h, bold, color, just)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn juce_heights_become_em_sizes() {
        // Without the font loaded the stand-in factor applies; with Arial, 20 -> 17.9 pt.
        ARIAL.store(true, Ordering::Relaxed);
        assert!((pref_bold(20.0).size - 17.902).abs() < 0.01);
        assert!((pref(0.85 * 19.0).size - 14.456).abs() < 0.01);
        assert!((pref(14.0).size - 12.531).abs() < 0.01);
    }
}
