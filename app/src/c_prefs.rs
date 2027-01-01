//! Preferences around its page, and what only some pages have, from the C library (c/ui/prefs_side.h, c/ui/prefs_parts.h).

use crate::c_controls::{area, with_mesh, Area, Paint, Point};
use crate::c_panel::{rect, show_in, Controls, Pictures, RawPanel};
use crate::prefs_rb as rb;
use crate::theme::is_light;
use crate::gui::{vec2, Color32, Id, Pos2, Rect, Vec2};
use crate::response::Response;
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
    fn new(s: Option<&str>) -> Text {
        s.map_or(Text { text: std::ptr::null(), length: 0 }, |s| Text { text: s.as_ptr(), length: s.len() })
    }
}

#[repr(C)]
struct RawPage {
    sign: u32,
    name: Text,
    why: Text,
}

#[repr(C)]
struct RawTab {
    name: Text,
    why: Text,
}

#[repr(C)]
struct RawSide {
    pages: *const RawPage,
    page_count: u32,
    page: u32,
    tabs: *const RawTab,
    tab_count: u32,
    tab: u32,
}

#[repr(C)]
struct RawOrder {
    /// They end with a zero.
    heads: [*const u8; 2],
    can: [bool; 4],
}

#[repr(C)]
struct RawName {
    name: Text,
    chosen: bool,
    fixed: bool,
}

#[repr(C)]
struct RawKey {
    id: u32,
    name: Text,
    key: Text,
    tip: Text,
    open: bool,
    works: bool,
    waits: bool,
}

extern "C" {
    fn prefs_silence_show(p: *mut RawPanel, r: Area, s: *const RawSilence) -> f32;
    fn prefs_page_control(page: u32) -> u32;
    fn prefs_tab_control(page: u32, tab: u32) -> u32;
    fn prefs_search_place(r: Area) -> Area;
    fn prefs_side_show(p: *mut RawPanel, r: Area, s: *const RawSide) -> u32;
    fn prefs_knob(p: *const Paint, at: Point, value: f32, light: bool, enabled: bool);
    fn prefs_curve(p: *const Paint, at: Point, kind: u32, color: Color32);
    fn prefs_crossfade(p: *const Paint, at: Point, sharp: bool, color: Color32);
    fn prefs_signal(p: *const Paint, at: Point, light: bool);
    fn prefs_turntable(p: *const Paint, at: Point, light: bool);
    fn prefs_channel(p: *const Paint, at: Point, light: bool);
    fn prefs_jog(p: *const Paint, at: Point, light: bool);
    fn prefs_color(p: *const Paint, r: Area, color: Color32, light: bool);
    fn prefs_order_list(r: Area, list: u32) -> Area;
    fn prefs_order_show(p: *mut RawPanel, r: Area, o: *const RawOrder) -> u32;
    fn prefs_names_show(p: *mut RawPanel, r: Area, names: *const RawName, count: u32) -> u32;
    fn prefs_keys_show(p: *mut RawPanel, r: Area, keys: *const RawKey, count: u32, fixed: bool) -> u32;
}

// SAFETY, for all calls of C here: what they are given lives until they return.

// ---------------------------------------------------------------- pages and tabs

/// The sign of a page, enum prefs_sign.
fn sign(page: u8) -> u32 {
    match page {
        rb::VIEW => 0,
        rb::ANALYSIS => 1,
        rb::DJ_SYSTEM => 2,
        rb::KEYBOARD => 3,
        rb::AUDIO => 4,
        rb::EXTENSIONS => 5,
        rb::CONTROLLER => 6,
        rb::PLAN => 8,
        rb::CLOUD => 9,
        _ => 7,
    }
}

/// A page, with why it cannot be opened.
pub struct Page {
    pub page: u8,
    pub name: &'static str,
    pub why: Option<&'static str>,
}

pub struct Side<'a> {
    pub pages: &'a [Page],
    pub open: Option<usize>,
    /// With why one cannot be opened.
    pub tabs: &'a [(&'a str, Option<&'a str>)],
    pub tab: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Clicked {
    Page(usize),
    Tab(usize),
}

impl Side<'_> {
    pub fn show(&self, ui: &Ui, r: Rect) -> (Option<Clicked>, Controls) {
        let pages: Vec<_> = self.pages.iter().map(|p| RawPage { sign: sign(p.page), name: Text::new(Some(p.name)), why: Text::new(p.why) }).collect();
        let tabs: Vec<_> = self.tabs.iter().map(|t| RawTab { name: Text::new(Some(t.0)), why: Text::new(t.1) }).collect();
        let raw = RawSide {
            pages: pages.as_ptr(),
            page_count: pages.len() as u32,
            page: self.open.unwrap_or(pages.len()) as u32,
            tabs: tabs.as_ptr(),
            tab_count: tabs.len() as u32,
            tab: self.tab as u32,
        };
        let id = ui.id().with("prefs_side");
        let (clicked, controls) = show_in(ui, id, r, &Pictures::default(), |p, r| unsafe { prefs_side_show(p, r, &raw) });
        let page = (0..pages.len()).find(|n| page_control(*n) == clicked).map(Clicked::Page);
        (page.or((0..tabs.len()).find(|n| tab_control(raw.page as usize, *n) == clicked).map(Clicked::Tab)), controls)
    }
}

