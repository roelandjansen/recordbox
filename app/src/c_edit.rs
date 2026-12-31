//! EDIT mode as it is drawn by the C library (c/ui/edit_panel.h and c/ui/edit_wave.h): plain structs with what its parts
//! show. What the user does with them is in ui_edit_view.rs.

use crate::app::App;
use crate::c_controls::{Area, Point};
use crate::c_overview::Cue;
use crate::c_panel::{show_in, Controls, Pictures, RawPanel};
use crate::edit_model::Selection;
use eframe::egui::{pos2, Color32, Pos2, Rect, TextureId, Ui, Vec2};

#[cfg(test)]
mod old;

/// The files of rekordbox's own pictures, in the order of enum edit_picture.
const FILES: [&str; 31] = [
    "edit/head.svg",
    "edit/play.svg",
    "edit/pause.svg",
    "edit/stop.svg",
    "edit/loop.svg",
    "zoomIn.svg",
    "zoomOut.svg",
    "edit/trashBox.svg",
    "upArrow.svg",
    "downArrow.svg",
    "p0510_artwork50_.png",
    "p10522_eject.png",
    "edit/1.png",
    "edit/2.png",
    "edit/4.png",
    "edit/8.png",
    "edit/16.png",
    "edit/32.png",
    "edit/64.png",
    "edit/128.png",
    "edit/half.png",
    "edit/double.png",
    "edit/cancel.png",
    "edit/duplicate.png",
    "edit/copy.png",
    "edit/paste.png",
    "edit/insert.png",
    "edit/delete.png",
    "edit/clear.png",
    "edit/undo.png",
    "edit/redo.png",
];

/// How all parts look: with rekordbox's pictures if they are there, and with tips or without.
#[derive(Default)]
pub struct Look {
    pictures: Pictures,
    numbers: [u32; FILES.len()],
    tips: bool,
}

impl Look {
    pub fn new(app: &mut App) -> Look {
        let mut pictures = Pictures::default();
        let numbers = FILES.map(|f| pictures.add(crate::ui_edit_view::skin(app, f).map(|t| t.id())));
        Look { pictures, numbers, tips: app.prefs.tooltips }
    }

    fn raw(&self) -> RawLook {
        RawLook { pictures: self.numbers.as_ptr(), tips: self.tips }
    }
}

#[repr(C)]
struct RawLook {
    pictures: *const u32,
    tips: bool,
}

/// struct fx_text.
#[repr(C)]
struct RawText {
    text: *const u8,
    length: usize,
}

impl From<&str> for RawText {
    fn from(s: &str) -> RawText {
        RawText { text: s.as_ptr(), length: s.len() }
    }
}

#[repr(C)]
struct RawBar {
    look: RawLook,
    name: RawText,
    quantize: RawText,
    loaded: bool,
    playing: bool,
    loops: bool,
}

#[repr(C)]
struct RawTrack {
    look: RawLook,
    state: State,
    picture: u32,
    size: Point,
    tint: Color32,
    title: RawText,
    about: RawText,
    key: RawText,
    bpm: RawText,
    length: f64,
}

#[repr(C)]
struct RawPlaces {
    whole: Area,
    wave: Area,
}

#[repr(C)]
struct RawPads {
    look: RawLook,
    lengths: bool,
    enabled: u32,
}

#[repr(C)]
struct RawTools {
    look: RawLook,
    open: bool,
    filled: bool,
    deletes: bool,
    takes: bool,
    arrow: f32,
}

#[repr(C)]
struct RawClip {
    look: RawLook,
    name: RawText,
    length: f64,
    playing: bool,
    at: f64,
    deletes: bool,
    named: bool,
}

/// struct edit_range.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Range {
    pub from: f64,
    pub to: f64,
}

#[repr(C)]
struct RawChosen {
    kind: u32,
    at: Range,
}

impl From<Selection> for RawChosen {
    fn from(s: Selection) -> RawChosen {
        match s {
            Selection::None => RawChosen { kind: 0, at: Range { from: 0.0, to: 0.0 } },
            Selection::Point(at) => RawChosen { kind: 1, at: Range { from: at, to: at } },
            Selection::Range(from, to) => RawChosen { kind: 2, at: Range { from, to } },
        }
    }
}

