// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use crate::config::{lock_portable_marker, marker, set_locked_marker_line, Config, Marker, CONFIG_FILE as CONFIG, LINE_FIXED, PORTABLE_MARKER, PREFIX};
use crate::lang::t;
use crate::tf;
use anyhow::{anyhow, bail, Context, Result};
use chrono::{Local, NaiveDateTime};
use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::fs;
use std::io;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use windows_sys::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const DAY: Duration = Duration::from_secs(86_400);
const STAMP: &str = "%Y%m%d-%H%M%S";

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Interval {
    #[default]
    EveryStart,
    Daily,
    Weekly,
}

pub fn backup_dir(home: &Path) -> PathBuf {
    home.join("backup")
}

pub fn backup_now(home: &Path) -> Result<PathBuf> {
    backup_at(home, Local::now().naive_local())
}

fn backup_at(home: &Path, at: NaiveDateTime) -> Result<PathBuf> {
    let src = home.join(CONFIG);
    if !src.is_file() {
        bail!(t("Es gibt noch keine Einstellungen zum Sichern.", "There are no settings to back up yet."));
    }
    let dir = backup_dir(home);
    let stamp = at.format(STAMP).to_string();
    let mut dest = dir.join(format!("{PREFIX}{stamp}.json"));
    let mut n = 2;
    while dest.exists() {
        dest = dir.join(format!("{PREFIX}{stamp}-{n}.json"));
        n += 1;
    }
    fs::create_dir_all(&dir)
        .and_then(|_| fs::copy(&src, &dest))
        .with_context(|| tf!("Sicherung nach {} fehlgeschlagen", "Backup to {} failed", dest.display()))?;
    Ok(dest)
}

pub fn due(home: &Path, interval: Interval, now: SystemTime) -> bool {
    if !home.join(CONFIG).is_file() {
        return false;
    }
    let days = match interval {
        Interval::EveryStart => return true,
        Interval::Daily => 1,
        Interval::Weekly => 7,
    };
    let today = chrono::DateTime::<Local>::from(now).date_naive();
    match backups(home).first() {
        None => true,
        Some(b) => (today - b.time.date()).num_days() >= days,
    }
}

/// 0 means no limit; the newest backup always stays.
pub fn prune(home: &Path, keep_days: u32, max_count: u32) -> io::Result<usize> {
    prune_at(home, keep_days, max_count, SystemTime::now())
}

fn prune_at(home: &Path, keep_days: u32, max_count: u32, now: SystemTime) -> io::Result<usize> {
    let mut removed = 0;
    for (i, b) in backups(home).iter().enumerate().skip(1) {
        let too_many = max_count > 0 && i >= max_count as usize;
        let too_old = keep_days > 0 && now.duration_since(to_system(b.time)).is_ok_and(|age| age > DAY * keep_days);
        if too_many || too_old {
            fs::remove_file(&b.path)?;
            removed += 1;
        }
    }
    Ok(removed)
}

/// A running program must load the settings again afterwards, or its next save overwrites the restored file.
pub fn restore(home: &Path, file: &Path) -> Result<()> {
    let bytes = fs::read(file).with_context(|| tf!("{} ist nicht lesbar", "Cannot read {}", file.display()))?;
    if !valid_config(&bytes) {
        bail!(tf!(
            "{} enthält keine Einstellungen von brename.",
            "{} does not contain brename settings.",
            file.display()
        ));
    }
    if home.join(CONFIG).is_file() {
        backup_now(home)?;
    }
    crate::config::write_settings(home, &bytes)
        .context(t("Einstellungen nicht wiederhergestellt", "Settings not restored"))?;
    crate::diag::debug!("settings restored from a backup of {} bytes", bytes.len());
    Ok(())
}

