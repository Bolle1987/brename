// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use super::panel::{checkbox_changed, pick};
use super::view::Function;
use super::{kit, number_box_as, App, Columns, Dialog};
use crate::config::Window;
use crate::placeholders::DateTime;
use crate::apply::{Outcome, Progress};
use crate::check::{Change, Problem, Restrictions, PRESETS};
use crate::lang::t;
use crate::session::{Report, Row};
use crate::tf;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Instant;

enum RunResult {
    Rename(Report, Outcome),
    Undo(Vec<Outcome>),
    Recover(std::io::Result<Outcome>),
}

impl RunResult {
    fn log(&mut self, dir: &std::path::Path) {
        let (what, outcomes) = match self {
            Self::Rename(_, out) => (t("umbenannt", "renamed"), std::slice::from_mut(out)),
            Self::Recover(Ok(out)) => (t("wiederhergestellt", "restored"), std::slice::from_mut(out)),
            Self::Recover(Err(_)) => return,
            Self::Undo(steps) => (t("zurück", "back"), steps.as_mut_slice()),
        };
        if let Err(message) = crate::config::renames::write(dir, what, outcomes) {
            if let Some(first) = outcomes.first_mut() {
                first.warnings.push(message);
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum BackAction {
    Undo,
    Restore,
}

impl BackAction {
    fn retry(self) -> &'static str {
        match self {
            Self::Undo => t("Erneut auf \"Alles rückgängig\" klicken.", "Click \"Undo all\" again."),
            Self::Restore => t("Im Ordner erneut auf \"Namen wiederherstellen…\" klicken.", "Click \"Restore names…\" again in the folder."),
        }
    }
}

pub(super) struct Run {
    total: usize,
    progress: Arc<Progress>,
    job: std::thread::JoinHandle<RunResult>,
    since: Instant,
}

impl Run {
    fn start(total: usize, log: bool, work: impl FnOnce(&Progress) -> RunResult + Send + 'static) -> Self {
        let progress = Arc::new(Progress::default());
        let shared = progress.clone();
        let log_dir = log.then(crate::config::renames::dir);
        let job = std::thread::spawn(move || {
            let mut result = work(&shared);
            if let Some(dir) = log_dir { result.log(&dir); }
            result
        });
        Self { total, progress, job, since: Instant::now() }
    }

    pub(super) fn cancel(&self) {
        self.progress.cancel.store(true, Ordering::Relaxed);
    }
}
use eframe::egui::{self, Color32, RichText};
use egui_extras::{Column, TableBuilder};

const SORTS: [(&str, &str, &str); 11] = [
    ("n", "Name", "Name"),
    ("en", "Erweiterung, dann Name", "Extension, then name"),
    ("d", "Änderungsdatum", "Date modified"),
    ("t", "Uhrzeit", "Time of day"),
    ("w", "Wochentag", "Weekday"),
    ("s", "Größe", "Size"),
    ("l", "Länge des Namens", "Length of the name"),
    ("p", "Ordner", "Folder"),
    ("$", "Erste Zahl im Namen", "First number in the name"),
    ("m", "Rückwärts gelesen", "Read backwards"),
    ("i", "Trenner", "Separator"),
];

/// egui would break the text of a check box into the rest of the line or cut it off.
fn bar_checkbox(ui: &mut egui::Ui, value: &mut bool, text: &str) -> bool {
    let w = kit::text_width(ui, text, &egui::FontId::proportional(13.5)) + ui.spacing().icon_width + ui.spacing().icon_spacing + 4.0;
    // In a wrapping row `available_width` is the whole row, so the rest is measured from the cursor.
    if w > ui.max_rect().right() - ui.cursor().left() {
        ui.end_row();
    }
    checkbox_changed(ui, value, text)
}

fn mark(r: &Row, skip: bool) -> &'static str {
    match (r.status.problem, r.status.change) {
        (Some(Problem::Duplicate), _) => if skip { ";" } else { "!" },
        (Some(Problem::Overwrites), _) => if skip { "d" } else { "D" },
        (Some(Problem::Illegal), _) => if skip { "o" } else { "0" },
        (None, Change::Rename) => "X",
        (None, Change::CaseOnly) => "x",
        (None, Change::None) => "",
    }
}

fn marked(r: &Row) -> bool {
    r.renamed() || r.status.problem.is_some()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Col {
    Length,
    Name,
    Preview,
    Date,
    Weekday,
    Size,
    Type,
    Folder,
}

impl Col {
    const ALL: [Col; 8] = [Col::Length, Col::Name, Col::Preview, Col::Date, Col::Weekday, Col::Size, Col::Type, Col::Folder];
    /// In the order of the menu on the column heads.
    const OPTIONAL: [Col; 6] = [Col::Length, Col::Date, Col::Weekday, Col::Size, Col::Type, Col::Folder];

    fn key(self) -> &'static str {
        match self {
            Col::Length => "length",
            Col::Name => "name",
            Col::Preview => "preview",
            Col::Date => "date",
            Col::Weekday => "weekday",
            Col::Size => "size",
            Col::Type => "type",
            Col::Folder => "folder",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Col::Length => t("Länge", "Length"),
            Col::Name => t("Name", "Name"),
            Col::Preview => t("Vorschau", "Preview"),
            Col::Date => t("Datum", "Date"),
            Col::Weekday => t("Wochentag", "Weekday"),
            Col::Size => t("Größe", "Size"),
            Col::Type => t("Typ", "Type"),
            Col::Folder => t("Ordner", "Folder"),
        }
    }

    /// None for the columns with a fixed width.
    fn share(self) -> Option<usize> {
        match self {
            Col::Name => Some(0),
            Col::Preview => Some(1),
            Col::Folder => Some(2),
            _ => None,
        }
    }

    fn width(self) -> f32 {
        match self {
            Col::Date => 124.0,
            Col::Weekday => 86.0,
            Col::Size => 80.0,
            Col::Type => 150.0,
            _ => 52.0,
        }
    }

    fn sort(self) -> Option<&'static str> {
        match self {
            Col::Name => Some("n"),
            Col::Date => Some("d"),
            Col::Weekday => Some("w"),
            Col::Size => Some("s"),
            Col::Type => Some("en"),
            Col::Folder => Some("p"),
            Col::Length | Col::Preview => None,
        }
    }

    /// None for the name and the preview: the list view decides those.
    fn shown(self, w: &Window) -> Option<bool> {
        match self {
            Col::Length => Some(w.length_column),
            Col::Date => Some(w.date_column),
            Col::Weekday => Some(w.weekday_column),
            Col::Size => Some(w.size_column),
            Col::Type => Some(w.type_column),
            Col::Folder => Some(w.folder_column),
            Col::Name | Col::Preview => None,
        }
    }

    fn shown_mut(self, w: &mut Window) -> Option<&mut bool> {
        match self {
            Col::Length => Some(&mut w.length_column),
            Col::Date => Some(&mut w.date_column),
            Col::Weekday => Some(&mut w.weekday_column),
            Col::Size => Some(&mut w.size_column),
            Col::Type => Some(&mut w.type_column),
            Col::Folder => Some(&mut w.folder_column),
            Col::Name | Col::Preview => None,
        }
    }
}

fn descending(pattern: &str) -> String {
    pattern.chars().map(|c| format!("-{c}")).collect()
}

fn arrowed(name: &str, up: bool) -> String {
    format!("{name}  {}", if up { '↑' } else { '↓' })
}

fn size_text(bytes: u64) -> String {
    let digits = bytes.div_ceil(1024).to_string();
    let sep = t(".", ",");
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push_str(sep);
        }
        out.push(c);
    }
    format!("{out} KB")
}

const WEEKDAYS: [(&str, &str); 7] =
    [("Montag", "Monday"), ("Dienstag", "Tuesday"), ("Mittwoch", "Wednesday"), ("Donnerstag", "Thursday"), ("Freitag", "Friday"), ("Samstag", "Saturday"), ("Sonntag", "Sunday")];

pub(super) const COL_SHARES: [f32; 3] = [0.35, 0.35, 0.3];

