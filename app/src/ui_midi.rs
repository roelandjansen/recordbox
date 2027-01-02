//! The MIDI setting window (MIDI Learn), the `MIDI` button of the Performance top bar and the
//! controller rows of Preferences, after rekordbox 7.2.19 (`djplay::MidiLearnComponent`,
//! `checks/re-7.2.19/controllers-midi.md` 2.2 and 5).
//!
//! There is no picture of rekordbox's window. Its geometry is its `resized()` (0x10165718c),
//! its colours are those its look-and-feel sets (`MidiLearnLookAndFeel` 0x10165f698) and
//! those its table paints (`paintRowBackground` 0x101663b7c, `paintCell` 0x101663c04,
//! `drawTableHeaderBackground` 0x10165fadc), and the widgets are drawn the way JUCE's
//! LookAndFeel_V4 draws them with those colours (buttons 6 pt corners, combo boxes 3 pt, tabs
//! of LookAndFeel_V3). What that leaves unverified is listed in PARITY-GAPS.md.

use crate::input::Seen as _;
use crate::focus::Keys as _;
use crate::keep::Keep as _;
use crate::c_dialog::Dialog;
use crate::c_midi::{self, Clicked};
use crate::c_field::TextField;
use crate::app::*;
use crate::midi::*;
use crate::midi_csv::CsvFile;
use crate::midi_map::{LearnEntry, LearnFilter, Reject, NO_FUNCTION};
use crate::theme::*;
use crate::gui::{pos2, vec2, Pos2, Rect, Sense, Stroke};
use crate::ui::Ui;
use std::collections::HashMap;
use std::sync::atomic::Ordering::Relaxed;

/// Content size of the window.
pub const W: f32 = 1000.0;
pub const H: f32 = 600.0;

/// How wide the six columns are that rekordbox shows. CSVNAME, Encoder Mode and Color exist
/// in its table and are hidden: `MidiLearnTableComponent` (0x101663738) adds every column with
/// flags 19 (visible, resizable, sortable; not on a column menu, not draggable), width limits
/// 50..400, then hides columns 2, 6 and 8, so they cannot be brought back on screen. The
/// Encoder Mode cell's list (" ", "7F/01", "41/3F") is therefore never seen.
const WIDTHS: [f32; c_midi::COLUMNS] = [200.0, 100.0, 100.0, 150.0, 100.0, 200.0];

const BOX_BG: Tc = gr(0x202020);


/// One row of the table.
#[derive(Clone, Debug, PartialEq)]
pub struct LearnRow {
    pub name: String,
    pub display: String,
    /// 0 for a command without a deck, else 1..4.
    pub deck: u8,
    pub input: Option<u16>,
    pub output: Option<u16>,
    pub ty: u8,
    pub comment: String,
    pub min: i32,
    pub max: i32,
}

