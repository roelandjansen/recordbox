//! The players' analysis files as the app wrote and read them in Rust before it used the C library:
//! the reference for tests/parity.sh, and for tests of the app that need such files.

pub use super::anlz::*;
use super::anlz::{file, measured_section, padded_frames, pwav, pwv2, pwv3, pwv4, pwv5, pwv6, pwv7, pwvc, section};
use crate::model::{Beat, BeatGrid, Cue, CueKind, Waveform};

/// Section tags Recordbox writes itself (or deliberately drops when the grid changed).
const KNOWN_TAGS: [&str; 16] = ["PPTH", "PVBR", "PQTZ", "PWAV", "PWV2", "PCOB", "PWV3", "PCO2", "PQT2", "PWV5", "PWV4", "PSSI", "PWV7", "PWV6", "PWVC", "PVDI"];
/// Sections that depend only on the audio, so a copy already on the drive stays valid.
const AUDIO_TAGS: [&str; 10] = ["PVBR", "PWAV", "PWV2", "PWV3", "PWV4", "PWV5", "PWV6", "PWV7", "PWVC", "PVDI"];

fn ppth(path: &str) -> Vec<u8> {
    let mut body = vec![];
    for u in path.encode_utf16() {
        body.extend_from_slice(&u.to_be_bytes());
    }
    body.extend_from_slice(&[0, 0]);
    section(b"PPTH", &(body.len() as u32).to_be_bytes(), &body)
}

/// The path in a PPTH section: header 16 bytes with the byte length of the UTF-16BE path
/// (including its terminating NUL) at 12. None when the lengths disagree or the text is not
/// NUL-terminated UTF-16.
pub fn parse_ppth(sec: &[u8]) -> Option<String> {
    if sec.get(..4)? != b"PPTH" {
        return None;
    }
    let hl = u32::from_be_bytes(sec.get(4..8)?.try_into().ok()?) as usize;
    let total = u32::from_be_bytes(sec.get(8..12)?.try_into().ok()?) as usize;
    let n = u32::from_be_bytes(sec.get(12..16)?.try_into().ok()?) as usize;
    if hl != 16 || total != hl + n || n < 2 || n % 2 != 0 || total > sec.len() {
        return None;
    }
    let units: Vec<u16> = sec[16..16 + n].chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
    if *units.last()? != 0 {
        return None;
    }
    String::from_utf16(&units[..units.len() - 1]).ok()
}

/// Seek index: 400 zero entries followed by the total sample count of the file's full decode
/// (observed in the original's files for 108 local tracks).
fn pvbr(raw_samples: u64) -> Vec<u8> {
    let mut body = vec![0u8; 1600];
    body.extend_from_slice(&(raw_samples.min(u32::MAX as u64) as u32).to_be_bytes());
    section(b"PVBR", &0u32.to_be_bytes(), &body)
}

fn pqtz(beats: &[Beat]) -> Vec<u8> {
    let mut h = vec![];
    h.extend_from_slice(&0u32.to_be_bytes());
    h.extend_from_slice(&0x0008_0000u32.to_be_bytes());
    h.extend_from_slice(&(beats.len() as u32).to_be_bytes());
    let mut body = Vec::with_capacity(beats.len() * 8);
    for b in beats {
        body.extend_from_slice(&(b.beat as u16).to_be_bytes());
        body.extend_from_slice(&((b.bpm * 100.0).round() as u16).to_be_bytes());
        // Whole milliseconds, cut not rounded: the sub-millisecond part goes to PQT2 (in real
        // files PQTZ time + PQT2 fraction gives evenly spaced beats; e.g. 1900.861 ms is
        // stored as 1900 and 861).
        body.extend_from_slice(&ms(b.time).to_be_bytes());
    }
    section(b"PQTZ", &h, &body)
}

/// The (beat number, tempo × 100, milliseconds) entries of a PQTZ section.
pub fn pqtz_entries(sec: &[u8]) -> Vec<(u16, u16, u32)> {
    if sec.len() < 24 || &sec[..4] != b"PQTZ" {
        return vec![];
    }
    let n = u32::from_be_bytes(sec[20..24].try_into().unwrap()) as usize;
    if sec[4..8] != 24u32.to_be_bytes() || sec[8..12] != (sec.len() as u32).to_be_bytes()
        || sec.len() - 24 != n * 8 {
        return vec![];
    }
    sec[24..].chunks_exact(8)
        .map(|e| (u16::from_be_bytes([e[0], e[1]]), u16::from_be_bytes([e[2], e[3]]), u32::from_be_bytes([e[4], e[5], e[6], e[7]])))
        .collect()
}