fn col_order(keys: &[String]) -> Vec<Col> {
    let mut out: Vec<Col> = Vec::new();
    for c in keys.iter().filter_map(|k| Col::ALL.into_iter().find(|c| c.key() == k)) {
        if !out.contains(&c) {
            out.push(c);
        }
    }
    let rest: Vec<Col> = Col::ALL.into_iter().filter(|c| !out.contains(c)).collect();
    out.extend(rest);
    out
}

fn moved(keys: &[String], key: &str, before: Option<&str>) -> Vec<String> {
    let mut order: Vec<&str> = col_order(keys).into_iter().map(Col::key).filter(|k| *k != key).collect();
    let at = before.and_then(|b| order.iter().position(|k| *k == b)).unwrap_or(order.len());
    order.insert(at, key);
    order.into_iter().map(String::from).collect()
}

impl App {
    pub(super) fn list_area(&mut self, ui: &mut egui::Ui) {
        let p = kit::colors(ui);
        let ctx = ui.ctx().clone();
        let mut act = None;
        egui::Frame::new().fill(p.card).stroke(egui::Stroke::new(1.0_f32, p.border)).corner_radius(6).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            let keep = 28.0 + 4.0 * (self.cfg.window.list_size * 1.75).round().max(20.0);
            let bar_max = ((ui.available_height() - keep) * 0.6 - 16.0).max(32.0);
            let bar = egui::Panel::top("list-bar")
                .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 8)))
                .show(ui, |ui| {
                    let bg = ui.interact(ui.max_rect(), egui::Id::unique("list-bar-bg"), egui::Sense::click());
                    let inner = egui::ScrollArea::vertical().id_salt("list-bar-scroll").auto_shrink([false, true]).min_scrolled_height(bar_max).max_height(bar_max).show(ui, |ui| {
                        let bg = ui.interact(ui.max_rect().intersect(ui.clip_rect()), egui::Id::unique("list-bar-bg-inner"), egui::Sense::click());
                        ui.horizontal_wrapped(|ui| {
                            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                            self.bar(ui)
                        });
                        bg
                    });
                    bg.union(inner.inner).context_menu(|ui| self.bar_items(ui, &mut act));
                });
            self.bar_rect = bar.response.rect;
            let longest = self.longest();
            let legend_max = (ui.available_height() - keep - 12.0).max(32.0);
            egui::Panel::bottom("legend").frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 6))).show(ui, |ui| {
                egui::ScrollArea::vertical().id_salt("legend-scroll").auto_shrink([false, true]).min_scrolled_height(legend_max).max_height(legend_max).show(ui, |ui| legend(ui, longest, self.session.skip_problems));
            });
            egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
                let bg = ui.interact(ui.max_rect(), egui::Id::unique("list-bg"), egui::Sense::click());
                bg.context_menu(|ui| self.view_items(ui, &mut act));
                if let Some(record) = self.session.recovery.iter().min_by_key(|r| r.jobs.is_empty()).cloned() {
                    let (icon, action) = if record.jobs.is_empty() {
                        (kit::Icon::Reset, t("Protokoll prüfen…", "Review recovery file…"))
                    } else {
                        (kit::Icon::Undo, t("Namen wiederherstellen…", "Restore names…"))
                    };
                    ui.horizontal(|ui| {
                        if kit::secondary(ui, Some(icon), action, self.run.is_none() && !self.previewing()).clicked() {
                            self.dialog = Some(Dialog::Recovery(record.clone()));
                        }
                        ui.add(egui::Label::new(record.path.display().to_string()).truncate());
                    });
                }
                if let Some(first) = self.session.unreadable.first() {
                    let count = self.session.unreadable.len();
                    let text = tf!("Nicht lesbar ({}): {}", "Unreadable ({}): {}", count, first);
                    ui.add(egui::Label::new(RichText::new(text).color(p.bad)).truncate()).on_hover_ui(|ui| {
                        for line in &self.session.unreadable { ui.label(line); }
                    });
                }
                if let Some(e) = &self.session.error {
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        ui.add_space(12.0);
                        ui.label(RichText::new(tf!("Ordner nicht lesbar: {}", "Folder not readable: {}", e)).color(p.bad));
                    });
                } else if self.session.rows.is_empty() && self.load_job.is_some() {
                    kit::empty_state(ui, kit::Fluent::FolderOpen, t("Ordner wird gelesen…", "Reading the folder…"), "", None);
                } else if self.session.rows.is_empty() && self.session.recovery.iter().any(|r| !r.jobs.is_empty()) {
                    kit::empty_state(ui, kit::Fluent::FolderOpen, t("Namenstausch unterbrochen", "Name swap interrupted"),
                        t("Bitte die Namen vor der Wiederherstellung prüfen.", "Review the names before restoring them."), None);
                } else if self.session.rows.is_empty() {
                    kit::empty_state(
                        ui,
                        kit::Fluent::Folder,
                        t("Keine Dateien", "No files"),
                        t("Einen Ordner wählen oder Dateien hierher ziehen.", "Select a folder or drag files here."),
                        None,
                    );
                } else {
                    act = act.or(self.table(ui));
                }
            });
        });
        if let Some(a) = act {
            self.act(&ctx, a);
        }
    }

    fn bar(&mut self, ui: &mut egui::Ui) {
        let mut before = false;
        for group in [&[Function::SortBy, Function::SortPattern][..], &[Function::Preview, Function::Check, Function::Restrictions], &[Function::ListView, Function::Jump]] {
            let mut sep = before;
            for &f in group {
                if self.bar_fn(ui, f, sep) {
                    sep = false;
                    before = true;
                }
            }
        }
    }

    pub(super) fn bar_item(&mut self, ui: &mut egui::Ui, f: Function) {
        match f {
            Function::SortBy => {
                ui.label(t("Sortieren", "Sort"));
                let dir = |s: &str| if self.session.sort.pattern == s { Some(true) } else if self.session.sort.pattern == descending(s) { Some(false) } else { None };
                let shown = SORTS.iter().find_map(|s| dir(s.0).map(|up| arrowed(t(s.1, s.2), up))).unwrap_or_else(|| t("eigenes Muster", "own pattern").to_string());
                let font = egui::TextStyle::Button.resolve(ui.style());
                let longest = SORTS.iter().map(|s| arrowed(t(s.1, s.2), false)).chain([t("eigenes Muster", "own pattern").to_string()]).map(|s| kit::text_width(ui, &s, &font)).fold(0.0, f32::max);
                let sp = ui.spacing();
                let width = longest + 2.0 * sp.button_padding.x + sp.icon_width + sp.icon_spacing + 4.0;
                let mut picked = None;
                kit::combo("sort").width(width).selected_text(shown).show_ui(ui, |ui| {
                    for (pattern, de, en) in SORTS {
                        let now = dir(pattern);
                        let text = now.map_or(t(de, en).to_string(), |up| arrowed(t(de, en), up));
                        if ui.selectable_label(now.is_some(), text).clicked() {
                            picked = Some(if now == Some(true) { descending(pattern) } else { pattern.to_string() });
                        }
                    }
                });
                if let Some(p) = picked {
                    self.session.sort.pattern = p;
                }
            }
            Function::SortPattern => {
                kit::field(ui, egui::TextEdit::singleline(&mut self.session.sort.pattern).desired_width(46.0)).on_hover_text(t(
                    "Buchstaben nacheinander, z. B. \"en\": n Name, e Erweiterung, d Datum, t Uhrzeit, w Wochentag, s Größe, l Länge, p Pfad, 0 Ordnerreihenfolge, $ erste Zahl, m rückwärts, i Trenner; groß = mit Groß/klein, \"-\" davor = absteigend.",
                    "Letters one after another, e.g. \"en\": n name, e extension, d date, t time, w weekday, s size, l length, p path, 0 folder order, $ first number, m backwards, i separator; upper case = match case, \"-\" before = descending.",
                ));
                bar_checkbox(ui, &mut self.session.sort.natural, t("natürlich (a2 vor a10)", "natural (a2 before a10)"));
                bar_checkbox(ui, &mut self.session.sort.renamed_first, t("\"X\" nach oben", "\"X\" to the top"));
            }
            Function::Preview => {
                bar_checkbox(ui, &mut self.instant, t("Sofortvorschau", "Instant preview"));
                if kit::tool(ui, kit::Icon::Refresh, t("Aktualisieren", "Refresh"), true, "F5", true).clicked() {
                    self.refresh();
                }
            }
            Function::Check => {
                bar_checkbox(ui, &mut self.session.check, t("Sofort prüfen", "Check instantly"));
            }
            Function::Restrictions => {
                if ui.button(t("Beschränkungen…", "Restrictions…")).clicked() {
                    self.dialog = Some(Dialog::Restrictions(self.session.restrictions.clone()));
                }
            }
            Function::ListView => {
                let views = [(Columns::Both, t("Name und Vorschau", "Name and preview")), (Columns::Old, t("Nur Name", "Name only")), (Columns::New, t("Nur Vorschau", "Preview only"))];
                pick(ui, "columns", &mut self.columns, &views, 118.0);
                if ui.button(t("Schrift…", "Font…")).clicked() {
                    self.dialog = Some(Dialog::Font(self.cfg.window.list_size, self.cfg.window.list_mono));
                }
                if ui.button(t("Spalten zurücksetzen", "Reset columns")).clicked() {
                    self.reset_columns();
                }
            }
            Function::Jump => {
                let any = self.session.rows.iter().any(marked);
                if kit::tool(ui, kit::Icon::ArrowUp, "", false, t("Vorige markierte Zeile", "Previous marked row"), any).clicked() {
                    self.jump(false);
                }
                if kit::tool(ui, kit::Icon::ArrowDown, "", false, t("Nächste markierte Zeile", "Next marked row"), any).clicked() {
                    self.jump(true);
                }
            }
            _ => {}
        }
    }

    pub(super) fn reset_columns(&mut self) {
        self.table_id += 1;
        let w = &mut self.cfg.window;
        let new = Window::default();
        for c in Col::OPTIONAL {
            if let (Some(on), Some(default)) = (c.shown_mut(w), c.shown(&new)) {
                *on = default;
            }
        }
        w.column_order.clear();
        self.save();
    }

    fn jump(&mut self, forward: bool) {
        let n = self.session.rows.len();
        if n == 0 {
            return;
        }
        let from = self.jumped_row.unwrap_or(if forward { n - 1 } else { 0 });
        for step in 1..=n {
            let i = if forward { (from + step) % n } else { (from + n - step % n) % n };
            if marked(&self.session.rows[i]) {
                self.jumped_row = Some(i);
                self.scroll_to = Some(i);
                return;
            }
        }
    }

    fn table(&mut self, ui: &mut egui::Ui) -> Option<super::menu::Act> {
        let dark = ui.visuals().dark_mode;
        let p = kit::colors(ui);
        let mut act = None;
        let longest = self.longest();
        let (old, new) = (self.columns != Columns::New, self.columns != Columns::Old);
        let w = &self.cfg.window;
        let cols: Vec<Col> = col_order(&w.column_order)
            .into_iter()
            .filter(|c| match c {
                Col::Name => old,
                Col::Preview => new,
                c => c.shown(w).unwrap_or(true),
            })
            .collect();
        let gaps = ui.spacing().item_spacing.x * (cols.len() as f32 + 1.0);
        let fixed: f32 = cols.iter().filter(|c| c.share().is_none()).map(|c| c.width()).sum();
        let room = ui.available_width() - 26.0 - fixed - gaps;
        if self.col_share.0 != self.table_id {
            self.col_share = (self.table_id, COL_SHARES);
        }
        let resized = (room - self.table_room.0).abs() > 0.5;
        if resized {
            self.table_room = (room, self.table_room.1.wrapping_add(1));
        }
        let shown_sum: f32 = cols.iter().filter_map(|c| c.share()).map(|s| self.col_share.1[s]).sum();
        let last = cols.iter().rposition(|c| c.share().is_some());
        let mut b = TableBuilder::new(ui)
            .id_salt(("list", self.table_id, self.table_room.1))
            .striped(false)
            .resizable(true)
            .sense(egui::Sense::click())
            .min_scrolled_height(0.0)
            .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
            .column(Column::exact(26.0));
        for (k, c) in cols.iter().enumerate() {
            b = b.column(match c.share() {
                None => Column::exact(c.width()).clip(true),
                Some(_) if Some(k) == last => Column::remainder().resizable(false).at_least(80.0).clip(true),
                Some(s) => Column::initial((self.col_share.1[s] / shown_sum * room).max(80.0)).at_least(80.0).clip(true),
            });
        }
        if let Some(i) = self.scroll_to.take() {
            b = b.scroll_to_row(i, Some(egui::Align::Center));
        }
        let shown_before = Col::OPTIONAL.map(|c| c.shown(&self.cfg.window).unwrap_or(true));
        let shown = std::cell::Cell::new(shown_before);
        let mut reset = false;
        let pattern = self.session.sort.pattern.clone();
        let arrow = |c: Col| c.sort().and_then(|s| if pattern == s { Some(true) } else if pattern == descending(s) { Some(false) } else { None });
        let mut head = |ui: &mut egui::Ui, text: &str, drag: bool, arrow: Option<bool>| {
            let cell = ui.max_rect();
            let sense = if drag { egui::Sense::click_and_drag() } else { egui::Sense::click() };
            let r = ui.interact(cell, ui.scope_id().with(("column-head", text)), sense);
            if r.dragged() {
                ui.painter().rect_filled(cell, 4.0, ui.visuals().widgets.hovered.weak_bg_fill);
            }
            ui.label(RichText::new(text).family(egui::FontFamily::Name(kit::SEMIBOLD.into())).color(p.text));
            if let Some(up) = arrow {
                kit::icon(ui, if up { kit::Icon::ArrowUp } else { kit::Icon::ArrowDown }, 12.0, p.muted);
            }
            r.context_menu(|ui| {
                let mut on = shown.get();
                ui.add_enabled_ui(false, |ui| {
                    kit::checkbox(ui, &mut true, t("Markierung (X)", "Mark (X)"));
                    kit::checkbox(ui, &mut old.clone(), t("Name", "Name"));
                    kit::checkbox(ui, &mut new.clone(), t("Vorschau", "Preview"));
                });
                for (k, c) in Col::OPTIONAL.iter().enumerate() {
                    kit::checkbox(ui, &mut on[k], c.title());
                }
                shown.set(on);
                ui.separator();
                if ui.button(t("Spalten zurücksetzen", "Reset columns")).clicked() {
                    reset = true;
                    ui.close();
                }
            });
            r
        };
        let mut clicked = None;
        let mut widths: Vec<(usize, f32)> = Vec::new();
        let mut heads: Vec<(Col, egui::Rect)> = Vec::new();
        let mut col_drag: Option<(Col, egui::Response)> = None;
        let mut sort_by = None;
        b.header(28.0, |mut h| {
            h.col(|ui| {
                head(ui, "", false, None);
            });
            for c in &cols {
                h.col(|ui| {
                    if let Some(s) = c.share() {
                        widths.push((s, ui.max_rect().width()));
                    }
                    let r = head(ui, c.title(), true, arrow(*c));
                    if r.clicked() {
                        sort_by = c.sort();
                    }
                    heads.push((*c, r.rect));
                    if r.dragged() || r.drag_stopped() {
                        col_drag = Some((*c, r));
                    }
                });
            }
        })
        .body(|body| {
            let (size, mono) = (self.cfg.window.list_size, self.cfg.window.list_mono);
            let text = |s: &str, color: Color32| {
                let t = RichText::new(s).size(size).color(color);
                if mono {
                    t.monospace()
                } else {
                    t
                }
            };
            body.rows((size * 1.75).round().max(20.0), self.session.rows.len(), |mut row| {
                let i = row.index();
                let r = &self.session.rows[i];
                row.set_selected(self.jumped_row == Some(i));
                let m = mark(r, self.session.skip_problems);
                let problem = r.status.problem.is_some();
                let bad = if !problem { p.bad } else if dark { Color32::from_rgb(0xff, 0x93, 0x93) } else { Color32::from_rgb(0xb9, 0x1c, 0x1c) };
                let muted = if problem && !dark { Color32::from_rgb(0x5b, 0x5b, 0x65) } else { p.muted };
                let (bg, color) = if problem {
                    (p.bad.gamma_multiply(0.12), bad)
                } else if r.renamed() {
                    (p.accent_soft, p.accent)
                } else {
                    (Color32::TRANSPARENT, p.text)
                };
                let fill = |ui: &mut egui::Ui| {
                    if bg != Color32::TRANSPARENT {
                        let rect = ui.max_rect().expand2(egui::vec2(ui.spacing().item_spacing.x / 2.0 + 1.0, 1.0));
                        ui.painter().rect_filled(rect, 0.0, bg);
                    }
                };
                row.col(|ui| {
                    fill(ui);
                    ui.centered_and_justified(|ui| ui.label(RichText::new(m).size(size).family(egui::FontFamily::Name(kit::BOLD.into())).color(color)));
                });
                let len = r.new.chars().count();
                let hint = |ui: &mut egui::Ui| {
                    if r.own {
                        ui.label(RichText::new(t("gehört zu brename", "belongs to brename")).size(12.0).color(muted));
                        return;
                    }
                    if r.status.problem != Some(Problem::Duplicate) || r.status.change != Change::None {
                        return;
                    }
                    let (dir, low) = (&self.session.entries[r.entry].dir, r.old.to_lowercase());
                    if let Some(o) = self.session.rows.iter().find(|o| o.renamed() && self.session.entries[o.entry].dir == *dir && o.new.to_lowercase() == low) {
                        let color = if ui.visuals().dark_mode { p.warn_text } else { Color32::from_rgb(0x92, 0x40, 0x0e) };
                        ui.label(RichText::new(tf!("gleicher Name wie {}", "same name as {}", o.old)).size(12.0).color(color));
                    }
                };
                let icon = |ui: &mut egui::Ui| {
                    if let Some(tex) = super::shellicons::get(ui.ctx(), false, &r.old) {
                        let (rect, _) = ui.allocate_exact_size(egui::vec2(size + 4.0, size), egui::Sense::hover());
                        let r = egui::Rect::from_center_size(rect.center(), egui::vec2(size, size));
                        ui.painter().image(tex.id(), r, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                    }
                };
                for c in &cols {
                    row.col(|ui| {
                        fill(ui);
                        match c {
                            Col::Length => {
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(text(&len.to_string(), if len > longest { bad } else { muted }));
                                });
                            }
                            Col::Name => {
                                icon(ui);
                                ui.label(text(&r.old, p.text));
                                if !new {
                                    hint(ui);
                                }
                            }
                            Col::Preview => {
                                if !old {
                                    icon(ui);
                                }
                                let t = text(&r.new, color);
                                ui.label(if (r.renamed() || problem) && !mono { t.family(egui::FontFamily::Name(kit::SEMIBOLD.into())) } else { t });
                                hint(ui);
                            }
                            Col::Date => {
                                let d = DateTime::local(self.session.entries[r.entry].modified);
                                let s = if crate::lang::english() {
                                    format!("{}-{:02}-{:02} {:02}:{:02}", d.year, d.month, d.day, d.hour, d.minute)
                                } else {
                                    format!("{:02}.{:02}.{} {:02}:{:02}", d.day, d.month, d.year, d.hour, d.minute)
                                };
                                ui.label(text(&s, muted));
                            }
                            Col::Weekday => {
                                let (de, en) = WEEKDAYS[DateTime::local(self.session.entries[r.entry].modified).weekday as usize % 7];
                                ui.label(text(t(de, en), muted));
                            }
                            Col::Size => {
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(text(&size_text(self.session.entries[r.entry].size), muted));
                                });
                            }
                            Col::Type => {
                                ui.label(text(&super::shellicons::type_name(&r.old), muted));
                            }
                            Col::Folder => {
                                let dir = self.session.entries[r.entry].dir.display().to_string();
                                ui.label(text(&format!("{}\\", dir.trim_end_matches('\\')), muted));
                            }
                        }
                    });
                }
                let r = row.response();
                if r.clicked() {
                    clicked = Some(i);
                }
                r.context_menu(|ui| self.view_items(ui, &mut act));
            });
        });
        // Right before or after its own place nothing would move, so no line shows there.
        if let (Some((by, r)), Some(last)) = (col_drag, heads.last()) {
            let cancel = egui::Id::unique("col-drag-cancel");
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                ui.ctx().data_mut(|d| d.insert_temp(cancel, true));
            }
            let cancelled = ui.ctx().data(|d| d.get_temp::<bool>(cancel)).unwrap_or(false);
            if let (Some(x), false) = (ui.input(|i| i.pointer.latest_pos()).map(|p| p.x), cancelled) {
                let slot = heads.iter().filter(|(_, h)| h.center().x < x).count();
                let in_place = heads.iter().position(|(c, _)| *c == by).is_some_and(|i| slot == i || slot == i + 1);
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                if in_place {
                } else if r.drag_stopped() {
                    let before = heads.get(slot).map(|(c, _)| c.key());
                    self.cfg.window.column_order = moved(&self.cfg.window.column_order, by.key(), before);
                    self.save();
                } else {
                    let at = heads.get(slot).map_or(last.1.right(), |(_, h)| h.left());
                    ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("col-drop"))).vline(at, last.1.y_range(), egui::Stroke::new(2.0_f32, p.accent));
                }
            }
            if r.drag_stopped() {
                ui.ctx().data_mut(|d| d.remove::<bool>(cancel));
            }
        }
        let shown_now = shown.get();
        if reset {
            self.reset_columns();
        } else if shown_now != shown_before {
            for (k, c) in Col::OPTIONAL.iter().enumerate() {
                if let Some(on) = c.shown_mut(&mut self.cfg.window) {
                    *on = shown_now[k];
                }
            }
            self.save();
        }
        if let Some(s) = sort_by {
            self.session.sort.pattern = if self.session.sort.pattern == s { descending(s) } else { s.to_string() };
        }
        // Only a drag that began on the heads counts: while the window changes its width, the
        // widths of a frame can be off, and taking them in would shrink the shares step by step.
        // A column held at its least width says nothing about its share.
        let used: f32 = widths.iter().map(|(_, w)| w).sum();
        let heads_rect = heads.iter().fold(egui::Rect::NOTHING, |a, (_, r)| a.union(*r)).expand(4.0);
        let dragging = ui.input(|i| i.pointer.primary_down() && i.pointer.press_origin().is_some_and(|o| heads_rect.contains(o)));
        if dragging && !resized && used > 0.0 && widths.iter().all(|(_, w)| *w > 80.5) {
            for (s, w) in &widths {
                self.col_share.1[*s] = w / used * shown_sum;
            }
        }
        if let Some(i) = clicked {
            self.jumped_row = Some(i);
        }
        act
    }

    pub(super) fn start_bar(&mut self, ui: &mut egui::Ui, lifted: bool) -> Option<egui::Response> {
        let p = kit::colors(ui);
        let mut grip = None;
        let mut frame = egui::Frame::new().corner_radius(6);
        if lifted {
            frame = frame.fill(p.side).stroke(egui::Stroke::new(1.0_f32, p.accent)).shadow(ui.visuals().popup_shadow);
        }
        frame.show(ui, |ui| {
                // The right part first, the buttons in what is left: a row filled to the pixel would widen
                // the column a little on every frame.
                ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 32.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // While customizing, the free part of the row moves it; the buttons on top keep their clicks.
                    let free = ui.interact(ui.max_rect(), egui::Id::unique("start-row-grip"), egui::Sense::drag());
                    if free.hovered() && !lifted && self.customizing {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                    }
                    free.context_menu(|ui| self.view_menu(ui));
                    grip = Some(free);
                    if kit::tool(ui, kit::Icon::Gear, t("Einstellungen", "Settings"), false, t("Einstellungen (Strg+,)", "Settings (Ctrl+,)"), true).clicked() {
                        self.page = super::Page::Settings;
                    }
                    ui.label(RichText::new(file_count_text(self.session.rows.len())).size(12.0).color(p.muted));
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        if let Some(run) = &self.run {
                            if kit::secondary(ui, Some(kit::Icon::Cross), t("Abbrechen", "Cancel"), true).clicked() {
                                run.cancel();
                            }
                            kit::secondary(ui, Some(kit::Icon::Undo), t("Alles rückgängig", "Undo all"), false);
                            return;
                        }
                        let n = self.session.to_rename();
                        let start = if self.stale { t("Start", "Start").to_string() } else { tf!("Start ({})", "Start ({})", n) };
                        if kit::primary(ui, Some(kit::Icon::Play), &start, self.can_start()).clicked() {
                            self.start_run();
                        }
                        if kit::secondary(ui, Some(kit::Icon::Undo), t("Alles rückgängig", "Undo all"), !self.session.history.is_empty() && self.load_job.is_none()).clicked() {
                            self.spawn_undo();
                        }
                    });
                });
                if let Some(run) = &self.run {
                    if run.since.elapsed().as_millis() > 300 {
                        let through = run.progress.through.load(Ordering::Relaxed).min(run.total);
                        let part = if run.total == 0 { 1.0 } else { through as f32 / run.total as f32 };
                        ui.add(egui::ProgressBar::new(part).desired_height(4.0));
                        let text = tf!("{} von {} bearbeitet", "{} of {} processed", through, run.total);
                        ui.label(RichText::new(text).size(12.0).color(p.muted));
                    }
                } else if self.folder_unconfirmed() && self.load_job.is_none() {
                    ui.add(egui::Label::new(RichText::new(t("Im Ordnerfeld mit Enter prüfen oder mit Esc zurück", "In the folder field, press Enter to check or Esc to go back")).size(12.0).color(p.muted)).wrap());
                } else if self.stale {
                    ui.label(RichText::new(t("Liste nicht aktuell: Aktualisieren (F5)", "List not up to date: refresh (F5)")).size(12.0).color(p.warn_text));
                } else if !self.session.restrictions.windows_safe() {
                    ui.label(RichText::new(t("Namensbeschränkungen nur zur Prüfung: Start gesperrt", "Naming restrictions for checking only: Start locked")).size(12.0).color(p.warn_text));
                } else if let Some(job) = self.load_job.as_ref().filter(|job| job.started.elapsed().as_millis() > 300) {
                    let text = if self.load_again {
                        tf!("Warten auf {}", "Waiting for {}", job.folder.display())
                    } else {
                        t("Ordner wird gelesen…", "Reading the folder…").to_owned()
                    };
                    ui.add(egui::Label::new(RichText::new(&text).size(12.0).color(p.muted)).truncate()).on_hover_text(text);
                } else if self.preview_job.as_ref().is_some_and(|(_, _, since)| since.elapsed().as_millis() > 300) {
                    ui.label(RichText::new(t("Vorschau wird berechnet…", "Computing the preview…")).size(12.0).color(p.muted));
                } else if self.session.conflicts() > 0 && self.shows(Function::SkipProblems) && !self.customizing {
                    ui.horizontal_wrapped(|ui| {
                        if !self.session.skip_problems {
                            let n = self.session.conflicts();
                            let text = if n == 1 { t("1 Konflikt (!) zuerst lösen oder", "Resolve 1 conflict (!) first or").to_string() } else { tf!("{} Konflikte (!) zuerst lösen oder", "Resolve {} conflicts (!) first or", n) };
                            ui.label(RichText::new(text).size(12.0).color(p.warn_text));
                        }
                        checkbox_changed(ui, &mut self.session.skip_problems, t("Konflikte überspringen", "Skip conflicts"));
                        if self.session.skip_problems {
                            ui.label(RichText::new(tf!("({} übersprungen)", "({} skipped)", self.session.skipped())).size(12.0).color(p.muted));
                        }
                    });
                } else if self.session.blocked() {
                    let n = self.session.conflicts();
                    let text = if n == 1 { t("1 Konflikt (!) zuerst lösen", "Resolve 1 conflict (!) first").to_string() } else { tf!("{} Konflikte (!) zuerst lösen", "Resolve {} conflicts (!) first", n) };
                    ui.label(RichText::new(text).size(12.0).color(p.warn_text));
                } else if self.session.skipped() > 0 {
                    let n = self.session.skipped();
                    let text = if self.session.invalid() < n {
                        tf!("{} übersprungen (!, 0)", "{} skipped (!, 0)", n)
                    } else if n == 1 {
                        t("1 ungültiger Name (0) wird übersprungen", "1 invalid name (0) is skipped").to_string()
                    } else {
                        tf!("{} ungültige Namen (0) werden übersprungen", "{} invalid names (0) are skipped", n)
                    };
                    ui.label(RichText::new(text).size(12.0).color(p.muted));
                } else if self.session.own_count() > 0 {
                    let n = self.session.own_count();
                    let text = if n == 1 { t("1 Datei gehört zu brename und behält ihren Namen", "1 file belongs to brename and keeps its name").to_string() } else { tf!("{} Dateien gehören zu brename und behalten ihre Namen", "{} files belong to brename and keep their names", n) };
                    ui.label(RichText::new(text).size(12.0).color(p.muted));
                } else if let Some(note) = &self.note {
                    ui.label(RichText::new(note()).size(12.0).color(p.muted));
                }
        });
        ui.add_space(8.0);
        grip
    }

    pub(super) fn can_start(&self) -> bool {
        self.run.is_none() && !self.folder_unconfirmed() && self.session.error.is_none() && !self.stale && self.session.to_rename() > 0 && self.session.restrictions.windows_safe() && !self.session.blocked() && !self.previewing()
    }

    pub(super) fn start_run(&mut self) {
        let session = self.session.snapshot();
        self.run = Some(Run::start(session.to_rename(), self.cfg.logs.renames, move |progress| match session.start_jobs() {
            Ok((jobs, report)) => RunResult::Rename(report, jobs.run(progress)),
            Err(report) => RunResult::Rename(*report, Outcome::default()),
        }));
    }

    pub(super) fn spawn_recovery(&mut self, record: Arc<crate::recovery::Recovery>) {
        let own = self.session.own.clone();
        self.run = Some(Run::start(record.jobs.len(), self.cfg.logs.renames, move |progress| RunResult::Recover(record.restore(&own, progress))));
    }

    pub(super) fn spawn_undo(&mut self) {
        let history = self.session.history.clone();
        let total = history.iter().map(|run| run.len()).sum();
        self.run = Some(Run::start(total, self.cfg.logs.renames, move |progress| RunResult::Undo(crate::apply::undo_runs(&history, progress))));
    }

    pub(super) fn run_done(&mut self, ctx: &egui::Context) {
        let Some(run) = &self.run else { return };
        if !run.job.is_finished() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
            return;
        }
        let Some(run) = self.run.take() else { return };
        let Ok(result) = run.job.join() else {
            self.reload_later();
            return;
        };
        match result {
            RunResult::Rename(report, out) => {
                let folder = if self.session.dropped {
                    common_folder(&out.done)
                } else {
                    Some(self.session.folder.clone())
                };
                let report = self.session.finish_start(report, out);
                self.reload_later();
                let n = report.renamed;
                self.note = Some(Box::new(move || tf!("{} umbenannt", "{} renamed", n)));
                crate::diag::info!("start: {} renamed, {} taken, {} skipped, {} failed, cancelled {}", report.renamed, report.taken.len(), report.skipped.len() + report.ambiguous.len(), report.failed.len(), report.cancelled);
                for (name, e) in &report.failed {
                    crate::diag::error!("rename {name}: {e}");
                }
                if report.cancelled || !report.ambiguous.is_empty() || !report.recovery.is_empty() || !report.warnings.is_empty() || !report.blocked.is_empty() || !(report.taken.is_empty() && report.skipped.is_empty() && report.own.is_empty() && report.failed.is_empty() && report.guarded.is_empty()) {
                    self.dialog = Some(Dialog::Report(report));
                } else {
                    self.note_done(format!("{} {}", file_count_text(report.renamed), t("umbenannt.", "renamed.")), folder);
                }
            }
            RunResult::Recover(result) => {
                match result {
                    Ok(out) => {
                        self.session.finish_recovery(&out);
                        crate::diag::info!("restore names: {} renamed back, {} failed, cancelled {}", out.done.len(), out.failed.len(), out.cancelled);
                        for (j, e) in &out.failed {
                            crate::diag::error!("rename back {}: {e}", j.old);
                        }
                        if out.incomplete() || !out.warnings.is_empty() {
                            self.dialog = Some(Dialog::Undone(out, BackAction::Restore));
                        } else {
                            self.note_done(t("Wiederherstellung abgeschlossen.", "Recovery complete.").into(), None);
                        }
                    }
                    Err(e) => self.note_error(&e.into()),
                }
                self.reload_later();
            }
            RunResult::Undo(steps) => {
                let out = self.session.finish_undo(steps);
                self.reload_later();
                let n = out.done.len();
                self.note = Some(Box::new(move || tf!("{} zurückbenannt", "{} renamed back", n)));
                crate::diag::info!("undo all: {} renamed back, {} failed, cancelled {}", out.done.len(), out.failed.len(), out.cancelled);
                for (j, e) in &out.failed {
                    crate::diag::error!("rename back {}: {e}", j.old);
                }
                if out.incomplete() || !out.warnings.is_empty() {
                    self.dialog = Some(Dialog::Undone(out, BackAction::Undo));
                } else {
                    self.note_done(format!("{} {}", file_count_text(out.done.len()), t("zurückbenannt.", "renamed back.")), None);
                }
            }
        }
    }
}

