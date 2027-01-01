// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

mod custom;
pub(crate) mod help;
mod double_click;
mod kit;
mod list;
mod menu;
mod notes;
mod panel;
mod pointer_return;
mod screens;
mod settings;
mod shellicons;
mod tree;
mod update;
mod view;

use crate::apply::Outcome;
use crate::check::Restrictions;
use crate::config::{Config, Saved};
use crate::lang::t;
use crate::session::{Report, Session};
use eframe::egui;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use view::Function;

static INSTALLER_CLOSE: AtomicBool = AtomicBool::new(false);
const PREVIOUS_DATA: &str = "BRENAME_PREVIOUS_DATA";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Columns {
    Both,
    Old,
    New,
}

enum Dialog {
    Report(Report),
    Undone(Outcome, list::BackAction),
    Recovery(std::sync::Arc<crate::recovery::Recovery>),
    Restrictions(Restrictions),
    /// Size and fixed width of the list while the dialog is open.
    Font(f32, bool),
    /// "Auf Standard zurücksetzen" of a settings section.
    Reset(usize),
    Restore(PathBuf),
    /// (portable, existing): into the program folder (true) or to AppData; `existing` when
    /// settings are already there.
    MoveData(bool, bool),
    OldDataToBin,
    Profile(custom::ProfileDlg),
    Exit,
    About,
    Update,
    Protected(PathBuf),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Main,
    Settings,
}

struct LoadJob {
    folder: PathBuf,
    dropping: bool,
    generation: u64,
    reader: std::thread::JoinHandle<Session>,
    started: std::time::Instant,
    cancelled: std::sync::Arc<AtomicBool>,
}

pub struct App {
    cfg: Config,
    page: Page,
    settings_tab: usize,
    settings_query: String,
    shortcut_filter: String,
    exit_confirmed: bool,
    exit_after_run: bool,
    restart_after_exit: bool,
    menu_peek: bool,
    protection_shown: bool,
    /// Cleared when anything else happens while Alt is held.
    alt_down: bool,
    alt_clean: bool,
    session: Session,
    extended: bool,
    views: view::Views,
    tree: tree::Tree,
    folder_text: String,
    pending_folder: Option<PathBuf>,
    folder_error: Option<String>,
    instant: bool,
    stale: bool,
    rules_key: u64,
    listing_key: u64,
    load_job: Option<LoadJob>,
    load_again: bool,
    next_drop: Option<Vec<PathBuf>>,
    run: Option<list::Run>,
    /// (reload count at its start, worker, start time)
    preview_job: Option<(u64, std::thread::JoinHandle<crate::session::Session>, std::time::Instant)>,
    preview_again: bool,
    /// Counts reloads of the list: a preview started before one belongs to rows that are gone.
    reloads: u64,
    columns: Columns,
    /// Bumped by "Spalten zurücksetzen": the table starts over with its own widths.
    table_id: u32,
    /// The name columns as shares of the room of the list, kept while the window changes its
    /// width (name, preview, folder); with the `table_id` they belong to.
    col_share: (u32, [f32; 3]),
    /// The room of the list in the last frame, and a counter that sets the widths anew from
    /// `col_share` when it changes.
    table_room: (f32, u32),
    jumped_row: Option<usize>,
    scroll_to: Option<usize>,
    dialog: Option<Dialog>,
    update: update::State,
    last_check: i64,
    /// Built each frame, so it follows the language.
    note: Option<Box<dyn Fn() -> String>>,
    /// "Unterordner" and its number of levels; the listing gets 0 levels while it is off.
    subfolders: bool,
    levels: usize,
    folded: std::collections::HashSet<view::Area>,
    toasts: Vec<notes::Note>,
    explorer_job: Option<std::thread::JoinHandle<anyhow::Result<()>>>,
    left_min: f32,
    left_want: f32,
    left_floor: f32,
    left_squeezed: bool,
    in_settings: bool,
    /// From the top; `Area::List` is the row with Start.
    order: Vec<view::Area>,
    block_drag: Option<BlockDrag>,
    block_h: std::collections::HashMap<view::Area, f32>,
    customizing: bool,
    fn_drag: Option<custom::FnDrag>,
    tray_rect: egui::Rect,
    column_rect: egui::Rect,
    bar_rect: egui::Rect,
    bar_w: std::collections::HashMap<view::Function, f32>,
}

#[derive(Clone, Copy)]
struct BlockDrag {
    block: view::Area,
    grab: f32,
}

const DEFAULT_BLOCK_ORDER: [view::Area; 6] = [view::Area::List, view::Area::Files, view::Area::Edit, view::Area::Number, view::Area::Cleanup, view::Area::Case];

fn order_from(keys: &[String]) -> Vec<view::Area> {
    let mut order: Vec<view::Area> = Vec::new();
    for a in keys.iter().filter_map(|k| view::Area::from_key(k)) {
        if !order.contains(&a) {
            order.push(a);
        }
    }
    for (i, a) in DEFAULT_BLOCK_ORDER.iter().enumerate() {
        if !order.contains(a) {
            let at = if i == 0 { 0 } else { order.iter().position(|b| *b == DEFAULT_BLOCK_ORDER[i - 1]).map_or(order.len(), |p| p + 1) };
            order.insert(at, *a);
        }
    }
    order
}

fn factory_session() -> Session {
    let mut s = Session::default();
    s.rules.existing.width = 3;
    s.rules.insert.pos = 1;
    s
}

/// The color modes of the settings: value in the configuration, German, English.
pub(super) const THEMES: [(&str, &str, &str); 3] = [("", "System", "System"), ("light", "Hell", "Light"), ("dark", "Dunkel", "Dark")];

pub(super) fn apply_theme(ctx: &egui::Context, theme: &str) {
    ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(match theme {
        "light" => egui::SystemTheme::Light,
        "dark" => egui::SystemTheme::Dark,
        _ => egui::SystemTheme::SystemDefault,
    }));
    ctx.set_theme(match theme {
        "light" => egui::ThemePreference::Light,
        "dark" => egui::ThemePreference::Dark,
        _ => egui::ThemePreference::System,
    });
}

