// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use crate::wide;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, REG_ROUTINE_FLAGS, RRF_RT_REG_BINARY, RRF_RT_REG_SZ};

fn read(key: &str, name: &str, flags: REG_ROUTINE_FLAGS) -> Option<Vec<u8>> {
    let (key, name) = (wide(key), wide(name));
    let mut size = 0u32;
    let rc = unsafe { RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), flags, null_mut(), null_mut(), &mut size) };
    if rc != ERROR_SUCCESS {
        return None;
    }
    let mut buf = vec![0u8; size as usize];
    let rc = unsafe { RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), flags, null_mut(), buf.as_mut_ptr().cast(), &mut size) };
    if rc != ERROR_SUCCESS {
        return None;
    }
    buf.truncate(size as usize);
    Some(buf)
}

pub fn read_string(key: &str, name: &str) -> Option<String> {
    let bytes = read(key, name, RRF_RT_REG_SZ)?;
    let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
    let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
    Some(String::from_utf16_lossy(&units[..end]))
}

pub fn read_binary(key: &str, name: &str) -> Option<Vec<u8>> {
    read(key, name, RRF_RT_REG_BINARY)
}
