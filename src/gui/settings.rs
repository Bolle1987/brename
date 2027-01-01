// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use super::kit::{self, Fluent, Icon};
use super::view::{Area, Show, DEFS};
use super::{App, Dialog, Page};
use crate::lang::t;
use eframe::egui::{self, RichText};

/// The sections: German, English, icon.
const SECTIONS: [(&str, &str, Fluent); 5] = [
    ("Allgemein", "General", Fluent::Settings),
    ("Darstellung", "Appearance", Fluent::PaintBrush),
    ("Ansicht", "View", Fluent::Layer),
    ("Protokoll", "Log", Fluent::List),
    ("Tastenkürzel", "Keyboard shortcuts", Fluent::Keyboard),
];

pub(super) const VIEW_TAB: usize = 2;
pub(super) const SHORTCUTS_TAB: usize = 4;

pub(super) fn section_name(tab: usize) -> &'static str {
    SECTIONS.get(tab).map_or("", |s| t(s.0, s.1))
}

/// Section, title (German, English) exactly as in its row, further search words.
const SEARCH: &[(usize, &str, &str, &str)] = &[
    (0, "Ansicht beim Start", "View at start", "standardansicht erweitert extended f2"),
    (0, "Gesetzte Werte speichern", "Save the values set", "regeln beim start texte zahlen zuletzt last werkseinstellungen factory"),
    (0, "Beim Beenden immer nachfragen", "Always ask before exiting", "frage exit"),
    (0, "Meldung \"Fertig\" unten rechts", "Note \"Done\" at the bottom right", "fertig done meldung note umbenannt renamed"),
    (0, "Automatisch nach Updates suchen", "Check for updates automatically", "version update github"),
    (0, "Regelmäßig sichern", "Back up regularly", "sicherung backup brename.json wiederherstellen restore"),
    (0, "Intervall", "Interval", "sicherung backup täglich wöchentlich daily weekly"),
    (0, "Aufbewahren", "Keep", "sicherung backup tage days löschen delete"),
    (0, "Höchstens", "At most", "sicherung backup anzahl count"),
    (0, "Speicherort", "Data location", "portabel portable appdata ordner folder"),
    (1, "Farbmodus", "Color mode", "hell dunkel light dark theme"),
    (1, "Sprache", "Language", "deutsch english"),
    (1, "Immer im Vordergrund", "Always on top", "fenster window"),
    (1, "Menüleiste immer zeigen", "Always show the menu bar", "alt menü menu f10"),
    (1, "Versteckte Dateien in der Liste", "Hidden files in the list", "ausgeblendet hidden attribut attribute"),
    (1, "Geschützte Systemdateien in der Liste", "Protected system files in the list", "system desktop.ini thumbs.db attribut attribute"),
    (1, "Diese Erweiterungen nie anzeigen", "Never show these extensions", "endung erweiterung extension sperrliste blacklist lnk url ausblenden hide"),
    (1, "Dateisymbole in der Liste", "File icons in the list", "symbol icon explorer"),
    (1, "Schrift der Liste", "Font of the list", "schriftgröße size festbreite consolas monospace"),
    (2, "Ansichtsprofile", "View profiles", "profil speichern laden umbenennen löschen zurücksetzen save load rename delete reset"),
    (2, "Ansicht anpassen", "Customize the view", "anpassen customize bereiche verschieben ausblenden einblenden move hide show"),
    (2, "Ansicht", "View", "standardansicht erweitert extended f2 funktionen functions beide keine"),
    (3, "Umbenennungen protokollieren", "Log renames", "protokoll log"),
    (3, "Aufbewahren", "Keep", "protokoll log tage days"),
    (3, "Protokollstufe", "Level", "diagnoseprotokoll diagnostic debug fehler"),
    (3, "Datei", "File", "diagnoseprotokoll diagnostic debug log pfad path öffnen open"),
    (3, "Höchstens", "At most", "diagnoseprotokoll diagnostic debug log mb größe size"),
    (3, "Absturzberichte", "Crash reports", "absturz crash dumps"),
    (4, "Tastenkürzel", "Keyboard shortcuts", "shortcut taste key"),
];

/// Section, German title, key of the card.
const CARD_SETTINGS: [(usize, &str, &str); 5] = [(0, "Intervall", "backup"), (0, "Aufbewahren", "backup"), (0, "Höchstens", "backup"), (3, "Datei", "diag"), (3, "Höchstens", "diag")];

