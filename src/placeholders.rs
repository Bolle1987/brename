// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use std::time::SystemTime;

/// `weekday` 0 is Monday.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DateTime {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
    pub weekday: u32,
}

impl DateTime {
    /// Uses the daylight saving rule of that date.
    pub fn local(t: SystemTime) -> DateTime {
        use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
        use windows_sys::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
        let ticks = match t.duration_since(SystemTime::UNIX_EPOCH) {
            Ok(d) => d.as_nanos() / 100 + 116_444_736_000_000_000,
            Err(_) => 116_444_736_000_000_000,
        } as u64;
        let ft = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
        let mut utc: SYSTEMTIME = unsafe { std::mem::zeroed() };
        let mut local: SYSTEMTIME = unsafe { std::mem::zeroed() };
        // SAFETY: a null time zone means the current one.
        unsafe {
            FileTimeToSystemTime(&ft, &mut utc);
            SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local);
        }
        DateTime {
            year: local.wYear as i32,
            month: local.wMonth as u32,
            day: local.wDay as u32,
            hour: local.wHour as u32,
            minute: local.wMinute as u32,
            second: local.wSecond as u32,
            weekday: (local.wDayOfWeek as u32 + 6) % 7,
        }
    }

    fn fraction(&self) -> f64 {
        (self.hour * 3600 + self.minute * 60 + self.second) as f64 / 86_400.0
    }
}

pub struct Info<'a> {
    pub name: &'a str,
    pub ext: &'a str,
    pub sep: &'a str,
    pub size: u64,
    pub modified: DateTime,
    pub today: DateTime,
    pub folder: &'a str,
    pub path: &'a str,
    /// 1-based position in the folder as read from disk, and in the sorted list.
    pub unsorted: u64,
    pub sorted: u64,
    pub total: u64,
    /// A shuffled running number, fixed per file by the caller.
    pub random: u64,
    pub longest: usize,
    pub largest: u64,
}

const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/// Longer numbers are cut to their first `n` digits.
fn places(v: i64, n: usize) -> String {
    let s = v.to_string();
    if s.len() > n {
        s[..n].to_string()
    } else {
        format!("{s:0>n$}")
    }
}

fn ordinal(day: u32) -> &'static str {
    match (day % 10, day % 100) {
        (1, 11) | (2, 12) | (3, 13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    }
}

