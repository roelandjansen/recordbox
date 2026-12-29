//! The pad area of a Performance deck: rekordbox's `MemoryCuePanel` with its pad views and the
//! pad mode pull-down (`checks/re-7.2.19/pads-sampler-automix.md`, section A).
//!
//! Geometry is from rekordbox 7.2.19's layout code for 2Deck / 4Deck Horizontal and from the
//! references `performance/01` and `03`:
//! - `MemoryCuePanel::resized` (0x10067fdd8): the pad area is the panel less 78 pt for the
//!   loop box, 87 pt tall (77 with four decks); the pull-down is 70 x 20, 3 pt under it, at
//!   the end away from the loop box; a mode's own controls are 18 pt tall in the same row at
//!   the other end.
//! - LIST Display (the default without a controller): pads in columns of four, two columns
//!   showing, the rest reached with a 5 pt scroll bar under them (`MemoryCueScrollBarLook
//!   AndFeel`: a 2 pt #323232 track with a 3 pt #555555 thumb). `HotCueTab::resized`
//!   (0x10068bd60), `BeatJumpView::resized` (0x101dd9d4c), `BeatLoopView::resized`
//!   (0x101240338), `KeyShiftView::resized` (0x101d6289c), `SlicerView::resized` (0x100743934),
//!   `ActiveCensorView::resized` (0x101083c80).
//! - PAD Display: 2 x 4 pads (2 x 2 cells for BEAT JUMP) and a page control.
//! - Colours are rekordbox's dark theme: pads #0F0F0F (id 0x30000A6), their text #FFFFFF
//!   (0x30000A4) or #323232 when off (0x30000A5), a lit pad's outline #1473EB (0x30000A7).
//!   Pad labels are Arial 12 (14 in PAD Display).

use crate::c_bar::Bars;
use crate::c_button::Buttons;
use crate::c_tip::Tips;
use crate::c_menu::Items;
use crate::app::*;
use crate::c_text::Texts;
use crate::pads::*;
use crate::theme::*;
use eframe::egui;
use egui::{pos2, vec2, Align2, Color32, FontId, Painter, Pos2, Rect, Sense, Stroke, Ui};

/// How wide the place of the scroll bar is.
const BAR: f32 = 5.0;

/// Where things are in one deck's pad panel.
#[derive(Clone, Copy)]
struct Geom {
    /// The pads' viewport.
    area: Rect,
    /// The pull-down.
    pull: Rect,
    /// Top of the 18 pt control row.
    ctrl_y: f32,
    /// A left-hand deck (1 or 3): pull-down at the left, controls at the right.
    left: bool,
    c4: bool,
    /// 2Deck Vertical: the LIST views run down one column (`v2_list`).
    v2: bool,
}

impl Geom {
    fn new(r: Rect, n: u8, c4: bool) -> Geom {
        let left = n % 2 == 0;
        // 2Deck Vertical (`MemoryCuePanel::resized`, layout 274): the views get W - 78 x
        // H - 43 from y 10 (160 pt) and the pull-down sits at H - 30 (173 pt into the deck's
        // lower part; reference 02).
        if crate::ui_perf_layouts::dk(c4) == crate::ui_perf_layouts::Dk::V2 {
            // (W - 78 is 269 pt at the reference size: 264 pt pads, then the 5 pt scroll
            // strip; the pads rect handed in for deck 2 is 5 pt narrower than that.)
            let area = Rect::from_min_size(r.min, vec2(r.width().floor().max(264.0 + BAR), 160.0));
            let pull = Rect::from_min_size(pos2(if left { area.min.x - 2.0 } else { area.max.x + 2.0 - 70.0 }, area.min.y + 163.0), vec2(70.0, 20.0));
            return Geom { area, pull, ctrl_y: pull.min.y + 2.0, left, c4, v2: true };
        }
        let ah = if c4 { 77.0 } else { 87.0 };
        let area = Rect::from_min_size(r.min, vec2(r.width().floor(), ah));
        let pull = Rect::from_min_size(pos2(if left { area.min.x - 2.0 } else { area.max.x + 2.0 - 70.0 }, area.max.y + 3.0), vec2(70.0, 20.0));
        Geom { area, pull, ctrl_y: area.max.y + 5.0, left, c4, v2: false }
    }
    /// How the pads are placed. `grid`: PAD Display.
    fn form(&self, grid: bool) -> crate::c_perf_pads::Form {
        use crate::c_perf_pads::Form;
        if grid { Form::Grid } else if self.v2 { Form::Column } else { Form::List }
    }
    /// A control strip `w` wide at the end opposite the pull-down.
    fn ctrl(&self, w: f32) -> Rect {
        let x = if self.left { self.area.max.x - w } else { self.area.min.x };
        Rect::from_min_size(pos2(x, self.ctrl_y), vec2(w, 18.0))
    }
    /// A control `w` wide `off` pt after the pull-down's outer edge (for KEYBOARD).
    fn beside_pull(&self, off: f32, w: f32) -> Rect {
        let x = if self.left { self.area.min.x + off } else { self.area.max.x - off - w };
        Rect::from_min_size(pos2(x, self.ctrl_y), vec2(w, 18.0))
    }
}

