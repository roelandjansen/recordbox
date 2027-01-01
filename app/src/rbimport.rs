//! Reading the user's existing rekordbox library (master.db).
//!
//! rekordbox's own files are never opened by a database engine and never written. On every
//! launch the database and its write-ahead log are copied into Recordbox's data folder (and the
//! copy is checked against the source so a write by a running rekordbox mid-copy is detected and
//! retried). Only that copy is opened, read-only, and synced into Recordbox's own library.

use crate::db::Db;
use crate::db::c_rekordbox::{copy_library, Kind, Node, Rekordbox};
use crate::importer::{XmlNode, XmlTrack};
use crate::model::*;
use anyhow::Result;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Where rekordbox keeps its library on this machine, if it is installed.
pub fn library_dir() -> Option<PathBuf> {
    let d = dirs::data_dir()?.join("Pioneer/rekordbox");
    d.join("master.db").is_file().then_some(d)
}

/// Copy master.db and its -wal into `dest_dir`. The copy is only accepted when the source's
/// size and modification time were the same before and after copying (rekordbox may be running
/// and writing). Retries a few times. Returns the path of the copied master.db.
pub fn snapshot(src_dir: &Path, dest_dir: &Path) -> Result<PathBuf> {
    std::fs::create_dir_all(dest_dir)?;
    copy_library(src_dir, dest_dir)?;
    Ok(dest_dir.join("master.db"))
}

/// One rekordbox track as Recordbox needs it, plus what is used to notice later changes.
pub struct RbTrack {
    pub rb_id: String,
    /// Changes whenever rekordbox changes the track, its cues or its My Tags.
    pub fingerprint: String,
    pub xt: XmlTrack,
    /// (category, tag) My Tag assignments.
    pub tags: Vec<(String, String)>,
    /// rekordbox's own analysis files for this track, without extension (".../ANLZ0000").
    pub anlz_base: Option<std::path::PathBuf>,
}

pub struct RbLibrary {
    pub tracks: Vec<RbTrack>,
    /// Playlist tree; `track_keys` are rekordbox content IDs in playlist order.
    pub playlists: Vec<XmlNode>,
    /// My Tag categories in rekordbox's order, each with its tags.
    pub tag_categories: Vec<(String, Vec<String>)>,
    /// Tracks without a local file (streaming services or moved files).
    pub not_local: usize,
    /// Intelligent playlists that use a condition Recordbox has no equivalent for (not copied).
    pub smart_lists: usize,
    /// Play histories (rekordbox's Histories tree); `track_keys` are content IDs.
    pub histories: Vec<XmlNode>,
}

/// The tag placeholder a translated My Tag condition carries until the sync knows Recordbox's
/// tag ids.
pub fn tag_placeholder(cat: &str, tag: &str) -> String {
    format!("\u{1}{cat}\u{1f}{tag}")
}

