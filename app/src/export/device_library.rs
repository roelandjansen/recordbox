//! The library on a drive (tracks, playlists, histories, tags) and its form in export.pdb and
//! exportExt.pdb. Nothing here touches files. c/tests/rustref builds this file too, as the
//! reference for the C version.

use super::pdb::{self, dstr, dstr_ucs2, row_with_strings, Database, TableSpec};
use crate::model::COLOR_NAMES;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DevTrack {
    pub id: u32,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: String,
    pub genre: String,
    pub label: String,
    pub remixer: String,
    pub original_artist: String,
    pub composer: String,
    pub key_name: String,
    pub comment: String,
    pub mix_name: String,
    pub message: String,
    pub lyricist: String,
    pub year: u16,
    pub track_no: u32,
    pub disc_no: u16,
    pub duration: u16,
    pub bpm100: u32,
    pub rating: u8,
    pub color: u8,
    pub bitrate: u32,
    pub sample_rate: u32,
    pub sample_depth: u16,
    pub file_size: u32,
    pub file_type: u16,
    pub file_path: String,
    pub analyze_path: String,
    pub date_added: String,
    pub release_date: String,
    pub analyze_date: String,
    pub artwork_path: String,
    pub play_count: u16,
    pub autoload: bool,
    /// Local source file for tracks this app exported (empty for foreign tracks).
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub tags: Vec<String>,
    /// The row's original fixed header and 21 strings when it was read from a drive, so fields
    /// Recordbox does not manage (ISRC, unknown slots and constants) are written back unchanged.
    #[serde(skip)]
    pub raw_head: Vec<u8>,
    #[serde(skip)]
    pub raw_strings: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DevNode {
    pub id: u32,
    pub parent: u32,
    pub name: String,
    pub folder: bool,
    pub seq: u32,
    pub entries: Vec<u32>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DevHistory {
    pub id: u32,
    pub name: String,
    pub entries: Vec<u32>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DeviceLibrary {
    pub tracks: BTreeMap<u32, DevTrack>,
    pub nodes: Vec<DevNode>,
    pub histories: Vec<DevHistory>,
    /// My Tag categories (name, tags).
    pub tag_categories: Vec<(String, Vec<String>)>,
    /// IDs the drive's exportExt.pdb already uses, keyed by `tag_key(category, tag)` (a
    /// category itself is keyed by its name). Reused on the next export so IDs stay stable.
    #[serde(default)]
    pub tag_ids: BTreeMap<String, u32>,
    /// Browse categories and sort options the players offer (Preferences > DJ System >
    /// Category / Sort). None keeps the original's defaults.
    #[serde(default)]
    pub browse: Option<UsbBrowse>,
    /// Data pages of the tables Recordbox does not manage (export.pdb page types 9, 10, 14, 15
    /// and the synchronisation history 19), exactly as they were on the drive. Written back
    /// unchanged; table 19 gets one more row per rewrite, as rekordbox adds one per sync.
    #[serde(skip)]
    pub raw_tables: BTreeMap<u32, Vec<Vec<u8>>>,
    /// The same for exportExt.pdb (every table except My Tags 3 and 4 and the constant 7).
    #[serde(skip)]
    pub raw_ext_tables: BTreeMap<u32, Vec<Vec<u8>>>,
    /// The device label rekordbox keeps in the newest row of table 19 ("Device or backup
    /// label"; empty on most drives).
    #[serde(default)]
    pub device_name: String,
    /// Names of the eight track colours in the drive's colour table (Pink … Purple unless the
    /// user renamed them: Preferences > Customize Color Comments).
    #[serde(default)]
    pub color_names: Vec<String>,
}

/// Export.pdb tables Recordbox keeps as they are (see [`DeviceLibrary::raw_tables`]).
pub const KEPT_TABLES: [u32; 4] = [9, 10, 14, 15];
/// exportExt.pdb tables kept as they are.
pub const KEPT_EXT_TABLES: [u32; 6] = [0, 1, 2, 5, 6, 8];

/// Active browse categories and sort options, in order, by COLUMNS id.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsbBrowse {
    pub categories: Vec<u16>,
    pub sorts: Vec<u16>,
}

/// Categories that are always active (shown greyed in the original's Category page).
pub const FIXED_CATEGORIES: [u16; 5] = [4, 17, 19, 20, 24];
/// Sort options that are always active (DEFAULT, ALPHABET/TRACK NAME).
pub const FIXED_SORTS: [u16; 2] = [0x19, 0x1a];

impl Default for UsbBrowse {
    fn default() -> Self {
        let order = |rows: &[[u8; 8]], vis: usize, pos: usize| -> Vec<u16> {
            let mut v: Vec<(u8, u16)> = rows.iter().filter(|r| r[vis] != 1).map(|r| (r[pos], u16::from_le_bytes([r[0], r[1]]))).collect();
            v.sort();
            v.into_iter().map(|x| x.1).collect()
        };
        UsbBrowse { categories: order(&MENU, 5, 6), sorts: order(&TABLE18, 4, 5) }
    }
}

impl UsbBrowse {
    /// Every category the Category page can offer (id, name).
    pub fn all_categories() -> Vec<(u16, &'static str)> {
        MENU.iter().map(|r| u16::from_le_bytes([r[0], r[1]])).filter_map(|id| column_name(id).map(|n| (id, n))).collect()
    }
    pub fn all_sorts() -> Vec<(u16, &'static str)> {
        TABLE18.iter().map(|r| u16::from_le_bytes([r[0], r[1]])).filter_map(|id| column_name(id).map(|n| (id, n))).collect()
    }
    /// Fixed entries first, in the original's order, then the user's choices.
    pub fn normalized(&self) -> UsbBrowse {
        let mut c: Vec<u16> = self.categories.iter().copied().filter(|id| MENU.iter().any(|r| u16::from_le_bytes([r[0], r[1]]) == *id)).collect();
        for f in FIXED_CATEGORIES {
            if !c.contains(&f) {
                c.push(f);
            }
        }
        let mut s: Vec<u16> = FIXED_SORTS.to_vec();
        s.extend(self.sorts.iter().copied().filter(|id| !FIXED_SORTS.contains(id) && TABLE18.iter().any(|r| u16::from_le_bytes([r[0], r[1]]) == *id)));
        c.dedup();
        s.dedup();
        UsbBrowse { categories: c, sorts: s }
    }
}

pub fn column_name(id: u16) -> Option<&'static str> {
    COLUMNS.iter().find(|c| c.0 == id).map(|c| c.2)
}

/// Key for a tag inside its category (tags with the same name in two categories differ).
pub fn tag_key(category: &str, tag: &str) -> String {
    format!("{category}\u{1f}{tag}")
}

// ------------------------------------------------------------------------------------------
// Reading
// ------------------------------------------------------------------------------------------

pub fn parse_pdb(bytes: Vec<u8>) -> Result<DeviceLibrary> {
    let db = Database::parse(bytes)?;
    let mut names: HashMap<(u32, u32), String> = HashMap::new();
    // artists (2)
    for (h, o) in db.rows(2) {
        let r = db.row_bytes(h, o);
        let sub = pdb::rd_u16(r, 0);
        let id = pdb::rd_u32(r, 4);
        let name = if sub & 4 != 0 { pdb::row_string(r, 8, 0, true) } else { pdb::row_string(r, 8, 0, false) };
        names.insert((2, id), name);
    }
    let mut album_artist: HashMap<u32, u32> = HashMap::new();
    for (h, o) in db.rows(3) {
        let r = db.row_bytes(h, o);
        let sub = pdb::rd_u16(r, 0);
        let artist = pdb::rd_u32(r, 8);
        let id = pdb::rd_u32(r, 12);
        let name = pdb::row_string(r, 20, 0, sub & 4 != 0);
        names.insert((3, id), name);
        album_artist.insert(id, artist);
    }
    for t in [1u32, 4] {
        for (h, o) in db.rows(t) {
            let r = db.row_bytes(h, o);
            names.insert((t, pdb::rd_u32(r, 0)), pdb::read_dstr(r, 4));
        }
    }
    for (h, o) in db.rows(5) {
        let r = db.row_bytes(h, o);
        names.insert((5, pdb::rd_u32(r, 0)), pdb::read_dstr(r, 8));
    }
    for (h, o) in db.rows(13) {
        let r = db.row_bytes(h, o);
        names.insert((13, pdb::rd_u32(r, 0)), pdb::read_dstr(r, 4));
    }
    let nm = |t: u32, id: u32| -> String { if id == 0 { String::new() } else { names.get(&(t, id)).cloned().unwrap_or_default() } };
    let mut lib = DeviceLibrary::default();
    for (h, o) in db.rows(0) {
        let r = db.row_bytes(h, o);
        if r.len() < 0x5e {
            continue;
        }
        let wide = pdb::rd_u16(r, 0) & 4 != 0;
        let s = |i: usize| pdb::row_string(r, 0x5c, i, wide);
        let album_id = pdb::rd_u32(r, 0x40);
        let raw_head = r[..0x5c].to_vec();
        let raw_strings: Vec<String> = (0..21).map(|i| s(i)).collect();
        let t = DevTrack {
            raw_head,
            raw_strings,
            id: pdb::rd_u32(r, 0x48),
            sample_rate: pdb::rd_u32(r, 0x08),
            composer: nm(2, pdb::rd_u32(r, 0x0c)),
            file_size: pdb::rd_u32(r, 0x10),
            artwork_path: nm(13, pdb::rd_u32(r, 0x1c)),
            key_name: nm(5, pdb::rd_u32(r, 0x20)),
            original_artist: nm(2, pdb::rd_u32(r, 0x24)),
            label: nm(4, pdb::rd_u32(r, 0x28)),
            remixer: nm(2, pdb::rd_u32(r, 0x2c)),
            bitrate: pdb::rd_u32(r, 0x30),
            track_no: pdb::rd_u32(r, 0x34),
            bpm100: pdb::rd_u32(r, 0x38),
            genre: nm(1, pdb::rd_u32(r, 0x3c)),
            album: nm(3, album_id),
            album_artist: album_artist.get(&album_id).map(|a| nm(2, *a)).unwrap_or_default(),
            artist: nm(2, pdb::rd_u32(r, 0x44)),
            disc_no: pdb::rd_u16(r, 0x4c),
            play_count: pdb::rd_u16(r, 0x4e),
            year: pdb::rd_u16(r, 0x50),
            sample_depth: pdb::rd_u16(r, 0x52),
            duration: pdb::rd_u16(r, 0x54),
            color: r[0x58],
            rating: r[0x59],
            file_type: pdb::rd_u16(r, 0x5a),
            lyricist: s(1),
            message: s(5),
            autoload: s(7) == "ON",
            date_added: s(10),
            release_date: s(11),
            mix_name: s(12),
            analyze_path: s(14),
            analyze_date: s(15),
            comment: s(16),
            title: s(17),
            file_path: s(20),
            ..Default::default()
        };
        lib.tracks.insert(t.id, t);
    }
    for (h, o) in db.rows(7) {
        let r = db.row_bytes(h, o);
        lib.nodes.push(DevNode {
            parent: pdb::rd_u32(r, 0),
            seq: pdb::rd_u32(r, 8),
            id: pdb::rd_u32(r, 12),
            folder: pdb::rd_u32(r, 16) != 0,
            name: pdb::read_dstr(r, 20),
            entries: vec![],
        });
    }
    let mut entries: HashMap<u32, Vec<(u32, u32)>> = HashMap::new();
    for (h, o) in db.rows(8) {
        let r = db.row_bytes(h, o);
        entries.entry(pdb::rd_u32(r, 8)).or_default().push((pdb::rd_u32(r, 0), pdb::rd_u32(r, 4)));
    }
    for n in lib.nodes.iter_mut() {
        if let Some(mut e) = entries.remove(&n.id) {
            e.sort();
            n.entries = e.into_iter().map(|x| x.1).filter(|t| lib.tracks.contains_key(t)).collect();
        }
    }
    for (h, o) in db.rows(11) {
        let r = db.row_bytes(h, o);
        lib.histories.push(DevHistory { id: pdb::rd_u32(r, 0), name: pdb::read_dstr(r, 4), entries: vec![] });
    }
    let mut hent: HashMap<u32, Vec<(u32, u32)>> = HashMap::new();
    for (h, o) in db.rows(12) {
        let r = db.row_bytes(h, o);
        hent.entry(pdb::rd_u32(r, 4)).or_default().push((pdb::rd_u32(r, 8), pdb::rd_u32(r, 0)));
    }
    for hh in lib.histories.iter_mut() {
        if let Some(mut e) = hent.remove(&hh.id) {
            e.sort();
            hh.entries = e.into_iter().map(|x| x.1).collect();
        }
    }
    // Colour names (id at 5, name at 8).
    let mut colors: Vec<(u8, String)> = db.rows(6).into_iter().map(|(h, o)| db.row_bytes(h, o)).filter(|r| r.len() > 8).map(|r| (r[5], pdb::read_dstr(r, 8))).collect();
    colors.sort();
    if colors.len() == 8 && colors.iter().enumerate().all(|(i, c)| c.0 as usize == i + 1) {
        lib.color_names = colors.into_iter().map(|c| c.1).collect();
    }
    // Tables Recordbox does not manage, kept page by page.
    for t in KEPT_TABLES.into_iter().chain([19]) {
        let pages = db.data_pages(t);
        if !pages.is_empty() {
            lib.raw_tables.insert(t, pages);
        }
    }
    // Device label: third string of the present history row (date, 0x1e19, version, label).
    for (h, o) in db.rows(19) {
        let r = db.row_bytes(h, o);
        let date_len = dstr_len(r, 12);
        let ver_at = 12 + date_len + 2;
        lib.device_name = pdb::read_dstr(r, ver_at + dstr_len(r, ver_at));
    }
    Ok(lib)
}

/// Encoded length of the DeviceSQL string at `data[pos..]`.
fn dstr_len(data: &[u8], pos: usize) -> usize {
    match data.get(pos) {
        Some(h) if h & 1 == 1 => (*h >> 1) as usize,
        Some(_) => pdb::rd_u16(data, pos + 1) as usize,
        None => 0,
    }
}

pub(super) fn read_ext_tags(bytes: Vec<u8>, lib: &mut DeviceLibrary) -> Result<()> {
    let db = Database::parse(bytes)?;
    for t in KEPT_EXT_TABLES {
        let pages = db.data_pages(t);
        if !pages.is_empty() {
            lib.raw_ext_tables.insert(t, pages);
        }
    }
    struct T {
        parent: u32,
        pos: u32,
        id: u32,
        cat: bool,
        name: String,
    }
    let mut tags = vec![];
    for (h, o) in db.rows(3) {
        let r = db.row_bytes(h, o);
        let wide = pdb::rd_u16(r, 0) & 4 != 0;
        tags.push(T {
            parent: pdb::rd_u32(r, 12),
            pos: pdb::rd_u32(r, 16),
            id: pdb::rd_u32(r, 20),
            cat: r.get(27).copied().unwrap_or(0) == 1,
            name: pdb::row_string(r, 0x1c, 0, wide),
        });
    }
    let cat_name: HashMap<u32, String> = tags.iter().filter(|t| t.cat).map(|t| (t.id, t.name.clone())).collect();
    let by_id: HashMap<u32, String> = tags
        .iter()
        .filter(|t| !t.cat)
        .map(|t| (t.id, tag_key(cat_name.get(&t.parent).map(String::as_str).unwrap_or(""), &t.name)))
        .collect();
    for t in &tags {
        let key = if t.cat { t.name.clone() } else { by_id.get(&t.id).cloned().unwrap_or_default() };
        lib.tag_ids.insert(key, t.id);
    }
    let mut cats: Vec<&T> = tags.iter().filter(|t| t.cat).collect();
    cats.sort_by_key(|t| t.pos);
    lib.tag_categories = cats
        .iter()
        .map(|c| {
            let mut kids: Vec<&T> = tags.iter().filter(|t| !t.cat && t.parent == c.id).collect();
            kids.sort_by_key(|t| t.pos);
            (c.name.clone(), kids.iter().map(|t| t.name.clone()).collect())
        })
        .collect();
    for (h, o) in db.rows(4) {
        let r = db.row_bytes(h, o);
        let track = pdb::rd_u32(r, 4);
        let tag = pdb::rd_u32(r, 8);
        if let (Some(t), Some(n)) = (lib.tracks.get_mut(&track), by_id.get(&tag)) {
            t.tags.push(n.clone());
        }
    }
    Ok(())
}

// ------------------------------------------------------------------------------------------
// Database writing
// ------------------------------------------------------------------------------------------

struct Interner {
    ids: HashMap<String, u32>,
    order: Vec<String>,
}
impl Interner {
    fn new() -> Self {
        Interner { ids: HashMap::new(), order: vec![] }
    }
    fn id(&mut self, s: &str) -> u32 {
        if s.trim().is_empty() {
            return 0;
        }
        if let Some(i) = self.ids.get(s) {
            return *i;
        }
        self.order.push(s.to_string());
        let id = self.order.len() as u32;
        self.ids.insert(s.to_string(), id);
        id
    }
}

/// Static rows every export carries (browse categories and menus), as observed in real exports.
const COLUMNS: [(u16, u16, &str); 27] = [
    (1, 0x80, "GENRE"),
    (2, 0x81, "ARTIST"),
    (3, 0x82, "ALBUM"),
    (4, 0x83, "TRACK"),
    (5, 0x85, "BPM"),
    (6, 0x86, "RATING"),
    (7, 0x87, "YEAR"),
    (8, 0x88, "REMIXER"),
    (9, 0x89, "LABEL"),
    (10, 0x8a, "ORIGINAL ARTIST"),
    (11, 0x8b, "KEY"),
    (12, 0x8d, "CUE"),
    (13, 0x8e, "COLOR"),
    (14, 0x92, "TIME"),
    (15, 0x93, "BITRATE"),
    (16, 0x94, "FILE NAME"),
    (17, 0x84, "PLAYLIST"),
    (18, 0x98, "HOT CUE BANK"),
    (19, 0x95, "HISTORY"),
    (20, 0x91, "SEARCH"),
    (21, 0x96, "COMMENTS"),
    (22, 0x8c, "DATE ADDED"),
    (23, 0x97, "DJ PLAY COUNT"),
    (24, 0x90, "FOLDER"),
    (25, 0xa1, "DEFAULT"),
    (26, 0xa2, "ALPHABET"),
    (27, 0xaa, "MATCHING"),
];
const MENU: [[u8; 8]; 22] = [
    [1, 0, 1, 0, 0x63, 1, 0, 0],
    [5, 0, 6, 0, 5, 1, 0, 0],
    [6, 0, 7, 0, 0x63, 1, 0, 0],
    [7, 0, 8, 0, 0x63, 1, 0, 0],
    [8, 0, 9, 0, 0x63, 1, 0, 0],
    [9, 0, 10, 0, 0x63, 1, 0, 0],
    [10, 0, 11, 0, 0x63, 1, 0, 0],
    [13, 0, 15, 0, 0x63, 1, 0, 0],
    [14, 0, 19, 0, 4, 1, 0, 0],
    [15, 0, 20, 0, 6, 1, 0, 0],
    [16, 0, 21, 0, 0x63, 1, 0, 0],
    [18, 0, 23, 0, 0x63, 1, 0, 0],
    [2, 0, 2, 0, 2, 0, 1, 0],
    [3, 0, 3, 0, 3, 0, 2, 0],
    [4, 0, 4, 0, 1, 0, 3, 0],
    [11, 0, 12, 0, 0x63, 0, 4, 0],
    [17, 0, 5, 0, 0x63, 0, 5, 0],
    [19, 0, 22, 0, 0x63, 0, 6, 0],
    [20, 0, 18, 0, 0x63, 0, 7, 0],
    [27, 0, 26, 0, 0x63, 2, 8, 0],
    [24, 0, 17, 0, 0x63, 0, 9, 0],
    [22, 0, 27, 0, 0x63, 0, 10, 0],
];
const TABLE18: [[u8; 8]; 17] = [
    [1, 0, 6, 0, 1, 0, 0, 0],
    [0x15, 0, 7, 0, 1, 0, 0, 0],
    [0x0e, 0, 8, 0, 1, 0, 0, 0],
    [8, 0, 9, 0, 1, 0, 0, 0],
    [9, 0, 10, 0, 1, 0, 0, 0],
    [10, 0, 11, 0, 1, 0, 0, 0],
    [0x0f, 0, 13, 0, 1, 0, 0, 0],
    [13, 0, 15, 0, 1, 0, 0, 0],
    [0x17, 0, 16, 0, 1, 0, 0, 0],
    [0x16, 0, 17, 0, 1, 0, 0, 0],
    [0x19, 0, 0, 0, 0, 1, 0, 0],
    [0x1a, 0, 1, 0, 0, 2, 0, 0],
    [2, 0, 2, 0, 0, 3, 0, 0],
    [3, 0, 3, 0, 0, 4, 0, 0],
    [5, 0, 4, 0, 0, 5, 0, 0],
    [6, 0, 5, 0, 0, 6, 0, 0],
    [11, 0, 12, 0, 0, 7, 0, 0],
];

fn simple_row(id: u32, name: &str) -> Vec<u8> {
    let mut r = id.to_le_bytes().to_vec();
    r.extend(dstr(name));
    r
}

/// Menu (17) and sort (18) rows: the original's rows with visibility and position taken from
/// the Category/Sort preferences. Shared with OneLibrary's category and sort tables.
pub(crate) fn browse_tables(lib: &DeviceLibrary) -> (Vec<Vec<u8>>, Vec<Vec<u8>>) {
    // Menu (17) and sort (18) tables: the original's rows with visibility and position taken
    // from the Category/Sort preferences (visible rows keep their observed visibility value).
    let browse = lib.browse.clone().map(|b| b.normalized());
    let menu_rows: Vec<Vec<u8>> = MENU
        .iter()
        .map(|m| {
            let mut r = m.to_vec();
            if let Some(b) = &browse {
                let id = u16::from_le_bytes([m[0], m[1]]);
                match b.categories.iter().position(|x| *x == id) {
                    Some(i) => {
                        r[5] = if m[5] == 1 { 0 } else { m[5] };
                        r[6..8].copy_from_slice(&(i as u16 + 1).to_le_bytes());
                    }
                    None => {
                        r[5] = 1;
                        r[6..8].copy_from_slice(&0u16.to_le_bytes());
                    }
                }
            }
            r
        })
        .collect();
    let t18_rows: Vec<Vec<u8>> = TABLE18
        .iter()
        .map(|m| {
            let mut r = m.to_vec();
            if let Some(b) = &browse {
                let id = u16::from_le_bytes([m[0], m[1]]);
                match b.sorts.iter().position(|x| *x == id) {
                    Some(i) => {
                        r[4] = 0;
                        r[5] = i as u8 + 1;
                    }
                    None => {
                        r[4] = 1;
                        r[5] = 0;
                    }
                }
            }
            r
        })
        .collect();
    (menu_rows, t18_rows)
}

/// The browse columns (id, kind, name) every export carries.
pub(crate) fn browse_columns() -> &'static [(u16, u16, &'static str)] {
    &COLUMNS
}