pub fn page_control(page: usize) -> u32 {
    unsafe { prefs_page_control(page as u32) }
}

/// `page`: the open one, or how many there are.
pub fn tab_control(page: usize, tab: usize) -> u32 {
    unsafe { prefs_tab_control(page as u32, tab as u32) }
}

/// Where what is searched for is typed.
pub fn search_place(r: Rect) -> Rect {
    rect(unsafe { prefs_search_place(area(r)) })
}

// ---------------------------------------------------------------- drawings

fn draw(p: &Painter, at: Pos2, f: impl FnOnce(*const Paint, Point)) {
    p.mesh(with_mesh(p.ctx().pixels_per_point(), |paint| f(&paint, Point { x: at.x, y: at.y })).0);
}

pub fn knob(p: &Painter, at: Pos2, value: f32, enabled: bool) {
    draw(p, at, |p, at| unsafe { prefs_knob(p, at, value, is_light(), enabled) });
}

/// From its left bottom.
pub fn curve(p: &Painter, at: Pos2, kind: u8, color: Color32) {
    draw(p, at, |p, at| unsafe { prefs_curve(p, at, kind.into(), color) });
}

pub fn crossfade(p: &Painter, at: Pos2, sharp: bool, color: Color32) {
    draw(p, at, |p, at| unsafe { prefs_crossfade(p, at, sharp, color) });
}

pub fn signal(p: &Painter, at: Pos2) {
    draw(p, at, |p, at| unsafe { prefs_signal(p, at, is_light()) });
}

pub fn turntable(p: &Painter, at: Pos2) {
    draw(p, at, |p, at| unsafe { prefs_turntable(p, at, is_light()) });
}

/// `at` is its middle.
pub fn channel(p: &Painter, at: Pos2) {
    draw(p, at, |p, at| unsafe { prefs_channel(p, at, is_light()) });
}

pub fn jog(p: &Painter, at: Pos2) {
    draw(p, at, |p, at| unsafe { prefs_jog(p, at, is_light()) });
}

pub fn color(p: &Painter, r: Rect, color: Color32) {
    draw(p, r.min, |p, _| unsafe { prefs_color(p, area(r), color, is_light()) });
}

// ---------------------------------------------------------------- the two lists

pub const ORDER: Vec2 = vec2(628.0, 484.0);

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Move {
    Add,
    Remove,
    Down,
    Up,
}

/// The card with the two lists, whose names go over it. `can`: each of the moves.
pub fn order(ui: &Ui, r: Rect, categories: bool, can: [bool; 4]) -> Option<Move> {
    let heads = if categories { [c"Inactive Categories", c"Active Categories"] } else { [c"Inactive Sort Options", c"Active Sort Options"] };
    let raw = RawOrder { heads: heads.map(|h| h.as_ptr().cast()), can };
    let done = show_in(ui, ui.id().with(("prefs_order", categories)), r, &Pictures::default(), |p, r| unsafe { prefs_order_show(p, r, &raw) }).0;
    [Move::Add, Move::Remove, Move::Down, Move::Up].get((done as usize).wrapping_sub(1)).copied()
}

/// Where the names of the one that does not show go, and those of the one that does.
pub fn order_lists(r: Rect) -> [Rect; 2] {
    [0, 1].map(|n| rect(unsafe { prefs_order_list(area(r), n) }))
}

pub struct Name {
    pub name: String,
    pub chosen: bool,
    /// It always shows on players.
    pub fixed: bool,
}

pub const NAME_HEIGHT: f32 = 20.0;

/// Returns the name that was clicked.
pub fn names(ui: &Ui, r: Rect, names: &[Name]) -> Option<usize> {
    let raw: Vec<_> = names.iter().map(|n| RawName { name: Text::new(Some(&n.name)), chosen: n.chosen, fixed: n.fixed }).collect();
    let clicked = show_in(ui, ui.id().with("prefs_names"), r, &Pictures::default(), |p, r| unsafe { prefs_names_show(p, r, raw.as_ptr(), raw.len() as u32) }).0;
    (clicked as usize).checked_sub(1)
}

// ---------------------------------------------------------------- the keys

pub const KEY_HEIGHT: f32 = 24.0;

#[derive(Default)]
pub struct Key {
    /// Each has its own.
    pub id: u32,
    pub name: String,
    /// None: the head of some commands, which opens and closes them.
    pub key: Option<String>,
    pub tip: String,
    pub open: bool,
    pub works: bool,
    /// For its new key.
    pub waits: bool,
}

/// `fixed`: the keys cannot be changed. Returns the row that was clicked.
pub fn keys(ui: &Ui, id: Id, r: Rect, keys: &[Key], fixed: bool) -> Option<usize> {
    let raw: Vec<_> = keys.iter().map(|k| RawKey { id: k.id, name: Text::new(Some(&k.name)), key: Text::new(k.key.as_deref()), tip: Text::new(Some(&k.tip)), open: k.open, works: k.works, waits: k.waits }).collect();
    let clicked = show_in(ui, id, r, &Pictures::default(), |p, r| unsafe { prefs_keys_show(p, r, raw.as_ptr(), raw.len() as u32, fixed) }).0;
    (clicked as usize).checked_sub(1)
}

