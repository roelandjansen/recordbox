//! Colours and sizes measured from the original's skins and screenshots (sRGB), and the
//! Dark / Light appearance (rekordbox's `ColorThemeMode` 1 / 2).
//!
//! A themed colour is a [`Tc`]: its Dark and its Light value. The appearance is one flag
//! ([`is_light`]), set once per frame by [`sync`]; `Tc::c()` picks the value, so reading a
//! token costs a load and a select. The flag and all shared values are in C (c/ui/theme.h, theme_list.h). Light
//! values come from rekordbox's colour table (`colorTheme::colorThemeColourId`, 306 ids,
//! `checks/re-7.2.19/preferences-skins-colours.tsv`); docs/theme.md names the id of each token
//! (`checks/ui-compare/light-2026-11-28/colour-inventory.tsv` has every site). Colours rekordbox
//! keeps in both appearances (waveforms, hot cues, the accent blue, selection) are `fixed`.

use eframe::egui;
use egui::Color32;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

pub const fn hex(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

extern "C" {
    /// In c/ui/theme.c.
    #[link_name = "theme_light"]
    static LIGHT: AtomicBool;
}
// C has it as an atomic_bool.
const _: () = assert!(size_of::<AtomicBool>() == 1);

fn light_flag() -> &'static AtomicBool {
    // SAFETY: a value of C, which is only used as an atomic one there too.
    unsafe { &LIGHT }
}

/// The Light appearance is drawn this frame.
#[inline(always)]
pub fn is_light() -> bool {
    light_flag().load(Relaxed)
}

/// A themed colour: `.0` in Dark, `.1` in Light.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Tc(pub Color32, pub Color32);

/// A themed colour from two `0xRRGGBB` values (Dark, Light).
pub const fn tc(dark: u32, light: u32) -> Tc {
    Tc(hex(dark), hex(light))
}

#[cfg(test)]
/// A colour that is the same in both appearances.
pub const fn fixed(v: u32) -> Tc {
    Tc(hex(v), hex(v))
}

impl Tc {
    /// The value for the appearance drawn this frame.
    #[inline(always)]
    pub fn c(self) -> Color32 {
        self.pick(is_light())
    }
    /// The value for the given appearance.
    #[inline(always)]
    pub fn pick(self, light: bool) -> Color32 {
        if light { self.1 } else { self.0 }
    }
    #[inline]
    pub fn gamma_multiply(self, f: f32) -> Color32 {
        self.c().gamma_multiply(f)
    }
    #[inline]
    pub fn linear_multiply(self, f: f32) -> Color32 {
        self.c().linear_multiply(f)
    }
    #[inline]
    pub fn additive(self) -> Color32 {
        self.c().additive()
    }
    #[inline]
    pub fn r(self) -> u8 {
        self.c().r()
    }
    #[inline]
    pub fn g(self) -> u8 {
        self.c().g()
    }
    #[inline]
    pub fn b(self) -> u8 {
        self.c().b()
    }
    #[inline]
    pub fn a(self) -> u8 {
        self.c().a()
    }
    #[inline]
    pub fn to_array(self) -> [u8; 4] {
        self.c().to_array()
    }
    #[inline]
    pub fn lerp_to_gamma(self, other: Color32, t: f32) -> Color32 {
        self.c().lerp_to_gamma(other, t)
    }
}

impl From<Tc> for Color32 {
    #[inline(always)]
    fn from(t: Tc) -> Color32 {
        t.c()
    }
}

impl From<Tc> for egui::Rgba {
    #[inline]
    fn from(t: Tc) -> egui::Rgba {
        t.c().into()
    }
}

impl PartialEq<Color32> for Tc {
    fn eq(&self, o: &Color32) -> bool {
        self.c() == *o
    }
}

impl PartialEq<Tc> for Color32 {
    fn eq(&self, o: &Tc) -> bool {
        *self == o.c()
    }
}

/// While alive, tokens resolve to their Dark values (when `on`). rekordbox fills a selected row
/// with fixed blues (#1473EB focused, #294C69 not: `ListViewer::paintRowBackground`
/// 0x1003f24c0, `CustomItemComponent::paint` 0x100a21534) and draws its text white in both
/// appearances (`ListViewer::findTextColour` 0x1003efb70, `CustomItemComponent::findItemTextColour`
/// 0x100a21374), so a selected row is drawn as in Dark.
pub struct DarkScope(bool);

