//! The Sampler tree and its lists on screen.
//!
//! What is known of rekordbox 7.2.19 (there is no picture of this tree in the reference set):
//! - PERFORMANCE mode has a "Sampler" tile in the source strip, the fifth, right after Track
//!   Suggestion (reference performance/07; Export mode's strip has none): nine squares of 4 pt
//!   on a 5 pt pitch.
//! - The tree's root is "Sampler" (`TreeViewer::addSamplerRoot` 0x10155a0b4); its rows are
//!   sorted "All Samples", "Capture", then the lists and folders by name
//!   (`SamplerItemSorter::compareElements` 0x101591f74).
//! - Menu texts: "Create New Sampler List", "Delete Sampler List", "Remove from Sampler List",
//!   "Add To Sampler List", "Load the top 16 tracks into the current sampler bank", and
//!   "Track Type" with "Oneshot Sample", "Loop Sample", "Normal Track"
//!   (`BrowsePopupMenuManager::addSamplerMenu` 0x1001147e4).
//! The list's columns and the rows' glyphs are recordbox's own.

use crate::wake::Again as _;
use crate::input::Seen as _;
use crate::focus::Keys as _;
use crate::c_dialog::Dialog;
use crate::c_draw::Draw;
use crate::c_bar::Bars;
use crate::c_field::TextField;
use crate::c_menu::{Items, RightMenu};
use crate::app::*;
use crate::c_table;
use crate::c_text::Texts;
use crate::c_tree::{tree_row, TreeIcon};
use crate::sampler_lib::*;
use crate::theme::*;
use crate::ui_browser::{TREE_FONT};
use crate::ui_kit as kit;
use crate::gui::{pos2, vec2, Align2, FontId, Rect, Sense};
use crate::ui::Ui;

/// The Sampler tile is shown in PERFORMANCE mode only (rekordbox's Export strip has none).
pub fn tile_shown(app: &App, name: &str) -> bool {
    name != "Sampler" || app.performance()
}

/// The tile was clicked: the tree shows the Sampler root, the list All Samples.
pub fn open(app: &mut App) {
    app.smplib_ready();
    if !matches!(app.view, View::Sampler(_)) {
        app.set_view(View::Sampler(ALL_SAMPLES));
    }
}

fn sorted_children(app: &App, parent: i64) -> Vec<SamplerList> {
    let mut v: Vec<SamplerList> = app.mixx.lib.lists.iter().filter(|l| l.parent == parent).cloned().collect();
    v.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.id.cmp(&b.id)));
    v
}

fn import_pack_dialog(app: &mut App) {
    if let Some(f) = rfd::FileDialog::new().add_filter("Sampler pack", &["zip"]).set_title("Import Sampler Plus Pack").pick_file() {
        app.smplib_import_pack(&f);
    }
}

/// The tree pane while the Sampler tile is chosen.
pub fn tree(app: &mut App, ui: &mut Ui, _drop: &mut Vec<(Rect, i64)>) {
    // The Sampler tree belongs to PERFORMANCE mode.
    if !app.performance() {
        app.side = SideMode::Playlists;
        app.set_view(View::Collection);
        return;
    }
    app.smplib_ready();
    let mut map: Vec<(String, Rect)> = vec![];
    let released = ui.seen(|i| i.pointer.any_released());
    let ptr = ui.mouse();
    ui.add_space(2.0);
    crate::c_area::ScrollArea::vertical().id_salt("sampler_tree").auto_shrink([false, false]).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let open = !app.mixx.lib.root_closed;
        let root = tree_row(ui, 0, "Sampler", None, false, if open { TreeIcon::Open } else { TreeIcon::Closed }, 15.0);
        map.push(("root".into(), root.rect));
        if root.clicked() {
            app.mixx.lib.root_closed = open;
        }
        root.right_menu(|ui| {
            if ui.item("Create New Sampler List").clicked() {
                app.smplib_create(0);
                ui.close_menus();
            }
            if ui.item("Import Sampler Plus Pack").clicked() {
                ui.close_menus();
                import_pack_dialog(app);
            }
        });
        if !open {
            return;
        }
        for (id, name, glyph) in [(ALL_SAMPLES, "All Samples", TreeIcon::AllSamples), (CAPTURE, "Capture", TreeIcon::Capture)] {
            let count = if id == ALL_SAMPLES { app.mixx.lib.counts.get(&ALL_SAMPLES).copied() } else { None };
            let r = tree_row(ui, 1, name, count, app.view == View::Sampler(id), glyph, 15.0);
            map.push((name.to_string(), r.rect));
            if r.clicked() {
                app.set_view(View::Sampler(id));
            }
            r.right_menu(|ui| {
                if ui.item("Load the top 16 tracks into the current sampler bank").clicked() {
                    app.smplib_load_top16(id);
                    ui.close_menus();
                }
            });
        }
        list_rows(app, ui, 0, 1, &mut map, released, ptr);
    });
    app.mixx.lib.ui = map;
}

