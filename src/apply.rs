// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Job {
    pub id: FileId,
    pub dir: PathBuf,
    pub old: String,
    pub new: String,
}

impl Job {
    pub fn recovery_text(&self) -> String {
        format!("{} → {}", self.dir.join(&self.new).display(), self.old)
    }
}

#[derive(Debug, Default)]
pub struct Outcome {
    pub done: Vec<Job>,
    pub failed: Vec<(Job, std::io::Error)>,
    /// Each with the protected folder.
    pub guarded: Vec<(Job, PathBuf)>,
    pub cancelled: bool,
    /// Only jobs that change a name, done or not.
    pub total: usize,
    pub ambiguous: Vec<String>,
    pub stranded: Vec<(Job, std::io::Error)>,
    pub warnings: Vec<String>,
}

impl Outcome {
    fn fail(&mut self, job: &Job, e: std::io::Error) {
        self.failed.push((job.clone(), e));
    }

    /// Windows Security logs a block seconds late, so this runs once after all files and waits once.
    fn settle(&mut self) {
        let mut wait = crate::guard::WAIT;
        for (job, e) in std::mem::take(&mut self.failed) {
            let e = crate::guard::explain_within(anyhow::Error::from(e), &job.dir, &mut wait);
            match crate::guard::blocked(&e) {
                Some(folder) => self.guarded.push((job, folder)),
                None => self.failed.push((job, e.downcast::<std::io::Error>().unwrap_or_else(|e| std::io::Error::other(e.to_string())))),
            }
        }
    }
}

#[derive(Debug, Default)]
pub struct Progress {
    pub through: AtomicUsize,
    pub cancel: AtomicBool,
}

pub use crate::identity::{file_id, FileId};

fn rename_checked(job: &Job, from: &str, to: &str) -> std::io::Result<()> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{SetFileInformationByHandle, FileRenameInfo, FILE_RENAME_INFO, DELETE};
    let (file, id) = crate::identity::open(&job.dir.join(from), DELETE, Some(job.id))?;
    if id != job.id {
        return Err(std::io::Error::other(crate::lang::t("Die Datei wurde ersetzt.", "The file has been replaced.")));
    }
    let name = long_path_wide(&job.dir.join(to));
    let bytes = (name.len() - 1) * 2;
    let size = std::mem::size_of::<FILE_RENAME_INFO>() + bytes;
    let mut storage = vec![0u64; size.div_ceil(8)];
    let info = storage.as_mut_ptr().cast::<FILE_RENAME_INFO>();
    unsafe {
        (*info).FileNameLength = bytes as u32;
        std::ptr::copy_nonoverlapping(name.as_ptr(), std::ptr::addr_of_mut!((*info).FileName).cast(), name.len());
        if SetFileInformationByHandle(file.as_raw_handle(), FileRenameInfo, info.cast(), size as u32) == 0 {
            return Err(std::io::Error::last_os_error());
        }
    }
    Ok(())
}

