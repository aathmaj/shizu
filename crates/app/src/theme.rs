//! Centralized spacing, radius, translucent palettes, and Departure Mono font loading.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use egui::{pos2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Painter, Rect, Stroke, Visuals};

use crate::config::{AccentPreset, ThemeMode};

/// Base 4px layout grid unit.
pub const BASE_GRID: f32 = 4.0;
/// 4px uniform gap between Essentials tiles and tab rows.
pub const SPACING_ITEM: f32 = 4.0;
/// 8px uniform vertical gap between major sidebar sections.
pub const SPACING_SECTION: f32 = 8.0;
/// 4px corner rounding on every chrome element.
pub const CHROME_RADIUS: u8 = 4;
/// 0px sharp corners on the inner webview viewport.
pub const VIEWPORT_RADIUS: u8 = 0;

pub const SIDEBAR_EXPANDED_WIDTH: f32 = 248.0;
pub const SIDEBAR_COLLAPSED_WIDTH: f32 = 54.0;
pub const SIDEBAR_PADDING: f32 = 8.0;

pub const NAV_ROW_HEIGHT: f32 = 28.0;
pub const URL_PILL_HEIGHT: f32 = 32.0;
pub const ESSENTIAL_HEIGHT: f32 = 36.0;
pub const TAB_ROW_HEIGHT: f32 = 30.0;
pub const UTILITY_ROW_HEIGHT: f32 = 36.0;

/// Color palette for a given `ThemeMode` (translucent ~75% alpha dark chrome for compositor blur).
#[derive(Copy, Clone, Debug)]
pub struct Palette {
    pub is_dark: bool,
    /// Premultiplied RGBA clear color for the `wgpu` swapchain backbuffer.
    pub clear_rgba: [f32; 4],
    pub sidebar_bg: Color32,
    pub viewport_bg: Color32,
    pub popover_bg: Color32,
    pub surface_elevated: Color32,
    pub surface_hover: Color32,
    pub surface_active: Color32,
    pub border: Color32,
    pub border_contrast: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_discarded: Color32,
    pub accent: Color32,
    pub danger: Color32,
}

impl Palette {
    /// Returns the palette for `mode` and `accent`.
    #[must_use]
    pub fn for_mode(mode: ThemeMode, accent_preset: AccentPreset) -> Self {
        let accent = match (mode, accent_preset) {
            (_, AccentPreset::EvaAmber) => Color32::from_rgb(0xFF, 0x9A, 0x1F),
            (ThemeMode::Light, AccentPreset::Default) => Color32::from_rgb(0x25, 0x63, 0xEB),
            (_, AccentPreset::Default) => Color32::from_rgb(0x5E, 0x9B, 0xFF),
        };
        match mode {
            ThemeMode::PureBlack => Self {
                is_dark: true,
                clear_rgba: [0.0, 0.0, 0.0, 0.72],
                sidebar_bg: Color32::TRANSPARENT,
                viewport_bg: Color32::TRANSPARENT,
                popover_bg: Color32::from_rgba_unmultiplied(0x0A, 0x0A, 0x0A, 228),
                surface_elevated: Color32::from_rgba_unmultiplied(0x12, 0x12, 0x12, 190),
                surface_hover: Color32::from_rgba_unmultiplied(0x22, 0x22, 0x22, 195),
                surface_active: Color32::from_rgba_unmultiplied(0x2E, 0x2E, 0x2E, 210),
                border: Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 24),
                border_contrast: Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 52),
                text_primary: Color32::from_rgb(0xF2, 0xF2, 0xF2),
                text_secondary: Color32::from_rgb(0xA6, 0xA6, 0xA6),
                text_discarded: Color32::from_rgb(0x6E, 0x6E, 0x6E),
                accent,
                danger: Color32::from_rgb(0xFF, 0x5C, 0x5C),
            },
            ThemeMode::Dark => Self {
                is_dark: true,
                clear_rgba: [
                    (14.0 / 255.0) * 0.76,
                    (14.0 / 255.0) * 0.76,
                    (16.0 / 255.0) * 0.76,
                    0.76,
                ],
                sidebar_bg: Color32::TRANSPARENT,
                viewport_bg: Color32::TRANSPARENT,
                popover_bg: Color32::from_rgba_unmultiplied(0x18, 0x18, 0x1C, 228),
                surface_elevated: Color32::from_rgba_unmultiplied(0x22, 0x22, 0x27, 190),
                surface_hover: Color32::from_rgba_unmultiplied(0x2E, 0x2E, 0x35, 195),
                surface_active: Color32::from_rgba_unmultiplied(0x3A, 0x3A, 0x42, 210),
                border: Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 28),
                border_contrast: Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 56),
                text_primary: Color32::from_rgb(0xF0, 0xF0, 0xF2),
                text_secondary: Color32::from_rgb(0xA2, 0xA2, 0xAC),
                text_discarded: Color32::from_rgb(0x6C, 0x6C, 0x76),
                accent,
                danger: Color32::from_rgb(0xFF, 0x5C, 0x5C),
            },
            ThemeMode::Light => Self {
                is_dark: false,
                clear_rgba: [245.0 / 255.0, 245.0 / 255.0, 247.0 / 255.0, 1.0],
                sidebar_bg: Color32::from_rgb(0xF5, 0xF5, 0xF7),
                viewport_bg: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                popover_bg: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                surface_elevated: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                surface_hover: Color32::from_rgb(0xEA, 0xEA, 0xEF),
                surface_active: Color32::from_rgb(0xE0, 0xE0, 0xE6),
                border: Color32::from_rgb(0xDC, 0xDC, 0xE2),
                border_contrast: Color32::from_rgb(0xC4, 0xC4, 0xCC),
                text_primary: Color32::from_rgb(0x18, 0x18, 0x1B),
                text_secondary: Color32::from_rgb(0x62, 0x62, 0x6B),
                text_discarded: Color32::from_rgb(0x8E, 0x8E, 0x98),
                accent,
                danger: Color32::from_rgb(0xDC, 0x26, 0x26),
            },
        }
    }
}

