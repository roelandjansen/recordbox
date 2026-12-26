//! The USB export of the C library (`c/src/export.h`): hands it the tracks and playlists of an
//! [`ExportRequest`]. build.rs builds the library.
//!
//! What is large (waveforms, rekordbox's analysis files, pictures) is made when the library asks
//! for it, one track at a time.

use super::anlz;
use super::names::{decompose, path_key};
use super::usb::{is_3ex, row_key_name, row_tempo, ExportNode, ExportReport, ExportRequest, ExportTrack, Progress};
use crate::model::*;
use anyhow::{anyhow, Result};
use std::any::Any;
use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::ptr::null;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// The structs of the library's header files, field by field. `layout_is_that_of_the_c_library`
/// checks them.
mod c {
    use super::*;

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
        pub settings: [[u8; 52]; 4],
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
        pub error: [c_char; 4096 + 256],
    }

    extern "C" {
        pub fn export_run(report: *mut Report, request: *const Request) -> bool;
        pub fn export_free(report: *mut Report);
        pub fn export_skip_text(reason: c_int) -> *const c_char;
        pub fn buf_add(b: *mut Buf, data: *const c_void, len: usize);
    }
}

/// The tests stop the library at every step of an export; without them nothing fails here.
#[cfg(debug_assertions)]
#[no_mangle]
extern "C" fn drive_fault() -> bool {
    super::journal::c_fault_point()
}

const NO_TEXT: c::Text = c::Text { s: null(), len: 0 };
const NO_BYTES: c::Bytes = c::Bytes { data: null(), len: 0 };

fn text(s: &str) -> c::Text {
    c::Text { s: s.as_ptr().cast(), len: s.len() }
}

fn bytes(b: &[u8]) -> c::Bytes {
    c::Bytes { data: b.as_ptr(), len: b.len() }
}

/// SAFETY: the text must be one the library gave to a callback, and be used only there.
unsafe fn given<'a>(t: c::Text) -> std::borrow::Cow<'a, str> {
    if t.len == 0 {
        return "".into();
    }
    String::from_utf8_lossy(std::slice::from_raw_parts(t.s.cast(), t.len))
}

/// Texts in the form the library wants (NFC). They stay where they are until this is dropped.
#[derive(Default)]
struct Texts(Vec<String>);

impl Texts {
    fn add(&mut self, s: &str) -> c::Text {
        use unicode_normalization::UnicodeNormalization;
        self.0.push(s.nfc().collect());
        text(&self.0[self.0.len() - 1])
    }
}

fn us(t: f64) -> u64 {
    (t.max(0.0) * 1e6).round() as u64
}

fn full_length(t: &Track) -> f64 {
    if t.raw_samples > 0 && t.sample_rate > 0 {
        t.raw_samples as f64 / t.sample_rate as f64
    } else {
        t.duration
    }
}

/// The beats of the whole track.
fn beats_of(et: &ExportTrack) -> Vec<c::Beat> {
    let Some(g) = &et.grid else { return vec![] };
    let end = full_length(&et.track).max(et.track.duration);
    // A supplied sampler loop can end at the next whole millisecond.
    // Keep that closing marker without extrapolating another beat.
    let limit = g.current_list().and_then(|list| list.last()).map(|b| b.0).filter(|&last| last > end && last <= end + 0.001).unwrap_or(end);
    g.beats(limit).iter().map(|b| c::Beat { us: us(b.time), bpm: b.bpm, beat: b.beat }).collect()
}