impl LearnRow {
    fn entry(&self) -> LearnEntry {
        // "Button(for Pad)" is a Button with LED values; they default to 0 / 127.
        let (min, max) = match self.ty {
            T_BUTTON_PAD => (if self.min == -1 && self.max == -1 { 0 } else { self.min }, if self.max == -1 { 127 } else { self.max }),
            T_BUTTON => (-1, -1),
            _ => (self.min, self.max),
        };
        LearnEntry { name: self.name.clone(), deck: self.deck, kind: kind_of_type(self.ty), min, max, comment: self.comment.clone() }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    Delete,
    /// DEFAULT: export first?
    Default,
    /// IMPORT: save first?
    Import,
}

/// The window's state (a field of `MidiState`).
#[derive(Default)]
pub struct Win {
    /// Column widths after the user dragged a header edge (None: rekordbox's widths).
    pub widths: Option<[f32; 6]>,
    pub open: bool,
    /// The selected device ("" = Please Select).
    pub device: String,
    pub tab: usize,
    pub rows: Vec<Vec<LearnRow>>,
    pub sel: Vec<Option<usize>>,
    pub learn: bool,
    filter: LearnFilter,
    /// An alert: (title, message).
    pub alert: Option<(String, String)>,
    pub ask: Option<Ask>,
    /// A cell being typed in: (row, column, text).
    edit: Option<(usize, usize, String)>,
    /// What the last edit ran into: the input-side and the output-side entry.
    clash: (Option<crate::midi_csv::Entry>, Option<crate::midi_csv::Entry>),
    sort: Option<(usize, bool)>,
    /// Where things were drawn, by name (for the scripted check).
    pub at: HashMap<String, Pos2>,
    /// LEARN wrote a code (for the scripted check).
    pub learned: u32,
}

fn tab_of(i: usize) -> Tab {
    TABS[i.min(TABS.len() - 1)].0
}

fn tab_index(t: Tab) -> Option<usize> {
    TABS.iter().position(|x| x.0 == t)
}

/// The tabs on screen: VIDEO is added only when video is enabled, which it never is here.
fn shown_tabs() -> Vec<usize> {
    (0..TABS.len()).filter(|i| tab_of(*i) != Tab::Video).collect()
}

// ---------------------------------------------------------------------- the top bar's button

// ---------------------------------------------------------------------- window logic

/// Close the window: learning stops and the mapping is saved.
pub fn close(app: &mut App) {
    set_learn(app, false);
    save(app);
    let w = &mut app.midi.win;
    w.open = false;
    w.edit = None;
    w.alert = None;
    w.ask = None;
}

fn device(app: &App) -> Option<std::sync::Arc<Device>> {
    app.midi.hub.as_ref()?.device(&app.midi.win.device)
}

fn save(app: &mut App) {
    if let (Some(hub), Some(dev)) = (app.midi.hub.clone(), device(app)) {
        if let Err(e) = hub.save_map(&dev) {
            app.toast_err(format!("The MIDI setting could not be saved: {e}"));
        }
    }
}

pub fn set_learn(app: &mut App, on: bool) {
    let on = on && device(app).is_some();
    app.midi.win.learn = on;
    app.midi.win.filter.reset();
    if let Some(hub) = app.midi.hub.as_ref() {
        for d in hub.devices.lock().iter() {
            d.learning.store(on && d.name == app.midi.win.device, Relaxed);
        }
    }
}

/// Pick the device to edit (or none): learning stops, the table shows its mapping.
pub fn select_device(app: &mut App, name: &str) {
    set_learn(app, false);
    save(app);
    app.midi.win.device = name.to_string();
    app.midi.win.edit = None;
    rebuild_rows(app);
}

/// The table of the selected device (`addMidiLearnTableData`): every input that is not
/// read-only and whose function is one of the window's commands, with its output; then the
/// outputs that have no input (indicators).
pub fn rebuild_rows(app: &mut App) {
    let rows = match device(app) {
        Some(dev) => rows_of(&dev.map.lock()),
        None => vec![vec![]; TABS.len()],
    };
    let w = &mut app.midi.win;
    w.rows = rows;
    w.sel = vec![None; TABS.len()];
    w.sort = None;
}

/// The rows of each tab for a mapping.
pub fn rows_of(map: &crate::midi_map::MidiMap) -> Vec<Vec<LearnRow>> {
    let reg = registry();
    let mut rows: Vec<Vec<LearnRow>> = vec![vec![]; TABS.len()];
    {
        let mut ins: Vec<&crate::midi_csv::Entry> = map.live_inputs().map(|i| &i.e).collect();
        ins.sort_by_key(|e| e.code);
        let mut used = vec![false; map.outputs.len()];
        let mk = |e: &crate::midi_csv::Entry, input: Option<u16>, output: Option<u16>| {
            let f = reg.by_name(&e.name)?;
            let t = tab_index(f.tab)?;
            Some((t, LearnRow { name: e.name.clone(), display: f.display.clone(), deck: e.deck, input, output, ty: type_of_entry(e), comment: e.comment.clone(), min: e.opts.min, max: e.opts.max }))
        };
        for e in ins {
            if e.opts.ro || e.kind == crate::midi_csv::Kind::Parameter {
                continue;
            }
            // Its output: the same function and deck, the same code first.
            let same = |o: &crate::midi_csv::Entry| o.name == e.name && o.deck == e.deck;
            let oi = map.outputs.iter().enumerate().position(|(i, o)| !used[i] && same(o) && o.code == e.code).or_else(|| map.outputs.iter().enumerate().position(|(i, o)| !used[i] && same(o)));
            if let Some((t, row)) = mk(e, Some(e.code), oi.map(|i| map.outputs[i].code)) {
                if let Some(i) = oi {
                    used[i] = true;
                }
                rows[t].push(row);
            }
        }
        for (i, o) in map.outputs.iter().enumerate() {
            if used[i] || o.opts.ro {
                continue;
            }
            if let Some((t, row)) = mk(o, None, Some(o.code)) {
                rows[t].push(row);
            }
        }
    }
    rows
}

/// The device list changed.
pub fn devices_changed(app: &mut App) {
    let name = app.midi.win.device.clone();
    if !name.is_empty() && !app.midi.devices.contains(&name) {
        // The selected controller was unplugged.
        app.midi.win.learn = false;
        app.midi.win.device.clear();
        app.midi.win.edit = None;
        rebuild_rows(app);
    }
    if app.midi.devices.is_empty() && app.midi.win.open {
        close(app);
    }
}

/// The text of a refusal (`showAlertIfDuplicated` 0x10165d4f4).
fn clash_alert(input: &Option<crate::midi_csv::Entry>, output: &Option<crate::midi_csv::Entry>) -> Option<String> {
    const CANNOT: &str = "You cannot change the assignment for this MIDI code.";
    const TAKEN: &str = "This MIDI code is already assigned.";
    let reg = registry();
    let known = |e: &crate::midi_csv::Entry| reg.by_name(&e.name).filter(|f| f.tab != Tab::None).map(|f| (TABS.iter().find(|t| t.0 == f.tab).map(|t| t.1).unwrap_or(""), f.display.clone()));
    let code_in = |e: &crate::midi_csv::Entry| format!("\nMIDI IN: {:04X}", e.code);
    let code_out = |e: &crate::midi_csv::Entry| format!("\nMIDI OUT: {:04X}", e.code);
    let named = |e: &crate::midi_csv::Entry| known(e).map(|(tab, name)| format!("{tab}: \n{name}\n")).unwrap_or_default();
    match (input, output) {
        (None, None) => None,
        (i, o) if i.as_ref().map(|e| e.opts.ro).unwrap_or(false) || o.as_ref().map(|e| e.opts.ro).unwrap_or(false) => Some(format!("{CANNOT}\n{}{}", i.as_ref().map(code_in).unwrap_or_default(), o.as_ref().map(code_out).unwrap_or_default())),
        (Some(i), None) => Some(if known(i).is_none() { format!("{CANNOT}\n{}", code_in(i)) } else { format!("{TAKEN}\n\n{}{}", named(i), code_in(i)) }),
        (None, Some(o)) => Some(if known(o).is_none() { format!("{CANNOT}\n{}", code_out(o)) } else { format!("{TAKEN}\n\n{}{}", named(o), code_out(o)) }),
        (Some(i), Some(o)) => Some(if known(i).is_none() && known(o).is_none() {
            format!("{CANNOT}\n{}{}", code_in(i), code_out(o))
        } else if i.name == o.name {
            format!("{TAKEN}\n\n{}{}{}", named(i), code_in(i), code_out(o))
        } else {
            format!("{TAKEN}\n\n{}{}\n\n{}{}", named(i), code_in(i), named(o), code_out(o))
        }),
    }
}

fn show_clash(app: &mut App) {
    let (i, o) = std::mem::take(&mut app.midi.win.clash);
    if let Some(text) = clash_alert(&i, &o) {
        app.midi.win.alert = Some((String::new(), text));
    }
}

/// MIDI IN of row `r` of the current tab becomes `new`. True when it was taken.
fn commit_in(app: &mut App, r: usize, new: Option<u16>) -> bool {
    let tab = app.midi.win.tab;
    let Some(row) = app.midi.win.rows.get(tab).and_then(|v| v.get(r)).cloned() else { return false };
    let Some(dev) = device(app) else { return false };
    if row.input == new {
        return true;
    }
    let reg = registry();
    let res = dev.map.lock().change_input(&row.entry(), row.input, new, &|n| reg.learnable(n));
    match res {
        Ok(()) => {
            app.midi.win.rows[tab][r].input = new;
            dev.reindex();
            true
        }
        Err(Reject::Taken(e)) => {
            app.midi.win.clash.0 = Some(e);
            false
        }
        Err(Reject::Revert) => false,
    }
}

fn commit_out(app: &mut App, r: usize, new: Option<u16>) -> bool {
    let tab = app.midi.win.tab;
    let Some(row) = app.midi.win.rows.get(tab).and_then(|v| v.get(r)).cloned() else { return false };
    let Some(dev) = device(app) else { return false };
    if row.output == new {
        return true;
    }
    let reg = registry();
    let res = dev.map.lock().change_output(&row.entry(), row.output, new, &|n| reg.learnable(n));
    match res {
        Ok(()) => {
            app.midi.win.rows[tab][r].output = new;
            dev.reindex();
            true
        }
        Err(Reject::Taken(e)) => {
            app.midi.win.clash.1 = Some(e);
            false
        }
        Err(Reject::Revert) => false,
    }
}

/// Deck, Type or Comment of a row changed: its entries are rewritten in place.
fn commit_row(app: &mut App, r: usize) {
    let tab = app.midi.win.tab;
    let Some(row) = app.midi.win.rows.get(tab).and_then(|v| v.get(r)).cloned() else { return };
    let Some(dev) = device(app) else { return };
    dev.map.lock().rewrite(&row.entry(), row.input, row.output);
    dev.reindex();
    save(app);
}

/// A message seen while LEARN is armed (`eventPropertyChangedDelegate`): its code goes into
/// the selected row of the current tab as MIDI IN and as MIDI OUT.
pub fn learn_message(app: &mut App, dev_name: &str, msg: [u8; 3]) {
    let w = &mut app.midi.win;
    // Nothing is learned while another window asks something.
    if !w.open || !w.learn || w.device != dev_name || w.alert.is_some() || w.ask.is_some() {
        return;
    }
    let Some(code) = w.filter.feed(&msg) else { return };
    let Some(r) = w.sel.get(w.tab).copied().flatten() else { return };
    w.clash = (None, None);
    let a = commit_in(app, r, Some(code));
    let b = commit_out(app, r, Some(code));
    if a || b {
        app.midi.win.learned += 1;
        save(app);
    }
    show_clash(app);
}

/// ADD: the command joins the current tab without codes, on deck 1 when it has decks.
pub fn add_row(app: &mut App, name: &str) {
    let tag = registry().tag(name);
    add_row_tag(app, tag);
}

/// ADD with the menu entry chosen (an entry such as "Sampler9 Play" shares its function with
/// "Sampler1 Play"; the row keeps the entry's name).
pub fn add_row_tag(app: &mut App, tag: u32) {
    let Some(f) = registry().get(tag) else { return };
    let w = &mut app.midi.win;
    let tab = w.tab;
    if w.rows.len() <= tab {
        return;
    }
    w.rows[tab].push(LearnRow { name: f.name.clone(), display: f.display.clone(), deck: f.per_deck as u8, input: None, output: None, ty: f.ty, comment: String::new(), min: -1, max: -1 });
    w.sel[tab] = Some(w.rows[tab].len() - 1);
}

/// DUPLICATE: a copy of the selected row without its codes, right under it.
pub fn duplicate_row(app: &mut App) {
    let w = &mut app.midi.win;
    let tab = w.tab;
    let Some(r) = w.sel.get(tab).copied().flatten() else { return };
    let Some(mut row) = w.rows[tab].get(r).cloned() else { return };
    row.input = None;
    row.output = None;
    w.rows[tab].insert(r + 1, row);
    w.sel[tab] = Some(r + 1);
}

/// DELETE (after the confirmation): the row goes, and its codes stay switched off.
pub fn delete_row(app: &mut App) {
    let tab = app.midi.win.tab;
    let Some(r) = app.midi.win.sel.get(tab).copied().flatten() else { return };
    if r >= app.midi.win.rows[tab].len() {
        return;
    }
    let row = app.midi.win.rows[tab].remove(r);
    app.midi.win.sel[tab] = None;
    if let Some(dev) = device(app) {
        dev.map.lock().delete(row.input, row.output);
        dev.reindex();
    }
    save(app);
}

/// Asks for a file, to save with this name or to open.
fn pick_file(app: &mut App, save_name: Option<&str>, then: impl FnOnce(&mut App, std::path::PathBuf) + 'static) {
    // (The scripted check names the file instead of using the panel.)
    if let Ok(p) = std::env::var("PREPDECK_MIDI_FILE") {
        return then(app, p.into());
    }
    let docs = crate::c_folders::documents().unwrap_or_else(|| ".".into());
    match save_name {
        Some(n) => crate::choose::Choose::new("Select a location").at(docs).name(n).only("csv", &["csv"]).save(app, then),
        None => crate::choose::Choose::new("Select MIDI setting file").at(docs).only("csv", &["csv"]).file(app, then),
    }
}

/// EXPORT: the user's part of the mapping, in rekordbox's file format. `then` follows when it
/// has been written.
pub fn export(app: &mut App, then: impl FnOnce(&mut App) + 'static) {
    let Some(dev) = device(app) else { return };
    let name = crate::midi_csv::export_name(&dev.name);
    pick_file(app, Some(&name), move |app, path| {
        let text = dev.map.lock().save_text();
        if crate::c_xml::save_file(&path, text.as_bytes()).is_ok() {
            // (What follows is for this device, not for one that was selected meanwhile.)
            if device(app).is_some_and(|d| std::sync::Arc::ptr_eq(&d, &dev)) {
                then(app);
            }
        } else {
            app.midi.win.alert = Some((String::new(), "Export failed.".into()));
        }
    });
}

/// IMPORT: the chosen file becomes the user's mapping of the selected device.
pub fn import(app: &mut App) {
    let (Some(hub), Some(dev)) = (app.midi.hub.clone(), device(app)) else { return };
    pick_file(app, None, move |app, path| {
        let Ok(bytes) = std::fs::read(&path) else {
            app.midi.win.alert = Some((String::new(), "Import failed.".into()));
            return;
        };
        match CsvFile::parse(&bytes) {
            Ok(f) if f.device.eq_ignore_ascii_case(&dev.name) => {
                let _ = std::fs::create_dir_all(&hub.user_dir);
                if std::fs::write(hub.user_file(&dev.name), &bytes).is_err() {
                    app.midi.win.alert = Some((String::new(), "Import failed.".into()));
                    return;
                }
            }
            Ok(_) => {
                app.midi.win.alert = Some(("Cannot import the MIDI setting file".into(), "You can import a MIDI setting file only for the selected equipment.".into()));
                return;
            }
            Err(_) => {
                // Not a mapping file: the setting goes back to the default.
                let _ = std::fs::write(hub.user_file(&dev.name), crate::midi_csv::empty_user_file(&dev.name));
                app.midi.win.alert = Some((String::new(), "Import failed.\nThe file is not in a supported format.\nThe MIDI setting will be reset back to default.".into()));
            }
        }
        *dev.map.lock() = hub.load_map(&dev.name).0;
        dev.reindex();
        rebuild_rows(app);
    });
}

/// DEFAULT: the user's mapping is emptied (a supported controller is back on its factory
/// mapping; any other has nothing mapped).
pub fn reset_default(app: &mut App) {
    let (Some(hub), Some(dev)) = (app.midi.hub.clone(), device(app)) else { return };
    let _ = std::fs::create_dir_all(&hub.user_dir);
    if std::fs::write(hub.user_file(&dev.name), crate::midi_csv::empty_user_file(&dev.name)).is_err() {
        app.midi.win.alert = Some((String::new(), "MIDI settings did not reset back to default.".into()));
        return;
    }
    *dev.map.lock() = hub.load_map(&dev.name).0;
    dev.reindex();
    rebuild_rows(app);
}

fn sort_rows(w: &mut Win, col: usize) {
    let asc = match w.sort {
        Some((c, a)) if c == col => !a,
        _ => true,
    };
    w.sort = Some((col, asc));
    let tab = w.tab;
    let Some(rows) = w.rows.get_mut(tab) else { return };
    let hexs = |c: Option<u16>| c.map(|c| format!("{c:04X}")).unwrap_or_default();
    let key = |r: &LearnRow| match col {
        0 => r.display.clone(),
        1 => r.deck.to_string(),
        2 => hexs(r.input),
        3 => type_text(r.ty).to_string(),
        4 => hexs(r.output),
        _ => r.comment.clone(),
    };
    rows.sort_by(|a, b| if asc { key(a).cmp(&key(b)) } else { key(b).cmp(&key(a)) });
    w.sel[tab] = None;
}

// ---------------------------------------------------------------------- drawing

/// One of the window's lists. Returns the item picked.
fn menu_popup(ui: &mut Ui, resp: &crate::response::Response, id: crate::gui::Id, width: f32, items: &[String], at: &mut HashMap<String, Pos2>) -> Option<usize> {
    if resp.clicked() {
        crate::c_list::toggle(ui.ctx(), id);
    }
    let mut hit = None;
    menu_style(ui);
    crate::c_list::show(ui, id, resp, crate::gui::AboveOrBelow::Below, crate::c_list::Closes::Elsewhere, |ui| {
        ui.set_min_width(width);
        let all: Vec<_> = items.iter().map(|name| c_midi::Item { name, ..Default::default() }).collect();
        let (clicked, r) = c_midi::items(ui, 140.0, &all);
        at.extend(items.iter().enumerate().map(|(n, it)| (format!("item:{it}"), c_midi::item_at(r, n))));
        hit = clicked;
        if hit.is_some() {
            crate::c_list::close(ui.ctx());
        }
    });
    hit
}

fn menu_style(ui: &mut Ui) {
    let v = ui.visuals_mut();
    v.window_fill = BOX_BG.c();
    v.panel_fill = BOX_BG.c();
    v.window_stroke = Stroke::new(1.0_f32, gy(0x101010));
    v.menu_corner_radius = crate::gui::CornerRadius::same(0);
}

/// The window, when it is open.
pub fn window(app: &mut App, ctx: &crate::context::Context) {
    if !app.midi.win.open {
        return;
    }
    // rekordbox's MIDI LEARN window has a LookAndFeel of its own (`MidiLearnLookAndFeel`, JUCE
    // V3 colours; of the theme table it sets only 0x01002800), so it is drawn as in Dark.
    let _midi_dark = crate::theme::dark_scope(true);
    if app.midi.win.rows.len() != TABS.len() {
        rebuild_rows(app);
    }
    let modal = app.midi.win.alert.is_some() || app.midi.win.ask.is_some();
    let mut open = true;
    Dialog::new("MIDI setting").id(crate::gui::Id::new("midi_setting")).open(&mut open).size([W, H]).on_top().flat(gy(0x000000)).show(ctx, |ui| {
        let (r, _) = ui.allocate_exact_size(vec2(W, H), Sense::hover());
        if modal {
            ui.disable();
        }
        content(app, ui, r, !modal);
    });
    if !open && !modal {
        close(app);
        return;
    }
    dialogs(app, ctx);
}

fn content(app: &mut App, ui: &mut Ui, all: Rect, live: bool) {
    let names = app.midi.devices.clone();
    let cur = app.midi.win.device.clone();
    let dev = device(app);
    let note = dev.as_ref().filter(|d| d.needs_auth).map(|d| format!("{}: rekordbox unlocks this model with a hardware handshake that recordbox does not have. It may not respond.", d.name));
    let tabs = shown_tabs();
    let tab_names: Vec<_> = tabs.iter().map(|t| TABS[*t].1).collect();
    let tab = app.midi.win.tab;
    let (clicked, controls) = c_midi::Window {
        device: if !cur.is_empty() { &cur } else if names.is_empty() { "(no choices)" } else { "Please Select" },
        none: cur.is_empty(),
        note: note.as_deref().unwrap_or(""),
        tabs: &tab_names,
        tab: tabs.iter().position(|t| *t == tab).unwrap_or(tabs.len()),
        live,
        has_device: dev.is_some(),
        has_row: app.midi.win.sel.get(tab).copied().flatten().is_some(),
        learns: app.midi.win.learn,
        tips: app.prefs.tooltips,
    }
    .show(ui, ui.id().with("midi"), all);

    // (The scripted run clicks them.)
    let mut at = std::mem::take(&mut app.midi.win.at);
    let place = |c: Clicked| controls.get(c.control()).map(|r| r.rect.center());
    let buttons = [("device", Clicked::Device), ("DEFAULT", Clicked::Default), ("LEARN", Clicked::Learn), ("ADD", Clicked::Add), ("DUPLICATE", Clicked::Duplicate), ("DELETE", Clicked::Delete), ("IMPORT", Clicked::Import), ("EXPORT", Clicked::Export)];
    at.extend(buttons.iter().filter_map(|(name, c)| Some((name.to_string(), place(*c)?))));
    at.extend(tab_names.iter().enumerate().filter_map(|(n, name)| Some((format!("tab:{name}"), place(Clicked::Tab(n))?))));
    at.insert("close".into(), crate::c_dialog::cross(all, 0.0));
    let device = controls.get(Clicked::Device.control()).and_then(|r| menu_popup(ui, r, ui.id().with("device_pop"), 208.0, &names, &mut at));
    app.midi.win.at = at;

    if let Some(i) = device {
        select_device(app, &names[i]);
    }
    if let Some(r) = controls.get(Clicked::Add.control()) {
        add_menu(app, ui, r);
    }
    match clicked {
        Some(Clicked::Tab(n)) => {
            app.midi.win.tab = tabs[n];
            app.midi.win.edit = None;
        }
        Some(Clicked::Default) => app.midi.win.ask = Some(Ask::Default),
        Some(Clicked::Learn) => {
            let on = !app.midi.win.learn;
            set_learn(app, on);
        }
        Some(Clicked::Duplicate) => duplicate_row(app),
        Some(Clicked::Delete) => app.midi.win.ask = Some(Ask::Delete),
        Some(Clicked::Import) => app.midi.win.ask = Some(Ask::Import),
        Some(Clicked::Export) => export(app, |_| ()),
        Some(Clicked::Device | Clicked::Add) | None => {}
    }
    table(app, ui, all, live && dev.is_some());
}

/// The ADD menu: the current tab's commands, those of each category below its name.
fn add_menu(app: &mut App, ui: &mut Ui, resp: &crate::response::Response) {
    let id = ui.id().with("add_pop");
    if resp.clicked() {
        crate::c_list::toggle(ui.ctx(), id);
    }
    let tab = tab_of(app.midi.win.tab);
    let reg = registry();
    let mut pick: Option<u32> = None;
    let mut at = std::mem::take(&mut app.midi.win.at);
    menu_style(ui);
    crate::c_list::show(ui, id, resp, crate::gui::AboveOrBelow::Above, crate::c_list::Closes::Elsewhere, |ui| {
        ui.set_min_width(190.0);
        let mut cats: Vec<&'static str> = vec![];
        for f in reg.of_tab(tab) {
            if !cats.contains(&f.category) {
                cats.push(f.category);
            }
        }
        let open_id = id.with("open_cat");
        let open: Option<String> = ui.ctx().kept(|d| d.get(open_id));
        let tag_of = |f: &Func| reg.funcs.iter().position(|g| std::ptr::eq(g, f)).map(|i| i as u32 + 1).unwrap_or(0);
        // Each with its function, or the category that it opens.
        let mut shown: Vec<(c_midi::Item, Option<&Func>)> = vec![];
        for c in cats {
            let is_open = open.as_deref() == Some(c);
            if !c.is_empty() {
                shown.push((c_midi::Item { name: c, opens: true, ..Default::default() }, None));
            }
            if c.is_empty() || is_open {
                shown.extend(reg.of_tab(tab).filter(|f| f.category == c).map(|f| (c_midi::Item { name: &f.display, inside: !c.is_empty(), ..Default::default() }, Some(f))));
            }
        }
        if shown.is_empty() {
            shown.push((c_midi::Item { name: "(no functions)", off: true, ..Default::default() }, None));
        }
        crate::c_area::ScrollArea::vertical().max_height(430.0).show(ui, |ui| {
            let (items, funcs): (Vec<_>, Vec<_>) = shown.into_iter().unzip();
            let (clicked, r) = c_midi::items(ui, 140.0, &items);
            // (A function listed twice keeps the place of its first entry under its name.)
            let mut seen: std::collections::HashSet<&str> = Default::default();
            for (n, f) in funcs.iter().enumerate() {
                let place = c_midi::item_at(r, n);
                let Some(f) = f else {
                    at.insert(format!("cat:{}", items[n].name), place);
                    continue;
                };
                if seen.insert(&f.name) {
                    at.insert(format!("add:{}", f.name), place);
                }
                at.insert(format!("add:{}#{}", f.name, f.display), place);
            }
            match clicked.map(|n| (funcs[n], items[n].name)) {
                Some((Some(f), _)) => pick = Some(tag_of(f)),
                Some((None, c)) => ui.ctx().kept(|d| if open.as_deref() == Some(c) { d.take::<String>(open_id); } else { d.set(open_id, c.to_string()) }),
                None => {}
            }
        });
    });
    app.midi.win.at = at;
    if let Some(tag) = pick {
        crate::c_list::close(ui.ctx());
        add_row_tag(app, tag);
    }
}

fn table(app: &mut App, ui: &mut Ui, all: Rect, live: bool) {
    let (head, body) = c_midi::table_places(all);
    let tab = app.midi.win.tab;
    let mut ws = app.midi.win.widths.unwrap_or(WIDTHS);
    match c_midi::heads(ui, ui.id().with("midi_heads"), head, &ws, app.midi.win.sort, live) {
        Some(c_midi::Head::Sort(i)) => sort_rows(&mut app.midi.win, i),
        Some(c_midi::Head::Width(i, w)) => {
            ws[i] = w;
            app.midi.win.widths = Some(ws);
        }
        None => {}
    }
    let n = app.midi.win.rows.get(tab).map(|r| r.len()).unwrap_or(0);
    let mut child = ui.new_child(crate::gui::UiBuilder::new().max_rect(body).id_salt(("midi_table", tab)));
    child.set_clip_rect(body.intersect(ui.clip_rect()));
    {
        let s = child.style_mut();
        s.spacing.item_spacing = vec2(0.0, 0.0);
        s.spacing.scroll.bar_width = 8.0;
        s.spacing.scroll.floating = false;
        s.visuals.extreme_bg_color = gy(0x1B1B1B);
        s.visuals.widgets.inactive.bg_fill = gy(0x878787);
        s.visuals.widgets.hovered.bg_fill = gy(0x878787);
        s.visuals.widgets.active.bg_fill = gy(0x878787);
    }
    let mut actions: Vec<(usize, RowAct)> = vec![];
    crate::c_area::ScrollArea::vertical().auto_shrink([false, false]).show_rows(&mut child, c_midi::ROW_HEIGHT, n, |ui, range| {
        let first = range.start;
        let win = &app.midi.win;
        let hex = |v: Option<u16>| v.map(|v| format!("{v:04X}")).unwrap_or_default();
        let shown: Vec<_> = range.map(|r| {
            let row = &win.rows[tab][r];
            c_midi::Row {
                number: r,
                cells: [row.display.clone(), if row.deck == 0 { String::new() } else { row.deck.to_string() }, hex(row.input), type_text(row.ty).to_string(), hex(row.output), row.comment.clone()],
                lists: [false, row.deck != 0, false, !type_choices(row.ty).is_empty(), false, false],
                chosen: win.sel[tab] == Some(r),
                typing: win.edit.as_ref().filter(|e| e.0 == r).map(|e| e.1),
            }
        }).collect();
        let (all, _) = crate::c_react::space(ui, vec2(body.width() - 10.0, c_midi::ROW_HEIGHT * shown.len() as f32), Sense::hover());
        let (clicked, controls) = c_midi::rows(ui, ui.id().with("midi_rows"), all, &shown, &ws, live);
        if let Some(c) = clicked {
            let row = &shown[c.row];
            actions.push((row.number, RowAct::Select));
            if let Some(n @ (2 | 4 | 5)) = c.column.filter(|_| row.chosen || c.twice) {
                actions.push((row.number, RowAct::Edit(n, row.cells[n].clone())));
            }
        }
        for (i, row) in shown.iter().enumerate() {
            let r = first + i;
            let at = Rect::from_min_size(all.min + vec2(0.0, c_midi::ROW_HEIGHT * i as f32), vec2(all.width(), c_midi::ROW_HEIGHT));
            if r < 12 {
                app.midi.win.at.insert(format!("row:{r}"), pos2(all.min.x + 60.0, at.center().y));
            }
            // Decks 1 to 4, or the types of the row's family.
            for c in [1, 3] {
                let Some(resp) = controls.get(c_midi::cell_control(r, c)).filter(|_| live && row.lists[c]) else { continue };
                let types = type_choices(app.midi.win.rows[tab][r].ty);
                let choices: Vec<String> = if c == 1 { (1..=4).map(|d| d.to_string()).collect() } else { types.iter().map(|t| type_text(*t).to_string()).collect() };
                if let Some(i) = menu_popup(ui, resp, ui.id().with(("cellpop", r, c)), ws[c] - 2.0, &choices, &mut HashMap::new()) {
                    actions.push((r, if c == 1 { RowAct::Deck(i as u8 + 1) } else { RowAct::Type(types[i]) }));
                }
            }
            let Some(c) = row.typing else { continue };
            let mut t = app.midi.win.edit.as_ref().map(|e| e.2.clone()).unwrap_or_default();
            let te = TextField::new(&mut t).font(rb(18.0 * 0.895)).text_color(WHITE.c()).frame(false).margin(crate::gui::Margin::symmetric(2, 0)).char_limit(if c == 5 { 120 } else { 4 });
            let er = ui.put(c_midi::cell(at, &ws, c).shrink2(vec2(1.0, 0.0)), te);
            if !er.has_keys() && !er.lost_keys() {
                er.ask_keys();
            }
            let enter = ui.seen(|i| i.key_pressed(crate::gui::Key::Enter));
            let esc = ui.seen(|i| i.key_pressed(crate::gui::Key::Escape));
            if esc {
                actions.push((r, RowAct::EndEdit(None)));
            } else if er.lost_keys() || enter {
                actions.push((r, RowAct::EndEdit(Some((c, t)))));
            } else if let Some(e) = app.midi.win.edit.as_mut() {
                e.2 = t;
            }
        }
    });
    for (r, a) in actions {
        match a {
            RowAct::Select => {
                if app.midi.win.sel[tab] != Some(r) {
                    app.midi.win.edit = None;
                }
                app.midi.win.sel[tab] = Some(r);
            }
            RowAct::Deck(d) => {
                app.midi.win.rows[tab][r].deck = d;
                commit_row(app, r);
            }
            RowAct::Type(t) => {
                app.midi.win.rows[tab][r].ty = t;
                commit_row(app, r);
            }
            RowAct::Edit(c, text) => app.midi.win.edit = Some((r, c, text)),
            RowAct::EndEdit(done) => {
                app.midi.win.edit = None;
                if let Some((c, text)) = done {
                    end_edit(app, r, c, &text);
                }
            }
        }
    }
}

enum RowAct {
    Select,
    Deck(u8),
    Type(u8),
    Edit(usize, String),
    EndEdit(Option<(usize, String)>),
}

/// A typed cell is committed: MIDI IN / MIDI OUT as four hex digits (through the same rules
/// as LEARN), or the comment.
fn end_edit(app: &mut App, r: usize, c: usize, text: &str) {
    let tab = app.midi.win.tab;
    if c == 5 {
        // (A comma would end the field in the file.)
        app.midi.win.rows[tab][r].comment = text.replace(',', " ");
        commit_row(app, r);
        return;
    }
    let t = text.trim();
    let code = if t.is_empty() { Some(None) } else { u16::from_str_radix(t, 16).ok().filter(|v| *v >= 0x8000).map(Some) };
    let Some(code) = code else { return };
    app.midi.win.clash = (None, None);
    let ok = if c == 2 { commit_in(app, r, code) } else { commit_out(app, r, code) };
    if ok {
        save(app);
    }
    show_clash(app);
}

/// The alerts and questions of the window.
fn dialogs(app: &mut App, ctx: &crate::context::Context) {
    use crate::ui_kit as kit;
    if let Some((title, msg)) = app.midi.win.alert.clone() {
        let mut done = false;
        Dialog::new(if title.is_empty() { "recordbox".to_string() } else { title }).over_all().centered(0.0).show(ctx, |ui| {
            kit::apply_style(ui);
            ui.set_width(380.0);
            kit::message(ui, &msg);
            let b = kit::dialog_buttons(ui, &["OK"]);
            app.midi.win.at.insert("alert:OK".into(), pos2(ui.min_rect().center().x, ui.min_rect().max.y - 12.0));
            done = b.is_some();
        });
        if done {
            app.midi.win.alert = None;
        }
        return;
    }
    let Some(ask) = app.midi.win.ask.clone() else { return };
    let (title, msg, buttons): (&str, &str, &[&str]) = match ask {
        Ask::Delete => ("DELETE", "Are you sure you really want to delete the selected MIDI setting item?", &["OK", "Cancel"]),
        Ask::Default => ("Reset MIDI setting back to default", "The MIDI setting will be reset back to default.\nDo you want to export (save) the file you are currently editing?", &["Yes", "No", "Cancel"]),
        Ask::Import => ("MIDI setting file Import", "The MIDI setting file will be imported.\nDo you want to save the file you are currently editing?", &["Yes", "No", "Cancel"]),
    };
    let mut answer = None;
    Dialog::new(title).over_all().centered(0.0).show(ctx, |ui| {
        kit::apply_style(ui);
        ui.set_width(420.0);
        kit::message(ui, msg);
        answer = kit::dialog_buttons_at(ui, buttons, |label, r| {
            app.midi.win.at.insert(format!("ask:{label}"), r.center());
        });
    });
    let Some(a) = answer else { return };
    app.midi.win.ask = None;
    match (ask, a) {
        (Ask::Delete, 0) => delete_row(app),
        // Yes: export first (and stop if that was given up or failed); No: go on.
        (Ask::Default, 0) => export(app, reset_default),
        (Ask::Default, 1) => reset_default(app),
        // (The scripted check names one file for both panels, so the save is passed over there.)
        (Ask::Import, 0) if std::env::var("PREPDECK_MIDI_FILE").is_err() => export(app, import),
        (Ask::Import, 0) | (Ask::Import, 1) => import(app),
        _ => {}
    }
}


// ---------------------------------------------------------------------- preferences

/// Whether Preferences > Controller > Mixer shows the controller rows: with a controller
/// connected (rekordbox shows TakeOver with a DDJ-REV5 or DDJ-REV7; in recordbox the pick-up
/// works for any controller whose EQ knobs are mapped).
pub fn prefs_rows_shown(app: &App) -> bool {
    app.midi.connected() || std::env::var("PREPDECK_SHOT_MIDI").map(|v| v.contains("prefs")).unwrap_or(false)
}

/// The rows of Preferences that belong to controllers: rekordbox's TakeOver card (Controller
/// > Mixer), and of its Deck tab the Needle Lock card and the JOG card's rotation speed.
pub fn prefs_rows(app: &mut App, ui: &mut Ui) {
    use crate::ui_kit::{card, radio, sub, toggle_raw};
    let mut changed = false;
    card(ui, "TakeOver", |ui| {
        sub(ui, "Takeover when switching to EQ/STEM ISO");
        crate::ui_kit::combo_row(ui, 22.0, |ui| {
            ui.add_space(36.0);
            changed |= toggle_raw(ui, &mut app.prefs.midi.takeover_eq_iso, "Enable");
        });
    });
    card(ui, "Needle Lock", |ui| {
        if radio(ui, app.prefs.midi.needle_lock, "Lock") {
            app.prefs.midi.needle_lock = true;
            changed = true;
        }
        if radio(ui, !app.prefs.midi.needle_lock, "Unlock") {
            app.prefs.midi.needle_lock = false;
            changed = true;
        }
    });
    card(ui, "JOG", |ui| {
        sub(ui, "JOG Rotation Speed");
        if radio(ui, !app.prefs.midi.jog_45rpm, "33rpm") {
            app.prefs.midi.jog_45rpm = false;
            changed = true;
        }
        if radio(ui, app.prefs.midi.jog_45rpm, "45rpm") {
            app.prefs.midi.jog_45rpm = true;
            changed = true;
        }
    });
    if changed {
        app.save_prefs();
    }
}

// ---------------------------------------------------------------------- scripted check

/// A controller made inside the app for the scripted check and the screenshots: a ALSA
/// source that sends what the script asks and a destination that collects its LEDs.
struct TestCtl {
    out: midir::MidiOutputConnection,
    _inp: midir::MidiInputConnection<()>,
    leds: std::sync::Arc<parking_lot::Mutex<Vec<[u8; 3]>>>,
}

pub const TEST_NAME: &str = "rbxtest-midi4 controller";

static TEST: parking_lot::Mutex<Option<TestCtl>> = parking_lot::Mutex::new(None);

fn test_ctl_start() -> bool {
    use midir::os::unix::{VirtualInput, VirtualOutput};
    let mut g = TEST.lock();
    if g.is_some() {
        return true;
    }
    let Some(out) = midir::MidiOutput::new("recordbox-test").ok().and_then(|o| o.create_virtual(TEST_NAME).ok()) else { return false };
    let leds = std::sync::Arc::new(parking_lot::Mutex::new(vec![]));
    let l2 = leds.clone();
    let Some(inp) = midir::MidiInput::new("recordbox-test").ok().and_then(|i| {
        i.create_virtual(TEST_NAME, move |_, m, _| {
            if m.len() == 3 {
                l2.lock().push([m[0], m[1], m[2]]);
            }
        }, ()).ok()
    }) else { return false };
    *g = Some(TestCtl { out, _inp: inp, leds });
    true
}

fn test_send(msg: [u8; 3]) {
    if let Some(t) = TEST.lock().as_mut() {
        let _ = t.out.send(&msg);
    }
}

pub fn test_led(msg: [u8; 3]) {
    if let Some(t) = TEST.lock().as_ref() {
        t.leds.lock().push(msg);
    }
}

fn test_leds() -> Vec<[u8; 3]> {
    TEST.lock().as_ref().map(|t| std::mem::take(&mut *t.leds.lock())).unwrap_or_default()
}

fn hexs(c: Option<u16>) -> String {
    c.map(|c| format!("{c:04X}")).unwrap_or_else(|| "----".into())
}

impl App {
    fn midi_state_line(&self) -> String {
        let w = &self.midi.win;
        let rows: Vec<String> = w.rows.get(w.tab).map(|v| v.iter().map(|r| format!("{}[d{} in {} out {} {}]", r.display, r.deck, hexs(r.input), hexs(r.output), type_text(r.ty))).collect()).unwrap_or_default();
        format!("open {} device {:?} tab {} learn {} sel {:?} rows {} {:?} alert {:?} ask {:?}", w.open, w.device, TABS[w.tab.min(9)].1, w.learn, w.sel.get(w.tab).copied().flatten(), rows.len(), rows, w.alert.as_ref().map(|a| a.1.replace('\n', " | ")), w.ask)
    }

