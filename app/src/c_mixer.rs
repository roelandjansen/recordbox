//! The mixer of PERFORMANCE, from the C library (c/ui/mixer.h). Here is only what it tells, where the values go, and the
//! labels that show them beside a knob or a fader.

use crate::app::App;
use crate::c_controls::Area;
use crate::c_panel::{show_in, Controls, Pictures, RawPanel};
use crate::deck::{again_db, again_pos};
use crate::player_ext::{MixStrip, GAIN_RANGE_DB};
use crate::ui_feel as feel;
use crate::ui_perf_layouts::Dk;
use crate::gui::{pos2, Rect};
use crate::ui::Ui;

const DECKS: usize = 4;
const KNOBS: usize = 3;

// The controls of the first deck; those of the others follow.
const TRIM: u32 = 1;
const GAIN: u32 = 3;
const KNOB: u32 = 4;
const FADER: u32 = 11;
const CONTROLS: u32 = 13;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct Column {
    /// From 0.
    pub deck: u32,
    pub knobs: f32,
    trim: f32,
    /// And CUE.
    pub fader: f32,
    meter: f32,
}

/// From the left top of the mixer.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct Places {
    columns: [Column; DECKS],
    count: u32,
    number: f32,
    trim: f32,
    pub knobs: [f32; KNOBS],
    label: f32,
    pub cue: f32,
    stem: f32,
    pub fader_top: f32,
    pub fader_bottom: f32,
    meter_top: f32,
    meter_bottom: f32,
}

impl Places {
    pub fn columns(&self) -> &[Column] {
        &self.columns[..self.count as usize]
    }
}

#[repr(C)]
struct RawDeck {
    trim: f32,
    knobs: [f32; KNOBS],
    fader: f32,
    level: f32,
    cue: bool,
    stem: bool,
    gain_shows: bool,
    loaded: bool,
    gain: f32,
    amount: *const u8,
    amount_length: usize,
    fader_at: f32,
}

#[repr(C)]
struct RawMixer {
    layout: u32,
    decks: [RawDeck; DECKS],
    gain_rest: f32,
    stems: bool,
    bass_apart: bool,
    headphones: bool,
}

extern "C" {
    fn mixer_places(layout: u32) -> Places;
    fn mixer_show(p: *mut RawPanel, r: Area, m: *mut RawMixer) -> bool;
}

fn layout(dk: Dk) -> u32 {
    match dk {
        Dk::V2 => 1,
        Dk::H4 => 2,
        Dk::V4 => 3,
        _ => 0,
    }
}

pub(crate) fn places(dk: Dk) -> Places {
    // SAFETY: it only looks them up.
    unsafe { mixer_places(layout(dk)) }
}

#[derive(Clone, Debug, PartialEq)]
struct Channel {
    mix: Mix,
    /// In dB.
    level: f32,
    /// A-GAIN is in place of TRIM.
    gain_shows: bool,
    loaded: bool,
    /// Where its knob is.
    gain: f32,
    /// What TRIM or A-GAIN says.
    amount: String,
    /// Where the handle of the fader was drawn.
    fader_at: f32,
}

/// What the user can change of a MixStrip.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Mix {
    trim: f32,
    /// LOW, MID, HIGH.
    eq: [f32; KNOBS],
    /// Drums, instruments, vocals.
    stem_iso: [f32; KNOBS],
    stem_iso_on: bool,
    cue: bool,
    fader: f32,
}

#[derive(Clone, Debug)]
struct Mixer {
    layout: u32,
    decks: [Channel; DECKS],
    gain_rest: f32,
    stems: bool,
    bass_apart: bool,
    headphones: bool,
}

