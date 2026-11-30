//! Look & feel: light/dark palettes in the spirit of Windows 11, following the
//! desktop's color scheme, plus the system UI font.

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Stroke, TextStyle};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThemeChoice {
    System,
    Light,
    Dark,
}

impl ThemeChoice {
    pub fn label(self) -> &'static str {
        match self {
            ThemeChoice::System => tr!("Same as the system"),
            ThemeChoice::Light => tr!("Light"),
            ThemeChoice::Dark => tr!("Dark"),
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            ThemeChoice::System => "system",
            ThemeChoice::Light => "light",
            ThemeChoice::Dark => "dark",
        }
    }
    pub fn from_key(k: &str) -> Self {
        match k {
            "light" => ThemeChoice::Light,
            "dark" => ThemeChoice::Dark,
            _ => ThemeChoice::System,
        }
    }
}

/// Every color the UI uses. Nothing else in the app hard-codes a background.
pub struct Palette {
    pub accent: Color32,
    pub sel_bg: Color32,
    pub window: Color32,
    pub content: Color32,
    pub sidebar: Color32,
    pub card: Color32,
    pub border: Color32,
    pub header_band: Color32,
    pub text_muted: Color32,
    pub ok: Color32,
    pub warn: Color32,
    pub error: Color32,
    pub critical: Color32,
    pub info: Color32,
    pub banner_bg: Color32,
    pub banner_border: Color32,
    pub error_bg: Color32,
    pub error_border: Color32,
    pub unallocated: Color32,
    pub part_primary: Color32,
    pub part_special: Color32,
    pub usage_bg: Color32,
}

pub const LIGHT: Palette = Palette {
    accent: Color32::from_rgb(0, 95, 184),
    sel_bg: Color32::from_rgb(204, 228, 247),
    window: Color32::from_rgb(243, 243, 243),
    content: Color32::from_rgb(255, 255, 255),
    sidebar: Color32::from_rgb(249, 249, 249),
    card: Color32::from_rgb(251, 251, 251),
    border: Color32::from_rgb(218, 218, 218),
    header_band: Color32::from_rgb(238, 244, 251),
    text_muted: Color32::from_rgb(96, 96, 96),
    ok: Color32::from_rgb(15, 123, 15),
    warn: Color32::from_rgb(196, 126, 0),
    error: Color32::from_rgb(196, 43, 28),
    critical: Color32::from_rgb(150, 0, 0),
    info: Color32::from_rgb(0, 95, 184),
    banner_bg: Color32::from_rgb(255, 244, 206),
    banner_border: Color32::from_rgb(230, 200, 120),
    error_bg: Color32::from_rgb(253, 231, 233),
    error_border: Color32::from_rgb(220, 120, 110),
    unallocated: Color32::from_rgb(20, 20, 20),
    part_primary: Color32::from_rgb(0, 95, 184),
    part_special: Color32::from_rgb(122, 64, 170),
    usage_bg: Color32::from_rgb(225, 225, 225),
};

pub const DARK: Palette = Palette {
    accent: Color32::from_rgb(96, 205, 255),
    sel_bg: Color32::from_rgb(45, 72, 99),
    window: Color32::from_rgb(32, 32, 32),
    content: Color32::from_rgb(39, 39, 39),
    sidebar: Color32::from_rgb(32, 32, 32),
    card: Color32::from_rgb(45, 45, 45),
    border: Color32::from_rgb(64, 64, 64),
    header_band: Color32::from_rgb(44, 48, 54),
    text_muted: Color32::from_rgb(170, 170, 170),
    ok: Color32::from_rgb(108, 203, 95),
    warn: Color32::from_rgb(252, 225, 0),
    error: Color32::from_rgb(255, 120, 110),
    critical: Color32::from_rgb(255, 90, 90),
    info: Color32::from_rgb(96, 205, 255),
    banner_bg: Color32::from_rgb(67, 53, 25),
    banner_border: Color32::from_rgb(120, 95, 40),
    error_bg: Color32::from_rgb(68, 39, 38),
    error_border: Color32::from_rgb(130, 60, 55),
    unallocated: Color32::from_rgb(10, 10, 10),
    part_primary: Color32::from_rgb(76, 160, 230),
    part_special: Color32::from_rgb(170, 120, 220),
    usage_bg: Color32::from_rgb(70, 70, 70),
};

pub fn palette(dark: bool) -> &'static Palette {
    if dark { &DARK } else { &LIGHT }
}

pub fn pal(ui: &egui::Ui) -> &'static Palette {
    palette(ui.visuals().dark_mode)
}

