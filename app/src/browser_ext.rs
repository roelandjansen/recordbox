//! Browser additions matched to rekordbox 7.2.19: Track Suggestion (ranking from the local
//! library), the playlist Column View model, the CUE Analysis Playlist (personal CUE
//! tendency) and the settings of the right-hand panels. The drawing lives in
//! ui_browser_ext.rs.

use crate::app::{App, View};
use crate::model::{BeatGrid, Cue, CueKind, NodeKind, PlaylistNode, Track};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub const CUE_PLAYLIST_NAME: &str = "CUE Analysis Playlist";

/// Browser layout and panel settings kept with the preferences.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BrowserPrefs {
    /// Right edge of the tree pane in points from the window's left edge (the divider between
    /// the tree and the track list can be dragged).
    pub tree_w: f32,
    /// Related Tracks window (right strip).
    pub related_panel: bool,
    /// Track Suggestion window (right strip).
    pub suggest_panel: bool,
    /// Sub-browser under the browser (the tile above the tree) instead of beside it.
    pub sub_horizontal: bool,
    /// Playlists shown as columns instead of a tree.
    pub column_view: bool,
    /// Whose related tracks / suggestions are listed: 0 LIST (selected track), 1 MASTER,
    /// 2 player A, 3 player B.
    pub related_src: u8,
    pub suggest_src: u8,
    /// Search target list: 0 = Collection, else a playlist or folder.
    pub related_target: i64,
    pub suggest_target: i64,
    /// What a row shows on its right: 0 Auto (BPM and key), 1 Genre, 2 Rating, 3 Time,
    /// 4 Date Added.
    pub related_info: u8,
    pub suggest_info: u8,
    /// Track Suggestion ranking: 0 Rank, 1 Era, 2 Mood, 3 Association.
    pub suggest_kind: u8,
    /// Track name and search target rows of the two windows are shown.
    pub sub_head: bool,
    /// Personal CUE tendency learnt from the CUE Analysis Playlist.
    pub cue_tendency: CueTendency,
}

impl Default for BrowserPrefs {
    fn default() -> Self {
        BrowserPrefs { tree_w: 248.0, related_panel: false, suggest_panel: false, sub_horizontal: false, column_view: false, related_src: 1, suggest_src: 1, related_target: 0, suggest_target: 0, related_info: 0, suggest_info: 0, suggest_kind: 0, sub_head: true, cue_tendency: Default::default() }
    }
}

pub const INFO_CHOICES: [&str; 5] = ["Auto", "Genre", "Rating", "Time", "Date Added"];
pub const SUGGEST_KINDS: [&str; 4] = ["Rank", "Era", "Mood", "Association"];
pub const SUGGEST_TIPS: [&str; 4] = [
    "Track Suggestion:\nRanks every track in your library according to how well it matches with the one you're currently playing.",
    "Era:\nTracks with a close year of release.",
    "Mood:\nTracks with a similar mood.",
    "Association:\nTracks sharing traits such as artist, label etc.",
];

// ------------------------------------------------------------------------------ track suggestion

/// Orders candidates by one of the scores, best first; candidates scoring 0 on Era, Mood or
/// Association are left out (they share nothing), ties keep the candidates' order.
pub fn rank_suggestions(mut scored: Vec<(i64, [f64; 4])>, kind: u8) -> Vec<(i64, f64)> {
    let k = (kind as usize).min(3);
    if k > 0 {
        scored.retain(|s| s.1[k] > 0.0);
    }
    scored.sort_by(|a, b| b.1[k].partial_cmp(&a.1[k]).unwrap_or(std::cmp::Ordering::Equal));
    scored.into_iter().map(|s| (s.0, s.1[k])).collect()
}

impl App {
    /// Source track of a sub-window: the selected track (LIST) or the track on a player.
    pub fn panel_source(&self, src: u8) -> Option<i64> {
        match src {
            0 => self.anchor_id.filter(|id| self.selected.contains(id)).or_else(|| self.list.iter().copied().find(|id| self.selected.contains(id))),
            3 => self.deck_track(1).or(self.deck.track),
            2 => self.deck_track(0).or(self.deck.track),
            _ => self.deck.track,
        }
    }

