// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use crate::placeholders::DateTime;
use std::cmp::Ordering;

pub struct Key<'a> {
    pub name: &'a str,
    pub ext: &'a str,
    pub sep: &'a str,
    pub full: &'a str,
    pub path: &'a str,
    pub folder: usize,
    pub size: u64,
    pub modified: DateTime,
    pub renamed: bool,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SortRule {
    pub pattern: String,
    pub natural: bool,
    pub renamed_first: bool,
}

impl Default for SortRule {
    fn default() -> Self {
        SortRule { pattern: "n".into(), natural: true, renamed_first: false }
    }
}

fn first_number(s: &str) -> Option<u128> {
    let start = s.find(|c: char| c.is_ascii_digit())?;
    let digits: String = s[start..].chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

fn lower(s: &str) -> String {
    s.to_lowercase()
}

pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        if a[i].is_ascii_digit() && b[j].is_ascii_digit() {
            let digits = |s: &[u8], at: &mut usize| {
                while s.get(*at) == Some(&b'0') { *at += 1; }
                let start = *at;
                while s.get(*at).is_some_and(u8::is_ascii_digit) { *at += 1; }
                start..*at
            };
            let x = &a[digits(a, &mut i)];
            let y = &b[digits(b, &mut j)];
            let order = x.len().cmp(&y.len()).then_with(|| x.cmp(y));
            if order != Ordering::Equal { return order; }
        } else {
            let order = a[i].cmp(&b[j]);
            if order != Ordering::Equal { return order; }
            i += 1;
            j += 1;
        }
    }
    (a.len() - i).cmp(&(b.len() - j))
}

fn text_cmp(a: &str, b: &str, natural: bool) -> Ordering {
    if natural { natural_cmp(a, b) } else { a.cmp(b) }
}

fn reversed(s: &str) -> String {
    s.chars().rev().collect::<String>().to_lowercase()
}

fn by_letter(c: char, a: &Key, b: &Key, natural: bool) -> Ordering {
    let time = |k: &Key| (k.modified.hour, k.modified.minute, k.modified.second);
    let date = |k: &Key| (k.modified.year, k.modified.month, k.modified.day, k.modified.hour, k.modified.minute, k.modified.second);
    match c {
        'N' => text_cmp(a.name, b.name, natural),
        'E' => text_cmp(a.ext, b.ext, natural),
        'p' => lower(a.path).cmp(&lower(b.path)),
        'P' => a.path.cmp(b.path),
        '0' => a.folder.cmp(&b.folder),
        'd' => date(a).cmp(&date(b)),
        't' => time(a).cmp(&time(b)),
        'l' => a.name.chars().count().cmp(&b.name.chars().count()),
        'L' => a.ext.chars().count().cmp(&b.ext.chars().count()),
        'k' => a.sep.chars().count().cmp(&b.sep.chars().count()),
        'K' => a.full.chars().count().cmp(&b.full.chars().count()),
        'w' => a.modified.weekday.cmp(&b.modified.weekday),
        's' => a.size.cmp(&b.size),
        'i' => lower(a.sep).cmp(&lower(b.sep)),
        'm' => reversed(a.name).cmp(&reversed(b.name)),
        'b' => reversed(a.ext).cmp(&reversed(b.ext)),
        '$' => first_number(a.name).cmp(&first_number(b.name)),
        '#' => first_number(a.ext).cmp(&first_number(b.ext)),
        _ => Ordering::Equal,
    }
}

pub fn order(keys: &[Key], rule: &SortRule) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..keys.len()).collect();
    // Establish a deterministic tie order before applying the stable pattern sort.
    idx.sort_by_cached_key(|&i| (keys[i].path.to_uppercase(), keys[i].full.to_uppercase()));
    let mut letters: Vec<(char, bool)> = Vec::new();
    let mut reverse = false;
    for c in rule.pattern.chars() {
        if c == '-' {
            reverse = true;
        } else {
            letters.push((c, reverse));
            reverse = false;
        }
    }
    let names = rule.pattern.contains('n').then(|| keys.iter().map(|k| lower(k.name)).collect::<Vec<_>>());
    let extensions = rule.pattern.contains('e').then(|| keys.iter().map(|k| lower(k.ext)).collect::<Vec<_>>());
    idx.sort_by(|&x, &y| {
        let (a, b) = (&keys[x], &keys[y]);
        let top = if rule.renamed_first { b.renamed.cmp(&a.renamed) } else { Ordering::Equal };
        letters.iter().fold(top, |o, &(c, reverse)| {
            o.then_with(|| {
                let o = match (c, &names, &extensions) {
                    ('n', Some(values), _) | ('e', _, Some(values)) => text_cmp(&values[x], &values[y], rule.natural),
                    _ => by_letter(c, a, b, rule.natural),
                };
                if reverse { o.reverse() } else { o }
            })
        })
    });
    idx
}
