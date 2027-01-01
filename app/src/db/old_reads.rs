//! How `Db` read the library before it used the C library, and a comparison of the two.

use super::*;
use anyhow::Result;
use crate::library_ext::HistoryInfo;
use crate::smart::SmartRule;
use rusqlite::{params, OptionalExtension};
use std::collections::HashMap;

const TRACK_COLS: &str = "id,path,title,artist,album,album_artist,genre,label,remixer,original_artist,composer,lyricist,mix_name,comment,grouping,message,year,track_no,disc_no,release_date,duration,sample_rate,bitrate,bit_depth,file_size,file_type,bpm,key,rating,color,date_added,date_created,play_count,analyzed,grid_locked,autoload_hotcue,gain_db,artwork,raw_samples,key_manual,key_text";

pub(super) struct Old<'a> {
    pub conn: &'a Connection,
}

impl Old<'_> {
    pub fn setting(&self, key: &str) -> Option<String> {
        self.conn.query_row("SELECT value FROM settings WHERE key=?1", [key], |r| r.get(0)).optional().ok().flatten()
    }
    pub fn row_to_track(r: &rusqlite::Row) -> rusqlite::Result<Track> {
        let mut t = Track {
            id: r.get(0)?,
            path: r.get(1)?,
            title: r.get(2)?,
            artist: r.get(3)?,
            album: r.get(4)?,
            album_artist: r.get(5)?,
            genre: r.get(6)?,
            label: r.get(7)?,
            remixer: r.get(8)?,
            original_artist: r.get(9)?,
            composer: r.get(10)?,
            lyricist: r.get(11)?,
            mix_name: r.get(12)?,
            comment: r.get(13)?,
            grouping: r.get(14)?,
            message: r.get(15)?,
            year: r.get(16)?,
            track_no: r.get(17)?,
            disc_no: r.get(18)?,
            release_date: r.get(19)?,
            duration: r.get(20)?,
            sample_rate: r.get(21)?,
            bitrate: r.get(22)?,
            bit_depth: r.get(23)?,
            file_size: r.get::<_, i64>(24)? as u64,
            file_type: r.get(25)?,
            bpm: r.get(26)?,
            key: r.get(27)?,
            rating: r.get(28)?,
            color: r.get(29)?,
            date_added: r.get(30)?,
            date_created: r.get(31)?,
            play_count: r.get(32)?,
            analyzed: r.get(33)?,
            grid_locked: r.get::<_, i64>(34)? != 0,
            autoload_hotcue: r.get::<_, i64>(35)? != 0,
            gain_db: r.get::<_, Option<f32>>(36)?.unwrap_or(f32::NAN),
            artwork: r.get(37)?,
            raw_samples: r.get::<_, i64>(38)? as u64,
            key_manual: r.get::<_, Option<i64>>(39)?.unwrap_or(0) != 0,
            key_text: r.get::<_, Option<String>>(40)?.unwrap_or_default(),
            missing: false,
        };
        // Older versions read Open Key digits as Camelot degrees. Correct just
        // the affected imported rows in memory, keeping their spelling and locks.
        t.correct_open_key();
        Ok(t)
    }
    pub fn all_tracks(&self) -> Result<Vec<Track>> {
        let mut st = self.conn.prepare(&format!("SELECT {TRACK_COLS} FROM tracks ORDER BY id"))?;
        let v = st.query_map([], Self::row_to_track)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }
    pub fn track(&self, id: i64) -> Option<Track> {
        self.conn.query_row(&format!("SELECT {TRACK_COLS} FROM tracks WHERE id=?1"), [id], Self::row_to_track).optional().ok().flatten()
    }
    pub fn track_by_path(&self, path: &str) -> Option<i64> {
        self.conn.query_row("SELECT id FROM tracks WHERE path=?1", [path], |r| r.get(0)).optional().ok().flatten()
    }
    /// Trashed tracks, newest first: (trash id, title, artist, path, removed at, unix seconds).
    pub fn trash_list(&self) -> Result<Vec<(i64, String, String, String, i64)>> {
        let mut st = self.conn.prepare("SELECT id, title, artist, path, removed_at FROM trash ORDER BY removed_at DESC, id DESC")?;
        let v = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }
