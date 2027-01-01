//! The windows "Duplicated File Manager" and "Missing File Manager", from the C library (c/ui/managers.h).

use crate::c_controls::{area, with_mesh, Area, Paint, Point};
use crate::c_panel::{rect, show_in, Controls, Pictures, RawPanel};
use crate::theme::is_light;
use crate::gui::{Pos2, Rect, Vec2};
use crate::painter::Painter;
use crate::ui::Ui;

/// struct fx_text.
#[repr(C)]
#[derive(Clone, Copy)]
struct Text {
    text: *const u8,
    length: usize,
}

impl Text {
    fn new(s: &str) -> Text {
        Text { text: s.as_ptr(), length: s.len() }
    }
}

#[repr(C)]
struct RawDuplicates {
    tracks: u32,
    chosen: u32,
    waits: bool,
}

#[repr(C)]
struct RawMissing {
    tracks: u32,
    searches: bool,
    can_relocate: bool,
    can_delete: bool,
}

#[repr(C)]
struct RawTrack {
    id: u32,
    title: Text,
    artist: Text,
    album: Text,
    place: Text,
    chosen: bool,
}

extern "C" {
    fn duplicates_show(p: *mut RawPanel, r: Area, d: *const RawDuplicates) -> u32;
    fn duplicates_merge_show(p: *mut RawPanel, r: Area, chosen: bool) -> u32;
    fn duplicates_list(r: Area, merge: bool) -> Area;
    fn duplicates_heads_show(p: *mut RawPanel, r: Area, names: *const Text, widths: *const f32, count: u32);
    fn duplicates_path(p: *const Paint, at: Point, light: bool);
    fn missing_show(p: *mut RawPanel, r: Area, m: *const RawMissing) -> u32;
    fn missing_list(r: Area) -> Area;
    fn missing_width(p: *mut RawPanel, tracks: *const RawTrack, count: u32) -> f32;
    fn missing_heads_show(p: *mut RawPanel, r: Area);
    fn missing_rows_show(p: *mut RawPanel, r: Area, tracks: *const RawTrack, count: u32) -> u32;
}

// SAFETY, for all calls of C here: what they are given lives until they return.

// ---------------------------------------------------------------- duplicated files

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Duplicates {
    Delete,
    Merge,
    Ok,
    Cancel,
}

impl Duplicates {
    pub const ALL: [Duplicates; 4] = [Duplicates::Delete, Duplicates::Merge, Duplicates::Ok, Duplicates::Cancel];

    fn of(done: u32) -> Option<Duplicates> {
        Duplicates::ALL.get((done as usize).wrapping_sub(1)).copied()
    }

    /// Where its button is.
    pub fn place(self, controls: &Controls) -> Option<Rect> {
        controls.get(self as u32 + 1).map(|r| r.rect)
    }
}

/// `waits`: for another window.
pub fn duplicates(ui: &Ui, r: Rect, tracks: usize, chosen: usize, waits: bool) -> (Option<Duplicates>, Controls) {
    let raw = RawDuplicates { tracks: tracks as u32, chosen: chosen as u32, waits };
    let (done, controls) = show_in(ui, ui.id().with("duplicates"), r, &Pictures::default(), |p, r| unsafe { duplicates_show(p, r, &raw) });
    (Duplicates::of(done), controls)
}

/// The window that asks which one stays. `chosen`: one is.
pub fn merge(ui: &Ui, r: Rect, chosen: bool) -> (Option<Duplicates>, Controls) {
    let (done, controls) = show_in(ui, ui.id().with("duplicates_merge"), r, &Pictures::default(), |p, r| unsafe { duplicates_merge_show(p, r, chosen) });
    (Duplicates::of(done), controls)
}

/// Where the list of tracks goes in either window.
pub fn tracks_place(r: Rect, merge: bool) -> Rect {
    rect(unsafe { duplicates_list(area(r), merge) })
}

/// The columns with their widths.
pub fn heads(ui: &Ui, r: Rect, columns: &[(&str, f32)]) {
    let names: Vec<_> = columns.iter().map(|c| Text::new(c.0)).collect();
    let widths: Vec<_> = columns.iter().map(|c| c.1).collect();
    show_in(ui, ui.id().with("duplicates_heads"), r, &Pictures::default(), |p, r| unsafe { duplicates_heads_show(p, r, names.as_ptr(), widths.as_ptr(), names.len() as u32) });
}

/// That a track is in a playlist.
pub fn path(p: &Painter, at: Pos2) {
    p.mesh(with_mesh(p.ctx().pixels_per_point(), |p| unsafe { duplicates_path(&p, Point { x: at.x, y: at.y }, is_light()) }).0);
}

// ---------------------------------------------------------------- missing files

