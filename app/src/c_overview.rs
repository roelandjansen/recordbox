//! The whole track in small, for the players, from the C library (c/ui/overview.h). Here is only what it tells, and where a
//! click goes. The picture of its waveform is made in ui_wave/overview.rs.

use crate::app::{App, Deck};
use crate::c_controls::{Area, Point};
use crate::c_panel::{show_in, Pictures, RawPanel};
use crate::model::CueKind;
use crate::theme::*;
use crate::ui_perf_layouts::DeckGeo;
use crate::ui_wave::Small;
use crate::gui::{pos2, Color32, Pos2, Rect};
use crate::ui::Ui;
use std::sync::Arc;

#[repr(C)]
struct RawColumn {
    heights: [f32; 3],
    colors: [Color32; 3],
}

#[repr(C)]
pub(crate) struct RawPhrase {
    start: f64,
    end: f64,
    color: Color32,
    name: *const u8,
    name_length: usize,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct Cue {
    pub start: f64,
    pub end: f64,
    /// Of a hot cue; 0: a memory cue.
    pub letter: u8,
    pub color: Color32,
}

#[repr(C)]
struct RawOverview {
    loaded: bool,
    waiting: bool,
    length: f64,
    at: f64,
    cue: f64,
    picture: u32,
    columns: *const RawColumn,
    column_count: usize,
    separated: *const Point,
    separated_count: usize,
    vocals: *const u8,
    vocal_count: usize,
    vocal_step: f64,
    phrases: *const RawPhrase,
    phrase_count: usize,
    cues: *const Cue,
    cue_count: usize,
}

/// struct overview_rows.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct Rows {
    base: f32,
    height: f32,
    phrases: f32,
}

extern "C" {
    fn overview_show(p: *mut RawPanel, r: Area, o: *const RawOverview) -> f32;
    fn overview_deck_show(p: *mut RawPanel, r: Area, rows: *const Rows, o: *const RawOverview) -> f32;
}

#[derive(Clone, Debug)]
pub(crate) struct Phrase {
    pub start: f64,
    pub end: f64,
    pub color: Color32,
    pub name: &'static str,
}

#[derive(Clone, Debug)]
struct Overview {
    loaded: bool,
    length: f64,
    at: f64,
    cue: f64,
    /// None: it is not there yet.
    wave: Option<Small>,
    separated: Vec<(f32, f32)>,
    vocals: Option<Arc<(f64, Vec<u8>)>>,
    phrases: Vec<Phrase>,
    cues: Vec<Cue>,
}

impl From<&Phrase> for RawPhrase {
    fn from(p: &Phrase) -> Self {
        RawPhrase { start: p.start, end: p.end, color: p.color, name: p.name.as_ptr(), name_length: p.name.len() }
    }
}

/// With the colours that they show in.
pub(crate) fn cues(d: &Deck) -> Vec<Cue> {
    let one = |c: &crate::model::Cue| Cue {
        start: c.start,
        end: c.end.unwrap_or(0.0),
        letter: if c.kind == CueKind::Memory { 0 } else { b'A' + c.slot as u8 },
        color: match c.kind {
            CueKind::Memory if c.color == 0 => BAR_RED,
            CueKind::Memory => label_color(c.color),
            _ => hotcue_color(c.color),
        },
    };
    d.cues.iter().map(one).collect()
}

/// The phrases of a track, in seconds.
pub(crate) fn phrases(d: &Deck) -> Vec<Phrase> {
    let (Some(st), false) = (&d.phrases, d.beats.is_empty()) else { return vec![] };
    let time = |beat: u16| d.beats.get(beat.max(1) as usize - 1).map_or(d.duration.max(0.001), |b| b.time);
    let one = |(n, p): (usize, &crate::phrase::Phrase)| Phrase {
        start: time(p.beat),
        end: time(st.phrases.get(n + 1).map_or(st.end_beat, |next| next.beat)),
        color: hex(crate::phrase::color(st.mood, p.kind)),
        name: crate::phrase::label(st.mood, p.kind),
    };
    st.phrases.iter().enumerate().map(one).collect()
}

impl Overview {
    /// `width` and `height`: of the waveform.
    fn of(app: &App, ui: &Ui, pos: f64, width: f32, height: f32) -> Self {
        let d = &app.deck;
        // While they are being separated: how far that is.
        let separated = match (app.stem.separating, d.track) {
            (Some((id, part)), Some(track)) if id == track && part > 0.0 => app.stem_ready_ranges(track, part),
            _ => vec![],
        };
        Overview {
            loaded: d.track.is_some(),
            length: d.duration,
            at: pos,
            cue: d.cue_point,
            // The overview always shows the whole mix, as in rekordbox: only the enlarged waveform follows the parts that
            // sound.
            wave: d.wave.as_ref().map(|w| crate::ui_wave::small(ui.ctx(), d, w, app.prefs.wave_color, width, height)),
            separated,
            vocals: d.vocal.clone().filter(|_| app.prefs.show_vocal),
            phrases: if app.prefs.show_phrase_bar { phrases(d) } else { vec![] },
            cues: cues(d),
        }
    }

