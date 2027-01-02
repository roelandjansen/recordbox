//! The spellings of letters with accents as the crate `unicode-normalization` has them, and the table for c/src/spell.c.

use super::c_api::{buf_free, spell_apart, spell_composed, spell_path_key, text, Buf, Text};
use super::names::{decompose, path_key};
use rand::{rngs::StdRng, seq::SliceRandom, Rng, SeedableRng};
use unicode_normalization::{char::canonical_combining_class, UnicodeNormalization};

fn by_c(f: unsafe extern "C" fn(*mut Buf, Text), s: &str) -> String {
    unsafe {
        let mut b: Buf = std::mem::zeroed();
        f(&mut b, text(s));
        let out = if b.len == 0 { vec![] } else { std::slice::from_raw_parts(b.data, b.len).to_vec() };
        buf_free(&mut b);
        String::from_utf8(out).unwrap()
    }
}

fn nfc(s: &str) -> String {
    s.nfc().collect()
}

/// (A sigma at the end of a word has another small letter; a drive takes both for the same.)
fn old_key(s: &str) -> String {
    path_key(s).replace('ς', "σ")
}

#[track_caller]
fn check(s: &str) {
    assert_eq!(by_c(spell_composed, s), nfc(s), "{s:?}");
    assert_eq!(by_c(spell_apart, s), decompose(s), "{s:?}");
    assert_eq!(by_c(spell_path_key, s), old_key(s), "{s:?}");
}

#[test]
fn spellings_are_as_before() {
    let mut special = vec![];
    for c in '\0'..=char::MAX {
        let s = c.to_string();
        let nfd: String = s.nfd().collect();
        check(&s);
        check(&nfd);
        if nfd != s || nfc(&s) != s || canonical_combining_class(c) != 0 {
            special.push(c);
        }
    }
    // Letters that others are made of, and accents, in any order
    let mut r = StdRng::seed_from_u64(5);
    let parts: Vec<char> = special.iter().flat_map(|c| c.to_string().nfd().collect::<Vec<_>>()).chain("aAeEoOuU xé".chars().flat_map(|c| [c; 200])).collect();
    let accents: Vec<char> = special.iter().copied().filter(|c| canonical_combining_class(*c) != 0).collect();
    for i in 0..200_000 {
        let len = if i % 1000 == 0 { r.gen_range(30..300) } else { r.gen_range(1..8) };
        let s: String = (0..len).map(|_| *[&special, &parts, &accents, &accents].choose(&mut r).unwrap().choose(&mut r).unwrap()).collect();
        check(&s);
    }
}

/// Writes c/src/spell_table.h: cargo test --release -- --ignored makes_the_table_of_spellings
#[test]
#[ignore]
fn makes_the_table_of_spellings() {
    use std::fmt::Write;
    let all = || ('\u{80}'..=char::MAX).filter(|c| !('\u{ac00}'..='\u{d7a3}').contains(c));
    fn lines(items: Vec<String>, per_line: usize) -> String {
        items.chunks(per_line).map(|l| format!("\t{},\n", l.join(", "))).collect()
    }
    let (mut wholes, mut list, mut pairs) = (vec![], Vec::<char>::new(), vec![]);
    for c in all() {
        let nfd: Vec<char> = c.to_string().nfd().collect();
        if nfd == [c] {
            continue;
        }
        let at = list.windows(nfd.len()).position(|w| w == nfd).unwrap_or_else(|| {
            list.extend(&nfd);
            list.len() - nfd.len()
        });
        wholes.push(format!("{{ {:#x}, {at}, {} }}", c as u32, nfd.len()));
        if nfd.len() > 1 && nfc(&c.to_string()) == c.to_string() {
            let first: Vec<char> = nfd[..nfd.len() - 1].iter().copied().nfc().collect();
            assert_eq!(first.len(), 1);
            pairs.push((first[0] as u32, nfd[nfd.len() - 1] as u32, c as u32));
        }
    }
    pairs.sort();
    let mut accents: Vec<(u32, u32, u8)> = vec![];
    for c in all() {
        let class = canonical_combining_class(c);
        match accents.last_mut() {
            _ if class == 0 => {}
            Some(a) if a.1 + 1 == c as u32 && a.2 == class => a.1 += 1,
            _ => accents.push((c as u32, c as u32, class)),
        }
    }
    let mut capitals: Vec<(u32, u32, u32, u32)> = vec![];
    for c in all().filter(|c| *c != '\u{130}') {
        // (Both small letters for the Greek s are one.)
        let small: Vec<char> = if c == 'ς' { vec!['σ'] } else { c.to_lowercase().collect() };
        assert_eq!(small.len(), 1);
        let (c, small) = (c as u32, small[0] as u32);
        if c == small {
            continue;
        }
        if let Some(r) = capitals.last_mut() {
            let gap = c - r.1;
            if ((r.0 == r.1 && gap <= 2) || gap == r.3) && small.wrapping_sub(r.2) == c - r.0 {
                (r.1, r.3) = (c, gap);
                continue;
            }
        }
        capitals.push((c, c, small, 1));
    }
    let most = wholes.iter().map(|w| w.rsplit(' ').nth(1).unwrap().parse::<usize>().unwrap()).max().unwrap();
    let mut out = String::from("#pragma once\n\n#include <stdint.h>\n\n// Made by a test of the app, makes_the_table_of_spellings (app/src/export/spell_test.rs), from the data of Unicode.\n\n");
    writeln!(out, "#define SPELL_PARTS {most}\n\n// Characters that can be taken apart: where their parts are\nstruct spell_whole {{\n\tuint32_t c;\n\tuint16_t at;\n\tuint16_t count;\n}};\n").unwrap();
    writeln!(out, "// What two characters make together\nstruct spell_pair {{\n\tuint32_t first;\n\tuint32_t second;\n\tuint32_t c;\n}};\n").unwrap();
    writeln!(out, "// Accents, with their place in the order\nstruct spell_accent {{\n\tuint32_t first;\n\tuint32_t last;\n\tuint32_t class;\n}};\n").unwrap();
    writeln!(out, "// Capitals: what the first becomes; the others follow it\nstruct spell_capital {{\n\tuint32_t first;\n\tuint32_t last;\n\tuint32_t to;\n\tuint32_t step;\t\t\t// 2: every other one\n}};\n").unwrap();
    write!(out, "static const struct spell_whole spell_wholes[] = {{\n{}}};\n\n", lines(wholes, 8)).unwrap();
    assert!(list.len() < 65536);
    write!(out, "static const uint32_t spell_parts[] = {{\n{}}};\n\n", lines(list.iter().map(|c| format!("{:#x}", *c as u32)).collect(), 20)).unwrap();
    write!(out, "static const struct spell_pair spell_pairs[] = {{\n{}}};\n\n", lines(pairs.iter().map(|p| format!("{{ {:#x}, {:#x}, {:#x} }}", p.0, p.1, p.2)).collect(), 7)).unwrap();
    write!(out, "static const struct spell_accent spell_accents[] = {{\n{}}};\n\n", lines(accents.iter().map(|p| format!("{{ {:#x}, {:#x}, {} }}", p.0, p.1, p.2)).collect(), 7)).unwrap();
    write!(out, "static const struct spell_capital spell_capitals[] = {{\n{}}};\n", lines(capitals.iter().map(|p| format!("{{ {:#x}, {:#x}, {:#x}, {} }}", p.0, p.1, p.2, p.3)).collect(), 6)).unwrap();
    std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/../c/src/spell_table.h"), out).unwrap();
}