/// Any JSON object would read as `Config` alone, since all its fields have defaults.
fn valid_config(bytes: &[u8]) -> bool {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let Ok(serde_json::Value::Object(obj)) = serde_json::from_slice(bytes) else {
        return false;
    };
    let Ok(serde_json::Value::Object(known)) = serde_json::to_value(Config::default()) else {
        return false;
    };
    !obj.is_empty() && obj.keys().all(|k| known.contains_key(k)) && Config::parse(bytes).is_some()
}

struct Backup {
    time: NaiveDateTime,
    /// 0 for the first backup of a second, then 2, 3, ...
    n: u32,
    path: PathBuf,
}

fn backups(home: &Path) -> Vec<Backup> {
    let Ok(dir) = fs::read_dir(backup_dir(home)) else {
        return vec![];
    };
    let mut list: Vec<Backup> = dir
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| {
            let (time, n) = parse_name(&e.file_name())?;
            Some(Backup { time, n, path: e.path() })
        })
        .collect();
    list.sort_by_key(|b| std::cmp::Reverse((b.time, b.n)));
    list
}

fn parse_name(name: &std::ffi::OsStr) -> Option<(NaiveDateTime, u32)> {
    let rest = name.to_str()?.strip_prefix(PREFIX)?.strip_suffix(".json")?;
    let (stamp, tail) = (rest.get(..15)?, rest.get(15..)?);
    let n = if tail.is_empty() { 0 } else { tail.strip_prefix('-')?.parse().ok()? };
    Some((NaiveDateTime::parse_from_str(stamp, STAMP).ok()?, n))
}

/// A time skipped by daylight saving counts as UTC.
fn to_system(t: NaiveDateTime) -> SystemTime {
    match t.and_local_timezone(Local).earliest() {
        Some(local) => local.into(),
        None => t.and_utc().into(),
    }
}

/// Must follow the rules of `config::home()`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Location {
    Portable(PathBuf),
    AppData(PathBuf),
    /// Set by `BRENAME_HOME`.
    Forced(PathBuf),
}

impl Location {
    pub fn path(&self) -> &Path {
        match self {
            Location::Portable(p) | Location::AppData(p) | Location::Forced(p) => p,
        }
    }
}

/// Shared with other programs: only files with the `brename-` prefix belong to brename.
pub const DATA_DIRS: [&str; 3] = ["logs", "backup", "dumps"];

pub fn location() -> Location {
    let exe = std::env::current_exe().ok();
    locate(std::env::var_os("BRENAME_HOME"), exe.as_deref().and_then(Path::parent), crate::config::local_appdata())
        .unwrap_or_else(|| crate::config::exit_without_data_folder())
}

fn locate(forced: Option<OsString>, program: Option<&Path>, appdata: Option<PathBuf>) -> Option<Location> {
    if let Some(h) = forced.filter(|h| !h.is_empty()) {
        return crate::config::forced_dir(&h, program).map(Location::Forced);
    }
    if let Some(dir) = program.filter(|d| marker(d) == Marker::Portable) {
        return Some(Location::Portable(dir.to_path_buf()));
    }
    appdata.map(|dir| Location::AppData(dir.join("brename")))
}

fn appdata_home() -> Result<PathBuf> {
    Ok(crate::config::local_appdata().ok_or_else(|| anyhow!(crate::config::no_appdata()))?.join("brename"))
}

/// The program must restart right afterwards, before it writes more to the old folder.
pub fn move_data(to_portable: bool, replace: bool) -> Result<PathBuf> {
    if let Location::Forced(p) = location() {
        bail!(tf!(
            "Der Datenordner ist über BRENAME_HOME fest eingestellt ({}) und lässt sich nicht verschieben.",
            "The data folder is set by BRENAME_HOME ({}) and cannot be moved.",
            p.display()
        ));
    }
    let exe = std::env::current_exe().context(t("Programmordner nicht gefunden", "Program folder not found"))?;
    let program = exe.parent().ok_or_else(|| anyhow!(t("Programmordner nicht gefunden", "Program folder not found")))?;
    move_between(program, &appdata_home()?, to_portable, replace)
}

