//! Reading the library through the C library (`c/src/database.h`), on the connection of `Db`.

use super::Db;
use crate::export::c_api::{buf_free, given, text, Buf, Text};
use crate::library_ext::HistoryInfo;
use crate::model::*;
use anyhow::{anyhow, Result};
use rusqlite::ffi::{sqlite3, sqlite3_stmt};
use std::collections::{HashMap, HashSet};
use std::ffi::c_int;
use std::mem::zeroed;

pub(crate) const TRACK_TEXTS: usize = 21;

#[repr(C)]
pub(crate) struct DbTrack {
    pub id: i64,
    pub texts: [Text; TRACK_TEXTS],
    pub file_size: i64,
    pub raw_samples: i64,
    pub duration: f64,
    pub sample_rate: u32,
    pub bitrate: u32,
    pub bit_depth: u32,
    pub year: i32,
    pub track_no: i32,
    pub disc_no: i32,
    pub play_count: u32,
    pub rating: u8,
    pub color: u8,
    pub autoload: bool,
    pub analyzed: u8,
    pub grid_locked: bool,
    pub key_manual: bool,
    pub key: i32,
    pub bpm: f64,
    pub gain: f64,
}

#[repr(C)]
pub(crate) struct DbCue {
    pub id: i64,
    pub track: i64,
    pub hot: bool,
    pub slot: i32,
    pub start: f64,
    pub end: f64,
    pub comment: Text,
    pub color: u8,
    pub active_loop: bool,
}

#[repr(C)]
pub(crate) struct DbPlaylist {
    pub id: i64,
    pub parent: i64,
    pub seq: i64,
    pub kind: i64,
    pub name: Text,
    pub smart: Text,
}

#[repr(C)]
pub(crate) struct DbTag {
    pub id: i64,
    pub parent: i64,
    pub seq: i64,
    pub name: Text,
}

#[repr(C)]
pub(crate) struct DbHistory {
    pub id: i64,
    pub count: i64,
    pub name: Text,
    pub date: Text,
}

#[repr(C)]
pub(crate) struct DbRemoved {
    pub id: i64,
    pub time: i64,
    pub title: Text,
    pub artist: Text,
    pub path: Text,
}

/// `enum db_numbers`
#[derive(Clone, Copy)]
#[repr(C)]
pub(crate) enum Numbers {
    PlaylistTracks = 0,
    PlaylistsWith,
    HistoryTracks,
    PlaylistCounts,
    CueCounts,
    TrackTags,
    TagList,
    Matches,
    FileStamps,
    /// The next two are used within the C library only.
    #[allow(dead_code)]
    Places,
    #[allow(dead_code)]
    TagsOf,
    WithWave,
    WithVocals,
    Rendered,
    Stems,
    CensorState,
    SamplerCounts,
    SampleModes,
    SampleMode,
}

/// `enum db_value`
#[derive(Clone, Copy)]
#[repr(C)]
pub(crate) enum Value {
    Grid = 0,
    Wave,
    Vocal,
    XmlExtra,
}

/// `enum db_step`
const ROW: c_int = 1;
const END: c_int = 0;

extern "C" {
    fn db_end(rows: *mut sqlite3_stmt);
    fn db_tracks(db: *mut sqlite3) -> *mut sqlite3_stmt;
    fn db_track(db: *mut sqlite3, id: i64) -> *mut sqlite3_stmt;
    fn db_next_track(rows: *mut sqlite3_stmt, t: *mut DbTrack) -> c_int;
    fn db_track_id(db: *mut sqlite3, path: Text, id: *mut i64) -> bool;
    fn db_cues(db: *mut sqlite3, track: i64) -> *mut sqlite3_stmt;
    fn db_hot_cues(db: *mut sqlite3) -> *mut sqlite3_stmt;
    fn db_next_cue(rows: *mut sqlite3_stmt, c: *mut DbCue) -> c_int;
    fn db_playlists(db: *mut sqlite3) -> *mut sqlite3_stmt;
    fn db_next_playlist(rows: *mut sqlite3_stmt, p: *mut DbPlaylist) -> c_int;
    fn db_tags(db: *mut sqlite3) -> *mut sqlite3_stmt;
    fn db_next_tag(rows: *mut sqlite3_stmt, t: *mut DbTag) -> c_int;
    fn db_histories(db: *mut sqlite3) -> *mut sqlite3_stmt;
    fn db_next_history(rows: *mut sqlite3_stmt, h: *mut DbHistory) -> c_int;
    fn db_removed(db: *mut sqlite3) -> *mut sqlite3_stmt;
    fn db_next_removed(rows: *mut sqlite3_stmt, r: *mut DbRemoved) -> c_int;
    fn db_numbers(db: *mut sqlite3, list: c_int, id: i64) -> *mut sqlite3_stmt;
    fn db_next_numbers(rows: *mut sqlite3_stmt, numbers: *mut i64, count: usize) -> c_int;
    fn db_value(db: *mut sqlite3, kind: c_int, track: i64, out: *mut Buf) -> bool;
    fn db_has_wave(db: *mut sqlite3, track: i64) -> bool;
    fn db_peak(db: *mut sqlite3, track: i64, peak: *mut f64) -> bool;
    fn db_setting(db: *mut sqlite3, key: Text, out: *mut Buf) -> bool;
    fn db_previews(db: *mut sqlite3) -> *mut sqlite3_stmt;
    fn db_next_preview(rows: *mut sqlite3_stmt, track: *mut i64, bytes: *mut Text) -> c_int;
}

