// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use crate::cleanup::{self, Cleanup};
use crate::number::{self, Ctx, Existing, Number};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CaseFirst {
    #[default]
    Leave,
    Upper,
    Lower,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CaseThen {
    #[default]
    Leave,
    FirstLetter,
    /// The first character and every letter right after one of `BREAKS`.
    FirstAndBreaks,
    /// The first letter of every word.
    English,
    /// God, Jesus and the other words of `RELIGIOUS` in capitals.
    Religious,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Case {
    pub first: CaseFirst,
    pub then: CaseThen,
    /// DJ, McDonald, Mr., L.A. and the like.
    pub names: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Pick {
    /// From the n-th occurrence on (1 = all).
    Nth(usize),
    Last,
    Begin,
    End,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Replace {
    pub on: bool,
    /// Empty: the whole part is replaced.
    pub find: String,
    pub with: String,
    pub from: Pick,
    pub once: bool,
    pub case_sensitive: bool,
    pub whole_word: bool,
    /// Each replacement character takes the case of the character it replaces.
    pub keep_case: bool,
    pub overlay: bool,
    pub swap: bool,
    /// Spaces right before and after a replacement are removed.
    pub trim: bool,
}

impl Default for Replace {
    fn default() -> Self {
        Replace {
            on: false,
            find: String::new(),
            with: String::new(),
            from: Pick::Nth(1),
            once: false,
            case_sensitive: false,
            whole_word: false,
            keep_case: false,
            overlay: false,
            swap: false,
            trim: false,
        }
    }
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Insert {
    pub on: bool,
    pub text: String,
    /// 1 is before the first character, 0 is at the end; negative puts the text in front, padded
    /// with `fill` to that many characters.
    pub pos: i32,
    /// Fills up to `pos` when the part is shorter; empty appends instead.
    pub fill: String,
    pub overlay: bool,
    pub keep_case: bool,
}

/// Swaps the parts around a separator: `<1>` is everything before the chosen separator, `<2>`
/// the text after it up to the next separator, `<0>` the separator; the rest stays behind.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Swap {
    pub on: bool,
    pub sep: String,
    pub which: crate::split::Occurrence,
    pub pattern: String,
}

impl Default for Swap {
    fn default() -> Self {
        Swap { on: false, sep: ".".into(), which: crate::split::Occurrence::Nth(1), pattern: "<2><0><1>".into() }
    }
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Rules {
    pub case: Case,
    pub replace: Replace,
    pub swap: Swap,
    pub insert: Insert,
    pub number: Number,
    pub existing: Existing,
    pub cleanup: Cleanup,
}

impl Rules {
    /// Keeps their texts and numbers.
    pub fn switch_off(&mut self) {
        self.replace.on = false;
        self.insert.on = false;
        self.swap.on = false;
        let e = &mut self.existing;
        (e.pad, e.renumber, e.calc) = (false, false, false);
        let c = &mut self.cleanup;
        for on in [
            &mut c.underscore,
            &mut c.underscore_between,
            &mut c.unneeded_space,
            &mut c.kill_number,
            &mut c.spaces,
            &mut c.accents,
            &mut c.kill_letters_on,
            &mut c.hex,
            &mut c.unhex,
        ] {
            *on = false;
        }
        // The two lists have no tick: back to "nicht ändern".
        self.case.first = CaseFirst::Leave;
        self.case.then = CaseThen::Leave;
        self.case.names = false;
    }
}

/// The bool says whether the file took a running number ("$" put in, or a number already in
/// the name handled). Part of the clean-up comes before the case, some after it, the letter
/// games at the end.
pub fn apply_counted(part: &str, r: &Rules, ctx: &Ctx) -> (String, bool) {
    let v = r.number.value(ctx.index);
    let marker = |t: &str| !r.number.marker.is_empty() && t.contains(&r.number.marker);
    // "$" first, so a "$" that a placeholder brings in from a file name stays as it is.
    let text = |t: &str| {
        let t = r.number.expand(t, v);
        match ctx.info {
            Some(info) => crate::placeholders::expand(&t, info, &r.number.thousands),
            None => t,
        }
    };
    let mut used = false;
    let mut s = cleanup::before_case(part, &r.cleanup);
    s = case(&s, &r.case);
    s = cleanup::after_case(&s, &r.cleanup);
    if r.replace.on {
        let rep = Replace { with: text(&r.replace.with), ..r.replace.clone() };
        let (t, hits) = replace_hits(&s, &rep);
        s = cleanup::spaces(&t, &r.cleanup);
        used |= marker(&r.replace.with) && (hits > 0 || r.replace.find.is_empty() && !r.replace.with.is_empty());
    }
    if r.swap.on {
        s = cleanup::spaces(&swap(&s, &r.swap, &r.number.expand(&r.swap.pattern, v)), &r.cleanup);
        used |= marker(&r.swap.pattern);
    }
    if r.insert.on {
        let ins = Insert { text: text(&r.insert.text), ..r.insert.clone() };
        s = insert(&s, &ins);
        used |= marker(&r.insert.text);
    }
    let (t, found) = number::existing(&s, &r.existing, &r.number, ctx);
    used |= found;
    (cleanup::finish(&t, &r.cleanup), used)
}

pub fn swap(s: &str, w: &Swap, pattern: &str) -> String {
    if w.sep.is_empty() {
        return s.to_string();
    }
    let hits: Vec<usize> = s.match_indices(w.sep.as_str()).map(|(i, _)| i).collect();
    let at = match w.which {
        crate::split::Occurrence::Last => hits.last(),
        crate::split::Occurrence::Nth(n) => n.checked_sub(1).and_then(|i| hits.get(i)),
    };
    let Some(&at) = at else { return s.to_string() };
    let one = &s[..at];
    let after = at + w.sep.len();
    let end = s[after..].find(w.sep.as_str()).map_or(s.len(), |i| after + i);
    let two = &s[after..end];
    let filled = pattern.replace("<1>", "\u{1}").replace("<2>", "\u{2}").replace("<0>", "\u{3}");
    let filled = filled.replace('\u{1}', one).replace('\u{2}', two).replace('\u{3}', &w.sep);
    format!("{filled}{}", &s[end..])
}

// Keep characters unchanged when their case mapping would expand to multiple characters (ß, İ).
fn upper(c: char) -> char {
    let mut u = c.to_uppercase();
    match (u.next(), u.next()) {
        (Some(x), None) => x,
        _ => c,
    }
}

fn lower(c: char) -> char {
    let mut l = c.to_lowercase();
    match (l.next(), l.next()) {
        (Some(x), None) => x,
        _ => c,
    }
}

fn same_letter(a: char, b: char, case_sensitive: bool) -> bool {
    a == b || !case_sensitive && lower(a) == lower(b)
}

fn case_like(c: char, model: char) -> char {
    if model.is_uppercase() {
        upper(c)
    } else if model.is_lowercase() {
        lower(c)
    } else {
        c
    }
}

const RELIGIOUS: [&str; 12] = ["jesus", "god", "he", "his", "him", "the lord", "jehova", "jehovah", "jahwe", "jahweh", "messias", "messiah"];

const BREAKS: [char; 9] = ['#', '&', '(', '.', '[', '^', '{', '~', '°'];

pub fn case(s: &str, c: &Case) -> String {
    let mut v: Vec<char> = match c.first {
        CaseFirst::Leave => s.chars().collect(),
        CaseFirst::Upper => s.chars().map(upper).collect(),
        CaseFirst::Lower => s.chars().map(lower).collect(),
    };
    match c.then {
        CaseThen::Leave => {}
        CaseThen::FirstLetter => {
            if let Some(ch) = v.first_mut() {
                *ch = upper(*ch);
            }
        }
        CaseThen::FirstAndBreaks => {
            for i in 0..v.len() {
                if i == 0 || BREAKS.contains(&v[i - 1]) {
                    v[i] = upper(v[i]);
                }
            }
        }
        CaseThen::English => {
            for i in 0..v.len() {
                if i == 0 || !(v[i - 1].is_alphanumeric() || v[i - 1] == '\'') {
                    v[i] = upper(v[i]);
                }
            }
        }
        CaseThen::Religious => {
            for w in RELIGIOUS {
                map_words(&mut v, w, |x| x.iter().map(|&ch| upper(ch)).collect());
            }
        }
    }
    if c.names {
        names(&mut v);
    }
    v.into_iter().collect()
}

fn word_char(c: char) -> bool {
    c.is_alphanumeric()
}

fn map_words(v: &mut Vec<char>, word: &str, f: impl Fn(&[char]) -> Vec<char>) {
    let w: Vec<char> = word.chars().collect();
    let mut i = 0;
    while i + w.len() <= v.len() {
        let hit = v[i..i + w.len()].iter().zip(&w).all(|(&a, &b)| same_letter(a, b, false))
            && (i == 0 || !word_char(v[i - 1]))
            && v.get(i + w.len()).is_none_or(|&c| !word_char(c));
        if hit {
            let new = f(&v[i..i + w.len()]);
            let n = new.len();
            v.splice(i..i + w.len(), new);
            i += n;
        } else {
            i += 1;
        }
    }
}

/// Found at a word start in any case, written in this spelling; a `true` also capitalizes the
/// character right after.
const NAME_PATTERNS: [(&str, bool); 11] =
    [("Mr. ", true), ("Mr.", true), ("Ms. ", true), ("Ms.", true), ("Mrs. ", true), ("Mrs.", true), ("DJ ", true), ("Mc", true), ("MC ", true), ("MC'", false), ("L.A. ", false)];

/// Whole words with their fixed spelling, after the patterns.
const NAME_WORDS: [(&str, &str); 9] = [("i", "I"), ("lp", "LP"), ("cd", "CD"), ("dj", "DJ"), ("mc", "MC"), ("america", "America"), ("american", "American"), ("usa", "USA"), ("l.a.", "L.A.")];

fn names(v: &mut Vec<char>) {
    for (pattern, cap_next) in NAME_PATTERNS {
        let p: Vec<char> = pattern.chars().collect();
        let mut i = 0;
        while i + p.len() <= v.len() {
            let hit = (i == 0 || !word_char(v[i - 1])) && v[i..i + p.len()].iter().zip(&p).all(|(&a, &b)| same_letter(a, b, false));
            if hit {
                v[i..i + p.len()].copy_from_slice(&p);
                if let Some(c) = v.get_mut(i + p.len()).filter(|_| cap_next) {
                    *c = upper(*c);
                }
                i += p.len();
            } else {
                i += 1;
            }
        }
    }
    for (word, fixed) in NAME_WORDS {
        map_words(v, word, |_| fixed.chars().collect());
    }
}

fn find_at(v: &[char], find: &[char], from: usize, r: &Replace) -> Option<usize> {
    if find.is_empty() || v.len() < find.len() {
        return None;
    }
    (from..=v.len() - find.len()).find(|&p| {
        v[p..p + find.len()].iter().zip(find).all(|(&a, &b)| same_letter(a, b, r.case_sensitive))
            && (!r.whole_word || (p == 0 || !word_char(v[p - 1])) && v.get(p + find.len()).is_none_or(|&c| !word_char(c)))
    })
}

fn replace_hits(s: &str, r: &Replace) -> (String, usize) {
    if r.find.is_empty() {
        return if r.with.is_empty() { (s.to_string(), 0) } else { (r.with.clone(), 1) };
    }
    let find: Vec<char> = r.find.chars().collect();
    let with: Vec<char> = r.with.chars().collect();
    let next = |v: &[char], from: usize| -> Option<(usize, usize, Vec<char>)> {
        let a = find_at(v, &find, from, r).map(|p| (p, find.len(), with.clone()));
        let b = if r.swap { find_at(v, &with, from, r).map(|p| (p, with.len(), find.clone())) } else { None };
        match (a, b) {
            (Some(a), Some(b)) => Some(if b.0 < a.0 { b } else { a }),
            (a, b) => a.or(b),
        }
    };
    let mut v: Vec<char> = s.chars().collect();
    let total = {
        let (mut n, mut i) = (0, 0);
        while let Some((p, len, _)) = next(&v, i) {
            n += 1;
            i = p + len;
        }
        n
    };
    let (mut i, mut k, mut hits) = (0, 0, 0);
    while let Some((p, len, new)) = next(&v, i) {
        k += 1;
        let take = match r.from {
            Pick::Nth(n) => k >= n.max(1) && (!r.once || k == n.max(1)),
            Pick::Last => k == total,
            Pick::Begin => p == 0,
            Pick::End => p + len == v.len(),
        };
        if !take {
            i = p + len;
            continue;
        }
        hits += 1;
        let mut new = new;
        if r.keep_case {
            for (j, c) in new.iter_mut().enumerate() {
                if let Some(&m) = v.get(p + j).filter(|_| r.overlay || j < len) {
                    *c = case_like(*c, m);
                }
            }
        }
        let n = new.len();
        if r.overlay {
            let end = (p + n).min(v.len());
            v.splice(p..end, new);
        } else {
            v.splice(p..p + len, new);
        }
        let (mut start, mut end) = (p, p + n);
        if r.trim {
            while end < v.len() && v[end].is_whitespace() {
                v.remove(end);
            }
            while start > 0 && v[start - 1].is_whitespace() {
                v.remove(start - 1);
                start -= 1;
                end -= 1;
            }
        }
        // An empty overlay writes nothing, so the search must step past the hit, or it would find
        // the same one again and again.
        i = if r.overlay && n == 0 { end + len } else { end };
        if r.once {
            break;
        }
    }
    (v.into_iter().collect(), hits)
}

pub fn insert(s: &str, ins: &Insert) -> String {
    let mut v: Vec<char> = s.chars().collect();
    let text: Vec<char> = ins.text.chars().collect();
    if ins.pos < 0 {
        let mut out = text;
        if let Some(f) = ins.fill.chars().next() {
            out.resize(out.len().max(ins.pos.unsigned_abs() as usize), f);
        }
        out.extend(v);
        return out.into_iter().collect();
    }
    let mut at = if ins.pos == 0 { v.len() } else { ins.pos as usize - 1 };
    if at > v.len() {
        match ins.fill.chars().next() {
            Some(f) => v.resize(at, f),
            None => at = v.len(),
        }
    }
    if ins.overlay {
        let mut text = text;
        if ins.keep_case {
            for (j, c) in text.iter_mut().enumerate() {
                if let Some(&m) = v.get(at + j) {
                    *c = case_like(*c, m);
                }
            }
        }
        let end = (at + text.len()).min(v.len());
        v.splice(at..end, text);
    } else {
        v.splice(at..at, text);
    }
    v.into_iter().collect()
}