pub fn dark_scope(on: bool) -> DarkScope {
    DarkScope(if on { light_flag().swap(false, Relaxed) } else { is_light() })
}

/// What `ctx` was set to, for something over all else that is asked for while a selected row is drawn, such as its menu.
pub fn window_scope(ctx: &egui::Context) -> DarkScope {
    DarkScope(light_flag().swap(!ctx.style().visuals.dark_mode, Relaxed))
}

impl Drop for DarkScope {
    fn drop(&mut self) {
        light_flag().store(self.0, Relaxed);
    }
}

/// Sets the appearance for this frame (`ColorThemeMode` 2 = Light). rekordbox draws EDIT mode
/// in Dark whatever the setting (`MainComponent::changeModeToEdit` 0x10098865c), and applies a
/// change at once, without a restart (`MainComponent::replaceCustomColorTheme` 0x100975dbc).
pub fn sync(ctx: &egui::Context, light: bool) {
    if light_flag().swap(light, Relaxed) != light {
        let mut style = (*ctx.style()).clone();
        visuals(&mut style.visuals);
        ctx.set_style(style);
        ctx.request_repaint();
    }
}

/// The Light value of a grey `0xRRGGBB` drawn where no rekordbox colour id was traced for the
/// surface: what most of the table's ids with the nearest Dark grey turn into (counts are
/// "ids with that Light value / ids with that Dark grey" among the 0x030000xx rows). Colours
/// that are not grey are not themed and keep their value.
pub const fn ramp(v: u32) -> u32 {
    let (r, g, b) = ((v >> 16) & 0xFF, (v >> 8) & 0xFF, v & 0xFF);
    let (lo, hi) = (min3(r, g, b), max3(r, g, b));
    // (Near-greys such as #242427 count as the grey of their mean.)
    if hi - lo > 6 {
        return v;
    }
    let (grey, mut i) = ((r + g + b) / 3, 0);
    while grey > GREYS[i].0 {
        i += 1;
    }
    GREYS[i].1
}

const fn min3(a: u32, b: u32, c: u32) -> u32 {
    let m = if a < b { a } else { b };
    if m < c { m } else { c }
}

const fn max3(a: u32, b: u32, c: u32) -> u32 {
    let m = if a > b { a } else { b };
    if m > c { m } else { c }
}

/// A grey themed by [`ramp`].
pub const fn gr(v: u32) -> Tc {
    tc(v, ramp(v))
}

/// A grey themed by [`ramp`], for the appearance drawn now.
#[inline(always)]
pub fn gy(v: u32) -> Color32 {
    gr(v).c()
}

// ---- The palette and the sizes, from c/ui/theme_list.h (see build.rs).

// (Some are only for C so far.)
#[allow(dead_code)]
mod list {
    use super::{hex, tc, Tc};
    use eframe::egui::Color32;
    include!(concat!(env!("OUT_DIR"), "/theme_list.rs"));
}
pub use list::*;

pub fn label_color(i: u8) -> Color32 {
    let c = crate::model::COLOR_RGB[(i as usize).min(8)];
    Color32::from_rgb(c[0], c[1], c[2])
}

pub fn hotcue_color(i: u8) -> Color32 {
    let c = crate::model::hotcue_rgb(i);
    Color32::from_rgb(c[0], c[1], c[2])
}

#[cfg(test)]
/// Caps-label font (Arial Bold) at `size` pt.
pub fn caps(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("caps".into()))
}

/// Bold system font at `size` pt.
pub fn bold(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("bold".into()))
}

/// rekordbox's browser face (Helvetica; the references fit it at 10.5 pt) at `size` pt.
pub fn rb(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("rb".into()))
}

/// Bold of the browser face.
pub fn rb_bold(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("rb-bold".into()))
}