fn common_folder(done: &[crate::apply::Job]) -> Option<std::path::PathBuf> {
    let dir = &done.first()?.dir;
    done.iter().all(|job| job.dir == *dir).then(|| dir.clone())
}

fn file_count_text(n: usize) -> String {
    if n == 1 {
        t("1 Datei", "1 file").to_string()
    } else {
        tf!("{} Dateien", "{} files", n)
    }
}

impl App {
    fn longest(&self) -> usize {
        self.session.restrictions.full_max
    }
}

fn legend(ui: &mut egui::Ui, longest: usize, skip: bool) {
    // One text that wraps by itself: groups of labels would not move to the next line and would
    // push the right side out of the window.
    let p = kit::colors(ui);
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = ui.available_width();
    let fmt = |family: egui::FontFamily, color: Color32| egui::text::TextFormat { font_id: egui::FontId::new(12.0, family), color, ..Default::default() };
    for (m, de, en) in [
        ("X", "wird umbenannt", "is renamed"),
        ("x", "nur Groß-/Kleinschreibung", "case only"),
        ("!", "gleicher neuer Name wie eine andere Datei", "same new name as another file"),
        ("D", "Name gehört einer anderen Datei, wird nie überschrieben", "name of another file, never overwritten"),
        ("0", "ungültiger Name, wird nie umbenannt", "invalid name, never renamed"),
    ]
    .into_iter()
    .chain(skip.then_some(("d ; o", "wie D ! 0, wird übersprungen", "as D ! 0, left out")))
    {
        job.append(m, 0.0, fmt(egui::FontFamily::Name(kit::BOLD.into()), p.text));
        job.append(&format!("\u{a0}{}", t(de, en)), 0.0, fmt(egui::FontFamily::Proportional, p.muted));
        job.append("     ", 0.0, fmt(egui::FontFamily::Proportional, p.muted));
    }
    job.append(&tf!("Länge rot ab {} Zeichen", "Length red from {} characters", longest + 1), 0.0, fmt(egui::FontFamily::Proportional, p.muted));
    ui.label(job);
}

