// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use super::kit::{self, Icon};
use super::App;
use crate::lang::t;
use eframe::egui::{self, Color32, Margin, RichText, Stroke};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const NOTE_TIME: Duration = Duration::from_secs(6);
const NOTE_WIDTH: f32 = 360.0;

pub(super) struct Note {
    error: bool,
    title: String,
    text: String,
    detail: Option<String>,
    folder: Option<PathBuf>,
    recycle_from: Option<PathBuf>,
    since: Instant,
}

impl App {
    pub(super) fn note_done(&mut self, text: String, folder: Option<PathBuf>) {
        if self.cfg.window.done_note {
            self.toasts.push(Note { error: false, title: t("Fertig", "Done").into(), text, detail: None, folder, recycle_from: None, since: Instant::now() });
        }
    }

    pub(super) fn note_info(&mut self, title: &str, text: String) {
        self.toasts.push(Note { error: false, title: title.into(), text, detail: None, folder: None, recycle_from: None, since: Instant::now() });
    }

    pub(super) fn note_recycle_result(&mut self, old: PathBuf, result: &anyhow::Result<()>) {
        self.toasts.retain(|n| n.recycle_from.as_ref() != Some(&old));
        if let Err(e) = result {
            self.show_error(e, Some(old));
        }
    }

    pub(super) fn note_error(&mut self, e: &anyhow::Error) {
        self.show_error(e, None);
    }

    fn show_error(&mut self, e: &anyhow::Error, recycle_from: Option<PathBuf>) {
        crate::diag::error!("{e:#}");
        let (text, detail) = crate::failure::explain(e);
        self.toasts.push(Note { error: true, title: t("Fehler", "Error").into(), text, detail, folder: None, recycle_from, since: Instant::now() });
    }

    pub(super) fn notes_frame(&mut self, ctx: &egui::Context, room: egui::Rect) {
        self.explorer_done(ctx);
        let now = Instant::now();
        self.toasts.retain(|n| n.error || now.duration_since(n.since) < NOTE_TIME);
        if self.toasts.is_empty() {
            return;
        }
        let pointer = ctx.input(|i| i.pointer.hover_pos());
        let mut close: Option<usize> = None;
        let mut open: Option<PathBuf> = None;
        let area = egui::Area::new(egui::Id::unique("notes"))
            .order(egui::Order::Foreground)
            .pivot(egui::Align2::RIGHT_BOTTOM)
            .fixed_pos(room.right_bottom() - egui::vec2(16.0, 12.0))
            .show(ctx, |ui| {
                ui.set_width(NOTE_WIDTH);
                ui.spacing_mut().item_spacing.y = 8.0;
                for (k, n) in self.toasts.iter().enumerate() {
                    let p = kit::colors(ui);
                    let (color, icon) = if n.error { (p.bad, Icon::Warn) } else { (p.ok, Icon::CheckCircle) };
                    let closed = note_card(ui, color, icon, &n.title, |ui| {
                        ui.add(egui::Label::new(&n.text).wrap());
                        if let Some(d) = &n.detail {
                            ui.add(egui::Label::new(RichText::new(d).size(12.0).color(p.muted)).wrap());
                        }
                        if let Some(f) = &n.folder {
                            ui.add_space(4.0);
                            if ui.add_enabled(self.explorer_job.is_none(), egui::Button::new(t("Ordner öffnen", "Open folder"))).clicked() {
                                open = Some(f.clone());
                            }
                        }
                    });
                    if closed || open.is_some() {
                        close = Some(k);
                    }
                }
            });
        if pointer.is_some_and(|p| area.response.rect.contains(p)) {
            for n in &mut self.toasts {
                n.since = now;
            }
        }
        if let Some(k) = close {
            self.toasts.remove(k);
        }
        if let Some(f) = open {
            self.open_in_explorer(&f, false);
            ctx.request_repaint();
        }
        // A note goes after its time, so the window draws again until then; errors stay.
        if let Some(left) = self.toasts.iter().filter(|n| !n.error).map(|n| NOTE_TIME.saturating_sub(now.duration_since(n.since))).min() {
            ctx.request_repaint_after(left + Duration::from_millis(50));
        }
    }
}

fn note_card(ui: &mut egui::Ui, color: Color32, icon: Icon, title: &str, body: impl FnOnce(&mut egui::Ui)) -> bool {
    let p = kit::colors(ui);
    let mut closed = false;
    let r = egui::Frame::new()
        .fill(p.card)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(8)
        .shadow(ui.visuals().popup_shadow)
        .inner_margin(Margin { left: 16, right: 10, top: 10, bottom: 10 })
        .show(ui, |ui| {
            ui.set_width(NOTE_WIDTH - 26.0);
            ui.horizontal_top(|ui| {
                kit::icon(ui, icon, 18.0, color);
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width() - 30.0);
                    ui.label(RichText::new(title).family(egui::FontFamily::Name(kit::SEMIBOLD.into())));
                    body(ui);
                });
                if kit::tool(ui, Icon::Cross, t("Schließen", "Close"), false, "", true).clicked() {
                    closed = true;
                }
            });
        })
        .response;
    let stripe = egui::Rect::from_min_max(r.rect.left_top(), egui::pos2(r.rect.left() + 4.0, r.rect.bottom()));
    ui.painter().rect_filled(stripe, egui::CornerRadius { nw: 8, sw: 8, ne: 0, se: 0 }, color);
    closed
}
