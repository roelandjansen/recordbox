//! How `Db` stored beat grids, rules and removed tracks before it used the C library, and a comparison of the two.
//!
//! Lossless library storage for full beat lists. Most synced grids have a
//! single tempo. The beat number then cycles, and the observed intervals
//! differ from the nominal one by only a few microseconds. Keep those signed
//! differences beside the original anchor. Older readers still see the
//! original anchor. Variable tempo and sub-microsecond edits use normal JSON.
use crate::model::{BeatGrid, Cue, GridAnchor, Track};
use serde::{Deserialize, Serialize};

/// What a trashed track had in the library.
#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct TrashEntry {
    pub track: Track,
    pub cues: Vec<Cue>,
    pub grid: Option<BeatGrid>,
    /// (playlist id, position among its tracks when removed)
    pub playlists: Vec<(i64, i64)>,
    pub tags: Vec<i64>,
    #[serde(default)]
    pub xml_extra: crate::importer::XmlExtra,
    #[serde(default)]
    pub vocal: Option<Vec<u8>>,
    #[serde(default)]
    pub peak: Option<f32>,
    #[serde(default)]
    pub stamp: Option<(i64, i64)>,
    // Since the C library does this:
    #[serde(default)]
    pub matches: Vec<i64>,
    /// (entry, history, time)
    #[serde(default)]
    pub histories: Vec<(i64, i64, i64)>,
}

#[derive(Serialize, Deserialize)]
struct Steady {
    anchors: [GridAnchor; 1],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    bar_origin: Option<usize>,
    interval_delta_us: Vec<i32>,
}

fn micros(time: f64) -> Option<i64> {
    let us = (time * 1e6).round() as i64;
    (us >= 0 && us <= u32::MAX as i64 * 1000 + 999 && us as f64 / 1e6 == time).then_some(us)
}

fn interval(anchor: GridAnchor) -> Option<i64> {
    if !(1..=4).contains(&anchor.beat) || !(1.0..=655.35).contains(&anchor.bpm) {
        return None;
    }
    Some((60e6 / anchor.bpm).round() as i64)
}

impl Steady {
    fn pack(grid: &BeatGrid) -> Option<Self> {
        let &[a] = grid.anchors.as_slice() else {
            return None;
        };
        let list = grid.current_list()?;
        if list.first() != Some(&(a.time, a.bpm, a.beat)) {
            return None;
        }
        let step = interval(a)?;
        let mut prev = micros(a.time)?;
        let mut deltas = Vec::with_capacity(list.len() - 1);
        for (i, &(time, bpm, beat)) in list.iter().skip(1).enumerate() {
            let next = micros(time)?;
            if next <= prev || bpm != a.bpm || beat != (a.beat + (i % 4) as u8) % 4 + 1 {
                return None;
            }
            deltas.push(i32::try_from(next - prev - step).ok()?);
            prev = next;
        }
        Some(Self {
            anchors: [a],
            bar_origin: grid.bar_origin,
            interval_delta_us: deltas,
        })
    }

    fn unpack(self) -> Option<BeatGrid> {
        let [a] = self.anchors;
        let step = interval(a)?;
        let mut t = micros(a.time)?;
        let mut beat = a.beat;
        let mut list = Vec::with_capacity(self.interval_delta_us.len() + 1);
        list.push((a.time, a.bpm, beat));
        for delta in self.interval_delta_us {
            let length = step + i64::from(delta);
            if length <= 0 {
                return None;
            }
            t = t.checked_add(length)?;
            beat = beat % 4 + 1;
            list.push((t as f64 / 1e6, a.bpm, beat));
        }
        let mut g = BeatGrid::with_listed(vec![a], list);
        g.bar_origin = self.bar_origin.filter(|&i| i < g.listed.len());
        Some(g)
    }
}

pub(crate) fn encode(grid: &BeatGrid) -> serde_json::Result<String> {
    match Steady::pack(grid) {
        Some(row) => serde_json::to_string(&row),
        None => serde_json::to_string(grid),
    }
}

pub(crate) fn decode(row: &str) -> Option<BeatGrid> {
    // Grid rows contain only numeric values. The field distinguishes the
    // compact representation without parsing existing long lists twice.
    if row.contains("\"interval_delta_us\"") {
        serde_json::from_str::<Steady>(row).ok()?.unpack()
    } else {
        serde_json::from_str::<BeatGrid>(row).ok()
    }
}


mod tests {
    use super::*;