fn names(ui: &mut egui::Ui, title: &str, list: &[String]) {
    if list.is_empty() {
        return;
    }
    ui.add_space(4.0);
    kit::dialog_text(ui, title, "");
    egui::ScrollArea::vertical().id_salt(title).max_height(120.0).show(ui, |ui| {
        for n in list {
            match n.split_once('\n') {
                Some((first, detail)) => {
                    ui.label(first);
                    ui.label(RichText::new(detail).size(12.0).color(kit::colors(ui).muted));
                }
                None => {
                    ui.label(n);
                }
            }
        }
    });
}

pub(super) fn recovery_dialog(ctx: &egui::Context, record: &crate::recovery::Recovery) -> Option<bool> {
    kit::dialog(ctx, "recovery", |ui| {
        let (_, esc) = kit::dialog_keys(ui, "recovery");
        let empty = record.jobs.is_empty();
        let title = if empty { t("Protokoll löschen?", "Delete recovery file?") } else { t("Alte Namen wiederherstellen?", "Restore original names?") };
        kit::dialog_content(ui, title, |ui| {
            ui.label(record.path.display().to_string());
            if empty {
                ui.label(t("Der Namenstausch ist abgeschlossen oder bereits rückgängig. Die Dateien behalten ihre Namen.", "The swap is complete or already undone. The files will keep their names."));
            } else {
                ui.label(t("Der Namenstausch wurde unterbrochen. Bitte die Änderungen vor der Wiederherstellung prüfen.", "The swap was interrupted. Check the changes before restoring the names."));
                egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                    for job in &record.jobs { ui.label(format!("{} → {}", job.old, job.new)); }
                });
            }
        });
        let action = if empty { t("Löschen", "Delete") } else { t("Wiederherstellen", "Restore") };
        let (yes, no) = kit::dialog_buttons(ui, action, true, Some(t("Abbrechen", "Cancel")), false, esc);
        (yes || no).then_some(yes)
    })
}

