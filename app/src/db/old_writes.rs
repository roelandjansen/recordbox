//! How `Db` changed the library before it used the C library, and a comparison of the two.

use super::old_reads::{library, Old};
use super::old_stored::TrashEntry;
use super::*;
use anyhow::Result;
use rusqlite::params;
use crate::smart::SmartRule;
use rusqlite::OptionalExtension;

impl Old<'_> {
    pub fn set_setting(&self, key: &str, value: &str) {
        let _ = self.conn.execute("INSERT OR REPLACE INTO settings(key,value) VALUES(?1,?2)", params![key, value]);
    }
    /// Insert a track; returns its new id.
    pub fn insert_track(&self, t: &Track) -> Result<i64> {
        let id = self.last_track_id()? + 1;
        self.conn.execute(
            "INSERT INTO tracks(path,title,artist,album,album_artist,genre,label,remixer,original_artist,composer,lyricist,mix_name,comment,grouping,message,year,track_no,disc_no,release_date,duration,sample_rate,bitrate,bit_depth,file_size,file_type,bpm,key,rating,color,date_added,date_created,play_count,analyzed,grid_locked,autoload_hotcue,gain_db,artwork,raw_samples,key_manual,key_text)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?23,?24,?25,?26,?27,?28,?29,?30,?31,?32,?33,?34,?35,?36,?37,?38,?39,?40)",
            params![
                t.path, t.title, t.artist, t.album, t.album_artist, t.genre, t.label, t.remixer, t.original_artist, t.composer,
                t.lyricist, t.mix_name, t.comment, t.grouping, t.message, t.year, t.track_no, t.disc_no, t.release_date,
                t.duration, t.sample_rate, t.bitrate, t.bit_depth, t.file_size as i64, t.file_type, t.bpm, t.key, t.rating,
                t.color, t.date_added, t.date_created, t.play_count, t.analyzed, t.grid_locked as i64,
                t.autoload_hotcue as i64, t.gain_db, t.artwork, t.raw_samples as i64, t.key_manual as i64, t.key_text
            ],
        )?;
        self.conn.execute("UPDATE tracks SET id=?1 WHERE id=?2", params![id, self.conn.last_insert_rowid()])?;
        Ok(id)
    }
    /// (New: an id is never used again. The old code gave the lowest one behind those that were there.)
    fn last_track_id(&self) -> Result<i64> {
        let mut last = self.setting("last_track_id").map_or(0, |v| v.parse().unwrap());
        for sql in ["SELECT COALESCE(MAX(id), 0) FROM tracks", "SELECT COALESCE(MAX(track_id), 0) FROM trash"] {
            last = last.max(self.conn.query_row(sql, [], |r| r.get(0))?);
        }
        Ok(last)
    }
    pub fn update_track(&self, t: &Track) -> Result<()> {
        self.conn.execute(
            "UPDATE tracks SET title=?2,artist=?3,album=?4,album_artist=?5,genre=?6,label=?7,remixer=?8,original_artist=?9,composer=?10,lyricist=?11,mix_name=?12,comment=?13,grouping=?14,message=?15,year=?16,track_no=?17,disc_no=?18,release_date=?19,duration=?20,sample_rate=?21,bitrate=?22,bit_depth=?23,file_size=?24,file_type=?25,bpm=?26,key=?27,rating=?28,color=?29,date_added=?30,date_created=?31,play_count=?32,analyzed=?33,grid_locked=?34,autoload_hotcue=?35,gain_db=?36,artwork=?37,path=?38,raw_samples=?39,key_manual=?40,key_text=?41 WHERE id=?1",
            params![
                t.id, t.title, t.artist, t.album, t.album_artist, t.genre, t.label, t.remixer, t.original_artist, t.composer,
                t.lyricist, t.mix_name, t.comment, t.grouping, t.message, t.year, t.track_no, t.disc_no, t.release_date,
                t.duration, t.sample_rate, t.bitrate, t.bit_depth, t.file_size as i64, t.file_type, t.bpm, t.key, t.rating,
                t.color, t.date_added, t.date_created, t.play_count, t.analyzed, t.grid_locked as i64,
                t.autoload_hotcue as i64, t.gain_db, t.artwork, t.path, t.raw_samples as i64, t.key_manual as i64, t.key_text
            ],
        )?;
        Ok(())
    }
    /// Move a track to the trash: its row, cues, grid, waveform, tags and playlist positions are
    /// kept so it can be restored with [`Db::restore_trash`].
    pub fn trash_track(&self, id: i64) -> Result<()> {
        let Some(track) = self.track(id) else { return Ok(()) };
        // Position in each playlist (rows before it), not the raw sequence number with its gaps.
        let mut st = self.conn.prepare("SELECT p.playlist_id, (SELECT COUNT(*) FROM playlist_tracks q WHERE q.playlist_id = p.playlist_id AND q.seq < p.seq) FROM playlist_tracks p WHERE p.track_id=?1")?;
        let playlists = st.query_map([id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
        let mut st = self.conn.prepare("SELECT tag_id FROM track_tags WHERE track_id=?1")?;
        let tags = st.query_map([id], |r| r.get::<_, i64>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
        let mut st = self.conn.prepare("SELECT a + b - ?1 FROM track_matches WHERE a=?1 OR b=?1 ORDER BY 1")?;
        let matches = st.query_map([id], |r| r.get(0))?.collect::<rusqlite::Result<Vec<i64>>>()?;
        let mut st = self.conn.prepare("SELECT id, history_id, played_at FROM history_entries WHERE track_id=?1 ORDER BY id")?;
        let histories = st.query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<Vec<(i64, i64, i64)>>>()?;
        let entry = TrashEntry { cues: self.cues(id)?, grid: self.grid(id), playlists, tags, xml_extra: self.xml_extra(id), vocal: self.vocal(id), peak: self.peak(id), stamp: self.media_stamps().get(&id).copied(), track: track.clone(), matches, histories };
        let wave: Option<(Vec<u8>, Vec<u8>)> = self.conn.query_row("SELECT data, preview FROM waves WHERE track_id=?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        self.conn.execute(
            "INSERT INTO trash(track_id,path,title,artist,removed_at,json,wave,preview) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
            params![id, track.path, track.display_title(), track.artist, now, serde_json::to_string(&entry)?, wave.as_ref().map(|w| &w.0), wave.as_ref().map(|w| &w.1)],
        )?;
        self.delete_track(id)
    }
    /// Put a trashed track back with everything it had (same id when still free). Returns the
    /// track id, or None when a track with the same file is in the collection again.
    pub fn restore_trash(&self, trash_id: i64) -> Result<Option<i64>> {
        let (json, wave, preview): (String, Option<Vec<u8>>, Option<Vec<u8>>) = self.conn.query_row("SELECT json, wave, preview FROM trash WHERE id=?1", [trash_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        let e: TrashEntry = serde_json::from_str(&json)?;
        if self.track_by_path(&e.track.path).is_some() {
            return Ok(None);
        }
        let own = self.conn.is_autocommit();
        if own {
            self.conn.execute_batch("BEGIN")?;
        }
        let r = (|| -> Result<i64> {
            let mut id = self.insert_track(&e.track)?;
            if id != e.track.id && self.track(e.track.id).is_none() {
                self.conn.execute("UPDATE tracks SET id=?1 WHERE id=?2", params![e.track.id, id])?;
                id = e.track.id;
            }
            self.replace_cues(id, &e.cues)?;
            if let Some(g) = &e.grid {
                self.save_grid(id, g)?;
            }
            self.set_xml_extra(id, &e.xml_extra)?;
            if let Some(v) = &e.vocal {
                self.save_vocal(id, v)?;
            }
            if let Some(p) = e.peak {
                self.set_peak(id, p)?;
            }
            if let Some(st) = e.stamp {
                self.set_media_stamp(id, st)?;
            }
            if let (Some(w), Some(p)) = (wave, preview) {
                self.conn.execute("INSERT OR REPLACE INTO waves(track_id,data,preview) VALUES(?1,?2,?3)", params![id, w, p])?;
            }
            for tag in &e.tags {
                self.conn.execute("INSERT OR IGNORE INTO track_tags(track_id,tag_id) SELECT ?1, id FROM mytags WHERE id=?2", params![id, tag])?;
            }
            for other in e.matches.iter().filter(|&&other| other != id && self.track(other).is_some()) {
                self.conn.execute("INSERT OR IGNORE INTO track_matches(a,b) VALUES(?1,?2)", params![id.min(*other), id.max(*other)])?;
            }
            for (entry, history, time) in &e.histories {
                let count = |sql: &str, n: &i64| self.conn.query_row(sql, [n], |r| r.get::<_, i64>(0));
                if count("SELECT COUNT(*) FROM histories WHERE id=?1", history)? == 0 {
                    continue;
                }
                let entry = (count("SELECT COUNT(*) FROM history_entries WHERE id=?1", entry)? == 0).then_some(*entry);
                self.conn.execute("INSERT INTO history_entries(id,history_id,track_id,played_at) VALUES(?1,?2,?3,?4)", params![entry, history, id, time])?;
            }
            for (pl, seq) in &e.playlists {
                let exists: bool = self.conn.query_row("SELECT COUNT(*) FROM playlists WHERE id=?1", [pl], |r| r.get::<_, i64>(0))? > 0;
                if exists {
                    let mut list = self.playlist_tracks(*pl)?;
                    list.insert((*seq as usize).min(list.len()), id);
                    self.set_playlist_tracks(*pl, &list)?;
                }
            }
            self.conn.execute("DELETE FROM trash WHERE id=?1", [trash_id])?;
            Ok(id)
        })();
        if own {
            self.conn.execute_batch(if r.is_ok() { "COMMIT" } else { "ROLLBACK" })?;
        }
        r.map(Some)
    }
    /// Permanently drop trash entries removed before `before` (unix seconds); all when None.
    pub fn purge_trash(&self, before: Option<i64>) -> Result<usize> {
        Ok(match before {
            Some(t) => self.conn.execute("DELETE FROM trash WHERE removed_at < ?1", [t])?,
            None => self.conn.execute("DELETE FROM trash", [])?,
        })
    }
    pub fn set_peak(&self, track: i64, peak: f32) -> Result<()> {
        self.conn.execute("INSERT OR REPLACE INTO peaks(track_id,peak) VALUES(?1,?2)", params![track, peak as f64])?;
        Ok(())
    }
    pub fn set_media_stamp(&self, track: i64, stamp: (i64, i64)) -> Result<()> {
        self.conn.execute("INSERT OR REPLACE INTO media_stamps(track_id,size,mtime) VALUES(?1,?2,?3)", params![track, stamp.0, stamp.1])?;
        Ok(())
    }
    pub fn save_vocal(&self, track: i64, levels: &[u8]) -> Result<()> {
        self.conn.execute("INSERT OR REPLACE INTO vocals(track_id,data) VALUES(?1,?2)", params![track, levels])?;
        Ok(())
    }
    pub fn set_xml_extra(&self, track: i64, e: &crate::importer::XmlExtra) -> Result<()> {
        if e.is_empty() {
            self.conn.execute("DELETE FROM xml_extra WHERE track_id=?1", [track])?;
        } else {
            self.conn.execute("INSERT OR REPLACE INTO xml_extra(track_id,json) VALUES(?1,?2)", params![track, serde_json::to_string(e)?])?;
        }
        Ok(())
    }
    pub fn delete_track(&self, id: i64) -> Result<()> {
        if self.track(id).is_some() {
            self.set_setting("last_track_id", &self.last_track_id()?.to_string());
        }
        self.conn.execute("DELETE FROM tracks WHERE id=?1", [id])?;
        Ok(())
    }
    pub fn save_cue(&self, c: &Cue) -> Result<i64> {
        let kind = if c.kind == CueKind::Hot { 1 } else { 0 };
        if c.id > 0 {
            self.conn.execute(
                "UPDATE cues SET kind=?2,slot=?3,start=?4,end_=?5,color=?6,comment=?7,active_loop=?8 WHERE id=?1",
                params![c.id, kind, c.slot, c.start, c.end, c.color, c.comment, c.active_loop as i64],
            )?;
            Ok(c.id)
        } else {
            self.conn.execute(
                "INSERT INTO cues(track_id,kind,slot,start,end_,color,comment,active_loop) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
                params![c.track_id, kind, c.slot, c.start, c.end, c.color, c.comment, c.active_loop as i64],
            )?;
            Ok(self.conn.last_insert_rowid())
        }
    }
    pub fn delete_cue(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM cues WHERE id=?1", [id])?;
        Ok(())
    }
    pub fn replace_cues(&self, track: i64, cues: &[Cue]) -> Result<()> {
        self.conn.execute("DELETE FROM cues WHERE track_id=?1", [track])?;
        for c in cues {
            let mut c = c.clone();
            c.id = 0;
            c.track_id = track;
            self.save_cue(&c)?;
        }
        Ok(())
    }
    pub fn save_grid(&self, track: i64, g: &BeatGrid) -> Result<()> {
        self.conn.execute("INSERT OR REPLACE INTO grids(track_id,json) VALUES(?1,?2)", params![track, old_stored::encode(g)?])?;
        Ok(())
    }
    pub fn save_wave(&self, track: i64, w: &Waveform, preview: &[u8]) -> Result<()> {
        self.conn.execute("INSERT OR REPLACE INTO waves(track_id,data,preview) VALUES(?1,?2,?3)", params![track, w.to_bytes(), preview])?;
        Ok(())
    }
    pub fn create_node(&self, parent: i64, name: &str, kind: NodeKind, smart: Option<&SmartRule>) -> Result<i64> {
        let seq: i64 = self.conn.query_row("SELECT COALESCE(MAX(seq)+1,0) FROM playlists WHERE parent=?1", [parent], |r| r.get(0))?;
        let k = match kind {
            NodeKind::Playlist => 0,
            NodeKind::Folder => 1,
            NodeKind::Smart => 2,
        };
        let sj = smart.map(|s| serde_json::to_string(s).unwrap_or_default());
        self.conn.execute("INSERT INTO playlists(parent,name,kind,seq,smart) VALUES(?1,?2,?3,?4,?5)", params![parent, name, k, seq, sj])?;
        Ok(self.conn.last_insert_rowid())
    }
    pub fn rename_node(&self, id: i64, name: &str) -> Result<()> {
        self.conn.execute("UPDATE playlists SET name=?2 WHERE id=?1", params![id, name])?;
        Ok(())
    }
    pub fn move_node(&self, id: i64, parent: i64, seq: i64) -> Result<()> {
        self.conn.execute("UPDATE playlists SET seq=seq+1 WHERE parent=?1 AND seq>=?2", params![parent, seq])?;
        self.conn.execute("UPDATE playlists SET parent=?2, seq=?3 WHERE id=?1", params![id, parent, seq])?;
        Ok(())
    }
    pub fn set_smart(&self, id: i64, s: &SmartRule) -> Result<()> {
        self.conn.execute("UPDATE playlists SET smart=?2 WHERE id=?1", params![id, serde_json::to_string(s)?])?;
        Ok(())
    }
    pub fn delete_node(&self, id: i64) -> Result<()> {
        let kids: Vec<i64> = {
            let mut st = self.conn.prepare("SELECT id FROM playlists WHERE parent=?1")?;
            let v = st.query_map([id], |r| r.get(0))?.flatten().collect();
            v
        };
        for k in kids {
            self.delete_node(k)?;
        }
        self.conn.execute("DELETE FROM playlists WHERE id=?1", [id])?;
        Ok(())
    }
    pub fn set_playlist_tracks(&self, id: i64, tracks: &[i64]) -> Result<()> {
        // Inside a caller's transaction (e.g. the rekordbox sync) write directly; otherwise
        // make the replacement atomic on its own.
        let own = self.conn.is_autocommit();
        if own {
            self.conn.execute_batch("BEGIN")?;
        }
        let r = (|| -> Result<()> {
            self.conn.execute("DELETE FROM playlist_tracks WHERE playlist_id=?1", [id])?;
            let mut st = self.conn.prepare("INSERT INTO playlist_tracks(playlist_id,track_id,seq) VALUES(?1,?2,?3)")?;
            for (i, t) in tracks.iter().enumerate() {
                st.execute(params![id, t, i as i64])?;
            }
            Ok(())
        })();
        if own {
            self.conn.execute_batch(if r.is_ok() { "COMMIT" } else { "ROLLBACK" })?;
        }
        r
    }
    pub fn add_mytag(&self, parent: i64, name: &str) -> Result<i64> {
        let seq: i64 = self.conn.query_row("SELECT COALESCE(MAX(seq)+1,0) FROM mytags WHERE parent=?1", [parent], |r| r.get(0))?;
        self.conn.execute("INSERT INTO mytags(parent,name,seq) VALUES(?1,?2,?3)", params![parent, name, seq])?;
        Ok(self.conn.last_insert_rowid())
    }
    pub fn rename_mytag(&self, id: i64, name: &str) -> Result<()> {
        self.conn.execute("UPDATE mytags SET name=?2 WHERE id=?1", params![id, name])?;
        Ok(())
    }
    pub fn delete_mytag(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM mytags WHERE parent=?1", [id])?;
        self.conn.execute("DELETE FROM mytags WHERE id=?1", [id])?;
        Ok(())
    }
    pub fn set_track_tag(&self, track: i64, tag: i64, on: bool) -> Result<()> {
        if on {
            self.conn.execute("INSERT OR IGNORE INTO track_tags(track_id,tag_id) VALUES(?1,?2)", params![track, tag])?;
        } else {
            self.conn.execute("DELETE FROM track_tags WHERE track_id=?1 AND tag_id=?2", params![track, tag])?;
        }
        Ok(())
    }
    /// The history of `date` (yyyy-mm-dd), created when it does not exist yet.
    pub fn history_for_date(&self, date: &str) -> Result<i64> {
        if let Ok(id) = self.conn.query_row("SELECT id FROM histories WHERE date=?1 ORDER BY id LIMIT 1", [date], |r| r.get::<_, i64>(0)) {
            return Ok(id);
        }
        self.conn.execute("INSERT INTO histories(name, date) VALUES(?1, ?2)", params![format!("HISTORY {date}"), date])?;
        Ok(self.conn.last_insert_rowid())
    }
    pub fn history_add(&self, history: i64, track: i64, played_at: i64) -> Result<()> {
        self.conn.execute("INSERT INTO history_entries(history_id, track_id, played_at) VALUES(?1, ?2, ?3)", params![history, track, played_at])?;
        Ok(())
    }
    pub fn history_remove_tracks(&self, history: i64, tracks: &[i64]) -> Result<()> {
        for t in tracks {
            self.conn.execute("DELETE FROM history_entries WHERE history_id=?1 AND track_id=?2", params![history, t])?;
        }
        Ok(())
    }
    pub fn history_delete(&self, history: i64) -> Result<()> {
        self.conn.execute("DELETE FROM history_entries WHERE history_id=?1", [history])?;
        self.conn.execute("DELETE FROM histories WHERE id=?1", [history])?;
        Ok(())
    }
    pub fn history_delete_all(&self) -> Result<()> {
        self.conn.execute_batch("DELETE FROM history_entries; DELETE FROM histories;")?;
        Ok(())
    }
    pub fn set_tag_list(&self, tracks: &[i64]) -> Result<()> {
        self.conn.execute_batch("BEGIN")?;
        let r = (|| -> Result<()> {
            self.conn.execute("DELETE FROM tag_list", [])?;
            for (i, t) in tracks.iter().enumerate() {
                self.conn.execute("INSERT OR IGNORE INTO tag_list(track_id, seq) VALUES(?1, ?2)", params![t, i as i64])?;
            }
            Ok(())
        })();
        self.conn.execute_batch(if r.is_ok() { "COMMIT" } else { "ROLLBACK" })?;
        r
    }
    pub fn set_match(&self, a: i64, b: i64, on: bool) -> Result<()> {
        if a == b {
            return Ok(());
        }
        let (a, b) = (a.min(b), a.max(b));
        if on {
            self.conn.execute("INSERT OR IGNORE INTO track_matches(a, b) VALUES(?1, ?2)", params![a, b])?;
        } else {
            self.conn.execute("DELETE FROM track_matches WHERE a=?1 AND b=?2", params![a, b])?;
        }
        Ok(())
    }
    pub fn set_node_seq(&self, id: i64, seq: i64) -> Result<()> {
        self.conn.execute("UPDATE playlists SET seq=?2 WHERE id=?1", params![id, seq])?;
        Ok(())
    }
}

/// Every row of every table, as text. The time of a removal is left out.
fn dump(db: &Db) -> Vec<String> {
    let mut out = vec![];
    let mut names = db.conn.prepare("SELECT name FROM sqlite_master WHERE type='table' ORDER BY name").unwrap();
    let names: Vec<String> = names.query_map([], |r| r.get(0)).unwrap().map(|n| n.unwrap()).collect();
    for name in names {
        let mut rows = db.conn.prepare(&format!("SELECT * FROM {name} ORDER BY rowid")).unwrap();
        let columns: Vec<String> = rows.column_names().iter().map(|c| c.to_string()).collect();
        let mut rows = rows.query([]).unwrap();
        while let Some(r) = rows.next().unwrap() {
            let value = |i: usize, c: &str| match (name.as_str(), c) {
                // The order of the fields differs.
                ("trash", "json") => serde_json::to_string(&serde_json::from_str::<TrashEntry>(&r.get::<_, String>(i).unwrap()).unwrap()).unwrap(),
                _ => format!("{:?}", r.get_ref(i).unwrap()),
            };
            let values = columns.iter().enumerate().filter(|(_, c)| *c != "removed_at").map(|(i, c)| format!("{c}={}", value(i, c)));
            out.push(format!("{name}: {}", values.collect::<Vec<_>>().join(" ")));
        }
    }
    out
}

fn tracks(conn: &rusqlite::Connection) -> Vec<i64> {
    conn.prepare_cached("SELECT id FROM tracks ORDER BY id").unwrap().query_map([], |r| r.get(0)).unwrap().map(|id| id.unwrap()).collect()
}

/// Numbers that look random, and are the same each time.
pub(super) struct Dice(pub u64);

impl Dice {
    pub fn n(&mut self, n: i64) -> i64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) as i64 % n
    }

    /// Mostly with one tempo and in whole microseconds, as the analysis makes them.
    pub fn grid(&mut self) -> BeatGrid {
        let bpm = [120.0, 131.22, 60.0 + self.n(20000) as f64 / 101.0, 0.5, 700.0][(self.n(20) as usize).min(2 + self.n(3) as usize)];
        let anchor = GridAnchor { time: self.n(2_000_000) as f64 / 1e6, bpm, beat: 1 + self.n(4) as u8 };
        if self.n(6) == 0 {
            let more = GridAnchor { time: 9.0 + self.n(1 << 40) as f64 / 7.0, bpm: 99.9, beat: self.n(6) as u8 };
            return BeatGrid { anchors: vec![anchor, more][..self.n(3) as usize].to_vec(), bar_origin: (self.n(2) == 0).then_some(self.n(9) as usize), ..Default::default() };
        }
        let mut us = (anchor.time * 1e6).round() as i64;
        let mut list = vec![];
        for i in 0..1 + self.n(12) {
            list.push((us as f64 / 1e6, bpm, (anchor.beat as i64 - 1 + i) as u8 % 4 + 1));
            us += (60e6 / bpm).round() as i64 + self.n(7) - 3;
        }
        let at = self.n(list.len() as i64) as usize;
        match self.n(12) {
            0 => list[at].0 += 1.0 / 44100.0,
            1 => list[at].1 = 150.0,
            2 => list[at].2 = 1,
            3 => list[at].0 += 86400.0,
            4 => list[at].0 = -1.0,
            _ => {}
        }
        let mut g = BeatGrid::with_listed(vec![anchor], list);
        if self.n(9) == 0 {
            g.listed_for = self.n(1 << 40) as u64;
        }
        g.bar_origin = (self.n(3) == 0).then_some(self.n(14) as usize);
        g
    }

    pub fn word(&mut self) -> String {
        const WORDS: [&str; 9] = ["", "Sun", "Ünïcode ✓", "a\0b", "日本語", "it's \"quoted\"", "🎵", " ", "8A"];
        WORDS[self.n(WORDS.len() as i64) as usize].into()
    }

    fn list(&mut self, most: i64) -> Vec<i64> {
        (0..self.n(most)).map(|_| 1 + self.n(45)).collect()
    }

    fn cue(&mut self, id: i64, track_id: i64) -> Cue {
        let start = self.n(1_000_000) as f64 / 7.0;
        Cue {
            id,
            track_id,
            kind: if self.n(2) == 0 { CueKind::Hot } else { CueKind::Memory },
            slot: self.n(9) as i32 - 1,
            start,
            end: (self.n(2) == 0).then_some(start + 1.5),
            color: self.n(256) as u8,
            comment: self.word(),
            active_loop: self.n(2) == 0,
        }
    }

    fn track(&mut self, id: i64) -> Track {
        Track {
            id,
            // Some are there already, which is an error.
            path: format!("/music/{}.mp3", self.n(60)),
            title: self.word(),
            artist: self.word(),
            album: self.word(),
            album_artist: self.word(),
            genre: self.word(),
            label: self.word(),
            remixer: self.word(),
            original_artist: self.word(),
            composer: self.word(),
            lyricist: self.word(),
            mix_name: self.word(),
            comment: self.word(),
            grouping: self.word(),
            message: self.word(),
            year: self.n(4000) as i32 - 1000,
            track_no: self.n(100) as i32,
            disc_no: self.n(9) as i32,
            release_date: self.word(),
            duration: self.n(1_000_000_000) as f64 / 997.0,
            sample_rate: self.n(1 << 32) as u32,
            bitrate: self.n(5000) as u32,
            bit_depth: self.n(33) as u32,
            file_size: self.n(1 << 40) as u64,
            file_type: self.word(),
            bpm: self.n(20000) as f64 / 101.0,
            key: self.n(26) as i32 - 1,
            rating: self.n(256) as u8,
            color: self.n(256) as u8,
            date_added: self.word(),
            date_created: self.word(),
            play_count: self.n(1 << 32) as u32,
            analyzed: self.n(4) as u8,
            grid_locked: self.n(2) == 0,
            autoload_hotcue: self.n(2) == 0,
            gain_db: if self.n(5) == 0 { f32::NAN } else { self.n(4800) as f32 / 101.0 },
            artwork: self.word(),
            missing: false,
            raw_samples: self.n(1 << 40) as u64,
            key_manual: self.n(2) == 0,
            key_text: self.word(),
        }
    }
}

/// One change, chosen by the dice. Gives what came back.
macro_rules! change {
    ($db:expr, $dice:expr) => {{
        let (db, d) = (&$db, &mut *$dice);
        // Mostly one that is there.
        let there = tracks(&db.conn);
        let track = if d.n(4) == 0 || there.is_empty() { 1 + d.n(45) } else { there[d.n(there.len() as i64) as usize] };
        let (node, tag, seq) = (1 + d.n(12), 1 + d.n(35), d.n(6));
        let what = d.n(36);
        let mut id = None;
        let done = match what {
            0..=5 => db.insert_track(&d.track(0)).map(|n| id = Some(n)),
            6 => db.update_track(&d.track(track)),
            7 | 8 => db.trash_track(track),
            9 | 10 => db.restore_trash(seq + 1).map(|n| id = n),
            11 => db.delete_track(track),
            12 | 13 => db.save_cue(&d.cue(0, track)).map(|n| id = Some(n)),
            14 => db.save_cue(&d.cue(track, 0)).map(|n| id = Some(n)),
            15 => db.delete_cue(track),
            16 => {
                let cues: Vec<Cue> = (0..seq).map(|i| d.cue(i, 99)).collect();
                // The old code had removed the cues when there was no such track.
                if db.track(track).is_some() { db.replace_cues(track, &cues) } else { Ok(()) }
            }
            17 => db.save_grid(track, &d.grid()),
            18 => db.save_wave(track, &Waveform { frames: vec![[seq as u8; 8]; seq as usize], measured: None }, &vec![9; seq as usize]),
            19 => db.save_vocal(track, &vec![2; seq as usize]),
            20 => {
                let json = if seq < 3 { r#"{"attrs":[],"nodes":[]}"# } else { r#"{"attrs":[["a","b"]],"nodes":[]}"# };
                db.set_xml_extra(track, &serde_json::from_str(json).unwrap())
            }
            21 => db.set_peak(track, if seq == 0 { f32::NAN } else { seq as f32 / 7.0 }),
            22 => db.set_media_stamp(track, (d.n(1 << 40), -seq)),
            23 => {
                let (kind, rule) = match d.n(3) { 0 => (NodeKind::Playlist, None), 1 => (NodeKind::Folder, None), _ => (NodeKind::Smart, Some(SmartRule::default())) };
                db.create_node(node * d.n(2), &d.word(), kind, rule.as_ref()).map(|n| id = Some(n))
            }
            24 => db.rename_node(node, &d.word()),
            // Not into a folder behind it: the old code did not end when a playlist was in itself.
            25 => db.move_node(node, node - 1 - d.n(node), seq),
            26 => db.set_node_seq(node, seq),
            27 => db.set_smart(node, &SmartRule::default()),
            28 => if seq == 0 { db.delete_node(node) } else { Ok(()) },
            29 => db.set_playlist_tracks(node, &d.list(12)),
            30 => match seq {
                0 => db.rename_mytag(tag, &d.word()),
                1 => db.delete_mytag(tag),
                _ => db.add_mytag(tag * d.n(2), &d.word()).map(|n| id = Some(n)),
            },
            31 => db.set_track_tag(track, tag, seq > 0),
            32 => db.set_tag_list(&d.list(5)),
            33 => db.set_match(track, 1 + d.n(45), seq > 0),
            34 => {
                db.set_setting(&d.word(), &d.word());
                if seq == 0 { db.purge_trash(Some(0)).map(|n| id = Some(n as i64)) } else { Ok(()) }
            }
            _ => match seq {
                0 => db.history_delete(1 + d.n(3)),
                1 => {
                    let tracks = d.list(4);
                    db.history_remove_tracks(1 + d.n(3), &tracks)
                }
                2 => db.history_for_date(&d.word()).map(|n| id = Some(n)),
                _ => db.history_for_date(&format!("2024-01-0{}", d.n(4))).and_then(|h| {
                    id = Some(h);
                    db.history_add(h, track, 1_700_000_000 + seq)
                }),
            },
        };
        (what, id, done.is_ok())
    }};
}

#[test]
fn the_c_library_changes_a_library_as_before() {
    let (new_dir, new) = library("writes_new");
    let (old_dir, old) = library("writes_old");
    // Without this each change waits for the disk.
    for db in [&new, &old] {
        db.conn.execute_batch("PRAGMA synchronous=OFF").unwrap();
    }
    let (mut a, mut b) = (Dice(88172645463325252), Dice(88172645463325252));
    let mut seen = std::collections::HashMap::<_, [usize; 2]>::new();
    for i in 0..6000 {
        let (x, y) = (change!(new, &mut a), change!(Old { conn: &old.conn }, &mut b));
        assert_eq!(x, y, "change {i}");
        seen.entry(x.0).or_default()[x.2 as usize] += 1;
        if i % 20 == 0 {
            assert_eq!(dump(&new), dump(&old), "after change {i}");
        }
    }
    assert_eq!(dump(&new), dump(&old));
    // Each was made at least once, and changes that fail were among them.
    assert!((0..36).all(|what| seen.get(&what).is_some_and(|s| s[1] > 0)), "{seen:?}");
    assert!(seen.values().filter(|s| s[0] > 0).count() > 8, "{seen:?}");
    for db in [&new, &old] {
        assert!(db.conn.is_autocommit());
    }
    new.purge_trash(None).unwrap();
    new.history_delete_all().unwrap();
    Old { conn: &old.conn }.purge_trash(None).unwrap();
    Old { conn: &old.conn }.history_delete_all().unwrap();
    assert_eq!(dump(&new), dump(&old));
    let _ = std::fs::remove_dir_all(&new_dir);
    let _ = std::fs::remove_dir_all(&old_dir);
}

/// A change that fails halfway leaves everything as it was.
#[test]
fn a_change_is_made_completely_or_not_at_all() {
    let (dir, db) = library("atomic");
    let id = db.insert_track(&Track { path: "/a.mp3".into(), ..Default::default() }).unwrap();
    db.save_cue(&Dice(5).cue(0, id)).unwrap();
    let list = db.create_node(0, "Set", NodeKind::Playlist, None).unwrap();
    db.set_playlist_tracks(list, &[id, id]).unwrap();
    db.set_tag_list(&[id]).unwrap();
    let before = dump(&db);

    let error = db.set_playlist_tracks(list, &[id, 99]).unwrap_err().to_string();
    assert!(error.contains("FOREIGN KEY constraint failed"), "{error}");
    assert!(db.set_tag_list(&[id, 99]).is_err());
    let nowhere = Cue { start: f64::NAN, ..Dice(5).cue(0, id) };
    let error = db.replace_cues(id, &[Dice(9).cue(0, id), nowhere]).unwrap_err().to_string();
    assert!(error.contains("NOT NULL constraint failed: cues.start"), "{error}");
    db.conn.execute_batch("CREATE TEMP TRIGGER stay BEFORE DELETE ON tracks BEGIN SELECT RAISE(ABORT, 'stay'); END;").unwrap();
    assert!(db.trash_track(id).unwrap_err().to_string().contains("stay"));
    db.conn.execute_batch("DROP TRIGGER stay").unwrap();
    assert_eq!(dump(&db), before);
    assert!(db.conn.is_autocommit());

    // In a caller's transaction, that one decides.
    db.conn.execute_batch("BEGIN").unwrap();
    db.set_playlist_tracks(list, &[id]).unwrap();
    db.trash_track(id).unwrap();
    assert!(!db.conn.is_autocommit());
    db.conn.execute_batch("ROLLBACK").unwrap();
    assert_eq!(dump(&db), before);

    // Folders in each other: this did not end before.
    let folder = db.create_node(0, "Folder", NodeKind::Folder, None).unwrap();
    db.move_node(list, folder, 0).unwrap();
    db.move_node(folder, list, 0).unwrap();
    db.delete_node(folder).unwrap();
    assert!(db.playlists().unwrap().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}
