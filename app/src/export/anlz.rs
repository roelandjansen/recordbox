//! What the app puts in the players' analysis files (ANLZ0000.DAT / .EXT / .2EX): the bodies of the
//! waveforms, and vocals. The C library reads and writes the files (see c_anlz.rs and c_export.rs).
//! Section layouts are listed in MECHANICS.md.

pub use super::c_anlz::*;
use crate::model::Waveform;

pub(super) fn section(tag: &[u8; 4], header_extra: &[u8], body: &[u8]) -> Vec<u8> {
    let hl = 12 + header_extra.len();
    let mut v = Vec::with_capacity(hl + body.len());
    v.extend_from_slice(tag);
    v.extend_from_slice(&(hl as u32).to_be_bytes());
    v.extend_from_slice(&((hl + body.len()) as u32).to_be_bytes());
    v.extend_from_slice(header_extra);
    v.extend_from_slice(body);
    v
}

pub(super) fn file(sections: Vec<Vec<u8>>) -> Vec<u8> {
    let total: usize = 28 + sections.iter().map(|s| s.len()).sum::<usize>();
    let mut v = Vec::with_capacity(total);
    v.extend_from_slice(b"PMAI");
    v.extend_from_slice(&28u32.to_be_bytes());
    v.extend_from_slice(&(total as u32).to_be_bytes());
    v.extend_from_slice(&[0, 0, 0, 1, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0]);
    for s in sections {
        v.extend_from_slice(&s);
    }
    v
}

/// For old caches without measured waveforms only.
/// Linear models from this app's band levels to each waveform channel of the original's
/// files, fitted on 70 local tracks against the original's own analysis files.
/// Features: [1, peak full, low, mid, high, rms full, low, mid, high, sqrt peak full, low, mid, high].
mod model {
    pub const PWAV_HEIGHT: [f64; 13] = [3.03135, 17.12007, 0.69868, -5.55112, -5.75931, 57.90399, -25.85376, -10.60182, -3.10607, -35.62296, 16.23435, 14.38976, 7.32306];
    pub const PWAV_WHITE: [f64; 13] = [4.50570, -5.29187, 2.72777, 0.91879, -1.11088, -8.11968, 6.93162, 4.49034, 7.36645, 5.90496, -6.36616, -3.26908, 4.61879];
    pub const PWV2_HEIGHT: [f64; 13] = [2.25964, 19.70139, -22.61358, -6.68805, -1.51015, 8.95450, 1.41428, -13.41762, 0.47900, -35.83856, 36.88592, 17.87151, 2.04287];
    pub const PWV3_HEIGHT: [f64; 13] = [-2.16261, 24.90020, 12.05697, -7.79336, -32.09341, -7.40268, 9.70756, -26.52655, 45.37813, -15.67638, 1.71053, 16.95374, 17.63361];
    pub const PWV3_WHITE: [f64; 13] = [5.30439, 2.50468, 8.96202, -8.88094, -9.63281, -0.52760, -0.90728, 9.84407, 9.62981, -4.38970, -14.52101, 9.12481, 7.21387];
    pub const PWV4: [[f64; 13]; 6] = [
        [1.37612, 108.77636, 2.98012, 12.80932, -0.12571, 44.38642, -36.63809, -10.86371, 17.72992, 4.45720, 7.78352, -17.88567, 4.00188],
        [66.04648, -435.79297, 17.38686, -11.55472, 21.64486, -61.89455, 51.75436, 23.46968, 13.76904, 511.92365, -26.69181, 22.22247, -32.06844],
        [3.77519, 57.17777, 22.96768, 12.12057, 1.79882, 74.79551, -75.22735, 21.32916, -76.46239, -44.99123, 89.19619, -9.27890, -8.95646],
        [-0.59613, -21.73611, 119.44813, 21.94283, -0.91354, -22.46012, 26.58133, 0.21008, 2.54063, 32.66253, 7.76133, -38.23688, 4.44855],
        [1.98613, 13.34314, -9.12154, 66.09742, -6.18194, 139.45423, -139.31893, 26.29133, -142.39120, -27.92399, 23.61765, -1.07809, 6.25276],
        [1.96826, -49.01155, -4.50476, 17.22408, 166.87556, -58.47098, 59.95905, 29.62783, 129.29758, 86.21188, 3.98830, -13.04481, -134.28980],
    ];
    pub const PWV5: [[f64; 13]; 4] = [
        [-2.40537, 22.14186, 13.27247, -6.16213, -32.03175, -8.25699, 9.58504, -27.28274, 46.47147, -12.96487, 1.54238, 15.74140, 17.55403],
        [2.50192, 5.33513, -15.84096, 3.56750, 5.08640, -0.20227, 0.13397, -6.98770, -10.73829, -6.80494, 23.60747, -4.83515, -2.24034],
        [2.60047, 6.78224, -0.47220, -15.08857, -3.84492, 0.43141, 1.17405, 2.13511, -0.28079, -13.11151, -2.89172, 22.17049, 2.34895],
        [5.69052, 10.57925, 2.35099, -8.12937, -22.91164, -0.50346, 0.23687, 1.55529, 15.62641, -18.11316, -5.04928, 10.01469, 21.28717],
    ];
    pub const PWV6: [[f64; 13]; 3] = [
        [-0.44578, -8.51963, 4.62029, 6.83503, -1.50459, -100.18567, 152.21663, 92.37922, 57.61135, 13.34355, 7.55685, -12.06794, 3.89098],
        [-2.76985, -0.20643, -4.97277, -24.33844, -8.22292, -43.46421, 39.34981, 209.74523, 85.15138, 3.46844, 2.66735, 25.32570, 4.29872],
        [-2.07634, 12.06332, 1.11387, -5.75550, -43.41470, -24.98885, 21.18503, 40.04945, 344.46849, -17.04930, -2.05763, 6.66002, 48.77071],
    ];
    pub const PWV7: [[f64; 13]; 3] = [
        [7.36570, -5.74102, -23.95699, 35.25720, 10.71000, -4.59174, 7.14800, -90.60947, 0.72244, 35.45054, 91.57040, -28.34832, -19.11846],
        [-4.88456, 34.76648, 6.80177, -101.04472, -71.85855, 6.05436, 23.10675, -3.74485, 46.64680, -64.17889, -2.05040, 166.34076, 40.62119],
        [-4.81462, 30.39690, 8.48572, -37.01762, -128.22948, -1.55879, 7.55559, -12.14972, 274.29239, -55.50643, 5.13877, 38.86642, 100.70658],
    ];
}