    #[test]
    fn precise_constant_grid_is_small_and_lossless() {
        let anchor = GridAnchor {
            time: 0.05345,
            bpm: 131.22,
            beat: 3,
        };
        let list = (0..1000)
            .map(|i| {
                (
                    (53450 + i * 457249 + (i % 5)) as f64 / 1e6,
                    131.22,
                    ((2 + i) % 4 + 1) as u8,
                )
            })
            .collect();
        let g = BeatGrid::with_listed(vec![anchor], list);
        let text = encode(&g).unwrap();
        let old = serde_json::to_string(&g).unwrap();
        assert!(text.len() * 4 < old.len());
        assert_eq!(decode(&text).unwrap().current_list(), g.current_list());
        assert_eq!(decode(&old).unwrap().current_list(), g.current_list());
        assert_eq!(
            serde_json::from_str::<BeatGrid>(&text)
                .unwrap()
                .anchors_key(),
            g.anchors_key()
        );
        for i in 0..5 {
            let mut modified = g.clone();
            match i {
                0 => modified.anchors[0].time += 0.010,
                1 => modified.listed[15].0 += 1.0 / 44100.0,
                2 => modified.listed[15].1 = 150.0,
                3 => modified.listed[15].2 = 1,
                _ => modified.listed[15].0 += 86400.0,
            }
            let encoded = encode(&modified).unwrap();
            assert!(!encoded.contains("interval_delta_us"));
            assert_eq!(modified.listed, decode(&encoded).unwrap().listed);
        }
    }

    use crate::db::c_stored::{decode_grid, decode_rule, encode_grid, encode_rule};
    use crate::db::old_writes::Dice;
    use crate::export::c_api::text;
    use crate::smart::{Condition, Op, SmartRule, FIELDS};

    fn same(a: &Option<BeatGrid>, b: &Option<BeatGrid>) -> bool {
        // (Exactly: NaN and -0 too.)
        format!("{a:?}") == format!("{b:?}")
    }

    #[test]
    fn grids_are_stored_as_before() {
        let mut d = Dice(4101842887655102017);
        let mut short = 0;
        for i in 0..4000 {
            let g = d.grid();
            let (new, old) = (encode_grid(&g).unwrap(), encode(&g).unwrap());
            assert_eq!(new, old, "grid {i}");
            short += new.contains("interval_delta_us") as usize;
            assert!(same(&decode_grid(&old), &decode(&old)), "grid {i}: {old}");
            // Also in the form that is not shorter, and with a character that is wrong or is not there.
            let plain = serde_json::to_string(&g).unwrap();
            assert!(same(&decode_grid(&plain), &decode(&plain)), "grid {i}: {plain}");
            for _ in 0..4 {
                let mut broken = if d.n(2) == 0 { old.clone() } else { plain.clone() };
                let at = d.n(broken.len() as i64) as usize;
                let with = [",", "]", "9", "", "-", "e", " ", ".", "0", "{"][d.n(10) as usize];
                broken.replace_range(at..at + 1, with);
                assert!(same(&decode_grid(&broken), &decode(&broken)), "grid {i}: {broken}\n{:?}\n{:?}", decode_grid(&broken), decode(&broken));
            }
        }
        assert!((500..3500).contains(&short), "{short}");
    }

    #[test]
    fn rules_are_stored_as_before() {
        const TESTS: [Op; 11] = [Op::Is, Op::IsNot, Op::Contains, Op::NotContains, Op::StartsWith, Op::EndsWith, Op::Greater, Op::Less, Op::InRange, Op::InLast, Op::NotInLast];
        let mut d = Dice(88172645463325252);
        for i in 0..3000 {
            let conditions = (0..d.n(5)).map(|_| Condition { field: FIELDS[d.n(26) as usize], op: TESTS[d.n(11) as usize], value: d.word(), value2: d.word(), months: d.n(2) == 0 }).collect();
            let rule = SmartRule { match_all: d.n(2) == 0, conditions, auto_update: d.n(2) == 0 };
            let json = serde_json::to_string(&rule).unwrap();
            assert_eq!(encode_rule(&rule).unwrap(), json, "rule {i}");
            let mut broken = json.clone();
            let at = d.n(json.len() as i64) as usize;
            if json.is_char_boundary(at) && json.is_char_boundary(at + 1) {
                broken.replace_range(at..at + 1, [",", "]", "\"", "", "x", "\\"][d.n(6) as usize]);
            }
            for json in [json, broken] {
                let (new, old) = (decode_rule(text(&json)), serde_json::from_str::<SmartRule>(&json).ok());
                assert_eq!(format!("{new:?}"), format!("{old:?}"), "rule {i}: {json}");
            }
        }
        // Each field and test, by its name.
        assert!(FIELDS.iter().enumerate().all(|(i, f)| *f as usize == i) && TESTS.iter().enumerate().all(|(i, t)| *t as usize == i));
    }
}