pub(super) fn report_dialog(ctx: &egui::Context, r: &Report) -> bool {
    let width = if r.guarded.is_empty() { kit::DIALOG_W } else { 600.0 };
    kit::dialog_wide(ctx, "report", width, |ui| {
        let (enter, esc) = kit::info_keys(ui, "report");
        if !r.blocked.is_empty() {
            kit::dialog_content(ui, t("Nichts umbenannt", "Nothing renamed"), |ui| {
                ui.label(t(
                    "Mehrere Dateien bekämen denselben Namen.\nErst lösen oder \"Konflikte überspringen\" setzen.",
                    "Several files would get the same name.\nResolve that first or tick \"Skip conflicts\".",
                ));
                names(ui, t("Gleicher Name (!):", "Same name (!):"), &r.blocked);
            });
            return kit::dialog_close(ui, t("Schließen", "Close"), enter, esc);
        }
        if r.cancelled {
            kit::dialog_content(ui, t("Abgebrochen", "Cancelled"), |ui| {
                ui.label(tf!(
                    "{} von {} Dateien umbenannt.\n\"Alles rückgängig\" nimmt sie zurück.",
                    "{} of {} files renamed.\n\"Undo all\" takes them back.",
                    r.renamed,
                    r.of
                ));
                names(ui, t("Name schon vergeben (D):", "Name already taken (D):"), &r.taken);
                protection_boxes(ui, &r.guarded, None);
                names(ui, t("Übersprungen (!, 0):", "Skipped (!, 0):"), &r.skipped);
                names(ui, t("Gehört zu brename, nicht umbenannt:", "Belongs to brename, not renamed:"), &r.own);
                recovery_notes(ui, &r.ambiguous, &r.recovery, &r.warnings);
                let failed: Vec<String> = r.failed.iter().map(|(n, e)| format!("{n}: {e}")).collect();
                names(ui, t("Fehlgeschlagen:", "Failed:"), &failed);
            });
            return kit::dialog_close(ui, t("Schließen", "Close"), enter, esc);
        }
        let complete = r.renamed == r.of && r.taken.is_empty() && r.skipped.is_empty() && r.own.is_empty() && r.ambiguous.is_empty() && r.recovery.is_empty() && r.failed.is_empty() && r.guarded.is_empty();
        let title = if complete { t("Umbenennung abgeschlossen", "Renaming complete") } else { t("Nicht alles umbenannt", "Not everything renamed") };
        kit::dialog_content(ui, title, |ui| {
            ui.label(format!("{} {}", file_count_text(r.renamed), t("umbenannt.", "renamed.")));
            protection_boxes(ui, &r.guarded, None);
            names(ui, t("Name schon vergeben (D):", "Name already taken (D):"), &r.taken);
            names(ui, t("Übersprungen (!, 0):", "Skipped (!, 0):"), &r.skipped);
            names(ui, t("Gehört zu brename, nicht umbenannt:", "Belongs to brename, not renamed:"), &r.own);
            recovery_notes(ui, &r.ambiguous, &r.recovery, &r.warnings);
            let failed: Vec<String> = r.failed.iter().map(|(n, e)| format!("{n}: {e}")).collect();
            names(ui, t("Fehlgeschlagen:", "Failed:"), &failed);
        });
        kit::dialog_close(ui, t("Schließen", "Close"), enter, esc)
    })
}

