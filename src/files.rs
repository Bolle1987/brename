// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Clone, Debug)]
pub struct Entry {
    pub id: crate::apply::FileId,
    pub dir: PathBuf,
    pub name: String,
    pub size: u64,
    pub modified: SystemTime,
    pub folder: usize,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Listing {
    /// `*` and `?`, several separated by `;`.
    pub mask: String,
    /// 0 lists the folder alone.
    pub depth: usize,
    /// Files and folders with only the "hidden" attribute.
    pub show_hidden: bool,
    /// Attribute "system", usually together with "hidden".
    pub show_system: bool,
    pub never_exts: String,
}

impl Default for Listing {
    fn default() -> Self {
        Listing { mask: "*.*".into(), depth: 0, show_hidden: false, show_system: false, never_exts: String::new() }
    }
}

const HIDDEN: u32 = 0x2;
const SYSTEM: u32 = 0x4;
const DIRECTORY: u32 = 0x10;
const REPARSE_POINT: u32 = 0x400;

pub(crate) fn scan_until(root: &Path, opts: &Listing, errors: &mut Vec<String>, records: &mut Vec<PathBuf>, cancelled: &dyn Fn() -> bool) -> std::io::Result<Vec<Entry>> {
    let mut out = Vec::new();
    let mut folders = vec![(root.to_path_buf(), 0usize)];
    let mut folder = 0;
    while folder < folders.len() {
        if cancelled() { return Err(std::io::ErrorKind::Interrupted.into()); }
        let (dir, level) = folders[folder].clone();
        let mut files = Vec::new();
        let mut read = match std::fs::read_dir(&dir) {
            Ok(r) => r,
            Err(e) if folder == 0 => return Err(e),
            Err(e) => {
                errors.push(format!("{} — {}", dir.display(), crate::failure::short(&e)));
                folder += 1;
                continue;
            }
        };
        loop {
            if cancelled() { return Err(std::io::ErrorKind::Interrupted.into()); }
            let Some(item) = read.next() else { break };
            let item = match item {
                Ok(item) => item,
                Err(e) => { errors.push(format!("{} — {}", dir.display(), crate::failure::short(&e))); continue; }
            };
            let meta = match item.metadata() {
                Ok(meta) => meta,
                Err(e) => { errors.push(format!("{} — {}", item.path().display(), crate::failure::short(&e))); continue; }
            };
            let attrs = meta.file_attributes();
            let raw_name = item.file_name();
            if attrs & DIRECTORY == 0 && raw_name.to_str().is_some_and(crate::recovery::is_record) {
                records.push(item.path());
                continue;
            }
            if (attrs & SYSTEM != 0 && !opts.show_system) || (attrs & (HIDDEN | SYSTEM) == HIDDEN && !opts.show_hidden) {
                continue;
            }
            let Ok(name) = raw_name.into_string() else {
                errors.push(crate::tf!("{} — ungültiger Dateiname", "{} — invalid file name", item.path().display()));
                continue;
            };
            // The attribute, not `is_dir()`, keeps directory reparse points out of the file list; they are
            // not followed.
            if meta.file_attributes() & DIRECTORY != 0 {
                if meta.file_attributes() & REPARSE_POINT == 0 && level < opts.depth {
                    folders.push((item.path(), level + 1));
                }
            } else if mask_matches(&opts.mask, &name) && !never_shown(&name, &opts.never_exts) {
                let id = match crate::identity::listing_id(&item.path(), cancelled) {
                    Err(e) if cancelled() => return Err(e),
                    Ok(id) => id,
                    Err(e) => { errors.push(format!("{} — {}", item.path().display(), crate::failure::short(&e))); continue; }
                };
                files.push(Entry { id, dir: dir.clone(), name, size: meta.len(), modified: meta.modified().unwrap_or(SystemTime::UNIX_EPOCH), folder });
            }
        }
        files.sort_by_cached_key(|e| e.name.to_lowercase());
        out.extend(files);
        folder += 1;
    }
    Ok(out)
}

/// Extensions separated by `|`, `,`, `;` or spaces, with or without a dot, case ignored. A name
/// without a dot (or only a leading one) has no extension.
pub fn never_shown(name: &str, list: &str) -> bool {
    let Some(ext) = name.rfind('.').filter(|&i| i > 0).map(|i| name[i + 1..].to_lowercase()) else { return false };
    list.split(['|', ',', ';', ' ']).map(|e| e.trim().trim_start_matches('.').to_lowercase()).any(|e| !e.is_empty() && e == ext)
}

/// An empty mask matches everything, and `*.*` also matches names without a dot.
pub fn mask_matches(mask: &str, name: &str) -> bool {
    let masks: Vec<&str> = mask.split(';').map(str::trim).filter(|m| !m.is_empty()).collect();
    if masks.is_empty() {
        return true;
    }
    let name: Vec<char> = name.to_lowercase().chars().collect();
    masks.iter().any(|m| *m == "*.*" || wildcard(&m.to_lowercase().chars().collect::<Vec<_>>(), &name))
}

fn wildcard(p: &[char], s: &[char]) -> bool {
    let (mut i, mut j) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while j < s.len() {
        match p.get(i) {
            Some('*') => {
                star = Some((i, j));
                i += 1;
            }
            Some('?') => {
                i += 1;
                j += 1;
            }
            Some(c) if *c == s[j] => {
                i += 1;
                j += 1;
            }
            _ => match star {
                Some((pi, sj)) => {
                    i = pi + 1;
                    j = sj + 1;
                    star = Some((pi, sj + 1));
                }
                None => return false,
            },
        }
    }
    p[i..].iter().all(|c| *c == '*')
}

/// `list` is separated by `|`; case is ignored.
pub fn contains_any(part: &str, list: &str) -> bool {
    let part = part.to_lowercase();
    list.split('|').map(str::trim).filter(|t| !t.is_empty()).any(|t| part.contains(&t.to_lowercase()))
}