/// Extended beat grid (PQT2, in the .EXT file), derived from the PQTZ entries of the same
/// track. Layout established from 102 real files (rekordcrate's demo export and 100 local
/// rekordbox 7 analysis files), every one of which this function reproduces byte for byte
/// from its own PQTZ entries and fractions:
///
/// | offset | content |
/// |---|---|
/// | 12 | u32 0 |
/// | 16 | u32 0x01000002 |
/// | 20 | u32 0 |
/// | 24 | the first PQTZ entry (beat u16, tempo u16, ms u32) |
/// | 32 | the last PQTZ entry |
/// | 40 | u32 number of beats |
/// | 44 | u32 sum over all PQTZ entries of beat + tempo + ms |
/// | 48 | u32 beat index + 1 of the explicit bar origin, 0 for automatic |
/// | 52 | u32 reserved |
/// | 56 | one u16 per beat: the beat time's microseconds within its millisecond (0–999) |
///
/// `fractions` holds that last value per beat (missing ones are written as 0). Nothing in the
/// section is left underived; files with several tempos were not among the real samples, so
/// that the two header entries stay "first" and "last" there is an assumption.
pub fn pqt2(entries: &[(u16, u16, u32)], fractions: &[u16]) -> Vec<u8> {
    let mut h = vec![];
    h.extend_from_slice(&0u32.to_be_bytes());
    h.extend_from_slice(&0x0100_0002u32.to_be_bytes());
    h.extend_from_slice(&0u32.to_be_bytes());
    for e in [entries.first(), entries.last()] {
        let (beat, tempo, time) = e.copied().unwrap_or((0, 0, 0));
        h.extend_from_slice(&beat.to_be_bytes());
        h.extend_from_slice(&tempo.to_be_bytes());
        h.extend_from_slice(&time.to_be_bytes());
    }
    h.extend_from_slice(&(entries.len() as u32).to_be_bytes());
    let sum = entries.iter().fold(0u32, |a, e| a.wrapping_add(e.0 as u32).wrapping_add(e.1 as u32).wrapping_add(e.2));
    h.extend_from_slice(&sum.to_be_bytes());
    h.extend_from_slice(&[0u8; 8]);
    let mut body = Vec::with_capacity(entries.len() * 2);
    for i in 0..entries.len() {
        body.extend_from_slice(&fractions.get(i).copied().unwrap_or(0).min(999).to_be_bytes());
    }
    section(b"PQT2", &h, &body)
}

/// Check the count, endpoint entries and checksum, including when a stale
/// EXT file has exactly the same number of beats as the current DAT.
pub(super) fn pqt2_matches(entries: &[(u16, u16, u32)], sec: &[u8]) -> bool {
    sec.len() == 56 + entries.len() * 2
        && sec[..48] == pqt2(entries, &[])[..48]
        && sec[56..].chunks_exact(2).all(|c| u16::from_be_bytes([c[0], c[1]]) < 1000)
}

/// Manually edited grids can have just the header with a 1.1 position.
/// No beat list or fractional timing data is present in that case.
pub(super) fn offset_only(sec: &[u8]) -> bool {
    sec.len() == 56
        && &sec[..4] == b"PQT2"
        && sec[4..8] == 56u32.to_be_bytes()
        && sec[8..12] == 56u32.to_be_bytes()
        && sec[24..48].iter().all(|b| *b == 0)
}

/// The per-beat microsecond fractions stored in a PQT2 section.
pub fn pqt2_fractions(sec: &[u8]) -> Vec<u16> {
    if sec.len() < 56 || &sec[..4] != b"PQT2" {
        return vec![];
    }
    sec[56..].chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect()
}

/// Microseconds within the millisecond (0–999).
fn micros(t: f64) -> u16 {
    ((t.max(0.0) * 1e6).round() as u64 % 1000) as u16
}

/// A loop's length as a rekordbox beat-loop size (numerator, denominator), when it is one of
/// the sizes the players and rekordbox offer (1/64 … 512 beats) at the grid's tempo there, to
/// within a millisecond (and 2 % for the shortest). None for any other length: rekordbox
/// writes 0/0 unless both parts are set.
pub fn beat_loop_size(start: f64, end: f64, beats: &[Beat]) -> Option<(u16, u16)> {
    if beats.is_empty() || end <= start {
        return None;
    }
    let near = beats.iter().min_by(|a, b| (a.time - start).abs().partial_cmp(&(b.time - start).abs()).unwrap())?;
    if near.bpm <= 0.0 {
        return None;
    }
    let beat = 60.0 / near.bpm;
    let len = end - start;
    for p in -6i32..=9 {
        let size = 2f64.powi(p) * beat;
        if (len - size).abs() <= 0.0011_f64.min(size * 0.02).max(0.0002) {
            return Some(if p >= 0 { (1 << p, 1) } else { (1, 1 << -p) });
        }
    }
    None
}

/// Legacy cue list (PCOB with PCPT entries).
fn pcob(hot: bool, cues: &[&Cue]) -> Vec<u8> {
    let mut body = vec![];
    let n = cues.len();
    for (i, c) in cues.iter().enumerate() {
        let mut e = vec![];
        e.extend_from_slice(&(if hot { (c.slot + 1) as u32 } else { 0 }).to_be_bytes());
        e.extend_from_slice(&(if c.active_loop { 4u32 } else { 0 }).to_be_bytes());
        // Offsets 20/22 are 1/0 (RF-07). Offsets 24/26 link memory records to their
        // neighbours in destination order; hot cues keep 0xffff in both.
        e.extend_from_slice(&0x0001_0000u32.to_be_bytes());
        let (prev, next) = if hot { (0xffff, 0xffff) } else { (if i == 0 { 0xffff } else { (i - 1) as u16 }, if i + 1 == n { 0xffff } else { (i + 1) as u16 }) };
        e.extend_from_slice(&prev.to_be_bytes());
        e.extend_from_slice(&next.to_be_bytes());
        let mut rest = vec![];
        rest.push(if c.is_loop() { 2 } else { 1 });
        rest.push(0);
        rest.extend_from_slice(&1000u16.to_be_bytes());
        rest.extend_from_slice(&ms(c.start).to_be_bytes());
        rest.extend_from_slice(&(if c.is_loop() { ms(c.end.unwrap()) } else { 0xffff_ffff }).to_be_bytes());
        rest.extend_from_slice(&[0u8; 16]);
        body.extend_from_slice(&section(b"PCPT", &e, &rest));
    }
    let mut h = vec![];
    h.extend_from_slice(&(hot as u32).to_be_bytes());
    h.extend_from_slice(&0u16.to_be_bytes());
    h.extend_from_slice(&(n as u16).to_be_bytes());
    h.extend_from_slice(&0xffff_ffffu32.to_be_bytes());
    section(b"PCOB", &h, &body)
}

