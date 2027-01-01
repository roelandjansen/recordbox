//! File > Library > Backup Library / Restore Library, through the C library (`c/src/backup.h`, which tells what is in a backup).
//!
//! Restoring checks the backup, keeps a copy of the present library, and then replaces what is in the open database, so
//! the app keeps running. Music files are only ever added: a file that exists is never written over.

use crate::db::c_write::{call, path_text};
use crate::db::Db;
use crate::export::c_api::{buf_free, Buf, Text};
use crate::wake::Again as _;
use anyhow::{anyhow, Result};
use rusqlite::ffi::sqlite3;
use std::ffi::{c_int, c_void, OsStr};
use std::mem::zeroed;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[cfg(test)]
mod old;

#[repr(C)]
pub(crate) struct BackupRequest {
    pub archive: Text,
    pub library: Text,
    pub pictures: Text,
    pub music: bool,
    pub progress: unsafe extern "C" fn(*mut c_void, u64, u64, Text) -> bool,
    pub context: *mut c_void,
}

#[repr(C)]
pub(crate) struct BackupContents {
    pub tracks: u64,
    pub pictures: u64,
    pub music: u64,
    pub missing: u64,
    pub created: Buf,
    pub list: Buf,
}

#[repr(C)]
pub(crate) struct BackupUnpacked {
    pub contents: BackupContents,
    pub music: u64,
    pub failed: u64,
}

extern "C" {
    fn backup_free_contents(c: *mut BackupContents);
    fn backup_write(r: *const BackupRequest, contents: *mut BackupContents, size: *mut u64, error: *mut Buf) -> c_int;
    fn backup_read(archive: Text, contents: *mut BackupContents, error: *mut Buf) -> bool;
    fn backup_unpack(r: *const BackupRequest, u: *mut BackupUnpacked, error: *mut Buf) -> c_int;
    fn backup_restore(db: *mut sqlite3, folder: Text, copies: Text, copy: *mut Buf, error: *mut Buf) -> bool;
}

/// What is in a backup.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Contents {
    /// Date and time, such as 2024-01-31T23:59:59+01:00.
    pub created: String,
    pub tracks: u64,
    pub artwork: u64,
    pub music: u64,
    /// Music files that could not be read when it was made.
    pub music_missing: u64,
}

impl Contents {
    /// SAFETY: `c` is one of the C library; it is freed.
    unsafe fn take(c: &mut BackupContents) -> Contents {
        let contents = Contents { created: String::from_utf8_lossy(bytes(&c.created)).into_owned(), tracks: c.tracks, artwork: c.pictures, music: c.music, music_missing: c.missing };
        backup_free_contents(c);
        contents
    }

    /// Without the seconds.
    pub fn made(&self) -> String {
        self.created.get(..16).unwrap_or(&self.created).replace('T', " ")
    }
}

/// SAFETY: the buffer is a valid one, and not changed while the bytes are used.
unsafe fn bytes(b: &Buf) -> &[u8] {
    if b.len > 0 { std::slice::from_raw_parts(b.data, b.len) } else { &[] }
}

/// Progress: (done, total, what is being written).
pub type Progress<'a> = &'a dyn Fn(u64, u64, &str);

pub fn is_cancel(e: &anyhow::Error) -> bool {
    e.to_string() == "cancelled"
}

struct Reports<'a> {
    progress: Progress<'a>,
    cancel: &'a AtomicBool,
}

/// SAFETY: `context` is a `Reports`, and the text is there during the call.
unsafe extern "C" fn report(context: *mut c_void, done: u64, total: u64, what: Text) -> bool {
    let r = &*context.cast::<Reports>();
    (r.progress)(done, total, &crate::export::c_api::given(what));
    !r.cancel.load(Ordering::Relaxed)
}

/// Calls `work` with what it asks for. `library` is a folder when a backup is put back.
fn run(archive: &Path, library: &Path, pictures: &Path, music: bool, progress: Progress, cancel: &AtomicBool, work: impl FnOnce(*const BackupRequest, *mut Buf) -> c_int) -> Result<()> {
    let mut reports = Reports { progress, cancel };
    let request = BackupRequest { archive: path_text(archive), library: path_text(library), pictures: path_text(pictures), music, progress: report, context: (&raw mut reports).cast() };
    let mut cancelled = false;
    let done = call(null_mut(), |_, e| {
        let result = work(&request, e);
        cancelled = result == 2;
        result == 0
    });
    done.map_err(|why| if cancelled { anyhow!("cancelled") } else { anyhow!(why) })
}