impl Mixer {
    /// Returns whether something changed.
    fn show(&mut self, ui: &Ui, r: Rect) -> (bool, Controls) {
        let decks = std::array::from_fn(|n| {
            let d = &self.decks[n];
            let m = &d.mix;
            // From top to bottom; the lists begin with the lowest.
            let [low, mid, high] = if m.stem_iso_on { m.stem_iso } else { m.eq };
            RawDeck {
                trim: m.trim,
                knobs: [high, mid, low],
                fader: m.fader,
                level: d.level,
                cue: m.cue,
                stem: m.stem_iso_on,
                gain_shows: d.gain_shows,
                loaded: d.loaded,
                gain: d.gain,
                amount: d.amount.as_ptr(),
                amount_length: d.amount.len(),
                fader_at: 0.0,
            }
        });
        let mut raw = RawMixer { layout: self.layout, decks, gain_rest: self.gain_rest, stems: self.stems, bass_apart: self.bass_apart, headphones: self.headphones };
        // SAFETY: `raw` and its texts live until it returns.
        let done = show_in(ui, ui.id().with("mixer"), r, &Pictures::default(), |p, r| unsafe { mixer_show(p, r, &mut raw) });
        for (d, raw) in self.decks.iter_mut().zip(&raw.decks) {
            let m = &mut d.mix;
            let [high, mid, low] = raw.knobs;
            *if m.stem_iso_on { &mut m.stem_iso } else { &mut m.eq } = [low, mid, high];
            (m.trim, m.fader, m.cue, m.stem_iso_on) = (raw.trim, raw.fader, raw.cue, raw.stem);
            (d.gain_shows, d.gain, d.fader_at) = (raw.gain_shows, raw.gain, raw.fader_at);
        }
        done
    }
}

fn channel(app: &mut App, n: usize) -> Channel {
    if !app.prefs.show_stems {
        app.px.mix[n].stem_iso_on = false;
    }
    let MixStrip { trim, eq, fader, cue, stem_iso_on, stem_iso, shown_db, .. } = app.px.mix[n];
    let deck = app.deck_of(n as u8);
    let (gain_shows, loaded) = (deck.x.dk.again, deck.track.is_some());
    let gain = if gain_shows { app.with_deck(n as u8, |a| a.gain_db()) } else { 0.0 };
    let db = if gain_shows { gain } else { crate::mixer::trim_db(trim) };
    Channel {
        mix: Mix { trim, eq, stem_iso, stem_iso_on, cue, fader },
        level: shown_db[0].max(shown_db[1]),
        gain_shows,
        loaded,
        gain: again_pos(gain),
        amount: if db.is_finite() { format!("{db:+.1}dB") } else { "-inf dB".into() },
        fader_at: 0.0,
    }
}

pub fn show(app: &mut App, ui: &Ui, r: Rect, dk: Dk) {
    let before = Mixer {
        layout: layout(dk),
        decks: std::array::from_fn(|n| channel(app, n)),
        gain_rest: again_pos(0.0),
        stems: app.prefs.show_stems,
        bass_apart: app.prefs.stem_parts != 3,
        headphones: crate::audio::HP_ACTIVE.load(std::sync::atomic::Ordering::Relaxed),
    };
    let mut now = before.clone();
    let (changed, controls) = now.show(ui, r);
    for (n, (now, before)) in now.decks.iter().zip(&before.decks).enumerate() {
        let first = n as u32 * CONTROLS;
        values(ui, &controls, first, now, before.mix.stem_iso_on, app.prefs.ch_fader_curve, before.gain_shows);
        let m = &mut app.px.mix[n];
        (m.trim, m.eq, m.stem_iso, m.stem_iso_on, m.cue, m.fader) = (now.mix.trim, now.mix.eq, now.mix.stem_iso, now.mix.stem_iso_on, now.mix.cue, now.mix.fader);
        app.deck_of_mut(n as u8).x.dk.again = now.gain_shows;
        if now.gain != before.gain {
            let db = again_db(now.gain).max(-GAIN_RANGE_DB);
            app.with_deck(n as u8, |a| a.set_gain_db(db, true));
        }
    }
    if changed {
        app.poll_decks();
    }
}