/// Extended cue list (PCO2 with PCP2 entries) carrying colours and comments.
///
/// PCP2 record (88 bytes + comment), per rekordcrate and rekordbox-rea's
/// cue-export-projection report: 12 slot, 16 type, 18 the constant 1000, 20 start ms, 24 end ms,
/// 28 memory-cue colour, 29 the constant 1, 30/32 the microseconds within the millisecond of
/// start and end (each 0–999), 34 zero, 36/38 beat-loop size numerator/denominator (both set
/// or both zero), 40 comment byte count, then the comment, palette index + RGB, and 40 bytes
/// of seek data (for each end: sample position and byte offset of the audio frame to seek to
/// and its length). rekordbox copies the seek data only when its own decoder recorded it; it
/// cannot be derived without that decoder, so it is written as zeros, which is also what
/// rekordbox writes for a cue without it. The one real record available (rekordcrate's
/// test, a cue at 287,479 ms) carries sample position 0xc17000, byte offset 0x2307761 and
/// frame length 0x1000 there.
fn pco2(hot: bool, cues: &[&Cue], beats: &[Beat]) -> Vec<u8> {
    let mut body = vec![];
    for c in cues {
        let mut e = vec![];
        e.extend_from_slice(&(if hot { (c.slot + 1) as u32 } else { 0 }).to_be_bytes());
        let mut r = vec![];
        r.push(if c.is_loop() { 2 } else { 1 });
        r.push(0);
        r.extend_from_slice(&1000u16.to_be_bytes());
        r.extend_from_slice(&ms(c.start).to_be_bytes());
        r.extend_from_slice(&(if c.is_loop() { ms(c.end.unwrap()) } else { 0xffff_ffff }).to_be_bytes());
        // Memory cue colour (track colour ids 0..8); hot cues use the fields further on.
        // Byte 29 is always 1 in the original's converter.
        r.push(if hot { 0 } else { c.color });
        r.push(1);
        r.extend_from_slice(&micros(c.start).to_be_bytes());
        r.extend_from_slice(&(if c.is_loop() { micros(c.end.unwrap()) } else { 0 }).to_be_bytes());
        r.extend_from_slice(&0u16.to_be_bytes());
        let (num, den) = if c.is_loop() { beat_loop_size(c.start, c.end.unwrap(), beats).unwrap_or((0, 0)) } else { (0, 0) };
        r.extend_from_slice(&num.to_be_bytes());
        r.extend_from_slice(&den.to_be_bytes());
        let mut cm: Vec<u8> = vec![];
        if !c.comment.is_empty() {
            for u in c.comment.encode_utf16() {
                cm.extend_from_slice(&u.to_be_bytes());
            }
            cm.extend_from_slice(&[0, 0]);
        }
        r.extend_from_slice(&(cm.len() as u32).to_be_bytes());
        r.extend_from_slice(&cm);
        if hot {
            // Explicit palette indices 1–64 keep their index; RGB comes from the device palette.
            let idx = if (1..=64).contains(&c.color) { c.color } else { crate::model::hotcue_default_color(c.slot, c.is_loop()) };
            let rgb = crate::model::device_rgb(idx);
            r.push(idx);
            r.extend_from_slice(&rgb);
        } else {
            r.extend_from_slice(&[0, 0, 0, 0]);
        }
        // Seek data (four u64, two u32): not derivable here, zero as for a cue without it.
        r.extend_from_slice(&[0u8; 40]);
        body.extend_from_slice(&section(b"PCP2", &e, &r));
    }
    let mut h = vec![];
    h.extend_from_slice(&(hot as u32).to_be_bytes());
    h.extend_from_slice(&(cues.len() as u16).to_be_bytes());
    h.extend_from_slice(&0u16.to_be_bytes());
    section(b"PCO2", &h, &body)
}

pub struct AnlzFiles {
    pub dat: Vec<u8>,
    pub ext: Vec<u8>,
    pub ex2: Vec<u8>,
}

/// Build the three analysis files. `usb_path` is the media path on the drive
/// (e.g. "/Contents/Artist/Album/file.mp3"). Hot cues beyond H are not exported.
/// `raw_samples`/`sample_rate`: the file's full decoded length, which the original uses for the
/// seek index total and the number of detail waveform frames (0 = unknown, use the waveform).
pub fn build(usb_path: &str, beats: &[Beat], wave: &Waveform, cues: &[Cue], raw_samples: u64, sample_rate: u32) -> AnlzFiles {
    build_with(usb_path, beats, wave, cues, raw_samples, sample_rate, None)
}

