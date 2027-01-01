//! How the XML file of a collection was read and written before the C library did it, and comparisons of the two.

use crate::importer::*;
use crate::model::*;
use crate::xmlexport::{tempo_select, track_attrs, ABSENT};

pub fn decode_location(loc: &str) -> String {
    let s = loc.strip_prefix("file://localhost").or_else(|| loc.strip_prefix("file://")).unwrap_or(loc);
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

pub fn parse_rekordbox_xml(text: &str) -> anyhow::Result<XmlLibrary> {
    use quick_xml::events::Event;
    // quick-xml skips a byte-order mark without counting it in its positions; drop it first so
    // positions index `text` (raw element capture slices by them).
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut reader = quick_xml::Reader::from_str(text);
    let mut tracks: Vec<XmlTrack> = vec![];
    let mut stack: Vec<XmlNode> = vec![];
    let mut roots: Vec<XmlNode> = vec![];
    let mut in_collection = false;
    let mut cur: Option<XmlTrack> = None;
    let mut tempos: Vec<(f64, f64, u8)> = vec![];
    let mut bad_attrs = 0usize;
    let mut raw_capture: Option<(usize, usize)> = None;
    let mut declared: Option<usize> = None;
    loop {
        let before = reader.buffer_position() as usize;
        let ev = reader.read_event()?;
        // Inside an unknown element of a track: copy it whole (children and text included).
        if let Some((depth, start)) = raw_capture.as_mut() {
            match &ev {
                Event::Start(_) => *depth += 1,
                Event::End(_) => {
                    *depth -= 1;
                    if *depth == 0 {
                        let end = reader.buffer_position() as usize;
                        let raw = text.get(*start..end).unwrap_or("").to_string();
                        if let Some(t) = cur.as_mut() {
                            t.extra.raw.push(raw);
                        }
                        raw_capture = None;
                    }
                }
                Event::Eof => anyhow::bail!("the file ends inside an element (truncated?)"),
                _ => {}
            }
            continue;
        }
        if let Event::Start(e) = &ev {
            let n = e.name();
            if cur.is_some() && in_collection && !matches!(n.as_ref(), b"TEMPO" | b"POSITION_MARK" | b"TRACK") {
                raw_capture = Some((1usize, before));
                continue;
            }
        }
        let (e, empty) = match &ev {
            Event::Start(e) => (Some(e.clone()), false),
            Event::Empty(e) => (Some(e.clone()), true),
            Event::End(e) => {
                let name = e.name();
                match name.as_ref() {
                    b"COLLECTION" => in_collection = false,
                    b"TRACK" if in_collection => {
                        if let Some(mut t) = cur.take() {
                            crate::importer::finish_grid(&mut t, &tempos);
                            tracks.push(t);
                        }
                        tempos.clear();
                    }
                    b"NODE" => {
                        if let Some(n) = stack.pop() {
                            if let Some(p) = stack.last_mut() {
                                p.children.push(n);
                            } else {
                                roots.push(n);
                            }
                        }
                    }
                    _ => {}
                }
                (None, false)
            }
            Event::Eof => {
                // A document cut short (unclosed collection, track or playlist) is refused
                // rather than imported in part.
                if in_collection || cur.is_some() || !stack.is_empty() {
                    anyhow::bail!("the file ends before its collection or playlists are complete (truncated?)");
                }
                break;
            }
            _ => (None, false),
        };
        let Some(e) = e else { continue };
        let mut attrs = std::collections::HashMap::new();
        let mut ordered: Vec<(String, String)> = vec![];
        for a in e.attributes() {
            let Ok(a) = a else {
                bad_attrs += 1;
                continue;
            };
            let k = String::from_utf8_lossy(a.key.as_ref()).to_string();
            let v = match a.unescape_value() {
                Ok(v) => v.to_string(),
                Err(_) => {
                    // Kept as written rather than emptied, and reported.
                    bad_attrs += 1;
                    String::from_utf8_lossy(&a.value).to_string()
                }
            };
            ordered.push((k.clone(), v.clone()));
            attrs.insert(k, v);
        }
        let get = |k: &str| attrs.get(k).cloned().unwrap_or_default();
        let num = |k: &str| attrs.get(k).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
        match e.name().as_ref() {
            b"COLLECTION" => {
                in_collection = true;
                declared = attrs.get("Entries").and_then(|v| v.parse::<usize>().ok());
            }
            b"TRACK" if in_collection => {
                let loc = decode_location(&get("Location"));
                let t = Track {
                    path: loc,
                    title: get("Name"),
                    artist: get("Artist"),
                    composer: get("Composer"),
                    album: get("Album"),
                    grouping: get("Grouping"),
                    genre: get("Genre"),
                    file_type: get("Kind").split_whitespace().next().unwrap_or("").to_ascii_lowercase(),
                    file_size: num("Size") as u64,
                    duration: num("TotalTime"),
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
                    autoload_hotcue: true,
                    analyzed: 0,
                    ..Default::default()
                };
                let colour = get("Colour").to_ascii_uppercase();
                let color = match colour.trim_start_matches("0X") {
                    "FF007F" => 1,
                    "FF0000" => 2,
                    "FFA500" => 3,
                    "FFFF00" => 4,
                    "00FF00" => 5,
                    "25FDE9" => 6,
                    "0000FF" => 7,
                    "660099" => 8,
                    _ => 0,
                };
                let extra = XmlExtra { attrs: ordered.iter().filter(|(k, _)| !XML_TRACK_ATTRS.contains(&k.as_str())).cloned().collect(), nodes: vec![], orig: vec![], xml_id: get("TrackID"), ..Default::default() };
                let mut extra = extra;
                let track = Track { color, ..t };
                for (k, v) in track_attrs(&track) {
                    let original = attrs.get(k).cloned().unwrap_or_else(|| if k == "Colour" { String::new() } else { ABSENT.to_string() });
                    if original != v {
                        extra.orig.push((k.to_string(), original, v));
                    }
                }
                let xt = XmlTrack { xml_id: get("TrackID"), track, grid: None, cues: vec![], extra };
                if empty {
                    tracks.push(xt);
                } else {
                    cur = Some(xt);
                }
            }
            b"TEMPO" => {
                tempos.push((num("Inizio"), num("Bpm"), get("Battito").parse::<u8>().unwrap_or(1)));
                if let Some(t) = cur.as_mut() {
                    t.extra.tempo.push(ordered.clone());
                }
            }
            b"POSITION_MARK" if cur.is_some() && !matches!(get("Type").trim(), "0" | "4" | "") => {
                // Fade-in (1), fade-out (2), load (3) and unknown types: kept as written.
                if let Some(t) = cur.as_mut() {
                    t.extra.nodes.push(("POSITION_MARK".into(), ordered.clone()));
                }
            }
            b"POSITION_MARK" => {
                if let Some(t) = cur.as_mut() {
                    let start = num("Start");
                    let ty = num("Type") as i32;
                    let end = if ty == 4 { attrs.get("End").and_then(|v| v.parse::<f64>().ok()) } else { None };
                    let n = attrs.get("Num").and_then(|v| v.parse::<i32>().ok()).unwrap_or(-1);
                    let (r, g, b) = (num("Red") as u8, num("Green") as u8, num("Blue") as u8);
                    let kind = if n >= 0 { CueKind::Hot } else { CueKind::Memory };
                    let color = if kind == CueKind::Hot && (r, g, b) != (0, 0, 0) { nearest_hot_color([r, g, b]) } else if kind == CueKind::Hot { HOTCUE_DEFAULT } else { 0 };
                    t.cues.push(Cue { id: 0, track_id: 0, kind, slot: n, start, end, color, comment: get("Name"), active_loop: false });
                    t.extra.marks.push(ordered.clone());
                }
            }
            tag if cur.is_some() && in_collection && !matches!(tag, b"TEMPO" | b"POSITION_MARK" | b"TRACK") => {
                // Unknown element inside a collection track: kept (its attributes) as written.
                let name = String::from_utf8_lossy(tag).to_string();
                if let Some(t) = cur.as_mut() {
                    t.extra.nodes.push((name, ordered.clone()));
                }
            }
            b"NODE" => {
                let ty = get("Type");
                let name = get("Name");
                let node = XmlNode { name, folder: ty == "0", children: vec![], track_keys: vec![], by_location: get("KeyType") == "1", smart: None };
                if empty {
                    if let Some(p) = stack.last_mut() {
                        p.children.push(node);
                    } else {
                        roots.push(node);
                    }
                } else {
                    // Bounded nesting (a real collection is a few levels deep).
                    if stack.len() >= 256 {
                        anyhow::bail!("playlists are nested more than 256 levels deep");
                    }
                    stack.push(node);
                }
            }
            b"TRACK" if !in_collection => {
                if let Some(n) = stack.last_mut() {
                    let k = get("Key");
                    n.track_keys.push(if n.by_location { decode_location(&k) } else { k });
                }
            }
            _ => {}
        }
    }
    // The XML wraps everything in a ROOT folder node.
    let playlists = if roots.len() == 1 && roots[0].name == "ROOT" { roots.pop().unwrap().children } else { roots };
    let mut warnings = vec![];
    if bad_attrs > 0 {
        warnings.push(format!("{bad_attrs} attribute value(s) had invalid escapes and were kept as written"));
    }
    if let Some(n) = declared {
        if n != tracks.len() {
            warnings.push(format!("the collection declares {n} tracks but contains {}", tracks.len()));
        }
    }
    Ok(XmlLibrary { tracks, playlists, warnings })
}

fn esc(s: &str) -> String {
    // Newlines and tabs as character references: XML parsers turn literal ones in attribute
    // values into spaces.
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\n', "&#10;").replace('\r', "&#13;").replace('\t', "&#9;")
}

fn location(path: &str) -> String {
    let mut out = String::from("file://localhost");
    for b in path.bytes() {
        let c = b as char;
        if c.is_ascii_alphanumeric() || "/-_.~".contains(c) {
            out.push(c);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}


pub fn track_line_id(t: &Track, extra: &XmlExtra, id: &str) -> String {
    let mut line = format!("    <TRACK TrackID=\"{}\"", esc(id));
    for (k, v) in track_attrs(t) {
        let v = extra.orig.iter().find(|o| o.0 == k && o.2 == v).map(|o| o.1.clone()).unwrap_or(v);
        if v == ABSENT || (k == "Colour" && v.is_empty()) {
            continue;
        }
        line.push_str(&format!(" {k}=\"{}\"", esc(&v)));
    }
    line.push_str(&extra_xml(extra, "").0);
    line.push_str(">\n");
    line
}

pub fn extra_xml(e: &XmlExtra, pad: &str) -> (String, String) {
    let attrs: String = e.attrs.iter().map(|(k, v)| format!(" {k}=\"{}\"", esc(v))).collect();
    let nodes: String = e
        .nodes
        .iter()
        .map(|(tag, a)| format!("{pad}<{tag}{}/>\n", a.iter().map(|(k, v)| format!(" {k}=\"{}\"", esc(v))).collect::<String>()))
        .collect();
    // Elements with children or text go back exactly as they were written.
    let nodes = nodes + &e.raw.iter().map(|r| format!("{pad}{r}\n")).collect::<String>();
    (attrs, nodes)
}

/// A TRACK's TEMPO and cue POSITION_MARK elements: the imported originals while the grid /
/// cues are unchanged since an XML import, else from Recordbox's data as rekordbox writes them.
pub fn track_children(t: &Track, extra: &XmlExtra, grid: Option<BeatGrid>, cues: Vec<Cue>) -> String {
    let mut x = String::new();
        let raw = |attrs: &Vec<(String, String)>, tag: &str| format!("      <{tag}{}/>\n", attrs.iter().map(|(k, v)| format!(" {k}=\"{}\"", esc(v))).collect::<String>());
        if !extra.tempo.is_empty() && grid_fingerprint(&grid) == extra.grid_fp {
            // Grid unchanged since the XML import: the original TEMPO elements, as written.
            for a in &extra.tempo {
                x.push_str(&raw(a, "TEMPO"));
            }
        } else if let Some(g) = grid {
            // The per-beat records Recordbox writes to PQTZ, filtered as rekordbox does.
            let full = if t.raw_samples > 0 && t.sample_rate > 0 { t.raw_samples as f64 / t.sample_rate as f64 } else { t.duration };
            let recs: Vec<(u16, u16, u32)> = g.beats(full.max(t.duration)).iter().map(|b| (b.beat as u16, (b.bpm * 100.0).round() as u16, (b.time * 1000.0).round() as u32)).collect();
            for i in tempo_select(&recs, crate::prefs_bridge::xml_beatgrid_mode()) {
                let (beat, bpm, ms) = recs[i];
                x.push_str(&format!("      <TEMPO Inizio=\"{:.3}\" Bpm=\"{:.2}\" Metro=\"4/4\" Battito=\"{}\"/>\n", ms as f64 * 0.001, bpm as f64 * 0.01, beat));
            }
        }
        let marks_unchanged = !extra.marks.is_empty() && cues_fingerprint(&cues) == extra.cues_fp;
        if marks_unchanged {
            // Cues unchanged since the XML import: the original elements, as written.
            for a in &extra.marks {
                x.push_str(&raw(a, "POSITION_MARK"));
            }
        }
        for c in cues.into_iter().filter(|_| !marks_unchanged) {
            // rekordbox's XML writer emits numbered cues for slots A–H only (rekordbox-rea XML-003).
            if c.kind == CueKind::Hot && !(0..8).contains(&c.slot) {
                continue;
            }
            let num = if c.kind == CueKind::Hot { c.slot } else { -1 };
            // As rekordbox's writer: Type 4 and End whenever End is non-zero (rekordbox-rea XML-003;
            // the colour helper alone uses end > start).
            let end_ms = c.end.map(|e| (e * 1000.0).round() as i64).unwrap_or(0);
            let ty = if end_ms != 0 { 4 } else { 0 };
            let end = if end_ms != 0 { format!(" End=\"{:.3}\"", c.end.unwrap()) } else { String::new() };
            let rgb = if c.kind == CueKind::Hot {
                // An uncoloured hot cue gets its slot's default (loops their own), as rekordbox's
                // writer asks its default-colour helper (rekordbox-rea native-xml-trace §1).
                let idx = if (1..=64).contains(&c.color) { c.color } else { crate::model::hotcue_default_color(c.slot, c.is_loop()) };
                let [r, g, b] = hotcue_rgb(idx);
                format!(" Red=\"{r}\" Green=\"{g}\" Blue=\"{b}\"")
            } else {
                String::new()
            };
            x.push_str(&format!("      <POSITION_MARK Name=\"{}\" Type=\"{}\" Start=\"{:.3}\"{} Num=\"{}\"{}/>\n", esc(&c.comment), ty, c.start, end, num, rgb));
        }
    x
}

mod tests {
    use super::*;
    use crate::c_xml::Writer;
    use rand::{rngs::StdRng, Rng, SeedableRng};

    fn pick<'a>(r: &mut StdRng, of: &[&'a str]) -> &'a str {
        of[r.gen_range(0..of.len())]
    }

    fn attributes(r: &mut StdRng, names: &[&str]) -> String {
        const VALUES: [&str; 30] = [
            "", "0", "1", "4", "2", " 4 ", "-1", "3", "128.00", "0.125", "127.5", "abc", "A &amp; B &lt;&#233;&#xe9;&quot;", "é 日本", "line&#10;two", "a > b", "8A", "Am", "file://localhost/x/a%20b%C3%A9.mp3", "file:///y/%zz%4.wav",
            "0xFF007F", "0x660099", "153", "52", "1e2", "ROOT", "MP3 File", "it's", "2024-01-31", "  x ",
        ];
        let mut out = String::new();
        for name in names {
            if r.gen_bool(0.7) {
                let space = pick(r, &[" ", " ", "\n\t", "  "]);
                let value = pick(r, &VALUES);
                out += &if r.gen_bool(0.1) && !value.contains('\'') { format!("{space}{name} = '{value}'") } else { format!("{space}{name}=\"{value}\"") };
            }
        }
        // Mistakes that do not end the reading.
        if r.gen_bool(0.03) {
            out += pick(r, &[" alone", " Name=x y=\"1\"", " Name=\"again\" Name=\"and again\"", " Bad=\"&nope;\"", " Bad=\"1 & 2\"", " open="]);
        }
        out
    }

    const TRACK: [&str; 27] = [
        "TrackID", "Name", "Artist", "Composer", "Album", "Grouping", "Genre", "Kind", "Size", "TotalTime", "DiscNumber", "TrackNumber", "Year", "AverageBpm", "DateAdded", "BitRate", "SampleRate", "Comments", "PlayCount", "Rating", "Location", "Remixer", "Tonality", "Label", "Mix", "Colour", "Future",
    ];

    fn children(r: &mut StdRng, out: &mut String) {
        for _ in 0..r.gen_range(0..6) {
            let kind = r.gen_range(0..8);
            match kind {
                0 | 1 => {
                    // (Old versions took a tempo of 0 for a grid, without any beats.)
                    let (time, bpm) = (r.gen_range(0..90_000) as f64 / 1000.0, r.gen_range(6000..20000) as f64 / 100.0);
                    *out += &format!("<TEMPO Inizio=\"{time}\" Bpm=\"{bpm}\"{}/>", attributes(r, &["Metro", "Battito"]));
                }
                2..=4 => {
                    let a = attributes(r, &["Name", "Type", "Start", "End", "Num", "Red", "Green", "Blue", "Other"]);
                    *out += &if r.gen_bool(0.1) { format!("<POSITION_MARK{a}></POSITION_MARK >") } else { format!("<POSITION_MARK{a}/>\n") };
                }
                5 => *out += &format!("<NEW{} />", attributes(r, &["A", "B"])),
                6 => *out += pick(r, &["<G a='>'>t &amp; <H><G/></H><!-- </G> --><![CDATA[</G>]]></G>", "<?pi <x> ?>", "<!-- <TEMPO/> -->", "text", "<K>\n</K>", "<NODE Name=\"n\"><TRACK Key=\"1\"/></NODE>"]),
                _ => *out += "\r\n  ",
            }
        }
    }

    fn nodes(r: &mut StdRng, depth: usize, out: &mut String) {
        for _ in 0..r.gen_range(0..4) {
            let a = attributes(r, &["Name", "Type", "KeyType", "Count"]);
            if r.gen_bool(0.2) {
                *out += &format!("<NODE{a}/>");
                continue;
            }
            *out += &format!("<NODE{a}>");
            for _ in 0..r.gen_range(0..4) {
                *out += &format!("<TRACK{}/>", attributes(r, &["Key", "x"]));
            }
            if depth < 4 {
                nodes(r, depth + 1, out);
            }
            *out += "</NODE>";
        }
    }

    fn document(r: &mut StdRng) -> String {
        let mut x = String::from(pick(r, &["", "\u{feff}", "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n", "<!DOCTYPE DJ [ <!ELEMENT a (b)> ]>"]));
        x += "<DJ_PLAYLISTS Version=\"1.0.0\"><PRODUCT Name=\"x\"/><COLLECTION";
        x += &attributes(r, &["Entries"]);
        x += ">";
        for _ in 0..r.gen_range(0..5) {
            let a = attributes(r, &TRACK);
            if r.gen_bool(0.2) {
                x += &format!("<TRACK{a}/>");
            } else {
                x += &format!("<TRACK{a}>");
                children(r, &mut x);
                x += "</TRACK>\n";
            }
        }
        x += "</COLLECTION><PLAYLISTS>";
        if r.gen_bool(0.5) {
            x += "<NODE Type=\"0\" Name=\"ROOT\">";
            nodes(r, 0, &mut x);
            x += "</NODE>";
        } else {
            nodes(r, 0, &mut x);
        }
        x + "</PLAYLISTS></DJ_PLAYLISTS>\n"
    }

    fn told(l: &XmlLibrary) -> Vec<String> {
        fn node(n: &XmlNode, depth: usize, out: &mut Vec<String>) {
            out.push(format!("{depth} {:?} {} {} {:?}", n.name, n.folder, n.by_location, n.track_keys));
            n.children.iter().for_each(|c| node(c, depth + 1, out));
        }
        let mut out: Vec<String> = l.tracks.iter().map(|t| format!("{} {:?} {:?} {:?} {:?}", t.xml_id, t.track, t.grid, t.cues, t.extra)).collect();
        l.playlists.iter().for_each(|n| node(n, 0, &mut out));
        // (The old one counted an attribute that is there twice as two mistakes.)
        out.extend(l.warnings.iter().map(|w| w.trim_start_matches(|c: char| c.is_ascii_digit()).to_string()));
        out
    }

    #[test]
    fn collections_are_read_as_before() {
        let mut r = StdRng::seed_from_u64(21);
        for _ in 0..4000 {
            let x = document(&mut r);
            let (old, new) = (parse_rekordbox_xml(&x).unwrap(), crate::importer::parse_rekordbox_xml(&x).unwrap());
            assert_eq!(told(&new), told(&old), "{x}");
        }
    }

    /// Cut off, or with other characters in it: what both can read is the same, and what was refused still is.
    #[test]
    fn damaged_collections_are_refused_as_before() {
        let mut r = StdRng::seed_from_u64(22);
        let (mut both, mut refused, mut odd) = (0, 0, vec![]);
        for _ in 0..20_000 {
            let mut x = document(&mut r);
            let at = x.floor_char_boundary(r.gen_range(0..x.len()));
            if r.gen_bool(0.3) {
                x.truncate(at);
            } else {
                x.insert_str(at, pick(&mut r, &["<", ">", "\"", "'", "/", "&", "</TRACK>", "</NODE>", "<TRACK>", "<!--", "<?", "=", " ", "</"]));
            }
            // (The old one could fail on a "%" with a letter of more than one byte behind it.)
            let old = std::panic::catch_unwind(|| parse_rekordbox_xml(&x));
            let (Ok(old), new) = (old, crate::importer::parse_rekordbox_xml(&x)) else { continue };
            match (old, new) {
                (Ok(old), Ok(new)) => {
                    // A mistake within one attribute may leave other attributes of that element.
                    if (new.tracks.len(), new.playlists.len()) != (old.tracks.len(), old.playlists.len()) {
                        odd.push(format!("other numbers: {x}"));
                    }
                    both += 1;
                }
                (Err(_), Err(_)) => refused += 1,
                // (A loose quote in the DOCTYPE is a mistake, and so is a file without a collection or that is cut off.)
                (Ok(old), Err(e)) if ["cut off", "no collection", "DOCTYPE"].iter().any(|k| e.to_string().contains(k)) || old.tracks.is_empty() => {}
                (Ok(_), Err(e)) => odd.push(format!("now refused: {e}: {x}")),
                // (A loose "&" between the elements, or a "<" in the DOCTYPE, is no reason to refuse a file.)
                (Err(e), Ok(_)) if ["entity", "DOCTYPE"].iter().any(|k| e.to_string().contains(k)) => {}
                (Err(e), Ok(_)) => odd.push(format!("now read: {e}: {x}")),
            }
        }
        assert!(odd.is_empty(), "{} differ: {:#?}", odd.len(), odd.iter().take(12).collect::<Vec<_>>());
        assert!(both > 2000 && refused > 2000, "{both} {refused}");
    }

    #[test]
    fn tracks_are_written_as_before() {
        let mut r = StdRng::seed_from_u64(23);
        for path in ["/a b/é%.mp3", "", "/x~y_z.(1)/日本", "C:\\x"] {
            assert_eq!(crate::c_xml::write_location(path), location(path));
        }
        let mut count = 0;
        while count < 4000 {
            for mut t in parse_rekordbox_xml(&document(&mut r)).unwrap().tracks {
                count += 1;
                t.extra.grid_fp = grid_fingerprint(&t.grid);
                t.extra.cues_fp = cues_fingerprint(&t.cues);
                t.track.raw_samples = r.gen_range(0..3) * 1_000_000;
                if r.gen_bool(0.3) {
                    t.track.title = "New <\"title\">\n\té".into();
                    t.track.path = "/Music/ü & %/~a-b_c.d.mp3".into();
                    t.track.rating = 3;
                }
                if r.gen_bool(0.4) {
                    t.cues.iter_mut().for_each(|c| c.start += 0.25);
                }
                if r.gen_bool(0.4) {
                    t.grid.iter_mut().flat_map(|g| &mut g.anchors).for_each(|a| a.time += 0.1);
                }
                let id = t.xml_id.clone();
                let mut w = Writer::new();
                crate::xmlexport::write_track(&mut w, &t.track, &t.extra, &id, t.grid.clone(), t.cues.clone());
                let old = track_line_id(&t.track, &t.extra, &id) + &track_children(&t.track, &t.extra, t.grid, t.cues) + &extra_xml(&t.extra, "      ").1 + "    </TRACK>\n";
                assert_eq!(w.text(), old);
            }
        }
    }

    /// What made the app stop, or go on without end.
    #[test]
    fn numbers_without_end_and_odd_locations_do_no_harm() {
        let x = |tempo: &str| format!("<COLLECTION><TRACK Location=\"/a%aé%+5%\" TotalTime=\"1e300\" AverageBpm=\"nan\">{tempo}<POSITION_MARK Start=\"inf\" Type=\"4\" End=\"inf\"/></TRACK></COLLECTION>");
        for tempo in ["<TEMPO Inizio=\"1\" Bpm=\"inf\"/>", "<TEMPO Inizio=\"-1e300\" Bpm=\"120\"/>", "<TEMPO Inizio=\"1\" Bpm=\"0\"/>", "<TEMPO Inizio=\"1\" Bpm=\"1e-9\"/>"] {
            let l = crate::importer::parse_rekordbox_xml(&x(tempo)).unwrap();
            let t = &l.tracks[0];
            assert_eq!((t.track.path.as_str(), t.track.bpm, t.cues[0].start, t.cues[0].end), ("/a%aé%+5%", 0.0, 0.0, None));
            assert!(t.track.duration <= 1e6 && t.grid.is_none(), "{tempo}");
        }
    }

    /// The file that was there stays until the new one is complete.
    #[test]
    fn a_collection_is_saved_at_once() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("collection.xml");
        std::fs::write(&path, "before").unwrap();
        let mut w = Writer::new();
        w.start(0);
        w.playlists(1);
        w.list(0, "A & B\u{1}", 1);
        w.key(0, "7");
        w.node_end(0);
        w.end();
        w.save(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text, w.text());
        let l = crate::importer::parse_rekordbox_xml(&text).unwrap();
        assert_eq!((l.playlists[0].name.as_str(), &l.playlists[0].track_keys), ("A & B", &vec!["7".to_string()]));
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
        assert!(w.save(&dir.path().join("none/x.xml")).is_err());
    }
}
