//! The Automix playlist pane, its header buttons and the "Automix settings" dialog.
//!
//! rekordbox 7.2.19 (`checks/re-7.2.19/pads-sampler-automix.md` C2, and for this file
//! `browse::LowerContainer::resized` 0x101bf217c, `onAutomixBrowse` 0x101bf332c,
//! `AutomixListHeader::resized` / `paint` 0x100b755ac / 0x100b75250 and the dialog's
//! constructor and `resized` 0x101cb5df0 / 0x101cb67e0):
//!
//! - The pane is one of the windows beside the track list, opened by the sixth tile of the
//!   right-hand strip (PERFORMANCE mode only; `automix/autoMixBrows_btn`), and it takes half
//!   of the list's width (`onBrowseButtonClicked(-0.5)`).
//! - Its header is 26 pt: the title "Automix (<n> Tracks) " from 10 pt, then Start/Stop
//!   (22 x 22) at x0 = max(width - 168, title + 17), a 1 pt divider 20 pt before and 40 pt
//!   after it, Clear at x0 + 60, Save at x0 + 100 and Settings at x0 + 140 (20 x 20 each).
//! - The dialog is 504 x 266: title (20 pt bold) centred at y 16, three 16 pt check rows at
//!   y 48 / 80 / 112 with their labels from x 36, "Auto crossfade manual start" at y 164, the
//!   pull-down at (36, 184, 460 x 22) and OK (100 x 30) centred at y 228.
//!
//! There is no picture of the pane in the reference set: the positions above are rekordbox's
//! own numbers, the colours and the list's columns are recordbox's (they follow its other lists).

use crate::c_bar::Bars;
use crate::c_menu::{Items, RightMenu};
use crate::app::*;
use crate::c_automix;
use crate::c_text::Texts;
use crate::automix::{Ask, State};
use crate::theme::*;
use crate::ui_browser::{list_font, ROW_H};
use crate::ui_kit as kit;
use eframe::egui;
use egui::{pos2, vec2, Align2, Color32, Rect, Sense, Stroke, Ui};

/// Where the pane's controls were last drawn (the scripted run aims at these).
#[derive(Default, Clone)]
pub struct PaneMap {
    /// The mixer's on-screen crossfader (for the scripted run).
    pub xfader: Option<egui::Rect>,
    pub tile: Option<Rect>,
    pub pane: Option<Rect>,
    pub play: Option<Rect>,
    pub clear: Option<Rect>,
    pub save: Option<Rect>,
    pub settings: Option<Rect>,
    pub rows: Vec<Rect>,
    /// The dialog's controls: repeat, random, double-click, pull-down, OK.
    pub dialog: [Option<Rect>; 5],
    /// Buttons of the question or alert on screen.
    pub buttons: Vec<Rect>,
    /// A playlist being dragged from the tree on the last frame.
    pub node_drag: Option<i64>,
}

pub const TIMING_ITEMS: [(u8, &str); 3] = [(2, "Start auto crossfade when loading a track to a standby deck."), (3, "Start auto crossfade when starting a track on a standby deck."), (1, "Disable auto crossfade manual start")];

/// Show or hide the pane; it is one of the windows beside the list, so the others close.
pub fn toggle_pane(app: &mut App) {
    let on = !app.prefs.mixx.automix.pane;
    if on {
        crate::ui_browser_ext::set_right_panel(app, 0);
        app.automix_ensure_loaded();
    }
    app.prefs.mixx.automix.pane = on;
    app.save_prefs();
}