pub(super) fn apply_on_top(ctx: &egui::Context, on: bool) {
    ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(if on { egui::WindowLevel::AlwaysOnTop } else { egui::WindowLevel::Normal }));
}

fn windows_dir() -> PathBuf {
    PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into()))
}

fn readable_folder(path: &std::path::Path, create: bool) -> anyhow::Result<()> {
    match std::fs::read_dir(path) {
        Ok(_) => Ok(()),
        Err(e) if create && e.kind() == std::io::ErrorKind::NotFound => {
            std::fs::create_dir_all(path)?;
            std::fs::read_dir(path)?;
            Ok(())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotADirectory => anyhow::bail!(t("Der Pfad führt zu einer Datei.", "The path points to a file.")),
        Err(e) => Err(e.into()),
    }
}

fn show_folder(path: &std::path::Path, create: bool) -> anyhow::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
    use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW};
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    readable_folder(path, create)?;
    let folder: Vec<u16> = path.join("").as_os_str().encode_wide().chain([0]).collect();
    let verb = crate::wide("open");
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC;
    info.lpVerb = verb.as_ptr();
    info.lpFile = folder.as_ptr();
    info.nShow = SW_SHOWNORMAL;
    let status = unsafe { CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32) };
    if status < 0 {
        return Err(std::io::Error::from_raw_os_error(status).into());
    }
    let failed = unsafe { ShellExecuteExW(&mut info) } == 0;
    let error = failed.then(std::io::Error::last_os_error);
    unsafe { CoUninitialize() };
    if let Some(error) = error {
        return Err(error.into());
    }
    Ok(())
}

fn downloads() -> Option<PathBuf> {
    crate::config::known_folder(&windows_sys::Win32::UI::Shell::FOLDERID_Downloads).filter(|p| p.is_dir())
}

fn state_hash(parts: &[&dyn std::fmt::Debug]) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for p in parts {
        format!("{p:?}").hash(&mut h);
    }
    h.finish()
}

impl App {
    fn new(cc: &eframe::CreationContext, mut cfg: Config) -> Self {
        screens::watch(cc);
        if let Ok(old) = std::env::var(PREVIOUS_DATA) {
            let from_portable = matches!(crate::backup::location(), crate::backup::Location::AppData(_));
            if crate::backup::switch_target(from_portable).is_ok_and(|dir| dir == std::path::Path::new(&old)) {
                cfg.window.old_data = old;
            }
        }
        style(&cc.egui_ctx);
        egui_extras::install_image_loaders(&cc.egui_ctx);
        apply_theme(&cc.egui_ctx, &cfg.theme);
        apply_on_top(&cc.egui_ctx, cfg.window.always_on_top);
        let extended = match cfg.window.start_view.as_str() {
            "extended" => true,
            "last" => cfg.window.extended,
            _ => false,
        };
        let views = view::Views::from_config(&cfg.view);
        let folded = cfg.window.folded.iter().filter_map(|k| view::Area::from_key(k)).collect();
        let last_folder = cfg.last.as_ref().map(|l| l.folder.clone()).filter(|f| f.is_dir());
        let mut app = App {
            cfg,
            page: Page::Main,
            settings_tab: 0,
            settings_query: String::new(),
            shortcut_filter: String::new(),
            exit_confirmed: false,
            exit_after_run: false,
            restart_after_exit: false,
            menu_peek: false,
            protection_shown: false,
            alt_down: false,
            alt_clean: false,
            folder_text: String::new(),
            pending_folder: None,
            folder_error: None,
            session: factory_session(),
            extended,
            views,
            tree: tree::Tree::default(),
            instant: true,
            stale: false,
            rules_key: 0,
            listing_key: 0,
            load_job: None,
            load_again: false,
            next_drop: None,
            run: None,
            preview_job: None,
            preview_again: false,
            reloads: 0,
            columns: Columns::Both,
            table_id: 0,
            col_share: (0, list::COL_SHARES),
            table_room: (0.0, 0),
            jumped_row: None,
            scroll_to: None,
            dialog: None,
            update: Default::default(),
            last_check: 0,
            note: None,
            subfolders: false,
            levels: 3,
            folded,
            toasts: Vec::new(),
            explorer_job: None,
            left_min: 380.0,
            left_want: 0.0,
            left_floor: 380.0,
            left_squeezed: false,
            in_settings: false,
            order: Vec::new(),
            block_drag: None,
            block_h: Default::default(),
            customizing: false,
            fn_drag: None,
            tray_rect: egui::Rect::NOTHING,
            column_rect: egui::Rect::NOTHING,
            bar_rect: egui::Rect::NOTHING,
            bar_w: std::collections::HashMap::new(),
        };
        app.order = order_from(&app.cfg.window.order);
        // The saved values first: anything below may save, which writes the window's values.
        if app.cfg.window.keep_values {
            if let Some(saved) = app.cfg.last.clone() {
                app.restore(saved);
            }
        }
        app.session.rules.switch_off();
        let ctx = cc.egui_ctx.clone();
        crate::installer_window::on_close(move || {
            crate::diag::info!("the setup asks to close");
            INSTALLER_CLOSE.store(true, Ordering::Relaxed);
            ctx.request_repaint();
        });
        let start = std::env::args_os().nth(1).map(PathBuf::from).filter(|p| p.is_dir()).map(|p| std::path::absolute(&p).unwrap_or(p));
        app.session.folder = start.or(last_folder).or_else(downloads).or_else(|| std::env::current_dir().ok()).unwrap_or_default();
        app.session.listing.show_hidden = app.cfg.window.show_hidden;
        app.session.listing.show_system = app.cfg.window.show_system;
        app.session.listing.never_exts = app.cfg.window.never_exts.clone();
        app.session.listing.depth = if app.subfolders { app.levels } else { 0 };
        app.folder_text = app.session.folder.display().to_string();
        app.take_view();
        app.reload_later();
        app.check_updates_on_start(&cc.egui_ctx);
        app
    }

