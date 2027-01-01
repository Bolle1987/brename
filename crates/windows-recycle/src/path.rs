// Copyright (c) 2027 Bolle - https://github.com/Bolle1987
// Portions from trash 5.4.2, Copyright 2019 Artúr Barnabás Kovács (MIT, see ../LICENSE-trash.txt)

use crate::{io_code, win32};
use std::ffi::{OsStr, OsString};
use std::os::windows::ffi::OsStrExt;
use std::path::{Component, Path, Prefix};
use windows_sys::Win32::Foundation::{ERROR_FILENAME_EXCED_RANGE, ERROR_INVALID_NAME, MAX_PATH};
use windows_sys::Win32::Globalization::{CompareStringOrdinal, CSTR_EQUAL};

fn invalid_path() -> i32 { win32(ERROR_INVALID_NAME) }

pub(crate) fn insert_name(names: &mut Vec<Vec<u16>>, name: Vec<u16>) -> bool {
    match names.binary_search_by(|other| unsafe {
        CompareStringOrdinal(other.as_ptr(), -1, name.as_ptr(), -1, 1).cmp(&CSTR_EQUAL)
    }) {
        Ok(_) => false,
        Err(at) => {
            names.insert(at, name);
            true
        }
    }
}

fn valid_share(host: &OsStr, share: &OsStr) -> bool {
    valid_component(host) && valid_component(share)
        && !share.as_encoded_bytes().eq_ignore_ascii_case(b"pipe")
        && !share.as_encoded_bytes().eq_ignore_ascii_case(b"mailslot")
}

pub(crate) fn checked_name(path: &Path) -> Result<Vec<u16>, i32> {
    if path.file_name().is_none() || !path.is_absolute() {
        return Err(invalid_path());
    }
    for component in path.components() {
        match component {
            Component::Normal(name) if !valid_file_name(name) => {
                return Err(invalid_path());
            }
            Component::Prefix(prefix) => match prefix.kind() {
                Prefix::Disk(_) | Prefix::VerbatimDisk(_) => {}
                Prefix::UNC(host, share) | Prefix::VerbatimUNC(host, share) if valid_share(host, share) => {}
                _ => return Err(invalid_path()),
            },
            _ => {}
        }
    }
    let parent = path.parent().ok_or_else(invalid_path)?;
    let leaf = path.file_name().ok_or_else(invalid_path)?;
    let target = parent.canonicalize().map_err(io_code)?.join(leaf);
    let wide = shell_path(&target)?;
    if wide.len() > MAX_PATH as usize { return Err(win32(ERROR_FILENAME_EXCED_RANGE)); }
    std::fs::symlink_metadata(&target).map_err(io_code)?;
    Ok(wide)
}

pub(crate) fn shell_path(path: &Path) -> Result<Vec<u16>, i32> {
    let mut components = path.components();
    let mut shell_name = OsString::new();
    let Some(Component::Prefix(prefix)) = components.next() else { return Err(invalid_path()) };
    match prefix.kind() {
        Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => {
            if !matches!(components.next(), Some(Component::RootDir)) {
                return Err(invalid_path());
            }
            shell_name.push(format!(r"{}:\", letter as char));
        }
        Prefix::UNC(host, share) | Prefix::VerbatimUNC(host, share) => {
            if !valid_share(host, share) { return Err(invalid_path()); }
            shell_name.push(r"\\");
            shell_name.push(host);
            shell_name.push(r"\");
            shell_name.push(share);
        }
        _ => return Err(invalid_path()),
    }
    let mut needs_separator = false;
    for component in components {
        match component {
            Component::RootDir => shell_name.push(r"\"),
            Component::Normal(name) if valid_file_name(name) => {
                if needs_separator {
                    shell_name.push(r"\");
                }
                shell_name.push(name);
                needs_separator = true;
            }
            _ => return Err(invalid_path()),
        }
    }
    let mut wide: Vec<_> = shell_name.encode_wide().collect();
    wide.push(0);
    Ok(wide)
}

fn valid_component(name: &OsStr) -> bool {
    let bytes = name.as_encoded_bytes();
    !bytes.is_empty()
        && !matches!(bytes.last(), Some(b'.' | b' '))
        && !bytes.iter().any(|&b| matches!(b, 0..=31 | b'<' | b'>' | b':' | b'"' | b'/' | b'\\' | b'|' | b'?' | b'*'))
}

fn valid_file_name(name: &OsStr) -> bool {
    valid_component(name) && !reserved_device(name)
}

fn reserved_device(name: &OsStr) -> bool {
    let stem = name.as_encoded_bytes().split(|&b| b == b'.').next().unwrap().trim_ascii_end();
    ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].iter().any(|device| stem.eq_ignore_ascii_case(device.as_bytes()))
        || (stem.len() > 3
            && (stem[..3].eq_ignore_ascii_case(b"COM") || stem[..3].eq_ignore_ascii_case(b"LPT"))
            && matches!(&stem[3..], [b'1'..=b'9'] | b"\xc2\xb9" | b"\xc2\xb2" | b"\xc2\xb3"))
}
