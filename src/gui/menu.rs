// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use super::view::{Area, LIST_BAR, Function};
use super::{kit, App, Columns, Dialog, Page};
use crate::lang::t;
use eframe::egui::{self, Key, Modifiers, RichText};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Act {
    OpenFolder,
    Settings,
    Logs,
    Quit,
    Start,
    Undo,
    AllOff,
    Extended,
    Refresh,
    Instant,
    Check,
    Columns(Columns),
    Font,
    ResetColumns,
    Icons,
    Customize,
    Profile(usize),
    SaveProfile,
    ResetView,
    MenuBar,
    Theme(&'static str),
    Language(&'static str),
    Shortcuts,
    HelpPage,
    Manual,
    Updates,
    About,
    BarFn(Function),
}

fn item(ui: &mut egui::Ui, text: &str, keys: &str, enabled: bool, a: Act, out: &mut Option<Act>) {
    if ui.add_enabled(enabled, egui::Button::new(text).shortcut_text(keys)).clicked() {
        *out = Some(a);
        ui.close();
    }
}

fn check(ui: &mut egui::Ui, on: bool, text: &str, a: Act, out: &mut Option<Act>) {
    let mut on = on;
    if kit::checkbox(ui, &mut on, text).clicked() {
        *out = Some(a);
        ui.close();
    }
}

impl App {
    /// Runs before the other keys are handled.
    pub(super) fn menu_keys(&mut self, ctx: &egui::Context) {
        self.alt_tap(ctx);
        ctx.input_mut(|i| {
            if i.consume_key(Modifiers::NONE, Key::F10) && !self.cfg.window.menu_bar {
                self.menu_peek = !self.menu_peek;
            }
            if self.menu_peek && i.consume_key(Modifiers::NONE, Key::Escape) {
                self.menu_peek = false;
            }
        });
    }

    fn alt_tap(&mut self, ctx: &egui::Context) {
        let (alt, other) = ctx.input(|i| {
            // Alt+Tab, Alt+Print and Alt+wheel count as other keys: the window loses the focus, the
            // key never arrives, or the wheel turns.
            let other = i.events.iter().any(|e| {
                matches!(e, egui::Event::Key { .. } | egui::Event::Text(_) | egui::Event::PointerButton { .. } | egui::Event::MouseWheel { .. } | egui::Event::WindowFocused(_))
            }) || !i.focused;
            (i.modifiers.alt && !i.modifiers.ctrl && !i.modifiers.shift, other)
        });
        if alt {
            if !self.alt_down {
                self.alt_down = true;
                self.alt_clean = true;
            }
            if other {
                self.alt_clean = false;
            }
        } else if self.alt_down {
            self.alt_down = false;
            if self.alt_clean && !other {
                self.menu_peek = !self.menu_peek;
            }
        }
    }

    pub(super) fn menu_bar(&mut self, ui: &mut egui::Ui) {
        if !self.cfg.window.menu_bar && !self.menu_peek {
            return;
        }
        let mut out = None;
        egui::Panel::top("menu").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button(t("Datei", "File"), |ui| self.file_items(ui, &mut out));
                ui.menu_button(t("Bearbeiten", "Edit"), |ui| self.edit_items(ui, &mut out));
                ui.menu_button(t("Ansicht", "View"), |ui| self.view_items(ui, &mut out));
                ui.menu_button(t("Hilfe", "Help"), |ui| self.help_items(ui, &mut out));
            });
        });
        if let Some(a) = out {
            self.menu_peek = false;
            self.act(ui.ctx(), a);
        }
    }

    fn file_items(&self, ui: &mut egui::Ui, out: &mut Option<Act>) {
        let idle = self.run.is_none();
        item(ui, t("Ordner wählen…", "Select folder…"), "", idle, Act::OpenFolder, out);
        ui.separator();
        item(ui, t("Einstellungen", "Settings"), t("Strg+,", "Ctrl+,"), true, Act::Settings, out);
        item(ui, t("Protokoll-Ordner öffnen", "Open log folder"), "", self.explorer_job.is_none(), Act::Logs, out);
        ui.separator();
        item(ui, t("Beenden", "Exit"), "", true, Act::Quit, out);
    }

    fn edit_items(&self, ui: &mut egui::Ui, out: &mut Option<Act>) {
        let idle = self.run.is_none();
        item(ui, t("Start", "Start"), "", self.can_start(), Act::Start, out);
        item(ui, t("Alles rückgängig", "Undo all"), "", idle && !self.session.history.is_empty() && self.load_job.is_none(), Act::Undo, out);
        ui.separator();
        item(ui, t("Alle Haken entfernen", "Untick all rules"), "", idle, Act::AllOff, out);
    }

    pub(super) fn view_items(&self, ui: &mut egui::Ui, out: &mut Option<Act>) {
        let idle = self.run.is_none();
        check(ui, self.extended, t("Erweiterte Ansicht", "Extended view"), Act::Extended, out);
        item(ui, t("Aktualisieren", "Refresh"), "F5", idle, Act::Refresh, out);
        ui.separator();
        if self.shows(Function::Preview) {
            check(ui, self.instant, t("Sofortvorschau", "Instant preview"), Act::Instant, out);
        }
        if self.shows(Function::Check) {
            check(ui, self.session.check, t("Sofort prüfen", "Check instantly"), Act::Check, out);
        }
        if self.shows(Function::ListView) {
            ui.menu_button(t("Spalten", "Columns"), |ui| {
                for (c, label) in [(Columns::Both, t("Name und Vorschau", "Name and preview")), (Columns::Old, t("Nur Name", "Name only")), (Columns::New, t("Nur Vorschau", "Preview only"))] {
                    if ui.radio(self.columns == c, label).clicked() {
                        *out = Some(Act::Columns(c));
                        ui.close();
                    }
                }
            });
            item(ui, t("Schrift…", "Font…"), "", true, Act::Font, out);
            item(ui, t("Spalten zurücksetzen", "Reset columns"), "", true, Act::ResetColumns, out);
        }
        check(ui, self.cfg.window.file_icons, t("Dateisymbole", "File icons"), Act::Icons, out);
        ui.separator();
        item(ui, t("Ansicht anpassen…", "Customize the view…"), "", true, Act::Customize, out);
        ui.menu_button(t("Ansichtsprofile", "View profiles"), |ui| {
            let active = self.active_profile();
            for (i, p) in self.cfg.profiles.iter().enumerate() {
                if ui.radio(active == Some(i), p.name.as_str()).clicked() {
                    *out = Some(Act::Profile(i));
                    ui.close();
                }
            }
            if !self.cfg.profiles.is_empty() {
                ui.separator();
            }
            item(ui, t("Speichern unter…", "Save as…"), "", true, Act::SaveProfile, out);
            item(ui, t("Zurücksetzen…", "Reset…"), "", true, Act::ResetView, out);
        });
        check(ui, self.cfg.window.menu_bar, t("Menüleiste immer zeigen", "Always show the menu bar"), Act::MenuBar, out);
        ui.separator();
        ui.menu_button(t("Farbmodus", "Color mode"), |ui| {
            for (k, de, en) in super::THEMES {
                if ui.radio(self.cfg.theme == k, t(de, en)).clicked() {
                    *out = Some(Act::Theme(k));
                    ui.close();
                }
            }
        });
        ui.menu_button(t("Sprache", "Language"), |ui| {
            for (k, name) in [("", t("Systemsprache", "System language")), ("de", "Deutsch"), ("en", "English")] {
                if ui.radio(self.cfg.language == k, name).clicked() {
                    *out = Some(Act::Language(k));
                    ui.close();
                }
            }
        });
    }

    fn help_items(&self, ui: &mut egui::Ui, out: &mut Option<Act>) {
        item(ui, t("Hilfe zu dieser Seite", "Help on this page"), "F1", true, Act::HelpPage, out);
        item(ui, t("Handbuch", "Manual"), "", true, Act::Manual, out);
        item(ui, t("Tastenkürzel", "Keyboard shortcuts"), "", true, Act::Shortcuts, out);
        ui.separator();
        item(ui, super::update::texts().check, "", true, Act::Updates, out);
        item(ui, t("Über brename", "About brename"), "", true, Act::About, out);
    }

    pub(super) fn bar_items(&self, ui: &mut egui::Ui, out: &mut Option<Act>) {
        ui.label(RichText::new(t("Leiste", "Bar")).size(12.0).color(kit::colors(ui).muted));
        for d in super::view::DEFS.iter().filter(|d| d.area == Area::List && LIST_BAR.contains(&d.f)) {
            check(ui, self.shows(d.f), t(d.title.0, d.title.1), Act::BarFn(d.f), out);
        }
        ui.separator();
        self.view_items(ui, out);
    }

    pub(super) fn act(&mut self, ctx: &egui::Context, a: Act) {
        let idle = self.run.is_none();
        match a {
            Act::OpenFolder if idle => {
                if let Some(folder) = rfd::FileDialog::new().set_directory(&self.session.folder).pick_folder() {
                    self.open_folder(folder);
                }
            }
            Act::Settings => self.page = Page::Settings,
            Act::Logs => self.open_in_explorer(&crate::config::renames::dir(), true),
            Act::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Act::Start if self.can_start() => self.start_run(),
            Act::Undo if idle && !self.session.history.is_empty() && self.load_job.is_none() => {
                self.spawn_undo();
            }
            Act::AllOff if idle => self.session.rules.switch_off(),
            Act::Extended => {
                self.extended = !self.extended;
                self.reset_left();
            }
            Act::Refresh if idle => self.refresh(),
            Act::Instant => self.instant = !self.instant,
            Act::Check => self.session.check = !self.session.check,
            Act::Columns(c) => self.columns = c,
            Act::Font => self.dialog = Some(Dialog::Font(self.cfg.window.list_size, self.cfg.window.list_mono)),
            Act::ResetColumns => self.reset_columns(),
            Act::Icons => {
                self.cfg.window.file_icons = !self.cfg.window.file_icons;
                self.save();
            }
            Act::Customize => self.start_customizing(),
            Act::Profile(i) => self.load_profile(i),
            Act::SaveProfile => self.save_profile_dialog(),
            Act::ResetView => self.reset_view_dialog(),
            Act::MenuBar => {
                self.cfg.window.menu_bar = !self.cfg.window.menu_bar;
                self.menu_peek = false;
                self.save();
            }
            Act::Theme(k) => {
                self.cfg.theme = k.into();
                super::apply_theme(ctx, k);
                self.save();
            }
            Act::Language(k) => {
                self.cfg.language = k.into();
                crate::lang::apply(k);
                self.save();
            }
            Act::Shortcuts => {
                self.page = Page::Settings;
                self.settings_tab = super::settings::SHORTCUTS_TAB;
            }
            Act::HelpPage => super::help::open(Some(self.page_anchor())),
            Act::Manual => super::help::open(None),
            Act::Updates => self.check_updates(ctx),
            Act::About => self.dialog = Some(Dialog::About),
            Act::BarFn(f) => self.show_function(f, !self.shows(f)),
            _ => {}
        }
    }
}
