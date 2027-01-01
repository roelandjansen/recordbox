//! Playlist files: m3u / m3u8, pls and rekordbox's tab-separated playlist text
//! ("Export a playlist to a file (*.txt)", UTF-16 with a header row), written and read through the C library
//! (`c/src/playlist_file.h`).

use crate::export::c_api::{buf_free, given, text, Buf, Text};
use std::mem::zeroed;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

/// One playlist entry as the file formats carry it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub genre: String,
    pub bpm: f64,
    pub rating: u8,
    /// Seconds.
    pub duration: f64,
    pub key: String,
    pub date_added: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    M3u8,
    Pls,
    Txt,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct PlaylistEntry {
    pub path: Text,
    pub title: Text,
    pub artist: Text,
    pub album: Text,
    pub genre: Text,
    pub key: Text,
    pub date_added: Text,
    pub bpm: f64,
    pub duration: f64,
    pub rating: u8,
}

#[repr(C)]
pub(crate) struct PlaylistFile {
    pub entries: *const PlaylistEntry,
    pub count: usize,
    pub memory: Buf,
    pub text: Buf,
    pub paths: Buf,
}

extern "C" {
    fn playlist_format_of(path: Text) -> i32;
    fn playlist_write(out: *mut Buf, format: i32, entries: *const PlaylistEntry, count: usize);
    fn playlist_read(p: *mut PlaylistFile, format: i32, data: *const u8, len: usize, folder: Text) -> bool;
    fn playlist_free(p: *mut PlaylistFile);
    fn playlist_file_name(out: *mut Buf, name: Text);
}

impl Format {
    /// From a file name's extension (m3u and m3u8 are the same format; m3u8 is UTF-8 by name).
    pub fn of(path: &Path) -> Option<Format> {
        // SAFETY: the text is there during the call.
        match unsafe { playlist_format_of(text(&path.to_string_lossy())) } {
            0 => Some(Format::M3u8),
            1 => Some(Format::Pls),
            2 => Some(Format::Txt),
            _ => None,
        }
    }
}

/// What `write` adds to a buffer.
fn written(write: impl FnOnce(*mut Buf)) -> Vec<u8> {
    // SAFETY: a buffer of zeros is an empty one; its bytes are copied before it is freed.
    unsafe {
        let mut b: Buf = zeroed();
        write(&mut b);
        assert!(!b.failed, "out of memory");
        let bytes = if b.len == 0 { vec![] } else { std::slice::from_raw_parts(b.data, b.len).to_vec() };
        buf_free(&mut b);
        bytes
    }
}

/// File bytes for `format`.
pub fn encode(format: Format, entries: &[Entry]) -> Vec<u8> {
    let list: Vec<_> = entries
        .iter()
        .map(|e| PlaylistEntry { path: text(&e.path), title: text(&e.title), artist: text(&e.artist), album: text(&e.album), genre: text(&e.genre), key: text(&e.key), date_added: text(&e.date_added), bpm: e.bpm, duration: e.duration, rating: e.rating })
        .collect();
    // SAFETY: the list and its texts are there during the call.
    written(|out| unsafe { playlist_write(out, format as i32, list.as_ptr(), list.len()) })
}

/// Writes a playlist file when it is complete; one that was there stays when that fails.
pub fn save(path: &Path, format: Format, entries: &[Entry]) -> std::io::Result<()> {
    crate::c_xml::save_file(path, &encode(format, entries))
}

/// Read any supported playlist file, which is in the folder `base`.
pub fn parse(format: Format, bytes: &[u8], base: &Path) -> Vec<Entry> {
    // SAFETY: a list of zeros is an empty one; the texts are copied before it is freed.
    unsafe {
        let base = base.as_os_str().as_bytes();
        let mut p: PlaylistFile = zeroed();
        playlist_read(&mut p, format as i32, bytes.as_ptr(), bytes.len(), Text { s: base.as_ptr().cast(), len: base.len() });
        let list = if p.count == 0 { &[] } else { std::slice::from_raw_parts(p.entries, p.count) };
        let own = |t| given(t).into_owned();
        let entries = list
            .iter()
            .map(|e| Entry { path: own(e.path), title: own(e.title), artist: own(e.artist), album: own(e.album), genre: own(e.genre), bpm: e.bpm, rating: e.rating, duration: e.duration, key: own(e.key), date_added: own(e.date_added) })
            .collect();
        playlist_free(&mut p);
        entries
    }
}