/// Frees a list, also when making a row panics.
struct Rows(*mut sqlite3_stmt);

impl Drop for Rows {
    fn drop(&mut self) {
        // SAFETY: the list is not used after this.
        unsafe { db_end(self.0) }
    }
}

/// SAFETY: the text must be one of the row that was read last.
pub(super) unsafe fn string(t: Text) -> String {
    given(t).into_owned()
}

impl Db {
    pub(crate) fn handle(&self) -> *mut sqlite3 {
        // SAFETY: the C library does not close it, and does not keep it.
        unsafe { self.conn.handle() }
    }

    /// All rows of a list. `next` reads one into a struct of the C library; `make` takes it from there.
    ///
    /// SAFETY: `rows` must be a new list of this database, `next` the function for it, and zeros must be
    /// a valid `C`.
    pub(super) unsafe fn rows<C, T>(&self, rows: *mut sqlite3_stmt, next: impl Fn(*mut sqlite3_stmt, *mut C) -> c_int, make: impl Fn(&C) -> T) -> Result<Vec<T>> {
        let error = || {
            let text = rusqlite::ffi::sqlite3_errmsg(self.handle());
            anyhow!("the library could not be read: {}", std::ffi::CStr::from_ptr(text).to_string_lossy())
        };
        if rows.is_null() {
            return Err(error());
        }
        let rows = Rows(rows);
        let mut list = vec![];
        let mut c: C = zeroed();
        loop {
            match next(rows.0, &mut c) {
                ROW => list.push(make(&c)),
                END => return Ok(list),
                _ => return Err(error()),
            }
        }
    }

    /// Rows of `N` whole numbers. `id` is for the lists that belong to one playlist, track or history.
    pub(crate) fn numbers<const N: usize>(&self, list: Numbers, id: i64) -> Result<Vec<[i64; N]>> {
        // SAFETY: a row is written in an array of N numbers.
        unsafe { self.rows(db_numbers(self.handle(), list as c_int, id), |rows, n: *mut [i64; N]| db_next_numbers(rows, n.cast(), N), |n| *n) }
    }

    /// The first number of each row.
    pub(crate) fn ids(&self, list: Numbers, id: i64) -> Result<Vec<i64>> {
        Ok(self.numbers::<1>(list, id)?.into_iter().map(|[n]| n).collect())
    }

    pub(super) fn buffer<T>(&self, fill: impl FnOnce(*mut Buf) -> bool, make: impl FnOnce(&[u8]) -> T) -> Option<T> {
        // SAFETY: a buffer of zeros is an empty one; its bytes are used before it is freed.
        unsafe {
            let mut b: Buf = zeroed();
            let made = fill(&mut b).then(|| make(if b.len > 0 { std::slice::from_raw_parts(b.data, b.len) } else { &[] }));
            buf_free(&mut b);
            made
        }
    }

    /// One value of a track, given to `make`.
    pub(crate) fn value<T>(&self, kind: Value, track: i64, make: impl FnOnce(&[u8]) -> T) -> Option<T> {
        // SAFETY: the buffer is a valid one.
        self.buffer(|b| unsafe { db_value(self.handle(), kind as c_int, track, b) }, make)
    }

    pub fn setting(&self, key: &str) -> Option<String> {
        // SAFETY: as above.
        self.buffer(|b| unsafe { db_setting(self.handle(), text(key), b) }, |v| String::from_utf8_lossy(v).into_owned())
    }

    /// SAFETY: as for `rows`.
    unsafe fn track_rows(&self, rows: *mut sqlite3_stmt) -> Result<Vec<Track>> {
        self.rows(rows, |rows, t| db_next_track(rows, t), |t: &DbTrack| track(t))
    }

    pub fn all_tracks(&self) -> Result<Vec<Track>> {
        // SAFETY: it is a new list of tracks.
        unsafe { self.track_rows(db_tracks(self.handle())) }
    }

