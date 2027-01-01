//! The fonts of the app, for the letters that the C library draws (c_text.rs).
//!
//! Inter (assets/fonts) is always there. Arial, the face of rekordbox's own windows, or a free font of the same widths comes
//! before it when one is installed (see desktop.rs). What neither has is taken from the next font in the list.

use crate::gui::FontFamily::{self, Name, Proportional};
use std::sync::Arc;

pub struct Font {
    pub bytes: &'static [u8],
    /// In a file with more than one.
    pub index: u32,
    /// How large its letters are drawn.
    pub scale: f32,
    /// Letters that are not taken from it, the first and the last; 0: none.
    pub skip: [u32; 2],
}

/// Each family with its fonts.
pub type Families = Vec<(FontFamily, Vec<Arc<Font>>)>;

fn file(bytes: &'static [u8], scale: f32, skip: [u32; 2]) -> Arc<Font> {
    Arc::new(Font { bytes, index: 0, scale, skip })
}

fn installed(f: crate::desktop::Face) -> Arc<Font> {
    // (They are read once, and stay until the program ends.)
    Arc::new(Font { bytes: Box::leak(f.bytes.into_boxed_slice()), index: f.index, scale: 1.0, skip: [0; 2] })
}

/// Reads them the first time.
pub fn load() -> Families {
    static ALL: std::sync::OnceLock<Families> = std::sync::OnceLock::new();
    ALL.get_or_init(read).clone()
}

fn read() -> Families {
    let inter = file(include_bytes!("../assets/fonts/Inter-Regular.ttf"), 1.0, [0; 2]);
    let inter_bold = file(include_bytes!("../assets/fonts/Inter-Bold.ttf"), 1.0, [0; 2]);
    let mut others = vec![
        file(include_bytes!("../assets/fonts/Ubuntu-Light.ttf"), 1.0, [0; 2]),
        file(include_bytes!("../assets/fonts/NotoEmoji-Regular.ttf"), 0.81, [0; 2]),
        // (Its wide letters S to Y are wrong.)
        file(include_bytes!("../assets/fonts/emoji-icon-font.ttf"), 0.9, ['Ｓ' as u32, 'Ｙ' as u32]),
    ];
    others.extend(crate::desktop::japanese().map(installed));
    let [arial, arial_bold] = [false, true].map(|bold| crate::desktop::arial(bold).map(installed));
    crate::prefs_font::install(arial.is_some() && arial_bold.is_some());
    let list = |first: Option<Arc<Font>>, then: Arc<Font>| -> Vec<Arc<Font>> { first.into_iter().chain([then]).chain(others.iter().cloned()).collect() };
    let (regular, bold) = (list(arial, inter.clone()), list(arial_bold, inter_bold.clone()));
    let (inter, inter_bold) = (list(None, inter), list(None, inter_bold));
    // "bold": titles; "rb" and "rb-bold": the browser; "caps": labels of the header and the
    // player (EXPORT, CUE, MEMORY, …); "arial": the Performance decks (ui_perf_layouts.rs);
    // "inter" and "inter-bold": the dialogs (see ui_kit.rs); "pref" and "pref-bold": the
    // Preferences window (see prefs_font.rs).
    let named = [("rb", &regular), ("arial", &regular), ("pref", &regular), ("bold", &bold), ("rb-bold", &bold), ("caps", &bold), ("pref-bold", &bold), ("inter", &inter), ("inter-bold", &inter_bold)];
    std::iter::once((Proportional, regular.clone())).chain(named.map(|(name, fonts)| (Name(name.into()), fonts.clone()))).collect()
}

/// The same for egui, which draws the old side in the tests.
#[cfg(test)]
pub fn for_egui(families: &Families) -> egui::FontDefinitions {
    let mut all = egui::FontDefinitions::empty();
    all.families.clear();
    for (family, fonts) in families {
        // (egui does not leave out the letters of `skip`.)
        let names = fonts.iter().map(|f| format!("{:p}", Arc::as_ptr(f)));
        for (name, f) in names.clone().zip(fonts) {
            let mut data = egui::FontData { font: f.bytes.into(), index: f.index, tweak: Default::default() };
            data.tweak.scale = f.scale;
            all.font_data.insert(name, Arc::new(data));
        }
        all.families.insert(family.clone().into(), names.collect());
    }
    let regular = all.families[&Proportional.into()].clone();
    all.families.insert(FontFamily::Monospace.into(), regular);
    all
}