pub(super) fn search_id() -> egui::Id {
    egui::Id::unique("settings-search")
}

fn search(query: &str) -> Vec<usize> {
    let words: Vec<String> = query.to_lowercase().split_whitespace().map(String::from).collect();
    if words.is_empty() {
        return Vec::new();
    }
    (0..SEARCH.len())
        .filter(|&i| {
            let (tab, de, en, more) = SEARCH[i];
            let hay = format!("{} {} {} {} {}", de, en, more, SECTIONS[tab].0, SECTIONS[tab].1).to_lowercase();
            words.iter().all(|w| hay.contains(w.as_str()))
        })
        .collect()
}

/// The keyboard shortcuts: group, command, keys.
fn shortcut_rows() -> Vec<(&'static str, &'static str, &'static str)> {
    vec![
        (t("Fenster", "Window"), t("Handbuch beim Abschnitt zum gezeigten Fenster", "Manual at the section of the window shown"), "F1"),
        (t("Fenster", "Window"), t("Standard- und erweiterte Ansicht umschalten", "Switch between standard and extended view"), "F2"),
        (t("Fenster", "Window"), t("Liste aktualisieren", "Refresh the list"), "F5"),
        (t("Fenster", "Window"), t("Einstellungen", "Settings"), t("Strg+,", "Ctrl+,")),
        (t("Fenster", "Window"), t("Menüleiste kurz zeigen oder ausblenden", "Show or hide the menu bar for a moment"), t("Alt oder F10", "Alt or F10")),
        (t("Fenster", "Window"), t("Ordner aus dem Ordnerfeld öffnen", "Open the folder in the folder field"), t("Eingabe", "Enter")),
        (t("Einstellungen", "Settings"), t("Einstellungen durchsuchen", "Search the settings"), t("Strg+F", "Ctrl+F")),
        (t("Einstellungen", "Settings"), t("Zurück zum Fenster", "Back to the window"), "Esc"),
        (t("Zahlenfelder", "Number fields"), t("Um eins erhöhen oder verringern", "Up or down by one"), t("↑ / ↓ oder Mausrad", "↑ / ↓ or mouse wheel")),
    ]
}

impl App {
    fn show_setting(&mut self, ctx: &egui::Context, i: usize) {
        let (tab, de, en, _) = SEARCH[i];
        self.page = Page::Settings;
        self.settings_tab = tab;
        if let Some((_, _, key)) = CARD_SETTINGS.iter().find(|(section, title, _)| *section == tab && *title == de) {
            kit::open_expander(ctx, key);
        }
        kit::mark(ctx, t(de, en));
    }

