//! The C library's structs and functions, field by field as in its header files.
//! `layout_is_that_of_the_c_library` checks them. build.rs builds the library.

use super::names::path_key;
use super::settings::UsbSettings;
use std::ffi::{c_char, c_int, c_void};
use std::ptr::null;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Text {
    pub s: *const c_char,
    pub len: usize,
}

#[repr(C)]
pub struct Buf {
    pub data: *mut u8,
    pub len: usize,
    pub cap: usize,
    pub failed: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct LibTrack {
    pub id: u32,
    pub artist: Text,
    pub album: Text,
    pub album_artist: Text,
    pub genre: Text,
    pub label: Text,
    pub remixer: Text,
    pub original_artist: Text,
    pub composer: Text,
    pub key: Text,
    pub title: Text,
    pub mix_name: Text,
    pub comment: Text,
    pub message: Text,
    pub lyricist: Text,
    pub date_added: Text,
    pub release_date: Text,
    pub analyze_date: Text,
    pub file_path: Text,
    pub analyze_path: Text,
    pub artwork_path: Text,
    pub track_no: u32,
    pub bpm100: u32,
    pub bitrate: u32,
    pub sample_rate: u32,
    pub file_size: u32,
    pub disc_no: u16,
    pub year: u16,
    pub duration: u16,
    pub sample_depth: u16,
    pub file_type: u16,
    pub play_count: u16,
    pub rating: u8,
    pub color: u8,
    pub autoload: bool,
    pub tags: *mut u32,
    pub tag_count: usize,
    pub from_drive: bool,
    pub drive_head: [u8; 0x5c],
    pub drive_texts: [Text; 21],
}

#[repr(C)]
pub struct LibBrowse {
    pub categories: *const u16,
    pub category_count: usize,
    pub sorts: *const u16,
    pub sort_count: usize,
}

#[repr(C)]
pub struct Beat {
    pub us: u64,
    pub bpm: f64,
    pub beat: u8,
}

pub const CUE_MEMORY: c_int = -1;

#[repr(C)]
pub struct Cue {
    pub slot: c_int,
    pub start_us: u64,
    pub end_us: u64,
    pub color: u8,
    pub active_loop: bool,
    pub comment: Text,
}

#[repr(C)]
pub struct Wave {
    pub blue: *const u8,
    pub small: *const u8,
    pub rgb: *const u8,
    pub bands: *const u8,
    pub blue_detail: *const u8,
    pub blue_count: usize,
    pub rgb_detail: *const u8,
    pub bands_detail: *const u8,
    pub detail_count: usize,
    pub gain: [u16; 3],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Bytes {
    pub data: *const u8,
    pub len: usize,
}

#[repr(C)]
pub struct Analysis {
    pub path: Text,
    pub samples: u64,
    pub beats: *const Beat,
    pub beat_count: usize,
    pub bar_start: u32,
    pub cues: *const Cue,
    pub cue_count: usize,
    pub wave: *const Wave,
    pub phrases: Bytes,
    pub vocals: Bytes,
    pub rekordbox: [Bytes; 3],
    pub grid_same: bool,
    pub drive: [Bytes; 3],
}

#[repr(C)]
pub struct Tag {
    pub category: Text,
    pub name: Text,
}

#[repr(C)]
pub struct Category {
    pub name: Text,
    pub tags: *const Text,
    pub tag_count: usize,
}

#[repr(C)]
pub struct Picture {
    pub key: Text,
    pub small: Bytes,
    pub large: Bytes,
}

#[repr(C)]
pub struct Track {
    pub id: i64,
    pub file: *const c_char,
    pub name: Text,
    pub info: LibTrack,
    pub tags: *const Tag,
    pub tag_count: usize,
    pub analysis: Analysis,
    pub picture: Picture,
    pub embedding: Bytes,
}

#[repr(C)]
pub struct Node {
    pub id: i64,
    pub parent: usize,
    pub folder: bool,
    pub name: Text,
    pub tracks: *const i64,
    pub track_count: usize,
}

#[repr(C)]
pub struct Request {
    pub root: *const c_char,
    pub fat32: bool,
    pub tracks: *const Track,
    pub track_count: usize,
    pub nodes: *const Node,
    pub node_count: usize,
    pub settings: Settings,
    pub browse: *const LibBrowse,
    pub device_name: *const Text,
    pub color_names: *const Text,
    pub categories: *const Category,
    pub category_count: usize,
    pub copy_changed: bool,
    pub keep_cues: bool,
    pub remove_nodes: *const u32,
    pub remove_node_count: usize,
    pub remove_unused: bool,
    pub load: Option<unsafe extern "C" fn(*mut c_void, usize, *mut Track) -> bool>,
    pub load_picture: Option<unsafe extern "C" fn(*mut c_void, usize, *mut Picture) -> bool>,
    pub spell: Option<unsafe extern "C" fn(*mut c_void, *mut Buf)>,
    pub same_path: Option<unsafe extern "C" fn(*mut c_void, Text, Text) -> bool>,
    pub progress: Option<unsafe extern "C" fn(*mut c_void, usize, usize) -> bool>,
    pub context: *mut c_void,
}

#[repr(C)]
pub struct Skipped {
    pub id: i64,
    pub reason: c_int,
}

#[repr(C)]
pub struct Report {
    pub copied: usize,
    pub updated: usize,
    pub removed_lists: usize,
    pub removed_tracks: usize,
    pub tracks: usize,
    pub playlists: usize,
    pub onelibrary: bool,
    pub skipped: *mut Skipped,
    pub skipped_count: usize,
    pub error: [c_char; DRIVE_ERROR],
}

#[repr(C)]
pub struct LibNode {
    pub id: u32,
    pub parent: u32,
    pub seq: u32,
    pub folder: bool,
    pub name: Text,
    pub entries: *mut u32,
    pub entry_count: usize,
}

#[repr(C)]
pub struct LibHistory {
    pub id: u32,
    pub name: Text,
    pub entries: *mut u32,
    pub entry_count: usize,
}

#[repr(C)]
pub struct LibTag {
    pub id: u32,
    pub parent: u32,
    pub pos: u32,
    pub category: bool,
    pub name: Text,
}

#[repr(C)]
pub struct Library {
    pub tracks: *mut LibTrack,
    pub track_count: usize,
    pub nodes: *mut LibNode,
    pub node_count: usize,
    pub histories: *mut LibHistory,
    pub history_count: usize,
    pub tags: *mut LibTag,
    pub tag_count: usize,
    pub device_name: Text,
    pub has_color_names: bool,
    pub color_names: [Text; 8],
    pub has_browse: bool,
    pub browse: LibBrowse,
    pub pages: [Buf; 20],
    pub tag_pages: [Buf; 9],
    pub blocks: *mut c_void,
    pub failed: bool,
}

/// The bytes of the four settings files.
pub type Settings = [[u8; 52]; 4];

pub const DRIVE_ERROR: usize = 4096 + 256;

#[repr(C)]
pub struct Contents {
    pub lib: Library,
    pub sources: *mut Text,
    pub error: [c_char; DRIVE_ERROR],
}

#[repr(C)]
pub struct PathRule {
    pub same: Option<unsafe extern "C" fn(*mut c_void, Text, Text) -> bool>,
    pub fold: Option<unsafe extern "C" fn(*mut c_void, Text, *mut Buf)>,
    pub context: *mut c_void,
}

#[repr(C)]
pub struct ChangeRequest {
    pub root: *const c_char,
    pub nodes: *const u32,
    pub node_count: usize,
    pub remove_unused: bool,
    pub tracks: *const u32,
    pub track_count: usize,
    pub histories: *const u32,
    pub history_count: usize,
    pub settings: *const Settings,
    pub browse: *const LibBrowse,
    pub device_name: *const Text,
    pub color_names: *const Text,
    pub paths: PathRule,
}

pub const CHANGE_UNREADABLE: c_int = 2;
pub const CHANGE_NO_HISTORY: c_int = 3;

#[repr(C)]
pub struct ChangeReport {
    pub removed_lists: usize,
    pub removed_tracks: usize,
    pub problem: c_int,
    pub error: [c_char; DRIVE_ERROR],
}

#[repr(C)]
pub struct UnusedFile {
    pub path: Text,
    pub size: u64,
}

#[repr(C)]
pub struct UnusedFiles {
    pub list: *mut UnusedFile,
    pub count: usize,
    pub lib: Library,
    pub error: [c_char; DRIVE_ERROR],
}

#[repr(C)]
pub struct Cues {
    pub list: *mut Cue,
    pub count: usize,
    pub comments: Buf,
}

#[repr(C)]
pub struct CueEdit {
    pub path: Text,
    pub source: Text,
    pub title: Text,
    pub artist: Text,
    pub cues: Cues,
    pub exported: Text,
    pub now: [c_char; 17],
}

#[repr(C)]
pub struct CueEdits {
    pub list: *mut CueEdit,
    pub count: usize,
    pub contents: Contents,
}

#[repr(C)]
pub struct Record {
    pub key: Text,
    pub value: Text,
}

#[repr(C)]
pub struct ImportReport {
    pub file: [c_char; 4096],
    pub reused: bool,
    pub missing: bool,
    pub error: [c_char; DRIVE_ERROR],
}

pub const DRIVE_UNDONE: c_int = 1;
pub const DRIVE_FINISHED: c_int = 2;

#[repr(C)]
pub struct Grid {
    pub beats: *mut Beat,
    pub count: usize,
    pub bar_start: u32,
}

pub const ANLZ_OK: c_int = 0;

#[repr(C)]
pub struct AnlzSection {
    pub tag: [c_char; 5],
    pub data: *const u8,
    pub len: usize,
    pub header_len: usize,
}

#[repr(C)]
pub struct SyncNote {
    pub all: bool,
    pub playlists: *const i64,
    pub playlist_count: usize,
    pub cues: bool,
    pub automatic: bool,
    pub library: Text,
}

#[repr(C)]
pub struct NodeLink {
    pub id: i64,
    pub node: u32,
}

#[repr(C)]
pub struct SongTags {
    pub texts: [Buf; SONG_TEXTS],
    pub found: u32,
    pub year: u32,
    pub track: u32,
    pub disc: u32,
    pub picture: Buf,
    pub has_picture: bool,
    pub png: bool,
    pub duration_ms: u64,
    pub sample_rate: u32,
    pub bitrate: u32,
    pub bit_depth: u32,
}

/// `TAG_TEXTS`
pub const SONG_TEXTS: usize = 19;

extern "C" {
    pub fn anlz_strerror(status: c_int) -> *const c_char;
    pub fn anlz_check(data: *const u8, len: usize, at: *mut usize) -> c_int;
    pub fn anlz_next(data: *const u8, len: usize, at: *mut usize, section: *mut AnlzSection) -> bool;
    pub fn analysis_read_cues(cues: *mut Cues, ext: Bytes, dat: Bytes) -> c_int;
    pub fn analysis_free_cues(cues: *mut Cues);
    pub fn analysis_cues_code_written(code: *mut c_char, list: *const Cue, count: usize) -> bool;
    pub fn grid_read(grid: *mut Grid, ext: Bytes, dat: Bytes) -> c_int;
    pub fn grid_load(grid: *mut Grid, dat_path: *const c_char) -> c_int;
    pub fn grid_free(grid: *mut Grid);
    pub fn export_run(report: *mut Report, request: *const Request) -> bool;
    pub fn export_free(report: *mut Report);
    pub fn export_skip_text(reason: c_int) -> *const c_char;
    pub fn buf_free(b: *mut Buf);
    pub fn buf_add(b: *mut Buf, data: *const c_void, len: usize);
    pub fn contents_read(contents: *mut Contents, root: *const c_char) -> bool;
    pub fn contents_free(contents: *mut Contents);
    pub fn change_run(report: *mut ChangeReport, request: *const ChangeRequest) -> bool;
    pub fn drive_recover(root: *const c_char) -> c_int;
    pub fn drive_space(path: *const c_char, total: *mut u64, available: *mut u64) -> bool;
    pub fn contents_settings(settings: *mut Settings, found: *mut bool, root: *const c_char);
    pub fn contents_delete_settings(root: *const c_char) -> usize;
    pub fn contents_has_settings(root: *const c_char) -> bool;
    pub fn notes_background(root: *const c_char) -> u8;
    pub fn notes_set_background(root: *const c_char, color: u8) -> bool;
    pub fn notes_sync(note: *mut SyncNote, root: *const c_char) -> bool;
    pub fn notes_set_sync(root: *const c_char, note: *const SyncNote) -> bool;
    pub fn notes_free_sync(note: *mut SyncNote);
    pub fn notes_links(root: *const c_char, count: *mut usize) -> *mut NodeLink;
    // Of the C runtime, for the list above.
    pub fn free(list: *mut c_void);
    pub fn unused_find(files: *mut UnusedFiles, root: *const c_char, rule: *const PathRule) -> bool;
    pub fn unused_delete(files: *mut UnusedFiles, root: *const c_char, rule: *const PathRule, paths: *const Text, count: usize) -> bool;
    pub fn unused_free(files: *mut UnusedFiles);
    pub fn edits_find(edits: *mut CueEdits, root: *const c_char) -> bool;
    pub fn edits_free(edits: *mut CueEdits);
    pub fn edits_taken(root: *const c_char, taken: *const Record, count: usize) -> bool;
    pub fn import_music(report: *mut ImportReport, root: *const c_char, path: Text, artist: Text, album: Text, folder: *const c_char) -> bool;
    pub fn import_analysis(report: *mut ImportReport, root: *const c_char, path: Text, folder: *const c_char) -> bool;
    pub fn import_file(report: *mut ImportReport, root: *const c_char, path: Text, to: *const c_char) -> bool;
    pub fn tags_load(tags: *mut SongTags, path: *const c_char) -> bool;
    pub fn tags_free(tags: *mut SongTags);
}

/// The tests stop the library at every step of a change; without them nothing fails here.
#[cfg(debug_assertions)]
#[no_mangle]
extern "C" fn drive_fault() -> bool {
    #[cfg(test)]
    return faults::next();
    #[cfg(not(test))]
    false
}

#[cfg(test)]
pub(crate) mod faults {
    use std::cell::Cell;

