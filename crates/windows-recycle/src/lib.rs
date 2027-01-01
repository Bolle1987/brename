// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

mod path;
mod shell;

#[cfg(feature = "restore")]
pub use shell::restore::{list, recycle_id, restore_all, TrashItem};

use std::fmt;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::{ERROR_INVALID_PARAMETER, E_FAIL};

#[derive(Debug)]
pub struct Failure {
    pub path: Option<PathBuf>,
    pub code: i32,
}

#[derive(Debug)]
pub struct Error {
    pub failures: Vec<Failure>,
    pub completed: Vec<PathBuf>,
}

impl Error {
    fn new(path: Option<&Path>, code: i32) -> Self {
        Self {
            failures: vec![Failure { path: path.map(Path::to_owned), code }],
            completed: Vec::new(),
        }
    }

    pub fn path(&self) -> Option<&Path> {
        self.failures.first()?.path.as_deref()
    }

    pub fn code(&self) -> i32 {
        self.failures.first().map_or(E_FAIL, |failure| failure.code)
    }

    pub fn win32_error(&self) -> Option<i32> {
        let code = self.code();
        (code as u32 & 0xffff_0000 == 0x8007_0000).then_some(code & 0xffff)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(code) = self.win32_error() {
            write!(f, "{}", std::io::Error::from_raw_os_error(code))
        } else {
            write!(f, "HRESULT 0x{:08X}", self.code() as u32)
        }
    }
}

fn win32(code: u32) -> i32 {
    (0x8007_0000 | (code & 0xffff)) as i32
}

fn io_code(error: std::io::Error) -> i32 {
    error.raw_os_error().map_or(E_FAIL, |code| win32(code as u32))
}

fn run_batch<T>(items: Vec<(PathBuf, T)>, action: impl Fn(T) -> Result<(), i32>) -> Result<(), Error> {
    let mut result = Error { completed: Vec::new(), failures: Vec::new() };
    for (path, item) in items {
        match action(item) {
            Ok(()) => result.completed.push(path),
            Err(code) => result.failures.push(Failure { path: Some(path), code }),
        }
    }
    if result.failures.is_empty() { Ok(()) } else { Err(result) }
}

pub struct Prepared {
    item: shell::Target,
    session: shell::Session,
    path: PathBuf,
}

impl Prepared {
    pub fn recycle(self) -> Result<(), Error> {
        self.item.recycle(&self.session).map_err(|code| Error::new(Some(&self.path), code))
    }
}

pub fn prepare(path: impl AsRef<Path>) -> Result<Prepared, Error> {
    let path = path.as_ref();
    let name = path::checked_name(path).map_err(|code| Error::new(Some(path), code))?;
    let session = shell::Session::open().map_err(|code| Error::new(Some(path), code))?;
    let item = shell::Target::open(&name).map_err(|code| Error::new(Some(path), code))?;
    Ok(Prepared { item, session, path: path.to_owned() })
}

pub fn delete(path: impl AsRef<Path>) -> Result<(), Error> {
    prepare(path)?.recycle()
}

pub fn delete_all(paths: &[PathBuf]) -> Result<(), Error> {
    if paths.is_empty() { return Ok(()); }
    let mut names = Vec::with_capacity(paths.len());
    let session = shell::Session::open().map_err(|code| Error::new(None, code))?;
    let mut items = Vec::with_capacity(paths.len());
    for path in paths {
        let name = path::checked_name(path).map_err(|code| Error::new(Some(path), code))?;
        let item = shell::Target::open(&name).map_err(|code| Error::new(Some(path), code))?;
        if !path::insert_name(&mut names, name) { return Err(Error::new(Some(path), win32(ERROR_INVALID_PARAMETER))); }
        items.push((path.clone(), item));
    }
    run_batch(items, |item| item.recycle(&session))
}
