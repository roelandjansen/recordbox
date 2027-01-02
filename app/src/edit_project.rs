//! EDIT mode projects: rekordbox's `.rbep` file (UTF-8 XML, one track, its score, the palette
//! and the quantize setting; spec: checks/re-7.2.19/edit-mode.md section 4), the project
//! status, default file naming and the recent list. Undo history, clipboard, selection, zoom
//! and loop state are not part of a project, and no audio or waveform data is stored.

use crate::c_edit_file::{from_xml, to_xml};
use crate::c_xml::save_file;
use crate::edit_model::*;
use std::path::{Path, PathBuf};

pub const EXT: &str = "rbep";
pub const FILE_VERSION: f64 = 1.0;
pub const RECENT_MAX: usize = 20;

/// The collection track a project edits, as written in the file.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct SongRef {
    pub id: i64,
    pub uuid: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub filepath: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProjectData {
    pub version: f64,
    pub song: SongRef,
    pub score: ScoreSet,
    pub palettes: Vec<PaletteClip>,
    pub quantize: Quantize,
}

#[derive(Debug, PartialEq)]
pub enum LoadError {
    /// "The project file cannot be found."
    NotFound,
    /// "The project file is damaged."
    Damaged,
}

impl LoadError {
    pub fn message(&self) -> &'static str {
        match self {
            LoadError::NotFound => "The project file cannot be found.",
            LoadError::Damaged => "The project file is damaged.",
        }
    }
}

/// rekordbox's project status bits: 1 = a project is open, 2 = it has a file, 4 = modified.
pub fn status(open: bool, has_file: bool, modified: bool) -> u8 {
    if !open {
        return 0;
    }
    1 | if has_file { 2 } else { 0 } | if modified { 4 } else { 0 }
}

/// Where the save panel starts. rekordbox keeps its projects in ~/Music/PioneerDJ/Edit
/// Projects; recordbox uses a folder of its own so that it never writes among rekordbox's
/// files (a test run with PREPDECK_DATA keeps them inside that folder).
pub fn project_dir() -> PathBuf {
    if std::env::var("PREPDECK_DATA").is_ok() {
        return crate::db::data_dir().join("Edit Projects");
    }
    crate::c_folders::music().or_else(crate::c_folders::home).unwrap_or_else(|| PathBuf::from(".")).join("recordbox").join("Edit Projects")
}

/// Characters a file name cannot hold become "_".
pub fn sanitized(title: &str) -> String {
    let s: String = title.chars().map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() { '_' } else { c }).collect();
    let s = s.trim().to_string();
    if s.is_empty() {
        "Untitled".into()
    } else {
        s
    }
}

/// "<Title> (Edit).rbep", then "<Title> (Edit) (1).rbep", "(2)" ... while the name is taken.
pub fn default_file(dir: &Path, title: &str) -> PathBuf {
    let base = format!("{} (Edit)", sanitized(title));
    let mut p = dir.join(format!("{base}.{EXT}"));
    let mut n = 1;
    while p.exists() {
        p = dir.join(format!("{base} ({n}).{EXT}"));
        n += 1;
    }
    p
}

/// A project file opened or saved goes to the front of the recent list (20 at most; files
/// that are gone drop out).
pub fn touch_recent(list: &mut Vec<String>, path: &Path) {
    let p = path.to_string_lossy().to_string();
    list.retain(|x| *x != p);
    list.insert(0, p);
    prune_recent(list);
}

pub fn prune_recent(list: &mut Vec<String>) {
    list.retain(|x| Path::new(x).is_file());
    list.truncate(RECENT_MAX);
}

#[derive(Debug, PartialEq)]
pub enum SaveError {
    /// "Cannot save. You don't have the write-permission in the folder."
    Permission,
    /// "Cannot save. The file is open or the save directory could not be found."
    Other,
}

impl SaveError {
    pub fn message(&self) -> &'static str {
        match self {
            SaveError::Permission => "Cannot save. You don't have the write-permission in the folder.",
            SaveError::Other => "Cannot save. The file is open or the save directory could not be found.",
        }
    }
}

/// Write the project. A file that is there stays as it is when that fails.
pub fn save(path: &Path, p: &ProjectData) -> Result<(), SaveError> {
    // rekordbox's own check before writing: a song id, and an absolute file path.
    if p.song.id == 0 || p.song.id != p.score.track_id || !Path::new(&p.song.filepath).is_absolute() || !p.score.is_valid() {
        return Err(SaveError::Other);
    }
    let map = |e: std::io::Error| if e.kind() == std::io::ErrorKind::PermissionDenied { SaveError::Permission } else { SaveError::Other };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(map)?;
    }
    save_file(path, to_xml(p).as_bytes()).map_err(map)
}

