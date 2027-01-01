//! Reading track metadata and artwork from audio files (read-only) and importing a rekordbox
//! XML collection export (read-only).

use crate::model::*;
use crate::export::c_tags::{read_tags, TagText};
use std::path::Path;

pub fn read_track(path: &Path) -> Track {
    let mut t = Track {
        path: path.to_string_lossy().to_string(),
        key: -1,
        autoload_hotcue: true,
        file_type: path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase(),
        date_added: chrono::Local::now().format("%Y-%m-%d").to_string(),
        ..Default::default()
    };
    if let Ok(md) = std::fs::metadata(path) {
        t.file_size = md.len();
        if let Ok(c) = md.created() {
            let dt: chrono::DateTime<chrono::Local> = c.into();
            t.date_created = dt.format("%Y-%m-%d").to_string();
        }
    }
    let tags = read_tags(path).unwrap_or_default();
    let text = |kind| tags.text(kind).to_string();
    t.duration = std::time::Duration::from_millis(tags.duration_ms).as_secs_f64();
    t.sample_rate = tags.sample_rate;
    t.bitrate = tags.bitrate;
    t.bit_depth = tags.bit_depth;
    t.title = text(TagText::Title);
    t.artist = text(TagText::Artist);
    t.album = text(TagText::Album);
    t.genre = text(TagText::Genre);
    t.comment = text(TagText::Comment);
    t.album_artist = text(TagText::AlbumArtist);
    t.label = text(TagText::Label);
    t.remixer = text(TagText::Remixer);
    t.original_artist = text(TagText::OriginalArtist);
    t.composer = text(TagText::Composer);
    t.lyricist = text(TagText::Lyricist);
    t.grouping = text(TagText::Grouping);
    t.mix_name = text(TagText::MixName);
    t.track_no = tags.track as i32;
    t.disc_no = tags.disc as i32;
    t.year = tags.year as i32;
    let date = tags.text(TagText::Date);
    if date.len() >= 4 {
        t.release_date = date.to_string();
        if t.year == 0 {
            t.year = date.get(..4).and_then(|y| y.parse().ok()).unwrap_or(0);
        }
    }
    if let Ok(b) = tags.text(TagText::Bpm).trim().parse::<f64>() {
        if b > 0.0 && b < 1000.0 {
            t.bpm = b;
        }
    }
    let key = tags.text(TagText::Key);
    if !key.is_empty() {
        t.key = parse_key(key);
        t.key_text = key.trim().to_string();
    }
    if let Some((data, png)) = &tags.picture {
        let ext = if *png { "png" } else { "jpg" };
        let mut h: u64 = 1469598103934665603;
        for b in data.iter().step_by(7) {
            h = (h ^ *b as u64).wrapping_mul(1099511628211);
        }
        h ^= data.len() as u64;
        let out = crate::db::artwork_dir().join(format!("{h:016x}.{ext}"));
        if !out.exists() {
            let _ = std::fs::write(&out, data);
        }
        t.artwork = out.to_string_lossy().to_string();
    }
    if t.title.trim().is_empty() {
        t.title = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    }
    t
}

/// Collect audio files from files and folders.
pub fn collect_audio(paths: &[std::path::PathBuf]) -> Vec<std::path::PathBuf> {
    let mut out = vec![];
    for p in paths {
        if p.is_dir() {
            for e in walkdir::WalkDir::new(p).follow_links(true).into_iter().flatten() {
                let ep = e.path();
                let hidden = ep.file_name().and_then(|n| n.to_str()).map(|n| n.starts_with('.')).unwrap_or(false);
                if e.file_type().is_file() && !hidden && crate::audio::has_audio_extension(ep) {
                    out.push(ep.to_path_buf());
                }
            }
        } else if crate::audio::has_audio_extension(p) {
            out.push(p.clone());
        }
    }
    out.sort();
    out.dedup();
    out
}

// ------------------------------------------------------------------------------------------
// rekordbox XML (File > Export Collection in xml format) import
// ------------------------------------------------------------------------------------------