#[repr(C)]
struct RawWhole {
    length: f64,
    play: f64,
    shows: Range,
    chosen: RawChosen,
}

#[repr(C)]
struct RawWave {
    length: f64,
    play: f64,
    from: f64,
    scale: f64,
    bar: i32,
    bpm: f64,
    chosen: RawChosen,
    silent: *const Range,
    silent_count: usize,
    cues: *const Cue,
    cue_count: usize,
    drops: bool,
    drop: f64,
}

#[repr(C)]
struct RawZoom {
    look: RawLook,
    open: bool,
    closer: bool,
    farther: bool,
}

extern "C" {
    fn edit_bar_show(p: *mut RawPanel, r: Area, b: *const RawBar);
    fn edit_track_show(p: *mut RawPanel, r: Area, t: *const RawTrack) -> RawPlaces;
    fn edit_pads_show(p: *mut RawPanel, r: Area, e: *const RawPads);
    fn edit_tools_show(p: *mut RawPanel, r: Area, t: *const RawTools) -> Area;
    fn edit_clip_back_show(p: *mut RawPanel, r: Area, c: *const RawClip) -> Area;
    fn edit_clip_show(p: *mut RawPanel, r: Area, c: *const RawClip);
    fn edit_add_show(p: *mut RawPanel, r: Area, enabled: bool, tips: bool);
    fn edit_browser_show(p: *mut RawPanel, r: Area, end: f32, open: bool, tips: bool);
    fn edit_note_show(p: *mut RawPanel, at: Point, right: f32, dragged: bool, s: RawText);
    fn edit_whole_back_show(p: *mut RawPanel, r: Area, w: *const RawWhole);
    fn edit_whole_show(p: *mut RawPanel, r: Area, w: *const RawWhole);
    fn edit_wave_back_show(p: *mut RawPanel, r: Area, w: *const RawWave) -> Area;
    fn edit_wave_show(p: *mut RawPanel, r: Area, w: *const RawWave);
    fn edit_zoom_show(p: *mut RawPanel, r: Area, z: *const RawZoom);
}

// SAFETY, for all calls of C here: what the structs point to stays until they return.

fn rect(a: Area) -> Rect {
    Rect::from_min_max(pos2(a.x0, a.y0), pos2(a.x1, a.y1))
}

/// The numbers of the controls.
pub mod bar {
    pub const PROJECT: u32 = 1;
    pub const HEAD: u32 = 2;
    pub const PLAY: u32 = 3;
    pub const LOOP: u32 = 4;
    pub const QUANTIZE: u32 = 5;
}

pub const ARTWORK: u32 = 1;

pub mod pads {
    /// One for each of [`super::PADS`].
    pub const PAD: u32 = 1;
    /// The other one of the two is after it.
    pub const TAB: u32 = PAD + super::PADS as u32;
}

/// 8 that choose beats, 3 for the length, 8 that change something.
pub const PADS: usize = 19;

pub mod tools {
    pub const FOLD: u32 = 1;
    pub const TRASH: u32 = 2;
}

pub mod clip {
    pub const ROW: u32 = 1;
    pub const WAVE: u32 = 2;
    pub const PLAY: u32 = 3;
    pub const NAME: u32 = 4;
    pub const DELETE: u32 = 5;
}

pub mod wave {
    pub const RULER: u32 = 1;
    pub const WAVE: u32 = 2;
}

pub mod zoom {
    pub const CLOSER: u32 = 1;
    pub const RESET: u32 = 2;
    pub const FARTHER: u32 = 3;
    pub const FOLD: u32 = 4;
}

#[derive(Clone, Debug)]
pub struct Bar {
    pub name: String,
    pub quantize: &'static str,
    pub loaded: bool,
    pub playing: bool,
    pub loops: bool,
}

impl Bar {
    pub fn show(&self, ui: &Ui, r: Rect, look: &Look) -> Controls {
        let raw = RawBar { look: look.raw(), name: self.name.as_str().into(), quantize: self.quantize.into(), loaded: self.loaded, playing: self.playing, loops: self.loops };
        show_in(ui, ui.id().with("edit_bar"), r, &look.pictures, |p, r| unsafe { edit_bar_show(p, r, &raw) }).1
    }
}

/// enum edit_state.
#[repr(u32)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum State {
    #[default]
    Nothing,
    Loads,
    Loaded,
}