/// Write a backup of the library at `db_path` to `dest`, and give what is in it and its size. The archive appears under
/// its final name only once it is complete.
pub fn write_backup(db_path: &Path, artwork_dir: &Path, dest: &Path, with_music: bool, progress: Progress, cancel: &AtomicBool) -> Result<(Contents, u64)> {
    // SAFETY: contents of zeros are empty ones; they are freed by `take`.
    unsafe {
        let (mut c, mut size): (BackupContents, u64) = (zeroed(), 0);
        let done = run(dest, db_path, artwork_dir, with_music, progress, cancel, |r, e| backup_write(r, &mut c, &mut size, e));
        let contents = Contents::take(&mut c);
        done.map(|()| (contents, size))
    }
}

pub fn read_contents(archive: &Path) -> Result<Contents> {
    // SAFETY: as above.
    unsafe {
        let mut c: BackupContents = zeroed();
        let done = call(null_mut(), |_, e| backup_read(path_text(archive), &mut c, e));
        let contents = Contents::take(&mut c);
        done.map(|()| contents).map_err(|why| anyhow!(why))
    }
}

/// A backup that was checked, with its library ready to be put in place.
#[derive(Debug)]
pub struct Staged {
    pub contents: Contents,
    pub work_dir: PathBuf,
    pub music_restored: u64,
    /// Music files that could not be put back at their original place.
    pub music_failed: u64,
}

/// Unpack and check a backup without touching the present library. Artwork and (when
/// `with_music`) music files that are absent on this computer are added; nothing that exists
/// is replaced.
pub fn stage_restore(archive: &Path, work_dir: &Path, artwork_dir: &Path, with_music: bool, progress: Progress, cancel: &AtomicBool) -> Result<Staged> {
    // SAFETY: as above.
    unsafe {
        let mut u: BackupUnpacked = zeroed();
        let done = run(archive, work_dir, artwork_dir, with_music, progress, cancel, |r, e| backup_unpack(r, &mut u, e));
        let contents = Contents::take(&mut u.contents);
        done.map(|()| Staged { contents, work_dir: work_dir.to_path_buf(), music_restored: u.music, music_failed: u.failed })
    }
}

/// Put a staged backup in place of the open library: first a copy of the present library is
/// written to `safety_dir`, then the snapshot replaces the database's contents in one step.
/// Returns the path of the safety copy.
pub fn apply_restore(db: &Db, staged: &Staged, safety_dir: &Path) -> Result<PathBuf> {
    // SAFETY: a buffer of zeros is an empty one; its bytes are copied before it is freed.
    unsafe {
        let mut copy: Buf = zeroed();
        let done = call(db.handle(), |db, e| backup_restore(db, path_text(&staged.work_dir), path_text(safety_dir), &mut copy, e));
        let path = PathBuf::from(OsStr::from_bytes(bytes(&copy)));
        buf_free(&mut copy);
        done.map(|()| path).map_err(|why| anyhow!(why))
    }
}

// ------------------------------------------------------------------ background job

pub enum Outcome {
    Backup(Result<(Contents, u64)>, PathBuf),
    Restore(Result<Staged>),
}

pub struct Job {
    pub restore: bool,
    pub cancel: Arc<AtomicBool>,
    /// (done, total, what), updated by the worker.
    pub progress: Arc<parking_lot::Mutex<(u64, u64, String)>>,
    pub rx: crossbeam_channel::Receiver<Outcome>,
}

