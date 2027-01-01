// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Margin, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2};

#[derive(Clone, Copy)]
pub struct Colors {
    pub bg: Color32,
    pub side: Color32,
    pub card: Color32,
    pub field: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub faint: Color32,
    pub border: Color32,
    pub soft: Color32,
    pub hover: Color32,
    pub sel: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub on_accent: Color32,
    pub ok: Color32,
    pub warn: Color32,
    /// For text; `warn` stays for icons and boxes.
    pub warn_text: Color32,
    pub bad: Color32,
    pub control: Color32,
}

const LIGHT: Colors = Colors {
    bg: Color32::from_rgb(0xfc, 0xfc, 0xfd),
    side: Color32::from_rgb(0xf7, 0xf7, 0xf8),
    card: Color32::WHITE,
    field: Color32::WHITE,
    text: Color32::from_rgb(0x27, 0x27, 0x2a),
    muted: Color32::from_rgb(0x71, 0x71, 0x7a),
    faint: Color32::from_rgb(0xa1, 0xa1, 0xaa),
    border: Color32::from_rgb(0xe4, 0xe4, 0xe7),
    soft: Color32::from_rgb(0xed, 0xed, 0xef),
    hover: Color32::from_rgb(0xf1, 0xf1, 0xf3),
    sel: Color32::WHITE,
    accent: Color32::from_rgb(0x2f, 0x55, 0xe4),
    accent_soft: Color32::from_rgb(0xea, 0xef, 0xfe),
    on_accent: Color32::WHITE,
    ok: Color32::from_rgb(0x16, 0xa3, 0x4a),
    warn: Color32::from_rgb(0xd9, 0x77, 0x06),
    warn_text: Color32::from_rgb(0xb4, 0x53, 0x09),
    bad: Color32::from_rgb(0xdc, 0x26, 0x26),
    control: Color32::from_rgb(0xe9, 0xe9, 0xec),
};

const DARK: Colors = Colors {
    bg: Color32::from_rgb(0x20, 0x20, 0x20),
    side: Color32::from_rgb(0x1c, 0x1c, 0x1c),
    card: Color32::from_rgb(0x2b, 0x2b, 0x2b),
    field: Color32::from_rgb(0x2d, 0x2d, 0x2d),
    text: Color32::WHITE,
    muted: Color32::from_rgb(0xa3, 0xa3, 0xa3),
    faint: Color32::from_rgb(0x6f, 0x6f, 0x6f),
    border: Color32::from_rgb(0x38, 0x38, 0x38),
    soft: Color32::from_rgb(0x32, 0x32, 0x32),
    hover: Color32::from_rgb(0x37, 0x37, 0x37),
    sel: Color32::from_rgb(0x2d, 0x2d, 0x2d),
    accent: Color32::from_rgb(0x6c, 0x8c, 0xff),
    accent_soft: Color32::from_rgb(0x2a, 0x34, 0x56),
    on_accent: Color32::WHITE,
    ok: Color32::from_rgb(0x3f, 0xcf, 0x74),
    warn: Color32::from_rgb(0xf5, 0x9e, 0x0b),
    warn_text: Color32::from_rgb(0xf5, 0x9e, 0x0b),
    bad: Color32::from_rgb(0xf8, 0x71, 0x71),
    control: Color32::from_rgb(0x37, 0x37, 0x37),
};

/// Segoe UI Bold, see `fonts` in the window module.
pub const BOLD: &str = "bold";

/// egui's own takes the round corners of the other widgets and then looks like a radio button.
pub fn checkbox(ui: &mut Ui, checked: &mut bool, text: impl Into<egui::WidgetText>) -> Response {
    ui.scope(|ui| {
        let p = colors(ui);
        let w = &mut ui.visuals_mut().widgets;
        for s in [&mut w.inactive, &mut w.hovered, &mut w.active] {
            s.corner_radius = CornerRadius::same(3);
            s.bg_stroke = Stroke::new(1.0_f32, p.faint);
        }
        ui.checkbox(checked, text)
    })
    .inner
}

pub fn colors(ui: &Ui) -> Colors {
    palette(ui.visuals().dark_mode)
}

pub fn colors_ctx(ctx: &egui::Context) -> Colors {
    palette(ctx.global_style().visuals.dark_mode)
}

/// Dark 1 on light, light 2 with black text on dark, as Windows does; without an accent color,
/// our blue.
fn palette(dark: bool) -> Colors {
    let mut p = if dark { DARK } else { LIGHT };
    if let Some(shades) = windows_accent() {
        p.accent = if dark { shades[1] } else { shades[4] };
        p.accent_soft = p.card.lerp_to_gamma(p.accent, if dark { 0.18 } else { 0.1 });
        p.on_accent = if dark { Color32::BLACK } else { Color32::WHITE };
    }
    p
}

pub fn follow_accent(ctx: &egui::Context) {
    static SHOWN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let now = u32::from_le_bytes(palette(false).accent.to_array());
    if SHOWN.swap(now, std::sync::atomic::Ordering::Relaxed) != now {
        apply(ctx);
    }
}

pub fn apply(ctx: &egui::Context) {
    for (theme, p) in [(egui::Theme::Light, palette(false)), (egui::Theme::Dark, palette(true))] {
        ctx.style_mut_of(theme, |s| {
            let v = &mut s.visuals;
            v.panel_fill = p.bg;
            v.window_fill = if theme == egui::Theme::Dark { Color32::from_rgb(0x32, 0x32, 0x32) } else { p.card };
            v.window_stroke = Stroke::new(1.0_f32, p.border);
            v.extreme_bg_color = p.field;
            v.faint_bg_color = p.side;
            v.code.bg_color = p.soft;
            v.hyperlink_color = p.accent;
            v.selection.bg_fill = p.accent_soft;
            v.selection.stroke = Stroke::new(1.0_f32, p.accent);
            v.override_text_color = None;
            v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
            v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
            v.widgets.noninteractive.bg_fill = p.card;
            v.widgets.inactive.weak_bg_fill = p.card;
            v.widgets.inactive.bg_fill = p.control;
            v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
            v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text);
            v.widgets.hovered.weak_bg_fill = p.hover;
            v.widgets.hovered.bg_fill = p.hover;
            v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.border);
            v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text);
            v.widgets.active.weak_bg_fill = p.soft;
            v.widgets.active.bg_fill = p.soft;
            v.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.border);
            v.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.text);
            v.widgets.open.weak_bg_fill = p.hover;
            v.widgets.open.bg_stroke = Stroke::new(1.0_f32, p.border);
            v.widgets.open.fg_stroke = Stroke::new(1.0_f32, p.text);
            for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
                w.corner_radius = CornerRadius::same(4);
                w.expansion = 0.0;
            }
            v.window_corner_radius = CornerRadius::same(8);
            v.menu_corner_radius = CornerRadius::same(8);
            v.window_shadow = egui::Shadow { offset: [0, 10], blur: 40, spread: 0, color: Color32::from_black_alpha(if p.bg == DARK.bg { 140 } else { 40 }) };
            v.popup_shadow = egui::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(if p.bg == DARK.bg { 120 } else { 28 }) };
            v.grid.striped = false;
            v.table.striped = false;
        });
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Gear,
    Refresh,
    Play,
    ArrowUp,
    ArrowDown,
    ChevronDown,
    ChevronLeft,
    ChevronRight,
    ChevronUp,
    Reset,
    Undo,
    Cross,
    Warn,
    CheckCircle,
}