/// Read a project. `Err(Damaged)` for anything that is not a complete, valid project. A
/// `version` above `FILE_VERSION` still reads (the caller asks before using it).
pub fn load(path: &Path) -> Result<ProjectData, LoadError> {
    let text = std::fs::read_to_string(path).map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { LoadError::NotFound } else { LoadError::Damaged })?;
    from_xml(&text).ok_or(LoadError::Damaged)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::edit_model::tests::song;

    pub fn project() -> ProjectData {
        let mut e = EditSession::new(song(64));
        e.select_range(8.0, 16.0, 1);
        assert!(e.edit(EditCmd::Clone));
        e.select_range(32.0, 36.0, 1);
        assert!(e.edit(EditCmd::Clear));
        e.select_range(40.0, 44.0, 1);
        assert!(e.edit(EditCmd::Delete));
        e.select_range(16.0, 24.0, 1);
        e.add_to_palette("Drop & <break> \"A\"").unwrap();
        e.select_range(0.0, 4.0, 1);
        e.add_to_palette("Intro é").unwrap();
        ProjectData {
            version: FILE_VERSION,
            song: SongRef { id: 1, uuid: "abc-123".into(), title: "Tïtle <1> & more".into(), artist: "Artist".into(), album: "Album".into(), filepath: "/Music/a b/track.mp3".into() },
            score: (*e.cur).clone(),
            palettes: e.palettes.clone(),
            quantize: Quantize::Four,
        }
    }

    #[test]
    fn a_project_reads_back_as_it_was_written() {
        let p = project();
        let xml = to_xml(&p);
        let back = from_xml(&xml).unwrap();
        assert_eq!(back, p);
        // And again: the second file is the first one byte for byte.
        assert_eq!(to_xml(&back), xml);
        // The pieces rekordbox's reader looks for are there.
        assert!(xml.contains("<app>rekordbox</app>") && xml.contains("<version>1</version>"));
        assert!(xml.contains("<track trackid=\"1\">") && xml.contains("<settings quantizebeat=\"4\"/>"));
        assert!(xml.contains("vol=\"0\"") && xml.contains("out=\"-1.7976931348623157e308\""));
        assert!(xml.contains("<effectparams 0=\"1\" 1=\"2\"/>"));
        assert!(xml.contains("<palette trackid=\"1\" paletteid=\"1\" order=\"0\">"));
        // 120 BPM: the timeline grid's second beat is at 500 ms.
        assert!(xml.contains("<beat index=\"1\" bpm=\"120\" position=\"500\"/>"));
    }

    #[test]
    fn saving_is_atomic_and_loading_reports_what_is_wrong() {
        let dir = std::env::temp_dir().join(format!("recordbox_rbep_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let p = project();
        let f = dir.join("sub").join("a.rbep");
        save(&f, &p).unwrap();
        assert_eq!(load(&f).unwrap(), p);
        assert_eq!(std::fs::read_dir(f.parent().unwrap()).unwrap().count(), 1, "no temporary file is left");
        assert_eq!(load(&dir.join("nope.rbep")), Err(LoadError::NotFound));
        std::fs::write(dir.join("bad.rbep"), "<project><info></info>").unwrap();
        assert_eq!(load(&dir.join("bad.rbep")), Err(LoadError::Damaged));
        // A relative file path or a score for another track is refused before writing.
        let mut q = p.clone();
        q.song.filepath = "track.mp3".into();
        assert_eq!(save(&dir.join("b.rbep"), &q), Err(SaveError::Other));
        assert!(!dir.join("b.rbep").exists());
        // Default names: "<Title> (Edit).rbep", then (1), (2).
        let d = dir.join("names");
        std::fs::create_dir_all(&d).unwrap();
        let n0 = default_file(&d, "My: Track?");
        assert_eq!(n0.file_name().unwrap().to_string_lossy(), "My_ Track_ (Edit).rbep");
        std::fs::write(&n0, "x").unwrap();
        let n1 = default_file(&d, "My: Track?");
        assert_eq!(n1.file_name().unwrap().to_string_lossy(), "My_ Track_ (Edit) (1).rbep");
        std::fs::write(&n1, "x").unwrap();
        assert_eq!(default_file(&d, "My: Track?").file_name().unwrap().to_string_lossy(), "My_ Track_ (Edit) (2).rbep");
        // Recent list: newest first, no doubles, gone files dropped, 20 at most.
        let mut recent = vec![];
        touch_recent(&mut recent, &n0);
        touch_recent(&mut recent, &n1);
        touch_recent(&mut recent, &n0);
        assert_eq!(recent, vec![n0.to_string_lossy().to_string(), n1.to_string_lossy().to_string()]);
        std::fs::remove_file(&n1).unwrap();
        prune_recent(&mut recent);
        assert_eq!(recent.len(), 1);
        for i in 0..25 {
            let f = d.join(format!("r{i}.rbep"));
            std::fs::write(&f, "x").unwrap();
            touch_recent(&mut recent, &f);
        }
        assert_eq!(recent.len(), RECENT_MAX);
        assert!(recent[0].ends_with("r24.rbep"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reader_follows_rekordboxs_rules() {
        // A file as rekordbox lays it out: wrapped lines, defaults left out, a newer version.
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<project>
  <info><app>rekordbox</app><version>2</version></info>
  <tracks><track trackid="1">
    <song id="77" uuid="u"><title>T &amp; U</title><artist>A</artist><album></album>
      <filepath>/x/y.mp3</filepath></song>
    <edit>
      <position><data><section start="0" end="8" songstart="0" songend="8"/>
        <section start="8" end="12" songstart="2" songend="6"/></data></position>
      <volume><data><section start="0" end="4"/><section start="4" end="12" vol="0.5"/></data></volume>
      <bpm><data><section start="0" end="12" bpm="100"/></data></bpm>
      <prepared>
        <hotcue><data>
          <element cueid="2" loop="0" in="3" out="9"><appended cueid="5" color="12"><comment>x &lt; y</comment></appended></element>
          <element cueid="3" loop="1" in="4" out="8"/>
        </data></hotcue>
        <memorycue><data/></memorycue>
        <activecensor><data><element in="1" out="2"><appended acid="4" effect="1" on="1"><effectparams 1="20" 0="10"/></appended></element></data></activecensor>
      </prepared>
    </edit>
    <songgrid length="5400" bpm="100" indexoffset="1">
      <orggrid indexoffset="0"><data>
        <beat index="0" bpm="100" position="300"/><beat index="1" bpm="100" position="900"/>
        <beat index="2" bpm="100" position="1500"/><beat index="3" bpm="100" position="2100"/>
        <beat index="4" bpm="100" position="2700"/><beat index="5" bpm="100" position="3300"/>
        <beat index="6" bpm="100" position="3900"/><beat index="7" bpm="100" position="4500"/>
      </data></orggrid>
    </songgrid>
  </track></tracks>
  <mastergrid indexoffset="1"><data/></mastergrid>
  <palettes/>
  <settings quantizebeat="7"/>
</project>"#;
        let p = from_xml(xml).unwrap();
        assert_eq!(p.version, 2.0);
        assert_eq!((p.song.id, p.song.title.as_str(), p.song.filepath.as_str()), (77, "T & U", "/x/y.mp3"));
        assert_eq!(p.score.len(), 12.0);
        assert_eq!(p.score.bpm, 100.0);
        assert_eq!(p.score.bar_offset, 1);
        // No vol = audible; vol below 1 = muted.
        assert_eq!(p.score.mute.iter().map(|m| m.muted).collect::<Vec<_>>(), vec![false, true]);
        // `out` only counts with loop set.
        assert!(!p.score.prepared.hot[0].is_loop() && p.score.prepared.hot[1].is_loop());
        assert_eq!((p.score.prepared.hot[0].appended.db_cue_id, p.score.prepared.hot[0].appended.color, p.score.prepared.hot[0].appended.comment.as_str()), (5, 12, "x < y"));
        assert_eq!(p.score.prepared.censor[0].appended.params, vec![10, 20]);
        assert_eq!(p.quantize, Quantize::Auto, "an unknown quantize value reads as AUTO");
        // The song grid is rebuilt from the original beats: one beat added in front.
        assert_eq!((p.score.song_grid.pre, p.score.song_grid.bar_offset()), (1, 1));
        // No version: damaged. A palette entry without an order: damaged. Sections that do
        // not line up: damaged.
        assert_eq!(from_xml(&xml.replace("<version>2</version>", "")), None);
        assert_eq!(from_xml(&xml.replace("<palettes/>", "<palettes><palette paletteid=\"1\"><name>n</name></palette></palettes>")), None);
        assert_eq!(from_xml(&xml.replace("start=\"8\" end=\"12\" songstart", "start=\"9\" end=\"12\" songstart")), None);
        assert_eq!(from_xml("not xml"), None);
        assert_eq!(status(false, false, false), 0);
        assert_eq!((status(true, false, false), status(true, false, true), status(true, true, false), status(true, true, true)), (1, 5, 3, 7));
    }
}
