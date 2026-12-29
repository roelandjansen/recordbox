//! The sampler of PERFORMANCE mode: its slots, its settings, and what is kept while the app runs. Its panel is
//! c_sampler.rs. After rekordbox 7.2.19's `SamplerControlPanel`.
//!
//! 16 slots per bank, four banks. A slot is loaded by dropping a track on it. The sequencer is in `sequencer.rs`.

use crate::app::*;
use crate::sampler::{self, Clip, MODE_GATE, MODE_LOOP, PADS};
use crate::sequencer::{Pattern, PATTERNS};
use eframe::egui;
use egui::Rect;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

pub const SAMPLER_H: f32 = 118.0;

/// One loaded slot, as it is kept between sessions (rekordbox keeps the same values in its
/// `SamplerSettings` file: loop, gate, mt, sync, gain 0..100, offset in ms).
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct SlotPrefs {
    pub track: i64,
    pub path: String,
    pub name: String,
    pub looped: bool,
    pub gate: bool,
    pub mt: bool,
    pub sync: bool,
    pub gain: f32,
    pub offset_ms: f32,
    pub bpm: f32,
}

impl Default for SlotPrefs {
    fn default() -> SlotPrefs {
        SlotPrefs { track: 0, path: String::new(), name: String::new(), looped: false, gate: false, mt: true, sync: true, gain: 50.0, offset_ms: 0.0, bpm: 0.0 }
    }
}

impl SlotPrefs {
    fn mode(&self) -> u8 {
        (if self.looped { MODE_LOOP } else { 0 }) | (if self.gate { MODE_GATE } else { 0 })
    }
}

/// The sequencer, as it is kept between sessions. rekordbox keeps each saved pattern in a
/// MIDI file (`Sequences/SEQ.<n>.mid`) and these settings in its setting file; here they sit
/// with the sampler's other settings.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct SeqPrefs {
    /// The eight pattern slots: what SAVE put there.
    pub patterns: Vec<Option<Pattern>>,
    pub current: u8,
    pub metronome: bool,
    /// rekordbox's MetronomeVolume: 0..2.
    pub metronome_vol: u8,
    /// rekordbox's SequencerQuantizeStatus (on) and SequencerQuantize (1..6 = 1/32 .. 1/1 note;
    /// 4 = one beat). They take effect while the sampler's Q is on.
    pub quantize_on: bool,
    pub quantize: u8,
    /// The patterns' names (empty: rekordbox's default, "PATTERN n").
    pub names: Vec<String>,
    /// rekordbox's SequenceLoadAutoPlay: "Load the sequence and automatically play."
    pub load_autoplay: bool,
}

impl Default for SeqPrefs {
    fn default() -> SeqPrefs {
        SeqPrefs { patterns: vec![None; PATTERNS], current: 0, metronome: false, metronome_vol: 1, quantize_on: true, quantize: 4, names: vec![String::new(); PATTERNS], load_autoplay: true }
    }
}

impl SeqPrefs {
    /// A pattern's name as shown.
    pub fn name(&self, slot: usize) -> String {
        match self.names.get(slot).map(|n| n.trim()).filter(|n| !n.is_empty()) {
            Some(n) => n.to_string(),
            None => format!("PATTERN {}", slot + 1),
        }
    }
}

/// rekordbox's click (read where rekordbox is installed; never changed). Without it the
/// engine's own short click is used.
const CLICK_FILE: &str = "/Applications/rekordbox 7/rekordbox.app/Contents/Resources/binary/Click Sound 01 Electronic.wav";

/// rekordbox's defaults: GAIN 50, volume 100, 120 BPM, bank 1, Q and BPM SYNC off.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct SamplerPrefs {
    /// 64 slots: bank * 16 + pad.
    pub slots: Vec<Option<SlotPrefs>>,
    pub gain: f32,
    pub volume: f32,
    pub bpm: f32,
    pub bank: u8,
    pub quantize: bool,
    pub sync: bool,
    pub cue: bool,
    pub seq: SeqPrefs,
    /// The colour chosen for a sample: file path -> rekordbox pad colour code (rekordbox
    /// keeps it per content in its database, `setSamplerCustomColor`).
    pub colors: std::collections::HashMap<String, u8>,
    /// rekordbox's SamplerSlotIs16 (SLOT 16 / 8), SamplerLoadLockAtLoadedSlot ("Do not
    /// overwrite the loaded Slot."), ShouldLoopCaptureIfEmptySlot, VelocityCurve (1..4, default 3),
    /// EffectorCFxOnSampler and the output the sampler deck goes to (0 = master,
    /// 1 = headphones).
    pub slots16: bool,
    pub load_lock: bool,
    pub capture_empty: bool,
    pub velocity_curve: u8,
    pub cfx_on_sampler: bool,
    pub output: u8,
    /// rekordbox's SamplerSaveDirectory (empty: recordbox's own folder), SlicerCaptureSaveBank
    /// (1..4) and the "Disable" switch of Auto Panel Mode.
    pub capture_dir: String,
    pub slicer_bank: u8,
    pub auto_panel_disable: bool,
}