/// Sections taken from rekordbox's own analysis of the same audio file (for tracks synced from
/// the rekordbox library). Waveforms, the VBR seek index and vocal detection always apply; the
/// beat grid, extended grid (PQT2) and phrases (PSSI) only when `grid_same` (the track's grid
/// is still the one rekordbox analysed, since phrases are counted in its beats).
pub struct Overrides {
    pub sections: std::collections::HashMap<String, Vec<u8>>,
    pub grid_same: bool,
    /// Zero-based beat explicitly chosen as bar 1.
    pub bar_origin: Option<usize>,
    /// Recordbox's own phrase section (unmasked), used when rekordbox's can't be.
    pub pssi: Option<Vec<u8>>,
    /// The track's analysis files already on the drive, by extension ("DAT", "EXT", "2EX"), in
    /// file order. Audio-derived sections fall back to these, and sections Recordbox does not
    /// know are carried over unchanged.
    pub device: std::collections::HashMap<&'static str, Vec<(String, Vec<u8>)>>,
    /// Recordbox's own vocal section, used when rekordbox's is not available.
    pub pvdi: Option<Vec<u8>>,
}

/// Every top-level section of an ANLZ file in order, including repeated tags.
pub fn read_section_list(path: &std::path::Path) -> Vec<(String, Vec<u8>)> {
    std::fs::read(path).map(|b| section_list(&b)).unwrap_or_default()
}

/// Sections of a file on a drive, only when its framing is valid (a damaged file's pieces are
/// not carried into a new one).
pub fn read_valid_section_list(path: &std::path::Path) -> Vec<(String, Vec<u8>)> {
    match std::fs::read(path) {
        Ok(b) if validate(&b).is_ok() => section_list(&b),
        _ => vec![],
    }
}

/// Check an ANLZ file's framing: the PMAI header (28 bytes, declared total = file length) and
/// every section's header and total lengths lying inside the file and tiling it exactly.
pub fn validate(b: &[u8]) -> Result<(), String> {
    let be32 = |o: usize| -> Option<usize> { Some(u32::from_be_bytes(b.get(o..o + 4)?.try_into().ok()?) as usize) };
    if b.len() < 28 || &b[..4] != b"PMAI" {
        return Err("not an analysis file".into());
    }
    let (hl, total) = (be32(4).unwrap_or(0), be32(8).unwrap_or(0));
    if hl != 28 {
        return Err(format!("header length {hl}, expected 28"));
    }
    if total != b.len() {
        return Err(format!("declares {total} bytes, file has {}", b.len()));
    }
    // The first section is the file's path.
    if b.len() >= hl + 12 && &b[hl..hl + 4] == b"PPTH" {
        let st = be32(hl + 8).unwrap_or(0);
        if b.len() < hl + st || parse_ppth(&b[hl..hl + st]).is_none() {
            return Err("the path section (PPTH) is malformed".into());
        }
    }
    let mut i = hl;
    while i < b.len() {
        let (Some(shl), Some(st)) = (be32(i + 4), be32(i + 8)) else { return Err(format!("section at {i} is cut short")) };
        if st < 12 || shl < 12 || shl > st || i + st > b.len() {
            return Err(format!("section {} at {i} has header {shl} / total {st} outside the file", String::from_utf8_lossy(&b[i..(i + 4).min(b.len())])));
        }
        i += st;
    }
    Ok(())
}

/// Every top-level section of ANLZ file bytes, in order.
pub fn section_list(b: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    if b.len() < 12 || &b[..4] != b"PMAI" {
        return out;
    }
    let be32 = |o: usize| -> Option<usize> { Some(u32::from_be_bytes(b.get(o..o + 4)?.try_into().ok()?) as usize) };
    let mut i = be32(4).unwrap_or(b.len());
    while i + 12 <= b.len() {
        let Some(total) = be32(i + 8) else { break };
        if total < 12 || i + total > b.len() {
            break;
        }
        out.push((String::from_utf8_lossy(&b[i..i + 4]).to_string(), b[i..i + total].to_vec()));
        i += total;
    }
    out
}

/// Every top-level section of an ANLZ file, by tag (first occurrence), as raw bytes.
pub fn read_sections(path: &std::path::Path) -> std::collections::HashMap<String, Vec<u8>> {
    let mut out = std::collections::HashMap::new();
    let Ok(b) = std::fs::read(path) else { return out };
    if b.len() < 12 || &b[..4] != b"PMAI" {
        return out;
    }
    let be32 = |o: usize| -> Option<usize> { Some(u32::from_be_bytes(b.get(o..o + 4)?.try_into().ok()?) as usize) };
    let mut i = be32(4).unwrap_or(b.len());
    while i + 12 <= b.len() {
        let Some(total) = be32(i + 8) else { break };
        if total < 12 || i + total > b.len() {
            break;
        }
        let tag = String::from_utf8_lossy(&b[i..i + 4]).to_string();
        out.entry(tag).or_insert_with(|| b[i..i + total].to_vec());
        i += total;
    }
    out
}

