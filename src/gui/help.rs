// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use crate::wide;
use std::path::PathBuf;
use windows_sys::Win32::UI::Shell::{
    AssocQueryStringW, PathGetArgsW, ShellExecuteExW, ASSOCF, ASSOCF_IS_PROTOCOL, ASSOCF_NONE, ASSOCF_NOTRUNCATE, ASSOCSTR, ASSOCSTR_COMMAND, ASSOCSTR_EXECUTABLE,
    SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, SW_SHOWNORMAL};

#[path = "help_common.rs"]
mod help_common;
pub use self::help_common::browser_arguments;

pub const MANUAL_FILE: &str = "brename-manual.html";

pub const MANUAL_URL: &str = "https://boll.digital/brename/manual/";

pub const ANCHORS: &[&str] = &["main-window", "customize", "settings-general", "settings-appearance", "settings-view", "settings-log", "shortcuts"];

fn manual_path() -> Option<PathBuf> {
    let next_to_exe = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join(MANUAL_FILE)));
    #[cfg(debug_assertions)]
    let in_repo = Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs").join("manual").join(MANUAL_FILE));
    #[cfg(not(debug_assertions))]
    let in_repo = None;
    next_to_exe.into_iter().chain(in_repo).find(|p| p.is_file())
}

fn query(anchor: Option<&str>, is_local: bool) -> String {
    let lang = if crate::lang::english() { "en" } else { "de" };
    match anchor {
        Some(anchor) if is_local => format!("?lang={lang}#{lang}-{anchor}"),
        Some(anchor) => format!("?lang={lang}#{anchor}"),
        None => format!("?lang={lang}"),
    }
}

pub fn file_url(path: &str, anchor: Option<&str>) -> String {
    let mut url = help_common::file_url_path(path);
    url.push_str(&query(anchor, true));
    url
}

fn from_wide(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}

fn association_value(flags: ASSOCF, kind: ASSOCSTR, association: &str) -> Option<String> {
    let association = wide(association);
    let verb = wide("open");
    let mut buffer = vec![0u16; 2048];
    let mut length = buffer.len() as u32;
    let status = unsafe { AssocQueryStringW(flags, kind, association.as_ptr(), verb.as_ptr(), buffer.as_mut_ptr(), &mut length) };
    (status == 0).then(|| from_wide(&buffer)).filter(|text| !text.is_empty())
        .filter(|text| kind != ASSOCSTR_EXECUTABLE || !text.rsplit(['\\', '/']).next().unwrap_or_default().eq_ignore_ascii_case("OpenWith.exe"))
}

fn has_https() -> bool {
    association_value(ASSOCF_IS_PROTOCOL | ASSOCF_NOTRUNCATE, ASSOCSTR_EXECUTABLE, "https").is_some()
}

fn browser() -> Option<(String, String)> {
    [("http", ASSOCF_IS_PROTOCOL), ("https", ASSOCF_IS_PROTOCOL), (".html", ASSOCF_NONE)].into_iter().find_map(|(association, flags)| {
        let flags = flags | ASSOCF_NOTRUNCATE;
        Some((association_value(flags, ASSOCSTR_EXECUTABLE, association)?, association_value(flags, ASSOCSTR_COMMAND, association)?))
    })
}

fn shell_execute(file: &str, parameters: Option<&str>) -> bool {
    let file = wide(file);
    let parameters = parameters.map(wide);
    // SAFETY: an all-zero SHELLEXECUTEINFOW is valid; the fields used are set below.
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
    info.lpFile = file.as_ptr();
    info.lpParameters = parameters.as_ref().map_or(std::ptr::null(), |p| p.as_ptr());
    info.nShow = SW_SHOWNORMAL;
    // SAFETY: `info` and the strings it points at live for the call.
    unsafe { ShellExecuteExW(&mut info) != 0 }
}

fn open_failed(message: &str, target: &str) {
    let text = if target.starts_with("https://chris-boll.de/") {
        wide(message)
    } else {
        wide(&format!("{message}\r\n\r\n{target}"))
    };
    unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), wide("brename").as_ptr(), MB_ICONERROR) };
}

pub fn open_url(url: &str) {
    let url = url.to_owned();
    std::thread::spawn(move || {
        if (url.starts_with("https://") && !has_https()) || !shell_execute(&url, None) {
            open_failed(crate::lang::t("Der Link konnte nicht geöffnet werden.", "Could not open the link."), &url);
        }
    });
}

/// A local file opened through the shell loses "?lang=" and "#anchor", so the browser gets the
/// address itself.
pub fn open(anchor: Option<&'static str>) {
    let path = manual_path();
    std::thread::spawn(move || {
        let error = crate::lang::t("Das Handbuch konnte nicht geöffnet werden.", "Could not open the manual.");
        let Some(path) = path else {
            let url = format!("{MANUAL_URL}{}", query(anchor, false));
            if !has_https() || !shell_execute(&url, None) {
                open_failed(error, MANUAL_URL);
            }
            return;
        };
        let path = path.to_string_lossy();
        let url = file_url(&path, anchor);
        let opened = browser().is_some_and(|(executable, command)| {
            let wide_command = wide(&command);
            // SAFETY: the command is null-terminated; the result points into it.
            let args = unsafe { PathGetArgsW(wide_command.as_ptr()) };
            let len = (0..).take_while(|&i| unsafe { *args.add(i) } != 0).count();
            // SAFETY: `args` points at `len` characters inside `wide_command`.
            let arguments = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(args, len) });
            shell_execute(&executable, Some(&browser_arguments(&arguments, &url)))
        });
        if !opened {
            open_failed(error, &path);
        }
    });
}
