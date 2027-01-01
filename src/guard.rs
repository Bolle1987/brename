// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

//! Controlled folder access blocks come from Windows Security event 1123.

use crate::tf;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const SETTINGS_URL: &str = "windowsdefender://allowappthroughfolder/";
pub const HISTORY_URL: &str = "windowsdefender://history";

#[derive(Debug, Clone)]
pub struct FolderBlocked {
    pub folder: PathBuf,
}

impl std::fmt::Display for FolderBlocked {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&tf!(
            "Windows-Sicherheit (überwachter Ordnerzugriff) lässt brename nicht in \"{}\" schreiben",
            "Windows Security (Controlled folder access) does not let brename write to \"{}\"",
            self.folder.display()
        ))
    }
}

impl std::error::Error for FolderBlocked {}

pub const WAIT: Duration = Duration::from_secs(10);

pub fn explain(e: anyhow::Error, path: &Path) -> anyhow::Error {
    let mut wait = Duration::from_secs(6);
    explain_within(e, path, &mut wait)
}

/// `wait` is shared by all refusals of a run, so it waits once and not for every file.
pub fn explain_within(e: anyhow::Error, path: &Path, wait: &mut Duration) -> anyhow::Error {
    if !refused(&e) {
        return e;
    }
    match blocked_root(path, wait) {
        Some(folder) => FolderBlocked { folder }.into(),
        None => e,
    }
}

pub fn blocked(e: &anyhow::Error) -> Option<PathBuf> {
    e.downcast_ref::<FolderBlocked>().map(|b| b.folder.clone())
}

/// Whether Windows Security may be behind `e`: "access denied" (error 5, or the HRESULT of the
/// Recycle Bin), or "not found" (error 2), which Windows reports when it keeps a copy or a new
/// folder out.
fn refused(e: &anyhow::Error) -> bool {
    let code = |n: i32| e.chain().any(|c| c.downcast_ref::<std::io::Error>().is_some_and(|io| io.raw_os_error() == Some(n)));
    let s = format!("{e:#}");
    code(5) || s.contains("os error 5)") || s.contains("0x80070005") || code(2) || s.contains("os error 2)") || s.contains("0x80070002")
}

const CONTROLLED_FOLDER_ACCESS: &str = r"SOFTWARE\Microsoft\Windows Defender\Windows Defender Exploit Guard\Controlled Folder Access";
const CONTROLLED_FOLDER_ACCESS_POLICY: &str = r"SOFTWARE\Policies\Microsoft\Windows Defender\Windows Defender Exploit Guard\Controlled Folder Access";

static PROVEN: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

/// `None` when it is not the cause; outside the protected folders the log is asked once, without
/// waiting.
fn blocked_root(path: &Path, wait: &mut Duration) -> Option<PathBuf> {
    let proven = PROVEN.lock().ok().and_then(|p| root_of(path, &p));
    let blocked = match proven {
        Some(b) => b,
        None => {
            // 1 blocks; 0 is off, 2 only audits, 3 and 4 concern disk sectors. A policy wins; an
            // unreadable switch leaves the answer to the log.
            let mode = reg::dword(CONTROLLED_FOLDER_ACCESS_POLICY, "EnableControlledFolderAccess").or_else(|| reg::dword(CONTROLLED_FOLDER_ACCESS, "EnableControlledFolderAccess"));
            if mode.is_some_and(|m| m != 1) {
                return None;
            }
            let exe = std::env::current_exe().ok()?;
            let mut none = Duration::ZERO;
            let wait = if root_of(path, &protected_folders()).is_some() { wait } else { &mut none };
            let b = logged_block(&exe, path, wait)?;
            if let Ok(mut p) = PROVEN.lock() {
                p.push(b.clone());
            }
            b
        }
    };
    Some(root_of(path, &protected_folders()).unwrap_or(blocked))
}

/// The entry comes seconds after the refused write; `wait` keeps what is left.
fn logged_block(exe: &Path, path: &Path, wait: &mut Duration) -> Option<PathBuf> {
    let query = block_query(exe)?;
    wait_for_block(wait, || {
        let found: Vec<PathBuf> = event_log::query(DEFENDER_LOG, &query).iter().filter_map(|xml| event_data(xml, "Path")).map(logged_folder).collect();
        root_of(path, &found)
    })
}

fn wait_for_block(wait: &mut Duration, mut check: impl FnMut() -> Option<PathBuf>) -> Option<PathBuf> {
    let start = Instant::now();
    let mut matched = check();
    while matched.is_none() {
        let remaining = wait.saturating_sub(start.elapsed());
        if remaining.is_zero() { break; }
        std::thread::sleep(remaining.min(Duration::from_millis(250)));
        if start.elapsed() >= *wait { break; }
        matched = check();
    }
    *wait = wait.saturating_sub(start.elapsed());
    matched
}

const DEFENDER_LOG: &str = "Microsoft-Windows-Windows Defender/Operational";

fn block_query(exe: &Path) -> Option<String> {
    let exe = exe.to_str()?;
    if exe.contains('\'') {
        return None;
    }
    Some(format!("*[System[(EventID=1123) and TimeCreated[timediff(@SystemTime) <= 300000]] and EventData[Data[@Name='Process Name']='{exe}']]"))
}

fn event_data(xml: &str, name: &str) -> Option<String> {
    let start = format!("<Data Name='{name}'>");
    let start2 = format!("<Data Name=\"{name}\">");
    let i = xml.find(&start).map(|i| i + start.len()).or_else(|| xml.find(&start2).map(|i| i + start2.len()))?;
    let value = &xml[i..i + xml[i..].find("</Data>")?];
    let value = value.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&");
    (!value.is_empty()).then_some(value)
}

