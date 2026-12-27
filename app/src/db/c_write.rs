//! Making and changing the library through the C library (`c/src/database_open.h`, `database_write.h`), on the connection of `Db`.
//! Every change is made completely or not at all.

use super::c_database::{DbCue, DbRemoved, DbTrack, Numbers, Value};
use super::{grid, Db, TrashEntry};
use crate::export::c_api::{buf_free, text, Buf, Text};
use crate::model::*;
use crate::smart::SmartRule;
use anyhow::{anyhow, Result};
use rusqlite::ffi::sqlite3;
use std::ffi::c_int;
use std::mem::zeroed;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::ptr::null;

extern "C" {
    fn db_make_ready(db: *mut sqlite3, path: Text, error: *mut Buf) -> bool;
    fn db_make_sampler(db: *mut sqlite3, error: *mut Buf) -> bool;
    fn db_add_track(db: *mut sqlite3, t: *const DbTrack, id: *mut i64, error: *mut Buf) -> bool;
    fn db_change_track(db: *mut sqlite3, t: *const DbTrack, error: *mut Buf) -> bool;
    fn db_change_track_id(db: *mut sqlite3, id: i64, new_id: i64, error: *mut Buf) -> bool;
    fn db_delete_track(db: *mut sqlite3, id: i64, error: *mut Buf) -> bool;
    fn db_save_cue(db: *mut sqlite3, c: *const DbCue, id: *mut i64, error: *mut Buf) -> bool;
    fn db_delete_cue(db: *mut sqlite3, id: i64, error: *mut Buf) -> bool;
    fn db_replace_cues(db: *mut sqlite3, track: i64, cues: *const DbCue, count: usize, error: *mut Buf) -> bool;
    fn db_set_value(db: *mut sqlite3, kind: c_int, track: i64, bytes: Text, error: *mut Buf) -> bool;
    fn db_set_wave(db: *mut sqlite3, track: i64, wave: Text, preview: Text, error: *mut Buf) -> bool;
    fn db_set_peak(db: *mut sqlite3, track: i64, peak: f64, error: *mut Buf) -> bool;
    fn db_set_file_stamp(db: *mut sqlite3, track: i64, size: i64, time: i64, error: *mut Buf) -> bool;
    fn db_delete_vocals(db: *mut sqlite3, error: *mut Buf) -> bool;
    fn db_set_setting(db: *mut sqlite3, key: Text, value: Text, error: *mut Buf) -> bool;
    fn db_add_playlist(db: *mut sqlite3, parent: i64, kind: i64, name: Text, smart: Text, id: *mut i64, error: *mut Buf) -> bool;
    fn db_rename_playlist(db: *mut sqlite3, id: i64, name: Text, error: *mut Buf) -> bool;
    fn db_set_smart(db: *mut sqlite3, id: i64, smart: Text, error: *mut Buf) -> bool;
    fn db_set_playlist_seq(db: *mut sqlite3, id: i64, seq: i64, error: *mut Buf) -> bool;
    fn db_move_playlist(db: *mut sqlite3, id: i64, parent: i64, seq: i64, error: *mut Buf) -> bool;
    fn db_delete_playlist(db: *mut sqlite3, id: i64, error: *mut Buf) -> bool;
    fn db_set_playlist_tracks(db: *mut sqlite3, id: i64, tracks: *const i64, count: usize, error: *mut Buf) -> bool;
    fn db_add_tag(db: *mut sqlite3, parent: i64, name: Text, id: *mut i64, error: *mut Buf) -> bool;
    fn db_rename_tag(db: *mut sqlite3, id: i64, name: Text, error: *mut Buf) -> bool;
    fn db_delete_tag(db: *mut sqlite3, id: i64, error: *mut Buf) -> bool;
    fn db_set_track_tag(db: *mut sqlite3, track: i64, tag: i64, on: bool, error: *mut Buf) -> bool;
    fn db_set_tag_list(db: *mut sqlite3, tracks: *const i64, count: usize, error: *mut Buf) -> bool;
    fn db_set_match(db: *mut sqlite3, a: i64, b: i64, on: bool, error: *mut Buf) -> bool;
    fn db_history_of(db: *mut sqlite3, date: Text, id: *mut i64, error: *mut Buf) -> bool;
    fn db_add_to_history(db: *mut sqlite3, history: i64, track: i64, time: i64, error: *mut Buf) -> bool;
    fn db_remove_from_history(db: *mut sqlite3, history: i64, tracks: *const i64, count: usize, error: *mut Buf) -> bool;
    fn db_delete_history(db: *mut sqlite3, id: i64, error: *mut Buf) -> bool;
    fn db_delete_histories(db: *mut sqlite3, error: *mut Buf) -> bool;
    fn db_add_removed(db: *mut sqlite3, track: i64, r: *const DbRemoved, json: Text, error: *mut Buf) -> bool;
    fn db_restore_wave(db: *mut sqlite3, track: i64, removed: i64, error: *mut Buf) -> bool;
    fn db_delete_removed(db: *mut sqlite3, id: i64, error: *mut Buf) -> bool;
    fn db_purge_removed(db: *mut sqlite3, before: i64, count: *mut i64, error: *mut Buf) -> bool;
}