impl Icon {
    fn source(self) -> (&'static str, &'static [u8]) {
        macro_rules! f {
            ($n:literal) => {
                ($n, include_bytes!(concat!("../../res/fluent/16/", $n, ".svg")))
            };
        }
        match self {
            Icon::Gear => f!("settings"),
            Icon::ArrowUp => f!("arrow_up"),
            Icon::ArrowDown => f!("arrow_down"),
            Icon::Refresh => f!("arrow_clockwise"),
            Icon::Play => f!("play"),
            Icon::ChevronDown => f!("chevron_down"),
            Icon::ChevronLeft => f!("chevron_left"),
            Icon::ChevronRight => f!("chevron_right"),
            Icon::ChevronUp => f!("chevron_up"),
            Icon::Reset => f!("arrow_reset"),
            Icon::Undo => f!("arrow_undo"),
            Icon::Cross => f!("dismiss"),
            Icon::Warn => f!("warning"),
            Icon::CheckCircle => f!("checkmark_circle"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fluent {
    DoorArrowRight,
    Folder,
    FolderOpen,
    DarkTheme,
    LocalLanguage,
    Pin,
    EyeOff,
    Layer,
    History,
    Keyboard,
    Settings,
    PaintBrush,
    List,
    ArrowDownload,
    Archive,
    Bug,
    Alert,
}

impl Fluent {
    fn source(self) -> (&'static str, &'static [u8]) {
        match self {
            Fluent::DoorArrowRight => ("door_arrow_right", include_bytes!("../../res/fluent/door_arrow_right.svg")),
            Fluent::Folder => ("folder", include_bytes!("../../res/fluent/folder.svg")),
            Fluent::FolderOpen => ("folder_open", include_bytes!("../../res/fluent/folder_open.svg")),
            Fluent::DarkTheme => ("dark_theme", include_bytes!("../../res/fluent/dark_theme.svg")),
            Fluent::LocalLanguage => ("local_language", include_bytes!("../../res/fluent/local_language.svg")),
            Fluent::Pin => ("pin", include_bytes!("../../res/fluent/pin.svg")),
            Fluent::EyeOff => ("eye_off", include_bytes!("../../res/fluent/eye_off.svg")),
            Fluent::Layer => ("layer", include_bytes!("../../res/fluent/layer.svg")),
            Fluent::History => ("history", include_bytes!("../../res/fluent/history.svg")),
            Fluent::Keyboard => ("keyboard", include_bytes!("../../res/fluent/keyboard.svg")),
            Fluent::Settings => ("settings", include_bytes!("../../res/fluent/settings.svg")),
            Fluent::PaintBrush => ("paint_brush", include_bytes!("../../res/fluent/paint_brush.svg")),
            Fluent::List => ("text_bullet_list_ltr", include_bytes!("../../res/fluent/text_bullet_list_ltr.svg")),
            Fluent::ArrowDownload => ("arrow_download", include_bytes!("../../res/fluent/arrow_download.svg")),
            Fluent::Archive => ("archive", include_bytes!("../../res/fluent/archive.svg")),
            Fluent::Bug => ("bug", include_bytes!("../../res/fluent/bug.svg")),
            Fluent::Alert => ("alert", include_bytes!("../../res/fluent/alert.svg")),
        }
    }

    fn image(self) -> egui::Image<'static> {
        let (name, bytes) = self.source();
        egui::Image::from_bytes(format!("bytes://fluent/{name}.svg"), bytes)
    }
}

pub fn paint_fluent(ui: &Ui, rect: Rect, f: Fluent, color: Color32) {
    f.image().tint(color).paint_at(ui, rect);
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Glyph {
    Line(Icon),
    Fluent(Fluent),
}

impl From<Icon> for Glyph {
    fn from(i: Icon) -> Self {
        Glyph::Line(i)
    }
}

impl From<Fluent> for Glyph {
    fn from(f: Fluent) -> Self {
        Glyph::Fluent(f)
    }
}

pub fn paint_icon(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let (name, bytes) = icon.source();
    let at = Rect::from_center_size(rect.center(), Vec2::splat(rect.width().min(rect.height())));
    let image = egui::Image::from_bytes(format!("bytes://fluent16/{name}.svg"), bytes);
    if let Ok(egui::load::TexturePoll::Ready { texture }) = image.load_for_size(painter.ctx(), at.size()) {
        painter.image(texture.id, at, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), color);
    }
}

pub fn empty_state(ui: &mut Ui, f: Fluent, title: &str, text: &str, button: Option<(Icon, &str)>) -> bool {
    let p = colors(ui);
    let height = 48.0 + 12.0 + 24.0 + if text.is_empty() { 0.0 } else { 26.0 } + if button.is_some() { 46.0 } else { 0.0 };
    ui.add_space(((ui.available_height() - height) / 2.0 - 24.0).max(24.0));
    let mut clicked = false;
    ui.vertical_centered(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(48.0), Sense::hover());
        paint_fluent(ui, rect, f, p.faint);
        ui.add_space(12.0);
        ui.label(egui::RichText::new(title).size(16.0).family(egui::FontFamily::Name(SEMIBOLD.into())).color(p.text));
        if !text.is_empty() {
            ui.add_space(4.0);
            ui.label(egui::RichText::new(text).color(p.muted));
        }
        if let Some((icon, label)) = button {
            ui.add_space(14.0);
            clicked = secondary(ui, Some(icon), label, true).clicked();
        }
    });
    clicked
}

pub fn combo(id: impl egui::AsIdSalt) -> egui::ComboBox<'static> {
    // Tall enough for the whole list: one that scrolls does not show that there is more.
    egui::ComboBox::from_id_salt(id).height(800.0).icon(|ui, rect, visuals, _open| {
        let at = Rect::from_center_size(rect.center(), Vec2::splat(12.0));
        paint_icon(ui.painter(), at, Icon::ChevronDown, visuals.fg_stroke.color);
    })
}