/// The pane beside the track list. Takes the list's rectangle and returns what is left of it.
pub fn pane(app: &mut App, ui: &mut Ui, list: Rect) -> Rect {
    let m = &mut app.mixx.automix.ui;
    (m.pane, m.play, m.clear, m.save, m.settings) = (None, None, None, None, None);
    m.rows.clear();
    // One window at a time: another window opened since closes this one.
    if app.prefs.mixx.automix.pane && crate::ui_browser_ext::right_panel(app) != 0 {
        app.prefs.mixx.automix.pane = false;
    }
    let dragged_node = std::mem::replace(&mut app.mixx.automix.ui.node_drag, app.node_drag);
    if !app.prefs.mixx.automix.pane || !app.performance() || list.width() < 420.0 {
        return list;
    }
    app.automix_ensure_loaded();
    let pw = ((list.width() - 5.0) * 0.5).round();
    let r = Rect::from_min_max(pos2(list.max.x - pw, list.min.y), list.max);
    let rest = Rect::from_min_max(list.min, pos2(r.min.x - 5.0, list.max.y));
    app.mixx.automix.ui.pane = Some(r);

    let n = app.mixx.automix.list.len();
    let running = app.automix_processing();
    let (clicked, controls) = c_automix::head(ui, r, &c_automix::Head { count: n as u32, running, tips: app.prefs.tooltips });
    let [play, clear, save, settings] = [c_automix::START, c_automix::CLEAR, c_automix::SAVE, c_automix::SETTINGS].map(|c| controls.get(c).map(|c| c.rect));
    let m = &mut app.mixx.automix.ui;
    (m.play, m.clear, m.save, m.settings) = (play, clear, save, settings);
    match clicked {
        c_automix::START => app.automix_start_stop(),
        // An empty list is simply cleared; otherwise rekordbox asks about saving it first.
        c_automix::CLEAR if app.mixx.automix.list.is_empty() => app.automix_clear(),
        c_automix::CLEAR => app.mixx.automix.ask = Some(Ask::Clear),
        c_automix::SAVE => {
            if let Some(id) = app.automix_save_as_playlist() {
                let name = app.node(id).map(|x| x.name.clone()).unwrap_or_default();
                app.toast(format!("Saved as playlist \"{name}\"."));
            }
        }
        c_automix::SETTINGS => app.mixx.automix.settings_open = true,
        _ => {}
    }

    // ---- drops: tracks dragged from a list are added; a playlist dragged from the tree
    // becomes the Automix playlist (asked first when the list has tracks).
    let ptr = ui.ctx().pointer_latest_pos();
    let released = ui.input(|i| i.pointer.any_released());
    let over = ptr.is_some_and(|pp| r.contains(pp));
    if (app.drag.is_some() || dragged_node.is_some() || app.node_drag.is_some()) && crate::ui_feel::drop_glow(ui, egui::Id::new(("feel_tgt", r.min.x as i32, r.min.y as i32)), r, over, 2.0) {
        ui.painter().rect_stroke(r, 2.0, Stroke::new(1.5_f32, BLUE), egui::StrokeKind::Inside);
    }
    if released && over {
        if let Some(ids) = app.drag.clone() {
            app.automix_add(&ids);
        } else if let Some(node) = dragged_node.or(app.node_drag) {
            select_as_automix(app, node);
        }
    }

    // ---- the list
    if n == 0 {
        return rest;
    }
    let body = c_automix::place(r);
    let mut bui = ui.new_child(egui::UiBuilder::new().max_rect(body).id_salt("automix_list"));
    bui.set_clip_rect(body.intersect(ui.clip_rect()));
    bui.spacing_mut().item_spacing = vec2(0.0, 0.0);
    let (size, bold) = (list_font(app).size, app.prefs.browse_bold);
    let alnum = app.prefs.key_alnum;
    let on_deck: [Option<(usize, State)>; 2] = std::array::from_fn(|d| {
        let pl = &app.mixx.automix.engine.players[d];
        pl.row.filter(|_| running && pl.loading.is_none()).map(|row| (row, pl.state)).or(pl.loading.filter(|_| running).map(|(_, row)| (row, State::Reserved)))
    });
    let mut remove: Option<Vec<usize>> = None;
    let mut load: Option<(usize, usize)> = None;
    let mut rects = vec![];
    egui::ScrollArea::vertical().id_salt("automix_rows").auto_shrink([false, false]).show_rows(&mut bui, ROW_H, n, |ui, range| {
        let shown: Vec<c_automix::Row> = range.clone().map(|ri| {
            let t = app.track(app.mixx.automix.list[ri]);
            c_automix::Row {
                number: ri as u32 + 1,
                // The deck that it is on: lit while it is the one playing out.
                deck: (0..2).find_map(|d| on_deck[d].filter(|(row, _)| *row == ri).map(|(_, s)| (d as u32 + 1, s == State::Active))),
                selected: app.mixx.automix.selected.contains(&ri),
                missing: t.is_none_or(|t| t.missing),
                texts: [
                    t.map(|t| t.display_title()).unwrap_or_default(),
                    t.map(|t| t.artist.clone()).unwrap_or_default(),
                    t.filter(|t| t.bpm > 0.0).map(|t| format!("{:.2}", t.bpm)).unwrap_or_default(),
                    t.filter(|t| t.duration > 0.0).map(|t| fmt_time(t.duration, false)).unwrap_or_default(),
                    t.map(|t| t.key_label(alnum)).unwrap_or_default(),
                ],
            }
        }).collect();
        let (place, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H * shown.len() as f32), Sense::hover());
        let controls = c_automix::rows(ui, place, &shown, ROW_H, size, bold);
        for (row, ri) in shown.iter().zip(range) {
            let Some(resp) = controls.get(row.number) else { continue };
            rects.push(resp.rect);
            let sel = row.selected;
            if resp.clicked() || (resp.secondary_clicked() && !sel) {
                let (cmd, shift) = ui.input(|i| (i.modifiers.command, i.modifiers.shift));
                let s = &mut app.mixx.automix;
                match (shift, s.anchor, cmd) {
                    (true, Some(a), _) => s.selected = (a.min(ri)..=a.max(ri)).collect(),
                    (_, _, true) => {
                        if !s.selected.insert(ri) {
                            s.selected.remove(&ri);
                        }
                        s.anchor = Some(ri);
                    }
                    _ => {
                        s.selected = [ri].into_iter().collect();
                        s.anchor = Some(ri);
                    }
                }
            }
            // Double-click loads to a deck only when the setting allows it, or with Alt held.
            if resp.double_clicked() && (app.prefs.mixx.automix.double_click_load || ui.input(|i| i.modifiers.alt)) {
                load = Some((ri, standby_deck(app)));
            }
            resp.right_menu(|ui| {
                for d in 0..2usize {
                    if ui.item(format!("Load to Deck {}", d + 1)).clicked() {
                        load = Some((ri, d));
                        ui.close_menu();
                    }
                }
                ui.line();
                if ui.item("Delete tracks from the playlist").clicked() {
                    let s = &app.mixx.automix.selected;
                    remove = Some(if s.contains(&ri) { s.iter().copied().collect() } else { vec![ri] });
                    ui.close_menu();
                }
            });
        }
    });
    app.mixx.automix.ui.rows = rects;
    if let Some(rows) = remove {
        remove_rows(app, rows);
    }
    if let Some((row, deck)) = load {
        app.automix_load_row(row, deck);
    }
    rest
}

