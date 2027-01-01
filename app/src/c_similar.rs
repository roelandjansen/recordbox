//! Related Tracks and Track Suggestion beside the list of tracks, from the C library (c/ui/similar.h). Which tracks they
//! have, and what a click does, is in ui_browser_ext.rs.

use crate::c_controls::Area;
use crate::c_panel::{show_in, Controls, Pictures, RawPanel};
use crate::gui::{Color32, Rect, TextureId};
use crate::ui::Ui;

#[cfg(test)]
mod old;

// The controls.
pub const LIST: u32 = 1;
pub const CRITERIA: u32 = 2;
/// The first of four: LIST, MASTER, A and B.
pub const SOURCE: u32 = 3;
pub const TARGET: u32 = 7;
pub const SHOWS: u32 = 8;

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
struct RawTop {
    suggestion: bool,
    criteria_open: bool,
    two: bool,
    tips: bool,
    source: u32,
    name: RawText,
    what: RawText,
    track: RawText,
    target: RawText,
    shows: RawText,
}

#[repr(C)]
struct RawRow {
    number: u32,
    selected: bool,
    missing: bool,
    picture: u32,
    tint: Color32,
    title: RawText,
    artist: RawText,
    value: RawText,
    key: RawText,
    rated: bool,
    stars: u32,
}

extern "C" {
    fn similar_place(r: Area) -> Area;
    fn similar_row_height() -> f32;
    fn similar_show(p: *mut RawPanel, r: Area, s: *const RawTop) -> u32;
    fn similar_rows_show(p: *mut RawPanel, r: Area, rows: *const RawRow, count: u32);
}

#[derive(Clone, Debug, Default)]
pub struct Top {
    /// Otherwise related tracks.
    pub suggestion: bool,
    pub criteria_open: bool,
    /// There is a player B.
    pub two: bool,
    pub tips: bool,
    /// From 0: LIST, MASTER, A and B.
    pub source: u32,
    /// Of the list.
    pub name: String,
    /// Its tip.
    pub what: String,
    /// The one that the others go with, after a colon.
    pub track: String,
    /// Where they are looked for.
    pub target: String,
    /// What the rows have at their right.
    pub shows: String,
}

#[derive(Clone, Debug, Default)]
pub struct Row {
    pub selected: bool,
    pub missing: bool,
    /// Its artwork, and what colours that.
    pub picture: Option<(TextureId, Color32)>,
    pub title: String,
    pub artist: String,
    /// At its right.
    pub value: String,
    /// Then the value is its tempo.
    pub key: String,
    /// It shows stars there.
    pub stars: Option<u8>,
}

fn area(r: Rect) -> Area {
    Area { x0: r.min.x, y0: r.min.y, x1: r.max.x, y1: r.max.y }
}

/// Where the rows go in the window `r`.
pub fn place(r: Rect) -> Rect {
    let a = unsafe { similar_place(area(r)) };
    Rect { min: (a.x0, a.y0).into(), max: (a.x1, a.y1).into() }
}

pub fn row_height() -> f32 {
    unsafe { similar_row_height() }
}

/// All but the rows. Returns the control that was clicked, or 0.
pub fn top(ui: &Ui, r: Rect, t: &Top) -> (u32, Controls) {
    let raw = RawTop {
        suggestion: t.suggestion,
        criteria_open: t.criteria_open,
        two: t.two,
        tips: t.tips,
        source: t.source,
        name: (&t.name).into(),
        what: (&t.what).into(),
        track: (&t.track).into(),
        target: (&t.target).into(),
        shows: (&t.shows).into(),
    };
    show_in(ui, ui.id().with(("similar", t.suggestion)), r, &Pictures::default(), |p, r| unsafe { similar_show(p, r, &raw) })
}