    pub(super) fn settings_nav(&mut self, ui: &mut egui::Ui) {
        let p = kit::colors(ui);
        ui.add_space(8.0);
        ui.spacing_mut().item_spacing.y = 2.0;
        let esc = if ui.visuals().dark_mode { p.muted } else { egui::Color32::from_rgb(0x60, 0x60, 0x69) };
        if kit::side_row(ui, Icon::ChevronLeft, t("Einstellungen", "Settings"), false, Some(("Esc", esc))).clicked() {
            self.page = Page::Main;
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add_space(4.0);
            let edit = egui::TextEdit::singleline(&mut self.settings_query).id(search_id()).hint_text(t("Einstellungen suchen", "Search settings")).desired_width(ui.available_width() - 12.0);
            let r = kit::field(ui, edit);
            if ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::F)) {
                r.request_focus();
            }
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                if let Some(&i) = search(&self.settings_query).first() {
                    self.show_setting(ui.ctx(), i);
                }
            }
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                if self.settings_query.is_empty() {
                    self.page = Page::Main;
                } else {
                    self.settings_query.clear();
                    r.request_focus();
                }
            }
        });
        ui.add_space(8.0);
        if !self.settings_query.trim().is_empty() {
            let found = search(&self.settings_query);
            if found.is_empty() {
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    ui.label(RichText::new(t("Nichts gefunden", "Nothing found")).size(12.5).color(p.muted));
                });
            }
            for i in found {
                let (tab, de, en, _) = SEARCH[i];
                if kit::side_row(ui, SECTIONS[tab].2, t(de, en), false, None).on_hover_text(format!("{}: {}", section_name(tab), t(de, en))).clicked() {
                    self.show_setting(ui.ctx(), i);
                }
            }
        } else {
            for (i, (de, en, icon)) in SECTIONS.iter().enumerate() {
                if kit::side_row(ui, *icon, t(de, en), self.settings_tab == i, None).clicked() {
                    self.settings_tab = i;
                }
            }
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(RichText::new(format!("brename {}", env!("CARGO_PKG_VERSION"))).size(11.5).color(p.muted));
            });
        });
    }

    pub(super) fn settings_page(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if self.dialog.is_none() && !ctx.egui_wants_keyboard_input() && !kit::list_open(&ctx) && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.page = Page::Main;
        }
        let tab = self.settings_tab.min(SECTIONS.len() - 1);
        let mut changed = false;
        egui::ScrollArea::vertical().id_salt(("settings", tab)).auto_shrink([false, false]).show(ui, |ui| {
            let full = ui.available_width();
            let w = (full - 48.0).clamp(300.0, 760.0);
            ui.horizontal(|ui| {
                ui.add_space(((full - w) / 2.0).max(16.0));
                ui.vertical(|ui| {
                    ui.set_width(w);
                    ui.add_space(24.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(section_name(tab)).size(28.0).family(egui::FontFamily::Name(kit::SEMIBOLD.into())));
                        if tab != SHORTCUTS_TAB {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if kit::tool(ui, Icon::Reset, t("Auf Standard zurücksetzen…", "Reset to defaults…"), true, "", true).clicked() {
                                    self.dialog = Some(Dialog::Reset(tab));
                                }
                            });
                        }
                    });
                    ui.add_space(16.0);
                    match tab {
                        0 => changed |= self.general_settings(ui),
                        1 => changed |= self.look_settings(ui),
                        VIEW_TAB => changed |= self.view_settings(ui),
                        3 => changed |= self.log_settings(ui),
                        _ => self.shortcut_list(ui),
                    }
                    ui.add_space(20.0);
                });
            });
        });
        if changed {
            self.apply_settings(&ctx);
        }
    }

    pub(super) fn apply_settings(&mut self, ctx: &egui::Context) {
        crate::lang::apply(&self.cfg.language);
        super::apply_theme(ctx, &self.cfg.theme);
        super::apply_on_top(ctx, self.cfg.window.always_on_top);
        crate::diag::init(&crate::config::home().join("logs"), self.cfg.logs.level, self.cfg.logs.max_mb);
        self.cfg.view = self.views.to_config();
        self.reset_left();
        self.save();
    }

    pub(super) fn reset_section(&mut self, ctx: &egui::Context, tab: usize) {
        let d = crate::config::Config::default();
        let w = &mut self.cfg.window;
        match tab {
            0 => {
                w.start_view = d.window.start_view;
                w.keep_values = d.window.keep_values;
                w.confirm_exit = d.window.confirm_exit;
                w.done_note = d.window.done_note;
                self.cfg.updates.auto = d.updates.auto;
                self.cfg.backup = d.backup;
            }
            1 => {
                w.always_on_top = d.window.always_on_top;
                w.menu_bar = d.window.menu_bar;
                w.show_hidden = d.window.show_hidden;
                w.show_system = d.window.show_system;
                w.never_exts = d.window.never_exts.clone();
                w.file_icons = d.window.file_icons;
                w.list_size = d.window.list_size;
                w.list_mono = d.window.list_mono;
                self.cfg.theme = d.theme;
                self.cfg.language = d.language;
            }
            VIEW_TAB => {
                self.views = Default::default();
                self.order = super::DEFAULT_BLOCK_ORDER.to_vec();
            }
            3 => self.cfg.logs = d.logs,
            _ => return,
        }
        self.apply_settings(ctx);
        self.note = Some(Box::new(move || crate::tf!("\"{}\" auf den Standard zurückgesetzt", "\"{}\" reset to the default", section_name(tab))));
    }

    fn general_settings(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = false;
        let w = &mut self.cfg.window;
        kit::section(ui, t("Startverhalten", "Start"), None, |ui| {
            kit::card_icon(Fluent::Layer);
            kit::row(ui, t("Ansicht beim Start", "View at start"), t("F2 schaltet jederzeit um.", "F2 switches at any time."), false, |ui| {
                let options = [
                    ("standard".to_string(), t("Standardansicht", "Standard view")),
                    ("extended".to_string(), t("Erweiterte Ansicht", "Extended view")),
                    ("last".to_string(), t("Zuletzt verwendet", "Last used")),
                ];
                changed |= kit::choice(ui, &mut w.start_view, &options);
            });
            kit::card_icon(Fluent::History);
            changed |= kit::toggle(ui, &mut w.keep_values, t("Gesetzte Werte speichern", "Save the values set"), t(
                "Texte und Zahlen der Regeln, Sortierung und Anzeige kommen beim nächsten Start wieder; angehakt ist dann nichts, umbenannt wird erst nach einem Haken.",
                "Texts and numbers of the rules, sorting and display come back at the next start; nothing is ticked then, and nothing is renamed before a tick.",
            ));
        });
        kit::section(ui, t("Beenden", "Exit"), None, |ui| {
            kit::card_icon(Fluent::DoorArrowRight);
            changed |= kit::toggle(ui, &mut w.confirm_exit, t("Beim Beenden immer nachfragen", "Always ask before exiting"), "");
        });
        kit::section(ui, t("Meldungen", "Notes"), None, |ui| {
            kit::card_icon(Fluent::Alert);
            changed |= kit::toggle(ui, &mut w.done_note, t("Meldung \"Fertig\" unten rechts", "Note \"Done\" at the bottom right"), t(
                "Nach dem Umbenennen und nach \"Alles rückgängig\"; Probleme zeigt brename immer in einem Fenster.",
                "After renaming and after \"Undo all\"; brename always shows problems in a window.",
            ));
        });
        changed |= self.update_settings(ui);
        changed |= self.backup_settings(ui);
        self.location_settings(ui);
        changed
    }

    /// The window takes the settings over at once, so its next save does not overwrite them.
    pub(super) fn restore_backup(&mut self, ctx: &egui::Context, file: &std::path::Path) {
        match crate::backup::restore(&crate::config::home(), file) {
            Ok(()) => {
                self.cfg = crate::config::Config::load();
                self.views = super::view::Views::from_config(&self.cfg.view);
                self.order = super::order_from(&self.cfg.window.order);
                self.folded = self.cfg.window.folded.iter().filter_map(|k| super::view::Area::from_key(k)).collect();
                crate::lang::apply(&self.cfg.language);
                super::apply_theme(ctx, &self.cfg.theme);
                super::apply_on_top(ctx, self.cfg.window.always_on_top);
                if let Some(saved) = self.cfg.last.clone() {
                    self.restore(saved);
                }
                self.session.rules.switch_off();
                self.note_info(t("Wiederhergestellt", "Restored"), file.display().to_string());
            }
            Err(e) => self.note_error(&e),
        }
    }

    fn backup_settings(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = false;
        let home = crate::config::home();
        let mut restore = None;
        let mut backed_up = None;
        kit::section(ui, t("Sicherung der Einstellungen", "Backup of the settings"), None, |ui| {
            let b = &mut self.cfg.backup;
            kit::card_icon(Fluent::Archive);
            kit::card_expander("backup");
            changed |= kit::toggle(ui, &mut b.on, t("Regelmäßig sichern", "Back up regularly"), t(
                "Einstellungen, Ansichten und die zuletzt verwendeten Regeln, beim Start",
                "Settings, views and the rules last used, at start",
            ));
            if kit::expanded(ui, "backup") {
                ui.add_enabled_ui(b.on, |ui| {
                    use crate::backup::Interval;
                    kit::row(ui, t("Intervall", "Interval"), "", true, |ui| {
                        let names = [(Interval::EveryStart, t("Bei jedem Start", "At every start")), (Interval::Daily, t("Täglich", "Daily")), (Interval::Weekly, t("Wöchentlich", "Weekly"))];
                        let current = names.iter().find(|(i, _)| *i == b.interval).map_or(names[0].1, |(_, n)| *n);
                        kit::combo("backup-interval").width(170.0).selected_text(current).show_ui(ui, |ui| {
                            for (i, n) in names {
                                changed |= ui.selectable_value(&mut b.interval, i, n).changed();
                            }
                        });
                    });
                    kit::row(ui, t("Aufbewahren", "Keep"), "", true, |ui| {
                        changed |= days_combo(ui, "keep-backups", &mut b.keep_days);
                    });
                    kit::row(ui, t("Höchstens", "At most"), t("Sicherungen; 0 = beliebig viele", "backups; 0 = any number"), true, |ui| {
                        changed |= super::number_box_as(ui, &mut b.max_count, 0..=999);
                    });
                });
            }
            let dir = crate::backup::backup_dir(&home);
            kit::card_icon(Fluent::FolderOpen);
            kit::row(ui, t("Sicherungen", "Backups"), &dir.display().to_string(), false, |ui| {
                self.open_button(ui, &dir);
                if ui.button(t("Wiederherstellen…", "Restore…")).clicked() {
                    restore = rfd::FileDialog::new().set_directory(&dir).add_filter("JSON", &["json"]).pick_file();
                }
                if ui.button(t("Jetzt sichern", "Back up now")).clicked() {
                    backed_up = Some(crate::backup::backup_now(&home));
                }
            });
        });
        if let Some(file) = restore {
            self.dialog = Some(Dialog::Restore(file));
        }
        match backed_up {
            Some(Ok(p)) => self.note_info(t("Gesichert", "Backed up"), p.display().to_string()),
            Some(Err(e)) => self.note_error(&e),
            None => {}
        }
        changed
    }

    fn location_settings(&mut self, ui: &mut egui::Ui) {
        use crate::backup::Location;
        let mut ask = None;
        kit::section(ui, t("Speicherort", "Data location"), None, |ui| {
            let loc = crate::backup::location();
            let text = match &loc {
                Location::Portable(_) => t("Portabel: Einstellungen, Sicherungen, Protokolle und Absturzberichte liegen im Programmordner.", "Portable: settings, backups, logs and crash reports are in the program folder."),
                Location::AppData(_) => t("Einstellungen, Sicherungen, Protokolle und Absturzberichte liegen im Benutzerprofil (AppData).", "Settings, backups, logs and crash reports are in the user profile (AppData)."),
                Location::Forced(_) => t("Festgelegt über die Umgebungsvariable BRENAME_HOME.", "Set by the environment variable BRENAME_HOME."),
            };
            let path = loc.path().to_path_buf();
            kit::card_icon(Fluent::FolderOpen);
            kit::row(ui, text, &path.display().to_string(), false, |ui| {
                self.open_button(ui, &path);
                match loc {
                    Location::Portable(_) => {
                        if ui.button(t("Nach AppData wechseln…", "Switch to AppData…")).clicked() {
                            ask = Some(Dialog::MoveData(false, false));
                        }
                    }
                    Location::AppData(_) => {
                        if ui.button(t("In den Programmordner wechseln…", "Switch to the program folder…")).clicked() {
                            ask = Some(Dialog::MoveData(true, false));
                        }
                    }
                    Location::Forced(_) => {}
                }
            });
            let old = std::path::PathBuf::from(&self.cfg.window.old_data);
            if !self.cfg.window.old_data.is_empty() && old != path && old != self.cfg.data_folder() && !matches!(loc, Location::Forced(_))
                && old.join(crate::config::CONFIG_FILE).try_exists().unwrap_or(true) {
                kit::card_icon(Fluent::Folder);
                kit::row(ui, t("Der bisherige Ordner liegt noch hier", "The previous folder is still here"), &old.display().to_string(), false, |ui| {
                    self.open_button(ui, &old);
                    if ui.button(t("In den Papierkorb…", "Move to Recycle Bin…")).clicked() {
                        ask = Some(Dialog::OldDataToBin);
                    }
                });
            }
        });
        if let Some(Dialog::MoveData(portable, _)) = ask {
            self.ask_move_data(portable);
        } else if ask.is_some() {
            self.dialog = ask;
        }
    }

    pub(super) fn ask_move_data(&mut self, portable: bool) {
        match crate::backup::switch_target(portable).and_then(|dir| crate::backup::settings_at(&dir)) {
            Ok(existing) => self.dialog = Some(Dialog::MoveData(portable, existing)),
            Err(e) => self.note_error(&e),
        }
    }

    pub(super) fn move_data(&mut self, ctx: &egui::Context, portable: bool, replace: bool) {
        self.switch_data(ctx, || crate::backup::move_data(portable, replace).map(|_| ()));
    }

    pub(super) fn switch_data(&mut self, ctx: &egui::Context, switch: impl FnOnce() -> anyhow::Result<()>) {
        let source = self.cfg.data_folder();
        if source != crate::config::home() {
            self.note_error(&anyhow::anyhow!(t("Der Speicherort hat sich geändert. Bitte brename neu starten.", "The data location has changed. Restart brename.")));
            return;
        }
        let Some(old) = source.to_str() else {
            self.note_error(&anyhow::anyhow!(t("Der Ordnername lässt sich nicht speichern.", "The folder name cannot be saved.")));
            return;
        };
        let previous = std::mem::replace(&mut self.cfg.window.old_data, old.to_owned());
        if let Err(e) = self.save_settings() {
            self.cfg.window.old_data = previous;
            self.note_error(&e.into());
            return;
        }
        match switch() {
            Ok(()) => {
                self.cfg.set_readonly();
                self.update = Default::default();
                crate::diag::info!("data folder changed to {}", crate::backup::location().path().display());
                self.restart_after_exit = true;
                self.exit_confirmed = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Err(e) => {
                self.cfg.window.old_data = previous;
                self.note_error(&e);
            }
        }
    }

    fn look_settings(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = false;
        kit::section(ui, t("Fenster", "Window"), None, |ui| {
            kit::card_icon(Fluent::DarkTheme);
            kit::row(ui, t("Farbmodus", "Color mode"), "", false, |ui| {
                let options: Vec<(String, &str)> = super::THEMES.iter().map(|(k, de, en)| (k.to_string(), t(de, en))).collect();
                changed |= kit::choice(ui, &mut self.cfg.theme, &options);
            });
            kit::card_icon(Fluent::LocalLanguage);
            kit::row(ui, t("Sprache", "Language"), "", false, |ui| {
                let options = [(String::new(), t("Systemsprache", "System language")), ("de".to_string(), "Deutsch"), ("en".to_string(), "English")];
                changed |= kit::choice(ui, &mut self.cfg.language, &options);
            });
            kit::card_icon(Fluent::Pin);
            changed |= kit::toggle(ui, &mut self.cfg.window.always_on_top, t("Immer im Vordergrund", "Always on top"), "");
            kit::card_icon(Fluent::List);
            changed |= kit::toggle(ui, &mut self.cfg.window.menu_bar, t("Menüleiste immer zeigen", "Always show the menu bar"), t("Sonst blendet Alt sie ein.", "Otherwise Alt shows it."));
        });
        kit::section(ui, t("Liste", "List"), None, |ui| {
            kit::card_icon(Fluent::EyeOff);
            changed |= kit::toggle(ui, &mut self.cfg.window.show_hidden, t("Versteckte Dateien in der Liste", "Hidden files in the list"), t(
                "Dateien und Ordner mit dem Attribut \"versteckt\"; sonst fehlen sie, auch beim Umbenennen.",
                "Files and folders with the attribute \"hidden\"; otherwise they are left out, also when renaming.",
            ));
            kit::card_icon(Fluent::EyeOff);
            changed |= kit::toggle(ui, &mut self.cfg.window.show_system, t("Geschützte Systemdateien in der Liste", "Protected system files in the list"), t(
                "Dateien mit dem Attribut \"System\" wie desktop.ini und thumbs.db; Windows braucht sie, umbenennen schadet meist.",
                "Files with the attribute \"system\" such as desktop.ini and thumbs.db; Windows needs them, renaming mostly does harm.",
            ));
            kit::card_icon(Fluent::EyeOff);
            let never = &mut self.cfg.window.never_exts;
            kit::row(ui, t("Diese Erweiterungen nie anzeigen", "Never show these extensions"), t("Mit Komma getrennt, zum Beispiel: lnk, url", "Separated by commas, for example: lnk, url"), false, |ui| {
                changed |= kit::field(ui, egui::TextEdit::singleline(never).desired_width(180.0)).changed();
            });
            kit::card_icon(Fluent::Folder);
            changed |= kit::toggle(ui, &mut self.cfg.window.file_icons, t("Dateisymbole in der Liste", "File icons in the list"), t(
                "Die Symbole des Windows-Explorers vor den Namen, je Dateityp.",
                "The icons of the Windows File Explorer before the names, per file type.",
            ));
            kit::card_icon(Fluent::List);
            let w = &mut self.cfg.window;
            kit::row(ui, t("Schrift der Liste", "Font of the list"), t("Auch über \"Schrift…\" in der Leiste über der Liste.", "Also through \"Font…\" in the bar above the list."), false, |ui| {
                changed |= super::list::font_controls(ui, &mut w.list_size, &mut w.list_mono);
            });
        });
        changed
    }

    fn view_settings(&mut self, ui: &mut egui::Ui) -> bool {
        self.profile_settings(ui);
        let mut changed = false;
        let p = kit::colors(ui);
        let all = [Show::Both, Show::Standard, Show::Extended, Show::Never];
        let colored = |s: Show| {
            let text = RichText::new(s.label());
            match s {
                Show::Standard => text.color(p.accent),
                Show::Never => text.color(p.muted),
                _ => text,
            }
        };
        ui.label(RichText::new(t(
            "Je Funktion: in beiden Ansichten, nur in der Standardansicht, nur in der erweiterten Ansicht (F2) oder in keiner. Ein Bereich ohne Funktion fehlt in der Ansicht ganz.",
            "Per function: in both views, only in the standard view, only in the extended view (F2) or in none. An area without any function is left out of the view.",
        ))
        .size(12.5)
        .color(p.muted));
        ui.add_space(12.0);
        for area in Area::ALL {
            let mut set_all: Option<Show> = None;
            let mut action = |ui: &mut egui::Ui| {
                kit::combo(("all", area)).width(130.0).selected_text(t("Alle auf…", "All to…")).show_ui(ui, |ui| {
                    for s in all {
                        if ui.selectable_label(false, colored(s)).clicked() {
                            set_all = Some(s);
                        }
                    }
                });
            };
            let views = &mut self.views;
            kit::section(ui, area.title(), Some(&mut action), |ui| {
                for d in DEFS.iter().filter(|d| d.area == area) {
                    let current = views.get(d.f);
                    kit::row(ui, t(d.title.0, d.title.1), t(d.desc.0, d.desc.1), false, |ui| {
                        kit::combo(("show", d.key)).width(130.0).selected_text(colored(current)).show_ui(ui, |ui| {
                            for s in all {
                                if ui.selectable_label(current == s, colored(s)).clicked() && current != s {
                                    views.set.insert(d.f, s);
                                    changed = true;
                                }
                            }
                        });
                    });
                }
            });
            if let Some(s) = set_all {
                for d in DEFS.iter().filter(|d| d.area == area) {
                    self.views.set.insert(d.f, s);
                }
                changed = true;
            }
        }
        changed
    }

    fn open_button(&mut self, ui: &mut egui::Ui, dir: &std::path::Path) {
        if ui.add_enabled(self.explorer_job.is_none(), egui::Button::new(t("Öffnen", "Open"))).clicked() {
            self.open_in_explorer(dir, true);
        }
    }

    fn log_settings(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = false;
        let dir = crate::config::renames::dir();
        kit::section(ui, t("Umbenennungen", "Renames"), None, |ui| {
            kit::card_icon(Fluent::List);
            changed |= kit::toggle(ui, &mut self.cfg.logs.renames, t("Umbenennungen protokollieren", "Log renames"), t(
                "Jede umbenannte Datei mit altem und neuem Namen, auch \"Alles rückgängig\"; eine Datei je Tag.",
                "Every renamed file with its old and new name, also \"Undo all\"; one file per day.",
            ));
            kit::card_icon(Fluent::FolderOpen);
            kit::row(ui, t("Ordner", "Folder"), &dir.display().to_string(), false, |ui| self.open_button(ui, &dir));
            kit::card_icon(Fluent::History);
            kit::row(ui, t("Aufbewahren", "Keep"), t("Ältere werden beim nächsten Start gelöscht.", "Older ones are deleted at the next start."), false, |ui| {
                changed |= days_combo(ui, "keep-logs", &mut self.cfg.logs.keep_days);
            });
        });
        let logs = dir;
        kit::section(ui, t("Diagnoseprotokoll", "Diagnostic log"), None, |ui| {
            use crate::diag::Level;
            kit::card_icon(Fluent::Bug);
            kit::card_expander("diag");
            kit::row(ui, t("Protokollstufe", "Level"), t("Für die Fehlersuche; im Alltag aus.", "For tracking down problems; off in everyday use."), false, |ui| {
                let names = [(Level::Off, t("Aus", "Off")), (Level::Error, t("Fehler", "Errors")), (Level::Info, t("Hinweise", "Information")), (Level::Debug, t("Ausführlich", "Detailed"))];
                let current = names.iter().find(|(l, _)| *l == self.cfg.logs.level).map_or(names[0].1, |(_, n)| *n);
                kit::combo("log-level").width(170.0).selected_text(current).show_ui(ui, |ui| {
                    for (l, n) in names {
                        changed |= ui.selectable_value(&mut self.cfg.logs.level, l, n).changed();
                    }
                });
            });
            if kit::expanded(ui, "diag") {
                ui.add_enabled_ui(self.cfg.logs.level != Level::Off, |ui| {
                    let file = crate::diag::debug_log_path(&logs);
                    kit::row(ui, t("Datei", "File"), &file.display().to_string(), true, |ui| self.open_button(ui, &logs));
                    kit::row(ui, t("Höchstens", "At most"), t("MB, dann beginnt die Datei neu", "MB, then the file starts over"), true, |ui| {
                        changed |= super::number_box_as(ui, &mut self.cfg.logs.max_mb, 1..=100);
                    });
                });
            }
        });
        kit::section(ui, t("Absturzberichte", "Crash reports"), None, |ui| {
            let dumps = crate::config::home().join("dumps");
            kit::card_icon(Fluent::FolderOpen);
            kit::row(ui, t("Ordner", "Folder"), t(
                "Stürzt brename ab, steht hier eine Textdatei mit Fehler und Version.",
                "If brename crashes, a text file with the error and the version is put here.",
            ), false, |ui| self.open_button(ui, &dumps));
            kit::card_icon(Fluent::History);
            kit::row(ui, t("Aufbewahren", "Keep"), "", false, |ui| {
                changed |= days_combo(ui, "keep-dumps", &mut self.cfg.logs.dumps_keep_days);
            });
        });
        changed
    }

    fn shortcut_list(&mut self, ui: &mut egui::Ui) {
        kit::field(ui, egui::TextEdit::singleline(&mut self.shortcut_filter).hint_text(t("Befehl oder Tastenkürzel suchen", "Search a command or shortcut")).desired_width(f32::INFINITY));
        ui.add_space(14.0);
        let needle = self.shortcut_filter.to_lowercase();
        let rows = shortcut_rows();
        let mut heads: Vec<&str> = Vec::new();
        for (head, ..) in &rows {
            if !heads.contains(head) {
                heads.push(head);
            }
        }
        for head in heads {
            let shown: Vec<_> =
                rows.iter().filter(|(h, name, keys)| *h == head && (needle.is_empty() || name.to_lowercase().contains(&needle) || keys.to_lowercase().contains(&needle))).collect();
            if shown.is_empty() {
                continue;
            }
            kit::list_section(ui, head, None, |ui| {
                for (_, name, keys) in shown {
                    kit::row(ui, name, "", false, |ui| {
                        ui.label(RichText::new(*keys).monospace());
                    });
                }
            });
        }
    }
}