#[derive(Clone)]
pub struct XmlTrack {
    pub xml_id: String,
    pub track: Track,
    pub grid: Option<BeatGrid>,
    pub cues: Vec<Cue>,
    /// What Recordbox doesn't model, kept to be written back on XML export: unknown TRACK
    /// attributes and unknown child elements (e.g. fade-in/out and load marks).
    pub extra: XmlExtra,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct XmlExtra {
    /// Unknown TRACK attributes in document order.
    pub attrs: Vec<(String, String)>,
    /// Unknown child elements, as (tag, attributes in order).
    pub nodes: Vec<(String, Vec<(String, String)>)>,
    /// Known attributes whose imported text differs from how Recordbox writes the imported
    /// value: (attribute, original text or ABSENT, Recordbox's text at import). Written back
    /// while the field is unedited.
    #[serde(default)]
    pub orig: Vec<(String, String, String)>,
    /// The TEMPO and cue POSITION_MARK elements as imported (all attributes, in order), with
    /// fingerprints of the grid and cues they became: while those are unchanged, export writes
    /// the original elements (meter, precision and unknown attributes kept).
    #[serde(default)]
    pub tempo: Vec<Vec<(String, String)>>,
    #[serde(default)]
    pub marks: Vec<Vec<(String, String)>>,
    #[serde(default)]
    pub grid_fp: String,
    #[serde(default)]
    pub cues_fp: String,
    /// The TrackID the XML gave this track (written back when free, so playlists made
    /// elsewhere keep referring to the same IDs).
    #[serde(default)]
    pub xml_id: String,
    /// Unknown elements with children or text, exactly as written (including nested ones).
    #[serde(default)]
    pub raw: Vec<String>,
}

/// Fingerprint of a beat grid for "unchanged since import".
pub fn grid_fingerprint(g: &Option<crate::model::BeatGrid>) -> String {
    serde_json::to_string(g).unwrap_or_default()
}

/// Fingerprint of a track's cues (ids aside) for "unchanged since import".
pub fn cues_fingerprint(cues: &[Cue]) -> String {
    let mut v: Vec<String> = cues.iter().map(|c| format!("{:?}|{}|{:.6}|{:?}|{}|{}", c.kind, c.slot, c.start, c.end.map(|e| (e * 1e6).round() as i64), c.color, c.comment)).collect();
    v.sort();
    v.join("\n")
}

impl XmlExtra {
    pub fn is_empty(&self) -> bool {
        self.attrs.is_empty() && self.nodes.is_empty() && self.orig.is_empty() && self.tempo.is_empty() && self.marks.is_empty() && self.xml_id.is_empty() && self.raw.is_empty()
    }
}

/// TRACK attributes Recordbox reads (and writes back from its own data).
pub const XML_TRACK_ATTRS: [&str; 26] = [
    "TrackID", "Name", "Artist", "Composer", "Album", "Grouping", "Genre", "Kind", "Size", "TotalTime", "DiscNumber", "TrackNumber", "Year", "AverageBpm", "DateAdded", "BitRate", "SampleRate", "Comments", "PlayCount", "Rating", "Location", "Remixer", "Tonality", "Label", "Mix", "Colour",
];

pub struct XmlNode {
    pub name: String,
    pub folder: bool,
    pub children: Vec<XmlNode>,
    /// Track references: TrackIDs, or (KeyType="1") decoded file locations.
    pub track_keys: Vec<String>,
    pub by_location: bool,
    /// Intelligent playlist rule (from a rekordbox library; My Tag values are still
    /// "\u{1}category\u{1f}tag" names, resolved when the playlist is created).
    pub smart: Option<crate::smart::SmartRule>,
}

pub struct XmlLibrary {
    pub tracks: Vec<XmlTrack>,
    pub playlists: Vec<XmlNode>,
    /// Problems found while reading (bad escapes, count mismatches), for the import report.
    pub warnings: Vec<String>,
}

pub use crate::c_xml::read_location as decode_location;

pub fn parse_rekordbox_xml(text: &str) -> anyhow::Result<XmlLibrary> {
    use crate::c_xml::{Collection, Item, Kind};
    let file = Collection::read(text).map_err(|e| anyhow::anyhow!(e))?;
    let mut tracks: Vec<XmlTrack> = vec![];
    let mut tempos: Vec<(f64, f64, u8)> = vec![];
    // Each playlist or folder, and the number of the item of it.
    let mut nodes: Vec<(usize, Option<usize>, XmlNode)> = vec![];
    for (number, item) in file.items().enumerate() {
        let get = |k: &str| item.get(k).unwrap_or_default();
        // The track before it is complete; tempos can be between its cues.
        if matches!(item.kind, Kind::Track | Kind::Node | Kind::Key) {
            if let Some(t) = tracks.last_mut() {
                finish_grid(t, &std::mem::take(&mut tempos));
            }
        }
        match item.kind {
            Kind::Track => tracks.push(read_xml_track(&item)),
            Kind::Tempo => {
                tempos.push((number_of(&item, "Inizio"), number_of(&item, "Bpm"), get("Battito").parse::<u8>().unwrap_or(1)));
                if let Some(t) = tracks.last_mut() {
                    t.extra.tempo.push(item.attributes());
                }
            }
            Kind::Mark => {
                if let Some(t) = tracks.last_mut() {
                    t.cues.push(read_xml_cue(&item));
                    t.extra.marks.push(item.attributes());
                }
            }
            // Fade-in (1), fade-out (2), load (3) and unknown types, and unknown elements: kept as written.
            Kind::Other => {
                if let Some(t) = tracks.last_mut() {
                    t.extra.nodes.push((item.text(), item.attributes()));
                }
            }
            Kind::Raw => {
                if let Some(t) = tracks.last_mut() {
                    t.extra.raw.push(item.text());
                }
            }
            Kind::Node => {
                let node = XmlNode { name: get("Name"), folder: get("Type") == "0", children: vec![], track_keys: vec![], by_location: get("KeyType") == "1", smart: None };
                nodes.push((number, item.parent, node));
            }
            Kind::Key => {
                if let Ok(i) = nodes.binary_search_by_key(&item.parent, |n| Some(n.0)) {
                    let n = &mut nodes[i].2;
                    n.track_keys.push(if n.by_location { decode_location(&item.text()) } else { item.text() });
                }
            }
        }
    }
    if let Some(t) = tracks.last_mut() {
        finish_grid(t, &tempos);
    }
    // From the last one on, each is complete when it is moved into its folder, which is before it.
    let mut roots: Vec<XmlNode> = vec![];
    while let Some((_, parent, mut node)) = nodes.pop() {
        node.children.reverse();
        match nodes.binary_search_by_key(&parent, |n| Some(n.0)) {
            Ok(i) => nodes[i].2.children.push(node),
            Err(_) => roots.push(node),
        }
    }
    roots.reverse();
    // The XML wraps everything in a ROOT folder node.
    let playlists = if roots.len() == 1 && roots[0].name == "ROOT" { roots.pop().unwrap().children } else { roots };
    let mut warnings = vec![];
    if file.wrong() > 0 {
        warnings.push(format!("{} attribute value(s) had invalid escapes and were kept as written", file.wrong()));
    }
    if let Some(n) = file.entries() {
        if n != tracks.len() {
            warnings.push(format!("the collection declares {n} tracks but contains {}", tracks.len()));
        }
    }
    return Ok(XmlLibrary { tracks, playlists, warnings });

    /// 0 for one that is no number, or is without end.
    fn number_of(item: &Item, name: &str) -> f64 {
        item.get(name).and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite()).unwrap_or(0.0)
    }