/// Sample peak measured with the track's loudness (for the optional auto-gain peak cap).
    pub fn peak(&self, track: i64) -> Option<f32> {
        self.conn.query_row("SELECT peak FROM peaks WHERE track_id=?1", [track], |r| r.get::<_, f64>(0)).optional().ok().flatten().map(|v| v as f32)
    }
    /// Size and modification time of each audio file when Recordbox last analysed it.
    pub fn media_stamps(&self) -> std::collections::HashMap<i64, (i64, i64)> {
        let mut m = std::collections::HashMap::new();
        if let Ok(mut st) = self.conn.prepare("SELECT track_id, size, mtime FROM media_stamps") {
            if let Ok(rows) = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, (r.get::<_, i64>(1)?, r.get::<_, i64>(2)?)))) {
                m.extend(rows.flatten());
            }
        }
        m
    }
    /// Recordbox's vocal detection: one level 0–4 per 2048 samples at 44.1 kHz (as PVDI).
    pub fn vocal(&self, track: i64) -> Option<Vec<u8>> {
        self.conn.query_row("SELECT data FROM vocals WHERE track_id=?1", [track], |r| r.get(0)).optional().ok().flatten()
    }
    /// XML fields Recordbox doesn't model, kept from an XML import for the next XML export.
    pub fn xml_extra(&self, track: i64) -> crate::importer::XmlExtra {
        let s: Option<String> = self.conn.query_row("SELECT json FROM xml_extra WHERE track_id=?1", [track], |r| r.get(0)).optional().ok().flatten();
        s.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    pub fn cues(&self, track: i64) -> Result<Vec<Cue>> {
        let mut st = self.conn.prepare("SELECT id,track_id,kind,slot,start,end_,color,comment,active_loop FROM cues WHERE track_id=?1 ORDER BY kind, slot, start")?;
        let v = st
            .query_map([track], |r| {
                Ok(Cue {
                    id: r.get(0)?,
                    track_id: r.get(1)?,
                    kind: if r.get::<_, i64>(2)? == 1 { CueKind::Hot } else { CueKind::Memory },
                    slot: r.get(3)?,
                    start: r.get(4)?,
                    end: r.get(5)?,
                    color: r.get(6)?,
                    comment: r.get(7)?,
                    active_loop: r.get::<_, i64>(8)? != 0,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }
    pub fn tracks_with_cues(&self) -> Result<std::collections::HashMap<i64, (usize, usize)>> {
        let mut st = self.conn.prepare("SELECT track_id, SUM(kind=1), SUM(kind=0) FROM cues GROUP BY track_id")?;
        let mut m = std::collections::HashMap::new();
        let rows = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?)))?;
        for r in rows.flatten() {
            m.insert(r.0, (r.1 as usize, r.2 as usize));
        }
        Ok(m)
    }
    /// Hot cue (start, slot, colour) per track, for the track list previews.
    pub fn hot_positions(&self) -> Result<std::collections::HashMap<i64, Vec<(f64, i32, u8)>>> {
        let mut st = self.conn.prepare("SELECT track_id, start, slot, color FROM cues WHERE kind=1 ORDER BY track_id, slot")?;
        let mut m: std::collections::HashMap<i64, Vec<(f64, i32, u8)>> = std::collections::HashMap::new();
        let rows = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, f64>(1)?, r.get::<_, i32>(2)?, r.get::<_, u8>(3)?)))?;
        for r in rows.flatten() {
            m.entry(r.0).or_default().push((r.1, r.2, r.3));
        }
        Ok(m)
    }
    pub fn grid(&self, track: i64) -> Option<BeatGrid> {
        let s: Option<String> = self.conn.query_row("SELECT json FROM grids WHERE track_id=?1", [track], |r| r.get(0)).optional().ok().flatten();
        s.and_then(|s| old_stored::decode(&s))
    }
    pub fn has_wave(&self, track: i64) -> bool {
        self.conn.query_row("SELECT EXISTS(SELECT 1 FROM waves WHERE track_id=?1)", [track], |r| r.get(0)).unwrap_or(false)
    }
    pub fn wave(&self, track: i64) -> Option<Waveform> {
        let b: Option<Vec<u8>> = self.conn.query_row("SELECT data FROM waves WHERE track_id=?1", [track], |r| r.get(0)).optional().ok().flatten();
        b.map(|b| Waveform::from_bytes(&b))
    }
    pub fn previews(&self) -> Result<std::collections::HashMap<i64, std::sync::Arc<[u8]>>> {
        let mut st = self.conn.prepare("SELECT track_id, preview FROM waves")?;
        let mut m = std::collections::HashMap::new();
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Vec<u8>>(1)?)))?.flatten() {
            m.insert(r.0, r.1.into());
        }
        Ok(m)
    }
    pub fn playlists(&self) -> Result<Vec<PlaylistNode>> {
        let mut st = self.conn.prepare("SELECT id,parent,name,kind,seq,smart FROM playlists ORDER BY parent, seq, id")?;
        let v = st
            .query_map([], |r| {
                let kind: i64 = r.get(3)?;
                let smart: Option<String> = r.get(5)?;
                Ok(PlaylistNode {
                    id: r.get(0)?,
                    parent: r.get(1)?,
                    name: r.get(2)?,
                    kind: match kind {
                        1 => NodeKind::Folder,
                        2 => NodeKind::Smart,
                        _ => NodeKind::Playlist,
                    },
                    seq: r.get(4)?,
                    smart: smart.and_then(|s| serde_json::from_str::<SmartRule>(&s).ok()),
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }
    pub fn playlist_tracks(&self, id: i64) -> Result<Vec<i64>> {
        let mut st = self.conn.prepare("SELECT track_id FROM playlist_tracks WHERE playlist_id=?1 ORDER BY seq")?;
        let v = st.query_map([id], |r| r.get(0))?.collect::<rusqlite::Result<Vec<i64>>>()?;
        Ok(v)
    }
    pub fn playlist_counts(&self) -> Result<std::collections::HashMap<i64, usize>> {
        let mut st = self.conn.prepare("SELECT playlist_id, COUNT(*) FROM playlist_tracks GROUP BY playlist_id")?;
        let mut m = std::collections::HashMap::new();
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?.flatten() {
            m.insert(r.0, r.1 as usize);
        }
        Ok(m)
    }
    pub fn playlists_containing(&self, track: i64) -> Result<Vec<i64>> {
        let mut st = self.conn.prepare("SELECT DISTINCT playlist_id FROM playlist_tracks WHERE track_id=?1")?;
        let v = st.query_map([track], |r| r.get(0))?.collect::<rusqlite::Result<Vec<i64>>>()?;
        Ok(v)
    }
    pub fn mytags(&self) -> Result<Vec<MyTag>> {
        let mut st = self.conn.prepare("SELECT id,parent,name,seq FROM mytags ORDER BY parent, seq, id")?;
        let v = st
            .query_map([], |r| Ok(MyTag { id: r.get(0)?, parent: r.get(1)?, name: r.get(2)?, seq: r.get(3)? }))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }
    pub fn track_tags(&self) -> Result<std::collections::HashMap<i64, std::collections::HashSet<i64>>> {
        let mut st = self.conn.prepare("SELECT track_id, tag_id FROM track_tags")?;
        let mut m: std::collections::HashMap<i64, std::collections::HashSet<i64>> = std::collections::HashMap::new();
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?.flatten() {
            m.entry(r.0).or_default().insert(r.1);
        }
        Ok(m)
    }
    pub fn histories(&self) -> Result<Vec<HistoryInfo>> {
        let mut st = self.conn.prepare("SELECT h.id, h.name, h.date, (SELECT COUNT(*) FROM history_entries e WHERE e.history_id = h.id) FROM histories h ORDER BY h.date DESC, h.id DESC")?;
        let v = st.query_map([], |r| Ok(HistoryInfo { id: r.get(0)?, name: r.get(1)?, date: r.get(2)?, count: r.get::<_, i64>(3)? as usize }))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }
    pub fn history_tracks(&self, history: i64) -> Result<Vec<i64>> {
        let mut st = self.conn.prepare("SELECT track_id FROM history_entries WHERE history_id=?1 ORDER BY id")?;
        let v = st.query_map([history], |r| r.get(0))?.collect::<rusqlite::Result<Vec<i64>>>()?;
        Ok(v)
    }
    pub fn tag_list(&self) -> Result<Vec<i64>> {
        let mut st = self.conn.prepare("SELECT track_id FROM tag_list ORDER BY seq, track_id")?;
        let v = st.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<Vec<i64>>>()?;
        Ok(v)
    }
    /// Every good-match pair, both ways round.
    pub fn track_matches(&self) -> Result<HashMap<i64, Vec<i64>>> {
        let mut st = self.conn.prepare("SELECT a, b FROM track_matches ORDER BY rowid")?;
        let mut m: HashMap<i64, Vec<i64>> = HashMap::new();
        for (a, b) in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?.flatten() {
            m.entry(a).or_default().push(b);
            m.entry(b).or_default().push(a);
        }
        Ok(m)
    }
}

pub(super) fn library(name: &str) -> (std::path::PathBuf, Db) {
    let dir = std::env::temp_dir().join(format!("recordbox_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let db = Db::open(&dir.join("library.db")).unwrap();
    (dir, db)
}

/// Everything there is to read, as text: NaN is not equal to itself.
macro_rules! all {
    ($db:expr, $ids:expr) => {{
        let db = $db;
        let sorted = |mut v: Vec<String>| {
            v.sort();
            v
        };
        let mut out = vec![
            format!("{:?}", db.all_tracks().unwrap()),
            format!("{:?}", db.trash_list().unwrap()),
            format!("{:?}", db.playlists().unwrap()),
            format!("{:?}", db.mytags().unwrap()),
            format!("{:?}", db.histories().unwrap()),
            format!("{:?}", db.tag_list().unwrap()),
            format!("{:?}", sorted(db.media_stamps().iter().map(|e| format!("{e:?}")).collect())),
            format!("{:?}", sorted(db.tracks_with_cues().unwrap().iter().map(|e| format!("{e:?}")).collect())),
            format!("{:?}", sorted(db.hot_positions().unwrap().iter().map(|e| format!("{e:?}")).collect())),
            format!("{:?}", sorted(db.previews().unwrap().iter().map(|e| format!("{e:?}")).collect())),
            format!("{:?}", sorted(db.playlist_counts().unwrap().iter().map(|e| format!("{e:?}")).collect())),
            format!("{:?}", sorted(db.track_matches().unwrap().iter().map(|e| format!("{e:?}")).collect())),
            format!("{:?}", sorted(db.track_tags().unwrap().iter().map(|(id, tags)| format!("{id} {:?}", sorted(tags.iter().map(|t| t.to_string()).collect()))).collect())),
            format!("{:?}", ["a", "empty", "Ünï", "absent"].map(|k| db.setting(k))),
        ];
        for id in $ids {
            let path = db.track(id).map(|t| t.path).unwrap_or_default();
            out.push(format!("{id} {:?} {:?} {:?} {:?} {}", db.track(id), db.track_by_path(&path), db.cues(id).unwrap(), db.peak(id), db.has_wave(id)));
            out.push(format!("{:?} {:?} {:?}", db.wave(id).map(|w| w.frames), db.vocal(id), serde_json::to_string(&db.xml_extra(id)).unwrap()));
            out.push(format!("{:?}", db.grid(id)));
            out.push(format!("{:?} {:?} {:?}", db.playlist_tracks(id).unwrap(), db.playlists_containing(id).unwrap(), db.history_tracks(id).unwrap()));
        }
        out
    }};
}

#[test]
fn the_c_library_reads_a_library_as_before() {
    let (dir, db) = library("reads");
    let mut state = 88172645463325252u64;
    let mut dice = |n: i64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 16) as i64 % n
    };
    let words = ["", "Sun", "Ünïcode ✓", "a\0b", "日本語", "it's \"quoted\"", "🎵", " spaces ", "7m", "8A"];
    db.conn.execute_batch("BEGIN").unwrap();
    for i in 0..200 {
        let mut word = || words[dice(words.len() as i64) as usize].to_string();
        let [title, artist, album, album_artist, genre, label, remixer, original_artist, composer, lyricist] = std::array::from_fn(|_| word());
        let [mix_name, comment, grouping, message, release_date, file_type, date_added, date_created, artwork, key_text] = std::array::from_fn(|_| word());
        let t = Track {
            path: format!("/music/{i} {}.mp3", word()),
            title, artist, album, album_artist, genre, label, remixer, original_artist, composer, lyricist,
            mix_name, comment, grouping, message, release_date, file_type, date_added, date_created, artwork, key_text,
            year: dice(4000) as i32 - 1000,
            track_no: dice(100) as i32,
            disc_no: dice(9) as i32,
            duration: dice(1_000_000_000) as f64 / 997.0,
            sample_rate: dice(u32::MAX as i64 + 1) as u32,
            bitrate: dice(5000) as u32,
            bit_depth: dice(33) as u32,
            file_size: dice(1 << 40) as u64,
            bpm: dice(20000) as f64 / 101.0,
            key: dice(26) as i32 - 1,
            rating: dice(256) as u8,
            color: dice(256) as u8,
            play_count: dice(1 << 32) as u32,
            analyzed: dice(4) as u8,
            grid_locked: dice(2) == 1,
            autoload_hotcue: dice(2) == 1,
            gain_db: if dice(5) == 0 { f32::NAN } else { dice(4800) as f32 / 101.0 - 24.0 },
            raw_samples: dice(1 << 40) as u64,
            key_manual: dice(2) == 1,
            ..Default::default()
        };
        let id = db.insert_track(&t).unwrap();
        for slot in 0..dice(6) as i32 {
            let hot = dice(2) == 1;
            let start = dice(1_000_000) as f64 / 7.0;
            let end = (dice(2) == 1).then(|| start + dice(100) as f64);
            let kind = if hot { CueKind::Hot } else { CueKind::Memory };
            let comment = words[dice(words.len() as i64) as usize].to_string();
            db.save_cue(&Cue { id: 0, track_id: id, kind, slot: if hot { slot } else { -1 }, start, end, color: dice(63) as u8, comment, active_loop: dice(2) == 1 }).unwrap();
        }
        if dice(2) == 0 {
            db.save_grid(id, &BeatGrid::constant(dice(1000) as f64 / 1000.0, 60.0 + dice(1000) as f64 / 7.0, 1 + dice(4) as u8)).unwrap();
            db.save_wave(id, &Waveform { frames: (0..dice(50)).map(|n| [n as u8; 8]).collect(), measured: None }, &vec![id as u8; dice(20) as usize]).unwrap();
            db.save_vocal(id, &vec![3; dice(9) as usize]).unwrap();
            db.set_peak(id, dice(1000) as f32 / 999.0).unwrap();
            db.set_media_stamp(id, (dice(1 << 40), -dice(1 << 40))).unwrap();
            db.conn.execute("INSERT INTO xml_extra(track_id, json) VALUES(?1, ?2)", params![id, if dice(2) == 0 { "{}" } else { "damaged" }]).unwrap();
        }
    }
    let folder = db.create_node(0, "Folder", NodeKind::Folder, None).unwrap();
    db.create_node(folder, "Smart", NodeKind::Smart, Some(&SmartRule::default())).unwrap();
    db.conn.execute("UPDATE playlists SET smart='damaged' WHERE name='Folder'", []).unwrap();
    for i in 0..8 {
        let id = db.create_node(folder * (i % 2), &format!("List {i} ü"), NodeKind::Playlist, None).unwrap();
        let tracks: Vec<i64> = (0..dice(40)).map(|_| 1 + dice(200)).collect();
        db.set_playlist_tracks(id, &tracks).unwrap();
        let history = db.history_for_date(&format!("2024-01-0{}", 1 + i % 5)).unwrap();
        for t in tracks {
            db.history_add(history, t, 5).unwrap();
            db.set_track_tag(t, 1 + dice(20), true).unwrap();
            db.set_match(t, 1 + dice(200), true).unwrap();
        }
    }
    for id in [3, 50, 51] {
        db.trash_track(id).unwrap();
    }
    db.conn.execute_batch("COMMIT").unwrap();
    db.set_tag_list(&[9, 2, 77]).unwrap();
    db.set_setting("a", "one\0two");
    db.set_setting("empty", "");
    db.set_setting("Ünï", "ü");

    let (new, old) = (all!(&db, 0..203), all!(&Old { conn: &db.conn }, 0..203));
    assert_eq!(new.len(), old.len());
    for (new, old) in new.iter().zip(&old) {
        assert_eq!(new, old);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// One bad row made the whole list of tracks empty.
#[test]
fn a_bad_row_does_not_hide_the_library() {
    let (dir, db) = library("bad_row");
    db.insert_track(&Track { path: "/a.mp3".into(), title: "Good".into(), ..Default::default() }).unwrap();
    db.conn.execute("INSERT INTO tracks(path, title, rating) VALUES('/b.mp3', NULL, 1000)", []).unwrap();
    assert!(Old { conn: &db.conn }.all_tracks().is_err());
    let tracks = db.all_tracks().unwrap();
    assert_eq!(tracks.iter().map(|t| (t.path.as_str(), t.title.as_str(), t.rating)).collect::<Vec<_>>(), [("/a.mp3", "Good", 0), ("/b.mp3", "", 0)]);
    // An error has the text of SQLite.
    db.conn.execute_batch("DROP TABLE tag_list").unwrap();
    assert!(db.tag_list().unwrap_err().to_string().contains("no such table: tag_list"));
    let _ = std::fs::remove_dir_all(&dir);
}