fn logged_folder(value: String) -> PathBuf {
    let path = PathBuf::from(value);
    let mut parts = path.components();
    if parts.next().is_some_and(|c| c.as_os_str().eq_ignore_ascii_case("%userprofile%")) {
        if let Some(profile) = std::env::var_os("USERPROFILE").filter(|p| !p.is_empty()) {
            return PathBuf::from(profile).join(parts.as_path());
        }
    }
    path
}

fn protected_folders() -> Vec<PathBuf> {
    let user = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders";
    let mut out: Vec<PathBuf> =
        ["Personal", "My Pictures", "My Music", "My Video", "Desktop", "Favorites"].iter().filter_map(|n| crate::reg::read_string(user, n)).map(PathBuf::from).collect();
    let common = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders";
    out.extend(["Common Documents", "CommonPictures", "CommonMusic", "CommonVideo", "Common Desktop"].iter().filter_map(|n| reg::string(common, n)).map(PathBuf::from));
    out.extend([CONTROLLED_FOLDER_ACCESS, CONTROLLED_FOLDER_ACCESS_POLICY].iter().flat_map(|k| reg::value_names(&format!(r"{k}\ProtectedFolders"))).map(PathBuf::from));
    out
}

fn root_of(path: &Path, roots: &[PathBuf]) -> Option<PathBuf> {
    let lower = |p: &Path| p.components().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect::<Vec<_>>();
    let p = lower(path);
    roots.iter().filter(|r| !r.as_os_str().is_empty()).filter(|r| p.starts_with(&lower(r))).max_by_key(|r| r.components().count()).cloned()
}

mod event_log {
    use crate::wide;
    use std::ptr::null_mut;
    use windows_sys::Win32::System::EventLog::{EvtClose, EvtNext, EvtQuery, EvtQueryChannelPath, EvtQueryReverseDirection, EvtRender, EvtRenderEventXml};

    /// Newest first; none if the log cannot be read (as a policy may forbid).
    pub fn query(channel: &str, query: &str) -> Vec<String> {
        let (channel, query) = (wide(channel), wide(query));
        let q = unsafe { EvtQuery(0, channel.as_ptr(), query.as_ptr(), EvtQueryChannelPath | EvtQueryReverseDirection) };
        if q == 0 {
            return Vec::new();
        }
        let mut out = Vec::new();
        loop {
            let mut events = [0isize; 8];
            let mut n = 0u32;
            if unsafe { EvtNext(q, events.len() as u32, events.as_mut_ptr(), 0, 0, &mut n) } == 0 {
                break;
            }
            for &e in &events[..n as usize] {
                let (mut used, mut props) = (0u32, 0u32);
                unsafe { EvtRender(0, e, EvtRenderEventXml, 0, null_mut(), &mut used, &mut props) };
                let mut buf = vec![0u16; used as usize / 2 + 1];
                if unsafe { EvtRender(0, e, EvtRenderEventXml, (buf.len() * 2) as u32, buf.as_mut_ptr().cast(), &mut used, &mut props) } != 0 {
                    let end = buf.iter().position(|&u| u == 0).unwrap_or(buf.len());
                    out.push(String::from_utf16_lossy(&buf[..end]));
                }
                unsafe { EvtClose(e) };
            }
        }
        unsafe { EvtClose(q) };
        out
    }
}

/// A standard user may read these keys.
mod reg {
    use crate::wide;
    use std::ptr::null_mut;
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegEnumValueW, RegGetValueW, RegOpenKeyExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ, RRF_RT_REG_DWORD, RRF_RT_REG_SZ,
    };

    pub fn dword(key: &str, name: &str) -> Option<u32> {
        let (key, name) = (wide(key), wide(name));
        let mut value = 0u32;
        let mut size = 4u32;
        let rc = unsafe {
            RegGetValueW(HKEY_LOCAL_MACHINE, key.as_ptr(), name.as_ptr(), RRF_RT_REG_DWORD, null_mut(), (&mut value as *mut u32).cast(), &mut size)
        };
        (rc == ERROR_SUCCESS).then_some(value)
    }

    pub fn string(key: &str, name: &str) -> Option<String> {
        let (key, name) = (wide(key), wide(name));
        let mut buf = vec![0u16; 1024];
        let mut size = (buf.len() * 2) as u32;
        let rc = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, null_mut(), buf.as_mut_ptr().cast(), &mut size) };
        if rc != ERROR_SUCCESS {
            return None;
        }
        let end = buf.iter().position(|&u| u == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..end]))
    }

    /// The allowed apps and protected folders are stored as value names.
    pub fn value_names(key: &str) -> Vec<String> {
        let key = wide(key);
        let mut h: HKEY = null_mut();
        if unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, key.as_ptr(), 0, KEY_READ, &mut h) } != ERROR_SUCCESS {
            return Vec::new();
        }
        let mut out = Vec::new();
        for i in 0.. {
            let mut name = vec![0u16; 1024];
            let mut len = name.len() as u32;
            let rc = unsafe { RegEnumValueW(h, i, name.as_mut_ptr(), &mut len, null_mut(), null_mut(), null_mut(), null_mut()) };
            if rc != ERROR_SUCCESS {
                break;
            }
            out.push(String::from_utf16_lossy(&name[..len as usize]));
        }
        unsafe { RegCloseKey(h) };
        out
    }
}