pub const MISSING: Vec2 = Vec2::new(602.0, 528.0);
pub const HEAD_HEIGHT: f32 = 27.0;
pub const ROW_HEIGHT: f32 = 25.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Missing {
    Auto,
    Relocate,
    Delete,
    Ok,
}

pub fn missing(ui: &Ui, r: Rect, tracks: usize, searches: bool, can_relocate: bool, can_delete: bool) -> Option<Missing> {
    let raw = RawMissing { tracks: tracks as u32, searches, can_relocate, can_delete };
    let done = show_in(ui, ui.id().with("missing"), r, &Pictures::default(), |p, r| unsafe { missing_show(p, r, &raw) }).0;
    [Missing::Auto, Missing::Relocate, Missing::Delete, Missing::Ok].get((done as usize).wrapping_sub(1)).copied()
}

pub fn missing_place(r: Rect) -> Rect {
    rect(unsafe { missing_list(area(r)) })
}

pub struct Track {
    /// Each has its own.
    pub id: u32,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub place: String,
    pub chosen: bool,
}

fn raw(tracks: &[Track]) -> Vec<RawTrack> {
    tracks.iter().map(|t| RawTrack { id: t.id, title: Text::new(&t.title), artist: Text::new(&t.artist), album: Text::new(&t.album), place: Text::new(&t.place), chosen: t.chosen }).collect()
}

/// How wide the list is with these, at least.
pub fn wide(ui: &Ui, tracks: &[Track]) -> f32 {
    let raw = raw(tracks);
    show_in(ui, ui.id().with("missing_wide"), Rect::ZERO, &Pictures::default(), |p, _| unsafe { missing_width(p, raw.as_ptr(), raw.len() as u32) }).0
}

pub fn missing_heads(ui: &Ui, r: Rect) {
    show_in(ui, ui.id().with("missing_heads"), r, &Pictures::default(), |p, r| unsafe { missing_heads_show(p, r) });
}