fn recovery_notes(ui: &mut egui::Ui, ambiguous: &[String], recovery: &[String], warnings: &[String]) {
    names(ui, t("Übersprungen wegen unklarer Zuordnung auf FAT32", "Skipped because FAT32 files could not be told apart"), ambiguous);
    names(ui, t("Wiederherstellung nötig (jetzt → vorher)", "Recovery needed (current → original)"), recovery);
    names(ui, t("Hinweise zum Durchlauf", "Run details"), warnings);
}

fn by_folder(guarded: &[(String, std::path::PathBuf)]) -> Vec<(std::path::PathBuf, usize)> {
    let mut out: Vec<(std::path::PathBuf, usize)> = Vec::new();
    for (_, folder) in guarded {
        match out.iter_mut().find(|(f, _)| f == folder) {
            Some((_, n)) => *n += 1,
            None => out.push((folder.clone(), 1)),
        }
    }
    out
}

pub(super) fn protection_box(ui: &mut egui::Ui, folder: &std::path::Path, kept: &str, then: &str) {
    let p = kit::colors(ui);
    let exe = std::env::current_exe().map(|e| e.display().to_string()).unwrap_or_default();
    egui::Frame::new()
        .fill(p.warn.linear_multiply(0.12))
        .stroke(egui::Stroke::new(1.0_f32, p.warn.linear_multiply(0.5)))
        .corner_radius(4)
        .inner_margin(egui::Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                kit::icon(ui, kit::Icon::Warn, 16.0, p.warn);
                ui.add_space(4.0);
                let w = ui.available_width();
                ui.vertical(|ui| {
                    ui.set_width(w);
                    kit::dialog_text(
                        ui,
                        &tf!("Windows-Sicherheit lässt brename nicht schreiben in\n{}\n\n", "Windows Security does not let brename write to\n{}\n\n", folder.display()),
                        &[t("Der überwachte Ordnerzugriff schützt diesen Ordner.", "Controlled folder access protects this folder."), kept].join("\n").trim_end().to_string(),
                    );
                    ui.add_space(6.0);
                    for s in [
                        t(
                            "1. \"Schutzverlauf öffnen\" → Eintrag \"Zugriff auf geschützten Ordner blockiert\" aufklappen → \"Aktionen\" → \"Auf Gerät zulassen\"",
                            "1. \"Open protection history\" → open the entry \"Protected folder access blocked\" → \"Actions\" → \"Allow on device\"",
                        ),
                        t(
                            "2. Oder \"Ordnerschutz öffnen\" → \"Zugelassene App hinzufügen\" → \"Alle Apps durchsuchen\" → brename wählen (Pfad unten)",
                            "2. Or \"Open folder protection\" → \"Add an allowed app\" → \"Browse all apps\" → select brename (path below)",
                        ),
                        then,
                    ] {
                        ui.add(egui::Label::new(RichText::new(s).color(p.text)).wrap());
                    }
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        if kit::primary(ui, None, t("Schutzverlauf öffnen", "Open protection history"), true).clicked() {
                            super::help::open_url(crate::guard::HISTORY_URL);
                        }
                        if ui.button(t("Ordnerschutz öffnen", "Open folder protection")).clicked() {
                            super::help::open_url(crate::guard::SETTINGS_URL);
                        }
                        if ui.button(t("Pfad kopieren", "Copy path")).clicked() {
                            ui.ctx().copy_text(exe.clone());
                        }
                    });
                    ui.label(RichText::new(&exe).size(12.0).monospace().color(p.text));
                });
            });
        });
}