fn blob(b: &[u8]) -> Text {
    Text { s: b.as_ptr().cast(), len: b.len() }
}

const NONE: Text = Text { s: null(), len: 0 };

/// The texts are those of `t`.
fn c_track(t: &Track) -> DbTrack {
    DbTrack {
        id: t.id,
        // In the order of `enum db_track_text`.
        texts: [
            &t.path, &t.title, &t.artist, &t.album, &t.album_artist, &t.genre, &t.label, &t.remixer, &t.original_artist, &t.composer, &t.lyricist,
            &t.mix_name, &t.comment, &t.grouping, &t.message, &t.release_date, &t.file_type, &t.date_added, &t.date_created, &t.artwork, &t.key_text,
        ]
        .map(|s| text(s)),
        file_size: t.file_size as i64,
        raw_samples: t.raw_samples as i64,
        duration: t.duration,
        sample_rate: t.sample_rate,
        bitrate: t.bitrate,
        bit_depth: t.bit_depth,
        year: t.year,
        track_no: t.track_no,
        disc_no: t.disc_no,
        play_count: t.play_count,
        rating: t.rating,
        color: t.color,
        autoload: t.autoload_hotcue,
        analyzed: t.analyzed,
        grid_locked: t.grid_locked,
        key_manual: t.key_manual,
        key: t.key,
        bpm: t.bpm,
        gain: t.gain_db as f64,
    }
}

/// The comment is that of `c`.
fn c_cue(c: &Cue) -> DbCue {
    DbCue {
        id: c.id,
        track: c.track_id,
        hot: c.kind == CueKind::Hot,
        slot: c.slot,
        start: c.start,
        end: c.end.unwrap_or(f64::NAN),
        comment: text(&c.comment),
        color: c.color,
        active_loop: c.active_loop,
    }
}

/// Calls the C library; gives its text when it fails.
///
/// SAFETY of the calls in this file: the connection is open, and what is pointed to is there during the
/// call. The C library keeps nothing.
fn call(conn: &rusqlite::Connection, change: impl FnOnce(*mut sqlite3, *mut Buf) -> bool) -> Result<(), String> {
    // SAFETY: a buffer of zeros is an empty one; the text is copied before it is freed.
    unsafe {
        let mut error: Buf = zeroed();
        let done = change(conn.handle(), &mut error);
        let why = if error.len > 0 { String::from_utf8_lossy(std::slice::from_raw_parts(error.data, error.len)).into_owned() } else { String::new() };
        buf_free(&mut error);
        if done {
            Ok(())
        } else {
            Err(why)
        }
    }
}

/// Makes the tables of the sampler, those that are not there.
pub(crate) fn make_sampler(conn: &rusqlite::Connection) -> rusqlite::Result<()> {
    call(conn, |db, e| unsafe { db_make_sampler(db, e) }).map_err(|why| rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_ERROR), Some(why)))
}