/// Without this, reopening the dialog can leave its layer above the popup.
pub fn popup_above(ui: &Ui, button: &Response) {
    let parent = ui.layer_id();
    if parent.order == egui::Order::Foreground {
        ui.ctx().set_sublayer(parent, egui::LayerId::new(parent.order, button.id.with("popup")));
    }
}

pub fn icon(ui: &mut Ui, icon: Icon, size: f32, color: Color32) -> Response {
    let (rect, r) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_icon(ui.painter(), rect, icon, color);
    r
}

pub fn text_width(ui: &Ui, text: &str, font: &FontId) -> f32 {
    ui.fonts_mut(|f| f.layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE).size().x)
}

pub fn tool(ui: &mut Ui, icon: Icon, label: &str, show_text: bool, tip: &str, enabled: bool) -> Response {
    let p = colors(ui);
    let font = FontId::proportional(13.5);
    let w = tool_width(ui, label, show_text);
    let (rect, r) = ui.allocate_exact_size(Vec2::new(w, 30.0), if enabled { Sense::click() } else { Sense::hover() });
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if enabled && r.hovered() {
            painter.rect_filled(rect, 4.0, p.hover);
        }
        let color = if !enabled {
            p.faint
        } else if r.hovered() {
            p.text
        } else {
            p.muted
        };
        let ir = if show_text {
            Rect::from_center_size(Pos2::new(rect.left() + 9.0 + 8.0, rect.center().y), Vec2::splat(16.0))
        } else {
            Rect::from_center_size(rect.center(), Vec2::splat(16.0))
        };
        paint_icon(painter, ir, icon, color);
        if show_text {
            painter.text(Pos2::new(ir.right() + 6.0, rect.center().y), Align2::LEFT_CENTER, label, font, color);
        }
    }
    let tip = if tip.is_empty() { label } else { tip };
    let r = if show_text && tip == label { r } else { r.on_hover_text(tip) };
    if enabled {
        r
    } else {
        r.on_disabled_hover_text(tip)
    }
}

pub fn tool_width(ui: &Ui, label: &str, show_text: bool) -> f32 {
    if show_text {
        9.0 + 16.0 + 6.0 + text_width(ui, label, &FontId::proportional(13.5)) + 10.0
    } else {
        30.0
    }
}

pub fn primary(ui: &mut Ui, icon: Option<Icon>, label: &str, enabled: bool) -> Response {
    let p = colors(ui);
    let font = FontId::proportional(13.5);
    let w = if label.is_empty() { 36.0 } else { text_width(ui, label, &font) + if icon.is_some() { 12.0 + 14.0 + 6.0 + 12.0 } else { 24.0 } };
    let (rect, r) = ui.allocate_exact_size(Vec2::new(w, 32.0), if enabled { Sense::click() } else { Sense::hover() });
    if ui.is_rect_visible(rect) {
        let fill = if !enabled {
            p.faint
        } else if r.hovered() {
            p.accent.gamma_multiply(0.9)
        } else {
            p.accent
        };
        let text = if enabled { p.on_accent } else { Color32::WHITE };
        let painter = ui.painter();
        painter.rect_filled(rect, 4.0, fill);
        let mut x = rect.left() + 12.0;
        if let Some(i) = icon {
            let at = if label.is_empty() { rect.center() } else { Pos2::new(x + 7.0, rect.center().y) };
            paint_icon(painter, Rect::from_center_size(at, Vec2::splat(14.0)), i, text);
            x += 20.0;
        }
        painter.text(Pos2::new(x, rect.center().y), Align2::LEFT_CENTER, label, font, text);
        if r.has_focus() {
            focus_ring(painter, rect, 4.0, ui.visuals().dark_mode);
        }
    }
    r
}

pub fn secondary(ui: &mut Ui, icon: Option<Icon>, label: &str, enabled: bool) -> Response {
    let p = colors(ui);
    let font = FontId::proportional(13.5);
    let w = if label.is_empty() { 36.0 } else { text_width(ui, label, &font) + if icon.is_some() { 12.0 + 14.0 + 6.0 + 12.0 } else { 24.0 } };
    let (rect, r) = ui.allocate_exact_size(Vec2::new(w, 32.0), if enabled { Sense::click() } else { Sense::hover() });
    if ui.is_rect_visible(rect) {
        let fill = if enabled && r.hovered() { p.hover } else { p.card };
        let text = if enabled { p.text } else { p.faint };
        let painter = ui.painter();
        painter.rect(rect, 4.0, fill, Stroke::new(1.0_f32, p.border), StrokeKind::Inside);
        let mut x = rect.left() + 12.0;
        if let Some(i) = icon {
            let at = if label.is_empty() { rect.center() } else { Pos2::new(x + 7.0, rect.center().y) };
            paint_icon(painter, Rect::from_center_size(at, Vec2::splat(14.0)), i, text);
            x += 20.0;
        }
        painter.text(Pos2::new(x, rect.center().y), Align2::LEFT_CENTER, label, font, text);
        if r.has_focus() {
            focus_ring(painter, rect, 4.0, ui.visuals().dark_mode);
        }
    }
    r
}

pub const DIALOG_W: f32 = 380.0;
/// Windows 11 uses Segoe UI Variable, which egui does not draw in its weights.
pub const SEMIBOLD: &str = "semibold";

