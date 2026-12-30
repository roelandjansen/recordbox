//! The Automix playlist beside the list of tracks, from the C library (c/ui/automix.h). What its buttons and rows do is in
//! ui_automix.rs.

use crate::c_controls::Area;
use crate::c_panel::{show_in, Controls, Pictures, RawPanel};
use eframe::egui::{Rect, Ui};

#[cfg(test)]
mod old;

pub const START: u32 = 1;
pub const CLEAR: u32 = 2;
pub const SAVE: u32 = 3;
pub const SETTINGS: u32 = 4;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Head {
    /// Of its tracks.
    pub count: u32,
    pub running: bool,
    pub tips: bool,
}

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
struct RawRow {
    number: u32,
    deck: u32,
    plays: bool,
    selected: bool,
    missing: bool,
    /// Title, artist, BPM, time and key.
    texts: [RawText; 5],
}

#[repr(C)]
struct RawRows {
    rows: *const RawRow,
    count: u32,
    height: f32,
    font: u32,
    size: f32,
}

extern "C" {
    fn automix_place(r: Area) -> Area;
    fn automix_show(p: *mut RawPanel, r: Area, m: *const Head) -> u32;
    fn automix_rows_show(p: *mut RawPanel, r: Area, m: *const RawRows);
}

#[derive(Clone, Debug, Default)]
pub struct Row {
    /// From 1; also that of its control.
    pub number: u32,
    /// The deck that has it, from 1, and whether it plays there.
    pub deck: Option<(u32, bool)>,
    pub selected: bool,
    pub missing: bool,
    /// Title, artist, BPM, time and key.
    pub texts: [String; 5],
}

fn area(r: Rect) -> Area {
    Area { x0: r.min.x, y0: r.min.y, x1: r.max.x, y1: r.max.y }
}

/// Where the rows go in the pane `r`.
pub fn place(r: Rect) -> Rect {
    let a = unsafe { automix_place(area(r)) };
    Rect { min: (a.x0, a.y0).into(), max: (a.x1, a.y1).into() }
}

/// All but the rows. Returns the button that was clicked, or 0.
pub fn head(ui: &Ui, r: Rect, m: &Head) -> (u32, Controls) {
    show_in(ui, ui.id().with("automix"), r, &Pictures::default(), |p, r| unsafe { automix_show(p, r, m) })
}

/// `rows`: those that show, from the top of `r`. Their controls have their numbers.
pub fn rows(ui: &Ui, r: Rect, rows: &[Row], height: f32, size: f32, bold: bool) -> Controls {
    let raw: Vec<RawRow> = rows
        .iter()
        .map(|row| RawRow {
            number: row.number,
            deck: row.deck.map_or(0, |d| d.0),
            plays: row.deck.is_some_and(|d| d.1),
            selected: row.selected,
            missing: row.missing,
            texts: row.texts.each_ref().map(RawText::from),
        })
        .collect();
    let all = RawRows { rows: raw.as_ptr(), count: raw.len() as u32, height, font: bold as u32, size };
    show_in(ui, ui.id().with("automix_rows"), r, &Pictures::default(), |p, r| unsafe { automix_rows_show(p, r, &all) }).1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_deck_side::tests::compare_in;
    use crate::theme::{rb, rb_bold};
    use eframe::egui::{vec2, Vec2};
    use rand::rngs::StdRng;
    use rand::Rng;

    #[test]
    fn head_as_before() {
        let some = |rng: &mut StdRng| Head { count: [0, 1, 25, 1234][rng.gen_range(0..4)], running: rng.gen(), tips: false };
        let mut used = std::collections::BTreeSet::new();
        for seed in 0..60 {
            // (A narrower one cuts off its title, which ends with "…" now.)
            let size = vec2(340.0 + (seed * 53 % 500) as f32, 120.0 + (seed % 7 * 30) as f32);
            let x0 = size.x - 168.0;
            let aims = [11.0, 70.0, 110.0, 150.0].map(|x| vec2(x0 + x, 13.0));
            used.extend(compare_in(seed, size, &aims, true, some, |m, ui, r| old::head(m, ui, r), |m, ui, r| head(ui, r, m).0));
        }
        assert_eq!(used.into_iter().collect::<Vec<_>>(), [0, 1, 2, 3, 4]);
    }

    #[test]
    fn rows_as_before() {
        // (Not with larger letters: the empty edge of some was cut off at the end of the row.)
        const HEIGHT: f32 = 15.0;
        #[derive(Debug)]
        struct State {
            rows: Vec<Row>,
            size: f32,
            bold: bool,
        }
        let some = |rng: &mut StdRng| {
            let first = [1, 98, 430][rng.gen_range(0..3)];
            let mut word = |all: &[&str]| if rng.gen_bool(0.1) { String::new() } else { all[rng.gen_range(0..all.len())].to_string() };
            let texts: Vec<[String; 5]> = (0..8).map(|_| [word(&["Warehouse", "Night Drive", "Äther"]), word(&["recordbox", "Somebody"]), word(&["128.00", "99.50"]), word(&["03:20", "12:59"]), word(&["Am", "F#m", "8A"])]).collect();
            let rows = texts.into_iter().enumerate().map(|(n, texts)| Row { number: first + n as u32, deck: rng.gen_bool(0.3).then(|| (rng.gen_range(1..3), rng.gen())), selected: rng.gen_bool(0.3), missing: rng.gen_bool(0.2), texts }).collect();
            State { rows, size: 10.5 + rng.gen_range(0..2) as f32, bold: rng.gen_bool(0.3) }
        };
        let mut pressed = 0;
        for seed in 0..60 {
            let size: Vec2 = vec2(480.0 + (seed * 37 % 400) as f32, 8.0 * HEIGHT);
            let aims: Vec<Vec2> = (0..8).map(|n| vec2(200.0, (n as f32 + 0.5) * HEIGHT)).collect();
            let new = |s: &State, ui: &mut Ui, r: Rect| {
                let c = rows(ui, r, &s.rows, HEIGHT, s.size, s.bold);
                s.rows.iter().filter(|row| c.get(row.number).unwrap().clicked()).map(|row| row.number).collect::<Vec<_>>()
            };
            let old = |s: &State, ui: &mut Ui, r: Rect| old::rows(ui, r, &s.rows, HEIGHT, if s.bold { rb_bold(s.size) } else { rb(s.size) });
            pressed += compare_in(seed, size, &aims, true, some, old, new).iter().filter(|p| !p.is_empty()).count();
        }
        assert!(pressed > 100, "{pressed}");
    }
}
