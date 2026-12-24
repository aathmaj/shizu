//! Centralized spacing, radius, color palettes, and explicit font loading.

use std::sync::Arc;

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Stroke, Visuals};

use crate::config::ThemeMode;

/// Base 4px layout grid unit (4 / 8 / 12 rhythm).
pub const BASE_GRID: f32 = 4.0;
pub const SPACING_SM: f32 = 4.0;
pub const SPACING_MD: f32 = 8.0;
#[allow(dead_code)]
pub const SPACING_LG: f32 = 12.0;
/// 4px corner rounding on sidebar chrome controls.
pub const CHROME_RADIUS: f32 = 4.0;
/// 0px sharp corners on the inner webview viewport.
pub const VIEWPORT_RADIUS: f32 = 0.0;

pub const SIDEBAR_EXPANDED_WIDTH: f32 = 248.0;
pub const SIDEBAR_COLLAPSED_WIDTH: f32 = 54.0;
pub const SIDEBAR_PADDING: f32 = 8.0;

pub const NAV_ROW_HEIGHT: f32 = 28.0;
pub const URL_PILL_HEIGHT: f32 = 32.0;
pub const ESSENTIAL_HEIGHT: f32 = 36.0;
pub const TAB_ROW_HEIGHT: f32 = 30.0;
pub const UTILITY_ROW_HEIGHT: f32 = 36.0;

/// 100% opaque flat color palette for a given `ThemeMode`.
#[derive(Copy, Clone, Debug)]
pub struct Palette {
    pub is_dark: bool,
    pub sidebar_bg: Color32,
    pub viewport_bg: Color32,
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
    /// Returns the opaque flat palette for `mode`.
    #[must_use]
    pub const fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::PureBlack => Self {
                is_dark: true,
                sidebar_bg: Color32::from_rgb(0x00, 0x00, 0x00),
                viewport_bg: Color32::from_rgb(0x08, 0x08, 0x08),
                surface_elevated: Color32::from_rgb(0x0D, 0x0D, 0x0D),
                surface_hover: Color32::from_rgb(0x1A, 0x1A, 0x1A),
                surface_active: Color32::from_rgb(0x24, 0x24, 0x24),
                border: Color32::from_rgb(0x1F, 0x1F, 0x1F),
                border_contrast: Color32::from_rgb(0x33, 0x33, 0x33),
                text_primary: Color32::from_rgb(0xF2, 0xF2, 0xF2),
                text_secondary: Color32::from_rgb(0x9E, 0x9E, 0x9E),
                text_discarded: Color32::from_rgb(0x66, 0x66, 0x66),
                accent: Color32::from_rgb(0x5E, 0x9B, 0xFF),
                danger: Color32::from_rgb(0xFF, 0x5C, 0x5C),
            },
            ThemeMode::Dark => Self {
                is_dark: true,
                sidebar_bg: Color32::from_rgb(0x16, 0x16, 0x18),
                viewport_bg: Color32::from_rgb(0x1B, 0x1B, 0x1F),
                surface_elevated: Color32::from_rgb(0x1E, 0x1E, 0x21),
                surface_hover: Color32::from_rgb(0x26, 0x26, 0x2A),
                surface_active: Color32::from_rgb(0x30, 0x30, 0x36),
                border: Color32::from_rgb(0x2A, 0x2A, 0x2E),
                border_contrast: Color32::from_rgb(0x40, 0x40, 0x47),
                text_primary: Color32::from_rgb(0xF0, 0xF0, 0xF2),
                text_secondary: Color32::from_rgb(0x9B, 0x9B, 0xA3),
                text_discarded: Color32::from_rgb(0x68, 0x68, 0x70),
                accent: Color32::from_rgb(0x5E, 0x9B, 0xFF),
                danger: Color32::from_rgb(0xFF, 0x5C, 0x5C),
            },
            ThemeMode::Light => Self {
                is_dark: false,
                sidebar_bg: Color32::from_rgb(0xF5, 0xF5, 0xF7),
                viewport_bg: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                surface_elevated: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                surface_hover: Color32::from_rgb(0xEA, 0xEA, 0xEF),
                surface_active: Color32::from_rgb(0xE0, 0xE0, 0xE6),
                border: Color32::from_rgb(0xDC, 0xDC, 0xE2),
                border_contrast: Color32::from_rgb(0xC4, 0xC4, 0xCC),
                text_primary: Color32::from_rgb(0x18, 0x18, 0x1B),
                text_secondary: Color32::from_rgb(0x62, 0x62, 0x6B),
                text_discarded: Color32::from_rgb(0x8E, 0x8E, 0x98),
                accent: Color32::from_rgb(0x25, 0x63, 0xEB),
                danger: Color32::from_rgb(0xDC, 0x26, 0x26),
            },
        }
    }
}

/// Applies flat, zero-animation `egui` visuals for `mode`.
pub fn apply_theme(ctx: &egui::Context, mode: ThemeMode) {
    let p = Palette::for_mode(mode);
    let mut visuals = if p.is_dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };

    let radius = CornerRadius::same(CHROME_RADIUS as u8);
    visuals.window_corner_radius = radius;
    visuals.menu_corner_radius = radius;
    visuals.window_fill = p.sidebar_bg;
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
        style.animation_time = 0.10;
        style.spacing.item_spacing = egui::vec2(BASE_GRID, BASE_GRID);
    });
}

/// Linearly interpolates between two opaque `Color32` values (`t` clamped to `0.0..=1.0`).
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

/// Loads explicit UI/mono fonts with `default_fonts` disabled.
///
/// Designed so bundled Inter/Geist + JetBrains Mono bytes can be passed directly
/// via `load_font_bytes`, with a safe system font fallback on Linux/Windows.
pub fn load_fonts(ctx: &egui::Context) {
    let sans_bytes = read_first_existing(&[
        // Drop-in bundled font hook (future assets/fonts/)
        "assets/fonts/Inter-Regular.ttf",
        "assets/fonts/Geist-Regular.ttf",
        // Clean system sans-serif fonts (Inter, Cantarell, Noto Sans, Liberation Sans)
        "/usr/share/fonts/inter/InterVariable.ttf",
        "/usr/share/fonts/cantarell/Cantarell-VF.otf",
        "/usr/share/fonts/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/liberation/LiberationSans-Regular.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        // Windows fallbacks
        "C:\\Windows\\Fonts\\segoeui.ttf",
        "C:\\Windows\\Fonts\\arial.ttf",
    ]);

    let mono_bytes = read_first_existing(&[
        "assets/fonts/JetBrainsMono-Regular.ttf",
        "/usr/share/fonts/TTF/DejaVuSansMono.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
        "/usr/share/fonts/liberation/LiberationMono-Regular.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf",
        "C:\\Windows\\Fonts\\consola.ttf",
    ]);

    load_font_bytes(ctx, sans_bytes, mono_bytes);
}

/// Registers explicit sans, mono, and Phosphor icon fonts with `egui`.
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

    // Register Phosphor regular icons as proportional fallback + named family.
    egui_phosphor::add_to_fonts(&mut defs, egui_phosphor::Variant::Regular);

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

fn read_first_existing(paths: &[&str]) -> Option<Vec<u8>> {
    paths.iter().find_map(|p| std::fs::read(p).ok())
}
