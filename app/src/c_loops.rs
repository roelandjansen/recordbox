//! The buttons for the loop of a player, from the C library (c/ui/loops.h). They are in the strip of c_strip.rs and in
//! the row of c_deck_row.rs. Here is only what they tell, what they do, and the list of the lengths.

use crate::wake::Again as _;
use crate::input::Seen as _;
use crate::app::App;
use crate::c_panel::Controls;
use crate::ui::Ui;

// The controls, after the first one that the panel has for them.
const SHORTER: u32 = 0;
const FIELD: u32 = 1;
const SIZES: u32 = 2;
const LONGER: u32 = 3;
const IN: u32 = 4;
const OUT: u32 = 5;
const RELOOP: u32 = 6;

#[repr(C)]
pub struct RawLoops {
    automatic: bool,
    looping: bool,
    loop_start: bool,
    can_reloop: bool,
    moves: u32,
    blink: bool,
    beats: *const u8,
    beats_length: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Loops {
    pub automatic: bool,
    pub looping: bool,
    pub loop_start: bool,
    pub can_reloop: bool,
    /// The end of the loop that the arrow keys move: 1 the start, 2 the end.
    pub moves: u8,
    pub blink: bool,
    /// The length.
    pub beats: String,
}

impl Loops {
    pub fn of(app: &App, ui: &Ui) -> Self {
        Loops {
            automatic: app.prefs.loop_auto,
            looping: app.loop_active().is_some(),
            loop_start: app.deck.loop_in.is_some(),
            can_reloop: app.deck.last_loop.is_some(),
            moves: app.deck.x.loop_adjust,
            blink: (ui.seen(|i| i.time) * 2.5) as i64 % 2 == 0,
            beats: crate::player_ext::beats_text(app.prefs.loop_beats),
        }
    }

    /// It has a pointer to the text.
    pub fn raw(&self) -> RawLoops {
        RawLoops {
            automatic: self.automatic,
            looping: self.looping,
            loop_start: self.loop_start,
            can_reloop: self.can_reloop,
            moves: self.moves as u32,
            blink: self.blink,
            beats: self.beats.as_ptr(),
            beats_length: self.beats.len(),
        }
    }

    /// After they were shown. `clicked`: the control that was; `first`: the first of these.
    pub fn done(&self, app: &mut App, ui: &mut Ui, controls: &Controls, clicked: u32, first: u32) {
        if self.moves != 0 && controls.get(first + IN).is_some() {
            ui.ctx().again_after(std::time::Duration::from_millis(100));
        }
        match clicked.checked_sub(first) {
            Some(SHORTER) => app.resize_loop(0.5),
            Some(FIELD) if self.looping => app.loop_exit(),
            Some(FIELD) => app.auto_loop(app.prefs.loop_beats),
            Some(LONGER) => app.resize_loop(2.0),
            Some(IN) => app.loop_in_pressed(),
            Some(OUT) => app.loop_out_pressed(),
            Some(RELOOP) => app.exit_reloop(),
            _ => {}
        }
        if let Some(sizes) = controls.get(first + SIZES) {
            crate::ui_browser::dropdown(ui, sizes, "lsizepop", |ui| crate::ui_player2::loop_size_menu(app, ui));
        }
    }
}