pub(crate) fn move_file(from: &Path, to: &Path) -> std::io::Result<()> {
    use windows_sys::Win32::Storage::FileSystem::MoveFileExW;
    let (f, t) = (long_path_wide(from), long_path_wide(to));
    // Flags 0: never replace an existing file.
    if unsafe { MoveFileExW(f.as_ptr(), t.as_ptr(), 0) } == 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

/// The `\\?\` prefix lets long paths work without the long path policy of Windows.
pub(crate) fn long_path_wide(path: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    let units = |s: &str| s.encode_utf16().collect::<Vec<u16>>();
    let mut w: Vec<u16> = path.as_os_str().encode_wide().collect();
    let unc = w.starts_with(&units(r"\\"));
    let drive = w.get(1..3) == Some(&units(r":\")[..]);
    if w.len() >= 260 && !w.starts_with(&units(r"\\?\")) && (unc || drive) {
        let prefix = if unc { units(r"\\?\UNC") } else { units(r"\\?\") };
        // The UNC form keeps one of the two leading backslashes.
        w.splice(0..usize::from(unc), prefix);
    }
    w.push(0);
    w
}

pub(crate) fn temp_name(dir: &Path, old: &str) -> String {
    (0u32..)
        .map(|n| {
            let suffix = format!(".brename-{}-{n}.tmp", std::process::id());
            let room = 255 - suffix.encode_utf16().count();
            let mut stem = String::new();
            for c in old.chars() {
                if (stem.encode_utf16().count() + c.len_utf16()) > room {
                    break;
                }
                stem.push(c);
            }
            stem + &suffix
        })
        .find(|name| !dir.join(name).exists())
        .expect("a free temporary name")
}

pub struct Batch {
    pub(crate) conflicts: std::sync::Arc<crate::identity::Conflicts>,
    pub jobs: Vec<Job>,
    pub plan: std::sync::Arc<crate::check::Plan>,
}

impl Batch {
    pub fn run(&self, progress: &Progress) -> Outcome {
        self.execute(progress, rename_checked)
    }

    fn execute(&self, progress: &Progress, mut rename: impl FnMut(&Job, &str, &str) -> std::io::Result<()>) -> Outcome {
        let started = std::time::Instant::now();
        let mut out = Outcome { total: self.jobs.len(), ..Outcome::default() };
        let current = crate::identity::Conflicts::scan(self.jobs.iter().map(|j| (j.dir.as_path(), j.id)));
        for group in &self.plan.groups {
            if progress.cancel.load(Ordering::Relaxed) {
                out.cancelled = true;
                break;
            }
            let jobs = &self.jobs[group.range.clone()];
            if jobs.iter().any(|j| self.conflicts.contains(&j.dir, j.id) || current.contains(&j.dir, j.id)) {
                out.ambiguous.extend(jobs.iter().map(|j| j.dir.join(&j.old).display().to_string()));
            } else {
                execute_group(jobs, group.cycle, &mut rename, &mut out);
            }
            progress.through.fetch_add(jobs.len(), Ordering::Relaxed);
        }
        out.settle();
        crate::diag::debug!(
            "run ended after {} ms: {} of {} files, {} failed, {} blocked by Windows Security, {} ambiguous, {} left with another name",
            started.elapsed().as_millis(), out.done.len(), out.total, out.failed.len(), out.guarded.len(), out.ambiguous.len(), out.stranded.len()
        );
        out
    }
}

pub fn rename_all(jobs: &[Job], progress: &Progress) -> Outcome {
    execute(jobs, progress, rename_checked)
}

pub(crate) fn execute(jobs: &[Job], progress: &Progress, rename: impl FnMut(&Job, &str, &str) -> std::io::Result<()>) -> Outcome {
    let rows: Vec<_> = jobs.iter().map(|j| crate::check::Row { dir: &j.dir, old: &j.old, new: &j.new }).collect();
    let (statuses, plan) = crate::check::plan(&rows, &Default::default(), |_| false);
    let ordered = plan.order.iter().map(|&i| jobs[i].clone()).collect();
    let mut out = Batch { conflicts: Default::default(), jobs: ordered, plan: plan.into() }.execute(progress, rename);
    for (job, status) in jobs.iter().zip(statuses) {
        if job.old != job.new && status.problem.is_some() {
            out.total += 1;
            out.fail(job, std::io::Error::other(crate::lang::t("Ungültiger oder mehrfach vergebener Name.", "Invalid or duplicate name.")));
        }
    }
    out
}

fn execute_group(jobs: &[Job], cycle: bool, rename: &mut impl FnMut(&Job, &str, &str) -> std::io::Result<()>, out: &mut Outcome) {
    let first = &jobs[0];
    let case_only = jobs.len() == 1 && matches!(first.id, FileId::Fat32(..)) && first.old.to_lowercase() == first.new.to_lowercase();
    let temp = (cycle || case_only).then(|| temp_name(&first.dir, &first.old));
    let mut journal = None;
    let mut moved = Vec::new();
    let result = (|| -> std::io::Result<()> {
        if let Some(name) = &temp {
            journal = Some(crate::recovery::create(jobs, name)?);
            rename(first, &first.old, name)?;
            moved.push((first, name.as_str()));
        }
        for job in jobs.iter().skip(usize::from(temp.is_some())) {
            rename(job, &job.old, &job.new)?;
            moved.push((job, job.new.as_str()));
        }
        if let Some(name) = &temp { rename(first, name, &first.new)?; }
        Ok(())
    })();
    match result {
        Ok(()) => out.done.extend_from_slice(jobs),
        Err(error) => {
            let completed = moved.len();
            let stranded = rollback(moved, rename);
            if completed > 0 {
                crate::diag::debug!("group of {} stopped after {completed} renames, {} not rolled back: {error}", jobs.len(), stranded.len());
            }
            if !stranded.is_empty() { journal = None; }
            out.record_failure(jobs, completed, stranded, error);
        }
    }
    if let Some(file) = journal { out.clean_journal(&file); }
}

fn rollback<'a>(moves: Vec<(&'a Job, &'a str)>, rename: &mut impl FnMut(&Job, &str, &str) -> std::io::Result<()>) -> HashMap<&'a str, (&'a str, std::io::Error)> {
    moves.into_iter().rev().filter_map(|(job, current)| {
        rename(job, current, &job.old).err().map(|error| (job.old.as_str(), (current, error)))
    }).collect()
}

impl Outcome {
    fn record_failure(&mut self, jobs: &[Job], completed: usize, mut stranded: HashMap<&str, (&str, std::io::Error)>, error: std::io::Error) {
        let failed = if completed == jobs.len() { 0 } else { completed };
        let source = &jobs[failed];
        if stranded.contains_key(source.old.as_str()) {
            self.warnings.push(format!("{} — {}", source.dir.join(&source.old).display(), crate::failure::text(&error)));
        } else {
            self.fail(source, error);
        }
        for (i, job) in jobs.iter().enumerate() {
            if let Some((name, cause)) = stranded.remove(job.old.as_str()) {
                self.stranded.push((Job { new: name.to_string(), ..job.clone() }, cause));
            } else if i != failed {
                let reason = if i < completed {
                    crate::lang::t("Umbenennung zurückgenommen.", "Rename rolled back.")
                } else {
                    crate::lang::t("Umbenennung nicht ausgeführt.", "Rename not attempted.")
                };
                self.fail(job, std::io::Error::other(reason));
            }
        }
    }

    pub fn clean_journal(&mut self, file: &crate::recovery::Journal) {
        if let Err(e) = file.remove() {
            let message = crate::lang::t("Wiederherstellungsprotokoll konnte nicht gelöscht werden.", "Could not delete the recovery file.");
            self.warnings.push(format!("{} — {message} {}", file.path.display(), crate::failure::short(&e)));
        }
    }

    pub fn incomplete(&self) -> bool {
        self.cancelled || !self.ambiguous.is_empty() || !self.failed.is_empty() || !self.guarded.is_empty() || !self.stranded.is_empty()
    }

    pub fn moves(&self) -> impl Iterator<Item = &Job> {
        self.done.iter().chain(self.stranded.iter().map(|(job, _)| job))
    }

    pub fn append(&mut self, mut step: Outcome) {
        self.total += step.total;
        self.cancelled |= step.cancelled;
        self.done.append(&mut step.done);
        self.failed.append(&mut step.failed);
        self.guarded.append(&mut step.guarded);
        self.ambiguous.append(&mut step.ambiguous);
        self.stranded.append(&mut step.stranded);
        self.warnings.append(&mut step.warnings);
    }
}

pub fn undo(run: &[Job], progress: &Progress) -> Outcome {
    let jobs: Vec<_> = run.iter().rev().map(|j| Job { id: j.id, dir: j.dir.clone(), old: j.new.clone(), new: j.old.clone() }).collect();
    rename_all(&jobs, progress)
}

pub type History = Vec<std::sync::Arc<Vec<Job>>>;

pub fn undo_runs(history: &History, progress: &Progress) -> Vec<Outcome> {
    let mut steps = Vec::new();
    for run in history.iter().rev() {
        let step = undo(run, progress);
        let stop = step.incomplete();
        steps.push(step);
        if stop { break; }
    }
    steps
}