    fn rules_key(&self) -> u64 {
        let s = &self.session;
        state_hash(&[&s.active, &s.hidden_options, &s.split, &s.target, &s.sort, &s.hide_name, &s.hide_ext, &s.restrictions, &s.check, &s.skip_problems, &s.only_marked.as_ref().map(|m| m.len())])
    }

    /// The values of hidden functions stay and act again once they show.
    fn take_view(&mut self) {
        let v = |f| self.views.shows(f, self.extended);
        let mut r = self.session.rules.clone();
        // An empty "Suchen" replaces the whole name; without "$" in view all files would get one name.
        if !v(Function::Replace) || (!v(Function::Number) && r.replace.find.is_empty()) {
            r.replace.on = false;
        }
        if !v(Function::ReplaceOptions) {
            let d = crate::rules::Replace::default();
            let p = &mut r.replace;
            (p.from, p.once, p.whole_word, p.case_sensitive, p.keep_case, p.overlay, p.swap, p.trim) = (d.from, d.once, d.whole_word, d.case_sensitive, d.keep_case, d.overlay, d.swap, d.trim);
        }
        if !v(Function::Insert) {
            r.insert.on = false;
        }
        if !v(Function::InsertOptions) {
            let i = &mut r.insert;
            (i.fill, i.overlay, i.keep_case) = (String::new(), false, false);
        }
        if !v(Function::Swap) {
            r.swap.on = false;
        }
        let dn = crate::number::Number::default();
        if !v(Function::Number) {
            // Without the function, "$" stays as it is.
            r.number.marker.clear();
        }
        if !v(Function::NumberFormat) {
            let n = &mut r.number;
            (n.system, n.digits, n.lead) = (dn.system, dn.digits.clone(), dn.lead.clone());
        }
        if !v(Function::NumberText) {
            let n = &mut r.number;
            (n.before, n.after, n.thousands) = (dn.before, dn.after, dn.thousands);
        }
        if !v(Function::Pad) {
            r.existing.pad = false;
        }
        if !v(Function::Existing) {
            (r.existing.renumber, r.existing.calc) = (false, false);
        }
        let c = &mut r.cleanup;
        if !v(Function::Spaces) {
            (c.underscore, c.underscore_between, c.unneeded_space, c.spaces, c.accents) = (false, false, false, false, false);
        }
        if !v(Function::KillChars) {
            (c.kill_number, c.kill_letters_on) = (false, false);
        }
        if !v(Function::Hex) {
            (c.hex, c.unhex) = (false, false);
        }
        if !v(Function::Case) {
            r.case.first = crate::rules::CaseFirst::Leave;
            r.case.then = crate::rules::CaseThen::Leave;
        }
        if !v(Function::CaseNames) {
            r.case.names = false;
        }
        self.session.hidden_options = crate::session::HiddenOptions { hide: !v(Function::Hide), only_marked: !v(Function::OnlyMarked) };
        self.session.active = Some(r);
    }

    fn listing_key(&self) -> u64 {
        state_hash(&[&self.session.listing])
    }

    fn saved(&self) -> Saved {
        let s = &self.session;
        Saved {
            folder: s.folder.to_str().map(PathBuf::from).unwrap_or_default(),
            listing: s.listing.clone(),
            subfolders: self.subfolders,
            levels: self.levels,
            hide_name: s.hide_name.clone(),
            hide_ext: s.hide_ext.clone(),
            split: s.split.clone(),
            target: Some(s.target),
            rules: s.rules.clone(),
            sort: s.sort.clone(),
            restrictions: s.restrictions.clone(),
            check: s.check,
            skip_problems: s.skip_problems,
            instant: self.instant,
            columns: match self.columns {
                Columns::Both => "both",
                Columns::Old => "old",
                Columns::New => "new",
            }
            .into(),
        }
    }

    fn restore(&mut self, v: Saved) {
        let s = &mut self.session;
        s.listing = v.listing;
        s.hide_name = v.hide_name;
        s.hide_ext = v.hide_ext;
        s.split = v.split;
        s.target = v.target.unwrap_or(crate::split::Target::Name);
        s.rules = v.rules;
        s.sort = v.sort;
        s.restrictions = v.restrictions;
        s.check = v.check;
        s.skip_problems = v.skip_problems;
        self.subfolders = v.subfolders;
        self.levels = v.levels.max(1);
        self.instant = v.instant;
        self.columns = match v.columns.as_str() {
            "old" => Columns::Old,
            "new" => Columns::New,
            _ => Columns::Both,
        };
    }

    fn save_settings(&mut self) -> std::io::Result<()> {
        self.cfg.window.extended = self.extended;
        self.cfg.window.folded = view::Area::ALL.iter().filter(|a| self.folded.contains(a)).map(|a| a.key().to_string()).collect();
        self.cfg.window.order = self.order.iter().map(|a| a.key().to_string()).collect();
        self.cfg.last = Some(self.saved());
        self.cfg.save()
    }

    fn save(&mut self) {
        if let Err(e) = self.save_settings() {
            let home = crate::config::home();
            let e = crate::guard::explain(anyhow::Error::from(e), &home);
            if let Some(folder) = crate::guard::blocked(&e) {
                if !self.protection_shown && self.dialog.is_none() {
                    self.protection_shown = true;
                    self.dialog = Some(Dialog::Protected(folder));
                }
            }
            let e = crate::failure::line(&e);
            self.note = Some(Box::new(move || crate::tf!("Einstellungen nicht gespeichert: {}", "Settings not saved: {}", e)));
        }
    }

    fn shows(&self, f: view::Function) -> bool {
        self.views.shows(f, self.extended)
    }