/// The synchronisation-history row rekordbox adds to table 19 at every export: subtype
/// 0x0280, the row's index shift, the number of tracks, a date, 0x1e19, the version "1000" and
/// the device label. rekordbox allots it 40 bytes (48 with an 11-character label).
fn history_row(tracks: usize, label: &str, index_in_page: usize) -> Vec<u8> {
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let mut r = vec![0x80, 0x02];
    r.extend(((index_in_page as u16).wrapping_mul(0x20)).to_le_bytes());
    r.extend((tracks as u32).to_le_bytes());
    r.extend(0u32.to_le_bytes());
    r.extend(dstr(&today));
    r.extend(0x1e19u16.to_le_bytes());
    r.extend(dstr("1000"));
    r.extend(dstr(pdb::clip_chars(label, 63)));
    let len = ((r.len() + 7) & !7).max(40);
    r.resize(len, 0);
    r
}

/// Table 19 for a rewrite: the drive's pages with every earlier row flagged deleted and one
/// new row appended to the last page (a new page once that is full), which is what real
/// drives show after several exports (rekordcrate demo_tracks: 12 retired rows and the
/// present one). A drive without history gets a single row.
fn history_table(lib: &DeviceLibrary) -> TableSpec {
    let mut pages = lib.raw_tables.get(&19).cloned().unwrap_or_default();
    if pages.is_empty() {
        return TableSpec { page_type: 19, rows: vec![history_row(lib.tracks.len(), &lib.device_name, 0)], ..Default::default() };
    }
    let count = pages.len();
    for pg in pages.iter_mut().take(count - 1) {
        pdb::retire_rows(pg);
    }
    let last = pages.last_mut().unwrap();
    let n = pdb::page_rows(last).len();
    if !pdb::append_row(last, &history_row(lib.tracks.len(), &lib.device_name, n), true) {
        pdb::retire_rows(last);
        let mut pg = pdb::blank_page(19);
        pdb::append_row(&mut pg, &history_row(lib.tracks.len(), &lib.device_name, 0), false);
        pages.push(pg);
    }
    TableSpec { page_type: 19, raw_pages: pages, ..Default::default() }
}

