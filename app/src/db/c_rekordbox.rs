//! The library of rekordbox through the C library (`c/src/rekordbox.h`): copying it, and reading the copy.

use super::c_database::string;
use super::c_file::File;
use super::c_write::{call, path_text};
use super::Db;
use crate::export::c_api::{Buf, Text};
use crate::model::{hotcue_default_color, parse_key, Cue, CueKind, Track};
use anyhow::{anyhow, Result};
use rusqlite::ffi::{sqlite3, sqlite3_stmt};
use std::ffi::c_int;
use std::path::Path;
use std::ptr::null_mut;

/// `struct rb_track`
#[repr(C)]
struct RbTrack {
    id: Text,
    path: Text,
    title: Text,
    artist: Text,
    album: Text,
    genre: Text,
    label: Text,
    remixer: Text,
    original_artist: Text,
    composer: Text,
    lyricist: Text,
    comment: Text,
    release_date: Text,
    key: Text,
    date_added: Text,
    date_created: Text,
    image: Text,
    analysis: Text,
    changed: Text,
    analysis_changed: Text,
    file_size: i64,
    duration: f64,
    bpm: f64,
    year: i32,
    track_no: i32,
    disc_no: i32,
    sample_rate: u32,
    bitrate: u32,
    bit_depth: u32,
    play_count: u32,
    rating: u8,
    color: u8,
    autoload: bool,
}

/// `struct rb_cue`
#[repr(C)]
struct RbCue {
    track: Text,
    comment: Text,
    changed: Text,
    start: f64,
    end: f64,
    slot: i32,
    color: u8,
    active_loop: bool,
}

/// `struct rb_node`
#[repr(C)]
struct RbNode {
    id: Text,
    parent: Text,
    name: Text,
    smart: Text,
    folder: bool,
}

/// `struct rb_member`
#[repr(C)]
struct RbMember {
    list: Text,
    track: Text,
}

extern "C" {
    fn rb_copy_library(from: Text, to: Text, error: *mut Buf) -> bool;
    fn rb_tracks(db: *mut sqlite3) -> *mut sqlite3_stmt;
    fn rb_next_track(rows: *mut sqlite3_stmt, t: *mut RbTrack) -> c_int;
    fn rb_cues(db: *mut sqlite3) -> *mut sqlite3_stmt;
    fn rb_next_cue(rows: *mut sqlite3_stmt, c: *mut RbCue) -> c_int;
    fn rb_keys(db: *mut sqlite3) -> *mut sqlite3_stmt;
    fn rb_tags(db: *mut sqlite3) -> *mut sqlite3_stmt;
    fn rb_playlists(db: *mut sqlite3) -> *mut sqlite3_stmt;
    fn rb_histories(db: *mut sqlite3) -> *mut sqlite3_stmt;
    fn rb_next_node(rows: *mut sqlite3_stmt, n: *mut RbNode) -> c_int;
    fn rb_tag_tracks(db: *mut sqlite3) -> *mut sqlite3_stmt;
    fn rb_playlist_tracks(db: *mut sqlite3) -> *mut sqlite3_stmt;
    fn rb_history_tracks(db: *mut sqlite3) -> *mut sqlite3_stmt;
    fn rb_next_member(rows: *mut sqlite3_stmt, m: *mut RbMember) -> c_int;
}

/// Copies master.db and its log between folders; that of rekordbox is only read.
pub fn copy_library(from: &Path, to: &Path) -> Result<()> {
    // SAFETY: the paths are there during the call; no database is used.
    call(null_mut(), |_, e| unsafe { rb_copy_library(path_text(from), path_text(to), e) }).map_err(|why| anyhow!(why))
}

/// A track, with what belongs to it in the files and tables of rekordbox.
pub struct Row {
    pub id: String,
    /// Without an artwork and a file type.
    pub track: Track,
    /// Paths in the folder "share".
    pub image: String,
    pub analysis: String,
    /// When the track and its analysis were changed.
    pub changed: String,
    pub analysis_changed: String,
}

/// A key, a My Tag or a category, a playlist, a history, or a folder. `parent` is "root" at the top.
pub struct Node {
    pub id: String,
    pub parent: String,
    pub name: String,
    /// The conditions of an intelligent playlist.
    pub smart: String,
    pub folder: bool,
}