fn spawn(restore: bool, ctx: crate::context::Context, work: impl FnOnce(Progress, &AtomicBool) -> Outcome + Send + 'static) -> Job {
    let cancel = Arc::new(AtomicBool::new(false));
    let progress = Arc::new(parking_lot::Mutex::new((0u64, 0u64, String::new())));
    let (tx, rx) = crossbeam_channel::bounded(1);
    let (c2, p2) = (cancel.clone(), progress.clone());
    std::thread::spawn(move || {
        let ctx2 = ctx.clone();
        let report = move |d: u64, t: u64, w: &str| {
            *p2.lock() = (d, t, w.to_string());
            ctx2.again();
        };
        let out = work(&report, &c2);
        let _ = tx.send(out);
        ctx.again();
    });
    Job { restore, cancel, progress, rx }
}

pub fn start_backup(ctx: crate::context::Context, dest: PathBuf, with_music: bool) -> Job {
    let db = crate::db::data_dir().join("library.db");
    let art = crate::db::artwork_dir();
    spawn(false, ctx, move |p, c| Outcome::Backup(write_backup(&db, &art, &dest, with_music, p, c), dest.clone()))
}

pub fn start_restore(ctx: crate::context::Context, archive: PathBuf) -> Job {
    let work = crate::db::data_dir().join("restore-work");
    let art = crate::db::artwork_dir();
    spawn(true, ctx, move |p, c| Outcome::Restore(stage_restore(&archive, &work, &art, true, p, c)))
}

/// Called every frame: finish a backup or restore whose worker is done.
pub fn poll(app: &mut crate::app::App) {
    let Some(job) = &app.dialogs.ext.backup_job else { return };
    let Ok(out) = job.rx.try_recv() else { return };
    app.dialogs.ext.backup_job = None;
    let done = match out {
        Outcome::Backup(Ok((s, size)), dest) => {
            let mut t = format!("{} track(s), {} artwork file(s)", s.tracks, s.artwork);
            if s.music > 0 || s.music_missing > 0 {
                t.push_str(&format!(", {} music file(s)", s.music));
            }
            if s.music_missing > 0 {
                t.push_str(&format!(" ({} music file(s) could not be read and are not in the backup)", s.music_missing));
            }
            ("Library Backup".to_string(), format!("Backup is finished.\n{t}\n{:.1} MB: {}", size as f64 / 1e6, dest.display()))
        }
        Outcome::Backup(Err(e), _) if is_cancel(&e) => ("Library Backup".into(), "Backup has been canceled.".into()),
        Outcome::Backup(Err(e), _) => ("Library Backup".into(), format!("Failed to back up the collection.\n{e:#}")),
        Outcome::Restore(Err(e)) if is_cancel(&e) => ("Library Restoration".into(), "Restore is canceled.".into()),
        Outcome::Restore(Err(e)) => ("Library Restoration".into(), format!("Failed to restore the collection.\n{e:#}\nThe present library was not changed.")),
        Outcome::Restore(Ok(staged)) => {
            let safety_dir = crate::db::data_dir().join("backups");
            match apply_restore(&app.db, &staged, &safety_dir) {
                Ok(safety) => {
                    reload_after_restore(app);
                    let made = staged.contents.made();
                    let mut t = format!("Collection was restored.\n{} track(s), from the backup made {made}.", app.tracks.len());
                    if staged.music_restored > 0 {
                        t.push_str(&format!(" {} music file(s) put back.", staged.music_restored));
                    }
                    if staged.music_failed > 0 {
                        t.push_str(&format!("\nOne or more tracks were not restored: {} music file(s) could not be written to their original location.", staged.music_failed));
                    }
                    t.push_str(&format!("\nThe library as it was before is kept at {}", safety.display()));
                    ("Library Restoration".into(), t)
                }
                Err(e) => ("Library Restoration".into(), format!("Failed to restore the collection.\n{e:#}\nThe present library was not changed.")),
            }
        }
    };
    app.dialogs.ext.backup_done = Some(done);
}

