//! The menu bar at the top of the window, with the menus rekordbox 7.2.19 has in the current mode
//! (`MainComponent::getMenuBarNames` 0x1009643d8 and `getMenuForIndex` 0x100964638; notes in
//! `checks/re-7.2.19/shell-menus-traffic.md`): File / View / Track / Playlist / Help in EXPORT
//! and PERFORMANCE, File / Edit / View / Help in EDIT. recordbox's own commands, which rekordbox
//! has no item for, come after a separator at the end of the menu they belong to; an Edit menu
//! (Undo, Redo and the clipboard commands) outside EDIT mode is recordbox's too.
//! Items are enabled and ticked from the app's state each time a menu is drawn, and they show
//! the keys of Preferences > Keyboard.

use crate::app::*;
use crate::model::*;
use eframe::egui;
use egui::Ui;

/// Height of the menu bar.
pub const BAR_H: f32 = 22.0;

/// Every menu command: (id, label, ticked item). The order here is not the menu order. Some
/// commands are in no menu (they are reached from Preferences > Keyboard or a context menu).
pub const COMMANDS: [(&str, &str, bool); 103] = [
    ("ed_quit", "Quit recordbox", false),
    // The editor's, in EDIT mode only.
    ("ed_open", "Open project", false),
    ("ed_save", "Save", false),
    ("ed_save_as", "Save as", false),
    ("ed_render", "Render audio files", false),
    ("ed_clone", "Clone", false),
    ("ed_paste", "Paste over", false),
    ("ed_delete", "Delete", false),
    ("ed_clear", "Clear", false),
    ("edit_cut", "Cut", false),
    ("edit_copy", "Copy", false),
    ("edit_paste", "Paste", false),
    ("edit_select_all", "Select All", false),
    ("about", "About recordbox", false),
    ("prefs", "Preferences…", false),
    ("import_track", "Import Track", false),
    ("import_folder", "Import Folder", false),
    ("import_playlist", "Import Playlist", false),
    ("backup", "Backup Library", false),
    ("restore", "Restore Library", false),
    ("missing", "Display All Missing Files", false),
    ("dupes", "Display All Duplicated Files", false),
    ("device_backup_mgmt", "Backed up device library management", false),
    ("import_v5", "Import your library from ver. 5 (or earlier)", false),
    ("pack_sample_dl", "Download", false),
    ("pack_sample_import", "Import", false),
    ("pack_gc_dl", "Download", false),
    ("pack_gc_import", "Import", false),
    ("export_xml", "Export Collection in xml format", false),
    ("export_playlists_info", "Export Playlists Information", false),
    ("sync_rekordbox", "Sync rekordbox Library Now", false),
    ("import_xml", "Import Collection from rekordbox xml…", false),
    ("relocate_missing", "Relocate Missing Files…", false),
    ("library_folder", "Show Library Folder", false),
    ("undo", "Undo", false),
    ("redo", "Redo", false),
    ("fullscreen", "Full screen", true),
    ("appearance_dark", "Dark", true),
    ("appearance_light", "Light", true),
    ("layout_player", "1 Player", true),
    ("layout_2players", "2 Players", true),
    ("layout_dual", "Dual Player", true),
    ("layout_simple", "Simple Player", true),
    ("layout_browser", "Full Browser", true),
    ("perf_2h", "2 Deck Horizontal", true),
    ("perf_2v", "2 Deck Vertical", true),
    ("perf_4h", "4 Deck Horizontal", true),
    ("perf_4v", "4 Deck Vertical", true),
    ("perf_browse", "Browse", true),
    ("pad_platter", "Show / Hide Pad and Platter", false),
    ("split_screen", "Show Split Screen", true),
    ("mytag_window", "My Tag Configuration Window", true),
    ("related_subpanel", "\"Related tracks\" on Subpanel", true),
    ("suggest_subpanel", "\"Track Suggestion\" on Subpanel", true),
    ("info_window", "Information Window", true),
    ("sub_browser", "Vertical sub-browser", true),
    ("sub_browser_h", "Horizontal sub-browser", true),
    ("automix", "Automix", true),
    ("related_window", "Related Track List Window", true),
    ("filter", "Filter", true),
    ("wave_blue", "Waveform: BLUE", true),
    ("wave_rgb", "Waveform: RGB", true),
    ("wave_3band", "Waveform: 3Band", true),
    ("t_import_track", "Import Track", false),
    ("import_to_collection", "Import To Collection", false),
    ("analyze", "Analyze Track", false),
    ("analyze_missing", "Analyze Missing Data", false),
    ("analyze_key", "Analyze Key", false),
    ("analysis_lock", "Analysis Lock", true),
    ("lock_on", "On", false),
    ("lock_off", "Off", false),
    ("auto_on", "Enable", true),
    ("auto_off", "Disable", true),
    ("stop_analysis", "Stop Analyzing", false),
    ("export_tracks", "Export Track", false),
    ("reload_tags", "Reload Tag", false),
    ("relocate", "Relocate", false),
    ("auto_relocate", "Auto Relocate", false),
    ("show_finder", "Show in Folder", false),
    ("remove_collection", "Remove from Collection", false),
    ("property", "Property", false),
    ("load", "Load to Player", false),
    ("trash", "Restore Removed Tracks…", false),
    ("stem_vocals", "Vocals", false),
    ("stem_inst", "Instrumental", false),
    ("stem_stop", "Stop Exporting Stems", false),
    ("p_import_playlist", "Import Playlist", false),
    ("new_playlist", "Create New Playlist", false),
    ("new_smart", "Create New Intelligent Playlist", false),
    ("new_folder", "Create New Folder", false),
    ("delete_playlist", "Delete Playlist", false),
    ("rename_playlist", "Rename Playlist", false),
    ("export_playlist", "Export Playlist", false),
    ("sort_items", "Sort Items", false),
    ("renumber", "Renumber Track Order", false),
    ("save_playlist_info", "Save Playlist Info", false),
    ("save_info_txt", "Export a playlist to a file (*.txt)", false),
    ("save_info_m3u8", "Export a playlist to a file for music apps (*.m3u8)", false),
    ("export_device", "Export to USB Device…", false),
    ("manual", "User's Manual", false),
    ("shortcuts", "Keyboard Shortcuts", false),
    ("h_about", "About recordbox", false),
    ("copy_to_playlists", "Copy to Playlists", false),
];

