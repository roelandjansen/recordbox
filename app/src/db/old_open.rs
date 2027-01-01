//! How a library was made and upgraded before the app used the C library, and a comparison of the two.

use super::*;
use anyhow::Result;
use rusqlite::params;
use std::path::Path;

const SCHEMA_VERSION: i64 = 3;

fn old_open(path: &Path) -> Result<Db> {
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
        old_sampler(&conn)?;
        // (These were made when they were first used.)
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS active_censor(id INTEGER PRIMARY KEY, track_id INTEGER NOT NULL, in_ms REAL NOT NULL, out_ms REAL NOT NULL, params TEXT NOT NULL DEFAULT '');
             CREATE INDEX IF NOT EXISTS active_censor_track ON active_censor(track_id);
             CREATE TABLE IF NOT EXISTS active_censor_content(track_id INTEGER PRIMARY KEY, enabled INTEGER NOT NULL DEFAULT 0, effect INTEGER NOT NULL DEFAULT 0);",
        )?;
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
    let db = Db { conn: conn.into() };
    old_tags(&db)?;
    Ok(db)
}

fn old_tags(db: &Db) -> Result<()> {
    let n: i64 = db.conn.query_row("SELECT COUNT(*) FROM mytags", [], |r| r.get(0))?;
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
        db.conn.execute("INSERT INTO mytags(parent,name,seq) VALUES(0,?1,?2)", params![c, ci as i64])?;
        let cid = db.conn.last_insert_rowid();
        for (ti, t) in tags.iter().enumerate() {
            db.conn.execute("INSERT INTO mytags(parent,name,seq) VALUES(?1,?2,?3)", params![cid, t, ti as i64])?;
        }
    }
    Ok(())
}

fn old_sampler(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS sampler_lists(id INTEGER PRIMARY KEY, seq INTEGER NOT NULL, name TEXT NOT NULL,
            attribute INTEGER NOT NULL, parent_id INTEGER NOT NULL);
         CREATE TABLE IF NOT EXISTS sampler_samples(id INTEGER PRIMARY KEY, path TEXT UNIQUE NOT NULL, name TEXT NOT NULL,
            mode INTEGER NOT NULL DEFAULT 0, bpm100 INTEGER NOT NULL DEFAULT 0, duration REAL NOT NULL DEFAULT 0,
            track_id INTEGER NOT NULL DEFAULT 0);
         CREATE TABLE IF NOT EXISTS sampler_list_tracks(id INTEGER PRIMARY KEY, sampler_id INTEGER NOT NULL,
            content_id INTEGER NOT NULL, track_no INTEGER NOT NULL);
         CREATE INDEX IF NOT EXISTS slt_list ON sampler_list_tracks(sampler_id, track_no);
         CREATE TABLE IF NOT EXISTS sampler_pack_grids(
            sample_id INTEGER PRIMARY KEY REFERENCES sampler_samples(id) ON DELETE CASCADE,
            bytes INTEGER NOT NULL, modified_ns INTEGER NOT NULL, json TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS sampler_pack_roots(
            dir TEXT PRIMARY KEY, list_id INTEGER NOT NULL REFERENCES sampler_lists(id) ON DELETE CASCADE);",
    )
}

/// The tables, and every row: as text, without the white space in the statements that made the tables.
fn dump(conn: &Connection) -> Vec<String> {
    let mut out = vec![];
    let mut names = vec![];
    let mut st = conn.prepare("SELECT type, name, tbl_name, sql FROM sqlite_master ORDER BY rowid").unwrap();
    let mut rows = st.query([]).unwrap();
    while let Some(r) = rows.next().unwrap() {
        let (kind, name, table, sql): (String, String, String, Option<String>) = (r.get(0).unwrap(), r.get(1).unwrap(), r.get(2).unwrap(), r.get(3).unwrap());
        out.push(format!("{kind} {name} {table} {}", sql.unwrap_or_default().split_whitespace().collect::<String>()));
        if kind == "table" {
            names.push(name);
        }
    }
    for name in names {
        let mut st = conn.prepare(&format!("SELECT * FROM {name} ORDER BY rowid")).unwrap();
        let columns = st.column_count();
        let mut rows = st.query([]).unwrap();
        while let Some(r) = rows.next().unwrap() {
            out.push(format!("{name}: {:?}", (0..columns).map(|i| r.get_ref(i).unwrap()).collect::<Vec<_>>()));
        }
    }
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
    out.push(format!("version {version}"));
    out
}