pub(super) fn start_backup(cfg: &crate::config::Config) {
    let home = crate::config::home();
    if cfg.backup.on && crate::backup::due(&home, cfg.backup.interval, std::time::SystemTime::now()) {
        match crate::backup::backup_now(&home) {
            Ok(p) => {
                crate::diag::info!("settings backed up to {}", p.display());
                match crate::backup::prune(&home, cfg.backup.keep_days, cfg.backup.max_count) {
                    Ok(n) => crate::diag::debug!("old backups deleted: {n}"),
                    Err(e) => crate::diag::debug!("old backups not deleted: {e}"),
                }
            }
            Err(e) => crate::diag::error!("backup failed: {e:#}"),
        }
    }
}

pub(super) fn start_logs(cfg: &crate::config::Config) {
    let logs = crate::config::home().join("logs");
    crate::diag::init(&logs, cfg.logs.level, cfg.logs.max_mb);
    crate::config::renames::clean(cfg.logs.keep_days);
    let crash = format!("{}crash-", crate::config::PREFIX);
    let _ = crate::diag::clean(&crate::config::home().join("dumps"), cfg.logs.dumps_keep_days, |n| n.starts_with(&crash));
}

/// 0 means "Unbegrenzt".
fn days_combo(ui: &mut egui::Ui, id: &str, days: &mut u32) -> bool {
    let name = |d: u32| match d {
        0 => t("Unbegrenzt", "Unlimited").to_string(),
        365 => t("1 Jahr", "1 year").to_string(),
        d => crate::tf!("{d} Tage", "{d} days"),
    };
    let mut changed = false;
    kit::combo(id).width(170.0).selected_text(name(*days)).show_ui(ui, |ui| {
        for d in [7, 14, 30, 90, 365, 0] {
            changed |= ui.selectable_value(days, d, name(d)).changed();
        }
    });
    changed
}
