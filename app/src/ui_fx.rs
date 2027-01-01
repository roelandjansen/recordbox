//! The FX panel of PERFORMANCE mode: FX1 and FX2, each with its assign buttons, multi mode
//! (three effect slots: name = on/off, list, LEVEL/DEPTH, `<` value `>`) or single mode (one
//! effect with LEVEL/DEPTH, `<` value `>`, two knobs, two buttons and a snapshot), RELEASE FX
//! (press and hold) and the FX tempo (AUTO / TAP); under it the CFX row in single or multi
//! mode. Positions measured on rekordbox 7.2.19 at 1512 pt
//! (`rekordbox-reference/performance/06-fx.jpg`): the row is 52 pt tall, a unit 756 pt wide.
//! The photo covers multi mode with CFX single. The single-mode slot,
//! expanded rows, master and MERGE FX use the native layout rectangles.
//!
//! The panel's choices are kept between sessions (`FxSaved`, in recordbox's own settings),
//! holding what rekordbox keeps in its FxUnitSettings file.

pub(crate) mod release;

use crate::app::*;
use crate::fx::{self, Kind, UnitParams};
use crate::gui::{pos2, vec2, Rect};
use crate::ui::Ui;
use serde::{Deserialize, Serialize};

/// RbxEffectPanel::getDefaultPanelHeight includes the 3 pt gutter below the controls.
/// MainComponent places its separate MFXPanel immediately underneath it.
const MFX_ROW_H: f32 = 33.0;

fn panel_height(rows: (bool, bool)) -> f32 {
    if rows == (true, true) { 79.0 } else { 77.0 }
}

pub fn fx_h(app: &App) -> f32 {
    panel_height(app.prefs.rb.fx_rows()) + if app.prefs.fx.mfx.enabled { MFX_ROW_H } else { 0.0 }
}

/// A single-mode snapshot: knob 1, knob 2, button 1, button 2.
pub type Snap = (f32, f32, bool, bool);

/// One FX unit as the interface holds it.
pub struct FxUi {
    pub params: UnitParams,
    /// Index into each multi slot's beat table, and single mode's.
    pub idx: [usize; 3],
    pub one_idx: usize,
    /// The beat index each effect was left at (by its place in `fx::INFO`): the three multi
    /// slots, then single mode.
    pub beats: [[u8; 36]; 4],
    /// Single mode's snapshot of each effect.
    pub snaps: [Option<Snap>; 36],
    pub release: release::Control,
    pub tempo: release::Tempo,
}

fn pos(k: Kind) -> usize {
    fx::INFO.iter().position(|i| i.kind == k).unwrap_or(0)
}

impl FxUi {
    pub fn new() -> FxUi {
        let params = UnitParams::new();
        let defaults: [u8; 36] = std::array::from_fn(|i| fx::INFO[i].def as u8);
        let idx = [fx::beat_table(params.slots[0].kind).1, fx::beat_table(params.slots[1].kind).1, fx::beat_table(params.slots[2].kind).1];
        FxUi { params, idx, one_idx: fx::beat_table(params.one.kind).1, beats: [defaults; 4], snaps: [None; 36], release: Default::default(), tempo: Default::default() }
    }

    /// Put effect `k` in slot `s` (0..2 = the multi slots, 3 = single mode): switched off,
    /// at the beat value it was left at; single mode takes the effect's snapshot.
    pub fn set_kind(&mut self, s: usize, k: Kind) {
        let table = fx::beat_table(k).0;
        let idx = (self.beats[s][pos(k)] as usize).min(table.len().saturating_sub(1));
        let mut sp = fx::SlotParams::new(k);
        sp.value = table.get(idx).copied().unwrap_or(0.0);
        if s < 3 {
            sp.level = self.params.slots[s].level;
            self.params.slots[s] = sp;
            self.idx[s] = idx;
        } else {
            sp.level = self.params.one.level;
            if let Some((a, b, c, d)) = self.snaps[pos(k)] {
                sp.knob = [a, b];
                sp.btn = [c, d];
            }
            self.params.one = sp;
            self.one_idx = idx;
        }
    }

    pub fn set_index(&mut self, s: usize, idx: usize) {
        let sp = if s < 3 { &mut self.params.slots[s] } else { &mut self.params.one };
        let table = fx::beat_table(sp.kind).0;
        if table.is_empty() {
            return;
        }
        let idx = idx.min(table.len() - 1);
        sp.value = table[idx];
        self.beats[s][pos(sp.kind)] = idx as u8;
        if s < 3 {
            self.idx[s] = idx;
        } else {
            self.one_idx = idx;
        }
    }

    /// Single mode's snapshot of the effect that is chosen.
    pub fn snapshot(&self) -> Option<Snap> {
        self.snaps[pos(self.params.one.kind)]
    }

    pub fn keep(&mut self, snap: Snap) {
        self.snaps[pos(self.params.one.kind)] = Some(snap);
    }

