// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use std::collections::HashMap;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    None,
    Rename,
    CaseOnly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    Duplicate,
    Overwrites,
    Illegal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Status {
    pub change: Change,
    pub problem: Option<Problem>,
}

pub struct Row<'a> {
    pub dir: &'a Path,
    pub old: &'a str,
    pub new: &'a str,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Restrictions {
    /// Empty once changed by hand.
    pub preset: String,
    pub name_min: usize,
    pub name_max: usize,
    pub ext_min: usize,
    pub ext_max: usize,
    pub full_min: usize,
    pub full_max: usize,
    /// Empty for a system without extensions.
    pub separator: String,
    /// The separator may be the last character.
    pub sep_last: bool,
    /// More than one separator is allowed.
    pub two_seps: bool,
    /// The separator may be the first character.
    pub sep_first: bool,
    pub need_sep: bool,
    /// Only the characters of `allowed` (case sensitive); otherwise all but `forbidden`.
    pub allow_only: bool,
    pub forbidden: String,
    pub forbid_control: bool,
    pub allowed: String,
}

pub const WINDOWS_FORBIDDEN: &str = "\\/:*?\"<>|";

const DOS_CHARS: &str = "_$%'`-@^!&{}()#~0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";

pub struct Preset {
    pub key: &'static str,
    pub de: &'static str,
    pub en: &'static str,
    pub make: fn() -> Restrictions,
}

fn windows() -> Restrictions {
    Restrictions {
        preset: "windows".into(),
        name_min: 0,
        name_max: 255,
        ext_min: 0,
        ext_max: 254,
        full_min: 1,
        full_max: 255,
        separator: ".".into(),
        sep_last: true,
        two_seps: true,
        sep_first: true,
        need_sep: false,
        allow_only: false,
        forbidden: WINDOWS_FORBIDDEN.into(),
        forbid_control: true,
        allowed: String::new(),
    }
}

fn dos_like(key: &str, name: usize, ext: usize, full: usize, sep_first: bool, allowed: &str) -> Restrictions {
    Restrictions {
        preset: key.into(),
        name_min: 1,
        name_max: name,
        ext_min: 0,
        ext_max: ext,
        full_min: 1,
        full_max: full,
        two_seps: false,
        sep_first,
        allow_only: true,
        forbidden: String::new(),
        forbid_control: false,
        allowed: allowed.into(),
        ..windows()
    }
}

fn cd_preset(key: &str, full: usize) -> Restrictions {
    Restrictions { preset: key.into(), name_max: full, ext_max: full - 1, full_max: full, ..windows() }
}

fn foreign(key: &str, max: usize, forbidden: &str) -> Restrictions {
    Restrictions { preset: key.into(), name_max: max, ext_max: max, full_max: max, separator: String::new(), forbidden: forbidden.into(), forbid_control: false, ..windows() }
}

pub const PRESETS: [Preset; 8] = [
    Preset { key: "windows", de: "Windows (NTFS, VFAT)", en: "Windows (NTFS, VFAT)", make: windows },
    Preset { key: "msdos", de: "MS-DOS", en: "MS-DOS", make: || dos_like("msdos", 8, 3, 12, false, DOS_CHARS) },
    Preset { key: "iso1", de: "ISO 9660 Stufe 1", en: "ISO 9660 level 1", make: || dos_like("iso1", 8, 3, 12, true, "_0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ") },
    Preset { key: "iso2", de: "ISO 9660 Stufe 2 und 3", en: "ISO 9660 level 2 and 3", make: || dos_like("iso2", 30, 29, 30, true, DOS_CHARS) },
    Preset { key: "joliet", de: "Joliet (CD)", en: "Joliet (CD)", make: || cd_preset("joliet", 64) },
    Preset { key: "romeo", de: "Romeo (CD)", en: "Romeo (CD)", make: || cd_preset("romeo", 128) },
    Preset { key: "hfs", de: "HFS (Macintosh)", en: "HFS (Macintosh)", make: || foreign("hfs", 31, ":") },
    Preset { key: "unix", de: "Unix", en: "Unix", make: || foreign("unix", 9999, "/\\*") },
];

impl Default for Restrictions {
    fn default() -> Self {
        windows()
    }
}

impl Restrictions {
    /// Without it, renaming waits: the settings only show what another system would refuse.
    pub fn windows_safe(&self) -> bool {
        !self.allow_only && self.forbid_control && WINDOWS_FORBIDDEN.chars().all(|c| self.forbidden.contains(c))
    }