fn move_unoccupied(from: &Path, to: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::MoveFileExW;
    let wide = |p: &Path| p.as_os_str().encode_wide().chain(Some(0)).collect::<Vec<_>>();
    if unsafe { MoveFileExW(wide(from).as_ptr(), wide(to).as_ptr(), 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn install_staged(program: &Path, expected: Marker, from: &Path, to: &Path, to_portable: bool, items: Vec<PathBuf>, retired: Vec<PathBuf>) -> Result<()> {
    fs::create_dir_all(to)?;
    let base = to.join("brename-migration");
    fs::create_dir_all(&base)?;
    let stamp = Local::now().format(STAMP).to_string();
    let mut n = 1;
    let work = loop {
        let dir = base.join(format!("{stamp}-{n}"));
        match fs::create_dir(&dir) {
            Ok(()) => break dir,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => n += 1,
            Err(e) => return Err(e.into()),
        }
    };
    let stage = work.join("new");
    let mut saved: Vec<(PathBuf, PathBuf)> = vec![];
    let mut installed: Vec<(PathBuf, PathBuf)> = vec![];
    let mut marker_lock = None;
    let result = (|| -> Result<()> {
        for item in &items {
            let staged = stage.join(item.strip_prefix(from)?);
            fs::create_dir_all(staged.parent().unwrap())?;
            fs::copy(item, &staged)?;
        }
        for item in &retired {
            if fs::metadata(item)?.permissions().readonly() {
                return Err(io::Error::new(io::ErrorKind::PermissionDenied, tf!("Schreibgeschützte Datei am Ziel: {}", "Read-only target: {}", item.display())).into());
            }
        }
        let lock = marker_lock.insert(lock_portable_marker(program)?);
        if marker(program) != expected {
            bail!(t("Der Speicherort hat sich geändert. Bitte brename neu starten.", "The data location has changed. Restart brename."));
        }
        for item in retired {
            let dest = work.join(item.strip_prefix(to)?);
            fs::create_dir_all(dest.parent().unwrap())?;
            move_unoccupied(&item, &dest)?;
            saved.push((item, dest));
        }
        for item in &items {
            let rel = item.strip_prefix(from)?;
            let staged = stage.join(rel);
            let dest = to.join(rel);
            fs::create_dir_all(dest.parent().unwrap())?;
            move_unoccupied(&staged, &dest)?;
            installed.push((dest, staged));
        }
        set_locked_marker_line(lock, (!to_portable).then_some(LINE_FIXED))?;
        Ok(())
    })();
    if let Err(error) = result {
        let mut rollback_failed = false;
        for (dest, staged) in installed.iter().rev() {
            if move_unoccupied(dest, staged).is_err() { rollback_failed = true; }
        }
        for (original, backup) in saved.iter().rev() {
            if move_unoccupied(backup, original).is_err() { rollback_failed = true; }
        }
        drop(marker_lock);
        if rollback_failed {
            return Err(error).context(tf!("Rücknahme unvollständig. Gesicherte Daten: {}", "Rollback incomplete. Saved data: {}", work.display()));
        }
        if installed.is_empty() {
            let _ = fs::remove_dir_all(&work);
        } else {
            return Err(error).context(tf!("Zieldaten wiederhergestellt. Zurückgenommene Dateien: {}", "Target data restored. Rolled-back files: {}", stage.display()));
        }
        return Err(crate::guard::explain(error.context(tf!("Kopieren nach {} fehlgeschlagen", "Copying to {} failed", to.display())), to));
    }
    drop(marker_lock);
    let _ = fs::remove_dir_all(&stage);
    if saved.is_empty() { let _ = fs::remove_dir(&work); }
    Ok(())
}

fn move_between(program: &Path, appdata: &Path, to_portable: bool, replace: bool) -> Result<PathBuf> {
    // A pending takeover (brename-moving) still has its data in the program folder.
    let m = marker(program);
    let already = if to_portable { m == Marker::Portable } else { matches!(m, Marker::None | Marker::Fixed) };
    if already {
        bail!(if to_portable {
            t("Die Daten liegen schon im Programmordner.", "The data is already in the program folder.")
        } else {
            t("Die Daten liegen schon in AppData.", "The data is already in AppData.")
        });
    }
    move_from(program, appdata, m, to_portable, replace)
}

fn move_from(program: &Path, appdata: &Path, expected: Marker, to_portable: bool, replace: bool) -> Result<PathBuf> {
    let (from, to) = if to_portable { (appdata, program) } else { (program, appdata) };
    if to.join(CONFIG).exists() && !replace {
        bail!(tf!(
            "In {} liegen bereits Einstellungen. Bitte den Speicherortwechsel erneut öffnen und eine Auswahl treffen.",
            "{} already holds settings. Please reopen the data location switch and select an action.",
            to.display()
        ));
    }

    if replace { settings_at(to)?; }
    let mut items = Vec::new();
    for dir in DATA_DIRS { items.extend(own_files(&from.join(dir))?); }
    if from.join(CONFIG).is_file() { items.push(from.join(CONFIG)); }
    let retired = items.iter().map(|item| to.join(item.strip_prefix(from).unwrap())).filter(|p| p.exists()).collect::<Vec<_>>();
    crate::diag::debug!("moving the data: portable {to_portable}, {} files, {} replaced at the target", items.len(), retired.len());
    install_staged(program, expected, from, to, to_portable, items, retired)?;
    crate::release_ui::carry_check(from, to);
    Ok(from.to_path_buf())
}

/// The process must stop writing and restart afterwards.
pub fn reuse_data(to_portable: bool) -> Result<()> {
    let target = switch_target(to_portable)?;
    let exe = std::env::current_exe()?;
    let program = exe.parent().ok_or_else(|| anyhow!(t("Programmordner nicht gefunden", "Program folder not found")))?;
    reuse_between(program, &target, to_portable)
}

fn reuse_between(program: &Path, target: &Path, to_portable: bool) -> Result<()> {
    if !settings_at(target)? {
        bail!(t("Am Ziel fehlen gültige Einstellungen.", "The target has no valid settings."));
    }
    let lock = lock_portable_marker(program)?;
    if (marker(program) == Marker::Portable) == to_portable {
        bail!(t("Der Speicherort hat sich geändert. Bitte brename neu starten.", "The data location has changed. Restart brename."));
    }
    set_locked_marker_line(&lock, (!to_portable).then_some(LINE_FIXED))?;
    Ok(())
}

pub fn switch_target(to_portable: bool) -> Result<PathBuf> {
    if matches!(location(), Location::Forced(_)) {
        bail!(t("Der Datenordner ist fest vorgegeben.", "The data folder is fixed."));
    }
    if to_portable {
        let exe = std::env::current_exe()?;
        Ok(exe.parent().ok_or_else(|| anyhow!(t("Programmordner nicht gefunden", "Program folder not found")))?.to_path_buf())
    } else {
        appdata_home()
    }
}

pub fn settings_at(dir: &Path) -> Result<bool> {
    let file = dir.join(CONFIG);
    match fs::read(&file) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Ok(bytes) if valid_config(&bytes) => Ok(true),
        _ => bail!(tf!("Die Einstellungen in {} sind ungültig oder nicht lesbar. Es wurde nichts überschrieben.", "The settings in {} are invalid or unreadable. Nothing was overwritten.", file.display())),
    }
}

fn plain_file(path: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_file() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(io::Error::other(tf!("{} ist keine normale Datei.", "{} is not a regular file.", path.display())));
    }
    Ok(())
}

fn hold_directory(path: &Path) -> io::Result<fs::File> {
    let lock = fs::OpenOptions::new().access_mode(FILE_READ_ATTRIBUTES).share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT).open(path)?;
    let meta = lock.metadata()?;
    if !meta.is_dir() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(io::Error::other(tf!("{} ist kein normaler Ordner.", "{} is not a regular folder.", path.display())));
    }
    Ok(lock)
}

