//! How tracks were compared with the rule of an intelligent playlist, how texts were folded for it and how the names of
//! keys were read before the C library did it, and comparisons of the two.

use crate::model::{key_from_pitch, key_order, Track};
use crate::smart::{Condition, Field, FieldType, Matcher, Op, SmartRule, FIELDS};
use chrono::Datelike;
use std::collections::HashSet;

fn text_of(t: &Track, f: Field) -> String {
    match f {
        Field::Title => t.display_title(),
        Field::Artist => t.artist.clone(),
        Field::Album => t.album.clone(),
        Field::AlbumArtist => t.album_artist.clone(),
        Field::Genre => t.genre.clone(),
        Field::Label => t.label.clone(),
        Field::Remixer => t.remixer.clone(),
        Field::OriginalArtist => t.original_artist.clone(),
        Field::Composer => t.composer.clone(),
        Field::Comments => t.comment.clone(),
        Field::MixName => t.mix_name.clone(),
        Field::Grouping => t.grouping.clone(),
        Field::FileName => t.file_name(),
        Field::FileType => t.file_type.to_ascii_uppercase(),
        _ => String::new(),
    }
}

fn num_of(t: &Track, f: Field) -> f64 {
    match f {
        Field::Bpm => t.bpm,
        Field::Year => t.year as f64,
        Field::Time => t.duration,
        Field::Bitrate => t.bitrate as f64,
        Field::SampleRate => t.sample_rate as f64,
        Field::PlayCount => t.play_count as f64,
        Field::Rating => t.rating as f64,
        _ => 0.0,
    }
}

fn parse_num(f: Field, s: &str) -> f64 {
    let s = s.trim();
    if f == Field::Time {
        // mm:ss or seconds
        if let Some((m, sec)) = s.split_once(':') {
            return m.trim().parse::<f64>().unwrap_or(0.0) * 60.0 + sec.trim().parse::<f64>().unwrap_or(0.0);
        }
    }
    s.parse::<f64>().unwrap_or(0.0)
}

fn date_days(s: &str) -> Option<i64> {
    let d = chrono::NaiveDate::parse_from_str(s.get(..10).unwrap_or(s), "%Y-%m-%d").ok()?;
    Some(d.num_days_from_ce() as i64)
}

/// Collation used for text comparison: case-insensitive, accents folded.
pub fn fold(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    s.nfkd().filter(|c| !unicode_normalization::char::is_combining_mark(*c)).collect::<String>().to_lowercase()
}

pub fn matches(rule: &SmartRule, t: &Track, tags: &HashSet<i64>, today: i64) -> bool {
    if rule.conditions.is_empty() {
        return false;
    }
    let mut results = rule.conditions.iter().map(|c| cond_matches(c, t, tags, today));
    if rule.match_all {
        results.all(|x| x)
    } else {
        results.any(|x| x)
    }
}

fn cond_matches(c: &Condition, t: &Track, tags: &HashSet<i64>, today: i64) -> bool {
    match c.field.ftype() {
        FieldType::Text => {
            let v = fold(&text_of(t, c.field));
            let q = fold(c.value.trim());
            match c.op {
                Op::Is => v == q,
                Op::IsNot => v != q,
                Op::Contains => v.contains(&q),
                Op::NotContains => !v.contains(&q),
                Op::StartsWith => v.starts_with(&q),
                Op::EndsWith => v.ends_with(&q),
                _ => false,
            }
        }
        FieldType::Number | FieldType::Rating => {
            let v = num_of(t, c.field);
            let a = parse_num(c.field, &c.value);
            let b = parse_num(c.field, &c.value2);
            let eq = |x: f64, y: f64| if c.field == Field::Bpm { (x - y).abs() < 0.005 } else { (x - y).abs() < 0.5 };
            match c.op {
                Op::Is => eq(v, a),
                Op::IsNot => !eq(v, a),
                Op::Greater => v > a,
                Op::Less => v < a,
                Op::InRange => v >= a.min(b) && v <= a.max(b),
                _ => false,
            }
        }
        FieldType::Date => {
            let s = if c.field == Field::DateAdded { &t.date_added } else { &t.release_date };
            let Some(v) = date_days(s) else { return matches!(c.op, Op::IsNot | Op::NotInLast) };
            let a = date_days(&c.value);
            let b = date_days(&c.value2);
            match c.op {
                Op::Is => a == Some(v),
                Op::IsNot => a != Some(v),
                Op::Greater => a.map(|a| v > a).unwrap_or(false),
                Op::Less => a.map(|a| v < a).unwrap_or(false),
                Op::InRange => match (a, b) {
                    (Some(a), Some(b)) => v >= a.min(b) && v <= a.max(b),
                    _ => false,
                },
                Op::InLast | Op::NotInLast => {
                    let n = c.value.trim().parse::<i64>().unwrap_or(0);
                    let span = if c.months { n * 30 } else { n };
                    let inside = today - v <= span && v <= today;
                    if c.op == Op::InLast {
                        inside
                    } else {
                        !inside
                    }
                }
                _ => false,
            }
        }
        FieldType::Key => {
            let k = parse_key(&c.value);
            match c.op {
                Op::Is => t.key == k && k >= 0,
                Op::IsNot => t.key != k,
                _ => false,
            }
        }
        FieldType::Color => {
            let k = c.value.trim().parse::<u8>().unwrap_or(0);
            match c.op {
                Op::Is => t.color == k,
                Op::IsNot => t.color != k,
                _ => false,
            }
        }
        FieldType::Tag => {
            let id = c.value.trim().parse::<i64>().unwrap_or(-1);
            match c.op {
                Op::Contains => tags.contains(&id),
                Op::NotContains => !tags.contains(&id),
                _ => false,
            }
        }
    }
}