#[derive(Clone, Copy)]
pub enum Kind {
    Keys,
    Tags,
    Playlists,
    Histories,
}

/// A copy of the library of rekordbox.
pub struct Rekordbox(Db);

/// SAFETY of the calls in this file: the database is open, and the texts are copied from the row that was read last.
impl Rekordbox {
    /// Checks first that it can be read.
    pub fn open(path: &Path) -> Result<Rekordbox> {
        Ok(Rekordbox(Db { conn: File::rekordbox(path)? }))
    }

    pub fn tracks(&self) -> Result<Vec<Row>> {
        unsafe {
            self.0.rows(rb_tracks(self.0.handle()), |rows, t| rb_next_track(rows, t), |t: &RbTrack| {
                let key = string(t.key);
                Row {
                    id: string(t.id),
                    image: string(t.image),
                    analysis: string(t.analysis),
                    changed: string(t.changed),
                    analysis_changed: string(t.analysis_changed),
                    track: Track {
                        path: string(t.path),
                        title: string(t.title),
                        artist: string(t.artist),
                        album: string(t.album),
                        genre: string(t.genre),
                        label: string(t.label),
                        remixer: string(t.remixer),
                        original_artist: string(t.original_artist),
                        composer: string(t.composer),
                        lyricist: string(t.lyricist),
                        comment: string(t.comment),
                        release_date: string(t.release_date),
                        date_added: string(t.date_added),
                        date_created: string(t.date_created),
                        key: parse_key(&key),
                        key_text: key.trim().to_string(),
                        file_size: t.file_size as u64,
                        duration: t.duration,
                        bpm: t.bpm,
                        year: t.year,
                        track_no: t.track_no,
                        disc_no: t.disc_no,
                        sample_rate: t.sample_rate,
                        bitrate: t.bitrate,
                        bit_depth: t.bit_depth,
                        play_count: t.play_count,
                        rating: t.rating,
                        color: t.color,
                        autoload_hotcue: t.autoload,
                        ..Default::default()
                    },
                }
            })
        }
    }

    /// The cues of all tracks in the order of their time: (track, cue, when it was changed).
    pub fn cues(&self) -> Result<Vec<(String, Cue, String)>> {
        unsafe {
            self.0.rows(rb_cues(self.0.handle()), |rows, c| rb_next_cue(rows, c), |c: &RbCue| {
                let hot = c.slot >= 0;
                let end = (!c.end.is_nan()).then_some(c.end);
                let cue = Cue {
                    id: 0,
                    track_id: 0,
                    kind: if hot { CueKind::Hot } else { CueKind::Memory },
                    slot: c.slot,
                    start: c.start,
                    end,
                    color: if hot && c.color == 0 { hotcue_default_color(c.slot, end.is_some()) } else { c.color },
                    comment: string(c.comment),
                    active_loop: c.active_loop,
                };
                (string(c.track), cue, string(c.changed))
            })
        }
    }

    pub fn nodes(&self, kind: Kind) -> Result<Vec<Node>> {
        unsafe {
            let rows = match kind {
                Kind::Keys => rb_keys(self.0.handle()),
                Kind::Tags => rb_tags(self.0.handle()),
                Kind::Playlists => rb_playlists(self.0.handle()),
                Kind::Histories => rb_histories(self.0.handle()),
            };
            self.0.rows(rows, |rows, n| rb_next_node(rows, n), |n: &RbNode| Node { id: string(n.id), parent: string(n.parent), name: string(n.name), smart: string(n.smart), folder: n.folder })
        }
    }

    /// The tracks with a tag, or in a playlist or history, in its order: (list, track).
    pub fn members(&self, kind: Kind) -> Result<Vec<(String, String)>> {
        unsafe {
            let rows = match kind {
                Kind::Keys => return Ok(vec![]),
                Kind::Tags => rb_tag_tracks(self.0.handle()),
                Kind::Playlists => rb_playlist_tracks(self.0.handle()),
                Kind::Histories => rb_history_tracks(self.0.handle()),
            };
            self.0.rows(rows, |rows, m| rb_next_member(rows, m), |m: &RbMember| (string(m.list), string(m.track)))
        }
    }

    #[cfg(test)]
    pub fn conn(&self) -> &rusqlite::Connection {
        &self.0.conn
    }
}