/// Translate a rekordbox intelligent playlist (djmdPlaylist.SmartList XML: a NODE with
/// LogicalOperator 1 = all / 2 = any and CONDITION children). None when a condition has no
/// Recordbox equivalent, since dropping it would change what the list matches.
pub fn translate_smartlist(xml: &str, tag_of: &HashMap<String, (String, String)>, keys: &HashMap<String, String>) -> Option<crate::smart::SmartRule> {
    use crate::smart::{Condition, Field, Op, SmartRule};
    use quick_xml::events::Event;
    let mut reader = quick_xml::Reader::from_str(xml);
    let mut rule = SmartRule { match_all: true, conditions: vec![], auto_update: true };
    let mut saw_node = false;
    loop {
        let ev = reader.read_event().ok()?;
        let e = match &ev {
            Event::Start(e) | Event::Empty(e) => e.clone(),
            Event::Eof => break,
            _ => continue,
        };
        let mut a: HashMap<String, String> = HashMap::new();
        for at in e.attributes().flatten() {
            a.insert(String::from_utf8_lossy(at.key.as_ref()).to_string(), at.unescape_value().map(|v| v.to_string()).unwrap_or_default());
        }
        let get = |k: &str| a.get(k).cloned().unwrap_or_default();
        match e.name().as_ref() {
            b"NODE" => {
                saw_node = true;
                rule.match_all = get("LogicalOperator") != "2";
                rule.auto_update = get("AutomaticUpdate") != "0";
            }
            b"CONDITION" => {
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

pub use crate::export::beat_grid::read as read_pqtz_grid;

/// Read everything Recordbox imports from a snapshot.
/// `share_dir` is rekordbox's "share" folder, where its analysis files and artwork live.
pub fn read_library(c: &Rekordbox, share_dir: &Path) -> Result<RbLibrary> {
    // Cues per track, with their newest change time for the fingerprint.
    let mut cues: HashMap<String, (Vec<Cue>, String)> = HashMap::new();
    for (track, cue, changed) in c.cues()? {
        let e = cues.entry(track).or_default();
        e.0.push(cue);
        if changed > e.1 {
            e.1 = changed;
        }
    }

    // My Tag: categories are those at the top.
    let (top, tags): (Vec<_>, Vec<_>) = c.nodes(Kind::Tags)?.into_iter().partition(|n| n.parent == "root");
    let mut tag_categories: Vec<(String, String, Vec<String>)> = top.into_iter().map(|n| (n.id, n.name, vec![])).collect();
    let mut tag_of: HashMap<String, (String, String)> = HashMap::new();
    for n in tags {
        if let Some(cat) = tag_categories.iter_mut().find(|c| c.0 == n.parent) {
            cat.2.push(n.name.clone());
            tag_of.insert(n.id, (cat.1.clone(), n.name));
        }
    }
    let mut song_tags: HashMap<String, Vec<(String, String)>> = HashMap::new();
    for (tag, track) in c.members(Kind::Tags)? {
        if let Some(t) = tag_of.get(&tag) {
            song_tags.entry(track).or_default().push(t.clone());
        }
    }

    let mut tracks = vec![];
    let mut not_local = 0;
    for r in c.tracks()? {
        let mut t = r.track;
        if !Path::new(&t.path).is_file() {
            not_local += 1;
            continue;
        }
        let shared = |p: &str| (!p.is_empty()).then(|| share_dir.join(p.trim_start_matches('/')));
        t.file_type = Path::new(&t.path).extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        t.artwork = shared(&r.image).filter(|p| p.is_file()).map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
        let anlz = shared(&r.analysis);
        let grid = anlz.as_ref().and_then(|p| read_pqtz_grid(p));
        let anlz_base = anlz.map(|p| p.with_extension("")).filter(|p| p.with_extension("DAT").is_file());
        let tags = song_tags.remove(&r.id).unwrap_or_default();
        let mut tag_names: Vec<String> = tags.iter().map(|(c, t)| format!("{c}/{t}")).collect();
        tag_names.sort();
        let (cues, cues_changed) = cues.remove(&r.id).unwrap_or_default();
        let fingerprint = format!("{}|{cues_changed}|{}|{}", r.changed, r.analysis_changed, tag_names.join(","));
        let xt = XmlTrack { xml_id: r.id.clone(), track: t, grid, cues, extra: Default::default() };
        tracks.push(RbTrack { rb_id: r.id, fingerprint, xt, tags, anlz_base });
    }

    let keys = c.nodes(Kind::Keys)?.into_iter().map(|n| (n.id, n.name)).collect();
    let mut smart_lists = 0;
    let mut smart = |xml: &str| {
        let rule = translate_smartlist(xml, &tag_of, &keys);
        smart_lists += rule.is_none() as usize;
        rule
    };
    let playlists = tree(c, Kind::Playlists, &mut smart)?;
    // Histories: the same tree shape (year and month folders, one list per day).
    let histories = tree(c, Kind::Histories, &mut smart)?;
    Ok(RbLibrary { tracks, playlists, tag_categories: tag_categories.into_iter().map(|(_, n, t)| (n, t)).collect(), not_local, smart_lists, histories })
}

/// The playlists or histories. An intelligent one for which `smart` gives no rule is left out.
fn tree(c: &Rekordbox, kind: Kind, smart: &mut dyn FnMut(&str) -> Option<crate::smart::SmartRule>) -> Result<Vec<XmlNode>> {
    fn build(parent: &str, inside: &mut HashMap<String, Vec<Node>>, members: &mut HashMap<String, Vec<String>>, smart: &mut dyn FnMut(&str) -> Option<crate::smart::SmartRule>) -> Vec<XmlNode> {
        let mut out = vec![];
        for n in inside.remove(parent).unwrap_or_default() {
            let rule = if n.smart.is_empty() { None } else { smart(&n.smart) };
            if rule.is_none() && !n.smart.is_empty() {
                continue;
            }
            let track_keys = members.remove(&n.id).unwrap_or_default();
            let children = if n.folder { build(&n.id, inside, members, smart) } else { vec![] };
            out.push(XmlNode { name: n.name, folder: n.folder, children, track_keys, by_location: false, smart: rule });
        }
        out
    }
    let mut inside: HashMap<String, Vec<Node>> = HashMap::new();
    for n in c.nodes(kind)? {
        inside.entry(n.parent.clone()).or_default().push(n);
    }
    let mut members: HashMap<String, Vec<String>> = HashMap::new();
    for (list, track) in c.members(kind)? {
        members.entry(list).or_default().push(track);
    }
    Ok(build("root", &mut inside, &mut members, smart))
}

/// Makes the folder "rekordbox" with the playlists and histories again, in the place of the one of the last sync.
/// `idmap` gives the tracks of Recordbox, and `tag_id` its tags. The caller undoes it when it fails.
pub fn mirror_lists(db: &Db, playlists: &[XmlNode], histories: &[XmlNode], idmap: &HashMap<String, i64>, tag_id: &HashMap<(String, String), i64>) -> Result<()> {
    fn add(db: &Db, parent: i64, nodes: &[XmlNode], idmap: &HashMap<String, i64>, tag_id: &HashMap<(String, String), i64>) -> Result<()> {
        for n in nodes {
            if n.folder {
                let id = db.create_node(parent, &n.name, NodeKind::Folder, None)?;
                add(db, id, &n.children, idmap, tag_id)?;
            } else if let Some(rule) = &n.smart {
                // Intelligent playlist: My Tag conditions name their tag until now.
                let mut rule = rule.clone();
                let mut ok = true;
                for c in rule.conditions.iter_mut().filter(|c| c.field == crate::smart::Field::MyTag) {
                    let found = c.value.strip_prefix('\u{1}').and_then(|v| v.split_once('\u{1f}')).and_then(|(cat, t)| tag_id.get(&(cat.to_string(), t.to_string())));
                    match found {
                        Some(id) => c.value = id.to_string(),
                        None => ok = false,
                    }
                }
                if ok {
                    db.create_node(parent, &n.name, NodeKind::Smart, Some(&rule))?;
                }
            } else {
                let id = db.create_node(parent, &n.name, NodeKind::Playlist, None)?;
                let tracks: Vec<i64> = n.track_keys.iter().filter_map(|k| idmap.get(k).copied()).collect();
                db.set_playlist_tracks(id, &tracks)?;
            }
        }
        Ok(())
    }
    if let Some(old) = db.setting("rb_folder_id").and_then(|s| s.parse::<i64>().ok()) {
        if db.playlists()?.iter().any(|n| n.id == old) {
            db.delete_node(old)?;
        }
    }
    if playlists.is_empty() && histories.is_empty() {
        return Ok(());
    }
    let root = db.create_node(0, "rekordbox", NodeKind::Folder, None)?;
    db.save_setting("rb_folder_id", &root.to_string())?;
    add(db, root, playlists, idmap, tag_id)?;
    if !histories.is_empty() {
        let h = db.create_node(root, "Histories", NodeKind::Folder, None)?;
        add(db, h, histories, idmap, tag_id)?;
    }
    Ok(())
}

/// Snapshot the installed rekordbox library into `dest_dir` and read it.
pub fn load_installed(dest_dir: &Path) -> Result<Option<RbLibrary>> {
    let Some(src) = library_dir() else { return Ok(None) };
    let db = snapshot(&src, dest_dir)?;
    let c = Rekordbox::open(&db)?;
    Ok(Some(read_library(&c, &src.join("share"))?))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads the real library on this machine, if present (copy only). Run with --ignored.
    #[test]
    #[ignore]
    fn reads_local_library_snapshot() {
        let Some(src) = library_dir() else { return };
        let dest = std::env::temp_dir().join(format!("recordbox_rb_snapshot_{}", std::process::id()));
        let stamp = || std::fs::metadata(src.join("master.db")).map(|m| (m.len(), m.modified().unwrap())).unwrap();
        let before = stamp();
        let db = snapshot(&src, &dest).unwrap();
        let c = Rekordbox::open(&db).unwrap();
        for t in ["djmdContent", "djmdPlaylist", "djmdSongPlaylist", "djmdCue", "djmdMyTag"] {
            let n: i64 = c.conn().query_row(&format!("SELECT count(*) FROM {t} WHERE rb_local_deleted = 0"), [], |r| r.get(0)).unwrap();
            println!("{t}: {n}");
        }
        let lib = read_library(&c, &src.join("share")).unwrap();
        for t in lib.tracks.iter().take(6) {
            println!("key {:?} -> {} :: {}", t.xt.track.key_text, t.xt.track.key, t.xt.track.title);
        }
        let with_grid = lib.tracks.iter().filter(|t| t.xt.grid.is_some()).count();
        let hot = lib.tracks.iter().map(|t| t.xt.cues.iter().filter(|c| c.kind == CueKind::Hot).count()).sum::<usize>();
        println!("local tracks {}, not local {}, with grid {}, hot cues {}, playlists {}, smart {}, tag categories {}", lib.tracks.len(), lib.not_local, with_grid, hot, lib.playlists.len(), lib.smart_lists, lib.tag_categories.len());
        fn walk(n: &[XmlNode], d: usize) {
            for x in n {
                println!("{}history node {:?} folder={} tracks={}", "  ".repeat(d), x.name, x.folder, x.track_keys.len());
                walk(&x.children, d + 1);
            }
        }
        walk(&lib.histories, 0);
        assert_eq!(before, stamp(), "the original must not change");
        let mut st = c.conn().prepare("SELECT Name, SmartList FROM djmdPlaylist WHERE rb_local_deleted=0 AND SmartList IS NOT NULL AND SmartList != ''").unwrap();
        for r in st.query_map([], |r| Ok(format!("{} => {}", r.get::<_, String>(0)?, r.get::<_, String>(1)?))).unwrap().flatten() {
            println!("smartlist: {r}");
        }
        for t in ["djmdHistory", "djmdSongHistory"] {
            if let Ok(mut st) = c.conn().prepare(&format!("PRAGMA table_info({t})")) {
                let cols: Vec<String> = st.query_map([], |r| r.get::<_, String>(1)).unwrap().flatten().collect();
                let n: i64 = c.conn().query_row(&format!("SELECT count(*) FROM {t}"), [], |r| r.get(0)).unwrap_or(-1);
                println!("{t} ({n} rows): {}", cols.join(","));
            }
        }
        if let Ok(mut st) = c.conn().prepare("SELECT ID, Seq, Name, Attribute, ParentID, DateCreated FROM djmdHistory WHERE rb_local_deleted=0 LIMIT 10") {
            for r in st.query_map([], |r| Ok((0..6).map(|i| r.get::<_, rusqlite::types::Value>(i).map(|v| format!("{v:?}")).unwrap_or_default()).collect::<Vec<_>>().join(" | "))).unwrap().flatten() {
                println!("history: {r}");
            }
        }
        let _ = std::fs::remove_dir_all(&dest);
    }
}

#[cfg(test)]
mod mirror_tests {
    use super::*;

    #[test]
    fn mirrors_the_lists_of_rekordbox() {
        let db = Db::open(Path::new(":memory:")).unwrap();
        let track = db.insert_track(&Track { path: "/a.mp3".into(), ..Default::default() }).unwrap();
        let tag = db.add_mytag(0, "Mood").and_then(|c| db.add_mytag(c, "Dark")).unwrap();
        let idmap = HashMap::from([("30".to_string(), track)]);
        let tags = HashMap::from([(("Mood".to_string(), "Dark".to_string()), tag)]);
        let node = |name: &str, folder, children, keys: &[&str], smart| XmlNode { name: name.into(), folder, children, track_keys: keys.iter().map(|k| k.to_string()).collect(), by_location: false, smart };
        let rule = |t: &str| {
            let xml = r#"<NODE Id="1" LogicalOperator="1" AutomaticUpdate="1"><CONDITION PropertyName="myTag" Operator="8" ValueUnit="" ValueLeft="9" ValueRight=""/></NODE>"#;
            translate_smartlist(xml, &HashMap::from([("9".to_string(), ("Mood".to_string(), t.to_string()))]), &HashMap::new())
        };
        // (The same track can be in a playlist twice; what was not imported is left out.)
        let lists = [node("F", true, vec![node("P", false, vec![], &["30", "31", "30"], None)], &[], None), node("S", false, vec![], &[], rule("Dark")), node("T", false, vec![], &[], rule("other"))];
        let days = [node("2026", false, vec![], &["30"], None)];
        let own = db.create_node(0, "Mine", NodeKind::Folder, None).unwrap();
        let show = || {
            let all = db.playlists().unwrap();
            let name = |id| all.iter().find(|n| n.id == id).map_or("", |n| n.name.as_str());
            let mut v: Vec<_> = all.iter().map(|n| format!("{}/{} {} {}", name(n.parent), n.name, db.playlist_tracks(n.id).unwrap().len(), n.smart.as_ref().map_or("", |r| r.conditions[0].value.as_str()))).collect();
            v.sort();
            v
        };
        let want = vec!["/Mine 0 ".to_string(), "/rekordbox 0 ".into(), "F/P 2 ".into(), "Histories/2026 1 ".into(), "rekordbox/F 0 ".into(), "rekordbox/Histories 0 ".into(), format!("rekordbox/S 0 {tag}")];
        // The second time it takes the place of the first.
        for _ in 0..2 {
            mirror_lists(&db, &lists, &days, &idmap, &tags).unwrap();
            assert_eq!(show(), want);
        }
        // Each failure is told, and then nothing changes.
        for what in ["playlists WHEN NEW.name='F'", "playlists WHEN NEW.name='Histories'", "playlist_tracks", "playlists WHEN NEW.name='S'"] {
            db.conn.execute_batch(&format!("CREATE TRIGGER no BEFORE INSERT ON {what} BEGIN SELECT RAISE(ABORT, 'forced'); END")).unwrap();
            let e = db.together(|| mirror_lists(&db, &lists, &days, &idmap, &tags)).unwrap_err();
            assert!(e.to_string().contains("forced"), "{e}");
            assert_eq!(show(), want);
            db.conn.execute_batch("DROP TRIGGER no").unwrap();
        }
        mirror_lists(&db, &[], &[], &idmap, &tags).unwrap();
        assert_eq!(show(), want[..1]);
        assert!(own > 0);
    }
}

#[cfg(test)]
mod smartlist_tests {
    use super::*;
    use crate::smart::{Field, Op};

    #[test]
    fn translates_rekordbox_smartlists() {
        let tags = HashMap::from([("3937219461".to_string(), ("Mood".to_string(), "Dark".to_string()))]);
        let keys = HashMap::from([("5".to_string(), "Am".to_string())]);
        let xml = r#"<NODE Id="-12345" LogicalOperator="2" AutomaticUpdate="1"><CONDITION PropertyName="genre" Operator="8" ValueUnit="" ValueLeft="Techno &amp; House" ValueRight=""/><CONDITION PropertyName="bpm" Operator="5" ValueUnit="" ValueLeft="12000" ValueRight="128"/><CONDITION PropertyName="myTag" Operator="8" ValueUnit="" ValueLeft="-357747835" ValueRight=""/><CONDITION PropertyName="stockDate" Operator="6" ValueUnit="month" ValueLeft="3" ValueRight=""/><CONDITION PropertyName="key" Operator="1" ValueUnit="" ValueLeft="5" ValueRight=""/><CONDITION PropertyName="grouping" Operator="1" ValueUnit="" ValueLeft="2" ValueRight=""/></NODE>"#;
        let r = translate_smartlist(xml, &tags, &keys).unwrap();
        assert!(!r.match_all);
        assert_eq!(r.conditions.len(), 6);
        assert_eq!((r.conditions[0].field, r.conditions[0].op, r.conditions[0].value.as_str()), (Field::Genre, Op::Contains, "Techno & House"));
        assert_eq!((r.conditions[1].value.as_str(), r.conditions[1].value2.as_str()), ("120", "128"));
        assert_eq!(r.conditions[2].value, tag_placeholder("Mood", "Dark"));
        assert!(r.conditions[3].months && r.conditions[3].op == Op::InLast);
        assert_eq!(r.conditions[4].value, "Am");
        assert_eq!(r.conditions[5].field, Field::Color);
        // A condition with no equivalent keeps the whole list out.
        let odd = r#"<NODE Id="1" LogicalOperator="1" AutomaticUpdate="1"><CONDITION PropertyName="dateCreated" Operator="6" ValueUnit="day" ValueLeft="7" ValueRight=""/></NODE>"#;
        assert!(translate_smartlist(odd, &tags, &keys).is_none());
    }
}

#[cfg(test)]
mod schema_dump {
    #[test]
    #[ignore]
    fn dump_columns() {
        let Some(src) = super::library_dir() else { return };
        let dest = std::env::temp_dir().join(format!("recordbox_rb_schema_{}", std::process::id()));
        let c = super::Rekordbox::open(&super::snapshot(&src, &dest).unwrap()).unwrap();
        for t in ["djmdContent", "djmdCue", "djmdPlaylist", "djmdSongPlaylist", "djmdKey", "djmdArtist", "djmdAlbum", "djmdGenre", "djmdLabel", "djmdColor", "djmdMyTag", "djmdSongMyTag"] {
            let mut st = c.conn().prepare(&format!("PRAGMA table_info({t})")).unwrap();
            let cols: Vec<String> = st.query_map([], |r| r.get::<_, String>(1)).unwrap().flatten().collect();
            println!("{t}: {}", cols.join(","));
        }
        let mut st = c.conn().prepare("SELECT Kind, count(*), min(InMsec), max(OutMsec), min(Color), max(Color), min(ColorTableIndex), max(ColorTableIndex), sum(ActiveLoop) FROM djmdCue WHERE rb_local_deleted=0 GROUP BY Kind").unwrap();
        for r in st.query_map([], |r| Ok((0..9).map(|i| r.get::<_, rusqlite::types::Value>(i).map(|v| format!("{v:?}")).unwrap_or_default()).collect::<Vec<_>>().join(" "))).unwrap().flatten() {
            println!("cue kind: {r}");
        }
        let mut st = c.conn().prepare("SELECT ScaleName FROM djmdKey LIMIT 30").unwrap();
        println!("keys: {:?}", st.query_map([], |r| r.get::<_, String>(0)).unwrap().flatten().collect::<Vec<_>>());
        let mut st = c.conn().prepare("SELECT AnalysisDataPath, FolderPath, FileType, Rating, ColorID, DJPlayCount, BPM FROM djmdContent LIMIT 2").unwrap();
        for r in st.query_map([], |r| Ok((0..7).map(|i| r.get::<_, rusqlite::types::Value>(i).map(|v| format!("{v:?}")).unwrap_or_default()).collect::<Vec<_>>().join(" | "))).unwrap().flatten() {
            println!("content sample: {r}");
        }
        let mut st = c.conn().prepare("SELECT ID, Seq, Name, Attribute, ParentID, SmartList IS NOT NULL AND SmartList != '' FROM djmdPlaylist WHERE rb_local_deleted=0").unwrap();
        for r in st.query_map([], |r| Ok((0..6).map(|i| r.get::<_, rusqlite::types::Value>(i).map(|v| format!("{v:?}")).unwrap_or_default()).collect::<Vec<_>>().join(" | "))).unwrap().flatten() {
            println!("playlist: {r}");
        }
        let mut st = c.conn().prepare("SELECT Name, SmartList FROM djmdPlaylist WHERE rb_local_deleted=0 AND SmartList IS NOT NULL AND SmartList != ''").unwrap();
        for r in st.query_map([], |r| Ok(format!("{} => {}", r.get::<_, String>(0)?, r.get::<_, String>(1)?))).unwrap().flatten() {
            println!("smartlist: {r}");
        }
        for t in ["djmdHistory", "djmdSongHistory"] {
            if let Ok(mut st) = c.conn().prepare(&format!("PRAGMA table_info({t})")) {
                let cols: Vec<String> = st.query_map([], |r| r.get::<_, String>(1)).unwrap().flatten().collect();
                let n: i64 = c.conn().query_row(&format!("SELECT count(*) FROM {t}"), [], |r| r.get(0)).unwrap_or(-1);
                println!("{t} ({n} rows): {}", cols.join(","));
            }
        }
        if let Ok(mut st) = c.conn().prepare("SELECT ID, Seq, Name, Attribute, ParentID, DateCreated FROM djmdHistory WHERE rb_local_deleted=0 LIMIT 10") {
            for r in st.query_map([], |r| Ok((0..6).map(|i| r.get::<_, rusqlite::types::Value>(i).map(|v| format!("{v:?}")).unwrap_or_default()).collect::<Vec<_>>().join(" | "))).unwrap().flatten() {
                println!("history: {r}");
            }
        }
        let _ = std::fs::remove_dir_all(&dest);
    }
}

#[cfg(test)]
mod onelibrary_probe {
    /// Does the master.db key open a OneLibrary catalog? Run with --ignored.
    #[test]
    #[ignore]
    fn probe_key() {
        let p = std::env::var("PREPDECK_ONELIB").unwrap();
        let c = rusqlite::Connection::open_with_flags(&p, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let key = std::env::var("PREPDECK_ONELIB_KEY_FILE").ok().map(|f| std::fs::read_to_string(f).unwrap()).unwrap_or_else(|| crate::db::c_file::REKORDBOX_KEY.to_string());
        c.pragma_update(None, "key", key.trim()).unwrap();
        match c.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0)) {
            Ok(n) => {
                println!("opened: {n} objects");
                let mut st = c.prepare("SELECT name FROM sqlite_master WHERE type='table'").unwrap();
                println!("{:?}", st.query_map([], |r| r.get::<_, String>(0)).unwrap().flatten().collect::<Vec<_>>());
                if let Ok(out) = std::env::var("PREPDECK_ONELIB_DDL") { let out = out.as_str();
                    let mut st = c.prepare("SELECT type, name, sql FROM sqlite_master WHERE sql IS NOT NULL ORDER BY rowid").unwrap();
                    let ddl: Vec<String> = st.query_map([], |r| Ok(format!("-- {} {}\n{};", r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?))).unwrap().flatten().collect();
                    std::fs::write(out, ddl.join("\n\n")).unwrap();
                    let mut rows = String::new();
                    for t in ["menuItem", "category", "sort", "property", "color", "key", "myTag", "image"] {
                        let mut st = c.prepare(&format!("SELECT * FROM {t}")).unwrap();
                        let n = st.column_count();
                        for r in st.query_map([], |r| Ok((0..n).map(|i| format!("{:?}", r.get::<_, rusqlite::types::Value>(i).unwrap())).collect::<Vec<_>>().join(", "))).unwrap().flatten() {
                            rows.push_str(&format!("{t}: {r}\n"));
                        }
                    }
                    std::fs::write(format!("{out}.rows"), rows).unwrap();
                    for pr in ["journal_mode", "page_size", "cipher_version", "kdf_iter", "cipher_page_size", "cipher_hmac_algorithm", "cipher_kdf_algorithm", "user_version", "encoding"] {
                        println!("{pr}: {:?}", c.query_row(&format!("PRAGMA {pr}"), [], |r| r.get::<_, rusqlite::types::Value>(0)));
                    }
                }
                println!("property: {:?}", c.query_row("SELECT deviceName, dbVersion, numberOfContents, createdDate FROM property", [], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?, r.get::<_, String>(3)?))));
            }
            Err(e) => println!("not opened: {e}"),
        }
    }
}

#[cfg(test)]
mod cue_origin_probe {
    /// When were the user's cues created relative to the track's analysis? Run with --ignored.
    #[test]
    #[ignore]
    fn cue_creation_times() {
        let Some(src) = super::library_dir() else { return };
        let dest = std::env::temp_dir().join(format!("recordbox_cue_origin_{}", std::process::id()));
        let c = super::Rekordbox::open(&super::snapshot(&src, &dest).unwrap()).unwrap();
        let mut st = c.conn().prepare("SELECT k.Kind, k.Comment, k.ColorTableIndex, k.created_at, c.created_at, c.updated_at, c.AnalysisUpdated FROM djmdCue k JOIN djmdContent c ON c.ID = k.ContentID WHERE k.rb_local_deleted = 0 LIMIT 12").unwrap();
        for r in st.query_map([], |r| Ok((0..7).map(|i| r.get::<_, rusqlite::types::Value>(i).map(|v| format!("{v:?}")).unwrap_or_default()).collect::<Vec<_>>().join(" | "))).unwrap().flatten() {
            println!("cue: {r}");
        }
        for q in ["SELECT Analysed, count(*) FROM djmdContent WHERE rb_local_deleted = 0 GROUP BY 1", "SELECT group_concat(name, ' ') FROM pragma_table_info('djmdContent')", "SELECT Analysed, AnalysisDataPath IS NOT NULL, count(*) FROM djmdContent WHERE rb_local_deleted = 0 GROUP BY 1,2", "SELECT DBID FROM djmdProperty", "SELECT ID, MasterDBID, MasterSongID, ContentLink, ModifiedByRBM, SearchStr, DateCreated, StockDate, CueUpdated, AnalysisUpdated, TrackInfoUpdated, DeliveryControl, HotCueAutoLoad, Analysed FROM djmdContent WHERE rb_local_deleted = 0 LIMIT 6"] {
            let mut st = c.conn().prepare(q).unwrap();
            let n = st.column_count();
            for r in st.query_map([], |r| Ok((0..n).map(|i| format!("{:?}", r.get::<_, rusqlite::types::Value>(i).unwrap())).collect::<Vec<_>>().join(" | "))).unwrap().flatten() {
                println!("{q}: {r}");
            }
        }
        let n: i64 = c.conn().query_row("SELECT count(DISTINCT substr(created_at,1,16)) FROM djmdCue WHERE rb_local_deleted = 0", [], |r| r.get(0)).unwrap();
        println!("distinct creation minutes: {n}");
        let _ = std::fs::remove_dir_all(&dest);
    }
}