/// rekordbox-style 3-band detail values (low, mid, high; PWV7 scale) for one frame or column.
pub fn three_band_detail(c: &[u8; 8]) -> [u8; 3] {
    let f = feats(c);
    [apply(&model::PWV7[0], &f, 255) as u8, apply(&model::PWV7[1], &f, 255) as u8, apply(&model::PWV7[2], &f, 255) as u8]
}

/// rekordbox-style 3-band overview values (low, mid, high; PWV6 scale) for one column.
pub fn three_band_overview(c: &[u8; 8]) -> [u8; 3] {
    let f = feats(c);
    [apply(&model::PWV6[0], &f, 255) as u8, apply(&model::PWV6[1], &f, 255) as u8, apply(&model::PWV6[2], &f, 255) as u8]
}

fn feats(c: &[u8; 8]) -> [f64; 13] {
    let p = |k: usize| c[k] as f64 / 255.0;
    let r = |k: usize| c[4 + k] as f64 / 510.0;
    [1.0, p(0), p(1), p(2), p(3), r(0), r(1), r(2), r(3), p(0).sqrt(), p(1).sqrt(), p(2).sqrt(), p(3).sqrt()]
}

fn apply(w: &[f64; 13], f: &[f64; 13], max: u32) -> u32 {
    let v: f64 = w.iter().zip(f).map(|(a, b)| a * b).sum();
    v.round().clamp(0.0, max as f64) as u32
}

/// Frames padded (with silence) to the count the original uses: ceil(raw samples / hop).
pub(super) fn padded_frames(w: &Waveform, raw_samples: u64, sample_rate: u32) -> Vec<[u8; 8]> {
    let mut v = w.frames.clone();
    if raw_samples > 0 && sample_rate > 0 {
        let hop = sample_rate as f64 / crate::model::WAVE_FPS;
        let n = (raw_samples as f64 / hop).ceil() as usize;
        v.resize(n.max(v.len().min(n)), [0u8; 8]);
        v.truncate(n);
    }
    v
}

