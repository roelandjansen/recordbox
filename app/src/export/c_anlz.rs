//! Reading the players' analysis files (ANLZ0000.DAT / .EXT / .2EX) with the C library
//! (`c/src/anlz.h`, `c/src/analysis.h`, `c/src/grid.h`).

use super::c_api::{self as c, bytes, given, Texts};
use crate::model::{BeatGrid, Cue, CueKind};
use std::collections::HashMap;
use std::ffi::{c_char, CStr, CString};
use std::mem::zeroed;
use std::path::Path;

/// SAFETY: `list` must have `len` items, or be NULL with none.
pub(super) unsafe fn items<'a, T>(list: *const T, len: usize) -> &'a [T] {
    if len == 0 {
        return &[];
    }
    std::slice::from_raw_parts(list, len)
}

/// Microseconds, as the library has times.
pub(super) fn us(t: f64) -> u64 {
    (t.max(0.0) * 1e6).round() as u64
}

// ------------------------------------------------------------------------------------------
// Sections
// ------------------------------------------------------------------------------------------

/// Checks that the sections fill the file exactly.
pub fn validate(b: &[u8]) -> Result<(), String> {
    let mut at = 0;
    // SAFETY: the data has the length that is given; messages end with a NUL.
    unsafe {
        match c::anlz_check(b.as_ptr(), b.len(), &mut at) {
            c::ANLZ_OK => Ok(()),
            status => Err(format!("{} (at {at})", CStr::from_ptr(c::anlz_strerror(status)).to_string_lossy())),
        }
    }
}

/// Every top-level section of ANLZ file bytes, in order, up to one that is damaged.
pub fn section_list(b: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut out = vec![];
    let mut at = 0;
    // SAFETY: the data has the length that is given, and each section lies in it.
    unsafe {
        let mut s: c::AnlzSection = zeroed();
        while c::anlz_next(b.as_ptr(), b.len(), &mut at, &mut s) {
            out.push((String::from_utf8_lossy(&s.tag.map(|x| x as u8)[..4]).into_owned(), items(s.data, s.len).to_vec()));
        }
    }
    out
}

/// The same for a file; none when it cannot be read.
pub fn read_section_list(path: &Path) -> Vec<(String, Vec<u8>)> {
    std::fs::read(path).map(|b| section_list(&b)).unwrap_or_default()
}

/// Every top-level section of an ANLZ file, by tag (first occurrence), as raw bytes.
pub fn read_sections(path: &Path) -> HashMap<String, Vec<u8>> {
    let mut out = HashMap::new();
    for (tag, section) in read_section_list(path) {
        out.entry(tag).or_insert(section);
    }
    out
}

// ------------------------------------------------------------------------------------------
// Cues
// ------------------------------------------------------------------------------------------

/// SAFETY: the cue must be one the library gives.
pub(super) unsafe fn cue(from: &c::Cue) -> Cue {
    Cue {
        id: 0,
        track_id: 0,
        kind: if from.slot == c::CUE_MEMORY { CueKind::Memory } else { CueKind::Hot },
        slot: from.slot,
        start: from.start_us as f64 / 1e6,
        end: (from.end_us > from.start_us).then(|| from.end_us as f64 / 1e6),
        color: from.color,
        comment: given(from.comment).into_owned(),
        active_loop: from.active_loop,
    }
}

/// Cues in the form the library wants, for as long as `texts` lives. A drive has hot cues A to H.
pub(super) fn cues_for_drive(cues: &[Cue], texts: &mut Texts) -> Vec<c::Cue> {
    let mut out = vec![];
    for cue in cues {
        let slot = match cue.kind {
            CueKind::Hot if (0..8).contains(&cue.slot) => cue.slot,
            CueKind::Memory => c::CUE_MEMORY,
            _ => continue,
        };
        let end_us = if cue.is_loop() { us(cue.end.unwrap_or(0.0)) } else { 0 };
        out.push(c::Cue { slot, start_us: us(cue.start), end_us, color: cue.color, active_loop: cue.active_loop, comment: texts.add(&cue.comment) });
    }
    out
}

/// Cues stored in a track's analysis files: those of the EXT file (names, colours) when it has any
/// lists, else those of the DAT file. Only the DAT file says that a loop is active.
pub fn read_cues(ext: &[u8], dat: &[u8]) -> Vec<Cue> {
    // SAFETY: a struct of zeros is a valid one, and is used only until it is freed.
    unsafe {
        let mut cues: c::Cues = zeroed();
        let status = c::analysis_read_cues(&mut cues, bytes(ext), bytes(dat));
        let out = if status == c::ANLZ_OK { items(cues.list, cues.count).iter().map(|c| cue(c)).collect() } else { vec![] };
        c::analysis_free_cues(&mut cues);
        out
    }
}

/// The fingerprint Recordbox's own cues get once written to a drive (hot cues A–H, default colours
/// filled in), to tell edits made on a player apart from what Recordbox exported.
pub fn local_cue_fingerprint(cues: &[Cue]) -> String {
    let mut texts = Texts::default();
    let list = cues_for_drive(cues, &mut texts);
    let mut code: [c_char; 17] = [0; 17];
    // SAFETY: the texts live until the end of this function; the code ends with a NUL.
    unsafe {
        if !c::analysis_cues_code_written(code.as_mut_ptr(), list.as_ptr(), list.len()) {
            return String::new();
        }
        CStr::from_ptr(code.as_ptr()).to_string_lossy().into_owned()
    }
}

// ------------------------------------------------------------------------------------------
// Beat grid
// ------------------------------------------------------------------------------------------

/// The grid that `read` gives; None without a usable one.
fn grid(read: impl FnOnce(*mut c::Grid) -> i32) -> Option<BeatGrid> {
    // SAFETY: a struct of zeros is a valid one, and is used only until it is freed.
    unsafe {
        let mut grid: c::Grid = zeroed();
        let status = read(&mut grid);
        let out = (status == c::ANLZ_OK).then(|| {
            let mut g = BeatGrid::from_timed_beats(items(grid.beats, grid.count).iter().map(|b| (b.us as f64 / 1e6, b.bpm, b.beat)).collect());
            g.bar_origin = (grid.bar_start as usize).checked_sub(1);
            g
        });
        c::grid_free(&mut grid);
        out
    }
}

/// The beat grid in the bytes of a track's EXT and DAT files. The EXT file adds the microseconds and
/// the start of bar 1, when it is about the same beats; it can be empty.
pub fn read_grid(ext: &[u8], dat: &[u8]) -> Option<BeatGrid> {
    // SAFETY: the bytes live until the call is over.
    grid(|g| unsafe { c::grid_read(g, bytes(ext), bytes(dat)) })
}

/// The same for the DAT file at a path and the EXT file beside it; the waveforms are not read.
pub fn load_grid(dat: &Path) -> Option<BeatGrid> {
    use std::os::unix::ffi::OsStrExt;
    let path = CString::new(dat.as_os_str().as_bytes()).ok()?;
    // SAFETY: the path ends with a NUL.
    grid(|g| unsafe { c::grid_load(g, path.as_ptr()) })
}