fn list_rows(app: &mut App, ui: &mut Ui, parent: i64, depth: usize, map: &mut Vec<(String, Rect)>, released: bool, ptr: Option<crate::gui::Pos2>) {
    for l in sorted_children(app, parent) {
        let folder = l.attribute == ATTR_FOLDER;
        let open = app.mixx.lib.open.contains(&l.id);
        let sel = app.view == View::Sampler(l.id);
        // Renaming in place.
        if app.mixx.lib.rename.as_ref().is_some_and(|(id, _)| *id == l.id) {
            let (rr, _) = ui.allocate_exact_size(vec2(ui.available_width(), 15.0), Sense::hover());
            let er = Rect::from_min_max(pos2(rr.min.x + 41.0 + depth as f32 * 20.0, rr.min.y - 1.0), pos2(rr.max.x - 6.0, rr.max.y + 1.0));
            let mut text = app.mixx.lib.rename.as_ref().map(|x| x.1.clone()).unwrap_or_default();
            let resp = ui.put(er, TextField::new(&mut text).font(rb(TREE_FONT)).margin(vec2(2.0, 0.0)));
            if !resp.has_keys() && !resp.lost_keys() {
                resp.ask_keys();
            }
            let done = resp.lost_keys();
            if done {
                let name = text.trim();
                if !name.is_empty() && name != l.name && !ui.seen(|i| i.key_pressed(crate::gui::Key::Escape)) {
                    let _ = app.db.rename_sampler_list(l.id, name);
                    app.smplib_reload();
                }
                app.mixx.lib.rename = None;
            } else {
                app.mixx.lib.rename = Some((l.id, text));
            }
            continue;
        }
        let count = if folder { None } else { Some(app.mixx.lib.counts.get(&l.id).copied().unwrap_or(0)) };
        let r = tree_row(ui, depth, &l.name, count, sel, if !folder { TreeIcon::Playlist } else if open { TreeIcon::FolderOpen } else { TreeIcon::FolderClosed }, 15.0);
        map.push((l.name.clone(), r.rect));
        if r.clicked() {
            if folder {
                if open {
                    app.mixx.lib.open.remove(&l.id);
                } else {
                    app.mixx.lib.open.insert(l.id);
                }
            }
            app.set_view(View::Sampler(l.id));
        }
        if r.double_clicked() {
            app.mixx.lib.rename = Some((l.id, l.name.clone()));
        }
        // Tracks dragged from a list and let go on a sampler list are added to it.
        if !folder && app.drag.is_some() && crate::ui_feel::drop_glow(ui, crate::gui::Id::new(("feel_tgt", r.rect.min.x as i32, r.rect.min.y as i32)), r.rect, ptr.is_some_and(|pp| r.rect.contains(pp)), 2.0) {
            ui.painter().edge(r.rect, 2.0, 1.5, BLUE);
        }
        if !folder && app.drag.is_some() && ptr.is_some_and(|pp| r.rect.contains(pp)) {
            if released {
                let ids = app.drag.clone().unwrap_or_default();
                let samples = app.smplib_samples_for_tracks(&ids);
                app.smplib_add(l.id, samples, false);
            }
        }
        r.right_menu(|ui| {
            if ui.item("Load the top 16 tracks into the current sampler bank").clicked() {
                app.smplib_load_top16(l.id);
                ui.close_menus();
            }
            ui.line();
            if ui.item("Create New Sampler List").clicked() {
                app.smplib_create(if folder { l.id } else { l.parent });
                ui.close_menus();
            }
            if ui.item("Rename").clicked() {
                app.mixx.lib.rename = Some((l.id, l.name.clone()));
                ui.close_menus();
            }
            if ui.item("Delete Sampler List").clicked() {
                app.mixx.lib.ask_delete = Some(l.id);
                ui.close_menus();
            }
        });
        if folder && open {
            list_rows(app, ui, l.id, depth + 1, map, released, ptr);
        }
    }
}