/// The place of a control, for the scripted run.
pub fn place(controls: &Controls, id: u32) -> Option<Rect> {
    controls.get(id).map(|r: &Response| r.rect)
}

#[repr(C)]
struct RawSilence {
    value: f32,
    levels: [f32; 2],
    peaks: [f32; 2],
}

pub const SILENCE_HEIGHT: f32 = 81.0;

/// How loud something has to be to be recorded, with what comes in now below it, all in dB. Returns the value.
pub fn silence(ui: &Ui, r: Rect, value: f32, levels: [f32; 2], peaks: [f32; 2]) -> f32 {
    let raw = RawSilence { value, levels, peaks };
    show_in(ui, ui.id().with("prefs_silence"), r, &Pictures::default(), |p, r| unsafe { prefs_silence_show(p, r, &raw) }).0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui::old::Shape;
    use crate::c_deck_side::tests::compare;
    use crate::c_text::Texts;
    use crate::c_tip::Tips;
    use crate::prefs_font::{self as pf, Just};
    use crate::theme::*;
    use crate::ui_feel::{hl, hl_if, hover_if, press_if, sel_amt};
    use crate::ui_kit::{inter, inter_bold, paint_button_t, PBLUE};
    use egui::StrokeKind;
    use crate::gui::{pos2, Align2, Stroke};
    use crate::gui::Sense;
    use rand::Rng;

    fn stroke(w: f32, c: Color32) -> Stroke {
        Stroke::new(w, c)
    }

    /// The signs as they were drawn before.
    fn old_sign(p: &Painter, o: Pos2, page: u8, c: Color32, bg: Color32) {
        use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};
        let at = |x: f32, y: f32| pos2(o.x + x, o.y + y);
        let bar = |x: f32, y: f32, w: f32, h: f32, col: Color32| p.rect_filled(Rect::from_min_size(at(x, y), vec2(w, h)), 0.0, col);
        let arc = |x: f32, y: f32, r: f32, a0: f32, along: f32| (0..=10).map(|i| a0 + i as f32 / 10.0 * along).map(|a| at(x + r * a.cos(), y + r * a.sin())).collect::<Vec<_>>();
        match page {
            rb::VIEW => {
                // (It had 58 points, with those at its ends twice.)
                let half = |sign: f32| (0..20).map(move |i| -1.0 + 2.0 * i as f32 / 20.0).map(move |u: f32| (15.005 + u * 8.27 * sign, 15.005 - sign * 5.79 * (u * FRAC_PI_2).cos().max(0.0).powf(0.92)));
                p.add(Shape::closed_line(half(1.0).chain(half(-1.0)).map(|(x, y)| at(x, y)).collect(), stroke(1.29, c)));
                p.circle_filled(at(15.005, 15.005), 3.86, c);
            }
            rb::AUDIO => {
                p.add(Shape::convex_polygon(vec![at(8.45, 8.68), at(16.17, 12.54), at(16.17, 17.69), at(8.45, 21.55)], c, Stroke::NONE));
                bar(17.45, 12.54, 3.86, 5.15, c);
            }
            rb::ANALYSIS => {
                bar(14.36, 7.29, 1.29, 15.44, c);
                for x in [6.64, 9.22, 11.79, 16.93, 19.51, 22.08] {
                    bar(x, 11.15, 1.29, 7.72, c);
                }
            }
            rb::DJ_SYSTEM => {
                bar(6.0, 8.57, 18.01, 12.87, c);
                p.circle_filled(at(11.147, 15.005), 3.86, bg);
                p.circle_filled(at(11.146, 15.005), 1.29, c);
                for y in [10.50, 13.08, 15.65, 18.22] {
                    bar(16.29, y, 2.57, 1.29, bg);
                    bar(20.15, y, 2.57, 1.29, bg);
                }
            }
            rb::KEYBOARD => {
                p.rect_filled(Rect::from_min_max(at(7.66, 7.40), at(23.10, 22.83)), 1.29, c);
                p.write(at(15.38, 15.3), Align2::CENTER_CENTER, "A", inter_bold(10.6), bg);
            }
            rb::PLAN => {
                p.circle_filled(at(15.007, 15.005), 7.72, c);
                p.add(Shape::line(arc(15.007, 15.005, 5.145, PI, FRAC_PI_2), stroke(2.57, bg)));
                p.add(Shape::line(arc(15.007, 15.005, 5.145, 0.0, FRAC_PI_2), stroke(2.57, bg)));
                p.circle_filled(at(15.007, 15.005), 2.57, bg);
            }
            rb::CLOUD => {
                p.circle_filled(at(14.36, 14.2), 5.63, c);
                p.circle_filled(at(9.86, 17.58), 3.86, c);
                p.circle_filled(at(20.0, 16.6), 4.2, c);
                // (Its corners were round, under the circles.)
                p.rect_filled(Rect::from_min_max(at(9.86, 16.5), at(20.15, 21.44)), 0.0, c);
                p.add(Shape::line(arc(15.004, 15.97, 3.43, PI, 2.4), stroke(0.86, bg)));
                p.add(Shape::line(arc(15.004, 15.97, 3.43, 0.0, 2.4), stroke(0.86, bg)));
                p.add(Shape::line(vec![at(18.43, 12.11), at(18.43, 14.68), at(15.86, 14.68)], stroke(0.86, bg)));
                p.add(Shape::line(vec![at(11.57, 19.83), at(11.57, 17.26), at(14.15, 17.26)], stroke(0.86, bg)));
            }
            rb::CONTROLLER => {
                p.rect_filled(Rect::from_min_max(at(6.0, 8.57), at(24.01, 21.44)), 0.0, c);
                for cx in [11.145, 18.864] {
                    p.circle_filled(at(cx, 15.005), 2.573, bg);
                    p.circle_filled(at(cx, 15.005), 1.286, c);
                }
            }
            rb::EXTENSIONS => {
                for (cx, cy) in [(19.508, 11.789), (10.504, 18.221)] {
                    let c0 = at(cx, cy);
                    p.circle_filled(c0, 3.5, c);
                    for k in 0..8 {
                        let a = k as f32 * FRAC_PI_4;
                        let (dir, side) = (vec2(a.sin(), -a.cos()), vec2(a.cos(), a.sin()));
                        p.add(Shape::convex_polygon(vec![c0 + dir * 2.8 - side * 1.04, c0 + dir * 4.5 - side * 0.9, c0 + dir * 4.5 + side * 0.9, c0 + dir * 2.8 + side * 1.04], c, Stroke::NONE));
                    }
                    p.circle_filled(c0, 1.93, bg);
                }
            }
            _ => {
                for y in [10.61, 14.47, 18.33] {
                    bar(8.82, y, 12.86, 1.29, c);
                }
            }
        }
    }

    const PAGES: [(u8, &str); 11] = [(rb::PLAN, "PLAN"), (rb::CLOUD, "CLOUD"), (rb::VIEW, "View"), (rb::AUDIO, "Audio"), (rb::ANALYSIS, "Analysis"), (rb::DJ_SYSTEM, "DJ System"), (rb::CONTROLLER, "Controller"), (rb::KEYBOARD, "Keyboard"), (rb::DVS, "DVS"), (rb::EXTENSIONS, "Extensions"), (rb::ADVANCED, "Advanced")];

    /// What is open: a page or none, and a tab.
    type Open = (Option<usize>, usize);

    fn tabs() -> Vec<(&'static str, Option<&'static str>)> {
        vec![("Display", None), ("Layout", None), ("Streaming", Some("Not here")), ("Color", None)]
    }

    fn why(n: usize) -> Option<&'static str> {
        (n < 2).then_some("Not on this computer")
    }

    /// With the sign in the colour of the name while a page opens, and white on blue also in Light.
    fn old_side(s: &Open, ui: &mut Ui, full: Rect) -> Option<Clicked> {
        ui.ctx().tessellation_options_mut(|o| o.coarse_tessellation_culling = false);
        let at = |x: f32, y: f32| full.min + vec2(x, y);
        let p = ui.painter().clone();
        let mut done = None;
        p.rect_filled(full, 0.0, BG);
        p.rect_filled(Rect::from_min_max(full.min, at(160.0, full.height())), 0.0, BG2);
        p.rect_filled(Rect::from_min_max(at(8.0, 16.0), at(152.0, 40.0)), 0.0, BG);
        p.circle_stroke(at(12.0 + 6.857, 20.0 + 6.857), 5.214, stroke(1.0, gy(0x555555).into()));
        p.line_segment([at(12.0 + 10.64, 20.0 + 11.075), at(12.0 + 14.07, 20.0 + 14.5)], stroke(1.0, gy(0x555555).into()));
        for (n, (page, name)) in PAGES.into_iter().enumerate() {
            let r = Rect::from_min_size(at(8.0, 56.0 + n as f32 * 33.0), vec2(144.0, 30.0));
            let words = Rect::from_min_size(pos2(r.min.x + 40.0, r.min.y), vec2(104.0, 30.0));
            if let Some(why) = why(n) {
                old_sign(&p, r.min, page, OFF.c(), BG2.c());
                pf::draw(ui, words, name, 15.0, false, OFF.c(), Just::Left);
                ui.interact(r, ui.id().with(("prefs_absent", page)), Sense::hover()).tip(why);
                continue;
            }
            let resp = crate::c_react::at(ui, r, ui.id().with(("prefs_page", page)), Sense::click());
            let now = sel_amt(resp.id, s.0 == Some(n));
            let bg = crate::motion::mix(hl(&resp, BG2.c(), gy(0x2A2A2A)), PBLUE, now);
            if bg != BG2 {
                p.rect_filled(r, 0.0, bg);
            }
            old_sign(&p, r.min, page, crate::motion::mix(DIM2.c(), ON_ACCENT.c(), now), bg);
            pf::draw(ui, words, name, 15.0, false, crate::motion::mix(PREF_CAT.c(), ON_ACCENT.c(), now), Just::Left);
            if resp.clicked() {
                done = Some(Clicked::Page(n));
            }
        }
        let mut x = 164.0;
        for (i, (t, why)) in tabs().into_iter().enumerate() {
            let w = pf::width(ui, t, 14.0, false).round() + 4.0;
            if x + w > full.width() - 2.0 {
                break;
            }
            let r = Rect::from_min_size(at(x, 4.0), vec2(w, 30.0));
            let resp = crate::c_react::at(ui, r, ui.id().with(("prefs_tab", s.0, i)), if why.is_none() { Sense::click() } else { Sense::hover() });
            let now = sel_amt(resp.id, s.1 == i);
            p.rect_filled(r, 0.0, crate::motion::mix(hl_if(&resp, why.is_none(), BG2.c(), gy(0x2A2A2A)), PBLUE, now));
            pf::draw(ui, r, t, 14.0, false, crate::motion::mix(if why.is_some() { OFF.c() } else { PREF_CAT.c() }, ON_ACCENT.c(), now), Just::Centre);
            if let Some(why) = why {
                resp.tip(why);
            } else if resp.clicked() {
                done = Some(Clicked::Tab(i));
            }
            x += w + 4.0;
        }
        done
    }

    fn new_side(s: &Open, ui: &mut Ui, r: Rect) -> Option<Clicked> {
        let pages: Vec<_> = PAGES.into_iter().enumerate().map(|(n, (page, name))| Page { page, name, why: why(n) }).collect();
        Side { pages: &pages, open: s.0, tabs: &tabs(), tab: s.1 }.show(ui, r).0
    }

    #[test]
    fn pages_as_before() {
        let aims: Vec<Vec2> = (0..11).map(|n| vec2(80.0, 71.0 + 33.0 * n as f32)).chain((0..5).map(|n| vec2(180.0 + 50.0 * n as f32, 19.0))).collect();
        let mut all = vec![];
        for seed in 0..60 {
            let width = [800.0, 330.0][(seed % 5 == 4) as usize];
            all.extend(compare(seed, vec2(width, 460.0), &aims, |rng| (rng.gen_bool(0.8).then(|| rng.gen_range(2..11)), rng.gen_range(0..4)), old_side, new_side));
        }
        assert!((2..11).all(|n| all.contains(&Some(Clicked::Page(n)))) && [0, 1, 3].iter().all(|n| all.contains(&Some(Clicked::Tab(*n)))));
    }

    type Order = (bool, [bool; 4]);

    fn old_order(s: &Order, ui: &mut Ui, card: Rect) -> Option<Move> {
        ui.ctx().tessellation_options_mut(|o| o.coarse_tessellation_culling = false);
        let (is_cat, can) = *s;
        let p = ui.painter().clone();
        let at = |x: f32, y: f32| card.min + vec2(x, y);
        let (left, right) = (Rect::from_min_max(at(20.0, 54.0), at(284.0, 464.0)), Rect::from_min_max(at(344.0, 54.0), at(608.0, 441.0)));
        p.rect_filled(card, 0.0, BG2);
        p.write(pos2(left.center().x, card.min.y + 29.5), Align2::CENTER_CENTER, if is_cat { "Inactive Categories" } else { "Inactive Sort Options" }, inter_bold(14.0), WHITE.c());
        p.write(pos2(right.center().x, card.min.y + 30.75), Align2::CENTER_CENTER, if is_cat { "Active Categories" } else { "Active Sort Options" }, inter_bold(15.75), WHITE.c());
        p.rect_filled(left, 0.0, BG);
        p.rect_filled(right, 0.0, BG);
        let mut done = None;
        let sense = |on: bool| if on { Sense::click() } else { Sense::hover() };
        for (n, (sign, y, tip)) in [(">", 221.0, "Make active"), ("<", 251.0, if can[1] { "Make inactive" } else { "Greyed items are always shown on the players." })].into_iter().enumerate() {
            let r = Rect::from_min_size(at(304.0, y), vec2(20.0, 20.0));
            let resp = crate::c_react::at(ui, r, ui.id().with(n), sense(can[n]));
            // (It was half as dark as well when it could not be used.)
            paint_button_t(&p, r, hover_if(&resp, can[n]), press_if(&resp, can[n]));
            p.write(r.center(), Align2::CENTER_CENTER, sign, inter(12.0), if can[n] { WHITE.c() } else { OFF.c() });
            if resp.tip(tip).clicked() {
                done = Some([Move::Add, Move::Remove][n]);
            }
        }
        for (n, x, up, tip) in [(2, 452.0, false, "Down"), (3, 478.0, true, "Up")] {
            let r = Rect::from_min_size(at(x, 446.0), vec2(20.0, 20.0));
            let resp = crate::c_react::at(ui, r, ui.id().with(n), sense(can[n]));
            let over = hl_if(&resp, can[n], gy(0x555555), gy(0x666666));
            p.rect_filled(r, 2.0, if can[n] { over } else { gy(0x3A3A3A).into() });
            let (a, b) = if up { (12.0, 8.0) } else { (8.0, 12.0) };
            p.add(Shape::line(vec![r.min + vec2(6.0, a), r.min + vec2(10.0, b), r.min + vec2(14.0, a)], stroke(1.0, if can[n] { WHITE.c() } else { OFF.c() })));
            if resp.tip(tip).clicked() {
                done = Some([Move::Down, Move::Up][n - 2]);
            }
        }
        done
    }

    #[test]
    fn order_as_before() {
        let aims = [vec2(314.0, 231.0), vec2(314.0, 261.0), vec2(462.0, 456.0), vec2(488.0, 456.0)];
        let all: Vec<_> = (0..60).flat_map(|seed| compare(seed, ORDER, &aims, |rng| (seed % 2 == 0, std::array::from_fn(|_| rng.gen_bool(0.8))), old_order, |s, ui, r| order(ui, r, s.0, s.1))).collect();
        assert!([Move::Add, Move::Remove, Move::Down, Move::Up].iter().all(|m| all.contains(&Some(*m))));
    }

    type Row = (Option<usize>, bool, usize);

    /// (The names in the lists; each with "chosen" and "always shows".)
    fn old_names(s: &Row, ui: &mut Ui, r: Rect) -> Option<usize> {
        ui.painter().rect_filled(r, 0.0, BG);
        let mut done = None;
        for (n, name) in ["GENRE", "ARTIST", "BPM", "DATE ADDED"].iter().enumerate() {
            let r = Rect::from_min_size(r.min + vec2(0.0, 20.0 * n as f32), vec2(r.width(), 20.0));
            let resp = crate::c_react::at(ui, r, ui.id().with(n), Sense::click());
            let on = s.0 == Some(n);
            if on {
                ui.painter().rect_filled(r, 0.0, PBLUE);
            }
            let c = if on { ON_ACCENT.c() } else if s.2 == n { OFF.c() } else { WHITE.c() };
            ui.painter().write(pos2(r.min.x + 6.0, r.center().y), Align2::LEFT_CENTER, *name, inter(13.0), c);
            if resp.clicked() {
                done = Some(n);
            }
        }
        done
    }

    fn new_names(s: &Row, ui: &mut Ui, r: Rect) -> Option<usize> {
        let all: Vec<_> = ["GENRE", "ARTIST", "BPM", "DATE ADDED"].iter().enumerate().map(|(n, name)| Name { name: name.to_string(), chosen: s.0 == Some(n), fixed: s.2 == n }).collect();
        ui.painter().rect_filled(r, 0.0, BG);
        names(ui, r, &all)
    }

    /// The commands: `s` is the one that waits, whether they are fixed, and the one that does nothing.
    fn old_keys(s: &Row, ui: &mut Ui, all: Rect) -> Option<usize> {
        ui.ctx().tessellation_options_mut(|o| o.coarse_tessellation_culling = false);
        let mut done = None;
        for n in 0..5 {
            let r = Rect::from_min_size(all.min + vec2(0.0, KEY_HEIGHT * n as f32), vec2(all.width(), KEY_HEIGHT));
            if n == 0 || n == 4 {
                let resp = crate::c_react::at(ui, r, ui.id().with(n), Sense::click());
                let c = r.left_center() + vec2(12.0, 0.0);
                let tri = if n == 0 { vec![c + vec2(-4.0, -2.5), c + vec2(4.0, -2.5), c + vec2(0.0, 3.5)] } else { vec![c + vec2(-2.5, -4.0), c + vec2(3.5, 0.0), c + vec2(-2.5, 4.0)] };
                ui.painter().add(Shape::convex_polygon(tri, hl(&resp, DIM2.c(), WHITE.c()), Stroke::NONE));
                pf::draw(ui, Rect::from_min_max(pos2(r.min.x + 24.0, r.min.y), r.max), "Player", 16.0, true, WHITE.c(), Just::Left);
                if resp.clicked() {
                    done = Some(n);
                }
                continue;
            }
            let waits = s.0 == Some(n);
            pf::draw(ui, Rect::from_min_max(pos2(r.min.x + 40.0, r.min.y), pos2(r.max.x - 190.0, r.max.y)), "Play/Pause", 15.0, false, if s.2 == n { DIM2.c() } else { WHITE.c() }, Just::Left);
            let br = Rect::from_min_size(pos2(r.max.x - 186.0, r.min.y + 2.0), vec2(170.0, 20.0));
            let resp = crate::c_react::at(ui, br, ui.id().with(n), if s.1 { Sense::hover() } else { Sense::click() });
            ui.painter().rect_filled(br, 3.0, if waits { PBLUE } else { hl_if(&resp, !s.1, gy(0x323232), gy(0x3C3C3C)) });
            pf::draw(ui, br, "Ctrl + A", 14.0, false, if s.1 { DIM2.c() } else if waits { ON_ACCENT.c() } else { WHITE.c() }, Just::Centre);
            if resp.tip("A tip").clicked() {
                done = Some(n);
            }
        }
        done
    }

    fn new_keys(s: &Row, ui: &mut Ui, r: Rect) -> Option<usize> {
        let all: Vec<_> = (0..5).map(|n| {
            let head = n == 0 || n == 4;
            Key { id: 100 + n as u32, name: if head { "Player" } else { "Play/Pause" }.into(), key: (!head).then(|| "Ctrl + A".into()), tip: "A tip".into(), open: n == 0, works: s.2 != n, waits: s.0 == Some(n) }
        }).collect();
        keys(ui, ui.id(), r, &all, s.1)
    }

    #[test]
    fn rows_as_before() {
        let some = |rng: &mut rand::rngs::StdRng| (rng.gen_bool(0.6).then(|| rng.gen_range(1..4)), rng.gen_bool(0.3), rng.gen_range(0..6));
        let aims: Vec<Vec2> = (0..4).map(|n| vec2(80.0, 10.0 + 20.0 * n as f32)).collect();
        let all: Vec<_> = (0..40).flat_map(|seed| compare(seed, vec2(264.0, 80.0), &aims, some, old_names, new_names)).collect();
        assert!((0..4).all(|n| all.contains(&Some(n))));
        let aims: Vec<Vec2> = (0..5).map(|n| vec2(480.0, 12.0 + 24.0 * n as f32)).collect();
        let all: Vec<_> = (0..40).flat_map(|seed| compare(seed, vec2(586.0, 120.0), &aims, some, old_keys, new_keys)).collect();
        assert!((0..5).all(|n| all.contains(&Some(n))));
    }

    /// (value, enabled, kind)
    type Drawn = (f32, bool, u8);

    fn old_drawings(s: &Drawn, ui: &mut Ui, r: Rect) {
        ui.ctx().tessellation_options_mut(|o| o.coarse_tessellation_culling = false);
        let p = ui.painter();
        let (t, enabled, kind) = *s;
        // The knob.
        let c = r.min + vec2(30.0, 25.0);
        let (rad, wd) = (20.25_f32, 5.5_f32);
        let (a0, a1) = (1.2 * std::f32::consts::PI, 2.8 * std::f32::consts::PI);
        let pt = |a: f32, rr: f32| pos2(c.x + rr * a.sin(), c.y - rr * a.cos());
        let arc = |from: f32, to: f32| -> Vec<Pos2> { (0..=40).map(|i| pt(from + (to - from) * i as f32 / 40.0, rad)).collect() };
        let fade = |col: Color32| if enabled { col } else { col.gamma_multiply(0.35) };
        p.add(Shape::line(arc(a0, a1), stroke(wd, fade(crate::ui_kit::SEP.c()))));
        let av = a0 + (a1 - a0) * t.clamp(0.0, 1.0);
        if t > 0.0 {
            p.add(Shape::line(arc(a0, av), stroke(wd, fade(PBLUE))));
        }
        p.line_segment([pt(av, rad - wd / 2.0 - 2.0), pt(av, rad + wd / 2.0 + 2.5)], stroke(1.5, fade(WHITE.c())));
        // The curves of the faders.
        let (x0, y1) = (r.min.x + 100.0, r.min.y + 30.0);
        let f = |t: f32| match kind {
            0 => t.powf(4.0),
            1 => t,
            _ => 0.6 + 0.4 * t.powf(0.35),
        };
        let mut pts = vec![pos2(x0, y1)];
        pts.extend((0..=24).map(|i| i as f32 / 24.0).map(|t| pos2(x0 + t * 24.0, y1 - (f(t) * 15.0).max(if kind == 0 { 1.5 } else { 0.0 }))));
        pts.push(pos2(x0 + 24.0, y1));
        let mut m = crate::gui::Mesh::default();
        pts.iter().for_each(|q| m.colored_vertex(*q, WHITE.c()));
        (1..pts.len() as u32 - 1).for_each(|i| m.add_triangle(pts.len() as u32 - 1, i - 1, i));
        p.add(Shape::mesh(m));
        let at = |x: f32, y: f32| r.min + vec2(x + 144.0, y - 77.0);
        let s = stroke(1.5, WHITE.c());
        for l in [[at(56.0, 87.0), at(76.0, 87.0)], [at(57.0, 98.0), at(75.0, 88.0)], [at(57.0, 88.0), at(75.0, 98.0)], [at(146.0, 87.0), at(166.0, 87.0)], [at(147.0, 98.0), at(152.0, 87.5)], [at(165.0, 98.0), at(160.0, 87.5)]] {
            p.line_segment(l, s);
        }
        // Those of DVS.
        let r = Rect::from_min_size(r.min + vec2(0.0, 60.0), vec2(294.0, 222.0));
        p.rect_filled(r, 0.0, gy(0x191919));
        let scope = Rect::from_min_size(r.min + vec2(12.0, 36.0), vec2(120.0, 120.0));
        p.rect_filled(scope, 0.0, Color32::BLACK);
        p.line_segment([scope.center_top(), scope.center_bottom()], stroke(1.0, gy(0x323232).into()));
        p.line_segment([scope.left_center(), scope.right_center()], stroke(1.0, gy(0x323232).into()));
        let r = Rect::from_min_size(r.min + vec2(300.0, 0.0), vec2(150.0, 133.0));
        p.rect_stroke(r, 4.0, stroke(1.0, gy(0x646464).into()), StrokeKind::Inside);
        p.circle_stroke(r.center(), 44.0, stroke(1.0, gy(0x646464).into()));
        p.circle_stroke(r.min + vec2(15.0, 160.0), 9.0, stroke(1.5, gy(0x646464).into()));
        // The jog wheel, and a colour.
        let r = Rect::from_min_size(r.min + vec2(160.0, 0.0), vec2(100.0, 100.0));
        p.rect_filled(r, 0.0, gy(0x000000));
        p.circle_stroke(r.center(), 46.0, stroke(1.0, gy(0x323232).into()));
        let r = Rect::from_min_size(r.min + vec2(0.0, 120.0), vec2(80.0, 22.0));
        p.rect_filled(r, 0.0, crate::theme::GREY);
        p.circle_filled(pos2(r.min.x + 20.0, r.center().y), 5.0, Color32::GREEN);
        let (w, m) = (r.max.x - 10.0, r.center().y.floor());
        p.add(Shape::line(vec![pos2(w - 17.0, m - 2.0), pos2(w - 10.0, m + 3.0), pos2(w - 3.0, m - 2.0)], Stroke::new(2.0_f32, BG2)));
    }

    fn new_drawings(s: &Drawn, ui: &mut Ui, r: Rect) {
        let p = ui.painter();
        knob(p, r.min, s.0, s.1);
        curve(p, r.min + vec2(100.0, 30.0), s.2, WHITE.c());
        crossfade(p, r.min + vec2(200.0, 10.0), false, WHITE.c());
        crossfade(p, r.min + vec2(290.0, 10.0), true, WHITE.c());
        signal(p, r.min + vec2(0.0, 60.0));
        turntable(p, r.min + vec2(300.0, 60.0));
        channel(p, r.min + vec2(315.0, 220.0));
        jog(p, r.min + vec2(460.0, 60.0));
        color(p, Rect::from_min_size(r.min + vec2(460.0, 180.0), vec2(80.0, 22.0)), Color32::GREEN);
    }

    #[test]
    fn drawings_as_before() {
        for seed in 0..12 {
            compare(seed, vec2(600.0, 300.0), &[vec2(0.0, 0.0)], |rng| (if rng.gen_bool(0.2) { 0.0 } else { rng.gen() }, rng.gen(), rng.gen_range(0..3)), old_drawings, new_drawings);
        }
    }

    /// (value, levels, peaks)
    type Silence = (f32, [f32; 2], [f32; 2]);

    fn old_silence(s: &Silence, ui: &mut Ui, r: Rect) -> f32 {
        ui.ctx().tessellation_options_mut(|o| o.coarse_tessellation_culling = false);
        let p = ui.painter().clone();
        let mut value = s.0;
        let o = r.min;
        let vr = Rect::from_min_size(pos2(o.x + 84.0, o.y), vec2(100.0, 20.0));
        p.rect_filled(vr, 0.0, ON_ACCENT);
        let tr = Rect::from_min_size(pos2(o.x + 200.0, o.y), vec2(398.0, 20.0));
        let resp = crate::c_react::at(ui, tr, ui.id().with("rec_silence"), Sense::click_and_drag());
        let handle = 5.0;
        if resp.double_clicked() || (resp.clicked() && ui.ctx().input(|i| i.modifiers.alt)) {
            value = -38.0;
        } else if let Some(pp) = resp.interact_pointer_pos() {
            let t = ((pp.x - tr.min.x - handle / 2.0 - 2.5) / (tr.width() - handle)).clamp(0.0, 1.0);
            value = (-78.0 + 72.0 * t).round();
        }
        p.write(vr.center(), Align2::CENTER_CENTER, format!("{}dB", value.round() as i32), inter(13.5), Color32::BLACK);
        p.rect_filled(Rect::from_min_max(pos2(tr.min.x, tr.center().y - 2.0), pos2(tr.max.x, tr.center().y + 2.0)), 0.0, gy(0x0F0F0F));
        let hx = tr.min.x + (value + 78.0) / 72.0 * (tr.width() - handle) + 2.5;
        p.rect_filled(Rect::from_min_size(pos2(hx, tr.min.y), vec2(handle, 20.0)), 0.5, gy(0xE6E6E6));
        let m = o + vec2(164.0, 36.0);
        for c in 0..2 {
            let br = Rect::from_min_size(m + vec2(0.0, 15.0 * c as f32), vec2(300.0, 15.0));
            p.rect_filled(br, 0.0, Color32::BLACK);
            p.rect_filled(Rect::from_min_max(br.min + vec2(1.3, 1.25), br.max - vec2(1.0, 1.0)), 0.0, WHITE);
            let x = |db: f32| br.min.x + br.width() * ((db.clamp(-78.0, -6.0) + 78.0) / 72.0);
            if s.1[c] > -78.0 {
                p.rect_filled(Rect::from_min_max(br.min, pos2(x(s.1[c]), br.max.y)), 0.0, Color32::BLACK);
            }
            if s.2[c] > -78.0 {
                let hx = x(s.2[c]);
                p.rect_filled(Rect::from_min_max(pos2(hx, br.min.y), pos2((hx + 2.0).min(br.max.x), br.max.y)), 0.0, Color32::BLACK);
            }
        }
        p.write(m + vec2(5.0, 37.5), Align2::LEFT_CENTER, "-78dB", inter(12.0), WHITE.c());
        p.write(m + vec2(294.5, 37.5), Align2::RIGHT_CENTER, "-6dB", inter(12.0), WHITE.c());
        value
    }

    #[test]
    fn silence_as_before() {
        let aims = [210.0, 300.0, 400.0, 500.0, 590.0].map(|x| vec2(x, 10.0));
        let some = |rng: &mut rand::rngs::StdRng| (rng.gen_range(-78..=-6) as f32, std::array::from_fn(|_| rng.gen_range(-90.0..0.0)), std::array::from_fn(|_| rng.gen_range(-90.0..0.0)));
        let all: Vec<_> = (0..40).flat_map(|seed| compare(seed, vec2(640.0, SILENCE_HEIGHT), &aims, some, old_silence, |s, ui, r| silence(ui, r, s.0, s.1, s.2))).collect();
        assert!(all.iter().any(|v| *v == -78.0) && all.iter().any(|v| *v == -6.0));
    }
}