/// `AccentPalette`: light 3, 2, 1, the accent, dark 1, 2, 3; read again at most every 2 seconds.
fn windows_accent() -> Option<[Color32; 7]> {
    static CACHE: std::sync::Mutex<Option<(std::time::Instant, Option<[Color32; 7]>)>> = std::sync::Mutex::new(None);
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, shades)) = *cache {
        if at.elapsed() < std::time::Duration::from_secs(2) {
            return shades;
        }
    }
    let shades = crate::reg::read_binary(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent", "AccentPalette")
        .filter(|b| b.len() >= 28)
        .map(|b| std::array::from_fn(|i| Color32::from_rgb(b[i * 4], b[i * 4 + 1], b[i * 4 + 2])));
    *cache = Some((std::time::Instant::now(), shades));
    shades
}

struct DialogLook {
    fill: Color32,
    border: Color32,
    foot: Color32,
    line: Color32,
    button: Color32,
    button_hover: Color32,
    button_border: Color32,
    button_bottom: Color32,
    accent: Color32,
    accent_hover: Color32,
    accent_text: Color32,
}

fn dialog_look(dark: bool) -> DialogLook {
    let mut look = dialog_look_default(dark);
    if let Some(shades) = windows_accent() {
        look.accent = if dark { shades[1] } else { shades[4] };
        look.accent_hover = look.accent.lerp_to_gamma(look.fill, 0.1);
    }
    look
}

fn dialog_look_default(dark: bool) -> DialogLook {
    if dark {
        DialogLook {
            fill: Color32::from_rgb(0x2b, 0x2b, 0x2b),
            border: Color32::from_rgb(0x1c, 0x1c, 0x1c),
            foot: Color32::from_rgb(0x20, 0x20, 0x20),
            line: Color32::from_rgb(0x1c, 0x1c, 0x1c),
            button: Color32::from_rgb(0x37, 0x37, 0x37),
            button_hover: Color32::from_rgb(0x3d, 0x3d, 0x3d),
            button_border: Color32::from_rgb(0x42, 0x42, 0x42),
            button_bottom: Color32::from_rgb(0x30, 0x30, 0x30),
            accent: Color32::from_rgb(0x60, 0xcd, 0xff),
            accent_hover: Color32::from_rgb(0x5a, 0xbc, 0xe9),
            accent_text: Color32::BLACK,
        }
    } else {
        DialogLook {
            fill: Color32::WHITE,
            border: Color32::from_black_alpha(20),
            foot: Color32::from_rgb(0xf3, 0xf3, 0xf3),
            line: Color32::from_rgb(0xe5, 0xe5, 0xe5),
            button: Color32::from_rgb(0xfd, 0xfd, 0xfd),
            button_hover: Color32::from_rgb(0xf6, 0xf6, 0xf6),
            button_border: Color32::from_rgb(0xe5, 0xe5, 0xe5),
            button_bottom: Color32::from_rgb(0xcc, 0xcc, 0xcc),
            accent: Color32::from_rgb(0x00, 0x5f, 0xb8),
            accent_hover: Color32::from_rgb(0x19, 0x6e, 0xbf),
            accent_text: Color32::WHITE,
        }
    }
}

pub fn dialog<R>(ctx: &egui::Context, id: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    dialog_wide(ctx, id, DIALOG_W, add)
}

pub fn dialog_wide<R>(ctx: &egui::Context, id: &str, width: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let look = dialog_look(ctx.global_style().visuals.dark_mode);
    let frame = egui::Frame::new().fill(look.fill).stroke(Stroke::new(1.0_f32, look.border)).corner_radius(8).shadow(egui::Shadow {
        offset: [0, 8],
        blur: 32,
        spread: 0,
        color: Color32::from_black_alpha(64),
    });
    // Match the text width to the expanded button bar on the next pass.
    let grown = egui::Id::unique(("dialog-width", id));
    let width = ctx.data(|d| d.get_temp::<f32>(grown)).map_or(width, |w| w.max(width));
    egui::Modal::new(egui::Id::unique(("dialog", id)))
        .frame(frame)
        .backdrop_color(Color32::from_black_alpha(77))
        .show(ctx, |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 6.0;
            let inner = add(ui);
            let used = ui.min_rect().width();
            ui.ctx().data_mut(|d| d.insert_temp(grown, used));
            if used > width + 0.5 {
                ui.ctx().request_repaint();
            }
            inner
        })
        .inner
}

/// Enter counts only once the dialog was drawn in the pass before: the Enter that opened it must
/// not confirm it at once.
pub fn dialog_keys(ui: &mut Ui, id: &str) -> (bool, bool) {
    let ctx = ui.ctx().clone();
    let shown = egui::Id::unique(("dialog-shown-pass", id));
    let pass = ctx.cumulative_pass_nr();
    let before = ctx.data(|d| d.get_temp::<u64>(shown));
    ctx.data_mut(|d| d.insert_temp(shown, pass));
    let enter = before.is_some_and(|b| b + 1 >= pass) && ui.input(|i| i.key_pressed(egui::Key::Enter));
    let esc = !list_open(&ctx) && ui.input(|i| i.key_pressed(egui::Key::Escape));
    (enter, esc)
}

/// A link or button with the keyboard focus takes the Enter itself.
pub fn info_keys(ui: &mut Ui, id: &str) -> (bool, bool) {
    let (enter, esc) = dialog_keys(ui, id);
    let ctx = ui.ctx().clone();
    let inside = ctx.memory(|m| m.focused()).and_then(|f| ctx.read_response(f)).is_some_and(|r| r.layer_id == ui.layer_id());
    (enter && !inside, esc)
}

/// Call before [`dialog_keys`].
pub fn dialog_opened(ui: &Ui, id: &str) -> bool {
    let pass = ui.ctx().cumulative_pass_nr();
    !ui.ctx().data(|d| d.get_temp::<u64>(egui::Id::unique(("dialog-shown-pass", id)))).is_some_and(|b| b + 1 >= pass)
}

pub fn list_open(ctx: &egui::Context) -> bool {
    ctx.any_popup_open()
}