    /// What is kept between sessions.
    pub fn saved(&self) -> UnitSaved {
        let by_id = |slot: usize, single: bool, n: usize| -> Vec<u8> { (0..n).map(|id| fx::from_id(id as i64, single).map(|k| self.beats[slot][pos(k)]).unwrap_or(0)).collect() };
        UnitSaved {
            single_shown: self.params.single,
            single_fx: fx::info_of(self.params.one.kind).single_id,
            single_beat: by_id(3, true, 34),
            multi_fx: std::array::from_fn(|s| fx::info_of(self.params.slots[s].kind).multi_id),
            multi_beat: std::array::from_fn(|s| by_id(s, false, 35)),
            release_fx: self.release.kind(),
            release_beat: self.release.beats(),
            snapshots: (0..34).map(|id| fx::from_id(id, true).and_then(|k| self.snaps[pos(k)])).collect(),
        }
    }

    pub fn load(&mut self, s: &UnitSaved) {
        for (slot, single, list) in [(0, false, &s.multi_beat[0]), (1, false, &s.multi_beat[1]), (2, false, &s.multi_beat[2]), (3, true, &s.single_beat)] {
            for (id, b) in list.iter().enumerate() {
                if let Some(k) = fx::from_id(id as i64, single) {
                    let n = fx::beat_table(k).0.len();
                    self.beats[slot][pos(k)] = (*b as usize).min(n.saturating_sub(1)) as u8;
                }
            }
        }
        for (id, snap) in s.snapshots.iter().enumerate() {
            if let Some(k) = fx::from_id(id as i64, true) {
                self.snaps[pos(k)] = snap.map(|(a, b, c, d)| (a.clamp(0.0, 1.0), b.clamp(0.0, 1.0), c, d));
            }
        }
        // (An id that is no effect leaves the slot's effect as it is.)
        for slot in 0..3 {
            self.set_kind(slot, fx::from_id(s.multi_fx[slot] as i64, false).unwrap_or(self.params.slots[slot].kind));
        }
        self.set_kind(3, fx::from_id(s.single_fx as i64, true).unwrap_or(self.params.one.kind));
        self.params.single = s.single_shown;
        self.release.load(s.release_fx, s.release_beat);
    }
}

/// One unit's kept choices, as rekordbox's FxUnitSettings holds them: the mode, the effects
/// by engine id, the beat-table index of every effect by engine id (per multi slot and for
/// single mode), the RELEASE FX and its beat indices, and single mode's snapshots. Not kept,
/// as in rekordbox: on/off, LEVEL/DEPTH, the assign buttons, AUTO / TAP.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UnitSaved {
    pub single_shown: bool,
    pub single_fx: i8,
    pub single_beat: Vec<u8>,
    pub multi_fx: [i8; 3],
    pub multi_beat: [Vec<u8>; 3],
    pub release_fx: u8,
    pub release_beat: [u8; 3],
    pub snapshots: Vec<Option<Snap>>,
}

impl Default for UnitSaved {
    fn default() -> Self {
        FxUi::new().saved()
    }
}

/// The CFX row's kept choices: the mode, DEFAULT / USER, the USER effect, PARAM per effect,
/// and multi mode's effect per channel (decks 1 to 4, master, sampler).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CfxSaved {
    pub multi_shown: bool,
    pub user: bool,
    pub user_fx: u8,
    pub params: [f32; 9],
    pub multi_fx: [u8; 6],
}

impl Default for CfxSaved {
    fn default() -> Self {
        CfxSaved { multi_shown: false, user: false, user_fx: 0, params: [0.5; 9], multi_fx: [0; 6] }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FxSaved {
    pub units: [UnitSaved; 2],
    master_release: release::Selection,
    pub cfx: CfxSaved,
    /// The PAD FX pads, the MERGE FX settings and Preferences > Controller > Effect.
    pub padfx: crate::ui_padfx::PadFxPrefs,
    pub mfx: crate::mfx::MfxPrefs,
    pub effect: EffectPrefs,
}

/// Preferences > Controller > Effect > RELEASE FX (rekordbox's `ReleaseFxUnitNum`, default 2,
/// and `ReleaseFxOnCfx`, default off).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EffectPrefs {
    pub release_units: u8,
    pub release_on_cfx: bool,
}

impl Default for EffectPrefs {
    fn default() -> Self {
        EffectPrefs { release_units: 2, release_on_cfx: false }
    }
}

/// The FX panel's state outside the two units.
pub struct FxExtra {
    pub(crate) master_release: release::Control,
    pub(crate) master_tempo: release::Tempo,
    /// The kept choices have been put in place (once, at the first frame).
    pub loaded: bool,
    /// A change waits to be written.
    pub pending: Option<std::time::Instant>,
    /// CFX multi mode: an effect and an on/off per channel (decks 1 to 4, master, sampler).
    pub cfx_multi: bool,
    pub cfx_multi_kind: [u8; 6],
    /// Multi mode's PARAM targets the last touched effect independently of USER.
    pub(crate) cfx_focus: u8,
    pub cfx_multi_on: [bool; 6],
    /// PARAM of each CFX effect.
    pub cfx_params: [f32; 9],
    /// PAD FX as it is being played, and MERGE FX.
    pub pad: crate::ui_padfx::PadFxState,
    pub mfx: crate::mfx::MfxState,
}

impl Default for FxExtra {
    fn default() -> Self {
        FxExtra { master_release: Default::default(), master_tempo: Default::default(), loaded: false, pending: None, cfx_multi: false, cfx_multi_kind: [0; 6], cfx_focus: 0, cfx_multi_on: [true; 6], cfx_params: [0.5; 9], pad: Default::default(), mfx: Default::default() }
    }
}

impl FxExtra {
    pub(crate) fn param_kind(&self, user: bool, kind: u8) -> u8 {
        if self.cfx_multi {
            self.cfx_focus
        } else if user {
            kind
        } else {
            crate::cfx::DEFAULT_LIST[0]
        }
    }

