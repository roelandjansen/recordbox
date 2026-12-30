//! The PAD EDITOR, from the C library (c/ui/pad_editor.h): which mode each of a controller's eight mode buttons is for, and
//! what the pads of USER 1 to 8 do. Here are its window, its lists and what they set.

use crate::app::App;
use crate::c_bar::Bars;
use crate::c_controls::Area;
use crate::c_list::Closes;
use crate::c_menu::Items;
use crate::c_panel::{show_in, Controls, Pictures, RawPanel};
use crate::pads::*;
use crate::theme::{hex, TEXT};
use eframe::egui::{self, vec2, AboveOrBelow, Id, Rect, Response, Sense, Ui, Vec2};

#[cfg(test)]
mod old;

const TABS: u32 = 2;
const MODES: usize = 8;
const PADS: usize = 16;

const TEMPLATES: u32 = 1;
const TAB: u32 = 2;
const MODE: u32 = 8;
const PAD: u32 = 16;

#[repr(C)]
#[derive(Clone, Copy)]
struct RawText {
    text: *const u8,
    length: usize,
}

impl From<&str> for RawText {
    fn from(s: &str) -> Self {
        RawText { text: s.as_ptr(), length: s.len() }
    }
}

#[repr(C)]
struct RawEditor {
    tab: u32,
    mode: u32,
    modes: [RawText; MODES],
    /// Of each pad what it is for, and its value.
    pads: [[RawText; 2]; PADS],
    own: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Used {
    clicked: u32,
    list: bool,
}

extern "C" {
    fn pad_editor_size() -> crate::c_controls::Point;
    fn pad_editor_show(p: *mut RawPanel, r: Area, e: *const RawEditor) -> Used;
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Editor {
    tab: u32,
    mode: u32,
    modes: [String; MODES],
    pads: [[String; 2]; PADS],
    /// The pads of this mode can be changed.
    own: bool,
}

fn size() -> Vec2 {
    let s = unsafe { pad_editor_size() };
    vec2(s.x, s.y)
}

impl Editor {
    fn show(&self, ui: &Ui, r: Rect) -> (Used, Controls) {
        let raw = RawEditor {
            tab: self.tab,
            mode: self.mode,
            modes: self.modes.each_ref().map(|s| s.as_str().into()),
            pads: self.pads.each_ref().map(|pad| pad.each_ref().map(|s| s.as_str().into())),
            own: self.own,
        };
        show_in(ui, ui.id().with("pad_editor"), r, &Pictures::default(), |p, r| unsafe { pad_editor_show(p, r, &raw) })
    }
}

/// Its window, while it is open.
pub fn window(app: &mut App, ctx: &egui::Context) {
    if !app.pads.editor_open {
        return;
    }
    fill_editor_modes(&mut app.prefs.pads.editor_modes);
    let mut open = true;
    // (Its colours are the same in both appearances, and so are those of its lists.)
    let _dark = crate::theme::dark_scope(true);
    let title = egui::RichText::new("PAD EDITOR").color(TEXT.0);
    let frame = egui::Frame::window(&ctx.style()).inner_margin(0.0).fill(hex(0x323232));
    let mut changed = egui::Window::new(title).id(Id::new("pad_editor")).open(&mut open).resizable(false).collapsible(false).frame(frame).show(ctx, |ui| {
        let (r, _) = ui.allocate_exact_size(size(), Sense::hover());
        editor(app, ui, r)
    }).and_then(|w| w.inner).unwrap_or(false);
    // The decks' lists of modes have the USER modes that a button is for.
    let mut shown = [false; 8];
    for user in app.prefs.pads.editor_modes.iter().flatten().filter_map(|f| editor_user(f)) {
        shown[user] = true;
    }
    changed |= shown != app.prefs.pads.user_shown;
    app.prefs.pads.user_shown = shown;
    if changed {
        app.save_prefs();
    }
    app.pads.editor_open = open;
}

/// Returns whether its settings changed.
fn editor(app: &mut App, ui: &mut Ui, r: Rect) -> bool {
    let functions = pad_functions();
    let set = &app.prefs.pads;
    let (tab, mode) = (usize::from(set.editor_assign.min(1)), usize::from(set.editor_slot.min(7)));
    let modes: [String; MODES] = std::array::from_fn(|n| set.editor_modes[tab][n].clone());
    let user = editor_user(&modes[mode]);
    let items = user.map_or_else(|| mode_items(&modes[mode]), |u| app.user_items(u));
    let name = |f: &str| functions.iter().find(|x| x.0 == f).map_or_else(|| editor_mode_text(f).to_string(), |x| x.1.to_string());
    let now = Editor {
        tab: tab as u32,
        mode: mode as u32,
        modes: modes.each_ref().map(|f| editor_mode_text(f).to_string()),
        pads: std::array::from_fn(|n| items.get(n).map_or_else(Default::default, |i| [name(&i.function), i.value.clone()])),
        own: user.is_some(),
    };
    let (used, controls) = now.show(ui, r);

    let list = |kind: &str, n: usize| Id::new(("pad_editor_list", kind, n));
    let mut changed = used.clicked != 0;
    match used.clicked {
        0 => {}
        TEMPLATES => crate::c_list::toggle(ui.ctx(), list("templates", 0)),
        n if n >= PAD => crate::c_list::toggle(ui.ctx(), list("pad", (n - PAD) as usize)),
        n if n >= MODE => {
            app.prefs.pads.editor_slot = (n - MODE) as u8;
            if used.list {
                crate::c_list::toggle(ui.ctx(), list("mode", (n - MODE) as usize));
            }
        }
        n => app.prefs.pads.editor_assign = (n - TAB).min(TABS - 1) as u8,
    }
    for (n, now) in modes.iter().enumerate() {
        let Some(field) = controls.get(MODE + n as u32) else { continue };
        crate::c_list::show(ui, list("mode", n), field, AboveOrBelow::Below, Closes::Click, |ui| {
            if let Some(function) = choose_mode(ui, now) {
                app.prefs.pads.editor_modes[tab][n] = function.into();
                changed = true;
            }
        });
    }
    let Some(user) = user else { return changed };
    if let Some(field) = controls.get(TEMPLATES) {
        crate::c_list::show(ui, list("templates", 0), field, AboveOrBelow::Below, Closes::Click, |ui| templates(app, ui, user));
    }
    for (n, now) in items.iter().enumerate() {
        if let Some(field) = controls.get(PAD + n as u32) {
            pad_list(app, ui, list("pad", n), field, user, n, now, &functions);
        }
    }
    changed
}

fn choose_mode(ui: &mut Ui, now: &str) -> Option<&'static str> {
    let mut chosen = None;
    ui.set_min_width(160.0);
    for m in EDITOR_MODES {
        if m.function == "User1" {
            ui.line();
        }
        if ui.item_on(m.function == now, m.text).clicked() {
            chosen = Some(m.function);
        }
    }
    chosen
}

/// Gives the pads of a USER mode what those of another mode do.
fn templates(app: &mut App, ui: &mut Ui, user: usize) {
    ui.set_min_width(180.0);
    for m in EDITOR_MODES {
        let from = editor_user(m.function);
        let items = from.map_or_else(|| mode_items(m.function), |u| app.user_items(u));
        // (Not of a mode whose pads cannot be in another one, and not of itself.)
        if items.is_empty() || from == Some(user) {
            continue;
        }
        if m.function == "User1" || (m.function == "User2" && user == 0) {
            ui.line();
        }
        if ui.item(m.text).clicked() {
            for pad in 0..PADS {
                let item = items.get(pad).filter(|i| !i.function.is_empty());
                app.user_set_item(user, pad, item.map(|i| (i.function.as_str(), i.value.as_str())));
            }
        }
    }
}

type Functions = [(&'static str, &'static str, Vec<String>)];

#[allow(clippy::too_many_arguments)]
fn pad_list(app: &mut App, ui: &Ui, id: Id, field: &Response, user: usize, pad: usize, now: &PadItem, functions: &Functions) {
    crate::c_list::show(ui, id, field, AboveOrBelow::Below, Closes::Elsewhere, |ui| {
        ui.set_min_width(170.0);
        let mut chosen = None;
        for (function, name, values) in functions {
            ui.menu(*name, |ui| {
                egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                    for value in values {
                        if ui.item_on(now.function == *function && now.value == *value, value).clicked() {
                            chosen = Some(Some((*function, value.as_str())));
                            ui.close_menu();
                        }
                    }
                });
            });
        }
        ui.line();
        if ui.item("Reset").clicked() {
            chosen = Some(None);
        }
        if let Some(item) = chosen {
            app.user_set_item(user, pad, item);
            crate::c_list::close(ui.ctx());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_deck_side::tests::compare;
    use rand::rngs::StdRng;
    use rand::Rng;

    #[test]
    fn as_before() {
        let functions = pad_functions();
        let some = |rng: &mut StdRng| Editor {
            tab: rng.gen_range(0..TABS),
            mode: rng.gen_range(0..MODES as u32),
            modes: std::array::from_fn(|_| if rng.gen_bool(0.1) { String::new() } else { EDITOR_MODES[rng.gen_range(0..EDITOR_MODES.len())].text.into() }),
            // (A longer one ends with "…" now, before the arrow.)
            pads: std::array::from_fn(|_| {
                let (_, name, values) = &functions[rng.gen_range(0..functions.len())];
                if rng.gen_bool(0.2) { Default::default() } else { [name.to_string(), values[rng.gen_range(0..values.len())].clone()] }
            }),
            own: rng.gen_bool(0.7),
        };
        let mut aims = vec![vec2(60.0, 15.0), vec2(180.0, 15.0), vec2(90.0, 218.0)];
        aims.extend((0..8).flat_map(|n| [40.0, 145.0].map(|x| vec2(x + 150.0 * (n % 4) as f32, 98.0 + 35.0 * (n / 4) as f32))));
        aims.extend((0..16).map(|n| vec2(90.0 + 150.0 * (n % 4) as f32, 278.0 + 80.0 * (n / 4) as f32)));
        let mut used = std::collections::BTreeSet::new();
        let mut count = 0;
        for seed in 0..120 {
            let all = compare(seed, size(), &aims, some, |s, ui, r| old::editor(s, ui, r), |s, ui, r| s.show(ui, r).0);
            count += all.len();
            used.extend(all.iter().map(|u| (u.clicked, u.list)));
        }
        println!("{count} pictures, used {used:?}");
        assert!((TEMPLATES..=TAB + 1).chain(MODE..PAD + PADS as u32).all(|n| used.contains(&(n, false))));
        assert!((MODE..PAD).all(|n| used.contains(&(n, true))));
    }
}