/// Returns the one that was clicked. The control of each is its `id`.
pub fn missing_rows(ui: &Ui, r: Rect, tracks: &[Track]) -> (Option<usize>, Controls) {
    let raw = raw(tracks);
    let (clicked, controls) = show_in(ui, ui.id().with("missing_rows"), r, &Pictures::default(), |p, r| unsafe { missing_rows_show(p, r, raw.as_ptr(), raw.len() as u32) });
    ((clicked as usize).checked_sub(1), controls)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_deck_side::tests::compare;
    use crate::c_text::Texts;
    use crate::theme::*;
    use crate::ui_feel::{face_if, hover_fill};
    use crate::gui::old::Shape;
    use crate::gui::{pos2, vec2, Align2, Stroke};
    use crate::gui::Sense;
    use rand::Rng;

    fn sense(on: bool) -> Sense {
        if on { Sense::click() } else { Sense::hover() }
    }

    fn sharp(ui: &Ui) {
        ui.ctx().tessellation_options_mut(|o| o.coarse_tessellation_culling = false);
    }

    fn old_button(ui: &Ui, r: Rect, label: &str, enabled: bool) -> bool {
        let resp = crate::c_react::at(ui, r, ui.id().with(label), sense(enabled));
        let p = ui.painter();
        p.rect_filled(r, 2.0, gy(0x141414));
        p.rect_filled(r.shrink(1.0), 1.5, face_if(&resp, enabled, gy(0x3C3C3C), gy(0x4A4A4A), gy(0x2E2E2E)));
        p.write(r.center(), Align2::CENTER_CENTER, label, rb(13.0), if enabled { gy(0xC8C8C8) } else { gy(0x787878) });
        resp.clicked()
    }

    /// (tracks, chosen, waits or in the window to merge)
    type Many = (usize, usize, bool);

    fn old_duplicates(s: &Many, ui: &mut Ui, r: Rect) -> Option<Duplicates> {
        sharp(ui);
        let p = ui.painter().clone();
        p.rect_filled(r, 0.0, gy(0x191919));
        p.rect_filled(Rect::from_min_max(r.min + vec2(20.0, 20.0), r.max - vec2(20.0, 80.0)), 0.0, BG);
        p.write(pos2(r.min.x + 20.0, r.max.y - 61.0), Align2::LEFT_CENTER, format!("{} Track{}", s.0, if s.0 == 1 { "" } else { "s" }), rb(16.0), WHITE.c());
        let y = r.max.y - 42.0;
        let mut done = None;
        for (x, w, name, on, what) in [(r.min.x + 20.0, 80.0, "Delete", s.1 > 0, Duplicates::Delete), (r.min.x + 120.0, 200.0, "Merge Duplicate Files", s.1 > 1, Duplicates::Merge), (r.max.x - 100.0, 80.0, "OK", true, Duplicates::Ok)] {
            if old_button(ui, Rect::from_min_size(pos2(x, y), vec2(w, 32.0)), name, on && !s.2) {
                done = Some(what);
            }
        }
        done
    }

    fn old_merge(s: &Many, ui: &mut Ui, r: Rect) -> Option<Duplicates> {
        sharp(ui);
        let p = ui.painter().clone();
        p.rect_filled(r, 0.0, gy(0x191919));
        p.rect_filled(Rect::from_min_max(r.min + vec2(20.0, 80.0), r.max - vec2(20.0, 80.0)), 0.0, BG);
        let x = r.center().x;
        p.write(pos2(x, r.min.y + 30.0), Align2::CENTER_CENTER, "Selected files will be merged.", rb(16.0), WHITE.c());
        p.write(pos2(x, r.min.y + 50.0), Align2::CENTER_CENTER, "Please select a representative file as the merge destination.", rb(16.0), WHITE.c());
        let mut done = None;
        for (x, name, on, what) in [(x - 90.0, "Cancel", true, Duplicates::Cancel), (x + 10.0, "Merge", s.2, Duplicates::Merge)] {
            if old_button(ui, Rect::from_min_size(pos2(x, r.max.y - 70.0), vec2(80.0, 32.0)), name, on) {
                done = Some(what);
            }
        }
        done
    }

    #[test]
    fn duplicates_as_before() {
        let size = vec2(830.0, 600.0);
        let make = |rng: &mut rand::rngs::StdRng| (rng.gen_range(0..4), rng.gen_range(0..4), rng.gen_bool(0.3));
        let aims = [vec2(60.0, 575.0), vec2(200.0, 575.0), vec2(770.0, 575.0)];
        let all: Vec<_> = (0..40).flat_map(|seed| compare(seed, size, &aims, make, old_duplicates, |s, ui, r| duplicates(ui, r, s.0, s.1, s.2).0)).collect();
        assert!(Duplicates::ALL[..3].iter().all(|d| all.contains(&Some(*d))));
        let aims = [vec2(370.0, 545.0), vec2(460.0, 545.0)];
        let all: Vec<_> = (0..40).flat_map(|seed| compare(seed, size, &aims, make, old_merge, |s, ui, r| merge(ui, r, s.2).0)).collect();
        assert!([Duplicates::Cancel, Duplicates::Merge].iter().all(|d| all.contains(&Some(*d))));
    }

    fn old_heads(s: &[f32; 4], ui: &mut Ui, r: Rect) {
        sharp(ui);
        let p = ui.painter();
        p.rect_filled(r, 0.0, gy(0x1A1A1A));
        let mut x = r.min.x;
        for (i, w) in s.iter().enumerate() {
            if i > 0 {
                p.rect_filled(Rect::from_min_max(pos2(x - 1.0, r.min.y), pos2(x, r.max.y)), 0.0, BG);
            }
            p.write(pos2(x + 6.0, r.center().y), Align2::LEFT_CENTER, ["", "Track Title", "Artist", "Location"][i], rb(11.5), DIM.c());
            x += w;
        }
        p.rect_filled(Rect::from_min_max(pos2(x - 1.0, r.min.y), pos2(x, r.max.y)), 0.0, BG);
        // The mark of the paths.
        let o = r.max - vec2(35.0, 20.0);
        for pts in [[(5.092, 0.0), (10.0, 5.998), (7.817, 5.998), (5.089, 2.79), (2.367, 5.998), (0.0, 5.998)], [(4.908, 16.0), (0.0, 10.001), (2.183, 10.001), (4.911, 13.21), (7.633, 10.001), (10.0, 10.001)]] {
            p.add(Shape::convex_polygon(pts.map(|(x, y)| o + vec2(x, y)).to_vec(), gy(0x646464), Stroke::NONE));
        }
    }

    #[test]
    fn heads_as_before() {
        for seed in 0..20 {
            compare(seed, vec2(900.0, 22.0), &[vec2(5.0, 5.0)], |rng| std::array::from_fn(|n| if n == 0 { 20.0 } else { rng.gen_range(90..260) as f32 }), old_heads, |s, ui, r| {
                heads(ui, r, &[("", s[0]), ("Track Title", s[1]), ("Artist", s[2]), ("Location", s[3])]);
                path(ui.painter(), r.max - vec2(30.0, 12.0));
            });
        }
    }

    const FONT: f32 = 14.0;

    /// (tracks, searches, one is chosen, some are)
    type Few = (usize, bool, bool, bool);

    fn old_missing(s: &Few, ui: &mut Ui, r: Rect) -> Option<Missing> {
        sharp(ui);
        let p = ui.painter().clone();
        p.rect_filled(r, 0.0, gy(0x191919));
        p.rect_filled(Rect::from_min_max(r.min + vec2(4.0, 4.5), pos2(r.max.x - 4.0, r.min.y + 453.5)), 0.0, BG);
        p.write(pos2(r.max.x - 15.5, r.min.y + 473.0), Align2::RIGHT_CENTER, format!("{} Track{}", s.0, if s.0 == 1 { "" } else { "s" }), rb(FONT), gy(0xC8C8C8));
        if s.1 {
            p.write(pos2(r.min.x + 15.0, r.min.y + 473.0), Align2::LEFT_CENTER, "Searching…", rb(FONT), DIM.c());
        }
        let mut done = None;
        for (x, label, enabled, what) in [(14.0, "Auto Relocate", s.0 > 0 && !s.1, Missing::Auto), (138.0, "Relocate", s.2, Missing::Relocate), (262.0, "Delete", s.3, Missing::Delete), (474.0, "OK", true, Missing::Ok)] {
            let br = Rect::from_min_size(r.min + vec2(x, 488.0), vec2(110.0, 30.0));
            let resp = crate::c_react::at(ui, br, ui.id().with(label), sense(enabled));
            p.rect_filled(br, 2.0, gy(0x000000));
            let face = |a, b| face_if(&resp, enabled, gy(a), gy(b), gy(0x2E2E2E));
            crate::ui_kit::vgrad_rect(&p, br.shrink(0.5), face(0x474747, 0x525252), face(0x3D3D3D, 0x484848));
            p.write(br.center(), Align2::CENTER_CENTER, label, rb(FONT), if enabled { gy(0xC8C8C8) } else { gy(0x787878) });
            if resp.clicked() {
                done = Some(what);
            }
        }
        done
    }

    #[test]
    fn missing_as_before() {
        let aims = [69.0, 193.0, 317.0, 529.0].map(|x| vec2(x, 503.0));
        let all: Vec<_> = (0..40).flat_map(|seed| compare(seed, MISSING, &aims, |rng| (rng.gen_range(0..3), rng.gen_bool(0.3), rng.gen_bool(0.8), rng.gen_bool(0.8)), old_missing, |s, ui, r| missing(ui, r, s.0, s.1, s.2, s.3))).collect();
        assert!([Missing::Auto, Missing::Relocate, Missing::Delete, Missing::Ok].iter().all(|d| all.contains(&Some(*d))));
    }

    /// Which are chosen.
    type Rows = [bool; 4];
    const TEXTS: [&str; 4] = ["Night Drive", "recordbox", "", "/music/demo/night.mp3"];

    fn old_rows(s: &Rows, ui: &mut Ui, r: Rect) -> Option<usize> {
        sharp(ui);
        let p = ui.painter().clone();
        p.rect_filled(r, 0.0, BG);
        let mut done = None;
        for (i, on) in s.iter().enumerate() {
            let rr = Rect::from_min_size(r.min + vec2(0.0, 25.0 * i as f32), vec2(r.width(), 25.0));
            let resp = crate::c_react::at(ui, rr, ui.id().with(i), Sense::click());
            let _dark = dark_scope(*on);
            if *on {
                p.rect_filled(Rect::from_min_max(pos2(rr.min.x, rr.min.y + 0.5), rr.max), 0.0, ROW_SEL);
            } else if let Some(c) = hover_fill(&resp, BG1) {
                p.rect_filled(rr, 0.0, c);
            }
            for (k, v) in TEXTS.iter().enumerate() {
                let x = rr.min.x + 120.0 * k as f32;
                if k > 0 && *on {
                    p.rect_filled(Rect::from_min_max(pos2(x - 1.0, rr.min.y), pos2(x, rr.max.y)), 0.0, hex(0x1F3A52));
                }
                p.write(pos2(x + 5.0, rr.center().y), Align2::LEFT_CENTER, *v, rb(FONT), WHITE.c());
            }
            if resp.clicked() {
                done = Some(i);
            }
        }
        done
    }

    fn new_rows(s: &Rows, ui: &mut Ui, r: Rect) -> Option<usize> {
        ui.painter().rect_filled(r, 0.0, BG);
        let tracks: Vec<_> = s.iter().enumerate().map(|(n, on)| Track { id: 70 + n as u32, title: TEXTS[0].into(), artist: TEXTS[1].into(), album: TEXTS[2].into(), place: TEXTS[3].into(), chosen: *on }).collect();
        missing_rows(ui, r, &tracks).0
    }

    #[test]
    fn rows_as_before() {
        let aims = [0, 1, 2, 3].map(|n| vec2(200.0, 12.0 + 25.0 * n as f32));
        let all: Vec<_> = (0..40).flat_map(|seed| compare(seed, vec2(700.0, 100.0), &aims, |rng| std::array::from_fn(|_| rng.gen_bool(0.3)), old_rows, new_rows)).collect();
        assert!((0..4).all(|n| all.contains(&Some(n))));
    }
}
