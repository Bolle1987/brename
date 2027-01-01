// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use super::kit::{self, Icon};
use super::view::{def, Area, Show, Views, LIST_BAR, DEFS, Function};
use super::{order_from, App, Dialog, DEFAULT_BLOCK_ORDER};
use crate::config::Profile;
use crate::lang::t;
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, Vec2};

/// A whole hidden section stands for all of its functions.
#[derive(Clone)]
pub(super) struct FnDrag {
    fns: Vec<Function>,
    label: String,
    from_tray: bool,
}

pub(super) enum ProfileDlg {
    Save(String),
    Load { index: usize, keep: bool, name: String },
    Reset { keep: bool, name: String },
    Rename { index: usize, name: String },
    Delete(usize),
}

fn set_shown(views: &mut Views, f: Function, extended: bool, on: bool) {
    let now = views.get(f);
    let next = match (extended, on, now) {
        (true, false, Show::Both) => Show::Standard,
        (true, false, Show::Extended) => Show::Never,
        (false, false, Show::Both) => Show::Extended,
        (false, false, Show::Standard) => Show::Never,
        (true, true, Show::Standard) => Show::Both,
        (true, true, Show::Never) => Show::Extended,
        (false, true, Show::Extended) => Show::Both,
        (false, true, Show::Never) => Show::Standard,
        (_, _, s) => s,
    };
    views.set.insert(f, next);
}