#[derive(Clone, Debug, Default)]
pub struct Track {
    pub state: State,
    /// With its size.
    pub picture: Option<(TextureId, Vec2)>,
    pub title: String,
    /// For the tip.
    pub about: String,
    pub key: String,
    pub bpm: String,
    /// In milliseconds.
    pub length: f64,
}

impl Track {
    /// Returns also where the whole waveform is, and the enlarged one.
    pub fn show(&self, ui: &Ui, r: Rect, look: &mut Look) -> (Rect, Rect, Controls) {
        let size = self.picture.map_or(Vec2::ZERO, |p| p.1);
        let raw = RawTrack {
            picture: look.pictures.add(self.picture.map(|p| p.0)),
            look: look.raw(),
            state: self.state,
            size: Point { x: size.x, y: size.y },
            tint: Color32::WHITE,
            title: self.title.as_str().into(),
            about: self.about.as_str().into(),
            key: self.key.as_str().into(),
            bpm: self.bpm.as_str().into(),
            length: self.length,
        };
        let (places, controls) = show_in(ui, ui.id().with("edit_track"), r, &look.pictures, |p, r| unsafe { edit_track_show(p, r, &raw) });
        (rect(places.whole), rect(places.wave), controls)
    }
}

#[derive(Clone, Debug)]
pub struct Pads {
    /// The second tab at the left is in front.
    pub lengths: bool,
    pub enabled: [bool; PADS],
}

impl Pads {
    pub fn show(&self, ui: &Ui, r: Rect, look: &Look) -> Controls {
        let enabled = self.enabled.iter().enumerate().map(|(i, on)| u32::from(*on) << i).sum();
        let raw = RawPads { look: look.raw(), lengths: self.lengths, enabled };
        show_in(ui, ui.id().with("edit_pads"), r, &look.pictures, |p, r| unsafe { edit_pads_show(p, r, &raw) }).1
    }
}

#[derive(Clone, Debug)]
pub struct Tools {
    pub open: bool,
    /// There are rows.
    pub filled: bool,
    /// They have buttons to delete them.
    pub deletes: bool,
    /// What is dragged can be put here.
    pub takes: bool,
    /// Where the arrow of the strip is.
    pub arrow: f32,
}

impl Tools {
    /// Returns also where the rows are.
    pub fn show(&self, ui: &Ui, r: Rect, look: &Look) -> (Rect, Controls) {
        let raw = RawTools { look: look.raw(), open: self.open, filled: self.filled, deletes: self.deletes, takes: self.takes, arrow: self.arrow };
        let (body, controls) = show_in(ui, ui.id().with("edit_tools"), r, &look.pictures, |p, r| unsafe { edit_tools_show(p, r, &raw) });
        (rect(body), controls)
    }
}

/// A row of the palette.
#[derive(Clone, Debug)]
pub struct Clip {
    pub id: u32,
    pub name: String,
    pub length: f64,
    /// In beats, while it plays.
    pub at: Option<f64>,
    pub deletes: bool,
    /// Its name is being typed.
    pub named: bool,
}

impl Clip {
    fn raw(&self, look: &Look) -> RawClip {
        RawClip {
            look: look.raw(),
            name: self.name.as_str().into(),
            length: self.length,
            playing: self.at.is_some(),
            at: self.at.unwrap_or(0.0),
            deletes: self.deletes,
            named: self.named,
        }
    }

    /// Returns where its waveform is.
    pub fn back(&self, ui: &Ui, r: Rect, look: &Look) -> Rect {
        rect(show_in(ui, ui.id().with(("edit_clip_back", self.id)), r, &look.pictures, |p, r| unsafe { edit_clip_back_show(p, r, &self.raw(look)) }).0)
    }

    pub fn show(&self, ui: &Ui, r: Rect, look: &Look) -> Controls {
        show_in(ui, ui.id().with(("edit_clip", self.id)), r, &look.pictures, |p, r| unsafe { edit_clip_show(p, r, &self.raw(look)) }).1
    }
}

/// The last row of the palette. Its control is 1.
pub fn add(ui: &Ui, r: Rect, enabled: bool, tips: bool) -> Controls {
    show_in(ui, ui.id().with("edit_add"), r, &Pictures::default(), |p, r| unsafe { edit_add_show(p, r, enabled, tips) }).1
}