fn info(t: &Track, grid: Option<&BeatGrid>, texts: &mut Texts) -> c::LibTrack {
    let full = full_length(t);
    let duration = if t.duration <= 0.0 { full } else { t.duration };
    c::LibTrack {
        artist: texts.add(&t.artist),
        album: texts.add(&t.album),
        album_artist: texts.add(&t.album_artist),
        genre: texts.add(&t.genre),
        label: texts.add(&t.label),
        remixer: texts.add(&t.remixer),
        original_artist: texts.add(&t.original_artist),
        composer: texts.add(&t.composer),
        key: texts.add(&row_key_name(t)),
        title: texts.add(&t.display_title()),
        mix_name: texts.add(&t.mix_name),
        comment: texts.add(&t.comment),
        message: texts.add(&t.message),
        lyricist: texts.add(&t.lyricist),
        date_added: texts.add(&t.date_added),
        release_date: texts.add(&t.release_date),
        track_no: t.track_no.max(0) as u32,
        bpm100: row_tempo(grid, full.max(t.duration), t.bpm),
        bitrate: t.bitrate,
        sample_rate: t.sample_rate,
        disc_no: t.disc_no.max(0) as u16,
        year: t.year.clamp(0, 9999) as u16,
        // Whole seconds, cut not rounded (see MECHANICS.md: the two real exports with audio
        // lengths, 172.43 s -> 172 and 128.05 s -> 128, fit both; rekordbox's length is
        // the tag library's whole-second length, which truncates).
        duration: (duration + 1e-6).floor().clamp(0.0, 65535.0) as u16,
        sample_depth: t.bit_depth as u16,
        rating: t.rating,
        color: t.color,
        autoload: t.autoload_hotcue,
        // The library finds these out.
        id: 0,
        analyze_date: NO_TEXT,
        file_path: NO_TEXT,
        analyze_path: NO_TEXT,
        artwork_path: NO_TEXT,
        file_size: 0,
        file_type: 0,
        play_count: 0,
        tags: std::ptr::null_mut(),
        tag_count: 0,
        from_drive: false,
        drive_head: [0; 0x5c],
        drive_texts: [NO_TEXT; 21],
    }
}

/// Playlists and folders one after the other, each folder before what is in it.
fn add_nodes(nodes: &[ExportNode], parent: usize, texts: &mut Texts, out: &mut Vec<c::Node>) {
    for n in nodes {
        out.push(c::Node { id: n.id, parent, folder: n.folder, name: texts.add(&n.name), tracks: n.tracks.as_ptr(), track_count: n.tracks.len() });
        let place = out.len();
        add_nodes(&n.children, place, texts, out);
    }
}

/// What the library has now of one track.
#[derive(Default)]
struct Loaded {
    texts: Texts,
    beats: Vec<c::Beat>,
    cues: Vec<c::Cue>,
    own_wave: HashMap<&'static str, Vec<u8>>,
    wave: Option<c::Wave>,
    phrases: Vec<u8>,
    vocals: Vec<u8>,
    rekordbox: [Vec<u8>; 3],
    embedding: Vec<u8>,
}

/// What the callbacks use.
struct Job<'a> {
    tracks: Vec<&'a ExportTrack>,
    phrases: &'a HashMap<i64, crate::phrase::Structure>,
    progress: &'a dyn Fn(Progress),
    cancel: &'a AtomicBool,
    loaded: Box<Loaded>,
    picture: [Vec<u8>; 2],
    panic: Option<Box<dyn Any + Send>>,
}