fn same_name(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

fn free_name(profiles: &[Profile], base: &str) -> String {
    let taken = |n: &str| profiles.iter().any(|p| same_name(&p.name, n));
    if !taken(base) {
        return base.to_string();
    }
    (2..).map(|i| format!("{base} ({i})")).find(|n| !taken(n)).unwrap_or_default()
}

fn dated_name(profiles: &[Profile]) -> String {
    let now = chrono::Local::now();
    let base = if crate::lang::english() { format!("View of {}", now.format("%Y-%m-%d")) } else { format!("Ansicht vom {}", now.format("%d.%m.%Y")) };
    free_name(profiles, &base)
}

fn dashed_frame(painter: &egui::Painter, rect: Rect, color: Color32) {
    let s = Stroke::new(1.0_f32, color);
    let (a, b, c, d) = (rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom());
    for (from, to) in [(a, b), (b, c), (c, d), (d, a)] {
        painter.extend(egui::Shape::dashed_line(&[from, to], s, 4.0, 3.0));
    }
}

impl App {
    fn snapshot(&self, name: &str) -> Profile {
        Profile { name: name.trim().to_string(), view: self.views.to_config(), order: self.order.iter().map(|a| a.key().to_string()).collect() }
    }

    pub(super) fn active_profile(&self) -> Option<usize> {
        self.cfg.profiles.iter().position(|p| {
            let v = Views::from_config(&p.view);
            DEFS.iter().all(|d| v.get(d.f) == self.views.get(d.f)) && order_from(&p.order) == self.order
        })
    }

    fn view_is_default(&self) -> bool {
        DEFS.iter().all(|d| self.views.get(d.f) == d.default) && self.order == DEFAULT_BLOCK_ORDER
    }

    fn view_unsaved(&self) -> bool {
        self.active_profile().is_none() && !self.view_is_default()
    }

    fn view_changed(&mut self) {
        self.cfg.view = self.views.to_config();
        self.reset_left();
        self.save();
    }

    fn keep_view(&mut self, name: &str) {
        let p = self.snapshot(name);
        match self.cfg.profiles.iter().position(|q| same_name(&q.name, name)) {
            Some(i) => self.cfg.profiles[i] = p,
            None => self.cfg.profiles.push(p),
        }
    }

    fn apply_profile(&mut self, i: usize) {
        let Some(p) = self.cfg.profiles.get(i).cloned() else { return };
        self.views = Views::from_config(&p.view);
        self.order = order_from(&p.order);
        self.view_changed();
        self.note_info(t("Profil geladen", "Profile loaded"), p.name);
    }

    pub(super) fn load_profile(&mut self, i: usize) {
        if self.view_unsaved() {
            self.dialog = Some(Dialog::Profile(ProfileDlg::Load { index: i, keep: true, name: dated_name(&self.cfg.profiles) }));
        } else {
            self.apply_profile(i);
        }
    }

    pub(super) fn save_profile_dialog(&mut self) {
        let name = self.active_profile().map(|i| self.cfg.profiles[i].name.clone()).unwrap_or_else(|| dated_name(&self.cfg.profiles));
        self.dialog = Some(Dialog::Profile(ProfileDlg::Save(name)));
    }

    pub(super) fn reset_view_dialog(&mut self) {
        let keep = self.view_unsaved();
        self.dialog = Some(Dialog::Profile(ProfileDlg::Reset { keep, name: dated_name(&self.cfg.profiles) }));
    }

    pub(super) fn show_function(&mut self, f: Function, on: bool) {
        set_shown(&mut self.views, f, self.extended, on);
        self.view_changed();
    }

    pub(super) fn start_customizing(&mut self) {
        self.page = super::Page::Main;
        self.customizing = true;
        self.fn_drag = None;
    }

    pub(super) fn view_menu(&mut self, ui: &mut egui::Ui) {
        let p = kit::colors(ui);
        if !self.cfg.profiles.is_empty() {
            ui.label(RichText::new(t("Ansichtsprofile", "View profiles")).size(12.0).color(p.muted));
            let active = self.active_profile();
            let mut load = None;
            for (i, profile) in self.cfg.profiles.iter().enumerate() {
                if ui.radio(active == Some(i), profile.name.as_str()).clicked() {
                    load = Some(i);
                    ui.close();
                }
            }
            if let Some(i) = load {
                self.load_profile(i);
            }
        }
        if ui.button(t("Speichern unter…", "Save as…")).clicked() {
            self.save_profile_dialog();
            ui.close();
        }
        ui.separator();
        if ui.button(t("Ansicht anpassen…", "Customize the view…")).clicked() {
            self.start_customizing();
            ui.close();
        }
        if ui.button(t("Zurücksetzen…", "Reset…")).clicked() {
            self.reset_view_dialog();
            ui.close();
        }
    }

    /// Functions of the bar above the list have their frame there instead.
    pub(super) fn function_cards(&mut self, ui: &mut egui::Ui, area: Area) {
        let p = kit::colors(ui);
        let mut hide = None;
        for d in DEFS.iter().filter(|d| d.area == area && !LIST_BAR.contains(&d.f) && self.views.shows(d.f, self.extended)) {
            let label = t(d.title.0, d.title.1);
            let w = ui.available_width();
            let (rect, r) = ui.allocate_exact_size(Vec2::new(w, 28.0), Sense::click_and_drag());
            let dragged = self.fn_drag.as_ref().is_some_and(|g| !g.from_tray && g.fns == [d.f]);
            let painter = ui.painter();
            painter.rect_filled(rect, 4.0, if dragged { p.hover } else { p.card });
            dashed_frame(painter, rect, p.muted);
            painter.text(Pos2::new(rect.left() + 10.0, rect.center().y), egui::Align2::LEFT_CENTER, label, egui::FontId::proportional(13.0), if dragged { p.faint } else { p.text });
            if r.hovered() && self.fn_drag.is_none() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }
            if r.drag_started() {
                self.fn_drag = Some(FnDrag { fns: vec![d.f], label: label.to_string(), from_tray: false });
            }
            let x = Rect::from_center_size(Pos2::new(rect.right() - 16.0, rect.center().y), Vec2::splat(22.0));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(x));
            if kit::tool(&mut child, Icon::Cross, t("Ausblenden", "Hide"), false, t("Ausblenden", "Hide"), true).clicked() {
                hide = Some(d.f);
            }
        }
        if let Some(f) = hide {
            set_shown(&mut self.views, f, self.extended, false);
            self.view_changed();
        }
    }

    /// While customizing, its controls do nothing. Returns whether the function shows.
    pub(super) fn bar_fn(&mut self, ui: &mut egui::Ui, f: Function, sep: bool) -> bool {
        if !self.views.shows(f, self.extended) {
            let coming = self.fn_drag.as_ref().is_some_and(|g| g.from_tray && g.fns == [f]);
            if coming && ui.ctx().pointer_hover_pos().is_some_and(|q| self.bar_rect.contains(q)) {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(3.0, 24.0), Sense::hover());
                ui.painter().rect_filled(rect, 1.5, kit::colors(ui).accent);
            }
            return false;
        }
        let line_start = |ui: &egui::Ui| ui.cursor().left() <= ui.max_rect().left() + 1.0;
        let w = self.bar_w.get(&f).copied().unwrap_or(0.0);
        let sep_w = if sep { 9.0 + ui.spacing().item_spacing.x } else { 0.0 };
        if !line_start(ui) && w + sep_w > ui.max_rect().right() - ui.cursor().left() {
            ui.end_row();
        } else if sep && !line_start(ui) {
            kit::vsep(ui);
        }
        // It wraps inside only on a line of its own, so elsewhere its width is measured unbroken.
        let wrap = line_start(ui);
        let items = |a: &mut App, ui: &mut egui::Ui| {
            if wrap {
                ui.horizontal_wrapped(|ui| a.bar_item(ui, f));
            } else {
                ui.horizontal(|ui| a.bar_item(ui, f));
            }
        };
        if !self.customizing {
            let rect = ui.scope(|ui| items(self, ui)).response.rect;
            self.note_bar_width(ui, f, rect.width());
            return true;
        }
        let p = kit::colors(ui);
        let dragged = self.fn_drag.as_ref().is_some_and(|g| !g.from_tray && g.fns == [f]);
        let margin = egui::Margin { left: 8, right: 30, top: 2, bottom: 2 };
        let frame = egui::Frame::new().fill(if dragged { p.hover } else { p.card }).corner_radius(4).inner_margin(margin).show(ui, |ui| {
            ui.disable();
            items(self, ui);
        });
        let rect = frame.response.rect;
        self.note_bar_width(ui, f, rect.width());
        dashed_frame(ui.painter(), rect, p.muted);
        let d = def(f);
        let r = ui.interact(rect, egui::Id::unique(("bar-fn", d.key)), Sense::drag());
        if r.hovered() && self.fn_drag.is_none() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        if r.drag_started() {
            self.fn_drag = Some(FnDrag { fns: vec![f], label: t(d.title.0, d.title.1).to_string(), from_tray: false });
        }
        let x = Rect::from_center_size(Pos2::new(rect.right() - 15.0, rect.center().y), Vec2::splat(22.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(x));
        if kit::tool(&mut child, Icon::Cross, t("Ausblenden", "Hide"), false, t("Ausblenden", "Hide"), true).clicked() {
            self.show_function(f, false);
        }
        true
    }

    /// A changed width moves the bar items only in the next frame, so that frame is requested at once.
    fn note_bar_width(&mut self, ui: &egui::Ui, f: Function, w: f32) {
        if self.bar_w.insert(f, w) != Some(w) {
            ui.ctx().request_repaint();
        }
    }

    /// The functions of the list and of Start always show one by one.
    fn hidden_chips(&self) -> Vec<(String, Vec<Function>, bool)> {
        let mut chips = Vec::new();
        for area in [Area::Files, Area::List, Area::Edit, Area::Number, Area::Cleanup, Area::Case] {
            let defs: Vec<_> = DEFS.iter().filter(|d| d.area == area).collect();
            let hidden: Vec<_> = defs.iter().filter(|d| !self.views.shows(d.f, self.extended)).collect();
            if hidden.is_empty() {
                continue;
            }
            if hidden.len() == defs.len() && area != Area::List {
                chips.push((area.title().to_string(), hidden.iter().map(|d| d.f).collect(), true));
            } else {
                for d in hidden {
                    chips.push((t(d.title.0, d.title.1).to_string(), vec![d.f], false));
                }
            }
        }
        chips
    }

    pub(super) fn tray(&mut self, ui: &mut egui::Ui) {
        let p = kit::colors(ui);
        let view = if self.extended { t("erweiterte Ansicht", "extended view") } else { t("Standardansicht", "standard view") };
        ui.add(egui::Label::new(RichText::new(crate::tf!(
            "Anpassen ({}): Bereiche am Kopf verschieben, Funktionen links und in der Leiste über der Liste zum Ausblenden hierher ziehen; F2 wechselt die Ansicht.",
            "Customize ({}): move sections by their head, drag functions on the left and in the bar above the list here to hide them; F2 switches the view.",
            view
        )).size(12.5).color(p.muted)).wrap());
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(t("Profil", "Profile"));
            let active = self.active_profile();
            let shown = match active {
                Some(i) => self.cfg.profiles[i].name.clone(),
                None if self.cfg.profiles.is_empty() => t("Noch keins", "None yet").to_string(),
                None => t("Geändert", "Changed").to_string(),
            };
            let mut load = None;
            ui.add_enabled_ui(!self.cfg.profiles.is_empty(), |ui| {
                kit::combo("custom-profile").width(170.0).selected_text(shown).show_ui(ui, |ui| {
                    for (i, profile) in self.cfg.profiles.iter().enumerate() {
                        if ui.selectable_label(active == Some(i), profile.name.as_str()).clicked() {
                            load = Some(i);
                        }
                    }
                });
            });
            if let Some(i) = load {
                self.load_profile(i);
            }
            if ui.button(t("Speichern…", "Save…")).clicked() {
                self.save_profile_dialog();
            }
            if ui.button(t("Zurücksetzen…", "Reset…")).clicked() {
                self.reset_view_dialog();
            }
            if kit::primary(ui, None, t("Fertig", "Done"), true).clicked() {
                self.customizing = false;
                self.fn_drag = None;
            }
        });
        ui.add_space(4.0);
        ui.label(t("Ausgeblendet", "Hidden"));
        let chips = self.hidden_chips();
        let over = self.fn_drag.as_ref().is_some_and(|g| !g.from_tray) && ui.ctx().pointer_hover_pos().is_some_and(|q| self.tray_rect.expand(6.0).contains(q));
        let zone = egui::Frame::new().fill(if over { p.accent_soft } else { p.hover }).corner_radius(6).inner_margin(egui::Margin::same(6)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(30.0);
            let mut show = None;
            // At most a few rows, so the column keeps its room; more scroll, with a bar that always
            // shows, so the chips below are not missed.
            ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
            egui::ScrollArea::vertical().id_salt("tray-chips").max_height(96.0).show(ui, |ui| ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().button_padding = Vec2::new(8.0, 3.0);
                ui.spacing_mut().interact_size.y = 22.0;
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
                if chips.is_empty() {
                    let color = if ui.visuals().dark_mode { p.muted } else { egui::Color32::from_rgb(0x52, 0x52, 0x5b) };
                    ui.label(RichText::new(t("Nichts ausgeblendet", "Nothing hidden")).size(12.5).color(color));
                }
                for (label, fns, section) in chips {
                    let text = if section { RichText::new(&label).size(12.5).family(egui::FontFamily::Name(kit::SEMIBOLD.into())) } else { RichText::new(&label).size(12.5) };
                    let hint = if fns.iter().all(|f| LIST_BAR.contains(f)) {
                        t("Klicken oder in die Leiste über der Liste ziehen zum Einblenden", "Click or drag into the bar above the list to show")
                    } else {
                        t("Klicken oder in die Spalte ziehen zum Einblenden", "Click or drag into the column to show")
                    };
                    let r = ui.add(egui::Button::new(text).sense(Sense::click_and_drag())).on_hover_text(hint);
                    if r.drag_started() {
                        self.fn_drag = Some(FnDrag { fns: fns.clone(), label: label.clone(), from_tray: true });
                    } else if r.clicked() {
                        show = Some(fns);
                    }
                }
            }));
            show
        });
        self.tray_rect = zone.response.rect;
        dashed_frame(ui.painter(), zone.response.rect, p.muted);
        if let Some(fns) = zone.inner {
            for f in fns {
                set_shown(&mut self.views, f, self.extended, true);
            }
            self.view_changed();
        }
    }

    pub(super) fn custom_drag(&mut self, ctx: &egui::Context) {
        let Some(g) = self.fn_drag.clone() else { return };
        let pos = ctx.input(|i| i.pointer.latest_pos());
        if let Some(at) = pos {
            let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("fn-ghost")));
            let p = kit::colors_ctx(ctx);
            let galley = painter.layout_no_wrap(g.label.clone(), egui::FontId::proportional(13.0), p.text);
            let rect = Rect::from_min_size(at + Vec2::new(12.0, 8.0), galley.size() + Vec2::new(16.0, 8.0));
            painter.rect(rect, 4.0, p.card, Stroke::new(1.0_f32, p.accent), egui::StrokeKind::Inside);
            painter.galley(rect.min + Vec2::new(8.0, 4.0), galley, p.text);
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.fn_drag = None;
            return;
        }
        if ctx.input(|i| i.pointer.any_down()) {
            ctx.request_repaint();
            return;
        }
        self.fn_drag = None;
        let Some(at) = pos else { return };
        let in_tray = self.tray_rect.expand(6.0).contains(at);
        // A chip of the bar comes back in the bar, any other in the column.
        let home = if g.fns.iter().all(|f| LIST_BAR.contains(f)) { self.bar_rect } else { self.column_rect };
        let at_home = home.contains(at) && !in_tray;
        let on = match (g.from_tray, in_tray, at_home) {
            (false, true, _) => false,
            (true, _, true) => true,
            _ => return,
        };
        for f in g.fns {
            set_shown(&mut self.views, f, self.extended, on);
        }
        self.view_changed();
    }

    fn profile_summary(&self, i: usize) -> String {
        let p = &self.cfg.profiles[i];
        let v = Views::from_config(&p.view);
        let count = |ext: bool| DEFS.iter().filter(|d| v.shows(d.f, ext)).count();
        let mut s = crate::tf!("Standard {} Funktionen, erweitert {}", "Standard {} functions, extended {}", count(false), count(true));
        if self.active_profile() == Some(i) {
            s.push_str(t(" · aktiv", " · active"));
        }
        s
    }

    pub(super) fn profile_settings(&mut self, ui: &mut egui::Ui) {
        let mut save = false;
        let mut action = |ui: &mut egui::Ui| {
            if ui.button(t("Aktuelle Ansicht speichern…", "Save the current view…")).clicked() {
                save = true;
            }
        };
        let mut load = None;
        let mut rename = None;
        let mut delete = None;
        let mut customize = false;
        kit::section(ui, t("Ansichtsprofile", "View profiles"), Some(&mut action), |ui| {
            for i in 0..self.cfg.profiles.len() {
                let name = self.cfg.profiles[i].name.clone();
                let summary = self.profile_summary(i);
                kit::row(ui, &name, &summary, false, |ui| {
                    if ui.button(t("Löschen…", "Delete…")).clicked() {
                        delete = Some(i);
                    }
                    if ui.button(t("Umbenennen…", "Rename…")).clicked() {
                        rename = Some(i);
                    }
                    if ui.button(t("Laden", "Load")).clicked() {
                        load = Some(i);
                    }
                });
            }
            kit::card_icon(kit::Fluent::Layer);
            kit::row(ui, t("Ansicht anpassen", "Customize the view"), t(
                "Bereiche verschieben und Funktionen aus- oder einblenden, direkt im Fenster.",
                "Move sections and hide or show functions, right in the window.",
            ), false, |ui| {
                if ui.button(t("Anpassen…", "Customize…")).clicked() {
                    customize = true;
                }
            });
        });
        if save {
            self.save_profile_dialog();
        }
        if let Some(i) = load {
            self.load_profile(i);
        }
        if let Some(i) = rename {
            self.dialog = Some(Dialog::Profile(ProfileDlg::Rename { index: i, name: self.cfg.profiles[i].name.clone() }));
        }
        if let Some(i) = delete {
            self.dialog = Some(Dialog::Profile(ProfileDlg::Delete(i)));
        }
        if customize {
            self.start_customizing();
        }
    }

    /// True when closed.
    pub(super) fn profile_dialog(&mut self, ctx: &egui::Context, d: &mut ProfileDlg) -> bool {
        let taken = |profiles: &[Profile], name: &str, except: Option<usize>| profiles.iter().enumerate().any(|(i, p)| Some(i) != except && same_name(&p.name, name));
        match d {
            ProfileDlg::Save(name) => {
                let exists = taken(&self.cfg.profiles, name, None);
                let (ok, no) = kit::dialog(ctx, "profile-save", |ui| {
                    let opened = kit::dialog_opened(ui, "profile-save");
                    let (enter, esc) = kit::dialog_keys(ui, "profile-save");
                    kit::dialog_content(ui, t("Ansicht als Profil speichern", "Save the view as a profile"), |ui| {
                        ui.label(t("Name", "Name"));
                        kit::name_field(ui, "profile-save", name, opened);
                        if exists {
                            ui.label(RichText::new(t("Ein Profil dieses Namens wird ersetzt.", "A profile of this name will be replaced.")).size(12.5).color(kit::colors(ui).warn_text));
                        }
                    });
                    let label = if exists { t("Ersetzen", "Replace") } else { t("Speichern", "Save") };
                    kit::dialog_buttons(ui, label, !name.trim().is_empty(), Some(t("Abbrechen", "Cancel")), enter, esc)
                });
                if ok {
                    let n = name.trim().to_string();
                    self.keep_view(&n);
                    self.save();
                    self.note_info(t("Profil gespeichert", "Profile saved"), n);
                }
                ok || no
            }
            ProfileDlg::Load { index, keep, name } => {
                let target = self.cfg.profiles.get(*index).map(|p| p.name.clone()).unwrap_or_default();
                let bad = *keep && (name.trim().is_empty() || taken(&self.cfg.profiles, name, None));
                let (ok, no) = kit::dialog(ctx, "profile-load", |ui| {
                    let (enter, esc) = kit::dialog_keys(ui, "profile-load");
                    kit::dialog_content(ui, &crate::tf!("Profil \"{}\" laden?", "Load the profile \"{}\"?", target), |ui| {
                        ui.label(t("Die aktuelle Ansicht steht in keinem Profil.", "The current view is in no profile."));
                        keep_offer(ui, keep, name);
                    });
                    kit::dialog_buttons(ui, t("Laden", "Load"), !bad, Some(t("Abbrechen", "Cancel")), enter, esc)
                });
                if ok {
                    if *keep {
                        let n = name.trim().to_string();
                        self.keep_view(&n);
                    }
                    let i = *index;
                    self.apply_profile(i);
                }
                ok || no
            }
            ProfileDlg::Reset { keep, name } => {
                let offer = self.view_unsaved();
                let bad = offer && *keep && (name.trim().is_empty() || taken(&self.cfg.profiles, name, None));
                let (ok, no) = kit::dialog(ctx, "profile-reset", |ui| {
                    let (enter, esc) = kit::dialog_keys(ui, "profile-reset");
                    kit::dialog_content(ui, t("Ansicht zurücksetzen?", "Reset the view?"), |ui| {
                        ui.label(t(
                            "Gilt für beide Ansichten und die Reihenfolge der Bereiche.",
                            "Applies to both views and the order of the sections.",
                        ));
                        if offer {
                            keep_offer(ui, keep, name);
                        }
                    });
                    kit::dialog_buttons(ui, t("Zurücksetzen", "Reset"), !bad, Some(t("Abbrechen", "Cancel")), enter, esc)
                });
                if ok {
                    if offer && *keep {
                        let n = name.trim().to_string();
                        self.keep_view(&n);
                    }
                    self.views = Views::default();
                    self.order = DEFAULT_BLOCK_ORDER.to_vec();
                    self.view_changed();
                }
                ok || no
            }
            ProfileDlg::Rename { index, name } => {
                let bad = name.trim().is_empty() || taken(&self.cfg.profiles, name, Some(*index));
                let (ok, no) = kit::dialog(ctx, "profile-rename", |ui| {
                    let opened = kit::dialog_opened(ui, "profile-rename");
                    let (enter, esc) = kit::dialog_keys(ui, "profile-rename");
                    kit::dialog_content(ui, t("Profil umbenennen", "Rename the profile"), |ui| {
                        kit::name_field(ui, "profile-rename", name, opened);
                        if bad && !name.trim().is_empty() {
                            ui.label(RichText::new(t("Diesen Namen hat schon ein Profil.", "A profile already has this name.")).size(12.5).color(kit::colors(ui).warn_text));
                        }
                    });
                    kit::dialog_buttons(ui, t("Umbenennen", "Rename"), !bad, Some(t("Abbrechen", "Cancel")), enter, esc)
                });
                if ok {
                    if let Some(p) = self.cfg.profiles.get_mut(*index) {
                        p.name = name.trim().to_string();
                    }
                    self.save();
                }
                ok || no
            }
            ProfileDlg::Delete(index) => {
                let name = self.cfg.profiles.get(*index).map(|p| p.name.clone()).unwrap_or_default();
                match super::list::confirm_dialog(ctx, "profile-delete", &crate::tf!("Profil \"{}\" löschen?", "Delete the profile \"{}\"?", name), t("Die aktuelle Ansicht bleibt, wie sie ist.", "The current view stays as it is."), t("Löschen", "Delete"), false) {
                    Some(true) => {
                        if *index < self.cfg.profiles.len() {
                            self.cfg.profiles.remove(*index);
                            self.save();
                        }
                        true
                    }
                    Some(false) => true,
                    None => false,
                }
            }
        }
    }
}

fn keep_offer(ui: &mut egui::Ui, keep: &mut bool, name: &mut String) {
    ui.add_space(6.0);
    kit::checkbox(ui, keep, t("Vorher als Profil sichern:", "Keep it as a profile first:"));
    ui.add_enabled_ui(*keep, |ui| {
        kit::field(ui, egui::TextEdit::singleline(name).desired_width(f32::INFINITY));
    });
}