impl Default for SamplerPrefs {
    fn default() -> SamplerPrefs {
        SamplerPrefs { slots: vec![None; 64], gain: 50.0, volume: 100.0, bpm: 120.0, bank: 0, quantize: false, sync: false, cue: false, seq: SeqPrefs::default(), colors: Default::default(), slots16: true, load_lock: false, capture_empty: true, velocity_curve: 3, cfx_on_sampler: false, output: 0, capture_dir: String::new(), slicer_bank: 4, auto_panel_disable: false }
    }
}

type Loaded = Result<Arc<crate::audio::Decoded>, String>;

/// What the panel keeps while the app runs.
pub struct SamplerUi {
    restored: bool,
    pub loading: Vec<(usize, std::sync::mpsc::Receiver<Loaded>)>,
    /// Mini waveform of each loaded slot: peak per column (150 columns).
    pub wave: Vec<Option<Vec<u8>>>,
    /// The slot whose EDIT panel is open.
    pub edit: Option<usize>,
    pub mute: Vec<bool>,
    pub pad_db: [f32; PADS],
    /// BPM + / - held: direction, when it was pressed and how many repeats have fired.
    pub bpm_hold: Option<(f32, f64, u32)>,
    /// The slot whose PLAY button the pointer holds.
    pub held: Option<usize>,
    /// The sequencer's pad mode: 0 none, 1 MUTE, 2 ERASE (only while it plays).
    pub seq_mode: u8,
    /// MASTER: the sampler deck is the sync master (not kept between sessions, as in
    /// rekordbox).
    pub master: bool,
    /// The sampler's CFX COLOR knob (0.5 = off).
    pub cfx_color: f32,
    /// The slot being dragged to another slot.
    pub drag_slot: Option<usize>,
    /// The sequencer strip is being dragged (to a deck: Sequence Load).
    pub drag_seq: bool,
    /// The BPM field while a tempo is typed into it.
    pub bpm_edit: Option<String>,
    /// The pattern whose name is being typed.
    pub name_edit: Option<(usize, String)>,
    /// Files dropped from the file manager, waiting for the pointer's place (the window gets no
    /// pointer positions while a file is dragged over it), and when they came.
    pub dropped: Option<(Vec<std::path::PathBuf>, f64)>,
    /// Was the master deck playing last frame (BPM SYNC starts and stops the sequencer with it).
    master_was_playing: bool,
    /// Where the decks are on screen (for dropping the sequencer strip on one).
    pub deck_rects: [Rect; 4],
    /// A sequence was loaded on a deck and should play once the deck has read it:
    /// (deck, track, frames waited).
    pub autoplay: Option<(u8, i64, u32)>,
}

impl SamplerUi {
    /// The slot's mute button is on.
    pub fn is_muted(&self, idx: usize) -> bool {
        self.mute.get(idx).copied().unwrap_or(false)
    }

    pub fn toggle_mute(&mut self, idx: usize) {
        if let Some(m) = self.mute.get_mut(idx) {
            *m = !*m;
        }
    }
    pub fn take_wave(&mut self, idx: usize) -> Option<Vec<u8>> {
        self.wave.get_mut(idx).and_then(|w| w.take())
    }
    pub fn put_wave(&mut self, idx: usize, w: Vec<u8>) {
        if let Some(slot) = self.wave.get_mut(idx) {
            *slot = Some(w);
        }
    }
    pub fn bpm_open(&self) -> bool {
        self.bpm_edit.is_some()
    }
    pub fn close_edit(&mut self) {
        self.edit = None;
    }
    /// The slot's sample has been read and can play.
    pub fn ready(&self, idx: usize) -> bool {
        self.wave.get(idx).is_some_and(|w| w.is_some())
    }

    pub fn new() -> SamplerUi {
        SamplerUi { restored: false, loading: Vec::new(), wave: vec![None; 64], edit: None, mute: vec![false; 64], pad_db: [-120.0; PADS], bpm_hold: None, held: None, seq_mode: 0, master: false, cfx_color: 0.5, drag_slot: None, drag_seq: false, bpm_edit: None, name_edit: None, dropped: None, master_was_playing: false, deck_rects: [Rect::NOTHING; 4], autoplay: None }
    }
}