    /// `rows`: of a deck in PERFORMANCE. Returns where the user goes, from 0 to 1, or -1.
    fn show(&self, ui: &Ui, r: Rect, rows: Option<Rows>) -> f32 {
        let mut pictures = Pictures::default();
        let (picture, columns) = match &self.wave {
            Some(Small::Picture(p)) => (pictures.add(Some(*p)), vec![]),
            Some(Small::Columns(c)) => (0, c.iter().map(|c| RawColumn { heights: c.map(|l| l.0), colors: c.map(|l| l.1) }).collect()),
            None => (0, vec![]),
        };
        let separated: Vec<_> = self.separated.iter().map(|&(x, y)| Point { x, y }).collect();
        let phrases: Vec<_> = self.phrases.iter().map(RawPhrase::from).collect();
        let (step, vocals) = self.vocals.as_ref().map_or((0.0, &[][..]), |v| (v.0, &v.1[..]));
        let raw = RawOverview {
            loaded: self.loaded,
            waiting: self.loaded && self.wave.is_none(),
            length: self.length,
            at: self.at,
            cue: self.cue,
            picture,
            columns: columns.as_ptr(),
            column_count: columns.len(),
            separated: separated.as_ptr(),
            separated_count: separated.len(),
            vocals: vocals.as_ptr(),
            vocal_count: vocals.len(),
            vocal_step: step,
            phrases: phrases.as_ptr(),
            phrase_count: phrases.len(),
            cues: self.cues.as_ptr(),
            cue_count: self.cues.len(),
        };
        // SAFETY: `raw` and its lists live until it returns.
        let draw = |p, r| unsafe {
            match &rows {
                Some(rows) => overview_deck_show(p, r, rows, &raw),
                None => overview_show(p, r, &raw),
            }
        };
        show_in(ui, ui.id().with("overview"), r, &pictures, draw).0
    }
}

/// `to`: from 0 to 1.
fn go(app: &mut App, to: f32) {
    // PERFORMANCE: a needle search by rekordbox's rules (Needle Lock, 400 steps).
    if to < 0.0 || app.deck.audio.is_none() || app.needle_search(to as f64) {
        return;
    }
    let t = to as f64 * app.deck.duration.max(0.001);
    app.seek(t);
    if !app.playing() {
        app.deck.cue_point = app.quantized(t);
        app.seek(app.deck.cue_point);
    }
}

/// In EXPORT; `r` is 33 high. `pos`: where the track is, in seconds.
pub(crate) fn show(app: &mut App, ui: &Ui, r: Rect, pos: f64) {
    let to = Overview::of(app, ui, pos, r.width() + 0.5, 29.0 * 24.0 / 25.0).show(ui, r, None);
    go(app, to);
}