/// Text of a track-row string slot within the limits of a row: every slot is cut to
/// [`pdb::MAX_STRING_CHARS`], and if the 21 strings together still exceed a page the longest
/// free-text slots are halved until the row fits.
fn track_row(fixed: &[u8], texts: &[String]) -> Vec<u8> {
    let mut limits = [pdb::MAX_STRING_CHARS; 21];
    loop {
        let strings: Vec<Vec<u8>> = texts.iter().enumerate().map(|(i, t)| if i == 0 { pdb::dstr_isrc(t) } else { dstr(pdb::clip_chars(t, limits[i])) }).collect();
        let row = row_with_strings(fixed, &strings, true);
        if row.len() <= pdb::MAX_ROW_BYTES {
            return row;
        }
        // Never the paths (14 analysis, 19 file name, 20 file path): players open files by them.
        let Some(longest) = (1..21).filter(|i| ![14, 19, 20].contains(i)).max_by_key(|&i| texts[i].chars().count().min(limits[i])) else { return row };
        let now = texts[longest].chars().count().min(limits[longest]);
        if now == 0 {
            return row;
        }
        limits[longest] = now / 2;
    }
}

pub fn build_export_pdb(lib: &DeviceLibrary) -> Vec<u8> {
    try_build_export_pdb(lib).expect("device database rows fit their pages")
}