fn own_files(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let _lock = match hold_directory(dir) {
        Ok(lock) => lock,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut files = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        if !name.as_encoded_bytes().get(..PREFIX.len()).is_some_and(|p| p.eq_ignore_ascii_case(PREFIX.as_bytes())) { continue; }
        let Some(name) = name.to_str() else {
            return Err(io::Error::other(tf!("{} hat einen ungültigen Dateinamen.", "{} has an invalid file name.", entry.path().display())));
        };
        if entry.file_type()?.is_dir() { continue; }
        if crate::recovery::is_record(name) {
            return Err(pending_recovery(&entry.path()));
        }
        let path = entry.path();
        plain_file(&path)?;
        files.push(path);
    }
    Ok(files)
}

fn pending_recovery(path: &Path) -> io::Error {
    io::Error::other(tf!("Zuerst den Ordner in brename öffnen und das Wiederherstellungsprotokoll {} prüfen.",
        "Open the folder in brename and review the recovery file {} first.", path.display()))
}

pub fn take_over_pending() -> Option<PathBuf> {
    if matches!(location(), Location::Forced(_)) {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    let program = exe.parent()?;
    (marker(program) == Marker::Moving).then(|| program.to_path_buf())
}

pub fn take_over(accept: bool) -> Result<()> {
    let Some(program) = take_over_pending() else { return Ok(()) };
    take_over_in(&program, &appdata_home()?, accept)
}

fn take_over_in(program: &Path, appdata: &Path, accept: bool) -> Result<()> {
    if accept {
        let mut has_data = program.join(CONFIG).try_exists()?;
        for dir in DATA_DIRS {
            if has_data { break; }
            has_data = !own_files(&program.join(dir))?.is_empty();
        }
        if has_data {
            settings_at(program)?;
            move_from(program, appdata, Marker::Moving, false, true)?;
            return Ok(());
        }
    }
    let lock = lock_portable_marker(program)?;
    if marker(program) != Marker::Moving { return Ok(()); }
    set_locked_marker_line(&lock, Some(LINE_FIXED)).context(tf!("{} nicht geändert", "{} not changed", program.join(PORTABLE_MARKER).display()))
}

pub fn has_portable_data(program: &Path) -> bool {
    program.join(CONFIG).is_file()
}

fn old_data(old: &Path) -> Result<Vec<PathBuf>> {
    if let Some(record) = crate::recovery::records_in(old)?.first() {
        return Err(pending_recovery(record).into());
    }
    let mut files = Vec::new();
    for name in DATA_DIRS {
        let dir = old.join(name);
        files.extend(own_files(&dir).with_context(|| dir.display().to_string())?);
    }
    let stamp = old.join("brename-update.dat");
    match plain_file(&stamp) {
        Ok(()) => files.push(stamp),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error).with_context(|| stamp.display().to_string()),
    }
    Ok(files)
}