fn remove_rows(app: &mut App, rows: Vec<usize>) {
    let list = std::mem::take(&mut app.mixx.automix.list);
    app.mixx.automix.list = list.into_iter().enumerate().filter(|(n, _)| !rows.contains(n)).map(|(_, track)| track).collect();
    app.mixx.automix.selected.clear();
    app.automix_changed();
}

/// Delete and Backspace are for the rows chosen here while the mouse is over them. Nothing else sees the key then: the list
/// of tracks would remove those that are chosen there. Before all other keys.
pub fn keys(app: &mut App, ctx: &egui::Context) {
    let shown = app.prefs.mixx.automix.pane && app.performance() && app.mixx.automix.ask.is_none() && app.dialogs.confirm_remove.is_none();
    let over = app.mixx.automix.ui.pane.zip(ctx.pointer_latest_pos()).is_some_and(|(r, at)| r.contains(at));
    if !shown || !over || app.mixx.automix.selected.is_empty() || ctx.memory(|m| m.focused().is_some()) {
        return;
    }
    let pressed = ctx.input_mut(|i| [egui::Key::Delete, egui::Key::Backspace].map(|k| i.consume_key(egui::Modifiers::NONE, k)));
    if pressed.contains(&true) {
        remove_rows(app, app.mixx.automix.selected.iter().copied().collect());
    }
}