pub fn apply(ctx: &egui::Context) {
    use egui::FontFamily::Name;
    let mut fonts = egui::FontDefinitions::default();
    let data = |f: crate::desktop::Face| {
        let mut fd = egui::FontData::from_owned(f.bytes);
        fd.index = f.index;
        std::sync::Arc::new(fd)
    };
    // Inter (SIL Open Font License, assets/fonts) is always there. Arial, the face of
    // rekordbox's own windows, or a free font of the same widths comes before it when one is
    // installed (families "arial" and "arial-bold", see desktop.rs).
    for (name, bytes) in [("inter", &include_bytes!("../assets/fonts/Inter-Regular.ttf")[..]), ("inter-bold", &include_bytes!("../assets/fonts/Inter-Bold.ttf")[..])] {
        fonts.font_data.insert(name.to_owned(), std::sync::Arc::new(egui::FontData::from_static(bytes)));
    }
    for (name, bold) in [("arial", false), ("arial-bold", true)] {
        if let Some(f) = crate::desktop::arial(bold) {
            fonts.font_data.insert(name.to_owned(), data(f));
        }
    }
    let mut base = fonts.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default();
    if let Some(f) = crate::desktop::japanese() {
        fonts.font_data.insert("japanese".to_owned(), data(f));
        base.push("japanese".to_owned());
    }
    let list = |faces: &[&str]| -> Vec<String> { faces.iter().filter(|f| fonts.font_data.contains_key(**f)).map(|f| f.to_string()).chain(base.iter().cloned()).collect() };
    let (regular, bold, inter, inter_bold) = (list(&["arial", "inter"]), list(&["arial-bold", "inter-bold"]), list(&["inter"]), list(&["inter-bold"]));
    fonts.families.insert(egui::FontFamily::Proportional, regular.clone());
    // "bold": titles; "rb" and "rb-bold": the browser; "caps": labels of the header and the
    // player (EXPORT, CUE, MEMORY, …); "arial": the Performance decks (ui_perf_layouts.rs);
    // "inter" and "inter-bold": the dialogs (see ui_kit.rs).
    for (name, faces) in [("bold", &bold), ("rb", &regular), ("rb-bold", &bold), ("caps", &bold), ("arial", &regular), ("inter", &inter), ("inter-bold", &inter_bold)] {
        fonts.families.insert(Name(name.into()), faces.clone());
    }
    // The face of rekordbox's Preferences window (families "pref" and "pref-bold", see prefs_font.rs).
    crate::prefs_font::install(&mut fonts);
    crate::c_text::install(&fonts);
    crate::c_react::install(ctx);
    ctx.set_fonts(fonts);
    let mut style = (*ctx.style()).clone();
    use egui::{FontFamily::Proportional, FontId, TextStyle};
    style.text_styles = [
        (TextStyle::Small, FontId::new(TEXT_SMALL, Proportional)),
        (TextStyle::Body, FontId::new(TEXT_BODY, Proportional)),
        (TextStyle::Button, FontId::new(TEXT_BODY, Proportional)),
        (TextStyle::Heading, FontId::new(TEXT_HEADING, Proportional)),
        (TextStyle::Monospace, FontId::new(TEXT_BODY, egui::FontFamily::Monospace)),
    ]
    .into();
    visuals(&mut style.visuals);
    style.spacing.item_spacing = egui::vec2(GAP_X, GAP_Y);
    style.spacing.button_padding = egui::vec2(BUTTON_PAD_X, BUTTON_PAD_Y);
    style.spacing.scroll.bar_width = SCROLL_BAR;
    ctx.set_style(style);
}