    /// Track loaded on player `n` (0 = A, 1 = B), whichever deck is the active one.
    fn deck_track(&self, n: u8) -> Option<i64> {
        self.deck_of(n).track
    }

    /// Tracks a sub-window searches: the collection, or a playlist / folder.
    pub fn target_tracks(&self, target: i64) -> Vec<i64> {
        if target != 0 && self.node(target).is_some() {
            self.view_tracks_of(&View::Playlist(target))
        } else {
            self.tracks.iter().map(|t| t.id).collect()
        }
    }

    /// Track Suggestion for `src` among `target`, best first, with the score shown as Rank.
    pub fn suggestions(&self, src: i64, target: i64, kind: u8) -> Vec<(i64, f64)> {
        let Some(s) = self.track(src) else { return vec![] };
        let list = |id: &i64| -> Vec<i64> { self.track_tags.get(id).map(|t| t.iter().copied().collect()).unwrap_or_default() };
        let own_tags = list(&src);
        let mut source = crate::c_related::Source::new(s, self.previews.get(&src).and_then(|p| crate::c_related::sound(p)), &own_tags);
        let scored: Vec<(i64, [f64; 4])> = self
            .target_tracks(target)
            .into_iter()
            .filter(|id| *id != src)
            .filter_map(|id| self.track(id))
            .filter(|t| !t.missing)
            .map(|t| {
                let sound = self.previews.get(&t.id).and_then(|p| crate::c_related::sound(p));
                (t.id, source.compare(t, sound, &list(&t.id), self.is_match(src, t.id)))
            })
            .collect();
        rank_suggestions(scored, kind)
    }

    /// Related tracks of `src` by the selected criteria, limited to a search target list.
    pub fn related_for(&self, src: i64, target: i64) -> Vec<i64> {
        let all = self.related_tracks_of(src);
        if target != 0 && self.node(target).is_some() {
            let keep: HashSet<i64> = self.target_tracks(target).into_iter().collect();
            all.into_iter().filter(|t| keep.contains(t)).collect()
        } else {
            all
        }
    }
}

// ------------------------------------------------------------------------------ column view

/// Column View: the chain of folders from the top level down to the shown node; a playlist
/// ends the chain, a folder is part of it (its children fill the next column).
pub fn column_path(nodes: &[PlaylistNode], shown: Option<i64>) -> Vec<i64> {
    let mut path = vec![];
    let mut cur = shown.unwrap_or(0);
    let mut guard = 0;
    while cur != 0 && guard < 64 {
        let Some(n) = nodes.iter().find(|n| n.id == cur) else { return vec![] };
        path.push(n.id);
        cur = n.parent;
        guard += 1;
    }
    path.reverse();
    path
}

/// The columns to draw: (parent, selected child) from left to right. The first column lists
/// the top level; each selected folder adds a column for its children.
pub fn columns_for(nodes: &[PlaylistNode], shown: Option<i64>) -> Vec<(i64, Option<i64>)> {
    let path = column_path(nodes, shown);
    let mut cols = vec![(0, path.first().copied())];
    for (i, id) in path.iter().enumerate() {
        if nodes.iter().any(|n| n.id == *id && n.kind == NodeKind::Folder) {
            cols.push((*id, path.get(i + 1).copied()));
        }
    }
    cols
}

// ------------------------------------------------------------------------------ CUE analysis

mod cue_plan;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ManualCues {
    pub enabled: bool,
    pub memory: bool,
    pub max_hot: u8,
    pub max_memory: u8,
    pub first: bool,
    pub repeat: bool,
    pub bars: u8,
    pub comments: bool,
}

impl Default for ManualCues {
    fn default() -> Self {
        Self { enabled: false, memory: false, max_hot: 4, max_memory: 4, first: true, repeat: false, bars: 8, comments: true }
    }
}