    thread_local! {
        /// Fault injection: fail at this step (from 1). With `CRASH`, all later steps fail as well,
        /// as if the program had died there.
        pub(crate) static FAIL_AT: Cell<usize> = const { Cell::new(0) };
        pub(crate) static STEP: Cell<usize> = const { Cell::new(0) };
        pub(crate) static CRASH: Cell<bool> = const { Cell::new(false) };
    }

    /// True lets the step fail.
    pub(super) fn next() -> bool {
        let (step, at) = (STEP.get() + 1, FAIL_AT.get());
        STEP.set(step);
        at == step || (CRASH.get() && at != 0 && at < step)
    }
}

pub const NO_TEXT: Text = Text { s: null(), len: 0 };
pub const NO_BYTES: Bytes = Bytes { data: null(), len: 0 };

pub fn text(s: &str) -> Text {
    Text { s: s.as_ptr().cast(), len: s.len() }
}

pub fn bytes(b: &[u8]) -> Bytes {
    Bytes { data: b.as_ptr(), len: b.len() }
}

/// SAFETY: the text must be one of the library, and be used only while it is there.
pub unsafe fn given<'a>(t: Text) -> std::borrow::Cow<'a, str> {
    if t.len == 0 {
        return "".into();
    }
    String::from_utf8_lossy(std::slice::from_raw_parts(t.s.cast(), t.len))
}

/// Texts in the form the library wants (NFC). They stay where they are until this is dropped.
#[derive(Default)]
pub struct Texts(Vec<String>);

impl Texts {
    pub fn add(&mut self, s: &str) -> Text {
        use unicode_normalization::UnicodeNormalization;
        self.0.push(s.nfc().collect());
        text(&self.0[self.0.len() - 1])
    }
}

pub fn settings(s: &UsbSettings) -> Settings {
    let s = s.clone().normalized();
    [&s.my, &s.my2, &s.dev, &s.djm].map(|from| {
        let mut to = [0; 52];
        to[..from.len()].copy_from_slice(from);
        to
    })
}

/// Whether two paths are the same file on a drive.
///
/// SAFETY: the texts must be ones the library gives.
pub unsafe extern "C" fn same_path(_context: *mut c_void, a: Text, b: Text) -> bool {
    let (a, b) = (given(a), given(b));
    if a.is_ascii() && b.is_ascii() {
        a.eq_ignore_ascii_case(&b)
    } else {
        path_key(&a) == path_key(&b)
    }
}

/// SAFETY: the text and the buffer must be ones the library gives.
unsafe extern "C" fn fold_path(_context: *mut c_void, path: Text, out: *mut Buf) {
    let key = path_key(&given(path));
    buf_add(out, key.as_ptr().cast(), key.len());
}

pub fn path_rule() -> PathRule {
    PathRule { same: Some(same_path), fold: Some(fold_path), context: std::ptr::null_mut() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_beats::{Anchor, Beats};
    use crate::c_key::Answer as KeyAnswer;
    use crate::db::c_database::{DbCue, DbHistory, DbPlaylist, DbRemoved, DbTag, DbTrack};
    use crate::backup::{BackupContents, BackupRequest, BackupUnpacked};
    use crate::db::c_stored::{RuleKey, RuleNames, RuleTag, StoredBeat, StoredCondition, StoredGrid, StoredRule};
    use crate::c_rule::{CRule, RuleTrack};
    use crate::c_order::{CSearch, OrderRow, OrderValue};
    use crate::c_found::{CFound, FoundFile};
    use crate::c_related::{CRelated, RelatedNames, RelatedScores, RelatedTrack};
    use crate::c_sound_file::Sound;
    use crate::drives::{CDrive, Drives, Mount, Mounts};
    use crate::demo::DemoLoop;
    use crate::preview::Playing;
    use crate::c_sound_out::{SoundOutForm, SoundOutOffer};
    use crate::c_edit_file::{EditBeat, EditCensor, EditCue, EditFile, EditPalette, EditPart, EditReading, EditScore, EditSection};
    use crate::itunes::{Itunes, ItunesList, ItunesTrack};
    use crate::playlist_files::{PlaylistEntry, PlaylistFile};
    use crate::c_xml::{CCollection, CollectionItem, CollectionMark, Xml, XmlAttribute};
    use crate::sampler_lib::archive::{CPack, CPackList, CPackMember, CPackTrack};
    use std::mem::{offset_of, size_of};

    extern "C" {
        static recordbox_layout: [usize; 0];
        static recordbox_layout_count: usize;
    }

    /// The same list as in c/tests/layout.c.
    #[test]
    fn layout_is_that_of_the_c_library() {
        macro_rules! layout {
            ($($t:ident: $($f:ident)*;)*) => { vec![$((stringify!($t), "", size_of::<$t>()), $((stringify!($t), stringify!($f), offset_of!($t, $f)),)*)*] };
        }
        let ours = layout! {
            Text: len;
            Buf: len cap failed;
            LibTrack: artist key title analyze_date file_path artwork_path track_no file_size disc_no play_count rating autoload tags tag_count from_drive drive_head drive_texts;
            LibBrowse: category_count sorts sort_count;
            LibNode: parent seq folder name entries entry_count;
            LibHistory: name entries entry_count;
            LibTag: parent pos category name;
            Library: track_count nodes node_count histories history_count tags tag_count device_name has_color_names color_names has_browse browse pages tag_pages blocks failed;
            Contents: sources error;
            PathRule: fold context;
            ChangeRequest: nodes node_count remove_unused tracks track_count histories history_count settings browse device_name color_names paths;
            ChangeReport: removed_tracks problem error;
            UnusedFile: size;
            UnusedFiles: count lib error;
            Cues: count comments;
            CueEdit: source title artist cues exported now;
            CueEdits: count contents;
            Record: value;
            ImportReport: reused missing error;
            SyncNote: playlists playlist_count cues automatic library;
            DbTrack: texts file_size raw_samples duration sample_rate bitrate bit_depth year track_no disc_no play_count rating color autoload analyzed grid_locked key_manual key bpm gain;
            DbCue: track hot slot start end comment color active_loop;
            DbPlaylist: parent seq kind name smart;
            DbTag: parent seq name;
            DbHistory: count name date;
            DbRemoved: time title artist path;
            BackupRequest: library pictures music progress context;
            BackupContents: pictures music missing created list;
            BackupUnpacked: music failed;
            CPackTrack: mode bpm has_bpm location grid;
            CPackList: attr seq parent;
            CPackMember: track;
            CPack: track_count lists list_count members member_count folder texts grids memory;
            XmlAttribute: value;
            Xml: written depth attributes attribute_count wrong error memory list names at rest rest_end;
            CollectionItem: parent text first count;
            CCollection: item_count attributes attribute_count wrong entries xml memory;
            CollectionMark: start end number is_loop colored color;
            StoredBeat: bpm beat;
            StoredGrid: part_count beats beat_count beats_for bar_start memory;
            StoredCondition: value2 field test months;
            StoredRule: count all auto_update memory texts;
            CSearch: memory;
            OrderRow: number second place;
            OrderValue: count;
            Sound: count channels bits rate;
            RelatedTrack: artist remixer original_artist label album genre release_date bpm key year tags tag_count sound has_sound matched;
            RelatedNames: list;
            CRelated: other texts memory scratch bpm key year tags tag_count sound has_sound;
            RelatedScores: era mood association;
            FoundFile: name;
            CFound: count memory paths names;
            Mount: point fs source read_only;
            CDrive: name fs;
            Mounts: count memory text;
            Drives: drives folders;
            ItunesTrack: title artist album genre composer grouping comments bpm ms year rating;
            ItunesList: folder parent tracks count;
            Itunes: track_count lists list_count xml memory;
            DemoLoop: tempo root minor breaks bars;
            Playing: frames rate at gain playing;
            SoundOutOffer: rate rates rate_count channels buffer_least buffer_most;
            SoundOutForm: rate channels buffer bits;
            EditPart: count;
            EditSection: end value value_end;
            EditCue: start end library_id status color color_table loop_numerator loop_denominator comment;
            EditCensor: end id effect on parameters;
            EditScore: beats position volume tempo hot_cues memory_cues censors;
            EditPalette: name score;
            EditBeat: ms;
            EditFile: quantize track uuid title artist album path length_ms tempo bar_offset first_bar beats beat_count score palettes palette_count sections cues censors parameters;
            EditReading: xml memory;
            PlaylistEntry: title artist album genre key date_added bpm duration rating;
            PlaylistFile: count memory text paths;
            RuleTrack: path artist album album_artist genre label remixer original_artist composer comments mix_name grouping file_type date_added release_date bpm duration year key bitrate sample_rate play_count rating color tags tag_count;
            CRule: conditions texts scratch;
            RuleTag: category name;
            RuleKey: name;
            RuleNames: tag_count keys key_count;
            NodeLink: node;
            SongTags: found year track disc picture has_picture png duration_ms sample_rate bitrate bit_depth;
            Anchor: bpm beat;
            Beats: anchors count;
            KeyAnswer: sure checked checked_key checked_sure;
            Grid: count bar_start;
            AnlzSection: data len header_len;
            Beat: bpm beat;
            Cue: start_us end_us color active_loop comment;
            Wave: small rgb bands blue_detail blue_count rgb_detail bands_detail detail_count gain;
            Bytes: len;
            Analysis: samples beats beat_count bar_start cues cue_count wave phrases vocals rekordbox grid_same drive;
            Tag: name;
            Category: tags tag_count;
            Picture: small large;
            Track: file name info tags tag_count analysis picture embedding;
            Node: parent folder name tracks track_count;
            Request: fat32 tracks track_count nodes node_count settings browse device_name color_names categories category_count copy_changed keep_cues remove_nodes remove_node_count remove_unused load load_picture spell same_path progress context;
            Skipped: reason;
            Report: updated removed_lists removed_tracks tracks playlists onelibrary skipped skipped_count error;
        };
        // SAFETY: the array has as many numbers as the count says.
        let theirs = unsafe { std::slice::from_raw_parts(recordbox_layout.as_ptr(), recordbox_layout_count) };
        assert_eq!(ours.len(), theirs.len());
        for ((name, field, n), m) in ours.iter().zip(theirs) {
            assert_eq!(n, m, "{name}.{field}");
        }
    }
}