pub fn name_field(ui: &mut Ui, id: &str, text: &mut String, opened: bool) -> Response {
    let id = egui::Id::unique(("name-field", id));
    // The first passes of a new dialog only measure it and keep the focus from its fields, so ask
    // again until the field has it.
    let given = id.with("focus-given");
    if opened {
        ui.ctx().data_mut(|d| d.remove::<bool>(given));
    }
    if !ui.ctx().data(|d| d.get_temp::<bool>(given)).unwrap_or(false) {
        let mut state = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
        let all = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(text.chars().count()));
        state.cursor.set_char_range(Some(all));
        state.store(ui.ctx(), id);
        ui.memory_mut(|m| m.request_focus(id));
    }
    let r = field(ui, egui::TextEdit::singleline(text).id(id).desired_width(f32::INFINITY));
    if r.has_focus() {
        ui.ctx().data_mut(|d| d.insert_temp(given, true));
    }
    r
}

pub fn dialog_content<R>(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .inner_margin(Margin { left: 24, right: 24, top: 22, bottom: 22 })
        .show(ui, |ui| {
            let font = FontId::new(20.0, egui::FontFamily::Name(SEMIBOLD.into()));
            let most = ui.ctx().content_rect().width() - 48.0 - 48.0;
            ui.set_width(ui.available_width().max((text_width(ui, title, &font) + 1.0).min(most)));
            ui.label(egui::RichText::new(title).size(20.0).family(egui::FontFamily::Name(SEMIBOLD.into())));
            ui.add_space(6.0);
            add(ui)
        })
        .inner
}

pub fn dialog_card<R>(ui: &mut Ui, icon: egui::Image<'_>, title: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .inner_margin(Margin { left: 24, right: 24, top: 22, bottom: 19 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                ui.add(icon.fit_to_exact_size(Vec2::splat(48.0)));
                ui.add_space(10.0);
                ui.label(egui::RichText::new(title).size(20.0).family(egui::FontFamily::Name(BOLD.into())));
                ui.add_space(6.0);
                add(ui)
            })
            .inner
        })
        .inner
}

pub const EMOJI: &str = "emoji";

pub fn centered_link(ui: &mut Ui, lead: &str, link: &str) -> bool {
    let font = FontId::proportional(14.0);
    let format = |font_id| egui::TextFormat { font_id, color: Color32::PLACEHOLDER, valign: egui::Align::Center, ..Default::default() };
    let has_lead = !lead.is_empty();
    let mut lead_layout = egui::text::LayoutJob::default();
    let lead = if let Some(rest) = lead.strip_prefix('☕') {
        lead_layout.append("☕", 0.0, format(FontId::new(14.0, egui::FontFamily::Name(EMOJI.into()))));
        rest
    } else {
        lead
    };
    lead_layout.append(lead, 0.0, format(font.clone()));
    let mut layout = egui::text::LayoutJob::default();
    layout.append(link, 0.0, format(font));
    let (lead, link) = ui.fonts_mut(|f| (f.layout_job(lead_layout), f.layout_job(layout)));
    let total = lead.size().x + link.size().x;
    let mut clicked = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(((ui.available_width() - total) / 2.0).max(0.0));
        if has_lead {
            ui.label(lead);
        }
        clicked = ui.link(link).clicked();
    });
    clicked
}

pub fn dialog_text(ui: &mut Ui, bold: &str, rest: &str) {
    let color = ui.visuals().text_color();
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = ui.available_width();
    let font = |family: egui::FontFamily| egui::TextFormat { font_id: FontId::new(14.0, family), color, ..Default::default() };
    job.append(bold, 0.0, font(egui::FontFamily::Name(SEMIBOLD.into())));
    job.append(rest, 0.0, font(egui::FontFamily::Proportional));
    ui.label(job);
}

pub fn dialog_buttons_three(ui: &mut Ui, ok: &str, second: &str, cancel: &str, esc: bool) -> (bool, bool, bool) {
    button_bar(ui, Some((ok, true)), Some(second), Some(cancel), false, esc, false)
}

pub fn dialog_buttons(ui: &mut Ui, ok: &str, ok_enabled: bool, cancel: Option<&str>, enter: bool, esc: bool) -> (bool, bool) {
    let (ok, _, no) = button_bar(ui, Some((ok, ok_enabled)), None, cancel, enter, esc, false);
    (ok, no)
}

pub fn dialog_close(ui: &mut Ui, label: &str, enter: bool, esc: bool) -> bool {
    button_bar(ui, None, None, Some(label), enter, esc, false).2
}

pub fn dialog_close_centered(ui: &mut Ui, label: &str, enter: bool, esc: bool) -> bool {
    button_bar(ui, None, None, Some(label), enter, esc, true).2
}

fn button_bar(ui: &mut Ui, main: Option<(&str, bool)>, second: Option<&str>, cancel: Option<&str>, enter: bool, esc: bool, centered: bool) -> (bool, bool, bool) {
    let look = dialog_look(ui.visuals().dark_mode);
    let mut chosen = (false, false, false);
    let r = egui::Frame::new().fill(look.foot).corner_radius(CornerRadius { nw: 0, ne: 0, sw: 8, se: 8 }).inner_margin(Margin::symmetric(24, if centered { 18 } else { 24 })).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let gap = 8.0;
        let n = [main.is_some(), second.is_some(), cancel.is_some()].iter().filter(|b| **b).count().max(2);
        let label_w = |label: &str| ui.fonts_mut(|f| f.layout_no_wrap(label.to_owned(), FontId::proportional(14.0), Color32::PLACEHOLDER).size().x) + 32.0;
        let widest = [main.map(|(ok, _)| ok), second, cancel].into_iter().flatten().map(label_w).fold(0.0, f32::max);
        let w = ((ui.available_width() - gap * (n - 1) as f32) / n as f32).max(widest);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            if centered {
                ui.add_space(((ui.available_width() - w) / 2.0).max(0.0));
            } else if main.is_none() || cancel.is_none() {
                ui.add_space(w);
            }
            let close_default = main.is_none();
            let main_r = main.map(|(ok, enabled)| (win_button(ui, ok, w, Look::Accent, enabled, &look), enabled));
            let second_r = second.map(|s| win_button(ui, s, w, Look::Plain, true, &look));
            let cancel_r = cancel.map(|c| win_button(ui, c, w, if close_default { Look::Default } else { Look::Plain }, true, &look));
            // Enter on a button with the focus clicks that button (egui does it); the dialog's
            // Enter goes to the main button only while none of them has the focus.
            let focused = [main_r.as_ref().map(|r| &r.0), second_r.as_ref(), cancel_r.as_ref()].into_iter().flatten().any(|r| r.has_focus());
            if let Some((r, enabled)) = &main_r {
                chosen.0 = r.clicked() || (enter && *enabled && !focused);
            }
            if let Some(r) = &second_r {
                chosen.1 = r.clicked();
            }
            if let Some(r) = &cancel_r {
                chosen.2 = r.clicked() || esc || (close_default && enter);
            }
            if chosen.2 {
                chosen.0 = false;
                chosen.1 = false;
            }
        });
    });
    ui.painter().hline(r.response.rect.x_range(), r.response.rect.top(), Stroke::new(1.0_f32, look.line));
    chosen
}