impl Db {
    /// Makes the tables of a new library, or upgrades an older one after a copy was made of it.
    pub(super) fn make_ready(&self, path: &Path) -> Result<()> {
        call(&self.conn, |db, e| unsafe { db_make_ready(db, blob(path.as_os_str().as_bytes()), e) }).map_err(|why| anyhow!(why))
    }

    fn write(&self, change: impl FnOnce(*mut sqlite3, *mut Buf) -> bool) -> Result<()> {
        call(&self.conn, change).map_err(|why| anyhow!("the library could not be changed: {why}"))
    }

    /// A change that gives a number: an id, or a count.
    fn write_for(&self, change: impl FnOnce(*mut sqlite3, *mut i64, *mut Buf) -> bool) -> Result<i64> {
        let mut n = 0;
        self.write(|db, error| change(db, &mut n, error))?;
        Ok(n)
    }

    pub fn set_setting(&self, key: &str, value: &str) {
        let _ = self.write(|db, e| unsafe { db_set_setting(db, text(key), text(value), e) });
    }

    // ---- tracks
    /// Insert a track; returns its new id.
    pub fn insert_track(&self, t: &Track) -> Result<i64> {
        self.write_for(|db, id, e| unsafe { db_add_track(db, &c_track(t), id, e) })
    }

    pub fn update_track(&self, t: &Track) -> Result<()> {
        self.write(|db, e| unsafe { db_change_track(db, &c_track(t), e) })
    }

    pub fn delete_track(&self, id: i64) -> Result<()> {
        self.write(|db, e| unsafe { db_delete_track(db, id, e) })
    }

    // ---- cues
    pub fn save_cue(&self, c: &Cue) -> Result<i64> {
        self.write_for(|db, id, e| unsafe { db_save_cue(db, &c_cue(c), id, e) })
    }

    pub fn delete_cue(&self, id: i64) -> Result<()> {
        self.write(|db, e| unsafe { db_delete_cue(db, id, e) })
    }

    pub fn replace_cues(&self, track: i64, cues: &[Cue]) -> Result<()> {
        let cues: Vec<DbCue> = cues.iter().map(c_cue).collect();
        self.write(|db, e| unsafe { db_replace_cues(db, track, cues.as_ptr(), cues.len(), e) })
    }

    // ---- what is stored with a track
    fn set_value(&self, kind: Value, track: i64, bytes: Text) -> Result<()> {
        self.write(|db, e| unsafe { db_set_value(db, kind as c_int, track, bytes, e) })
    }

    pub fn save_grid(&self, track: i64, g: &BeatGrid) -> Result<()> {
        self.set_value(Value::Grid, track, text(&grid::encode(g)?))
    }

    pub fn save_wave(&self, track: i64, w: &Waveform, preview: &[u8]) -> Result<()> {
        let wave = w.to_bytes();
        self.write(|db, e| unsafe { db_set_wave(db, track, blob(&wave), blob(preview), e) })
    }

    pub fn save_vocal(&self, track: i64, levels: &[u8]) -> Result<()> {
        self.set_value(Value::Vocal, track, blob(levels))
    }

    /// Forgets the vocal detection of all tracks.
    pub fn clear_vocals(&self) -> Result<()> {
        self.write(|db, e| unsafe { db_delete_vocals(db, e) })
    }

    pub fn set_xml_extra(&self, track: i64, x: &crate::importer::XmlExtra) -> Result<()> {
        if x.is_empty() {
            return self.set_value(Value::XmlExtra, track, NONE);
        }
        self.set_value(Value::XmlExtra, track, text(&serde_json::to_string(x)?))
    }

    pub fn set_peak(&self, track: i64, peak: f32) -> Result<()> {
        self.write(|db, e| unsafe { db_set_peak(db, track, peak as f64, e) })
    }

    pub fn set_media_stamp(&self, track: i64, (size, time): (i64, i64)) -> Result<()> {
        self.write(|db, e| unsafe { db_set_file_stamp(db, track, size, time, e) })
    }

