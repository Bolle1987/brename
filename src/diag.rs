// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use crate::lang::t;
use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use std::any::Any;
use std::backtrace::Backtrace;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, SystemTime};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    #[default]
    Off,
    Error,
    Info,
    Debug,
}

impl Level {
    fn tag(self) -> &'static str {
        match self {
            Level::Off => "",
            Level::Error => "ERROR",
            Level::Info => "INFO ",
            Level::Debug => "DEBUG",
        }
    }

    fn from_u8(v: u8) -> Self {
        match v {
            1 => Level::Error,
            2 => Level::Info,
            3 => Level::Debug,
            _ => Level::Off,
        }
    }
}

static LEVEL: AtomicU8 = AtomicU8::new(0);
static LOG: Mutex<Option<Log>> = Mutex::new(None);

struct Log {
    path: PathBuf,
    max_bytes: u64,
    file: Option<File>,
    size: u64,
}

impl Log {
    fn new(path: PathBuf, max_bytes: u64) -> Self {
        Self { path, max_bytes: max_bytes.max(1), file: None, size: 0 }
    }

    fn write(&mut self, line: &str) {
        let _ = self.try_write(line);
    }

    fn try_write(&mut self, line: &str) -> io::Result<()> {
        let len = line.len() as u64;
        if self.file.is_none() {
            self.open()?;
        }
        if self.size > 0 && self.size + len > self.max_bytes {
            self.file = None;
            // Replaces an older `.1`. If the rename fails, the log keeps growing instead of losing lines.
            let _ = fs::rename(&self.path, rotated(&self.path));
            self.open()?;
        }
        if let Some(f) = self.file.as_mut() {
            f.write_all(line.as_bytes())?;
            self.size += len;
        }
        Ok(())
    }

    fn open(&mut self) -> io::Result<()> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let f = OpenOptions::new().create(true).append(true).open(&self.path)?;
        self.size = f.metadata()?.len();
        self.file = Some(f);
        Ok(())
    }
}

fn lock() -> MutexGuard<'static, Option<Log>> {
    LOG.lock().unwrap_or_else(|e| e.into_inner())
}

fn rotated(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".1");
    PathBuf::from(name)
}

pub fn debug_log_path(logs: &Path) -> PathBuf {
    logs.join(format!("{}debug.log", crate::config::PREFIX))
}

/// May be called again when the settings change; nothing is created before the first line.
pub fn init(logs: &Path, level: Level, max_mb: u32) {
    setup(debug_log_path(logs), level, u64::from(max_mb.max(1)) * 1024 * 1024);
}

fn setup(path: PathBuf, level: Level, max_bytes: u64) {
    let mut log = lock();
    match log.as_mut() {
        Some(l) if l.path == path => l.max_bytes = max_bytes.max(1),
        _ => *log = Some(Log::new(path, max_bytes)),
    }
    LEVEL.store(level as u8, Ordering::Relaxed);
}

pub fn enabled(level: Level) -> bool {
    wanted(level, Level::from_u8(LEVEL.load(Ordering::Relaxed)))
}

fn wanted(level: Level, set: Level) -> bool {
    level != Level::Off && level <= set
}

pub fn log(level: Level, msg: &str) {
    if !enabled(level) {
        return;
    }
    let text = line(Local::now(), level, &without_profile(msg));
    if let Some(l) = lock().as_mut() {
        l.write(&text);
    }
}

fn hide_profile(text: &str, profile: &str) -> String {
    let profile = profile.trim_end_matches('\\');
    if Path::new(profile).file_name().is_none() {
        return text.into();
    }
    replace_folder(&replace_folder(text, &profile.replace('\\', r"\\")), profile)
}

fn replace_folder(text: &str, folder: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        match strip_folder(rest, folder) {
            Some(after) => {
                out.push_str("%USERPROFILE%");
                rest = after;
            }
            None => {
                out.push(c);
                rest = &rest[c.len_utf8()..];
            }
        }
    }
    out
}

