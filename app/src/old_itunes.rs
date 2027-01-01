//! How the library of iTunes was read before the C library did it, and a comparison of the two.

use crate::itunes::{SourceLib, SrcNode, SrcTrack};
use std::collections::HashMap;

// ------------------------------------------------------------------------------ property lists
#[derive(Clone, Debug, PartialEq)]
enum Pl {
    Dict(Vec<(String, Pl)>),
    Array(Vec<Pl>),
    Str(String),
    Int(i64),
    Real(f64),
    Bool(bool),
}

impl Pl {
    pub fn get(&self, key: &str) -> Option<&Pl> {
        match self {
            Pl::Dict(v) => v.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn str(&self, key: &str) -> String {
        match self.get(key) {
            Some(Pl::Str(s)) => s.clone(),
            Some(Pl::Int(i)) => i.to_string(),
            _ => String::new(),
        }
    }
    pub fn int(&self, key: &str) -> i64 {
        match self.get(key) {
            Some(Pl::Int(i)) => *i,
            Some(Pl::Real(r)) => *r as i64,
            Some(Pl::Str(s)) => s.parse().unwrap_or(0),
            _ => 0,
        }
    }
    pub fn flag(&self, key: &str) -> bool {
        matches!(self.get(key), Some(Pl::Bool(true)))
    }
}

fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest.find(';').filter(|e| *e <= 10) else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let ent = &rest[1..end];
        let ch = match ent {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => ent.strip_prefix("#x").or_else(|| ent.strip_prefix("#X")).and_then(|h| u32::from_str_radix(h, 16).ok()).or_else(|| ent.strip_prefix('#').and_then(|d| d.parse::<u32>().ok())).and_then(char::from_u32),
        };
        match ch {
            Some(c) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

struct PlParser<'a> {
    s: &'a str,
    pos: usize,
    depth: usize,
}

impl<'a> PlParser<'a> {
    /// The next tag: (name, closing, self-closing), skipping text, comments and declarations.
    fn next_tag(&mut self) -> anyhow::Result<(&'a str, bool, bool)> {
        loop {
            let Some(i) = self.s[self.pos..].find('<') else { anyhow::bail!("the file ends inside an element (truncated?)") };
            let start = self.pos + i;
            let rest = &self.s[start..];
            if rest.starts_with("<!--") {
                let end = rest.find("-->").ok_or_else(|| anyhow::anyhow!("unterminated comment"))?;
                self.pos = start + end + 3;
                continue;
            }
            let end = rest.find('>').ok_or_else(|| anyhow::anyhow!("unterminated tag"))?;
            self.pos = start + end + 1;
            let inner = &rest[1..end];
            if inner.starts_with('?') || inner.starts_with('!') {
                continue;
            }
            let closing = inner.starts_with('/');
            let selfc = inner.ends_with('/');
            let name = inner.trim_start_matches('/').trim_end_matches('/').split_whitespace().next().unwrap_or("");
            return Ok((name, closing, selfc));
        }
    }
    /// Text up to the closing tag of `name` (the opening tag was just read).
    fn text(&mut self, name: &str) -> anyhow::Result<String> {
        let close = format!("</{name}>");
        let i = self.s[self.pos..].find(&close).ok_or_else(|| anyhow::anyhow!("<{name}> is not closed"))?;
        let t = &self.s[self.pos..self.pos + i];
        self.pos += i + close.len();
        Ok(unescape(t))
    }
    fn value(&mut self, name: &str, selfc: bool) -> anyhow::Result<Pl> {
        self.depth += 1;
        if self.depth > 64 {
            anyhow::bail!("nested too deeply");
        }
        let v = match name {
            "dict" => {
                let mut items = vec![];
                while !selfc {
                    let (n, closing, sc) = self.next_tag()?;
                    if closing {
                        break;
                    }
                    if n != "key" {
                        anyhow::bail!("expected <key> in a dictionary, found <{n}>");
                    }
                    let key = if sc { String::new() } else { self.text("key")? };
                    let (vn, vclosing, vsc) = self.next_tag()?;
                    if vclosing {
                        anyhow::bail!("the key \"{key}\" has no value");
                    }
                    items.push((key, self.value(vn, vsc)?));
                }
                Pl::Dict(items)
            }
            "array" => {
                let mut items = vec![];
                while !selfc {
                    let (n, closing, sc) = self.next_tag()?;
                    if closing {
                        break;
                    }
                    items.push(self.value(n, sc)?);
                }
                Pl::Array(items)
            }
            "true" => Pl::Bool(true),
            "false" => Pl::Bool(false),
            "integer" => Pl::Int(if selfc { 0 } else { self.text(name)?.trim().parse().unwrap_or(0) }),
            "real" => Pl::Real(if selfc { 0.0 } else { self.text(name)?.trim().parse().unwrap_or(0.0) }),
            "string" | "date" | "data" => Pl::Str(if selfc { String::new() } else { self.text(name)? }),
            other => anyhow::bail!("unexpected element <{other}>"),
        };
        self.depth -= 1;
        Ok(v)
    }
}

/// Parse an XML property list (the format of "iTunes Music Library.xml" / "Library.xml").
fn parse_plist(text: &str) -> anyhow::Result<Pl> {
    let mut p = PlParser { s: text.trim_start_matches('\u{feff}'), pos: 0, depth: 0 };
    let (n, closing, selfc) = p.next_tag()?;
    if n != "plist" || closing {
        anyhow::bail!("not a property list");
    }
    if selfc {
        anyhow::bail!("empty property list");
    }
    let (n, closing, selfc) = p.next_tag()?;
    if closing {
        anyhow::bail!("empty property list");
    }
    p.value(n, selfc)
}

/// A `file://` location as a path.
fn location_path(loc: &str) -> String {
    let Some(rest) = loc.strip_prefix("file://") else { return if loc.starts_with('/') { loc.to_string() } else { String::new() } };
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    crate::c_xml::read_location(rest)
}

/// The library an iTunes Library XML describes: tracks with a local file, and the user's
/// playlists nested in their folders. The master list and the built-in category lists
/// (Music, Films, Downloaded…) are left out, as rekordbox does.
fn parse_itunes_xml(text: &str) -> anyhow::Result<SourceLib> {
    let root = parse_plist(text)?;
    let Some(Pl::Dict(tracks)) = root.get("Tracks") else { anyhow::bail!("no Tracks in this file") };
    let mut lib = SourceLib::default();
    let mut by_id: HashMap<i64, usize> = HashMap::new();
    for (_, t) in tracks {
        let path = location_path(&t.str("Location"));
        if path.is_empty() || t.str("Track Type") == "URL" {
            continue;
        }
        let kind = t.str("Kind").to_ascii_lowercase();
        if t.flag("Has Video") || t.flag("Podcast") || kind.contains("video") || kind.contains("book") {
            continue;
        }
        by_id.insert(t.int("Track ID"), lib.tracks.len());
        lib.tracks.push(SrcTrack {
            title: t.str("Name"),
            artist: t.str("Artist"),
            album: t.str("Album"),
            genre: t.str("Genre"),
            composer: t.str("Composer"),
            grouping: t.str("Grouping"),
            comment: t.str("Comments"),
            bpm: t.int("BPM") as f64,
            duration: t.int("Total Time") as f64 / 1000.0,
            year: t.int("Year") as i32,
            rating: (t.int("Rating") / 20).clamp(0, 5) as u8,
            path,
        });
    }
    // Playlists: flat in the file, each naming its parent folder by persistent ID.
    struct Raw {
        id: String,
        parent: String,
        node: SrcNode,
    }
    let mut raws: Vec<Raw> = vec![];
    if let Some(Pl::Array(pls)) = root.get("Playlists") {
        for p in pls {
            if p.flag("Master") || p.get("Distinguished Kind").is_some() {
                continue;
            }
            // "Visible" only ever appears as false (the hidden master list).
            if matches!(p.get("Visible"), Some(Pl::Bool(false))) {
                continue;
            }
            let tracks: Vec<usize> = match p.get("Playlist Items") {
                Some(Pl::Array(items)) => items.iter().filter_map(|i| by_id.get(&i.int("Track ID")).copied()).collect(),
                _ => vec![],
            };
            let folder = p.flag("Folder");
            raws.push(Raw { id: p.str("Playlist Persistent ID"), parent: p.str("Parent Persistent ID"), node: SrcNode { name: p.str("Name"), folder, children: vec![], tracks: if folder { vec![] } else { tracks } } });
        }
    }
    fn build(parent: &str, raws: &[Raw], depth: usize) -> Vec<SrcNode> {
        if depth > 32 {
            return vec![];
        }
        raws.iter()
            .filter(|r| r.parent == parent)
            .map(|r| {
                let mut n = r.node.clone();
                if n.folder && !r.id.is_empty() {
                    n.children = build(&r.id, raws, depth + 1);
                }
                n
            })
            .collect()
    }
    let known: std::collections::HashSet<&str> = raws.iter().map(|r| r.id.as_str()).collect();
    // A playlist whose parent is not in the file sits at the top level.
    let mut top = build("", &raws, 0);
    for r in raws.iter().filter(|r| !r.parent.is_empty() && !known.contains(r.parent.as_str())) {
        let mut n = r.node.clone();
        if n.folder {
            n.children = build(&r.id, &raws, 1);
        }
        top.push(n);
    }
    lib.nodes = top;
    Ok(lib)
}

#[test]
fn libraries_of_itunes_are_read_as_before() {
    use rand::{rngs::StdRng, Rng, SeedableRng};
    use std::fmt::Write;
    let mut r = StdRng::seed_from_u64(42);
    const TEXTS: [&str; 9] = ["One", "Tom &amp; Jerry", "ü &#8211; 日本", "", " spaces ", "&lt;b&gt;", "&#x1F3B5;", "a\nb", "x &quot;y&quot; &apos;"];
    const PLACES: [&str; 6] = ["file:///M/a%20b.mp3", "file://localhost/M/%C3%A9.mp3", "file:///M/%zz%26", "/M/plain.mp3", "", "http://x/y"];
    for i in 0..4000 {
        let mut s = String::from("<?xml version=\"1.0\"?>\n<!DOCTYPE plist PUBLIC \"x\" \"http://y\">\n<plist version=\"1.0\"><dict>\n<key>Major Version</key><integer>1</integer><key>Tracks</key><dict>");
        let tracks = r.gen_range(0..8);
        for n in 0..tracks {
            let mut fields = vec![format!("<key>Track ID</key><integer>{}</integer>", n * 7 % 5 + 100), format!("<key>Location</key><string>{}</string>", PLACES[r.gen_range(0..6)])];
            for name in ["Name", "Artist", "Album", "Genre", "Composer", "Grouping", "Comments", "Other"] {
                if r.gen_bool(0.6) {
                    fields.push(format!("<key>{name}</key><string>{}</string>", TEXTS[r.gen_range(0..9)]));
                }
            }
            for name in ["BPM", "Total Time", "Year", "Rating", "Play Count"] {
                if r.gen_bool(0.6) {
                    let v = [0, -5, 20, 79, 80, 126, 2021, 321_500][r.gen_range(0..8)];
                    fields.push([format!("<key>{name}</key><integer>{v}</integer>"), format!("<key>{name}</key><real>{v}.75</real>"), format!("<key>{name}</key><string>{v}</string>")][r.gen_range(0..3)].clone());
                }
            }
            for extra in ["<key>Kind</key><string>MPEG VIDEO file</string>", "<key>Podcast</key><true/>", "<key>Has Video</key><false/>", "<key>Track Type</key><string>URL</string>", "<key>A</key><dict><key>Name</key><array><string>no</string><dict/></array></dict>"] {
                if r.gen_bool(0.1) {
                    fields.push(extra.to_string());
                }
            }
            let first = r.gen_range(0..fields.len());
            fields.rotate_left(first);
            let _ = write!(s, "<key>{n}</key><dict>{}</dict>\n", fields.join(if r.gen() { "\n\t" } else { "<!-- <x> -->" }));
        }
        s += "</dict>\n";
        if r.gen_bool(0.9) {
            s += "<key>Playlists</key><array>";
            let folders = r.gen_range(0..4);
            for n in 0..r.gen_range(0..9) {
                let _ = write!(s, "<dict><key>Name</key><string>{}</string><key>Playlist Persistent ID</key><string>L{n}</string>", TEXTS[r.gen_range(0..9)]);
                if n < folders {
                    s += "<key>Folder</key><true/>";
                }
                // (A folder can be behind what is in it. Those of a folder that isn't there went behind the others.)
                if n > 0 && r.gen() {
                    let _ = write!(s, "<key>Parent Persistent ID</key><string>L{}</string>", if n < folders { r.gen_range(0..n) } else if folders > 0 { r.gen_range(0..folders) } else { n });
                }
                for extra in ["<key>Master</key><true/>", "<key>Visible</key><false/>", "<key>Distinguished Kind</key><integer>4</integer>", "<key>All Items</key><true/>"] {
                    if n >= folders && r.gen_bool(0.06) {
                        s += extra;
                    }
                }
                s += "<key>Playlist Items</key><array>";
                for _ in 0..r.gen_range(0..6) {
                    let _ = write!(s, "<dict><key>Track ID</key><integer>{}</integer></dict>", r.gen_range(99..106));
                }
                s += "</array></dict>";
            }
            s += "</array>";
        }
        s += "</dict></plist>";
        // One in a list that is no folder (here only itself) was left out; now it is at the top.
        if s.contains("<dict><key>Name") && !s.contains("<key>Folder") && s.contains("Parent Persistent") {
            assert!(crate::itunes::parse_itunes_xml(&s).is_ok());
            continue;
        }
        let (new, old) = (crate::itunes::parse_itunes_xml(&s).unwrap(), parse_itunes_xml(&s).unwrap());
        assert_eq!(new.tracks, old.tracks, "{i} {s}");
        assert_eq!(new.nodes, old.nodes, "{i} {s}");
        // Damaged ones must not do harm.
        let mut b = s.into_bytes();
        for _ in 0..5 {
            let at = r.gen_range(0..b.len());
            b[at] = b"<>/&;\"x!"[r.gen_range(0..8)];
            let _ = crate::itunes::parse_itunes_xml(&String::from_utf8_lossy(&b));
        }
    }
}
