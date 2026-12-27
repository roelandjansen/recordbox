//! The app's own private library database (SQLite in ~/.local/share/Recordbox).
//! It never opens or writes rekordbox's library, and never writes to audio files.

pub(crate) mod c_database;
pub(crate) mod c_write;
pub(crate) mod grid;
#[cfg(test)]
mod old_open;
#[cfg(test)]
mod old_reads;
#[cfg(test)]
mod old_writes;

use crate::model::*;
use anyhow::Result;
use rusqlite::Connection;
use std::path::PathBuf;

pub fn data_dir() -> PathBuf {
    if let Ok(d) = std::env::var("PREPDECK_DATA") {
        let p = PathBuf::from(d);
        let _ = std::fs::create_dir_all(&p);
        return p;
    }
    let base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
    let p = base.join("Recordbox");
    // The app was called PrepDeck before: its library folder moves over once, unchanged.
    let old = base.join("PrepDeck");
    if !p.exists() && old.is_dir() {
        let _ = std::fs::rename(&old, &p);
    }
    let _ = std::fs::create_dir_all(&p);
    p
}

pub fn artwork_dir() -> PathBuf {
    let p = data_dir().join("artwork");
    let _ = std::fs::create_dir_all(&p);
    p
}

pub struct Db {
    pub conn: Connection,
}

impl Db {
    /// Opens a library, or makes a new one. An older library is copied and then upgraded; one of a newer
    /// version is refused.
    pub fn open(path: &std::path::Path) -> Result<Db> {
        let db = Db { conn: Connection::open(path)? };
        db.make_ready(path)?;
        Ok(db)
    }

    pub fn wave_overview(&self, track: i64, bands: bool) -> Option<WaveOverview> {
        let blob = self.conn.blob_open(rusqlite::MAIN_DB, "waves", "data", track, true).ok()?;
        WaveOverview::load(blob.len(), bands, |offset, data| blob.read_at_exact(data, offset).ok())
    }
}

/// What a trashed track had in the library.
#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct TrashEntry {
    track: Track,
    cues: Vec<Cue>,
    grid: Option<BeatGrid>,
    /// (playlist id, position among its tracks when removed)
    playlists: Vec<(i64, i64)>,
    tags: Vec<i64>,
    #[serde(default)]
    xml_extra: crate::importer::XmlExtra,
    #[serde(default)]
    vocal: Option<Vec<u8>>,
    #[serde(default)]
    peak: Option<f32>,
    #[serde(default)]
    stamp: Option<(i64, i64)>,
}

#[cfg(test)]
mod schema_tests {
    use super::*;

    #[test]
    fn trash_and_restore_keep_everything() {
        let dir = std::env::temp_dir().join(format!("recordbox_trash_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let db = Db::open(&dir.join("library.db")).unwrap();
        let mk = |p: &str| Track { path: p.into(), title: p.into(), artist: "X".into(), ..Default::default() };
        let a = db.insert_track(&mk("/a.mp3")).unwrap();
        let b = db.insert_track(&mk("/b.mp3")).unwrap();
        let c = db.insert_track(&mk("/c.mp3")).unwrap();
        let pl = db.create_node(0, "Set", NodeKind::Playlist, None).unwrap();
        db.set_playlist_tracks(pl, &[a, b, c]).unwrap();
        let tag = db.add_mytag(0, "Peak").unwrap();
        db.set_track_tag(b, tag, true).unwrap();
        db.save_cue(&Cue { id: 0, track_id: b, kind: CueKind::Hot, slot: 1, start: 3.0, end: None, color: 5, comment: "in".into(), active_loop: false }).unwrap();
        db.save_grid(b, &BeatGrid::constant(0.2, 124.0, 1)).unwrap();
        db.trash_track(b).unwrap();
        assert!(db.track(b).is_none());
        assert_eq!(db.playlist_tracks(pl).unwrap(), vec![a, c]);
        let list = db.trash_list().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(db.restore_trash(list[0].0).unwrap(), Some(b));
        assert_eq!(db.playlist_tracks(pl).unwrap(), vec![a, b, c]);
        assert_eq!(db.cues(b).unwrap()[0].comment, "in");
        assert!(db.grid(b).is_some());
        assert!(db.track_tags().unwrap()[&b].contains(&tag));
        assert!(db.trash_list().unwrap().is_empty());
        // Two removed from the middle come back in their places when restored newest first.
        db.trash_track(b).unwrap();
        db.trash_track(c).unwrap();
        assert_eq!(db.playlist_tracks(pl).unwrap(), vec![a]);
        let mut ids: Vec<i64> = db.trash_list().unwrap().into_iter().map(|e| e.0).collect();
        ids.sort_by(|x, y| y.cmp(x));
        for t in ids {
            db.restore_trash(t).unwrap();
        }
        assert_eq!(db.playlist_tracks(pl).unwrap(), vec![a, b, c]);
        // A track re-imported meanwhile is not duplicated.
        db.trash_track(a).unwrap();
        db.insert_track(&mk("/a.mp3")).unwrap();
        let t = db.trash_list().unwrap()[0].0;
        assert_eq!(db.restore_trash(t).unwrap(), None);
        assert_eq!(db.purge_trash(None).unwrap(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unavailable_gain_stays_unavailable() {
        let dir = std::env::temp_dir().join(format!("recordbox_gain_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let db = Db::open(&dir.join("library.db")).unwrap();
        let id = db.insert_track(&Track { path: "/s.wav".into(), gain_db: f32::NAN, ..Default::default() }).unwrap();
        assert!(db.track(id).unwrap().gain_db.is_nan());
        // Through the trash (JSON) and back.
        db.trash_track(id).unwrap();
        let t = db.trash_list().unwrap()[0].0;
        let back = db.restore_trash(t).unwrap().unwrap();
        assert!(db.track(back).unwrap().gain_db.is_nan());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn key_spelling_survives_storage() {
        let dir = std::env::temp_dir().join(format!("recordbox_keytext_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let db = Db::open(&dir.join("library.db")).unwrap();
        let mut t = Track { path: "/a.mp3".into(), key: crate::model::parse_key("7A"), key_text: "7A".into(), ..Default::default() };
        t.id = db.insert_track(&t).unwrap();
        assert_eq!(db.track(t.id).unwrap().key_text, "7A");
        t.set_key(crate::model::parse_key("Fm"));
        db.update_track(&t).unwrap();
        let back = db.track(t.id).unwrap();
        assert_eq!((back.key_label(false), back.key_text.as_str()), ("Fm".to_string(), ""));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn upgrades_with_backup_and_refuses_newer() {
        let dir = std::env::temp_dir().join(format!("recordbox_schema_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("library.db");
        // An old, unversioned library.
        {
            let c = Connection::open(&p).unwrap();
            c.execute_batch("CREATE TABLE tracks(id INTEGER PRIMARY KEY, path TEXT UNIQUE NOT NULL);").unwrap();
        }
        let db = Db::open(&p).unwrap();
        let v: i64 = db.conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(v, 3);
        drop(db);
        let backups = std::fs::read_dir(&dir).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".bak.db")).count();
        assert_eq!(backups, 1);
        // Reopening the current version makes no new backup.
        drop(Db::open(&p).unwrap());
        assert_eq!(std::fs::read_dir(&dir).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".bak.db")).count(), 1);
        // A newer schema is refused.
        Connection::open(&p).unwrap().execute_batch("PRAGMA user_version = 99;").unwrap();
        assert!(Db::open(&p).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