/// Arial at `size` pt, the face of rekordbox's pad labels (registered in theme.rs; the
/// interface's own face where the theme is not applied, as in tests).
fn arial(ui: &Ui, size: f32) -> FontId {
    // (JUCE gives a font's height; Arial's point size is 0.87 of it.)
    let size = size * 0.87;
    let fam = egui::FontFamily::Name("arial".into());
    if ui.ctx().fonts(|f| f.families().contains(&fam)) { FontId::new(size, fam) } else { FontId::proportional(size) }
}

/// The pull-down's rectangle and the pads' viewport of deck `n` (for the scripted run).
pub fn layout_of(r: Rect, n: u8, c4: bool) -> (Rect, Rect) {
    let g = Geom::new(r, n, c4);
    (g.area, g.pull)
}

/// Hook at the top of `ui_perf::pads`: draws the whole pad area for the modes this file owns
/// and returns true. For the modes drawn there (STEMS, SAMPLER, SEQ. CALL, PAD FX) it returns
/// false, and `pull_down` is called after their pads.
pub fn host(app: &mut App, ui: &mut Ui, r: Rect, n: u8, c4: bool) -> bool {
    app.pads.rects[(n as usize).min(3)] = r;
    app.pads.c4 = c4;
    app.pads_tick();
    let mode = app.pad_mode();
    slicer_overlay(app, ui);
    censor_overlay(app, ui);
    if !mode.own_view() {
        return false;
    }
    let g = Geom::new(r, n, c4);
    // (The panel behind the pads is #1E1E1E, as in the references.)
    ui.painter().rect_filled(Rect::from_min_max(g.area.min, pos2(g.area.max.x, g.pull.max.y)).expand2(vec2(2.0, 1.0)), 0.0, BG2);
    let pad_layout = app.pads_pad_layout();
    match mode {
        // (SP.SCRATCH, which only controllers have, has no pads of its own.)
        PadMode::HotCue | PadMode::SamplerScratch => crate::c_perf_pads::hot_cues(app, ui, g.area, n, g.form(pad_layout), false),
        PadMode::BeatJump => crate::c_label_pads::beat_jump(app, ui, g.area, g.ctrl(50.0), n, g.form(pad_layout)),
        PadMode::BeatLoop => crate::c_label_pads::beat_loop(app, ui, g.area, n, g.form(pad_layout)),
        PadMode::KeyShift => crate::c_label_pads::keys(app, ui, g.area, g.ctrl(50.0), n, g.form(pad_layout), false),
        PadMode::Keyboard => {
            crate::c_label_pads::keyboard_cue(app, ui, g.beside_pull(84.0, 65.0), n);
            // While it is edited, the pads for HOT CUE choose the cue.
            if app.pads.deck[(n as usize).min(3)].key_edit {
                crate::c_perf_pads::hot_cues(app, ui, g.area, n, g.form(pad_layout), true);
            } else {
                crate::c_label_pads::keys(app, ui, g.area, g.ctrl(50.0), n, g.form(pad_layout), true);
            }
        }
        PadMode::Slicer => crate::c_label_pads::slicer(app, ui, g.area, g.ctrl(194.0), n, g.form(pad_layout)),
        PadMode::ActiveCensor => crate::c_label_pads::censor(app, ui, g.area, g.ctrl(120.0), n, g.form(pad_layout)),
        PadMode::User(u) => crate::c_label_pads::user(app, ui, g.area, n, g.form(false), u),
        PadMode::MemoryCue => crate::c_perf_pads::memory_cues(app, ui, g.area, n, g.form(false)),
        // --- PAD FX (the FX track): its pad view is drawn by `ui_perf::pads` for
        // `pads::PAD_FX_CODE`; see `PadMode::own_view`. Nothing to do here.
        PadMode::PadFx | PadMode::Stems | PadMode::Sampler | PadMode::SeqCall => {}
    }
    pull_down_at(app, ui, g, n);
    true
}