    pub fn touch_colour(&mut self, channel: usize) {
        if self.cfx_multi {
            if let Some(k) = self.cfx_multi_kind.get(channel) {
                self.cfx_focus = *k;
            }
        }
    }
}

pub fn set_cfx_param(app: &mut App, value: f32) {
    let x = &mut app.px.fxx;
    let k = x.param_kind(app.px.cfx_user, app.px.cfx_kind);
    x.cfx_params[k as usize] = value.clamp(0.0, 1.0);
}

fn cfx_ok(k: u8) -> u8 {
    if crate::cfx::LIST.iter().any(|x| x.1 == Some(k)) { k } else { 0 }
}

/// The kept choices as they stand now.
pub fn snapshot(app: &App) -> FxSaved {
    let x = &app.px.fxx;
    FxSaved { master_release: x.master_release.saved(), units: [app.px.fx[0].saved(), app.px.fx[1].saved()], cfx: CfxSaved { multi_shown: x.cfx_multi, user: app.px.cfx_user, user_fx: app.px.cfx_kind, params: x.cfx_params, multi_fx: x.cfx_multi_kind }, padfx: app.prefs.fx.padfx.clone(), mfx: app.prefs.fx.mfx.clone(), effect: app.prefs.fx.effect.clone() }
}

/// Put kept choices in place.
pub fn restore(app: &mut App, s: &FxSaved) {
    for (u, saved) in app.px.fx.iter_mut().zip(&s.units) {
        u.load(saved);
    }
    let x = &mut app.px.fxx;
    x.master_release.restore(&s.master_release);
    x.cfx_multi = s.cfx.multi_shown;
    x.cfx_multi_kind = s.cfx.multi_fx.map(cfx_ok);
    x.cfx_params = s.cfx.params.map(|p| if p.is_finite() { p.clamp(0.0, 1.0) } else { 0.5 });
    app.px.cfx_user = s.cfx.user;
    app.px.cfx_kind = cfx_ok(s.cfx.user_fx);
    x.cfx_focus = crate::cfx::DEFAULT_LIST[0];
}

/// The Sound Color FX of a channel (0..3 = decks 1 to 4, 4 = master, 5 = sampler): effect,
/// COLOR, PARAM. Single mode: one effect for every channel; multi mode: the channel's own,
/// out of the path while its button is off.
pub fn cfx_for(app: &App, ch: usize) -> (u8, f32, f32) {
    let x = &app.px.fxx;
    let mut color = if ch == fx::SAMPLER { app.px.sampler.cfx_color } else { app.px.cfx_color[ch.min(4)] };
    // "Apply RELEASE FX on CFX": a held RELEASE FX switches the channel's CFX off too.
    if app.prefs.fx.effect.release_on_cfx && app.prefs.perf_fx && app.performance()
        && if app.prefs.fx.effect.release_units == 1 {
            x.master_release.held()
        } else {
            app.px.fx.iter().any(|f| f.release.held() && f.params.assign[ch.min(5)])
        }
    {
        color = 0.5;
    }
    if x.cfx_multi {
        let k = x.cfx_multi_kind[ch.min(5)];
        (k, if x.cfx_multi_on[ch.min(5)] { color } else { 0.5 }, x.cfx_params[k as usize % 9])
    } else {
        let k = x.param_kind(app.px.cfx_user, app.px.cfx_kind);
        (k, color, x.cfx_params[k as usize])
    }
}

/// Once per frame: hand the units' settings and each channel's tempo to the audio thread.
/// The rack (its delay lines) is made the first time the FX panel is used.
pub fn sync(app: &mut App) {
    if !app.px.fxx.loaded {
        app.px.fxx.loaded = true;
        let s = app.prefs.fx.clone();
        restore(app, &s);
        // Screenshot switches (PREPDECK_SHOT_FX=single,cfxmulti,mfx,padfx,user).
        if let Ok(v) = std::env::var("PREPDECK_SHOT_FX") {
            for w in v.split(',') {
                match w.trim() {
                    "single" => app.px.fx.iter_mut().for_each(|f| f.params.single = true),
                    "cfxmulti" => app.px.fxx.cfx_multi = true,
                    "user" => app.px.cfx_user = true,
                    "mfx" => app.prefs.fx.mfx.enabled = true,
                    "padfx" => app.px.pad_mode = [crate::ui_padfx::PAD_FX; 4],
                    _ => {}
                }
            }
        }
    }
    // Keep the choices: written within half a second of a change.
    let now = snapshot(app);
    if now != app.prefs.fx {
        app.prefs.fx = now;
        // (Timed from the first change, so a run of changes cannot put the write off.)
        app.px.fxx.pending.get_or_insert_with(std::time::Instant::now);
    }
    if app.px.fxx.pending.map(|t| t.elapsed().as_millis() > 500).unwrap_or(false) {
        app.px.fxx.pending = None;
        app.save_prefs();
    }
    let perf = app.performance();
    let on = perf && app.prefs.perf_fx;
    let master_release = app.prefs.fx.effect.release_units == 1;
    // A hidden or replaced pointer target will no longer see its up event.
    let visible = on && app.prefs.rb.fx_rows().0;
    for u in &mut app.px.fx {
        if !on || master_release {
            u.release.clear();
        } else if !visible {
            u.release.pointer(false);
        }
    }
    if !on || !master_release {
        app.px.fxx.master_release.clear();
    } else if !visible {
        app.px.fxx.master_release.pointer(false);
    }
    // A deck that left PAD FX (or Performance mode) lets go of everything its pads held.
    for d in 0..4usize {
        let p = &app.px.fxx.pad.decks[d];
        // (A USER pad holding a PAD FX pad is PAD FX too: pads_ext.rs.)
        let user_fx = matches!(app.pads.deck[d].user_held, Some(crate::pads_ext::UserHeld::PadFx(_)));
        if (!perf || app.px.pad_mode[d] != crate::ui_padfx::PAD_FX) && !user_fx && (!p.held.is_empty() || p.release.is_some() || p.slip.is_some() || p.edit) {
            app.px.fxx.pad.decks[d].edit = false;
            if (d as u8) < app.deck_count() {
                app.with_deck(d as u8, |a| crate::ui_padfx::stop_deck(a, d));
            } else {
                app.px.fxx.pad.decks[d].stop();
            }
        }
    }
    // PAD FX and MERGE FX work with the FX panel hidden too; outside Performance mode
    // nothing does.
    let pad_wanted = app.px.fxx.pad.wanted();
    let pad_sets = if perf { app.px.fxx.pad.sets(&app.prefs.fx.padfx) } else { [fx::PadSet::NONE; 4] };
    let merge = perf && app.prefs.fx.mfx.enabled;
    if !on && !merge && !pad_wanted.iter().any(|w| *w) {
        if let Some(mut g) = fx::RACK.try_lock() {
            if let Some(r) = g.as_mut() {
                r.enabled = false;
                r.master_release = None;
                for u in &mut r.units {
                    u.params.release = None;
                }
            }
        }
        return;
    }
    // Tempo per channel: each deck's own, and the master deck's for the master. Beat FX
    // quantize follows each deck's Q.
    let mut bpm = [120.0f32; fx::CHANNELS];
    let mut quantize = [false; fx::CHANNELS];
    for n in 0..app.deck_count() {
        let b = app.with_deck(n, |a| if a.deck.track.is_some() { a.effective_bpm() } else { 0.0 });
        if b > 0.0 {
            bpm[n as usize] = b as f32;
        }
        quantize[n as usize] = if n == app.px.active { app.prefs.quantize } else { app.px.parked_quantize[n as usize] };
    }
    let m = app.px.master.min(3) as usize;
    bpm[fx::MASTER] = bpm[m];
    quantize[fx::MASTER] = quantize[m];
    bpm[fx::SAMPLER] = app.prefs.sampler.bpm.clamp(40.0, 499.0);
    let master_cfx = cfx_for(app, fx::MASTER);
    if merge {
        // (Read before the rack is locked: MERGE FX restarts its repeat grid on a playing deck.)
        for n in 0..app.deck_count().min(4) {
            app.px.fxx.mfx.playing[n as usize] = app.with_deck(n, |a| a.player.state.lock().playing);
        }
    }
    // (The rack's delay lines are made before its lock is taken: the audio thread waits only a
    // quarter of a millisecond for that lock, and gives its buffer up after that.)
    if fx::RACK.lock().is_none() {
        let made = Box::new(fx::Rack::new());
        let mut g = fx::RACK.lock();
        if g.is_none() {
            *g = Some(made);
        }
    }
    // The same for everything else the sync below would make at a first use (a unit's channel
    // when a deck is assigned, the master's RELEASE FX, a deck's PAD FX unit, the MERGE FX
    // engine): asked under the lock, made without it, put in under it.
    {
        let assigns: Vec<[bool; fx::CHANNELS]> = app.px.fx.iter().map(|u| u.params.assign).collect();
        let want = fx::RACK.lock().as_ref().map(|r| r.missing_parts(&assigns, master_release && on, &pad_wanted, merge));
        if let Some(want) = want.filter(|w| !w.is_empty()) {
            let parts = fx::RackParts::make(&want);
            if let Some(r) = fx::RACK.lock().as_mut() {
                r.install_parts(parts);
            }
        }
    }
    let (stop, needs) = {
        let mut g = fx::RACK.lock();
        let rack = g.get_or_insert_with(|| Box::new(fx::Rack::new()));
        rack.enabled = on;
        rack.master_cfx_set = master_cfx;
        for (u, ui) in rack.units.iter_mut().zip(app.px.fx.iter()) {
            let mut p = ui.params;
            p.bpm = if ui.tempo.auto { bpm } else { [ui.tempo.tap_bpm; fx::CHANNELS] };
            p.quantize = quantize;
            p.release = ui.release.playing();
            u.prepare(&p.assign);
            u.params = p;
        }
        if master_release && on {
            rack.prepare_master_release();
        }
        rack.master_release = app.px.fxx.master_release.playing();
        let tempo = &app.px.fxx.master_tempo;
        rack.master_bpm = if tempo.auto { bpm[fx::MASTER] } else { tempo.tap_bpm };
        for d in 0..4 {
            if pad_wanted[d] {
                rack.prepare_pad(d);
            }
            rack.pad_bpm[d] = bpm[d];
            rack.pad_quantize[d] = quantize[d];
        }
        rack.pad_set = pad_sets;
        // (Which slots lack a core for their effect; the cores are made below, unlocked.)
        let needs = rack.rev_needs();
        let stop = if merge || rack.merge.is_some() { crate::mfx::sync(app, rack, &bpm) } else { Vec::new() };
        (stop, needs)
    };
    if !needs.is_empty() {
        let made: Vec<_> = needs.into_iter().map(|n| (n, fx::NewCores::make(n.5, n.4))).collect();
        let replaced = fx::RACK.lock().as_mut().map(|rack| rack.rev_install(made));
        drop(replaced);
    }
    // MERGE FX has dropped: "Stop playing the operating deck after MERGE FX finishes".
    for d in stop {
        if (d as u8) < app.deck_count() {
            app.with_deck(d as u8, |a| {
                if a.player.state.lock().playing {
                    a.play_pause();
                }
            });
        }
    }
}


pub(crate) fn panel_rects(area: Rect, rows: (bool, bool), merge: bool) -> (Rect, Option<Rect>) {
    let fx = Rect::from_min_size(area.min + vec2(0.0, 1.0), vec2(area.width(), panel_height(rows)));
    let strip = merge.then(|| Rect::from_min_size(fx.left_bottom(), vec2(area.width(), MFX_ROW_H)));
    (fx, strip)
}

/// Preferences > Controller > Effect, after rekordbox 7.2.19 (reference preferences/09):
/// RELEASE FX (Unit Number 1 / 2, Apply RELEASE FX on CFX) and MERGE FX (Enable MERGE FX,
/// Stop playing the operating deck after MERGE FX finishes). The CFX card after them is the
/// row rekordbox shows with hardware that has a MIC COLOR knob; recordbox has that knob on
/// screen (S in the CFX row).
pub fn prefs_effect_page(app: &mut App, ui: &mut Ui) {
    use crate::ui_kit as kit;
    let mut changed = false;
    kit::card(ui, "RELEASE FX", |ui| {
        kit::sub_help(ui, "Unit Number", Some("1: one RELEASE FX, applied to the master output (MASTER RELEASE FX).\n2: a RELEASE FX in each of FX1 and FX2, applied to the channels the unit is assigned to."));
        for n in [1u8, 2] {
            if kit::radio(ui, app.prefs.fx.effect.release_units == n, &n.to_string()) {
                app.prefs.fx.effect.release_units = n;
                changed = true;
            }
        }
        kit::separator(ui);
        // (This switch stays at the radios' indent, as in the reference.)
        kit::indent(ui, 84.0);
        changed |= kit::toggle(ui, &mut app.prefs.fx.effect.release_on_cfx, "Apply RELEASE FX on CFX");
        // (Measured on the reference: this card is 196 pt high, the next one 140 pt.)
        ui.add_space(-4.5);
    });
    kit::card(ui, "MERGE FX", |ui| {
        changed |= kit::toggle(ui, &mut app.prefs.fx.mfx.enabled, "Enable MERGE FX");
        kit::separator(ui);
        changed |= kit::toggle(ui, &mut app.prefs.fx.mfx.stop_deck, "Stop playing the operating deck after MERGE FX finishes");
        ui.add_space(-0.5);
    });
    kit::card(ui, "CFX", |ui| {
        changed |= kit::toggle(ui, &mut app.prefs.sampler.cfx_on_sampler, "Apply CFX to Sampler using MIC COLOR control knob.");
        kit::note(ui, "The S knob of the CFX row in the FX panel then acts on the sampler deck.");
    });
    if changed {
        app.save_prefs();
    }
}

/// The scripted run of the FX panel (`PREPDECK_SHOT_VIEW=perffx2` with
/// `PREPDECK_SHOT_PLAYER=perftest`): single mode, CFX multi mode, MERGE FX and the PAD FX
/// pads, with real pointer events at the places the controls are drawn (1512 pt wide).
pub fn selftest_steps(app: &App) -> Vec<(&'static str, crate::gui::Pos2, crate::gui::Pos2)> {
    let k = 1512.0 / 1280.0;
    let bars = crate::menus::BAR_H + 28.0;
    let top = bars + 3.0;
    let (y1, y2, ya, cy) = (top + 11.0, top + 37.0, top + 16.0, bars + 66.0);
    // MFX positions are absolute points within each half of the window.
    let my = bars + 1.0 + panel_height((true, true)) + 15.0;
    let mfx = |x: f32| (pos2(x, my), pos2(x, my));
    let p = |x: f32, y: f32| (pos2(x * k, y), pos2(x * k, y));
    let st = |n: &'static str, (a, b): (crate::gui::Pos2, crate::gui::Pos2)| (n, a, b);
    let pad = |i: usize| { let c = app.px.fxx.pad.rects[0][i].center(); (c, c) };
    vec![
        st("FX1 assign deck 1", p(73.0, ya)),
        st("FX1 single mode", p(144.0, top + 35.0)),
        st("FX1 single effect on (DELAY)", p(198.0, y1)),
        ("FX1 single knob 1 up", pos2(275.0 * k, y2), pos2(275.0 * k, y2 - 30.0)),
        st("FX1 single button 1 (LOW CUT)", p(312.0, y2)),
        st("FX1 single beat up", p(242.5, y2)),
        st("FX1 snapshot", p(425.0, y1)),
        st("FX1 multi mode", p(144.0, top + 15.0)),
        st("FX1 slot 3 (SPIRAL) on", p(163.0 + 188.0 + 35.0, y1)),
        st("FX1 slot 3 beat down", p(190.0 + 188.0 + 7.5, y2)),
        st("FX2 single mode", p(641.0 + 144.0, top + 35.0)),
        st("CFX multi mode", p(79.0, cy)),
        st("CFX multi: deck 1's effect off", p(505.0 + 55.0, cy)),
        st("CFX multi: deck 1's effect on", p(505.0 + 55.0, cy)),
        ("CFX multi: deck 1's COLOR to the right", pos2((505.0 + 121.0) * k, cy), pos2((505.0 + 121.0) * k, cy - 40.0)),
        st("CFX single mode", p(114.0, cy)),
        st("CFX multi mode again (deck 1 keeps its COLOR)", p(79.0, cy)),
        ("CFX multi: deck 1's COLOR back to the centre", pos2((505.0 + 121.0) * k, cy), pos2((505.0 + 121.0) * k, cy + 40.0)),
        st("FX1 single mode again (snapshot kept)", p(144.0, top + 35.0)),
        st("FX1 single effect off", p(198.0, y1)),
        // PAD FX on deck 1 (standard preset, PAD FX1): pad 5 ECHO 1/4, pad 4 V.BRAKE.
        st("FXCALL:padfx deck 1 shows PAD FX", p(0.0, 0.0)),
        st("PAD FX pad 5 (ECHO 1/4) held", pad(4)),
        st("PAD FX pad 1 (ROLL 1/2) held", pad(0)),
        st("PAD FX pad 4 (V.BRAKE 3/4, release) held", pad(3)),
        st("PAD FX bank 2", pad(9)),
        st("PAD FX pad 5 of bank 2 (REV ROLL 1/16) held", pad(4)),
        st("PAD FX edit mode on", pad(10)),
        st("PAD FX edit mode off", pad(10)),
        st("PAD FX bank 1", pad(8)),
        st("PAD FX page 9 - 16", pad(11)),
        st("PAD FX pad 9 (TRANS 1/2) held", pad(0)),
        st("PAD FX page 1 - 8", pad(11)),
        // MERGE FX: enabled in Preferences, its row shown; unit 1 (deck 1, MERGE FX 1 = SNARE
        // RISER) on, the knob up, off again: release (2.5 s), drop, deck 1 stops.
        st("FXCALL:mfx enabled and its row shown", p(0.0, 0.0)),
        st("MERGE FX unit 1 ON", mfx(155.0)),
        ("MERGE FX unit 1 knob to the right", pos2(236.0, my), pos2(236.0, my - 50.0)),
        st("FXCALL:wait while it builds", p(0.0, 0.0)),
        st("PAD FX pad 5 while MERGE FX is on (refused)", pad(4)),
        st("MERGE FX unit 1 OFF (release starts)", mfx(155.0)),
        st("FXCALL:wait 1 (release)", p(0.0, 0.0)),
        st("FXCALL:wait 2 (release)", p(0.0, 0.0)),
        st("FXCALL:wait 3 (release)", p(0.0, 0.0)),
        st("FXCALL:wait 4 (drop: deck 1 stopped)", p(0.0, 0.0)),
        st("FXCALL:wait 5 (at rest)", p(0.0, 0.0)),
        st("FXCALL:play deck 1 again", p(0.0, 0.0)),
        st("MERGE FX unit 1 ON again", mfx(155.0)),
        st("MERGE FX cancel unit 1 (Shift + ON)", mfx(155.0)),
        st("FXCALL:wait 6 (cancelled: no drop)", p(0.0, 0.0)),
    ]
}

/// A step of the scripted run that is not a pointer event.
pub fn selftest_call(app: &mut App, name: &str, f: u32, raw: &mut crate::gui::RawInput) {
    if name.contains("wait") {
        // (About 0.65 s a step, so the audio, which runs in real time, gets somewhere.)
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
    if f == 0 {
        raw.events.push(crate::gui::Event::PointerMoved(pos2(700.0, 500.0)));
    }
    if f == 3 {
        if name.contains("padfx deck 1") {
            app.px.pad_mode[0] = crate::ui_padfx::PAD_FX;
        } else if name.contains("mfx enabled") {
            app.prefs.fx.mfx.enabled = true;
        } else if name.contains("play deck 1") {
            app.with_deck(0, |a| {
                if !a.player.state.lock().playing {
                    a.play_pause();
                }
            });
        }
    }
    if f == 30 {
        eprintln!("perftest: {name}: {}", selftest_state(app));
    }
}

/// PAD FX and MERGE FX as the interface and the audio thread hold them.
pub fn selftest_state(app: &App) -> String {
    let d = &app.px.fxx.pad.decks[0];
    let m = &app.px.fxx.mfx.units[0];
    let audio = match fx::RACK.lock().as_ref() {
        Some(r) => {
            let s = r.pad_set[0];
            format!(
                "pad unit made {} beat {:?} colour {:?} release {:?} | merge {} | rack in use {}",
                r.has_pad(0),
                s.beat.map(|b| (fx::name(b.kind), b.value, (b.level * 100.0).round())),
                s.color,
                s.release,
                r.merge.as_ref().map(|e| format!("{:?} knob {:.2} drops {}", e.phase(0), e.cmd[0].knob, e.dropped[0])).unwrap_or("not made".into()),
                r.active()
            )
        }
        None => "no rack".into(),
    };
    format!(
        "PAD FX deck 1: mode {} bank {} page {} edit {} held {:?} lit beat {:?} colour {:?} release {:?} slip {:?} | MERGE FX: enabled {} unit 1 on {} knob {:.2} busy {} | deck 1 playing {} | audio: {audio} | toast {:?}",
        app.px.pad_mode[0] == crate::ui_padfx::PAD_FX,
        app.prefs.fx.padfx.bank[0] + 1,
        app.deck_of(0).x.pad_page + 1,
        d.edit,
        d.held,
        d.beat,
        d.color,
        d.release,
        d.slip,
        app.prefs.fx.mfx.enabled,
        m.on,
        m.knob,
        m.phase_on,
        app.player.decks[0].lock().playing,
        app.toasts.last().map(|t| t.text.clone())
    )
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_strip_follows_every_effect_layout_at_full_width() {
        for width in [1024.0, 1280.0, 1512.0, 1513.0, 1728.0] {
            let area = Rect::from_min_size(pos2(9.0, 28.0), vec2(width, 700.0));
            for (rows, height) in [((true, true), 79.0), ((true, false), 77.0), ((false, true), 77.0)] {
                let (fx, merge) = panel_rects(area, rows, true);
                assert_eq!(fx.top(), 29.0);
                assert_eq!(fx.height(), height);
                assert_eq!(panel_rects(area, rows, false), (fx, None));
                let strip = merge.unwrap();
                assert_eq!(strip.min, fx.left_bottom());
                assert_eq!(strip.size(), vec2(width, 33.0));
            }
        }
    }

    #[test]
    fn multi_colour_does_not_replace_the_single_colour_or_its_parameter() {
        let mut x = FxExtra::default();
        x.cfx_params[..3].copy_from_slice(&[0.2, 0.8, 0.5]);
        x.cfx_multi_kind[0] = 2;
        x.cfx_multi = true;
        x.touch_colour(0);
        assert_eq!(x.param_kind(true, 1), 2);
        let target = x.param_kind(true, 1) as usize;
        x.cfx_params[target] = 0.7;
        x.cfx_multi = false;
        assert_eq!(x.cfx_params[x.param_kind(true, 1) as usize], 0.8);
        assert_eq!(x.cfx_params[x.param_kind(false, 1) as usize], 0.2);
        x.cfx_multi = true;
        assert_eq!(x.cfx_params[x.param_kind(false, 1) as usize], 0.7);
    }

    #[test]
    fn the_panels_choices_survive_a_round_trip() {
        // Defaults as rekordbox's file: DELAY / ECHO / SPIRAL by engine id 0 / 1 / 3, every
        // beat index at its table default, RELEASE FX 0 with 4 / 5 / 7.
        let d = UnitSaved::default();
        assert_eq!(d.multi_fx, [0, 1, 3]);
        assert_eq!((d.release_fx, d.release_beat), (0, [4, 5, 7]));
        assert_eq!(d.single_beat.len(), 34);
        assert_eq!(d.multi_beat[0].len(), 35);
        // Single ids: 0 DELAY (B, 5), 4 REVERB (P1, 3), 6 FILTER (D, 6), 26 ENIGMA JET (S, 17),
        // 32 VINYL BRAKE (C, 6), 33 STRETCH (C, 5), 12 ROBOT (P2, 3), 16 PITCH (P2, 0).
        for (id, want) in [(0, 5), (4, 3), (6, 6), (26, 17), (32, 6), (33, 5), (12, 3), (16, 0)] {
            assert_eq!(d.single_beat[id], want, "single id {id}");
        }
        // Change everything that is kept, write it as JSON, read it back into a new unit.
        let mut u = FxUi::new();
        u.set_kind(0, Kind::Helix);
        u.set_index(0, 2);
        u.set_kind(1, Kind::EnigmaJet);
        u.set_index(1, 3);
        u.set_kind(2, Kind::ReverbUp);
        u.set_kind(3, Kind::PitchEcho);
        u.set_index(3, 8);
        u.params.one.knob = [0.2, 0.9];
        u.params.one.btn = [true, false];
        u.snaps[pos(Kind::PitchEcho)] = Some((0.2, 0.9, true, false));
        u.params.single = true;
        u.release.load(2, [1, 2, 9]);
        // Going to another effect and back keeps the first one's beat value.
        u.set_kind(0, Kind::Trans);
        u.set_kind(0, Kind::Helix);
        assert_eq!(u.idx[0], 2);
        let all = FxSaved { units: [u.saved(), UnitSaved::default()], cfx: CfxSaved { multi_shown: true, user: true, user_fx: 6, params: [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9], multi_fx: [0, 1, 2, 3, 4, 8] }, ..FxSaved::default() };
        let json = serde_json::to_string(&all).unwrap();
        let back: FxSaved = serde_json::from_str(&json).unwrap();
        assert_eq!(back, all);
        let mut v = FxUi::new();
        v.load(&back.units[0]);
        assert_eq!(v.params.slots.map(|s| s.kind), [Kind::Helix, Kind::EnigmaJet, Kind::ReverbUp]);
        assert_eq!(v.idx, [2, 3, 0]);
        assert_eq!(v.params.slots[1].value, -8.0);
        assert!(v.params.single);
        assert_eq!((v.params.one.kind, v.one_idx, v.params.one.value), (Kind::PitchEcho, 8, 8.0));
        assert_eq!((v.params.one.knob, v.params.one.btn), ([0.2, 0.9], [true, false]));
        assert_eq!((v.release.kind(), v.release.beats()), (2, [1, 2, 9]));
        assert_eq!(v.saved(), all.units[0]);
        // Nothing switched on by loading.
        assert!(!v.params.one.on && v.params.slots.iter().all(|s| !s.on));
        // An older settings file without the FX part, and one with a broken part, load.
        let old: FxSaved = serde_json::from_str("{}").unwrap();
        assert_eq!(old, FxSaved::default());
        let odd: FxSaved = serde_json::from_str(r#"{"units":[{"single_fx":99,"multi_fx":[-1,77,5],"multi_beat":[[200],[],[]]},{}]}"#).unwrap();
        let mut w = FxUi::new();
        w.load(&odd.units[0]);
        assert_eq!(w.params.slots.map(|s| s.kind), [Kind::Delay, Kind::Echo, Kind::Trans]);
        assert_eq!(w.idx[0], 9);
    }

    #[test]
    fn single_mode_read_outs() {
        // rekordbox's read-outs (`convertSingleParamString`).
        use fx::{single_knob_text as t, Kind as K};
        assert_eq!(t(K::Echo, 0, 0.5), "0.5");
        assert_eq!(t(K::Echo, 1, 1.0), "HPF 100");
        assert_eq!(t(K::Echo, 1, 0.5), "0");
        assert_eq!(t(K::Delay, 1, 0.0), "L:100%");
        assert_eq!(t(K::Spiral, 1, 0.0), "-50%");
        assert_eq!(t(K::Spiral, 1, 1.0), "+100%");
        assert_eq!(t(K::Phaser, 1, 1.0), "R STAGE:60");
        assert_eq!(t(K::Trans, 0, 1.0), "99%");
        assert_eq!(t(K::MtDelay, 1, 0.5), "4");
        assert_eq!(t(K::VinylBrake, 1, 0.5), "NONE");
        assert_eq!(t(K::VinylBrake, 0, 1.0), "4");
        assert_eq!(t(K::Stretch, 0, 0.0), "L:100%");
    }
}