/// Applies `egui` visuals for `mode` and `accent` with 90ms finite transitions.
pub fn apply_theme(ctx: &egui::Context, mode: ThemeMode, accent: AccentPreset) {
    let p = Palette::for_mode(mode, accent);
    let mut visuals = if p.is_dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };

    let radius = CornerRadius::same(CHROME_RADIUS);
    visuals.window_corner_radius = radius;
    visuals.menu_corner_radius = radius;
    visuals.window_fill = p.popover_bg;
    visuals.panel_fill = p.sidebar_bg;
    visuals.extreme_bg_color = p.surface_elevated;
    visuals.faint_bg_color = p.surface_hover;
    visuals.window_stroke = Stroke::new(1.0, p.border);
    visuals.override_text_color = Some(p.text_primary);

    visuals.widgets.noninteractive.bg_fill = p.sidebar_bg;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text_secondary);
    visuals.widgets.noninteractive.corner_radius = radius;

    visuals.widgets.inactive.bg_fill = Color32::TRANSPARENT;
    visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    visuals.widgets.inactive.bg_stroke = Stroke::NONE;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text_primary);
    visuals.widgets.inactive.corner_radius = radius;

    visuals.widgets.hovered.bg_fill = p.surface_hover;
    visuals.widgets.hovered.weak_bg_fill = p.surface_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, p.border);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text_primary);
    visuals.widgets.hovered.corner_radius = radius;

    visuals.widgets.active.bg_fill = p.surface_active;
    visuals.widgets.active.weak_bg_fill = p.surface_active;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, p.border_contrast);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, p.text_primary);
    visuals.widgets.active.corner_radius = radius;

    visuals.selection.bg_fill = p.surface_active;
    visuals.selection.stroke = Stroke::new(1.0, p.accent);

    let egui_theme = if p.is_dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    };
    ctx.set_theme(egui_theme);
    ctx.style_mut_of(egui_theme, |style| {
        style.visuals = visuals;
        style.animation_time = 0.09;
        style.spacing.item_spacing = egui::vec2(BASE_GRID, BASE_GRID);
    });
}

/// Cubic ease-out (`0.0..=1.0` -> `0.0..=1.0`).
#[must_use]
pub fn ease_out_cubic(t: f32) -> f32 {
    let inv = 1.0 - t.clamp(0.0, 1.0);
    1.0 - inv * inv * inv
}

/// Paints crisp 1px EVA-UI tactical corner ticks on a rect.
pub fn paint_corner_ticks(painter: &Painter, rect: Rect, len: f32, color: Color32) {
    let s = Stroke::new(1.0, color);
    let l = rect.left().round();
    let r = rect.right().round();
    let t = rect.top().round();
    let b = rect.bottom().round();
    painter.line_segment([pos2(l, t + len), pos2(l, t)], s);
    painter.line_segment([pos2(l, t), pos2(l + len, t)], s);
    painter.line_segment([pos2(r - len, t), pos2(r, t)], s);
    painter.line_segment([pos2(r, t), pos2(r, t + len)], s);
    painter.line_segment([pos2(l, b - len), pos2(l, b)], s);
    painter.line_segment([pos2(l, b), pos2(l + len, b)], s);
    painter.line_segment([pos2(r - len, b), pos2(r, b)], s);
    painter.line_segment([pos2(r, b - len), pos2(r, b)], s);
}