/// Cues stored in a track's analysis files: the EXT file's PCO2 lists (names, colours) when
/// present, else the DAT file's PCOB lists.
/// Only the DAT lists say that a loop is active, so that comes from there in either case.
pub fn parse_cues(ext: &[(String, Vec<u8>)], dat: &[(String, Vec<u8>)]) -> Vec<Cue> {
    let be32 = |b: &[u8], o: usize| -> Option<u32> { Some(u32::from_be_bytes(b.get(o..o + 4)?.try_into().ok()?)) };
    let mut out = vec![];
    let mk = |hot: u32, kind: u8, start: u32, end: u32, color: u8, comment: String| Cue {
        id: 0,
        track_id: 0,
        kind: if hot > 0 { CueKind::Hot } else { CueKind::Memory },
        slot: if hot > 0 { hot as i32 - 1 } else { -1 },
        start: start as f64 / 1000.0,
        end: (kind == 2 && end != u32::MAX).then(|| end as f64 / 1000.0),
        color,
        comment,
        active_loop: false,
    };
    let entries = |sec: &[u8]| -> Vec<Vec<u8>> {
        let mut v = vec![];
        let mut i = be32(sec, 4).unwrap_or(u32::MAX) as usize;
        while i + 12 <= sec.len() {
            let Some(total) = be32(sec, i + 8).map(|x| x as usize) else { break };
            if total < 12 || i + total > sec.len() {
                break;
            }
            v.push(sec[i..i + total].to_vec());
            i += total;
        }
        v
    };
    let pco2: Vec<&Vec<u8>> = ext.iter().filter(|(t, _)| t == "PCO2").map(|(_, b)| b).collect();
    if !pco2.is_empty() {
        for sec in pco2 {
            for e in entries(sec) {
                // Only point cues (1) and loops (2) are known entry types.
                if &e[..4] != b"PCP2" || e.len() < 44 || !matches!(e[16], 1 | 2) {
                    continue;
                }
                let hot = be32(&e, 12).unwrap_or(0);
                let n = be32(&e, 40).unwrap_or(0) as usize;
                let raw = e.get(44..44 + n).unwrap_or(&[]);
                let comment = String::from_utf16_lossy(&raw.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).take_while(|&u| u != 0).collect::<Vec<_>>());
                let color = if hot > 0 { e.get(44 + n).copied().unwrap_or(0) } else { e[28] };
                out.push(mk(hot, e[16], be32(&e, 20).unwrap_or(0), be32(&e, 24).unwrap_or(u32::MAX), color, comment));
            }
        }
        let old: Vec<Cue> = parse_cues(&[], dat).into_iter().filter(|c| c.active_loop).collect();
        for c in out.iter_mut().filter(|c| c.end.is_some()) {
            c.active_loop = old.iter().any(|o| (o.slot, o.start, o.end) == (c.slot, c.start, c.end));
        }
        return out;
    }
    for (_, sec) in dat.iter().filter(|(t, _)| t == "PCOB") {
        for e in entries(sec) {
            if &e[..4] != b"PCPT" || e.len() < 40 || !matches!(e[28], 1 | 2) {
                continue;
            }
            let hot = be32(&e, 12).unwrap_or(0);
            let mut c = mk(hot, e[28], be32(&e, 32).unwrap_or(0), be32(&e, 36).unwrap_or(u32::MAX), 0, String::new());
            c.active_loop = be32(&e, 16) == Some(4);
            out.push(c);
        }
    }
    out
}