/// egui's own widget colours for the appearance drawn now.
fn visuals(v: &mut egui::Visuals) {
    *v = if is_light() { egui::Visuals::light() } else { egui::Visuals::dark() };
    v.panel_fill = BG2.c();
    v.window_fill = BG2.c();
    v.extreme_bg_color = EXTREME.c();
    v.faint_bg_color = BG1.c();
    v.override_text_color = Some(TEXT.c());
    v.selection.bg_fill = BLUE.c();
    v.selection.stroke = egui::Stroke::new(1.0_f32, ON_ACCENT);
    v.widgets.noninteractive.bg_fill = BG2.c();
    v.widgets.inactive.bg_fill = THUMB.c();
    v.widgets.inactive.weak_bg_fill = BTN.c();
    v.widgets.hovered.bg_fill = HOVER.c();
    v.widgets.hovered.weak_bg_fill = HOVER.c();
    v.widgets.active.bg_fill = BLUE.c();
    v.widgets.active.weak_bg_fill = BLUE.c();
    v.window_stroke = egui::Stroke::new(1.0_f32, WIN_EDGE);
    crate::ui_feel::text_look(v);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_values_are_the_old_constants() {
        // The Dark side of every themed constant is the colour recordbox drew before.
        for (t, v) in [(BG, 0x000000), (BG1, 0x0F0F0F), (BG2, 0x1E1E1E), (BTN, 0x282828), (SCROLL, 0x323232), (OFF, 0x646464), (DIM, 0x969696), (DIM2, 0xAAAAAA), (TEXT, 0xF0F0F0), (WHITE, 0xFFFFFF), (BLUE, 0x1473EB), (ROW_SEL, 0x294C6A), (TREE_ICON, 0xA0A0A0), (HEADER, 0x0F0F0F)] {
            assert_eq!(t.0, hex(v));
        }
        assert_eq!(gr(0x3A3A3A).0, hex(0x3A3A3A));
    }

    #[test]
    fn ramp_follows_the_table() {
        assert_eq!(ramp(0x000000), 0xFFFFFF);
        assert_eq!(ramp(0x1E1E1E), 0xF0F0F0);
        assert_eq!(ramp(0x282828), 0xC8C8C8);
        assert_eq!(ramp(0x323232), 0xBEBEBE);
        assert_eq!(ramp(0x969696), 0x000000);
        assert_eq!(ramp(0xAAAAAA), 0x9B9B9B);
        assert_eq!(ramp(0xFFFFFF), 0x000000);
        // near-grey: the grey of its mean; colours are not themed
        assert_eq!(ramp(0x242427), 0xC8C8C8);
        assert_eq!(ramp(0x1473EB), 0x1473EB);
        assert_eq!(ramp(0xFFB937), 0xFFB937);
    }

    #[test]
    fn tc_picks_by_appearance() {
        let t = tc(0x101010, 0xEEEEEE);
        assert_eq!(t.pick(false), hex(0x101010));
        assert_eq!(t.pick(true), hex(0xEEEEEE));
        assert_eq!(WAVE_BG.pick(true), hex(0x000000));
    }

    /// The colours before they were in c/ui/theme_list.h.
    #[test]
    fn colours_are_the_old_ones() {
        #[rustfmt::skip]
        let old = [
            (BG, tc(0x000000, 0xFFFFFF)),
            (PREF_CAT, tc(0xAAAAAA, 0x000000)),
            (INFO_LBL, tc(0xAAAAAA, 0x000000)),
            (HEADER, tc(0x0F0F0F, 0xF0F0F0)),
            (FIELD, tc(0x000000, 0xE1E1E1)),
            (SLOT, tc(0x000000, 0xFFFFFF)),
            (BG1, tc(0x0F0F0F, 0xFFFFFF)),
            (BG2, tc(0x1E1E1E, 0xF0F0F0)),
            (BTN, tc(0x282828, 0xC8C8C8)),
            (SCROLL, tc(0x323232, 0xC8C8C8)),
            (OFF, tc(0x646464, 0x646464)),
            (DIM, tc(0x969696, 0x000000)),
            (DIM2, tc(0xAAAAAA, 0x9B9B9B)),
            (TEXT, tc(0xF0F0F0, 0x000000)),
            (WHITE, tc(0xFFFFFF, 0x000000)),
            (ON_ACCENT, fixed(0xFFFFFF)),
            (BLUE, fixed(0x1473EB)),
            (BEAT_BLUE, fixed(0x007DE1)),
            (ROW_SEL, fixed(0x294C6A)),
            (TILE_ON, fixed(0x1473EB)),
            (WAVE_BG, fixed(0x000000)),
            (ZOOM_BG, tc(0x000000, 0xFFFFFF)),
            (TREE_ICON, tc(0xA0A0A0, 0x000000)),
            (Tc(CUE_ORANGE, CUE_ORANGE), fixed(0xFFB937)),
            (Tc(PLAY_GREEN, PLAY_GREEN), fixed(0x2DD728)),
            (Tc(CUE_MARK, CUE_MARK), fixed(0xF8A030)),
            (Tc(LOOP, LOOP), fixed(0xFF8205)),
            (Tc(BAR_RED, BAR_RED), fixed(0xFF0000)),
            (Tc(CAUTION_BG, CAUTION_BG), fixed(0x571718)),
            (Tc(CAUTION_TX, CAUTION_TX), fixed(0xE04848)),
            (Tc(WAVE_LOW, WAVE_LOW), fixed(0x0055E1)),
            (Tc(WAVE_MID, WAVE_MID), fixed(0xFFA202)),
            (Tc(WAVE_HIGH, WAVE_HIGH), fixed(0xF4EAD5)),
            (HOVER, tc(0x3A3A3A, 0xFFFFFF)),
            (WIN_EDGE, tc(0x3A3A3A, 0xBEBEBE)),
            (EXTREME, tc(0x000000, 0xE1E1E1)),
            (THUMB, tc(0x282828, 0x969696)),
            (READOUT_BG, tc(0x242424, 0xFFFFFF)),
            (READOUT_EDGE, tc(0x4A4A4A, 0xA0A0A0)),
            (READOUT_TX, tc(0xFFFFFF, 0x000000)),
            (ROW_HOVER, tc(0x232323, 0xE6E6E6)),
            (DROP_WASH, tc(0x1473EB, 0x1473EB)),
            (SHADOW, tc(0x000000, 0x000000)),
            (GUIDE, tc(0x1473EB, 0x1473EB)),
            (FOCUS_RING, tc(0x3C8CFF, 0x1473EB)),
            (CARET, tc(0xC0DEFF, 0x00537D)),
            (SEP, tc(0x323232, old_ramp(0x323232))),
            (GREY, tc(0x969696, old_ramp(0x969696))),
            (ARROW, tc(0x878787, old_ramp(0x878787))),
        ];
        for (i, (now, before)) in old.into_iter().enumerate() {
            assert_eq!((now.0, now.1), (before.0, before.1), "colour {i}");
        }
        for v in (0..=0xFFFFFFu32).step_by(7).chain((0..256).map(|g| g * 0x010101)) {
            assert_eq!(ramp(v), old_ramp(v), "{v:06x}");
        }
    }

    const fn old_ramp(v: u32) -> u32 {
        let (r, g, b) = ((v >> 16) & 0xFF, (v >> 8) & 0xFF, v & 0xFF);
        let (lo, hi) = (min3(r, g, b), max3(r, g, b));
        // (Near-greys such as #242427 count as the grey of their mean.)
        if hi - lo > 6 {
            return v;
        }
        match (r + g + b) / 3 {
            0x00..=0x07 => 0xFFFFFF, // #000000: #FFFFFF 18/33
            0x08..=0x14 => 0xFFFFFF, // #0F0F0F: #FFFFFF 5/9
            0x15..=0x1B => 0xFFFFFF, // #191919: #FFFFFF 6/12
            0x1C..=0x23 => 0xF0F0F0, // #1E1E1E: #F0F0F0 10/11
            0x24..=0x2D => 0xC8C8C8, // #282828: #C8C8C8 14/16
            0x2E..=0x3F => 0xBEBEBE, // #323232: #BEBEBE 11/40 (#C8C8C8 10)
            0x40..=0x4F => 0xC8C8C8, // #4B4B4B: #C8C8C8 2/5
            0x50..=0x5C => 0x787878, // #555555: #787878 2/5 (#646464 2)
            0x5D..=0x6E => 0x000000, // #646464: #000000 10/19
            0x6F..=0x79 => 0x787878, // #787878: #787878 1/1
            0x7A..=0x81 => 0x000000, // #7D7D7D: #000000 7/10
            0x82..=0x8E => 0x000000, // #878787: #000000 8/9
            0x8F..=0x9A => 0x000000, // #969696: #000000 8/14
            0x9B..=0xA4 => 0x000000, // #A0A0A0: #000000 4/4
            0xA5..=0xB8 => 0x9B9B9B, // #AAAAAA: #9B9B9B 2/2
            0xB9..=0xD4 => 0x323232, // #C8C8C8: #323232 1/2 (#C8C8C8 1)
            _ => 0x000000,           // #E1E1E1, #F0F0F0, #FFFFFF: #000000 1/1, 1/1, 44/56
        }
    }
}
