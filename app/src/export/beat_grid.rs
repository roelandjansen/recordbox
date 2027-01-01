//! One grid reader for a rekordbox library sync and a Device Library import.
use super::anlz;
pub use super::c_anlz::load_grid as read;
use crate::model::BeatGrid;

/// Before precise imports, the library held only whole-millisecond tempo
/// anchors. Only upgrade a previously synced track that still matches that
/// exact projection. Never replace a locally edited grid on a close match.
fn is_old_import(local: &BeatGrid, source: &BeatGrid) -> bool {
    if local.bar_origin.is_some() || !local.listed.is_empty() || local.listed_for != 0 {
        return false;
    }
    let Some(list) = source.current_list() else {
        return false;
    };
    let mut old = local.anchors.iter();
    let mut last_bpm = None;
    for &(time, bpm, beat) in list {
        if last_bpm != Some(bpm) {
            let Some(a) = old.next() else { return false };
            if a.time != f64::from(anlz::ms(time)) / 1000.0 || a.bpm != bpm || a.beat != beat {
                return false;
            }
            last_bpm = Some(bpm);
        }
    }
    old.next().is_none()
}

/// First sync only fills a missing grid. On later syncs an unchanged source
/// can restore omitted precision, but only on an untouched old import.
pub(crate) fn should_sync(
    local: Option<&BeatGrid>,
    source: &BeatGrid,
    known: bool,
    changed: bool,
    locked: bool,
) -> bool {
    if locked {
        return false;
    }
    match local {
        None => true,
        Some(old) => known && (changed || is_old_import(old, source)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::old_anlz;
    use crate::model::{Beat, GridAnchor, Waveform};

    type Sections = [(String, Vec<u8>)];

    /// The grid of files with only these sections.
    fn from_sections(dat: &Sections, ext: &Sections) -> Option<BeatGrid> {
        let [dat, ext] = [dat, ext].map(|list| anlz::file(list.iter().map(|s| s.1.clone()).collect()));
        anlz::read_grid(&ext, &dat)
    }

    fn decode(grid: &[u8]) -> Option<BeatGrid> {
        from_sections(&[("PQTZ".to_string(), grid.to_vec())], &[])
    }

    fn files() -> old_anlz::AnlzFiles {
        let beats = [
            (0.004005, 2, 120.),
            (0.504471, 3, 120.),
            (1.004111, 1, 123.4),
            (1.490123, 2, 123.4),
        ]
        .into_iter()
        .enumerate()
        .map(|(index, (time, beat, bpm))| Beat {
            index,
            time,
            beat,
            bpm,
        })
        .collect::<Vec<_>>();
        old_anlz::build(
            "/Contents/test.wav",
            &beats,
            &Waveform::default(),
            &[],
            0,
            44_100,
        )
    }

    #[test]
    fn restore_precision_only_on_an_untouched_unlocked_import() {
        let files = files();
        let source = from_sections(
            &anlz::section_list(&files.dat),
            &anlz::section_list(&files.ext),
        )
        .unwrap();
        let mut old = BeatGrid::constant(0.004, 120., 2);
        old.anchors.push(GridAnchor {
            time: 1.004,
            bpm: 123.4,
            beat: 1,
        });
        let take = |old: Option<&BeatGrid>, known, changed, locked| {
            should_sync(old, &source, known, changed, locked)
        };
        assert!(take(None, false, false, false));
        assert!(take(Some(&old), true, false, false));
        assert!(!take(Some(&old), false, false, false));
        assert!(!take(Some(&source), true, false, false));
        assert!(!take(Some(&old), true, false, true));
        assert!(!take(Some(&old), true, true, true));
        let mut edit = old.clone();
        edit.anchors[1].time += 0.000001;
        assert!(!take(Some(&edit), true, false, false));
        assert!(take(Some(&edit), true, true, false));
        edit.anchors = old.anchors.clone();
        edit.listed = source.listed.clone();
        assert!(!take(Some(&edit), true, false, false));
    }

    #[test]
    fn stale_or_invalid_extended_grid_cannot_move_beats() {
        let files = files();
        let dir = tempfile::tempdir().unwrap();
        let dat = dir.path().join("ANLZ0000.DAT");
        let ext = dat.with_extension("EXT");
        std::fs::write(&dat, &files.dat).unwrap();
        let basic = read(&dat).unwrap();
        assert_eq!(basic.listed[1], (0.504, 120., 3));
        std::fs::write(&ext, &files.ext).unwrap();
        let full = read(&dat).unwrap();
        assert_eq!(full.listed[1], (0.504471, 120., 3));
        let off = files.ext.windows(4).position(|w| w == b"PQT2").unwrap();
        // Wrong count, endpoints, checksum or an out-of-range fraction.
        for i in [40, 30, 39, 46, 56] {
            let mut damaged = files.ext.clone();
            damaged[off + i] ^= 0x80;
            std::fs::write(&ext, &damaged).unwrap();
            assert_eq!(read(&dat).unwrap().listed, basic.listed);
        }
        let mut malformed = files.dat;
        let i = malformed.windows(4).position(|w| w == b"PQTZ").unwrap();
        malformed[i + 20..i + 24].fill(0xff);
        std::fs::write(&dat, &malformed).unwrap();
        assert!(read(&dat).is_none());
        malformed.truncate(i + 8);
        std::fs::write(&dat, &malformed).unwrap();
        assert!(read(&dat).is_none());
    }

    #[test]
    fn a_terminal_plateau_is_valid_but_repeated_interior_beats_are_not() {
        let files = files();
        let dat = anlz::section_list(&files.dat);
        let mut raw = dat.iter().find(|(tag, _)| tag == "PQTZ").unwrap().1.clone();
        raw.copy_within(44..48, 52);
        let g = decode(&raw).unwrap();
        assert_eq!(g.listed.len(), 4);
        assert_eq!(g.listed[2].0, g.listed[3].0);
        let json = crate::db::c_stored::encode_grid(&g).unwrap();
        assert_eq!(crate::db::c_stored::decode_grid(&json).unwrap().listed, g.listed);
        raw.copy_within(28..32, 36);
        assert!(decode(&raw).is_none());
    }

    #[test]
    fn invalid_origin_does_not_destroy_verified_fractional_times() {
        let files = files();
        let dat = anlz::section_list(&files.dat);
        let mut ext = anlz::section_list(&files.ext);
        let section = ext.iter_mut().find(|(t, _)| t == "PQT2").unwrap();
        section.1[48..52].copy_from_slice(&u32::MAX.to_be_bytes());
        let g = from_sections(&dat, &ext).unwrap();
        assert_eq!(g.bar_origin, None);
        assert_eq!(g.listed[1].0, 0.504471);
    }

    #[test]
    fn an_offset_only_header_retains_the_bar_origin_without_inventing_fractions() {
        let files = files();
        let dat = anlz::section_list(&files.dat);
        let mut header = old_anlz::pqt2(&[], &[]);
        header[48..52].copy_from_slice(&3u32.to_be_bytes());
        let mut ext = vec![("PQT2".to_string(), header)];
        let g = from_sections(&dat, &ext).unwrap();
        assert_eq!(g.bar_origin, Some(2));
        assert_eq!(g.listed[2], (1.004, 123.4, 1));
        ext[0].1[48..52].copy_from_slice(&4000u32.to_be_bytes());
        assert_eq!(from_sections(&dat, &ext).unwrap().bar_origin, None);
    }
}
