//! Names of files on a drive (rules recovered from the original, see MECHANICS.md).

use std::path::Path;

/// How names are spelled on a drive's filesystem, which is how its players read them back:
/// HFS+ stores every name decomposed (and hands it back that way), FAT32 and exFAT store the
/// characters as given, for which rekordbox asks for the precomposed form
/// (rekordbox-rea reports/usb-export-paths.md).
pub fn fs_decomposes(fs: &str) -> bool {
    fs == "hfs"
}

#[allow(dead_code)] // for the tests and c/tests/rustref
pub(crate) fn sanitize(s: &str) -> String {
    sanitize_fs(s, false)
}

#[allow(dead_code)] // for the tests and c/tests/rustref
pub(crate) fn sanitize_fs(s: &str, decomposed: bool) -> String {
    use unicode_normalization::UnicodeNormalization;
    // The inhibited-character and length rules are applied to the precomposed text, so a
    // name is cut at the same place whatever the drive; only the final spelling differs.
    let s: String = s.nfc().collect();
    let out = sanitize_nfc(&s);
    if decomposed {
        decompose(&out)
    } else {
        out
    }
}

/// The spelling of HFS+: Apple's variant of NFD, which leaves U+2000–2FFF, U+F900–FAFF and
/// U+2F800–2FAFF composed.
pub(crate) fn decompose(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    s.chars().flat_map(|c| if matches!(c as u32, 0x2000..=0x2fff | 0xf900..=0xfaff | 0x2f800..=0x2faff) { vec![c] } else { c.to_string().nfd().collect() }).collect()
}

#[allow(dead_code)] // for the tests and c/tests/rustref
pub(crate) fn sanitize_nfc(s: &str) -> String {
    let mut out: String = s.chars().map(|c| if "/\\:?*\"<>|~".contains(c) || c.is_control() { '_' } else { c }).collect();
    out = out.trim().to_string();
    if out.ends_with('.') {
        out.pop();
        out.push('_');
    }
    out
}

#[allow(dead_code)] // for the tests and c/tests/rustref
pub(crate) fn cap(s: &str, n: usize) -> String {
    let mut v: String = s.chars().take(n).collect();
    while v.ends_with('.') || v.ends_with(' ') {
        v.pop();
    }
    v
}

/// `s` cut to at most `max` characters (never inside a character).
pub fn clip_chars(s: &str, max: usize) -> &str {
    match s.char_indices().nth(max) {
        Some((i, _)) => &s[..i],
        None => s,
    }
}

#[allow(dead_code)] // for the tests and c/tests/rustref
pub fn media_dir(artist: &str, album: &str) -> String {
    media_dir_fs(artist, album, false)
}

/// The media folder with names spelled for the drive's filesystem. The 48-character limit is
/// counted on the precomposed text.
#[allow(dead_code)] // for the tests and c/tests/rustref
pub fn media_dir_fs(artist: &str, album: &str, decomposed: bool) -> String {
    let mut a = cap(&sanitize(artist), 48);
    let mut b = cap(&sanitize(album), 48);
    if a.is_empty() {
        a = "UnknownArtist".into();
    }
    if b.is_empty() {
        b = "UnknownAlbum".into();
    }
    if decomposed {
        a = sanitize_fs(&a, true);
        b = sanitize_fs(&b, true);
    }
    format!("/Contents/{a}/{b}")
}

/// Case- and normalisation-insensitive form of a device path, for comparing a path in the
/// database with one built here (FAT names ignore case; HFS+ hands back decomposed accents).
pub fn path_key(p: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    p.nfc().collect::<String>().to_lowercase()
}

#[allow(dead_code)] // for the tests and c/tests/rustref
pub(crate) fn file_candidate(stem: &str, ext: &str, suffix: Option<u32>) -> String {
    let tail = match suffix {
        Some(n) => format!("-{n}"),
        None => String::new(),
    };
    let dot_ext = if ext.is_empty() { String::new() } else { format!(".{ext}") };
    let room = 48usize.saturating_sub(tail.chars().count() + dot_ext.chars().count()).max(1);
    let st = cap(stem, room);
    format!("{st}{tail}{dot_ext}")
}

/// rekordbox's analysis-file numbering: list the folder's files whose name starts with
/// "ANLZ" (any case), parse the rest of the stem as hex (non-hex characters ignored, 32-bit
/// wrap), take the signed maximum (start -1) and add one, formatted with at least 4 digits.
/// See rekordbox-rea reports/usb-export-paths.md.
#[allow(dead_code)] // for the tests and c/tests/rustref
pub(crate) fn parse_anlz_suffix(stem_after_anlz: &str) -> i32 {
    let mut v: u32 = 0;
    for c in stem_after_anlz.chars() {
        if let Some(d) = c.to_digit(16) {
            v = v.wrapping_mul(16).wrapping_add(d);
        }
    }
    v as i32
}

#[allow(dead_code)] // for the tests and c/tests/rustref
pub(crate) fn next_anlz_name(dir: &Path, reserved: Option<&i32>) -> String {
    let mut max: i32 = -1;
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.len() >= 4 && name[..4].eq_ignore_ascii_case("ANLZ") {
                let stem = Path::new(&name).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                let v = parse_anlz_suffix(stem.get(4..).unwrap_or(""));
                max = max.max(v);
            }
        }
    }
    if let Some(r) = reserved {
        max = max.max(*r);
    }
    format!("ANLZ{:04X}", max.wrapping_add(1) as u32)
}

/// "/PIONEER/USBANLZ/P016/0000875E/ANLZ0000.DAT" -> "/PIONEER/USBANLZ/P016/0000875E/ANLZ0000".
pub fn anlz_base(analyze_path: &str) -> Option<String> {
    let p = analyze_path.strip_suffix(".DAT").or_else(|| analyze_path.strip_suffix(".dat"))?;
    if p.starts_with("/PIONEER/USBANLZ/") || p.starts_with("/.PIONEER/USBANLZ/") {
        Some(p.to_string())
    } else {
        None
    }
}
