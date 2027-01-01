// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use super::view::{Area, Function};
use super::{kit, number_box_as, App, BlockDrag};
use crate::lang::t;
use crate::number::{Op, System};
use crate::rules::{CaseFirst, CaseThen, Pick};
use crate::split::{Occurrence, Target};
use eframe::egui::{self, RichText};
use egui::text::{CCursor, CCursorRange};

pub(super) fn pick<T: PartialEq + Copy>(ui: &mut egui::Ui, id: &str, value: &mut T, options: &[(T, &str)], width: f32) {
    let shown = options.iter().find(|(v, _)| v == value).map_or("", |o| o.1);
    kit::combo(id).width(width).selected_text(shown).show_ui(ui, |ui| {
        for (v, label) in options {
            ui.selectable_value(value, *v, *label);
        }
    });
}

pub(super) fn checkbox_changed(ui: &mut egui::Ui, value: &mut bool, text: &str) -> bool {
    kit::checkbox(ui, value, text).changed()
}

fn label(ui: &mut egui::Ui, text: &str) {
    let p = kit::colors(ui);
    ui.label(RichText::new(text).color(p.text));
}

fn muted(ui: &mut egui::Ui, text: &str) {
    let p = kit::colors(ui);
    ui.label(RichText::new(text).size(12.0).color(p.muted));
}

/// The entries of the placeholder menu: menu, German and English title, code.
const PLACEHOLDERS: [(&str, &str, &str, &str); 17] = [
    ("Dateiname", "Name", "Name", "<n>"),
    ("Dateiname", "Erweiterung", "Extension", "<e>"),
    ("Dateiname", "Trenner", "Separator", "<i>"),
    ("Dateiname", "Länge des Namens", "Length of the name", "<l>"),
    ("Dateiname", "Länge des Namens, mit Nullen", "Length of the name, zero-padded", "<l&>"),
    ("Dateiname", "Größe", "Size", "<s>"),
    ("Dateiname", "Größe, mit Nullen", "Size, zero-padded", "<s&>"),
    ("Datum", "Änderungsdatum", "Date modified", "<dDDD, ddcc of MMM yyyy>"),
    ("Datum", "Uhrzeit", "Time", "<thh ii ss>"),
    ("Datum", "Uhrzeit englisch", "Time, English", "<thhpp ii ss>"),
    ("Datum", "Heutiges Datum", "Today's date", "<Dddcc of MMM yyyy>"),
    ("Pfad", "Ganzer Pfad", "Full path", "<p>"),
    ("Pfad", "Ordner", "Folder", "<f>"),
    ("Nummer", "Nummer in der Ordnerreihenfolge", "Number in folder order", "<#o&>"),
    ("Nummer", "Nummer in der Liste", "Number in the list", "<##&>"),
    ("Nummer", "Anzahl Dateien", "Number of files", "<#t>"),
    ("Nummer", "Zufällige Nummer", "Random number", "<#r>"),
];

const MENUS: [(&str, &str); 4] = [("Dateiname", "File name"), ("Datum", "Date"), ("Pfad", "Path"), ("Nummer", "Number")];