    // ---- playlists
    pub fn create_node(&self, parent: i64, name: &str, kind: NodeKind, smart: Option<&SmartRule>) -> Result<i64> {
        let kind = match kind {
            NodeKind::Playlist => 0,
            NodeKind::Folder => 1,
            NodeKind::Smart => 2,
        };
        let smart = smart.map(|s| serde_json::to_string(s).unwrap_or_default());
        self.write_for(|db, id, e| unsafe { db_add_playlist(db, parent, kind, text(name), smart.as_deref().map_or(NONE, text), id, e) })
    }

    pub fn rename_node(&self, id: i64, name: &str) -> Result<()> {
        self.write(|db, e| unsafe { db_rename_playlist(db, id, text(name), e) })
    }

    pub fn move_node(&self, id: i64, parent: i64, seq: i64) -> Result<()> {
        self.write(|db, e| unsafe { db_move_playlist(db, id, parent, seq, e) })
    }

    pub fn set_node_seq(&self, id: i64, seq: i64) -> Result<()> {
        self.write(|db, e| unsafe { db_set_playlist_seq(db, id, seq, e) })
    }

    pub fn set_smart(&self, id: i64, s: &SmartRule) -> Result<()> {
        let json = serde_json::to_string(s)?;
        self.write(|db, e| unsafe { db_set_smart(db, id, text(&json), e) })
    }

    pub fn delete_node(&self, id: i64) -> Result<()> {
        self.write(|db, e| unsafe { db_delete_playlist(db, id, e) })
    }

    pub fn set_playlist_tracks(&self, id: i64, tracks: &[i64]) -> Result<()> {
        self.write(|db, e| unsafe { db_set_playlist_tracks(db, id, tracks.as_ptr(), tracks.len(), e) })
    }

    // ---- tags, the tag list and matches
    pub fn add_mytag(&self, parent: i64, name: &str) -> Result<i64> {
        self.write_for(|db, id, e| unsafe { db_add_tag(db, parent, text(name), id, e) })
    }

    pub fn rename_mytag(&self, id: i64, name: &str) -> Result<()> {
        self.write(|db, e| unsafe { db_rename_tag(db, id, text(name), e) })
    }

    pub fn delete_mytag(&self, id: i64) -> Result<()> {
        self.write(|db, e| unsafe { db_delete_tag(db, id, e) })
    }

    pub fn set_track_tag(&self, track: i64, tag: i64, on: bool) -> Result<()> {
        self.write(|db, e| unsafe { db_set_track_tag(db, track, tag, on, e) })
    }

    pub fn set_tag_list(&self, tracks: &[i64]) -> Result<()> {
        self.write(|db, e| unsafe { db_set_tag_list(db, tracks.as_ptr(), tracks.len(), e) })
    }

    pub fn set_match(&self, a: i64, b: i64, on: bool) -> Result<()> {
        self.write(|db, e| unsafe { db_set_match(db, a, b, on, e) })
    }

    // ---- histories
    /// The history of `date` (yyyy-mm-dd), created when it does not exist yet.
    pub fn history_for_date(&self, date: &str) -> Result<i64> {
        self.write_for(|db, id, e| unsafe { db_history_of(db, text(date), id, e) })
    }

    pub fn history_add(&self, history: i64, track: i64, played_at: i64) -> Result<()> {
        self.write(|db, e| unsafe { db_add_to_history(db, history, track, played_at, e) })
    }

    pub fn history_remove_tracks(&self, history: i64, tracks: &[i64]) -> Result<()> {
        self.write(|db, e| unsafe { db_remove_from_history(db, history, tracks.as_ptr(), tracks.len(), e) })
    }

    pub fn history_delete(&self, history: i64) -> Result<()> {
        self.write(|db, e| unsafe { db_delete_history(db, history, e) })
    }

    pub fn history_delete_all(&self) -> Result<()> {
        self.write(|db, e| unsafe { db_delete_histories(db, e) })
    }

