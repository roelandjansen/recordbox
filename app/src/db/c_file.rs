//! Files with a database through the C library (`c/src/database_file.h`): opening and closing them, transactions, and copies.
//! The queries that are still in Rust borrow the connection.

use super::c_write::{call, path_text};
use super::Db;
use crate::export::c_api::{Buf, Text};
use crate::model::WaveOverview;
use anyhow::{anyhow, Result};
use rusqlite::ffi::{sqlite3, sqlite3_blob};
use rusqlite::Connection;
use std::ffi::c_int;
use std::path::Path;
use std::ptr::null_mut;

extern "C" {
    fn db_open(path: Text, db: *mut *mut sqlite3, error: *mut Buf) -> bool;
    fn db_open_copy(path: Text, db: *mut *mut sqlite3, error: *mut Buf) -> bool;
    fn db_open_rekordbox(path: Text, db: *mut *mut sqlite3, error: *mut Buf) -> bool;
    fn db_close(db: *mut sqlite3);
    fn db_begin(db: *mut sqlite3, error: *mut Buf) -> bool;
    fn db_commit(db: *mut sqlite3, error: *mut Buf) -> bool;
    fn db_rollback(db: *mut sqlite3);
    fn db_flush(db: *mut sqlite3, all: bool, error: *mut Buf) -> bool;
    fn db_make_single(db: *mut sqlite3, error: *mut Buf) -> bool;
    fn db_copy(db: *mut sqlite3, path: Text, error: *mut Buf) -> bool;
    fn db_replace(db: *mut sqlite3, path: Text, error: *mut Buf) -> bool;
    fn db_check(path: Text) -> c_int;
    fn db_version(db: *mut sqlite3) -> i64;
    fn db_move_artwork(db: *mut sqlite3, folder: Text, error: *mut Buf) -> bool;
    fn db_open_wave(db: *mut sqlite3, track: i64, size: *mut usize) -> *mut sqlite3_blob;
    fn db_read_wave(wave: *mut sqlite3_blob, at: usize, out: *mut u8, len: usize) -> bool;
    fn db_close_wave(wave: *mut sqlite3_blob);
}

/// A connection that C opened and closes. `conn` borrows it, and has to go first: fields are dropped in this order.
pub struct File {
    conn: Connection,
    _closes: Closes,
}

struct Closes(*mut sqlite3);

// SAFETY: SQLite lets another thread use a connection, as long as it is one at a time; `Connection` is no different.
unsafe impl Send for Closes {}

impl Drop for Closes {
    fn drop(&mut self) {
        // SAFETY: it was opened by C, and nothing uses it any more.
        unsafe { db_close(self.0) }
    }
}

impl File {
    fn open(path: &Path, open: unsafe extern "C" fn(Text, *mut *mut sqlite3, *mut Buf) -> bool) -> Result<File> {
        let mut db = null_mut();
        // SAFETY: the path is there during the call; `db` is open when it gives true.
        unsafe {
            call(null_mut(), |_, e| open(path_text(path), &mut db, e)).map_err(|why| anyhow!(why))?;
            let closes = Closes(db);
            Ok(File { conn: Connection::from_handle(db)?, _closes: closes })
        }
    }

    /// A copy of the library of rekordbox, to read it; that it can be read is checked. See [`crate::rbimport::snapshot`].
    pub fn rekordbox(path: &Path) -> Result<File> {
        File::open(path, db_open_rekordbox)
    }
}

impl std::ops::Deref for File {
    type Target = Connection;

    fn deref(&self) -> &Connection {
        &self.conn
    }
}

#[derive(Debug, PartialEq)]
pub enum State {
    Sound,
    /// Or no database at all.
    Damaged,
    /// A database, but not a library.
    Other,
}

/// What the database in a file is.
pub fn check(path: &Path) -> State {
    // SAFETY: the path is there during the call.
    match unsafe { db_check(path_text(path)) } {
        0 => State::Sound,
        2 => State::Other,
        _ => State::Damaged,
    }
}

impl Db {
    /// Opens a library, or makes a new one. An older library is copied and then upgraded; one of a newer
    /// version is refused.
    pub fn open(path: &Path) -> Result<Db> {
        Ok(Db { conn: File::open(path, db_open)? })
    }

    /// Opens another copy of a library as it is. It has to be there.
    pub fn open_copy(path: &Path) -> Result<Db> {
        Ok(Db { conn: File::open(path, db_open_copy)? })
    }

    /// What follows is one change, until `commit` or `rollback`.
    pub fn begin(&self) -> Result<()> {
        self.write(|db, e| unsafe { db_begin(db, e) })
    }

    /// When it fails, everything since `begin` is undone.
    pub fn commit(&self) -> Result<()> {
        self.write(|db, e| unsafe { db_commit(db, e) })
    }

    pub fn rollback(&self) {
        // SAFETY: the connection is open.
        unsafe { db_rollback(self.handle()) }
    }

    /// Moves what is in the write-ahead log to the file. `all`: waits for other programs, and empties the log.
    pub fn flush(&self, all: bool) {
        let _ = self.write(|db, e| unsafe { db_flush(db, all, e) });
    }