pub fn remove_old_data(old: &Path, active: &Path) -> Result<()> {
    let current = location();
    let expected = switch_target(matches!(current, Location::AppData(_)))?;
    if old != expected || current.path() != active || !old.is_absolute() {
        bail!(t("Der Speicherort hat sich geändert. Bitte die Ordner erneut prüfen.", "The data location has changed. Check the folders again."));
    }
    recycle_previous(old, active)
}

fn recycle_previous(old: &Path, active: &Path) -> Result<()> {
    let mut locks = Vec::new();
    for root in [old, active] {
        locks.push(hold_directory(root).with_context(|| root.display().to_string())?);
        for name in DATA_DIRS {
            let dir = root.join(name);
            match hold_directory(&dir) {
                Ok(lock) => locks.push(lock),
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e).with_context(|| dir.display().to_string()),
            }
        }
        plain_file(&root.join(CONFIG)).with_context(|| root.join(CONFIG).display().to_string())?;
    }
    if fs::canonicalize(old)?.to_string_lossy().to_lowercase() == fs::canonicalize(active)?.to_string_lossy().to_lowercase() {
        bail!(t("Diesen Datenordner verwendet brename gerade.", "brename is using this data folder."));
    }

    let config = old.join(CONFIG);
    let config_lock = fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(&config).with_context(|| config.display().to_string())?;
    plain_file(&config)?;
    let items = old_data(old)?;
    let total = items.len() + 1;
    let last = windows_recycle::prepare(&config).map_err(|e| recycle_error(old, total, 0, e))?;
    windows_recycle::delete_all(&items).map_err(|e| recycle_error(old, total, 0, e))?;
    let remaining = old_data(old).and_then(|files| match files.first() {
        Some(file) => Err(anyhow!(tf!("{} ist noch vorhanden.", "{} is still present.", file.display()))),
        None => plain_file(&config).map_err(Into::into),
    });
    remaining.with_context(|| retry_message(items.len(), total))?;
    drop(config_lock);
    last.recycle().map_err(|e| recycle_error(old, total, items.len(), e))
}