    // ---- removed tracks
    /// Several changes as one. Inside a caller's transaction they are part of that.
    fn together<T>(&self, changes: impl FnOnce() -> Result<T>) -> Result<T> {
        if !self.conn.is_autocommit() {
            return changes();
        }
        // It is rolled back when it is dropped without a commit.
        let transaction = self.conn.unchecked_transaction()?;
        let made = changes()?;
        transaction.commit()?;
        Ok(made)
    }

    /// Move a track to the trash: its row, cues, grid, waveform, tags and playlist positions are
    /// kept so it can be restored with [`Db::restore_trash`].
    pub fn trash_track(&self, id: i64) -> Result<()> {
        let Some(track) = self.track(id) else { return Ok(()) };
        // Position in each playlist (rows before it), not the raw sequence number with its gaps.
        let playlists = self.numbers(Numbers::Places, id)?.into_iter().map(|[playlist, place]| (playlist, place)).collect();
        let tags = self.ids(Numbers::TagsOf, id)?;
        let entry = TrashEntry { cues: self.cues(id)?, grid: self.grid(id), playlists, tags, xml_extra: self.xml_extra(id), vocal: self.vocal(id), peak: self.peak(id), stamp: self.media_stamps().get(&id).copied(), track };
        let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        let json = serde_json::to_string(&entry)?;
        let title = entry.track.display_title();
        let removed = DbRemoved { id: 0, time, title: text(&title), artist: text(&entry.track.artist), path: text(&entry.track.path) };
        self.together(|| {
            self.write(|db, e| unsafe { db_add_removed(db, id, &removed, text(&json), e) })?;
            self.delete_track(id)
        })
    }

    /// Put a trashed track back with everything it had (same id when still free). Returns the
    /// track id, or None when a track with the same file is in the collection again.
    pub fn restore_trash(&self, trash_id: i64) -> Result<Option<i64>> {
        let entry: TrashEntry = self.value(Value::Removed, trash_id, |json| serde_json::from_slice(json)).ok_or_else(|| anyhow!("the removed track is not there"))??;
        if self.track_by_path(&entry.track.path).is_some() {
            return Ok(None);
        }
        self.together(|| {
            let mut id = self.insert_track(&entry.track)?;
            if id != entry.track.id && self.track(entry.track.id).is_none() {
                self.write(|db, e| unsafe { db_change_track_id(db, id, entry.track.id, e) })?;
                id = entry.track.id;
            }
            self.replace_cues(id, &entry.cues)?;
            if let Some(g) = &entry.grid {
                self.save_grid(id, g)?;
            }
            self.set_xml_extra(id, &entry.xml_extra)?;
            if let Some(v) = &entry.vocal {
                self.save_vocal(id, v)?;
            }
            if let Some(p) = entry.peak {
                self.set_peak(id, p)?;
            }
            if let Some(stamp) = entry.stamp {
                self.set_media_stamp(id, stamp)?;
            }
            self.write(|db, e| unsafe { db_restore_wave(db, id, trash_id, e) })?;
            // Tags and playlists that were deleted since then stay away.
            let tags = self.mytags()?;
            for tag in entry.tags.iter().filter(|&&tag| tags.iter().any(|t| t.id == tag)) {
                self.set_track_tag(id, *tag, true)?;
            }
            let playlists = self.playlists()?;
            for (playlist, place) in entry.playlists.iter().filter(|(p, _)| playlists.iter().any(|n| n.id == *p)) {
                let mut list = self.playlist_tracks(*playlist)?;
                list.insert((*place as usize).min(list.len()), id);
                self.set_playlist_tracks(*playlist, &list)?;
            }
            self.delete_trash(trash_id)?;
            Ok(Some(id))
        })
    }

    /// Permanently drop one trash entry.
    pub fn delete_trash(&self, trash_id: i64) -> Result<()> {
        self.write(|db, e| unsafe { db_delete_removed(db, trash_id, e) })
    }

    /// Permanently drop trash entries removed before `before` (unix seconds); all when None.
    pub fn purge_trash(&self, before: Option<i64>) -> Result<usize> {
        Ok(self.write_for(|db, count, e| unsafe { db_purge_removed(db, before.unwrap_or(i64::MAX), count, e) })? as usize)
    }
}