impl Job<'_> {
    fn load(&mut self, index: usize, out: &mut c::Track) {
        let et = self.tracks[index];
        self.loaded = Box::default();
        let l = &mut *self.loaded;

        l.beats = beats_of(et);
        for cue in &et.cues {
            let slot = match cue.kind {
                CueKind::Hot if (0..8).contains(&cue.slot) => cue.slot,
                CueKind::Memory => c::CUE_MEMORY,
                _ => continue,
            };
            let end_us = if cue.is_loop() { us(cue.end.unwrap_or(0.0)) } else { 0 };
            l.cues.push(c::Cue { slot, start_us: us(cue.start), end_us, color: cue.color, active_loop: cue.active_loop, comment: l.texts.add(&cue.comment) });
        }

        // rekordbox's own analysis; the user's own phrases (PHRASE EDIT) go before those in it.
        if let Some(base) = &et.rb_anlz {
            for (i, ext) in ["DAT", "EXT", "2EX"].into_iter().enumerate() {
                l.rekordbox[i] = anlz::for_device(&base.with_extension(ext), et.phrases.is_some());
            }
            // rekordbox 7's fourth analysis file (.3EX: not a tagged-section file but a MessagePack
            // map {"embedding": {...}} of floating-point vectors, see MECHANICS.md). Recordbox
            // cannot compute it; for a track synced from the rekordbox library its own file goes
            // along unchanged, next to the other three.
            l.embedding = std::fs::read(base.with_extension("3EX")).ok().filter(|b| is_3ex(b)).unwrap_or_default();
        }

        let there: Vec<String> = l.rekordbox.iter().flat_map(|b| anlz::section_list(b)).map(|s| s.0).collect();
        let empty = Waveform::default();
        l.own_wave = anlz::own_waves(et.wave.as_ref().unwrap_or(&empty), et.track.raw_samples, et.track.sample_rate, &|tag| !there.iter().any(|t| t == tag));
        let own = |tag: &str| l.own_wave.get(tag);
        let data = |tag: &str| own(tag).map_or(null(), |b| b.as_ptr());
        let columns = |tag: &str, size: usize| own(tag).map_or(0, |b| b.len() / size);
        let gain = own("PWVC").map_or([0; 3], |b| [0, 2, 4].map(|i| u16::from_be_bytes([b[i], b[i + 1]])));
        l.wave = Some(c::Wave {
            blue: data("PWAV"),
            small: data("PWV2"),
            rgb: data("PWV4"),
            bands: data("PWV6"),
            blue_detail: data("PWV3"),
            blue_count: columns("PWV3", 1),
            rgb_detail: data("PWV5"),
            bands_detail: data("PWV7"),
            // Both have the same columns, when both are here.
            detail_count: columns("PWV5", 2).max(columns("PWV7", 3)),
            gain,
        });

        l.phrases = self.phrases.get(&et.track.id).map(crate::phrase::pssi).unwrap_or_default();
        if let Some(levels) = &et.vocal {
            l.vocals = anlz::pvdi(levels);
            anlz::scramble_pvdi(&mut l.vocals);
        }

        out.analysis = c::Analysis {
            path: NO_TEXT,
            samples: et.track.raw_samples,
            beats: l.beats.as_ptr(),
            beat_count: l.beats.len(),
            bar_start: et.grid.as_ref().and_then(|g| g.bar_origin).map_or(0, |i| i as u32 + 1),
            cues: l.cues.as_ptr(),
            cue_count: l.cues.len(),
            wave: l.wave.as_ref().map_or(null(), |w| w as *const _),
            phrases: bytes(&l.phrases),
            vocals: bytes(&l.vocals),
            rekordbox: [bytes(&l.rekordbox[0]), bytes(&l.rekordbox[1]), bytes(&l.rekordbox[2])],
            grid_same: et.grid_same,
            drive: [NO_BYTES; 3],
        };
        out.embedding = bytes(&l.embedding);
        // A picture is known by the hash of its file, so the tracks of an album share one.
        let artwork = &et.track.artwork;
        if let Some(hash) = (!artwork.is_empty()).then(|| super::journal::sha256_file(Path::new(artwork)).ok()).flatten() {
            out.picture.key = l.texts.add(&super::usb::hex(hash));
        }
    }

    /// Makes both sizes; a picture that cannot be read is left out.
    fn load_picture(&mut self, index: usize, out: &mut c::Picture) {
        let Some(sizes) = picture_sizes(&self.tracks[index].track.artwork) else { return };
        self.picture = sizes;
        out.small = bytes(&self.picture[0]);
        out.large = bytes(&self.picture[1]);
    }

    /// False stops the export.
    fn step(&mut self, done: usize, total: usize) -> bool {
        if self.cancel.load(Relaxed) {
            return false;
        }
        let text = match self.tracks.get(done) {
            Some(et) => format!("Transferring {} ({} remaining)", et.track.display_title(), total - done),
            None => "Write to the device".into(),
        };
        (self.progress)(Progress::Step { done, total, text });
        true
    }
}

fn picture_sizes(path: &str) -> Option<[Vec<u8>; 2]> {
    let img = image::open(path).ok()?;
    let mut out = [vec![], vec![]];
    for (b, size) in out.iter_mut().zip([80, 240]) {
        let small = img.resize_to_fill(size, size, image::imageops::FilterType::Triangle).to_rgb8();
        small.write_to(&mut std::io::Cursor::new(b), image::ImageFormat::Jpeg).ok()?;
    }
    Some(out)
}