    fn read_xml_track(item: &Item) -> XmlTrack {
        let attributes = item.attributes();
        let get = |k: &str| attributes.iter().find(|a| a.0 == k).map(|a| a.1.clone()).unwrap_or_default();
        let num = |k: &str| number_of(item, k);
        let track = Track {
            path: decode_location(&get("Location")),
            title: get("Name"),
            artist: get("Artist"),
            composer: get("Composer"),
            album: get("Album"),
            grouping: get("Grouping"),
            genre: get("Genre"),
            file_type: get("Kind").split_whitespace().next().unwrap_or("").to_ascii_lowercase(),
            file_size: num("Size") as u64,
            duration: num("TotalTime").min(LONGEST),
            disc_no: num("DiscNumber") as i32,
            track_no: num("TrackNumber") as i32,
            year: num("Year") as i32,
            bpm: num("AverageBpm"),
            date_added: get("DateAdded"),
            bitrate: num("BitRate") as u32,
            sample_rate: num("SampleRate") as u32,
            comment: get("Comments"),
            play_count: num("PlayCount") as u32,
            rating: match num("Rating") as u32 {
                0 => 0,
                r if r <= 51 => 1,
                r if r <= 102 => 2,
                r if r <= 153 => 3,
                r if r <= 204 => 4,
                _ => 5,
            },
            remixer: get("Remixer"),
            key: parse_key(&get("Tonality")),
            key_text: get("Tonality").trim().to_string(),
            label: get("Label"),
            mix_name: get("Mix"),
            color: match get("Colour").to_ascii_uppercase().trim_start_matches("0X") {
                "FF007F" => 1,
                "FF0000" => 2,
                "FFA500" => 3,
                "FFFF00" => 4,
                "00FF00" => 5,
                "25FDE9" => 6,
                "0000FF" => 7,
                "660099" => 8,
                _ => 0,
            },
            autoload_hotcue: true,
            analyzed: 0,
            ..Default::default()
        };
        let mut extra = XmlExtra { attrs: attributes.iter().filter(|(k, _)| !XML_TRACK_ATTRS.contains(&k.as_str())).cloned().collect(), xml_id: get("TrackID"), ..Default::default() };
        for (k, v) in crate::xmlexport::track_attrs(&track) {
            let original = attributes.iter().find(|a| a.0 == k).map(|a| a.1.clone()).unwrap_or_else(|| if k == "Colour" { String::new() } else { crate::xmlexport::ABSENT.to_string() });
            if original != v {
                extra.orig.push((k.to_string(), original, v));
            }
        }
        XmlTrack { xml_id: get("TrackID"), track, grid: None, cues: vec![], extra }
    }

