use egui::{
    Align, Align2, Button, Color32, CornerRadius, FontId, Frame, Layout, Margin, Pos2, Rect,
    Response, RichText, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use gamma_keeper::i18n::Text;
use gamma_keeper::settings::Language;
use gamma_keeper::types::{GammaRamp, MatchKind};

use crate::theme::FluentTheme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeTone {
    Neutral,
    Accent,
    Success,
    Warning,
    Danger,
}

#[derive(Debug, Clone)]
pub struct BannerMessage {
    pub tone: BadgeTone,
    pub text: String,
}

impl BannerMessage {
    pub fn success(text: impl Into<String>) -> Self {
        Self {
            tone: BadgeTone::Success,
            text: text.into(),
        }
    }

    pub fn warning(text: impl Into<String>) -> Self {
        Self {
            tone: BadgeTone::Warning,
            text: text.into(),
        }
    }

    pub fn error(text: impl Into<String>) -> Self {
        Self {
            tone: BadgeTone::Danger,
            text: text.into(),
        }
    }

    pub fn info(text: impl Into<String>) -> Self {
        Self {
            tone: BadgeTone::Accent,
            text: text.into(),
        }
    }
}

pub fn fluent_card<R>(
    ui: &mut Ui,
    theme: &FluentTheme,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<R> {
    Frame::new()
        .fill(theme.card)
        .stroke(Stroke::new(1.0, theme.stroke))
        .corner_radius(theme.card_rounding())
        .inner_margin(theme.card_margin())
        .show(ui, add_contents)
}

pub fn subtle_panel<R>(
    ui: &mut Ui,
    theme: &FluentTheme,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<R> {
    Frame::new()
        .fill(theme.subtle_fill)
        .stroke(Stroke::new(1.0, theme.stroke))
        .corner_radius(theme.control_rounding())
        .inner_margin(Margin::same(10))
        .show(ui, add_contents)
}

/// Maps a monitor auto-match tier to its Fluent 2 status badge tone.
pub fn match_kind_tone(kind: MatchKind) -> BadgeTone {
    match kind {
        MatchKind::EdidSerial | MatchKind::HardwareId | MatchKind::EdidFingerprint => {
            BadgeTone::Success
        }
        MatchKind::ConnectorPort | MatchKind::FriendlyName => BadgeTone::Accent,
        MatchKind::DisplaySlot => BadgeTone::Warning,
        MatchKind::Unmatched => BadgeTone::Neutral,
    }
}

pub fn status_badge(ui: &mut Ui, label: &str, tone: BadgeTone, theme: &FluentTheme) {
    status_badge_response(ui, label, tone, theme);
}

pub fn status_badge_response(
    ui: &mut Ui,
    label: &str,
    tone: BadgeTone,
    theme: &FluentTheme,
) -> Response {
    let (fg, bg) = tone_colors(tone, theme);
    Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0, fg.gamma_multiply(0.35)))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(8, 2))
        .show(ui, |ui| {
            // Keep short status pills on one line so `horizontal_wrapped` moves the whole pill instead of wrapping mid-badge.
            ui.add(egui::Label::new(RichText::new(label).size(11.5).strong().color(fg)).extend());
        })
        .response
}

pub fn accent_button(ui: &mut Ui, label: &str, enabled: bool, theme: &FluentTheme) -> Response {
    ui.scope(|ui| {
        if enabled {
            let visuals = ui.visuals_mut();
            visuals.widgets.hovered.bg_fill = theme.accent_hover;
            visuals.widgets.hovered.weak_bg_fill = theme.accent_hover;
            visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, theme.accent_hover);
            visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, theme.accent_text);
            visuals.widgets.active.bg_fill = theme.accent_hover;
            visuals.widgets.active.weak_bg_fill = theme.accent_hover;
            visuals.widgets.active.bg_stroke = Stroke::new(1.0, theme.accent_hover);
        }

        let btn = Button::new(
            RichText::new(label)
                .size(13.0)
                .strong()
                .color(if enabled {
                    theme.accent_text
                } else {
                    theme.text_secondary
                }),
        )
        .fill(if enabled {
            theme.accent
        } else {
            theme.subtle_fill
        })
        .stroke(Stroke::new(
            1.0,
            if enabled {
                theme.accent
            } else {
                theme.stroke
            },
        ))
        .corner_radius(theme.control_rounding())
        .min_size(Vec2::new(0.0, 32.0));

        ui.add_enabled(enabled, btn)
    })
    .inner
}