fn view_name(app: &App, id: i64) -> String {
    match id {
        ALL_SAMPLES => "All Samples".into(),
        CAPTURE => "Capture".into(),
        _ => app.mixx.lib.lists.iter().find(|l| l.id == id).map(|l| l.name.clone()).unwrap_or_default(),
    }
}

/// Note where something was drawn (the scripted run's targets).
pub fn note(app: &mut App, key: String, r: Rect) {
    let v = &mut app.mixx.lib.ui;
    v.retain(|x| x.0 != key);
    v.push((key, r));
}

pub fn note_slot(app: &mut App, idx: usize, r: Rect) {
    let v = &mut app.mixx.lib.slots_ui;
    v.retain(|x| x.0 != idx);
    v.push((idx, r));
}

/// Start dragging sampler list rows (see `list`).
pub fn start_drag(app: &mut App, picked: Vec<Sample>) {
    if picked.is_empty() {
        return;
    }
    // Existing collection entries are also eligible for ordinary playlist drops.
    // Never import on hover or substitute a later row for the first one.
    app.drag = picked.iter().map(|s| {
        app.track(s.track_id).map(|t| t.id).or_else(|| app.db.track_by_path(&s.path))
    }).collect();
    app.mixx.lib.drag = Some(picked);
}

/// Keep the sample rows until the target has seen the release event.
pub fn drag_frame(app: &mut App, ctx: &crate::context::Context) {
    let Some(rows) = app.mixx.lib.drag.as_ref() else { return };
    if !ctx.seen(|i| i.pointer.primary_down() || i.pointer.primary_released()) {
        app.mixx.lib.drag = None;
        app.drag = None;
        return;
    }
    if let Some(pp) = ctx.mouse() {
        let lp = crate::painter::Painter::on(ctx, crate::gui::LayerId::new(crate::gui::Order::Tooltip, crate::gui::Id::new("smplib_drag")));
        let name = if rows.len() == 1 { rows[0].name.clone() } else { format!("{} samples", rows.len()) };
        let r = Rect::from_min_size(pp + vec2(12.0, 6.0), vec2(8.0 + name.chars().count().min(40) as f32 * 6.5, 18.0));
        lp.fill(r, 3.0, gy(0x2A2A2A));
        lp.write(r.left_center() + vec2(4.0, 0.0), Align2::LEFT_CENTER, name, FontId::proportional(10.5), WHITE.c());
        ctx.again();
    }
}

/// The first empty slot of the current bank (None when the bank is full).
fn free_slot(app: &App) -> Option<usize> {
    let bank = app.prefs.sampler.bank.min(3) as usize;
    (0..app.sampler_pads()).map(|k| bank * 16 + k).find(|i| !app.sampler_loaded(*i))
}

