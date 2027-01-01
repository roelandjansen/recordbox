//! How the library of rekordbox was read before the app used the C library, and a comparison of the two.

use super::c_file::File;
use super::c_rekordbox::Rekordbox;
use super::old_writes::Dice;
use crate::importer::{XmlNode, XmlTrack};
use crate::model::*;
use crate::rbimport::*;
use anyhow::Result;
use rusqlite::types::Value;
use std::collections::HashMap;
use std::path::Path;

fn text(v: Value) -> String {
    match v {
        Value::Text(s) => s,
        Value::Integer(i) => i.to_string(),
        Value::Real(f) => f.to_string(),
        _ => String::new(),
    }
}
fn int(v: &Value) -> i64 {
    match v {
        Value::Integer(i) => *i,
        Value::Real(f) => *f as i64,
        Value::Text(s) => s.trim().parse().unwrap_or(0),
        _ => 0,
    }
}

/// Run `sql` and return each row as a name -> value map.
fn rows(c: &rusqlite::Connection, sql: &str) -> Result<Vec<HashMap<String, Value>>> {
    let mut st = c.prepare(sql)?;
    let names: Vec<String> = st.column_names().iter().map(|s| s.to_string()).collect();
    let out = st
        .query_map([], |r| {
            let mut m = HashMap::new();
            for (i, n) in names.iter().enumerate() {
                m.insert(n.clone(), r.get::<_, Value>(i)?);
            }
            Ok(m)
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(out)
}

fn names(c: &rusqlite::Connection, table: &str) -> Result<HashMap<String, String>> {
    Ok(rows(c, &format!("SELECT ID, Name FROM {table} WHERE rb_local_deleted = 0"))?
        .into_iter()
        .map(|mut r| (text(r.remove("ID").unwrap_or(Value::Null)), text(r.remove("Name").unwrap_or(Value::Null))))
        .collect())
}

/// Cue kind in master.db -> (hot cue slot 0-based, or None for a memory cue). Kinds 1–3 are hot
/// cues A–C, kind 5 is D and 6–17 are E–P (rekordbox-rea RF-07); 0 and 4 are memory cues.
fn cue_slot(kind: i64) -> Option<i32> {
    match kind {
        1..=3 => Some(kind as i32 - 1),
        5 => Some(3),
        6..=17 => Some(kind as i32 - 2),
        _ => None,
    }
}

/// Read everything Recordbox imports from a snapshot.
/// `share_dir` is rekordbox's "share" folder, where its analysis files and artwork live.
fn old_read(c: &rusqlite::Connection, share_dir: &Path) -> Result<RbLibrary> {
    let artists = names(c, "djmdArtist")?;
    let albums = names(c, "djmdAlbum")?;
    let genres = names(c, "djmdGenre")?;
    let labels = names(c, "djmdLabel")?;
    let keys: HashMap<String, String> = rows(c, "SELECT ID, ScaleName FROM djmdKey WHERE rb_local_deleted = 0")?
        .into_iter()
        .map(|mut r| (text(r.remove("ID").unwrap_or(Value::Null)), text(r.remove("ScaleName").unwrap_or(Value::Null))))
        .collect();
    let lookup = |m: &HashMap<String, String>, v: Option<&Value>| v.map(|v| text(v.clone())).and_then(|id| m.get(&id).cloned()).unwrap_or_default();

    // Cues per track, with their newest change time for the fingerprint.
    let mut cues: HashMap<String, Vec<Cue>> = HashMap::new();
    let mut cue_stamp: HashMap<String, String> = HashMap::new();
    for r in rows(c, "SELECT ContentID, InMsec, OutMsec, Kind, Color, ActiveLoop, Comment, updated_at FROM djmdCue WHERE rb_local_deleted = 0 ORDER BY InMsec")? {
        let cid = text(r["ContentID"].clone());
        let kind = int(&r["Kind"]);
        let start = int(&r["InMsec"]).max(0) as f64 / 1000.0;
        let out = int(&r["OutMsec"]);
        let end = (out > 0 && out as f64 / 1000.0 > start).then_some(out as f64 / 1000.0);
        let color = int(&r["Color"]);
        let (ck, slot) = match cue_slot(kind) {
            Some(s) => (CueKind::Hot, s),
            None => (CueKind::Memory, -1),
        };
        let color = match ck {
            CueKind::Hot if (1..=64).contains(&color) => color as u8,
            CueKind::Hot => hotcue_default_color(slot, end.is_some()),
            _ if (1..=8).contains(&color) => color as u8,
            _ => 0,
        };
        cues.entry(cid.clone()).or_default().push(Cue { id: 0, track_id: 0, kind: ck, slot, start, end, color, comment: text(r["Comment"].clone()), active_loop: int(&r["ActiveLoop"]) != 0 });
        let u = text(r["updated_at"].clone());
        let e = cue_stamp.entry(cid).or_default();
        if u > *e {
            *e = u;
        }
    }

    // My Tag: categories are rows whose parent is "root".
    let tag_rows = rows(c, "SELECT ID, Name, ParentID, Seq, Attribute FROM djmdMyTag WHERE rb_local_deleted = 0 ORDER BY Seq")?;
    let mut tag_categories: Vec<(String, String, Vec<String>)> = vec![];
    let mut tag_of: HashMap<String, (String, String)> = HashMap::new();
    for r in tag_rows.iter().filter(|r| text(r["ParentID"].clone()) == "root") {
        tag_categories.push((text(r["ID"].clone()), text(r["Name"].clone()), vec![]));
    }
    for r in tag_rows.iter().filter(|r| text(r["ParentID"].clone()) != "root") {
        let parent = text(r["ParentID"].clone());
        if let Some(cat) = tag_categories.iter_mut().find(|c| c.0 == parent) {
            let name = text(r["Name"].clone());
            cat.2.push(name.clone());
            tag_of.insert(text(r["ID"].clone()), (cat.1.clone(), name));
        }
    }
    let mut song_tags: HashMap<String, Vec<(String, String)>> = HashMap::new();
    for r in rows(c, "SELECT ContentID, MyTagID FROM djmdSongMyTag WHERE rb_local_deleted = 0")? {
        if let Some(t) = tag_of.get(&text(r["MyTagID"].clone())) {
            song_tags.entry(text(r["ContentID"].clone())).or_default().push(t.clone());
        }
    }

    let mut tracks = vec![];
    let mut not_local = 0;
    for r in rows(c, "SELECT * FROM djmdContent WHERE rb_local_deleted = 0")? {
        let rb_id = text(r["ID"].clone());
        let path = text(r["FolderPath"].clone());
        if !Path::new(&path).is_file() {
            not_local += 1;
            continue;
        }
        let g = |k: &str| r.get(k).cloned().map(text).unwrap_or_default();
        let n = |k: &str| r.get(k).map(int).unwrap_or(0);
        let ext = Path::new(&path).extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        let image = g("ImagePath");
        let artwork = if image.is_empty() { String::new() } else { share_dir.join(image.trim_start_matches('/')).to_string_lossy().to_string() };
        let t = Track {
            path: path.clone(),
            title: g("Title"),
            artist: lookup(&artists, r.get("ArtistID")),
            album: lookup(&albums, r.get("AlbumID")),
            genre: lookup(&genres, r.get("GenreID")),
            label: lookup(&labels, r.get("LabelID")),
            remixer: lookup(&artists, r.get("RemixerID")),
            original_artist: lookup(&artists, r.get("OrgArtistID")),
            composer: lookup(&artists, r.get("ComposerID")),
            lyricist: g("Lyricist"),
            comment: g("Commnt"),
            message: String::new(),
            year: n("ReleaseYear") as i32,
            track_no: n("TrackNo") as i32,
            disc_no: n("DiscNo") as i32,
            release_date: g("ReleaseDate"),
            duration: n("Length") as f64,
            sample_rate: n("SampleRate") as u32,
            bitrate: n("BitRate") as u32,
            bit_depth: n("BitDepth") as u32,
            file_size: n("FileSize") as u64,
            file_type: ext,
            bpm: n("BPM") as f64 / 100.0,
            key: parse_key(&lookup(&keys, r.get("KeyID"))),
            key_text: lookup(&keys, r.get("KeyID")).trim().to_string(),
            rating: n("Rating").clamp(0, 5) as u8,
            color: n("ColorID").clamp(0, 8) as u8,
            date_added: g("StockDate"),
            date_created: g("DateCreated"),
            play_count: n("DJPlayCount").max(0) as u32,
            autoload_hotcue: g("HotCueAutoLoad") != "off",
            artwork: if Path::new(&artwork).is_file() { artwork } else { String::new() },
            analyzed: 0,
            ..Default::default()
        };
        let anlz = g("AnalysisDataPath");
        let grid = if anlz.is_empty() { None } else { read_pqtz_grid(&share_dir.join(anlz.trim_start_matches('/'))) };
        let anlz_base = (!anlz.is_empty()).then(|| share_dir.join(anlz.trim_start_matches('/')).with_extension("")).filter(|p| p.with_extension("DAT").is_file());
        let tags = song_tags.remove(&rb_id).unwrap_or_default();
        let mut tag_names: Vec<String> = tags.iter().map(|(c, t)| format!("{c}/{t}")).collect();
        tag_names.sort();
        let fingerprint = format!("{}|{}|{}|{}", g("updated_at"), cue_stamp.get(&rb_id).cloned().unwrap_or_default(), g("AnalysisUpdated"), tag_names.join(","));
        let xt = XmlTrack { xml_id: rb_id.clone(), track: t, grid, cues: cues.remove(&rb_id).unwrap_or_default(), extra: Default::default() };
        tracks.push(RbTrack { rb_id, fingerprint, xt, tags, anlz_base });
    }

    // Playlist tree.
    let pl = rows(c, "SELECT ID, Seq, Name, Attribute, ParentID, SmartList FROM djmdPlaylist WHERE rb_local_deleted = 0 ORDER BY Seq")?;
    let mut members: HashMap<String, Vec<(i64, String)>> = HashMap::new();
    for r in rows(c, "SELECT PlaylistID, ContentID, TrackNo FROM djmdSongPlaylist WHERE rb_local_deleted = 0")? {
        members.entry(text(r["PlaylistID"].clone())).or_default().push((int(&r["TrackNo"]), text(r["ContentID"].clone())));
    }
    let mut smart_lists = 0;
    struct Ctx<'a> {
        tag_of: &'a HashMap<String, (String, String)>,
        keys: &'a HashMap<String, String>,
        smart: usize,
    }
    fn build(parent: &str, pl: &[HashMap<String, Value>], members: &mut HashMap<String, Vec<(i64, String)>>, cx: &mut Ctx) -> Vec<XmlNode> {
        let mut out = vec![];
        for r in pl.iter().filter(|r| r.get("ParentID").map(|v| text(v.clone())).unwrap_or_default() == parent) {
            let id = text(r["ID"].clone());
            let folder = int(&r["Attribute"]) == 1;
            let smart_xml = r.get("SmartList").map(|v| text(v.clone())).unwrap_or_default();
            let smart = if smart_xml.is_empty() {
                None
            } else {
                match translate_smartlist(&smart_xml, cx.tag_of, cx.keys) {
                    Some(rule) => Some(rule),
                    None => {
                        cx.smart += 1;
                        continue;
                    }
                }
            };
            let mut keys = members.remove(&id).unwrap_or_default();
            keys.sort_by_key(|k| k.0);
            out.push(XmlNode { name: text(r["Name"].clone()), folder, children: if folder { build(&id, pl, members, cx) } else { vec![] }, track_keys: keys.into_iter().map(|k| k.1).collect(), by_location: false, smart });
        }
        out
    }
    let mut cx = Ctx { tag_of: &tag_of, keys: &keys, smart: 0 };
    let playlists = build("root", &pl, &mut members, &mut cx);
    // Histories: the same tree shape (year and month folders, one list per day).
    let hist = rows(c, "SELECT ID, Seq, Name, Attribute, ParentID FROM djmdHistory WHERE rb_local_deleted = 0 ORDER BY Seq").unwrap_or_default();
    let mut hmembers: HashMap<String, Vec<(i64, String)>> = HashMap::new();
    for r in rows(c, "SELECT HistoryID, ContentID, TrackNo FROM djmdSongHistory WHERE rb_local_deleted = 0").unwrap_or_default() {
        hmembers.entry(text(r["HistoryID"].clone())).or_default().push((int(&r["TrackNo"]), text(r["ContentID"].clone())));
    }
    let histories = build("root", &hist, &mut hmembers, &mut cx);
    smart_lists += cx.smart;
    Ok(RbLibrary {
        tracks,
        playlists,
        tag_categories: tag_categories.into_iter().map(|(_, n, t)| (n, t)).collect(),
        not_local,
        smart_lists,
        histories,
    })
}

/// All of a library, as text.
fn all(lib: &RbLibrary) -> String {
    fn nodes(list: &[XmlNode], out: &mut String) {
        for n in list {
            *out += &format!("{:?} {} {:?} {} {:?} (\n", n.name, n.folder, n.track_keys, n.by_location, n.smart);
            nodes(&n.children, out);
            *out += ")\n";
        }
    }
    let mut out = format!("{:?} {} {}\n", lib.tag_categories, lib.not_local, lib.smart_lists);
    for t in &lib.tracks {
        out += &format!("{} {:?} {:?} {:?} {:?} {:?} {:?} {:?}\n", t.rb_id, t.fingerprint, t.tags, t.anlz_base, t.xt.xml_id, t.xt.track, t.xt.cues, t.xt.grid.is_some());
    }
    for list in [&lib.playlists, &lib.histories] {
        out += "lists\n";
        nodes(list, &mut out);
    }
    out
}

/// Random libraries, with the types of the columns of rekordbox 7 (texts for ids, and for most times).
#[test]
fn the_c_library_reads_rekordbox_as_before() {
    let dir = tempfile::tempdir().unwrap();
    let share = dir.path().join("share");
    std::fs::create_dir_all(share.join("PIONEER")).unwrap();
    for name in ["a.mp3", "b.FLAC", "ü c.wav", "share/PIONEER/art.jpg", "share/PIONEER/ANLZ0000.DAT"] {
        std::fs::write(dir.path().join(name), "x").unwrap();
    }
    let mut d = Dice(88172645463325252);
    let (mut seen, mut smart, mut tagged) = ([0; 4], 0, 0);
    for round in 0..40 {
        // As the real one: encrypted, and with a log that can hold the newest changes.
        let from = dir.path().join(format!("rekordbox{round}"));
        std::fs::create_dir(&from).unwrap();
        let c = rusqlite::Connection::open(from.join("master.db")).unwrap();
        c.pragma_update(None, "key", super::c_file::REKORDBOX_KEY).unwrap();
        c.pragma_update(None, "journal_mode", "WAL").unwrap();
        c.pragma_update(None, "synchronous", "OFF").unwrap();
        // Sometimes one of the versions without histories, and without some columns.
        let (histories, lyricist) = (d.n(4) > 0, d.n(4) > 0);
        c.execute_batch(
            "CREATE TABLE djmdContent(ID VARCHAR(255) PRIMARY KEY, FolderPath VARCHAR(255), FileType INTEGER, Title VARCHAR(255), ArtistID VARCHAR(255), AlbumID VARCHAR(255), GenreID VARCHAR(255), LabelID VARCHAR(255),
                RemixerID VARCHAR(255), OrgArtistID VARCHAR(255), ComposerID VARCHAR(255), KeyID VARCHAR(255), Commnt VARCHAR(255), ReleaseDate VARCHAR(255), StockDate VARCHAR(255), DateCreated VARCHAR(255), ImagePath VARCHAR(255),
                AnalysisDataPath VARCHAR(255), updated_at DATETIME, AnalysisUpdated VARCHAR(255), HotCueAutoLoad VARCHAR(255), ReleaseYear INTEGER, TrackNo INTEGER, DiscNo INTEGER, Length INTEGER, SampleRate INTEGER, BitRate INTEGER,
                BitDepth INTEGER, FileSize INTEGER, BPM INTEGER, Rating INTEGER, ColorID VARCHAR(255), DJPlayCount INTEGER, rb_local_deleted TINYINT);
             CREATE TABLE djmdCue(ID VARCHAR(255) PRIMARY KEY, ContentID VARCHAR(255), InMsec INTEGER, OutMsec INTEGER, Kind INTEGER, Color INTEGER, ActiveLoop INTEGER, Comment VARCHAR(255), updated_at DATETIME, rb_local_deleted TINYINT);
             CREATE INDEX cues ON djmdCue(ContentID, rb_local_deleted);
             CREATE TABLE djmdArtist(ID VARCHAR(255) PRIMARY KEY, Name VARCHAR(255), rb_local_deleted TINYINT);
             CREATE TABLE djmdAlbum(ID VARCHAR(255) PRIMARY KEY, Name VARCHAR(255), rb_local_deleted TINYINT);
             CREATE TABLE djmdGenre(ID VARCHAR(255) PRIMARY KEY, Name VARCHAR(255), rb_local_deleted TINYINT);
             CREATE TABLE djmdLabel(ID VARCHAR(255) PRIMARY KEY, Name VARCHAR(255), rb_local_deleted TINYINT);
             CREATE TABLE djmdKey(ID VARCHAR(255) PRIMARY KEY, ScaleName VARCHAR(255), rb_local_deleted TINYINT);
             CREATE TABLE djmdMyTag(ID VARCHAR(255) PRIMARY KEY, Seq INTEGER, Name VARCHAR(255), Attribute INTEGER, ParentID VARCHAR(255), rb_local_deleted TINYINT);
             CREATE TABLE djmdSongMyTag(ID VARCHAR(255) PRIMARY KEY, MyTagID VARCHAR(255), ContentID VARCHAR(255), rb_local_deleted TINYINT);
             CREATE TABLE djmdPlaylist(ID VARCHAR(255) PRIMARY KEY, Seq INTEGER, Name VARCHAR(255), Attribute INTEGER, ParentID VARCHAR(255), SmartList TEXT, rb_local_deleted TINYINT);
             CREATE TABLE djmdSongPlaylist(ID VARCHAR(255) PRIMARY KEY, PlaylistID VARCHAR(255), ContentID VARCHAR(255), TrackNo INTEGER, rb_local_deleted TINYINT);",
        )
        .unwrap();
        if histories {
            c.execute_batch(
                "CREATE TABLE djmdHistory(ID VARCHAR(255) PRIMARY KEY, Seq INTEGER, Name VARCHAR(255), Attribute INTEGER, ParentID VARCHAR(255), rb_local_deleted TINYINT);
                 CREATE TABLE djmdSongHistory(ID VARCHAR(255) PRIMARY KEY, HistoryID VARCHAR(255), ContentID VARCHAR(255), TrackNo INTEGER, rb_local_deleted TINYINT);",
            )
            .unwrap();
        }
        if lyricist {
            c.execute_batch("ALTER TABLE djmdContent ADD COLUMN Lyricist VARCHAR(255)").unwrap();
        }
        // A row with these values; those left out are NULL. Ids in it are often of something that is not there.
        let add = |table: &str, row: Vec<(&str, Value)>| {
            let (names, values): (Vec<_>, Vec<_>) = row.into_iter().unzip();
            let marks = vec!["?"; names.len()].join(",");
            c.execute(&format!("INSERT INTO {table}({}) VALUES({marks})", names.join(",")), rusqlite::params_from_iter(values)).unwrap();
        };
        let num = |n: i64| Value::Integer(n);
        fn id(d: &mut Dice, most: i64) -> Value {
            match d.n(12) {
                0 => Value::Null,
                1 => Value::Text(String::new()),
                _ => Value::Text((3_000_000_000 + d.n(most)).to_string()),
            }
        }
        let own = |n: i64| Value::Text((3_000_000_000 + n).to_string());
        fn word(d: &mut Dice) -> Value {
            if d.n(8) == 0 { Value::Null } else { Value::Text(d.word()) }
        }
        fn time(d: &mut Dice) -> Value {
            if d.n(8) == 0 { Value::Null } else { Value::Text(format!("2026-0{}-1{} 10:00:0{}.123 +00:00", 1 + d.n(9), d.n(10), d.n(10))) }
        }
        fn deleted(d: &mut Dice) -> Value {
            Value::Integer((d.n(8) == 0) as i64)
        }
        for table in ["djmdArtist", "djmdAlbum", "djmdGenre", "djmdLabel"] {
            for n in 0..6 {
                add(table, vec![("ID", own(n)), ("Name", word(&mut d)), ("rb_local_deleted", deleted(&mut d))]);
            }
        }
        for (n, name) in ["8A", "Am", " F#m ", "", "D"].into_iter().enumerate() {
            add("djmdKey", vec![("ID", own(n as i64)), ("ScaleName", Value::Text(name.into())), ("rb_local_deleted", deleted(&mut d))]);
        }
        for n in 0..25 {
            let file = ["a.mp3", "b.FLAC", "ü c.wav", "gone.mp3"][d.n(4) as usize];
            let analysis = ["/PIONEER/ANLZ0000.DAT", "/PIONEER/none.DAT", ""][d.n(3) as usize];
            let mut row = vec![
                ("ID", own(n)),
                ("FolderPath", Value::Text(dir.path().join(file).to_string_lossy().into())),
                ("ImagePath", Value::Text(["/PIONEER/art.jpg", "/PIONEER/none.jpg", ""][d.n(3) as usize].into())),
                ("AnalysisDataPath", Value::Text(analysis.into())),
                ("updated_at", time(&mut d)),
                ("AnalysisUpdated", if d.n(2) == 0 { num(d.n(9)) } else { Value::Null }),
                ("HotCueAutoLoad", [Value::Null, Value::Text("on".into()), Value::Text("off".into())][d.n(3) as usize].clone()),
                ("rb_local_deleted", deleted(&mut d)),
                ("FileSize", num(d.n(9_000_000_000))),
                ("BPM", if d.n(5) == 0 { Value::Null } else { num(d.n(20_000)) }),
                ("ColorID", if d.n(3) == 0 { Value::Null } else { Value::Text((d.n(12) - 1).to_string()) }),
            ];
            row.extend(["ArtistID", "AlbumID", "GenreID", "LabelID", "RemixerID", "OrgArtistID", "ComposerID", "KeyID"].map(|k| (k, id(&mut d, 7))));
            row.extend(["Title", "Commnt", "ReleaseDate", "StockDate", "DateCreated"].map(|k| (k, word(&mut d))));
            row.extend(["ReleaseYear", "TrackNo", "DiscNo", "Length", "SampleRate", "BitRate", "BitDepth", "Rating", "DJPlayCount"].map(|k| (k, if d.n(5) == 0 { Value::Null } else { num(d.n(9)) })));
            if lyricist {
                row.push(("Lyricist", word(&mut d)));
            }
            add("djmdContent", row);
        }
        for n in 0..120 {
            let start = d.n(40) * 500 - 500;
            add("djmdCue", vec![
                ("ID", own(n)),
                ("ContentID", id(&mut d, 27)),
                ("InMsec", num(start)),
                ("OutMsec", num(if d.n(2) == 0 { -1 } else { d.n(40) * 500 })),
                ("Kind", num(d.n(20))),
                ("Color", num(d.n(70) - 2)),
                ("ActiveLoop", if d.n(3) == 0 { Value::Null } else { num(d.n(3)) }),
                ("Comment", word(&mut d)),
                ("updated_at", time(&mut d)),
                ("rb_local_deleted", deleted(&mut d)),
            ]);
        }
        // Tags, playlists and histories: what is in something that is not there, or not a folder, is not shown.
        for (table, members, count) in [("djmdMyTag", "djmdSongMyTag", 14), ("djmdPlaylist", "djmdSongPlaylist", 14), ("djmdHistory", "djmdSongHistory", 8)] {
            if table == "djmdHistory" && !histories {
                continue;
            }
            for n in 0..count {
                let parent = if d.n(3) == 0 { Value::Text("root".into()) } else { own(d.n(count)) };
                let mut row = vec![("ID", own(n)), ("Seq", num(d.n(6))), ("Name", word(&mut d)), ("Attribute", num(d.n(3))), ("ParentID", parent), ("rb_local_deleted", deleted(&mut d))];
                if table == "djmdPlaylist" && d.n(3) == 0 {
                    let (what, value) = [("genre", "House"), ("myTag", "-1294967293"), ("key", "3000000001"), ("other", "1")][d.n(4) as usize];
                    let (what, op) = (what, if what == "key" { 1 } else { 8 });
                    row.push(("SmartList", Value::Text(format!("<NODE Id=\"1\" LogicalOperator=\"1\" AutomaticUpdate=\"1\"><CONDITION PropertyName=\"{what}\" Operator=\"{op}\" ValueUnit=\"\" ValueLeft=\"{value}\" ValueRight=\"\"/></NODE>"))));
                }
                add(table, row);
            }
            for n in 0..90 {
                let list = if table == "djmdMyTag" { "MyTagID" } else if table == "djmdPlaylist" { "PlaylistID" } else { "HistoryID" };
                let mut row = vec![("ID", own(n)), (list, id(&mut d, count)), ("ContentID", id(&mut d, 27)), ("rb_local_deleted", deleted(&mut d))];
                if table != "djmdMyTag" {
                    row.push(("TrackNo", if d.n(6) == 0 { Value::Null } else { num(d.n(12)) }));
                }
                add(members, row);
            }
        }
        // rekordbox is still open, or not.
        let open = (d.n(2) == 0).then_some(c);
        assert_eq!(from.join("master.db-wal").exists(), open.is_some());
        let p = snapshot(&from, &dir.path().join("copy")).unwrap();
        let old = old_read(&File::rekordbox(&p).unwrap(), &share).unwrap();
        let new = read_library(&Rekordbox::open(&p).unwrap(), &share).unwrap();
        assert_eq!(all(&new), all(&old), "library {round}");
        for (n, more) in [old.tracks.len(), old.playlists.len(), old.histories.len(), old.tag_categories.len()].into_iter().enumerate() {
            seen[n] += more;
        }
        smart += all(&old).matches("SmartRule").count();
        tagged += old.tracks.iter().filter(|t| !t.tags.is_empty()).count();
    }
    assert!(seen.iter().all(|n| *n > 40) && smart > 5 && tagged > 100, "{seen:?} {smart} {tagged}");
}