/// Everything the app holds in memory is read again from the restored database.
fn reload_after_restore(app: &mut crate::app::App) {
    // Both decks are emptied: their tracks may not exist in the restored library.
    for d in 0..2u8 {
        app.with_deck(d, |a| a.unload_track());
    }
    app.undo.clear();
    app.redo.clear();
    // Drop the old library's cached key pairs and re-check the restored choice on the next frame.
    app.keynn = Default::default();
    if let Some(p) = app.db.setting("prefs").and_then(|s| serde_json::from_str::<crate::app::Prefs>(&s).ok()) {
        // This computer's audio device and extra device folders stay as they are.
        let (dev, extra) = (app.prefs.audio_device.clone(), app.prefs.devices_extra.clone());
        app.prefs = p;
        app.prefs.audio_device = dev;
        app.prefs.devices_extra = extra;
        app.save_prefs();
    }
    app.textures.clear();
    app.selected.clear();
    app.anchor = None;
    app.anchor_id = None;
    app.side = crate::app::SideMode::Collection;
    app.view = crate::app::View::Collection;
    app.sub_view = crate::app::View::Collection;
    app.reload_all();
    app.list_dirty = true;
}

#[cfg(test)]
mod tests {
    use super::old::{stored, Manifest, FORMAT};
    use super::*;
    use std::io::Write;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("recordbox_backup_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn titles(c: &rusqlite::Connection) -> Vec<String> {
        let mut st = c.prepare("SELECT title FROM tracks ORDER BY title").unwrap();
        let v = st.query_map([], |r| r.get::<_, String>(0)).unwrap().map(|x| x.unwrap()).collect();
        v
    }

