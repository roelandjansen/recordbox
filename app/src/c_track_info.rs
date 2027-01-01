//! The Information window with its page Summary, and the Playlist Palette, from the C library (c/ui/track_info.h).

use crate::c_controls::{area, Area};
use crate::c_panel::{rect, show_in, Controls, Pictures, RawPanel};
use crate::gui::{Rect, TextureId};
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
struct RawSummary {
    picture: u32,
    texts: [Text; 3],
    typing: u32,
    rows: [Text; 8],
    tracks: u32,
}

#[repr(C)]
struct RawSlot {
    used: bool,
    name: Text,
    tracks: u32,
    shown: bool,
}

#[repr(C)]
struct RawPalette {
    slots: [RawSlot; SLOTS],
    takes: bool,
    tips: bool,
}

extern "C" {
    fn track_info_show(p: *mut RawPanel, r: Area, tab: u32, tips: bool) -> u32;
    fn track_summary_width(p: *mut RawPanel, s: *const RawSummary) -> f32;
    fn track_summary_text(r: Area, which: u32) -> Area;
    fn track_summary_show(p: *mut RawPanel, r: Area, s: *const RawSummary) -> u32;
    fn palette_place(r: Area, slot: u32) -> Area;
    fn palette_show(p: *mut RawPanel, r: Area, a: *const RawPalette) -> u32;
}

// SAFETY, for all calls of C here: what they are given lives until they return.

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Clicked {
    Tab(u8),
    Reload,
}

/// The ground of the window, its tabs, and the mark to read the tags again.
pub fn window(ui: &Ui, r: Rect, tab: u8, tips: bool) -> Option<Clicked> {
    match show_in(ui, ui.id().with("track_info"), r, &Pictures::default(), |p, r| unsafe { track_info_show(p, r, tab.into(), tips) }).0 {
        0 => None,
        4 => Some(Clicked::Reload),
        n => Some(Clicked::Tab(n as u8 - 1)),
    }
}

pub struct Summary {
    pub picture: Option<TextureId>,
    /// Title, artist and album, and which is typed.
    pub texts: [String; 3],
    pub typing: Option<usize>,
    pub rows: [String; 8],
    pub tracks: usize,
}

impl Summary {
    fn raw(&self, picture: u32) -> RawSummary {
        RawSummary { picture, texts: std::array::from_fn(|n| Text::new(&self.texts[n])), typing: self.typing.map_or(0, |n| n as u32 + 1), rows: std::array::from_fn(|n| Text::new(&self.rows[n])), tracks: self.tracks as u32 }
    }

    /// How wide its contents are, at least.
    pub fn width(&self, ui: &Ui) -> f32 {
        let raw = self.raw(0);
        show_in(ui, ui.id().with("summary_width"), Rect::ZERO, &Pictures::default(), |p, _| unsafe { track_summary_width(p, &raw) }).0
    }

    /// Returns the text that was clicked.
    pub fn show(&self, ui: &Ui, r: Rect) -> Option<usize> {
        let mut pictures = Pictures::default();
        let raw = self.raw(pictures.add(self.picture));
        let clicked = show_in(ui, ui.id().with("summary"), r, &pictures, |p, r| unsafe { track_summary_show(p, r, &raw) }).0;
        (clicked as usize).checked_sub(1)
    }
}

/// Where one of the texts is typed.
pub fn text_place(r: Rect, which: usize) -> Rect {
    rect(unsafe { track_summary_text(area(r), which as u32) })
}

pub const SLOTS: usize = 4;

#[derive(Default)]
pub struct Slot {
    /// Of its playlist.
    pub name: Option<String>,
    pub tracks: usize,
    /// In the list.
    pub shown: bool,
}

pub fn slot_place(r: Rect, slot: usize) -> Rect {
    rect(unsafe { palette_place(area(r), slot as u32) })
}