fn visuals(dark: bool) -> egui::Visuals {
    let p = palette(dark);
    let mut v = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    v.selection.bg_fill = p.sel_bg;
    v.selection.stroke = Stroke::new(1.0, if dark { Color32::WHITE } else { Color32::BLACK });
    v.panel_fill = p.window;
    v.window_fill = p.content;
    v.extreme_bg_color = p.content;
    v.faint_bg_color = if dark {
        Color32::from_rgb(44, 44, 44)
    } else {
        Color32::from_rgb(247, 249, 251)
    };
    v.code_bg_color = p.card;
    v.hyperlink_color = p.accent;
    v.warn_fg_color = p.warn;
    v.error_fg_color = p.error;
    v.window_stroke = Stroke::new(1.0, p.border);
    v.window_corner_radius = CornerRadius::same(8);
    v.menu_corner_radius = CornerRadius::same(6);
    let r = CornerRadius::same(4);
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = r;
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    // Text boxes must stand out from the dialog they sit in.
    v.text_edit_bg_color = Some(if dark {
        Color32::from_rgb(28, 28, 28)
    } else {
        Color32::WHITE
    });
    if dark {
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, Color32::from_rgb(72, 72, 72));
        v.widgets.inactive.weak_bg_fill = Color32::from_rgb(55, 55, 55);
        v.widgets.inactive.bg_fill = Color32::from_rgb(55, 55, 55);
        v.widgets.hovered.weak_bg_fill = Color32::from_rgb(66, 66, 66);
    } else {
        v.widgets.inactive.weak_bg_fill = Color32::from_rgb(253, 253, 253);
        v.widgets.inactive.bg_fill = Color32::from_rgb(253, 253, 253);
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border);
        v.widgets.hovered.weak_bg_fill = Color32::from_rgb(240, 244, 249);
    }
    v
}

pub fn setup(ctx: &egui::Context) {
    ctx.set_visuals_of(egui::Theme::Light, visuals(false));
    ctx.set_visuals_of(egui::Theme::Dark, visuals(true));
    ctx.all_styles_mut(|s| {
        // Plain labels must not swallow clicks meant for table rows.
        s.interaction.selectable_labels = false;
        s.spacing.item_spacing = egui::vec2(8.0, 5.0);
        s.spacing.button_padding = egui::vec2(8.0, 3.0);
        s.spacing.menu_margin = egui::Margin::same(6);
        use FontFamily::{Monospace, Proportional};
        s.text_styles = [
            (TextStyle::Small, egui::FontId::new(11.0, Proportional)),
            (TextStyle::Body, egui::FontId::new(13.5, Proportional)),
            (TextStyle::Button, egui::FontId::new(13.5, Proportional)),
            // Used by egui for window titles: keep it close to a desktop title bar.
            (TextStyle::Heading, egui::FontId::new(15.0, Proportional)),
            (TextStyle::Monospace, egui::FontId::new(12.5, Monospace)),
        ]
        .into();
    });
    install_system_font(ctx);
}

/// Uses the desktop's UI font (Noto Sans, Cantarell, Ubuntu, …) so WinPan looks native;
/// egui's bundled fonts stay as fallback for symbols and emoji.
fn install_system_font(ctx: &egui::Context) {
    let mut candidates: Vec<String> = Vec::new();
    for pattern in ["sans-serif:style=Regular", "Noto Sans", "DejaVu Sans"] {
        if let Ok(out) = crate::util::run("fc-match", &["-f", "%{file}", pattern]) {
            candidates.push(out.trim().to_string());
        }
    }
    let Some((_path, bytes)) = candidates.into_iter().find_map(|p| {
        let lower = p.to_lowercase();
        if !(lower.ends_with(".ttf") || lower.ends_with(".otf")) {
            return None;
        }
        let bytes = std::fs::read(&p).ok()?;
        (bytes.len() < 12 * 1024 * 1024).then_some((p, bytes))
    }) else {
        return;
    };
    let mut fonts = FontDefinitions::default();
    fonts
        .font_data
        .insert("system-ui".into(), Arc::new(FontData::from_owned(bytes)));
    if let Some(list) = fonts.families.get_mut(&FontFamily::Proportional) {
        list.insert(0, "system-ui".into());
    }
    ctx.set_fonts(fonts);
}

/// Asks the desktop whether it prefers dark mode.
/// Order: XDG settings portal (GNOME, KDE, Cinnamon, …), gsettings, KDE config, GTK_THEME.
/// Watches the desktop color scheme from a background thread. The window is redrawn only
/// when the scheme actually changes, so an idle window never repaints (some drivers show a
/// visible flash on every repaint, especially through XWayland).
pub struct SchemeWatch(std::sync::Arc<std::sync::atomic::AtomicU8>);