    fn read_xml_cue(item: &Item) -> Cue {
        let num = |k: &str| number_of(item, k);
        let end = if num("Type") as i32 == 4 { item.get("End").and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite()) } else { None };
        let slot = item.get("Num").and_then(|v| v.parse::<i32>().ok()).unwrap_or(-1);
        let rgb = [num("Red") as u8, num("Green") as u8, num("Blue") as u8];
        let kind = if slot >= 0 { CueKind::Hot } else { CueKind::Memory };
        let color = match kind {
            CueKind::Hot if rgb != [0, 0, 0] => nearest_hot_color(rgb),
            CueKind::Hot => HOTCUE_DEFAULT,
            _ => 0,
        };
        Cue { id: 0, track_id: 0, kind, slot, start: num("Start"), end, color, comment: item.get("Name").unwrap_or_default(), active_loop: false }
    }
}

/// Seconds. What is longer in a file is a mistake, and would give beats without end.
const LONGEST: f64 = 1_000_000.0;

pub(crate) fn finish_grid(t: &mut XmlTrack, tempos: &[(f64, f64, u8)]) {
    if tempos.is_empty() {
        return;
    }
    // Every TEMPO entry is kept: the original also writes same-tempo entries where its
    // millisecond beat positions drift from the rounded tempo, so they carry timing.
    let mut anchors: Vec<GridAnchor> = vec![];
    for (time, bpm, beat) in tempos {
        // (One that can not be true would give no beats, or beats without end.)
        if !(1.0..=1000.0).contains(bpm) || time.abs() > LONGEST || anchors.last().map(|a| *time <= a.time).unwrap_or(false) {
            continue;
        }
        anchors.push(GridAnchor { time: *time, bpm: *bpm, beat: (*beat).clamp(1, 4) });
    }
    if !anchors.is_empty() {
        t.grid = Some(BeatGrid { anchors, ..Default::default() });
    }
}

