// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use crate::backup::DATA_DIRS;
use std::collections::HashMap;
use std::path::Path;

const NOTICES_FILE: &str = "brename-third-party-notices.txt";

#[derive(Clone, Debug, Default)]
pub struct Own {
    /// The program folder and the exe's name, lowercase.
    program: Option<(String, String)>,
    home: Option<String>,
}

fn beside_exe(name: &str) -> bool {
    matches!(name, crate::config::PORTABLE_MARKER | "portable.dat.lock" | "brename-portable.dat.tmp")
        || name == crate::gui::help::MANUAL_FILE
        || name == NOTICES_FILE
        || name.strip_prefix("unins").and_then(|r| r.strip_suffix(".exe").or_else(|| r.strip_suffix(".dat"))).is_some_and(|n| n.len() == 3 && n.bytes().all(|b| b.is_ascii_digit()))
}

fn key(p: &Path) -> Option<String> {
    std::fs::canonicalize(p).ok().map(|c| c.to_string_lossy().to_lowercase())
}

impl Own {
    pub fn current() -> Self {
        match std::env::current_exe() {
            Ok(exe) => Self::of(&exe, &crate::config::home()),
            Err(_) => Self::default(),
        }
    }

    pub fn of(exe: &Path, home: &Path) -> Self {
        let program = exe.parent().and_then(key).zip(exe.file_name().map(|n| n.to_string_lossy().to_lowercase()));
        Own { program, home: key(home) }
    }

    /// `dirs` keeps the resolved folders between calls.
    pub fn holds<'a>(&self, dir: &'a Path, name: &str, dirs: &mut HashMap<&'a Path, Option<String>>) -> bool {
        let name = name.to_lowercase();
        if crate::recovery::is_record(&name) { return true; }
        let program = self.program.as_ref().filter(|(_, exe)| name == *exe || beside_exe(&name));
        let config = self.home.as_ref().filter(|_| name.starts_with(crate::config::CONFIG_FILE) || crate::config::is_own_file(&name));
        let data = self.home.as_ref().filter(|_| crate::config::is_own_file(&name) && dir.components().any(|c| DATA_DIRS.iter().any(|d| c.as_os_str().eq_ignore_ascii_case(d))));
        if program.is_none() && config.is_none() && data.is_none() {
            return false;
        }
        let Some(dir) = dirs.entry(dir).or_insert_with(|| key(dir)).as_deref() else {
            return false;
        };
        program.is_some_and(|(p, _)| p == dir)
            || config.is_some_and(|h| h == dir)
            || data.is_some_and(|h| DATA_DIRS.iter().any(|d| dir.strip_prefix(h.as_str()).and_then(|r| r.strip_prefix('\\')).and_then(|r| r.strip_prefix(d)).is_some_and(|r| r.is_empty() || r.starts_with('\\'))))
    }
}