/// Analysis always supplies the measured set for new tracks. Existing
/// player or library sections still win, including on a cue-only rewrite.
pub(super) fn measured_section(w: &crate::model::MeasuredWave, tag: &str) -> Option<Vec<u8>> {
    let columns = |tag, width: u32, flags: u32, body: &[u8]| {
        let count = (body.len() / width as usize) as u32;
        section(tag, [width, count, flags].map(u32::to_be_bytes).as_flattened(), body)
    };
    Some(match tag {
        "PWAV" => section(b"PWAV", [400u32, 0x0001_0000].map(u32::to_be_bytes).as_flattened(), &w.blue),
        "PWV2" => section(b"PWV2", [100u32, 0x0001_0000].map(u32::to_be_bytes).as_flattened(), &w.small),
        "PWV3" => columns(b"PWV3", 1, 0x0096_0000, &w.blue_detail),
        "PWV4" => columns(b"PWV4", 6, 0, w.rgb.as_flattened()),
        "PWV5" => columns(b"PWV5", 2, 0x0096_0305, w.rgb_detail.as_flattened()),
        "PWV6" => section(b"PWV6", [3u32, 1200].map(u32::to_be_bytes).as_flattened(), w.bands.1.as_flattened()),
        "PWV7" => columns(b"PWV7", 3, 0x0096_0000, w.bands.0.as_flattened()),
        "PWVC" => section(b"PWVC", &[0, 0], w.gain.map(u16::to_be_bytes).as_flattened()),
        _ => return None,
    })
}

pub(super) fn pwav(w: &Waveform) -> Vec<u8> {
    let cols = w.columns(400);
    let body: Vec<u8> = cols
        .iter()
        .map(|c| {
            let f = feats(c);
            let h = apply(&model::PWAV_HEIGHT, &f, 31);
            let white = apply(&model::PWAV_WHITE, &f, 7);
            (h | (white << 5)) as u8
        })
        .collect();
    let mut h = vec![];
    h.extend_from_slice(&400u32.to_be_bytes());
    h.extend_from_slice(&0x0001_0000u32.to_be_bytes());
    section(b"PWAV", &h, &body)
}

pub(super) fn pwv2(w: &Waveform) -> Vec<u8> {
    let body: Vec<u8> = w.columns(100).iter().map(|c| apply(&model::PWV2_HEIGHT, &feats(c), 15) as u8).collect();
    let mut h = vec![];
    h.extend_from_slice(&100u32.to_be_bytes());
    h.extend_from_slice(&0x0001_0000u32.to_be_bytes());
    section(b"PWV2", &h, &body)
}

pub(super) fn pwv3(frames: &[[u8; 8]]) -> Vec<u8> {
    let body: Vec<u8> = frames
        .iter()
        .map(|c| {
            let f = feats(c);
            let h = apply(&model::PWV3_HEIGHT, &f, 31);
            let white = apply(&model::PWV3_WHITE, &f, 7);
            (h | (white << 5)) as u8
        })
        .collect();
    let mut h = vec![];
    h.extend_from_slice(&1u32.to_be_bytes());
    h.extend_from_slice(&(body.len() as u32).to_be_bytes());
    h.extend_from_slice(&0x0096_0000u32.to_be_bytes());
    section(b"PWV3", &h, &body)
}

pub(super) fn pwv4(w: &Waveform) -> Vec<u8> {
    let cols = w.columns(1200);
    let mut body = Vec::with_capacity(1200 * 6);
    for c in &cols {
        let f = feats(c);
        for m in &model::PWV4 {
            body.push(apply(m, &f, 255) as u8);
        }
    }
    let mut h = vec![];
    h.extend_from_slice(&6u32.to_be_bytes());
    h.extend_from_slice(&1200u32.to_be_bytes());
    h.extend_from_slice(&0u32.to_be_bytes());
    section(b"PWV4", &h, &body)
}

pub(super) fn pwv5(frames: &[[u8; 8]]) -> Vec<u8> {
    let mut body = Vec::with_capacity(frames.len() * 2);
    for c in frames {
        let f = feats(c);
        let h = apply(&model::PWV5[0], &f, 31);
        let r = apply(&model::PWV5[1], &f, 7);
        let g = apply(&model::PWV5[2], &f, 7);
        let b = apply(&model::PWV5[3], &f, 7);
        let v = ((r << 13) | (g << 10) | (b << 7) | (h << 2)) as u16;
        body.extend_from_slice(&v.to_be_bytes());
    }
    let mut h = vec![];
    h.extend_from_slice(&2u32.to_be_bytes());
    h.extend_from_slice(&(frames.len() as u32).to_be_bytes());
    h.extend_from_slice(&0x0096_0305u32.to_be_bytes());
    section(b"PWV5", &h, &body)
}

