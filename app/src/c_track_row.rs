//! A row of the list of tracks and of the lists of duplicates, from the C library (c/ui/track_row.h). Here is what each
//! column shows. The waveform of the Preview column is drawn in it by ui_browser.rs.

use crate::wake::Again as _;
use crate::input::Seen as _;
use crate::app::{App, Col};
use crate::c_controls::{area, Area, Point};
use crate::c_panel::{show_in, Pictures, RawPanel};
use crate::model::Track;
use crate::theme::label_color;
use crate::ui_browser::list_font;
use crate::ui_library_ext::col_text;
use crate::gui::{Color32, Pos2, Rect, TextureId};
use crate::ui::Ui;

#[cfg(test)]
mod old;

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

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq)]
#[allow(dead_code)]
enum Kind {
    /// The program draws in it.
    Nothing,
    Text,
    /// A text at its right.
    Number,
    /// The place in the playlist.
    Order,
    /// A key that goes with that of the deck.
    Fits,
    Status,
    Artwork,
    Stars,
    Color,
}

#[repr(C)]
struct RawCell {
    kind: Kind,
    width: f32,
    text: RawText,
    tip: RawText,
}

/// The signs in its status show only one of these.
#[repr(u32)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[allow(dead_code)]
enum State {
    #[default]
    AtRest,
    Unsupported,
    Missing,
    Loaded,
    LoadedDeck,
    Analyzing,
    Tagged,
    Cued,
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Analysis {
    #[default]
    NotKnown,
    Not,
    Done,
    Locked,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct Status {
    state: State,
    analysis: Analysis,
    /// From 1.
    deck: u32,
    /// While it is analyzed.
    progress: f32,
    turn: f32,
    edited: bool,
    stem: bool,
    /// 1: played once, 2: a loop.
    sampler: u32,
}

#[repr(C)]
struct RawRow {
    cells: *const RawCell,
    count: u32,
    status: Status,
    ground: Color32,
    odd: bool,
    edge: bool,
    lines: bool,
    missing: bool,
    font: u32,
    size: f32,
    tips: bool,
    picture: u32,
    tint: Color32,
    no_artwork: bool,
    whole: bool,
    button: bool,
    plays: bool,
    stars: u32,
    color: Color32,
}

extern "C" {
    fn track_row_show(p: *mut RawPanel, r: Area, t: *const RawRow);
    fn track_stars_at(cell: Area, x: f32) -> u32;
    fn track_button_at(cell: Area, at: Point) -> bool;
}

#[derive(Clone, Debug)]
struct Cell {
    kind: Kind,
    width: f32,
    text: String,
    tip: String,
}

#[derive(Clone, Debug)]
struct TrackRow {
    cells: Vec<Cell>,
    status: Status,
    ground: Color32,
    /// Every other one is lighter.
    odd: bool,
    /// It is loaded, and shows that.
    edge: bool,
    /// Between the columns.
    lines: bool,
    missing: bool,
    bold: bool,
    size: f32,
    tips: bool,
    /// Its artwork, and what colours that.
    picture: Option<(TextureId, Color32)>,
    no_artwork: bool,
    /// All of the artwork shows, otherwise its upper part.
    whole: bool,
    /// The one to listen to the track shows with the mouse there, and it plays.
    button: bool,
    plays: bool,
    stars: u32,
    color: Color32,
}

impl TrackRow {
    fn show(&self, ui: &Ui, salt: impl std::hash::Hash, r: Rect) {
        let cells: Vec<RawCell> = self.cells.iter().map(|c| RawCell { kind: c.kind, width: c.width, text: (&c.text).into(), tip: (&c.tip).into() }).collect();
        let mut pictures = Pictures::default();
        let raw = RawRow {
            cells: cells.as_ptr(),
            count: cells.len() as u32,
            status: self.status,
            ground: self.ground,
            odd: self.odd,
            edge: self.edge,
            lines: self.lines,
            missing: self.missing,
            font: self.bold as u32,
            size: self.size,
            tips: self.tips,
            picture: pictures.add(self.picture.map(|p| p.0)),
            tint: self.picture.map_or(Color32::WHITE, |p| p.1),
            no_artwork: self.no_artwork,
            whole: self.whole,
            button: self.button,
            plays: self.plays,
            stars: self.stars,
            color: self.color,
        };
        show_in(ui, ui.id().with(("track_row", salt)), r, &pictures, |p, r| unsafe { track_row_show(p, r, &raw) });
    }
}

fn status(app: &mut App, t: &Track) -> Status {
    let edited = crate::ui_edit::edited_set(app).contains(&t.id);
    app.track_types_ready();
    let deck = (0..app.deck_count()).find(|&n| app.deck_of(n).track == Some(t.id));
    // The state shows a single sign, in this order: a loaded track with cues shows CUE again when it is ejected.
    let state = if t.analyzed == 2 {
        State::Unsupported
    } else if t.missing {
        State::Missing
    } else if deck.is_some() {
        if app.performance() { State::LoadedDeck } else { State::Loaded }
    } else if t.analyzed == 3 {
        State::Analyzing
    } else if app.ext.tag_set.contains(&t.id) {
        State::Tagged
    } else if app.cue_counts.get(&t.id).is_some_and(|(hot, memory)| hot + memory > 0) {
        State::Cued
    } else {
        State::AtRest
    };
    let (mut progress, mut turn) = (0.0, 0.0);
    if state == State::Analyzing {
        let total = app.analysis_total.max(1) as f32;
        let pending = app.pool.pending.load(std::sync::atomic::Ordering::Relaxed) as f32;
        progress = ((total - pending) / total).clamp(0.0, 1.0);
        turn = (app.ctx.seen(|i| i.time) * 4.0 % std::f64::consts::TAU) as f32;
        app.ctx.again();
    }
    let analysis = match t.analyzed {
        3 if t.grid_locked && state != State::Analyzing => Analysis::NotKnown,
        _ if t.grid_locked => Analysis::Locked,
        1 => Analysis::Done,
        0 => Analysis::Not,
        _ => Analysis::NotKnown,
    };
    Status {
        state,
        analysis,
        deck: deck.map_or(0, |d| d as u32 + 1),
        progress,
        turn,
        edited,
        stem: edited && crate::stem_export::is_stem_track(app, t.id),
        sampler: app.cue_tools.cached_type(t.id).filter(|t| *t <= 2).unwrap_or(0).into(),
    }
}

fn cell(app: &App, c: Col, width: f32, t: &Track, row: usize) -> Cell {
    let mut tip = String::new();
    let kind = match c {
        Col::Num => Kind::Order,
        Col::Status => Kind::Status,
        Col::Preview => Kind::Nothing,
        Col::Artwork => Kind::Artwork,
        Col::Rating => Kind::Stars,
        Col::Color => Kind::Color,
        Col::Key => {
            if app.prefs.tooltips {
                tip = crate::key_nn_app::key_tip(app, t).unwrap_or_default();
            }
            if !app.ext.in_sub && app.traffic_now.contains(&t.key) { Kind::Fits } else { Kind::Text }
        }
        _ if c.right_aligned() => Kind::Number,
        _ => Kind::Text,
    };
    let text = match c {
        // The place in the playlist, however it is sorted.
        Col::Num => app.ext.list_num.get(row).copied().unwrap_or(row + 1).to_string(),
        _ => col_text(app, t, c).unwrap_or_default(),
    };
    Cell { kind, width, text, tip }
}

/// The columns with their widths, and how the row looks.
pub struct Look<'a> {
    pub columns: &'a [(Col, f32)],
    pub ground: Color32,
    /// It is loaded, and shows that.
    pub edge: bool,
    /// Between the columns.
    pub lines: bool,
    /// The artwork has a button to listen to the track.
    pub button: bool,
}

/// The row with this number, from 0, of a list.
pub fn show(app: &mut App, ui: &mut Ui, r: Rect, t: &Track, row: usize, look: &Look) {
    let has = |c| look.columns.iter().any(|x| x.0 == c);
    let picture = if has(Col::Artwork) { crate::ui_feel::list_artwork(app, &t.artwork).map(|p| (p.id(), crate::ui_feel::art_tint(&t.artwork))) } else { None };
    let new = TrackRow {
        cells: look.columns.iter().map(|(c, width)| cell(app, *c, *width, t, row)).collect(),
        status: if has(Col::Status) { status(app, t) } else { Status::default() },
        ground: look.ground,
        odd: row % 2 == 1,
        edge: look.edge,
        lines: look.lines,
        missing: t.missing,
        bold: app.prefs.browse_bold,
        size: list_font(app).size,
        tips: app.prefs.tooltips,
        picture,
        no_artwork: t.artwork.is_empty(),
        whole: app.prefs.artwork_full,
        button: look.button,
        plays: app.preview_status().map(|s| s.0) == Some(t.id),
        stars: t.rating.into(),
        color: if t.color > 0 { label_color(t.color) } else { Color32::TRANSPARENT },
    };
    new.show(ui, t.id, r);
    if let Some(cell) = place(look.columns, r, Col::Preview) {
        let wave = app.previews.get(&t.id).cloned();
        crate::ui_browser::preview_cell(app, ui, t, cell, row, wave.as_ref());
    }
}

/// Where a column is in the row `r`.
pub fn place(columns: &[(Col, f32)], r: Rect, c: Col) -> Option<Rect> {
    cells(columns, r).find(|x| x.0 == c).map(|x| x.1)
}

/// The column at `x`, and its place.
pub fn at(columns: &[(Col, f32)], r: Rect, x: f32) -> Option<(Col, Rect)> {
    cells(columns, r).find(|c| x >= c.1.min.x && x < c.1.max.x)
}

fn cells(columns: &[(Col, f32)], r: Rect) -> impl Iterator<Item = (Col, Rect)> + '_ {
    columns.iter().scan(r.min.x, move |x, (c, width)| {
        let from = *x;
        *x += width;
        Some((*c, Rect { min: Pos2::new(from, r.min.y), max: Pos2::new(*x, r.max.y) }))
    })
}