pub fn secondary_button(ui: &mut Ui, label: &str, enabled: bool, theme: &FluentTheme) -> Response {
    let btn = Button::new(RichText::new(label).size(12.5).color(if enabled {
        theme.text_primary
    } else {
        theme.text_secondary
    }))
    .fill(theme.subtle_fill)
    .stroke(Stroke::new(1.0, theme.stroke_strong))
    .corner_radius(theme.control_rounding())
    .min_size(Vec2::new(0.0, 30.0));

    ui.add_enabled(enabled, btn)
}

/// Renders a compact Fluent 2 segmented language switcher (`한국어` / `English`).
/// Returns `Some(new_lang)` when the user selects a different language.
pub fn language_switcher(
    ui: &mut Ui,
    current: Language,
    text: &Text,
    theme: &FluentTheme,
) -> Option<Language> {
    let mut next_lang = None;
    let group_resp = Frame::new()
        .fill(theme.subtle_fill)
        .stroke(Stroke::new(1.0, theme.stroke_strong))
        .corner_radius(theme.control_rounding())
        .inner_margin(Margin::same(2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for lang in Language::ALL {
                    let selected = lang == current;
                    let fill = if selected {
                        theme.accent
                    } else {
                        Color32::TRANSPARENT
                    };
                    let fg = if selected {
                        theme.accent_text
                    } else {
                        theme.text_primary
                    };
                    let label = RichText::new(lang.display_name()).size(12.0).color(fg);
                    let label = if selected { label.strong() } else { label };
                    let btn = Button::new(label)
                        .fill(fill)
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(4))
                        .min_size(Vec2::new(0.0, 24.0));
                    if ui.add(btn).clicked() && !selected {
                        next_lang = Some(lang);
                    }
                }
            });
        })
        .response;

    group_resp.on_hover_text(text.language_tooltip);
    next_lang
}

/// Renders a dismissible Fluent 2 status banner. Returns `true` if dismissed.
pub fn status_banner(
    ui: &mut Ui,
    banner: &BannerMessage,
    text: &Text,
    theme: &FluentTheme,
) -> bool {
    status_banner_response(ui, banner, None, text, theme).inner.0
}

/// Renders a dismissible Fluent 2 status banner with an optional action button.
/// Returns `(dismissed, action_clicked)`.
pub fn action_status_banner(
    ui: &mut Ui,
    banner: &BannerMessage,
    action_label: Option<&str>,
    text: &Text,
    theme: &FluentTheme,
) -> (bool, bool) {
    status_banner_response(ui, banner, action_label, text, theme).inner
}