/// The track list while a row of the Sampler tree is chosen.
pub fn list(app: &mut App, ui: &mut Ui, id: i64) {
    let r = ui.max_rect();
    if !app.performance() {
        c_table::head(ui, r, "Sampler list is not available in Export mode.", 0.0, &[], None);
        return;
    }
    app.smplib_ready();
    if app.mixx.lib.rows_for != Some(id) || app.mixx.lib.rows_dirty || id == CAPTURE {
        app.mixx.lib.rows = app.smplib_rows(id);
        if app.mixx.lib.rows_for != Some(id) {
            app.mixx.lib.selected.clear();
        }
        app.mixx.lib.rows_for = Some(id);
        app.mixx.lib.rows_dirty = false;
    }
    let rows = app.mixx.lib.rows.clone();
    let is_list = id > 0 && app.mixx.lib.lists.iter().any(|l| l.id == id && l.attribute == ATTR_LIST);
    let title = format!("Sampler › {} ({} {})", view_name(app, id), rows.len(), if rows.len() == 1 { "Track" } else { "Tracks" });
    let columns = c_table::columns(c_table::Kind::Samples, r.width());
    let place = c_table::head(ui, r, &title, 0.0, &columns, None);
    let mut load: Option<(usize, usize)> = None;
    let mut set_type: Option<i64> = None;
    let mut remove = false;
    let row = |app: &App, ri: usize| {
        let s = &rows[ri];
        c_table::Row {
            sign: match s.mode {
                MODE_LOOP => c_table::Sign::Loop,
                MODE_ONESHOT => c_table::Sign::Once,
                _ => c_table::Sign::None,
            },
            selected: app.mixx.lib.selected.contains(&ri),
            missing: false,
            cells: vec![
                (ri + 1).to_string(),
                String::new(),
                s.name.clone(),
                if s.bpm100 > 0 { format!("{:.2}", s.bpm100 as f64 / 100.0) } else { String::new() },
                if s.duration > 0.0 { fmt_time(s.duration, false) } else { String::new() },
                s.path.clone(),
            ],
        }
    };
    let all = c_table::Rows { id: crate::gui::Id::new(("smp_rows", id)), columns: &columns, count: rows.len(), sign_column: Some(1), drag: true };
    c_table::rows(app, ui, place, &all, row, |app, ui, range, controls| {
        for ri in range {
            let Some(resp) = controls.get(ri as u32 + 1) else { continue };
            let s = &rows[ri];
            note(app, format!("row{ri}"), resp.rect);
            // Dragged to a sampler slot (loads in its mode), a deck or a playlist (as the
            // collection track it is; a pack sample is imported first).
            if resp.drag_started() {
                if !app.mixx.lib.selected.contains(&ri) {
                    app.mixx.lib.selected = [ri].into_iter().collect();
                }
                let picked: Vec<Sample> = app.mixx.lib.selected.iter().filter_map(|i| rows.get(*i).cloned()).collect();
                start_drag(app, picked);
            }
            let sel = app.mixx.lib.selected.contains(&ri);
            if resp.clicked() || (resp.secondary_clicked() && !sel) {
                let cmd = ui.seen(|i| i.modifiers.command);
                let st = &mut app.mixx.lib.selected;
                if cmd {
                    if !st.insert(ri) {
                        st.remove(&ri);
                    }
                } else {
                    *st = [ri].into_iter().collect();
                }
            }
            // Double-click: into the first empty slot of the bank showing.
            if resp.double_clicked() {
                match free_slot(app) {
                    Some(idx) => load = Some((ri, idx)),
                    None => app.toast_err("Invalid operation. Load the sample to a vacant slot."),
                }
            }
            resp.right_menu(|ui| {
                ui.menu("Load to Sampler Slot", |ui| {
                    let bank = app.prefs.sampler.bank.min(3) as usize;
                    for k in 0..app.sampler_pads() {
                        if ui.item(format!("{}", k + 1)).clicked() {
                            load = Some((ri, bank * 16 + k));
                            ui.close_menus();
                        }
                    }
                });
                if s.id > 0 {
                    ui.menu("Track Type", |ui| {
                        for (m, name) in [(MODE_ONESHOT, "Oneshot Sample"), (MODE_LOOP, "Loop Sample"), (MODE_NORMAL, "Normal Track")] {
                            if ui.item_on(s.mode == m, name).clicked() {
                                set_type = Some(m);
                                ui.close_menus();
                            }
                        }
                    });
                }
                if is_list && ui.item("Remove from Sampler List").clicked() {
                    remove = true;
                    ui.close_menus();
                }
                if ui.item("Show in Folder").clicked() {
                    crate::desktop::show_in_folder(&s.path);
                    ui.close_menus();
                }
            });
        }
    });
    if let Some((ri, idx)) = load {
        if let Some(s) = rows.get(ri) {
            app.smplib_load_slot(idx, s);
        }
    }
    let picked: Vec<&Sample> = app.mixx.lib.selected.iter().filter_map(|i| rows.get(*i)).collect();
    if let Some(m) = set_type {
        let ids: Vec<i64> = picked.iter().map(|s| s.id).filter(|i| *i > 0).collect();
        let _ = app.db.set_sample_modes(&ids, m);
        // A sample made from a collection track: the track menu's Track Type is the same one.
        let tracks: Vec<i64> = picked.iter().map(|s| s.track_id).filter(|t| *t > 0).collect();
        if !tracks.is_empty() {
            app.set_track_type(&tracks, crate::sampler_lib::type_of_mode(m));
        }
        app.smplib_reload();
    } else if remove {
        let members: Vec<i64> = picked.iter().map(|s| s.member).filter(|m| *m > 0).collect();
        let _ = app.db.remove_from_sampler_list(id, &members);
        app.mixx.lib.selected.clear();
        app.smplib_reload();
    }
}

