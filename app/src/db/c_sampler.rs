//! The sampler's samples, lists and packs in the library, through the C library (`c/src/database_sampler.h`).

use super::c_database::{string, Numbers};
use super::c_write::{path_text, NONE};
use super::Db;
use crate::export::c_api::{text, Buf, Text};
use crate::model::BeatGrid;
use crate::sampler_lib::{Sample, SamplerList};
use anyhow::{anyhow, Result};
use rusqlite::ffi::{sqlite3, sqlite3_stmt};
use std::collections::HashMap;
use std::ffi::c_int;
use std::path::Path;

/// `struct db_sample`
#[repr(C)]
struct DbSample {
    id: i64,
    mode: i64,
    bpm: i64,
    track: i64,
    place: i64,
    duration: f64,
    path: Text,
    name: Text,
}

/// `struct db_sampler_list`
#[repr(C)]
struct DbSamplerList {
    id: i64,
    parent: i64,
    seq: i64,
    kind: i64,
    name: Text,
}

extern "C" {
    fn db_samples(db: *mut sqlite3) -> *mut sqlite3_stmt;
    fn db_samples_of(db: *mut sqlite3, list: i64) -> *mut sqlite3_stmt;
    fn db_next_sample(rows: *mut sqlite3_stmt, s: *mut DbSample) -> c_int;
    fn db_add_sample(db: *mut sqlite3, s: *const DbSample, id: *mut i64, error: *mut Buf) -> bool;
    fn db_set_sample_length(db: *mut sqlite3, id: i64, duration: f64, bpm: i64, error: *mut Buf) -> bool;
    fn db_set_sample_modes(db: *mut sqlite3, samples: *const i64, count: usize, mode: i64, error: *mut Buf) -> bool;
    fn db_set_track_modes(db: *mut sqlite3, tracks: *const i64, count: usize, mode: i64, error: *mut Buf) -> bool;
    fn db_sampler_lists(db: *mut sqlite3) -> *mut sqlite3_stmt;
    fn db_next_sampler_list(rows: *mut sqlite3_stmt, l: *mut DbSamplerList) -> c_int;
    fn db_free_list_name(db: *mut sqlite3, parent: i64, name: Text, out: *mut Buf) -> bool;
    fn db_add_sampler_list(db: *mut sqlite3, parent: i64, name: Text, kind: i64, id: *mut i64, error: *mut Buf) -> bool;
    fn db_rename_sampler_list(db: *mut sqlite3, id: i64, name: Text, error: *mut Buf) -> bool;
    fn db_delete_sampler_list(db: *mut sqlite3, id: i64, error: *mut Buf) -> bool;
    fn db_is_in_sampler_list(db: *mut sqlite3, list: i64, sample: i64) -> bool;
    fn db_add_to_sampler_list(db: *mut sqlite3, list: i64, samples: *const i64, count: usize, error: *mut Buf) -> bool;
    fn db_remove_from_sampler_list(db: *mut sqlite3, list: i64, places: *const i64, count: usize, error: *mut Buf) -> bool;
    fn db_set_pack_grid(db: *mut sqlite3, sample: i64, path: Text, json: Text, error: *mut Buf) -> bool;
    fn db_pack_grid(db: *mut sqlite3, path: Text, json: *mut Buf, error: *mut Buf) -> bool;
    fn db_pack_list(db: *mut sqlite3, folder: Text, list: *mut i64) -> bool;
    fn db_set_pack_list(db: *mut sqlite3, folder: Text, list: i64, error: *mut Buf) -> bool;
    fn db_list_of_pack(db: *mut sqlite3, pack: Text, name: Text, list: *mut i64) -> bool;
}

/// SAFETY of the calls in this file: the connection is open, and what is pointed to is there during the call.
impl Db {
    /// SAFETY: as for `rows`.
    unsafe fn sample_rows(&self, rows: *mut sqlite3_stmt) -> Result<Vec<Sample>> {
        self.rows(rows, |rows, s| db_next_sample(rows, s), |s: &DbSample| Sample {
            id: s.id,
            path: string(s.path),
            name: string(s.name),
            mode: s.mode,
            bpm100: s.bpm,
            duration: s.duration,
            track_id: s.track,
            member: s.place,
        })
    }

    pub fn samples(&self) -> Result<Vec<Sample>> {
        unsafe { self.sample_rows(db_samples(self.handle())) }
    }

    /// A list's samples in its order.
    pub fn samples_of(&self, list: i64) -> Result<Vec<Sample>> {
        unsafe { self.sample_rows(db_samples_of(self.handle(), list)) }
    }

    /// The sample for a file, made when it is not there yet. The id and the place in `s` are not used.
    pub fn add_sample(&self, s: &Sample) -> Result<i64> {
        let c = DbSample { id: 0, mode: s.mode, bpm: s.bpm100, track: s.track_id, place: 0, duration: s.duration, path: text(&s.path), name: text(&s.name) };
        self.write_for(|db, id, e| unsafe { db_add_sample(db, &c, id, e) })
    }

    /// `bpm100` is for a loop that has none yet.
    pub fn set_sample_length(&self, id: i64, duration: f64, bpm100: i64) -> Result<()> {
        self.write(|db, e| unsafe { db_set_sample_length(db, id, duration, bpm100, e) })
    }