/// Hook in `ui_perf::pads` after the pads it draws itself: the pull-down, and the page
/// control of the SAMPLER pads.
pub fn pull_down(app: &mut App, ui: &mut Ui, r: Rect, n: u8, c4: bool) {
    let g = Geom::new(r, n, c4);
    if app.pad_mode() == PadMode::Sampler {
        // Pads 1-8 or 9-16.
        let page = app.deck.x.pad_page.min(1);
        if let Some(up) = crate::c_label_pads::pages(ui, g.ctrl(50.0), page > 0, page < 1, "Page", app.prefs.tooltips) {
            app.deck.x.pad_page = if up { 1 } else { 0 };
        }
    }
    pull_down_at(app, ui, g, n);
}

/// The pad mode pull-down: rekordbox's eleven modes in its order, the current one ticked,
/// then the USER modes the Pad Editor lists.
fn pull_down_at(app: &mut App, ui: &mut Ui, g: Geom, n: u8) {
    let mode = app.pad_mode();
    let Some(resp) = crate::c_perf_pads::mode_button(ui, g.pull, &mode.label(), app.prefs.tooltips) else { return };
    let ctx = app.pad_select_ctx();
    let stems_on = app.prefs.show_stems;
    // (The lower decks of the 4-deck layouts open the menu upwards, over their pads: below
    // them there is only the browser. JUCE's `PopupMenu` puts it where it fits.)
    let up = g.c4 && n >= 2;
    let pid = ui.id().with(("dropdown", "padmodepop"));
    if resp.clicked() {
        crate::c_list::toggle(ui.ctx(), pid);
    }
    let side = if up { egui::AboveOrBelow::Above } else { egui::AboveOrBelow::Below };
    crate::c_list::show(ui, pid, &resp, side, crate::c_list::Closes::Elsewhere, |ui| {
        ui.set_min_width(160.0);
        let mut pick = None;
        for m in menu_for(ctx) {
            let (enabled, why) = match m {
                PadMode::Stems if !stems_on => (false, "Enable the STEMS Function in Preferences > Extensions > STEMS."),
                PadMode::PadFx if !PAD_FX_READY => (false, "PAD FX is not built in recordbox yet."),
                _ => (true, ""),
            };
            let label = if mode == m { format!("✔ {}", m.label()) } else { format!("    {}", m.label()) };
            if ui.item_on_if(enabled, mode == m, label).tip_disabled(why).clicked() {
                pick = Some(m);
            }
        }
        let users: Vec<u8> = (0..8u8).filter(|u| app.prefs.pads.user_shown[*u as usize]).collect();
        if !users.is_empty() {
            ui.line();
            for u in users {
                let m = PadMode::User(u);
                let label = if mode == m { format!("✔ {}", m.label()) } else { format!("    {}", m.label()) };
                if ui.item_on(mode == m, label).clicked() {
                    pick = Some(m);
                }
            }
        }
        // (In rekordbox SAMPLER is a pad mode of the controllers only; recordbox has no
        // controller pads, so it is offered here, and the Pad Editor with it: rekordbox
        // opens that from the PAD button of its top bar.)
        ui.line();
        let label = if mode == PadMode::Sampler { "✔ SAMPLER" } else { "    SAMPLER" };
        if ui.item_on(mode == PadMode::Sampler, label).clicked() {
            pick = Some(PadMode::Sampler);
        }
        if ui.item_on(false, "    PAD EDITOR...").tip("Open/Close the PAD EDITOR window.").clicked() {
            app.pads.editor_open = !app.pads.editor_open;
            crate::c_list::close(ui.ctx());
        }
        if let Some(m) = pick {
            app.set_pad_mode(m);
            crate::c_list::close(ui.ctx());
        }
    });
    let _ = n;
    pad_editor(app, ui);
}