#[cfg(test)]
mod keytype_tests {
    #[test]
    fn location_keyed_playlist() {
        let x = r#"<?xml version="1.0" encoding="UTF-8"?><DJ_PLAYLISTS Version="1.0.0"><COLLECTION Entries="1">
<TRACK TrackID="7" Name="A" Location="file://localhost/Users/x/My%20Song.mp3"/></COLLECTION>
<PLAYLISTS><NODE Type="0" Name="ROOT" Count="1"><NODE Name="ByLoc" Type="1" KeyType="1" Entries="1">
<TRACK Key="file://localhost/Users/x/My%20Song.mp3"/></NODE></NODE></PLAYLISTS></DJ_PLAYLISTS>"#;
        let lib = super::parse_rekordbox_xml(x).unwrap();
        let n = &lib.playlists[0];
        assert!(n.by_location);
        assert_eq!(n.track_keys, vec!["/Users/x/My Song.mp3".to_string()]);
        assert_eq!(lib.tracks[0].track.path, "/Users/x/My Song.mp3");
    }
}

pub fn nearest_hot_color(rgb: [u8; 3]) -> u8 {
    let mut best = (u32::MAX, HOTCUE_DEFAULT);
    for (i, v) in HOTCUE_PALETTE.iter().enumerate() {
        let c = [(v >> 16) as u8, (v >> 8) as u8, *v as u8];
        let d: u32 = (0..3).map(|k| (c[k] as i32 - rgb[k] as i32).pow(2) as u32).sum();
        if d < best.0 {
            best = (d, i as u8 + 1);
        }
    }
    best.1
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every field has a text of its own, so that none can be in the place of another.
    #[test]
    fn a_track_has_the_tags_of_its_file() {
        let frames = [
            ("TIT2", "Title"), ("TPE1", "Artist"), ("TALB", "Album"), ("TCON", "House"), ("TPE2", "Album artist"), ("TPUB", "Label"),
            ("TPE4", "Remixer"), ("TOPE", "Original artist"), ("TCOM", "Composer"), ("TEXT", "Lyricist"), ("TIT1", "Grouping"),
            ("TIT3", "Mix"), ("TDRC", "2024-05-31"), ("TKEY", " 8A "), ("TBPM", "127.5"), ("TRCK", "3/12"), ("TPOS", "2"),
        ];
        let mut body = vec![];
        for (id, text) in frames {
            body.extend(id.bytes().chain([0, 0, 0, text.len() as u8 + 1, 0, 0, 3]).chain(text.bytes()));
        }
        body.extend(b"COMM\0\0\0\x0c\0\0\x03eng\0Comment");
        let mut file = b"ID3\x04\0\0\0\0".to_vec();
        file.extend([(body.len() >> 7) as u8, (body.len() & 127) as u8]);
        file.extend(body);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Some file.mp3");
        std::fs::write(&path, &file).unwrap();
        let t = read_track(&path);
        let texts = [
            &t.title, &t.artist, &t.album, &t.genre, &t.album_artist, &t.label, &t.remixer, &t.original_artist, &t.composer, &t.lyricist,
            &t.grouping, &t.mix_name, &t.release_date, &t.key_text, &t.comment,
        ];
        assert_eq!(
            texts,
            ["Title", "Artist", "Album", "House", "Album artist", "Label", "Remixer", "Original artist", "Composer", "Lyricist", "Grouping", "Mix", "2024-05-31", "8A", "Comment"]
        );
        assert_eq!((t.year, t.track_no, t.disc_no, t.key, t.bpm), (2024, 3, 2, parse_key("8A"), 127.5));
        assert_eq!((t.file_size, t.file_type.as_str()), (file.len() as u64, "mp3"));

        // What cannot be read has the name of its file.
        std::fs::write(&path, "no music").unwrap();
        assert_eq!(read_track(&path).title, "Some file");
        assert_eq!(read_track(&dir.path().join("absent.flac")).title, "absent");
    }
    #[test]
    fn parses_xml() {
        let x = r#"<?xml version="1.0" encoding="UTF-8"?>
<DJ_PLAYLISTS Version="1.0.0"><PRODUCT Name="x" Version="7"/>
<COLLECTION Entries="1">
<TRACK TrackID="7" Name="Song" Artist="Me" Kind="MP3 File" TotalTime="200" AverageBpm="128.00" Tonality="Am" Rating="153" Location="file://localhost/Users/a/Music/My%20Song.mp3" Colour="0xFF0000">
<TEMPO Inizio="0.025" Bpm="128.00" Metro="4/4" Battito="1"/>
<POSITION_MARK Name="Drop" Type="0" Start="32.025" Num="0" Red="230" Green="40" Blue="40"/>
<POSITION_MARK Name="" Type="4" Start="1.0" End="2.875" Num="-1"/>
</TRACK></COLLECTION>
<PLAYLISTS><NODE Type="0" Name="ROOT" Count="1"><NODE Name="Set" Type="1" KeyType="0" Entries="1"><TRACK Key="7"/></NODE></NODE></PLAYLISTS>
</DJ_PLAYLISTS>"#;
        let lib = parse_rekordbox_xml(x).unwrap();
        assert_eq!(lib.tracks.len(), 1);
        let t = &lib.tracks[0];
        assert_eq!(t.track.path, "/Users/a/Music/My Song.mp3");
        assert_eq!(t.track.rating, 3);
        assert_eq!(t.track.color, 2);
        assert_eq!(t.cues.len(), 2);
        assert_eq!(t.cues[0].kind, CueKind::Hot);
        assert!(t.cues[1].is_loop());
        assert_eq!(t.grid.as_ref().unwrap().anchors.len(), 1);
        assert_eq!(lib.playlists.len(), 1);
        assert_eq!(lib.playlists[0].track_keys, vec!["7"]);
    }
}