/// The deck a double-clicked row goes to: the one waiting while Automix runs, else the
/// active deck when it is deck 1 or 2.
fn standby_deck(app: &App) -> usize {
    let e = &app.mixx.automix.engine;
    if e.processing {
        return (0..2).find(|d| e.players[*d].state != State::Active).unwrap_or(1);
    }
    (app.px.active as usize).min(1)
}

/// "Select as Automix playlist" (tree menu, or a playlist dropped on the pane).
pub fn select_as_automix(app: &mut App, node: i64) {
    app.automix_ensure_loaded();
    if app.node(node).is_none() {
        return;
    }
    if app.mixx.automix.list.is_empty() {
        app.automix_assign(node);
    } else {
        app.mixx.automix.ask = Some(Ask::Assign(node));
    }
}

/// Tree menu of a playlist (PERFORMANCE mode).
pub fn node_menu(app: &mut App, ui: &mut Ui, node: i64) {
    if !app.performance() {
        return;
    }
    if ui.item("Select as Automix playlist").clicked() {
        select_as_automix(app, node);
        ui.close_menu();
    }
}

/// Track menu ("Add tracks to Automix playlist"; rekordbox notes it is "Only for Automix
/// playlists in the PERFORMANCE mode.").
pub fn track_menu(app: &mut App, ui: &mut Ui, sel: &[i64]) {
    if !app.performance() {
        return;
    }
    if ui.item("Add tracks to Automix playlist").clicked() {
        app.automix_add(sel);
        ui.close_menu();
    }
}

/// The dialog, the Yes / No / Cancel questions and the alerts.
pub fn windows(app: &mut App, ctx: &egui::Context) {
    app.mixx.automix.ui.buttons.clear();
    let center = Align2::CENTER_CENTER;
    if app.mixx.automix.settings_open {
        settings_dialog(app, ctx);
    }
    if let Some(ask) = app.mixx.automix.ask.clone() {
        let (title, text) = match ask {
            Ask::Clear => ("Clear current Automix playlist", "The current Automix playlist will be cleared."),
            Ask::Assign(_) => ("Assign a playlist", "The current Automix playlist will be overwritten."),
        };
        let mut answer = None;
        let mut rects = vec![];
        kit::dialog(ctx, title).id(egui::Id::new("automix_ask")).resizable(false).anchor(center, vec2(0.0, 0.0)).show(ctx, |ui| {
            kit::apply_style(ui);
            ui.set_width(420.0);
            kit::message(ui, text);
            kit::message(ui, "Do you want to save the current Automix playlist as a playlist?");
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.add_space(((ui.available_width() - 3.0 * 96.0 - 16.0) / 2.0).max(0.0));
                for (i, l) in ["Yes", "No", "Cancel"].iter().enumerate() {
                    let resp = ui.add(kit::btn(*l).min_size(vec2(96.0, 24.0)));
                    rects.push(resp.rect);
                    if resp.clicked() {
                        answer = Some(i);
                    }
                }
            });
        });
        app.mixx.automix.ui.buttons = rects;
        if let Some(a) = answer {
            app.mixx.automix.ask = None;
            if a == 0 {
                app.automix_save_as_playlist();
            }
            if a != 2 {
                match ask {
                    Ask::Clear => app.automix_clear(),
                    Ask::Assign(node) => app.automix_assign(node),
                }
            }
        }
    }
    if let Some(text) = app.mixx.automix.alert.clone() {
        let mut ok = false;
        let mut rects = vec![];
        kit::dialog(ctx, "recordbox").id(egui::Id::new("automix_alert")).resizable(false).anchor(center, vec2(0.0, 0.0)).show(ctx, |ui| {
            kit::apply_style(ui);
            ui.set_width(380.0);
            kit::message(ui, &text);
            ui.add_space(14.0);
            ui.vertical_centered(|ui| {
                let resp = ui.add(kit::btn("OK").min_size(vec2(96.0, 24.0)));
                rects.push(resp.rect);
                ok = resp.clicked();
            });
        });
        app.mixx.automix.ui.buttons = rects;
        if ok {
            app.mixx.automix.alert = None;
        }
    }
}