/// The labels beside what is used, and the hand of the mouse.
fn values(ui: &Ui, controls: &Controls, first: u32, d: &Channel, parts: bool, curve: u8, gain: bool) {
    let knob = |id: u32, value: f32, rest: f32, text: Option<fn(f32) -> String>| {
        if let Some(knob) = controls.get(first + id) {
            feel::grab_cursor(knob);
            if let Some(text) = text {
                feel::knob_fmt(text);
            }
            feel::knob_readout(ui, knob, knob.rect.center(), value, rest);
        }
    };
    if gain {
        knob(GAIN, d.gain, again_pos(0.0), None);
    } else {
        knob(TRIM, d.mix.trim, 0.5, Some(feel::fmt_trim));
    }
    let list = if parts { d.mix.stem_iso } else { d.mix.eq };
    for i in 0..KNOBS {
        knob(KNOB + i as u32, list[KNOBS - 1 - i], 0.5, if parts { None } else { Some(if i == 1 { feel::fmt_mid } else { feel::fmt_shelf }) });
    }
    if let Some(fader) = controls.get(first + FADER) {
        feel::fader_feel(ui, fader, pos2(fader.rect.center().x, d.fader_at), d.mix.fader, curve);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_text::Texts;
    use crate::c_tip::Tips;
    use crate::motion::mix;
    use crate::theme::*;
    use crate::ui_feel::{hl, hot};
    use crate::ui_perf::knob;
    use crate::ui_perf_layouts::{arial, arial_b};
    use crate::ui_player::lighten;
    use egui::{self, vec2, Align2, Color32, Pos2, Vec2};
    use crate::gui::{Sense};
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    const PARTS: [Color32; KNOBS] = [Color32::from_rgb(0x02, 0xDA, 0x0C), Color32::from_rgb(0xDA, 0x1B, 0x02), Color32::from_rgb(0x46, 0x55, 0xFF)];

    /// As it was drawn before; but A-GAIN was up to 13 points from the place of TRIM, over HIGH in two of the layouts.
    fn old(s: &Mixer, ui: &mut Ui, r: Rect) -> (bool, [Channel; DECKS]) {
        let (mut changed, mut decks) = (false, s.decks.clone());
        let p = ui.painter().clone();
        p.rect_filled(r, 0.0, tc(0x1E1E1E, 0xF0F0F0));
        // SAFETY: it only looks them up.
        let y = unsafe { mixer_places(s.layout) };
        let four = y.count == 4;
        let at = |x: f32, y: f32| pos2(r.min.x + x, r.min.y + y);
        let write = |c: Pos2, s: &str, font: crate::gui::FontId, col: Color32| {
            p.write(c, Align2::CENTER_CENTER, s, font, col);
        };
        for x in y.columns() {
            let n = x.deck as usize;
            let d = &mut decks[n];
            let m = &mut d.mix;
            if y.number > 0.0 {
                write(at(x.knobs, y.number), &format!("{}", n + 1), arial(14.0), WHITE.c());
            }
            let (tc, tl) = (at(x.trim, y.trim), at(x.trim, y.trim + y.label));
            if d.gain_shows {
                let orange = hex(0xFFA300);
                if let (Some(v), true) = (knob(ui, tc, ("again", n), d.gain, s.gain_rest, orange), d.loaded) {
                    d.gain = v;
                    changed = true;
                }
                write(tl, "A-GAIN", caps(8.0), orange);
            } else {
                feel::knob_fmt(feel::fmt_trim);
                if let Some(v) = knob(ui, tc, ("trim", n), m.trim, 0.5, WHITE.c()) {
                    m.trim = v;
                    changed = true;
                }
                write(tl, "TRIM", arial_b(10.0), WHITE.c());
            }
            if crate::c_react::at(ui, Rect::from_center_size(tl, vec2(36.0, 10.0)), ui.id().with(("triml", n)), Sense::click()).tip(&d.amount).clicked() {
                d.gain_shows = !d.gain_shows;
                changed = true;
            }
            let iso = m.stem_iso_on;
            let names = if iso { ["VOCAL", if s.bass_apart { "INST/BA." } else { "INST" }, "DRUMS"] } else { ["HIGH", "MID", "LOW"] };
            for (i, name) in names.iter().enumerate() {
                let idx = 2 - i;
                let val = if iso { m.stem_iso[idx] } else { m.eq[idx] };
                if !iso {
                    feel::knob_fmt(if idx == 1 { feel::fmt_mid } else { feel::fmt_shelf });
                }
                let new = knob(ui, at(x.knobs, y.knobs[i]), ("eq", n, i), val, 0.5, if iso { PARTS[i] } else { WHITE.c() });
                let lc = at(x.knobs, y.knobs[i] + y.label);
                let lr = crate::c_react::at(ui, Rect::from_center_size(lc, vec2(40.0, 10.0)), ui.id().with(("eql", n, i)), Sense::click());
                write(lc, name, arial_b(if iso && four { 8.5 } else { 10.0 }), if val < 0.01 { hex(0xE61E1E) } else { WHITE.c() });
                let killed = lr.tip("Click to change the value to [0]").clicked();
                if let Some(v) = if killed { Some(if val < 0.01 { 0.5 } else { 0.0 }) } else { new } {
                    if iso {
                        m.stem_iso[idx] = v;
                    } else {
                        m.eq[idx] = v;
                    }
                    changed = true;
                }
            }
            let cr = Rect::from_center_size(at(x.fader, y.cue), vec2(32.0, 18.0));
            let cresp = crate::c_react::at(ui, cr, ui.id().with(("cue", n)), Sense::click());
            p.rect_filled(cr, 2.0, if m.cue { hex(0xFFA500) } else { hl(&cresp, BTN.c(), lighten(BTN.c())) });
            write(cr.center(), "CUE", arial_b(10.0), if m.cue { BG.c() } else { WHITE.c() });
            if cresp.tip(if s.headphones { "Headphones CUE" } else { "Headphones CUE.\nNo headphones output is set: choose one in Preferences > Audio > Input/Output (it needs a device with four or more outputs)." }).clicked() {
                m.cue = !m.cue;
                changed = true;
            }
            let (Pos2 { x: fx, y: ft }, fb) = (at(x.fader, y.fader_top), r.min.y + y.fader_bottom);
            let fr = Rect::from_min_max(pos2(fx - 12.0, ft - 4.0), pos2(fx + 12.0, fb + 4.0));
            let fresp = crate::c_react::at(ui, fr, ui.id().with(("fader", n)), Sense::click_and_drag());
            if let Some(pp) = crate::ui_kit::slider_pos(ui, &fresp, fr) {
                m.fader = feel::fader_fine(ui, &fresp, m.fader, fb - ft, -pp.y).unwrap_or(((fb - pp.y) / (fb - ft)).clamp(0.0, 1.0));
                changed = true;
            }
            if fresp.double_clicked() {
                m.fader = 1.0;
                changed = true;
            }
            let hy = fb - feel::fader_shown(ui, &fresp, m.fader) * (fb - ft);
            feel::fader_feel(ui, &fresp, pos2(fx, hy), m.fader, 0);
            for y in [(ft + fb) / 2.0, fb] {
                p.rect_filled(Rect::from_center_size(pos2(fx, y), vec2(20.0, 1.0)), 0.0, gy(0x323232));
            }
            p.rect_filled(Rect::from_min_max(pos2(fx - 0.75, ft), pos2(fx + 0.75, fb)), 0.0, gy(0x323232));
            p.rect_filled(Rect::from_min_max(pos2(fx - 0.75, hy), pos2(fx + 0.75, fb)), 0.0, BLUE);
            p.rect_filled(Rect::from_center_size(pos2(fx, hy - 0.75), vec2(24.0, 1.5)), 0.0, mix(gy(0x646464), WHITE.c(), hot(&fresp)));
            let bar = Rect::from_min_max(at(x.meter, y.meter_top), at(x.meter + 2.0, y.meter_bottom));
            p.rect_filled(bar, 0.0, gy(0x323232));
            let f = ((d.level + 40.0) / 40.0).clamp(0.0, 1.0);
            if f > 0.0 {
                let col = if d.level >= -0.1 { hex(0xF00000) } else if d.level > -6.0 { hex(0xFF8C19) } else { hex(0x2DD728) };
                p.rect_filled(Rect::from_min_max(pos2(bar.min.x, bar.max.y - bar.height() * f), bar.max), 0.0, col);
            }
            if s.stems {
                let sr = Rect::from_center_size(at(x.fader, y.stem), vec2(32.0, 16.0));
                let sresp = crate::c_react::at(ui, sr, ui.id().with(("stemiso", n)), Sense::click());
                p.rect_filled(sr, 2.0, if m.stem_iso_on { BLUE.c() } else { hl(&sresp, BTN.c(), lighten(BTN.c())) });
                write(sr.center(), "STEM", caps(8.5), WHITE.c());
                if sresp.tip("STEM ISO Mode:\nSet to STEM ISO mode when set to on, enabling volume adjustment of each Stem. Set to EQ mode when set to off, enabling frequency band adjustment for HIGH/MID/LOW.").clicked() {
                    m.stem_iso_on = !m.stem_iso_on;
                    changed = true;
                }
            }
        }
        (changed, decks)
    }

    fn new(s: &Mixer, ui: &mut Ui, r: Rect) -> (bool, [Channel; DECKS]) {
        let mut now = s.clone();
        let (changed, controls) = now.show(ui, r);
        for (n, (d, before)) in now.decks.iter_mut().zip(&s.decks).enumerate() {
            values(ui, &controls, n as u32 * CONTROLS, d, before.mix.stem_iso_on, 0, before.gain_shows);
            d.fader_at = 0.0;
        }
        (changed, now.decks)
    }

    fn some(rng: &mut StdRng, layout: u32) -> Mixer {
        let stems = rng.gen();
        let mut value = |rng: &mut StdRng| [0.0, 0.5, 1.0, rng.gen()][rng.gen_range(0..4)];
        let decks = std::array::from_fn(|_| Channel {
            mix: Mix { trim: value(rng), eq: std::array::from_fn(|_| value(rng)), stem_iso: std::array::from_fn(|_| value(rng)), stem_iso_on: stems && rng.gen(), cue: rng.gen(), fader: value(rng) },
            level: [-120.0, 0.0, -3.0, rng.gen_range(-45.0..1.0)][rng.gen_range(0..4)],
            gain_shows: rng.gen_bool(0.3),
            loaded: rng.gen(),
            gain: value(rng),
            amount: "+1.0dB".into(),
            fader_at: 0.0,
        });
        Mixer { layout, decks, gain_rest: 0.45, stems, bass_apart: rng.gen(), headphones: rng.gen() }
    }

    #[test]
    fn same_as_before() {
        let (mut pictures, mut changes, mut kinds) = (0, 0, [0; 7]);
        for seed in 0..100 {
            let layout = seed as u32 % 4;
            // SAFETY: it only looks them up.
            let y = unsafe { mixer_places(layout) };
            let x = y.columns()[StdRng::seed_from_u64(seed).gen_range(0..y.count as usize)];
            let aims: Vec<Vec2> = [(x.trim, y.trim), (x.trim, y.trim + y.label), (x.knobs, y.knobs[0]), (x.knobs, y.knobs[1] + y.label), (x.knobs, y.knobs[2]), (x.fader, y.cue), (x.fader, y.fader_top), (x.fader, y.fader_bottom), (x.fader, y.stem)].map(Vec2::from).into();
            let size = [vec2(106.0, 248.0), vec2(248.0, 147.0), vec2(190.0, 379.0), vec2(248.0, 234.0)][layout as usize];

            let seen = std::cell::RefCell::new(Vec::new());
            let all = crate::c_deck_side::tests::compare(seed, size, &aims, |r| some(r, layout), |s, ui, r| {
                let now = old(s, ui, r);
                for (a, b) in s.decks.iter().zip(&now.1) {
                    let (m, k) = (&a.mix, &b.mix);
                    seen.borrow_mut().push([m.trim != k.trim, m.eq != k.eq, m.stem_iso != k.stem_iso, m.cue != k.cue, m.fader != k.fader, m.stem_iso_on != k.stem_iso_on, a.gain_shows != b.gain_shows]);
                }
                now
            }, new);
            pictures += all.len();
            changes += all.iter().filter(|a| a.0).count();
            for k in seen.into_inner() {
                kinds.iter_mut().zip(k).for_each(|(n, k)| *n += k as usize);
            }
        }
        println!("{pictures} pictures, {changes} changes: {kinds:?}");
        assert!(kinds.iter().all(|n| *n > 5), "{kinds:?}");
    }
}
