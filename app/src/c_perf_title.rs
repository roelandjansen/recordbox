//! The top of a deck in PERFORMANCE, from the C library (c/ui/perf_title.h). Here is only what it tells, and what its
//! buttons do.

use crate::app::App;
use crate::c_controls::Area;
use crate::c_panel::{show_in, Controls, Pictures, RawPanel};
use crate::c_title::{RawText, RawTitle, Title};
use crate::ui_perf_layouts::Dk;
use crate::gui::{Rect};
use crate::ui::Ui;

// The controls.
const ARTWORK: u32 = 1;
const LOAD: u32 = 2;
const DRAG: u32 = 3;
const KEY_SYNC: u32 = 4;
const KEY_LOWER: u32 = 5;
const KEY_HIGHER: u32 = 6;
const KEY_RESET: u32 = 7;
const SYNC: u32 = 8;
const RATE: u32 = 9;
const MASTER: u32 = 10;

#[repr(C)]
struct RawPerfTitle {
    track: RawTitle,
    layout: u32,
    number: u32,
    active: bool,
    hidden: bool,
    key_sync: bool,
    shift: RawText,
    sync: bool,
    beats: bool,
    master: bool,
    rate: RawText,
    rate_far: bool,
    percent: f64,
    percent_dim: bool,
}

extern "C" {
    fn perf_title_buttons(layout: u32) -> f32;
    fn perf_title_show(p: *mut RawPanel, r: Area, t: *const RawPerfTitle) -> u32;
}

/// enum perf_title_layout.
fn layout(dk: Dk) -> u32 {
    match dk {
        Dk::H2 | Dk::Simple2 => 0,
        Dk::V2 => 1,
        Dk::H4 => 2,
        Dk::V4 => 3,
        Dk::Simple4 => 4,
        Dk::Browse => 5,
    }
}

/// How far KEY SYNC, BEAT SYNC and MASTER are from the top of the deck.
pub(crate) fn buttons(dk: Dk) -> f32 {
    // SAFETY: it only looks it up.
    unsafe { perf_title_buttons(layout(dk)) }
}

#[derive(Clone, Debug)]
struct PerfTitle {
    /// The key and the tempo as they are played.
    track: Title,
    dk: Dk,
    /// Of the deck, from 0.
    n: u8,
    active: bool,
    /// The artwork, the title and the artist.
    hidden: bool,
    key_sync: bool,
    /// Such as "+1".
    shift: String,
    sync: bool,
    /// It also puts the beats together.
    beats: bool,
    master: bool,
    /// How many times the tempo of the master; empty: it does not show.
    rate: String,
    rate_far: bool,
    /// How much faster than the track is.
    percent: f64,
    percent_dim: bool,
}

impl PerfTitle {
    /// Returns the control that was clicked.
    fn show(&self, ui: &Ui, r: Rect) -> (u32, Controls) {
        let mut pictures = Pictures::default();
        let raw = RawPerfTitle {
            track: self.track.raw(&mut pictures),
            layout: layout(self.dk),
            number: u32::from(self.n) + 1,
            active: self.active,
            hidden: self.hidden,
            key_sync: self.key_sync,
            shift: (&self.shift).into(),
            sync: self.sync,
            beats: self.beats,
            master: self.master,
            rate: (&self.rate).into(),
            rate_far: self.rate_far,
            percent: self.percent,
            percent_dim: self.percent_dim,
        };
        // SAFETY: `raw` and its texts live until it returns.
        show_in(ui, ui.id().with("perf_title"), r, &pictures, |p, r| unsafe { perf_title_show(p, r, &raw) })
    }
}

