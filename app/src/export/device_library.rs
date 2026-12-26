//! The library on a drive (tracks, playlists, histories, tags). The C library reads and writes it
//! (see c_drive.rs); c/tests/rustref has how the app did that itself.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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
    /// Recordbox does not manage (ISRC, unknown slots and constants) are written back unchanged. The
    /// C library keeps these itself: only c/tests/rustref/src/old_library.rs fills them in here.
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
    /// Filled in only by old_library.rs, as above.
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

/// Rows every export carries (browse columns, categories and sort options), as observed in real
/// exports.
pub(crate) const COLUMNS: [(u16, u16, &str); 27] = [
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
pub(crate) const MENU: [[u8; 8]; 22] = [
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
pub(crate) const TABLE18: [[u8; 8]; 17] = [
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