/// Linearly interpolates between two `Color32` values (`t` clamped to `0.0..=1.0`).
#[must_use]
pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let inv = 1.0 - t;
    Color32::from_rgba_unmultiplied(
        (a.r() as f32 * inv + b.r() as f32 * t).round() as u8,
        (a.g() as f32 * inv + b.g() as f32 * t).round() as u8,
        (a.b() as f32 * inv + b.b() as f32 * t).round() as u8,
        (a.a() as f32 * inv + b.a() as f32 * t).round() as u8,
    )
}

/// Loads `Departure Mono Nerd Font` / `Departure Mono` as the primary UI & mono font,
/// with clean system sans/mono fallbacks if not installed on the host.
pub fn load_fonts(ctx: &egui::Context) {
    let departure_bytes = find_departure_mono_bytes();

    let fallback_sans = read_first_existing(&[
        "crates/app/assets/fonts/Inter-Regular.ttf",
        "assets/fonts/Inter-Regular.ttf",
        "/usr/share/fonts/inter/InterVariable.ttf",
        "/usr/share/fonts/cantarell/Cantarell-VF.otf",
        "/usr/share/fonts/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/liberation/LiberationSans-Regular.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "C:\\Windows\\Fonts\\segoeui.ttf",
        "C:\\Windows\\Fonts\\arial.ttf",
    ]);

    let fallback_mono = read_first_existing(&[
        "crates/app/assets/fonts/JetBrainsMono-Regular.ttf",
        "assets/fonts/JetBrainsMono-Regular.ttf",
        "/usr/share/fonts/TTF/DejaVuSansMono.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
        "/usr/share/fonts/liberation/LiberationMono-Regular.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf",
        "C:\\Windows\\Fonts\\consola.ttf",
    ]);

    let primary_sans = departure_bytes.clone().or(fallback_sans);
    let primary_mono = departure_bytes.or(fallback_mono);

    load_font_bytes(ctx, primary_sans, primary_mono);
}

/// Registers explicit sans and mono font byte slices with `egui` (`default_fonts` off).
pub fn load_font_bytes(
    ctx: &egui::Context,
    sans: Option<Vec<u8>>,
    mono: Option<Vec<u8>>,
) {
    let mut defs = FontDefinitions::empty();

    if let Some(bytes) = sans {
        defs.font_data
            .insert("ui_sans".to_owned(), Arc::new(FontData::from_owned(bytes)));
        defs.families
            .entry(FontFamily::Proportional)
            .or_default()
            .push("ui_sans".to_owned());
    }

    if let Some(bytes) = mono {
        defs.font_data
            .insert("ui_mono".to_owned(), Arc::new(FontData::from_owned(bytes)));
        defs.families
            .entry(FontFamily::Monospace)
            .or_default()
            .push("ui_mono".to_owned());
    } else if defs.font_data.contains_key("ui_sans") {
        defs.families
            .entry(FontFamily::Monospace)
            .or_default()
            .push("ui_sans".to_owned());
    }

    ctx.set_fonts(defs);
}

fn find_departure_mono_bytes() -> Option<Vec<u8>> {
    let mut search_roots = vec![
        PathBuf::from("crates/app/assets/fonts"),
        PathBuf::from("assets/fonts"),
        PathBuf::from("/usr/share/fonts"),
        PathBuf::from("C:\\Windows\\Fonts"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        search_roots.insert(2, PathBuf::from(home).join(".local/share/fonts"));
    }
    if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") {
        search_roots.push(PathBuf::from(local_app_data).join("Microsoft/Windows/Fonts"));
    }

    // Prefer Nerd Font variant first, then standard DepartureMono Regular.
    for prefer_nerd in [true, false] {
        for root in &search_roots {
            if let Some(path) = find_font_recursive(root, 3, prefer_nerd) {
                if let Ok(bytes) = std::fs::read(path) {
                    return Some(bytes);
                }
            }
        }
    }
    None
}

fn find_font_recursive(dir: &Path, depth: u8, prefer_nerd: bool) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if depth > 0 {
                if let Some(found) = find_font_recursive(&path, depth - 1, prefer_nerd) {
                    return Some(found);
                }
            }
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let lower = name.to_ascii_lowercase();
        let is_font = lower.ends_with(".otf") || lower.ends_with(".ttf");
        if !is_font || !lower.contains("departuremono") {
            continue;
        }
        if prefer_nerd && !lower.contains("nerd") {
            continue;
        }
        return Some(path);
    }
    None
}

fn read_first_existing(paths: &[&str]) -> Option<Vec<u8>> {
    paths.iter().find_map(|p| std::fs::read(p).ok())
}