impl App {
    fn text(&self, ui: &mut egui::Ui, value: &mut String, width: f32, hint: &str, placeholders: bool) -> egui::Response {
        let edit = egui::TextEdit::singleline(value).desired_width(width).hint_text(hint);
        let mut r = kit::field(ui, edit);
        if placeholders && self.shows(Function::Placeholders) {
            let mut chosen = None;
            r.context_menu(|ui| {
                for (de, en) in MENUS {
                    ui.menu_button(t(de, en), |ui| {
                        for (_, title_de, title_en, code) in PLACEHOLDERS.iter().filter(|e| e.0 == de) {
                            if ui.button(format!("{}   {code}", t(title_de, title_en))).clicked() {
                                chosen = Some(*code);
                                ui.close();
                            }
                        }
                    });
                }
            });
            if let Some(code) = chosen {
                let mut state = egui::TextEdit::load_state(ui.ctx(), r.id).unwrap_or_default();
                let at = state.cursor.char_range().map_or(value.chars().count(), |c| c.primary.index.0.min(value.chars().count()));
                let byte = value.char_indices().nth(at).map_or(value.len(), |(b, _)| b);
                value.insert_str(byte, code);
                state.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(at + code.chars().count()))));
                state.store(ui.ctx(), r.id);
                r.request_focus();
                // As typed: the caller switches its rule on when the field changed.
                r.mark_changed();
            }
        }
        r
    }

    fn forbidden_hint(&self, ui: &mut egui::Ui, typed: &str) {
        let bad: Vec<String> = crate::check::forbidden_in(typed, &self.session.rules.number.marker).iter().map(|c| format!("\"{c}\"")).collect();
        let Some((last, rest)) = bad.split_last() else {
            return;
        };
        let text = if rest.is_empty() {
            crate::tf!("{} ist in Dateinamen nicht erlaubt", "{} is not allowed in file names", last)
        } else {
            crate::tf!("{}{}{} sind in Dateinamen nicht erlaubt", "{}{}{} are not allowed in file names", rest.join(", "), t(" und ", " and "), last)
        };
        let p = kit::colors(ui);
        ui.label(RichText::new(text).size(12.0).color(p.warn_text));
    }

    fn section(&mut self, ui: &mut egui::Ui, area: Area, hint: &str, lifted: bool, add: impl FnOnce(&mut Self, &mut egui::Ui)) -> Option<egui::Response> {
        if !self.views.area(area, self.extended) || area == Area::List {
            return None;
        }
        let p = kit::colors(ui);
        let folded = self.folded.contains(&area);
        let mut frame = egui::Frame::new()
            .fill(p.card)
            .stroke(egui::Stroke::new(1.0_f32, if lifted { p.accent } else { p.border }))
            .corner_radius(6)
            .inner_margin(egui::Margin { left: 12, right: 12, top: 4, bottom: 8 });
        if lifted {
            frame = frame.shadow(ui.visuals().popup_shadow);
        }
        let mut grip = None;
        let mut fold = false;
        frame.show(
            ui,
            |ui| {
                ui.set_width(ui.available_width());
                let head = ui
                    .horizontal(|ui| {
                        ui.set_min_height(28.0);
                        kit::icon(ui, if folded { kit::Icon::ChevronRight } else { kit::Icon::ChevronDown }, 12.0, p.muted);
                        ui.label(RichText::new(area.title()).size(14.0).family(egui::FontFamily::Name(kit::SEMIBOLD.into())).color(p.text));
                        if !hint.is_empty() {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| muted(ui, hint));
                        }
                    })
                    .response;
                let head = ui.interact(head.rect, ui.scope_id().with(("fold", area)), egui::Sense::click_and_drag());
                if head.hovered() && !lifted {
                    ui.ctx().set_cursor_icon(if self.customizing { egui::CursorIcon::Grab } else { egui::CursorIcon::PointingHand });
                }
                let mut hide = false;
                head.context_menu(|ui| {
                    if ui.button(if folded { t("Ausklappen", "Unfold") } else { t("Einklappen", "Fold") }).clicked() {
                        fold = true;
                        ui.close();
                    }
                    if ui.button(t("Ausblenden", "Hide")).clicked() {
                        hide = true;
                        ui.close();
                    }
                    ui.separator();
                    self.view_menu(ui);
                });
                if hide {
                    self.views.hide(area, self.extended);
                    self.cfg.view = self.views.to_config();
                    self.save();
                }
                if head.clicked() || fold {
                    if folded {
                        self.folded.remove(&area);
                    } else {
                        self.folded.insert(area);
                    }
                }
                if !folded {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    if self.customizing {
                        self.function_cards(ui, area);
                    } else {
                        add(self, ui);
                    }
                }
                grip = Some(head);
            },
        );
        ui.add_space(8.0);
        grip
    }

    fn block(&mut self, ui: &mut egui::Ui, b: Area, lifted: bool) -> Option<egui::Response> {
        if self.run.is_some() && b != Area::List {
            return ui
                .scope(|ui| {
                    ui.disable();
                    self.section_block(ui, b, lifted)
                })
                .inner;
        }
        self.section_block(ui, b, lifted)
    }

    fn section_block(&mut self, ui: &mut egui::Ui, b: Area, lifted: bool) -> Option<egui::Response> {
        match b {
            Area::Files => self.section(ui, b, "", lifted, |a, ui| a.files(ui)),
            Area::List => {
                let grip = self.start_bar(ui, lifted);
                if self.customizing {
                    self.function_cards(ui, b);
                    ui.add_space(8.0);
                }
                grip
            }
            Area::Edit => {
                let hint = if self.shows(Function::Number) { t("\"$\" wird zur Nummer", "\"$\" becomes the number") } else { "" };
                self.section(ui, b, hint, lifted, |a, ui| a.edit(ui))
            }
            Area::Number => self.section(ui, b, "", lifted, |a, ui| a.number(ui)),
            Area::Cleanup => self.section(ui, b, "", lifted, |a, ui| a.cleanup(ui)),
            Area::Case => self.section(ui, b, "", lifted, |a, ui| a.case(ui)),
        }
    }

    fn blocks(&mut self, ui: &mut egui::Ui) {
        let order = self.order.clone();
        let Some(d) = self.block_drag else {
            for b in order {
                let top = ui.cursor().top();
                let handle = self.block(ui, b, false);
                self.block_h.insert(b, ui.cursor().top() - top);
                let press = ui.input(|i| i.pointer.press_origin());
                if let (Some(h), Some(at)) = (handle, press) {
                    if self.customizing && h.drag_started() {
                        self.block_drag = Some(BlockDrag { block: b, grab: at.y - top });
                    }
                }
            }
            return;
        };
        let h = self.block_h.get(&d.block).copied().unwrap_or(40.0);
        let top = ui.ctx().pointer_interact_pos().map_or(ui.cursor().top(), |p| p.y - d.grab);
        let center = top + h / 2.0;
        let mut rest: Vec<Area> = order.iter().copied().filter(|b| *b != d.block).collect();
        let mut at = None;
        for (i, b) in rest.iter().enumerate() {
            let hb = self.block_h.get(b).copied().unwrap_or(0.0);
            if at.is_none() && hb > 0.0 && center < ui.cursor().top() + hb / 2.0 {
                at = Some(i);
                ui.add_space(h);
            }
            self.block(ui, *b, false);
        }
        if at.is_none() {
            ui.add_space(h);
        }
        // Drawn last, so it lies on top of the others.
        let rect = egui::Rect::from_min_size(egui::pos2(ui.max_rect().left(), top), egui::vec2(ui.available_width(), h));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)));
        self.block(&mut child, d.block, true);
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
        let released = !ui.input(|i| i.pointer.any_down());
        if esc || released {
            self.block_drag = None;
            if !esc {
                rest.insert(at.unwrap_or(rest.len()), d.block);
                self.order = rest;
                self.save();
            }
        }
        ui.ctx().request_repaint();
    }

    fn group<R>(ui: &mut egui::Ui, title: &str, on: Option<&mut bool>, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
        let p = kit::colors(ui);
        egui::Frame::new()
            .fill(p.bg)
            .stroke(egui::Stroke::new(1.0_f32, p.soft))
            .corner_radius(4)
            .inner_margin(egui::Margin { left: 10, right: 10, top: 6, bottom: 8 })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let bold = RichText::new(title).family(egui::FontFamily::Name(kit::SEMIBOLD.into())).color(p.text);
                match on {
                    Some(on) => {
                        kit::checkbox(ui, on, bold);
                    }
                    None => {
                        ui.label(bold);
                    }
                }
                add(ui)
            })
            .inner
    }

    pub(super) fn left_column(&mut self, ui: &mut egui::Ui) {
        self.column_rect = ui.max_rect();
        if self.customizing {
            let p = kit::colors(ui);
            egui::Panel::bottom("custom-tray")
                .frame(egui::Frame::new().fill(p.bg).inner_margin(egui::Margin::symmetric(4, 8)))
                .show(ui, |ui| self.tray(ui));
        }
        // The panel's inner margin and what the scroll area keeps for its bar.
        let outer = ui.available_width();
        egui::ScrollArea::vertical().id_salt("left").auto_shrink([false, false]).show(ui, |ui| {
            let room = ui.max_rect().width();
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            self.blocks(ui);
            ui.add_space(4.0);
            let p = kit::colors(ui);
            if !self.customizing {
                let other = if self.extended { t("F2: Standardansicht", "F2: standard view") } else { t("F2: erweiterte Ansicht", "F2: extended view") };
                ui.label(RichText::new(other).size(12.0).color(p.muted));
            }
            let rest = ui.available_rect_before_wrap();
            if rest.height() > 0.0 && !self.customizing {
                ui.allocate_rect(rest, egui::Sense::click()).context_menu(|ui| self.view_menu(ui));
            }
            // A row that cannot get narrower (fixed fields side by side) would stick out of the
            // column, and the part outside stays unpainted: the column keeps at least this width.
            if ui.min_rect().width() > room + 0.5 {
                let least = (18.0 + outer - room + ui.min_rect().width()).ceil().min(760.0);
                if self.left_squeezed {
                    self.left_floor = least;
                } else {
                    self.left_min = least;
                }
            }
        });
    }

    fn files(&mut self, ui: &mut egui::Ui) {
        if self.shows(Function::Folder) {
            let mut go = None;
            // The button first from the right, the field in what is left: a row filled to the pixel
            // would widen the column a little on every frame.
            ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 32.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if kit::secondary(ui, None, t("Durchsuchen…", "Browse…"), true).clicked() {
                    go = rfd::FileDialog::new().set_directory(&self.session.folder).pick_folder();
                }
                let mut text = std::mem::take(&mut self.folder_text);
                let room = (ui.available_width() - 12.0).max(80.0);
                let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
                let r = ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| self.text(ui, &mut text, room, "", false)).inner;
                self.folder_text = text;
                if esc && (r.has_focus() || r.lost_focus()) {
                    self.cancel_folder();
                } else {
                    if r.changed() {
                        self.folder_error = None;
                        if self.pending_folder.take().is_some() {
                            self.reload_later();
                        }
                    }
                    if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        let folder = if self.folder_text == self.session.folder.to_string_lossy() {
                            self.session.folder.clone()
                        } else {
                            std::path::PathBuf::from(self.folder_text.trim())
                        };
                        self.check_folder(folder);
                        r.request_focus();
                    }
                }
            });
            if let Some(error) = &self.folder_error {
                ui.add(egui::Label::new(RichText::new(error).size(12.5).color(kit::colors(ui).bad)).wrap());
            }
            if let Some(d) = self.tree.show(ui, &self.session.folder.clone()) {
                go = Some(d);
            }
            if let Some(folder) = go {
                self.open_folder(folder);
            }
        }
        if self.session.dropped {
            ui.horizontal(|ui| {
                let p = kit::colors(ui);
                ui.label(RichText::new(match self.session.entries.len() {
                    1 => t("1 hineingezogene Datei", "1 dropped file").to_string(),
                    n => crate::tf!("{} hineingezogene Dateien", "{} dropped files", n),
                }).color(p.text));
                if kit::secondary(ui, None, t("Ordner wieder zeigen", "Show the folder again"), true).clicked() {
                    let f = self.session.folder.clone();
                    self.open_folder(f);
                }
            });
        }
        if self.shows(Function::Mask) || self.shows(Function::Subfolders) {
            ui.horizontal(|ui| {
                if self.shows(Function::Mask) {
                    label(ui, t("Dateien", "Files"));
                    let mut v = std::mem::take(&mut self.session.listing.mask);
                    self.text(ui, &mut v, 80.0, "*.*", false);
                    self.session.listing.mask = v;
                }
                if self.shows(Function::Subfolders) {
                    checkbox_changed(ui, &mut self.subfolders, t("Unterordner", "Subfolders"));
                    ui.add_enabled_ui(self.subfolders, |ui| {
                        number_box_as(ui, &mut self.levels, 1..=99);
                        label(ui, t("Ebenen", "levels"));
                    });
                }
            });
            self.session.listing.depth = if self.subfolders { self.levels } else { 0 };
        }
        if self.shows(Function::Hide) {
            ui.horizontal(|ui| {
                label(ui, t("Ausblenden, wenn Name enthält", "Hide if the name contains"));
                let mut v = std::mem::take(&mut self.session.hide_name);
                self.text(ui, &mut v, 70.0, "xd | ko", false);
                self.session.hide_name = v;
                label(ui, t("Erweiterung", "extension"));
                let mut v = std::mem::take(&mut self.session.hide_ext);
                self.text(ui, &mut v, 60.0, "", false);
                self.session.hide_ext = v;
            });
        }
        if self.shows(Function::Target) {
            ui.horizontal(|ui| {
                label(ui, t("Umbenennen:", "Rename:"));
                for (v, l) in [(Target::Name, t("Name", "Name")), (Target::Extension, t("Erweiterung", "Extension")), (Target::Whole, t("Ganzer Name", "Whole name"))] {
                    ui.radio_value(&mut self.session.target, v, l);
                }
            });
        }
        if self.shows(Function::Separator) {
            ui.horizontal(|ui| {
                label(ui, t("Trenner", "Separator"));
                let mut v = std::mem::take(&mut self.session.split.separators);
                self.text(ui, &mut v, 40.0, "", false);
                self.session.split.separators = v;
                pick(ui, "split-occurrence", &mut self.session.split.occurrence, &occurrences(true), 96.0);
                checkbox_changed(ui, &mut self.session.split.case_sensitive, t("Groß/klein", "Match case"));
                label(ui, t("oder an Pos.", "or at pos."));
                number_box_as(ui, &mut self.session.split.at, -255..=255);
            });
        }
        if self.shows(Function::OnlyMarked) {
            let mut on = self.session.only_marked.is_some();
            let tip = t(
                "Merkt sich die Dateien, die jetzt ein \"X\" haben; alle anderen behalten ihren Namen, auch bei neuen Regeln.",
                "Remembers the files marked \"X\" now; all others keep their names, also with new rules.",
            );
            if kit::checkbox(ui, &mut on, t("Nur Dateien, die gerade mit \"X\" markiert sind", "Only files currently marked \"X\"")).on_hover_text(tip).changed() {
                if on {
                    self.session.freeze_marked();
                } else {
                    self.session.only_marked = None;
                }
            }
        }
    }

    fn edit(&mut self, ui: &mut egui::Ui) {
        let shown = [self.shows(Function::Replace), self.shows(Function::Insert), self.shows(Function::Swap)];
        let count = shown.iter().filter(|s| **s).count();
        if count == 0 {
            return;
        }
        let mut replace = std::mem::take(&mut self.session.rules.replace);
        let mut insert = std::mem::take(&mut self.session.rules.insert);
        let mut swap = std::mem::take(&mut self.session.rules.swap);
        let kinds: Vec<usize> = (0..3).filter(|k| shown[*k]).collect();
        side_by_side(ui, count, self.left_squeezed, |ui, i| match kinds[i] {
            0 => self.replace_column(ui, &mut replace),
            1 => self.insert_column(ui, &mut insert),
            _ => self.swap_column(ui, &mut swap),
        });
        self.session.rules.replace = replace;
        self.session.rules.insert = insert;
        self.session.rules.swap = swap;
    }

    fn replace_column(&self, ui: &mut egui::Ui, r: &mut crate::rules::Replace) {
        let options = self.shows(Function::ReplaceOptions);
        let mut on = r.on;
        let typed = App::group(ui, t("Ersetzen", "Replace"), Some(&mut on), |ui| {
            // The field adds its inner margin of 4 on each side.
            let w = ui.available_width() - 8.0;
            let hint = if self.shows(Function::Number) { t("Suchen (leer = ganzer Name)", "Find (empty = whole name)") } else { t("Suchen", "Find") };
            let a = self.text(ui, &mut r.find, w, hint, false).changed();
            let b = self.text(ui, &mut r.with, w, t("Ersetzen durch", "Replace with"), true).changed();
            self.forbidden_hint(ui, &r.with);
            if options {
                ui.horizontal(|ui| {
                    label(ui, t("ab", "from"));
                    let w = ui.available_width();
                    pick(ui, "replace-from", &mut r.from, &picks(), w);
                });
                stack(ui, |ui| {
                    checkbox_changed(ui, &mut r.once, t("nur einmal", "only once"));
                    checkbox_changed(ui, &mut r.whole_word, t("ganzes Wort", "whole word"));
                    checkbox_changed(ui, &mut r.case_sensitive, t("Groß/klein", "Match case"));
                    checkbox_changed(ui, &mut r.keep_case, t("Schreibweise behalten", "Keep case"));
                    checkbox_changed(ui, &mut r.overlay, t("überlagern", "Overlay"));
                    checkbox_changed(ui, &mut r.swap, t("gegenseitig", "Both ways"));
                    checkbox_changed(ui, &mut r.trim, t("trimmen", "Trim"));
                });
            }
            a || b
        });
        r.on = if typed { !(r.find.is_empty() && r.with.is_empty()) } else { on };
    }

    fn insert_column(&self, ui: &mut egui::Ui, r: &mut crate::rules::Insert) {
        let options = self.shows(Function::InsertOptions);
        let mut on = r.on;
        let typed = App::group(ui, t("Einfügen", "Insert"), Some(&mut on), |ui| {
            let w = ui.available_width() - 8.0;
            let typed = self.text(ui, &mut r.text, w, t("Text", "Text"), true).changed();
            self.forbidden_hint(ui, &r.text);
            ui.horizontal(|ui| {
                label(ui, t("an Pos.", "at pos."));
                number_box_as(ui, &mut r.pos, -255..=255);
            });
            muted(ui, t("0 = am Ende, negativ = vorn, aufgefüllt", "0 = at the end, negative = in front, padded"));
            if options {
                ui.horizontal(|ui| {
                    label(ui, t("auffüllen mit", "fill with"));
                    self.text(ui, &mut r.fill, 34.0, "", false);
                });
                self.forbidden_hint(ui, &r.fill);
                stack(ui, |ui| {
                    checkbox_changed(ui, &mut r.overlay, t("überlagern", "Overlay"));
                    checkbox_changed(ui, &mut r.keep_case, t("Schreibweise behalten", "Keep case"));
                });
            }
            typed
        });
        r.on = if typed { !r.text.is_empty() } else { on };
    }

    fn swap_column(&self, ui: &mut egui::Ui, r: &mut crate::rules::Swap) {
        App::group(ui, t("Teile tauschen", "Swap parts"), Some(&mut r.on), |ui| {
            ui.horizontal(|ui| {
                label(ui, t("Trenner", "Separator"));
                let w = ui.available_width() - 8.0;
                self.text(ui, &mut r.sep, w, "", false);
            });
            let w = ui.available_width();
            pick(ui, "swap-which", &mut r.which, &occurrences(false), w);
            label(ui, t("Muster", "Pattern"));
            self.text(ui, &mut r.pattern, w - 8.0, "<2><0><1>", false);
        });
    }

    fn number(&mut self, ui: &mut egui::Ui) {
        let v = |f| self.views.shows(f, self.extended);
        let (number, format, text, pad, existing) = (v(Function::Number), v(Function::NumberFormat), v(Function::NumberText), v(Function::Pad), v(Function::Existing));
        let left = number || format || text;
        let right = pad || existing;
        let count = left as usize + right as usize;
        if count > 0 {
            let mut n = std::mem::take(&mut self.session.rules.number);
            let mut e = std::mem::take(&mut self.session.rules.existing);
            side_by_side(ui, count, self.left_squeezed, |ui, i| {
                if left && i == 0 {
                    App::group(ui, t("Neue Nummer", "New number"), None, |ui| {
                        if number {
                            ui.horizontal(|ui| {
                                kit::field(ui, egui::TextEdit::singleline(&mut n.marker).desired_width(34.0));
                                label(ui, t("wird zur Nummer", "becomes the number"));
                            });
                            ui.horizontal_wrapped(|ui| {
                                label(ui, t("Start", "Start"));
                                number_box_as(ui, &mut n.start, -999_999_999..=999_999_999);
                                label(ui, t("Schritt", "Step"));
                                number_box_as(ui, &mut n.step, -999_999..=999_999);
                            });
                            checkbox_changed(ui, &mut n.per_folder, t("je Ordner neu", "again in every folder"));
                        }
                        if format {
                            ui.horizontal(|ui| {
                                label(ui, t("auffüllen mit", "fill with"));
                                kit::field(ui, egui::TextEdit::singleline(&mut n.lead).desired_width(34.0))
                                    .on_hover_text(t("\"$$$\" = drei Stellen", "\"$$$\" = three places"));
                            });
                        }
                        if text {
                            ui.horizontal_wrapped(|ui| {
                                label(ui, t("davor", "before"));
                                kit::field(ui, egui::TextEdit::singleline(&mut n.before).desired_width(50.0));
                                label(ui, t("danach", "after"));
                                kit::field(ui, egui::TextEdit::singleline(&mut n.after).desired_width(50.0));
                            });
                        }
                    });
                } else {
                    App::group(ui, t("Vorhandene Zahl im Namen", "Number in the name"), None, |ui| {
                        if pad {
                            ui.horizontal_wrapped(|ui| {
                                checkbox_changed(ui, &mut e.pad, t("auffüllen auf", "pad to"));
                                number_box_as(ui, &mut e.width, 1..=20);
                                label(ui, t("Stellen", "places"));
                            });
                        }
                        if existing {
                            checkbox_changed(ui, &mut e.renumber, t("durch neue Nummer ersetzen", "replace by the new number"));
                            ui.horizontal(|ui| {
                                checkbox_changed(ui, &mut e.calc, t("rechnen", "calculate"));
                                let ops = [
                                    (Op::Add, t("addieren", "add")),
                                    (Op::Subtract, t("abziehen", "subtract")),
                                    (Op::Multiply, t("malnehmen", "multiply")),
                                ];
                                let op = e.op;
                                pick(ui, "existing-op", &mut e.op, &ops, 110.0);
                                e.calc |= e.op != op;
                                e.calc |= number_box_as(ui, &mut e.value, -999_999..=999_999);
                            });
                        }
                    });
                }
            });
            self.session.rules.number = n;
            self.session.rules.existing = e;
        }
        if format || text {
            let n = &mut self.session.rules.number;
            ui.horizontal_wrapped(|ui| {
                if format {
                    let systems = [
                        (System::Decimal, t("dezimal", "decimal")),
                        (System::Hex, t("hexadezimal", "hexadecimal")),
                        (System::Roman, t("römisch", "Roman")),
                        (System::Letters, t("Buchstaben", "letters")),
                    ];
                    let before = n.system;
                    pick(ui, "number-system", &mut n.system, &systems, 120.0);
                    if n.system != before {
                        if let Some(d) = n.system.digits() {
                            n.digits = d.into();
                        }
                    }
                    ui.add_enabled_ui(n.system.digits().is_some(), |ui| {
                        kit::field(ui, egui::TextEdit::singleline(&mut n.digits).desired_width(130.0))
                            .on_hover_text(t("Die Ziffern der Reihe nach; ihre Anzahl ist die Basis.", "The digits in order; their number is the base."));
                    });
                }
                if text {
                    label(ui, t("Tausender", "Thousands"));
                    kit::field(ui, egui::TextEdit::singleline(&mut n.thousands).desired_width(34.0));
                }
            });
        }
    }

    fn cleanup(&mut self, ui: &mut egui::Ui) {
        let (spaces, kill, hex) = (self.shows(Function::Spaces), self.shows(Function::KillChars), self.shows(Function::Hex));
        let one_column = self.left_squeezed;
        let c = &mut self.session.rules.cleanup;
        let mut items: Vec<(&mut bool, &str)> = Vec::new();
        if spaces {
            items.push((&mut c.underscore, t("\"_\" ersetzen, wo möglich", "Replace \"_\" where possible")));
            items.push((&mut c.underscore_between, t("\"_\" zwischen Buchstaben zu Leerzeichen", "\"_\" between letters to space")));
            items.push((&mut c.unneeded_space, t("Unnötige Leerzeichen", "Unneeded spaces")));
            items.push((&mut c.spaces, t("Leerzeichen an den Enden und doppelte", "Spaces at the ends and double ones")));
            items.push((&mut c.accents, t("Akzente und typografische Apostrophe zu '", "Accents and curly apostrophes to '")));
        }
        if hex {
            items.push((&mut c.hex, t("Zeichen als Hex%", "Characters as hex%")));
            items.push((&mut c.unhex, t("Hex% zurück", "Hex% back")));
        }
        if one_column {
            for (v, l) in items {
                checkbox_changed(ui, v, l);
            }
        } else if !items.is_empty() {
            ui.columns(2, |cols| {
                for (i, (v, l)) in items.into_iter().enumerate() {
                    checkbox_changed(&mut cols[i % 2], v, l);
                }
            });
        }
        if kill {
            ui.horizontal(|ui| {
                checkbox_changed(ui, &mut c.kill_number, t("Nummer am Anfang weg, vor", "Number at the start away, before"));
                kit::field(ui, egui::TextEdit::singleline(&mut c.kill_number_after).desired_width(40.0));
            });
            ui.horizontal(|ui| {
                checkbox_changed(ui, &mut c.kill_letters_on, t("Zeichen löschen", "Delete characters"));
                c.kill_letters_on |= number_box_as(ui, &mut c.kill_letters, -255..=255);
                muted(ui, t("+ am Anfang, - am Ende", "+ at the start, - at the end"));
            });
        }
    }

    fn case(&mut self, ui: &mut egui::Ui) {
        let c = &mut self.session.rules.case;
        if self.views.shows(Function::Case, self.extended) {
            ui.horizontal(|ui| {
                label(ui, t("Erst", "First"));
                let first = [
                    (CaseFirst::Leave, t("nicht ändern", "leave as is")),
                    (CaseFirst::Upper, t("ALLES GROSS", "UPPER CASE")),
                    (CaseFirst::Lower, t("alles klein", "lower case")),
                ];
                pick(ui, "case-first", &mut c.first, &first, 130.0);
                label(ui, t("dann", "then"));
                let then = [
                    (CaseThen::Leave, t("nicht ändern", "leave as is")),
                    (CaseThen::FirstLetter, t("Nur der erste buchstabe", "First letter only")),
                    (CaseThen::FirstAndBreaks, t("Anfang (Und nach klammern)", "First (And after brackets)")),
                    (CaseThen::English, t("Jedes Wort Groß", "Every Word Up")),
                    (CaseThen::Religious, t("Wörter wie Gott und Herr groß", "Words like God and Lord up")),
                ];
                pick(ui, "case-then", &mut c.then, &then, 200.0);
            });
        }
        if self.views.shows(Function::CaseNames, self.extended) {
            checkbox_changed(ui, &mut c.names, t("Namen richtig schreiben (DJ, McDonald, Mr., L.A.)", "Write names right (DJ, McDonald, Mr., L.A.)"));
        }
    }
}