    /// Everything in one file, without a log beside it.
    pub fn make_single(&self) -> Result<()> {
        self.write(|db, e| unsafe { db_make_single(db, e) })
    }

    /// Writes a complete copy to a new file.
    pub fn copy_to(&self, path: &Path) -> Result<()> {
        call(self.handle(), |db, e| unsafe { db_copy(db, path_text(path), e) }).map_err(|why| anyhow!(why))
    }

    /// Puts another library in the place of everything in this one, completely or not at all.
    pub fn replace_with(&self, path: &Path) -> Result<()> {
        call(self.handle(), |db, e| unsafe { db_replace(db, path_text(path), e) }).map_err(|why| anyhow!(why))
    }

    /// The version of its tables.
    pub fn version(&self) -> i64 {
        // SAFETY: the connection is open.
        unsafe { db_version(self.handle()) }
    }

    /// The pictures of the tracks are in this folder now.
    pub fn move_artwork(&self, folder: &Path) -> Result<()> {
        self.write(|db, e| unsafe { db_move_artwork(db, path_text(folder), e) })
    }

    pub fn wave_overview(&self, track: i64, bands: bool) -> Option<WaveOverview> {
        struct Wave(*mut sqlite3_blob);
        impl Drop for Wave {
            fn drop(&mut self) {
                // SAFETY: it is not used after this.
                unsafe { db_close_wave(self.0) }
            }
        }
        let mut size = 0;
        // SAFETY: the connection is open; not more is written than there is room for.
        unsafe {
            let wave = Wave(db_open_wave(self.handle(), track, &mut size));
            if wave.0.is_null() {
                return None;
            }
            WaveOverview::load(size, bands, |at, data| db_read_wave(wave.0, at, data.as_mut_ptr(), data.len()).then_some(()))
        }
    }
}

/// The key of every library of rekordbox; C has it too.
#[cfg(test)]
pub(crate) const REKORDBOX_KEY: &str = "402fd482c38817c35ffa8ffb8c7d93143b749e7d315df7a81732a1ff43608497";

/// One that Rust opened, and closes itself.
#[cfg(test)]
impl From<Connection> for File {
    fn from(conn: Connection) -> File {
        File { conn, _closes: Closes(null_mut()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// rekordbox encrypts its library. (What it can lack, and damaged files, are in c/tests/test_database_file.c.)
    #[test]
    fn opens_an_encrypted_library() {
        let dir = tempfile::tempdir().unwrap();
        for (name, key, good) in [("a.db", REKORDBOX_KEY, true), ("b.db", "another", false)] {
            let p = dir.path().join(name);
            let c = Connection::open(&p).unwrap();
            c.pragma_update(None, "key", key).unwrap();
            c.execute_batch(
                "CREATE TABLE djmdContent(ID, FolderPath, AnalysisDataPath, FileType, Rating, ColorID, DJPlayCount, BPM, rb_local_deleted);
                 CREATE TABLE djmdCue(ContentID, InMsec, OutMsec, Kind, Color, ActiveLoop, Comment, updated_at, rb_local_deleted);
                 CREATE TABLE djmdKey(ID, ScaleName, rb_local_deleted); CREATE TABLE djmdMyTag(ID, Name, ParentID, Seq, Attribute, rb_local_deleted);
                 CREATE TABLE djmdSongMyTag(ContentID, MyTagID, rb_local_deleted); INSERT INTO djmdKey VALUES(1, '8A', 0);
                 CREATE TABLE djmdPlaylist(ID, Seq, Name, Attribute, ParentID, SmartList, rb_local_deleted);
                 CREATE TABLE djmdSongPlaylist(PlaylistID, ContentID, TrackNo, rb_local_deleted);",
            )
            .unwrap();
            drop(c);
            assert!(!std::fs::read(&p).unwrap().starts_with(b"SQLite"));
            match File::rekordbox(&p) {
                Ok(f) => assert!(good && f.query_row("SELECT ScaleName FROM djmdKey", [], |r| r.get::<_, String>(0)).unwrap() == "8A" && f.execute("DELETE FROM djmdKey", []).is_err()),
                Err(e) => assert!(!good && e.to_string().contains("could not be read (unsupported version?)"), "{e}"),
            }
        }
    }

    /// The connection is closed when a library goes, also after queries that are kept to use them again.
    #[test]
    fn closes_its_file() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("library.db");
        let db = Db::open(&p).unwrap();
        assert_eq!(db.conn.prepare_cached("SELECT COUNT(*) FROM tracks").unwrap().query_row([], |r| r.get::<_, i64>(0)).unwrap(), 0);
        let open = || std::fs::read_dir("/proc/self/fd").unwrap().flatten().filter_map(|e| std::fs::read_link(e.path()).ok()).filter(|f| f.starts_with(dir.path())).count();
        assert!(open() > 0 && dir.path().join("library.db-wal").exists());
        // It can go to another thread.
        std::thread::spawn(move || drop(db)).join().unwrap();
        assert!(open() == 0 && !dir.path().join("library.db-wal").exists());
    }
}