#[derive(Clone, Copy, PartialEq)]
enum Look {
    Accent,
    Plain,
    Default,
}

fn win_button(ui: &mut Ui, label: &str, width: f32, kind: Look, enabled: bool, look: &DialogLook) -> Response {
    let (rect, r) = ui.allocate_exact_size(Vec2::new(width, 32.0), if enabled { Sense::click() } else { Sense::hover() });
    if ui.is_rect_visible(rect) {
        let hover = enabled && r.hovered();
        let (fill, text, border, bottom) = match (kind, enabled) {
            (Look::Accent, true) => (if hover { look.accent_hover } else { look.accent }, look.accent_text, Color32::TRANSPARENT, Color32::from_black_alpha(40)),
            (Look::Accent, false) => (look.button_border, ui.visuals().weak_text_color(), Color32::TRANSPARENT, Color32::TRANSPARENT),
            (Look::Default, _) => (if hover { look.button_hover } else { look.button }, ui.visuals().text_color(), look.accent, Color32::TRANSPARENT),
            (Look::Plain, _) => (if hover { look.button_hover } else { look.button }, ui.visuals().text_color(), look.button_border, look.button_bottom),
        };
        let painter = ui.painter();
        let width = if kind == Look::Default { 2.0_f32 } else { 1.0 };
        painter.rect(rect, 4.0, fill, Stroke::new(width, border), StrokeKind::Inside);
        painter.hline(rect.x_range().shrink(3.0), rect.bottom() - 0.5, Stroke::new(1.0_f32, bottom));
        painter.text(rect.center(), Align2::CENTER_CENTER, label, FontId::proportional(14.0), text);
        if r.has_focus() {
            focus_ring(painter, rect, 4.0, ui.visuals().dark_mode);
        }
    }
    r
}

pub fn focus_ring(painter: &egui::Painter, rect: Rect, radius: f32, dark: bool) {
    let (outer, inner) = if dark { (Color32::WHITE, Color32::BLACK) } else { (Color32::BLACK, Color32::WHITE) };
    painter.rect_stroke(rect.expand(3.0), radius + 3.0, Stroke::new(2.0_f32, outer), StrokeKind::Inside);
    painter.rect_stroke(rect.expand(1.0), radius + 1.0, Stroke::new(1.0_f32, inner), StrokeKind::Inside);
}

pub fn switch(ui: &mut Ui, on: &mut bool) -> Response {
    let p = colors(ui);
    let (rect, mut r) = ui.allocate_exact_size(Vec2::new(40.0, 20.0), Sense::click());
    if r.clicked() {
        *on = !*on;
        r.mark_changed();
    }
    if ui.is_rect_visible(rect) {
        let dark = ui.visuals().dark_mode;
        let enabled = ui.is_enabled();
        let line = if dark { Color32::from_gray(0xcf) } else { Color32::from_gray(0x5d) };
        let painter = ui.painter();
        if *on {
            painter.rect_filled(rect, 10.0, p.accent);
        } else {
            painter.rect(rect, 10.0, p.control, Stroke::new(1.0_f32, line), StrokeKind::Inside);
        }
        let size = if enabled && r.hovered() { 7.0 } else { 6.0 };
        let x = if *on { rect.right() - 10.0 } else { rect.left() + 10.0 };
        painter.circle_filled(Pos2::new(x, rect.center().y), size, if *on { p.on_accent } else { line });
        if r.has_focus() {
            focus_ring(painter, rect, 10.0, dark);
        }
    }
    r
}

pub fn switch_labeled(ui: &mut Ui, on: &mut bool) -> Response {
    let p = colors(ui);
    let font = FontId::proportional(13.5);
    let (yes, no) = (crate::lang::t("Ein", "On"), crate::lang::t("Aus", "Off"));
    let w = text_width(ui, yes, &font).max(text_width(ui, no, &font));
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 20.0), Sense::hover());
    let text = if ui.is_enabled() { p.text } else { p.faint };
    ui.painter().text(Pos2::new(rect.right(), rect.center().y), Align2::RIGHT_CENTER, if *on { yes } else { no }, font, text);
    ui.add_space(4.0);
    switch(ui, on)
}

pub fn choice<T: PartialEq + Clone>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) -> bool {
    let font = FontId::proportional(14.0);
    let w = options.iter().map(|(_, l)| text_width(ui, l, &font)).fold(0.0, f32::max) + 36.0;
    let shown = options.iter().find(|(v, _)| v == value).map_or("", |o| o.1);
    let mut changed = false;
    // Sibling Uis share their id, so rows with the same options need the unique one.
    let r = combo(ui.unique_id().with("choice")).width(w.max(120.0)).selected_text(shown).show_ui(ui, |ui| {
        for (v, label) in options {
            if ui.selectable_label(*value == *v, *label).clicked() && *value != *v {
                *value = v.clone();
                changed = true;
            }
        }
    });
    popup_above(ui, &r.response);
    changed
}

thread_local! {
    /// Set while the rows of a [`list_section`] are drawn.
    static IN_LIST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let p = colors(ui);
    egui::Frame::new()
        .fill(p.card)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(8)
        .inner_margin(Margin { left: 16, right: 16, top: 2, bottom: 2 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            IN_LIST.with(|c| c.set(true));
            let r = add(ui);
            IN_LIST.with(|c| c.set(false));
            r
        })
        .inner
}

fn section_head(ui: &mut Ui, title: &str, action: Option<&mut dyn FnMut(&mut Ui)>) {
    let p = colors(ui);
    let top = ui.cursor().top();
    let behind = ui.painter().add(egui::Shape::Noop);
    let head = ui
        .horizontal(|ui| {
            ui.set_min_height(28.0);
            ui.add_space(2.0);
            ui.label(egui::RichText::new(title).size(14.0).family(egui::FontFamily::Name(SEMIBOLD.into())).color(p.text));
            if let Some(action) = action {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| action(ui));
            }
        })
        .response;
    mark_row(ui, &head, title, top, behind);
    ui.add_space(4.0);
}

