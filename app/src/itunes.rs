//! Read-only library sources shown in the tree: an iTunes library, read from an
//! iTunes Library XML file, and a rekordbox xml file. Nothing here
//! ever writes to either.

use crate::c_xml::Xml;
use crate::export::c_api::{buf_free, given, text, Buf, Text};
use std::collections::HashMap;
use std::mem::zeroed;

/// A track of an outside library.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SrcTrack {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub genre: String,
    pub composer: String,
    pub grouping: String,
    pub comment: String,
    pub bpm: f64,
    pub duration: f64,
    pub year: i32,
    /// 0–5 stars.
    pub rating: u8,
    /// File path ("" for tracks without a local file, e.g. cloud-only).
    pub path: String,
}

/// A playlist or folder of an outside library; `tracks` index into `SourceLib::tracks`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SrcNode {
    pub name: String,
    pub folder: bool,
    pub children: Vec<SrcNode>,
    pub tracks: Vec<usize>,
}

#[derive(Default)]
pub struct SourceLib {
    pub tracks: Vec<SrcTrack>,
    pub nodes: Vec<SrcNode>,
    /// The parsed rekordbox xml (cues and grids), for the rekordbox xml source.
    pub xml: Option<crate::importer::XmlLibrary>,
    /// Where it was read from, for the tree's tooltip.
    pub origin: String,
}

impl SourceLib {
    /// The node at `key` ("0/2/1": child indexes from the top level); None for "" (All Tracks).
    pub fn node(&self, key: &str) -> Option<&SrcNode> {
        let mut list = &self.nodes;
        let mut cur = None;
        for part in key.split('/').filter(|p| !p.is_empty()) {
            let n = list.get(part.parse::<usize>().ok()?)?;
            list = &n.children;
            cur = Some(n);
        }
        cur
    }
    /// Track indexes shown for `key`: everything for "", a playlist's tracks, or a folder's
    /// tracks (its playlists' tracks, each once).
    pub fn tracks_of(&self, key: &str) -> Vec<usize> {
        fn collect(n: &SrcNode, out: &mut Vec<usize>, seen: &mut std::collections::HashSet<usize>) {
            for t in &n.tracks {
                if seen.insert(*t) {
                    out.push(*t);
                }
            }
            for c in &n.children {
                collect(c, out, seen);
            }
        }
        match self.node(key) {
            None => (0..self.tracks.len()).collect(),
            Some(n) if n.folder => {
                let mut out = vec![];
                collect(n, &mut out, &mut Default::default());
                out
            }
            Some(n) => n.tracks.clone(),
        }
    }
}

