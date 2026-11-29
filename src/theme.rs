use std::sync::Arc;

use egui::{Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, Margin, Stroke, Visuals};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Light,
    Dark,
}

impl Default for ThemeMode {
    fn default() -> Self {
        Self::Light
    }
}

#[derive(Debug, Clone)]
pub struct FluentTheme {
    pub mode: ThemeMode,
    pub canvas: Color32,
    pub card: Color32,
    pub subtle_fill: Color32,
    pub hover_fill: Color32,
    pub stroke: Color32,
    pub stroke_strong: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_fg: Color32,
    pub accent_text: Color32,
    pub success: Color32,
    pub success_bg: Color32,
    pub warning: Color32,
    pub warning_bg: Color32,
    pub danger: Color32,
    pub danger_bg: Color32,
    pub info_bg: Color32,
    pub curve_red: Color32,
    pub curve_green: Color32,
    pub curve_blue: Color32,
    pub grid_line: Color32,
    pub linear_ref: Color32,
}

impl FluentTheme {
    pub fn from_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Light => Self::light(),
            ThemeMode::Dark => Self::dark(),
        }
    }

    pub fn light() -> Self {
        Self {
            mode: ThemeMode::Light,
            canvas: Color32::from_rgb(0xF3, 0xF3, 0xF3),
            card: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            subtle_fill: Color32::from_rgb(0xF9, 0xF9, 0xF9),
            hover_fill: Color32::from_rgb(0xEE, 0xEE, 0xEE),
            stroke: Color32::from_rgb(0xE5, 0xE5, 0xE5),
            stroke_strong: Color32::from_rgb(0xD0, 0xD0, 0xD0),
            text_primary: Color32::from_rgb(0x1A, 0x1A, 0x1A),
            text_secondary: Color32::from_rgb(0x5C, 0x5C, 0x5C),
            accent: Color32::from_rgb(0x00, 0x67, 0xC0),
            accent_hover: Color32::from_rgb(0x00, 0x5A, 0x9E),
            accent_fg: Color32::from_rgb(0x00, 0x67, 0xC0),
            accent_text: Color32::WHITE,
            success: Color32::from_rgb(0x0F, 0x7B, 0x0F),
            success_bg: Color32::from_rgb(0xDF, 0xF6, 0xDD),
            warning: Color32::from_rgb(0x9D, 0x5D, 0x00),
            warning_bg: Color32::from_rgb(0xFF, 0xF4, 0xCE),
            danger: Color32::from_rgb(0xC4, 0x2B, 0x1C),
            danger_bg: Color32::from_rgb(0xFD, 0xE7, 0xE9),
            info_bg: Color32::from_rgb(0xE8, 0xF2, 0xFC),
            curve_red: Color32::from_rgb(0xD1, 0x34, 0x38),
            curve_green: Color32::from_rgb(0x10, 0x7C, 0x10),
            curve_blue: Color32::from_rgb(0x00, 0x78, 0xD4),
            grid_line: Color32::from_rgba_unmultiplied(0x00, 0x00, 0x00, 0x18),
            linear_ref: Color32::from_rgba_unmultiplied(0x5C, 0x5C, 0x5C, 0x70),
        }
    }

    pub fn dark() -> Self {
        Self {
            mode: ThemeMode::Dark,
            canvas: Color32::from_rgb(0x20, 0x20, 0x20),
            card: Color32::from_rgb(0x2B, 0x2B, 0x2B),
            subtle_fill: Color32::from_rgb(0x32, 0x32, 0x32),
            hover_fill: Color32::from_rgb(0x3A, 0x3A, 0x3A),
            stroke: Color32::from_rgb(0x3D, 0x3D, 0x3D),
            stroke_strong: Color32::from_rgb(0x52, 0x52, 0x52),
            text_primary: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            text_secondary: Color32::from_rgb(0xB8, 0xB8, 0xB8),
            accent: Color32::from_rgb(0x00, 0x78, 0xD4),
            accent_hover: Color32::from_rgb(0x1A, 0x86, 0xD8),
            accent_fg: Color32::from_rgb(0x4C, 0xC2, 0xFF),
            accent_text: Color32::WHITE,
            success: Color32::from_rgb(0x6C, 0xCB, 0x5F),
            success_bg: Color32::from_rgb(0x21, 0x38, 0x24),
            warning: Color32::from_rgb(0xFC, 0xE1, 0x00),
            warning_bg: Color32::from_rgb(0x43, 0x35, 0x19),
            danger: Color32::from_rgb(0xFF, 0x99, 0xA4),
            danger_bg: Color32::from_rgb(0x44, 0x27, 0x26),
            info_bg: Color32::from_rgb(0x1E, 0x34, 0x48),
            curve_red: Color32::from_rgb(0xF1, 0x70, 0x7A),
            curve_green: Color32::from_rgb(0x57, 0xC8, 0x64),
            curve_blue: Color32::from_rgb(0x4C, 0xC2, 0xFF),
            grid_line: Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0x1A),
            linear_ref: Color32::from_rgba_unmultiplied(0xB8, 0xB8, 0xB8, 0x70),
        }
    }

    pub fn card_rounding(&self) -> CornerRadius {
        CornerRadius::same(8)
    }

    pub fn control_rounding(&self) -> CornerRadius {
        CornerRadius::same(6)
    }

    pub fn card_margin(&self) -> Margin {
        Margin::same(14)
    }
}

