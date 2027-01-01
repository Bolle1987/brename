// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Cleanup {
    /// The replacements of `UNDERSCORE`.
    pub underscore: bool,
    pub underscore_between: bool,
    pub unneeded_space: bool,
    /// With `kill_number_after` set, only together with that text.
    pub kill_number: bool,
    pub kill_number_after: String,
    pub spaces: bool,
    pub accents: bool,
    /// Positive: characters removed at the start, negative: at the end; only with `kill_letters_on`.
    pub kill_letters: i32,
    pub kill_letters_on: bool,
    pub hex: bool,
    pub unhex: bool,
}

const UNDERSCORE: [(&str, &str); 14] = [
    ("_t", "'t"),
    ("_s", "'s"),
    ("_m", "'m"),
    ("_d", "'d"),
    ("_ll", "'ll"),
    ("_ve", "'ve"),
    ("_re", "'re"),
    ("_til", "'til"),
    ("mr_", "mr."),
    ("ms_", "ms."),
    ("mrs_", "mrs."),
    ("_htaccess", ".htaccess"),
    ("12__", "12''"),
    ("7__", "7''"),
];

fn is_letter(c: Option<&char>) -> bool {
    c.is_some_and(|c| c.is_alphabetic())
}

/// Case ignored; `word_start`/`word_end` forbid further letters on that side of the match.
fn replace_bounded(v: &mut Vec<char>, from: &str, to: &str, word_start: bool, word_end: bool) {
    let f: Vec<char> = from.chars().collect();
    let t: Vec<char> = to.chars().collect();
    let mut i = 0;
    while i + f.len() <= v.len() {
        let hit = v[i..i + f.len()].iter().zip(&f).all(|(a, b)| a.to_lowercase().eq(b.to_lowercase()))
            && (!word_start || i == 0 || !is_letter(v.get(i - 1)))
            && (!word_end || !is_letter(v.get(i + f.len())));
        if hit {
            v.splice(i..i + f.len(), t.iter().copied());
            i += t.len().max(1);
        } else {
            i += 1;
        }
    }
}

fn replace_all(v: &mut Vec<char>, from: &str, to: &str) {
    replace_bounded(v, from, to, false, false);
}

fn spaces_in(v: &mut Vec<char>, c: &Cleanup) {
    if c.spaces {
        let s: String = v.iter().collect();
        *v = s.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ").chars().collect();
    }
    if c.unneeded_space {
        for (from, to) in [(" & ", "&"), ("( ", "("), (" )", ")"), (" 's", "'s")] {
            replace_all(v, from, to);
        }
        for (from, to) in [("mr.", "Mr."), ("ms.", "Ms."), ("mrs.", "Mrs.")] {
            replace_bounded(v, from, to, true, false);
        }
    }
}

pub fn spaces(s: &str, c: &Cleanup) -> String {
    let mut v: Vec<char> = s.chars().collect();
    spaces_in(&mut v, c);
    v.into_iter().collect()
}

pub fn before_case(s: &str, c: &Cleanup) -> String {
    let mut v: Vec<char> = s.chars().collect();
    spaces_in(&mut v, c);
    if c.kill_letters_on && c.kill_letters > 0 {
        v.drain(..(c.kill_letters as usize).min(v.len()));
        spaces_in(&mut v, c);
    } else if c.kill_letters_on && c.kill_letters < 0 {
        let n = (c.kill_letters.unsigned_abs() as usize).min(v.len());
        v.truncate(v.len() - n);
        spaces_in(&mut v, c);
    }
    if c.kill_number {
        kill_number(&mut v, &c.kill_number_after);
    }
    v.into_iter().collect()
}

pub fn after_case(s: &str, c: &Cleanup) -> String {
    let mut v: Vec<char> = s.chars().collect();
    if c.accents {
        for ch in v.iter_mut() {
            if matches!(*ch, '´' | '`' | '‘' | '’') {
                *ch = '\'';
            }
        }
    }
    if c.underscore {
        for (from, to) in UNDERSCORE {
            replace_bounded(&mut v, from, to, from.starts_with(|ch: char| ch.is_alphabetic()), true);
        }
    }
    if c.underscore_between {
        let word = |ch: char| ch.is_alphanumeric() || ch == '-';
        for i in 1..v.len().saturating_sub(1) {
            if v[i] == '_' && word(v[i - 1]) && word(v[i + 1]) && !(v[i - 1].is_ascii_digit() && v[i + 1].is_ascii_digit()) {
                v[i] = ' ';
            }
        }
    }
    v.into_iter().collect()
}

pub fn finish(s: &str, c: &Cleanup) -> String {
    let mut v: Vec<char> = s.chars().collect();
    if c.hex {
        v = v
            .iter()
            .flat_map(|&ch| {
                let bytes: Vec<u8> = if (ch as u32) < 256 { vec![ch as u8] } else { ch.to_string().into_bytes() };
                bytes.into_iter().flat_map(|b| format!("%{b:02X}").chars().collect::<Vec<_>>())
            })
            .collect();
    }
    if c.unhex {
        v = unhex(&v);
    }
    v.into_iter().collect()
}

/// %XX sequences back to characters: Latin-1 for single bytes, UTF-8 where the bytes form it.
fn unhex(v: &[char]) -> Vec<char> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < v.len() {
        let mut bytes = Vec::new();
        let mut j = i;
        while j + 2 < v.len() && v[j] == '%' && v[j + 1].is_ascii_hexdigit() && v[j + 2].is_ascii_hexdigit() {
            bytes.push(u8::from_str_radix(&format!("{}{}", v[j + 1], v[j + 2]), 16).unwrap());
            j += 3;
        }
        if bytes.is_empty() {
            out.push(v[i]);
            i += 1;
            continue;
        }
        match std::str::from_utf8(&bytes) {
            Ok(s) => out.extend(s.chars()),
            Err(_) => out.extend(bytes.iter().map(|&b| b as char)),
        }
        i = j;
    }
    out
}

fn kill_number(v: &mut Vec<char>, after: &str) {
    let digits = v.iter().take_while(|c| c.is_ascii_digit()).count();
    if digits == 0 {
        return;
    }
    let rest: String = v[digits..].iter().collect();
    let cut = if after.is_empty() {
        digits
    } else if rest.starts_with(after) {
        digits + after.chars().count()
    } else {
        return;
    };
    v.drain(..cut);
}
