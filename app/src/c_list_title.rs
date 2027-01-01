//! The row above the list of tracks, from the C library (c/ui/list_title.h): its title, Traffic Light, the ways to show the
//! list, and the place of the search. Here is what its controls do, and the field to type in.

use crate::input::Seen as _;
use crate::focus::Keys as _;
use crate::keep::Keep as _;
use crate::app::{App, Col, View, SEARCH_SCOPES};
use crate::c_controls::Area;
use crate::c_field::TextField;
use crate::c_menu::Items;
use crate::c_panel::{show_in, Controls, Pictures, RawPanel};
use crate::theme::{rb, OFF};
use crate::traffic::target_label;
use crate::ui_browser::{dropdown, view_title};
use crate::ui_browser_ext::{path_menu, set_right_panel};
use crate::gui::{pos2, Rect};
use crate::ui::Ui;

#[cfg(test)]
mod old;

// The controls.
const FOLDERS: u32 = 1;
const TRAFFIC: u32 = 2;
const TARGET: u32 = 3;
const SCOPE: u32 = 4;
const ART_PART: u32 = 5;
const ART_ALL: u32 = 6;
const COLUMNS: u32 = 7;
const SUB: u32 = 8;
const PALETTE: u32 = 9;

#[repr(C)]
#[derive(Clone, Copy)]
struct RawText {
    text: *const u8,
    length: usize,
}

impl From<&String> for RawText {
    fn from(s: &String) -> Self {
        RawText { text: s.as_ptr(), length: s.len() }
    }
}

#[repr(C)]
struct RawTitle {
    title: RawText,
    sub: bool,
    idle: bool,
    folders: bool,
    tips: bool,
    traffic: bool,
    target: RawText,
    target_tip: RawText,
    lit: [bool; 4],
}

extern "C" {
    fn list_title_height() -> f32;
    fn list_title_field(r: Area, sub: bool) -> Area;
    fn list_title_show(p: *mut RawPanel, r: Area, t: *const RawTitle) -> u32;
    fn list_title_palette_show(p: *mut RawPanel, r: Area, open: bool, tips: bool) -> u32;
}

#[derive(Clone, Debug, Default)]
struct ListTitle {
    title: String,
    /// Of the sub-browser.
    sub: bool,
    /// There is no list: only the title, and nothing can be used.
    idle: bool,
    /// It is a playlist, whose folders can be shown.
    folders: bool,
    tips: bool,
    /// Traffic Light is on.
    traffic: bool,
    /// Its deck.
    target: String,
    target_tip: String,
    /// Artwork: the upper part, all of it; column browser, sub-browser.
    lit: [bool; 4],
}

fn area(r: Rect) -> Area {
    Area { x0: r.min.x, y0: r.min.y, x1: r.max.x, y1: r.max.y }
}

impl ListTitle {
    /// Returns the control that was clicked, or 0.
    fn show(&self, ui: &Ui, r: Rect) -> (u32, Controls) {
        let raw = RawTitle {
            title: (&self.title).into(),
            sub: self.sub,
            idle: self.idle,
            folders: self.folders,
            tips: self.tips,
            traffic: self.traffic,
            target: (&self.target).into(),
            target_tip: (&self.target_tip).into(),
            lit: self.lit,
        };
        show_in(ui, ui.id().with("list_title"), r, &Pictures::default(), |p, r| unsafe { list_title_show(p, r, &raw) })
    }

    fn field(&self, r: Rect) -> Rect {
        let a = unsafe { list_title_field(area(r), self.sub) };
        Rect { min: (a.x0, a.y0).into(), max: (a.x1, a.y1).into() }
    }
}

fn lit(app: &App) -> [bool; 4] {
    let art = app.prefs.columns.contains(&Col::Artwork);
    [art && !app.prefs.artwork_full, art && app.prefs.artwork_full, app.prefs.column_browser, app.prefs.sub_browser]
}

/// The part of `r` that it takes.
fn place(r: Rect) -> Rect {
    Rect::from_min_max(r.min, pos2(r.max.x, r.min.y + unsafe { list_title_height() }))
}

/// Only a title, for a source without a list.
pub fn idle(app: &mut App, ui: &mut Ui, r: Rect, title: &str) {
    ListTitle { title: title.into(), idle: true, lit: lit(app), ..Default::default() }.show(ui, place(r));
    palette(app, ui, r.min.y);
}

