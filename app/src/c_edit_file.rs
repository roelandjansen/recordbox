//! The project files of EDIT mode, through the C library (`c/src/edit_file.h`).

use crate::c_xml::{list, written, Xml};
use crate::edit_model::*;
use crate::edit_project::{ProjectData, SongRef};
use crate::export::c_api::{given, text, Buf, Text, Texts};
use std::mem::zeroed;
use std::sync::Arc;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(crate) struct EditPart {
    pub first: usize,
    pub count: usize,
}

#[repr(C)]
pub(crate) struct EditSection {
    pub start: f64,
    pub end: f64,
    pub value: f64,
    pub value_end: f64,
}

#[repr(C)]
pub(crate) struct EditCue {
    pub id: i32,
    pub start: f64,
    pub end: f64,
    pub library_id: i64,
    pub status: i32,
    pub color: u8,
    pub color_table: u8,
    pub loop_numerator: i32,
    pub loop_denominator: i32,
    pub comment: Text,
}

#[repr(C)]
pub(crate) struct EditCensor {
    pub start: f64,
    pub end: f64,
    pub id: i32,
    pub effect: u8,
    pub on: bool,
    pub parameters: EditPart,
}

#[repr(C)]
pub(crate) struct EditScore {
    pub bar_offset: i32,
    pub beats: f64,
    pub position: EditPart,
    pub volume: EditPart,
    pub tempo: EditPart,
    pub hot_cues: EditPart,
    pub memory_cues: EditPart,
    pub censors: EditPart,
}

#[repr(C)]
pub(crate) struct EditPalette {
    pub id: u32,
    pub name: Text,
    pub score: EditScore,
}

#[repr(C)]
pub(crate) struct EditBeat {
    pub tempo: f64,
    pub ms: f64,
}

#[repr(C)]
pub(crate) struct EditFile {
    pub version: f64,
    pub quantize: i32,
    pub track: i64,
    pub uuid: Text,
    pub title: Text,
    pub artist: Text,
    pub album: Text,
    pub path: Text,
    pub length_ms: f64,
    pub tempo: f64,
    pub bar_offset: i32,
    pub first_bar: i32,
    pub beats: *const EditBeat,
    pub beat_count: usize,
    pub score: EditScore,
    pub palettes: *const EditPalette,
    pub palette_count: usize,
    pub sections: *const EditSection,
    pub cues: *const EditCue,
    pub censors: *const EditCensor,
    pub parameters: *const i32,
}

#[repr(C)]
pub(crate) struct EditReading {
    pub file: EditFile,
    pub xml: Xml,
    pub memory: [Buf; 7],
}

extern "C" {
    fn edit_file_read(xml: Text, r: *mut EditReading) -> bool;
    fn edit_file_free(r: *mut EditReading);
    fn edit_file_write(out: *mut Buf, f: *const EditFile);
}

// ------------------------------------------------------------------------------------------
// Writing
// ------------------------------------------------------------------------------------------

/// The lists that the scores have their parts of.
#[derive(Default)]
struct Lists {
    sections: Vec<EditSection>,
    cues: Vec<EditCue>,
    censors: Vec<EditCensor>,
    parameters: Vec<i32>,
    texts: Texts,
}

fn put<T>(to: &mut Vec<T>, items: impl Iterator<Item = T>) -> EditPart {
    let first = to.len();
    to.extend(items);
    EditPart { first, count: to.len() - first }
}

impl Lists {
    fn cues(&mut self, from: &[CueLoop]) -> EditPart {
        let texts = &mut self.texts;
        let cue = |c: &CueLoop| {
            let a = &c.appended;
            EditCue { id: c.cue_id, start: c.pos_in, end: c.pos_out, library_id: a.db_cue_id, status: a.status, color: a.color, color_table: a.color_table, loop_numerator: a.loop_numer, loop_denominator: a.loop_denom, comment: texts.add(&a.comment) }
        };
        put(&mut self.cues, from.iter().map(cue))
    }

    fn score(&mut self, s: &ScoreSet) -> EditScore {
        let parameters = &mut self.parameters;
        let censor = |c: &Censor| {
            let a = &c.appended;
            EditCensor { start: c.pos_in, end: c.pos_out, id: a.ac_id, effect: a.effect, on: a.on, parameters: put(parameters, a.params.iter().copied()) }
        };
        let censors = put(&mut self.censors, s.prepared.censor.iter().map(censor));
        EditScore {
            bar_offset: s.bar_offset,
            beats: s.len(),
            position: put(&mut self.sections, s.position.iter().map(|p| EditSection { start: p.start, end: p.end, value: p.song_start, value_end: p.song_end })),
            volume: put(&mut self.sections, s.mute.iter().map(|m| EditSection { start: m.start, end: m.end, value: if m.muted { 0.0 } else { 1.0 }, value_end: 0.0 })),
            tempo: put(&mut self.sections, s.tempo.iter().map(|t| EditSection { start: t.start, end: t.end, value: t.bpm, value_end: 0.0 })),
            hot_cues: self.cues(&s.prepared.hot),
            memory_cues: self.cues(&s.prepared.memory),
            censors,
        }
    }
}

