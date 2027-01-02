//! EDIT projects as they were written and read before the C library did it, and a comparison of the two.

use crate::edit_model::*;
use crate::edit_project::{LoadError, ProjectData, SongRef};
use std::sync::Arc;

fn esc(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    let s: String = s.nfc().collect();
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\n', "&#10;").replace('\r', "&#13;").replace('\t', "&#9;")
}

fn num(v: f64) -> String {
    if v <= NOT_LOOP {
        format!("{v:e}")
    } else {
        format!("{v}")
    }
}

fn write_cues(out: &mut String, ind: &str, tag: &str, v: &[CueLoop]) {
    out.push_str(&format!("{ind}<{tag}><data>\n"));
    for c in v {
        let a = &c.appended;
        out.push_str(&format!(
            "{ind}  <element cueid=\"{}\" loop=\"{}\" in=\"{}\" out=\"{}\">\n{ind}    <appended cueid=\"{}\" status=\"{}\" color=\"{}\" looplennumer=\"{}\" looplendenom=\"{}\" colortable=\"{}\">\n{ind}      <comment>{}</comment>\n{ind}    </appended>\n{ind}  </element>\n",
            c.cue_id,
            u8::from(c.is_loop()),
            num(c.pos_in),
            num(if c.is_loop() { c.pos_out } else { NOT_LOOP }),
            a.db_cue_id,
            a.status,
            a.color,
            a.loop_numer,
            a.loop_denom,
            a.color_table,
            esc(&a.comment)
        ));
    }
    out.push_str(&format!("{ind}</data></{tag}>\n"));
}

fn write_edit(out: &mut String, ind: &str, s: &ScoreSet) {
    out.push_str(&format!("{ind}<edit>\n{ind}  <position><data>\n"));
    for p in &s.position {
        out.push_str(&format!("{ind}    <section start=\"{}\" end=\"{}\" songstart=\"{}\" songend=\"{}\"/>\n", num(p.start), num(p.end), num(p.song_start), num(p.song_end)));
    }
    out.push_str(&format!("{ind}  </data></position>\n{ind}  <volume><data>\n"));
    for m in &s.mute {
        out.push_str(&format!("{ind}    <section start=\"{}\" end=\"{}\" vol=\"{}\"/>\n", num(m.start), num(m.end), if m.muted { 0 } else { 1 }));
    }
    out.push_str(&format!("{ind}  </data></volume>\n{ind}  <bpm><data>\n"));
    for b in &s.tempo {
        out.push_str(&format!("{ind}    <section start=\"{}\" end=\"{}\" bpm=\"{}\"/>\n", num(b.start), num(b.end), num(b.bpm)));
    }
    out.push_str(&format!("{ind}  </data></bpm>\n{ind}  <prepared>\n"));
    let i2 = format!("{ind}    ");
    write_cues(out, &i2, "hotcue", &s.prepared.hot);
    write_cues(out, &i2, "memorycue", &s.prepared.memory);
    out.push_str(&format!("{i2}<activecensor><data>\n"));
    for c in &s.prepared.censor {
        let params: String = c.appended.params.iter().enumerate().map(|(i, v)| format!(" {i}=\"{v}\"")).collect();
        out.push_str(&format!(
            "{i2}  <element in=\"{}\" out=\"{}\">\n{i2}    <appended acid=\"{}\" effect=\"{}\" on=\"{}\"><effectparams{params}/></appended>\n{i2}  </element>\n",
            num(c.pos_in),
            num(c.pos_out),
            c.appended.ac_id,
            c.appended.effect,
            u8::from(c.appended.on)
        ));
    }
    out.push_str(&format!("{i2}</data></activecensor>\n{ind}  </prepared>\n{ind}</edit>\n"));
}

/// The timeline grid: one beat per whole beat of the score, at the constant tempo.
fn write_mastergrid(out: &mut String, ind: &str, s: &ScoreSet) {
    out.push_str(&format!("{ind}<mastergrid indexoffset=\"{}\">\n{ind}  <data>\n", s.bar_offset));
    let beat_ms = s.beat_ms();
    for i in 0..=(s.len().round() as usize) {
        out.push_str(&format!("{ind}    <beat index=\"{i}\" bpm=\"{}\" position=\"{}\"/>\n", num(s.bpm), num(i as f64 * beat_ms)));
    }
    out.push_str(&format!("{ind}  </data>\n{ind}</mastergrid>\n"));
}