    fn open_in_explorer(&mut self, path: &std::path::Path, create: bool) {
        if self.explorer_job.is_some() {
            return;
        }
        let path = path.to_owned();
        self.explorer_job = Some(std::thread::spawn(move || {
            use anyhow::Context;
            show_folder(&path, create)
                .with_context(|| crate::tf!("Ordner \"{}\" konnte nicht geöffnet werden", "Could not open folder \"{}\"", path.display()))
        }));
    }

    fn explorer_done(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.explorer_job else { return };
        if !job.is_finished() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
            return;
        }
        if let Some(job) = self.explorer_job.take() {
            let result = job.join().unwrap_or_else(|_| Err(anyhow::anyhow!(t("Der Ordner konnte nicht geöffnet werden.", "Could not open the folder."))));
            if let Err(e) = result {
                self.note_error(&e);
            }
        }
    }

    fn open_folder(&mut self, folder: PathBuf) {
        self.folder_text = folder.display().to_string();
        self.check_folder(folder);
    }

    fn check_folder(&mut self, folder: PathBuf) {
        if folder.as_os_str().is_empty() {
            self.folder_error = Some(t("Einen Ordnerpfad eingeben.", "Enter a folder path.").into());
            return;
        }
        self.folder_error = None;
        self.pending_folder = Some(std::path::absolute(&folder).unwrap_or(folder));
        self.next_drop = None;
        self.reload_later();
    }

    fn cancel_folder(&mut self) {
        self.folder_text = self.session.folder.display().to_string();
        let checking = self.pending_folder.take().is_some();
        let failed = self.folder_error.take().is_some();
        if checking || failed || self.stale {
            self.reload_later();
        }
    }

    fn folder_unconfirmed(&self) -> bool {
        self.pending_folder.is_some() || self.folder_error.is_some() || self.folder_text != self.session.folder.to_string_lossy()
    }

    fn refresh(&mut self) {
        self.tree.refresh();
        if self.load_job.as_ref().is_some_and(|job| job.dropping || self.session.dropped) {
            self.load_again = true;
        } else {
            self.reload_later();
        }
    }

    fn page_anchor(&self) -> &'static str {
        let anchor = if self.page == Page::Settings {
            ["settings-general", "settings-appearance", "settings-view", "settings-log", "shortcuts"][self.settings_tab.min(4)]
        } else if self.customizing {
            "customize"
        } else {
            "main-window"
        };
        debug_assert!(help::ANCHORS.contains(&anchor));
        anchor
    }

    fn reload_later(&mut self) {
        self.after_reload();
        if let Some(job) = &self.load_job {
            job.cancelled.store(true, Ordering::Relaxed);
            self.load_again = true;
            return;
        }
        let mut s = self.session.snapshot();
        if let Some(folder) = &self.pending_folder {
            s.folder = folder.clone();
            s.dropped = false;
        }
        let folder = s.folder.clone();
        let paths = self.next_drop.take();
        let dropping = paths.is_some();
        s.error = None;
        let cancelled = std::sync::Arc::new(AtomicBool::new(false));
        let stop = cancelled.clone();
        let reader = std::thread::spawn(move || {
            match paths {
                Some(files) => s.drop_files(&files),
                None => s.reload_until(&|| stop.load(Ordering::Relaxed)),
            }
            s
        });
        self.load_job = Some(LoadJob { folder, dropping, generation: self.reloads, reader, started: std::time::Instant::now(), cancelled });
    }

    fn load_done(&mut self, ctx: &egui::Context) -> bool {
        let Some(LoadJob { reader: job, .. }) = &self.load_job else { return true };
        if !job.is_finished() {
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
            return false;
        }
        if let Some(LoadJob { generation: reloads, reader: job, .. }) = self.load_job.take() {
            let result = job.join();
            if reloads == self.reloads {
                match result {
                    Ok(loaded) => {
                        if self.pending_folder.take().is_some() {
                            if let Some(error) = loaded.error {
                                self.folder_error = Some(error);
                                self.stale = true;
                                ctx.request_repaint();
                                return true;
                            }
                            self.session.folder = loaded.folder.clone();
                            self.folder_text = self.session.folder.display().to_string();
                        }
                        self.session.dropped = loaded.dropped;
                        self.session.take_loaded(loaded);
                        self.jumped_row = None;
                    }
                    Err(_) => {
                        self.stale = true;
                        let error = t("Der Ordner konnte nicht gelesen werden.", "Could not read the folder.").to_owned();
                        if self.pending_folder.take().is_some() {
                            self.folder_error = Some(error);
                        } else {
                            self.session.error = Some(error);
                        }
                    }
                }
                ctx.request_repaint();
            }
        }
        if std::mem::take(&mut self.load_again) {
            self.reload_later();
            ctx.request_repaint();
            return false;
        }
        true
    }

    fn after_reload(&mut self) {
        self.reloads += 1;
        self.preview_again = false;
        self.stale = false;
        self.jumped_row = None;
        self.rules_key = self.rules_key();
        self.listing_key = self.listing_key();
    }

    fn preview_later(&mut self) {
        if self.preview_job.is_some() {
            self.preview_again = true;
            return;
        }
        let mut s = self.session.snapshot();
        self.preview_job = Some((self.reloads, std::thread::spawn(move || {
            s.preview();
            s
        }), std::time::Instant::now()));
    }

    fn preview_done(&mut self, ctx: &egui::Context) {
        let Some((_, job, _)) = &self.preview_job else { return };
        if !job.is_finished() {
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
            return;
        }
        if let Some((reloads, job, _)) = self.preview_job.take() {
            if let Ok(previewed) = job.join() {
                if reloads == self.reloads {
                    self.session.take_preview(previewed);
                    self.jumped_row = None;
                }
            }
        }
        if std::mem::take(&mut self.preview_again) {
            self.preview_later();
            ctx.request_repaint();
        }
    }

    fn previewing(&self) -> bool {
        self.load_job.is_some() || self.preview_job.is_some() || self.preview_again
    }

    fn follow_changes(&mut self, ctx: &egui::Context) {
        if self.run.is_some() || !self.load_done(ctx) {
            return;
        }
        self.preview_done(ctx);
        if self.listing_key() != self.listing_key {
            if self.instant {
                self.refresh();
            } else {
                self.stale = true;
            }
            return;
        }
        let k = self.rules_key();
        if k != self.rules_key {
            if self.instant {
                self.preview_later();
                self.rules_key = k;
                self.jumped_row = None;
                ctx.request_repaint();
            } else {
                self.stale = true;
            }
        }
    }

    fn reset_left(&mut self) {
        self.left_min = 380.0;
        self.left_floor = 380.0;
    }

    fn dropped(&mut self, ctx: &egui::Context) {
        let paths: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if paths.is_empty() || self.run.is_some() {
            return;
        }
        if let [one] = paths.as_slice() {
            if one.is_dir() {
                self.open_folder(one.clone());
                return;
            }
        }
        self.load_drop(paths);
    }

    fn load_drop(&mut self, paths: Vec<PathBuf>) {
        self.pending_folder = None;
        self.folder_error = None;
        self.folder_text = self.session.folder.display().to_string();
        self.next_drop = Some(paths);
        self.reload_later();
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if self.dialog.is_some() {
            return;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F1)) {
            help::open(Some(self.page_anchor()));
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Comma)) {
            self.page = if self.page == Page::Settings { Page::Main } else { Page::Settings };
        }
        if self.page != Page::Main {
            return;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F2)) {
            self.extended = !self.extended;
            // The other view may need less room; its rows raise the minimum again if not.
            self.reset_left();
        }
        if self.run.is_none() && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F5)) {
            self.refresh();
        }
        if self.customizing && self.fn_drag.is_none() && self.block_drag.is_none() && !kit::list_open(ctx) && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.customizing = false;
        }
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        self.update_frame(ctx);
        let Some(d) = &mut self.dialog else { return };
        let close = match d {
            Dialog::Report(r) => list::report_dialog(ctx, r),
            Dialog::Recovery(record) => match list::recovery_dialog(ctx, record) {
                Some(true) => {
                    let record = record.clone();
                    self.spawn_recovery(record);
                    true
                }
                Some(false) => true,
                None => false,
            },
            Dialog::Undone(o, action) => list::undone_dialog(ctx, o, *action),
            Dialog::Font(size, mono) => match list::font_dialog(ctx, size, mono) {
                Some(true) => {
                    (self.cfg.window.list_size, self.cfg.window.list_mono) = (*size, *mono);
                    self.save();
                    true
                }
                Some(false) => true,
                None => false,
            },
            Dialog::Restrictions(r) => match list::restrictions_dialog(ctx, r) {
                Some(true) => {
                    self.session.restrictions = r.clone();
                    true
                }
                Some(false) => true,
                None => false,
            },
            Dialog::Reset(tab) => {
                let tab = *tab;
                match list::confirm_dialog(ctx, "reset", t("Auf Standard zurücksetzen?", "Reset to defaults?"), &crate::tf!("Gilt für alle Einstellungen unter \"{}\".", "Applies to all settings under \"{}\".", settings::section_name(tab)), t("Zurücksetzen", "Reset"), false) {
                    Some(true) => {
                        self.dialog = None;
                        self.reset_section(ctx, tab);
                        return;
                    }
                    Some(false) => true,
                    None => false,
                }
            }
            Dialog::Restore(file) => {
                let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let text = crate::tf!(
                    "Alle Einstellungen werden ersetzt durch\n{}\n\nDer jetzige Stand wird vorher gesichert.",
                    "All settings will be replaced by\n{}\n\nThe current state is backed up first.",
                    name
                );
                match list::confirm_dialog(ctx, "restore", t("Einstellungen wiederherstellen?", "Restore the settings?"), &text, t("Wiederherstellen", "Restore"), true) {
                    Some(true) => {
                        let file = file.clone();
                        self.dialog = None;
                        self.restore_backup(ctx, &file);
                        return;
                    }
                    Some(false) => true,
                    None => false,
                }
            }
            Dialog::MoveData(portable, existing) => {
                let (portable, existing) = (*portable, *existing);
                let target = crate::backup::switch_target(portable).unwrap_or_default();
                let text = if existing {
                    crate::tf!("Es gibt schon Einstellungen in\n{}\n\n\"Aktuelle kopieren\" ersetzt sie.\n\"Vorhandene verwenden\" lädt sie.\n\nbrename startet danach neu.", "There are already settings in\n{}\n\n\"Copy current\" replaces them.\n\"Use existing\" loads them.\n\nbrename restarts afterwards.", target.display())
                } else {
                    crate::tf!("Einstellungen, Protokolle und Sicherungen\nwerden kopiert nach\n{}", "Settings, logs and backups\nwill be copied to\n{}", target.display())
                };
                let choice = kit::dialog(ctx, "move-data", |ui| {
                    let (enter, esc) = kit::dialog_keys(ui, "move-data");
                    kit::dialog_content(ui, t("Speicherort wechseln?", "Change the data location?"), |ui| { ui.label(&text); });
                    let (copy, reuse, cancel) = if existing {
                        kit::dialog_buttons_three(ui, t("Aktuelle kopieren", "Copy current"), t("Vorhandene verwenden", "Use existing"), t("Abbrechen", "Cancel"), esc)
                    } else {
                        let (copy, cancel) = kit::dialog_buttons(ui, t("Kopieren und neu starten", "Copy and restart"), true, Some(t("Abbrechen", "Cancel")), enter, esc);
                        (copy, false, cancel)
                    };
                    if copy { Some(1) } else if reuse { Some(2) } else if cancel { Some(0) } else { None }
                });
                match choice {
                    Some(1) => { self.dialog = None; self.move_data(ctx, portable, existing); return; }
                    Some(2) => { self.dialog = None; self.switch_data(ctx, || crate::backup::reuse_data(portable)); return; }
                    Some(_) => true,
                    None => false,
                }
            }
            Dialog::OldDataToBin => {
                let old = PathBuf::from(&self.cfg.window.old_data);
                let text = crate::tf!(
                    "Nur die Dateien von brename aus\n{}",
                    "Only the files of brename from\n{}",
                    old.display()
                );
                match list::confirm_dialog(ctx, "old-data", t("Dateien in den Papierkorb verschieben?", "Move files to the Recycle Bin?"), &text, t("In den Papierkorb", "Move to Recycle Bin"), true) {
                    Some(true) => {
                        let result = crate::backup::remove_old_data(&old, &self.cfg.data_folder());
                        self.note_recycle_result(old, &result);
                        if result.is_ok() {
                            self.cfg.window.old_data.clear();
                            self.save();
                        }
                        true
                    }
                    Some(false) => true,
                    None => false,
                }
            }
            Dialog::Profile(p) => {
                let mut p = std::mem::replace(p, custom::ProfileDlg::Delete(usize::MAX));
                let done = self.profile_dialog(ctx, &mut p);
                // The dialog may have opened another one (or none), which stays.
                if let Some(Dialog::Profile(slot)) = &mut self.dialog {
                    *slot = p;
                }
                done
            }
            Dialog::About => list::about_dialog(ctx),
            Dialog::Update => self.update_dialog(ctx),
            Dialog::Protected(folder) => list::protected_dialog(ctx, folder),
            Dialog::Exit => match list::confirm_dialog(ctx, "exit", t("brename beenden?", "Exit brename?"), "", t("Beenden", "Exit"), true) {
                Some(true) => {
                    self.exit_confirmed = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    true
                }
                Some(false) => true,
                None => false,
            },
        };
        if close {
            self.dialog = None;
        }
    }

    fn closing(&mut self, ctx: &egui::Context) {
        if !ctx.input(|i| i.viewport().close_requested()) {
            return;
        }
        // The installer's close and a close during a run still pass.
        if self.dialog.is_some() && !self.exit_confirmed && self.run.is_none() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            return;
        }
        if self.cfg.window.confirm_exit && !self.exit_confirmed {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if ctx.input(|i| i.viewport().minimized == Some(true)) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            }
            self.dialog = Some(Dialog::Exit);
        } else if let Some(run) = &self.run {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.exit_confirmed = true;
            self.exit_after_run = true;
            run.cancel();
        }
    }

    fn track_window(&mut self, ctx: &egui::Context) {
        let (minimized, maximized, inner, outer) = ctx.input(|i| {
            let v = i.viewport();
            (v.minimized.unwrap_or(false), v.maximized.unwrap_or(false), v.inner_rect, v.outer_rect)
        });
        if minimized {
            return;
        }
        self.cfg.window.maximized = maximized;
        if let (false, Some(inner), Some(outer)) = (maximized, inner, outer) {
            self.cfg.window.rect = Some([outer.min.x, outer.min.y, inner.width(), inner.height()]);
        }
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if INSTALLER_CLOSE.load(Ordering::Relaxed) && !self.exit_confirmed {
            self.exit_confirmed = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        self.closing(ctx);
        self.run_done(ctx);
        if self.exit_after_run && self.run.is_none() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = &ui.ctx().clone();
        kit::follow_accent(ctx);
        double_click::follow_windows(ctx);
        self.take_view();
        self.track_window(ctx);
        self.menu_keys(ctx);
        self.handle_shortcuts(ctx);
        let p = kit::colors_ctx(ctx);
        let title = if self.extended { t("brename - erweiterte Ansicht", "brename - extended view") } else { "brename" };
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.into()));
        self.menu_bar(ui);
        let opened = self.page == Page::Settings && !self.in_settings;
        self.in_settings = self.page == Page::Settings;
        if self.page == Page::Settings {
            if opened {
                ctx.memory_mut(|m| m.request_focus(settings::search_id()));
            }
            egui::Panel::left("settings-nav").exact_size(260.0).resizable(false).frame(egui::Frame::new().fill(p.side).inner_margin(10)).show(ui, |ui| self.settings_nav(ui));
            let room = egui::CentralPanel::default().frame(egui::Frame::new().fill(p.bg)).show(ui, |ui| self.settings_page(ui)).response.rect;
            self.dialogs(ctx);
            self.notes_frame(ctx, room);
            return;
        }
        self.dropped(ctx);
        if self.customizing {
            self.custom_drag(ctx);
        }
        self.session.listing.show_hidden = self.cfg.window.show_hidden;
        self.session.listing.show_system = self.cfg.window.show_system;
        self.session.listing.never_exts = self.cfg.window.never_exts.clone();
        shellicons::set_enabled(self.cfg.window.file_icons);
        let most = (ctx.content_rect().width() - 300.0).min(760.0).max(self.left_floor);
        let squeeze = self.left_want > most;
        let restore = self.left_squeezed;
        self.left_squeezed = squeeze;
        let mut rules = egui::Panel::left("rules").resizable(true).default_size(540.0).size_range(self.left_min..=760.0_f32.max(self.left_min));
        if squeeze || restore {
            rules = rules.exact_size(self.left_want.min(most));
        }
        let shown = rules.frame(egui::Frame::new().fill(p.side).inner_margin(egui::Margin { left: 12, right: 6, top: 12, bottom: 12 })).show(ui, |ui| self.left_column(ui));
        if !squeeze && !restore {
            self.left_want = shown.response.rect.width();
        }
        let room = egui::CentralPanel::default().frame(egui::Frame::new().fill(p.side).inner_margin(egui::Margin { left: 6, right: 12, top: 12, bottom: 12 })).show(ui, |ui| {
            if self.run.is_some() {
                ui.disable();
            }
            self.list_area(ui)
        })
        .response
        .rect;
        self.dialogs(ctx);
        self.notes_frame(ctx, room);
        self.follow_changes(ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save();
        crate::diag::info!("brename {} ended", env!("CARGO_PKG_VERSION"));
        // The data-location switch saved the settings and froze writes before requesting exit.
        if self.restart_after_exit {
            let detail = match std::env::current_exe() {
                Ok(exe) => match std::process::Command::new(&exe).env(PREVIOUS_DATA, self.cfg.data_folder()).spawn() {
                    Ok(_) => return,
                    Err(error) => format!("{}\n{}", exe.display(), crate::failure::short(&error)),
                },
                Err(error) => crate::failure::short(&error),
            };
            rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title("brename").set_description(crate::tf!(
                "Der Speicherort wurde geändert. brename konnte nicht neu starten.\n\n{}\n\nBitte brename von Hand starten.",
                "The storage location has changed. brename could not restart.\n\n{}\n\nPlease start brename manually.",
                detail
            )).show();
        }
    }
}