pub(super) fn pwv6(w: &Waveform) -> Vec<u8> {
    let mut body = Vec::with_capacity(1200 * 3);
    for c in w.columns(1200) {
        let f = feats(&c);
        for m in &model::PWV6 {
            body.push(apply(m, &f, 255) as u8);
        }
    }
    let mut h = vec![];
    h.extend_from_slice(&3u32.to_be_bytes());
    h.extend_from_slice(&1200u32.to_be_bytes());
    section(b"PWV6", &h, &body)
}

pub(super) fn pwv7(frames: &[[u8; 8]]) -> Vec<u8> {
    let mut body = Vec::with_capacity(frames.len() * 3);
    for c in frames {
        let f = feats(c);
        for m in &model::PWV7 {
            body.push(apply(m, &f, 255) as u8);
        }
    }
    let mut h = vec![];
    h.extend_from_slice(&3u32.to_be_bytes());
    h.extend_from_slice(&(frames.len() as u32).to_be_bytes());
    h.extend_from_slice(&0x0096_0000u32.to_be_bytes());
    section(b"PWV7", &h, &body)
}

pub(super) fn pwvc() -> Vec<u8> {
    // Compatibility gains for the old fitted model. New analyses calculate PWVC per track.
    section(b"PWVC", &[0, 0], &[0x00, 0x5b, 0x00, 0x8a, 0x01, 0x8c])
}

/// Whole milliseconds of a time, with the time first rounded to the microsecond (so 1.9 s is
/// 1900, not 1899) and the rest cut off; [`micros`] is the part cut.
/// Whole milliseconds of a beat time as rekordbox stores them (cut, from microseconds; the
/// key detector gets its beats the same way).
pub(crate) fn ms(t: f64) -> u32 {
    ((t.max(0.0) * 1e6).round() as u64 / 1000).min(u32::MAX as u64) as u32
}

/// Vocal detection section (2EX): discriminator 0, hop 1024 at 22,050 Hz, stride 1, then one
/// level 0–4 per hop, as rekordbox writes it unscrambled.
pub fn pvdi(levels: &[u8]) -> Vec<u8> {
    let mut h = vec![];
    for w in [0u16, 1024, 22050, 1] {
        h.extend_from_slice(&w.to_be_bytes());
    }
    h.extend_from_slice(&(levels.len() as u32).to_be_bytes());
    section(b"PVDI", &h, levels)
}

/// rekordbox's USB scrambling of the vocal levels (`analyzer::ConvUSB_ScrambleVocalDetect`,
/// 0x1007b3b3c in 7.2.19): the bytes are XORed with "Kanzen-niRikaishita", each key byte
/// first turned into (byte + '0') ^ 0x80, starting at key position (('0' + ('\n' << 8)) % 19)
/// = 5. The '0' and '\n' are the first two characters of `snprintf("%d\n", 0)` in the original,
/// so the stream is the same for every track. Applying it twice gives the input back.
pub fn scramble_vocal(data: &mut [u8]) {
    const KEY: &[u8; 19] = b"Kanzen-niRikaishita";
    let start = (b'0' as usize + ((b'\n' as usize) << 8)) % KEY.len();
    for (j, b) in data.iter_mut().enumerate() {
        *b ^= KEY[(start + j) % KEY.len()].wrapping_add(b'0') ^ 0x80;
    }
}

/// The PVDI section as rekordbox exports it to a device (`ExportAnalysisExtend2`): when the
/// version word (u16 at 12) has its top bit clear, the levels (count × stride bytes after the
/// header) are scrambled and the bit is set. Already scrambled sections are left as they are.
pub fn scramble_pvdi(s: &mut [u8]) {
    let Some(v) = s.get(12..14).map(|b| u16::from_be_bytes([b[0], b[1]])) else { return };
    if v & 0x8000 != 0 || s.get(..4) != Some(b"PVDI") {
        return;
    }
    let Some((h, n)) = pvdi_body(s) else { return };
    scramble_vocal(&mut s[h..h + n]);
    s[12..14].copy_from_slice(&(v | 0x8000).to_be_bytes());
}

/// The reverse, as rekordbox's reader does it (`CMusicAnalyzeFile::read_pmai_ex2_vocal_detect`):
/// a section with a negative version word gets its levels unscrambled and the word set to 0.
pub fn unscramble_pvdi(s: &mut [u8]) {
    let Some(v) = s.get(12..14).map(|b| i16::from_be_bytes([b[0], b[1]])) else { return };
    if v >= 0 {
        return;
    }
    let Some((h, n)) = pvdi_body(s) else { return };
    scramble_vocal(&mut s[h..h + n]);
    s[12..14].copy_from_slice(&0u16.to_be_bytes());
}