/// Of a deck in PERFORMANCE at `o`, `w` wide.
pub(crate) fn deck(app: &mut App, ui: &Ui, o: Pos2, w: f32, g: &DeckGeo, pos: f64) {
    let (vocals, phrases) = (crate::ui_perf_layouts::vocal_row_h(app), crate::ui_perf_layouts::phrase_row_h(app));
    let r = Rect::from_min_max(pos2(o.x + 2.0, o.y + g.hdr_h), pos2(o.x + w - 2.0, o.y + g.info_h + vocals + phrases + 3.0));
    let rows = Rows { base: g.ov_base + vocals - g.hdr_h, height: g.ov_h, phrases };
    let to = Overview::of(app, ui, pos, r.width() - 4.0, g.ov_h).show(ui, r, Some(rows));
    go(app, to);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_deck_side::tests::compare_in;
    use crate::c_text::Texts;
    use crate::icons_player::cue_tri;
    use crate::ui_kit::Bars;
    use crate::ui_perf_layouts::{arial, arial_b};
    use crate::ui_player::tri_up;
    use crate::gui::old::Painter;
    use crate::gui::{vec2, Align2, Stroke, TextureId};
    use crate::gui::{FontId, Sense};
    use rand::rngs::StdRng;
    use rand::Rng;

    const LINE: u32 = 0x077DE1;

    fn old_wave(p: &Painter, o: &Overview, x0: f32, width: f32, base: f32, height: f32, progress: f32) {
        match o.wave.as_ref().unwrap() {
            Small::Picture(id) => {
                let rect = Rect::from_min_max(pos2(x0, base - height), pos2(x0 + width, base + height / 24.0));
                let mut left = rect;
                left.max.x = x0 + width * progress.clamp(0.0, 1.0);
                let mut right = rect;
                right.min.x = left.max.x;
                for (part, tint) in [(left, Color32::WHITE.gamma_multiply(0.45)), (right, Color32::WHITE)] {
                    if part.width() > 0.0 {
                        p.with_clip_rect(part).image(*id, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
                    }
                }
            }
            Small::Columns(all) => {
                let mut bars = Bars::new();
                for (i, layers) in all.iter().enumerate() {
                    let played = i as f32 / (all.len() as f32) < progress;
                    for (h, c) in layers {
                        bars.column(x0 + i as f32 + 0.5, base, base - h, if played { c.gamma_multiply(0.45) } else { *c });
                    }
                }
                bars.paint(&crate::painter::Painter::of(p));
            }
        }
    }

    fn old_vocals(p: &Painter, v: &(f64, Vec<u8>), dur: f64, x0: f32, width: f32, y0: f32, y1: f32) {
        let (step, levels) = (v.0, &v.1);
        let n = width.max(1.0) as usize;
        let mut bars = Bars::new();
        for i in 0..n {
            let t0 = i as f64 / n as f64 * dur;
            let t1 = (i + 1) as f64 / n as f64 * dur;
            let (a, b) = ((t0 / step) as usize, ((t1 / step) as usize).max((t0 / step) as usize + 1));
            let lvl = levels.get(a.min(levels.len())..b.min(levels.len())).and_then(|s| s.iter().max().copied()).unwrap_or(0);
            if lvl > 0 {
                bars.column(x0 + i as f32 + 0.5, y0, y1, hex(0x4FC3D9).gamma_multiply(0.35 + 0.65 * (lvl.min(4) as f32 / 4.0)));
            }
        }
        bars.paint(&crate::painter::Painter::of(p));
    }

    fn old_use(ui: &Ui, hit: Rect, x0: f32, width: f32) -> f32 {
        let resp = crate::c_react::at(ui, hit, ui.id().with("old"), Sense::click_and_drag());
        match resp.interact_pointer_pos() {
            Some(at) if resp.clicked() || resp.dragged() => ((at.x - x0) / width).clamp(0.0, 1.0),
            _ => -1.0,
        }
    }

    /// That of EXPORT as it was drawn before.
    fn old_show(o: &Overview, ui: &mut Ui, r: Rect) -> f32 {
        let p = ui.painter().clone();
        let dur = o.length.max(0.001);
        let base = r.min.y + 30.0;
        let full_h = 29.0 * 24.0 / 25.0;
        let x_of = |t: f64| r.min.x + (t / dur) as f32 * r.width();
        if o.wave.is_some() {
            old_wave(&p, o, r.min.x - 0.5, r.width() + 0.5, r.min.y + 2.0 + full_h, full_h, (o.at / dur) as f32);
        } else if o.loaded {
            p.write(r.center(), Align2::CENTER_CENTER, "Analyzing…", FontId::proportional(11.0), DIM.c());
        }
        for &(a, b) in &o.separated {
            p.rect_filled(Rect::from_min_max(pos2(r.min.x + r.width() * a, base + 1.5), pos2(r.min.x + r.width() * b, base + 2.5)), 0.0, hex(LINE));
        }
        if let Some(v) = &o.vocals {
            old_vocals(&p, v, dur, r.min.x, r.width(), r.min.y + 1.0, r.min.y + 3.5);
        }
        let y0 = base + 12.5;
        for ph in &o.phrases {
            let (x0, x1) = (x_of(ph.start), x_of(ph.end));
            p.rect_filled(Rect::from_min_max(pos2(x0 + 0.5, y0), pos2((x1 - 0.5).max(x0 + 1.0), y0 + 3.0)), 0.0, ph.color);
        }
        if o.loaded {
            let fr = Rect::from_min_max(pos2(r.min.x - 1.0, base + 3.0), pos2(r.max.x, base + 6.0));
            p.rect_filled(fr, 0.0, gy(0x6B6B6B));
            p.rect_filled(fr.shrink(0.5), 0.0, gy(0x515151));
            p.rect_filled(fr.shrink(1.0), 0.0, gy(0x020202));
            let minute = 60.0 / dur * r.width() as f64;
            let mut k = 1.0;
            while k * minute < r.width() as f64 + 0.5 {
                let x = (r.min.x + (k * minute) as f32 - 0.5).round();
                p.rect_filled(Rect::from_min_max(pos2(x, base + 8.0), pos2(x + 1.0, base + 10.0)), 0.0, WHITE);
                k += 1.0;
            }
            for c in o.cues.iter().filter(|c| c.end > c.start) {
                p.rect_filled(Rect::from_min_max(pos2(x_of(c.start), r.min.y), pos2(x_of(c.end).max(x_of(c.start) + 1.0), base)), 0.0, LOOP.gamma_multiply(0.25));
            }
            for c in &o.cues {
                let x = x_of(c.start);
                if c.letter == 0 {
                    tri_up(&p, pos2(x, base + 0.5), 5.0, c.color);
                } else {
                    p.line_segment([pos2(x, r.min.y), pos2(x, base)], Stroke::new(1.0_f32, c.color));
                    let lr = Rect::from_min_size(pos2(x - 5.5, r.min.y), vec2(12.0, 11.0));
                    p.rect_filled(lr, 0.0, c.color);
                    p.write(lr.center() + vec2(-0.25, 0.0), Align2::CENTER_CENTER, (c.letter as char).to_string(), FontId::proportional(10.0), Color32::BLACK);
                }
            }
            let px = x_of(o.at);
            p.rect_filled(Rect::from_min_max(pos2(px - 0.5, r.min.y + 11.0), pos2(px + 0.5, base + 12.0)), 0.0, WHITE);
            cue_tri(&p, pos2(x_of(o.cue), base - 0.5), 9.5, CUE_MARK);
        }
        old_use(ui, r.expand2(vec2(0.0, 4.0)), r.min.x, r.width())
    }

    /// That of PERFORMANCE as it was drawn before; `bx` is its box.
    fn old_deck(o: &Overview, rows: Rows, ui: &mut Ui, bx: Rect) -> f32 {
        let p = ui.painter().clone();
        let dur = o.length.max(0.001);
        p.rect_filled(bx, 0.0, BG);
        let (x0, x1) = (bx.min.x + 2.0, bx.max.x - 2.0);
        let width = x1 - x0;
        let (base, full_h, phr) = (bx.min.y + rows.base, rows.height, rows.phrases);
        let x_of = |t: f64| x0 + (t / dur) as f32 * width;
        if o.wave.is_some() {
            old_wave(&p, o, x0, width, base, full_h, (o.at / dur) as f32);
        } else if o.loaded {
            p.write(pos2((x0 + x1) / 2.0, base - full_h / 2.0), Align2::CENTER_CENTER, "Analyzing…", FontId::proportional(11.0), DIM.c());
        }
        for &(a, b) in &o.separated {
            p.rect_filled(Rect::from_min_max(pos2(x0 + width * a, base + 3.0), pos2(x0 + width * b, base + 5.0)), 0.0, hex(LINE));
        }
        if let Some(v) = &o.vocals {
            old_vocals(&p, v, dur, x0, width, bx.min.y + 2.0, bx.min.y + 5.0);
        }
        if phr > 0.0 {
            let y0 = bx.max.y - 3.0 - phr - 2.0;
            for ph in &o.phrases {
                let r = Rect::from_min_max(pos2(x_of(ph.start) + 0.5, y0), pos2((x_of(ph.end) - 0.5).max(x_of(ph.start) + 1.0), y0 + phr));
                p.rect_filled(r, 0.0, ph.color);
                if phr > 10.0 && r.width() > 14.0 {
                    p.with_clip_rect(r).write(pos2(r.min.x + 3.0, r.center().y), Align2::LEFT_CENTER, ph.name, arial(11.0), Color32::BLACK);
                }
            }
        }
        if o.loaded {
            let minute = 60.0 / dur * width as f64;
            let mut k = 1.0;
            while k * minute < width as f64 + 0.5 {
                let x = (x0 + (k * minute) as f32 - 0.5).round();
                p.rect_filled(Rect::from_min_max(pos2(x, base + 4.0), pos2(x + 1.0, base + 6.0)), 0.0, WHITE);
                k += 1.0;
            }
            let top = base - full_h - 3.0;
            for c in o.cues.iter().filter(|c| c.end > c.start) {
                p.rect_filled(Rect::from_min_max(pos2(x_of(c.start), top), pos2(x_of(c.end).max(x_of(c.start) + 1.0), base)), 0.0, LOOP.gamma_multiply(0.25));
            }
            for c in &o.cues {
                let x = x_of(c.start);
                if c.letter == 0 {
                    tri_up(&p, pos2(x, base + 0.5), 4.0, c.color);
                } else {
                    p.line_segment([pos2(x, top), pos2(x, base)], Stroke::new(1.0_f32, c.color));
                    let lr = Rect::from_min_size(pos2(x - 5.0, top), vec2(10.0, 9.0));
                    p.rect_filled(lr, 0.0, c.color);
                    p.write(lr.center(), Align2::CENTER_CENTER, (c.letter as char).to_string(), arial_b(10.0), Color32::BLACK);
                }
            }
            let px = x_of(o.at);
            p.rect_filled(Rect::from_min_max(pos2(px - 0.5, top), pos2(px + 0.5, base)), 0.0, gy(0xC8C8C8));
            let cx = x_of(o.cue);
            p.with_clip_rect(bx).add(crate::gui::old::Shape::convex_polygon(vec![pos2(cx, base - 5.0), pos2(cx + 5.35, base + 3.5), pos2(cx - 5.35, base + 3.5)], CUE_MARK, Stroke::NONE));
        }
        old_use(ui, Rect::from_min_max(pos2(x0, base - full_h - 3.0), pos2(x1, base + 6.0)), x0, width)
    }

    fn some(rng: &mut StdRng) -> Overview {
        let length = if rng.gen_bool(0.1) { 0.0 } else { rng.gen_range(5.0..700.0) };
        let time = |rng: &mut StdRng| rng.gen_range(0.0..=length);
        let wave = match rng.gen_range(0..5) {
            0 => None,
            1 | 2 => Some(Small::Picture(TextureId(7))),
            _ => Some(Small::Columns((0..300).map(|_| [30, 20, 10].map(|h| (rng.gen_range(0.0..h as f32), if rng.gen_bool(0.1) { Color32::TRANSPARENT } else { Color32::from_rgb(rng.gen(), h, 200) }))).collect())),
        };
        let (mut phrases, mut start) = (vec![], 0.0);
        for name in ["Intro", "Verse 1", "Chorus", "Outro"].iter().cycle().take(rng.gen_range(0..14)) {
            let end = start + rng.gen_range(0.0..0.2) * length;
            phrases.push(Phrase { start, end, color: hex(rng.gen_range(0..0xFFFFFF)), name });
            start = end;
        }
        let cue = |rng: &mut StdRng| Cue { start: time(rng), end: if rng.gen() { time(rng) } else { 0.0 }, letter: if rng.gen() { rng.gen_range(b'A'..=b'P') } else { 0 }, color: hotcue_color(rng.gen_range(0..60)) };
        Overview {
            loaded: rng.gen_bool(0.85),
            length,
            at: time(rng),
            cue: time(rng),
            wave,
            separated: (0..rng.gen_range(0..3)).map(|i| (i as f32 * 0.3, i as f32 * 0.3 + rng.gen_range(0.0..0.3))).collect(),
            vocals: rng.gen::<bool>().then(|| Arc::new((0.5, (0..rng.gen_range(0..1500)).map(|_| rng.gen_range(0..6)).collect()))),
            phrases,
            cues: (0..rng.gen_range(0..14)).map(|_| cue(rng)).collect(),
        }
    }

    fn check(all: &[f32]) {
        println!("{} pictures, {} times used", all.len(), all.iter().filter(|x| **x >= 0.0).count());
        assert!(all.iter().filter(|x| **x >= 0.0).count() > 100 && all.iter().filter(|x| **x < 0.0).count() > 100);
    }

    #[test]
    fn as_before() {
        let aims = [vec2(3.0, 16.0), vec2(150.0, 16.0), vec2(290.0, 30.0), vec2(150.0, -10.0)];
        check(&(0..80).flat_map(|seed| compare_in(seed, vec2(301.0, 33.0), &aims, true, some, old_show, |o, ui, r| o.show(ui, r, None))).collect::<Vec<_>>());
    }

    #[test]
    fn deck_as_before() {
        let mut all = vec![];
        for seed in 0..120 {
            let (base, height) = [(31.0, 25.0), (22.5, 16.5), (39.0, 26.0)][seed as usize % 3];
            let rows = Rows { base, height, phrases: [0.0, 5.0, 16.0][seed as usize / 3 % 3] };
            let aims = [vec2(3.0, base - 10.0), vec2(150.0, base - 10.0), vec2(290.0, base), vec2(150.0, base + 20.0)];
            all.extend(compare_in(seed, vec2(304.0, base + 12.0 + rows.phrases), &aims, true, some, |o, ui, r| old_deck(o, rows, ui, r), |o, ui, r| o.show(ui, r, Some(rows))));
        }
        check(&all);
    }
}