impl ManualCues {
    fn manual(&self, track: i64, grid: &BeatGrid, duration: f64) -> Vec<Cue> {
        let beats = grid.beats(duration);
        let Some(opening) = beats.first() else { return vec![] };
        let origin = cue_plan::origin(opening.beat, grid.bar_origin);
        let times: Vec<_> = beats.iter().map(|b| crate::export::anlz::ms(b.time)).collect();
        let rules = cue_plan::Rules {
            memory: self.memory,
            limit: if self.memory { self.max_memory.clamp(4, 10) } else { self.max_hot.clamp(4, 16) },
            first: self.first,
            comments: self.comments,
        };
        let interval = match self.bars { 4 | 8 | 16 => self.bars, _ => 8 };
        let selection = cue_plan::Selection::Manual(if self.repeat { interval } else { 0 });
        let kind = if self.memory { CueKind::Memory } else { CueKind::Hot };
        rules.place(&times, origin, selection, 0, &[]).into_iter().map(|p| Cue {
            id: 0, track_id: track, kind, slot: p.slot, start: f64::from(p.ms) / 1000.0,
            end: None, color: 0, comment: p.comment, active_loop: false,
        }).collect()
    }
}

/// Save the set together. A cue added by the DJ during analysis always wins.
fn store_fresh_cues(db: &crate::db::Db, track: i64, cues: &[Cue]) -> anyhow::Result<bool> {
    if cues.is_empty() {
        return Ok(false);
    }
    db.together(|| {
        if !db.cues(track)?.is_empty() {
            return Ok(false);
        }
        for cue in cues {
            db.save_cue(cue)?;
        }
        Ok(true)
    })
}

/// Personal CUE tendency: where the user's cues sit, in whole bars from the first downbeat.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CueTendency {
    /// Tracks the tendency was learnt from.
    pub tracks: usize,
    /// Hot cue slot (0 = A) and its usual bar (0 = the first downbeat).
    pub hot: Vec<(i32, i32)>,
    /// Usual bars of memory cues.
    pub memory: Vec<i32>,
}

impl CueTendency {
    pub fn is_empty(&self) -> bool {
        self.hot.is_empty() && self.memory.is_empty()
    }
}

/// Follow the actual downbeats, including tempo changes and an edited 1.1.
fn bar_lines(grid: &BeatGrid, duration: f64) -> Vec<crate::model::Beat> {
    let beats = grid.beats(duration);
    let Some(opening) = beats.first() else { return vec![] };
    let first = cue_plan::origin(opening.beat, grid.bar_origin);
    beats.into_iter().skip(first).step_by(4).collect()
}

/// Keep the playlist's existing one-eighth-bar tolerance, using the local tempo.
fn cue_bar(time: f64, lines: &[crate::model::Beat]) -> Option<i32> {
    let b = crate::model::nearest_beat(lines, time)?;
    if b.bpm <= 0.0 || (time - b.time).abs() > 30.0 / b.bpm {
        return None;
    }
    i32::try_from((b.index - lines[0].index) / 4).ok()
}