/// The tab of the browser. Its control is 1, which is only above `end`.
pub fn browser(ui: &Ui, r: Rect, end: f32, open: bool, tips: bool) -> Controls {
    show_in(ui, ui.id().with("edit_browser"), r, &Pictures::default(), |p, r| unsafe { edit_browser_show(p, r, end, open, tips) }).1
}

/// Letters over the rest, left of `right`; `at` is their left top. `dragged`: what the mouse carries.
pub fn note(ui: &Ui, at: Pos2, right: f32, dragged: bool, s: &str) {
    let over = eframe::egui::LayerId::new(eframe::egui::Order::Tooltip, eframe::egui::Id::new(("edit_note", dragged)));
    let mut ui = Ui::new(ui.ctx().clone(), over.id, eframe::egui::UiBuilder::new().layer_id(over).max_rect(ui.ctx().screen_rect()));
    ui.set_clip_rect(ui.ctx().screen_rect());
    show_in(&ui, over.id, ui.max_rect(), &Pictures::default(), |p, _| unsafe { edit_note_show(p, Point { x: at.x, y: at.y }, right, dragged, s.into()) });
}

/// All that is made of the track, in small. Places are in beats.
#[derive(Clone, Debug)]
pub struct Whole {
    pub length: f64,
    pub play: f64,
    /// In the enlarged one.
    pub shows: Range,
    pub chosen: Selection,
}

impl Whole {
    fn raw(&self) -> RawWhole {
        RawWhole { length: self.length, play: self.play, shows: self.shows, chosen: self.chosen.into() }
    }

    pub fn back(&self, ui: &Ui, r: Rect) {
        show_in(ui, ui.id().with("edit_whole_back"), r, &Pictures::default(), |p, r| unsafe { edit_whole_back_show(p, r, &self.raw()) });
    }

    /// Its control is 1.
    pub fn show(&self, ui: &Ui, r: Rect) -> Controls {
        show_in(ui, ui.id().with("edit_whole"), r, &Pictures::default(), |p, r| unsafe { edit_whole_show(p, r, &self.raw()) }).1
    }
}

/// A part of it, enlarged.
#[derive(Clone, Debug)]
pub struct Wave {
    pub length: f64,
    pub play: f64,
    /// At the left edge.
    pub from: f64,
    /// Points for a beat.
    pub scale: f64,
    /// Beats before the first bar.
    pub bar: i32,
    pub bpm: f64,
    pub chosen: Selection,
    pub silent: Vec<Range>,
    pub cues: Vec<Cue>,
    /// Where what is dragged would be put.
    pub drop: Option<f64>,
}

impl Wave {
    fn raw(&self) -> RawWave {
        RawWave {
            length: self.length,
            play: self.play,
            from: self.from,
            scale: self.scale,
            bar: self.bar,
            bpm: self.bpm,
            chosen: self.chosen.into(),
            silent: self.silent.as_ptr(),
            silent_count: self.silent.len(),
            cues: self.cues.as_ptr(),
            cue_count: self.cues.len(),
            drops: self.drop.is_some(),
            drop: self.drop.unwrap_or(0.0),
        }
    }

    /// Returns where the waveform is.
    pub fn back(&self, ui: &Ui, r: Rect) -> Rect {
        rect(show_in(ui, ui.id().with("edit_wave_back"), r, &Pictures::default(), |p, r| unsafe { edit_wave_back_show(p, r, &self.raw()) }).0)
    }

    pub fn show(&self, ui: &Ui, r: Rect) -> Controls {
        show_in(ui, ui.id().with("edit_wave"), r, &Pictures::default(), |p, r| unsafe { edit_wave_show(p, r, &self.raw()) }).1
    }
}

#[derive(Clone, Debug)]
pub struct Zoom {
    pub open: bool,
    /// It goes further.
    pub closer: bool,
    pub farther: bool,
}