/// A stable digest of a cue list as the drive stores it (millisecond positions, colour, name),
/// so edits made on a player can be told apart from what Recordbox exported.
pub fn cue_fingerprint(cues: &[Cue]) -> String {
    let mut rows: Vec<String> = cues
        .iter()
        .map(|c| format!("{}{}:{}:{}:{}:{}", if c.kind == CueKind::Hot { 'H' } else { 'M' }, c.slot, ms(c.start), c.end.map(ms).map(|x| x as i64).unwrap_or(-1), c.color, c.comment))
        .collect();
    rows.sort();
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in rows.join("\u{1f}").bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// The fingerprint Recordbox's own cues get once written to a drive (same normalisation as
/// [`build_with`]: hot cues A–H, default colours filled in).
pub fn local_cue_fingerprint(cues: &[Cue]) -> String {
    let files = build("/x", &[], &Waveform::default(), cues, 0, 44100);
    cue_fingerprint(&parse_cues(&section_list(&files.ext), &section_list(&files.dat)))
}

pub fn build_with(usb_path: &str, beats: &[Beat], wave: &Waveform, cues: &[Cue], raw_samples: u64, sample_rate: u32, ov: Option<&Overrides>) -> AnlzFiles {
    let mut hot: Vec<&Cue> = cues.iter().filter(|c| c.kind == CueKind::Hot && (0..8).contains(&c.slot)).collect();
    hot.sort_by_key(|c| c.slot);
    let mut mem: Vec<&Cue> = cues.iter().filter(|c| c.kind == CueKind::Memory).collect();
    mem.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap());
    let frames = if wave.measured.is_some() { vec![] } else { padded_frames(wave, raw_samples, sample_rate) };
    let from_device = |tag: &str| -> Option<Vec<u8>> {
        if !AUDIO_TAGS.contains(&tag) {
            return None;
        }
        ov?.device.values().flatten().find(|(t, _)| t == tag).map(|(_, b)| b.clone())
    };
    let take = |tag: &str| ov.and_then(|o| o.sections.get(tag).cloned()).or_else(|| from_device(tag));
    let take_grid = |tag: &str| ov.filter(|o| o.grid_same).and_then(|o| o.sections.get(tag).cloned());
    let or = |tag: &str, f: &dyn Fn() -> Vec<u8>| {
        take(tag).or_else(|| wave.measured.as_deref().and_then(|w| measured_section(w, tag))).unwrap_or_else(f)
    };
    let dat = vec![
        ppth(usb_path),
        // The trailing sample count is written for MP3 files only (rekordbox writes 0 for WAV:
        // 13 of 13 reference files; 117 MP3s carry the count).
        or("PVBR", &|| pvbr(if usb_path.to_ascii_lowercase().ends_with(".mp3") { raw_samples } else { 0 })),
        take_grid("PQTZ").unwrap_or_else(|| pqtz(beats)),
        or("PWAV", &|| pwav(wave)),
        or("PWV2", &|| pwv2(wave)),
        pcob(true, &hot),
        pcob(false, &mem),
    ];
    // Section order as rekordbox writes it: PPTH, PWV3, PCOB×2, PCO2×2, PQT2, PWV5, PWV4, PSSI.
    let mut ext = vec![ppth(usb_path), or("PWV3", &|| pwv3(&frames)), pcob(true, &[]), pcob(false, &[]), pco2(true, &hot, beats), pco2(false, &mem, beats)];
    // Extended grid: rekordbox's own while its grid still applies, else derived from the beat
    // grid section this file set carries (always written for a track with beats).
    let entries = pqtz_entries(&dat[2]);
    let offset = ov.and_then(|o| o.bar_origin).filter(|&i| i < entries.len()).map_or(0, |i| i as u32 + 1);
    match take_grid("PQT2").filter(|s| pqt2_matches(&entries, s) || offset_only(s)) {
        Some(mut s) => {
            s[48..52].copy_from_slice(&offset.to_be_bytes());
            ext.push(s);
        }
        None => {
            if !entries.is_empty() {
                // Fractions come from Recordbox's own beat times when those are the beats
                // written (same count); for rekordbox's grid without its PQT2 they are unknown: 0.
                let own = take_grid("PQTZ").is_none();
                let fr: Vec<u16> = if own && beats.len() == entries.len() { beats.iter().map(|b| micros(b.time)).collect() } else { vec![] };
                let mut grid = pqt2(&entries, &fr);
                grid[48..52].copy_from_slice(&offset.to_be_bytes());
                ext.push(grid);
            }
        }
    }
    ext.push(or("PWV5", &|| pwv5(&frames)));
    ext.push(or("PWV4", &|| pwv4(wave)));
    // Phrases: rekordbox's own when its grid still applies, else Recordbox's. Written with the
    // XOR mask rekordbox 6+ applies to exported files.
    if let Some(mut s) = take_grid("PSSI").or_else(|| ov.and_then(|o| o.pssi.clone())) {
        if !crate::phrase::is_masked(&s) {
            crate::phrase::mask_section(&mut s);
        }
        ext.push(s);
    }
    let mut ex2 = vec![ppth(usb_path), or("PWV7", &|| pwv7(&frames)), or("PWV6", &|| pwv6(wave)), or("PWVC", &pwvc)];
    // Vocal levels: scrambled on the device as rekordbox does (`ExportAnalysisExtend2`).
    if let Some(mut s) = take("PVDI").or_else(|| ov.and_then(|o| o.pvdi.clone())) {
        scramble_pvdi(&mut s);
        ex2.push(s);
    }
    let mut dat = dat;
    // Sections a newer rekordbox (or another tool) wrote that Recordbox doesn't know stay in
    // their file, after Recordbox's own.
    if let Some(o) = ov {
        for (ext_name, list) in [("DAT", &mut dat), ("EXT", &mut ext), ("2EX", &mut ex2)] {
            for (tag, bytes) in o.device.get(ext_name).into_iter().flatten() {
                if !KNOWN_TAGS.contains(&tag.as_str()) {
                    list.push(bytes.clone());
                }
            }
        }
    }
    AnlzFiles { dat: file(dat), ext: file(ext), ex2: file(ex2) }
}

/// Folder for a track's analysis files, from its media path on the drive (hash recovered from
/// the original; reproduces real exports, see MECHANICS.md).
pub fn anlz_folder(usb_path: &str) -> String {
    let mut h: u32 = 0;
    for c in usb_path.encode_utf16() {
        h = h.wrapping_mul(23497).wrapping_add(c as u32).wrapping_mul(37813).wrapping_add(c as u32);
    }
    let n = h % 200_003;
    let bits = [0, 2, 6, 7, 9, 13, 16];
    let mut p = 0u32;
    for (k, b) in bits.iter().enumerate() {
        p |= ((n >> b) & 1) << k;
    }
    format!("/PIONEER/USBANLZ/P{:03X}/{:08X}", p, n)
}

/// The beat grid in the sections of both files.
pub(crate) fn from_sections(
    dat: &[(String, Vec<u8>)],
    ext: &[(String, Vec<u8>)],
) -> Option<BeatGrid> {
    let grid = dat.iter().find(|(tag, _)| tag == "PQTZ")?;
    let parts = ext.iter().find(|(tag, _)| tag == "PQT2");
    decode(&grid.1, parts.map(|(_, bytes)| bytes.as_slice()))
}