pub(super) fn protected_dialog(ctx: &egui::Context, folder: &std::path::Path) -> bool {
    kit::dialog_wide(ctx, "protected", 600.0, |ui| {
        let (enter, esc) = kit::info_keys(ui, "protected");
        kit::dialog_content(ui, t("Einstellungen nicht gespeichert", "Settings not saved"), |ui| {
            protection_box(
                ui,
                folder,
                "",
                t("Danach speichert brename wieder bei der nächsten Änderung.", "Then brename saves again with the next change."),
            );
        });
        kit::dialog_close(ui, t("Schließen", "Close"), enter, esc)
    })
}

fn protection_boxes(ui: &mut egui::Ui, guarded: &[(String, std::path::PathBuf)], back: Option<BackAction>) {
    for (folder, n) in by_folder(guarded) {
        let kept = match (back.is_some(), n) {
            (true, 1) => t("1 Datei hat noch den neuen Namen.", "1 file still has the new name.").to_string(),
            (true, _) => tf!("{} Dateien haben noch den neuen Namen.", "{} files still have the new name.", n),
            (false, 1) => t("1 Datei ist unverändert.", "1 file is unchanged.").to_string(),
            (false, _) => tf!("{} Dateien sind unverändert.", "{} files are unchanged.", n),
        };
        let then = back.map_or_else(|| t("Erneut auf \"Start\" klicken.", "Click \"Start\" again."), BackAction::retry);
        ui.add_space(6.0);
        protection_box(ui, &folder, &kept, then);
    }
}

pub(super) fn about_dialog(ctx: &egui::Context) -> bool {
    kit::dialog(ctx, "about", |ui| {
        let (enter, esc) = kit::info_keys(ui, "about");
        let version = env!("CARGO_PKG_VERSION");
        let version = version.strip_suffix(".0").unwrap_or(version);
        let icon = egui::Image::from_bytes("bytes://brename.svg", include_bytes!("../../res/brename.svg"));
        kit::dialog_card(ui, icon, &format!("brename {version}"), |ui| {
            ui.label(t("Dateien nach Regeln umbenennen", "Rename files by rules"));
            ui.add_space(8.0);
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.spacing_mut().interact_size.y = 20.0;
                if kit::centered_link(ui, "", t("Quellcode und Updates", "Source code and updates")) {
                    super::help::open_url("https://github.com/Bolle1987/brename/releases");
                }
                if kit::centered_link(ui, "© 2027 ", "Bolle") {
                    super::help::open_url("https://github.com/Bolle1987");
                }
                if kit::centered_link(ui, "☕ ", t("Danke sagen", "Say thanks")) {
                    super::help::open_url(t("https://chris-boll.de/danke", "https://chris-boll.de/donate"));
                }
            });
        });
        kit::dialog_close_centered(ui, t("Schließen", "Close"), enter, esc)
    })
}

pub(super) fn undone_dialog(ctx: &egui::Context, o: &Outcome, action: BackAction) -> bool {
    let width = if o.guarded.is_empty() { kit::DIALOG_W } else { 600.0 };
    kit::dialog_wide(ctx, "undone", width, |ui| {
        let (enter, esc) = kit::info_keys(ui, "undone");
        let title = if o.cancelled {
            t("Abgebrochen", "Cancelled")
        } else if o.incomplete() {
            t("Nicht alles zurückbenannt", "Not everything renamed back")
        } else {
            t("Alle Dateien zurückbenannt", "All files renamed back")
        };
        kit::dialog_content(ui, title, |ui| {
            if o.cancelled {
                ui.label(tf!("{} von {} Dateien zurückbenannt.", "{} of {} files renamed back.", o.done.len(), o.total));
                if o.guarded.is_empty() { ui.label(action.retry()); }
            } else {
                ui.label(format!("{} {}", file_count_text(o.done.len()), t("zurückbenannt.", "renamed back.")));
            }
            let guarded: Vec<(String, std::path::PathBuf)> = o.guarded.iter().map(|(j, f)| (j.old.clone(), f.clone())).collect();
            protection_boxes(ui, &guarded, Some(action));
            recovery_notes(ui, &o.ambiguous, &o.stranded.iter().map(|(job, _)| job.recovery_text()).collect::<Vec<_>>(), &o.warnings);
            let failed: Vec<String> = o.failed.iter().map(|(j, e)| format!("{}: {}", j.dir.join(&j.old).display(), crate::failure::text(e))).collect();
            names(ui, t("Fehlgeschlagen:", "Failed:"), &failed);
        });
        kit::dialog_close(ui, t("Schließen", "Close"), enter, esc)
    })
}

