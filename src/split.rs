// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Occurrence {
    Last,
    /// 1 is the first occurrence.
    Nth(usize),
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SplitRule {
    /// Separator patterns, several separated by `|`; `?` stands for any one character that
    /// belongs to the separator, so `?.??` takes one character before the dot and two after it.
    pub separators: String,
    pub occurrence: Occurrence,
    pub case_sensitive: bool,
    /// Split at this character position instead of at a separator; 0 means by separator, a
    /// negative value counts from the end (the extension is that many characters).
    pub at: i32,
}

impl Default for SplitRule {
    fn default() -> Self {
        SplitRule { separators: ".".into(), occurrence: Occurrence::Last, case_sensitive: true, at: 0 }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parts {
    pub name: String,
    pub sep: String,
    pub ext: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Target {
    Name,
    Extension,
    Whole,
}

pub fn split(file: &str, rule: &SplitRule) -> Parts {
    let chars: Vec<char> = file.chars().collect();
    let whole = || Parts { name: file.to_string(), sep: String::new(), ext: String::new() };
    if rule.at != 0 {
        let n = rule.at.unsigned_abs() as usize;
        let cut = if rule.at > 0 { n } else { chars.len().saturating_sub(n) };
        if cut >= chars.len() {
            return whole();
        }
        return Parts { name: chars[..cut].iter().collect(), sep: String::new(), ext: chars[cut..].iter().collect() };
    }
    let mut hits: Vec<(usize, usize)> = Vec::new();
    for pattern in rule.separators.split('|').map(str::trim).filter(|p| !p.is_empty()) {
        let p: Vec<char> = pattern.chars().collect();
        for start in 0..chars.len().saturating_sub(p.len() - 1) {
            if matches_at(&chars[start..start + p.len()], &p, rule.case_sensitive) {
                hits.push((start, p.len()));
            }
        }
    }
    hits.sort();
    hits.dedup_by_key(|h| h.0);
    let hit = match rule.occurrence {
        Occurrence::Last => hits.last(),
        Occurrence::Nth(n) => n.checked_sub(1).and_then(|i| hits.get(i)),
    };
    match hit {
        Some(&(start, len)) => Parts {
            name: chars[..start].iter().collect(),
            sep: chars[start..start + len].iter().collect(),
            ext: chars[start + len..].iter().collect(),
        },
        None => whole(),
    }
}

fn matches_at(text: &[char], pattern: &[char], case_sensitive: bool) -> bool {
    text.iter().zip(pattern).all(|(t, p)| *p == '?' || if case_sensitive { t == p } else { t.to_lowercase().eq(p.to_lowercase()) })
}

impl Parts {
    pub fn part(&self, target: Target) -> String {
        match target {
            Target::Name => self.name.clone(),
            Target::Extension => self.ext.clone(),
            Target::Whole => format!("{}{}{}", self.name, self.sep, self.ext),
        }
    }

    pub fn join(&self, target: Target, new: &str) -> String {
        match target {
            Target::Name => format!("{new}{}{}", self.sep, self.ext),
            Target::Extension => format!("{}{}{new}", self.name, self.sep),
            Target::Whole => new.to_string(),
        }
    }
}