pub fn to_xml(p: &ProjectData) -> String {
    let mut o = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\n<project>\n  <info>\n    <app>rekordbox</app>\n");
    o.push_str(&format!("    <version>{}</version>\n  </info>\n  <tracks>\n    <track trackid=\"1\">\n", num(p.version)));
    let s = &p.song;
    o.push_str(&format!(
        "      <song id=\"{}\" uuid=\"{}\">\n        <title>{}</title>\n        <artist>{}</artist>\n        <album>{}</album>\n        <filepath>{}</filepath>\n      </song>\n",
        s.id,
        esc(&s.uuid),
        esc(&s.title),
        esc(&s.artist),
        esc(&s.album),
        esc(&s.filepath)
    ));
    write_edit(&mut o, "      ", &p.score);
    let g = &p.score.song_grid;
    o.push_str(&format!("      <songgrid length=\"{}\" bpm=\"{}\" indexoffset=\"{}\">\n        <orggrid indexoffset=\"{}\">\n          <data>\n", g.length_ms.round() as i64, num(g.nominal_bpm), g.bar_offset(), g.org_bar_offset));
    for (i, (bpm, ms)) in g.org_beats.iter().enumerate() {
        o.push_str(&format!("            <beat index=\"{i}\" bpm=\"{}\" position=\"{}\"/>\n", num(*bpm), num(*ms)));
    }
    o.push_str("          </data>\n        </orggrid>\n      </songgrid>\n    </track>\n  </tracks>\n");
    write_mastergrid(&mut o, "  ", &p.score);
    o.push_str("  <palettes>\n");
    for (order, pal) in p.palettes.iter().enumerate() {
        o.push_str(&format!("    <palette trackid=\"1\" paletteid=\"{}\" order=\"{order}\">\n      <name>{}</name>\n", pal.id, esc(&pal.name)));
        write_edit(&mut o, "      ", &pal.clip);
        write_mastergrid(&mut o, "      ", &pal.clip);
        o.push_str("    </palette>\n");
    }
    o.push_str(&format!("  </palettes>\n  <settings quantizebeat=\"{}\"/>\n</project>\n", p.quantize.file_value()));
    o
}

/// A small XML tree: what a project file needs (elements, attributes, text; declarations
/// and comments are skipped). Attribute names may start with a digit, as rekordbox's
/// `<effectparams 0="…"/>` does, which stricter parsers refuse.
#[derive(Debug, Default)]
pub struct Node {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<Node>,
    pub text: String,
}

impl Node {
    pub fn child(&self, name: &str) -> Option<&Node> {
        self.children.iter().find(|c| c.name == name)
    }
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|a| a.0 == name).map(|a| a.1.as_str())
    }
    fn f(&self, name: &str, default: f64) -> f64 {
        self.attr(name).and_then(|v| v.trim().parse::<f64>().ok()).unwrap_or(default)
    }
    fn i(&self, name: &str, default: i64) -> i64 {
        self.attr(name).and_then(|v| v.trim().parse::<f64>().ok()).map(|v| v as i64).unwrap_or(default)
    }
    fn text_of(&self, name: &str) -> String {
        self.child(name).map(|c| c.text.trim().to_string()).unwrap_or_default()
    }
    fn path(&self, names: &[&str]) -> Option<&Node> {
        let mut n = self;
        for name in names {
            n = n.child(name)?;
        }
        Some(n)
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
        let Some(end) = rest.find(';').filter(|e| *e <= 12) else {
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
            _ if ent.starts_with("#x") || ent.starts_with("#X") => u32::from_str_radix(&ent[2..], 16).ok().and_then(char::from_u32),
            _ if ent.starts_with('#') => ent[1..].parse::<u32>().ok().and_then(char::from_u32),
            _ => None,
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

pub fn parse_xml(src: &str) -> Option<Node> {
    let b = src.as_bytes();
    let mut i = 0usize;
    let mut stack: Vec<Node> = vec![Node::default()];
    while i < b.len() {
        if b[i] != b'<' {
            let end = src[i..].find('<').map(|k| i + k).unwrap_or(b.len());
            stack.last_mut()?.text.push_str(&unescape(&src[i..end]));
            i = end;
            continue;
        }
        let rest = &src[i..];
        if rest.starts_with("<!--") {
            i += rest.find("-->")? + 3;
        } else if rest.starts_with("<![CDATA[") {
            let end = rest.find("]]>")?;
            stack.last_mut()?.text.push_str(&rest[9..end]);
            i += end + 3;
        } else if rest.starts_with("<?") {
            i += rest.find("?>")? + 2;
        } else if rest.starts_with("<!") {
            i += rest.find('>')? + 1;
        } else if rest.starts_with("</") {
            let end = rest.find('>')?;
            let done = stack.pop()?;
            if done.name != rest[2..end].trim() {
                return None;
            }
            stack.last_mut()?.children.push(done);
            i += end + 1;
        } else {
            // An opening tag: name, then attributes, then ">" or "/>".
            let mut k = 1;
            let bytes = rest.as_bytes();
            while k < bytes.len() && !bytes[k].is_ascii_whitespace() && bytes[k] != b'>' && bytes[k] != b'/' {
                k += 1;
            }
            let mut node = Node { name: rest[1..k].to_string(), ..Default::default() };
            let mut closed = false;
            loop {
                while k < bytes.len() && bytes[k].is_ascii_whitespace() {
                    k += 1;
                }
                match bytes.get(k)? {
                    b'>' => {
                        k += 1;
                        break;
                    }
                    b'/' => {
                        if bytes.get(k + 1) != Some(&b'>') {
                            return None;
                        }
                        k += 2;
                        closed = true;
                        break;
                    }
                    _ => {
                        let eq = k + rest[k..].find('=')?;
                        let key = rest[k..eq].trim().to_string();
                        let mut q = eq + 1;
                        while bytes.get(q)?.is_ascii_whitespace() {
                            q += 1;
                        }
                        let quote = *bytes.get(q)?;
                        if quote != b'"' && quote != b'\'' {
                            return None;
                        }
                        let close = q + 1 + rest[q + 1..].find(quote as char)?;
                        node.attrs.push((key, unescape(&rest[q + 1..close])));
                        k = close + 1;
                    }
                }
            }
            i += k;
            if closed {
                stack.last_mut()?.children.push(node);
            } else {
                stack.push(node);
            }
        }
    }
    if stack.len() != 1 {
        return None;
    }
    stack.pop()?.children.into_iter().next()
}

fn data<'a>(n: &'a Node, tag: &str) -> Vec<&'a Node> {
    n.path(&[tag, "data"]).map(|d| d.children.iter().collect()).unwrap_or_default()
}