pub fn try_build_export_pdb(lib: &DeviceLibrary) -> Result<Vec<u8>> {
    let mut artists = Interner::new();
    let mut genres = Interner::new();
    let mut labels = Interner::new();
    let mut keys = Interner::new();
    let mut artwork = Interner::new();
    let mut albums: HashMap<(String, u32), u32> = HashMap::new();
    let mut album_rows: Vec<(u32, u32, String)> = vec![];
    let mut track_rows = vec![];
    let db_u3: u16 = 0xfa80;
    let db_u4: u16 = 0x05e7;
    for t in lib.tracks.values() {
        let artist = artists.id(&t.artist);
        let composer = artists.id(&t.composer);
        let orig = artists.id(&t.original_artist);
        let remixer = artists.id(&t.remixer);
        let aa = if t.album_artist.trim().is_empty() { artist } else { artists.id(&t.album_artist) };
        let album = if t.album.trim().is_empty() {
            0
        } else {
            let key = (t.album.clone(), aa);
            let n = albums.len() as u32 + 1;
            *albums.entry(key).or_insert_with(|| {
                album_rows.push((n, aa, t.album.clone()));
                n
            })
        };
        let genre = genres.id(&t.genre);
        let label = labels.id(&t.label);
        let key = keys.id(&t.key_name);
        let art = artwork.id(&t.artwork_path);
        let mut f = Vec::with_capacity(0x5c);
        f.extend_from_slice(&0x24u16.to_le_bytes());
        f.extend_from_slice(&0u16.to_le_bytes());
        f.extend_from_slice(&0x000c_0700u32.to_le_bytes());
        f.extend_from_slice(&t.sample_rate.to_le_bytes());
        f.extend_from_slice(&composer.to_le_bytes());
        f.extend_from_slice(&t.file_size.to_le_bytes());
        // unknown2: observed effectively random; use a stable hash of the path.
        let mut h: u32 = 2166136261;
        for b in t.file_path.bytes() {
            h = (h ^ b as u32).wrapping_mul(16777619);
        }
        f.extend_from_slice(&h.to_le_bytes());
        f.extend_from_slice(&db_u3.to_le_bytes());
        f.extend_from_slice(&db_u4.to_le_bytes());
        for v in [art, key, orig, label, remixer, t.bitrate, t.track_no, t.bpm100, genre, album, artist, t.id] {
            f.extend_from_slice(&v.to_le_bytes());
        }
        for v in [t.disc_no, t.play_count, t.year, t.sample_depth, t.duration, 0x29u16] {
            f.extend_from_slice(&v.to_le_bytes());
        }
        f.push(t.color);
        f.push(t.rating);
        f.extend_from_slice(&t.file_type.to_le_bytes());
        debug_assert_eq!(f.len(), 0x5c);
        // A row read from the drive keeps the bytes Recordbox does not manage: the row header
        // bitmask (0x04..0x08; 0x02 is the positional index shift), the 0x14 value, the 0x18/0x1a values and the 0x56 constant.
        if t.raw_head.len() == 0x5c {
            for range in [0x04..0x08, 0x14..0x1c, 0x56..0x58] {
                f[range.clone()].copy_from_slice(&t.raw_head[range]);
            }
        }
        let fname = Path::new(&t.file_path).file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        // String slots Recordbox does not manage keep the drive's value (ISRC, slots 2–4, 6,
        // 8, 9, 13, 18).
        let keep = |i: usize, default: &str| -> String { t.raw_strings.get(i).cloned().unwrap_or_else(|| default.to_string()) };
        // Defaults of a new row, from the newest real exports (rekordcrate num_rows, 2024,
        // 3,886 rows; fragmede 2024): slots 2 and 3 are counters that start at "1" (3,008 and
        // 3,885 rows hold "1") and slot 6 ("publish track information") is "ON" in every row.
        // The 2022 demo export's "3"/"3"/"" was a drive exported three times by an older version.
        let (s0, s2, s3, s4, s6, s8, s9, s13, s18) = (keep(0, ""), keep(2, "1"), keep(3, "1"), keep(4, ""), keep(6, "ON"), keep(8, ""), keep(9, ""), keep(13, ""), keep(18, ""));
        // Slot 0 is the ISRC and is written in its own string form.
        let texts: Vec<String> = vec![
            s0,
            t.lyricist.clone(),
            s2,
            s3,
            s4,
            t.message.clone(),
            s6,
            (if t.autoload { "ON" } else { "" }).to_string(),
            s8,
            s9,
            t.date_added.clone(),
            t.release_date.clone(),
            t.mix_name.clone(),
            s13,
            t.analyze_path.clone(),
            t.analyze_date.clone(),
            t.comment.clone(),
            t.title.clone(),
            s18,
            fname,
            t.file_path.clone(),
        ];
        track_rows.push(track_row(&f, &texts));
    }
    let artist_rows: Vec<Vec<u8>> = artists
        .order
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let mut f = vec![0x60, 0x00, 0, 0];
            f.extend_from_slice(&(i as u32 + 1).to_le_bytes());
            row_with_strings(&f, &[dstr(n)], false)
        })
        .collect();
    let album_rows: Vec<Vec<u8>> = album_rows
        .iter()
        .map(|(id, aa, name)| {
            let mut f = vec![0x80, 0x00, 0, 0];
            f.extend_from_slice(&0u32.to_le_bytes());
            f.extend_from_slice(&aa.to_le_bytes());
            f.extend_from_slice(&id.to_le_bytes());
            f.extend_from_slice(&0u32.to_le_bytes());
            row_with_strings(&f, &[dstr(name)], false)
        })
        .collect();
    let genre_rows = genres.order.iter().enumerate().map(|(i, n)| simple_row(i as u32 + 1, n)).collect();
    let label_rows = labels.order.iter().enumerate().map(|(i, n)| simple_row(i as u32 + 1, n)).collect();
    let key_rows = keys
        .order
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let mut r = (i as u32 + 1).to_le_bytes().to_vec();
            r.extend((i as u32 + 1).to_le_bytes());
            r.extend(dstr(n));
            r
        })
        .collect();
    // Colour names: the drive's (or the user's, set by the export) when there are eight.
    let color_names: Vec<String> = if lib.color_names.len() == 8 { lib.color_names.clone() } else { COLOR_NAMES[1..].iter().map(|s| s.to_string()).collect() };
    let color_rows = color_names
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let mut r = vec![0u8; 4];
            r.push(i as u8 + 1);
            r.push(i as u8 + 1);
            r.extend([0u8, 0]);
            r.extend(dstr(n));
            r
        })
        .collect();
    let artwork_rows = artwork.order.iter().enumerate().map(|(i, n)| simple_row(i as u32 + 1, n)).collect();
    let tree_rows = lib
        .nodes
        .iter()
        .map(|n| {
            let mut r = vec![];
            r.extend(n.parent.to_le_bytes());
            r.extend(0u32.to_le_bytes());
            r.extend(n.seq.to_le_bytes());
            r.extend(n.id.to_le_bytes());
            r.extend((n.folder as u32).to_le_bytes());
            r.extend(dstr(&n.name));
            r
        })
        .collect();
    let mut entry_rows = vec![];
    for n in &lib.nodes {
        for (i, t) in n.entries.iter().enumerate() {
            let mut r = vec![];
            r.extend((i as u32 + 1).to_le_bytes());
            r.extend(t.to_le_bytes());
            r.extend(n.id.to_le_bytes());
            entry_rows.push(r);
        }
    }
    let hist_rows = lib.histories.iter().map(|h| simple_row(h.id, &h.name)).collect();
    let mut hent_rows = vec![];
    for h in &lib.histories {
        for (i, t) in h.entries.iter().enumerate() {
            let mut r = vec![];
            r.extend(t.to_le_bytes());
            r.extend(h.id.to_le_bytes());
            r.extend((i as u32 + 1).to_le_bytes());
            hent_rows.push(r);
        }
    }
    let col_rows = COLUMNS
        .iter()
        .map(|(id, u, name)| {
            let mut r = vec![];
            r.extend(id.to_le_bytes());
            r.extend(u.to_le_bytes());
            r.extend(dstr_ucs2(&format!("\u{fffa}{name}\u{fffb}")));
            r
        })
        .collect();
    let (menu_rows, t18_rows) = browse_tables(lib);

    let t = |page_type: u32, rows: Vec<Vec<u8>>| TableSpec { page_type, rows, ..Default::default() };
    // Tables Recordbox does not manage (9, 10, 14, 15): the drive's pages, unchanged.
    let kept = |page_type: u32| TableSpec { page_type, raw_pages: lib.raw_tables.get(&page_type).cloned().unwrap_or_default(), ..Default::default() };
    let tables = vec![
        TableSpec { page_type: 0, rows: track_rows, index_entries: true, index_shift: true, ..Default::default() },
        t(1, genre_rows),
        TableSpec { page_type: 2, rows: artist_rows, index_shift: true, ..Default::default() },
        TableSpec { page_type: 3, rows: album_rows, index_shift: true, ..Default::default() },
        t(4, label_rows),
        t(5, key_rows),
        t(6, color_rows),
        t(7, tree_rows),
        t(8, entry_rows),
        kept(9),
        kept(10),
        t(11, hist_rows),
        t(12, hent_rows),
        t(13, artwork_rows),
        kept(14),
        kept(15),
        t(16, col_rows),
        t(17, menu_rows),
        t(18, t18_rows),
        history_table(lib),
    ];
    pdb::write_database(&tables, 5, 20)
}