impl SchemeWatch {
    pub fn start(ctx: egui::Context) -> Self {
        use std::sync::atomic::Ordering;
        let v = std::sync::Arc::new(std::sync::atomic::AtomicU8::new(0));
        let w = v.clone();
        std::thread::spawn(move || {
            loop {
                // A failed or undecided check keeps the last known scheme.
                if let Some(dark) = detect_system_dark() {
                    let code = if dark { 1 } else { 2 };
                    if w.swap(code, Ordering::Relaxed) != code {
                        ctx.request_repaint();
                    }
                }
                std::thread::sleep(std::time::Duration::from_secs(3));
            }
        });
        Self(v)
    }

    /// `Some(true)` for dark, `None` until the first answer.
    pub fn dark(&self) -> Option<bool> {
        match self.0.load(std::sync::atomic::Ordering::Relaxed) {
            1 => Some(true),
            2 => Some(false),
            _ => None,
        }
    }
}

pub fn detect_system_dark() -> Option<bool> {
    if let Some(v) = portal_color_scheme() {
        return Some(v);
    }
    if let Ok(v) = crate::util::run(
        "gsettings",
        &["get", "org.gnome.desktop.interface", "color-scheme"],
    ) {
        if v.contains("prefer-dark") {
            return Some(true);
        }
        if v.contains("prefer-light") {
            return Some(false);
        }
    }
    if let Ok(v) = crate::util::run(
        "gsettings",
        &["get", "org.gnome.desktop.interface", "gtk-theme"],
    ) && v.to_lowercase().contains("dark")
    {
        return Some(true);
    }
    if let Some(home) = std::env::var_os("HOME") {
        let kde = std::path::Path::new(&home).join(".config/kdeglobals");
        if let Ok(text) = std::fs::read_to_string(kde)
            && let Some(line) = text.lines().find(|l| l.starts_with("ColorScheme="))
        {
            return Some(line.to_lowercase().contains("dark"));
        }
    }
    std::env::var("GTK_THEME")
        .ok()
        .map(|t| t.to_lowercase().contains("dark"))
}

fn portal_color_scheme() -> Option<bool> {
    zbus::block_on(async {
        let conn = zbus::Connection::session().await.ok()?;
        let reply = conn
            .call_method(
                Some("org.freedesktop.portal.Desktop"),
                "/org/freedesktop/portal/desktop",
                Some("org.freedesktop.portal.Settings"),
                "ReadOne",
                &("org.freedesktop.appearance", "color-scheme"),
            )
            .await
            .ok()?;
        let v: zbus::OwnedVariant = reply.body().deserialize().ok()?;
        let n: u32 = u32::try_from(&*v).ok()?;
        // 0 = no preference, 1 = dark, 2 = light
        match n {
            1 => Some(true),
            2 => Some(false),
            _ => None,
        }
    })
}

/// Window icon: a small monitor with a gear, drawn in code.
pub fn app_icon() -> egui::IconData {
    let s = 64usize;
    let mut rgba = vec![0u8; s * s * 4];
    let mut put = |x: usize, y: usize, c: [u8; 4]| {
        if x < s && y < s {
            let i = (y * s + x) * 4;
            rgba[i..i + 4].copy_from_slice(&c);
        }
    };
    let frame = [40, 44, 52, 255];
    let screen_top = [0, 120, 215, 255];
    let screen_bot = [0, 80, 160, 255];
    for y in 6..46 {
        for x in 4..60 {
            let border = !(9..=42).contains(&y) || !(7..=56).contains(&x);
            let c = if border {
                frame
            } else {
                let t = (y - 9) as f32 / 33.0;
                let mix = |a: u8, b: u8| (a as f32 * (1.0 - t) + b as f32 * t) as u8;
                [
                    mix(screen_top[0], screen_bot[0]),
                    mix(screen_top[1], screen_bot[1]),
                    mix(screen_top[2], screen_bot[2]),
                    255,
                ]
            };
            put(x, y, c);
        }
    }
    for y in 46..54 {
        for x in 28..36 {
            put(x, y, frame);
        }
    }
    for y in 54..58 {
        for x in 18..46 {
            put(x, y, frame);
        }
    }
    // gear: ring + teeth
    let (cx, cy) = (32.0f32, 26.0f32);
    for y in 10..42 {
        for x in 10..54 {
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            let r = (dx * dx + dy * dy).sqrt();
            let a = dy.atan2(dx);
            let tooth = (a * 8.0).cos() > 0.3;
            let outer = if tooth { 13.0 } else { 10.5 };
            if r <= outer && r >= 5.0 {
                put(x, y, [255, 255, 255, 255]);
            }
        }
    }
    egui::IconData {
        rgba,
        width: s as u32,
        height: s as u32,
    }
}