fn settings_dialog(app: &mut App, ctx: &egui::Context) {
    let (w, h) = (504.0f32, 266.0f32);
    let mut close = false;
    let mut map = [None; 5];
    egui::Window::new("automix_settings")
        .title_bar(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .frame(egui::Frame::window(&ctx.style()).fill(BG2.c()).stroke(Stroke::new(1.0_f32, gy(0x3A3A3A))).inner_margin(0.0).corner_radius(4.0))
        .show(ctx, |ui| {
            kit::apply_style(ui);
            let (r, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
            let p = ui.painter().clone();
            let o = r.min;
            p.write(pos2(o.x + w / 2.0, o.y + 26.0), Align2::CENTER_CENTER, "Automix settings", kit::inter_bold(17.0), WHITE.c());
            let o2 = app.prefs.mixx.automix.clone();
            let rows: [(f32, f32, &str, bool); 3] = [
                (48.0, 16.0, "Repeat playback", o2.repeat),
                (80.0, 16.0, "Random playback", o2.random),
                (112.0, 36.0, "Allow loading to deck by double-clicking an item on a Automix playlist (or pressing the Alt/Option key + double-click).", o2.double_click_load),
            ];
            for (i, (y, lh, label, on)) in rows.iter().enumerate() {
                let br = Rect::from_min_size(o + vec2(16.0, *y), vec2(16.0, 16.0));
                let lr = Rect::from_min_size(o + vec2(36.0, *y - 1.0), vec2(466.0 - 4.0, *lh));
                let resp = ui.interact(br.union(Rect::from_min_size(lr.min, vec2(lr.width(), 16.0))), ui.id().with(("amx_set", i)), Sense::click());
                kit::paint_checkbox(&p, Rect::from_center_size(br.center(), vec2(14.0, 14.0)), *on, true);
                let g = crate::c_text::Line::new(ui.ctx(), *label, kit::inter(13.5), WHITE.c(), 0.0, lr.width());
                p.put(pos2(lr.min.x + 4.0, if *lh > 16.0 { lr.min.y } else { br.center().y - g.size().y / 2.0 }), &g);
                map[i] = Some(br);
                if resp.clicked() {
                    let a = &mut app.prefs.mixx.automix;
                    match i {
                        0 => a.repeat = !a.repeat,
                        1 => a.random = !a.random,
                        _ => a.double_click_load = !a.double_click_load,
                    }
                    app.save_prefs();
                }
            }
            p.write(o + vec2(20.0, 172.0), Align2::LEFT_CENTER, "Auto crossfade manual start", kit::inter(13.5), WHITE.c());
            // The pull-down: rekordbox's order (ids 2, 3, 1).
            let cr = Rect::from_min_size(o + vec2(36.0, 184.0), vec2(460.0, 22.0));
            map[3] = Some(cr);
            let cur = match app.prefs.mixx.automix.crossfade_timing {
                1 => 1,
                3 => 3,
                _ => 2,
            };
            let label = TIMING_ITEMS.iter().find(|x| x.0 == cur).map(|x| x.1).unwrap_or("");
            let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(cr).layout(egui::Layout::left_to_right(egui::Align::Center)));
            kit::combo("AutomixManualFade", 460.0, label, 12.5).height(120.0).show_ui(&mut cui, |ui| {
                for (id, text) in TIMING_ITEMS {
                    if crate::c_list::item(ui, cur == id, text.into(), Some(kit::inter(12.5)), Color32::TRANSPARENT).clicked() {
                        app.prefs.mixx.automix.crossfade_timing = id;
                        app.save_prefs();
                    }
                }
            });
            let ok = Rect::from_min_size(o + vec2(w / 2.0 - 50.0, 228.0), vec2(100.0, 30.0));
            map[4] = Some(ok);
            let resp = ui.interact(ok, ui.id().with("amx_set_ok"), Sense::click());
            crate::ui_feel::button_face(&p, ok, &resp);
            p.write(ok.center(), Align2::CENTER_CENTER, "OK", kit::inter(13.0), WHITE.c());
            if resp.clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                close = true;
            }
        });
    app.mixx.automix.ui.dialog = map;
    if close {
        app.mixx.automix.settings_open = false;
    }
}