/// One entry of a menu's layout: a command, a separator or a submenu (by key).
#[derive(Clone, Copy)]
enum It {
    C(&'static str),
    Sep,
    Sub(&'static str),
}
use It::{Sep, Sub, C};

/// Submenus: (key, title). "add_to_playlist", "export_track" and "export_playlist" are filled
/// in from the playlist tree and the connected devices (`fill_playlists`, `fill_devices`).
const SUBMENUS: [(&str, &str); 18] = [
    ("ed_recent", "Open a recently edited project"),
    ("file", "File"),
    ("import", "Import"),
    ("additional", "Additional contents"),
    ("sample_pack", "Sample Pack"),
    ("gc_pack", "GROOVE CIRCUIT FACTORY SAMPLES PACK"),
    ("library", "Library"),
    ("edit", "Edit"),
    ("view", "View"),
    ("appearance", "Appearance"),
    ("track", "Track"),
    ("analysis_lock", "Analysis Lock"),
    ("add_to_playlist", "Add To Playlist"),
    ("export_track", "Export Track"),
    ("export_stems", "Export Stems"),
    ("playlist", "Playlist"),
    ("export_playlist", "Export Playlist"),
    ("save_info", "Save Playlist Info"),
];
const HELP: (&str, &str) = ("help", "Help");

/// The menu-bar mode for an application mode: 0 EXPORT, 1 PERFORMANCE, 2 EDIT.
fn menu_mode(app: &App) -> u8 {
    app.prefs.app_mode.min(2)
}

/// Top-level menus of a mode, in order (rekordbox's `getMenuBarNames`; "edit" outside EDIT
/// mode is recordbox's own).
fn top_level(mode: u8) -> &'static [&'static str] {
    match mode {
        2 => &["file", "edit", "view", "help"],
        _ => &["file", "edit", "view", "track", "playlist", "help"],
    }
}

/// What each menu and submenu holds in a mode, as rekordbox's `getMenuForIndex` builds it.
/// Items that depend on a plan, an account, a streaming service or the cloud are left out
/// (Cloud Library Sync, Mobile Library Sync, Liked Songs, Collaborative playlists, Show in
/// Spotify, the lighting settings in Library).
fn layout(mode: u8) -> Vec<(&'static str, Vec<It>)> {
    let perf = mode == 1;
    let mut file = vec![Sub("import")];
    if perf {
        file.extend([Sep, Sub("additional")]);
    }
    file.extend([Sep, C("missing"), C("dupes"), Sep, Sub("library"), Sep, C("export_xml")]);
    // recordbox's own.
    file.extend([Sep, C("sync_rekordbox"), C("import_xml"), C("relocate_missing"), C("library_folder"), Sep, C("prefs"), C("ed_quit")]);
    let mut edit = vec![C("undo"), C("redo"), Sep, C("edit_cut"), C("edit_copy"), C("edit_paste"), C("edit_select_all")];
    // rekordbox's File menu in EDIT starts with the project commands; its Edit menu has Clone,
    // Paste (over), Delete and Clear beside the clipboard commands.
    if mode == 2 {
        file.splice(0..0, [Sub("ed_recent"), C("ed_open"), C("ed_save"), C("ed_save_as"), C("ed_render"), Sep]);
        edit.extend([Sep, C("ed_clone"), C("ed_paste"), C("ed_delete"), C("ed_clear")]);
    }

    let mut view = vec![C("fullscreen"), Sep, Sub("appearance"), Sep];
    match mode {
        0 => view.extend([C("layout_player"), C("layout_2players"), C("layout_dual"), C("layout_simple"), C("layout_browser"), Sep]),
        1 => view.extend([C("perf_2h"), C("perf_2v"), C("perf_4h"), C("perf_4v"), C("perf_browse"), Sep, C("pad_platter"), Sep, C("split_screen"), Sep]),
        _ => {}
    }
    view.extend([C("mytag_window"), C("related_subpanel"), C("suggest_subpanel"), C("info_window"), C("sub_browser"), C("sub_browser_h")]);
    if perf {
        view.push(C("automix"));
    }

    let track = vec![
        C("import_to_collection"),
        C("analyze"),
        Sub("analysis_lock"),
        Sep,
        Sub("add_to_playlist"),
        C("reload_tags"),
        Sub("export_track"),
        Sep,
        C("remove_collection"),
        Sep,
        C("show_finder"),
        C("auto_relocate"),
        C("relocate"),
        // recordbox's own.
        Sep,
        C("trash"),
        Sub("export_stems"),
    ];
    let playlist = vec![
        Sub("export_playlist"),
        C("p_import_playlist"),
        C("copy_to_playlists"),
        Sep,
        C("new_playlist"),
        C("new_smart"),
        C("new_folder"),
        Sep,
        C("delete_playlist"),
        Sep,
        C("sort_items"),
        C("renumber"),
        Sub("save_info"),
        // recordbox's own.
        Sep,
        C("export_device"),
    ];
    vec![
        ("file", file),
        ("import", vec![C("import_track"), C("import_folder"), C("import_playlist")]),
        ("additional", vec![Sub("sample_pack"), Sub("gc_pack")]),
        ("sample_pack", vec![C("pack_sample_dl"), C("pack_sample_import")]),
        ("gc_pack", vec![C("pack_gc_dl"), C("pack_gc_import")]),
        ("library", vec![C("backup"), C("restore"), C("device_backup_mgmt"), C("import_v5")]),
        ("edit", edit),
        ("view", view),
        ("appearance", vec![C("appearance_dark"), C("appearance_light")]),
        ("track", track),
        ("analysis_lock", vec![C("lock_on"), C("lock_off")]),
        ("export_stems", vec![C("stem_vocals"), C("stem_inst"), Sep, C("stem_stop")]),
        ("playlist", playlist),
        ("save_info", vec![C("save_info_txt"), C("save_info_m3u8")]),
        ("help", vec![C("manual"), C("shortcuts"), Sep, C("h_about")]),
    ]
}

/// Keys of menu items that are not part of Preferences > Keyboard. (Copy, Cut, Paste, Select
/// All, Undo and Redo are only named here: text fields, the track list and the editor take
/// those keys themselves.)
fn fixed_key(id: &str) -> Option<&'static str> {
    Some(match id {
        "new_playlist" => "Ctrl+N",
        "export_device" => "Ctrl+E",
        "info_window" => "Ctrl+I",
        "show_finder" => "Ctrl+R",
        "undo" => "Ctrl+Z",
        "redo" => "Ctrl+Shift+Z",
        "edit_cut" => "Ctrl+X",
        "edit_copy" => "Ctrl+C",
        "edit_paste" => "Ctrl+V",
        "edit_select_all" => "Ctrl+A",
        "ed_save" => "Ctrl+S",
        "ed_render" => "Ctrl+R",
        "ed_clone" => "Ctrl+D",
        "ed_paste" => "Ctrl+P",
        "ed_clear" => "Ctrl+Backspace",
        "ed_quit" => "Ctrl+Q",
        _ => return None,
    })
}