// ------------------------------------------------------------------ reading (`c/src/itunes.h`)
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct ItunesTrack {
    pub path: Text,
    pub title: Text,
    pub artist: Text,
    pub album: Text,
    pub genre: Text,
    pub composer: Text,
    pub grouping: Text,
    pub comments: Text,
    pub bpm: i64,
    pub ms: i64,
    pub year: i64,
    pub rating: u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct ItunesList {
    pub name: Text,
    pub folder: bool,
    pub parent: i64,
    pub tracks: *const usize,
    pub count: usize,
}

#[repr(C)]
pub(crate) struct Itunes {
    pub tracks: *const ItunesTrack,
    pub track_count: usize,
    pub lists: *const ItunesList,
    pub list_count: usize,
    pub xml: Xml,
    pub memory: [Buf; 4],
}

extern "C" {
    fn itunes_read(xml: Text, l: *mut Itunes, error: *mut Buf) -> bool;
    fn itunes_free(l: *mut Itunes);
}

unsafe fn list<'a, T>(data: *const T, count: usize) -> &'a [T] {
    if count == 0 { &[] } else { std::slice::from_raw_parts(data, count) }
}

/// The library an iTunes Library XML describes: tracks with a local file, and the user's
/// playlists nested in their folders. The master list and the built-in category lists
/// (Music, Films, Downloaded…) are left out, as rekordbox does.
pub fn parse_itunes_xml(xml: &str) -> anyhow::Result<SourceLib> {
    /// The playlists in each folder (-1: the top), in the order of the file
    fn nodes(lists: &[ItunesList], inside: &HashMap<i64, Vec<usize>>, parent: i64, depth: usize) -> Vec<SrcNode> {
        if depth > 32 {
            return vec![];
        }
        let found = inside.get(&parent).map(|v| v.as_slice()).unwrap_or_default();
        // SAFETY: the texts and numbers are there until `itunes_free`.
        found.iter().map(|i| (*i, &lists[*i])).map(|(i, l)| unsafe { SrcNode { name: given(l.name).into_owned(), folder: l.folder, children: nodes(lists, inside, i as i64, depth + 1), tracks: list(l.tracks, l.count).to_vec() } }).collect()
    }
    // SAFETY: what was read is copied before it is freed.
    unsafe {
        let (mut l, mut error): (Itunes, Buf) = (zeroed(), zeroed());
        let result = if itunes_read(text(xml), &mut l, &mut error) {
            let own = |t| given(t).into_owned();
            let tracks = list(l.tracks, l.track_count)
                .iter()
                .map(|t| SrcTrack { title: own(t.title), artist: own(t.artist), album: own(t.album), genre: own(t.genre), composer: own(t.composer), grouping: own(t.grouping), comment: own(t.comments), bpm: t.bpm as f64, duration: t.ms as f64 / 1000.0, year: t.year as i32, rating: t.rating, path: own(t.path) })
                .collect();
            let lists = list(l.lists, l.list_count);
            let mut inside: HashMap<i64, Vec<usize>> = HashMap::new();
            for (i, x) in lists.iter().enumerate() {
                inside.entry(x.parent).or_default().push(i);
            }
            Ok(SourceLib { tracks, nodes: nodes(lists, &inside, -1, 0), ..Default::default() })
        } else {
            Err(anyhow::anyhow!("{}", String::from_utf8_lossy(list(error.data, error.len))))
        };
        itunes_free(&mut l);
        buf_free(&mut error);
        result
    }
}

/// Where an iTunes Library XML may be: the chosen file first, then the usual places.
pub fn itunes_xml_candidates(chosen: Option<&str>) -> Vec<std::path::PathBuf> {
    let mut v: Vec<std::path::PathBuf> = chosen.filter(|c| !c.trim().is_empty()).map(std::path::PathBuf::from).into_iter().collect();
    if let Some(music) = crate::c_folders::music() {
        v.push(music.join("Music").join("Library.xml"));
        v.push(music.join("iTunes").join("iTunes Music Library.xml"));
        v.push(music.join("iTunes").join("iTunes Library.xml"));
    }
    v
}

/// Load the iTunes library from the first XML file that exists.
pub fn load_itunes(chosen: Option<&str>) -> Result<SourceLib, String> {
    for p in itunes_xml_candidates(chosen) {
        if p.is_file() {
            let text = std::fs::read_to_string(&p).map_err(|e| format!("Could not read {}: {e}", p.display()))?;
            let mut lib = parse_itunes_xml(&text).map_err(|_| "The iTunes xml file specified is unable to be read properly.".to_string())?;
            lib.origin = p.to_string_lossy().to_string();
            return Ok(lib);
        }
    }
    Err("iTunes library not found. Choose its iTunes Library XML file first.".into())
}

/// A rekordbox xml file as a browsable source (All Tracks and its playlists).
pub fn load_rekordbox_xml(path: &std::path::Path) -> Result<SourceLib, String> {
    if std::fs::metadata(path).map(|m| m.len() > 1 << 30).unwrap_or(false) {
        return Err("This file is larger than 1 GB, too large to be a collection file.".into());
    }
    let text = std::fs::read_to_string(path).map_err(|e| format!("Could not read the file: {e}"))?;
    let xml = crate::importer::parse_rekordbox_xml(&text).map_err(|e| format!("This is not a readable collection file: {e}"))?;
    Ok(from_rekordbox_xml(xml, &path.to_string_lossy()))
}

pub fn from_rekordbox_xml(xml: crate::importer::XmlLibrary, origin: &str) -> SourceLib {
    let mut lib = SourceLib { origin: origin.to_string(), ..Default::default() };
    let mut by_id: HashMap<String, usize> = HashMap::new();
    let mut by_path: HashMap<String, usize> = HashMap::new();
    for (i, xt) in xml.tracks.iter().enumerate() {
        let t = &xt.track;
        by_id.insert(xt.xml_id.clone(), i);
        by_path.insert(t.path.clone(), i);
        lib.tracks.push(SrcTrack { title: t.display_title(), artist: t.artist.clone(), album: t.album.clone(), genre: t.genre.clone(), composer: t.composer.clone(), grouping: t.grouping.clone(), comment: t.comment.clone(), bpm: t.bpm, duration: t.duration, year: t.year, rating: t.rating, path: t.path.clone() });
    }
    fn conv(n: &crate::importer::XmlNode, by_id: &HashMap<String, usize>, by_path: &HashMap<String, usize>) -> SrcNode {
        SrcNode {
            name: n.name.clone(),
            folder: n.folder,
            children: n.children.iter().map(|c| conv(c, by_id, by_path)).collect(),
            tracks: n.track_keys.iter().filter_map(|k| if n.by_location { by_path.get(k) } else { by_id.get(k) }.copied()).collect(),
        }
    }
    lib.nodes = xml.playlists.iter().map(|n| conv(n, &by_id, &by_path)).collect();
    lib.xml = Some(xml);
    lib
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple Computer//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>Major Version</key><integer>1</integer>
	<key>Show Content Ratings</key><true/>
	<key>Tracks</key>
	<dict>
		<key>101</key>
		<dict>
			<key>Track ID</key><integer>101</integer>
			<key>Name</key><string>Tom &amp; Jerry &#8211; Dub</string>
			<key>Artist</key><string>Ann</string>
			<key>Album</key><string>First</string>
			<key>Genre</key><string>House</string>
			<key>Total Time</key><integer>321500</integer>
			<key>BPM</key><integer>126</integer>
			<key>Year</key><integer>2021</integer>
			<key>Rating</key><integer>80</integer>
			<key>Track Type</key><string>File</string>
			<key>Location</key><string>file:///Users/x/Music/Tom%20%26%20Jerry.mp3</string>
		</dict>
		<key>102</key>
		<dict>
			<key>Track ID</key><integer>102</integer>
			<key>Name</key><string>Second</string>
			<key>Total Time</key><integer>60000</integer>
			<key>Location</key><string>file://localhost/Volumes/USB/two.m4a</string>
		</dict>
		<key>103</key>
		<dict>
			<key>Track ID</key><integer>103</integer>
			<key>Name</key><string>Cloud only</string>
			<key>Track Type</key><string>Remote</string>
		</dict>
		<key>104</key>
		<dict>
			<key>Track ID</key><integer>104</integer>
			<key>Name</key><string>A film</string>
			<key>Has Video</key><true/>
			<key>Location</key><string>file:///Users/x/Movies/f.m4v</string>
		</dict>
	</dict>
	<key>Playlists</key>
	<array>
		<dict>
			<key>Master</key><true/>
			<key>Name</key><string>Library</string>
			<key>Playlist Persistent ID</key><string>AAAA</string>
			<key>Visible</key><false/>
			<key>Playlist Items</key>
			<array><dict><key>Track ID</key><integer>101</integer></dict></array>
		</dict>
		<dict>
			<key>Name</key><string>Music</string>
			<key>Distinguished Kind</key><integer>4</integer>
			<key>Playlist Persistent ID</key><string>BBBB</string>
		</dict>
		<dict>
			<key>Name</key><string>Sets</string>
			<key>Folder</key><true/>
			<key>Playlist Persistent ID</key><string>F001</string>
		</dict>
		<dict>
			<key>Name</key><string>Friday</string>
			<key>Playlist Persistent ID</key><string>P001</string>
			<key>Parent Persistent ID</key><string>F001</string>
			<key>Playlist Items</key>
			<array>
				<dict><key>Track ID</key><integer>102</integer></dict>
				<dict><key>Track ID</key><integer>103</integer></dict>
				<dict><key>Track ID</key><integer>101</integer></dict>
			</array>
		</dict>
		<dict>
			<key>Name</key><string>Empty</string>
			<key>Playlist Persistent ID</key><string>P002</string>
			<key>Playlist Items</key><array/>
		</dict>
	</array>
</dict>
</plist>"#;

    #[test]
    fn reads_itunes_library_xml() {
        let lib = parse_itunes_xml(XML).unwrap();
        // The cloud-only track and the film are left out.
        assert_eq!(lib.tracks.len(), 2);
        let t = &lib.tracks[0];
        assert_eq!((t.title.as_str(), t.artist.as_str(), t.path.as_str()), ("Tom & Jerry – Dub", "Ann", "/Users/x/Music/Tom & Jerry.mp3"));
        assert_eq!((t.bpm, t.duration, t.year, t.rating), (126.0, 321.5, 2021, 4));
        assert_eq!(lib.tracks[1].path, "/Volumes/USB/two.m4a");
        // The master and the built-in "Music" list are left out; Friday sits in its folder.
        assert_eq!(lib.nodes.iter().map(|n| n.name.as_str()).collect::<Vec<_>>(), ["Sets", "Empty"]);
        assert!(lib.nodes[0].folder);
        assert_eq!(lib.nodes[0].children[0].name, "Friday");
        assert_eq!(lib.nodes[0].children[0].tracks, [1, 0]);
        assert_eq!(lib.node("0/0").unwrap().name, "Friday");
        assert_eq!(lib.tracks_of("0"), [1, 0]);
        assert_eq!(lib.tracks_of(""), [0, 1]);
        assert!(lib.tracks_of("1").is_empty());
    }

    #[test]
    fn rejects_other_files() {
        assert!(parse_itunes_xml("<html></html>").is_err());
        assert!(parse_itunes_xml("<plist><dict><key>Tracks</key><dict>").is_err());
        assert!(parse_itunes_xml("<plist version=\"1.0\"><dict><key>X</key><integer>1</integer></dict></plist>").is_err());
    }
}
