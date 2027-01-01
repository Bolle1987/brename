// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum System {
    #[default]
    Decimal,
    Hex,
    Roman,
    Letters,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Number {
    /// "$$$" pads to three places.
    pub marker: String,
    pub start: i128,
    pub step: i128,
    pub per_folder: bool,
    /// The fill character for padding.
    pub lead: String,
    pub system: System,
    /// Its length is the base.
    pub digits: String,
    pub before: String,
    pub after: String,
    pub thousands: String,
}

impl Default for Number {
    fn default() -> Self {
        Number {
            marker: "$".into(),
            start: 1,
            step: 1,
            per_folder: false,
            lead: "0".into(),
            system: System::Decimal,
            digits: DECIMAL.into(),
            before: String::new(),
            after: String::new(),
            thousands: "'".into(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Op {
    #[default]
    Add,
    Subtract,
    Multiply,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Existing {
    /// Uses the lead character of `Number`.
    pub pad: bool,
    pub width: usize,
    pub renumber: bool,
    pub calc: bool,
    pub op: Op,
    pub value: i128,
}

#[derive(Clone, Copy, Default)]
pub struct Ctx<'a> {
    /// Without it the placeholders stay as typed.
    pub info: Option<&'a crate::placeholders::Info<'a>>,
    /// Counts only the files before this one that used "$" or already had a number; per folder
    /// when numbering per folder.
    pub index: u64,
}

pub const DECIMAL: &str = "0123456789";

impl System {
    pub fn digits(self) -> Option<&'static str> {
        match self {
            System::Decimal => Some(DECIMAL),
            System::Hex => Some("0123456789ABCDEF"),
            System::Roman | System::Letters => None,
        }
    }
}

impl Number {
    pub fn value(&self, k: u64) -> i128 {
        self.start + self.step * k as i128
    }

    /// The width includes the sign. Positional systems group digits after padding; Roman is
    /// never grouped.
    pub fn format(&self, v: i128, width: usize) -> String {
        let mut s = if self.system == System::Roman {
            roman(v)
        } else {
            let digits: Vec<char> = match self.system {
                System::Letters => "ABCDEFGHIJKLMNOPQRSTUVWXYZ".chars().collect(),
                _ if self.digits.chars().count() >= 2 => self.digits.chars().collect(),
                _ => DECIMAL.chars().collect(),
            };
            // Letters count without a zero, like spreadsheet columns: Z is followed by AA.
            let mut body: Vec<char> = positional(v.unsigned_abs(), &digits, self.system == System::Letters).chars().collect();
            let places = width.saturating_sub(usize::from(v < 0));
            if let Some(c) = self.lead.chars().next() {
                while body.len() < places {
                    body.insert(0, c);
                }
            }
            let body = group(&body.iter().collect::<String>(), &self.thousands);
            return format!("{}{}{body}{}", self.before, if v < 0 { "-" } else { "" }, self.after);
        };
        let len = s.chars().count();
        if len < width {
            if let Some(c) = self.lead.chars().next() {
                let fill: String = std::iter::repeat_n(c, width - len).collect();
                s = match s.strip_prefix('-') {
                    Some(rest) => format!("-{fill}{rest}"),
                    None => format!("{fill}{s}"),
                };
            }
        }
        format!("{}{s}{}", self.before, self.after)
    }

    pub fn expand(&self, text: &str, v: i128) -> String {
        let m: Vec<char> = self.marker.chars().collect();
        if m.is_empty() {
            return text.to_string();
        }
        let t: Vec<char> = text.chars().collect();
        let mut out = String::new();
        let mut i = 0;
        while i < t.len() {
            let mut run = 0;
            while t[i + run * m.len()..].starts_with(&m) {
                run += 1;
            }
            if run > 0 {
                out.push_str(&self.format(v, if run > 1 { run } else { 0 }));
                i += run * m.len();
            } else {
                out.push(t[i]);
                i += 1;
            }
        }
        out
    }
}

fn positional(mut n: u128, digits: &[char], bijective: bool) -> String {
    let b = digits.len() as u128;
    let mut out = Vec::new();
    loop {
        out.push(digits[(n % b) as usize]);
        n /= b;
        if n == 0 {
            break;
        }
        if bijective {
            n -= 1;
        }
    }
    out.iter().rev().collect()
}

fn group(s: &str, sep: &str) -> String {
    if sep.is_empty() {
        return s.to_string();
    }
    let c: Vec<char> = s.chars().collect();
    let mut out = String::new();
    for (i, ch) in c.iter().enumerate() {
        if i > 0 && (c.len() - i).is_multiple_of(3) {
            out.push_str(sep);
        }
        out.push(*ch);
    }
    out
}

fn roman(v: i128) -> String {
    if !(1..=3999).contains(&v) {
        return v.to_string();
    }
    const TABLE: [(i128, &str); 13] =
        [(1000, "M"), (900, "CM"), (500, "D"), (400, "CD"), (100, "C"), (90, "XC"), (50, "L"), (40, "XL"), (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")];
    let mut n = v;
    let mut out = String::new();
    for (value, s) in TABLE {
        while n >= value {
            out.push_str(s);
            n -= value;
        }
    }
    out
}

/// Positions are in characters. A `'` among the digits belongs to the number ("1'234", also
/// "12'"), whatever the thousands separator is.
fn find_number(s: &[char]) -> Option<(usize, usize, i128, usize)> {
    let start = s.iter().position(char::is_ascii_digit)?;
    let mut end = start;
    let mut digits = String::new();
    while end < s.len() && (s[end].is_ascii_digit() || s[end] == '\'') {
        if s[end] != '\'' {
            digits.push(s[end]);
        }
        end += 1;
    }
    Some((start, end, digits.parse().ok()?, digits.len()))
}

/// The bool says whether there was a number; it counts for the running number. "new"
/// without a width pads to the width of the old number.
pub fn existing(s: &str, e: &Existing, n: &Number, ctx: &Ctx) -> (String, bool) {
    let (op, value) = if e.calc { (e.op, e.value) } else { (Op::Add, 0) };
    if !e.pad && !e.renumber && (op == Op::Add && value == 0) {
        return (s.to_string(), false);
    }
    let v: Vec<char> = s.chars().collect();
    let Some((start, end, old, digits)) = find_number(&v) else { return (s.to_string(), false) };
    let base = if e.renumber { n.value(ctx.index) } else { old };
    let new = match op {
        Op::Add => base.checked_add(value).unwrap_or(base),
        Op::Subtract => base.checked_sub(value).unwrap_or(base),
        Op::Multiply => base.checked_mul(value).unwrap_or(base),
    };
    let width = if e.pad && e.width > 0 {
        e.width
    } else if e.renumber {
        digits
    } else {
        0
    };
    let mut out: String = v[..start].iter().collect();
    out.push_str(&n.format(new, width));
    out.extend(&v[end..]);
    (out, true)
}