// ------------------------------------------------------------------------------- SLICER

/// The slicer on the enlarged waveform: the domain's eight sections, the one sounding, and
/// the background position while a section is held.
fn slicer_overlay(app: &mut App, ui: &mut Ui) {
    let n = (app.px.active as usize).min(3);
    let s = &app.pads.deck[n].slicer;
    if !s.active {
        return;
    }
    let Some((r, pos, pps)) = app.deck.detail_map else { return };
    let p = ui.painter().with_clip_rect(r);
    let x_of = |t: f64| r.center().x + ((t - pos) * pps) as f32;
    let (now, rolling) = app.slicer_now();
    let s = &app.pads.deck[n].slicer;
    for k in 0..8usize {
        let (x0, x1) = (x_of(s.b[k]), x_of(s.b[k + 1]));
        if x1 < r.min.x || x0 > r.max.x {
            continue;
        }
        let sec = Rect::from_min_max(pos2(x0, r.min.y), pos2(x1, r.max.y));
        let lit = now == Some(k);
        p.rect_filled(sec, 0.0, if lit { Color32::from_rgba_unmultiplied(20, 115, 235, if rolling { 90 } else { 50 }) } else { Color32::from_rgba_unmultiplied(255, 255, 255, if k % 2 == 0 { 16 } else { 8 }) });
        p.line_segment([pos2(x0, r.min.y), pos2(x0, r.max.y)], Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 120)));
        p.write(pos2(x0 + 4.0, r.min.y + 3.0), Align2::LEFT_TOP, format!("{}", k + 1), FontId::proportional(9.0), Color32::from_rgba_unmultiplied(255, 255, 255, 200));
    }
    let xe = x_of(s.b[8]);
    p.line_segment([pos2(xe, r.min.y), pos2(xe, r.max.y)], Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 120)));
    // The background position (where the track would be).
    let bg = {
        let st = app.player.state.lock();
        let sr = st.audio.as_ref().map(|a| a.sr as f64).unwrap_or(44100.0);
        st.pads.slicer.bg.map(|b| b / sr)
    };
    if let Some(t) = bg {
        let x = x_of(t);
        p.line_segment([pos2(x, r.min.y), pos2(x, r.max.y)], Stroke::new(1.5_f32, hex(0xFFD80A)));
    }
}

// ------------------------------------------------------------------------------- ACT. CENSR

/// The censored regions on the enlarged waveform, and an in point that waits for its OUT.
fn censor_overlay(app: &mut App, ui: &mut Ui) {
    let n = (app.px.active as usize).min(3);
    let c = &app.pads.deck[n].censor;
    if c.regions.is_empty() && c.pending_in.is_none() {
        return;
    }
    // (Shown with the censor's pads, or while it is switched on.)
    if app.pad_mode() != PadMode::ActiveCensor && !c.on {
        return;
    }
    let Some((r, pos, pps)) = app.deck.detail_map else { return };
    let p = ui.painter().with_clip_rect(r);
    let x_of = |t: f64| r.center().x + ((t - pos) * pps) as f32;
    // (`activeCenserOn.svg` is #93850E, `activeCenserOff.svg` #969696.)
    let col = if c.on { Color32::from_rgba_unmultiplied(147, 133, 14, 110) } else { Color32::from_rgba_unmultiplied(150, 150, 150, 70) };
    for reg in &c.regions {
        let (x0, x1) = (x_of(reg.a), x_of(reg.b));
        if x1 < r.min.x || x0 > r.max.x {
            continue;
        }
        p.rect_filled(Rect::from_min_max(pos2(x0, r.min.y), pos2(x1.max(x0 + 1.0), r.max.y)), 0.0, col);
    }
    if let Some(t) = c.pending_in {
        let x = x_of(t);
        p.line_segment([pos2(x, r.min.y), pos2(x, r.max.y)], Stroke::new(1.5_f32, hex(0x93850E)));
    }
}

