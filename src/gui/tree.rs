// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use super::{double_click, kit};
use eframe::egui::{self, Align2, FontId, Pos2, Rect, Sense, Vec2};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

type Subfolders = Vec<(PathBuf, bool)>;

#[derive(Default)]
pub struct Tree {
    open: HashSet<PathBuf>,
    children: HashMap<PathBuf, Vec<PathBuf>>,
    has_kids: HashMap<PathBuf, bool>,
    reading: HashSet<PathBuf>,
    read: Arc<Mutex<HashMap<PathBuf, (u64, Subfolders)>>>,
    generation: u64,
    shown_for: PathBuf,
    scroll: bool,
}

fn drives() -> Vec<PathBuf> {
    let mask = unsafe { windows_sys::Win32::Storage::FileSystem::GetLogicalDrives() };
    (0..26).filter(|i| mask & (1 << i) != 0).map(|i| PathBuf::from(format!("{}:\\", (b'A' + i as u8) as char))).collect()
}

fn subfolders(dir: &Path) -> Vec<PathBuf> {
    use std::os::windows::fs::MetadataExt;
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = read.flatten().filter(|e| e.metadata().is_ok_and(|m| m.is_dir() && m.file_attributes() & 0x6 == 0)).map(|e| e.path()).collect();
    out.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
    out
}

fn has_subfolders(dir: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    std::fs::read_dir(dir).is_ok_and(|read| read.flatten().any(|e| e.metadata().is_ok_and(|m| m.is_dir() && m.file_attributes() & 0x6 == 0)))
}

fn label(p: &Path) -> String {
    match p.file_name() {
        Some(n) => n.to_string_lossy().into_owned(),
        None => p.display().to_string().trim_end_matches('\\').to_string(),
    }
}

impl Tree {
    pub fn show(&mut self, ui: &mut egui::Ui, current: &Path) -> Option<PathBuf> {
        let read = std::mem::take(&mut *self.read.lock().unwrap_or_else(|e| e.into_inner()));
        for (dir, (generation, kids)) in read {
            self.reading.remove(&dir);
            if generation != self.generation { continue; }
            for (k, has) in &kids {
                self.has_kids.insert(k.clone(), *has);
            }
            self.children.insert(dir, kids.into_iter().map(|(k, _)| k).collect());
        }
        if self.shown_for != current {
            self.shown_for = current.to_path_buf();
            for a in current.ancestors().skip(1) {
                self.open.insert(a.to_path_buf());
            }
            self.scroll = true;
        }
        let mut picked = None;
        let p = kit::colors(ui);
        egui::Frame::new().fill(p.field).stroke(egui::Stroke::new(1.0_f32, p.border)).corner_radius(4).inner_margin(4).show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt("tree").max_height(150.0).min_scrolled_height(150.0).auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for d in drives() {
                    self.node(ui, &d, 0, current, &mut picked);
                }
            });
        });
        picked
    }

    fn node(&mut self, ui: &mut egui::Ui, dir: &Path, depth: usize, current: &Path, picked: &mut Option<PathBuf>) {
        let p = kit::colors(ui);
        let open = self.open.contains(dir);
        if open && !self.children.contains_key(dir) {
            self.read_later(ui.ctx(), dir);
        }
        // A drive keeps its arrow until its first listing. A child can lose it after a probe.
        let empty = match self.children.get(dir) {
            Some(c) => c.is_empty(),
            None => depth > 0 && !self.has_kids.get(dir).copied().unwrap_or(true),
        };
        let w = ui.available_width();
        let (rect, r) = ui.allocate_exact_size(Vec2::new(w, 22.0), Sense::click());
        let selected = dir == current;
        let x = rect.left() + 4.0 + depth as f32 * 14.0;
        let arrow = Rect::from_center_size(Pos2::new(x + 6.0, rect.center().y), Vec2::splat(14.0));
        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            if selected {
                painter.rect_filled(rect, 3.0, p.accent_soft);
            } else if r.hovered() {
                painter.rect_filled(rect, 3.0, p.hover);
            }
            if !empty {
                let icon = if open { kit::Icon::ChevronDown } else { kit::Icon::ChevronRight };
                kit::paint_icon(painter, arrow.shrink(2.0), icon, p.muted);
            }
            painter.text(Pos2::new(x + 16.0, rect.center().y), Align2::LEFT_CENTER, label(dir), FontId::proportional(13.0), p.text);
        }
        if selected && self.scroll {
            r.scroll_to_me(Some(egui::Align::Center));
            self.scroll = false;
        }
        let on_arrow = r.interact_pointer_pos().is_some_and(|pos| pos.x < arrow.right() + 2.0);
        if r.clicked() && on_arrow || double_click::double_clicked(&r) {
            if open {
                self.open.remove(dir);
            } else {
                self.open.insert(dir.to_path_buf());
            }
        } else if r.clicked() {
            *picked = Some(dir.to_path_buf());
        }
        if open {
            let kids = self.children.get(dir).cloned().unwrap_or_default();
            for k in kids {
                self.node(ui, &k, depth + 1, current, picked);
            }
        }
    }

    fn read_later(&mut self, ctx: &egui::Context, dir: &Path) {
        if !self.reading.insert(dir.to_path_buf()) {
            return;
        }
        let (dir, read, ctx) = (dir.to_path_buf(), Arc::clone(&self.read), ctx.clone());
        let generation = self.generation;
        std::thread::spawn(move || {
            let kids: Subfolders = subfolders(&dir).into_iter().map(|k| {
                let has = has_subfolders(&k);
                (k, has)
            }).collect();
            read.lock().unwrap_or_else(|e| e.into_inner()).insert(dir, (generation, kids));
            ctx.request_repaint();
        });
    }

    pub fn refresh(&mut self) {
        self.children.clear();
        self.has_kids.clear();
        // Keep in-flight paths reserved; their stale results are discarded on completion.
        self.generation += 1;
    }
}