pub fn section<R>(ui: &mut Ui, title: &str, action: Option<&mut dyn FnMut(&mut Ui)>, add: impl FnOnce(&mut Ui) -> R) -> R {
    section_head(ui, title, action);
    let r = ui
        .vertical(|ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.0;
            add(ui)
        })
        .inner;
    ui.add_space(22.0);
    r
}

pub fn list_section<R>(ui: &mut Ui, title: &str, action: Option<&mut dyn FnMut(&mut Ui)>, add: impl FnOnce(&mut Ui) -> R) -> R {
    section_head(ui, title, action);
    let r = card(ui, add);
    ui.add_space(22.0);
    r
}

/// The setting a search in the settings jumped to, and until when it stays marked.
const MARK: &str = "kit-mark";

pub fn mark(ctx: &egui::Context, title: &str) {
    let until = ctx.input(|i| i.time) + 2.5;
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(MARK), (title.to_string(), until, false)));
}

fn divider(ui: &mut Ui) {
    if IN_LIST.with(|c| c.get()) && ui.min_rect().height() > 0.5 {
        let p = colors(ui);
        let y = ui.cursor().top();
        let x = ui.max_rect().x_range();
        ui.painter().hline((x.min - 16.0)..=(x.max + 16.0), y, Stroke::new(1.0_f32, p.soft));
    }
}

/// `indent` hangs a setting that depends on the one above under its card.
pub fn row(ui: &mut Ui, title: &str, desc: &str, indent: bool, control: impl FnOnce(&mut Ui)) -> Response {
    if IN_LIST.with(|c| c.get()) {
        return row_inner(ui, title, desc, indent, control);
    }
    let p = colors(ui);
    let icon = CARD_ICON.take().filter(|_| !indent);
    if indent {
        // Glued to the card above, sharing its border line.
        ui.add_space(-ui.spacing().item_spacing.y - 1.0);
    }
    let left = match (indent, icon) {
        (true, _) => 32,
        (false, Some(_)) => 52,
        (false, None) => 16,
    };
    let expander = EXPANDER.take().filter(|_| !indent);
    let right = if expander.is_some() { 48 } else { 16 };
    let shown = egui::Frame::new().fill(p.card).stroke(Stroke::new(1.0_f32, p.border)).corner_radius(4).inner_margin(Margin { left, right, top: 3, bottom: 3 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.set_min_height(if desc.is_empty() || indent { 42.0 } else { 58.0 });
        row_inner(ui, title, desc, false, control)
    });
    if let Some(f) = icon {
        let rect = shown.response.rect;
        let at = Rect::from_center_size(Pos2::new(rect.left() + 26.0, rect.center().y), Vec2::splat(20.0));
        let color = if ui.is_enabled() { p.text } else { p.faint };
        paint_fluent(ui, at, f, color);
    }
    if let Some(key) = expander {
        let id = egui::Id::unique(("kit-expander", key));
        let rect = shown.response.rect;
        let at = Rect::from_center_size(Pos2::new(rect.right() - 24.0, rect.center().y), Vec2::splat(28.0));
        let r = ui.interact(at, id.with("arrow"), Sense::click());
        let open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
        if r.clicked() {
            ui.data_mut(|d| d.insert_temp(id, !open));
        }
        if r.hovered() {
            ui.painter().rect_filled(at, 4.0, p.hover);
        }
        let arrow = if open || expanded(ui, key) { Icon::ChevronUp } else { Icon::ChevronDown };
        paint_icon(ui.painter(), Rect::from_center_size(at.center(), Vec2::splat(14.0)), arrow, p.muted);
        if r.has_focus() {
            focus_ring(ui.painter(), at, 4.0, ui.visuals().dark_mode);
        }
    }
    shown.inner
}

thread_local! {
    /// The next card ([`row`]) has settings hung under it: the key of its "open" state.
    static EXPANDER: std::cell::Cell<Option<&'static str>> = const { std::cell::Cell::new(None) };
    static CARD_ICON: std::cell::Cell<Option<Fluent>> = const { std::cell::Cell::new(None) };
}

/// The settings hung under it are hidden at first.
pub fn card_expander(key: &'static str) {
    EXPANDER.set(Some(key));
}

pub fn expanded(ui: &Ui, key: &'static str) -> bool {
    ui.data(|d| d.get_temp::<bool>(egui::Id::unique(("kit-expander", key)))).unwrap_or(false)
}

/// They stay open as if opened by the arrow.
pub fn open_expander(ctx: &egui::Context, key: &str) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(("kit-expander", key)), true));
}

pub fn card_icon(f: Fluent) {
    CARD_ICON.set(Some(f));
}

fn row_title(title: &str, p: &Colors) -> egui::WidgetText {
    egui::RichText::new(title).size(13.5).color(p.text).into()
}