impl Zoom {
    pub fn show(&self, ui: &Ui, r: Rect, look: &Look) -> Controls {
        let raw = RawZoom { look: look.raw(), open: self.open, closer: self.closer, farther: self.farther };
        show_in(ui, ui.id().with("edit_zoom"), r, &look.pictures, |p, r| unsafe { edit_zoom_show(p, r, &raw) }).1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_deck_side::tests::compare_in;
    use eframe::egui::vec2;
    use rand::rngs::StdRng;
    use rand::Rng;

    /// The numbers of the controls up to `last` that were clicked.
    fn clicked(c: &Controls, last: u32) -> Vec<u32> {
        (1..=last).filter(|n| c.get(*n).is_some_and(|r| r.clicked())).collect()
    }

    /// The same for all parts; returns how often something was clicked.
    fn check<S: std::fmt::Debug>(seeds: u64, size: Vec2, aims: &[Vec2], some: impl Fn(&mut StdRng) -> S, old: impl Fn(&S, &Ui, Rect) -> Vec<u32>, new: impl Fn(&S, &Ui, Rect) -> Vec<u32>) {
        let mut found = 0;
        for seed in 0..seeds {
            let hits = compare_in(seed, size, aims, true, &some, |s, ui, r| {
                // (Otherwise egui leaves out what is just outside, with its soft edge, which can show.)
                ui.ctx().tessellation_options_mut(|o| o.coarse_tessellation_culling = false);
                sorted(old(s, ui, r))
            }, |s, ui, r| sorted(new(s, ui, r)));
            found += hits.iter().filter(|h| !h.is_empty()).count();
        }
        assert!(found as u64 > seeds, "{found}");
    }

    fn sorted(mut v: Vec<u32>) -> Vec<u32> {
        v.sort();
        v
    }

    fn chosen(rng: &mut StdRng, length: f64) -> Selection {
        let a = rng.gen_range(0.0..length).floor();
        [Selection::None, Selection::Point(a), Selection::Range(a, a + rng.gen_range(1..40) as f64)][rng.gen_range(0..3)]
    }

    #[test]
    fn bar_as_before() {
        let aims = [70.0, 300.0, 729.0, 767.0, 829.0, 900.0, 960.0].map(|x| vec2(x, 15.0));
        let some = |rng: &mut StdRng| Bar { name: ["New Project", "Set one"][rng.gen_range(0..2)].into(), quantize: ["AUTO", "1", "4"][rng.gen_range(0..3)], loaded: rng.gen(), playing: rng.gen(), loops: rng.gen() };
        check(20, vec2(1500.0, 30.0), &aims, some, old::bar, |b, ui, r| clicked(&b.show(ui, r, &Look::default()), 5));
    }

    #[test]
    fn track_as_before() {
        let aims = [vec2(39.0, 39.0), vec2(20.0, 60.0), vec2(300.0, 15.0), vec2(900.0, 40.0)];
        let some = |rng: &mut StdRng| Track {
            state: [State::Nothing, State::Loads, State::Loaded, State::Loaded, State::Loaded][rng.gen_range(0..5)],
            picture: None,
            title: "Demo Loop 1 - Night Drive".into(),
            about: String::new(),
            key: ["Am", "11B", ""][rng.gen_range(0..3)].into(),
            bpm: "124.00".into(),
            length: rng.gen_range(0.0..9e6),
        };
        for height in [226.0, 700.0] {
            check(20, vec2(1100.0, height), &aims, some, old::track, |t, ui, r| clicked(&t.show(ui, r, &mut Look::default()).2, ARTWORK));
        }
    }

    #[test]
    fn pads_as_before() {
        let aims: Vec<_> = (0..14).flat_map(|x| [15.0, 85.0, 160.0].map(|y| vec2(x as f32 * 105.0 + 40.0, y))).collect();
        let some = |rng: &mut StdRng| Pads { lengths: rng.gen(), enabled: std::array::from_fn(|_| rng.gen_bool(0.8)) };
        check(30, vec2(1482.0, 209.0), &aims, some, old::pads, |e, ui, r| clicked(&e.show(ui, r, &Look::default()), pads::TAB + 1));
    }

    #[test]
    fn palette_as_before() {
        let aims = [vec2(11.0, 100.0), vec2(11.0, 200.0), vec2(293.0, 17.0), vec2(100.0, 20.0)];
        let some = |rng: &mut StdRng| Tools { open: rng.gen_bool(0.8), filled: rng.gen(), deletes: rng.gen(), takes: rng.gen(), arrow: 120.0 };
        check(20, vec2(320.0, 260.0), &aims, some, old::tools, |t, ui, r| clicked(&t.show(ui, r, &Look::default()).1, tools::TRASH));

        let aims = [vec2(100.0, 25.0), vec2(21.0, 64.0), vec2(120.0, 64.0), vec2(269.0, 64.0), vec2(240.0, 76.0)];
        let some = |rng: &mut StdRng| Clip {
            id: 1,
            name: "4.0 Bars".into(),
            length: [0.5, 16.0, 128.0, 900.0, 9000.0][rng.gen_range(0..5)],
            at: rng.gen::<bool>().then(|| rng.gen_range(0.0..0.5)),
            deletes: rng.gen(),
            named: rng.gen_bool(0.2),
        };
        check(20, vec2(288.0, 80.0), &aims, some, old::clip, |c, ui, r| {
            c.back(ui, r, &Look::default());
            clicked(&c.show(ui, r, &Look::default()), clip::DELETE)
        });
        check(10, vec2(292.0, 34.0), &[vec2(100.0, 17.0)], |rng| rng.gen(), |on, ui, r| old::add(*on, ui, r), |on, ui, r| clicked(&add(ui, r, *on, false), 1));
        check(10, vec2(740.0, 30.0), &[vec2(100.0, 17.0)], |rng| rng.gen(), |on, ui, r| old::browser(*on, ui, r), |on, ui, r| clicked(&browser(ui, r, 1e3, *on, false), 1));
    }

    #[test]
    fn waves_as_before() {
        let aims: Vec<_> = (0..11).map(|x| vec2(x as f32 * 100.0 + 40.0, 24.0)).collect();
        let some = |rng: &mut StdRng| {
            let length = rng.gen_range(0.5..2000.0);
            let from = rng.gen_range(0.0..length);
            Whole { length, play: rng.gen_range(0.0..length), shows: Range { from, to: if rng.gen() { from + rng.gen_range(0.0..length) } else { 0.0 } }, chosen: chosen(rng, length) }
        };
        check(40, vec2(1100.0, 47.0), &aims, some, old::whole, |w, ui, r| {
            w.back(ui, r);
            clicked(&w.show(ui, r), 1)
        });

        let aims: Vec<_> = (0..11).flat_map(|x| [8.0, 80.0].map(|y| vec2(x as f32 * 100.0 + 40.0, y))).collect();
        let some = |rng: &mut StdRng| {
            let scale = [0.13, 0.7, 3.0, 8.0, 20.0, 72.0][rng.gen_range(0..6)];
            let shown = 1100.0 / scale;
            let length = rng.gen_range(0.3..1.5) * shown + 20.0;
            let from = rng.gen_range(-0.02..0.8) * length;
            let any = |rng: &mut StdRng| from + rng.gen_range(-0.2..1.2) * shown;
            let cues = (0..6).map(|n| {
                let start = any(rng);
                let hot = rng.gen();
                Cue { start, end: if hot && rng.gen() { start + rng.gen_range(0.1..0.5) * shown } else { 0.0 }, letter: if hot { b'A' + n } else { 0 }, color: if hot { Color32::from_rgb(200, 30, 90) } else { Color32::RED } }
            });
            let cues = cues.collect();
            let silent = (0..2).map(|_| any(rng)).map(|from| Range { from, to: from + 0.1 * shown }).collect();
            let at = any(rng).floor();
            let chosen = [Selection::None, Selection::Point(at), Selection::Range(at, at + (0.3 * shown).ceil())][rng.gen_range(0..3)];
            Wave { length, play: any(rng), from, scale, bar: rng.gen_range(-5..6), bpm: [124.0, 127.98, 90.5][rng.gen_range(0..3)], chosen, silent, cues, drop: rng.gen::<bool>().then(|| any(rng).round()) }
        };
        check(60, vec2(1100.0, 135.0), &aims, some, old::wave, |w, ui, r| {
            w.back(ui, r);
            clicked(&w.show(ui, r), wave::WAVE)
        });

        let aims = [17.0, 44.0, 71.0, 103.0].map(|x| vec2(x, 15.0));
        let some = |rng: &mut StdRng| Zoom { open: rng.gen_bool(0.7), closer: rng.gen(), farther: rng.gen() };
        check(20, vec2(116.0, 30.0), &aims, some, old::zoom, |z, ui, r| clicked(&z.show(ui, r, &Look::default()), zoom::FOLD));
    }
}