    fn s1_state(&self) -> String {
        let s = self.player.decks[0].lock();
        let sr = s.audio.as_ref().map(|a| a.sr as f64).unwrap_or(44100.0);
        let d = self.deck_of(0);
        let mem: Vec<String> = d.cues.iter().filter(|c| c.kind == crate::model::CueKind::Memory).map(|c| format!("{:.2}{}{}", c.start, c.end.map(|e| format!("-{e:.2}")).unwrap_or_default(), if c.active_loop { " active" } else { "" })).collect();
        let fx = &self.px.fx[0];
        format!(
            "deck 1 playing {} pos {:.2} s cue {:.2} loop {:?} bend {:+.4} search {:+.1} reverse {} memory {:?} | panels fx {} sampler {} mixer {} rec {} browse {} | vinyl brake {:?} start {:?} | FX1 auto {} assign {:?} | jog vinyl deck 1 {}",
            s.playing, s.pos / sr, d.cue_point, s.loop_range.map(|(a, b)| (format!("{a:.2}"), format!("{b:.2}"))), s.bend, s.search, s.dk.reverse, mem,
            self.prefs.perf_fx, self.prefs.perf_sampler, crate::ui_perf_layouts::mixer_shown(self), self.prefs.rec.panel, self.prefs.perf_lay.browse,
            self.prefs.rb.brake, self.prefs.rb.start, fx.tempo.auto, fx.params.assign,
            self.midi.hub.as_ref().map(|h| h.vinyl[0].load(Relaxed)).unwrap_or(true)
        )
    }