/// Learns the tendency from tracks given as (grid, duration, cues): a hot cue slot's usual bar
/// is the most frequent one, kept when at least half of the tracks using that slot agree; a
/// memory cue bar is kept when at least half of the tracks have one there.
pub fn learn_tendency(tracks: &[(BeatGrid, f64, Vec<Cue>)]) -> CueTendency {
    let mut hot: HashMap<i32, Vec<i32>> = HashMap::new();
    let mut mem: HashMap<i32, usize> = HashMap::new();
    let mut used = 0;
    for (grid, dur, cues) in tracks {
        let lines = bar_lines(grid, *dur);
        let mut any = false;
        let mut seen_mem = HashSet::new();
        for c in cues {
            let Some(b) = cue_bar(c.start, &lines) else { continue };
            any = true;
            match c.kind {
                CueKind::Hot => hot.entry(c.slot).or_default().push(b),
                _ => {
                    if seen_mem.insert(b) {
                        *mem.entry(b).or_default() += 1;
                    }
                }
            }
        }
        if any {
            used += 1;
        }
    }
    let mut out = CueTendency { tracks: used, ..Default::default() };
    for (slot, bars) in hot {
        let mut freq: HashMap<i32, usize> = HashMap::new();
        for b in &bars {
            *freq.entry(*b).or_default() += 1;
        }
        let mut best: Vec<(i32, usize)> = freq.into_iter().collect();
        best.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        if let Some((bar, n)) = best.first() {
            if *n * 2 >= bars.len() {
                out.hot.push((slot, *bar));
            }
        }
    }
    out.hot.sort();
    out.memory = mem.into_iter().filter(|(_, n)| *n * 2 >= used.max(1)).map(|(b, _)| b).collect();
    out.memory.sort();
    out
}

/// Cues the tendency gives a track: each on its bar line, as long as it lies inside the track.
pub fn tendency_cues(t: &CueTendency, track: i64, grid: &BeatGrid, duration: f64) -> Vec<Cue> {
    let lines = bar_lines(grid, duration);
    let mut out = vec![];
    for (slot, b) in &t.hot {
        if let Some(line) = lines.get(*b as usize).filter(|_| (0..crate::cue_tools::SLOTS).contains(slot)) {
            let time = line.time;
            out.push(Cue { id: 0, track_id: track, kind: CueKind::Hot, slot: *slot, start: time, end: None, color: 0, comment: format!("{}.1Bars", b + 1), active_loop: false });
        }
    }
    for b in &t.memory {
        if let Some(line) = lines.get(*b as usize) {
            let time = line.time;
            out.push(Cue { id: 0, track_id: track, kind: CueKind::Memory, slot: -1, start: time, end: None, color: 0, comment: String::new(), active_loop: false });
        }
    }
    out
}

impl App {
    /// The CUE Analysis Playlist (the first playlist of that name), if there is one.
    pub fn cue_playlist(&self) -> Option<i64> {
        self.nodes.iter().find(|n| n.kind == NodeKind::Playlist && n.name == CUE_PLAYLIST_NAME).map(|n| n.id)
    }

    /// [Start] of the CUE Analysis Playlist: analyse the playlist's tracks that still need it,
    /// then learn the personal CUE tendency from their cues. With no tracks registered the
    /// tendency is reset.
    pub fn cue_analysis_start(&mut self) {
        let Some(pl) = self.cue_playlist() else { return };
        let ids: Vec<i64> = self.db.playlist_tracks(pl).unwrap_or_default().into_iter().filter(|t| self.index.contains_key(t)).collect();
        if ids.is_empty() {
            self.prefs.bx.cue_tendency = Default::default();
            self.save_prefs();
            self.toast("Your personal CUE Tendency Information has been reset.");
            return;
        }
        let pending: Vec<i64> = ids.iter().copied().filter(|id| self.track(*id).map(|t| t.analyzed != 1 && !t.missing).unwrap_or(false)).collect();
        if !pending.is_empty() {
            self.analyze(&pending, false);
            self.ext.cue_wait = true;
            self.toast("Track Analysis may take a moment.");
            return;
        }
        self.cue_analysis_finish(&ids);
    }

    fn cue_analysis_finish(&mut self, ids: &[i64]) {
        let data: Vec<(BeatGrid, f64, Vec<Cue>)> = ids
            .iter()
            .filter_map(|id| {
                let g = self.db.grid(*id)?;
                let dur = self.track(*id)?.duration;
                Some((g, dur, self.db.cues(*id).unwrap_or_default()))
            })
            .collect();
        let t = learn_tendency(&data);
        if t.is_empty() {
            self.toast("Add tracks to the playlist or wait until the track analysis is complete.");
        } else {
            self.toast(format!("CUE Analysis: personal CUE Tendency Information updated from {} track(s).", t.tracks));
        }
        self.prefs.bx.cue_tendency = t;
        self.save_prefs();
    }