/// Runs a callback. A panic must not go through the library: it stops the export, and goes on
/// from [`run`] when everything was put back.
///
/// SAFETY: `context` must be the one [`run`] gives to the library.
unsafe fn call<T>(context: *mut c_void, stopped: T, f: impl FnOnce(&mut Job) -> T) -> T {
    let job = &mut *context.cast::<Job>();
    if job.panic.is_some() {
        return stopped;
    }
    match catch_unwind(AssertUnwindSafe(|| f(job))) {
        Ok(r) => r,
        Err(p) => {
            job.panic = Some(p);
            stopped
        }
    }
}

unsafe extern "C" fn load(context: *mut c_void, index: usize, track: *mut c::Track) -> bool {
    call(context, false, |job| {
        job.load(index, &mut *track);
        true
    })
}

unsafe extern "C" fn load_picture(context: *mut c_void, index: usize, picture: *mut c::Picture) -> bool {
    call(context, false, |job| {
        job.load_picture(index, &mut *picture);
        true
    })
}

unsafe extern "C" fn progress(context: *mut c_void, done: usize, total: usize) -> bool {
    call(context, false, |job| job.step(done, total))
}

/// Names on HFS+ are decomposed.
unsafe extern "C" fn spell(context: *mut c_void, path: *mut c::Buf) {
    call(context, (), |_| {
        let given = given(c::Text { s: (*path).data.cast(), len: (*path).len });
        let spelled = decompose(&given);
        (*path).len = 0;
        c::buf_add(path, spelled.as_ptr().cast(), spelled.len());
    })
}

unsafe extern "C" fn same_path(context: *mut c_void, a: c::Text, b: c::Text) -> bool {
    call(context, false, |_| {
        let (a, b) = (given(a), given(b));
        if a.is_ascii() && b.is_ascii() {
            a.eq_ignore_ascii_case(&b)
        } else {
            path_key(&a) == path_key(&b)
        }
    })
}

fn settings(req: &ExportRequest) -> [[u8; 52]; 4] {
    let s = req.settings.clone().normalized();
    [&s.my, &s.my2, &s.dev, &s.djm].map(|from| {
        let mut to = [0; 52];
        to[..from.len()].copy_from_slice(from);
        to
    })
}

/// The app's words for what went wrong.
fn error_text(why: &str) -> String {
    match why {
        "the export was stopped" => "Export was stopped. The device library was not changed, and files copied by this export were removed.".into(),
        "not enough space on the drive" => "Not enough space available on the device".into(),
        "a drive cannot have more than 1000 playlists and folders" => "The number of lists and folders cannot exceed 1000 on one USB device.".into(),
        _ => format!("The export failed: {why}"),
    }
}