/// The Pad Editor (rekordbox opens it with PAD in the top bar), laid out as rekordbox's
/// `PadEditorComponent` (`pads::editor_geo`, traced): the ASSIGN 1 / ASSIGN 2 tabs, the eight
/// PERFORMANCE MODE buttons (the mode each of a controller's pad mode buttons selects), the
/// TEMPLATES button and the sixteen PERFORMANCE PADS of the mode picked; a USER mode's pads
/// can be changed with their pull-down.
fn pad_editor(app: &mut App, ui: &mut Ui) {
    if !app.pads.editor_open {
        return;
    }
    // (Drawn once per frame, whichever deck comes first.)
    let frame = ui.ctx().cumulative_pass_nr();
    let seen = ui.ctx().data_mut(|d| {
        let last = d.get_temp::<u64>(egui::Id::new("pad_editor_frame"));
        d.insert_temp(egui::Id::new("pad_editor_frame"), frame);
        last == Some(frame)
    });
    if seen {
        return;
    }
    use crate::pads::editor_geo as eg;
    static MODES: std::sync::OnceLock<Vec<ModeEntry>> = std::sync::OnceLock::new();
    let modes = MODES.get_or_init(read_mode_csv);
    // The eight buttons' modes for the assign shown (rekordbox's `select` column by default).
    let assign = (app.prefs.pads.editor_assign as usize).min(1);
    while app.prefs.pads.editor_modes.len() < 2 {
        let defaults: Vec<String> = (1..=8u8).map(|k| modes.iter().find(|m| m.select == Some(k)).map(|m| m.function.clone()).unwrap_or_default()).collect();
        app.prefs.pads.editor_modes.push(defaults);
    }
    let slot = (app.prefs.pads.editor_slot as usize).min(7);
    let slot_fn = app.prefs.pads.editor_modes[assign].get(slot).cloned().unwrap_or_default();
    let user_of = |f: &str| f.strip_prefix("User").and_then(|n| n.parse::<usize>().ok()).filter(|n| (1..=8).contains(n)).map(|n| n - 1);
    let text_of = |f: &str| modes.iter().find(|m| m.function == f).map(|m| m.text.clone()).unwrap_or_else(|| f.to_string());
    let mut open = true;
    let mut changed = false;
    // (The PAD EDITOR window keeps its fixed dark colours, so it is drawn Dark in Light: its
    // colours in rekordbox's Light appearance were not traced.)
    let _pe_dark = crate::theme::dark_scope(true);
    egui::Window::new(egui::RichText::new("PAD EDITOR").color(TEXT.0)).id(egui::Id::new("pad_editor")).open(&mut open).resizable(false).collapsible(false).frame(egui::Frame::window(&ui.ctx().style()).inner_margin(0.0).fill(hex(eg::BG))).show(ui.ctx(), |ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(eg::W, eg::H), Sense::hover());
        let o = rect.min;
        let at = |g: (f32, f32, f32, f32)| Rect::from_min_size(o + vec2(g.0, g.1), vec2(g.2, g.3));
        let p = ui.painter().clone();
        p.rect_filled(rect, 0.0, hex(eg::BG));
        p.rect_filled(Rect::from_min_size(o, vec2(eg::W, eg::TAB_H)), 0.0, hex(eg::STRIP));
        // Tabs: 124 wide, no overlap; the front one in the window's colour, the other #191919;
        // text 0.45 of the bar's height.
        for (k, name) in ["ASSIGN 1", "ASSIGN 2"].iter().enumerate() {
            let tr = at((124.0 * k as f32, 0.0, 124.0, eg::TAB_H));
            let resp = ui.interact(tr, ui.id().with(("petab", k)), Sense::click());
            let front = k == assign;
            p.rect_filled(tr, 0.0, if front { hex(eg::BG) } else { hex(eg::FILL) });
            p.write(tr.center(), Align2::CENTER_CENTER, *name, arial(ui, eg::TAB_H * 0.45), if front { WHITE.c() } else { hex(eg::TEXT) });
            if resp.clicked() && !front {
                app.prefs.pads.editor_assign = k as u8;
                changed = true;
            }
        }
        let label_font = arial(ui, 12.0);
        p.write(o + vec2(25.0, eg::MODE_LABEL_Y + eg::LABEL_H / 2.0), Align2::LEFT_CENTER, "PERFORMANCE MODE", label_font.clone(), hex(eg::TEXT));
        p.write(o + vec2(25.0, eg::PADS_LABEL_Y + eg::LABEL_H / 2.0), Align2::LEFT_CENTER, "PERFORMANCE PADS", label_font, hex(eg::TEXT));
        // The eight mode buttons: outlined, square; the picked one in blue; the pull-down
        // (`pullDown.svg` at 122, 4, 10 x 16) lists the modes of `Mode.pad.csv`.
        let mode_font = arial(ui, 14.0);
        for i in 0..8usize {
            let br = at(eg::mode_button(i));
            let resp = ui.interact(br, ui.id().with(("pemode", i)), Sense::click());
            let on = i == slot;
            let f = app.prefs.pads.editor_modes[assign].get(i).cloned().unwrap_or_default();
            p.rect_filled(br, 0.0, hex(eg::FILL));
            p.rect_stroke(br, 0.0, Stroke::new(1.0_f32, if on { hex(eg::ON) } else { hex(eg::OUTLINE) }), egui::StrokeKind::Inside);
            let col = if on { hex(eg::ON) } else { hex(eg::TEXT) };
            p.with_clip_rect(br).write(br.min + vec2(10.0, br.height() / 2.0), Align2::LEFT_CENTER, text_of(&f), mode_font.clone(), col);
            let arrow = Rect::from_min_size(br.min + vec2(122.0, 4.0), vec2(10.0, 16.0));
            triangle_down(&p, arrow.center(), 7.0, 4.0, col);
            if resp.clicked() {
                if ui.input(|i| i.pointer.interact_pos()).is_some_and(|pp| pp.x >= br.min.x + 110.0) {
                    crate::c_list::toggle(ui.ctx(), egui::Id::new(("pemodepop", i)));
                }
                app.prefs.pads.editor_slot = i as u8;
                changed = true;
            }
            crate::c_list::show(ui, egui::Id::new(("pemodepop", i)), &resp, egui::AboveOrBelow::Below, crate::c_list::Closes::Click, |ui| {
                ui.set_min_width(160.0);
                for m in modes.iter() {
                    if m.kind == "separator" {
                        ui.line();
                        continue;
                    }
                    if !m.mode {
                        continue;
                    }
                    if ui.item_on(m.function == f, &m.text).clicked() {
                        if let Some(v) = app.prefs.pads.editor_modes[assign].get_mut(i) {
                            *v = m.function.clone();
                        }
                        changed = true;
                    }
                }
            });
        }
        // TEMPLATES: copies a template's sixteen pads into the USER mode picked (rounded
        // corners 2, no outline; its arrow 10 x 4 at 122, 13).
        let tr = at(eg::TEMPLATES);
        let user = user_of(&slot_fn);
        let tresp = ui.interact(tr, ui.id().with("petemplates"), Sense::click());
        p.rect_filled(tr, 2.0, hex(eg::FILL));
        let tcol = if user.is_some() { hex(eg::TEXT) } else { gy(0x646464) };
        p.write(tr.min + vec2(10.0, tr.height() / 2.0), Align2::LEFT_CENTER, "TEMPLATES", mode_font.clone(), tcol);
        triangle_down(&p, tr.min + vec2(127.0, 15.0), 10.0, 4.0, tcol);
        if tresp.clicked() && user.is_some() {
            crate::c_list::toggle(ui.ctx(), egui::Id::new("petemplpop"));
        }
        crate::c_list::show(ui, egui::Id::new("petemplpop"), &tresp, egui::AboveOrBelow::Below, crate::c_list::Closes::Click, |ui| {
            ui.set_min_width(180.0);
            for m in modes.iter().filter(|m| m.template) {
                if ui.push(&m.text).clicked() {
                    if let Some(u) = user {
                        let items = match user_of(&m.function) {
                            Some(src) => app.user_items(src),
                            None => mode_items(&m.function),
                        };
                        for (k, it) in items.iter().enumerate().take(16) {
                            app.user_set_item(u, k, Some((&it.function, &it.value)));
                        }
                    }
                }
            }
        });
        // The sixteen pads: the function (Arial Bold 14 at 10, 0, 120 x 29) and the value
        // under it; a USER mode's pads have a pull-down (10 x 16 at 122, 6).
        let items: Vec<PadItem> = match user {
            Some(u) => app.user_items(u),
            None => mode_items(&slot_fn),
        };
        let functions = pad_functions();
        let bold = egui::FontId::new(14.0 * 0.87, egui::FontFamily::Proportional);
        for k in 0..16usize {
            let pr = at(eg::pad(k));
            p.rect_filled(pr, 2.0, hex(eg::FILL));
            let Some(it) = items.get(k) else { continue };
            let name = functions.iter().find(|f| f.0 == it.function).map(|f| f.1.to_string()).unwrap_or_else(|| text_of(&it.function));
            let pc = p.with_clip_rect(pr);
            pc.write(pr.min + vec2(10.0, 14.5), Align2::LEFT_CENTER, &name, bold.clone(), hex(eg::TEXT));
            pc.write(pr.min + vec2(10.0, 45.0), Align2::LEFT_CENTER, &it.value, arial(ui, 12.0), WHITE.c());
            if let Some(u) = user {
                let ar = Rect::from_min_size(pr.min + vec2(122.0, 6.0), vec2(10.0, 16.0));
                triangle_down(&p, ar.center(), 7.0, 4.0, hex(eg::TEXT));
                let resp = ui.interact(pr, ui.id().with(("pepad", k)), Sense::click());
                if resp.clicked() {
                    crate::c_list::toggle(ui.ctx(), egui::Id::new(("pepadpop", k)));
                }
                crate::c_list::show(ui, egui::Id::new(("pepadpop", k)), &resp, egui::AboveOrBelow::Below, crate::c_list::Closes::Elsewhere, |ui| {
                    ui.set_min_width(170.0);
                    for (f, fname, values) in &functions {
                        ui.menu(*fname, |ui| {
                            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                                for v in values {
                                    if ui.item_on(it.function == *f && it.value == *v, v).clicked() {
                                        app.user_set_item(u, k, Some((f, v)));
                                        ui.close_menu();
                                    }
                                }
                            });
                        });
                    }
                    ui.line();
                    if ui.item("Reset").clicked() {
                        app.user_set_item(u, k, None);
                        ui.close_menu();
                    }
                });
            }
        }
        // (USER modes listed in the decks' pull-down: those assigned to a button.)
    });
    // A USER mode assigned to one of the buttons is listed in the decks' pad mode pull-down.
    let mut shown = [false; 8];
    for f in app.prefs.pads.editor_modes.iter().flatten() {
        if let Some(u) = f.strip_prefix("User").and_then(|n| n.parse::<usize>().ok()).filter(|n| (1..=8).contains(n)) {
            shown[u - 1] = true;
        }
    }
    if shown != app.prefs.pads.user_shown {
        app.prefs.pads.user_shown = shown;
        changed = true;
    }
    if changed {
        app.save_prefs();
    }
    if !open {
        app.pads.editor_open = false;
    }
}

/// A small downward triangle (`pullDown.svg`).
fn triangle_down(p: &Painter, c: Pos2, w: f32, h: f32, col: Color32) {
    p.add(egui::Shape::convex_polygon(vec![pos2(c.x - w / 2.0, c.y - h / 2.0), pos2(c.x + w / 2.0, c.y - h / 2.0), pos2(c.x, c.y + h / 2.0)], col, Stroke::NONE));
}

// ------------------------------------------------------------------------------- Preferences