/// Some(true) for the main button, Some(false) for "Abbrechen"; with `enter` false only a
/// focused button handles Enter.
pub(super) fn confirm_dialog(ctx: &egui::Context, id: &str, title: &str, text: &str, ok: &str, enter: bool) -> Option<bool> {
    kit::dialog(ctx, id, |ui| {
        let (pressed, esc) = kit::dialog_keys(ui, id);
        let enter = enter && pressed;
        kit::dialog_content(ui, title, |ui| {
            if !text.is_empty() {
                ui.label(text);
            }
        });
        let (yes, no) = kit::dialog_buttons(ui, ok, true, Some(t("Abbrechen", "Cancel")), enter, esc);
        if yes {
            Some(true)
        } else if no {
            Some(false)
        } else {
            None
        }
    })
}

pub(super) fn font_controls(ui: &mut egui::Ui, size: &mut f32, mono: &mut bool) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        let sizes = [11.0, 12.0, 13.0, 13.5, 14.0, 15.0, 16.0, 18.0, 20.0, 24.0];
        let name = |s: f32| if s == 13.5 { t("13,5 (Standard)", "13.5 (default)").to_string() } else { format!("{s}") };
        let r = kit::combo("list-size").width(130.0).selected_text(name(*size)).show_ui(ui, |ui| {
            for s in sizes {
                changed |= ui.selectable_value(size, s, name(s)).changed();
            }
        });
        kit::popup_above(ui, &r.response);
        changed |= kit::choice(ui, mono, &[(false, "Segoe UI"), (true, t("Festbreite (Consolas)", "Fixed width (Consolas)"))]);
    });
    changed
}

/// Some(true) takes them, Some(false) cancels.
pub(super) fn font_dialog(ctx: &egui::Context, size: &mut f32, mono: &mut bool) -> Option<bool> {
    kit::dialog(ctx, "font", |ui| {
        let (enter, esc) = kit::dialog_keys(ui, "font");
        kit::dialog_content(ui, t("Schrift der Liste", "Font of the list"), |ui| {
            font_controls(ui, size, mono);
            ui.add_space(8.0);
            let sample = RichText::new("don_t stop.mp3  →  Don't Stop.mp3").size(*size);
            ui.label(if *mono { sample.monospace() } else { sample });
            if ui.button(t("Auf Standard zurücksetzen", "Reset to default")).clicked() {
                (*size, *mono) = (13.5, false);
            }
        });
        let (ok, cancel) = kit::dialog_buttons(ui, t("OK", "OK"), true, Some(t("Abbrechen", "Cancel")), enter, esc);
        if ok {
            Some(true)
        } else if cancel {
            Some(false)
        } else {
            None
        }
    })
}

/// Some(true) takes them, Some(false) cancels.
pub(super) fn restrictions_dialog(ctx: &egui::Context, r: &mut Restrictions) -> Option<bool> {
    kit::dialog_wide(ctx, "restrictions", 560.0, |ui| {
        let (enter, esc) = kit::dialog_keys(ui, "restrictions");
        let room = ui.ctx().content_rect().height() - 130.0;
        egui::ScrollArea::vertical().id_salt("restrictions-scroll").auto_shrink([false, true]).max_height(room).show(ui, |ui| kit::dialog_content(ui, t("Namensbeschränkungen", "Naming restrictions"), |ui| {
            let p = kit::colors(ui);
            ui.label(RichText::new(t(
                "Namen, die diese Regeln verletzen, bekommen \"0\", auch unveränderte.\nSo lässt sich prüfen, ob sie auf ein anderes Dateisystem passen.",
                "Names breaking these rules get \"0\", unchanged ones too.\nThis checks whether they fit another file system.",
            ))
            .size(12.5)
            .color(p.muted));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(t("Vorlage", "Preset"));
                let current = PRESETS.iter().find(|p| p.key == r.preset).map_or(t("Eigene Einstellungen", "Own settings"), |p| t(p.de, p.en));
                let combo = kit::combo("restriction-preset").width(260.0).selected_text(current).show_ui(ui, |ui| {
                    for p in &PRESETS {
                        if ui.selectable_label(r.preset == p.key, t(p.de, p.en)).clicked() {
                            *r = (p.make)();
                        }
                    }
                });
                kit::popup_above(ui, &combo.response);
            });
            egui::Grid::new("restriction-lengths").num_columns(5).spacing([10.0, 6.0]).show(ui, |ui| {
                for (label, min, max) in [
                    (t("Name", "Name"), &mut r.name_min, &mut r.name_max),
                    (t("Erweiterung", "Extension"), &mut r.ext_min, &mut r.ext_max),
                    (t("Ganzer Name", "Whole name"), &mut r.full_min, &mut r.full_max),
                ] {
                    ui.label(label);
                    ui.label(t("mindestens", "at least"));
                    number_box_as(ui, min, 0..=9999);
                    ui.label(t("höchstens", "at most"));
                    number_box_as(ui, max, 0..=9999);
                    ui.end_row();
                }
            });
            ui.horizontal(|ui| {
                ui.label(t("Trenner zwischen Name und Erweiterung", "Separator between name and extension"));
                kit::field(ui, egui::TextEdit::singleline(&mut r.separator).desired_width(40.0));
            });
            ui.add_enabled_ui(!r.separator.is_empty(), |ui| {
                ui.columns(2, |c| {
                    checkbox_changed(&mut c[0], &mut r.sep_first, t("darf am Anfang stehen", "may come first"));
                    checkbox_changed(&mut c[1], &mut r.sep_last, t("darf am Ende stehen", "may come last"));
                    checkbox_changed(&mut c[0], &mut r.two_seps, t("mehrere erlaubt", "more than one allowed"));
                    checkbox_changed(&mut c[1], &mut r.need_sep, t("mindestens einer nötig", "at least one needed"));
                });
            });
            ui.radio_value(&mut r.allow_only, false, t("Diese Zeichen verbieten (Groß/klein beachtet)", "Forbid these characters (case sensitive)"));
            ui.add_enabled_ui(!r.allow_only, |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(24.0);
                    kit::field(ui, egui::TextEdit::singleline(&mut r.forbidden).desired_width(200.0));
                    checkbox_changed(ui, &mut r.forbid_control, t("und Steuerzeichen", "and control characters"));
                });
            });
            ui.radio_value(&mut r.allow_only, true, t("Nur diese Zeichen erlauben (Groß/klein beachtet)", "Allow only these characters (case sensitive)"));
            ui.add_enabled_ui(r.allow_only, |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(24.0);
                    kit::field(ui, egui::TextEdit::singleline(&mut r.allowed).desired_width(420.0));
                });
            });
            if PRESETS.iter().find(|p| p.key == r.preset).is_some_and(|p| (p.make)() != *r) {
                r.preset.clear();
            }
            if !r.windows_safe() {
                ui.add_space(4.0);
                ui.label(RichText::new(t(
                    "Nur zur Prüfung: Start bleibt gesperrt.\nDiese Regeln lassen Namen zu, die Windows nicht annimmt.",
                    "For checking only: Start stays locked.\nThese rules allow names that Windows does not take.",
                ))
                .size(12.5)
                .color(p.warn_text));
            }
        }));
        let (ok, cancel) = kit::dialog_buttons(ui, t("OK", "OK"), true, Some(t("Abbrechen", "Cancel")), enter, esc);
        if ok {
            Some(true)
        } else if cancel {
            Some(false)
        } else {
            None
        }
    })
}
