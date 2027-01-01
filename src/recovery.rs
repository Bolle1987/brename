// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use crate::apply::{self, FileId, Job, Outcome, Progress};
use crate::lang::t;
use std::collections::{HashMap, HashSet};
use std::fs::{File, OpenOptions};
use std::io::{self, BufReader};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use windows_sys::Win32::Storage::FileSystem::{SetFileInformationByHandle, FileDispositionInfo, FILE_DISPOSITION_INFO, DELETE, FILE_FLAG_OPEN_REPARSE_POINT};

#[derive(serde::Serialize, serde::Deserialize)]
struct Record {
    journal: crate::identity::JournalId,
    temporary: String,
    files: Vec<(FileId, String, String)>,
}

pub struct Journal {
    pub path: PathBuf,
    file: File,
}

impl Journal {
    pub fn remove(&self) -> io::Result<()> {
        let info = FILE_DISPOSITION_INFO { DeleteFile: 1 };
        if unsafe { SetFileInformationByHandle(self.file.as_raw_handle(), FileDispositionInfo, (&info as *const FILE_DISPOSITION_INFO).cast(), std::mem::size_of_val(&info) as u32) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}

pub fn create(jobs: &[Job], temporary: &str) -> io::Result<Journal> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    if jobs.iter().map(|j| j.id).collect::<HashSet<_>>().len() != jobs.len() {
        return Err(io::Error::other(t("Mehrere Namen gehören zur selben Datei.", "Several names refer to the same file.")));
    }
    let journal = loop {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = jobs[0].dir.join(format!("brename-recovery-{}-{n}.json", std::process::id()));
        match OpenOptions::new().write(true).access_mode(0x40000000 | DELETE).share_mode(0).create_new(true).open(&path) {
            Ok(file) => break Journal { path, file },
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    };
    let write = || -> io::Result<()> {
        let record = Record {
            journal: crate::identity::journal_id(&journal.file)?,
            temporary: temporary.into(),
            files: jobs.iter().map(|j| (j.id, j.old.clone(), j.new.clone())).collect(),
        };
        let mut writer = io::BufWriter::new(&journal.file);
        serde_json::to_writer(&mut writer, &record)?;
        std::io::Write::flush(&mut writer)?;
        journal.file.sync_all()
    };
    if let Err(e) = write() {
        journal.remove()?;
        return Err(e);
    }
    crate::diag::debug!("recovery file written for {} files", jobs.len());
    Ok(journal)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recovery {
    pub path: PathBuf,
    id: crate::identity::JournalId,
    pub jobs: Vec<Job>,
    pub(crate) protected: Vec<FileId>,
    ambiguous: Vec<String>,
}

fn invalid() -> io::Error {
    io::Error::other(t("Die Dateien passen nicht zum Wiederherstellungsprotokoll.", "The files do not match the recovery record."))
}

pub fn is_record(name: &str) -> bool {
    let Some((prefix, rest)) = name.split_at_checked("brename-recovery-".len()) else { return false; };
    if !prefix.eq_ignore_ascii_case("brename-recovery-") { return false; }
    let Some((numbers, ext)) = rest.rsplit_once('.') else { return false; };
    ext.eq_ignore_ascii_case("json") && numbers.split_once('-')
        .is_some_and(|(pid, seq)| pid.parse::<u32>().is_ok() && seq.parse::<usize>().is_ok())
}

pub(crate) fn records_in(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut records = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_name().to_str().is_some_and(is_record) && !entry.file_type()?.is_dir() {
            records.push(entry.path());
        }
    }
    Ok(records)
}

fn inspect(path: &Path, own: &crate::own::Own, delete: bool) -> io::Result<(Recovery, Journal)> {
    let dir = path.parent().ok_or_else(invalid)?;
    let access = 0x80000000 | if delete { DELETE } else { 0 };
    let file = OpenOptions::new().access_mode(access).share_mode(0).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(path)?;
    if !file.metadata()?.is_file() { return Err(invalid()); }
    let record: Record = serde_json::from_reader(BufReader::new(&file))?;
    if record.journal != crate::identity::journal_id(&file)? || record.files.is_empty() { return Err(invalid()); }
    if let [(id, old, new)] = record.files.as_slice() {
        if !matches!(id, FileId::Fat32(..)) || old == new { return Err(invalid()); }
    }
    let mut dirs = HashMap::new();
    let restrictions = crate::check::Restrictions::default();
    let mut valid = |name: &str| crate::check::legal(name, &restrictions) && !own.holds(dir, name, &mut dirs);
    let temp = &record.temporary;
    if !valid(temp) || !temp.contains(".brename-") || !temp.ends_with(".tmp") { return Err(invalid()); }
    let mut ids = HashSet::new();
    let mut names = HashSet::new();
    let mut previous = &record.files.last().unwrap().1;
    for (id, old, new) in &record.files {
        if !valid(old) || !valid(new) || new.to_lowercase() != previous.to_lowercase() || !names.insert(old.to_lowercase()) || !ids.insert(id) {
            return Err(invalid());
        }
        previous = old;
    }
    if names.contains(&temp.to_lowercase()) { return Err(invalid()); }
    let matches = |name: &str, id| apply::file_id(&dir.join(name)).ok() == Some(id);
    let mut jobs = Vec::new();
    if dir.join(temp).try_exists()? {
        let mut gap = &record.files[0].1;
        let mut moved = true;
        for (i, (id, old, new)) in record.files.iter().enumerate() {
            if i > 0 && matches(old, *id) {
                moved = false;
                continue;
            }
            let current = if i == 0 { temp } else { new };
            if !moved || !matches(current, *id) { return Err(invalid()); }
            gap = old;
            jobs.push(Job { id: *id, dir: dir.into(), old: current.clone(), new: old.clone() });
        }
        if dir.join(gap).try_exists()? { return Err(invalid()); }
    } else if !record.files.iter().all(|(id, old, _)| matches(old, *id)) && !record.files.iter().all(|(id, _, new)| matches(new, *id)) {
        return Err(invalid());
    }
    let conflicts = crate::identity::Conflicts::scan(record.files.iter().map(|(id, _, _)| (dir, *id)));
    let actual: HashMap<_, _> = jobs.iter().map(|j| (j.id, &j.old)).collect();
    let ambiguous = record.files.iter().filter(|(id, _, _)| conflicts.contains(dir, *id)).map(|(id, old, _)| {
        dir.join(actual.get(id).copied().unwrap_or(old)).display().to_string()
    }).collect();
    let protected = if jobs.is_empty() { Vec::new() } else { record.files.iter().map(|(id, _, _)| *id).collect() };
    Ok((Recovery { path: path.into(), id: record.journal, jobs, protected, ambiguous }, Journal { path: path.into(), file }))
}

pub fn discover(path: &Path, own: &crate::own::Own) -> io::Result<Recovery> {
    inspect(path, own, false).map(|(recovery, _)| recovery)
}

impl Recovery {
    pub fn restore(&self, own: &crate::own::Own, progress: &Progress) -> io::Result<Outcome> {
        let (current, journal) = inspect(&self.path, own, true)?;
        if current.id != self.id || current.jobs != self.jobs { return Err(invalid()); }
        let ambiguous = if current.ambiguous.is_empty() { self.ambiguous.clone() } else { current.ambiguous };
        crate::diag::debug!("recovery: {} files to rename back, {} ambiguous", current.jobs.len(), ambiguous.len());
        if !ambiguous.is_empty() {
            return Ok(Outcome { ambiguous, total: current.jobs.len(), ..Outcome::default() });
        }
        let mut out = apply::rename_all(&current.jobs, progress);
        if !out.incomplete() { out.clean_journal(&journal); }
        Ok(out)
    }
}