#[cfg(test)]
mod xml_children_tests {
    #[test]
    fn unchanged_tempo_and_cues_come_back_verbatim() {
        let x = r#"<?xml version="1.0" encoding="UTF-8"?>
<DJ_PLAYLISTS Version="1.0.0"><COLLECTION Entries="1">
<TRACK TrackID="1" Name="A" Location="file://localhost/x/a.mp3" AverageBpm="128.00">
<TEMPO Inizio="0.1204" Bpm="128.00" Metro="3/4" Battito="1"/>
<POSITION_MARK Name="Drop" Type="0" Start="12.34567" Num="0" Red="40" Green="226" Blue="20" Future="x"/>
</TRACK></COLLECTION><PLAYLISTS><NODE Type="0" Name="ROOT" Count="0"></NODE></PLAYLISTS></DJ_PLAYLISTS>"#;
        let lib = super::parse_rekordbox_xml(x).unwrap();
        let xt = &lib.tracks[0];
        let mut extra = xt.extra.clone();
        extra.grid_fp = super::grid_fingerprint(&xt.grid);
        extra.cues_fp = super::cues_fingerprint(&xt.cues);
        let children = |cues| {
            let mut w = crate::c_xml::Writer::new();
            crate::xmlexport::write_children(&mut w, &xt.track, &extra, xt.grid.clone(), cues);
            w.text()
        };
        let out = children(xt.cues.clone());
        assert!(out.contains(r#"<TEMPO Inizio="0.1204" Bpm="128.00" Metro="3/4" Battito="1"/>"#), "{out}");
        assert!(out.contains(r#"Start="12.34567" Num="0" Red="40" Green="226" Blue="20" Future="x"/>"#), "{out}");
        // A moved cue is written from Recordbox's data instead (the grid still verbatim).
        let mut moved = xt.cues.clone();
        moved[0].start = 13.0;
        let out2 = children(moved);
        assert!(out2.contains(r#"Start="13.000""#) && !out2.contains("Future") && out2.contains("Metro=\"3/4\""), "{out2}");
    }
}

#[cfg(test)]
mod xml_extra_tests {
    #[test]
    fn keeps_unknown_track_fields_and_marks() {
        let x = r#"<?xml version="1.0" encoding="UTF-8"?>
<DJ_PLAYLISTS Version="1.0.0"><COLLECTION Entries="1">
<TRACK TrackID="7" Name="A &amp; B" Location="file://localhost/x/a.mp3" Future="1.23456789" AverageBpm="128.0040" Tonality="1d" Rating="60">
<TEMPO Inizio="0.120" Bpm="128.00" Metro="4/4" Battito="1"/>
<POSITION_MARK Name="" Type="0" Start="1.000" Num="0" Red="40" Green="226" Blue="20"/>
<POSITION_MARK Name="fade" Type="1" Start="2.5000004" Num="-1"/>
<NEWTHING A="b"/>
<GROUPED Kind="x"><ITEM N="1">text &amp; more</ITEM><ITEM N="2"/></GROUPED>
</TRACK></COLLECTION><PLAYLISTS><NODE Type="0" Name="ROOT" Count="0"></NODE></PLAYLISTS></DJ_PLAYLISTS>"#;
        let lib = super::parse_rekordbox_xml(x).unwrap();
        // The same document with a byte-order mark captures the same raw elements.
        let with_bom = super::parse_rekordbox_xml(&format!("\u{feff}{x}")).unwrap();
        assert_eq!(with_bom.tracks[0].extra.raw, lib.tracks[0].extra.raw);
        let t = &lib.tracks[0];
        assert_eq!(t.cues.len(), 1);
        assert_eq!(t.extra.attrs, vec![("Future".to_string(), "1.23456789".to_string())]);
        assert_eq!(t.extra.nodes.len(), 2);
        assert_eq!(t.extra.nodes[0].0, "POSITION_MARK");
        assert!(t.extra.nodes[0].1.contains(&("Start".to_string(), "2.5000004".to_string())));
        assert_eq!(t.extra.nodes[1], ("NEWTHING".to_string(), vec![("A".to_string(), "b".to_string())]));
        // Unchanged fields come back with their original text; edited ones from Recordbox.
        let written = |track: &super::Track| {
            let mut w = crate::c_xml::Writer::new();
            crate::xmlexport::write_track(&mut w, track, &t.extra, "7", None, vec![]);
            w.text()
        };
        let line = written(&t.track);
        assert!(line.contains(" Name=\"A &amp; B\""), "{line}");
        assert!(line.contains(" Location=\"file://localhost/x/a.mp3\""));
        assert!(line.contains(" Tonality=\"1d\""), "{line}");
        assert!(line.contains(" Rating=\"60\""), "{line}");
        assert!(line.contains(" AverageBpm=\"128.0040\""), "{line}");
        assert!(!line.contains("Grouping="), "absent attributes stay absent: {line}");
        assert!(line.contains(" Future=\"1.23456789\""));
        let mut edited = t.track.clone();
        edited.rating = 4;
        let line2 = written(&edited);
        assert!(line2.contains(" Rating=\"204\"") && line2.contains(" Tonality=\"1d\""), "{line2}");
        // A truncated document is refused.
        let cut = &x[..x.find("</TRACK>").unwrap()];
        assert!(super::parse_rekordbox_xml(cut).is_err());
        // Written back unchanged.
        let n = &line;
        assert!(n.contains("<POSITION_MARK Name=\"fade\" Type=\"1\" Start=\"2.5000004\" Num=\"-1\"/>"));
        assert!(n.contains("<NEWTHING A=\"b\"/>"));
        assert!(n.contains(r#"<GROUPED Kind="x"><ITEM N="1">text &amp; more</ITEM><ITEM N="2"/></GROUPED>"#), "{n}");
    }
}
