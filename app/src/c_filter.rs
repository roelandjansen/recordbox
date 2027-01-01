//! The stars and the colours of the filter over the list of tracks, from the C library (c/ui/filter.h).

use crate::c_controls::Area;
use crate::c_panel::{show_in, Pictures, RawPanel};
use crate::c_react;
use crate::gui::{vec2, Color32, Sense};
use crate::ui::Ui;

const COLORS: usize = 8;

/// struct fx_text.
#[repr(C)]
struct RawText {
    text: *const u8,
    length: usize,
}

#[repr(C)]
struct RawColors {
    colors: [Color32; COLORS],
    names: [RawText; COLORS],
    chosen: [bool; COLORS],
}

extern "C" {
    fn filter_stars_show(p: *mut RawPanel, r: Area, rating: u32) -> u32;
    fn filter_colors_show(p: *mut RawPanel, r: Area, f: *const RawColors) -> u32;
}

// SAFETY, for both calls of C here: what they are given lives until they return.

/// Returns the star that was clicked, from 1.
pub fn stars(ui: &mut Ui, rating: u8) -> Option<u8> {
    let (r, _) = c_react::space(ui, vec2(67.0, 16.0), Sense::hover());
    let clicked = show_in(ui, ui.id().with("filter_stars"), r, &Pictures::default(), |p, r| unsafe { filter_stars_show(p, r, rating.into()) }).0;
    (clicked > 0).then_some(clicked as u8)
}

/// Returns the colour that was clicked, from 1. `chosen` has a bit for each, `names` are their tips.
pub fn colors(ui: &mut Ui, colors: [Color32; COLORS], chosen: u16, names: Option<[&str; COLORS]>) -> Option<u8> {
    let (r, _) = c_react::space(ui, vec2(147.0, 14.0), Sense::hover());
    let names = names.unwrap_or([""; COLORS]).map(|n| RawText { text: n.as_ptr(), length: n.len() });
    let raw = RawColors { colors, names, chosen: std::array::from_fn(|n| chosen >> (n + 1) & 1 == 1) };
    let clicked = show_in(ui, ui.id().with("filter_colors"), r, &Pictures::default(), |p, r| unsafe { filter_colors_show(p, r, &raw) }).0;
    (clicked > 0).then_some(clicked as u8)
}
