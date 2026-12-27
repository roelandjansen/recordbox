//! The app's own private library database (SQLite in ~/.local/share/Recordbox).
//! It never opens or writes rekordbox's library, and never writes to audio files.

pub(crate) mod c_database;
mod c_write;
pub(crate) mod grid;
#[cfg(test)]
mod old_reads;
#[cfg(test)]
mod old_writes;

use crate::model::*;
use anyhow::Result;
use rusqlite::{params, Connection};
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

/// Library schema version (SQLite user_version). Version 0 is a library from before
/// versioning; 2 is the current layout.
pub const SCHEMA_VERSION: i64 = 3;

impl Db {
    pub fn open(path: &std::path::Path) -> Result<Db> {
        // Refuse a library from a newer Recordbox; back up an older one before upgrading it.
        let existed = path.metadata().map(|m| m.len() > 0).unwrap_or(false);
        if existed {
            let probe = Connection::open(path)?;
            let v: i64 = probe.query_row("PRAGMA user_version", [], |r| r.get(0))?;
            let has_tables: bool = probe.query_row("SELECT count(*) FROM sqlite_master WHERE name='tracks'", [], |r| r.get::<_, i64>(0)).map(|n| n > 0)?;
            drop(probe);
            if v > SCHEMA_VERSION {
                anyhow::bail!("This library was written by a newer version of recordbox (schema {v}); update recordbox to open it. It was not changed.");
            }
            if v < SCHEMA_VERSION && has_tables {
                let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
                let backup = path.with_file_name(format!("library.v{v}-{stamp}.bak.db"));
                // VACUUM INTO writes a consistent copy that includes the write-ahead log.
                let c = Connection::open(path)?;
                c.execute("VACUUM INTO ?1", [backup.to_string_lossy().to_string()])?;
            }
        }
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON;
            CREATE TABLE IF NOT EXISTS tracks(
                id INTEGER PRIMARY KEY, path TEXT UNIQUE NOT NULL, title TEXT DEFAULT '', artist TEXT DEFAULT '',
                album TEXT DEFAULT '', album_artist TEXT DEFAULT '', genre TEXT DEFAULT '', label TEXT DEFAULT '',
                remixer TEXT DEFAULT '', original_artist TEXT DEFAULT '', composer TEXT DEFAULT '', lyricist TEXT DEFAULT '',
                mix_name TEXT DEFAULT '', comment TEXT DEFAULT '', grouping TEXT DEFAULT '', message TEXT DEFAULT '',
                year INTEGER DEFAULT 0, track_no INTEGER DEFAULT 0, disc_no INTEGER DEFAULT 0, release_date TEXT DEFAULT '',
                duration REAL DEFAULT 0, sample_rate INTEGER DEFAULT 0, bitrate INTEGER DEFAULT 0, bit_depth INTEGER DEFAULT 0,
                file_size INTEGER DEFAULT 0, file_type TEXT DEFAULT '', bpm REAL DEFAULT 0, key INTEGER DEFAULT -1,
                rating INTEGER DEFAULT 0, color INTEGER DEFAULT 0, date_added TEXT DEFAULT '', date_created TEXT DEFAULT '',
                play_count INTEGER DEFAULT 0, analyzed INTEGER DEFAULT 0, grid_locked INTEGER DEFAULT 0,
                autoload_hotcue INTEGER DEFAULT 1, gain_db REAL DEFAULT 0, artwork TEXT DEFAULT '');
            CREATE TABLE IF NOT EXISTS cues(
                id INTEGER PRIMARY KEY, track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                kind INTEGER NOT NULL, slot INTEGER NOT NULL, start REAL NOT NULL, end_ REAL,
                color INTEGER DEFAULT 0, comment TEXT DEFAULT '', active_loop INTEGER DEFAULT 0);
            CREATE INDEX IF NOT EXISTS cues_track ON cues(track_id);
            CREATE TABLE IF NOT EXISTS grids(track_id INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE, json TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS waves(track_id INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE, data BLOB NOT NULL, preview BLOB NOT NULL);
            CREATE TABLE IF NOT EXISTS playlists(id INTEGER PRIMARY KEY, parent INTEGER NOT NULL, name TEXT NOT NULL,
                kind INTEGER NOT NULL, seq INTEGER NOT NULL, smart TEXT);
            CREATE TABLE IF NOT EXISTS playlist_tracks(playlist_id INTEGER NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
                track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE, seq INTEGER NOT NULL);
            CREATE INDEX IF NOT EXISTS pt_pl ON playlist_tracks(playlist_id, seq);
            CREATE TABLE IF NOT EXISTS mytags(id INTEGER PRIMARY KEY, parent INTEGER NOT NULL, name TEXT NOT NULL, seq INTEGER NOT NULL);
            CREATE TABLE IF NOT EXISTS track_tags(track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                tag_id INTEGER NOT NULL REFERENCES mytags(id) ON DELETE CASCADE, PRIMARY KEY(track_id, tag_id));
            CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY, value TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS peaks(track_id INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE, peak REAL NOT NULL);
            CREATE TABLE IF NOT EXISTS media_stamps(track_id INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE, size INTEGER NOT NULL, mtime INTEGER NOT NULL);
            CREATE TABLE IF NOT EXISTS vocals(track_id INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE, data BLOB NOT NULL);
            CREATE TABLE IF NOT EXISTS xml_extra(track_id INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE, json TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS trash(id INTEGER PRIMARY KEY, track_id INTEGER NOT NULL, path TEXT NOT NULL,
                title TEXT NOT NULL, artist TEXT NOT NULL, removed_at INTEGER NOT NULL, json TEXT NOT NULL, wave BLOB, preview BLOB);
            CREATE TABLE IF NOT EXISTS histories(id INTEGER PRIMARY KEY, name TEXT NOT NULL, date TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS history_entries(id INTEGER PRIMARY KEY, history_id INTEGER NOT NULL REFERENCES histories(id) ON DELETE CASCADE,
                track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE, played_at INTEGER NOT NULL DEFAULT 0);
            CREATE INDEX IF NOT EXISTS he_hist ON history_entries(history_id, id);
            CREATE TABLE IF NOT EXISTS tag_list(track_id INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE, seq INTEGER NOT NULL);
            CREATE TABLE IF NOT EXISTS track_matches(a INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                b INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE, PRIMARY KEY(a, b));",
        )?;
        // Columns added after the first release, and the version stamp, in one transaction:
        // an interrupted upgrade leaves the library as it was (a backup was taken above).
        conn.execute_batch("BEGIN")?;
        let migrate = (|| -> Result<()> {
            if conn.prepare("SELECT raw_samples FROM tracks LIMIT 0").is_err() {
                conn.execute_batch("ALTER TABLE tracks ADD COLUMN raw_samples INTEGER DEFAULT 0;")?;
            }
            // Set when the user chose the key; analysis then never replaces it.
            if conn.prepare("SELECT key_manual FROM tracks LIMIT 0").is_err() {
                conn.execute_batch("ALTER TABLE tracks ADD COLUMN key_manual INTEGER DEFAULT 0;")?;
            }
            // The key's imported spelling (shown as is).
            if conn.prepare("SELECT key_text FROM tracks LIMIT 0").is_err() {
                conn.execute_batch("ALTER TABLE tracks ADD COLUMN key_text TEXT DEFAULT '';")?;
            }
            crate::sampler_lib::ensure(&conn)?;
            conn.execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION};"))?;
            Ok(())
        })();
        match migrate {
            Ok(()) => conn.execute_batch("COMMIT")?,
            Err(e) => {
                let _ = conn.execute_batch("ROLLBACK");
                return Err(e);
            }
        }
        let db = Db { conn };
        db.seed_mytags()?;
        Ok(db)
    }

    #[cfg(test)]
    pub fn test_schema() {}

    fn seed_mytags(&self) -> Result<()> {
        let n: i64 = self.conn.query_row("SELECT COUNT(*) FROM mytags", [], |r| r.get(0))?;
        if n > 0 {
            return Ok(());
        }
        let cats: [(&str, &[&str]); 4] = [
            ("Genre", &["Acid House", "Deep House", "Techno", "Nu Disco", "Electro House", "Bass Music", "Trap"]),
            ("Components", &["Synth", "Vocal", "Beat", "Sub Bass", "Percussion", "Piano", "Dark", "Upper"]),
            ("Situation", &["Main Floor", "Second Floor", "Lounge", "Mid Night", "Morning", "Build up", "Peak Time", "Build down"]),
            ("Untitled Column", &["My Comment"]),
        ];
        for (ci, (c, tags)) in cats.iter().enumerate() {
            self.conn.execute("INSERT INTO mytags(parent,name,seq) VALUES(0,?1,?2)", params![c, ci as i64])?;
            let cid = self.conn.last_insert_rowid();
            for (ti, t) in tags.iter().enumerate() {
                self.conn.execute("INSERT INTO mytags(parent,name,seq) VALUES(?1,?2,?3)", params![cid, t, ti as i64])?;
            }
        }
        Ok(())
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
        assert_eq!(v, SCHEMA_VERSION);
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
