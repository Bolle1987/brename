// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use crate::apply::{self, Job, Outcome};
use crate::check::{self, Change, Problem, Restrictions, Row as CheckRow, Status};
use crate::files::{self, Entry, Listing};
use crate::number::Ctx;
use crate::placeholders::{DateTime, Info};
use crate::rules::{self, Rules};
use crate::sort::{self, Key, SortRule};
use crate::split::{self, SplitRule, Target};
use std::path::PathBuf;
use std::time::SystemTime;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct Row {
    pub entry: usize,
    pub old: String,
    pub new: String,
    pub status: Status,
    /// The rules would rename it, but it belongs to brename ([`crate::own`]); it keeps its name.
    pub own: bool,
}

impl Row {
    pub fn renamed(&self) -> bool {
        self.status.change != Change::None
    }
}

#[derive(Clone, Default)]
struct PreviewCounts {
    ready: usize,
    conflicts: usize,
    changed_conflicts: usize,
    invalid: usize,
    own: usize,
}

#[derive(Clone)]
pub struct Session {
    pub folder: PathBuf,
    pub listing: Listing,
    /// Files with one of these texts (separated by `|`) in their name or extension are left out.
    pub hide_name: String,
    pub hide_ext: String,
    pub split: SplitRule,
    pub target: Target,
    pub rules: Rules,
    pub sort: SortRule,
    pub restrictions: Restrictions,
    /// Checks the new names on every preview; otherwise only on start, without asking the disk before.
    pub check: bool,
    /// Rows with "!" are left out on start; without it a "!" stops the whole start. "D" and "0"
    /// are never renamed.
    pub skip_problems: bool,
    /// The files (full path) marked when it was set; all others keep their names.
    pub only_marked: Option<std::collections::HashSet<PathBuf>>,
    /// The rules that act, when the window leaves out what its view does not show; `rules`
    /// otherwise.
    pub active: Option<Rules>,
    pub hidden_options: HiddenOptions,
    pub entries: Arc<Vec<Entry>>,
    identity_conflicts: Arc<crate::identity::Conflicts>,
    pub recovery: Vec<Arc<crate::recovery::Recovery>>,
    pub dropped: bool,
    pub rows: Arc<Vec<Row>>,
    counts: PreviewCounts,
    plan: Arc<check::Plan>,
    pub history: apply::History,
    pub error: Option<String>,
    pub unreadable: Vec<String>,
    pub own: crate::own::Own,
}

impl Default for Session {
    fn default() -> Self {
        Session {
            folder: PathBuf::new(),
            listing: Listing::default(),
            hide_name: String::new(),
            hide_ext: String::new(),
            split: SplitRule::default(),
            target: Target::Name,
            rules: Rules::default(),
            sort: SortRule::default(),
            restrictions: Restrictions::default(),
            check: true,
            skip_problems: false,
            only_marked: None,
            active: None,
            hidden_options: HiddenOptions::default(),
            entries: Arc::default(),
            identity_conflicts: Arc::default(),
            recovery: Vec::new(),
            dropped: false,
            rows: Arc::default(),
            counts: PreviewCounts::default(),
            plan: Arc::default(),
            history: Vec::new(),
            error: None,
            unreadable: Vec::new(),
            own: crate::own::Own::current(),
        }
    }
}

#[derive(Default)]
pub struct Report {
    pub recovery: Vec<String>,
    pub warnings: Vec<String>,
    pub renamed: usize,
    /// The files the start set out to rename.
    pub of: usize,
    pub cancelled: bool,
    /// Rows left out because their new name belongs to a file outside the list ("D").
    pub taken: Vec<String>,
    /// Rows left out for "0", and for "!" while `skip_problems` is on.
    pub skipped: Vec<String>,
    pub ambiguous: Vec<String>,
    pub failed: Vec<(String, String)>,
    /// Files the folder protection of Windows Security kept, with the protected folder.
    pub guarded: Vec<(String, PathBuf)>,
    /// The rows marked "!" when they stopped the whole start; nothing is renamed then.
    pub blocked: Vec<String>,
    pub own: Vec<String>,
}

/// Settings of the folder area that do not act while the view leaves them out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct HiddenOptions {
    pub hide: bool,
    pub only_marked: bool,
}