/// Longest My Tag (or category) name written: the tag row addresses its two strings with
/// 8-bit offsets, the second one after the name, so the name must end before byte 255 (32 +
/// 4 + 2 × 100 UTF-16 bytes = 236). rekordbox's own limit for tag names is not established.
pub const MAX_TAG_CHARS: usize = 100;

pub fn build_export_ext(lib: &DeviceLibrary) -> Vec<u8> {
    try_build_export_ext(lib).expect("device database rows fit their pages")
}

pub fn try_build_export_ext(lib: &DeviceLibrary) -> Result<Vec<u8>> {
    let mut tag_rows = vec![];
    let tag_row = |parent: u32, pos: u32, id: u32, cat: bool, name: &str| -> Vec<u8> {
        let name = pdb::clip_chars(name, MAX_TAG_CHARS);
        let mut f = vec![0x80, 0x06, 0, 0];
        f.extend(0u32.to_le_bytes());
        f.extend(0u32.to_le_bytes());
        f.extend(parent.to_le_bytes());
        f.extend(pos.to_le_bytes());
        f.extend(id.to_le_bytes());
        f.extend(if cat { [0u8, 0, 0, 1] } else { [0u8; 4] });
        row_with_strings(&f, &[dstr(name), dstr("")], false)
    };
    // Keep the IDs the drive already uses; new categories/tags get the next free ID.
    let mut ids: HashMap<String, u32> = HashMap::new();
    let mut next = lib.tag_ids.values().max().copied().unwrap_or(0) + 1;
    let mut id_for = |key: String| -> u32 {
        if let Some(i) = ids.get(&key) {
            return *i;
        }
        let i = match lib.tag_ids.get(&key) {
            Some(i) => *i,
            None => {
                let i = next;
                next += 1;
                i
            }
        };
        ids.insert(key, i);
        i
    };
    let mut tag_ids: HashMap<String, u32> = HashMap::new();
    for (ci, (cat, tags)) in lib.tag_categories.iter().enumerate() {
        let cid = id_for(cat.clone());
        tag_rows.push(tag_row(0, ci as u32, cid, true, cat));
        for (ti, tg) in tags.iter().enumerate() {
            let key = tag_key(cat, tg);
            let id = id_for(key.clone());
            tag_ids.insert(key, id);
            tag_rows.push(tag_row(cid, ti as u32, id, false, tg));
        }
    }
    let mut tt_rows = vec![];
    for t in lib.tracks.values() {
        for tg in &t.tags {
            // Older sidecars stored bare tag names; match those by name in any category.
            let id = tag_ids.get(tg).or_else(|| tag_ids.iter().find(|(k, _)| k.rsplit('\u{1f}').next() == Some(tg.as_str())).map(|(_, v)| v));
            if let Some(id) = id {
                let mut r = vec![];
                r.extend(0u32.to_le_bytes());
                r.extend(t.id.to_le_bytes());
                r.extend(id.to_le_bytes());
                r.extend(3u32.to_le_bytes());
                tt_rows.push(r);
            }
        }
    }
    let t7 = {
        let mut r = vec![0u8, 7, 0, 0];
        r.extend([0u8; 20]);
        r.extend([0x81, 0xfa, 0xe7, 0x05, 0x03, 0x22, 0x23, 0x24, 0x25, 0x26, 3, 3, 3, 3, 3]);
        r.resize(60, 0);
        r
    };
    let t = |page_type: u32, rows: Vec<Vec<u8>>| TableSpec { page_type, rows, ..Default::default() };
    let kept = |page_type: u32| TableSpec { page_type, raw_pages: lib.raw_ext_tables.get(&page_type).cloned().unwrap_or_default(), ..Default::default() };
    let tables = vec![
        kept(0),
        kept(1),
        kept(2),
        TableSpec { page_type: 3, rows: tag_rows, index_shift: true, ..Default::default() },
        t(4, tt_rows),
        kept(5),
        kept(6),
        t(7, vec![t7]),
        kept(8),
    ];
    pdb::write_database(&tables, 5, 6)
}