pub fn to_xml(p: &ProjectData) -> String {
    let mut l = Lists::default();
    let grid = &p.score.song_grid;
    let beats: Vec<EditBeat> = grid.org_beats.iter().map(|b| EditBeat { tempo: b.0, ms: b.1 }).collect();
    let score = l.score(&p.score);
    let palettes: Vec<EditPalette> = p.palettes.iter().map(|a| EditPalette { id: a.id, name: l.texts.add(&a.name), score: l.score(&a.clip) }).collect();
    let [uuid, title, artist, album, path] = [&p.song.uuid, &p.song.title, &p.song.artist, &p.song.album, &p.song.filepath].map(|t| l.texts.add(t));
    let file = EditFile {
        version: p.version,
        quantize: p.quantize.file_value(),
        track: p.song.id,
        uuid,
        title,
        artist,
        album,
        path,
        length_ms: grid.length_ms,
        tempo: grid.nominal_bpm,
        bar_offset: grid.bar_offset(),
        first_bar: grid.org_bar_offset,
        beats: beats.as_ptr(),
        beat_count: beats.len(),
        score,
        palettes: palettes.as_ptr(),
        palette_count: palettes.len(),
        sections: l.sections.as_ptr(),
        cues: l.cues.as_ptr(),
        censors: l.censors.as_ptr(),
        parameters: l.parameters.as_ptr(),
    };
    // SAFETY: the lists and the texts are there during the call.
    written(|out| unsafe { edit_file_write(out, &file) })
}

// ------------------------------------------------------------------------------------------
// Reading
// ------------------------------------------------------------------------------------------

/// SAFETY: the part has to be one of the list.
unsafe fn part<'a, T>(of: *const T, p: EditPart) -> &'a [T] {
    if p.count == 0 { &[] } else { list(of.add(p.first), p.count) }
}

/// SAFETY: the file has to be one that was read, and is still there.
unsafe fn cues(f: &EditFile, p: EditPart) -> Vec<CueLoop> {
    let cue = |c: &EditCue| CueLoop {
        cue_id: c.id,
        pos_in: c.start,
        pos_out: c.end,
        appended: CueAppended { db_cue_id: c.library_id, status: c.status, color: c.color, comment: unsafe { given(c.comment) }.into_owned(), loop_numer: c.loop_numerator, loop_denom: c.loop_denominator, color_table: c.color_table },
    };
    part(f.cues, p).iter().map(cue).collect()
}

/// None when its parts do not fit together.
///
/// SAFETY: as of `cues`.
unsafe fn score(f: &EditFile, s: &EditScore, grid: &Arc<SongGrid>) -> Option<ScoreSet> {
    let censor = |c: &EditCensor| Censor { pos_in: c.start, pos_out: c.end, appended: CensorAppended { ac_id: c.id, effect: c.effect, on: c.on, params: unsafe { part(f.parameters, c.parameters) }.to_vec() } };
    let tempo: Vec<BpmSec> = part(f.sections, s.tempo).iter().map(|t| BpmSec { start: t.start, end: t.end, bpm: t.value }).collect();
    let score = ScoreSet {
        track_id: f.track,
        bpm: tempo.first()?.bpm,
        bar_offset: s.bar_offset,
        position: part(f.sections, s.position).iter().map(|p| PosSec { start: p.start, end: p.end, song_start: p.value, song_end: p.value_end }).collect(),
        mute: part(f.sections, s.volume).iter().map(|m| MuteSec { start: m.start, end: m.end, muted: m.value == 0.0 }).collect(),
        tempo,
        prepared: Prepared { hot: cues(f, s.hot_cues), memory: cues(f, s.memory_cues), censor: part(f.censors, s.censors).iter().map(censor).collect() },
        song_grid: grid.clone(),
    };
    score.is_valid().then_some(score)
}

/// SAFETY: as of `cues`.
unsafe fn project(f: &EditFile) -> Option<ProjectData> {
    let beats = list(f.beats, f.beat_count).iter().map(|b| (b.tempo, b.ms)).collect();
    let grid = Arc::new(SongGrid::new(beats, f.first_bar, f.length_ms, f.tempo));
    let palette = |p: &EditPalette| unsafe { Some(PaletteClip { id: p.id, name: given(p.name).into_owned(), clip: Arc::new(score(f, &p.score, &grid)?) }) };
    let [uuid, title, artist, album, filepath] = [f.uuid, f.title, f.artist, f.album, f.path].map(|t| unsafe { given(t) }.into_owned());
    Some(ProjectData {
        version: f.version,
        song: SongRef { id: f.track, uuid, title, artist, album, filepath },
        score: score(f, &f.score, &grid)?,
        palettes: list(f.palettes, f.palette_count).iter().map(palette).collect::<Option<_>>()?,
        quantize: Quantize::from_file(f.quantize),
    })
}

/// None for anything that is not a complete project of which the parts fit together.
pub fn from_xml(xml: &str) -> Option<ProjectData> {
    // SAFETY: a reading of zeros is an empty one; what is in it is copied before it is freed.
    unsafe {
        let mut r: EditReading = zeroed();
        let p = if edit_file_read(text(xml), &mut r) { project(&r.file) } else { None };
        edit_file_free(&mut r);
        p
    }
}