pub fn parse_key(s: &str) -> i32 {
    let t = s.trim();
    if t.is_empty() {
        return -1;
    }
    let up = t.to_ascii_uppercase();
    // Alphanumeric / Camelot.
    let digits: String = up.chars().take_while(|c| c.is_ascii_digit()).collect();
    if !digits.is_empty() {
        let rest = &up[digits.len()..];
        if let Ok(n) = digits.parse::<i32>() {
            if (1..=12).contains(&n) && (rest == "A" || rest == "B" || rest == "M" || rest == "D") {
                return match rest {
                    "M" | "D" => key_order::open_key(n, rest == "M"),
                    "A" => n - 1,
                    _ => 12 + n - 1,
                };
            }
        }
        return -1;
    }
    // Classic: note name to pitch class.
    let mut chars = t.chars();
    let letter = chars.next().unwrap().to_ascii_uppercase();
    let base = match letter {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return -1,
    };
    let rest: String = chars.collect();
    let mut pc = base;
    let mut r = rest.as_str();
    if r.starts_with('#') || r.starts_with('♯') {
        pc += 1;
        r = &r[r.chars().next().unwrap().len_utf8()..];
    } else if r.starts_with('b') || r.starts_with('♭') {
        pc += 11;
        r = &r[r.chars().next().unwrap().len_utf8()..];
    }
    let rl = r.trim().to_ascii_lowercase();
    let minor = rl.starts_with('m') && !rl.starts_with("maj");
    key_from_pitch(pc % 12, minor)
}

/// What a character becomes.
fn folded(c: char) -> String {
    // (A sigma at the end of a word has another small letter; for searching they are the same.)
    fold(&c.to_string()).replace('ς', "σ")
}