fn status_banner_response(
    ui: &mut Ui,
    banner: &BannerMessage,
    action_label: Option<&str>,
    text: &Text,
    theme: &FluentTheme,
) -> egui::InnerResponse<(bool, bool)> {
    let (fg, bg) = tone_colors(banner.tone, theme);

    Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0, fg.gamma_multiply(0.45)))
        .corner_radius(theme.control_rounding())
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let mut dismissed = false;
            let mut action_clicked = false;

            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                if ui
                    .add(
                        Button::new(
                            RichText::new(text.banner_dismiss)
                                .size(11.5)
                                .color(theme.text_secondary),
                        )
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::NONE),
                    )
                    .clicked()
                {
                    dismissed = true;
                }

                if let Some(label) = action_label {
                    if ui
                        .add(
                            Button::new(
                                RichText::new(label)
                                    .size(11.5)
                                    .strong()
                                    .color(theme.text_primary),
                            )
                            .fill(theme.card)
                            .stroke(Stroke::new(1.0, theme.stroke_strong))
                            .corner_radius(theme.control_rounding())
                            .min_size(Vec2::new(0.0, 24.0)),
                        )
                        .clicked()
                    {
                        action_clicked = true;
                    }
                }

                ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
                    let prefix = match banner.tone {
                        BadgeTone::Success => text.banner_prefix_success,
                        BadgeTone::Warning => text.banner_prefix_warning,
                        BadgeTone::Danger => text.banner_prefix_danger,
                        BadgeTone::Accent | BadgeTone::Neutral => text.banner_prefix_info,
                    };
                    ui.label(RichText::new(prefix).size(12.5).strong().color(fg));
                    ui.add(
                        egui::Label::new(
                            RichText::new(&banner.text)
                                .size(12.5)
                                .color(theme.text_primary),
                        )
                        .wrap(),
                    );
                });
            });

            (dismissed, action_clicked)
        })
}

/// Draws a 256-entry RGB gamma LUT curve graph.
///
/// - When `overlay_ramp` is `Some`, `overlay_ramp` is drawn as solid R/G/B curves (target/preview)
///   and `current_ramp` (if `Some`) is drawn underneath as dashed semi-transparent curves ("before").
/// - When `overlay_ramp` is `None`, `current_ramp` is drawn as solid R/G/B curves.
pub fn draw_gamma_curve(
    ui: &mut Ui,
    height: f32,
    current_ramp: Option<&GammaRamp>,
    overlay_ramp: Option<&GammaRamp>,
    text: &Text,
    theme: &FluentTheme,
) {
    let width = ui.available_width().clamp(110.0, (height * 1.25).max(120.0));
    let desired_size = Vec2::new(width, height);
    let (rect, response) = ui.allocate_exact_size(desired_size, Sense::hover());

    if !ui.is_rect_visible(rect) {
        return;
    }

    let painter = ui.painter_at(rect);
    let rounding = CornerRadius::same(6);

    // Background and 1px Fluent border
    painter.rect_filled(rect, rounding, theme.subtle_fill);
    painter.rect_stroke(rect, rounding, Stroke::new(1.0, theme.stroke), StrokeKind::Inside);

    let plot_rect = rect.shrink(7.0);
    if plot_rect.width() <= 8.0 || plot_rect.height() <= 8.0 {
        return;
    }

    // 4x4 subtle grid
    for step in 1..4 {
        let t = step as f32 / 4.0;
        let x = egui::lerp(plot_rect.left()..=plot_rect.right(), t);
        let y = egui::lerp(plot_rect.bottom()..=plot_rect.top(), t);
        painter.line_segment(
            [Pos2::new(x, plot_rect.top()), Pos2::new(x, plot_rect.bottom())],
            Stroke::new(1.0, theme.grid_line),
        );
        painter.line_segment(
            [Pos2::new(plot_rect.left(), y), Pos2::new(plot_rect.right(), y)],
            Stroke::new(1.0, theme.grid_line),
        );
    }

    // Diagonal 1.0 linear reference line (dashed)
    draw_dashed_segment(
        &painter,
        Pos2::new(plot_rect.left(), plot_rect.bottom()),
        Pos2::new(plot_rect.right(), plot_rect.top()),
        Stroke::new(1.0, theme.linear_ref),
        4.0,
        4.0,
    );

    match (current_ramp, overlay_ramp) {
        (Some(curr), Some(target)) => {
            draw_ramp_channels(&painter, plot_rect, curr, theme, true);
            draw_ramp_channels(&painter, plot_rect, target, theme, false);
        }
        (Some(curr), None) => {
            draw_ramp_channels(&painter, plot_rect, curr, theme, false);
        }
        (None, Some(target)) => {
            draw_ramp_channels(&painter, plot_rect, target, theme, false);
        }
        (None, None) => {
            painter.text(
                plot_rect.center(),
                Align2::CENTER_CENTER,
                text.curve_no_lut,
                FontId::proportional(11.5),
                theme.text_secondary,
            );
        }
    }

    if response.hovered() {
        response.on_hover_text(if overlay_ramp.is_some() && current_ramp.is_some() {
            text.curve_tooltip_comparison
        } else {
            text.curve_tooltip_single
        });
    }
}