/// `takes`: a playlist is dragged, which the slot under the mouse takes. Returns the slot that was clicked; the control of
/// each is its number.
pub fn palette(ui: &Ui, r: Rect, slots: &[Slot; SLOTS], takes: bool, tips: bool) -> (Option<usize>, Controls) {
    let raw = RawPalette {
        slots: std::array::from_fn(|n| RawSlot { used: slots[n].name.is_some(), name: Text::new(slots[n].name.as_deref().unwrap_or("")), tracks: slots[n].tracks as u32, shown: slots[n].shown }),
        takes,
        tips,
    };
    let (clicked, controls) = show_in(ui, ui.id().with("palette"), r, &Pictures::default(), |p, r| unsafe { palette_show(p, r, &raw) });
    ((clicked as usize).checked_sub(1), controls)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_deck_side::tests::compare;
    use crate::c_text::Texts;
    use crate::c_tip::Tips;
    use crate::theme::*;
    use crate::ui_feel::hl;
    use egui::StrokeKind;
    use crate::gui::{pos2, vec2, Align2, Stroke, Vec2};
    use crate::gui::{FontId, Sense};
    use rand::Rng;

    fn sharp(ui: &Ui) {
        ui.ctx().tessellation_options_mut(|o| o.coarse_tessellation_culling = false);
    }

    fn old_window(tab: &u8, ui: &mut Ui, r: Rect) -> Option<Clicked> {
        sharp(ui);
        let p = ui.painter().clone();
        p.rect_filled(r, 0.0, BG2);
        let (x0, gap) = (r.min.x + 13.5, 3.75);
        let w = (r.max.x - 37.0 - x0 - 2.0 * gap) / 3.0;
        let mut done = None;
        for (i, name) in ["Summary", "Info", "Artwork"].iter().enumerate() {
            let on = *tab == i as u8;
            let rr = Rect::from_min_size(pos2(x0 + i as f32 * (w + gap), r.min.y + 8.5), vec2(w, 21.0));
            let resp = crate::c_react::at(ui, rr, ui.id().with(i), Sense::click());
            p.rect_filled(rr, 0.0, if on { BLUE.c() } else { hl(&resp, gy(0x323232), gy(0x3A3A3A)) });
            p.write(rr.center(), Align2::CENTER_CENTER, *name, rb(14.25), if on { hex(0x00021E) } else { DIM.c() });
            if resp.clicked() {
                done = Some(Clicked::Tab(i as u8));
            }
        }
        let rc = pos2(r.max.x - 17.0, r.min.y + 19.0);
        let resp = crate::c_react::at(ui, Rect::from_center_size(rc, vec2(18.0, 20.0)), ui.id().with("reload"), Sense::click());
        crate::icons_src::refresh(&p, rc, hl(&resp, gy(0xDCDCDC), WHITE.c()));
        if resp.tip("Reload Tags").clicked() {
            done = Some(Clicked::Reload);
        }
        done
    }

    #[test]
    fn window_as_before() {
        let aims = [80.0, 200.0, 330.0, 428.0].map(|x| vec2(x, 19.0));
        let all: Vec<_> = (0..40).flat_map(|seed| compare(seed, vec2(445.0, 300.0), &aims, |rng| rng.gen_range(0..3u8), old_window, |s, ui, r| window(ui, r, *s, true))).collect();
        assert!([Clicked::Tab(0), Clicked::Tab(1), Clicked::Tab(2), Clicked::Reload].iter().all(|c| all.contains(&Some(*c))));
    }

    /// (tracks, which is typed)
    type State = (usize, Option<usize>);
    const TEXTS: [&str; 3] = ["Night Drive", "", "Demo Tracks"];
    const ROWS: [(&str, &str); 8] = [("Time", "00:47"), ("File Type", "MP3 File"), ("Size", "1.1 MB"), ("Date Created", "27/12/2026"), ("Sample Rate", ""), ("Bitrate", "320 kbps"), ("DJ Play Count", "3"), ("Location", "/music/demo.mp3")];

    fn old_summary(s: &State, ui: &mut Ui, r: Rect) -> Option<usize> {
        sharp(ui);
        let p = ui.painter().clone();
        let (l, t) = (r.min.x - 3.0, r.min.y - 34.0);
        let label = gy(0x878787);
        let mut done = None;
        let ar = Rect::from_min_size(pos2(l + 9.5, t + 42.0), vec2(111.0, 111.0));
        p.rect_filled(ar, 0.0, gy(0x101010));
        p.circle_filled(ar.center(), 48.5, gy(0x1E1E1E));
        p.circle_filled(ar.center(), 14.0, gy(0x101010));
        p.rect_stroke(ar, 0.0, Stroke::new(1.0_f32, gy(0x4C4C4C)), StrokeKind::Inside);
        let vx = l + 174.0;
        for (i, name) in ["Track Title", "Artist", "Album"].into_iter().enumerate() {
            let y = t + 49.5 + 39.0 * i as f32;
            p.write(pos2(vx, y), Align2::LEFT_CENTER, name, rb(11.5), label);
            let vr = Rect::from_min_max(pos2(vx, y + 8.5), pos2(r.max.x, y + 27.0));
            if s.1 != Some(i) {
                let resp = crate::c_react::at(ui, vr, ui.id().with(i), if s.0 > 0 { Sense::click() } else { Sense::hover() });
                p.write(vr.left_center(), Align2::LEFT_CENTER, TEXTS[i], rb(13.5), WHITE.c());
                if resp.clicked() {
                    done = Some(i);
                }
            }
            if i < 2 {
                p.rect_filled(Rect::from_min_max(pos2(vx, y + 29.0), pos2(r.max.x, y + 30.0)), 0.0, gy(0x313131));
            }
        }
        for (i, (name, value)) in ROWS.iter().enumerate() {
            let y = r.min.y + 134.0 + 24.0 * i as f32;
            p.rect_filled(Rect::from_min_max(pos2(l + 9.5, y), pos2(r.max.x, y + 1.0)), 0.0, gy(0x313131));
            p.rect_filled(Rect::from_min_max(pos2(vx - 4.5, y + 3.5), pos2(vx - 3.5, y + 21.5)), 0.0, gy(0x313131));
            p.write(pos2(l + 9.5, y + 14.0), Align2::LEFT_CENTER, *name, rb(12.5), label);
            p.write(pos2(vx, y + 14.0), Align2::LEFT_CENTER, *value, rb(14.0), WHITE.c());
        }
        let y = r.min.y + 134.0 + 24.0 * 8.0;
        p.rect_filled(Rect::from_min_max(pos2(l + 9.5, y), pos2(r.max.x, y + 1.0)), 0.0, gy(0x313131));
        if s.0 > 1 {
            p.write(pos2(l + 9.5, y + 14.0), Align2::LEFT_CENTER, format!("{} tracks selected", s.0), rb(11.0), DIM.c());
        }
        done
    }

    #[test]
    fn summary_as_before() {
        let aims: Vec<Vec2> = [33.0, 72.0, 111.0].map(|y| vec2(250.0, y)).to_vec();
        let show = |s: &State, ui: &mut Ui, r: Rect| Summary { picture: None, texts: TEXTS.map(Into::into), typing: s.1, rows: ROWS.map(|r| r.1.into()), tracks: s.0 }.show(ui, r);
        let all: Vec<_> = (0..40).flat_map(|seed| compare(seed, vec2(442.0, 360.0), &aims, |rng| (rng.gen_range(0..4), rng.gen_bool(0.3).then(|| rng.gen_range(0..3))), old_summary, show)).collect();
        assert!((0..3).all(|n| all.contains(&Some(n))));
    }

    /// (which have a playlist, the one in the list, one is dragged)
    type Slots = ([bool; SLOTS], usize, bool);

    fn old_palette(s: &Slots, ui: &mut Ui, r: Rect) -> Option<usize> {
        sharp(ui);
        let p = ui.painter().clone();
        p.rect_filled(r, 0.0, BG2);
        p.write(pos2(r.min.x + 8.0, r.center().y), Align2::LEFT_CENTER, "Playlist Palette", FontId::proportional(10.5), DIM2.c());
        let x0 = r.min.x + 96.0;
        let w = ((r.max.x - 6.0 - x0) / 4.0).max(40.0);
        let mut done = None;
        for slot in 0..SLOTS {
            let sr = Rect::from_min_size(pos2(x0 + slot as f32 * w, r.min.y + 3.0), vec2(w - 4.0, r.height() - 6.0));
            let resp = crate::c_react::at(ui, sr, ui.id().with(slot), Sense::click());
            p.rect_filled(sr, 2.0, if s.1 == slot { ROW_SEL.c() } else { hl(&resp, BTN.c(), gy(0x3A3A3A)) });
            p.write(pos2(sr.min.x + 7.0, sr.center().y), Align2::LEFT_CENTER, (slot + 1).to_string(), bold(10.0), DIM2.c());
            if s.0[slot] {
                p.write(pos2(sr.min.x + 20.0, sr.center().y), Align2::LEFT_CENTER, "Warm up", FontId::proportional(11.5), WHITE.c());
                p.write(pos2(sr.max.x - 7.0, sr.center().y), Align2::RIGHT_CENTER, "12", FontId::proportional(11.0), WHITE.c());
            } else {
                p.write(pos2(sr.min.x + 20.0, sr.center().y), Align2::LEFT_CENTER, "not assigned", FontId::proportional(11.0), DIM.c());
            }
            if s.2 && ui.ctx().pointer_latest_pos().is_some_and(|at| sr.contains(at.into())) {
                p.rect_stroke(sr, 2.0, Stroke::new(1.5_f32, BLUE), StrokeKind::Inside);
            }
            if resp.tip("You can assign a playlist to a palette. You can drag and drop a track to the playlist of the palette. ").clicked() {
                done = Some(slot);
            }
        }
        done
    }

    #[test]
    fn palette_as_before() {
        let aims = [150.0, 350.0, 550.0, 750.0].map(|x| vec2(x, 12.0));
        let show = |s: &Slots, ui: &mut Ui, r: Rect| {
            let slots = std::array::from_fn(|n| Slot { name: s.0[n].then(|| "Warm up".into()), tracks: 12, shown: s.1 == n });
            palette(ui, r, &slots, s.2, true).0
        };
        let all: Vec<_> = (0..40).flat_map(|seed| compare(seed, vec2(900.0, 24.0), &aims, |rng| (std::array::from_fn(|_| rng.gen()), rng.gen_range(0..6), rng.gen_bool(0.3)), old_palette, show)).collect();
        assert!((0..SLOTS).all(|n| all.contains(&Some(n))));
    }
}
