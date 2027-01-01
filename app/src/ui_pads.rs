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
use crate::c_draw::Draw;
use crate::c_tip::Tips;
use crate::c_menu::Items;
use crate::app::*;
use crate::pads::*;
use crate::theme::*;
use crate::gui::{pos2, vec2, Rect};
use crate::ui::Ui;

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
    if !mode.own_view() {
        return false;
    }
    let g = Geom::new(r, n, c4);
    // (The panel behind the pads is #1E1E1E, as in the references.)
    ui.painter().fill(Rect::from_min_max(g.area.min, pos2(g.area.max.x, g.pull.max.y)).expand2(vec2(2.0, 1.0)), 0.0, BG2);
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
    let side = if up { crate::gui::AboveOrBelow::Above } else { crate::gui::AboveOrBelow::Below };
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
}

// ------------------------------------------------------------------------------- Preferences