/// How a rule was translated before.
fn old_translate(xml: &str, tag_of: &HashMap<String, (String, String)>, keys: &HashMap<String, String>) -> Option<crate::smart::SmartRule> {
    use crate::smart::{Condition, Field, Op, SmartRule};
    use crate::c_xml::{Elements, Event};
    let mut rule = SmartRule { match_all: true, conditions: vec![], auto_update: true };
    let mut saw_node = false;
    for event in Elements::of(xml) {
        let (Event::Open(name, a) | Event::Empty(name, a)) = event.ok()? else { continue };
        let get = |k: &str| a.iter().find(|a| a.0 == k).map(|a| a.1.clone()).unwrap_or_default();
        match name.as_str() {
            "NODE" => {
                saw_node = true;
                rule.match_all = get("LogicalOperator") != "2";
                rule.auto_update = get("AutomaticUpdate") != "0";
            }
            "CONDITION" => {
                let field = match get("PropertyName").as_str() {
                    "artist" => Field::Artist,
                    "album" => Field::Album,
                    "albumArtist" => Field::AlbumArtist,
                    "originalArtist" => Field::OriginalArtist,
                    "bpm" => Field::Bpm,
                    // rekordbox's "grouping" property is the track colour (ColorID).
                    "grouping" => Field::Color,
                    "comments" => Field::Comments,
                    "producer" => Field::Composer,
                    "stockDate" => Field::DateAdded,
                    "counter" => Field::PlayCount,
                    "fileName" => Field::FileName,
                    "genre" => Field::Genre,
                    "key" => Field::Key,
                    "label" => Field::Label,
                    "mixName" => Field::MixName,
                    "myTag" => Field::MyTag,
                    "rating" => Field::Rating,
                    "dateReleased" => Field::ReleaseDate,
                    "remixedBy" => Field::Remixer,
                    "duration" => Field::Time,
                    "name" => Field::Title,
                    "year" => Field::Year,
                    _ => return None,
                };
                let op = match get("Operator").trim().parse::<u8>().ok()? {
                    1 => Op::Is,
                    2 => Op::IsNot,
                    3 => Op::Greater,
                    4 => Op::Less,
                    5 => Op::InRange,
                    6 => Op::InLast,
                    7 => Op::NotInLast,
                    8 => Op::Contains,
                    9 => Op::NotContains,
                    10 => Op::StartsWith,
                    11 => Op::EndsWith,
                    _ => return None,
                };
                if !Op::for_type(field.ftype()).contains(&op) {
                    return None;
                }
                let (mut value, mut value2) = (get("ValueLeft"), get("ValueRight"));
                match field {
                    Field::MyTag => {
                        // Tag IDs above 2^31 are stored sign-shifted.
                        let id = value.trim().parse::<i64>().ok()?;
                        let id = if id < 0 { id + (1i64 << 32) } else { id };
                        let (c, t) = tag_of.get(&id.to_string())?;
                        value = tag_placeholder(c, t);
                    }
                    Field::Key => {
                        if let Some(name) = keys.get(value.trim()) {
                            value = name.clone();
                        }
                        if crate::model::parse_key(&value) < 0 {
                            return None;
                        }
                    }
                    Field::Bpm => {
                        // Stored as BPM, or ×100 like djmdContent.
                        for v in [&mut value, &mut value2] {
                            if let Ok(x) = v.trim().parse::<f64>() {
                                if x > 1000.0 {
                                    *v = format!("{}", x / 100.0);
                                }
                            }
                        }
                    }
                    _ => {}
                }
                rule.conditions.push(Condition { field, op, value, value2, months: get("ValueUnit") == "month" });
            }
            _ => {}
        }
    }
    (saw_node && !rule.conditions.is_empty()).then_some(rule)
}