/// How many stars a click at `x` gives.
pub fn stars_at(cell: Rect, x: f32) -> u8 {
    unsafe { track_stars_at(area(cell), x) as u8 }
}

/// Whether the button to listen to the track is there.
pub fn button_at(cell: Rect, at: Pos2) -> bool {
    unsafe { track_button_at(area(cell), Point { x: at.x, y: at.y }) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_deck_side::tests::compare_in;
    use crate::theme::{BG1, BG2, ROW_SEL};
    use crate::gui::{pos2, vec2, Vec2};
    use rand::rngs::StdRng;
    use rand::Rng;

    #[test]
    fn as_before() {
        const STATES: [State; 8] = [State::AtRest, State::Unsupported, State::Missing, State::Loaded, State::LoadedDeck, State::Analyzing, State::Tagged, State::Cued];
        const ANALYSES: [Analysis; 4] = [Analysis::NotKnown, Analysis::Not, Analysis::Done, Analysis::Locked];
        // (Button, whole artwork and picture; the signs show only one state each.)
        let some = |rng: &mut StdRng| {
            let mut c = |kind, width: f32, all: &[&str]| Cell { kind, width, text: all[rng.gen_range(0..all.len())].into(), tip: String::new() };
            let cells = vec![
                c(Kind::Status, 60.0, &[""]),
                c(Kind::Order, 40.0, &["1", "24"]),
                c(Kind::Artwork, 80.0, &[""]),
                c(Kind::Text, 128.0, &["Warehouse", "Night Drive", "Äther", ""]),
                c(Kind::Number, 80.0, &["128.00", "99.50", ""]),
                c(Kind::Stars, 90.0, &[""]),
                c(Kind::Fits, 60.0, &["Am", "8A"]),
                c(Kind::Color, 50.0, &[""]),
                c(Kind::Text, 90.0, &["Dub", "House"]),
            ];
            TrackRow {
                cells,
                status: Status {
                    state: STATES[rng.gen_range(0..8)],
                    analysis: ANALYSES[rng.gen_range(0..4)],
                    deck: rng.gen_range(1..5),
                    progress: rng.gen_range(0.0..1.0),
                    turn: rng.gen_range(0.0..6.0),
                    edited: rng.gen(),
                    stem: false,
                    sampler: rng.gen_range(0..3),
                },
                ground: [BG1.c(), BG2.c(), ROW_SEL.c()][rng.gen_range(0..3)],
                odd: rng.gen(),
                edge: rng.gen(),
                lines: rng.gen(),
                missing: rng.gen_bool(0.2),
                bold: rng.gen_bool(0.3),
                size: 10.5 + rng.gen_range(0..2) as f32,
                tips: false,
                picture: rng.gen_bool(0.5).then(|| (TextureId(rng.gen_range(5..9)), Color32::from_white_alpha(200))),
                no_artwork: rng.gen(),
                whole: rng.gen(),
                button: rng.gen(),
                plays: rng.gen(),
                stars: rng.gen_range(0..6),
                color: [Color32::TRANSPARENT, label_color(3)][rng.gen_range(0..2)],
            }
        };
        let aims: Vec<Vec2> = [30.0, 112.0, 150.0, 300.0].map(|x| vec2(x, 10.0)).into();
        for seed in 0..120 {
            let height = [15.0, 21.5, 34.0][seed as usize % 3];
            compare_in(seed, vec2(700.0, height), &aims, true, some, |t, ui, r| old::row(t, ui, r), |t, ui, r| t.show(ui, "x", r));
        }
    }

    #[test]
    fn places() {
        let columns = [(Col::Status, 60.0), (Col::Rating, 90.0), (Col::Title, 100.0)];
        let r = Rect::from_min_max(pos2(10.0, 20.0), pos2(400.0, 35.0));
        let (c, cell) = at(&columns, r, 75.0).unwrap();
        assert_eq!((c, cell), (Col::Rating, Rect::from_min_max(pos2(70.0, 20.0), pos2(160.0, 35.0))));
        assert_eq!(place(&columns, r, Col::Rating), Some(cell));
        assert_eq!((place(&columns, r, Col::Bpm), at(&columns, r, 300.0)), (None, None));
        assert_eq!([71.0, 77.0, 100.0, 150.0, 159.0].map(|x| stars_at(cell, x)), [0, 1, 2, 5, 5]);
        assert!(button_at(cell, pos2(80.0, 27.0)) && !button_at(cell, pos2(100.0, 27.0)));
    }
}
