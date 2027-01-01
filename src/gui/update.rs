// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use super::{help, kit, App, Dialog};
use crate::lang::t;
use crate::release_ui::{self, Check, CheckError, Outcome, Program, Texts};
use crate::release_note::ReleaseNote;
use eframe::egui;
use std::sync::mpsc::{Receiver, channel};

const PROGRAM: Program = Program { name: "brename", repository: "brename", version: env!("CARGO_PKG_VERSION") };

#[derive(Default)]
pub(super) enum State {
    #[default]
    Idle,
    Checking(Check),
    Notified { _note: ReleaseNote, click: Receiver<Outcome> },
    Offer(String),
    Current,
    Failed(CheckError),
}

pub(super) fn texts() -> &'static Texts {
    release_ui::texts(t("de", "en") == "de")
}

fn key_warning(ui: &mut egui::Ui, title: &str, message: &str, label: &str, url: &str) {
    const WARNING: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32" viewBox="0 0 32 32">
<path d="M14 4Q16 0 18 4L31 27Q32 30 28 30H4Q0 30 1 27Z" fill="#ffce39" stroke="#996000"/>
<path d="M16 11V19" stroke="#231d11" stroke-width="3.3" stroke-linecap="round"/>
<circle cx="16" cy="24" r="1.85" fill="#231d11"/>
</svg>"##;
    egui::Frame::new()
        .inner_margin(egui::Margin { left: 24, right: 24, top: 22, bottom: 22 })
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                let icon = egui::Image::from_bytes("bytes://signing-key-warning.svg", WARNING);
                ui.add(icon.fit_to_exact_size(egui::Vec2::splat(32.0)));
                ui.label(egui::RichText::new(title).size(20.0).family(egui::FontFamily::Name(kit::SEMIBOLD.into())));
            });
            ui.add_space(6.0);
            ui.add(egui::Label::new(message).wrap());
            if ui.link(label).clicked() {
                help::open_url(url);
            }
        });
}

fn notify(ctx: &egui::Context, outcome: Outcome) -> State {
    let tx = texts();
    let (title, text) = match &outcome {
        Ok(Some(version)) => (tx.offer_title, tx.note(PROGRAM, version)),
        Err(CheckError::OtherKey(_, true)) => (tx.other_key_title, tx.other_key_note.to_owned()),
        _ => return State::Idle,
    };
    let ctx = ctx.clone();
    let (sender, click) = channel();
    let note = ReleaseNote::show(PROGRAM.name, title, &text, move || {
        if sender.send(outcome).is_ok() {
            ctx.request_repaint();
        }
    });
    match note {
        Some(note) => State::Notified { _note: note, click },
        None => State::Idle,
    }
}

impl App {
    pub(super) fn check_updates_on_start(&mut self, ctx: &egui::Context) {
        let dir = self.cfg.data_folder();
        let now = release_ui::now();
        if self.cfg.updates.auto && release_ui::reserve(&dir, now) {
            self.last_check = now;
            self.start_check(ctx);
        } else {
            self.last_check = release_ui::last_check(&dir);
        }
    }

    pub(super) fn update_frame(&mut self, ctx: &egui::Context) {
        let shown = matches!(self.dialog, Some(Dialog::Update));
        if self.exit_confirmed || (!self.cfg.updates.auto && !shown) {
            self.update = State::Idle;
            return;
        }
        match &self.update {
            State::Checking(check) if check.is_finished() => {
                self.update = match check.take() {
                    Some(outcome) if !shown => notify(ctx, outcome),
                    Some(Ok(Some(version))) => State::Offer(version),
                    Some(Ok(None)) => State::Current,
                    Some(Err(error)) => State::Failed(error),
                    None => State::Idle,
                };
            }
            State::Notified { click, .. } => {
                let Ok(outcome) = click.try_recv() else { return };
                self.update = State::Idle;
                match outcome {
                    Ok(Some(_)) => help::open_url(&PROGRAM.releases_url()),
                    Err(error @ CheckError::OtherKey(_, true)) => {
                        self.update = State::Failed(error);
                        if self.dialog.is_none() {
                            self.dialog = Some(Dialog::Update);
                        }
                        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    }
                    _ => {}
                }
            }
            State::Failed(CheckError::OtherKey(_, true)) if self.dialog.is_none() => {
                self.dialog = Some(Dialog::Update);
            }
            _ => {}
        }
    }