/// Does the export; the drive is changed completely or not at all. Every track that needs it has
/// its analysis already. Also returns whether the drive has a OneLibrary database, which is not
/// changed.
pub fn run(req: &ExportRequest, phrases: &HashMap<i64, crate::phrase::Structure>, progress_fn: &dyn Fn(Progress), cancel: &AtomicBool) -> Result<(ExportReport, bool)> {
    use std::os::unix::ffi::OsStrExt;

    let mut job = Job { tracks: req.tracks.values().collect(), phrases, progress: progress_fn, cancel, loaded: Box::default(), picture: Default::default(), panic: None };
    // In the order in which the library asks for them.
    job.tracks.sort_by_key(|t| t.track.id);

    let mut texts = Texts::default();
    let root = CString::new(req.root.as_os_str().as_bytes())?;
    // A path with a NUL is no file, and neither is an empty one.
    let files: Vec<CString> = job.tracks.iter().map(|t| CString::new(t.track.path.as_str()).unwrap_or_default()).collect();
    let tags: Vec<Vec<c::Tag>> = job.tracks.iter().map(|t| t.tags.iter().map(|(category, name)| c::Tag { category: texts.add(category), name: texts.add(name) }).collect()).collect();
    let tracks: Vec<c::Track> = job
        .tracks
        .iter()
        .enumerate()
        .map(|(i, et)| c::Track {
            id: et.track.id,
            file: files[i].as_ptr(),
            name: texts.add(&Path::new(&et.track.path).file_name().unwrap_or_default().to_string_lossy()),
            info: info(&et.track, et.grid.as_ref(), &mut texts),
            tags: tags[i].as_ptr(),
            tag_count: tags[i].len(),
            analysis: c::Analysis {
                path: NO_TEXT,
                samples: 0,
                beats: null(),
                beat_count: 0,
                bar_start: 0,
                cues: null(),
                cue_count: 0,
                wave: null(),
                phrases: NO_BYTES,
                vocals: NO_BYTES,
                rekordbox: [NO_BYTES; 3],
                grid_same: false,
                drive: [NO_BYTES; 3],
            },
            picture: c::Picture { key: NO_TEXT, small: NO_BYTES, large: NO_BYTES },
            embedding: NO_BYTES,
        })
        .collect();
    let mut nodes = vec![];
    add_nodes(&req.nodes, 0, &mut texts, &mut nodes);

    let tag_names: Vec<Vec<c::Text>> = req.tag_categories.iter().map(|(_, tags)| tags.iter().map(|t| texts.add(t)).collect()).collect();
    let categories: Vec<c::Category> = req.tag_categories.iter().zip(&tag_names).map(|((name, _), tags)| c::Category { name: texts.add(name), tags: tags.as_ptr(), tag_count: tags.len() }).collect();
    let device_name = req.device_name.as_ref().map(|n| texts.add(n));
    let color_names: Option<Vec<c::Text>> = req.color_names.as_ref().filter(|n| n.len() == 8).map(|names| names.iter().map(|n| texts.add(n)).collect());
    let browse = c::LibBrowse { categories: req.browse.categories.as_ptr(), category_count: req.browse.categories.len(), sorts: req.browse.sorts.as_ptr(), sort_count: req.browse.sorts.len() };

    let request = c::Request {
        root: root.as_ptr(),
        fat32: req.fs == "msdos",
        tracks: tracks.as_ptr(),
        track_count: tracks.len(),
        nodes: nodes.as_ptr(),
        node_count: nodes.len(),
        settings: settings(req),
        browse: &browse,
        device_name: device_name.as_ref().map_or(null(), |t| t as *const _),
        color_names: color_names.as_ref().map_or(null(), |n| n.as_ptr()),
        categories: categories.as_ptr(),
        category_count: categories.len(),
        copy_changed: req.recopy_changed,
        keep_cues: req.keep_device_cues,
        remove_nodes: req.remove_nodes.as_ptr(),
        remove_node_count: req.remove_nodes.len(),
        remove_unused: req.delete_unreferenced,
        load: Some(load),
        load_picture: Some(load_picture),
        spell: super::names::fs_decomposes(&req.fs).then_some(spell as _),
        same_path: Some(same_path),
        progress: Some(progress),
        context: (&mut job as *mut Job).cast(),
    };
    let mut report = Box::new(std::mem::MaybeUninit::<c::Report>::zeroed());
    // SAFETY: a report of zeros is a valid one. All the request points to lives until the end of
    // this function, and `job` is used by the callbacks only until the call returns.
    let (ok, given, skipped, error) = unsafe {
        let ok = c::export_run(report.as_mut_ptr(), &request);
        let r = report.assume_init_mut();
        let given = ExportReport { copied: r.copied, updated: r.updated, removed_lists: r.removed_lists, removed_tracks: r.removed_tracks, skipped: vec![], tracks_on_device: r.tracks, playlists_on_device: r.playlists };
        let skipped: Vec<(i64, String)> = (0..r.skipped_count).map(|i| &*r.skipped.add(i)).map(|s| (s.id, CStr::from_ptr(c::export_skip_text(s.reason)).to_string_lossy().into_owned())).collect();
        let error = CStr::from_ptr(r.error.as_ptr()).to_string_lossy().into_owned();
        let onelibrary = r.onelibrary;
        c::export_free(r);
        (ok, (given, onelibrary), skipped, error)
    };
    if let Some(p) = job.panic.take() {
        std::panic::resume_unwind(p);
    }
    if !ok {
        return Err(anyhow!(error_text(&error)));
    }
    let (mut result, onelibrary) = given;
    result.skipped = skipped.into_iter().filter_map(|(id, why)| req.tracks.get(&id).map(|t| format!("{} ({why})", t.track.display_title()))).collect();
    Ok((result, onelibrary))
}

#[cfg(test)]
mod tests {
    use super::c::*;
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