    pub fn track(&self, id: i64) -> Option<Track> {
        // SAFETY: as above.
        unsafe { self.track_rows(db_track(self.handle(), id)) }.ok()?.pop()
    }

    pub fn track_by_path(&self, path: &str) -> Option<i64> {
        let mut id = 0;
        // SAFETY: the text is there during the call.
        unsafe { db_track_id(self.handle(), text(path), &mut id) }.then_some(id)
    }

    /// Trashed tracks, newest first: (trash id, title, artist, path, removed at, unix seconds).
    pub fn trash_list(&self) -> Result<Vec<(i64, String, String, String, i64)>> {
        // SAFETY: it is a new list of removed tracks; the texts are copied from the row.
        unsafe { self.rows(db_removed(self.handle()), |rows, r| db_next_removed(rows, r), |r: &DbRemoved| (r.id, string(r.title), string(r.artist), string(r.path), r.time)) }
    }

    /// Sample peak measured with the track's loudness (for the optional auto-gain peak cap).
    pub fn peak(&self, track: i64) -> Option<f32> {
        let mut peak = 0.0;
        // SAFETY: the number is written during the call only.
        unsafe { db_peak(self.handle(), track, &mut peak) }.then_some(peak as f32)
    }

    // ---- cues
    pub fn cues(&self, track: i64) -> Result<Vec<Cue>> {
        // SAFETY: it is a new list of cues; the comment is copied from the row.
        unsafe {
            self.rows(db_cues(self.handle(), track), |rows, c| db_next_cue(rows, c), |c: &DbCue| Cue {
                id: c.id,
                track_id: c.track,
                kind: if c.hot { CueKind::Hot } else { CueKind::Memory },
                slot: c.slot,
                start: c.start,
                end: (!c.end.is_nan()).then_some(c.end),
                color: c.color,
                comment: string(c.comment),
                active_loop: c.active_loop,
            })
        }
    }

    /// Hot cue (start, slot, colour) per track, for the track list previews.
    pub fn hot_positions(&self) -> Result<HashMap<i64, Vec<(f64, i32, u8)>>> {
        // SAFETY: it is a new list of cues.
        let cues = unsafe { self.rows(db_hot_cues(self.handle()), |rows, c| db_next_cue(rows, c), |c: &DbCue| (c.track, (c.start, c.slot, c.color)))? };
        let mut m = HashMap::<_, Vec<_>>::new();
        for (track, cue) in cues {
            m.entry(track).or_default().push(cue);
        }
        Ok(m)
    }

    // ---- waveforms
    pub fn has_wave(&self, track: i64) -> bool {
        // SAFETY: it only takes numbers.
        unsafe { db_has_wave(self.handle(), track) }
    }

    pub fn previews(&self) -> Result<HashMap<i64, std::sync::Arc<[u8]>>> {
        // SAFETY: it is a new list of previews; the bytes are copied from the row.
        let list = unsafe {
            self.rows(
                db_previews(self.handle()),
                |rows, p: *mut (i64, Text)| db_next_preview(rows, &mut (*p).0, &mut (*p).1),
                |(track, b)| (*track, if b.len > 0 { std::slice::from_raw_parts(b.s.cast::<u8>(), b.len).into() } else { [].into() }),
            )?
        };
        Ok(list.into_iter().collect())
    }

    // ---- playlists, tags and histories
    pub fn playlists(&self) -> Result<Vec<PlaylistNode>> {
        // SAFETY: it is a new list of playlists; the texts are copied from the row.
        unsafe {
            self.rows(db_playlists(self.handle()), |rows, p| db_next_playlist(rows, p), |p: &DbPlaylist| PlaylistNode {
                id: p.id,
                parent: p.parent,
                name: string(p.name),
                kind: match p.kind {
                    1 => NodeKind::Folder,
                    2 => NodeKind::Smart,
                    _ => NodeKind::Playlist,
                },
                seq: p.seq,
                smart: super::c_stored::decode_rule(p.smart),
            })
        }
    }

    pub fn mytags(&self) -> Result<Vec<MyTag>> {
        // SAFETY: it is a new list of tags; the name is copied from the row.
        unsafe { self.rows(db_tags(self.handle()), |rows, t| db_next_tag(rows, t), |t: &DbTag| MyTag { id: t.id, parent: t.parent, name: string(t.name), seq: t.seq }) }
    }

    pub fn histories(&self) -> Result<Vec<HistoryInfo>> {
        // SAFETY: it is a new list of histories; the texts are copied from the row.
        unsafe { self.rows(db_histories(self.handle()), |rows, h| db_next_history(rows, h), |h: &DbHistory| HistoryInfo { id: h.id, name: string(h.name), date: string(h.date), count: h.count as usize }) }
    }