fn read_cues(prepared: &Node, tag: &str) -> Vec<CueLoop> {
    data(prepared, tag)
        .into_iter()
        .filter(|e| e.name == "element")
        .map(|e| {
            let ap = e.child("appended");
            let g = |k: &str| ap.map(|a| a.i(k, 0)).unwrap_or(0);
            CueLoop {
                cue_id: e.i("cueid", 0) as i32,
                pos_in: e.f("in", NOT_LOOP),
                // (rekordbox reads `out` only when `loop` is set.)
                pos_out: if e.i("loop", 0) != 0 { e.f("out", NOT_LOOP) } else { NOT_LOOP },
                appended: CueAppended { db_cue_id: g("cueid"), status: g("status") as i32, color: g("color") as u8, comment: ap.map(|a| a.text_of("comment")).unwrap_or_default(), loop_numer: g("looplennumer") as i32, loop_denom: g("looplendenom") as i32, color_table: g("colortable") as u8 },
            }
        })
        .collect()
}

fn read_edit(edit: &Node, track_id: i64, bar_offset: i32, grid: Arc<SongGrid>) -> Option<ScoreSet> {
    let position: Vec<PosSec> = data(edit, "position")
        .into_iter()
        .map(|s| {
            let (a, ss) = (s.f("start", NOT_LOOP), s.f("songstart", NOT_LOOP));
            PosSec { start: a, end: s.f("end", NOT_LOOP).max(a), song_start: ss, song_end: s.f("songend", NOT_LOOP).max(ss) }
        })
        .collect();
    let mute: Vec<MuteSec> = data(edit, "volume")
        .into_iter()
        .map(|s| {
            let a = s.f("start", NOT_LOOP);
            MuteSec { start: a, end: s.f("end", NOT_LOOP).max(a), muted: s.f("vol", 1.0) < 1.0 }
        })
        .collect();
    let tempo: Vec<BpmSec> = data(edit, "bpm")
        .into_iter()
        .map(|s| {
            let a = s.f("start", NOT_LOOP);
            BpmSec { start: a, end: s.f("end", NOT_LOOP).max(a), bpm: s.f("bpm", -1.0) }
        })
        .collect();
    let bpm = tempo.first()?.bpm;
    let prepared = match edit.child("prepared") {
        Some(p) => Prepared {
            hot: read_cues(p, "hotcue"),
            memory: read_cues(p, "memorycue"),
            censor: data(p, "activecensor")
                .into_iter()
                .filter(|e| e.name == "element")
                .map(|e| {
                    let ap = e.child("appended");
                    let mut params: Vec<(usize, i32)> = ap.and_then(|a| a.child("effectparams")).map(|ep| ep.attrs.iter().filter_map(|(k, v)| Some((k.parse().ok()?, v.trim().parse().ok()?))).collect()).unwrap_or_default();
                    params.sort();
                    Censor { pos_in: e.f("in", NOT_LOOP), pos_out: e.f("out", NOT_LOOP), appended: CensorAppended { ac_id: ap.map(|a| a.i("acid", 0)).unwrap_or(0) as i32, effect: ap.map(|a| a.i("effect", 0)).unwrap_or(0) as u8, on: ap.map(|a| a.i("on", 0)).unwrap_or(0) != 0, params: params.into_iter().map(|p| p.1).collect() } }
                })
                .collect(),
        },
        None => Prepared::default(),
    };
    let s = ScoreSet { track_id, bpm, bar_offset, position, mute, tempo, prepared, song_grid: grid };
    s.is_valid().then_some(s)
}