    pub fn set_sample_modes(&self, samples: &[i64], mode: i64) -> Result<()> {
        self.write(|db, e| unsafe { db_set_sample_modes(db, samples.as_ptr(), samples.len(), mode, e) })
    }

    /// Set the mode of the samples made from these collection tracks.
    pub fn set_track_modes(&self, tracks: &[i64], mode: i64) -> Result<()> {
        self.write(|db, e| unsafe { db_set_track_modes(db, tracks.as_ptr(), tracks.len(), mode, e) })
    }

    /// The mode of the sample made from a collection track, if there is one.
    pub fn track_mode(&self, track: i64) -> Option<i64> {
        self.ids(Numbers::SampleMode, track).ok()?.pop()
    }

    /// The same for all tracks.
    pub fn track_modes(&self) -> Result<HashMap<i64, i64>> {
        Ok(self.numbers(Numbers::SampleModes, 0)?.into_iter().map(|[track, mode]| (track, mode)).collect())
    }

    pub fn sampler_lists(&self) -> Result<Vec<SamplerList>> {
        unsafe {
            self.rows(db_sampler_lists(self.handle()), |rows, l| db_next_sampler_list(rows, l), |l: &DbSamplerList| SamplerList {
                id: l.id,
                seq: l.seq,
                name: string(l.name),
                attribute: l.kind,
                parent: l.parent,
            })
        }
    }

    /// The number of samples of each list, and of all with `ALL_SAMPLES`.
    pub fn sampler_counts(&self) -> Result<HashMap<i64, usize>> {
        Ok(self.numbers(Numbers::SamplerCounts, 0)?.into_iter().map(|[list, count]| (list, count as usize)).collect())
    }

    /// A name no sibling has: `name`, then `name(1)`, `name(2)`... (the pack import's rule).
    pub fn free_list_name(&self, parent: i64, name: &str) -> String {
        self.buffer(|b| unsafe { db_free_list_name(self.handle(), parent, text(name), b) }, |n| String::from_utf8_lossy(n).into_owned()).unwrap_or_else(|| name.to_string())
    }

    pub fn add_sampler_list(&self, parent: i64, name: &str, kind: i64) -> Result<i64> {
        self.write_for(|db, id, e| unsafe { db_add_sampler_list(db, parent, text(name), kind, id, e) })
    }

    pub fn rename_sampler_list(&self, id: i64, name: &str) -> Result<()> {
        self.write(|db, e| unsafe { db_rename_sampler_list(db, id, text(name), e) })
    }

    /// Delete a list or a folder with everything in it. The samples themselves stay (they are
    /// still under All Samples), as tracks stay in the collection when a playlist goes.
    pub fn delete_sampler_list(&self, id: i64) -> Result<()> {
        self.write(|db, e| unsafe { db_delete_sampler_list(db, id, e) })
    }

    pub fn is_in_sampler_list(&self, list: i64, sample: i64) -> bool {
        unsafe { db_is_in_sampler_list(self.handle(), list, sample) }
    }

    /// Append samples to a list (`addTrackToSamplerListInternal`), numbering on from its last row.
    pub fn add_to_sampler_list(&self, list: i64, samples: &[i64]) -> Result<()> {
        self.write(|db, e| unsafe { db_add_to_sampler_list(db, list, samples.as_ptr(), samples.len(), e) })
    }

    /// Take rows (`Sample::member`) out of a list and close the gaps in its numbering.
    pub fn remove_from_sampler_list(&self, list: i64, members: &[i64]) -> Result<()> {
        self.write(|db, e| unsafe { db_remove_from_sampler_list(db, list, members.as_ptr(), members.len(), e) })
    }

    /// Keep the grid that a pack gives for a sample, for as long as its file does not change.
    pub fn set_pack_grid(&self, sample: i64, path: &Path, json: Option<&str>) -> Result<()> {
        self.write(|db, e| unsafe { db_set_pack_grid(db, sample, path_text(path), json.map_or(NONE, text), e) })
    }

    pub fn pack_grid(&self, path: &str) -> Result<Option<BeatGrid>> {
        let mut done = Ok(());
        let grid = self.buffer(
            |json| {
                done = self.write(|db, e| unsafe { db_pack_grid(db, text(path), json, e) });
                done.is_ok()
            },
            |json| std::str::from_utf8(json).ok().and_then(super::c_stored::decode_grid),
        );
        done.map_err(|e| anyhow!("the grid of the sample could not be read: {e}"))?;
        Ok(grid.flatten())
    }

    /// The folder in the tree that was made for the pack in this folder, if it is still there.
    pub fn pack_list(&self, dir: &Path) -> Option<i64> {
        let mut list = 0;
        unsafe { db_pack_list(self.handle(), path_text(dir), &mut list) }.then_some(list)
    }

    pub fn set_pack_list(&self, dir: &Path, list: i64) -> Result<()> {
        self.write(|db, e| unsafe { db_set_pack_list(db, path_text(dir), list, e) })
    }

    /// The newest list with this name among those that came with a pack and have samples.
    pub fn list_of_pack(&self, pack: &str, name: &str) -> Option<i64> {
        let mut list = 0;
        unsafe { db_list_of_pack(self.handle(), text(pack), text(name), &mut list) }.then_some(list)
    }
}
