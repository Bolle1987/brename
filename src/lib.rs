// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

mod atomic_file;
pub mod apply;
pub mod backup;
pub mod check;
pub mod cleanup;
pub mod config;
mod portable_marker;
pub mod diag;
pub mod failure;
pub mod files;
pub mod guard;
pub mod gui;
mod identity;
pub mod installer_window;
pub mod lang;
pub mod number;
pub mod own;
pub mod placeholders;
pub mod recovery;
mod reg;
mod release_check;
mod release_ui;
mod release_note;
pub mod rules;
pub mod session;
pub mod sort;
pub mod split;
pub mod takeover;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