/// "Add To Sampler List" in the track menu: the sampler lists, and a new one.
pub fn track_menu(app: &mut App, ui: &mut Ui, sel: &[i64]) {
    if !app.performance() || sel.is_empty() {
        return;
    }
    ui.menu("Add To Sampler List", |ui| {
        app.smplib_ready();
        let lists: Vec<SamplerList> = app.mixx.lib.lists.iter().filter(|l| l.attribute == ATTR_LIST).cloned().collect();
        for l in lists {
            if ui.item(&l.name).clicked() {
                let samples = app.smplib_samples_for_tracks(sel);
                app.smplib_add(l.id, samples, false);
                ui.close_menus();
            }
        }
        ui.line();
        if ui.item("Create New Sampler List").clicked() {
            let id = app.smplib_create(0);
            app.mixx.lib.rename = None;
            let samples = app.smplib_samples_for_tracks(sel);
            app.smplib_add(id, samples, true);
            ui.close_menus();
        }
    });
}

/// The questions of this area.
pub fn windows(app: &mut App, ctx: &crate::context::Context) {
    if let Some(id) = app.mixx.lib.ask_delete {
        let mut answer = None;
        Dialog::new("Delete Sampler List").id(crate::gui::Id::new("smp_delete")).centered(0.0).show(ctx, |ui| {
            kit::apply_style(ui);
            ui.set_width(360.0);
            kit::message(ui, "Are you sure you want to delete this sampler list?");
            kit::message_note(ui, &format!("\"{}\". The samples stay under All Samples.", view_name(app, id)));
            answer = kit::dialog_buttons(ui, &["OK", "Cancel"]);
        });
        if answer == Some(0) {
            app.smplib_delete(id);
        }
        if answer.is_some() {
            app.mixx.lib.ask_delete = None;
        }
    }
    if let Some((list, samples)) = app.mixx.lib.ask_dup.clone() {
        let mut answer = None;
        Dialog::new("Add To Sampler List").id(crate::gui::Id::new("smp_dup")).centered(0.0).show(ctx, |ui| {
            kit::apply_style(ui);
            ui.set_width(400.0);
            kit::message(ui, "There are duplicates being added to the sampler list.");
            answer = kit::dialog_buttons(ui, &["Add", "Skip", "Cancel"]);
        });
        if let Some(a) = answer {
            app.mixx.lib.ask_dup = None;
            match a {
                0 => app.smplib_add(list, samples, true),
                1 => {
                    let dups: Vec<i64> = samples.iter().copied().filter(|s| app.db.is_in_sampler_list(list, *s)).collect();
                    let rest: Vec<i64> = samples.into_iter().filter(|s| !dups.contains(s)).collect();
                    app.smplib_add(list, rest, true);
                }
                _ => {}
            }
        }
    }
}