/// For the deck `n`, which is in place. `pos`: where its track is, in seconds.
pub(crate) fn show(app: &mut App, ui: &Ui, r: Rect, n: u8, dk: Dk, active: bool, pos: f64) {
    let mut track = Title::of(app, pos);
    track.key = app.result_key_label();
    track.bpm = app.effective_bpm();
    let rate_shows = app.prefs.deck.multi_bpm_sync && app.prefs.deck.show_sync_rate && app.sync_follower() && track.loaded;
    let state = PerfTitle {
        track,
        dk,
        n,
        active,
        hidden: crate::prefs_bridge::hide_deck_info(app),
        key_sync: app.deck.x.key_sync,
        shift: crate::player_ext::shift_text(app.deck.x.key_shift),
        sync: app.deck.x.beat_sync,
        beats: app.prefs.deck.beat_sync,
        master: app.px.master == n && !app.sampler_is_master(),
        rate: if rate_shows { app.sync_rate_label().into() } else { String::new() },
        rate_far: app.deck.x.dk.out_of_range,
        percent: (app.deck_speed() - 1.0) * 100.0,
        // (While Automix brings the tempo back.)
        percent_dim: crate::automix::tempo_dimmed(app, n),
    };
    let (clicked, controls) = state.show(ui, r);
    // Dragged to a slot of the sampler, the track of the deck loads there.
    if app.drag.is_none() && controls.get(DRAG).is_some_and(|d| d.drag_started()) {
        app.drag = app.deck.track.map(|id| vec![id]);
    }
    match clicked {
        ARTWORK => app.unload_track(),
        LOAD => crate::app_hooks::load_selected_here(app),
        KEY_SYNC => app.toggle_key_sync(),
        KEY_LOWER => app.key_shift_step(-1),
        KEY_HIGHER => app.key_shift_step(1),
        KEY_RESET => app.key_reset(),
        SYNC => app.toggle_beat_sync(),
        RATE => app.sync_rate_toggle(),
        MASTER => app.set_master(),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_text::Texts;
    use crate::c_tip::Tips;
    use crate::theme::*;
    use crate::ui_feel::{hl, hl_if};
    use crate::ui_perf_layouts::{arial, arial_b};
    use crate::ui_player::{draw_note_icon, fit_rect, lighten, split_time};
    use egui::{self, pos2, vec2, Align2, Pos2, Stroke, Vec2};
    use crate::gui::{Sense};
    use rand::rngs::StdRng;
    use rand::Rng;

    /// Where things were in the old program.
    struct Geo {
        hdr_h: f32,
        y0: f32,
        num: Pos2,
        art: Rect,
        text_x: f32,
        title_y: f32,
        sub_y: f32,
        title_f: f32,
        sub_f: f32,
        sub_bold: bool,
        time_f: f32,
        bpm_right: f32,
        key_x: f32,
        time_y: f32,
        remain_r: f32,
        elapsed_r: f32,
    }

    fn geo(d: Dk) -> Geo {
        let at = |x: f32, y: f32, s: f32| Rect::from_min_size(pos2(x, y), vec2(s, s));
        match d {
            Dk::H2 | Dk::Simple2 => Geo { hdr_h: 54.0, y0: 8.0, num: pos2(13.5, 13.75), art: at(25.0, 11.0, 34.0), text_x: 64.0, title_y: 19.0, sub_y: 38.0, title_f: 18.0, sub_f: 14.0, sub_bold: false, time_f: 16.0, bpm_right: 223.0, key_x: 228.0, time_y: 36.25, remain_r: 245.5, elapsed_r: 191.0 },
            Dk::Simple4 => Geo { hdr_h: 54.0, y0: 8.0, num: pos2(13.5, 13.75), art: at(25.0, 11.0, 34.0), text_x: 64.0, title_y: 19.0, sub_y: 37.0, title_f: 18.0, sub_f: 14.0, sub_bold: false, time_f: 16.0, bpm_right: 223.0, key_x: 228.0, time_y: 36.25, remain_r: 245.5, elapsed_r: 191.0 },
            Dk::V2 => Geo { hdr_h: 50.0, y0: 6.0, num: pos2(10.5, 10.75), art: at(25.0, 7.0, 34.0), text_x: 64.0, title_y: 15.0, sub_y: 36.0, title_f: 18.0, sub_f: 12.0, sub_bold: true, time_f: 16.0, bpm_right: 170.0, key_x: 175.0, time_y: 34.25, remain_r: 245.5, elapsed_r: 191.0 },
            Dk::H4 => Geo { hdr_h: 42.0, y0: 2.0, num: pos2(13.5, 13.75), art: at(25.0, 7.0, 30.0), text_x: 60.0, title_y: 14.0, sub_y: 32.0, title_f: 16.0, sub_f: 12.0, sub_bold: false, time_f: 14.0, bpm_right: 202.0, key_x: 207.0, time_y: 31.5, remain_r: 240.0, elapsed_r: 192.5 },
            Dk::V4 => Geo { hdr_h: 50.0, y0: 6.0, num: pos2(13.5, 13.75), art: at(25.0, 11.0, 30.0), text_x: 60.0, title_y: 18.0, sub_y: 36.0, title_f: 16.0, sub_f: 12.0, sub_bold: false, time_f: 14.0, bpm_right: 188.0, key_x: 193.0, time_y: 35.5, remain_r: 240.0, elapsed_r: 192.5 },
            Dk::Browse => Geo { hdr_h: 54.0, y0: 6.0, num: pos2(13.5, 13.75), art: at(25.0, 11.0, 34.0), text_x: 64.0, title_y: 19.0, sub_y: 37.0, title_f: 18.0, sub_f: 14.0, sub_bold: false, time_f: 16.0, bpm_right: 223.0, key_x: 228.0, time_y: 35.25, remain_r: 245.5, elapsed_r: 191.0 },
        }
    }

    /// As it was drawn before. Also returns whether the title begins to be dragged.
    fn old(d: &PerfTitle, ui: &mut Ui, r: Rect) -> (u32, bool) {
        let (mut done, mut dragged) = (0, false);
        let g = geo(d.dk);
        let r = Rect::from_min_size(r.min, vec2(r.width(), g.hdr_h));
        let p = ui.painter().clone();
        let t = &d.track;
        let loaded = t.loaded;
        let (x0, y0, w) = (r.min.x, r.min.y, r.width());
        let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(x0 + x, y0 + y), vec2(w, h));
        let dim = gy(0x323232);
        let panel = tc(0x1E1E1E, 0xF0F0F0);
        p.write(r.min + g.num.to_vec2() + vec2(1.0, 0.0), Align2::CENTER_CENTER, format!("{}", d.n + 1), arial_b(10.0), if d.active { WHITE.c() } else { DIM.c() });
        let art = g.art.translate(r.min.to_vec2());
        if loaded && !d.hidden {
            if let Some((picture, size, tint)) = t.artwork {
                p.image(picture, fit_rect(art, size), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
            } else {
                p.rect_filled(art, 0.0, gy(0x141414));
                draw_note_icon(&p.with_clip_rect(art), art);
            }
            if crate::c_react::at(ui, art, ui.id().with("artwork"), Sense::click()).clicked() {
                done = ARTWORK;
            }
        } else {
            p.rect_filled(art, 0.0, gy(0x0F0F0F));
            let k = art.height().min(art.width()) / 48.0;
            for (rad, col) in [(21.5, 0x141414), (21.0, 0x181818), (20.5, 0x1D1D1D), (19.5, 0x1E1E1E), (6.5, 0x191919), (6.0, 0x141414), (5.5, 0x0F0F0F)] {
                p.circle_filled(art.center(), rad * k, Tc(hex(col), hex(if rad > 10.0 { 0xF0F0F0 } else { 0xFFFFFF })).c());
            }
        }
        let (title, artist) = match loaded {
            true if d.hidden => (String::new(), String::new()),
            true => (t.name.clone(), t.artist.clone()),
            false => ("Not Loaded.".to_string(), String::new()),
        };
        let tx0 = g.text_x;
        let title_w = (w - 300.0 - tx0).max(60.0);
        if crate::c_react::at(ui, art.union(at(tx0, 0.0, title_w, g.hdr_h)), ui.id().with("deckload"), Sense::click()).clicked() {
            done = LOAD;
        }
        if loaded {
            let hresp = crate::c_react::at(ui, at(tx0, 4.0, title_w.min(240.0), g.title_y + 8.0), ui.id().with("deckdrag"), Sense::click_and_drag());
            dragged = hresp.drag_started();
            if hresp.clicked() {
                done = LOAD;
            }
        }
        let sub_font = if g.sub_bold { arial_b(g.sub_f) } else { arial(g.sub_f) };
        let text_clip = p.with_clip_rect(at(tx0, 0.0, title_w, g.hdr_h));
        text_clip.write(pos2(x0 + tx0, y0 + g.title_y), Align2::LEFT_CENTER, title, arial_b(g.title_f), if loaded { WHITE.c() } else { dim });
        let artist_clip = p.with_clip_rect(at(tx0, 0.0, g.bpm_right - 44.0 - 4.0 - tx0, g.hdr_h));
        artist_clip.write(pos2(x0 + tx0, y0 + g.sub_y), Align2::LEFT_CENTER, artist, sub_font.clone(), gy(0x8C8C8C));
        if loaded {
            p.write(pos2(x0 + g.bpm_right, y0 + g.sub_y), Align2::RIGHT_CENTER, format!("{:.2}", t.bpm), sub_font.clone(), WHITE.c());
            p.write(pos2(x0 + g.key_x, y0 + g.sub_y), Align2::LEFT_CENTER, &t.key, sub_font.clone(), WHITE.c());
        }
        let (b2, s2) = split_time(if loaded { t.elapsed } else { 0.0 });
        let time_font = arial(g.time_f);
        p.write(pos2(x0 + w - g.elapsed_r, y0 + g.time_y), Align2::RIGHT_CENTER, format!("{b2}.{s2}"), time_font.clone(), if loaded { gy(0x878787) } else { dim });
        let (b1, s1) = split_time(if loaded { t.remaining } else { 0.0 });
        p.write(pos2(x0 + w - g.remain_r, y0 + g.time_y), Align2::RIGHT_CENTER, format!("-{b1}.{s1}"), time_font.clone(), if loaded { WHITE.c() } else { dim });
        if d.dk == Dk::Browse && loaded {
            let pct = d.percent;
            let tdim = if d.percent_dim { 0.3 } else { 1.0 };
            let shown = ((pct.abs() + 0.005) * 10.0).floor() / 10.0;
            let sign = if pct < -0.05 { "-" } else if pct > 0.05 { "+" } else { "" };
            p.write(pos2(x0 + w - 248.0, y0 + 18.25), Align2::RIGHT_CENTER, format!("{:.2}", t.bpm), arial(14.0), gy(0x8C8C8C));
            p.write(pos2(x0 + w - 190.5, y0 + 18.25), Align2::RIGHT_CENTER, format!("{sign}{shown:.1}%"), arial(14.0), gy(0x8C8C8C).gamma_multiply(tdim));
        }

        let rx = x0 + w;
        let by = y0 + g.y0;
        {
            let r = Rect::from_min_size(pos2(rx - 162.0, by + 4.0), vec2(70.0, 13.0));
            let fill = if d.key_sync { hex(0x007DE1) } else { BTN.c() };
            let resp = crate::c_react::at(ui, r, ui.id().with("keysync"), Sense::click());
            p.rect_filled(r, 2.0, hl_if(&resp, fill != BLUE, fill, lighten(fill)));
            p.write(r.center(), Align2::CENTER_CENTER, "KEY SYNC", caps(8.5), WHITE.c());
            if resp.clicked() {
                done = KEY_SYNC;
            }
        }
        let ky = by + 32.0;
        let kl = crate::c_react::at(ui, Rect::from_center_size(pos2(rx - 157.0, ky), vec2(12.0, 14.0)), ui.id().with("keydn"), Sense::click());
        crate::icons_player::chevron_left(&p, pos2(rx - 157.0, ky), 0.9, if loaded { WHITE.c() } else { gy(0x646464) });
        if kl.clicked() {
            done = KEY_LOWER;
        }
        let kr = crate::c_react::at(ui, Rect::from_center_size(pos2(rx - 97.0, ky), vec2(12.0, 14.0)), ui.id().with("keyup"), Sense::click());
        crate::icons_player::chevron_right(&p, pos2(rx - 97.0, ky), 0.9, if loaded { WHITE.c() } else { gy(0x646464) });
        if kr.clicked() {
            done = KEY_HIGHER;
        }
        if loaded {
            let reset = crate::c_react::at(ui, Rect::from_min_max(pos2(rx - 150.0, ky - 7.0), pos2(rx - 104.0, ky + 7.0)), ui.id().with("keyreset"), Sense::click());
            p.write(pos2(rx - 148.0, ky), Align2::LEFT_CENTER, &t.key, arial_b(12.5), WHITE.c());
            p.write(pos2(rx - 106.0, ky), Align2::RIGHT_CENTER, &d.shift, arial_b(12.5), WHITE.c());
            if reset.clicked() {
                done = KEY_RESET;
            }
        }
        let bsr = Rect::from_min_size(pos2(rx - 78.0, by - 0.5), vec2(44.0, 23.0));
        let bresp = crate::c_react::at(ui, bsr, ui.id().with("beatsync"), Sense::click());
        p.rect_filled(bsr, 2.0, if d.sync { BLUE.c() } else { hl(&bresp, BTN.c(), lighten(BTN.c())) });
        p.write(pos2(bsr.center().x, bsr.min.y + 6.75), Align2::CENTER_CENTER, if d.beats { "BEAT" } else { "BPM" }, caps(8.5), WHITE.c());
        // (The letters are compared in their order, so this comes before the rate here.)
        p.write(pos2(bsr.center().x, bsr.min.y + 16.5), Align2::CENTER_CENTER, "SYNC", caps(8.5), WHITE.c());
        if !d.rate.is_empty() {
            let r = Rect::from_min_size(pos2(bsr.min.x - 27.0, bsr.max.y - 10.0), vec2(25.0, 10.0));
            let resp = crate::c_react::at(ui, r, ui.id().with("syncrate"), Sense::click());
            p.rect_filled(r, 1.0, hl(&resp, gy(0x282828), gy(0x323232)));
            p.write(r.center(), Align2::CENTER_CENTER, &d.rate, caps(7.5), if d.rate_far { gy(0x646464) } else { hex(0xFFFF64) });
            if resp.tip("Sync rate: follow the master at half, the same or double its tempo.").clicked() {
                done = RATE;
            }
        }
        if bresp.clicked() {
            done = SYNC;
        }
        let mrect = Rect::from_min_size(pos2(rx - 78.0, by + 26.0), vec2(70.0, 13.0));
        let mresp = crate::c_react::at(ui, mrect, ui.id().with("master"), Sense::click());
        p.rect_filled(mrect, 1.0, hl(&mresp, panel.c(), lighten(panel.c())));
        p.rect_stroke(mrect, 1.0, Stroke::new(1.0_f32, if d.master { BLUE.c() } else { gy(0xC8C8C8) }), egui::StrokeKind::Inside);
        p.write(mrect.center(), Align2::CENTER_CENTER, "MASTER", caps(8.5), WHITE.c());
        if mresp.clicked() {
            done = MASTER;
        }
        (done, dragged)
    }

    fn new(d: &PerfTitle, ui: &mut Ui, r: Rect) -> (u32, bool) {
        let (clicked, controls) = d.show(ui, Rect::from_min_size(r.min, vec2(r.width(), geo(d.dk).hdr_h)));
        (clicked, controls.get(DRAG).is_some_and(|d| d.drag_started()))
    }

    fn some(rng: &mut StdRng, dk: Dk) -> PerfTitle {
        let mut track = crate::c_title::tests::some(rng);
        // (Where there is less space, a longer one ends in "…" now.)
        if matches!(dk, Dk::V2 | Dk::V4 | Dk::H4) {
            track.artist.truncate(6);
        }
        PerfTitle {
            track,
            dk,
            n: rng.gen_range(0..4),
            active: rng.gen(),
            hidden: rng.gen_bool(0.2),
            key_sync: rng.gen(),
            shift: ["±0", "+1", "-12"][rng.gen_range(0..3)].into(),
            sync: rng.gen(),
            beats: rng.gen(),
            master: rng.gen(),
            rate: ["", "x1/2", "x1", "x2"][rng.gen_range(0..4)].into(),
            rate_far: rng.gen(),
            percent: if rng.gen_bool(0.2) { 0.0 } else { rng.gen_range(-16.0..16.0) },
            percent_dim: rng.gen_bool(0.2),
        }
    }

    #[test]
    fn same_as_before() {
        let (mut clicks, mut drags) = ([0; 11], 0);
        for seed in 0..210 {
            let dk = [Dk::H2, Dk::V2, Dk::H4, Dk::V4, Dk::Browse, Dk::Simple2, Dk::Simple4][seed as usize % 7];
            let (w, top) = ([703.0, 632.0, 661.0, 632.0, 755.0, 755.0, 755.0][seed as usize % 7], buttons(dk));
            let aims = [(42.0, 26.0), (150.0, 16.0), (150.0, 16.0), (w - 127.0, top + 10.0), (w - 157.0, top + 32.0), (w - 97.0, top + 32.0), (w - 127.0, top + 32.0), (w - 56.0, top + 11.0), (w - 92.0, top + 17.0), (w - 43.0, top + 33.0)].map(Vec2::from);
            for (n, dragged) in crate::c_deck_side::tests::compare(seed, vec2(w, 54.0), &aims, |rng| some(rng, dk), old, new) {
                clicks[n as usize] += 1;
                drags += dragged as usize;
            }
        }
        println!("clicks {clicks:?}, drags {drags}");
        // A click on the title counts as LOAD.
        assert!(clicks.iter().enumerate().all(|(n, c)| *c > 3 || n == DRAG as usize) && drags > 3);
    }

    /// The tip of a title that is too long is not in the way of the mouse.
    #[test]
    fn long_title() {
        let mut state = some(&mut rand::SeedableRng::seed_from_u64(1), Dk::V2);
        (state.track.loaded, state.hidden) = (true, false);
        state.track.name = "A name that goes on and on ".repeat(9);
        let ctx = crate::context::Context::default();
        crate::theme::apply(&ctx);
        let show = |x: f32, pressed: Option<bool>| {
            let mut done = (0, false);
            let mut events = vec![crate::gui::Event::PointerMoved(pos2(x, 15.0))];
            events.extend(pressed.map(|pressed| crate::gui::Event::PointerButton { pos: pos2(x, 15.0), button: crate::gui::PointerButton::Primary, pressed, modifiers: crate::gui::Modifiers::NONE }));
            let _ = ctx.run(crate::gui::RawInput { events, ..Default::default() }, |ctx| {
                crate::ui::panel(ctx, |ui| done = new(&state, ui, Rect::from_min_size(Pos2::ZERO, vec2(632.0, 54.0))));
            });
            done
        };
        show(120.0, None);
        assert_eq!([show(120.0, Some(true)), show(120.0, Some(false))], [(0, false), (LOAD, false)]);
        show(120.0, None);
        show(120.0, Some(true));
        assert!(show(150.0, None).1 || show(180.0, None).1);
        assert_eq!(show(180.0, Some(false)).0, 0);
    }
}