fn first_chars(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

fn date_time(fmt: &str, t: &DateTime, time: bool) -> String {
    let c: Vec<char> = fmt.chars().collect();
    let twelve = time && c.contains(&'p');
    let mut out = String::new();
    let mut i = 0;
    while i < c.len() {
        let ch = c[i];
        let mut n = 1;
        while i + n < c.len() && c[i + n] == ch {
            n += 1;
        }
        let piece = match (time, ch) {
            (false, 'd') => places(t.day as i64, n),
            (false, 'D') => first_chars(DAYS[t.weekday as usize % 7], n),
            (false, 'm') => places(t.month as i64, n),
            (false, 'M') => first_chars(MONTHS[(t.month as usize).clamp(1, 12) - 1], n),
            (false, 'y') => {
                let y = format!("{:0>4}", t.year);
                if n >= y.len() { format!("{y:0>n$}") } else { y[y.len() - n..].to_string() }
            }
            (false, 'c') => first_chars(ordinal(t.day), n),
            (true, 'h') => {
                let h = if twelve { (t.hour + 11) % 12 + 1 } else { t.hour };
                places(h as i64, n)
            }
            (true, 'i') => places(t.minute as i64, n),
            (true, 's') => places(t.second as i64, n),
            (true, 'p') => first_chars(if t.hour < 12 { "am" } else { "pm" }, n),
            (true, 'f') => {
                let digits = format!("{:.9}", t.fraction());
                digits[2..2 + n.min(9)].to_string()
            }
            _ => std::iter::repeat_n(ch, n).collect(),
        };
        out.push_str(&piece);
        i += n;
    }
    out
}

fn padded(v: u64, total: u64) -> String {
    let width = total.to_string().len();
    format!("{v:0>width$}")
}

/// `count` characters from the 1-based `start`, clipped to the text.
fn copy(ch: &[char], start: i64, count: i64) -> String {
    let from = start.max(1) as usize - 1;
    let to = (start + count - 1).max(0) as usize;
    ch.get(from..to.min(ch.len()).max(from)).map_or(String::new(), |s| s.iter().collect())
}

/// `<n3>` the third character, `<n1-3>` characters 1 to 3, `<n3-1>` those backwards, `<n-2>`
/// the second from the end, `<n3->` from the third to the end, `<n2--3>` from the second to the
/// third from the end.
fn range(text: &str, spec: &str) -> String {
    if spec.is_empty() {
        return text.to_string();
    }
    let ch: Vec<char> = text.chars().collect();
    let len = ch.len() as i64;
    let mut spec = spec.to_string();
    if spec.ends_with('-') {
        spec.push_str("-1");
    }
    let a_from_end = spec.starts_with('-');
    let spec = spec.trim_start_matches('-');
    let number = |s: &str| -> (i64, usize) {
        let digits: String = s.chars().take_while(char::is_ascii_digit).collect();
        (digits.parse().unwrap_or(0), digits.len())
    };
    let (a, used) = number(spec);
    let rest = &spec[used..];
    let (b, b_from_end) = match rest.strip_prefix('-') {
        Some(r) => match r.strip_prefix('-') {
            Some(r) => (number(r).0, true),
            None => (number(r).0, false),
        },
        None => (0, false),
    };
    let a = if a_from_end { len - a + 1 } else { a };
    let b = if b_from_end { len - b + 1 } else { b };
    if a == 0 {
        text.to_string()
    } else if a > 0 && b > 0 && b > a {
        copy(&ch, a, b - a + 1)
    } else if a > 0 && b > 0 && b < a {
        copy(&ch, b, a - b + 1).chars().rev().collect()
    } else {
        copy(&ch, a, 1)
    }
}

fn grouped(v: u64, width: usize, thousands: &str) -> String {
    crate::number::Number { thousands: thousands.to_string(), ..Default::default() }.format(v as i128, width)
}

fn token(tok: &str, f: &Info, thousands: &str) -> Option<String> {
    let digits = |v: u64| v.to_string().len();
    let mut c = tok.chars();
    let first = c.next()?;
    let rest = c.as_str();
    Some(match (first, rest) {
        ('n' | '1', _) => range(f.name, rest),
        ('e' | '2', _) => range(f.ext, rest),
        ('i' | '0', _) => range(f.sep, rest),
        ('p', _) => range(&f.path.replace(":\\", "_").replace('\\', "_"), rest),
        ('f', "") => f.folder.to_string(),
        ('l', "&") => grouped(f.name.chars().count() as u64, digits(f.longest as u64), thousands),
        ('l', _) if rest.chars().all(|c| c == 'l') => grouped(f.name.chars().count() as u64, rest.len(), thousands),
        ('s', "&") => grouped(f.size, digits(f.largest), thousands),
        ('s', _) if rest.chars().all(|c| c == 's') => grouped(f.size, rest.len(), thousands),
        ('#', "o&") => padded(f.unsorted, f.total),
        ('#', "#&") => padded(f.sorted, f.total),
        ('#', "t") => f.total.to_string(),
        ('#', "r") => f.random.to_string(),
        ('d', _) => date_time(rest, &f.modified, false),
        ('D', _) => date_time(rest, &f.today, false),
        ('t', _) => date_time(rest, &f.modified, true),
        ('T', _) => date_time(rest, &f.today, true),
        _ => return None,
    })
}

pub fn expand(text: &str, f: &Info, thousands: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('<') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match after.find('>').and_then(|close| token(&after[..close], f, thousands).map(|s| (close, s))) {
            Some((close, s)) => {
                out.push_str(&s);
                rest = &after[close + 1..];
            }
            None => {
                out.push('<');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}
