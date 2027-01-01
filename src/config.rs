// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

//! Settings in `BRENAME_HOME` when set, otherwise in the program folder in portable mode or in
//! `%LOCALAPPDATA%\brename`. The app's own lines in `portable.dat` select the mode.

use crate::check::Restrictions;
use crate::files::Listing;
use crate::rules::Rules;
use crate::sort::SortRule;
use crate::split::{SplitRule, Target};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::os::windows::ffi::OsStringExt;
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    #[serde(skip)]
    readonly: bool,
    #[serde(skip)]
    load_error: Option<String>,
    #[serde(skip)]
    save_dir: Option<PathBuf>,
    /// "" = as Windows, "light", "dark".
    pub theme: String,
    /// "" = as Windows, "de", "en".
    pub language: String,
    pub window: Window,
    /// "both", "standard", "extended" or "none" per function; missing keys take the factory value.
    pub view: BTreeMap<String, String>,
    pub logs: Logs,
    pub updates: Updates,
    pub backup: Backup,
    pub profiles: Vec<Profile>,
    /// The rules at the last exit.
    pub last: Option<Saved>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Profile {
    pub name: String,
    pub view: BTreeMap<String, String>,
    pub order: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Backup {
    pub on: bool,
    pub interval: crate::backup::Interval,
    /// 0 = no limit.
    pub keep_days: u32,
    /// 0 = no limit.
    pub max_count: u32,
}

impl Default for Backup {
    fn default() -> Self {
        Self { on: true, interval: crate::backup::Interval::EveryStart, keep_days: 14, max_count: 30 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Window {
    /// x, y, inner width and height in points, taken while neither minimized nor maximized;
    /// None centres the window.
    pub rect: Option<[f32; 4]>,
    pub maximized: bool,
    pub always_on_top: bool,
    pub confirm_exit: bool,
    pub menu_bar: bool,
    /// "standard", "extended" or "last".
    pub start_view: String,
    /// The view at the last exit.
    pub extended: bool,
    pub keep_values: bool,
    /// Files with only the "hidden" attribute.
    pub show_hidden: bool,
    /// Attribute "system", usually together with "hidden".
    pub show_system: bool,
    pub never_exts: String,
    pub file_icons: bool,
    /// In points.
    pub list_size: f32,
    pub list_mono: bool,
    pub folded: Vec<String>,
    /// "list" is the row with Start; empty = default order.
    pub order: Vec<String>,
    pub done_note: bool,
    pub old_data: String,
    pub length_column: bool,
    pub date_column: bool,
    pub weekday_column: bool,
    pub size_column: bool,
    pub type_column: bool,
    pub folder_column: bool,
    /// Empty = default order.
    pub column_order: Vec<String>,
}

impl Default for Window {
    fn default() -> Self {
        Window {
            rect: None,
            maximized: false,
            always_on_top: false,
            confirm_exit: false,
            menu_bar: true,
            start_view: "standard".into(),
            extended: false,
            keep_values: true,
            show_hidden: false,
            show_system: false,
            never_exts: "lnk, url".into(),
            file_icons: true,
            list_size: 13.5,
            list_mono: false,
            folded: Vec::new(),
            order: Vec::new(),
            done_note: true,
            old_data: String::new(),
            length_column: true,
            date_column: false,
            weekday_column: false,
            size_column: false,
            type_column: false,
            folder_column: true,
            column_order: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Updates {
    pub auto: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Logs {
    pub renames: bool,
    /// 0 = unlimited.
    pub keep_days: u32,
    pub level: crate::diag::Level,
    pub max_mb: u32,
    pub dumps_keep_days: u32,
}

impl Default for Logs {
    fn default() -> Self {
        Logs { renames: true, keep_days: 30, level: crate::diag::Level::Off, max_mb: 1, dumps_keep_days: 30 }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub folder: PathBuf,
    pub listing: Listing,
    pub subfolders: bool,
    pub levels: usize,
    pub hide_name: String,
    pub hide_ext: String,
    pub split: SplitRule,
    pub target: Option<Target>,
    pub rules: Rules,
    pub sort: SortRule,
    pub restrictions: Restrictions,
    pub check: bool,
    pub skip_problems: bool,
    pub instant: bool,
    /// "both", "old" or "new".
    pub columns: String,
}

/// Other programs in the same folder share it, each with its own lines; an empty file means
/// all portable.
pub const PORTABLE_MARKER: &str = "portable.dat";

/// Written after the data moved to `%LOCALAPPDATA%`.
pub const LINE_FIXED: &str = "brename-fixed";

/// Added by the installer to a former portable copy: the data in the program folder still waits
/// for the takeover question (`backup::take_over`).
pub const LINE_MOVING: &str = "brename-moving";

pub const CONFIG_FILE: &str = "brename.json";

/// Cleaning up and moving touch only files with this prefix in the shared folders.
pub const PREFIX: &str = "brename-";

pub fn is_own_file(name: &str) -> bool {
    name.get(..PREFIX.len()).is_some_and(|p| p.eq_ignore_ascii_case(PREFIX))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Marker {
    /// No marker: installed.
    None,
    /// A marker without a line of brename.
    Portable,
    /// A line [`LINE_FIXED`]: installed.
    Fixed,
    /// A line [`LINE_MOVING`]: installed, the takeover still pending.
    Moving,
}

fn is_line(line: &[u8], own: &str) -> bool {
    line.eq_ignore_ascii_case(own.as_bytes())
}

/// Whole lines, case ignored; an unreadable marker counts as portable.
pub fn marker(dir: &Path) -> Marker {
    let path = dir.join(PORTABLE_MARKER);
    if !path.is_file() {
        return Marker::None;
    }
    let bytes = fs::read(&path).unwrap_or_default();
    let lines: Vec<_> = crate::portable_marker::lines(&bytes).collect();
    if lines.iter().any(|l| is_line(l, LINE_MOVING)) {
        Marker::Moving
    } else if lines.iter().any(|l| is_line(l, LINE_FIXED)) {
        Marker::Fixed
    } else {
        Marker::Portable
    }
}

pub(crate) struct MarkerLock<'a> {
    dir: &'a Path,
    _file: fs::File,
}

pub(crate) fn lock_portable_marker(dir: &Path) -> std::io::Result<MarkerLock<'_>> {
    let file = crate::portable_marker::lock_file(&dir.join("portable.dat.lock"))?;
    Ok(MarkerLock { dir, _file: file })
}

pub(crate) fn set_locked_marker_line(lock: &MarkerLock<'_>, line: Option<&str>) -> std::io::Result<()> {
    let path = lock.dir.join(PORTABLE_MARKER);
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(e),
    };
    let own = |l: &[u8]| is_line(l, LINE_FIXED) || is_line(l, LINE_MOVING);
    crate::atomic_file::write(&path, &crate::portable_marker::replace(&bytes, own, line))
}

pub fn home() -> PathBuf {
    let exe = std::env::current_exe().ok();
    data_dir(std::env::var_os("BRENAME_HOME"), exe.as_deref().and_then(Path::parent), local_appdata()).unwrap_or_else(|| exit_without_data_folder())
}

pub(crate) fn exit_without_data_folder() -> ! {
    crate::lang::apply("");
    crate::installer_window::on_close(|| std::process::exit(1));
    rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error)
        .set_title("brename")
        .set_description(format!("{}\n\n{}", no_appdata(), crate::lang::t("Bitte neu bei Windows anmelden und brename dann noch einmal starten.", "Sign in to Windows again, then restart brename.")))
        .show();
    std::process::exit(1);
}

pub(crate) fn no_appdata() -> &'static str {
    crate::lang::t("Der Ordner für die Einstellungen wurde nicht gefunden.", "The settings folder was not found.")
}

pub(crate) fn known_folder(id: &windows_sys::core::GUID) -> Option<PathBuf> {
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::SHGetKnownFolderPath;
    let mut buffer = std::ptr::null_mut();
    let status = unsafe { SHGetKnownFolderPath(id, 0, std::ptr::null_mut(), &mut buffer) };
    let path = (status >= 0 && !buffer.is_null()).then(|| {
        // SAFETY: on success the shell returns a null-terminated string.
        let len = (0..).take_while(|&i| unsafe { *buffer.add(i) } != 0).count();
        PathBuf::from(OsString::from_wide(unsafe { std::slice::from_raw_parts(buffer, len) }))
    });
    // SAFETY: the shell allocates the string with the COM allocator, also on failure; null is allowed.
    unsafe { CoTaskMemFree(buffer.cast()) };
    path
}

pub(crate) fn local_appdata() -> Option<PathBuf> {
    static KNOWN: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    absolute_or(std::env::var_os("LOCALAPPDATA"), || KNOWN.get_or_init(|| known_folder(&windows_sys::Win32::UI::Shell::FOLDERID_LocalAppData)).clone())
}

fn absolute_or(variable: Option<OsString>, known: impl FnOnce() -> Option<PathBuf>) -> Option<PathBuf> {
    variable.map(PathBuf::from).filter(|p| p.is_absolute()).or_else(known).filter(|p| p.is_absolute())
}

pub(crate) fn forced_dir(forced: &std::ffi::OsStr, program: Option<&Path>) -> Option<PathBuf> {
    let path = Path::new(forced);
    let mut parts = path.components();
    let full = match parts.next() {
        Some(Component::Prefix(drive)) if !path.has_root() => Path::new(drive.as_os_str()).join(r"\").join(parts),
        _ => program.map_or_else(|| path.to_path_buf(), |dir| dir.join(path)),
    };
    full.is_absolute().then_some(full)
}

fn data_dir(forced: Option<OsString>, program: Option<&Path>, appdata: Option<PathBuf>) -> Option<PathBuf> {
    if let Some(h) = forced.filter(|h| !h.is_empty()) {
        return forced_dir(&h, program);
    }
    if let Some(dir) = program.filter(|d| marker(d) == Marker::Portable) {
        return Some(dir.to_path_buf());
    }
    appdata.map(|dir| dir.join("brename"))
}

impl Config {
    pub fn load() -> Self {
        let dir = home();
        let path = dir.join(CONFIG_FILE);
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Self { save_dir: Some(dir), ..Self::default() },
            Err(e) => return Self { save_dir: Some(dir), load_error: Some(format!("{}\n{}", path.display(), crate::failure::text(&e))), ..Self::default() },
        };
        let mut cfg = match Self::parse(&bytes) {
            Some(cfg) => cfg,
            None => {
                // Keep an unreadable file instead of overwriting it with the defaults on the next save.
                let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
                match archive_unreadable(&path, &dir.join(format!("{PREFIX}unreadable-{stamp}.json"))) {
                    Ok(()) => Self::default(),
                    Err(e) => Self { load_error: Some(format!("{}\n{}", path.display(), crate::failure::text(&e))), ..Self::default() },
                }
            }
        };
        cfg.save_dir = Some(dir);
        cfg
    }

    /// A UTF-8 BOM (as PowerShell writes it) is allowed.
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        let cfg: Self = serde_json::from_slice(bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes)).ok()?;
        if let Some(saved) = &cfg.last {
            let r = &saved.rules;
            // Imported values must obey the same bounds as the numeric UI controls.
            if !(-255..=255).contains(&r.insert.pos) || r.existing.width > 20
                || !(-999_999_999..=999_999_999).contains(&r.number.start)
                || !(-999_999..=999_999).contains(&r.number.step)
                || !(-999_999..=999_999).contains(&r.existing.value) {
                return None;
            }
        }
        Some(cfg)
    }

    pub fn load_error(&self) -> Option<&str> {
        self.load_error.as_deref()
    }

    pub fn data_folder(&self) -> PathBuf {
        self.save_dir.clone().unwrap_or_else(home)
    }

    pub fn save(&self) -> std::io::Result<()> {
        if self.readonly { return Ok(()); }
        if let Some(error) = &self.load_error {
            return Err(std::io::Error::other(error.clone()));
        }
        write_settings(&self.data_folder(), &serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?)
    }

    pub fn set_readonly(&mut self) {
        self.readonly = true;
    }
}

pub(crate) fn write_settings(dir: &Path, bytes: &[u8]) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    crate::atomic_file::write(&dir.join(CONFIG_FILE), bytes)
}

fn archive_unreadable(path: &Path, archive: &Path) -> std::io::Result<()> {
    crate::apply::move_file(path, archive)
}

pub mod renames {
    use crate::placeholders::DateTime;
    use std::io::Write;
    use std::time::{Duration, SystemTime};

    pub fn dir() -> std::path::PathBuf {
        super::home().join("logs")
    }

    pub fn write(dir: &std::path::Path, what: &str, outcomes: &[crate::apply::Outcome]) -> Result<(), String> {
        if outcomes.iter().all(|out| out.done.is_empty() && out.stranded.is_empty()) {
            return Ok(());
        }
        let now = DateTime::local(SystemTime::now());
        let file = dir.join(format!("{}renames-{:04}-{:02}-{:02}.log", super::PREFIX, now.year, now.month, now.day));
        let append = || -> std::io::Result<()> {
            std::fs::create_dir_all(dir)?;
            let mut f = std::io::BufWriter::new(std::fs::OpenOptions::new().create(true).append(true).open(&file)?);
            let time = format!("{:02}:{:02}:{:02}", now.hour, now.minute, now.second);
            let incomplete = crate::lang::t("Rücknahme fehlgeschlagen", "Rollback failed");
            for out in outcomes {
                for j in &out.done {
                    writeln!(f, "{time}\t{what}\t{}\t{}", j.dir.join(&j.old).display(), j.dir.join(&j.new).display())?;
                }
                for (j, error) in &out.stranded {
                    writeln!(f, "{time}\t{incomplete}\t{}\t{}\t{}", j.dir.join(&j.old).display(), j.dir.join(&j.new).display(), crate::failure::short(error))?;
                }
            }
            f.flush()
        };
        append().map_err(|e| crate::tf!(
            "Das Umbenennungsprotokoll konnte nicht vollständig geschrieben werden.\n{} — {}",
            "The rename log could not be written in full.\n{} — {}",
            file.display(), crate::failure::short(&e)
        ))
    }

    /// 0 keeps all.
    pub fn clean(days: u32) {
        if days == 0 {
            return;
        }
        let limit = Duration::from_secs(days as u64 * 86_400);
        let Ok(read) = std::fs::read_dir(dir()) else { return };
        for e in read.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age > limit);
            if name.starts_with(&format!("{}renames-", super::PREFIX)) && name.ends_with(".log") && old {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}