    /// Finishes a [Start] that had to wait for track analysis.
    pub fn poll_cue_analysis(&mut self) {
        if !self.ext.cue_wait {
            return;
        }
        let Some(pl) = self.cue_playlist() else {
            self.ext.cue_wait = false;
            return;
        };
        let ids: Vec<i64> = self.db.playlist_tracks(pl).unwrap_or_default().into_iter().filter(|t| self.index.contains_key(t)).collect();
        if ids.iter().any(|id| self.track(*id).map(|t| t.analyzed == 3 || (t.analyzed == 0 && !t.missing)).unwrap_or(false)) {
            return;
        }
        self.ext.cue_wait = false;
        self.cue_analysis_finish(&ids);
    }

    /// Manual placement is opt-in. Otherwise retain the user's playlist
    /// pattern and first-downbeat preference as independent legacy options.
    pub fn apply_analysis_cues(&mut self, id: i64, grid: &BeatGrid) {
        let Some(duration) = self.track(id).map(|t| t.duration) else { return };
        let rules = &self.prefs.manual_cues;
        let tendency = &self.prefs.bx.cue_tendency;
        let mut cues = if rules.enabled {
            rules.manual(id, grid, duration)
        } else if !tendency.is_empty() {
            tendency_cues(tendency, id, grid, duration)
        } else {
            vec![]
        };
        if cues.is_empty() && !rules.enabled && self.prefs.auto_first_downbeat_cue {
            cues = ManualCues::default().manual(id, grid, duration);
        }
        match store_fresh_cues(&self.db, id, &cues) {
            Ok(true) => self.refresh_stored_cues(id),
            Ok(false) => {}
            Err(_) => self.toast("Couldn't save the new cues."),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::GridAnchor;

    fn tr(id: i64, bpm: f64, key: i32, year: i32, artist: &str, label: &str, genre: &str) -> Track {
        Track { id, bpm, key, year, artist: artist.into(), label: label.into(), genre: genre.into(), ..Default::default() }
    }

    #[test]
    fn mood_reads_both_preview_formats() {
        // A bass hit in every other column disappeared when old display
        // data was interpreted as pairs of peaks and RMS.
        let old = [200u8, 120, 0, 0, 0, 0, 0, 0].repeat(200);
        let restored = crate::model::Waveform::from_bytes(&old);
        assert_eq!(crate::c_related::sound(&old), Some([1., 0., 0., 1.]));
        assert_eq!(crate::c_related::sound(&old), crate::c_related::sound(&restored.preview_bytes()));
        assert_eq!(crate::c_related::sound(&old[..1599]), None);
        assert_eq!(crate::c_related::sound(&[0; 3200]), None);
    }

    #[test]
    fn mood_and_ranking() {
        let col = |low: u8, mid: u8, high: u8| -> Vec<u8> { (0..400).flat_map(|_| [200, low, mid, high, 100, low, mid, high]).collect() };
        let bassy = crate::c_related::sound(&col(120, 40, 10)).unwrap();
        let bassy2 = crate::c_related::sound(&col(115, 42, 12)).unwrap();
        let bright = crate::c_related::sound(&col(20, 60, 110)).unwrap();
        assert!(crate::c_related::sound(&[]).is_none());
        let a = tr(1, 128.0, 12, 0, "", "", "");
        let b = tr(2, 128.0, 14, 0, "", "", "");
        let mood = |x: &Track, y: &Track, fx, fy| crate::c_related::Source::new(x, Some(fx), &[]).compare(y, Some(fy), &[], false)[2];
        let close = mood(&a, &b, bassy, bassy2);
        let apart = mood(&a, &b, bassy, bright);
        assert!(close > 0.9 && apart < close - 0.3, "{close} {apart}");
        // Ranking: best first; Era leaves out tracks that score nothing; a registered match
        // always leads the Rank list.
        let src = tr(1, 128.0, 0, 2020, "A", "L", "House");
        let good = tr(2, 128.0, 0, 2020, "A", "L", "House");
        let ok = tr(3, 126.0, 7, 2012, "B", "", "House");
        let poor = tr(4, 90.0, 6, 1990, "C", "", "Rock");
        let sc = |t: &Track, m: bool| (t.id, crate::c_related::Source::new(&src, None, &[]).compare(t, None, &[], m));
        let rank = rank_suggestions(vec![sc(&poor, false), sc(&ok, false), sc(&good, false)], 0);
        assert_eq!(rank.iter().map(|r| r.0).collect::<Vec<_>>(), vec![2, 3, 4]);
        assert!(rank[0].1 > 0.95 && rank[2].1 < 0.2);
        let era = rank_suggestions(vec![sc(&poor, false), sc(&ok, false), sc(&good, false)], 1);
        assert_eq!(era.iter().map(|r| r.0).collect::<Vec<_>>(), vec![2, 3]);
        let assoc = rank_suggestions(vec![sc(&poor, false), sc(&ok, false), sc(&good, false)], 3);
        assert_eq!(assoc.iter().map(|r| r.0).collect::<Vec<_>>(), vec![2, 3]);
        let matched = rank_suggestions(vec![sc(&good, false), sc(&poor, true)], 0);
        assert_eq!(matched[0].0, 4);
    }

    fn node(id: i64, parent: i64, kind: NodeKind) -> PlaylistNode {
        PlaylistNode { id, parent, name: format!("n{id}"), kind, seq: id, smart: None }
    }

    #[test]
    fn column_view_model() {
        // 1 folder { 2 folder { 3 playlist }, 4 playlist }, 5 playlist
        let nodes = vec![node(1, 0, NodeKind::Folder), node(2, 1, NodeKind::Folder), node(3, 2, NodeKind::Playlist), node(4, 1, NodeKind::Playlist), node(5, 0, NodeKind::Playlist)];
        assert_eq!(columns_for(&nodes, None), vec![(0, None)]);
        assert_eq!(columns_for(&nodes, Some(5)), vec![(0, Some(5))]);
        assert_eq!(columns_for(&nodes, Some(1)), vec![(0, Some(1)), (1, None)]);
        assert_eq!(columns_for(&nodes, Some(4)), vec![(0, Some(1)), (1, Some(4))]);
        assert_eq!(columns_for(&nodes, Some(3)), vec![(0, Some(1)), (1, Some(2)), (2, Some(3))]);
        assert_eq!(column_path(&nodes, Some(3)), vec![1, 2, 3]);
        // A node that no longer exists gives the top level only.
        assert_eq!(columns_for(&nodes, Some(99)), vec![(0, None)]);
    }

    #[test]
    fn manual_and_playlist_cues_follow_an_edited_variable_grid() {
        let mut grid = BeatGrid::from_timed_beats((0..132).map(|i: usize| {
            let time = 0.131875 + 0.5 * i as f64 + 0.1 * i.saturating_sub(35) as f64;
            (time, if i < 35 { 120.0 } else { 100.0 }, (i % 4 + 1) as u8)
        }).collect());
        grid.bar_origin = Some(3);
        let rules = ManualCues { repeat: true, ..Default::default() };
        let mut cues = rules.manual(1, &grid, 80.0);
        assert_eq!(cues.iter().map(|c| c.start).collect::<Vec<_>>(), [1.631, 17.631, 36.831, 56.031]);
        cues[2].slot = 15;
        let t = learn_tendency(&[(grid.clone(), 80.0, cues)]);
        assert_eq!(t.hot, [(0, 0), (1, 8), (3, 24), (15, 16)]);
        let p = tendency_cues(&t, 2, &grid, 36.9);
        assert_eq!(p.len(), 3);
        assert_eq!(p[2].slot, 15);
        assert!((p[2].start - 36.831875).abs() < 1e-8);
    }

    #[test]
    fn fresh_cue_set_is_atomic_and_protects_existing_cues() {
        let db = crate::db::Db::open(std::path::Path::new(":memory:")).unwrap();
        let id = db.insert_track(&Track { path: "generated.wav".into(), ..Default::default() }).unwrap();
        let grid = BeatGrid::constant(0.0, 120.0, 1);
        let rules = ManualCues { repeat: true, ..Default::default() };
        let cues = rules.manual(id, &grid, 80.0);
        db.conn.execute_batch("CREATE TEMP TRIGGER reject_b BEFORE INSERT ON cues WHEN NEW.slot=1 BEGIN SELECT RAISE(ABORT,'forced'); END;").unwrap();
        assert!(store_fresh_cues(&db, id, &cues).is_err());
        assert!(db.cues(id).unwrap().is_empty());
        db.conn.execute_batch("DROP TRIGGER reject_b;").unwrap();
        let mut manual = cues[0].clone();
        manual.comment = "My edit".into();
        db.save_cue(&manual).unwrap();
        assert!(!store_fresh_cues(&db, id, &cues).unwrap());
        let saved = db.cues(id).unwrap();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].comment, "My edit");
    }

