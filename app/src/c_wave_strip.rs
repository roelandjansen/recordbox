//! What is over the enlarged waveforms of PERFORMANCE, from the C library (c/ui/wave_strip.h): the strip with zoom, match,
//! cut and DRUM CAPTURE, and the numbers and beats of the decks. Here is what they tell and do.

use crate::app::App;
use crate::c_controls::{area, Area};
use crate::c_panel::{show_in, Pictures, RawPanel};
use crate::model::CueKind;
use crate::theme::hotcue_color;
use crate::ui_perf_layouts as lay;
use eframe::egui::{pos2, Color32, Rect, Ui};

#[cfg(test)]
mod old;

const PREVIOUS: u32 = 1;
const NEXT: u32 = 2;
const FOLD: u32 = 3;
const ZOOM_IN: u32 = 4;
const ZOOM_BACK: u32 = 5;
const ZOOM_OUT: u32 = 6;
const MATCH: u32 = 7;
const CUT: u32 = 8;
#[cfg(test)]
const DRUMS: u32 = 9;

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
#[derive(Clone, Debug, Default, PartialEq)]
struct Strip {
    /// It is at the top, and the time runs down.
    across: bool,
    open: bool,
    page: u32,
    /// There are two decks.
    pair: bool,
    is_match: bool,
    cut: bool,
    /// DRUM CAPTURE has its own buttons.
    drums: bool,
    tips: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
struct Letter {
    x: f32,
    letter: u8,
    color: Color32,
}

#[repr(C)]
struct RawDeck {
    number: u32,
    loaded: bool,
    beats: RawText,
}

extern "C" {
    fn wave_strip_place(area: Area, across: bool, open: bool) -> Area;
    fn wave_strip_show(p: *mut RawPanel, area: Area, s: *const Strip) -> u32;
    fn wave_lane_show(p: *mut RawPanel, r: Area, letters: *const Letter, count: usize, beats: RawText);
    fn wave_numbers_show(p: *mut RawPanel, area: Area, decks: *const RawDeck);
    fn wave_columns_show(p: *mut RawPanel, area: Area, decks: *const RawDeck, count: u32);
}

impl Strip {
    fn show(&self, ui: &Ui, r: Rect) -> u32 {
        show_in(ui, ui.id().with("wave_strip"), r, &Pictures::default(), |p, r| unsafe { wave_strip_show(p, r, self) }).0
    }
}

/// `whole`: of all the waveforms. `across`: they are side by side.
pub fn strip(app: &mut App, ui: &mut Ui, whole: Rect, across: bool) {
    let set = &app.prefs.perf_lay;
    let (open, page) = (set.ctl_open, set.ctl_page.min(2));
    let two = lay::layout(app).decks() == 2;
    let pair = (app.deck_of(0).track, app.deck_of(1).track);
    let now = Strip {
        across,
        open,
        page: page.into(),
        pair: two,
        is_match: matches!(pair, (Some(a), Some(b)) if app.is_match(a, b)),
        cut: lay::capture_mode(),
        drums: !across && app.groove_visible(),
        tips: app.prefs.tooltips,
    };
    // (The waveforms show what DRUM CAPTURE would take while this page is open.)
    app.gc.page = if open { page } else { 0 };
    let clicked = now.show(ui, whole);
    if open && page == 2 && now.drums {
        let a = unsafe { wave_strip_place(area(whole), across, open) };
        crate::c_groove::capture_buttons(app, ui, Rect::from_min_max(pos2(a.x0, a.y0), pos2(a.x1, a.y1)));
    }
    let set = &mut app.prefs.perf_lay;
    match clicked {
        PREVIOUS => set.ctl_page = (page + 2) % 3,
        NEXT => set.ctl_page = (page + 1) % 3,
        FOLD => set.ctl_open = !open,
        ZOOM_IN | ZOOM_BACK | ZOOM_OUT => {
            lay::zoom_step(app, clicked as i32 - ZOOM_BACK as i32);
            return;
        }
        // The tracks become a good match of each other (Related Tracks > Matching), or no longer.
        MATCH => {
            match pair {
                (Some(a), Some(b)) => app.matching_set(a, b, !now.is_match),
                _ => app.toast_err("Invalid operation. Matching can be set when tracks are loaded to Deck 1 and 2."),
            }
            return;
        }
        // From then on a loop or the part of the slicer can be dragged to the sampler, which is shown for it.
        CUT => {
            lay::set_capture_mode(!now.cut);
            if now.cut || app.prefs.perf_sampler {
                return;
            }
            app.prefs.perf_sampler = true;
        }
        _ => return,
    }
    app.save_prefs();
}

/// Over the waveform of the current deck, whose time runs to the right. `ui` is for this lane only.
pub fn lane(app: &App, ui: &Ui, r: Rect, position: f64) {
    let letters: Vec<Letter> = app.deck.detail_map.map_or(vec![], |(wave, at, scale)| {
        let x = |t: f64| wave.center().x + ((t - at) * scale) as f32;
        app.deck.cues.iter().filter(|c| c.kind == CueKind::Hot).map(|c| Letter { x: x(c.start), letter: b'A' + c.slot as u8, color: hotcue_color(c.color) }).collect()
    });
    show_lane(ui, r, &letters, &lay::beat_count_text(app, position));
}

fn show_lane(ui: &Ui, r: Rect, letters: &[Letter], beats: &str) {
    show_in(ui, ui.id().with("wave_lane"), r, &Pictures::default(), |p, r| unsafe { wave_lane_show(p, r, letters.as_ptr(), letters.len(), beats.into()) });
}

/// The decks in the order of their waveforms, with their beats.
pub type Decks = [(u8, String)];

fn raw(decks: &Decks, loaded: impl Fn(u8) -> bool) -> Vec<RawDeck> {
    decks.iter().map(|(n, beats)| RawDeck { number: u32::from(*n) + 1, loaded: loaded(*n), beats: beats.as_str().into() }).collect()
}

/// Four decks above each other: their numbers at both sides.
pub fn numbers(app: &App, ui: &Ui, whole: Rect, order: [u8; 4]) {
    show_numbers(ui, whole, &raw(&order.map(|n| (n, String::new())), |n| app.deck_of(n).track.is_some()));
}

fn show_numbers(ui: &Ui, r: Rect, decks: &[RawDeck]) {
    assert!(decks.len() == 4);
    show_in(ui, ui.id().with("wave_numbers"), r, &Pictures::default(), |p, r| unsafe { wave_numbers_show(p, r, decks.as_ptr()) });
}

/// Decks side by side: their beats and numbers.
pub fn columns(app: &App, ui: &Ui, whole: Rect, decks: &Decks) {
    show_columns(ui, whole, &raw(decks, |n| app.deck_of(n).track.is_some()));
}

fn show_columns(ui: &Ui, r: Rect, decks: &[RawDeck]) {
    assert!(matches!(decks.len(), 2 | 4));
    show_in(ui, ui.id().with("wave_columns"), r, &Pictures::default(), |p, r| unsafe { wave_columns_show(p, r, decks.as_ptr(), decks.len() as u32) });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_deck_side::tests::compare;
    use eframe::egui::vec2;
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    #[test]
    fn strip_as_before() {
        let (mut clicked, mut count) = (std::collections::BTreeSet::new(), 0);
        for seed in 0..160 {
            let across = seed % 2 == 0;
            let size = if across { vec2(254.0, 380.0) } else { vec2(700.0, if seed % 4 == 1 { 138.0 } else { 194.0 }) };
            let some = |rng: &mut StdRng| Strip {
                across,
                open: rng.gen_bool(0.85),
                page: rng.gen_range(0..3),
                pair: rng.gen(),
                is_match: rng.gen(),
                cut: rng.gen(),
                drums: rng.gen_bool(0.2),
                tips: false,
            };
            let aims: Vec<_> = (0..14).map(|n| (n as f32 + 0.5) / 14.0).map(|k| if across { vec2(k * size.x, 9.0) } else { vec2(11.0, k * size.y) }).collect();
            let all = compare(seed, size, &aims, some, old::strip, |s, ui, r| s.show(ui, r));
            count += all.len();
            clicked.extend(all);
        }
        println!("{count} pictures, clicked {clicked:?}");
        assert!(clicked.into_iter().eq(0..=DRUMS));
    }

    #[test]
    fn decks_as_before() {
        let beats = ["", "-1.2Bars", "12.3Bars", "103.4Bars"];
        let some = |rng: &mut StdRng| -> Vec<(u8, bool, String, Vec<Letter>)> {
            (0..4)
                .map(|n| {
                    let letters = (0..6).map(|i| Letter { x: rng.gen_range(-20.0..720.0), letter: b'A' + i, color: hotcue_color(rng.gen_range(0..40)) }).collect();
                    (3 - n, rng.gen(), beats[rng.gen_range(0..4)].into(), letters)
                })
                .collect()
        };
        // (On a ground, as there may be nothing but letters.)
        let ground = |ui: &Ui, r: Rect| { ui.painter().rect_filled(r, 0.0, crate::theme::WAVE_BG); };
        for seed in 0..60 {
            let decks = |s: &[(u8, bool, String, Vec<Letter>)], count: usize| {
                s[..count].iter().map(|d| RawDeck { number: u32::from(d.0) + 1, loaded: d.1, beats: d.2.as_str().into() }).collect::<Vec<_>>()
            };
            let aims = [vec2(100.0, 20.0)];
            compare(seed, vec2(700.0, 194.0), &aims, some, |s, ui, r| (ground(ui, r), old::numbers(ui, r, s)), |s, ui, r| (ground(ui, r), show_numbers(ui, r, &decks(s, 4))));
            let count = [2, 4][seed as usize % 2];
            compare(seed, vec2(254.0, 380.0), &aims, some, |s, ui, r| (ground(ui, r), old::columns(ui, r, &s[..count])), |s, ui, r| (ground(ui, r), show_columns(ui, r, &decks(s, count))));
            let lane = |s: &[(u8, bool, String, Vec<Letter>)], r: Rect| -> Vec<Letter> { s[0].3.iter().map(|l| Letter { x: r.min.x + l.x, ..*l }).collect() };
            crate::c_deck_side::tests::compare_in(seed, vec2(700.0, 69.0), &aims, true, some, |s, ui, r| (ground(ui, r), old::lane(ui, r, &lane(s, r), &s[0].2)), |s, ui, r| (ground(ui, r), show_lane(ui, r, &lane(s, r), &s[0].2)));
        }
    }
}