fn decode(grid: &[u8], parts: Option<&[u8]>) -> Option<BeatGrid> {
    let entries = pqtz_entries(grid);
    if entries.is_empty() {
        return None;
    }
    // Never splice another analysis pass's fractions into this grid.
    let full = parts.filter(|s| pqt2_matches(&entries, s));
    let fractions = full.map(pqt2_fractions).unwrap_or_default();
    // A manual edit may clear the extended beat list while retaining
    // the selected bar origin in a 56-byte PQT2 header.
    let offset_only = parts.filter(|s| offset_only(s));
    let origin = full.or(offset_only).and_then(|s| {
        let offset = u32::from_be_bytes(s[48..52].try_into().ok()?);
        (offset as usize)
            .checked_sub(1)
            .filter(|&i| i < entries.len())
    });
    // A grid shift or doubling near the end can clamp several beats to
    // the final time. Do not drop the entire import on that terminal plateau.
    let end_ms = entries.last()?.2;
    let end_us = u64::from(end_ms) * 1000 + u64::from(fractions.last().copied().unwrap_or(0));
    let mut listed = Vec::with_capacity(entries.len());
    for (i, (beat, tempo, ms)) in entries.into_iter().enumerate() {
        if !(1..=4).contains(&beat) || tempo == 0 {
            return None;
        }
        let us = u64::from(ms) * 1000 + u64::from(fractions.get(i).copied().unwrap_or(0));
        let time = us as f64 / 1e6;
        let bpm = f64::from(tempo) / 100.0;
        if let Some((last, _, _)) = listed.last() {
            if *last > time || (*last == time && us != end_us) {
                return None;
            }
        }
        listed.push((time, bpm, beat as u8));
    }
    let mut g = BeatGrid::from_timed_beats(listed);
    g.bar_origin = origin;
    Some(g)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Unknown sections already on the drive survive a rewrite; audio sections are reused.
    #[test]
    fn rewrite_keeps_device_sections() {
        let w = Waveform { frames: vec![[100, 80, 40, 20, 60, 50, 20, 10]; 1500], ..Default::default() };
        let g = crate::model::BeatGrid::constant(0.1, 120.0, 1).beats(10.0);
        let first = build("/Contents/a.mp3", &g, &w, &[], 441_000, 44100);
        let dir = std::env::temp_dir().join(format!("recordbox_anlz_keep_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // A device file with an extra unknown section appended.
        let mut ext_sections: Vec<Vec<u8>> = vec![];
        {
            let p = dir.join("A.EXT");
            std::fs::write(&p, &first.ext).unwrap();
            for (_, b) in read_section_list(&p) {
                ext_sections.push(b);
            }
        }
        let mut odd = b"PZZZ".to_vec();
        odd.extend_from_slice(&12u32.to_be_bytes());
        odd.extend_from_slice(&16u32.to_be_bytes());
        odd.extend_from_slice(&[1, 2, 3, 4]);
        ext_sections.push(odd.clone());
        std::fs::write(dir.join("A.EXT"), file(ext_sections)).unwrap();
        let mut marker = pwv4(&w);
        let n = marker.len();
        marker[n - 1] ^= 0x5a; // distinguishable from a freshly built PWV4
        let mut device = std::collections::HashMap::new();
        let mut list = read_section_list(&dir.join("A.EXT"));
        for (t, b) in list.iter_mut() {
            if t == "PWV4" {
                *b = marker.clone();
            }
        }
        device.insert("EXT", list);
        let ov = Overrides { sections: Default::default(), grid_same: false, bar_origin: None, pssi: None, device, pvdi: None };
        let again = build_with("/Contents/a.mp3", &g, &w, &[], 441_000, 44100, Some(&ov));
        std::fs::write(dir.join("B.EXT"), &again.ext).unwrap();
        let out = read_section_list(&dir.join("B.EXT"));
        assert_eq!(out.last().map(|(t, b)| (t.as_str(), b.clone())), Some(("PZZZ", odd)));
        assert_eq!(out.iter().find(|(t, _)| t == "PWV4").map(|(_, b)| b.clone()), Some(marker));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Cues read back from built sections match what was written.
    #[test]
    fn cues_round_trip() {
        let w = Waveform { frames: vec![[100, 80, 40, 20, 60, 50, 20, 10]; 100], ..Default::default() };
        let cues = vec![
            Cue { id: 1, track_id: 1, kind: CueKind::Hot, slot: 2, start: 1.234, end: Some(5.0), color: 9, comment: "Drop é".into(), active_loop: false },
            Cue { id: 2, track_id: 1, kind: CueKind::Memory, slot: -1, start: 2.5, end: None, color: 3, comment: String::new(), active_loop: false },
        ];
        let f = build("/a.mp3", &[], &w, &cues, 0, 44100);
        let back = parse_cues(&section_list(&f.ext), &section_list(&f.dat));
        assert_eq!(back.len(), 2);
        let h = back.iter().find(|c| c.kind == CueKind::Hot).unwrap();
        assert_eq!((h.slot, h.start, h.end, h.color, h.comment.as_str()), (2, 1.234, Some(5.0), 9, "Drop é"));
        let m = back.iter().find(|c| c.kind == CueKind::Memory).unwrap();
        assert_eq!((m.start, m.end, m.color), (2.5, None, 3));
        assert_eq!(cue_fingerprint(&back), local_cue_fingerprint(&cues));
        // DAT-only fallback keeps positions.
        let dat_only = parse_cues(&[], &section_list(&f.dat));
        assert_eq!(dat_only.len(), 2);
        let mut moved = cues.clone();
        moved[1].start = 2.6;
        assert_ne!(local_cue_fingerprint(&moved), local_cue_fingerprint(&cues));
    }

    /// The list with names doesn't say which loops are active; the old one in the DAT file does.
    #[test]
    fn active_loops_are_read_back() {
        let cue = |kind, slot, start: f64, active_loop| Cue { id: 0, track_id: 0, kind, slot, start, end: Some(start + 1.5), color: 1, comment: "Loop".into(), active_loop };
        let cues = [cue(CueKind::Hot, 0, 1.0004, true), cue(CueKind::Hot, 1, 1.0004, false), cue(CueKind::Memory, -1, 1.0004, false), cue(CueKind::Memory, -1, 7.25, true)];
        let f = build("/a.mp3", &[], &Waveform::default(), &cues, 0, 44100);
        let (ext, dat) = (section_list(&f.ext), section_list(&f.dat));
        let active = |c: Vec<Cue>| c.iter().map(|c| c.active_loop).collect::<Vec<_>>();
        assert_eq!(active(parse_cues(&ext, &dat)), [true, false, false, true]);
        assert_eq!(active(parse_cues(&[], &dat)), [true, false, false, true]);
        // Without the DAT file it isn't known.
        assert_eq!(active(parse_cues(&ext, &[])), [false; 4]);
    }

    #[test]
    fn validates_framing() {
        let w = Waveform { frames: vec![[10; 8]; 50], ..Default::default() };
        let f = build("/a.mp3", &[], &w, &[], 0, 44100);
        assert!(validate(&f.dat).is_ok() && validate(&f.ext).is_ok() && validate(&f.ex2).is_ok());
        assert_eq!(parse_ppth(&ppth("/Contents/Ünï/a.mp3")).as_deref(), Some("/Contents/Ünï/a.mp3"));
        let mut odd = ppth("/a.mp3");
        let n = odd.len();
        odd[n - 1] = 0x41; // not NUL-terminated
        assert!(parse_ppth(&odd).is_none());
        assert!(validate(&f.dat[..f.dat.len() - 3]).is_err());
        let mut bad = f.ext.clone();
        bad[28 + 8..28 + 12].copy_from_slice(&9_999_999u32.to_be_bytes());
        assert!(validate(&bad).is_err());
    }

    #[test]
    fn folder_hash_matches_real_exports() {
        assert_eq!(anlz_folder("/Contents/Loopmasters/UnknownAlbum/Demo Track 1.mp3"), "/PIONEER/USBANLZ/P016/0000875E");
        assert_eq!(anlz_folder("/Contents/Loopmasters/UnknownAlbum/Demo Track 2.mp3"), "/PIONEER/USBANLZ/P053/0001D21F");
    }
    #[test]
    fn sections_are_well_formed() {
        let w = Waveform { frames: vec![[100, 80, 40, 20, 60, 50, 20, 10]; 1500], ..Default::default() };
        let g = crate::model::BeatGrid::constant(0.1, 120.0, 1).beats(10.0);
        let cue = Cue { id: 1, track_id: 1, kind: CueKind::Hot, slot: 0, start: 1.0, end: None, color: 43, comment: "Drop".into(), active_loop: false };
        let mem = Cue { id: 2, track_id: 1, kind: CueKind::Memory, slot: -1, start: 2.0, end: Some(4.0), color: 3, comment: String::new(), active_loop: false };
        let f = build("/Contents/a/b/c.mp3", &g, &w, &[cue, mem], 441_000, 44100);
        // Seek index ends with the total sample count; detail waveform spans the full length.
        assert!(f.dat.windows(4).any(|x| x == 441_000u32.to_be_bytes()));
        let pvbr_tail = |dat: &[u8]| section_list(dat).into_iter().find(|(t, _)| t == "PVBR").map(|(_, b)| b[b.len() - 4..].to_vec()).unwrap();
        assert_eq!(pvbr_tail(&f.dat), 441_000u32.to_be_bytes());
        let wav = build("/Contents/a/b/c.wav", &g, &w, &[], 441_000, 44100);
        assert_eq!(pvbr_tail(&wav.dat), [0, 0, 0, 0]);
        let t = std::env::temp_dir();
        let _ = std::fs::write(t.join("recordbox_ANLZ0000.DAT"), &f.dat);
        let _ = std::fs::write(t.join("recordbox_ANLZ0000.EXT"), &f.ext);
        let _ = std::fs::write(t.join("recordbox_ANLZ0000.2EX"), &f.ex2);
        for d in [&f.dat, &f.ext, &f.ex2] {
            assert_eq!(&d[0..4], b"PMAI");
            let total = u32::from_be_bytes([d[8], d[9], d[10], d[11]]) as usize;
            assert_eq!(total, d.len());
            let mut o = 28;
            while o < d.len() {
                let tl = u32::from_be_bytes([d[o + 8], d[o + 9], d[o + 10], d[o + 11]]) as usize;
                assert!(tl >= 12);
                o += tl;
            }
            assert_eq!(o, d.len());
        }
    }
}
