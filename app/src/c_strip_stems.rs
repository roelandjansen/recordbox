//! What STEMS shows in the strip below the player's waveform, from the C library (c/ui/strip_stems.h). Here is only what
//! it tells, what its buttons do, and the list of EXPORT.

use crate::app::App;
use crate::c_controls::Area;
use crate::c_panel::{show_in, Controls, Pictures, RawPanel};
use crate::gui::{Rect};
use crate::ui::Ui;

const PARTS: usize = 4;

// The controls.
const PART: u32 = 96;
const PART_LAST: u32 = PART + PARTS as u32 - 1;
const STOP: u32 = 101;
const SEPARATE: u32 = 102;
const EXPORT: u32 = 103;
const BACK: u32 = 104;

#[repr(C)]
struct RawStems {
    loaded: bool,
    solo: bool,
    no_bass: bool,
    lit: [bool; PARTS],
    busy: bool,
    separated: bool,
    error: bool,
    status: *const u8,
    status_length: usize,
    about: *const u8,
    about_length: usize,
    tips: bool,
}

extern "C" {
    fn strip_stems_show(p: *mut RawPanel, r: Area, s: *const RawStems) -> u32;
}

#[derive(Clone, Debug, Default)]
struct Stems {
    loaded: bool,
    /// A click on a part is for it alone.
    solo: bool,
    /// The bass is with the instruments.
    no_bass: bool,
    /// Vocal, instruments, bass, drums.
    lit: [bool; PARTS],
    busy: bool,
    separated: bool,
    error: bool,
    status: String,
    /// Where the model comes from, and its licence.
    about: Option<String>,
    tips: bool,
}

impl Stems {
    fn show(&self, ui: &Ui, r: Rect) -> (u32, Controls) {
        let raw = RawStems {
            loaded: self.loaded,
            solo: self.solo,
            no_bass: self.no_bass,
            lit: self.lit,
            busy: self.busy,
            separated: self.separated,
            error: self.error,
            status: self.status.as_ptr(),
            status_length: self.status.len(),
            about: self.about.as_ref().map_or(std::ptr::null(), |s| s.as_ptr()),
            about_length: self.about.as_ref().map_or(0, String::len),
            tips: self.tips,
        };
        // SAFETY: `raw` and its texts live until it returns.
        show_in(ui, crate::c_strip::panel_id(ui), r, &Pictures::default(), |p, r| unsafe { strip_stems_show(p, r, &raw) })
    }
}

fn status(app: &App, loaded: bool, separated: bool) -> String {
    let model = app.stem.model.as_deref().and_then(crate::stems::spec).map_or("checking this computer…", |m| m.name);
    if let Some(s) = crate::ui_stem_export::strip_status(app) {
        s
    } else if let Some((done, all)) = app.stem.downloading {
        if all > 0 { format!("Downloading {model}: {:.0}%", done as f64 / all as f64 * 100.0) } else { format!("Downloading {model}…") }
    } else if let Some((_, done)) = app.stem.separating {
        // (rekordbox's words while its engine starts.)
        if done == 0.0 && crate::stems::warming() { "Initializing STEMS Engine…".into() } else { format!("Separating with {model}: {:.0}%", done * 100.0) }
    } else if app.stem.loading.is_some() {
        "Loading stems…".into()
    } else if let Some(e) = &app.stem.error {
        e.clone()
    } else if separated {
        String::new()
    } else if !loaded {
        "Load a track to separate it into parts.".into()
    } else {
        format!("Not separated yet. Model: {model}.")
    }
}

