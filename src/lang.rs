// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use std::sync::atomic::{AtomicBool, Ordering};

static ENGLISH: AtomicBool = AtomicBool::new(false);

pub fn english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

pub fn apply(setting: &str) {
    let en = match setting {
        "de" => false,
        "en" => true,
        _ => !windows_is_german(),
    };
    ENGLISH.store(en, Ordering::Relaxed);
}

fn windows_is_german() -> bool {
    // The primary language; 0x07 is German in all regions.
    let id = unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() };
    id & 0x3ff == 0x07
}

pub fn t(de: &'static str, en: &'static str) -> &'static str {
    if english() {
        en
    } else {
        de
    }
}

#[macro_export]
macro_rules! tf {
    ($de:literal, $en:literal $(, $arg:expr)* $(,)?) => {
        if $crate::lang::english() { format!($en $(, $arg)*) } else { format!($de $(, $arg)*) }
    };
}