fn icon() -> egui::IconData {
    egui::IconData { rgba: include_bytes!("../../res/icon-64.rgba").to_vec(), width: 64, height: 64 }
}

fn max_inner_size() -> [f32; 2] {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETWORKAREA};
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    let ok = unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut r as *mut RECT).cast(), 0) } != 0;
    // The manifest makes the program DPI aware, so the area comes in pixels.
    let scale = unsafe { windows_sys::Win32::UI::HiDpi::GetDpiForSystem() } as f32 / 96.0;
    if !ok || scale <= 0.0 {
        return [1280.0, 800.0];
    }
    let (w, h) = ((r.right - r.left) as f32 / scale, (r.bottom - r.top) as f32 / scale);
    [(w * 0.9).max(800.0), (h * 0.9 - 40.0).max(480.0)]
}

pub fn run() {
    // The language of Windows until the settings are read, for a message about them.
    crate::lang::apply("");
    let cfg = Config::load();
    if let Some(error) = cfg.load_error() {
        crate::installer_window::on_close(|| std::process::exit(1));
        rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error)
            .set_title("brename")
            .set_description(crate::tf!("Einstellungen nicht lesbar:\n{}\n\nbrename wird beendet, die Datei bleibt unverändert.", "Settings not readable:\n{}\n\nbrename closes, the file stays unchanged.", error))
            .show();
        std::process::exit(1);
    }
    crate::lang::apply(&cfg.language);
    settings::start_logs(&cfg);
    crate::diag::install_panic_hook(&crate::config::home().join("dumps"));
    settings::start_backup(&cfg);
    crate::diag::info!("brename {} started, data in {}", env!("CARGO_PKG_VERSION"), crate::config::home().display());
    let w = cfg.window.clone();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("brename")
        .with_icon(std::sync::Arc::new(icon()))
        .with_min_inner_size(screens::MIN_INNER_SIZE)
        .with_maximized(w.maximized)
        .with_drag_and_drop(true);
    let mut centered = true;
    match w.rect.filter(|r| r[2] >= 400.0 && r[3] >= 300.0) {
        Some(r @ [x, y, width, height]) if screens::reachable(r, &screens::screens()) => {
            viewport = viewport.with_position([x, y]).with_inner_size([width, height]);
            centered = false;
        }
        saved => {
            let [rw, rh] = max_inner_size();
            let [width, height] = saved.map_or([1280.0, 800.0], |r| [r[2], r[3]]);
            viewport = viewport.with_inner_size([width.min(rw).max(800.0), height.min(rh).max(480.0)]);
        }
    }
    let options = eframe::NativeOptions {
        viewport,
        centered,
        event_loop_builder: Some(Box::new(|b| {
            use winit::platform::windows::EventLoopBuilderExtWindows;
            b.with_msg_hook(pointer_return::watch);
        })),
        ..Default::default()
    };
    if let Err(e) = eframe::run_native("brename", options, Box::new(move |cc| Ok(Box::new(App::new(cc, cfg))))) {
        crate::diag::error!("window not opened: {e}");
        crate::installer_window::on_close(|| std::process::exit(1));
        rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title("brename").set_description(crate::tf!(
            "Fenster lässt sich nicht öffnen:\n{}\n\nMeist fehlt die OpenGL-Unterstützung der Grafik, etwa in einer virtuellen Maschine ohne 3D-Beschleunigung. brename wird beendet.",
            "The window cannot be opened:\n{}\n\nUsually the graphics lack OpenGL support, for example in a virtual machine without 3D acceleration. brename closes.",
            e
        )).show();
        std::process::exit(1);
    }
}