/// `r`: the whole strip.
pub fn show(app: &mut App, ui: &mut Ui, r: Rect) {
    let (separated, on) = {
        let s = app.player.state.lock();
        (s.stems.is_some(), s.stem_on)
    };
    let loaded = app.deck.track.is_some();
    let no_bass = app.prefs.stem_parts == 3;
    // Which of the separated parts each button is for: they are drums, bass, other, vocals.
    let sources: [&[usize]; PARTS] = [&[3], if no_bass { &[2, 1] } else { &[2] }, &[1], &[0]];
    let exporting = crate::stem_export::busy_for(app, app.deck.track);
    let state = Stems {
        loaded,
        solo: app.prefs.stem_solo,
        no_bass,
        lit: sources.map(|s| s.iter().all(|&n| on[n])),
        busy: app.stem.separating.is_some() || app.stem.downloading.is_some() || exporting,
        separated,
        error: app.stem.error.is_some(),
        status: status(app, loaded, separated),
        about: app.stem.model.as_deref().and_then(crate::stems::spec).map(|m| format!("{} — {}. Licence: {}. Checked against its published checksum after download.", m.name, m.source, m.licence)),
        tips: app.prefs.tooltips,
    };
    let (clicked, controls) = state.show(ui, r);
    match clicked {
        // MUTE or SOLO, as chosen in Preferences > STEMS > ACTIVE STEM Setting.
        PART..=PART_LAST => crate::prefs_ext::stem_part_click(app, sources[(clicked - PART) as usize]),
        STOP => {
            if exporting {
                crate::stem_export::stop(app);
            }
            app.stop_separation();
        }
        SEPARATE => app.separate_loaded(),
        BACK => app.deck.ctrl_tab = crate::c_strip::CUE_LOOP,
        _ => {}
    }
    if let Some(export) = controls.get(EXPORT) {
        crate::ui_stem_export::strip_list(app, ui, export);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_button::tests::{missing, shapes};
    use crate::c_strip::tests::bold_button;
    use crate::c_text::Texts;
    use crate::theme::*;
    use crate::ui_player::{seg_button, sx};
    use egui::{self, pos2, vec2, Align2, Color32, Event, FontId, Key, Modifiers, PointerButton, Pos2, RawInput, Sense, Stroke, ViewportId, ViewportInfo};
    use crate::context::Context;
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    /// As it was drawn before.
    fn old(st: &Stems, ui: &mut Ui, s: Rect) -> u32 {
        let mut done = 0;
        let p = ui.painter().clone();
        let y = s.min.y + 24.0;
        let at = |x: f32, w: f32| Rect::from_center_size(pos2(sx(s, x), y), vec2(w, 26.0));
        let parts = [("VOCAL", hex(0x02DA0C)), ("INST", hex(0xDA1B02)), ("BASS", hex(0xD20090)), ("DRUMS", hex(0x4655FF))];
        let shown = parts.iter().enumerate().filter(|(n, _)| *n != 2 || !st.no_bass);
        p.write(pos2(sx(s, 438.0), y), Align2::RIGHT_CENTER, if st.solo { "SOLO" } else { "MUTE" }, FontId::proportional(10.0), gy(0x8C8C8C));
        for (i, (n, (label, col))) in shown.enumerate() {
            let r = at(474.0 + i as f32 * 50.0, 44.0).shrink2(vec2(0.0, 4.5));
            let resp = crate::c_react::at(ui, r, ui.id().with(("stem", i)), Sense::click());
            p.rect_filled(r, 1.0, crate::ui_feel::hl(&resp, gy(0x0F0F0F), gy(0x1E1E1E)));
            if st.lit[n] {
                p.rect_stroke(r, 1.0, Stroke::new(1.0_f32, *col), egui::StrokeKind::Inside);
            }
            p.write(r.center(), Align2::CENTER_CENTER, *label, FontId::proportional(10.0), if st.lit[n] { *col } else { gy(0x8C8C8C) });
            if resp.clicked() && st.loaded {
                done = PART + n as u32;
            }
        }
        let color: Color32 = if st.error { CAUTION_TX.into() } else { DIM2.c() };
        p.write(pos2(sx(s, 700.0), y), Align2::LEFT_CENTER, &st.status, FontId::proportional(11.5), color);
        if st.busy {
            if bold_button(ui, at(1165.0, 54.0), "stem_stop", "STOP").clicked() {
                done = STOP;
            }
        } else if !st.separated && st.loaded && bold_button(ui, at(1150.0, 84.0), "stem_go", "SEPARATE").clicked() {
            done = SEPARATE;
        }
        if bold_button(ui, at(370.0, 64.0).shrink2(vec2(0.0, 3.0)), "stem_export", "EXPORT").clicked() {
            done = EXPORT;
        }
        if seg_button(ui, at(1222.5, 40.0), "stems_back", "BACK", false).clicked() {
            done = BACK;
        }
        done
    }

    fn some(rng: &mut StdRng) -> Stems {
        let texts = ["", "Loading stems…", "Load a track to separate it into parts.", "Downloading HTDemucs: 41%", "Not separated yet. Model: HTDemucs."];
        Stems {
            loaded: rng.gen_bool(0.8),
            solo: rng.gen(),
            no_bass: rng.gen(),
            lit: rng.gen(),
            busy: rng.gen(),
            separated: rng.gen(),
            error: rng.gen(),
            status: texts[rng.gen_range(0..texts.len())].into(),
            about: rng.gen::<bool>().then(|| "A model".into()),
            tips: false,
        }
    }

    /// The same mouse and keys on the old and the new one: triangles, letters and clicks.
    #[test]
    fn same_as_before() {
        let (mut clicks, mut triangles, mut letters) = (std::collections::BTreeMap::new(), 0, 0);
        let aims = [370, 474, 524, 574, 624, 800, 1130, 1165, 1222];
        for seed in 0..100 {
            let rng = &mut StdRng::seed_from_u64(seed);
            let mut now = some(rng);
            let (scale, width) = ([1.0, 1.25, 1.5, 2.0][rng.gen_range(0..4)], rng.gen_range(1100.0..1700.0));
            let r = Rect::from_min_size(pos2(80.0, 10.0), vec2(width, 48.0));
            let both = [Context::default(), Context::default()];
            both.iter().for_each(|c| crate::theme::apply(c));
            for step in 0..12 {
                if step % 3 == 2 {
                    // (Not the number of parts: the old buttons had the numbers of their places, so what fades would differ.)
                    now = Stems { no_bass: now.no_bass, ..some(rng) };
                }
                let x = (aims[rng.gen_range(0..aims.len())] - 80) as f32 * width / 1220.0 + rng.gen_range(-20.0..20.0);
                let at = pos2(r.min.x + x, r.min.y + rng.gen_range(8.0..40.0));
                let click = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
                let key = |key, pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
                let mut events = vec![Event::PointerMoved(at), click(true), click(false)];
                if step % 4 == 3 {
                    events = (0..rng.gen_range(1..9)).flat_map(|_| [key(Key::Tab, true), key(Key::Tab, false)]).chain([key(Key::Enter, true), key(Key::Enter, false)]).collect();
                }
                for (n, event) in events.into_iter().enumerate() {
                    let [a, b] = [0, 1].map(|i| {
                        let input = RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width + 120.0, 70.0))),
                            viewports: std::iter::once((ViewportId::ROOT, ViewportInfo { native_pixels_per_point: Some(scale), ..Default::default() })).collect(),
                            time: Some(step as f64 * 2.0 + n as f64 * 0.05),
                            events: vec![event.clone()],
                            ..Default::default()
                        };
                        let mut clicked = 0;
                        let out = both[i].run(input, |ctx| {
                            crate::ui::bare_panel(ctx, |ui| clicked = if i == 0 { old(&now, ui, r) } else { now.show(ui, r).0 });
                        });
                        let (flat, letters) = shapes(&both[i], out.shapes, scale);
                        (clicked, flat, letters)
                    });
                    let what = format!("seed {seed}, step {step}.{n}, scale {scale}, width {width}, {at:?}, {now:?}");
                    assert_eq!(a.0, b.0, "{what}");
                    let left = missing(&a.1, &b.1);
                    assert!(a.1.len() == b.1.len() && left.is_empty(), "{} {} {left:?} {what}", a.1.len(), b.1.len());
                    assert_eq!(a.2, b.2, "{what}");
                    if a.0 != 0 {
                        *clicks.entry(a.0).or_insert(0) += 1;
                    }
                    triangles += a.1.len() / 3;
                    letters += a.2.len() / 4;
                }
            }
        }
        println!("clicks {clicks:?}, {triangles} triangles, {letters} letters");
        // Everything that can be clicked was.
        assert!((PART..=PART_LAST).chain(STOP..=BACK).all(|n| clicks.contains_key(&n)));
    }
}