    pub fn history_tracks(&self, history: i64) -> Result<Vec<i64>> {
        self.ids(Numbers::HistoryTracks, history)
    }

    pub fn playlist_tracks(&self, id: i64) -> Result<Vec<i64>> {
        self.ids(Numbers::PlaylistTracks, id)
    }

    pub fn playlists_containing(&self, track: i64) -> Result<Vec<i64>> {
        self.ids(Numbers::PlaylistsWith, track)
    }

    pub fn playlist_counts(&self) -> Result<HashMap<i64, usize>> {
        Ok(self.numbers(Numbers::PlaylistCounts, 0)?.into_iter().map(|[id, n]| (id, n as usize)).collect())
    }

    pub fn tag_list(&self) -> Result<Vec<i64>> {
        self.ids(Numbers::TagList, 0)
    }

    pub fn track_tags(&self) -> Result<HashMap<i64, HashSet<i64>>> {
        let mut m = HashMap::<_, HashSet<_>>::new();
        for [track, tag] in self.numbers(Numbers::TrackTags, 0)? {
            m.entry(track).or_default().insert(tag);
        }
        Ok(m)
    }

    /// Every good-match pair, both ways round.
    pub fn track_matches(&self) -> Result<HashMap<i64, Vec<i64>>> {
        let mut m = HashMap::<_, Vec<_>>::new();
        for [a, b] in self.numbers(Numbers::Matches, 0)? {
            m.entry(a).or_default().push(b);
            m.entry(b).or_default().push(a);
        }
        Ok(m)
    }

    /// Hot cues and memory cues of each track that has any.
    pub fn tracks_with_cues(&self) -> Result<HashMap<i64, (usize, usize)>> {
        Ok(self.numbers(Numbers::CueCounts, 0)?.into_iter().map(|[id, hot, memory]| (id, (hot as usize, memory as usize))).collect())
    }

    /// Size and modification time of each audio file when Recordbox last analysed it.
    pub fn media_stamps(&self) -> HashMap<i64, (i64, i64)> {
        self.numbers(Numbers::FileStamps, 0).unwrap_or_default().into_iter().map(|[id, size, time]| (id, (size, time))).collect()
    }

    // ---- values that Rust takes apart
    pub fn grid(&self, track: i64) -> Option<BeatGrid> {
        self.value(Value::Grid, track, |json| super::c_stored::decode_grid(std::str::from_utf8(json).ok()?))?
    }

    pub fn wave(&self, track: i64) -> Option<Waveform> {
        self.value(Value::Wave, track, Waveform::from_bytes)
    }

    /// Recordbox's vocal detection: one level 0–4 per 2048 samples at 44.1 kHz (as PVDI).
    pub fn vocal(&self, track: i64) -> Option<Vec<u8>> {
        self.value(Value::Vocal, track, <[u8]>::to_vec)
    }

    /// XML fields Recordbox doesn't model, kept from an XML import for the next XML export.
    pub fn xml_extra(&self, track: i64) -> crate::importer::XmlExtra {
        self.value(Value::XmlExtra, track, |json| serde_json::from_slice(json).ok()).flatten().unwrap_or_default()
    }
}

/// SAFETY: it must be the row that was read last.
unsafe fn track(c: &DbTrack) -> Track {
    // In the order of `enum db_track_text`.
    let [path, title, artist, album, album_artist, genre, label, remixer, original_artist, composer, lyricist, mix_name, comment, grouping, message, release_date, file_type, date_added, date_created, artwork, key_text] =
        c.texts.map(|t| string(t));
    let mut t = Track {
        id: c.id,
        path,
        title,
        artist,
        album,
        album_artist,
        genre,
        label,
        remixer,
        original_artist,
        composer,
        lyricist,
        mix_name,
        comment,
        grouping,
        message,
        year: c.year,
        track_no: c.track_no,
        disc_no: c.disc_no,
        release_date,
        duration: c.duration,
        sample_rate: c.sample_rate,
        bitrate: c.bitrate,
        bit_depth: c.bit_depth,
        file_size: c.file_size as u64,
        file_type,
        bpm: c.bpm,
        key: c.key,
        rating: c.rating,
        color: c.color,
        date_added,
        date_created,
        play_count: c.play_count,
        analyzed: c.analyzed,
        grid_locked: c.grid_locked,
        autoload_hotcue: c.autoload,
        gain_db: c.gain as f32,
        artwork,
        missing: false,
        raw_samples: c.raw_samples as u64,
        key_manual: c.key_manual,
        key_text,
    };
    // Older versions read Open Key digits as Camelot degrees. Correct just
    // the affected imported rows in memory, keeping their spelling and locks.
    t.correct_open_key();
    t
}