    /// PREPDECK_SHOT_MIDI=window|learn|add|alert|empty (with --screenshot,
    /// PREPDECK_SHOT_VIEW=performance): the MIDI setting window in that state, with a test
    /// controller. PREPDECK_SHOT_PLAYER=miditest (with PREPDECK_BENCH=<frames> to keep the
    /// window up): the scripted pointer run, which prints what each step did.
    pub fn shot_midi_events(&mut self, frame: u32, raw: &mut crate::gui::RawInput) {
        // `PREPDECK_SHOT_PLAYER=midirig`: the rehearsal of the owner's DDJ-S1 rig.
        crate::midi_rig::frame(self, frame);
        // `PREPDECK_SHOT_PLAYER=midiprobe PREPDECK_MIDI_PROBE=<port>`: the read-only
        // hardware probe (midi.rs `probe`), started once (PREPDECK_MIDI_PROBE_SECS, default 8).
        if frame == 150 && std::env::var("PREPDECK_SHOT_PLAYER").map(|v| v.split(',').any(|x| x.trim() == "midiprobe")).unwrap_or(false) {
            if let Ok(port) = std::env::var("PREPDECK_MIDI_PROBE") {
                let secs: f64 = std::env::var("PREPDECK_MIDI_PROBE_SECS").ok().and_then(|v| v.parse().ok()).unwrap_or(8.0);
                std::thread::spawn(move || crate::midi::probe(&port, secs));
            }
        }
        let shot = std::env::var("PREPDECK_SHOT_MIDI").unwrap_or_default();
        let s1 = std::env::var("PREPDECK_SHOT_PLAYER").map(|v| v.split(',').any(|x| x.trim() == "mids1test")).unwrap_or(false);
        let test = s1 || std::env::var("PREPDECK_SHOT_PLAYER").map(|v| v.split(',').any(|x| x.trim() == "miditest")).unwrap_or(false);
        if shot.is_empty() && !test {
            return;
        }
        if frame == 2 {
            if !test_ctl_start() {
                eprintln!("miditest: ALSA virtual ports are not available");
            }
            if !shot.is_empty() {
                // A mapping to show: a few learned rows in the throwaway data folder.
                let dir = crate::db::data_dir().join("MidiMappings");
                let _ = std::fs::create_dir_all(&dir);
                let demo = format!("@file,1,{TEST_NAME}\r\nPlayPause,PlayPause,Button,,900B,910B,,,,900B,910B,,,Fast;Blink=1000;Priority=50;,\r\nCue,Cue,Button,,900C,910C,,,,900C,910C,,,Fast;Blink=500;Priority=50;,\r\nSync,Sync,Button,,9058,9158,,,,9058,9158,,,Blink=600;,\r\nTempoSlider,TempoSlider,KnobSliderHiRes,,B000,B100,,,,,,,,Fast;,pitch fader\r\nLoopIn,LoopIn,Button,,9010,9110,,,,9010,9110,,,Fast;,\r\nLoopOut,LoopOut,Button,,9011,9111,,,,9011,9111,,,Fast;,\r\nNeedleSearch,NeedleSearch,Value,,B003,,,,,,,,,Max=16383;,\r\nTempoUp,TempoUp,Indicator,,,,,,,9034,9134,,,,\r\n");
                let _ = std::fs::write(dir.join(format!("{TEST_NAME}.midi.csv")), demo);
            }
        }
        let click = |raw: &mut crate::gui::RawInput, p: Pos2, down: bool| raw.events.push(crate::gui::Event::PointerButton { pos: p, button: crate::gui::PointerButton::Primary, pressed: down, modifiers: Default::default() });
        if !shot.is_empty() {
            if !self.midi.connected() {
                return;
            }
            if !self.midi.win.open && frame > 10 && shot != "prefs" {
                self.midi.win.open = true;
                if shot != "empty" {
                    select_device(self, TEST_NAME);
                    self.midi.win.sel[0] = Some(1);
                }
                if shot == "learn" {
                    set_learn(self, true);
                }
                if shot == "alert" {
                    self.midi.win.alert = Some((String::new(), "This MIDI code is already assigned.\n\nDECK: \nPlayPause\n\nMIDI IN: 900B\nMIDI OUT: 900B".into()));
                }
            }
            if shot == "add" {
                if let Some(p) = self.midi.win.at.get("ADD").copied() {
                    match frame {
                        100 => raw.events.push(crate::gui::Event::PointerMoved(p)),
                        101 => click(raw, p, true),
                        102 => click(raw, p, false),
                        _ => {}
                    }
                }
                if let Some(p) = self.midi.win.at.get("cat:Loop").copied() {
                    match frame {
                        106 => raw.events.push(crate::gui::Event::PointerMoved(p)),
                        107 => click(raw, p, true),
                        108 => click(raw, p, false),
                        _ => {}
                    }
                }
            }
            return;
        }
        // ---- the scripted run: a step every 8 frames from frame 150 (the test controller
        // is found by the port scan within a second or two of the start).
        // (On a clock, not on frames: a tick of 16 ms, at most one a frame, so that the steps
        // take the same time whatever the frame rate; the app's frames are paced to the
        // display. A step is 8 ticks; it starts 150 ticks, 2.4 s, after the first frame.)
        const START: u32 = 150;
        static T0: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
        static TICK: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let due = (T0.get_or_init(std::time::Instant::now).elapsed().as_millis() / 16) as u32;
        let tick = TICK.load(Relaxed);
        if tick > due {
            return;
        }
        TICK.store(tick + 1, Relaxed);
        let _ = frame;
        if tick < START {
            return;
        }
        let step = ((tick - START) / 8) as usize;
        let phase = (tick - START) % 8;
        let file = std::env::var("PREPDECK_MIDI_FILE").unwrap_or_default();
        enum S {
            Click(&'static str),
            /// The command added as ADD does (for entries below the menu's scrolled view).
            Add(&'static str),
            Send([u8; 3]),
            Note(&'static str),
        }
        let steps: Vec<(&str, S)> = vec![
            ("the MIDI button opens the window", S::Click("MIDI")),
            ("the device list opens", S::Click("device")),
            ("the test controller is picked", S::Click("item:rbxtest-midi4 controller")),
            ("ADD opens its menu", S::Click("ADD")),
            ("PlayPause is added", S::Click("add:PlayPause")),
            ("LEARN is armed", S::Click("LEARN")),
            ("the controller sends note 0B: learned as MIDI IN and MIDI OUT", S::Send([0x90, 0x0B, 0x7F])),
            ("its release is passed over", S::Send([0x90, 0x0B, 0x00])),
            ("ADD again", S::Click("ADD")),
            ("Cue is added (and selected)", S::Click("add:Cue")),
            ("the same note for Cue: refused", S::Send([0x90, 0x0B, 0x7F])),
            ("the alert is closed", S::Click("alert:OK")),
            ("note 0C for Cue: learned", S::Send([0x90, 0x0C, 0x7F])),
            ("release", S::Send([0x90, 0x0C, 0x00])),
            ("LEARN is switched off", S::Click("LEARN")),
            ("the controller's PLAY now plays deck 1", S::Send([0x90, 0x0B, 0x7F])),
            ("release", S::Send([0x90, 0x0B, 0x00])),
            ("the lights that came back", S::Note("leds")),
            ("PLAY again pauses", S::Send([0x90, 0x0B, 0x7F])),
            ("release", S::Send([0x90, 0x0B, 0x00])),
            ("EXPORT writes the file", S::Click("EXPORT")),
            ("the exported file", S::Note("file")),
            ("the first row is selected", S::Click("row:0")),
            ("DELETE asks", S::Click("DELETE")),
            ("OK: the row goes", S::Click("ask:OK")),
            ("DUPLICATE needs a selected row", S::Click("row:0")),
            ("DUPLICATE copies it without codes", S::Click("DUPLICATE")),
            ("IMPORT asks", S::Click("IMPORT")),
            ("No: the exported file is read back", S::Click("ask:No")),
            ("the MIXER tab", S::Click("tab:MIXER")),
            ("back to DECK", S::Click("tab:DECK")),
            ("DEFAULT asks", S::Click("DEFAULT")),
            ("Cancel: nothing changes", S::Click("ask:Cancel")),
            // The third pass's functions, learned and played (state lines: `more`).
            ("the MIXER tab again", S::Click("tab:MIXER")),
            ("ADD (MIXER)", S::Click("ADD")),
            ("MasterCue is added", S::Click("add:MasterCue")),
            ("LEARN is armed", S::Click("LEARN")),
            ("note 20 learned for MasterCue", S::Send([0x90, 0x20, 0x7F])),
            ("release", S::Send([0x90, 0x20, 0x00])),
            ("LEARN is switched off", S::Click("LEARN")),
            ("MASTER CUE before", S::Note("more")),
            ("MasterCue pressed: master cue off", S::Send([0x90, 0x20, 0x7F])),
            ("release", S::Send([0x90, 0x20, 0x00])),
            ("MASTER CUE after", S::Note("more")),
            ("the PAD tab", S::Click("tab:PAD")),
            ("ADD (PAD)", S::Click("ADD")),
            ("BeatJump Bank Right is added", S::Add("Parameter2Right_BeatJump")),
            ("LEARN is armed", S::Click("LEARN")),
            ("note 21 learned for it", S::Send([0x90, 0x21, 0x7F])),
            ("release", S::Send([0x90, 0x21, 0x00])),
            ("LEARN is switched off", S::Click("LEARN")),
            ("BeatJump Bank Right pressed: page 5 -> 9", S::Send([0x90, 0x21, 0x7F])),
            ("release", S::Send([0x90, 0x21, 0x00])),
            ("the beat jump page", S::Note("more")),
            ("KeyShiftMode is added", S::Add("KeyShift")),
            ("LEARN is armed", S::Click("LEARN")),
            ("note 22 learned for it", S::Send([0x90, 0x22, 0x7F])),
            ("release", S::Send([0x90, 0x22, 0x00])),
            ("LEARN is switched off", S::Click("LEARN")),
            ("KeyShiftMode pressed: deck 1 shows KEY SHIFT", S::Send([0x90, 0x22, 0x7F])),
            ("release", S::Send([0x90, 0x22, 0x00])),
            ("the pad mode", S::Note("more")),
            ("the SAMPLER tab", S::Click("tab:SAMPLER")),
            ("ADD (SAMPLER)", S::Click("ADD")),
            ("the Sampler submenu", S::Click("cat:Sampler")),
            ("Sampler9 Play (the second eight) is added", S::Click("add:PAD1_Sampler#Sampler9 Play")),
            ("the rows of the tab", S::Note("rows")),
            ("the window closes", S::Click("close")),
        ];
        // `PREPDECK_SHOT_PLAYER=mids1test` with `PREPDECK_MIDI_RB_DIR=<folder>` holding the user's
        // DDJ-S1 and Jog Helper rows as "<test controller>.midi.csv" (a copy, header renamed):
        // the window shows that mapping as read from rekordbox's folder, each function the
        // two mappings use is sent with its own code, and a change made in the window is saved
        // to recordbox's folder.
        let steps = if !s1 { steps } else {
            vec![
                ("the MIDI button opens the window", S::Click("MIDI")),
                ("the device list opens", S::Click("device")),
                ("the test controller (with the DDJ-S1 rows) is picked: DECK", S::Click("item:rbxtest-midi4 controller")),
                ("PAD tab", S::Click("tab:PAD")),
                ("FX tab", S::Click("tab:FX")),
                ("MIXER tab", S::Click("tab:MIXER")),
                ("BROWSE tab", S::Click("tab:BROWSE")),
                ("OTHER tab", S::Click("tab:OTHER")),
                ("back to DECK", S::Click("tab:DECK")),
                ("before", S::Note("state")),
                ("PlayPause 900B", S::Send([0x90, 0x0B, 0x7F])),
                ("release", S::Send([0x90, 0x0B, 0x00])),
                ("Memory 902F (a memory cue here)", S::Send([0x90, 0x2F, 0x7F])),
                ("release", S::Send([0x90, 0x2F, 0x00])),
                ("CallPrev 9051 (not looping: previous memory cue)", S::Send([0x90, 0x51, 0x7F])),
                ("release", S::Send([0x90, 0x51, 0x00])),
                ("state", S::Note("state")),
                ("AutoLoop 9014", S::Send([0x90, 0x14, 0x7F])),
                ("release", S::Send([0x90, 0x14, 0x00])),
                ("state", S::Note("state")),
                ("CallNext 9015 (looping: the loop doubles)", S::Send([0x90, 0x15, 0x7F])),
                ("release", S::Send([0x90, 0x15, 0x00])),
                ("state", S::Note("state")),
                ("LoopMove B04F +1", S::Send([0xB0, 0x4F, 0x01])),
                ("state", S::Note("state")),
                ("LoopMove B04F -1", S::Send([0xB0, 0x4F, 0x7F])),
                ("state", S::Note("state")),
                ("ActiveLoop 9050", S::Send([0x90, 0x50, 0x7F])),
                ("release", S::Send([0x90, 0x50, 0x00])),
                ("ReloopExit 9012 (loop off)", S::Send([0x90, 0x12, 0x7F])),
                ("release", S::Send([0x90, 0x12, 0x00])),
                ("VinylAdjustBrake B009 = 0x40", S::Send([0xB0, 0x09, 0x40])),
                ("VinylAdjustTouchRelease B104 = 0x7F", S::Send([0xB1, 0x04, 0x7F])),
                ("state", S::Note("state")),
                ("PanelForward 9446", S::Send([0x94, 0x46, 0x7F])),
                ("release", S::Send([0x94, 0x46, 0x00])),
                ("state", S::Note("state")),
                ("PanelForward 9446", S::Send([0x94, 0x46, 0x7F])),
                ("release", S::Send([0x94, 0x46, 0x00])),
                ("state", S::Note("state")),
                ("SwitchActiveWindow 9447", S::Send([0x94, 0x47, 0x7F])),
                ("release", S::Send([0x94, 0x47, 0x00])),
                ("state", S::Note("state")),
                ("SwitchActiveWindow 9447 again", S::Send([0x94, 0x47, 0x7F])),
                ("release", S::Send([0x94, 0x47, 0x00])),
                ("state", S::Note("state")),
                ("FX1TapBeatWithLongPress 9241 held", S::Send([0x92, 0x41, 0x7F])),
                ("tap: TAP mode", S::Note("state")),
                ("held", S::Note("wait")),
                ("held", S::Note("wait")),
                ("held", S::Note("wait")),
                ("held", S::Note("wait")),
                ("held", S::Note("wait")),
                ("held", S::Note("wait")),
                ("held", S::Note("wait")),
                ("held", S::Note("wait")),
                ("held", S::Note("wait")),
                ("held", S::Note("wait")),
                ("held", S::Note("wait")),
                ("held", S::Note("wait")),
                ("held", S::Note("wait")),
                ("held", S::Note("wait")),
                ("held", S::Note("wait")),
                ("held", S::Note("wait")),
                ("held", S::Note("wait")),
                ("held", S::Note("wait")),
                ("held", S::Note("wait")),
                ("held", S::Note("wait")),
                ("held a second: AUTO", S::Note("state")),
                ("release", S::Send([0x92, 0x41, 0x00])),
                ("FX1Assign.CH2 9211 (helper)", S::Send([0x92, 0x11, 0x7F])),
                ("state", S::Note("state")),
                ("the switch leaves CH2 (9211 off) for MASTER (9212)", S::Send([0x92, 0x11, 0x00])),
                ("on MASTER", S::Send([0x92, 0x12, 0x7F])),
                ("state", S::Note("state")),
                ("PitchBendUp 9071 held (helper nudge)", S::Send([0x90, 0x71, 0x7F])),
                ("state", S::Note("state")),
                ("release", S::Send([0x90, 0x71, 0x00])),
                ("SearchFwd 9073 held", S::Send([0x90, 0x73, 0x7F])),
                ("state", S::Note("state")),
                ("release", S::Send([0x90, 0x73, 0x00])),
                ("Vinyl 9035 (off)", S::Send([0x90, 0x35, 0x7F])),
                ("release", S::Send([0x90, 0x35, 0x00])),
                ("state", S::Note("state")),
                ("Reverse 906A", S::Send([0x90, 0x6A, 0x7F])),
                ("release", S::Send([0x90, 0x6A, 0x00])),
                ("state", S::Note("state")),
                ("Reverse 906A off", S::Send([0x90, 0x6A, 0x7F])),
                ("release", S::Send([0x90, 0x6A, 0x00])),
                ("PlayPause 900B (pause)", S::Send([0x90, 0x0B, 0x7F])),
                ("release", S::Send([0x90, 0x0B, 0x00])),
                ("the lights sent", S::Note("leds")),
                ("the first DECK row is selected", S::Click("row:0")),
                ("LEARN is armed", S::Click("LEARN")),
                ("a new code (9058) for it", S::Send([0x90, 0x58, 0x7F])),
                ("release", S::Send([0x90, 0x58, 0x00])),
                ("LEARN is switched off", S::Click("LEARN")),
                ("the window closes (saves)", S::Click("close")),
                ("the files", S::Note("files")),
            ]
        };
        let Some((name, s)) = steps.get(step) else {
            if step == steps.len() && phase == 0 {
                eprintln!("miditest: done; {} mapped messages handled, {} codes learned", self.midi.handled, self.midi.win.learned);
            }
            // (The run is on a clock now, not a number of frames: it ends itself.)
            if step == steps.len() + 1 && phase == 0 {
                std::process::exit(0);
            }
            return;
        };
        match s {
            S::Click(what) => {
                let Some(p) = self.midi.win.at.get(*what).copied() else {
                    if phase == 6 {
                        eprintln!("miditest: {name}: NOT FOUND on screen: {what}");
                    }
                    return;
                };
                match phase {
                    0 => raw.events.push(crate::gui::Event::PointerMoved(p)),
                    1 => click(raw, p, true),
                    2 => click(raw, p, false),
                    6 => eprintln!("miditest: {name} -> {}", self.midi_state_line()),
                    _ => {}
                }
            }
            S::Add(name) => {
                if phase == 0 {
                    add_row(self, name);
                }
                if phase == 6 {
                    eprintln!("miditest: {name} -> {}", self.midi_state_line());
                }
            }
            S::Send(m) => {
                if phase == 0 {
                    test_send(*m);
                }
                if phase == 6 {
                    let playing = self.player.decks[0].lock().playing;
                    eprintln!("miditest: {name} [{:02X} {:02X} {:02X}] -> deck 1 playing {playing}; {}", m[0], m[1], m[2], self.midi_state_line());
                }
            }
            S::Note(kind) => {
                if phase == 6 {
                    if *kind == "state" {
                        eprintln!("miditest: {name}: {}", self.s1_state());
                    } else if *kind == "more" {
                        let pm = crate::pads::PadMode::from_code(self.px.pad_mode[0]).label();
                        eprintln!("miditest: {name}: master_cue {} | beat_jump_page deck1 {} | pad mode deck1 {pm} | cfx_user {} kind {}", self.midi.more.master_cue, self.prefs.pads.beat_jump_page[0], self.px.cfx_user, self.px.cfx_kind);
                    } else if *kind == "rows" {
                        let rows: Vec<String> = self.midi.win.rows.get(self.midi.win.tab).map(|v| v.iter().map(|r| format!("{} ({})", r.display, r.name)).collect()).unwrap_or_default();
                        eprintln!("miditest: {name}: {}", rows.join(", "));
                    } else if *kind == "wait" {
                    } else if *kind == "files" {
                        let own = crate::db::data_dir().join("MidiMappings").join(format!("{TEST_NAME}.midi.csv"));
                        let rb = std::env::var("PREPDECK_MIDI_RB_DIR").map(|d| std::path::PathBuf::from(d).join(format!("{TEST_NAME}.midi.csv"))).unwrap_or_default();
                        let o = std::fs::read_to_string(&own).unwrap_or_else(|e| format!("<{e}>"));
                        let r = std::fs::read_to_string(&rb).unwrap_or_else(|e| format!("<{e}>"));
                        eprintln!("miditest: {name}: recordbox's file {} ({} lines, Sync at 9058: {}); stand-in rekordbox file {} ({} lines, Sync at 9058: {})", own.display(), o.lines().count(), o.contains(",9058,"), rb.display(), r.lines().count(), r.contains(",9058,"));
                    } else if *kind == "leds" {
                        let l: Vec<String> = test_leds().iter().map(|m| format!("{:02X}{:02X}={}", m[0], m[1], m[2])).collect();
                        eprintln!("miditest: {name}: {}", l.join(" "));
                    } else {
                        let text = std::fs::read_to_string(&file).unwrap_or_else(|e| format!("<{e}>"));
                        eprintln!("miditest: {name} {file}: {:?}", text);
                    }
                }
            }
        }
        let _ = NO_FUNCTION;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::midi_csv::{Entry, Kind, Opts};

    fn e(name: &str, code: u16, ro: bool) -> Entry {
        Entry { name: name.into(), function: name.into(), kind: Kind::Button, deck: 1, code, opts: Opts { ro, ..Default::default() }, comment: String::new(), user: false }
    }

    #[test]
    fn refusal_texts_follow_rekordbox() {
        // Another command of the window has the code: its tab and name are shown.
        assert_eq!(clash_alert(&Some(e("PlayPause", 0x900B, false)), &None).unwrap(), "This MIDI code is already assigned.\n\nDECK: \nPlayPause\n\nMIDI IN: 900B");
        assert_eq!(clash_alert(&None, &Some(e("TrackNext", 0x9010, false))).unwrap(), "This MIDI code is already assigned.\n\nDECK: \nTrackSearch Next\n\nMIDI OUT: 9010");
        // The same command on both sides: once, with both codes.
        assert_eq!(clash_alert(&Some(e("Cue", 0x900C, false)), &Some(e("Cue", 0x900C, false))).unwrap(), "This MIDI code is already assigned.\n\nDECK: \nCue\n\nMIDI IN: 900C\nMIDI OUT: 900C");
        // Two different ones: each with its code.
        assert_eq!(clash_alert(&Some(e("Cue", 0x900C, false)), &Some(e("Gain", 0xB004, false))).unwrap(), "This MIDI code is already assigned.\n\nDECK: \nCue\n\nMIDI IN: 900C\n\nMIXER: \nGain\n\nMIDI OUT: B004");
        // A read-only entry, or a function the window does not offer: it cannot be changed.
        assert_eq!(clash_alert(&Some(e("JogTouch", 0x9036, true)), &None).unwrap(), "You cannot change the assignment for this MIDI code.\n\nMIDI IN: 9036");
        assert_eq!(clash_alert(&Some(e("LoadedIndicator", 0x9060, false)), &None).unwrap(), "You cannot change the assignment for this MIDI code.\n\nMIDI IN: 9060");
        assert_eq!(clash_alert(&None, &None), None);
    }

    #[test]
    fn a_button_for_pad_row_keeps_led_values() {
        let mut r = LearnRow { name: "PlayPause".into(), display: "PlayPause".into(), deck: 1, input: None, output: None, ty: T_BUTTON, comment: String::new(), min: -1, max: -1 };
        assert_eq!((r.entry().min, r.entry().max, r.entry().kind), (-1, -1, Kind::Button));
        r.ty = T_BUTTON_PAD;
        assert_eq!((r.entry().min, r.entry().max, r.entry().kind), (0, 127, Kind::Button));
        r.ty = T_KNOB14;
        assert_eq!(r.entry().kind, Kind::KnobSliderHiRes);
        // The six columns rekordbox shows, at its widths.
        assert_eq!(WIDTHS.iter().sum::<f32>(), 850.0);
        assert_eq!(shown_tabs().len(), 9);
    }
}