/// The fixed keys the menu bar answers to itself.
const OWN_KEYS: [&str; 5] = ["new_playlist", "export_device", "info_window", "show_finder", "ed_quit"];

/// The key shown beside an item.
fn key_label(app: &App, id: &str) -> Option<String> {
    let action = crate::prefs_ext::MENU_ACTIONS.iter().find(|(_, item)| *item == id).map(|(a, _)| *a);
    match action {
        Some(a) => app.prefs.shortcut_for(a).map(|s| s.label()),
        None => fixed_key(id).map(str::to_string),
    }
}

/// The menu bar's own keys: a press runs the item when the menus of this mode have it and it
/// is enabled. Called after the mapping's keys, which take the presses they answer to.
pub fn keys(app: &mut App, ctx: &egui::Context) {
    let presses: Vec<(egui::Key, egui::Modifiers)> = ctx.input(|i| i.events.iter().filter_map(|e| if let egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. } = e { Some((*key, *modifiers)) } else { None }).collect());
    if presses.is_empty() || crate::keycmd::prefs_waits_for_key(ctx) {
        return;
    }
    let lay = layout(menu_mode(app));
    for id in OWN_KEYS {
        let Some(sc) = fixed_key(id).and_then(Shortcut::parse) else { continue };
        if presses.iter().any(|(k, m)| *k == sc.key && sc.mods_match(m, false)) && lay.iter().any(|(_, items)| items.iter().any(|i| matches!(i, C(x) if *x == id))) && state(app).get(id).is_some_and(|s| s.0) {
            handle(app, id);
        }
    }
}

/// Draw the menu bar and run what is chosen from it.
pub fn bar(app: &mut App, ui: &mut Ui) {
    let mode = menu_mode(app);
    let lay = layout(mode);
    let mut chosen: Option<String> = None;
    // The height is the bar's; the first title starts where the header's text does.
    egui::menu::bar(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        ui.spacing_mut().button_padding.x = 7.0;
        ui.add_space(9.0);
        for key in top_level(mode) {
            ui.menu_button(title(key), |ui| {
                let st = state(app);
                menu(app, ui, key, &lay, &st, &mut chosen);
            });
        }
    });
    if let Some(id) = chosen {
        handle(app, &id);
        app.ctx.request_repaint();
    }
}

fn title(key: &str) -> &'static str {
    SUBMENUS.iter().chain(std::iter::once(&HELP)).find(|s| s.0 == key).map(|s| s.1).unwrap_or("")
}

type States = std::collections::HashMap<&'static str, (bool, bool)>;