fn draw_ramp_channels(
    painter: &egui::Painter,
    plot_rect: Rect,
    ramp: &GammaRamp,
    theme: &FluentTheme,
    dashed: bool,
) {
    let channels: [(&[u16], Color32); 3] = [
        (&ramp.red, theme.curve_red),
        (&ramp.green, theme.curve_green),
        (&ramp.blue, theme.curve_blue),
    ];

    let alpha = if dashed { 0.48 } else { 0.95 };
    let width = if dashed { 1.25 } else { 1.75 };

    for (values, base_color) in channels {
        if values.len() != 256 {
            continue;
        }
        let color = base_color.gamma_multiply(alpha);
        let stroke = Stroke::new(width, color);

        // Sample every 2nd index (plus 255) for smooth, lightweight rendering.
        let mut points: Vec<Pos2> = Vec::with_capacity(130);
        for i in (0..256).step_by(2) {
            points.push(lut_point(plot_rect, i, values[i]));
        }
        points.push(lut_point(plot_rect, 255, values[255]));

        if dashed {
            for idx in (0..points.len().saturating_sub(1)).step_by(2) {
                painter.line_segment([points[idx], points[idx + 1]], stroke);
            }
        } else {
            painter.add(egui::Shape::line(points, stroke));
        }
    }
}

fn lut_point(plot_rect: Rect, index: usize, value: u16) -> Pos2 {
    let nx = index as f32 / 255.0;
    let ny = value as f32 / 65535.0;
    Pos2::new(
        egui::lerp(plot_rect.left()..=plot_rect.right(), nx),
        egui::lerp(plot_rect.bottom()..=plot_rect.top(), ny),
    )
}

fn draw_dashed_segment(
    painter: &egui::Painter,
    start: Pos2,
    end: Pos2,
    stroke: Stroke,
    dash_len: f32,
    gap_len: f32,
) {
    let delta = end - start;
    let total = delta.length();
    if total <= 0.5 {
        return;
    }
    let dir = delta / total;
    let mut dist = 0.0;
    while dist < total {
        let seg_end = (dist + dash_len).min(total);
        painter.line_segment([start + dir * dist, start + dir * seg_end], stroke);
        dist += dash_len + gap_len;
    }
}

