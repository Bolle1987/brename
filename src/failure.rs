// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

//! Windows words its errors in the language of the system, not of the program.

use crate::lang::t;
use std::io;

pub fn reason(code: i32) -> Option<&'static str> {
    Some(match code {
        2 | 3 => t("Die Datei oder der Ordner ist nicht vorhanden.", "The file or folder does not exist."),
        5 => t("Zugriff verweigert. Die Berechtigung fehlt oder die Datei ist schreibgeschützt.", "Access denied. Permission is missing or the file is read-only."),
        32 | 33 => t("Ein anderes Programm verwendet die Datei. Die Datei dort schließen und erneut versuchen.", "Another program is using the file. Close it there and try again."),
        206 => t("Der Pfad ist zu lang. Bitte einen kürzeren Pfad wählen.", "The path is too long. Choose a shorter path."),
        80 | 183 => t("Eine Datei oder ein Ordner mit diesem Namen ist schon vorhanden.", "A file or folder with this name already exists."),
        _ => return None,
    })
}

pub fn text(e: &io::Error) -> String {
    match e.raw_os_error().and_then(reason) {
        Some(r) => format!("{r}\n{e}"),
        None => e.to_string(),
    }
}

pub fn short(e: &io::Error) -> String {
    e.raw_os_error().and_then(reason).map_or_else(|| e.to_string(), str::to_string)
}

pub fn explain(e: &anyhow::Error) -> (String, Option<String>) {
    let mut detail = None;
    let parts: Vec<String> = e
        .chain()
        .map(|c| match c.downcast_ref::<io::Error>().and_then(|io| io.raw_os_error().and_then(reason).map(|r| (r, io))) {
            Some((r, io)) => {
                detail.get_or_insert_with(|| io.to_string());
                r.to_string()
            }
            None => c.to_string(),
        })
        .collect();
    (parts.join(": "), detail)
}

pub fn line(e: &anyhow::Error) -> String {
    explain(e).0
}

pub fn lines(e: &anyhow::Error) -> String {
    match explain(e) {
        (message, Some(detail)) => format!("{message}\n{detail}"),
        (message, None) => message,
    }
}