const WAVE_COLS: usize = 150;

fn mini_wave(a: &crate::audio::Decoded) -> Vec<u8> {
    let frames = a.frames().max(1);
    (0..WAVE_COLS)
        .map(|c| {
            let (s, e) = (c * frames / WAVE_COLS, ((c + 1) * frames / WAVE_COLS).max(c * frames / WAVE_COLS + 1).min(frames));
            let stride = ((e - s) / 256).max(1);
            let peak = (s..e).step_by(stride).fold(0.0f32, |m, i| m.max(a.samples[i * 2].abs()).max(a.samples[i * 2 + 1].abs()));
            (peak.min(1.0) * 255.0) as u8
        })
        .collect()
}

fn decode_in_background(ui: &mut SamplerUi, idx: usize, path: String) {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(crate::audio::decode_file(&path).map(Arc::new).map_err(|e| e.to_string()));
    });
    ui.loading.retain(|(i, _)| *i != idx);
    ui.loading.push((idx, rx));
}

impl App {
    /// Load a library track into a sampler slot (bank * 16 + pad). The slot keeps its mode
    /// buttons when it was loaded before, as in rekordbox.
    pub fn sampler_load(&mut self, idx: usize, id: i64) {
        let Some(t) = self.track(id).cloned() else { return };
        if t.missing {
            self.toast_err(format!("The file for \"{}\" cannot be found.", t.display_title()));
            return;
        }
        if self.sampler_locked(idx) {
            return;
        }
        self.sampler_put(idx, id, t.path.clone(), t.display_title(), t.bpm as f32);
        self.sampler_apply_track_type(idx, id);
    }

    /// Load an audio file that need not be in the collection (a file dropped from the file manager, a
    /// captured loop). `bpm`: its tempo when known (0: it plays at its own speed).
    pub fn sampler_load_file(&mut self, idx: usize, path: String, name: String, bpm: f32) {
        if self.sampler_locked(idx) {
            return;
        }
        // A file of the collection brings its title and tempo.
        if let Some(t) = self.db.track_by_path(&path).and_then(|id| self.track(id)).cloned() {
            self.sampler_put(idx, t.id, t.path.clone(), t.display_title(), t.bpm as f32);
        } else {
            self.sampler_put(idx, 0, path, name, bpm);
        }
    }

    fn sampler_put(&mut self, idx: usize, id: i64, path: String, name: String, bpm: f32) {
        if idx >= 64 {
            return;
        }
        if self.prefs.sampler.slots.len() < 64 {
            self.prefs.sampler.slots.resize(64, None);
        }
        let mut s = self.prefs.sampler.slots[idx].clone().unwrap_or_default();
        s.track = id;
        s.path = path.clone();
        s.name = name;
        s.bpm = bpm;
        s.offset_ms = 0.0;
        self.prefs.sampler.slots[idx] = Some(s);
        self.sampler_decode(idx, path);
        self.save_prefs();
    }

    /// Read a slot's file in the background; the slot is silent until it is there.
    pub fn sampler_decode(&mut self, idx: usize, path: String) {
        self.px.sampler.wave[idx] = None;
        if let Some(e) = sampler::SAMPLER.lock().as_mut() {
            e.set_clip(idx % PADS, idx / PADS, None);
        }
        decode_in_background(&mut self.px.sampler, idx, path);
    }

    pub fn sampler_eject(&mut self, idx: usize) {
        if let Some(e) = sampler::SAMPLER.lock().as_mut() {
            e.set_clip(idx % PADS, idx / PADS, None);
        }
        if let Some(s) = self.prefs.sampler.slots.get_mut(idx) {
            *s = None;
        }
        self.px.sampler.wave[idx] = None;
        self.px.sampler.mute[idx] = false;
        self.px.sampler.loading.retain(|(i, _)| *i != idx);
        if self.px.sampler.edit == Some(idx) {
            self.px.sampler.edit = None;
        }
        self.save_prefs();
    }