fn tone_colors(tone: BadgeTone, theme: &FluentTheme) -> (Color32, Color32) {
    match tone {
        BadgeTone::Neutral => (theme.text_secondary, theme.subtle_fill),
        BadgeTone::Accent => (theme.accent_fg, theme.info_bg),
        BadgeTone::Success => (theme.success, theme.success_bg),
        BadgeTone::Warning => (theme.warning, theme.warning_bg),
        BadgeTone::Danger => (theme.danger, theme.danger_bg),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{CentralPanel, Context, Panel, RawInput};
    use gamma_keeper::i18n;

    fn render_banner_in_app_layout(message: &str) -> (Rect, f32) {
        let ctx = Context::default();
        let theme = FluentTheme::light();
        let text = i18n::text(Language::En);
        let banner = BannerMessage::success(message);

        let raw_input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1040.0, 700.0))),
            ..Default::default()
        };

        let mut banner_rect = Rect::NOTHING;
        let mut remaining_height = 0.0;

        let mut output = ctx.run_ui(raw_input, |ui| {
            Panel::top("header_bar")
                .frame(Frame::new().inner_margin(Margin::symmetric(20, 14)))
                .show(ui, |ui| {
                    ui.label("Header");
                });

            CentralPanel::default()
                .frame(Frame::new().inner_margin(Margin::same(18)))
                .show(ui, |ui| {
                    let resp = status_banner_response(ui, &banner, None, text, &theme);
                    banner_rect = resp.response.rect;
                    ui.add_space(12.0);
                    remaining_height = ui.available_height();
                });
        });
        output.textures_delta.clear();

        (banner_rect, remaining_height)
    }

    #[test]
    fn status_banner_has_compact_height_for_short_and_multiword_messages() {
        let (short_rect, short_remaining) =
            render_banner_in_app_layout("Saved profile with 2 monitor(s).");
        assert!(
            short_rect.height() > 16.0 && short_rect.height() < 80.0,
            "expected compact short banner height (< 80px), got {}",
            short_rect.height()
        );
        assert!(
            short_rect.width() > 900.0,
            "expected banner to span panel width, got {}",
            short_rect.width()
        );
        assert!(
            short_remaining > 500.0,
            "expected main content area below banner to retain height, got {}",
            short_remaining
        );

        let (multi_rect, multi_remaining) = render_banner_in_app_layout(
            "Saved gamma profile for 2 monitor(s) to C:\\Users\\Example\\Documents\\GammaKeeper\\gamma-profile-20261130-032015.json without modifying other displays.",
        );
        assert!(
            multi_rect.height() > 16.0 && multi_rect.height() < 80.0,
            "expected compact multi-word banner height (< 80px), got {}",
            multi_rect.height()
        );
        assert!(
            multi_rect.height() >= short_rect.height(),
            "expected multi-word banner ({}) to be at least as tall as short banner ({})",
            multi_rect.height(),
            short_rect.height()
        );
        assert!(
            multi_remaining > 500.0,
            "expected main content area below multi-word banner to retain height, got {}",
            multi_remaining
        );
    }

    #[test]
    fn match_kind_tone_maps_all_tiers_cleanly() {
        assert_eq!(match_kind_tone(MatchKind::EdidSerial), BadgeTone::Success);
        assert_eq!(match_kind_tone(MatchKind::HardwareId), BadgeTone::Success);
        assert_eq!(
            match_kind_tone(MatchKind::EdidFingerprint),
            BadgeTone::Success
        );
        assert_eq!(match_kind_tone(MatchKind::ConnectorPort), BadgeTone::Accent);
        assert_eq!(match_kind_tone(MatchKind::FriendlyName), BadgeTone::Accent);
        assert_eq!(match_kind_tone(MatchKind::DisplaySlot), BadgeTone::Warning);
        assert_eq!(match_kind_tone(MatchKind::Unmatched), BadgeTone::Neutral);
    }

    #[test]
    fn action_status_banner_renders_compactly_with_action_button() {
        let ctx = Context::default();
        let theme = FluentTheme::dark();
        let text = i18n::text(Language::En);
        let banner = BannerMessage::warning(text.wcs_cal_mgmt_disabled_banner);

        let raw_input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(860.0, 580.0))),
            ..Default::default()
        };

        let mut banner_rect = Rect::NOTHING;
        let mut output = ctx.run_ui(raw_input, |ui| {
            CentralPanel::default()
                .frame(Frame::new().inner_margin(Margin::same(18)))
                .show(ui, |ui| {
                    let resp = status_banner_response(
                        ui,
                        &banner,
                        Some(text.btn_enable_wcs_cal_mgmt),
                        text,
                        &theme,
                    );
                    banner_rect = resp.response.rect;
                });
        });
        output.textures_delta.clear();

        assert!(
            banner_rect.height() > 20.0 && banner_rect.height() < 100.0,
            "expected compact action banner height (< 100px), got {}",
            banner_rect.height()
        );
        assert!(banner_rect.width() > 750.0);
    }
}