fn dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("recordbox_open_{name}_{} ü", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The copies in a folder: the version in their names, and what is in them.
fn copies(dir: &Path) -> Vec<(String, Vec<String>)> {
    let mut out = vec![];
    for f in std::fs::read_dir(dir).unwrap() {
        let f = f.unwrap();
        let name = f.file_name().into_string().unwrap();
        let Some(rest) = name.strip_prefix("library.v").and_then(|n| n.strip_suffix(".bak.db")) else { continue };
        let (version, time) = rest.split_once('-').unwrap();
        let time = chrono::NaiveDateTime::parse_from_str(time, "%Y%m%d-%H%M%S").unwrap();
        assert!((chrono::Local::now().naive_local() - time).num_seconds().abs() < 120, "{name}");
        out.push((version.to_string(), dump(&Connection::open(f.path()).unwrap())));
    }
    out
}

#[test]
fn the_c_library_makes_and_upgrades_a_library_as_before() {
    // A library as the first release made it: the tables of now without what came later.
    let first = {
        let d = dir("first");
        let conn = old_open(&d.join("library.db")).unwrap().conn;
        for column in ["raw_samples", "key_manual", "key_text"] {
            conn.execute_batch(&format!("ALTER TABLE tracks DROP COLUMN {column}")).unwrap();
        }
        let mut st = conn.prepare("SELECT sql FROM sqlite_master WHERE sql IS NOT NULL AND name NOT LIKE 'sampler%' AND tbl_name NOT LIKE 'sampler%' ORDER BY rowid").unwrap();
        let sql: Vec<String> = st.query_map([], |r| r.get(0)).unwrap().map(|s| s.unwrap()).collect();
        let _ = std::fs::remove_dir_all(&d);
        sql.join(";\n")
    };
    let rows = "INSERT INTO tracks(id, path, title, gain_db) VALUES(4, '/a.mp3', 'Ünï', NULL), (9, '/b.mp3', 'B', -3.5);
        INSERT INTO cues(track_id, kind, slot, start) VALUES(4, 1, 0, 2.5);
        INSERT INTO playlists(parent, name, kind, seq) VALUES(0, 'Set', 0, 0); INSERT INTO playlist_tracks VALUES(1, 9, 0);";
    let libraries = [
        ("new", String::new()),
        ("other tables", "CREATE TABLE x(y); INSERT INTO x VALUES(1);".to_string()),
        ("only paths", "CREATE TABLE tracks(id INTEGER PRIMARY KEY, path TEXT UNIQUE NOT NULL); INSERT INTO tracks VALUES(1, '/a');".to_string()),
        ("first", format!("{first}; {rows}")),
        ("own tags", format!("{first}; {rows} INSERT INTO mytags(parent, name, seq) VALUES(0, 'Mine', 0);")),
        ("one column", format!("{first}; {rows} ALTER TABLE tracks ADD COLUMN raw_samples INTEGER DEFAULT 0; PRAGMA user_version=1;")),
        ("version 2", format!("{first}; {rows} ALTER TABLE tracks ADD COLUMN raw_samples INTEGER DEFAULT 0; ALTER TABLE tracks ADD COLUMN key_manual INTEGER DEFAULT 0; UPDATE tracks SET key_manual=1; PRAGMA user_version=2;")),
        ("log", format!("PRAGMA journal_mode=WAL; {first}; {rows} PRAGMA user_version=2;")),
        ("newer", format!("{first}; {rows} PRAGMA user_version=4;")),
        ("index on a view", "CREATE TABLE tracks(id INTEGER PRIMARY KEY); CREATE VIEW cues AS SELECT 1 AS track_id;".to_string()),
    ];
    for (name, sql) in libraries {
        let (new_dir, old_dir) = (dir(&format!("new {name}")), dir(&format!("old {name}")));
        let (new_path, old_path) = (new_dir.join("library.db"), old_dir.join("library.db"));
        // One that is not closed leaves its write-ahead log.
        let open = [&new_path, &old_path].map(|p| {
            let conn = Connection::open(p).unwrap();
            conn.execute_batch(&sql).unwrap();
            conn
        });
        let before = dump(&open[0]);
        let open = (name == "log").then_some(open);
        let (new, old) = (Db::open(&new_path), old_open(&old_path));
        match (&new, &old) {
            (Ok(new), Ok(old)) => {
                assert_eq!(dump(&new.conn), dump(&old.conn), "{name}");
                for pragma in ["journal_mode", "synchronous", "foreign_keys"] {
                    let [a, b] = [new, old].map(|db| db.conn.query_row(&format!("PRAGMA {pragma}"), [], |r| Ok(format!("{:?}", r.get_ref(0)?))).unwrap());
                    assert_eq!(a, b, "{name}: {pragma}");
                }
                assert!(new.conn.is_autocommit());
            }
            (Err(new), Err(old)) => {
                // What the old code made before its transaction stayed.
                assert_eq!(dump(&Connection::open(&new_path).unwrap()), before, "{name}");
                if name == "newer" {
                    assert_eq!(new.to_string(), old.to_string());
                }
            }
            _ => panic!("{name}: {:?} {:?}", new.is_ok(), old.is_ok()),
        }
        assert_eq!(new.is_err(), ["newer", "index on a view"].contains(&name), "{name}");
        assert_eq!(copies(&new_dir), copies(&old_dir), "{name}");
        let expected = if ["new", "other tables", "newer"].contains(&name) { 0 } else { 1 };
        assert_eq!(copies(&new_dir).len(), expected, "{name}");
        // VACUUM INTO writes the tables before the indexes.
        let sorted = |v: &[String]| {
            let mut v = v.to_vec();
            v.sort();
            v
        };
        assert!(copies(&new_dir).iter().all(|c| sorted(&c.1) == sorted(&before)), "{name}");
        drop((new, old, open));
        // Once more: nothing changes, and there is no other copy.
        if let Ok(db) = Db::open(&new_path) {
            assert_eq!(dump(&db.conn), dump(&old_open(&old_path).unwrap().conn), "{name}");
            assert_eq!(copies(&new_dir).len(), expected, "{name}");
        }
        let _ = std::fs::remove_dir_all(&new_dir);
        let _ = std::fs::remove_dir_all(&old_dir);
    }
}
