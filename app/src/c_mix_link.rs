//! MIX POINT LINK of PERFORMANCE, from the C library (c/ui/mix_link.h). Here is what it tells and does; the waveforms in it,
//! and its preferences, are in ui_mpl.rs.

use crate::wake::Again as _;
use crate::input::Seen as _;
use crate::app::App;
use crate::c_controls::{area, Area};
use crate::c_panel::{show_in, Controls, Pictures, RawPanel};
use crate::model::CueKind;
use crate::mpl::{self, MODE_IN, MODE_OUT};
use crate::theme::{hex, hotcue_color};
use crate::ui_mpl::lane_wave;
use crate::gui::{pos2, Color32, Rect};
use crate::ui::Ui;

#[cfg(test)]
mod old;

const DECKS: usize = 4;

const SET_IN: u32 = 1;
const SET_OUT: u32 = 2;
const BACK: u32 = 3;
const ON: u32 = 4;
const SILENT: u32 = 5;
const EDIT: u32 = 6;
const MOVE: u32 = 7;
const LINK: u32 = 8;
const CLEAR_IN: u32 = 10;
const CLEAR_OUT: u32 = 11;
const MARK_IN: u32 = 16;
const MARK_OUT: u32 = 20;
const MARK_LAST: u32 = 23;

/// What the scripted run calls the controls that it uses.
const NAMES: [(u32, &str); 11] = [
    (SET_IN, "mix_in"), (SET_OUT, "mix_out"), (BACK, "prev"), (ON, "next"), (SILENT, "silent"), (EDIT, "edit"), (LINK, "link"), (MOVE, "move"), (CLEAR_IN, "del_in"),
    (CLEAR_OUT, "del_out"), (MARK_OUT + 1, "mark_out1"),
];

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

/// Times are in seconds; -1: there is no such point.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
struct Deck {
    there: bool,
    free: bool,
    duration: f64,
    position: f64,
    mix_in: f64,
    mix_out: f64,
}

impl Default for Deck {
    fn default() -> Self {
        Deck { there: false, free: false, duration: 0.0, position: 0.0, mix_in: -1.0, mix_out: -1.0 }
    }
}