/// A file name safe on every file system for a playlist called `name`.
pub fn safe_file_name(name: &str) -> String {
    // SAFETY: the text is there during the call.
    String::from_utf8_lossy(&written(|out| unsafe { playlist_file_name(out, text(name)) })).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<Entry> {
        vec![
            Entry { path: "/Music/A/One.mp3".into(), title: "One".into(), artist: "Ann".into(), album: "First".into(), genre: "House".into(), bpm: 126.0, rating: 3, duration: 321.0, key: "8A".into(), date_added: "2026-01-02".into() },
            Entry { path: "/Music/B/Zwei – ü.flac".into(), title: "Zwei – ü".into(), artist: String::new(), album: String::new(), genre: String::new(), bpm: 0.0, rating: 0, duration: 59.6, key: String::new(), date_added: String::new() },
        ]
    }

    #[test]
    fn m3u8_round_trip() {
        let text = String::from_utf8(encode(Format::M3u8, &sample())).unwrap();
        assert!(text.starts_with("#EXTM3U\n#EXTINF:321,Ann - One\n/Music/A/One.mp3\n"));
        let back = parse(Format::M3u8, text.as_bytes(), Path::new("/x"));
        assert_eq!(back.len(), 2);
        assert_eq!((back[0].path.as_str(), back[0].artist.as_str(), back[0].title.as_str(), back[0].duration), ("/Music/A/One.mp3", "Ann", "One", 321.0));
        assert_eq!((back[1].path.as_str(), back[1].title.as_str(), back[1].duration), ("/Music/B/Zwei – ü.flac", "Zwei – ü", 60.0));
    }

    #[test]
    fn m3u_relative_urls_and_latin1() {
        let text = "one.mp3\r\nsub/two.mp3\r\nfile:///Vol/My%20Music/three.mp3\r\n# note\r\n";
        let e = parse(Format::M3u8, text.as_bytes(), Path::new("/lists"));
        assert_eq!(e.iter().map(|e| e.path.as_str()).collect::<Vec<_>>(), ["/lists/one.mp3", "/lists/sub/two.mp3", "/Vol/My Music/three.mp3"]);
        // 0xE9 alone is not UTF-8: read as Latin-1.
        assert_eq!(parse(Format::M3u8, &[b'/', b'a', 0xE9, b'.', b'm', b'p', b'3'], Path::new("/"))[0].path, "/aé.mp3");
    }

    #[test]
    fn pls_round_trip() {
        let text = String::from_utf8(encode(Format::Pls, &sample())).unwrap();
        assert!(text.contains("NumberOfEntries=2") && text.contains("File2=/Music/B/Zwei – ü.flac"));
        let back = parse(Format::Pls, text.as_bytes(), Path::new("/x"));
        assert_eq!(back.len(), 2);
        assert_eq!((back[0].path.as_str(), back[0].artist.as_str(), back[0].title.as_str(), back[0].duration), ("/Music/A/One.mp3", "Ann", "One", 321.0));
    }

    #[test]
    fn txt_round_trip_utf16() {
        let bytes = encode(Format::Txt, &sample());
        assert_eq!(&bytes[..2], &[0xFF, 0xFE]);
        let text = String::from_utf16(&bytes[2..].chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()).unwrap();
        assert!(text.starts_with("#\tTrack Title\tArtist\tAlbum\tGenre\tBPM\tRating\tTime\tKey\tDate Added\tLocation\r\n1\tOne\tAnn\tFirst\tHouse\t126.00\t***  \t05:21\t8A\t2026-01-02\t/Music/A/One.mp3\r\n"));
        let back = parse(Format::Txt, &bytes, Path::new("/x"));
        let mut want = sample();
        want[1].duration = 60.0;
        assert_eq!(back, want);
    }

    #[test]
    fn txt_from_rekordbox_without_location() {
        // rekordbox's own file: its visible columns only, in its order.
        let text = "#\tArtwork\tTrack Title\tArtist\tBPM\tTime\r\n1\t\tSong\tSomeone\t128.00\t06:10\r\n";
        let e = parse(Format::Txt, text.as_bytes(), Path::new("/"));
        assert_eq!(e.len(), 1);
        assert_eq!((e[0].title.as_str(), e[0].artist.as_str(), e[0].bpm, e[0].duration, e[0].path.as_str()), ("Song", "Someone", 128.0, 370.0, ""));
        assert!(parse(Format::Txt, b"just some text\nmore", Path::new("/")).is_empty());
    }

    #[test]
    fn formats_and_names() {
        assert_eq!(Format::of(Path::new("a.M3U")), Some(Format::M3u8));
        assert_eq!(Format::of(Path::new("a.pls")), Some(Format::Pls));
        assert_eq!(Format::of(Path::new("a.txt")), Some(Format::Txt));
        assert_eq!(Format::of(Path::new("a.xml")), None);
        assert_eq!(safe_file_name("A/B: C?."), "A_B_ C_");
        assert_eq!(safe_file_name(" . "), "Untitled Playlist");
    }
}