/// At the top of `r`. Returns the place that it took.
pub fn show(app: &mut App, ui: &mut Ui, r: Rect) -> Rect {
    let r = place(r);
    let sub = app.ext.in_sub;
    let target = app.traffic_target();
    let (label, tip) = target_label(target);
    let count = app.list.len();
    let t = ListTitle {
        title: format!("{} ({count} {})", view_title(app), if count == 1 { "Track" } else { "Tracks" }),
        sub,
        idle: false,
        folders: !sub && matches!(app.view, View::Playlist(_)),
        tips: app.prefs.tooltips,
        traffic: app.prefs.traffic.on,
        target: label.into(),
        target_tip: format!("{tip}\n{}", crate::traffic::TIP_ENABLE),
        lit: lit(app),
    };
    let (clicked, controls) = t.show(ui, r);
    match clicked {
        TRAFFIC => {
            app.prefs.traffic.on = !t.traffic;
            app.save_prefs();
        }
        ART_PART | ART_ALL => {
            // The lit one again hides the Artwork column; the other one shows it that way.
            if t.lit[(clicked - ART_PART) as usize] {
                app.prefs.columns.retain(|c| *c != Col::Artwork);
            } else {
                if !app.prefs.columns.contains(&Col::Artwork) {
                    let at = app.prefs.columns.iter().position(|c| *c == Col::Title).unwrap_or(0);
                    app.prefs.columns.insert(at, Col::Artwork);
                }
                app.prefs.artwork_full = clicked == ART_ALL;
            }
            app.save_prefs();
        }
        COLUMNS => {
            app.prefs.column_browser = !app.prefs.column_browser;
            app.colbrowse = Default::default();
            app.list_dirty = true;
            app.save_prefs();
        }
        SUB => set_right_panel(app, if app.prefs.sub_browser { 0 } else { 5 }),
        _ => {}
    }
    if let Some(resp) = controls.get(FOLDERS) {
        dropdown(ui, resp, "path_pulldown_menu", |ui| path_menu(app, ui));
    }
    if let Some(resp) = controls.get(TARGET) {
        dropdown(ui, resp, "playera_menu", |ui| {
            for t in app.traffic_targets() {
                if ui.item_on(t == target, target_label(t).0).clicked() {
                    app.set_traffic_target(t);
                    crate::c_list::close(ui.ctx());
                }
            }
        });
    }
    if let Some(resp) = controls.get(SCOPE) {
        dropdown(ui, resp, "search_scope_menu", |ui| {
            for (i, name) in SEARCH_SCOPES.iter().enumerate() {
                if ui.item_on(app.prefs.search_scope as usize == i, *name).clicked() {
                    app.prefs.search_scope = i as u8;
                    app.list_dirty = true;
                    app.save_prefs();
                }
            }
        });
    }
    let hint = if app.prefs.search_scope == 0 { "Search within this track list".to_string() } else { format!("Search {}", SEARCH_SCOPES[app.prefs.search_scope as usize % 8]) };
    let mut s = app.search.clone();
    let te = ui.put(t.field(r), TextField::new(&mut s).frame(false).margin(crate::gui::Margin::ZERO).hint_text(hint).hint_look(OFF.c(), Some(12.0)).vertical_align(crate::gui::Align::Center).font(rb(12.0)));
    if te.changed() {
        app.search = s;
        app.list_dirty = true;
    }
    if app.ext.sub_focus == sub && (ui.seen(|i| i.pressed_with(crate::gui::Key::F)).is_some_and(|m| m.command) || ui.ctx().kept(|d| d.take::<bool>(crate::gui::Id::new("kc_search_focus"))).unwrap_or(false)) {
        te.ask_keys();
    }
    if !sub {
        palette(app, ui, r.min.y);
    }
    r
}

/// The tile above the strip at the right of the window, which shows and hides the Playlist Palette. (The columns are chosen
/// from the menu of a column's name.)
fn palette(app: &mut App, ui: &mut Ui, y: f32) {
    let screen = ui.ctx().screen();
    let clip = ui.clip_rect();
    ui.set_clip_rect(screen);
    let place = Rect::from_min_max(pos2(screen.min.x, y), screen.max);
    let (clicked, _) = show_in(ui, ui.id().with("list_palette"), place, &Pictures::default(), |p, r| unsafe { list_title_palette_show(p, r, app.prefs.palette_open, app.prefs.tooltips) });
    ui.set_clip_rect(clip);
    if clicked == PALETTE {
        app.prefs.palette_open = !app.prefs.palette_open;
        app.save_prefs();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_deck_side::tests::compare_in;
    use crate::gui::{vec2, Vec2};
    use rand::rngs::StdRng;
    use rand::Rng;
    use std::collections::BTreeSet;

    fn compare(seeds: std::ops::Range<u64>, sub: bool, idle: bool) -> BTreeSet<u32> {
        let some = |rng: &mut StdRng| ListTitle {
            title: ["Collection (4 Tracks)", "Warm Up (12 Tracks)"][rng.gen_range(0..2)].into(),
            sub,
            idle,
            folders: !sub && !idle && rng.gen(),
            traffic: rng.gen(),
            target: ["MASTER", "DECK1", "PLAYER A"][rng.gen_range(0..3)].into(),
            lit: [rng.gen(), rng.gen(), rng.gen(), rng.gen()],
            ..Default::default()
        };
        let mut used = BTreeSet::new();
        for seed in seeds {
            let size = vec2(640.0 + (seed * 53 % 900) as f32, 26.0);
            let l = old::Places::of(Rect::from_min_size(crate::gui::Pos2::ZERO, size), sub);
            let aims: Vec<Vec2> = [l.title_w - 51.0, l.gx + 30.0, l.gx + 72.0, l.gx + 109.0, l.gx + 147.0, l.gx + 206.0, l.gx + 244.0, l.gx + 9.0, l.gx + 46.5, l.search.min.x + 17.0].map(|x| vec2(x, 13.0)).into();
            used.extend(compare_in(seed, size, &aims, true, some, |t, ui, r| old::show(t, ui, r), |t, ui, r| t.show(ui, r).0));
        }
        used
    }

    #[test]
    fn as_before() {
        assert_eq!(compare(0..70, false, false).into_iter().collect::<Vec<_>>(), (0..=SUB).collect::<Vec<_>>());
    }

    #[test]
    fn sub_and_idle_as_before() {
        assert_eq!(compare(0..40, true, false).into_iter().collect::<Vec<_>>(), [0, SCOPE, ART_PART, ART_ALL]);
        assert_eq!(compare(0..20, false, true).into_iter().collect::<Vec<_>>(), [0]);
    }
}