/// The items of one menu or submenu.
fn menu(app: &App, ui: &mut Ui, key: &str, lay: &[(&'static str, Vec<It>)], st: &States, chosen: &mut Option<String>) {
    let mut pick = |ui: &mut Ui, id: String| {
        *chosen = Some(id);
        ui.close_menu();
    };
    // The menus filled in from the library, the devices and the editor's recent projects.
    match key {
        "add_to_playlist" => return playlists(app, ui, 0, 0, &mut pick),
        "export_track" | "export_playlist" => {
            let prefix = if key == "export_track" { "exptrk" } else { "exppl" };
            for (i, d) in app.devices.iter().enumerate() {
                if ui.button(d.name.as_str()).clicked() {
                    pick(ui, format!("{prefix}:{i}"));
                }
            }
            return;
        }
        "ed_recent" => {
            for (i, f) in app.prefs.edit.recent.iter().enumerate() {
                let name = std::path::Path::new(f).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                if ui.button(name).clicked() {
                    pick(ui, format!("ed_recent_{i}"));
                }
            }
            return;
        }
        _ => {}
    }
    ui.set_min_width(200.0);
    let subs = sub_state(app);
    let Some((_, items)) = lay.iter().find(|l| l.0 == key) else { return };
    for i in items {
        match *i {
            Sep => {
                ui.separator();
            }
            Sub(k) => {
                let on = subs.iter().find(|s| s.0 == k).is_none_or(|s| s.1);
                ui.add_enabled_ui(on, |ui| ui.menu_button(title(k), |ui| menu(app, ui, k, lay, st, chosen)));
            }
            C(id) => {
                let (enabled, ticked) = st.get(id).copied().unwrap_or((true, false));
                let mut label = COMMANDS.iter().find(|c| c.0 == id).map(|c| c.1).unwrap_or(id);
                // "Remove from Collection" in the collection, "Remove from Playlist" in a playlist.
                if id == "remove_collection" && app.is_manual_playlist().is_some() {
                    label = "Remove from Playlist";
                }
                let text = if ticked { format!("✔ {label}") } else { label.to_string() };
                let mut b = egui::Button::new(text).wrap_mode(egui::TextWrapMode::Extend);
                if let Some(k) = key_label(app, id) {
                    b = b.shortcut_text(k);
                }
                if ui.add_enabled(enabled, b).clicked() {
                    *chosen = Some(id.to_string());
                    ui.close_menu();
                }
            }
        }
    }
}

/// "Add To Playlist": the playlist tree with its folders (intelligent playlists left out).
fn playlists(app: &App, ui: &mut Ui, parent: i64, depth: usize, pick: &mut dyn FnMut(&mut Ui, String)) {
    if depth > 32 {
        return;
    }
    for n in app.nodes.iter().filter(|n| n.parent == parent && n.kind != NodeKind::Smart) {
        if n.kind == NodeKind::Folder {
            ui.menu_button(n.name.as_str(), |ui| playlists(app, ui, n.id, depth + 1, pick));
        } else if ui.button(n.name.as_str()).clicked() {
            pick(ui, format!("addpl:{}", n.id));
        }
    }
}

fn selected(app: &App) -> Vec<i64> {
    app.list.iter().copied().filter(|t| app.selected.contains(t)).collect()
}

/// The playlist, intelligent playlist or folder the tree has selected.
fn current_node(app: &App) -> Option<&PlaylistNode> {
    match &app.view {
        View::Playlist(id) => app.node(*id),
        _ => None,
    }
}

/// The list shows collection tracks gathered by something other than a playlist (a history,
/// the Tag List, related tracks ...), which "Copy to Playlists category" can turn into one.
fn copyable_list(app: &App) -> bool {
    matches!(app.view, View::History(_) | View::TagList | View::Related | View::Matching | View::Suggest(_) | View::Category { .. }) && !app.list.is_empty()
}

/// (enabled, ticked) of every command for the app's present state.
pub fn state(app: &App) -> States {
    let sel = selected(app);
    let has_sel = !sel.is_empty();
    let one = sel.len() == 1;
    let node = current_node(app);
    let manual = app.is_manual_playlist().is_some();
    let busy = app.dialogs.ext.backup_job.is_some();
    let layout = app.player_layout();
    let locked = has_sel && sel.iter().all(|id| app.track(*id).map(|t| t.grid_locked).unwrap_or(false));
    let unlocked = has_sel && sel.iter().all(|id| app.track(*id).map(|t| !t.grid_locked).unwrap_or(false));
    let any_missing = app.tracks.iter().any(|t| t.missing);
    let panel = crate::ui_browser_ext::right_panel(app);
    let perf = app.performance();
    let device_sel = matches!(app.view, View::Device { .. }) && !app.device_ui.sel.is_empty();
    let mut m = States::new();
    for (id, _, _) in COMMANDS {
        let v = match id {
            "ed_quit" => (true, false),
            _ if id.starts_with("ed_") => (crate::ui_edit::menu_enabled(app, id), false),
            "backup" | "restore" => (!busy, false),
            "relocate_missing" | "auto_relocate" => (any_missing, false),
            "dupes" => (app.tracks.len() > 1 && !app.dupes.open && app.dupes.prompt == 0, false),
            // Not in recordbox: backups of device libraries made by rekordbox, a rekordbox 5
            // library to bring over, and AlphaTheta's download servers.
            "device_backup_mgmt" | "import_v5" | "pack_sample_dl" | "pack_gc_dl" => (false, false),
            "pack_sample_import" | "pack_gc_import" => (perf && crate::app_hooks::pack_import_available(id), false),
            "export_xml" => (!app.tracks.is_empty(), false),
            "export_playlists_info" => (app.nodes.iter().any(|n| n.kind != NodeKind::Folder), false),
            "sync_rekordbox" => (app.rb_job.is_none(), false),
            "undo" => (!app.undo.is_empty(), false),
            "redo" => (!app.redo.is_empty(), false),
            "fullscreen" => (true, app.dialogs.ext.fullscreen),
            // View > Appearance (commands 0xb053 / 0xb054), ticked by `ColorThemeMode`; EDIT
            // mode is always drawn Dark.
            "appearance_dark" => (!crate::ui_edit::is_edit(app), app.prefs.rb.color_theme != 2),
            "appearance_light" => (!crate::ui_edit::is_edit(app), app.prefs.rb.color_theme == 2),
            "layout_player" => (true, layout == 0),
            "layout_2players" => (true, layout == 1),
            "layout_dual" => (true, layout == 2),
            "layout_simple" => (true, layout == 3),
            "layout_browser" => (true, layout == 4),
            "perf_2h" | "perf_2v" | "perf_4h" | "perf_4v" | "perf_browse" => {
                let k = ["perf_2h", "perf_2v", "perf_4h", "perf_4v", "perf_browse"].iter().position(|x| *x == id).unwrap_or(0) as u8;
                (perf && crate::app_hooks::perf_layout_available(k), perf && crate::app_hooks::perf_layout(app) == k)
            }
            "pad_platter" => (perf && crate::app_hooks::pad_platter_available(app), false),
            "split_screen" => (true, app.split.open),
            "mytag_window" => (true, panel == 1),
            "related_subpanel" => (true, panel == 2),
            "suggest_subpanel" => (true, panel == 3),
            "info_window" => (true, panel == 4),
            "sub_browser" => (true, panel == 5),
            "sub_browser_h" => (true, app.prefs.bx.sub_horizontal),
            "automix" => (perf && crate::app_hooks::automix_available(), perf && crate::app_hooks::automix_shown(app)),
            "related_window" => (true, app.view == View::Related),
            "filter" => (true, app.filter_open),
            "wave_blue" => (true, app.prefs.wave_color == 0),
            "wave_rgb" => (true, app.prefs.wave_color == 1),
            "wave_3band" => (true, app.prefs.wave_color == 2),
            "import_to_collection" => (device_sel, false),
            "analyze" | "analyze_missing" | "analyze_key" | "export_tracks" | "reload_tags" | "remove_collection" => (has_sel, false),
            "analysis_lock" => (has_sel, locked),
            "lock_on" => (has_sel && !locked, false),
            "lock_off" => (has_sel && !unlocked, false),
            "auto_on" => (true, app.prefs.auto_analysis),
            "auto_off" => (true, !app.prefs.auto_analysis),
            "stop_analysis" => (app.analysis_total > app.analysis_done, false),
            "relocate" | "show_finder" | "property" | "load" => (one, false),
            "delete_playlist" | "rename_playlist" => (node.is_some(), false),
            "export_playlist" | "save_playlist_info" | "save_info_txt" | "save_info_m3u8" => (node.map(|n| n.kind != NodeKind::Folder).unwrap_or(false), false),
            "copy_to_playlists" => (copyable_list(app), false),
            "sort_items" => (!app.nodes.is_empty(), false),
            "renumber" => (manual, false),
            "stem_vocals" | "stem_inst" => (has_sel && app.prefs.show_stems, false),
            "stem_stop" => (crate::stem_export::busy(app), false),
            _ => (true, false),
        };
        m.insert(id, v);
    }
    m
}

/// Whether a submenu can be opened in the app's present state.
fn sub_state(app: &App) -> [(&'static str, bool); 5] {
    let has_sel = app.list.iter().any(|t| app.selected.contains(t));
    let node = current_node(app).map(|n| n.kind != NodeKind::Folder).unwrap_or(false);
    let playlists = app.nodes.iter().any(|n| n.kind == NodeKind::Playlist);
    [("analysis_lock", has_sel), ("add_to_playlist", has_sel && playlists), ("export_track", has_sel && !app.devices.is_empty()), ("export_playlist", node && !app.devices.is_empty()), ("ed_recent", !app.prefs.edit.recent.is_empty())]
}

const AUDIO_EXT: [&str; 9] = ["mp3", "m4a", "aac", "wav", "aif", "aiff", "flac", "alac", "mp4"];

pub fn handle(app: &mut App, id: &str) {
    if crate::ui_edit::menu_command(app, id) { return; }
    let sel = selected(app);
    // Items of the filled-in submenus: "addpl:<playlist>", "exptrk:<device>", "exppl:<device>".
    if let Some((kind, n)) = id.split_once(':') {
        let Ok(n) = n.parse::<i64>() else { return };
        match kind {
            "addpl" => {
                if !sel.is_empty() {
                    app.add_to_playlist(n, &sel);
                }
            }
            "exptrk" | "exppl" => {
                let Some(root) = app.devices.get(n as usize).map(|d| d.root.clone()) else { return };
                if kind == "exptrk" {
                    crate::ui_browser::open_export(app, vec![], sel);
                } else if let Some(node) = current_node(app).cloned() {
                    crate::ui_browser::open_export(app, vec![node.id], vec![]);
                } else {
                    return;
                }
                app.dialogs.export_root = Some(root);
            }
            _ => {}
        }
        return;
    }
    match id {
        "dupes" => app.dupes_search(),
        "pack_sample_import" | "pack_gc_import" => crate::app_hooks::pack_import(app, id),
        "perf_2h" | "perf_2v" | "perf_4h" | "perf_4v" | "perf_browse" => {
            let k = ["perf_2h", "perf_2v", "perf_4h", "perf_4v", "perf_browse"].iter().position(|x| *x == id).unwrap_or(0) as u8;
            crate::app_hooks::set_perf_layout(app, k);
        }
        "pad_platter" => crate::app_hooks::toggle_pad_platter(app),
        "split_screen" => app.split_toggle(),
        "automix" => crate::app_hooks::toggle_automix(app),
        "related_subpanel" | "suggest_subpanel" => {
            let k = if id == "related_subpanel" { 2 } else { 3 };
            let now = crate::ui_browser_ext::right_panel(app);
            crate::ui_browser_ext::set_right_panel(app, if now == k { 0 } else { k });
        }
        "sub_browser_h" => {
            let on = !app.prefs.bx.sub_horizontal;
            if on {
                crate::ui_browser_ext::set_right_panel(app, 0);
            }
            app.prefs.bx.sub_horizontal = on;
            app.save_prefs();
        }
        "import_to_collection" => {
            if let View::Device { root, .. } = app.view.clone() {
                let ids: Vec<u32> = app.device_ui.sel.iter().copied().collect();
                if !ids.is_empty() {
                    app.import_from_device(&root, &ids, vec![]);
                }
            }
        }
        "lock_on" | "lock_off" => {
            for t in &sel {
                if let Some(tr) = app.track_mut(*t) {
                    tr.grid_locked = id == "lock_on";
                }
                app.save_track(*t);
            }
        }
        "save_info_txt" | "save_info_m3u8" => {
            if let Some(n) = current_node(app).cloned() {
                let (ext, kind) = if id == "save_info_txt" { ("txt", "Text") } else { ("m3u8", "M3U8 playlist") };
                if let Some(f) = rfd::FileDialog::new().set_title("Save Playlist Info").set_file_name(format!("{}.{ext}", n.name)).add_filter(kind, &[ext]).save_file() {
                    app.export_playlist_file(n.id, &f);
                }
            }
        }
        "copy_to_playlists" => {
            if copyable_list(app) {
                if app.list_dirty {
                    app.rebuild_list();
                }
                let ids = app.list.clone();
                let name = crate::ui_browser::view_title(app);
                let name = name.split(" (").next().unwrap_or("Playlist").trim().to_string();
                match app.db.create_node(0, if name.is_empty() { "Playlist" } else { &name }, NodeKind::Playlist, None) {
                    Ok(pl) => {
                        let _ = app.db.set_playlist_tracks(pl, &ids);
                        app.reload_playlists();
                        app.side = SideMode::Playlists;
                        app.set_view(View::Playlist(pl));
                    }
                    Err(e) => app.toast_err(format!("The playlist could not be created: {e}")),
                }
            }
        }
        "about" | "h_about" => app.dialogs.about = true,
        "edit_cut" | "edit_copy" | "edit_paste" | "edit_select_all" => {
            app.edit_cmds.push(match id {
                "edit_cut" => 0,
                "edit_copy" => 1,
                "edit_paste" => 2,
                _ => 3,
            });
            app.ctx.request_repaint();
        }
        "undo" => app.undo_edit(),
        "redo" => app.redo_edit(),
        "trash" => app.dialogs.trash = Some(Default::default()),
        "prefs" => app.dialogs.prefs_open = true,
        "manual" => match crate::manual::open(&app.prefs) {
            Ok(_) => {}
            Err(e) => app.toast_err(format!("The manual could not be opened: {e}")),
        },
        "shortcuts" => app.dialogs.ext.shortcuts_open = true,
        "import_track" | "t_import_track" => {
            if let Some(files) = rfd::FileDialog::new().set_title("Import Track").add_filter("Audio", &AUDIO_EXT).pick_files() {
                let pl = app.is_manual_playlist();
                app.import_paths(files, pl);
            }
        }
        "import_folder" => {
            if let Some(d) = rfd::FileDialog::new().set_title("Import Folder").pick_folder() {
                let pl = app.is_manual_playlist();
                app.import_paths(vec![d], pl);
            }
        }
        "import_playlist" | "p_import_playlist" => {
            if let Some(f) = rfd::FileDialog::new().set_title("Import Playlist").add_filter("Playlist", &["m3u", "m3u8", "pls", "txt"]).pick_file() {
                let parent = crate::prefs_ext::current_parent(app);
                if let Some(id) = app.import_playlist_file(&f, parent) {
                    app.side = SideMode::Playlists;
                    app.set_view(View::Playlist(id));
                }
            }
        }
        "backup" => {
            if app.dialogs.ext.backup_job.is_none() {
                app.dialogs.ext.backup_ask = true;
            }
        }
        "restore" => {
            if app.dialogs.ext.backup_job.is_none() {
                if let Some(f) = rfd::FileDialog::new().set_title("Open backup file").add_filter("recordbox library backup", &["zip"]).pick_file() {
                    match crate::backup::read_manifest(&f) {
                        Ok(_) => app.dialogs.ext.restore_ask = Some(f),
                        Err(e) => app.dialogs.ext.backup_done = Some(("Library Restoration".into(), format!("Unable to restore the collection.\n{e}"))),
                    }
                }
            }
        }
        "missing" => app.open_missing_file_manager(),
        "relocate_missing" => {
            if let Some(d) = rfd::FileDialog::new().set_title("Folder to search for the missing files").pick_folder() {
                app.relocate_missing(&d);
            }
        }
        "auto_relocate" => {
            // The selected missing tracks, or every missing track when none is selected.
            let picked: Vec<i64> = sel.iter().copied().filter(|id| app.track(*id).map(|t| t.missing).unwrap_or(false)).collect();
            app.auto_relocate(if picked.is_empty() { None } else { Some(picked) });
        }
        "relocate" => {
            if let Some(t) = sel.first().and_then(|t| app.track(*t)).cloned() {
                let mut d = rfd::FileDialog::new().set_title(format!("Relocate {}", t.display_title())).add_filter("Audio", &AUDIO_EXT);
                if let Some(p) = std::path::Path::new(&t.path).parent().filter(|p| p.is_dir()) {
                    d = d.set_directory(p);
                }
                if let Some(f) = d.pick_file() {
                    if app.relocate_track(t.id, &f.to_string_lossy()) {
                        app.toast("Track relocated.");
                    } else {
                        app.toast_err("That file could not be used for this track.");
                    }
                }
            }
        }
        "sync_rekordbox" => {
            if crate::rbimport::library_dir().is_some() {
                app.start_rekordbox_sync();
            } else {
                app.toast_err("No rekordbox library was found on this computer.");
            }
        }
        "import_xml" => {
            let mut d = rfd::FileDialog::new().add_filter("XML", &["xml"]);
            if let Some(p) = app.prefs.rekordbox_xml_path.as_deref().and_then(|p| std::path::Path::new(p).parent()).filter(|p| p.is_dir()) {
                d = d.set_directory(p);
            }
            if let Some(f) = d.pick_file() {
                app.import_xml(&f);
            }
        }
        "export_xml" => {
            if let Some(f) = rfd::FileDialog::new().set_file_name("collection.xml").save_file() {
                app.export_collection_xml(&f);
            }
        }
        "export_playlists_info" => {
            if let Some(d) = rfd::FileDialog::new().set_title("Export Playlists Information").pick_folder() {
                app.export_all_playlists_info(&d);
            }
        }
        "library_folder" => {
            crate::desktop::open(crate::db::data_dir());
        }
        "fullscreen" => app.dialogs.ext.toggle_fullscreen = true,
        "appearance_dark" => app.prefs.rb.color_theme = 1,
        "appearance_light" => app.prefs.rb.color_theme = 2,
        "layout_player" => app.set_player_layout(0),
        "layout_2players" => app.set_player_layout(1),
        "layout_dual" => app.set_player_layout(2),
        "layout_simple" => app.set_player_layout(3),
        "layout_browser" => app.set_player_layout(4),
        "mytag_window" | "info_window" | "sub_browser" => {
            let k = match id {
                "mytag_window" => 1,
                "info_window" => 4,
                _ => 5,
            };
            let now = crate::ui_browser_ext::right_panel(app);
            crate::ui_browser_ext::set_right_panel(app, if now == k { 0 } else { k });
        }
        "related_window" => {
            if app.view == View::Related {
                app.side = SideMode::Collection;
                app.set_view(View::Collection);
            } else {
                app.side = SideMode::Related;
                app.set_view(View::Related);
            }
        }
        "filter" => {
            app.filter_open = !app.filter_open;
            app.list_dirty = true;
        }
        "wave_blue" | "wave_rgb" | "wave_3band" => {
            app.prefs.wave_color = match id {
                "wave_blue" => 0,
                "wave_rgb" => 1,
                _ => 2,
            };
            app.save_prefs();
        }
        "load" => {
            // rekordbox (`ListViewer::returnKeyPressed`): player A, or player B with Shift held
            // in the layouts that have two players.
            if let Some(t) = sel.first() {
                let shift = app.ctx.input(|i| i.modifiers.shift);
                if !app.performance() && app.two_players() && shift {
                    app.load_track_to(1, *t);
                } else {
                    app.load_track(*t);
                }
            }
        }
        "analyze" => app.reanalyze(&sel),
        "analyze_missing" => {
            app.analyze_missing(&sel);
        }
        "analyze_key" => app.analyze_key_tracks(&sel),
        "analysis_lock" => {
            let locked = sel.iter().all(|id| app.track(*id).map(|t| t.grid_locked).unwrap_or(false));
            for id in &sel {
                if let Some(t) = app.track_mut(*id) {
                    t.grid_locked = !locked;
                }
                app.save_track(*id);
            }
        }
        "auto_on" | "auto_off" => {
            app.prefs.auto_analysis = id == "auto_on";
            app.save_prefs();
        }
        "stop_analysis" => app.pool.stop(),
        "export_tracks" => crate::ui_browser::open_export(app, vec![], sel),
        "property" => {
            if let Some(t) = sel.first() {
                app.dialogs.info_track = app.track(*t).cloned();
            }
        }
        "reload_tags" => app.reload_tags_from_files(&sel),
        "show_finder" => {
            if let Some(t) = sel.first().and_then(|t| app.track(*t)) {
                crate::desktop::show_in_folder(&t.path);
            }
        }
        "remove_collection" => {
            if let Some(pl) = app.is_manual_playlist().filter(|_| !sel.is_empty()) {
                let s: std::collections::HashSet<i64> = sel.iter().copied().collect();
                app.remove_from_playlist(pl, &s);
            } else if !sel.is_empty() {
                app.dialogs.confirm_remove = Some(sel);
            }
        }
        "new_playlist" | "new_smart" | "new_folder" => {
            let parent = match current_node(app) {
                Some(n) if n.kind == NodeKind::Folder => n.id,
                _ => 0,
            };
            app.side = SideMode::Playlists;
            if parent != 0 {
                app.expanded.insert(parent);
            }
            app.create_node(parent, match id {
                "new_playlist" => NodeKind::Playlist,
                "new_smart" => NodeKind::Smart,
                _ => NodeKind::Folder,
            });
        }
        "delete_playlist" => {
            if crate::prefs_bridge::library_protected(app) {
                return;
            }
            if let Some(n) = current_node(app).cloned() {
                app.dialogs.confirm_delete_node = Some((n.id, n.name.clone(), n.kind == NodeKind::Folder));
            }
        }
        "rename_playlist" => {
            if crate::prefs_bridge::library_protected(app) {
                return;
            }
            if let Some(n) = current_node(app).cloned() {
                app.side = SideMode::Playlists;
                app.dialogs.rename = Some((n.id, n.name));
            }
        }
        "export_playlist" => {
            if let Some(n) = current_node(app).cloned() {
                crate::ui_browser::open_export(app, vec![n.id], vec![]);
            }
        }
        "sort_items" => {
            let parent = match current_node(app) {
                Some(n) if n.kind == NodeKind::Folder => n.id,
                Some(n) => n.parent,
                None => 0,
            };
            crate::prefs_ext::sort_items(app, parent);
        }
        "renumber" => {
            // The order shown (after sorting by a column) becomes the playlist's own order.
            if let Some(pl) = app.is_manual_playlist() {
                if app.list_dirty {
                    app.rebuild_list();
                }
                let order = app.list.clone();
                let all = app.db.playlist_tracks(pl).unwrap_or_default();
                if order.len() == all.len() {
                    let _ = app.db.set_playlist_tracks(pl, &order);
                    app.prefs.sort_col = Col::Num;
                    app.prefs.sort_asc = true;
                    app.save_prefs();
                    app.list_dirty = true;
                    app.toast("Track order renumbered.");
                } else {
                    app.toast_err("Clear the search and filter first: Renumber Track Order needs the whole playlist.");
                }
            }
        }
        "save_playlist_info" => {
            if let Some(n) = current_node(app).cloned() {
                if let Some(f) = rfd::FileDialog::new().set_title("Save Playlist Info").set_file_name(format!("{}.txt", n.name)).add_filter("Text (rekordbox)", &["txt"]).add_filter("M3U8 playlist", &["m3u8"]).add_filter("PLS playlist", &["pls"]).save_file() {
                    app.export_playlist_file(n.id, &f);
                }
            }
        }
        "export_device" => crate::ui_browser::open_export(app, vec![], vec![]),
        "stem_vocals" => crate::stem_export::request(app, &sel, crate::stem_export::Part::Vocals, false),
        "stem_inst" => crate::stem_export::request(app, &sel, crate::stem_export::Part::Instrumental, false),
        "stem_stop" => crate::stem_export::stop(app),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mode_lays_out_known_commands_and_submenus() {
        let cmds: std::collections::HashSet<&str> = COMMANDS.iter().map(|c| c.0).collect();
        let subs: std::collections::HashSet<&str> = SUBMENUS.iter().map(|s| s.0).chain(["help"]).collect();
        for mode in 0..3u8 {
            let lay = layout(mode);
            let filled: std::collections::HashSet<&str> = lay.iter().map(|l| l.0).collect();
            for (key, items) in &lay {
                assert!(subs.contains(key), "{key}");
                let mut seen = std::collections::HashSet::new();
                for i in items {
                    match i {
                        C(id) => {
                            assert!(cmds.contains(id), "{key}: {id}");
                            assert!(seen.insert(*id), "{key}: {id} twice");
                        }
                        Sub(k) => assert!(subs.contains(k), "{key}: submenu {k}"),
                        Sep => {}
                    }
                }
                assert!(!matches!(items.first(), Some(Sep)) && !matches!(items.last(), Some(Sep)), "{key} starts or ends with a separator");
            }
            for top in top_level(mode) {
                assert!(filled.contains(top), "{top} has no layout");
            }
        }
        // rekordbox's menu bar: Track and Playlist are not in EDIT mode; Performance adds its
        // layouts, Split Screen, Automix and the sample packs.
        assert_eq!(top_level(2), ["file", "edit", "view", "help"]);
        let has = |mode: u8, menu: &str, id: &str| layout(mode).iter().any(|(k, items)| *k == menu && items.iter().any(|i| matches!(i, C(x) if *x == id)));
        assert!(has(0, "view", "layout_dual") && !has(1, "view", "layout_dual"));
        assert!(has(1, "view", "perf_4v") && has(1, "view", "split_screen") && has(1, "view", "automix") && !has(0, "view", "automix"));
        assert!(has(0, "file", "dupes") && has(1, "file", "dupes"));
    }

    #[test]
    fn commands_are_unique_and_keyboard_actions_reach_them() {
        let mut ids = std::collections::HashSet::new();
        for (id, label, _) in COMMANDS {
            assert!(ids.insert(id), "duplicate menu command {id}");
            assert!(!label.is_empty());
        }
        for (_, item) in crate::prefs_ext::MENU_ACTIONS {
            assert!(ids.contains(item), "{item} is not a menu command");
        }
        // Keyboard actions that go through the menu handler name real commands.
        for (id, _, _, _) in crate::prefs_ext::ACTIONS {
            if let Some(crate::prefs_ext::Act::Menu(m)) = crate::prefs_ext::Act::parse(id) {
                assert!(ids.contains(m), "{id} -> {m}");
            }
        }
        // The menu's own fixed accelerators do not collide with default keyboard shortcuts.
        for fixed in ["Ctrl+N", "Ctrl+E", "Ctrl+I", "Ctrl+R"] {
            assert!(!crate::prefs_ext::ACTIONS.iter().any(|a| a.2 == fixed), "{fixed}");
        }
    }
}