fn fnv1a(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

impl Session {
    pub(crate) fn reload_until(&mut self, cancelled: &dyn Fn() -> bool) {
        if self.dropped {
            self.check_dropped_folders();
        } else {
            let started = std::time::Instant::now();
            self.unreadable.clear();
            self.recovery.clear();
            self.identity_conflicts = Arc::default();
            let mut records = Vec::new();
            let scan = files::scan_until(&self.folder, &self.listing, &mut self.unreadable, &mut records, cancelled);
            if cancelled() { return; }
            match scan {
                Ok(list) => {
                    self.set_conflicts(&list);
                    if cancelled() { return; }
                    self.entries = Arc::new(list);
                    self.read_records(records);
                    self.error = None;
                    crate::diag::debug!(
                        "folder read in {} ms: {} files, depth {}, {} unreadable, {} recovery files",
                        started.elapsed().as_millis(), self.entries.len(), self.listing.depth, self.unreadable.len(), self.recovery.len()
                    );
                }
                Err(e) => {
                    crate::diag::debug!("folder not read: {e}");
                    self.entries = Arc::default();
                    self.error = Some(crate::failure::short(&e));
                }
            }
        }
        self.preview();
    }

    pub fn drop_files(&mut self, paths: &[PathBuf]) {
        self.error = None;
        self.unreadable.clear();
        let mut folders = std::collections::HashMap::new();
        let entries: Vec<_> = paths
            .iter()
            .filter_map(|p| {
                let Some(name) = p.file_name()?.to_str() else {
                    self.unreadable.push(crate::tf!("{} — ungültiger Dateiname", "{} — invalid file name", p.display()));
                    return None;
                };
                let (meta, id) = match std::fs::metadata(p).and_then(|m| Ok((m, apply::file_id(p)?))) {
                    Ok(pair) => pair,
                    Err(e) => { self.unreadable.push(format!("{} — {}", p.display(), crate::failure::short(&e))); return None; }
                };
                if !meta.is_file() { return None; }
                Some(Entry {
                    id,
                    dir: p.parent()?.to_path_buf(),
                    name: name.to_string(),
                    size: meta.len(),
                    modified: meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                    folder: {
                        let next = folders.len();
                        *folders.entry(p.parent()?.to_path_buf()).or_insert(next)
                    },
                })
            })
            .collect();
        self.set_conflicts(&entries);
        self.entries = Arc::new(entries);
        self.dropped = true;
        self.check_dropped_folders();
        crate::diag::debug!("dropped: {} of {} paths listed, {} unreadable, {} recovery files", self.entries.len(), paths.len(), self.unreadable.len(), self.recovery.len());
        self.preview();
    }

    fn check_dropped_folders(&mut self) {
        self.recovery.clear();
        let dirs: std::collections::HashSet<_> = self.entries.iter().map(|e| e.dir.as_path()).collect();
        let mut records = Vec::new();
        let mut blocked = std::collections::HashSet::new();
        for dir in dirs {
            match crate::recovery::records_in(dir) {
                Ok(found) => records.extend(found),
                Err(e) => {
                    self.unreadable.push(format!("{} — {}", dir.display(), crate::failure::short(&e)));
                    blocked.insert(dir.to_owned());
                }
            }
        }
        if !blocked.is_empty() { Arc::make_mut(&mut self.entries).retain(|e| !blocked.contains(&e.dir)); }
        self.read_records(records);
    }

    fn read_records(&mut self, records: Vec<PathBuf>) {
        for path in records {
            match crate::recovery::discover(&path, &self.own) {
                Ok(record) => self.recovery.push(Arc::new(record)),
                Err(e) => {
                    crate::diag::debug!("recovery file refused: {:?}, Windows error {:?}", e.kind(), e.raw_os_error());
                    self.unreadable.push(format!("{} — {}", path.display(), crate::failure::short(&e)));
                    Arc::make_mut(&mut self.entries).retain(|entry| Some(entry.dir.as_path()) != path.parent());
                }
            }
        }
    }

    fn set_conflicts(&mut self, entries: &[Entry]) {
        self.identity_conflicts = Arc::new(crate::identity::Conflicts::scan(entries.iter().map(|e| (e.dir.as_path(), e.id))));
    }

    pub fn freeze_marked(&mut self) {
        self.only_marked = Some(self.rows.iter().filter(|r| r.renamed()).map(|r| self.entries[r.entry].dir.join(&r.old)).collect());
    }

    pub fn preview(&mut self) {
        let mut rows = self.compute();
        if self.sort.renamed_first { rows.sort_by_key(|r| r.old == r.new); }
        let (statuses, plan) = self.plan_rows(&rows, self.check);
        let mut counts = PreviewCounts::default();
        for (row, status) in rows.iter_mut().zip(statuses) {
            row.status = status;
            let changed = usize::from(row.renamed());
            counts.own += usize::from(row.own);
            match status.problem {
                None => counts.ready += changed,
                Some(Problem::Duplicate) => {
                    counts.conflicts += 1;
                    counts.changed_conflicts += changed;
                }
                Some(Problem::Illegal) => counts.invalid += changed,
                Some(Problem::Overwrites) => {}
            }
        }
        self.counts = counts;
        self.plan = Arc::new(plan);
        self.rows = Arc::new(rows);
    }

    pub fn snapshot(&self) -> Session {
        let mut copy = self.clone();
        copy.history.clear();
        copy
    }

    pub fn take_loaded(&mut self, loaded: Session) {
        self.recovery = loaded.recovery;
        self.entries = loaded.entries;
        self.identity_conflicts = loaded.identity_conflicts;
        self.rows = loaded.rows;
        self.counts = loaded.counts;
        self.plan = loaded.plan;
        self.error = loaded.error;
        self.unreadable = loaded.unreadable;
    }

    /// `previewed` is a [`Session::snapshot`] that ran [`Session::preview`].
    pub fn take_preview(&mut self, previewed: Session) {
        self.rows = previewed.rows;
        self.counts = previewed.counts;
        self.plan = previewed.plan;
    }

    fn compute(&self) -> Vec<Row> {
        let protected: std::collections::HashSet<_> = self.recovery.iter().flat_map(|r| r.protected.iter().copied()).collect();
        let (shown, parts): (Vec<usize>, Vec<split::Parts>) = self.entries.iter().enumerate().filter_map(|(i, e)| {
            if protected.contains(&e.id) { return None; }
            let p = split::split(&e.name, &self.split);
            (self.hidden_options.hide || !(files::contains_any(&p.name, &self.hide_name) || files::contains_any(&p.ext, &self.hide_ext))).then_some((i, p))
        }).unzip();
        let times: Vec<DateTime> = shown.iter().map(|&i| DateTime::local(self.entries[i].modified)).collect();
        let paths: Vec<String> = shown.iter().map(|&i| format!("{}\\", self.entries[i].dir.display().to_string().trim_end_matches('\\'))).collect();
        let keys: Vec<Key> = shown
            .iter()
            .enumerate()
            .map(|(k, &i)| Key {
                name: &parts[k].name,
                ext: &parts[k].ext,
                sep: &parts[k].sep,
                full: &self.entries[i].name,
                path: &paths[k],
                folder: self.entries[i].folder,
                size: self.entries[i].size,
                modified: times[k],
                renamed: false,
            })
            .collect();
        let rule = SortRule { pattern: self.sort.pattern.clone(), natural: self.sort.natural, renamed_first: false };
        let order = sort::order(&keys, &rule);
        let total = order.len() as u64;
        let longest = parts.iter().map(|p| p.name.chars().count()).max().unwrap_or(0);
        let largest = shown.iter().map(|&i| self.entries[i].size).max().unwrap_or(0);
        let today = DateTime::local(SystemTime::now());
        // "<#r>": the running numbers handed out in an order fixed by the names.
        let rules = self.active.as_ref().unwrap_or(&self.rules);
        let mut random = Vec::new();
        if rules.insert.on && rules.insert.text.contains("<#r>") || rules.replace.on && rules.replace.with.contains("<#r>") {
            let mut shuffled: Vec<usize> = (0..order.len()).collect();
            shuffled.sort_by_cached_key(|&k| fnv1a(&format!("{}#r", self.entries[shown[order[k]]].name)));
            random.resize(order.len(), 0u64);
            for (pos, &k) in shuffled.iter().enumerate() {
                random[k] = pos as u64 + 1;
            }
        }
        let mut per_folder: std::collections::HashMap<usize, u64> = Default::default();
        // Only the files that take a running number count on.
        let mut counted = 0u64;
        let mut rows = Vec::with_capacity(order.len());
        let mut own_dirs = std::collections::HashMap::new();
        for (k, &s) in order.iter().enumerate() {
            let i = shown[s];
            let e = &self.entries[i];
            if !self.hidden_options.only_marked && self.only_marked.as_ref().is_some_and(|set| !set.contains(&e.dir.join(&e.name))) {
                rows.push(Row { entry: i, old: e.name.clone(), new: e.name.clone(), status: Status { change: Change::None, problem: None }, own: false });
                continue;
            }
            let p = &parts[s];
            let part = p.part(self.target);
            let folder_name = e.dir.file_name().and_then(|n| n.to_str()).unwrap_or("");
            let info = Info {
                name: &p.name,
                ext: &p.ext,
                sep: &p.sep,
                size: e.size,
                modified: times[s],
                today,
                folder: folder_name,
                path: &paths[s],
                unsorted: s as u64 + 1,
                sorted: k as u64 + 1,
                total,
                random: random.get(k).copied().unwrap_or_default(),
                longest,
                largest,
            };
            let in_folder = per_folder.entry(e.folder).or_insert(0);
            let index = if rules.number.per_folder { *in_folder } else { counted };
            let ctx = Ctx { info: Some(&info), index };
            let (new, used) = rules::apply_counted(&part, rules, &ctx);
            if used {
                *in_folder += 1;
                counted += 1;
            }
            let new = p.join(self.target, &new);
            let own = new != e.name && [&e.name, &new].iter().any(|name| self.own.holds(&e.dir, name, &mut own_dirs));
            let new = if own { e.name.clone() } else { new };
            rows.push(Row { entry: i, old: e.name.clone(), new, status: Status { change: Change::None, problem: None }, own });
        }
        rows
    }

    fn plan_rows(&self, rows: &[Row], check_now: bool) -> (Vec<Status>, check::Plan) {
        let checks: Vec<_> = rows.iter().map(|r| CheckRow { dir: &self.entries[r.entry].dir, old: &r.old, new: &r.new }).collect();
        if check_now {
            check::plan(&checks, &self.restrictions, |p| p.exists())
        } else {
            (checks.iter().map(|row| Status { change: check::change(row), problem: None }).collect(), check::Plan::default())
        }
    }

    pub fn to_rename(&self) -> usize {
        self.counts.ready + if self.skip_problems { 0 } else { self.counts.changed_conflicts }
    }

    pub fn own_count(&self) -> usize {
        self.counts.own
    }

    /// Rows marked "!", renamed or not.
    pub fn conflicts(&self) -> usize {
        self.counts.conflicts
    }

    pub fn blocked(&self) -> bool {
        !self.skip_problems && self.conflicts() > 0
    }

    pub fn skipped(&self) -> usize {
        self.counts.invalid + if self.skip_problems { self.counts.changed_conflicts } else { 0 }
    }

    pub fn invalid(&self) -> usize {
        self.counts.invalid
    }

    /// Reruns the preview checks first when they are off.
    pub fn start_jobs(&self) -> Result<(apply::Batch, Report), Box<Report>> {
        let (checked, plan) = if self.check {
            (None, self.plan.clone())
        } else {
            let (statuses, plan) = self.plan_rows(&self.rows, true);
            (Some(statuses), Arc::new(plan))
        };
        let mut report = Report::default();
        for (i, row) in self.rows.iter().enumerate() {
            if row.own { report.own.push(row.old.clone()); }
            let status = checked.as_ref().map_or(row.status, |s| s[i]);
            match status.problem {
                Some(Problem::Duplicate) if !self.skip_problems => report.blocked.push(row.old.clone()),
                Some(Problem::Overwrites) => report.taken.push(row.old.clone()),
                Some(_) if status.change != Change::None => report.skipped.push(row.old.clone()),
                _ => {}
            }
        }
        if !report.blocked.is_empty() {
            crate::diag::debug!("start stopped by {} conflicts", report.blocked.len());
            return Err(Box::new(report));
        }
        let jobs: Vec<_> = plan.order.iter().map(|&i| {
            let r = &self.rows[i];
            let entry = &self.entries[r.entry];
            Job { id: entry.id, dir: entry.dir.clone(), old: r.old.clone(), new: r.new.clone() }
        }).collect();
        report.of = jobs.len();
        let rules = self.active.as_ref().unwrap_or(&self.rules);
        crate::diag::debug!(
            "start: {} of {} rows, {} in cycles, replace {}, swap {}, insert {}, preview check {}, skip conflicts {}, only marked {}",
            jobs.len(), self.rows.len(), plan.groups.iter().filter(|g| g.cycle).map(|g| g.range.len()).sum::<usize>(),
            rules.replace.on, rules.swap.on, rules.insert.on, self.check, self.skip_problems, self.only_marked.is_some()
        );
        Ok((apply::Batch { jobs, plan, conflicts: self.identity_conflicts.clone() }, report))
    }

    /// The caller reads the folder again.
    pub fn finish_start(&mut self, mut report: Report, out: Outcome) -> Report {
        report.renamed = out.done.len();
        report.cancelled = out.cancelled;
        report.recovery = out.stranded.iter().map(|(job, _)| job.recovery_text()).collect();
        report.ambiguous = out.ambiguous;
        report.warnings = out.warnings;
        report.failed = out.failed.into_iter().map(|(j, e)| (j.dir.join(j.old).display().to_string(), crate::failure::text(&e))).collect();
        report.guarded = out.guarded.into_iter().map(|(j, folder)| (j.old, folder)).collect();
        let mut changes = out.done;
        changes.extend(out.stranded.into_iter().map(|(job, _)| job));
        if !changes.is_empty() {
            self.follow_renames(&changes);
            self.history.push(Arc::new(changes));
        }
        report
    }

    /// Every old name is looked up among the names before the run, so in a swap (a -> b, b -> a)
    /// each file takes its own new name and the first one is not renamed twice.
    fn follow_renames(&mut self, done: &[Job]) {
        if !self.dropped && self.only_marked.is_none() { return; }
        let new_names: std::collections::HashMap<(&std::path::Path, &str), &str> = done.iter().map(|j| ((j.dir.as_path(), j.old.as_str()), j.new.as_str())).collect();
        if self.dropped {
            for e in Arc::make_mut(&mut self.entries) {
                if let Some(new) = new_names.get(&(e.dir.as_path(), e.name.as_str())) {
                    e.name = new.to_string();
                }
            }
        }
        if let Some(set) = &mut self.only_marked {
            let moved: Vec<(PathBuf, PathBuf)> = done.iter().map(|j| (j.dir.join(&j.old), j.dir.join(&j.new))).filter(|(old, _)| set.contains(old)).collect();
            for (old, _) in &moved {
                set.remove(old);
            }
            for (_, new) in moved {
                set.insert(new);
            }
        }
    }

    pub fn finish_recovery(&mut self, out: &Outcome) {
        let changes: Vec<_> = out.moves().cloned().collect();
        if changes.is_empty() { return; }
        self.follow_renames(&changes);
        let mut actual: std::collections::HashMap<_, _> = changes.iter().map(|j| ((j.dir.clone(), j.old.clone(), j.id), &j.new)).collect();
        for run in self.history.iter_mut().rev() {
            if actual.is_empty() { break; }
            Arc::make_mut(run).retain_mut(|j| {
                if let Some(name) = actual.remove(&(j.dir.clone(), j.new.clone(), j.id)) { j.new.clone_from(name); }
                j.old != j.new
            });
        }
        self.history.retain(|run| !run.is_empty());
    }

    pub fn finish_undo(&mut self, steps: Vec<Outcome>) -> Outcome {
        let mut out = Outcome::default();
        let total = self.history.iter().map(|run| run.len()).sum();
        for step in steps {
            let run = self.history.pop().expect("undo run");
            if step.incomplete() {
                self.history.push(run);
                self.finish_recovery(&step);
            } else {
                self.follow_renames(&step.done);
            }
            out.append(step);
        }
        out.total = total;
        out
    }
}