fn fonts(ctx: &egui::Context) {
    let mut defs = egui::FontDefinitions::default();
    let dir = windows_dir().join("Fonts");
    let mut front = Vec::new();
    for (name, file) in [("segoe", "segoeui.ttf"), ("segoe-symbol", "seguisym.ttf"), ("segoe-emoji", "seguiemj.ttf")] {
        if let Ok(bytes) = std::fs::read(dir.join(file)) {
            defs.font_data.insert(name.into(), egui::FontData::from_owned(bytes).into());
            front.push(name.to_string());
        }
    }
    if let Some(list) = defs.families.get_mut(&egui::FontFamily::Proportional) {
        for (i, n) in front.iter().enumerate() {
            list.insert(i, n.clone());
        }
    }
    if let Some(list) = defs.families.get_mut(&egui::FontFamily::Monospace) {
        for n in front.iter().skip(1) {
            list.push(n.clone());
        }
        if let Ok(bytes) = std::fs::read(dir.join("consola.ttf")) {
            defs.font_data.insert("consolas".into(), egui::FontData::from_owned(bytes).into());
            list.insert(0, "consolas".into());
        }
    }
    if let Some(bytes) = ["YuGothR.ttc", "msgothic.ttc"].iter().find_map(|file| std::fs::read(dir.join(file)).ok()) {
        defs.font_data.insert("japanese".into(), egui::FontData::from_owned(bytes).into());
        for list in defs.families.values_mut() {
            list.push("japanese".into());
        }
    }
    let mut emoji = defs.families[&egui::FontFamily::Proportional].clone();
    if let Some(index) = emoji.iter().position(|name| name == "segoe-emoji") {
        emoji[..=index].rotate_right(1);
        let mut lowered = (*defs.font_data["segoe-emoji"]).clone();
        lowered.tweak.y_offset_factor = 0.2;
        defs.font_data.insert("segoe-emoji-lowered".into(), lowered.into());
        emoji[0] = "segoe-emoji-lowered".into();
    }
    defs.families.insert(egui::FontFamily::Name(kit::EMOJI.into()), emoji);
    let mut bold = defs.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default();
    if let Ok(bytes) = std::fs::read(dir.join("segoeuib.ttf")) {
        defs.font_data.insert("segoe-bold".into(), egui::FontData::from_owned(bytes).into());
        bold.insert(0, "segoe-bold".into());
    }
    defs.families.insert(egui::FontFamily::Name(kit::BOLD.into()), bold);
    let mut semibold = defs.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default();
    if let Ok(bytes) = std::fs::read(dir.join("seguisb.ttf")) {
        defs.font_data.insert("segoe-semibold".into(), egui::FontData::from_owned(bytes).into());
        semibold.insert(0, "segoe-semibold".into());
    }
    defs.families.insert(egui::FontFamily::Name(kit::SEMIBOLD.into()), semibold);
    ctx.set_fonts(defs);
}