/// Writes c/src/fold_table.h: cargo test --release -- --ignored makes_the_table_of_letters
#[test]
#[ignore]
fn makes_the_table_of_letters() {
    use std::fmt::Write;
    struct Run {
        first: u32,
        last: u32,
        step: u32,
        to: u32,
        text: String,
    }
    let (mut runs, mut texts): (Vec<Run>, String) = (vec![], String::new());
    const NOTHING: u32 = 0;
    const SEVERAL: u32 = 1;
    for c in ('\u{80}'..=char::MAX).filter(|c| !('\u{ac00}'..='\u{d7a3}').contains(c)) {
        let f = folded(c);
        if f == c.to_string() {
            continue;
        }
        let n = c as u32;
        let to = match f.chars().count() {
            0 => NOTHING,
            1 => f.chars().next().unwrap() as u32,
            _ => SEVERAL,
        };
        if let Some(r) = runs.last_mut().filter(|r| r.to != SEVERAL && to != SEVERAL && (r.to == NOTHING) == (to == NOTHING)) {
            let gap = n - r.last;
            let same_step = (r.first == r.last && gap <= 2) || gap == r.step;
            if same_step && (to == NOTHING && gap == 1 || to != NOTHING && to.wrapping_sub(r.to) == n - r.first) {
                (r.last, r.step) = (n, gap);
                continue;
            }
        }
        runs.push(Run { first: n, last: n, step: 1, to, text: if to == SEVERAL { f } else { String::new() } });
    }
    let mut out = String::from("#pragma once\n\n#include <stdint.h>\n\n// What fold_text() makes of letters that it changes. Made by a test of the app: makes_the_table_of_letters\n// (app/src/old_smart.rs), from the data of Unicode.\n\n#define FOLD_NOTHING 0\n#define FOLD_SEVERAL 1\n\n");
    out += "struct fold_run {\n\tuint32_t first;\n\tuint32_t last;\n\tuint32_t to;\t\t\t// what the first one becomes; the others follow it\n\tuint16_t at;\t\t\t// when it becomes several: their place in the texts\n\tuint8_t len;\n\tuint8_t step;\t\t\t// 2: every other one\n};\n\nstatic const struct fold_run fold_runs[] = {\n";
    for (i, r) in runs.iter().enumerate() {
        let at = texts.find(&r.text).unwrap_or_else(|| {
            texts += &r.text;
            texts.len() - r.text.len()
        });
        assert!(at < 65536);
        let lead = if i % 6 == 0 { "\t" } else { " " };
        write!(out, "{lead}{{ {:#x}, {:#x}, {:#x}, {at}, {}, {} }},", r.first, r.last, r.to, r.text.len(), r.step).unwrap();
        if i % 6 == 5 || i + 1 == runs.len() {
            out.push('\n');
        }
    }
    out += "};\n\nstatic const char fold_texts[] =\n";
    for line in texts.chars().collect::<Vec<_>>().chunks(40) {
        let hex: String = line.iter().collect::<String>().bytes().map(|b| if b.is_ascii_alphanumeric() || b == b' ' { (b as char).to_string() } else { format!("\\{b:03o}") }).collect();
        writeln!(out, "\t\"{hex}\"").unwrap();
    }
    out.truncate(out.len() - 1);
    std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/../c/src/fold_table.h"), out + ";\n").unwrap();
}

#[test]
fn letters_are_folded_as_before() {
    for c in '\0'..=char::MAX {
        assert_eq!(crate::smart::fold(&c.to_string()), folded(c), "{:#x}", c as u32);
    }
    assert_eq!(crate::smart::fold("CAFÉ Ünï ﬁve ΟΔΟΣ 한국 ①"), "cafe uni five οδοσ \u{1112}\u{1161}\u{11ab}\u{1100}\u{116e}\u{11a8} 1");
}

#[test]
fn keys_are_read_as_before() {
    let mut count = 0;
    for note in ["A", "B", "C", "D", "E", "F", "G", "a", "b", "g", "H", "h", "Z", "é", ""] {
        for sign in ["", "#", "b", "♯", "♭"] {
            for mode in ["", "m", "M", "min", "Min", " minor", " Minor", "maj", " major", "MAJOR", "-min", " moll", " dur"] {
                if note.is_empty() && !mode.is_empty() {
                    continue;
                }
                let s = format!("{note}{sign}{mode}");
                // (Before, "-min" was no minor.)
                let old = parse_key(&s.replace("-min", "min"));
                assert_eq!(crate::model::parse_key(&s), old, "{s}");
                count += (old >= 0) as usize;
            }
        }
    }
    assert!(count > 300);
    for n in 0..14 {
        for mode in ["A", "B", "m", "d", "M", "D", "a", "b", "c", "", "AB", " A"] {
            for s in [format!("{n}{mode}"), format!(" {n:02}{mode} ")] {
                assert_eq!(crate::model::parse_key(&s), parse_key(&s), "{s}");
            }
        }
    }
    // Words that begin with the letter of a note were keys.
    for s in ["Detuned", "All", "Bad", "Energy 7", "F flat?", "Cx", "B-side", "99999999999A"] {
        assert_eq!(crate::model::parse_key(s), -1, "{s}");
    }
    assert_eq!((crate::model::parse_key("Am (8A)"), crate::model::parse_key("Cm/Eb"), crate::model::parse_key("Dm7")), (7, 4, 6));
}