    fn start_check(&mut self, ctx: &egui::Context) {
        let ctx = ctx.clone();
        self.update = State::Checking(Check::start(PROGRAM, move || ctx.request_repaint()));
    }

    fn start_manual_check(&mut self, ctx: &egui::Context) {
        self.last_check = release_ui::now();
        release_ui::remember(&self.cfg.data_folder(), self.last_check);
        self.start_check(ctx);
    }

    pub(super) fn check_updates(&mut self, ctx: &egui::Context) {
        if !matches!(self.update, State::Checking(_)) {
            self.start_manual_check(ctx);
        }
        self.dialog = Some(Dialog::Update);
    }

    pub(super) fn update_dialog(&mut self, ctx: &egui::Context) -> bool {
        let tx = texts();
        let mut retry = false;
        let (id, width) = if matches!(self.update, State::Failed(CheckError::OtherKey(..))) {
            ("update-key", 470.0)
        } else {
            ("update", kit::DIALOG_W)
        };
        let close = kit::dialog_wide(ctx, id, width, |ui| {
            let (enter, esc) = kit::info_keys(ui, id);
            match &self.update {
                State::Idle | State::Notified { .. } => true,
                State::Checking(_) => {
                    kit::dialog_content(ui, tx.check, |ui| {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(tx.searching);
                        });
                    });
                    kit::dialog_close(ui, tx.cancel, false, esc)
                }
                State::Offer(version) => {
                    kit::dialog_content(ui, tx.offer_title, |ui| ui.label(tx.offer(PROGRAM, version)));
                    let (open, later) = kit::dialog_buttons(ui, tx.open, true, Some(tx.later), enter, esc);
                    if open {
                        help::open_url(&PROGRAM.releases_url());
                    }
                    open || later
                }
                State::Current => {
                    kit::dialog_content(ui, tx.latest_title, |ui| ui.label(tx.latest(PROGRAM)));
                    kit::dialog_close(ui, tx.close, enter, esc)
                }
                State::Failed(error) => {
                    let (title, message) = tx.failure(*error);
                    if let Some((label, url)) = tx.fingerprint_link(*error) {
                        key_warning(ui, title, &message, label, url);
                        kit::dialog_close(ui, tx.close, enter, esc)
                    } else {
                        kit::dialog_content(ui, title, |ui| ui.add(egui::Label::new(message).wrap()));
                        let (again, no) = kit::dialog_buttons(ui, tx.retry, true, Some(tx.close), enter, esc);
                        retry = again;
                        no
                    }
                }
            }
        });
        if retry {
            self.start_manual_check(ctx);
        }
        if close {
            self.update = State::Idle;
        }
        close
    }

    pub(super) fn update_settings(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = false;
        let mut check = false;
        let mut action = |ui: &mut egui::Ui| check |= ui.button(t("Jetzt suchen", "Check now")).clicked();
        let version = PROGRAM.version.strip_suffix(".0").unwrap_or(PROGRAM.version);
        let last = chrono::DateTime::from_timestamp(self.last_check, 0).filter(|_| self.last_check > 0);
        let desc = match last {
            Some(last) => crate::tf!(
                "Höchstens einmal am Tag. Version {}, zuletzt gesucht {}",
                "At most once a day. Version {}, last checked {}",
                version,
                last.with_timezone(&chrono::Local).format(t("%d.%m.%Y %H:%M", "%Y-%m-%d %H:%M"))
            ),
            None => crate::tf!("Höchstens einmal am Tag. Version {}, noch nie gesucht", "At most once a day. Version {}, never checked", version),
        };
        kit::section(ui, "Updates", Some(&mut action), |ui| {
            kit::card_icon(kit::Fluent::ArrowDownload);
            changed = kit::toggle(ui, &mut self.cfg.updates.auto, texts().automatic, &desc);
        });
        if check {
            self.check_updates(ui.ctx());
        }
        changed
    }
}
