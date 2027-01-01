//! How lists were searched and sorted before the C library did it, and a comparison of the two.

use crate::c_order::{names, order, values, Keys, Search};
use std::cmp::Ordering;
use std::collections::HashMap;

fn has(typed: &str, texts: &[&str]) -> bool {
    let q = crate::smart::fold(typed.trim());
    let hay = crate::smart::fold(&texts.join(" "));
    q.split_whitespace().all(|w| hay.contains(w))
}

fn old_order(n: usize, asc: bool, cmp: impl Fn(usize, usize) -> Ordering) -> Vec<usize> {
    let mut v: Vec<usize> = (0..n).collect();
    v.sort_by(|a, b| {
        let o = cmp(*a, *b);
        let o = if asc { o } else { o.reverse() };
        o.then(a.cmp(b))
    });
    v
}

/// "Sort Items": children by name, ignoring case and accents; numbers in names in numeric order.
fn sorted_by_name(items: &[(i64, String)]) -> Vec<i64> {
    fn key(s: &str) -> Vec<(u8, u64, String)> {
        let f = crate::smart::fold(s);
        let mut out = vec![];
        let mut cur = String::new();
        let mut digits = false;
        for ch in f.chars() {
            if ch.is_ascii_digit() != digits && !cur.is_empty() {
                out.push(if digits { (0, cur.parse().unwrap_or(u64::MAX), String::new()) } else { (1, 0, cur.clone()) });
                cur.clear();
            }
            digits = ch.is_ascii_digit();
            cur.push(ch);
        }
        if !cur.is_empty() {
            out.push(if digits { (0, cur.parse().unwrap_or(u64::MAX), String::new()) } else { (1, 0, cur) });
        }
        out
    }
    let mut v: Vec<(Vec<(u8, u64, String)>, i64)> = items.iter().map(|(id, n)| (key(n), *id)).collect();
    v.sort();
    v.into_iter().map(|x| x.1).collect()
}

#[test]
fn lists_are_searched_and_sorted_as_before() {
    use rand::{rngs::StdRng, Rng, SeedableRng};
    let mut r = StdRng::seed_from_u64(43);
    const PARTS: [&str; 24] = ["a", "b", "B", "É", "e", "ß", "SS", " ", "  ", "1", "02", "2", "10", "ﬁ", "日本", "Ω", "σ", "ς", "-", "\t", "½", "\u{301}", "\u{a0}", "🎵"];
    let mut word = |r: &mut StdRng| -> String { (0..r.gen_range(0..6)).map(|_| PARTS[r.gen_range(0..PARTS.len())]).collect() };
    for i in 0..20_000 {
        let n = r.gen_range(0..12);
        let texts: Vec<String> = (0..n).map(|_| word(&mut r)).collect();
        let refs: Vec<&str> = texts.iter().map(|t| t.as_str()).collect();
        let numbers: Vec<f64> = (0..n).map(|_| [0.0, 1.0, 126.5, -3.0, 1e12][r.gen_range(0..5)]).collect();
        let (typed, asc) = (word(&mut r), r.gen::<bool>());
        assert_eq!(Search::new(&typed).has(&refs), has(&typed, &refs), "{i} {typed:?} {refs:?}");
        let folded: Vec<String> = refs.iter().map(|t| crate::smart::fold(t)).collect();
        assert_eq!(order(&Keys::Letters(refs.iter().map(|t| (*t).into()).collect()), !asc), old_order(n, asc, |a, b| folded[a].cmp(&folded[b])), "{i} {refs:?}");
        assert_eq!(order(&Keys::Numbers(numbers.clone()), !asc), old_order(n, asc, |a, b| numbers[a].partial_cmp(&numbers[b]).unwrap()), "{i} {numbers:?}");
        let exact = refs.iter().zip(&numbers).map(|(t, n)| (*t, *n)).collect();
        assert_eq!(order(&Keys::Exact(exact), !asc), old_order(n, asc, |a, b| refs[a].cmp(refs[b]).then(numbers[a].partial_cmp(&numbers[b]).unwrap())), "{i} {refs:?}");
        let items: Vec<(i64, String)> = texts.iter().enumerate().map(|(i, t)| (i as i64, t.clone())).collect();
        assert_eq!(names(&refs).into_iter().map(|i| i as i64).collect::<Vec<_>>(), sorted_by_name(&items), "{i} {refs:?}");
        let mut counts: HashMap<String, usize> = HashMap::new();
        for t in &refs {
            *counts.entry(t.trim().to_string()).or_default() += 1;
        }
        let mut list: Vec<(String, usize)> = counts.into_iter().collect();
        // (Names that differ only in capitals were in any order.)
        list.sort_by(|a, b| (a.0.is_empty(), crate::smart::fold(&a.0), &a.0).cmp(&(b.0.is_empty(), crate::smart::fold(&b.0), &b.0)));
        assert_eq!(values(&refs), list, "{i} {refs:?}");
    }
}