/// Those from number `first` on, from the top of `r`. Their controls have their numbers.
pub fn rows(ui: &Ui, r: Rect, first: u32, rows: &[Row]) -> Controls {
    let mut pictures = Pictures::default();
    let raw: Vec<RawRow> = rows
        .iter()
        .zip(first..)
        .map(|(row, number)| RawRow {
            number,
            selected: row.selected,
            missing: row.missing,
            picture: pictures.add(row.picture.map(|p| p.0)),
            tint: row.picture.map_or(Color32::WHITE, |p| p.1),
            title: (&row.title).into(),
            artist: (&row.artist).into(),
            value: (&row.value).into(),
            key: (&row.key).into(),
            rated: row.stars.is_some(),
            stars: row.stars.unwrap_or(0).into(),
        })
        .collect();
    show_in(ui, ui.id().with("similar_rows"), r, &pictures, |p, r| unsafe { similar_rows_show(p, r, raw.as_ptr(), raw.len() as u32) }).1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_deck_side::tests::compare_in;
    use egui::{vec2, Vec2};
    use rand::rngs::StdRng;
    use rand::Rng;
    use std::collections::BTreeSet;

    #[test]
    fn top_as_before() {
        let some = |rng: &mut StdRng| {
            let mut word = |all: &[&str]| all[rng.gen_range(0..all.len())].to_string();
            let [name, track, target, shows] = [word(&["Matching", "", "My list"]), word(&[": ", ": One", ": Äther"]), word(&["Collection", "Warm Up"]), word(&["Auto", "Date Added"])];
            Top { suggestion: rng.gen(), criteria_open: rng.gen(), two: rng.gen(), tips: false, source: rng.gen_range(0..4), name, what: String::new(), track, target, shows }
        };
        let aims: Vec<Vec2> = [(100.0, 13.0), (309.0, 13.0), (40.0, 40.0), (106.0, 40.0), (150.0, 40.0), (172.0, 40.0), (60.0, 67.0), (200.0, 67.0)].map(|(x, y)| vec2(x, y)).into();
        let mut used = BTreeSet::new();
        for seed in 0..80 {
            used.extend(compare_in(seed, vec2(334.0, 200.0), &aims, true, some, |t, ui, r| old::top(ui, r, t), |t, ui, r| top(ui, r, t).0));
        }
        assert_eq!(used.into_iter().collect::<Vec<_>>(), (0..=SHOWS).collect::<Vec<_>>());
    }

    #[test]
    fn rows_as_before() {
        #[derive(Debug)]
        struct State {
            first: u32,
            rows: Vec<Row>,
        }
        let some = |rng: &mut StdRng| {
            let shows = rng.gen_range(0..3);
            let rows = (0..6)
                .map(|_| {
                    let mut word = |all: &[&str]| all[rng.gen_range(0..all.len())].to_string();
                    let (title, artist) = (word(&["Warehouse", "Night Drive", ""]), word(&["recordbox", "Äther", ""]));
                    let (value, key) = match shows {
                        0 => (word(&["", "128.00", "99.50"]), word(&["Am", "F#m", "8A"])),
                        1 => (word(&["", "House", "2026-12-30"]), String::new()),
                        _ => Default::default(),
                    };
                    Row { selected: rng.gen_bool(0.3), missing: rng.gen_bool(0.2), picture: rng.gen_bool(0.5).then(|| (TextureId::User(rng.gen_range(5..9)), Color32::from_white_alpha(200))), title, artist, value, key, stars: (shows == 2).then(|| rng.gen_range(0..6)) }
                })
                .collect();
            State { first: rng.gen_range(1..50), rows }
        };
        let mut pressed = 0;
        for seed in 0..60 {
            let aims: Vec<Vec2> = (0..6).map(|n| vec2(150.0, (n as f32 + 0.5) * row_height())).collect();
            let new = |s: &State, ui: &mut Ui, r: Rect| {
                let c = rows(ui, r, s.first, &s.rows);
                (s.first..s.first + 6).filter(|n| c.get(*n).unwrap().clicked()).collect::<Vec<_>>()
            };
            pressed += compare_in(seed, vec2(322.0, 6.0 * row_height()), &aims, true, some, |s, ui, r| old::rows(ui, r, s.first, &s.rows), new).iter().filter(|p| !p.is_empty()).count();
        }
        assert!(pressed > 100, "{pressed}");
    }
}