fn retry_message(done: usize, total: usize) -> String {
    if total == 1 {
        return t("Datei nicht in den Papierkorb verschoben", "File not moved to the Recycle Bin").into();
    }
    tf!("{} von {} Dateien im Papierkorb. Vor dem nächsten Versuch prüfen",
        "{} of {} files moved to the Recycle Bin. Check before trying again", done, total)
}

fn recycle_error(old: &Path, total: usize, previous: usize, e: windows_recycle::Error) -> anyhow::Error {
    crate::diag::error!("recycle bin {}: {e:?}", old.display());
    use windows_sys::Win32::UI::Shell::*;
    let mut reason = if e.win32_error() == Some(windows_sys::Win32::Foundation::ERROR_FILE_INVALID as i32) {
        anyhow!(t("Die Datei lässt sich nicht mehr eindeutig zuordnen.", "The file can no longer be identified reliably."))
    } else if let Some(code) = e.win32_error() {
        anyhow::Error::from(io::Error::from_raw_os_error(code))
    } else {
        let message = match e.code() {
            COPYENGINE_E_SHARING_VIOLATION_SRC | COPYENGINE_E_SHARING_VIOLATION_DEST => crate::failure::reason(32).unwrap(),
            COPYENGINE_E_ACCESS_DENIED_SRC | COPYENGINE_E_ACCESS_DENIED_DEST | COPYENGINE_E_ACCESSDENIED_READONLY => crate::failure::reason(5).unwrap(),
            COPYENGINE_E_RECYCLE_PATH_TOO_LONG | COPYENGINE_E_PATH_TOO_DEEP_SRC => crate::failure::reason(206).unwrap(),
            COPYENGINE_E_RECYCLE_BIN_NOT_FOUND => t("Hier gibt es keinen Papierkorb.", "No Recycle Bin is available here."),
            COPYENGINE_E_RECYCLE_SIZE_TOO_BIG => t("Die Datei ist für den Papierkorb zu groß.", "The file is too large for the Recycle Bin."),
            COPYENGINE_E_CANCELLED => t("Der Vorgang wurde abgebrochen.", "The operation was canceled."),
            _ => t("Windows konnte die Datei nicht in den Papierkorb verschieben.", "Windows could not move the file to the Recycle Bin."),
        };
        anyhow!("{message} (0x{:08X})", e.code() as u32)
    };
    if let Some(path) = e.path() {
        reason = reason.context(path.strip_prefix(old).unwrap_or(path).display().to_string().replace('/', r"\"));
    }
    reason.context(retry_message(previous + e.completed.len(), total))
}