    #[test]
    fn backup_restore_round_trip() {
        let d = dir("roundtrip");
        let (art, music) = (d.join("artwork"), d.join("music"));
        std::fs::create_dir_all(&art).unwrap();
        std::fs::create_dir_all(&music).unwrap();
        std::fs::write(art.join("aa.jpg"), b"jpeg bytes").unwrap();
        let song = music.join("one.mp3");
        std::fs::write(&song, vec![7u8; 3000]).unwrap();
        let db_path = d.join("library.db");
        let db = Db::open(&db_path).unwrap();
        let mut t = crate::importer::read_track(&song);
        t.title = "One".into();
        t.artwork = "/some/other/computer/artwork/aa.jpg".into();
        db.insert_track(&t).unwrap();
        let mut gone = t.clone();
        gone.path = music.join("gone.mp3").to_string_lossy().to_string();
        gone.title = "Gone".into();
        db.insert_track(&gone).unwrap();
        db.set_setting("prefs", r#"{"key_alnum":true}"#);
        let pl = db.create_node(0, "Set", crate::model::NodeKind::Playlist, None).unwrap();

        let archive = d.join("backup.zip");
        let never = AtomicBool::new(false);
        let seen = std::cell::Cell::new(0u64);
        let (s, size) = write_backup(&db_path, &art, &archive, true, &|done, _, _| seen.set(seen.get().max(done)), &never).unwrap();
        assert_eq!((s.tracks, s.artwork, s.music, s.music_missing), (2, 1, 1, 1));
        assert!(seen.get() >= 3000, "progress counts bytes");
        assert!(!d.join("backup.zip.partial").exists());
        assert_eq!(size, archive.metadata().unwrap().len());
        assert_eq!(read_contents(&archive).unwrap(), s);

        // The library changes after the backup; the music file and artwork disappear.
        db.conn.execute("DELETE FROM tracks WHERE title='One'", []).unwrap();
        db.conn.execute("UPDATE tracks SET title='Changed'", []).unwrap();
        db.delete_node(pl).unwrap();
        db.set_setting("prefs", r#"{"key_alnum":false}"#);
        std::fs::remove_file(&song).unwrap();
        std::fs::remove_file(art.join("aa.jpg")).unwrap();
        assert_eq!(titles(&db.conn), vec!["Changed"]);

        let staged = stage_restore(&archive, &d.join("work"), &art, true, &|_, _, _| {}, &never).unwrap();
        assert_eq!(staged.music_restored, 1);
        assert_eq!(staged.music_failed, 0);
        // Staging leaves the open library alone.
        assert_eq!(titles(&db.conn), vec!["Changed"]);
        let safety = apply_restore(&db, &staged, &d.join("backups")).unwrap();
        assert_eq!(titles(&db.conn), vec!["Gone", "One"]);
        assert_eq!(db.setting("prefs").as_deref(), Some(r#"{"key_alnum":true}"#));
        assert_eq!(db.playlists().unwrap().len(), 1);
        assert_eq!(std::fs::read(&song).unwrap(), vec![7u8; 3000]);
        assert_eq!(std::fs::read(art.join("aa.jpg")).unwrap(), b"jpeg bytes");
        // Artwork now points into this computer's artwork folder.
        let a: String = db.conn.query_row("SELECT artwork FROM tracks WHERE title='One'", [], |r| r.get(0)).unwrap();
        assert_eq!(a, art.join("aa.jpg").to_string_lossy());
        // The library as it was before the restore is kept.
        let before = rusqlite::Connection::open(&safety).unwrap();
        assert_eq!(titles(&before), vec!["Changed"]);
        assert!(!d.join("work").exists());
        // The restored database still takes writes through the same connection.
        db.set_setting("after", "1");
        assert_eq!(db.setting("after").as_deref(), Some("1"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn existing_music_is_never_replaced_and_bad_archives_are_refused() {
        let d = dir("refuse");
        let art = d.join("artwork");
        std::fs::create_dir_all(&art).unwrap();
        let song = d.join("keep.mp3");
        std::fs::write(&song, b"original").unwrap();
        let db_path = d.join("library.db");
        let db = Db::open(&db_path).unwrap();
        let mut t = crate::importer::read_track(&song);
        t.title = "Keep".into();
        db.insert_track(&t).unwrap();
        let archive = d.join("b.zip");
        let never = AtomicBool::new(false);
        write_backup(&db_path, &art, &archive, true, &|_, _, _| {}, &never).unwrap();
        // The file is edited after the backup: a restore leaves it as it is now.
        std::fs::write(&song, b"edited since").unwrap();
        let staged = stage_restore(&archive, &d.join("work"), &art, true, &|_, _, _| {}, &never).unwrap();
        assert_eq!(staged.music_restored, 0);
        assert_eq!(std::fs::read(&song).unwrap(), b"edited since");

        // Not a zip, a zip without a manifest, and a damaged database are all refused, and
        // the open library is untouched.
        let junk = d.join("junk.zip");
        std::fs::write(&junk, b"not a zip at all").unwrap();
        assert!(stage_restore(&junk, &d.join("w2"), &art, true, &|_, _, _| {}, &never).is_err());
        let other = d.join("other.zip");
        {
            let mut zw = zip::ZipWriter::new(std::fs::File::create(&other).unwrap());
            zw.start_file("hello.txt", stored()).unwrap();
            zw.write_all(b"hi").unwrap();
            zw.finish().unwrap();
        }
        assert!(read_contents(&other).is_err());
        let bad = d.join("bad.zip");
        {
            let mut zw = zip::ZipWriter::new(std::fs::File::create(&bad).unwrap());
            zw.start_file("library.db", stored()).unwrap();
            zw.write_all(&vec![0x55u8; 4096]).unwrap();
            zw.start_file("manifest.json", stored()).unwrap();
            zw.write_all(&serde_json::to_vec(&Manifest { app: "recordbox".into(), format: FORMAT, ..Default::default() }).unwrap()).unwrap();
            zw.finish().unwrap();
        }
        assert!(stage_restore(&bad, &d.join("w3"), &art, true, &|_, _, _| {}, &never).is_err());
        let newer = d.join("newer.zip");
        {
            let mut zw = zip::ZipWriter::new(std::fs::File::create(&newer).unwrap());
            zw.start_file("library.db", stored()).unwrap();
            zw.start_file("manifest.json", stored()).unwrap();
            zw.write_all(&serde_json::to_vec(&Manifest { app: "recordbox".into(), format: FORMAT + 1, ..Default::default() }).unwrap()).unwrap();
            zw.finish().unwrap();
        }
        assert!(read_contents(&newer).unwrap_err().to_string().contains("newer"));
        assert_eq!(titles(&db.conn), vec!["Keep"]);

        // Cancelling leaves no archive behind.
        let cancelled = AtomicBool::new(true);
        let out = d.join("c.zip");
        let e = write_backup(&db_path, &art, &out, true, &|_, _, _| {}, &cancelled).unwrap_err();
        assert!(is_cancel(&e));
        assert!(!out.exists() && !d.join("c.zip.partial").exists());
        db.flush(true);
        let _ = std::fs::remove_dir_all(&d);
    }
}