#[test]
fn rules_are_translated_as_before() {
    let mut d = Dice(0x1234567);
    let tags = HashMap::from([("7".to_string(), ("Mood".to_string(), "Lïght".to_string())), ("3937219461".to_string(), ("".to_string(), "Dark".to_string()))]);
    let keys = HashMap::from([("5".to_string(), "Am".to_string()), ("6".to_string(), "?".to_string()), ("7".to_string(), " 8b ".to_string())]);
    const PROPERTIES: [&str; 25] = [
        "artist", "album", "albumArtist", "originalArtist", "bpm", "grouping", "comments", "producer", "stockDate", "counter", "fileName", "genre", "key", "label", "mixName", "myTag", "rating", "dateReleased", "remixedBy", "duration", "name", "year", "key", "myTag", "dateCreated",
    ];
    const VALUES: [&str; 34] = [
        "", "5", "6", "7", " 7 ", "+7", "-357747835", "-1", "12000", "12345", "1000", "1000.5", " 17400 ", "99999.9", "128.00", "Am", "F#m", "H", "13A", "012A", "0A", "12d", "4m", "8", "Ebmaj", "x &amp; y", "&#233; 日本", "a\"", "2026-11-01", "1e3", "12x", "1e4", "nan", "-12000",
    ];
    let (mut some, mut none) = (0, 0);
    for i in 0..40_000 {
        let conditions: String = (0..d.n(3))
            .map(|_| {
                let p = PROPERTIES[d.n(25) as usize];
                let unit = ["", "month", "day"][d.n(3) as usize];
                let (l, r) = (VALUES[d.n(34) as usize], VALUES[d.n(34) as usize]);
                format!("<CONDITION PropertyName='{p}' Operator='{}' ValueUnit='{unit}' ValueLeft='{l}' ValueRight='{r}'/>", d.n(13))
            })
            .collect();
        let xml = format!("<NODE Id='1' LogicalOperator='{}' AutomaticUpdate='{}'>{conditions}</NODE>", d.n(4), d.n(2));
        let (new, old) = (translate_smartlist(&xml, &tags, &keys), old_translate(&xml, &tags, &keys));
        assert_eq!(format!("{new:?}"), format!("{old:?}"), "rule {i}: {xml}");
        *if new.is_some() { &mut some } else { &mut none } += 1;
    }
    assert!(some > 2000 && none > 2000, "{some} {none}");
}
