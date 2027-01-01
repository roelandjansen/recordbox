//! Key estimates, censored parts and gains in the library, through the C library (`c/src/database_analysis.h`).

use super::c_database::{string, Numbers};
use super::c_write::NONE;
use super::Db;
use crate::export::c_api::{text, Buf, Text};
use crate::key_nn_app::Stored;
use anyhow::Result;
use rusqlite::ffi::{sqlite3, sqlite3_stmt};
use std::collections::HashMap;
use std::ffi::c_int;

/// `struct db_keys`
#[repr(C)]
struct DbKeys {
    track: i64,
    standard: i32,
    enhanced: i32,
    sure: f64,
    pitch: i32,
    pitch_sure: f64,
    applied: bool,
}

/// `struct db_key_change`
#[repr(C)]
struct DbKeyChange {
    track: i64,
    from: i32,
    to: i32,
    done: bool,
}

/// `struct db_censor`
#[repr(C)]
struct DbCensor {
    id: i64,
    start: f64,
    end: f64,
    beats: Text,
}

extern "C" {
    fn db_keys(db: *mut sqlite3, network: Text) -> *mut sqlite3_stmt;
    fn db_next_keys(rows: *mut sqlite3_stmt, k: *mut DbKeys) -> c_int;
    fn db_set_keys(db: *mut sqlite3, k: *const DbKeys, network: Text, error: *mut Buf) -> bool;
    fn db_delete_keys(db: *mut sqlite3, track: i64, error: *mut Buf) -> bool;
    fn db_change_keys(db: *mut sqlite3, changes: *mut DbKeyChange, count: usize, prefs: Text, error: *mut Buf) -> bool;
    fn db_censors(db: *mut sqlite3, track: i64) -> *mut sqlite3_stmt;
    fn db_next_censor(rows: *mut sqlite3_stmt, c: *mut DbCensor) -> c_int;
    fn db_add_censor(db: *mut sqlite3, track: i64, c: *const DbCensor, id: *mut i64, error: *mut Buf) -> bool;
    fn db_change_censor(db: *mut sqlite3, c: *const DbCensor, error: *mut Buf) -> bool;
    fn db_delete_censor(db: *mut sqlite3, id: i64, error: *mut Buf) -> bool;
    fn db_set_censor_state(db: *mut sqlite3, track: i64, on: bool, effect: i64, error: *mut Buf) -> bool;
    fn db_add_to_gains(db: *mut sqlite3, more: f64, error: *mut Buf) -> bool;
}

/// A censored part of a track, in ms. `beats` is that of each effect, as text.
pub struct Censor {
    pub id: i64,
    pub start: f64,
    pub end: f64,
    pub beats: String,
}

impl Censor {
    /// The text is that of `self`.
    fn c(&self) -> DbCensor {
        DbCensor { id: self.id, start: self.start, end: self.end, beats: text(&self.beats) }
    }
}

/// SAFETY of the calls in this file: the connection is open, and what is pointed to is there during the call.
impl Db {
    /// What the network found before, by track.
    pub(crate) fn key_estimates(&self) -> Result<HashMap<i64, Stored>> {
        let list = unsafe {
            self.rows(db_keys(self.handle(), text(crate::key_nn::MODEL.id)), |rows, k| db_next_keys(rows, k), |k: &DbKeys| {
                let pitch = (!k.pitch_sure.is_nan()).then_some((k.pitch, k.pitch_sure as f32));
                (k.track, Stored { rb_key: k.standard, nn_key: k.enhanced, conf: k.sure as f32, pitch, applied: k.applied })
            })?
        };
        Ok(list.into_iter().collect())
    }

    pub(crate) fn set_key_estimate(&self, track: i64, s: &Stored) -> Result<()> {
        let k = DbKeys {
            track,
            standard: s.rb_key,
            enhanced: s.nn_key,
            sure: s.conf as f64,
            pitch: s.pitch.map_or(-1, |p| p.0),
            pitch_sure: s.pitch.map_or(f64::NAN, |p| p.1 as f64),
            applied: s.applied,
        };
        self.write(|db, e| unsafe { db_set_keys(db, &k, text(crate::key_nn::MODEL.id), e) })
    }

    pub fn delete_key_estimate(&self, track: i64) -> Result<()> {
        self.write(|db, e| unsafe { db_delete_keys(db, track, e) })
    }

    /// Commit the preference and the affected keys (track, from, to) together. Checks the old values again, so a
    /// late edit or lock wins over a cached row. Gives the tracks that changed, with their key.
    pub fn change_keys(&self, changes: &[(i64, i32, i32)], prefs: Option<&str>) -> Result<Vec<(i64, i32)>> {
        let mut list: Vec<_> = changes.iter().map(|&(track, from, to)| DbKeyChange { track, from, to, done: false }).collect();
        self.write(|db, e| unsafe { db_change_keys(db, list.as_mut_ptr(), list.len(), prefs.map_or(NONE, text), e) })?;
        Ok(list.iter().filter(|c| c.done).map(|c| (c.track, c.to)).collect())
    }

    pub fn censors(&self, track: i64) -> Result<Vec<Censor>> {
        unsafe { self.rows(db_censors(self.handle(), track), |rows, c| db_next_censor(rows, c), |c: &DbCensor| Censor { id: c.id, start: c.start, end: c.end, beats: string(c.beats) }) }
    }

    /// Gives its id; that in `c` is not used.
    pub fn add_censor(&self, track: i64, c: &Censor) -> Result<i64> {
        self.write_for(|db, id, e| unsafe { db_add_censor(db, track, &c.c(), id, e) })
    }

    pub fn change_censor(&self, c: &Censor) -> Result<()> {
        self.write(|db, e| unsafe { db_change_censor(db, &c.c(), e) })
    }

    pub fn delete_censor(&self, id: i64) -> Result<()> {
        self.write(|db, e| unsafe { db_delete_censor(db, id, e) })
    }

    /// Whether a track uses its censored parts, and with which effect.
    pub fn censor_state(&self, track: i64) -> Option<(bool, i64)> {
        self.numbers(Numbers::CensorState, track).ok()?.pop().map(|[on, effect]| (on != 0, effect))
    }

    pub fn set_censor_state(&self, track: i64, on: bool, effect: i64) -> Result<()> {
        self.write(|db, e| unsafe { db_set_censor_state(db, track, on, effect, e) })
    }

    /// Adds dB to the gains of all analysed tracks, also of those in the trash.
    pub fn add_to_gains(&self, more: f64) -> Result<()> {
        self.write(|db, e| unsafe { db_add_to_gains(db, more, e) })
    }
}