/// Header length and body length (count × stride) of a PVDI section, when the section holds them.
fn pvdi_body(s: &[u8]) -> Option<(usize, usize)> {
    let h = u32::from_be_bytes(s.get(4..8)?.try_into().ok()?) as usize;
    let stride = u16::from_be_bytes(s.get(18..20)?.try_into().ok()?) as usize;
    let count = u32::from_be_bytes(s.get(20..24)?.try_into().ok()?) as usize;
    let n = count.checked_mul(stride)?;
    (h >= 24 && h.checked_add(n)? <= s.len()).then_some((h, n))
}


/// A file of rekordbox's own analysis as it goes to a drive: whole sections only, and vocal levels
/// scrambled as rekordbox does. Empty when it is no analysis file.
pub fn for_device(path: &std::path::Path, without_phrases: bool) -> Vec<u8> {
    let mut list = read_section_list(path);
    if without_phrases {
        list.retain(|(tag, _)| tag != "PSSI");
    }
    if list.is_empty() {
        return vec![];
    }
    for (_, s) in list.iter_mut().filter(|(tag, _)| tag == "PVDI") {
        scramble_pvdi(s);
    }
    file(list.into_iter().map(|(_, s)| s).collect())
}

/// The bodies of the waveform sections made from Recordbox's own analysis, by tag, for the ones
/// that are `wanted`.
pub fn own_waves(wave: &Waveform, raw_samples: u64, sample_rate: u32, wanted: &dyn Fn(&str) -> bool) -> std::collections::HashMap<&'static str, Vec<u8>> {
    let frames = if wave.measured.is_some() { vec![] } else { padded_frames(wave, raw_samples, sample_rate) };
    let make = |tag: &str| match wave.measured.as_deref() {
        Some(w) => measured_section(w, tag),
        None => Some(match tag {
            "PWAV" => pwav(wave),
            "PWV2" => pwv2(wave),
            "PWV3" => pwv3(&frames),
            "PWV4" => pwv4(wave),
            "PWV5" => pwv5(&frames),
            "PWV6" => pwv6(wave),
            "PWV7" => pwv7(&frames),
            _ => pwvc(),
        }),
    };
    ["PWAV", "PWV2", "PWV3", "PWV4", "PWV5", "PWV6", "PWV7", "PWVC"]
        .into_iter()
        .filter(|tag| wanted(tag))
        .filter_map(|tag| {
            let s = make(tag)?;
            let header = u32::from_be_bytes([s[4], s[5], s[6], s[7]]) as usize;
            Some((tag, s[header..].to_vec()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The vocal scrambling equals rekordbox's own `ConvUSB_ScrambleVocalDetect` (its output on
    /// a run of zeros, taken from the original with the oracle harness `rbscr.c`, which
    /// calls the unmodified routine in the 7.2.19 slice), round-trips, and the exported section reads back through `parse_pvdi`.
    #[test]
    fn vocal_scrambling_matches_rekordbox() {
        let stream: [u8; 19] = [0x1e, 0xdd, 0x1e, 0x19, 0x02, 0x19, 0x1b, 0x11, 0x19, 0x23, 0x18, 0x19, 0x24, 0x11, 0xfb, 0x11, 0x1e, 0x2a, 0x15];
        let mut z = vec![0u8; 40];
        scramble_vocal(&mut z);
        assert_eq!(&z[..19], &stream);
        assert_eq!(&z[19..38], &stream);
        assert_eq!(&z[38..], &stream[..2]);
        let levels = vec![0u8, 1, 2, 3, 4, 4, 0, 0, 2, 1, 0, 3, 3, 3, 4, 0, 0, 0, 1, 2, 4, 4];
        let plain = pvdi(&levels);
        let mut s = plain.clone();
        scramble_pvdi(&mut s);
        assert_eq!(u16::from_be_bytes([s[12], s[13]]), 0x8000);
        assert_eq!(&s[..12], &plain[..12]);
        assert_eq!(&s[14..24], &plain[14..24]);
        assert_ne!(&s[24..], &plain[24..]);
        let again = s.clone();
        scramble_pvdi(&mut s);
        assert_eq!(s, again, "an already scrambled section stays as it is");
        assert_eq!(crate::app::parse_pvdi(&s).unwrap().1, levels);
        unscramble_pvdi(&mut s);
        assert_eq!(s, plain);
    }

}