fn row_inner(ui: &mut Ui, title: &str, desc: &str, indent: bool, control: impl FnOnce(&mut Ui)) -> Response {
    divider(ui);
    let p = colors(ui);
    let top = ui.cursor().top();
    let behind = ui.painter().add(egui::Shape::Noop);
    // Its width comes from the last frame.
    let id = ui.scope_id().with(("kit-row", title));
    let measured: Option<f32> = ui.ctx().data(|d| d.get_temp(id));
    let cw = measured.unwrap_or(150.0);
    let full = ui.available_width();
    let lead = if indent { 24.0 } else { 0.0 };
    if full - lead - cw - 16.0 < 170.0 {
        let r = ui
            .horizontal_top(|ui| {
                ui.add_space(lead);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(0.0, 2.0);
                    ui.set_width(full - lead);
                    ui.add_space(11.0);
                    ui.add(egui::Label::new(row_title(title, &p)).wrap());
                    if !desc.is_empty() {
                        ui.add(egui::Label::new(egui::RichText::new(desc).size(12.5).color(p.muted)).wrap());
                    }
                    ui.add_space(6.0);
                    let w = ui
                        .horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                            control(ui);
                        })
                        .response
                        .rect
                        .width();
                    ui.add_space(11.0);
                    if w < full - lead - 186.0 && (w - cw).abs() > 0.5 {
                        ui.ctx().data_mut(|d| d.insert_temp(id, w));
                        ui.ctx().request_discard("row width");
                    }
                });
            })
            .response;
        mark_row(ui, &r, title, top, behind);
        return r;
    }
    let r = ui
        .horizontal_top(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(0.0, 2.0);
            ui.add_space(lead);
            // Until the control is measured, the text takes little room; that frame is discarded.
            let text_w = if measured.is_some() { (full - lead - cw - 16.0).max(80.0) } else { 170.0 };
            let text = ui
                .allocate_ui_with_layout(Vec2::new(text_w, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(text_w);
                    ui.add_space(11.0);
                    ui.add(egui::Label::new(row_title(title, &p)).wrap());
                    if !desc.is_empty() {
                        ui.add(egui::Label::new(egui::RichText::new(desc).size(12.5).color(p.muted)).wrap());
                    }
                    ui.add_space(11.0);
                })
                .response;
            let h = text.rect.height().max(40.0);
            let rest = ui.available_width();
            let w = ui
                .allocate_ui_with_layout(Vec2::new(rest, h), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.set_min_height(h);
                    // Measured the first time with all the room, so a field can take its full width.
                    if measured.is_some() {
                        ui.add_space((rest - cw).max(0.0));
                    }
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        control(ui);
                    })
                    .response
                    .rect
                    .width()
                })
                .inner;
            if measured.is_none() || (w - cw).abs() > 0.5 {
                ui.ctx().data_mut(|d| d.insert_temp(id, w));
                ui.ctx().request_discard("row width");
            }
        })
        .response;
    mark_row(ui, &r, title, top, behind);
    r
}

/// The tint goes into `behind`, reserved before the row, so it stays under its text and control.
fn mark_row(ui: &Ui, r: &Response, title: &str, top: f32, behind: egui::layers::ShapeIdx) {
    let p = colors(ui);
    let marked = ui.ctx().data(|d| d.get_temp::<(String, f64, bool)>(egui::Id::unique(MARK)));
    if let Some((t, until, scrolled)) = marked {
        let now = ui.ctx().input(|i| i.time);
        if t == title && now < until {
            let area = Rect::from_min_max(Pos2::new(r.rect.left() - 16.0, top), Pos2::new(r.rect.right() + 16.0, r.rect.bottom()));
            ui.painter().set(behind, egui::Shape::rect_filled(area, 0.0, p.accent_soft.gamma_multiply(0.7)));
            ui.painter().vline(area.left() + 1.5, area.y_range(), Stroke::new(3.0_f32, p.accent));
            if !scrolled {
                r.scroll_to_me(Some(egui::Align::Center));
                ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique(MARK), (t, until, true)));
            }
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
        }
    }
}

pub fn toggle(ui: &mut Ui, value: &mut bool, title: &str, desc: &str) -> bool {
    let mut changed = false;
    row(ui, title, desc, false, |ui| changed = switch_labeled(ui, value).changed());
    changed
}

pub fn field(ui: &mut Ui, edit: egui::TextEdit) -> Response {
    let p = colors(ui);
    let visual = &ui.visuals().widgets.inactive;
    let frame = egui::Frame::new()
        .fill(ui.visuals().text_edit_bg_color())
        .corner_radius(visual.corner_radius)
        .inner_margin(ui.spacing().button_padding)
        .apply_stroke_and_expansion_without_layout_shift(visual.bg_stroke, visual.expansion);
    let r = ui.scope(|ui| {
        ui.visuals_mut().selection.stroke.color = p.text;
        ui.add(edit.frame(frame))
    }).inner;
    underline(ui, r)
}

pub fn underline(ui: &mut Ui, r: Response) -> Response {
    // egui hands back the field without its inner margin (4 x 2 unless set otherwise).
    let frame = r.rect + Margin::symmetric(4, 2);
    if r.enabled() && ui.is_rect_visible(frame) {
        let p = colors(ui);
        let (w, c) = if r.has_focus() { (2.0, p.accent) } else { (1.0, p.muted) };
        let y = frame.bottom() - w / 2.0;
        ui.painter().line_segment([Pos2::new(frame.left() + 3.0, y), Pos2::new(frame.right() - 3.0, y)], Stroke::new(w, c));
    }
    r
}

pub fn side_row(ui: &mut Ui, icon: impl Into<Glyph>, label: &str, selected: bool, note: Option<(&str, Color32)>) -> Response {
    let icon = icon.into();
    let p = colors(ui);
    let w = ui.available_width();
    let (rect, r) = ui.allocate_exact_size(Vec2::new(w, 32.0), Sense::click());
    let slim = w < SLIM_NAV + 1.0;
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if selected {
            painter.rect(rect, 8.0, p.sel, Stroke::new(1.0_f32, p.border), StrokeKind::Inside);
        } else if r.hovered() {
            painter.rect_filled(rect, 8.0, p.hover);
        }
        let color = if selected { p.text } else { p.muted };
        let x = if slim { rect.center().x } else { rect.left() + 18.0 };
        let at = Rect::from_center_size(Pos2::new(x, rect.center().y), Vec2::splat(16.0));
        match icon {
            Glyph::Line(i) => paint_icon(painter, at, i, color),
            Glyph::Fluent(f) => paint_fluent(ui, at, f, color),
        }
        if slim {
            return r.on_hover_text(label);
        }
        let mut job = egui::text::LayoutJob::simple_singleline(label.to_owned(), FontId::proportional(14.0), color);
        job.wrap = egui::text::TextWrapping::truncate_at_width(w - 44.0);
        let text = painter.layout_job(job);
        painter.galley(Pos2::new(rect.left() + 36.0, rect.center().y - text.size().y / 2.0), text, color);
        if let Some((n, c)) = note {
            painter.text(Pos2::new(rect.right() - 8.0, rect.center().y), Align2::RIGHT_CENTER, n, FontId::proportional(12.0), c);
        }
    }
    r
}

/// Inside its margins.
pub const SLIM_NAV: f32 = 36.0;

pub fn vsep(ui: &mut Ui) {
    let p = colors(ui);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(9.0, 18.0), Sense::hover());
    ui.painter().vline(rect.center().x, rect.y_range(), Stroke::new(1.0_f32, p.border));
}