/// Read a project. `Err(Damaged)` for anything that is not a complete, valid project. A
/// `version` above `FILE_VERSION` still reads (the caller asks before using it).
pub fn from_xml(text: &str) -> Result<ProjectData, LoadError> {
    let bad = LoadError::Damaged;
    let root = parse_xml(text).filter(|r| r.name == "project").ok_or(LoadError::Damaged)?;
    let version: f64 = root.path(&["info", "version"]).and_then(|v| v.text.trim().parse().ok()).ok_or(LoadError::Damaged)?;
    let track = root.path(&["tracks", "track"]).ok_or(LoadError::Damaged)?;
    let sn = track.child("song").ok_or(LoadError::Damaged)?;
    let song = SongRef { id: sn.i("id", 0), uuid: sn.attr("uuid").unwrap_or_default().to_string(), title: sn.text_of("title"), artist: sn.text_of("artist"), album: sn.text_of("album"), filepath: sn.text_of("filepath") };
    if song.id == 0 {
        return Err(bad);
    }
    let sg = track.child("songgrid").ok_or(LoadError::Damaged)?;
    let org = sg.child("orggrid").ok_or(LoadError::Damaged)?;
    let org_beats: Vec<(f64, f64)> = data(sg, "orggrid").into_iter().filter(|b| b.name == "beat").map(|b| (b.f("bpm", -1.0), b.f("position", NOT_LOOP))).collect();
    if org_beats.is_empty() || org_beats.iter().any(|b| b.1 <= NOT_LOOP) || !(sg.f("bpm", -1.0) > 0.0) {
        return Err(bad);
    }
    let grid = Arc::new(SongGrid::new(org_beats, org.i("indexoffset", 0) as i32, sg.f("length", 0.0), sg.f("bpm", -1.0)));
    let master_off = root.child("mastergrid").map(|m| m.i("indexoffset", 0)).unwrap_or(0) as i32;
    let score = read_edit(track.child("edit").ok_or(LoadError::Damaged)?, song.id, master_off, grid.clone()).ok_or(LoadError::Damaged)?;
    let mut pals: Vec<(i64, PaletteClip)> = vec![];
    for p in root.child("palettes").map(|p| p.children.iter().filter(|c| c.name == "palette").collect::<Vec<_>>()).unwrap_or_default() {
        let order = p.i("order", -1);
        // (rekordbox rejects a file with an entry that has no order.)
        if order < 0 {
            return Err(bad);
        }
        let off = p.child("mastergrid").map(|m| m.i("indexoffset", 0)).unwrap_or(0) as i32;
        let clip = read_edit(p.child("edit").ok_or(LoadError::Damaged)?, song.id, off, grid.clone()).ok_or(LoadError::Damaged)?;
        pals.push((order, PaletteClip { id: p.i("paletteid", 0).max(0) as u32, name: p.text_of("name"), clip: Arc::new(clip) }));
    }
    pals.sort_by_key(|p| p.0);
    let quantize = Quantize::from_file(root.child("settings").map(|s| s.i("quantizebeat", 0)).unwrap_or(0) as i32);
    Ok(ProjectData { version, song, score, palettes: pals.into_iter().map(|p| p.1).collect(), quantize })
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_edit_file as new;
    use crate::edit_project::tests::project;
    use rand::{rngs::StdRng, Rng, SeedableRng};

    /// Other numbers and texts in the same places, such that the parts still fit together.
    fn varied(r: &mut StdRng) -> ProjectData {
        let texts = ["", "a", " b ", "Tom & Jerry", "<x> \"y\" 'z'", "e\u{301}té", "&amp;", "日本", "two\nlines\tand\r\nmore", "]]>", "<!-- no -->"];
        let any = |r: &mut StdRng| texts[r.gen_range(0..texts.len())].to_string();
        let mut p = project();
        let bpm = [120.0, 87.5, 174.03, 1e-5, 499.0, r.gen_range(40.0..499.0)][r.gen_range(0..6)];
        let beats: Vec<(f64, f64)> = (0..r.gen_range(1..40)).map(|i| (r.gen_range(60.0..200.0), i as f64 * 500.0 + r.gen::<f64>())).collect();
        let grid = Arc::new(SongGrid::new(beats, r.gen_range(0..4), r.gen_range(0.0..40000.0), r.gen_range(40.0..499.0)));
        let mut vary = |s: &mut ScoreSet, r: &mut StdRng| {
            s.bpm = bpm;
            s.bar_offset = r.gen_range(-4..8);
            s.tempo.iter_mut().for_each(|t| t.bpm = bpm);
            for p in &mut s.position {
                let by = r.gen_range(-8..8) as f64 / 4.0;
                p.song_start += by;
                p.song_end += by;
            }
            for c in s.prepared.hot.iter_mut().chain(&mut s.prepared.memory) {
                c.cue_id = r.gen();
                c.pos_in = [r.gen::<f64>() * 64.0, 1e-7 * r.gen::<f64>(), 1e18, -0.0][r.gen_range(0..4)];
                c.pos_out = if r.gen() { c.pos_in + r.gen_range(1.0..9.0) } else { NOT_LOOP };
                if c.pos_out <= c.pos_in {
                    c.pos_out = NOT_LOOP;
                }
                c.appended = CueAppended { db_cue_id: r.gen_range(-(1 << 52)..1 << 52), status: r.gen(), color: r.gen(), comment: any(r), loop_numer: r.gen(), loop_denom: r.gen(), color_table: r.gen() };
            }
            for c in &mut s.prepared.censor {
                c.pos_in = r.gen();
                c.pos_out = r.gen();
                c.appended = CensorAppended { ac_id: r.gen(), effect: r.gen(), on: r.gen(), params: (0..r.gen_range(0..12)).map(|_| r.gen()).collect() };
            }
            s.song_grid = grid.clone();
        };
        vary(&mut p.score, r);
        for a in &mut p.palettes {
            a.id = r.gen();
            a.name = any(r);
            vary(Arc::make_mut(&mut a.clip), r);
        }
        p.version = [1.0, 1.5, 2.0][r.gen_range(0..3)];
        p.song = SongRef { id: 1, uuid: any(r), title: any(r), artist: any(r), album: any(r), filepath: any(r) };
        p.quantize = [Quantize::Auto, Quantize::One, Quantize::Four][r.gen_range(0..3)];
        p
    }

    #[test]
    fn projects_are_written_and_read_as_before() {
        let mut r = StdRng::seed_from_u64(7);
        let mut read = 0;
        for i in 0..300 {
            let p = if i == 0 { project() } else { varied(&mut r) };
            let xml = to_xml(&p);
            assert!(new::to_xml(&p) == xml, "project {i}");
            let back = from_xml(&xml).ok();
            assert_eq!(new::from_xml(&xml), back, "project {i}");
            read += usize::from(back.is_some());
        }
        assert!(read > 250, "{read}");
    }

    /// Attributes and elements that are not there, or have something else in them.
    #[test]
    fn damaged_projects_are_read_as_before() {
        let mut r = StdRng::seed_from_u64(8);
        let mut read = 0;
        for _ in 0..1500 {
            let mut lines: Vec<String> = to_xml(&varied(&mut r)).lines().map(str::to_string).collect();
            for _ in 0..r.gen_range(1..4) {
                let i = r.gen_range(0..lines.len());
                match r.gen_range(0..6) {
                    0 => lines[i].clear(),
                    1 => lines[i] = lines[i].replacen("=\"", "=\"x", 1),
                    2 => lines[i] = lines[i].replacen("=\"", "=\"-", 1),
                    3 => lines[i] = lines[i].replace("start=", "other="),
                    4 => lines[i] = lines[i].replace("element", "Element"),
                    _ => {
                        let other = lines[r.gen_range(0..lines.len())].clone();
                        lines.insert(i, other);
                    }
                }
            }
            let xml = lines.join("\n");
            let (old, new) = (from_xml(&xml).ok(), new::from_xml(&xml));
            assert!(old == new, "{old:?}\n{new:?}\n{xml}");
            read += usize::from(new.is_some());
        }
        assert!(read > 300, "{read}");
    }
}
