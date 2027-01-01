//! How playlist files were written and read before the C library did it, and a comparison of the two.

use crate::playlist_files::{Entry, Format};
use std::path::{Path, PathBuf};

fn artist_title(e: &Entry) -> String {
    if e.artist.trim().is_empty() {
        e.title.clone()
    } else {
        format!("{} - {}", e.artist, e.title)
    }
}

fn write_m3u8(entries: &[Entry]) -> String {
    let mut s = String::from("#EXTM3U\n");
    for e in entries {
        s.push_str(&format!("#EXTINF:{},{}\n{}\n", e.duration.round() as i64, artist_title(e).replace(['\n', '\r'], " "), e.path));
    }
    s
}

fn write_pls(entries: &[Entry]) -> String {
    let mut s = String::from("[playlist]\n");
    for (i, e) in entries.iter().enumerate() {
        let n = i + 1;
        s.push_str(&format!("File{n}={}\nTitle{n}={}\nLength{n}={}\n", e.path, artist_title(e).replace(['\n', '\r'], " "), e.duration.round() as i64));
    }
    s.push_str(&format!("NumberOfEntries={}\nVersion=2\n", entries.len()));
    s
}

/// Columns of the playlist text file, in order (rekordbox writes the track list's columns under
/// their header names; Location is what lets the file be imported again).
const TXT_COLUMNS: [&str; 11] = ["#", "Track Title", "Artist", "Album", "Genre", "BPM", "Rating", "Time", "Key", "Date Added", "Location"];

fn clean(s: &str) -> String {
    s.replace(['\t', '\n', '\r'], " ")
}

fn time_text(secs: f64) -> String {
    let t = secs.round().max(0.0) as i64;
    format!("{:02}:{:02}", t / 60, t % 60)
}

fn parse_time(s: &str) -> f64 {
    let parts: Vec<f64> = s.trim().split(':').map(|p| p.parse::<f64>().unwrap_or(0.0)).collect();
    parts.iter().fold(0.0, |acc, p| acc * 60.0 + p)
}

/// The text of a rekordbox playlist file (tab-separated, CRLF lines).
fn write_txt(entries: &[Entry]) -> String {
    let mut s = TXT_COLUMNS.join("\t");
    s.push_str("\r\n");
    for (i, e) in entries.iter().enumerate() {
        let cols = [
            (i + 1).to_string(),
            clean(&e.title),
            clean(&e.artist),
            clean(&e.album),
            clean(&e.genre),
            if e.bpm > 0.0 { format!("{:.2}", e.bpm) } else { String::new() },
            "*".repeat(e.rating.min(5) as usize) + &" ".repeat(5 - e.rating.min(5) as usize),
            time_text(e.duration),
            clean(&e.key),
            clean(&e.date_added),
            clean(&e.path),
        ];
        s.push_str(&cols.join("\t"));
        s.push_str("\r\n");
    }
    s
}

/// rekordbox saves its playlist text as UTF-16 (little endian, with a byte order mark).
fn utf16le_bom(text: &str) -> Vec<u8> {
    let mut out = vec![0xFF, 0xFE];
    for u in text.encode_utf16() {
        out.extend_from_slice(&u.to_le_bytes());
    }
    out
}

/// File bytes for `format`.
fn encode(format: Format, entries: &[Entry]) -> Vec<u8> {
    match format {
        Format::M3u8 => write_m3u8(entries).into_bytes(),
        Format::Pls => write_pls(entries).into_bytes(),
        Format::Txt => utf16le_bom(&write_txt(entries)),
    }
}

/// Text of a playlist file: UTF-16 (either byte order, by its mark), UTF-8 (mark dropped), or
/// Latin-1 for old .m3u files that are not valid UTF-8.
fn decode_text(bytes: &[u8]) -> String {
    let u16s = |le: bool| -> String {
        let units: Vec<u16> = bytes[2..].chunks_exact(2).map(|c| if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) }).collect();
        String::from_utf16_lossy(&units)
    };
    if bytes.starts_with(&[0xFF, 0xFE]) {
        return u16s(true);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        return u16s(false);
    }
    let body = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    match std::str::from_utf8(body) {
        Ok(s) => s.to_string(),
        Err(_) => body.iter().map(|b| *b as char).collect(),
    }
}