fn strip_folder<'a>(text: &'a str, folder: &str) -> Option<&'a str> {
    let mut rest = text.chars();
    if !folder.chars().all(|f| rest.next().is_some_and(|c| c.to_lowercase().eq(f.to_lowercase()))) {
        return None;
    }
    let after = rest.as_str();
    (!after.trim_start_matches(['-', '_', '.']).starts_with(char::is_alphanumeric)).then_some(after)
}

fn without_profile(text: &str) -> String {
    std::env::var("USERPROFILE").map_or_else(|_| text.into(), |profile| hide_profile(text, &profile))
}

fn line(now: DateTime<Local>, level: Level, msg: &str) -> String {
    let msg = msg.trim_end().replace("\r\n", "\n").replace('\n', "\n    ");
    format!("{} {} {}\n", now.format("%Y-%m-%d %H:%M:%S%.3f"), level.tag(), msg)
}

#[doc(hidden)]
#[macro_export]
macro_rules! __diag_log {
    ($level:expr, $($arg:tt)+) => {
        if $crate::diag::enabled($level) {
            $crate::diag::log($level, &format!($($arg)+));
        }
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __diag_error {
    ($($arg:tt)+) => { $crate::__diag_log!($crate::diag::Level::Error, $($arg)+) };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __diag_info {
    ($($arg:tt)+) => { $crate::__diag_log!($crate::diag::Level::Info, $($arg)+) };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __diag_debug {
    ($($arg:tt)+) => { $crate::__diag_log!($crate::diag::Level::Debug, $($arg)+) };
}

pub use crate::{__diag_debug as debug, __diag_error as error, __diag_info as info};

pub fn install_panic_hook(dumps: &Path) {
    let dumps = dumps.to_path_buf();
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let message = payload_text(info.payload());
        let location = info.location().map(|l| l.to_string()).unwrap_or_default();
        let thread = std::thread::current();
        let name = thread.name().unwrap_or("?");
        let backtrace = Backtrace::force_capture().to_string();
        let report = match write_dump(&dumps, Local::now(), name, &message, &location, &backtrace) {
            Ok(path) => path.display().to_string(),
            Err(e) => e.to_string(),
        };
        log(Level::Error, &format!("panic in thread {name} at {location}: {message} [{report}]"));
        previous(info);
    }));
}

fn payload_text(payload: &(dyn Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        s.to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "?".into()
    }
}

fn dump_name(now: DateTime<Local>, n: u32) -> String {
    let stamp = now.format("%Y%m%d-%H%M%S");
    if n <= 1 {
        format!("{}crash-{stamp}.txt", crate::config::PREFIX)
    } else {
        format!("{}crash-{stamp}-{n}.txt", crate::config::PREFIX)
    }
}

fn write_dump(dir: &Path, now: DateTime<Local>, thread: &str, message: &str, location: &str, backtrace: &str) -> io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let text = format!(
        "brename {}\n{}: {}\nThread: {}\n{}: {}\n{}: {}\n\n{}\n",
        env!("CARGO_PKG_VERSION"),
        t("Zeit", "Time"),
        now.format("%Y-%m-%d %H:%M:%S%.3f"),
        thread,
        t("Nachricht", "Message"),
        message,
        t("Stelle", "Location"),
        location,
        backtrace.trim_end(),
    );
    for n in 1..1000 {
        let path = dir.join(dump_name(now, n));
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut f) => {
                f.write_all(without_profile(&text).as_bytes())?;
                return Ok(path);
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

/// 0 keeps all; a missing folder counts as empty.
pub fn clean(dir: &Path, keep_days: u32, pattern: impl Fn(&str) -> bool) -> io::Result<usize> {
    if keep_days == 0 {
        return Ok(0);
    }
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(0),
        Err(e) => return Err(e),
    };
    let limit = SystemTime::now().checked_sub(Duration::from_secs(u64::from(keep_days) * 86_400)).unwrap_or(SystemTime::UNIX_EPOCH);
    let mut deleted = 0;
    for entry in entries.flatten() {
        let name = entry.file_name();
        if !name.to_str().is_some_and(&pattern) {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        if meta.is_file() && meta.modified().is_ok_and(|m| m < limit) && fs::remove_file(entry.path()).is_ok() {
            deleted += 1;
        }
    }
    Ok(deleted)
}