/// Loads Windows Segoe UI and Malgun Gothic fonts into egui for crisp Korean + Latin rendering.
pub fn configure_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();

    let mut loaded_names = Vec::new();
    let candidates = [
        ("segoe_ui", r"C:\Windows\Fonts\segoeui.ttf"),
        ("malgun_gothic", r"C:\Windows\Fonts\malgun.ttf"),
    ];

    for (name, path) in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert(name.to_owned(), Arc::new(FontData::from_owned(bytes)));
            loaded_names.push(name.to_owned());
        }
    }

    if !loaded_names.is_empty() {
        if let Some(family) = fonts.families.get_mut(&FontFamily::Proportional) {
            for (idx, name) in loaded_names.iter().enumerate() {
                family.insert(idx, name.clone());
            }
        }
        if let Some(family) = fonts.families.get_mut(&FontFamily::Monospace) {
            // Append Malgun Gothic as fallback so Korean labels inside monospace widgets still render.
            for name in &loaded_names {
                if name == "malgun_gothic" {
                    family.push(name.clone());
                }
            }
        }
    }

    ctx.set_fonts(fonts);
}

/// Applies Fluent 2 Light or Dark visuals and spacing to the egui Context.
pub fn apply_theme(ctx: &Context, theme: &FluentTheme) {
    let mut visuals = match theme.mode {
        ThemeMode::Light => Visuals::light(),
        ThemeMode::Dark => Visuals::dark(),
    };

    visuals.panel_fill = theme.canvas;
    visuals.window_fill = theme.card;
    visuals.extreme_bg_color = theme.subtle_fill;
    visuals.faint_bg_color = theme.subtle_fill;
    visuals.override_text_color = Some(theme.text_primary);
    visuals.window_stroke = Stroke::new(1.0, theme.stroke);
    visuals.window_corner_radius = theme.card_rounding();

    let control_radius = theme.control_rounding();
    visuals.widgets.noninteractive.bg_fill = theme.card;
    visuals.widgets.noninteractive.weak_bg_fill = theme.subtle_fill;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, theme.stroke);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, theme.text_primary);
    visuals.widgets.noninteractive.corner_radius = control_radius;

    visuals.widgets.inactive.bg_fill = theme.card;
    visuals.widgets.inactive.weak_bg_fill = theme.subtle_fill;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, theme.stroke_strong);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, theme.text_primary);
    visuals.widgets.inactive.corner_radius = control_radius;

    visuals.widgets.hovered.bg_fill = theme.hover_fill;
    visuals.widgets.hovered.weak_bg_fill = theme.hover_fill;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, theme.accent);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.5, theme.text_primary);
    visuals.widgets.hovered.corner_radius = control_radius;

    visuals.widgets.active.bg_fill = theme.hover_fill;
    visuals.widgets.active.weak_bg_fill = theme.hover_fill;
    visuals.widgets.active.bg_stroke = Stroke::new(1.5, theme.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.5, theme.text_primary);
    visuals.widgets.active.corner_radius = control_radius;

    visuals.selection.bg_fill = theme.accent;
    visuals.selection.stroke = Stroke::new(1.0, theme.accent_text);

    ctx.set_theme(match theme.mode {
        ThemeMode::Light => egui::Theme::Light,
        ThemeMode::Dark => egui::Theme::Dark,
    });

    let target_theme = match theme.mode {
        ThemeMode::Light => egui::Theme::Light,
        ThemeMode::Dark => egui::Theme::Dark,
    };

    ctx.style_mut_of(target_theme, |style| {
        style.visuals = visuals;
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.button_padding = egui::vec2(12.0, 6.0);
        style.spacing.interact_size.y = 28.0;
    });
}