/// A path written in a playlist: absolute as it is, `file://` URLs decoded, anything else
/// relative to the playlist file's folder.
fn resolve(base: &Path, raw: &str) -> String {
    let raw = raw.trim();
    if let Some(rest) = raw.strip_prefix("file://") {
        let rest = rest.strip_prefix("localhost").unwrap_or(rest);
        return percent_decode(rest);
    }
    let p = PathBuf::from(raw);
    if p.is_absolute() {
        raw.to_string()
    } else {
        base.join(p).to_string_lossy().to_string()
    }
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 3 <= b.len() {
            let hex = |c: u8| (c as char).to_digit(16);
            if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn split_artist_title(s: &str) -> (String, String) {
    match s.split_once(" - ") {
        Some((a, t)) => (a.trim().to_string(), t.trim().to_string()),
        None => (String::new(), s.trim().to_string()),
    }
}

fn parse_m3u(text: &str, base: &Path) -> Vec<Entry> {
    let mut out = vec![];
    let mut pending: Option<(f64, String)> = None;
    for line in text.lines() {
        let l = line.trim();
        if l.is_empty() {
            continue;
        }
        if let Some(info) = l.strip_prefix("#EXTINF:") {
            let (len, name) = info.split_once(',').unwrap_or((info, ""));
            pending = Some((len.trim().parse::<f64>().unwrap_or(0.0).max(0.0), name.to_string()));
            continue;
        }
        if l.starts_with('#') {
            continue;
        }
        let mut e = Entry { path: resolve(base, l), ..Default::default() };
        if let Some((len, name)) = pending.take() {
            e.duration = len;
            (e.artist, e.title) = split_artist_title(&name);
        }
        out.push(e);
    }
    out
}

fn parse_pls(text: &str, base: &Path) -> Vec<Entry> {
    let mut map: std::collections::BTreeMap<usize, Entry> = Default::default();
    for line in text.lines() {
        let Some((k, v)) = line.trim().split_once('=') else { continue };
        let k = k.trim().to_ascii_lowercase();
        let v = v.trim();
        let num = |prefix: &str| k.strip_prefix(prefix).and_then(|n| n.parse::<usize>().ok());
        if let Some(n) = num("file") {
            map.entry(n).or_default().path = resolve(base, v);
        } else if let Some(n) = num("title") {
            let e = map.entry(n).or_default();
            (e.artist, e.title) = split_artist_title(v);
        } else if let Some(n) = num("length") {
            map.entry(n).or_default().duration = v.parse::<f64>().unwrap_or(0.0).max(0.0);
        }
    }
    map.into_values().filter(|e| !e.path.is_empty()).collect()
}

/// rekordbox playlist text: the header row names the columns (any order, any subset). Entries
/// without a Location keep their title and artist, for matching against the collection.
fn parse_txt(text: &str) -> Vec<Entry> {
    let mut lines = text.lines().map(|l| l.trim_end_matches('\r'));
    let Some(header) = lines.next() else { return vec![] };
    let cols: Vec<String> = header.split('\t').map(|c| c.trim().to_ascii_lowercase()).collect();
    let find = |names: &[&str]| cols.iter().position(|c| names.contains(&c.as_str()));
    let (title, artist, album, genre, bpm, rating, time, key, date, loc) = (
        find(&["track title", "title"]),
        find(&["artist"]),
        find(&["album"]),
        find(&["genre"]),
        find(&["bpm"]),
        find(&["rating"]),
        find(&["time"]),
        find(&["key"]),
        find(&["date added"]),
        find(&["location"]),
    );
    if title.is_none() && loc.is_none() {
        return vec![];
    }
    let mut out = vec![];
    for l in lines {
        if l.trim().is_empty() {
            continue;
        }
        let f: Vec<&str> = l.split('\t').collect();
        let get = |i: Option<usize>| i.and_then(|i| f.get(i)).map(|s| s.trim().to_string()).unwrap_or_default();
        out.push(Entry {
            path: get(loc),
            title: get(title),
            artist: get(artist),
            album: get(album),
            genre: get(genre),
            bpm: get(bpm).parse().unwrap_or(0.0),
            rating: get(rating).chars().filter(|c| *c == '*' || *c == '★').count().min(5) as u8,
            duration: parse_time(&get(time)),
            key: get(key),
            date_added: get(date),
        });
    }
    out
}

/// Read any supported playlist file.
fn parse(format: Format, bytes: &[u8], base: &Path) -> Vec<Entry> {
    let text = decode_text(bytes);
    match format {
        Format::M3u8 => parse_m3u(&text, base),
        Format::Pls => parse_pls(&text, base),
        Format::Txt => parse_txt(&text),
    }
}

/// A file name safe on every file system for a playlist called `name`.
fn safe_file_name(name: &str) -> String {
    let s: String = name.chars().map(|c| if matches!(c, '/' | '\\' | ':' | '?' | '*' | '"' | '<' | '>' | '|') || c.is_control() { '_' } else { c }).collect();
    let s = s.trim().trim_end_matches('.').to_string();
    if s.is_empty() {
        "Untitled Playlist".into()
    } else {
        s
    }
}

#[test]
fn playlists_are_read_and_written_as_before() {
    use rand::{rngs::StdRng, Rng, SeedableRng};
    let mut r = StdRng::seed_from_u64(41);
    const WORDS: [&str; 14] = ["", "One", "Ann - Two", "Zwei – ü", "a=b", "#x", "日本 🎵", "House", " x ", "\"q\"", "a,b", "x;y", "-", "%20"];
    let of = |r: &mut StdRng, l: &[&str]| l[r.gen_range(0..l.len())].to_string();
    for i in 0..6000 {
        let entries: Vec<Entry> = (0..r.gen_range(0..5))
            .map(|_| Entry {
                path: of(&mut r, &["/Music/A/One.mp3", "/m/ü 日本.flac", "/a b/%41.wav", "/x/y.z/#1.mp3"]),
                // (Without one, the old reader took the artist for it.)
                title: of(&mut r, &WORDS[1..]),
                artist: of(&mut r, &WORDS),
                album: of(&mut r, &WORDS),
                genre: of(&mut r, &WORDS),
                bpm: [0.0, 126.0, 99.994, 174.126][r.gen_range(0..4)],
                rating: r.gen_range(0..7),
                duration: [0.0, 59.6, 321.0, 3723.4, 0.5][r.gen_range(0..5)],
                key: of(&mut r, &["8A", "Am", ""]),
                date_added: of(&mut r, &["2026-01-02", ""]),
            })
            .collect();
        let base = Path::new("/lists");
        for format in [Format::M3u8, Format::Pls, Format::Txt] {
            let bytes = crate::playlist_files::encode(format, &entries);
            assert_eq!(bytes, encode(format, &entries), "{i} {format:?} {entries:?}");
            assert_eq!(crate::playlist_files::parse(format, &bytes, base), parse(format, &bytes, base), "{i} {format:?} {entries:?}");
        }
        // Lines in any order, and what is in them mixed up.
        let (m3u, pls): (Vec<_>, Vec<_>) = (0..r.gen_range(0..8))
            .map(|_| {
                let (w, n) = (of(&mut r, &WORDS), r.gen_range(0..4));
                let path = of(&mut r, &["one.mp3", "sub/two.mp3", "/three.mp3", "file:///Vol/My%20Music/%zz.mp3", "file://localhost/x%C3%A9", "ü.mp3", ""]);
                let m = [path.clone(), format!("#EXTINF:{n},{w}"), format!("#EXTINF:{w}"), format!("# {w}"), format!("  {path}  ")][r.gen_range(0..5)].clone();
                let p = [format!("File{n}={path}"), format!("title{n} = {w}"), format!("LENGTH{n}={n}"), w, format!("File={path}")][r.gen_range(0..5)].clone();
                (m, p)
            })
            .unzip();
        for end in ["\n", "\r\n"] {
            for (format, text) in [(Format::M3u8, m3u.join(end)), (Format::Pls, pls.join(end))] {
                for bytes in [text.clone().into_bytes(), utf16le_bom(&text), text.chars().map(|c| if (c as u32) < 256 { c as u8 } else { 0xe9 }).collect()] {
                    // (The old reader made an entry of the folder when there was no name.)
                    let old: Vec<Entry> = parse(format, &bytes, base).into_iter().filter(|e| e.path != "/lists/").collect();
                    assert_eq!(crate::playlist_files::parse(format, &bytes, base), old, "{i} {format:?} {text}");
                }
            }
        }
        let name = of(&mut r, &WORDS) + &of(&mut r, &["", ".", "/", ":?", " . ", "y\u{1}x", "y\u{85}x"]) + &of(&mut r, &WORDS);
        // (The old one left the space that was before a dot at the end.)
        let old = safe_file_name(&name).trim_end_matches(['.', ' ']).to_string();
        assert_eq!(crate::playlist_files::safe_file_name(&name), if old.is_empty() { "Untitled Playlist".to_string() } else { old }, "{name:?}");
    }
}