    /// Once per frame in PERFORMANCE mode: bring the saved slots back the first time, take in
    /// finished decodes, and hand the deck's settings to the audio engine.
    pub fn sampler_poll(&mut self) {
        if !self.px.sampler.restored {
            self.px.sampler.restored = true;
            if self.prefs.sampler.slots.len() != 64 {
                self.prefs.sampler.slots.resize(64, None);
            }
            sampler::SAMPLER.lock().get_or_insert_with(|| Box::new(sampler::Engine::new()));
            // The saved patterns, the pattern that was chosen, and the metronome's sound.
            let sq = &mut self.prefs.sampler.seq;
            sq.patterns.resize(PATTERNS, None);
            sq.current = sq.current.min(PATTERNS as u8 - 1);
            sq.metronome_vol = sq.metronome_vol.min(2);
            sq.quantize = sq.quantize.clamp(1, 6);
            sq.names.resize(PATTERNS, String::new());
            let click = if std::path::Path::new(CLICK_FILE).exists() { crate::audio::decode_file(CLICK_FILE).ok().map(Arc::new) } else { None };
            if let Some(e) = sampler::SAMPLER.lock().as_mut() {
                for (i, p) in sq.patterns.iter().enumerate() {
                    if let Some(p) = p {
                        e.seq.set_pattern(i, p);
                    }
                }
                e.seq.select(sq.current as usize, 0.0);
                if let Some(c) = click {
                    e.set_click(c);
                }
            }
            let saved: Vec<(usize, String)> = self.prefs.sampler.slots.iter().enumerate().filter_map(|(i, s)| s.as_ref().map(|s| (i, s.path.clone()))).collect();
            for (i, path) in saved {
                // A file that is gone leaves its slot empty (rekordbox removes it the same way).
                if std::path::Path::new(&path).exists() {
                    decode_in_background(&mut self.px.sampler, i, path);
                } else {
                    self.prefs.sampler.slots[i] = None;
                }
            }
        }
        self.sampler_autoplay_poll();
        let mut done = Vec::new();
        self.px.sampler.loading.retain(|(i, rx)| match rx.try_recv() {
            Ok(r) => {
                done.push((*i, r));
                false
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
            Err(_) => false,
        });
        for (i, r) in done {
            let Some(s) = self.prefs.sampler.slots[i].clone() else { continue };
            match r {
                Ok(a) => {
                    self.px.sampler.wave[i] = Some(mini_wave(&a));
                    let clip = Clip { audio: a, mode: s.mode(), gain: (s.gain / 50.0).clamp(0.0, 2.0), sync: s.sync, mt: s.mt, bpm: s.bpm, offset_ms: s.offset_ms, mute: self.px.sampler.mute[i] };
                    if let Some(e) = sampler::SAMPLER.lock().as_mut() {
                        e.set_clip(i % PADS, i / PADS, Some(clip));
                    }
                }
                Err(e) => {
                    self.toast_err(format!("\"{}\" could not be loaded into the sampler: {e}", s.name));
                    self.prefs.sampler.slots[i] = None;
                }
            }
        }
        // BPM SYNC: the sampler follows the master deck's tempo (and, in the audio thread,
        // its beats). As the MASTER it keeps its own tempo and the decks follow it.
        let master = self.px.sampler.master;
        let follows = self.prefs.sampler.sync && !master;
        let mut bpm = self.prefs.sampler.bpm;
        if follows {
            let m = self.px.master.min(self.deck_count().saturating_sub(1));
            let b = self.with_deck(m, |a| if a.deck.track.is_some() { a.effective_bpm() } else { 0.0 });
            if b > 0.0 {
                bpm = b as f32;
            }
            // The sequencer starts and stops with the sync master (rekordbox's
            // `syncStartStopStatus`).
            let playing = self.player.decks[m as usize].lock().playing;
            if playing != self.px.sampler.master_was_playing {
                if let Some(e) = sampler::SAMPLER.lock().as_mut() {
                    if playing {
                        e.follow = true;
                        e.seq_play();
                    } else {
                        e.seq_stop();
                    }
                }
            }
            self.px.sampler.master_was_playing = playing;
        } else {
            self.px.sampler.master_was_playing = false;
        }
        crate::audio::SAMPLER_MASTER.store(master && self.performance(), std::sync::atomic::Ordering::Relaxed);
        // CFX on the sampler (Preferences > Controller > Effect), only with the FX panel shown.
        let cfx = if self.prefs.sampler.cfx_on_sampler && self.prefs.perf_fx { self.px.sampler.cfx_color } else { 0.5 };
        if let Some(r) = crate::fx::RACK.lock().as_mut() {
            let (ck, cc, cp) = crate::ui_fx::cfx_for(self, crate::fx::SAMPLER);
            r.sampler_cfx_set = (ck, if cfx == 0.5 { 0.5 } else { cc }, cp);
        }
        let sp = &self.prefs.sampler;
        let hp_on = crate::audio::HP_ACTIVE.load(std::sync::atomic::Ordering::Relaxed);
        let cue_gain = if sp.cue && hp_on { crate::mixer::cue_master_balance(1.0 - self.px.hp_mix) * crate::mixer::headphones_level(self.px.hp_level) } else { 0.0 };
        if let Some(e) = sampler::SAMPLER.lock().as_mut() {
            // GAIN: rekordbox's trim table, unity at the centre; the fader: the channel fader's law.
            e.gain = crate::mixer::trim_gain(sp.gain / 100.0);
            e.volume = crate::mixer::channel_fader_gain(sp.volume / 100.0, self.prefs.ch_fader_curve);
            e.cue_gain = cue_gain;
            e.bpm = bpm.clamp(40.0, 499.0);
            e.quantize = sp.quantize;
            e.follow = follows;
            e.route = if sp.output == 1 && hp_on { 1 } else { 0 };
            // The record quantize follows Q (rekordbox: `SequencerQuantize` while Q is on and
            // `SequencerQuantizeStatus` is 2, else off).
            e.seq.rec_unit = if sp.quantize && sp.seq.quantize_on { crate::sequencer::quantize_unit(sp.seq.quantize) } else { 0.0 };
            e.seq.metronome = sp.seq.metronome;
            e.click_gain = sampler::METRONOME_GAINS[sp.seq.metronome_vol.min(2) as usize];
        }
    }

    /// The BPM the sampler deck shows: its own, or the master deck's while BPM SYNC is on.
    pub fn sampler_shown_bpm(&mut self) -> f32 {
        if self.prefs.sampler.sync && !self.px.sampler.master {
            let m = self.px.master.min(self.deck_count().saturating_sub(1));
            let b = self.with_deck(m, |a| if a.deck.track.is_some() { a.effective_bpm() } else { 0.0 });
            if b > 0.0 {
                return b as f32;
            }
        }
        self.prefs.sampler.bpm
    }

    pub fn sampler_push_slot(&mut self, idx: usize) {
        let Some(s) = self.prefs.sampler.slots[idx].clone() else { return };
        let mute = self.px.sampler.mute[idx];
        if let Some(e) = sampler::SAMPLER.lock().as_mut() {
            if let Some(c) = e.clip_mut(idx % PADS, idx / PADS) {
                c.mode = s.mode();
                c.gain = (s.gain / 50.0).clamp(0.0, 2.0);
                c.sync = s.sync;
                c.mt = s.mt;
                c.bpm = s.bpm;
                c.offset_ms = s.offset_ms;
                c.mute = mute;
            }
        }
        self.save_prefs();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (Where rekordbox is not installed there is nothing to check: the engine's own click
    /// is used.)
    #[test]
    fn the_metronome_reads_rekordboxs_click_when_it_is_installed() {
        if !std::path::Path::new(CLICK_FILE).exists() {
            return;
        }
        let d = crate::audio::decode_file(CLICK_FILE).expect("the click file decodes");
        assert_eq!(d.sr, 44100);
        assert!(d.frames() > 1000 && d.frames() < 44100, "{}", d.frames());
        assert!(d.samples.iter().any(|v| v.abs() > 0.1));
    }

    #[test]
    fn sequencer_settings_survive_a_round_trip_and_old_settings_still_load() {
        let mut sp = SamplerPrefs::default();
        sp.seq.patterns[2] = Some(Pattern { bars: 4, events: vec![crate::sequencer::Event { t: 1.5, pad: 3, bank: 1, on: true, vel: 0.5, fresh: true }] });
        sp.seq.current = 2;
        sp.seq.metronome = true;
        sp.seq.metronome_vol = 2;
        let back: SamplerPrefs = serde_json::from_str(&serde_json::to_string(&sp).unwrap()).unwrap();
        let p = back.seq.patterns[2].as_ref().unwrap();
        assert_eq!((p.bars, p.events.len(), p.events[0].t, p.events[0].pad, p.events[0].bank, p.events[0].fresh), (4, 1, 1.5, 3, 1, false));
        assert_eq!((back.seq.current, back.seq.metronome, back.seq.metronome_vol), (2, true, 2));
        // Settings written before the sequencer existed: rekordbox's defaults.
        let old: SamplerPrefs = serde_json::from_str(r#"{"gain":50.0,"bpm":128.0}"#).unwrap();
        assert_eq!((old.seq.patterns.len(), old.seq.metronome, old.seq.metronome_vol, old.seq.quantize_on, old.seq.quantize, old.bpm), (PATTERNS, false, 1, true, 4, 128.0));
    }
}