    pub fn allows(&self, name: &str) -> bool {
        let n = name.chars().count();
        if n < self.full_min || n > self.full_max {
            return false;
        }
        let chars_ok = if self.allow_only {
            name.chars().all(|c| self.allowed.contains(c) || self.separator.contains(c))
        } else {
            !name.chars().any(|c| self.forbidden.contains(c) || self.forbid_control && (c as u32) < 32)
        };
        if !chars_ok {
            return false;
        }
        let sep = self.separator.as_str();
        let (stem, ext) = if sep.is_empty() {
            (name, "")
        } else {
            let count = name.matches(sep).count();
            if self.need_sep && count == 0 || !self.two_seps && count > 1 || !self.sep_first && name.starts_with(sep) || !self.sep_last && name.ends_with(sep) {
                return false;
            }
            name.split_once(sep).unwrap_or((name, ""))
        };
        let (a, b) = (stem.chars().count(), ext.chars().count());
        (self.name_min..=self.name_max).contains(&a) && (self.ext_min..=self.ext_max).contains(&b)
    }
}

const RESERVED: [&str; 28] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9", "com¹", "com²", "com³", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9", "lpt¹", "lpt²", "lpt³",
];

fn windows_legal(name: &str) -> bool {
    if name.encode_utf16().count() > 255 || name.ends_with(['.', ' ']) || name.chars().any(|c| (c as u32) < 32 || WINDOWS_FORBIDDEN.contains(c)) {
        return false;
    }
    let stem = name.split('.').next().unwrap_or("").trim_end().to_lowercase();
    !RESERVED.contains(&stem.as_str())
}

/// `<...>` is a placeholder; `keep` holds the number marker, which is replaced before the name is made.
pub fn forbidden_in(typed: &str, keep: &str) -> Vec<char> {
    let mut out = Vec::new();
    let mut rest = typed;
    loop {
        let (plain, next) = match rest.find('<').and_then(|open| rest[open..].find('>').map(|close| (open, open + close + 1))) {
            Some((open, after)) => (&rest[..open], Some(&rest[after..])),
            None => (rest, None),
        };
        for c in plain.chars().filter(|c| WINDOWS_FORBIDDEN.contains(*c) && !keep.contains(*c)) {
            if !out.contains(&c) {
                out.push(c);
            }
        }
        match next {
            Some(n) => rest = n,
            None => return out,
        }
    }
}

pub fn legal(name: &str, r: &Restrictions) -> bool {
    !name.is_empty() && (!r.windows_safe() || windows_legal(name)) && r.allows(name)
}

#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub order: Vec<usize>,
    pub groups: Vec<Group>,
}

#[derive(Clone, Debug)]
pub struct Group {
    pub range: std::ops::Range<usize>,
    pub cycle: bool,
}

pub fn change(row: &Row) -> Change {
    if row.new == row.old { return Change::None; }
    if row.new.to_lowercase() == row.old.to_lowercase() { Change::CaseOnly } else { Change::Rename }
}

pub fn plan(rows: &[Row], r: &Restrictions, exists: impl Fn(&Path) -> bool) -> (Vec<Status>, Plan) {
    let keys: Vec<_> = rows.iter().map(|row| (row.dir, row.old.to_lowercase(), row.new.to_lowercase())).collect();
    let mut targets = HashMap::with_capacity(rows.len());
    let mut sources = HashMap::with_capacity(rows.len());
    for (i, &(dir, ref old, ref new)) in keys.iter().enumerate() {
        let target = targets.entry((dir, new)).or_insert((0usize, false));
        target.0 += 1;
        target.1 |= rows[i].old != rows[i].new;
        sources.insert((dir, old), i);
    }
    let mut statuses = Vec::with_capacity(rows.len());
    let mut previous = vec![None; rows.len()];
    let mut blocked = Vec::new();
    let mut ends = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        let (dir, _, ref name) = keys[i];
        let target = (dir, name);
        let change = if row.old == row.new { Change::None } else if keys[i].1 == *name { Change::CaseOnly } else { Change::Rename };
        let (count, changing) = targets[&target];
        let problem = if !legal(row.new, r) {
            Some(Problem::Illegal)
        } else if count > 1 && changing {
            Some(Problem::Duplicate)
        } else if change == Change::None {
            None
        } else if let Some(&j) = sources.get(&target) {
            previous[j] = Some(i);
            None
        } else if exists(&dir.join(row.new)) {
            Some(Problem::Overwrites)
        } else {
            ends.push(i);
            None
        };
        if problem.is_some() { blocked.push(i); }
        statuses.push(Status { change, problem });
    }
    while let Some(i) = blocked.pop() {
        if let Some(j) = previous[i].take() {
            statuses[j].problem = Some(Problem::Overwrites);
            blocked.push(j);
        }
    }
    let mut plan = Plan::default();
    let mut seen = vec![false; rows.len()];
    for end in ends.into_iter().chain(0..rows.len()) {
        if seen[end] || statuses[end].problem.is_some() || statuses[end].change == Change::None { continue; }
        let start = plan.order.len();
        let mut current = Some(end);
        while let Some(i) = current {
            if seen[i] { break; }
            seen[i] = true;
            plan.order.push(i);
            current = previous[i];
        }
        let range = start..plan.order.len();
        plan.groups.push(Group { cycle: current == Some(end) && range.len() > 1, range });
    }
    (statuses, plan)
}