#[test]
fn tracks_are_compared_as_before() {
    use rand::{rngs::StdRng, Rng, SeedableRng};
    const TEXTS: [&str; 16] = ["", "House", "house", " HOUSE ", "Deep House", "Café", "cafe del mar", "É", "ΟΔΟΣ", "οδος", "x y", "wav", "128", "日本", "a", "ho"];
    const DATES: [&str; 10] = ["", "2026-11-10", "2026-11-17 10:00", "2024-02-29", "2023-02-29", "2026-1-5", "1999-12-31", "2026-13-01", "no date", "2000-03-01"];
    const NUMBERS: [&str; 16] = ["", "128", "128.00", "127.995", " 5 ", "0", "3", "-1", "2026", "1e2", "x", "+7", ".5", "5:01", "300", "44100"];
    let mut r = StdRng::seed_from_u64(31);
    let today = today_days("2026-11-17");
    let mut met = 0;
    let of = |r: &mut StdRng, l: &[&str]| l[r.gen_range(0..l.len())].to_string();
    for _ in 0..30_000 {
        let conditions: Vec<Condition> = (0..r.gen_range(0..4))
            .map(|_| {
                let field = FIELDS[r.gen_range(0..26)];
                let tests = Op::for_type(field.ftype());
                let values: &[&str] = match field.ftype() {
                    FieldType::Date => &DATES,
                    FieldType::Text => &TEXTS,
                    FieldType::Key => &["8A", "Am", "C", "", "x", "12B"],
                    _ => &NUMBERS,
                };
                let op = tests[r.gen_range(0..tests.len())];
                let value = if matches!(op, Op::InLast | Op::NotInLast) { of(&mut r, &["7", "0", "3", "", "x", "-2", "400"]) } else { of(&mut r, values) };
                Condition { field, op, value, value2: of(&mut r, values), months: r.gen_bool(0.5) }
            })
            .collect();
        let rule = SmartRule { match_all: r.gen_bool(0.5), conditions, auto_update: true };
        let mut m = Matcher::new(&rule, today);
        for _ in 0..4 {
            let t = Track {
                title: of(&mut r, &TEXTS),
                path: of(&mut r, &["/a/Deep House.mp3", "/b/café.tar.wav", "/c/.x", "/c/house", ""]),
                artist: of(&mut r, &TEXTS),
                album: of(&mut r, &TEXTS),
                album_artist: of(&mut r, &TEXTS),
                genre: of(&mut r, &TEXTS),
                label: of(&mut r, &TEXTS),
                remixer: of(&mut r, &TEXTS),
                original_artist: of(&mut r, &TEXTS),
                composer: of(&mut r, &TEXTS),
                comment: of(&mut r, &TEXTS),
                mix_name: of(&mut r, &TEXTS),
                grouping: of(&mut r, &TEXTS),
                file_type: of(&mut r, &["wav", "mp3"]),
                date_added: of(&mut r, &DATES),
                release_date: of(&mut r, &DATES),
                bpm: [0.0, 128.0, 127.996, 5.0][r.gen_range(0..4)],
                duration: [0.0, 300.4, 301.0, 128.0][r.gen_range(0..4)],
                year: [0, 2026, 128][r.gen_range(0..3)],
                bitrate: [0, 128, 300][r.gen_range(0..3)],
                sample_rate: [0, 44100][r.gen_range(0..2)],
                play_count: r.gen_range(0..8),
                rating: r.gen_range(0..6),
                color: r.gen_range(0..9),
                key: [-1, 7, 19, 23][r.gen_range(0..4)],
                ..Default::default()
            };
            let tags: HashSet<i64> = (0..r.gen_range(0..3)).map(|_| [3, 5, 7, 128, -1][r.gen_range(0..5)]).collect();
            let old = matches(&rule, &t, &tags, today);
            assert_eq!(m.has(&t, Some(&tags)), old, "{rule:?} {t:?} {tags:?}");
            met += old as usize;
        }
    }
    assert!(met > 20_000, "{met}");
}

fn today_days(s: &str) -> i64 {
    date_days(s).unwrap()
}

/// What was read wrong before.
#[test]
fn numbers_with_a_comma_and_hours_count() {
    let has = |field, op, value: &str, t: Track| Matcher::new(&SmartRule { match_all: true, conditions: vec![Condition { field, op, value: value.into(), ..Default::default() }], auto_update: true }, 0).has(&t, None);
    assert!(has(Field::Bpm, Op::Is, "127,5", Track { bpm: 127.5, ..Default::default() }));
    assert!(has(Field::Time, Op::Greater, "1:02:03", Track { duration: 3724.0, ..Default::default() }));
    assert!(!has(Field::Time, Op::Greater, "1:02:03", Track { duration: 3722.0, ..Default::default() }));
    assert!(has(Field::DateAdded, Op::InLast, "99999999999999999999", Track { date_added: "2026-01-01".into(), ..Default::default() }) == false);
}