fn style(ctx: &egui::Context) {
    fonts(ctx);
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    ctx.all_styles_mut(|s| {
        s.interaction.selectable_labels = false;
        s.spacing.item_spacing = egui::vec2(8.0, 6.0);
        s.spacing.button_padding = egui::vec2(11.0, 6.0);
        s.spacing.interact_size.y = 28.0;
        s.spacing.menu_margin = egui::Margin::same(6);
        // egui's default of 400 cut the sort list short without showing that more follows; the
        // window still limits the height.
        s.spacing.default_area_size.y = 2000.0;
        for (ts, size) in
            [(egui::TextStyle::Body, 14.0), (egui::TextStyle::Button, 14.0), (egui::TextStyle::Heading, 19.0), (egui::TextStyle::Small, 12.5), (egui::TextStyle::Monospace, 13.0)]
        {
            if let Some(f) = s.text_styles.get_mut(&ts) {
                f.size = size;
            }
        }
    });
    kit::apply(ctx);
}

fn number_box(ui: &mut egui::Ui, value: &mut i64, range: std::ops::RangeInclusive<i64>) -> bool {
    let before = *value;
    let (lo, hi) = (*range.start(), *range.end());
    let up = |v: i64| v.saturating_add(1).min(hi);
    let down = |v: i64| v.saturating_sub(1).max(lo);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let id = ui.next_auto_id().with("number");
        // While typing the text is kept as it is, also empty or a lone "-"; the value follows each digit.
        let mut text = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| value.to_string());
        let longest = hi.to_string().len().max(lo.to_string().len());
        let width = 12.0 + 8.0 * longest.min(8) as f32;
        let edit = egui::TextEdit::singleline(&mut text).desired_width(width).align(egui::Align2::RIGHT_CENTER).char_limit(12);
        let r = kit::field(ui, edit);
        let negative = lo < 0 && text.starts_with('-');
        text.retain(|c| c.is_ascii_digit());
        if negative {
            text.insert(0, '-');
        }
        if r.has_focus() {
            if let Ok(n) = text.parse::<i64>() {
                *value = n.clamp(lo, hi);
            }
            let (u, d) = ui.input_mut(|i| (i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp), i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown)));
            if u || d {
                *value = if u { up(*value) } else { down(*value) };
                text = value.to_string();
            }
            ui.data_mut(|d| d.insert_temp(id, text));
        } else {
            ui.data_mut(|d| d.remove::<String>(id));
        }
        if r.hovered() && r.has_focus() {
            let wheel = ui.input_mut(|i| {
                let y = i.events.iter().filter_map(|event| match event {
                    egui::Event::MouseWheel { delta, .. } => Some(delta.y),
                    _ => None,
                }).sum::<f32>();
                i.smooth_scroll_delta = egui::Vec2::ZERO;
                y
            });
            if wheel != 0.0 {
                *value = if wheel > 0.0 { up(*value) } else { down(*value) };
                ui.data_mut(|d| d.remove::<String>(id));
            }
        }
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if number_arrow(ui, true, *value < hi).clicked() {
                *value = up(*value);
                ui.data_mut(|d| d.remove::<String>(id));
            }
            if number_arrow(ui, false, *value > lo).clicked() {
                *value = down(*value);
                ui.data_mut(|d| d.remove::<String>(id));
            }
        });
    });
    *value != before
}

fn number_box_as<T: Copy + TryFrom<i64> + TryInto<i64>>(ui: &mut egui::Ui, value: &mut T, range: std::ops::RangeInclusive<i64>) -> bool {
    let mut v: i64 = (*value).try_into().unwrap_or(0);
    let changed = number_box(ui, &mut v, range);
    if changed {
        if let Ok(n) = T::try_from(v) {
            *value = n;
        }
    }
    changed
}

fn number_arrow(ui: &mut egui::Ui, up: bool, enabled: bool) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(egui::vec2(16.0, 13.0), if enabled { egui::Sense::click() } else { egui::Sense::hover() });
    if ui.is_rect_visible(rect) {
        let p = kit::colors(ui);
        if enabled && r.hovered() {
            ui.painter().rect_filled(rect, 3.0, p.hover);
        }
        let color = if enabled { ui.visuals().text_color() } else { p.muted };
        let icon = if up { kit::Icon::ChevronUp } else { kit::Icon::ChevronDown };
        kit::paint_icon(ui.painter(), egui::Rect::from_center_size(rect.center(), egui::vec2(11.0, 11.0)), icon, color);
    }
    r
}