/// Wraps, so a text that does not fit does not run into the column beside it.
fn columned(ui: &mut egui::Ui) -> &mut egui::Ui {
    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
    ui
}

fn side_by_side(ui: &mut egui::Ui, count: usize, stack: bool, mut add: impl FnMut(&mut egui::Ui, usize)) {
    if stack {
        for i in 0..count {
            ui.scope(|ui| add(columned(ui), i));
        }
    } else {
        ui.columns(count, |cols| {
            for (i, col) in cols.iter_mut().enumerate() {
                add(columned(col), i);
            }
        });
    }
}

fn stack(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = 20.0;
        ui.spacing_mut().item_spacing.y = 3.0;
        add(ui);
    });
}

fn occurrences(last_first: bool) -> Vec<(Occurrence, &'static str)> {
    const NTH: [(&str, &str); 9] = [
        ("1. Vorkommen", "1st"),
        ("2. Vorkommen", "2nd"),
        ("3. Vorkommen", "3rd"),
        ("4. Vorkommen", "4th"),
        ("5. Vorkommen", "5th"),
        ("6. Vorkommen", "6th"),
        ("7. Vorkommen", "7th"),
        ("8. Vorkommen", "8th"),
        ("9. Vorkommen", "9th"),
    ];
    let mut v: Vec<(Occurrence, &str)> = NTH.iter().enumerate().map(|(i, (de, en))| (Occurrence::Nth(i + 1), t(de, en))).collect();
    let last = (Occurrence::Last, t("letztes", "last"));
    if last_first {
        v.insert(0, last);
    } else {
        v.push(last);
    }
    v
}

fn picks() -> Vec<(Pick, &'static str)> {
    let mut v: Vec<(Pick, &str)> = occurrences(false)
        .into_iter()
        .map(|(o, l)| match o {
            Occurrence::Nth(n) => (Pick::Nth(n), l),
            Occurrence::Last => (Pick::Last, l),
        })
        .collect();
    v.push((Pick::Begin, t("nur am Anfang", "only at the start")));
    v.push((Pick::End, t("nur am Ende", "only at the end")));
    v
}