    #[test]
    fn cue_tendency() {
        let grid = |first: f64, bpm: f64| BeatGrid { anchors: vec![GridAnchor { time: first, bpm, beat: 1 }], ..Default::default() };
        let cue = |kind: CueKind, slot: i32, start: f64| Cue { id: 0, track_id: 0, kind, slot, start, end: None, color: 0, comment: String::new(), active_loop: false };
        // 120 BPM: a bar is 2 s. Hot A on the first downbeat, B at bar 16; memory cue at bar 32.
        let t1 = (grid(0.5, 120.0), 300.0, vec![cue(CueKind::Hot, 0, 0.5), cue(CueKind::Hot, 1, 32.5), cue(CueKind::Memory, -1, 64.5)]);
        let t2 = (grid(1.0, 120.0), 300.0, vec![cue(CueKind::Hot, 0, 1.0), cue(CueKind::Hot, 1, 33.0), cue(CueKind::Memory, -1, 65.0), cue(CueKind::Memory, -1, 9.0)]);
        // Off the bar line: ignored. A different bar for B: outvoted.
        let t3 = (grid(0.0, 120.0), 300.0, vec![cue(CueKind::Hot, 0, 0.0), cue(CueKind::Hot, 1, 16.0), cue(CueKind::Hot, 2, 7.1)]);
        assert_eq!(cue_bar(32.5, &bar_lines(&t1.0, t1.1)), Some(16));
        assert_eq!(cue_bar(7.1, &bar_lines(&t3.0, t3.1)), None);
        let t = learn_tendency(&[t1, t2, t3]);
        assert_eq!(t.tracks, 3);
        assert_eq!(t.hot, vec![(0, 0), (1, 16)]);
        assert_eq!(t.memory, vec![32]);
        // Applied to a 128 BPM track starting at 0.25 s: bar = 1.875 s.
        let cues = tendency_cues(&t, 7, &grid(0.25, 128.0), 200.0);
        assert_eq!(cues.len(), 3);
        assert!((cues[0].start - 0.25).abs() < 1e-9 && cues[0].slot == 0 && cues[0].comment == "1.1Bars");
        assert!((cues[1].start - (0.25 + 16.0 * 1.875)).abs() < 1e-9 && cues[1].slot == 1);
        assert!((cues[2].start - (0.25 + 32.0 * 1.875)).abs() < 1e-9 && cues[2].kind == CueKind::Memory);
        // A short track only gets the cues that fit; an empty tendency gives none.
        assert_eq!(tendency_cues(&t, 7, &grid(0.25, 128.0), 40.0).len(), 2);
        assert!(tendency_cues(&CueTendency::default(), 7, &grid(0.0, 120.0), 200.0).is_empty());
        assert!(learn_tendency(&[]).is_empty());
    }
}
