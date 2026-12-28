//! The columns of tiles beside the browser, from the C library (c/ui/tiles.h). Here is only what they show and open.

use crate::app::{App, SideMode, View};
use crate::c_controls::Area;
use crate::c_panel::{show_in, Controls, Pictures, RawPanel};
use eframe::egui::{Rect, TextureId, Ui};

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct RawSources {
    shown: u32,
    lit: u32,
    itunes: u32,
    strong: bool,
    syncing: bool,
    sub_browser: bool,
    tips: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct RawSides {
    shown: u32,
    no_my_tag: bool,
    automix: bool,
    automix_shown: bool,
    tips: bool,
}

extern "C" {
    fn sources_show(p: *mut RawPanel, r: Area, s: *const RawSources) -> u32;
    fn sides_show(p: *mut RawPanel, r: Area, s: *const RawSides) -> u32;
}

const SYNC: u32 = 100;
const AUTOMIX: u32 = 6;

/// What a tile at the left opens.
#[derive(Clone, Copy, PartialEq)]
enum Source {
    Side(SideMode),
    Suggest,
    TagList,
    HotCueBank,
}

/// In the order of their numbers in C, with their names in Preferences.
const SOURCES: [(Source, &str); 13] = [
    (Source::Side(SideMode::Collection), "Collection"),
    (Source::Side(SideMode::Playlists), "Playlists"),
    (Source::Side(SideMode::Related), "Related Tracks"),
    (Source::Suggest, "Track Suggestion"),
    (Source::Side(SideMode::Sampler), "Sampler"),
    (Source::TagList, "Tag List"),
    (Source::HotCueBank, "Hot Cue Bank List"),
    (Source::Side(SideMode::Itunes), "iTunes"),
    (Source::Side(SideMode::RekordboxXml), "rekordbox xml"),
    (Source::Side(SideMode::Explorer), "Explorer"),
    (Source::Side(SideMode::Devices), "Devices"),
    (Source::Side(SideMode::History), "Histories"),
    (Source::Side(SideMode::Recordings), "Recordings"),
];

fn bits(is: impl Fn(Source, &str) -> bool) -> u32 {
    SOURCES.iter().enumerate().map(|(n, s)| (is(s.0, s.1) as u32) << n).sum()
}

fn show_sources(ui: &Ui, r: Rect, s: RawSources, itunes: Option<TextureId>) -> u32 {
    let mut pictures = Pictures::default();
    let s = RawSources { itunes: pictures.add(itunes), ..s };
    // SAFETY: `s` lives until it returns.
    show_in(ui, ui.id().with("sources"), r, &pictures, |p, r| unsafe { sources_show(p, r, &s) }).0
}

fn show_sides(ui: &Ui, r: Rect, s: RawSides) -> (u32, Controls) {
    // SAFETY: as above.
    show_in(ui, ui.id().with("sides"), r, &Pictures::default(), |p, r| unsafe { sides_show(p, r, &s) })
}

fn open(app: &mut App, source: Source) {
    let side = match source {
        Source::Suggest => {
            app.side = SideMode::Suggest;
            if !matches!(app.view, View::Suggest(_)) {
                app.set_view(View::Suggest(0));
            }
            return;
        }
        Source::TagList => {
            app.side = SideMode::Playlists;
            return app.set_view(View::TagList);
        }
        Source::HotCueBank => {
            app.side = SideMode::Playlists;
            return;
        }
        Source::Side(side) => side,
    };
    app.side = side;
    match side {
        SideMode::Collection => app.set_view(View::Collection),
        SideMode::Devices => {
            app.scan_devices();
            app.set_view(View::Device { root: String::new(), node: None });
        }
        SideMode::Related => app.set_view(View::Related),
        SideMode::History => {
            app.scan_devices();
            app.set_view(View::History(0));
        }
        SideMode::Itunes => app.set_view(View::Source { kind: crate::library_ext::SRC_ITUNES, node: String::new() }),
        SideMode::RekordboxXml => app.set_view(View::Source { kind: crate::library_ext::SRC_RBXML, node: String::new() }),
        SideMode::Recordings => app.set_view(View::Explorer(crate::ui_rec::rec_dir(&app.prefs.rec).to_string_lossy().to_string())),
        SideMode::Sampler => crate::ui_sampler_lib::open(app),
        SideMode::Explorer | SideMode::Playlists | SideMode::Suggest => {}
    }
}

/// At the left of the browser: the sources, and at the foot the sign to sync with rekordbox's library.
pub fn sources(app: &mut App, ui: &Ui, r: Rect) {
    let lit = bits(|s, _| match s {
        Source::Side(SideMode::Playlists) => app.side == SideMode::Playlists && app.view != View::TagList,
        Source::Side(side) => app.side == side,
        Source::Suggest => app.side == SideMode::Suggest,
        Source::TagList => app.view == View::TagList,
        Source::HotCueBank => false,
    });
    let state = RawSources {
        shown: bits(|_, name| app.prefs.tree_item(name) && crate::ui_sampler_lib::tile_shown(app, name)),
        lit,
        strong: app.ext.tree_focus,
        syncing: app.rb_job.is_some(),
        tips: app.prefs.tooltips,
        ..Default::default()
    };
    // rekordbox's own logo.
    let on = app.side == SideMode::Itunes;
    let itunes = crate::ui_perf_layouts::skin(ui.ctx(), if on { "MediaSelect/brws_icon_iTunes_on.png" } else { "MediaSelect/brws_icon_iTunes_off.png" });
    match show_sources(ui, r, state, itunes.map(|t| t.id())) {
        0 => {}
        SYNC => app.start_rekordbox_sync(),
        n => open(app, SOURCES[n as usize - 1].0),
    }
}

/// Those of the sub-browser. (Its Histories does not look for USB sticks.)
pub fn sub_sources(app: &mut App, ui: &Ui, r: Rect) {
    use SideMode::*;
    let state = RawSources {
        shown: bits(|s, _| matches!(s, Source::Side(Collection | Playlists | Itunes | Devices | History | Recordings))),
        lit: bits(|s, _| s == Source::Side(app.side)),
        sub_browser: true,
        tips: app.prefs.tooltips,
        ..Default::default()
    };
    match show_sources(ui, r, state, None) {
        0 => {}
        n if SOURCES[n as usize - 1].0 == Source::Side(History) => {
            app.side = History;
            app.set_view(View::History(0));
        }
        n => open(app, SOURCES[n as usize - 1].0),
    }
}

/// At the right of the browser: the windows beside the list, of which one can be open.
pub fn sides(app: &mut App, ui: &Ui, r: Rect) {
    let state = RawSides {
        shown: crate::ui_browser_ext::right_panel(app) as u32,
        no_my_tag: matches!(app.view, View::Device { .. } | View::DeviceHistory { .. }),
        automix: app.performance(),
        automix_shown: app.prefs.mixx.automix.pane,
        tips: app.prefs.tooltips,
    };
    let (clicked, controls) = show_sides(ui, r, state);
    app.mixx.automix.ui.tile = controls.get(AUTOMIX).map(|c| c.rect);
    match clicked {
        0 => {}
        AUTOMIX => crate::ui_automix::toggle_pane(app),
        n => crate::ui_browser_ext::set_right_panel(app, if n == state.shown { 0 } else { n as u8 }),
    }
}

#[cfg(test)]
#[path = "old_icons.rs"]
mod old_icons;

#[cfg(test)]
mod tests {
    use super::old_icons as old;
    use super::*;
    use crate::c_button::tests::{missing, shapes};
    use crate::theme::*;
    use crate::ui_feel::{hl, hover};
    use eframe::egui::{self, pos2, vec2, Color32, Context, Event, Modifiers, Painter, PointerButton, Pos2, RawInput, Sense, Stroke, ViewportId, ViewportInfo};
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    type Icon = fn(&Painter, Rect, Color32, Color32);

    const LEFT: [Icon; 13] = [
        old::collection, old::playlist, old::related, old::matching, old::sampler, old::tag_list, old::hot_cue_bank, old::itunes, old::xml, old::explorer, old::device, old::history, old::recording,
    ];
    const RIGHT: [Icon; 6] = [old::mytag, old::related, old::matching, old::info, old::sub_browser, old::automix];

    // As they were drawn before.

    fn old_sources(ui: &Ui, r: Rect, s: &RawSources) -> u32 {
        let (p, mut clicked) = (ui.painter(), 0);
        let hi = if s.strong { TILE_ON } else { ROW_SEL };
        for (i, n) in (0..13).filter(|n| s.shown >> n & 1 != 0).enumerate() {
            let rr = Rect::from_center_size(pos2(r.min.x + 16.0, r.min.y + 34.0 + i as f32 * 20.0), vec2(18.0, 18.0));
            let resp = ui.interact(rr.expand(1.0), ui.id().with(("side", i)), Sense::click());
            let bg = if s.lit >> n & 1 != 0 {
                p.rect_filled(Rect::from_min_max(pos2(r.min.x + 2.0, rr.min.y), pos2(r.min.x + 4.0, rr.max.y)), 0.0, hi);
                p.rect_filled(Rect::from_min_max(pos2(r.min.x + 6.0, rr.min.y), pos2(r.min.x + 27.0, rr.max.y)), 0.0, hi);
                p.rect_stroke(rr, 1.5, Stroke::new(1.0_f32, WHITE), egui::StrokeKind::Inside);
                hi.c()
            } else {
                old::tile_t(p, rr, false, hover(&resp), true, BG2.c())
            };
            LEFT[n](p, rr, WHITE.c(), bg);
            if resp.clicked() {
                clicked = n as u32 + 1;
            }
        }
        let sr = Rect::from_center_size(pos2(r.min.x + 20.0, r.max.y - 20.0), vec2(18.0, 12.0));
        let resp = ui.interact(sr.expand(3.0), ui.id().with("strip_sync"), Sense::click());
        old::sync_arrows(p, sr, if s.syncing { BLUE.c() } else { hl(&resp, gy(0xDCDCDC), WHITE.c()) });
        if resp.clicked() && !s.syncing { SYNC } else { clicked }
    }

    fn old_sub_sources(ui: &Ui, r: Rect, s: &RawSources) -> u32 {
        let (p, mut clicked) = (ui.painter(), 0);
        for (i, n) in (0..13).filter(|n| s.shown >> n & 1 != 0).enumerate() {
            let rr = Rect::from_center_size(pos2(r.min.x + 14.5, r.min.y + 12.0 + i as f32 * 20.0), vec2(18.0, 18.0));
            let resp = ui.interact(rr, ui.id().with(("sub_side", i)), Sense::click());
            let bg = if s.lit >> n & 1 != 0 {
                p.rect_filled(Rect::from_min_max(pos2(r.min.x, rr.min.y), pos2(r.min.x + 2.0, rr.max.y)), 0.0, ROW_SEL);
                p.rect_filled(rr, 1.5, ROW_SEL);
                p.rect_stroke(rr, 1.5, Stroke::new(1.0_f32, WHITE), egui::StrokeKind::Inside);
                ROW_SEL.c()
            } else {
                old::tile_t(p, rr, false, hover(&resp), true, BG2.c())
            };
            LEFT[n](p, rr, WHITE.c(), bg);
            if resp.clicked() {
                clicked = n as u32 + 1;
            }
        }
        clicked
    }

    fn old_sides(ui: &Ui, r: Rect, s: &RawSides) -> u32 {
        let (p, mut clicked) = (ui.painter(), 0);
        let y0 = (r.height() / 2.0).max(164.0).floor() - 114.0;
        for i in 0..5 + s.automix as usize {
            let rr = Rect::from_center_size(pos2(r.min.x + 12.0, r.min.y + y0 + 34.0 * i as f32), vec2(18.0, 18.0));
            let on = if i == 5 { s.automix_shown } else { s.shown == i as u32 + 1 };
            let resp = ui.interact(rr, ui.id().with(("ricon", i)), Sense::click());
            let dim = i == 0 && !on && s.no_my_tag;
            let bg = if on {
                p.rect_filled(rr.expand(1.0), 0.0, TILE_ON);
                p.rect_stroke(rr, 1.5, Stroke::new(1.0_f32, WHITE), egui::StrokeKind::Inside);
                TILE_ON.c()
            } else {
                p.rect_filled(rr, 1.5, gy(0x212121));
                p.rect_stroke(rr, 1.5, Stroke::new(1.0_f32, if dim { gy(0x2E2E2E) } else { hl(&resp, gy(0x565656), gy(0x8C8C8C)) }), egui::StrokeKind::Inside);
                gy(0x212121)
            };
            RIGHT[i](p, rr, if dim { gy(0x4A4A4A) } else { WHITE.c() }, bg);
            if resp.clicked() {
                clicked = i as u32 + 1;
            }
        }
        clicked
    }

    /// The same mouse on the old and the new ones: triangles and clicks.
    #[test]
    fn same_as_before() {
        let (mut clicks, mut triangles) = (std::collections::BTreeMap::new(), 0);
        for seed in 0..150 {
            let rng = &mut StdRng::seed_from_u64(seed);
            let kind = seed % 3;
            let left = RawSources {
                shown: [(1 << 13) - 1, rng.gen_range(0..1 << 13)][rng.gen_range(0..2)],
                lit: [1 << rng.gen_range(0..13), rng.gen_range(0..1 << 13)][rng.gen_range(0..2)],
                strong: rng.gen(),
                syncing: rng.gen_range(0..4) == 0,
                sub_browser: kind == 1,
                ..Default::default()
            };
            let right = RawSides { shown: rng.gen_range(0..6), no_my_tag: rng.gen(), automix: rng.gen(), automix_shown: rng.gen(), tips: false };
            let scale = [1.0, 1.25, 1.5, 2.0][rng.gen_range(0..4)];
            let r = Rect::from_min_size(pos2(rng.gen_range(0.0..40.0), rng.gen_range(0.0..40.0)), vec2(37.0, rng.gen_range(300.0..640.0)));
            let both = [Context::default(), Context::default()];
            both.iter().for_each(|c| {
                crate::theme::apply(c);
                c.tessellation_options_mut(|o| o.prerasterized_discs = false);
            });
            for step in 0..12 {
                let at = r.min + vec2(rng.gen_range(0.0..34.0), if rng.gen_range(0..6) == 0 { r.height() - 20.0 } else { rng.gen_range(0.0..r.height()) });
                let click = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
                for (n, event) in [Event::PointerMoved(at), click(true), click(false)].into_iter().enumerate() {
                    let [a, b] = [0, 1].map(|i| {
                        let input = RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(100.0, 700.0))),
                            viewports: std::iter::once((ViewportId::ROOT, ViewportInfo { native_pixels_per_point: Some(scale), ..Default::default() })).collect(),
                            time: Some(step as f64 * 2.0 + n as f64 * 0.08),
                            events: vec![event.clone()],
                            ..Default::default()
                        };
                        let mut clicked = 0;
                        let out = both[i].run(input, |ctx| {
                            egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
                                clicked = match (kind, i) {
                                    (0, 0) => old_sources(ui, r, &left),
                                    (1, 0) => old_sub_sources(ui, r, &left),
                                    (_, 0) => old_sides(ui, r, &right),
                                    (0 | 1, _) => show_sources(ui, r, left, None),
                                    _ => show_sides(ui, r, right).0,
                                };
                            });
                        });
                        (clicked, shapes(&both[i], out.shapes, scale).0)
                    });
                    let what = format!("seed {seed}, step {step}.{n}, scale {scale}, {r:?}, {at:?}, {left:?} {right:?}");
                    assert_eq!(a.0, b.0, "{what}");
                    let gone = missing(&a.1, &b.1);
                    assert!(a.1.len() == b.1.len() && gone.is_empty(), "{} {} {gone:?} {what}", a.1.len(), b.1.len());
                    if a.0 != 0 {
                        *clicks.entry((kind, a.0)).or_insert(0) += 1;
                    }
                    triangles += a.1.len() / 3;
                }
            }
        }
        println!("clicks {clicks:?}, {triangles} triangles");
        assert!(clicks.len() > 28);
    }
}