#[repr(C)]
struct RawLink {
    decks: [Deck; DECKS],
    deck_count: u32,
    selected: u32,
    mix_in: u32,
    mix_out: u32,
    sets_out: bool,
    can_silence: bool,
    silent: bool,
    edits: bool,
    moves: bool,
    ready: bool,
    linked: bool,
    times: bool,
    view: f64,
    span: f64,
    guide: RawText,
    tips: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Used {
    clicked: u32,
    moved: bool,
    on_times: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
struct RawBeat {
    at: f64,
    bar: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
struct RawCue {
    at: f64,
    color: Color32,
}

#[repr(C)]
struct RawLane {
    view: f64,
    scale: f64,
    beats: *const RawBeat,
    beat_count: usize,
    cues: *const RawCue,
    cue_count: usize,
    cue: f64,
    mix_in: f64,
    mix_out: f64,
    silent: f64,
    position: f64,
    bars: RawText,
    small: bool,
    moves: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct LaneUsed {
    clicked: bool,
    on_cue: bool,
    at: f64,
    moved: f32,
}

extern "C" {
    fn mix_link_height(deck_count: u32, times: bool) -> f32;
    fn mix_lane_place(r: Area, deck: u32, deck_count: u32, times: bool) -> Area;
    fn mix_link_show(p: *mut RawPanel, r: Area, m: *mut RawLink) -> Used;
    fn mix_lane_show(p: *mut RawPanel, r: Area, l: *const RawLane) -> LaneUsed;
}

/// All but the lanes. Decks are from 1; 0: none.
#[derive(Clone, Debug, Default, PartialEq)]
struct Link {
    decks: [Deck; DECKS],
    deck_count: u32,
    selected: u32,
    mix_in: u32,
    mix_out: u32,
    sets_out: bool,
    can_silence: bool,
    silent: bool,
    edits: bool,
    moves: bool,
    ready: bool,
    linked: bool,
    times: bool,
    view: f64,
    span: f64,
    guide: String,
    tips: bool,
}

impl Link {
    fn show(&mut self, ui: &mut Ui, r: Rect) -> (Used, Controls) {
        let mut raw = RawLink {
            decks: self.decks,
            deck_count: self.deck_count,
            selected: self.selected,
            mix_in: self.mix_in,
            mix_out: self.mix_out,
            sets_out: self.sets_out,
            can_silence: self.can_silence,
            silent: self.silent,
            edits: self.edits,
            moves: self.moves,
            ready: self.ready,
            linked: self.linked,
            times: self.times,
            view: self.view,
            span: self.span,
            guide: self.guide.as_str().into(),
            tips: self.tips,
        };
        let done = show_in(ui, ui.id().with("mix_link"), r, &Pictures::default(), |p, r| unsafe { mix_link_show(p, r, &mut raw) });
        self.view = raw.view;
        done
    }
}

/// What is over the waveform of a deck.
#[derive(Clone, Debug, PartialEq)]
struct Lane {
    view: f64,
    /// Points per second.
    scale: f64,
    beats: Vec<RawBeat>,
    cues: Vec<RawCue>,
    /// The current one.
    cue: f64,
    mix_in: f64,
    mix_out: f64,
    silent: f64,
    position: f64,
    bars: String,
    small: bool,
    moves: bool,
}

impl Lane {
    fn show(&self, ui: &Ui, r: Rect, deck: usize) -> LaneUsed {
        let raw = RawLane {
            view: self.view,
            scale: self.scale,
            beats: self.beats.as_ptr(),
            beat_count: self.beats.len(),
            cues: self.cues.as_ptr(),
            cue_count: self.cues.len(),
            cue: self.cue,
            mix_in: self.mix_in,
            mix_out: self.mix_out,
            silent: self.silent,
            position: self.position,
            bars: self.bars.as_str().into(),
            small: self.small,
            moves: self.moves,
        };
        show_in(ui, ui.id().with(("mix_lane", deck)), r, &Pictures::default(), |p, r| unsafe { mix_lane_show(p, r, &raw) }).0
    }
}

pub fn height(deck_count: u32, times: bool) -> f32 {
    unsafe { mix_link_height(deck_count, times) }
}

fn lane_place(r: Rect, deck: usize, deck_count: u32, times: bool) -> Rect {
    let a = unsafe { mix_lane_place(area(r), deck as u32, deck_count, times) };
    Rect::from_min_max(pos2(a.x0, a.y0), pos2(a.x1, a.y1))
}

/// From what mpl.rs keeps, in milliseconds.
fn seconds(ms: i64) -> f64 {
    if ms == -1 { -1.0 } else { ms.max(0) as f64 / 1000.0 }
}

/// Where a deck plays, and whether it does.
fn position(app: &App, d: usize) -> (f64, bool) {
    let s = app.player.decks[d].lock();
    (s.audio.as_ref().map_or(0.0, |a| s.pos / f64::from(a.sr)), s.playing)
}

/// All of it, in `r`.
pub fn strip(app: &mut App, ui: &mut Ui, r: Rect) {
    let count = app.deck_count().min(4) as usize;
    let selectable = app.mixx.mpl.selectable(&mpl::deck_infos(app));
    let prefs = app.prefs.mixx.mpl.clone();
    let span = mpl::zoom_span(app.mixx.mpl.zoom);
    let m = &app.mixx.mpl;
    let focus = m.selected.unwrap_or(0).min(count.saturating_sub(1));
    // SILENT and EDIT are for the selected deck, or else the one with the MIX IN point.
    let silent = m.selected.or(m.in_deck).filter(|d| m.mix_in[*d] != -1);
    let number = |d: Option<usize>| d.map_or(0, |d| d as u32 + 1);
    let mut now = Link {
        decks: std::array::from_fn(|d| {
            if d >= count {
                return Deck::default();
            }
            let deck = app.deck_of(d as u8);
            Deck { there: deck.track.is_some(), free: selectable[d], duration: deck.duration, position: position(app, d).0, mix_in: seconds(m.mix_in[d]), mix_out: seconds(m.mix_out[d]) }
        }),
        deck_count: count as u32,
        selected: number(m.selected),
        mix_in: number(m.in_deck),
        mix_out: number(m.out_deck),
        sets_out: m.mode == MODE_OUT,
        can_silence: silent.is_some(),
        silent: silent.is_some_and(|d| m.silent_on[d]),
        edits: silent.is_some_and(|d| m.silent_edit[d]),
        moves: m.move_mode,
        ready: m.any_ready(),
        linked: m.any_linked(),
        times: prefs.show_time_scale,
        view: m.ui.view[focus],
        span,
        guide: mpl::GUIDANCE[(m.guidance as usize).min(6)].replace(" \n", " "),
        tips: app.prefs.tooltips,
    };
    let (used, controls) = now.show(ui, r);
    if used.moved {
        app.mixx.mpl.ui.view = [now.view; DECKS];
    }
    if used.on_times {
        zoom(app, ui, now.decks.iter().map(|d| d.duration).fold(0.0, f64::max) < span);
    }

    let panel = app.mixx.mpl.ui.rect("panel").map(|r| ("panel".to_string(), r));
    let found = NAMES.iter().filter_map(|(id, name)| Some((name.to_string(), controls.get(*id)?.rect)));
    app.mixx.mpl.ui.rects = panel.into_iter().chain(found).collect();

    let mut lanes = [None; DECKS];
    let mut clicks = vec![];
    for (d, place) in lanes.iter_mut().enumerate().take(count) {
        let lane = lane_place(r, d, count as u32, prefs.show_time_scale);
        let scale = f64::from(lane.width().max(100.0)) / span;
        *place = Some((lane, app.mixx.mpl.ui.view[d], scale));
        if now.decks[d].there {
            clicks.extend(show_lane(app, ui, lane, d, scale, count == 4).map(|(at, on_cue)| (d, at, on_cue)));
        }
    }
    app.mixx.mpl.ui.lanes = lanes;

    match used.clicked {
        SET_IN => app.mpl_set_mode(MODE_IN),
        SET_OUT => app.mpl_set_mode(MODE_OUT),
        BACK => app.mpl_select_cue(-1),
        ON => app.mpl_select_cue(1),
        SILENT => app.mpl_toggle_silent(),
        EDIT => app.mpl_toggle_silent_edit(),
        MOVE => app.mixx.mpl.move_mode = !app.mixx.mpl.move_mode,
        LINK if now.ready => app.mpl_request_link(),
        CLEAR_IN => app.mpl_cancel(now.mix_in as usize - 1, MODE_IN),
        CLEAR_OUT => app.mpl_cancel(now.mix_out as usize - 1, MODE_OUT),
        id @ MARK_IN..=MARK_LAST => app.mpl_cancel((id % 4) as usize, if id < MARK_OUT { MODE_IN } else { MODE_OUT }),
        _ => {}
    }
    for (d, at, on_cue) in clicks {
        app.mpl_wave_click(d, at, on_cue);
    }
    if app.player.decks.iter().any(|s| s.lock().playing) {
        ui.ctx().again();
    }
}

/// The wheel changes what all of the lanes show. `fits`: they show all of the longest track.
fn zoom(app: &mut App, ui: &Ui, fits: bool) {
    let turned = ui.seen(|i| i.raw_scroll_delta.y);
    let m = &mut app.mixx.mpl;
    if turned > 0.5 && m.zoom > 1 {
        m.zoom -= 1;
    } else if turned < -0.5 && m.zoom < 10 && !(fits && app.prefs.mixx.mpl.zoom_out_limit) {
        m.zoom += 1;
    }
}

/// The lane of a deck with a track. Returns where it was clicked, and whether that is a cue.
fn show_lane(app: &mut App, ui: &Ui, r: Rect, d: usize, scale: f64, small: bool) -> Option<(f64, bool)> {
    let span = f64::from(r.width()) / scale;
    let (position, playing) = position(app, d);
    let m = &mut app.mixx.mpl;
    let view = &mut m.ui.view[d];
    // It follows its deck: where the playhead leaves it, it turns the page.
    if !m.move_mode && playing && (position < *view || position > *view + span * 0.9) {
        *view = (position - span * 0.1).max(0.0);
    }
    let view = *view;
    let clip = Rect::from_min_max(pos2(r.min.x - 3.0, r.min.y), r.max).intersect(ui.clip_rect());
    lane_wave(app, &ui.painter().with_clip_rect(clip), r, d, view, scale, small);

    let (m, deck, prefs) = (&app.mixx.mpl, app.deck_of(d as u8), &app.prefs.mixx.mpl);
    let apart = deck.beats.get(1).map_or(0.0, |b| (b.time - deck.beats[0].time) * scale);
    let beats = if prefs.show_grid && (!prefs.grid_when_enlarged || apart >= 3.0) {
        let first = deck.beats.partition_point(|b| b.time < view);
        deck.beats[first..].iter().take_while(|b| b.time <= view + span).map(|b| RawBeat { at: b.time, bar: b.beat == 1 }).collect()
    } else {
        vec![]
    };
    let used = Lane {
        view,
        scale,
        beats,
        cues: deck.cues.iter().map(|c| RawCue { at: c.start, color: if c.kind == CueKind::Hot { hotcue_color(c.color) } else { hex(0xE01010) } }).collect(),
        cue: deck.cue_point,
        mix_in: seconds(m.mix_in[d]),
        mix_out: seconds(m.mix_out[d]),
        silent: if m.silent_on[d] && m.mix_in[d] != -1 { m.silent_end[d].max(0) as f64 / 1000.0 } else { -1.0 },
        position,
        bars: if m.link_set[d] && m.mix_in[d] != -1 { mpl::mix_point_bars(&deck.beats, seconds(m.mix_in[d]), position) } else { String::new() },
        small,
        moves: m.move_mode,
    }
    .show(ui, r, d);
    if used.moved != 0.0 {
        let last = (deck.duration - span * 0.1).max(0.0);
        app.mixx.mpl.ui.view[d] = (view - f64::from(used.moved) / scale).clamp(0.0, last);
    }
    used.clicked.then_some((used.at, used.on_cue))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_deck_side::tests::compare;
    use crate::gui::vec2;
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};
    use std::collections::BTreeSet;

    fn some_time(rng: &mut StdRng, last: f64) -> f64 {
        if rng.gen_bool(0.3) { -1.0 } else { rng.gen_range(0.0..last) }
    }

    fn some_link(rng: &mut StdRng, deck_count: u32, times: bool, narrow: bool) -> Link {
        let loaded = rng.gen_bool(0.9);
        Link {
            decks: std::array::from_fn(|_| {
                if !loaded || rng.gen_bool(0.2) {
                    return Deck { free: rng.gen(), ..Deck::default() };
                }
                let duration = rng.gen_range(60.0..500.0);
                Deck { there: true, free: rng.gen(), duration, position: rng.gen_range(0.0..duration), mix_in: some_time(rng, duration), mix_out: some_time(rng, duration) }
            }),
            deck_count,
            selected: rng.gen_range(0..=deck_count),
            mix_in: rng.gen_range(0..=deck_count),
            mix_out: rng.gen_range(0..=deck_count),
            sets_out: rng.gen(),
            can_silence: rng.gen(),
            silent: rng.gen_bool(0.3),
            edits: rng.gen_bool(0.3),
            moves: rng.gen(),
            ready: rng.gen(),
            linked: rng.gen(),
            times,
            view: rng.gen_range(0.0..300.0),
            span: mpl::zoom_span(rng.gen_range(1..=10)),
            // (Where there is no room for it, it was not cut off before.)
            guide: mpl::GUIDANCE[if narrow { 0 } else { rng.gen_range(0..7) }].replace(" \n", " "),
            tips: false,
        }
    }

    #[test]
    fn link_as_before() {
        let (mut clicked, mut moved, mut on_times, mut count) = (BTreeSet::new(), 0, 0, 0);
        for seed in 0..160 {
            let rng = &mut StdRng::seed_from_u64(seed + 1000);
            let (decks, times) = ([2, 4][rng.gen_range(0..2)], rng.gen_bool(0.7));
            let size = vec2([560.0, 1100.0, 1512.0][rng.gen_range(0..3)], height(decks, times));
            let aims: Vec<_> = (0..40)
                .map(|n| match n % 4 {
                    0 => vec2([50.0, 110.0, 176.0, 211.0, 273.0, 310.0, 375.0, 480.0][rng.gen_range(0..8)], 14.0),
                    1 => vec2(rng.gen_range(100.0..size.x), 40.0),
                    2 => vec2([38.0, 72.0][rng.gen_range(0..2)], lane_place(Rect::from_min_size(pos2(0.0, 0.0), size), rng.gen_range(0..decks as usize), decks, times).center().y),
                    _ => vec2([170.0, 354.0][rng.gen_range(0..2)], size.y - 18.0),
                })
                .collect();
            let all = compare(seed, size, &aims, |rng| some_link(rng, decks, times, size.x < 1000.0), old::link, |s, ui, r| {
                let mut now = s.clone();
                let used = now.show(ui, r).0;
                (used, now.view)
            });
            count += all.len();
            for (used, _) in all {
                clicked.insert(used.clicked);
                moved += used.moved as u32;
                on_times += used.on_times as u32;
            }
        }
        println!("{count} pictures, clicked {clicked:?}, {moved} times moved, {on_times} on the times");
        assert!(clicked.len() == 19 && moved > 20 && on_times > 20);
    }

    #[test]
    fn lanes_as_before() {
        let (mut plain, mut cues, mut moved, mut count) = (0, 0, 0, 0);
        for seed in 0..160 {
            let small = seed % 3 == 0;
            let size = vec2(700.0, if small { 48.0 } else { 69.0 });
            let some = |rng: &mut StdRng| {
                let scale = rng.gen_range(4.0..60.0);
                let view = rng.gen_range(0.0..200.0);
                let span = f64::from(size.x) / scale;
                let mut inside = |n: usize| -> Vec<f64> { (0..n).map(|_| view + rng.gen_range(-0.1..1.1) * span).collect() };
                let (cues, points) = (inside(6), inside(5));
                Lane {
                    view,
                    scale,
                    beats: (0..20).map(|n| RawBeat { at: view + f64::from(n) * span / 20.0, bar: n % 4 == 0 }).collect(),
                    cues: cues.into_iter().map(|at| RawCue { at, color: hotcue_color(rng.gen_range(0..40)) }).collect(),
                    cue: points[0],
                    mix_in: if rng.gen() { points[1].max(0.0) } else { -1.0 },
                    mix_out: if rng.gen() { points[2].max(0.0) } else { -1.0 },
                    silent: if rng.gen() { points[3].max(0.0) } else { -1.0 },
                    position: points[4],
                    bars: if rng.gen() { "-1.2Bars".into() } else { String::new() },
                    small,
                    moves: rng.gen_bool(0.3),
                }
            };
            let aims: Vec<_> = (0..30).map(|n| vec2(20.0 * n as f32 + 50.0, [2.0, size.y / 2.0, size.y - 2.0][n % 3])).collect();
            let all = crate::c_deck_side::tests::compare_in(seed, size, &aims, true, some, old::lane, |s, ui, r| s.show(ui, r, 0));
            count += all.len();
            for used in all {
                plain += (used.clicked && !used.on_cue) as u32;
                cues += used.on_cue as u32;
                moved += (used.moved != 0.0) as u32;
            }
        }
        println!("{count} pictures, {plain} clicks, {cues} on cues, {moved} times moved");
        assert!(plain > 50 && cues > 20 && moved > 20);
    }
}
