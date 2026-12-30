use unbound_ui::theme::ThemeKind;
use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::contrast::{audit_theme_tokens, contrast_ratio};
use crate::views::studio_theme::palette::{Rgba8, StudioThemePalette};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[must_use]
pub fn blend_rgba8(a: Rgba8, b: Rgba8, t: f32) -> Rgba8 {
    let clamped = t.clamp(0.0, 1.0);
    let inv = 1.0 - clamped;
    let mix = |c0: u8, c1: u8| -> u8 {
        (f32::from(c0) * inv + f32::from(c1) * clamped)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Rgba8::new(mix(a.r, b.r), mix(a.g, b.g), mix(a.b, b.b), mix(a.a, b.a))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderPerfThemeBridge {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub recess_bg: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub control_border: Rgba8,
    pub divider: Rgba8,
    pub focus_ring: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_disabled: Rgba8,
    pub text_on_accent: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub chart_bg: Rgba8,
    pub chart_grid: Rgba8,
    pub chart_line_primary: Rgba8,
    pub chart_area_fill: Rgba8,
    pub chart_target_ok: Rgba8,
    pub chart_target_warn: Rgba8,
    pub bar_track_bg: Rgba8,
    pub bar_timeline: Rgba8,
    pub bar_piano_roll: Rgba8,
    pub bar_automation: Rgba8,
    pub bar_meters: Rgba8,
    pub bar_dynamic: Rgba8,
    pub status_ok: Rgba8,
    pub status_warn: Rgba8,
    pub status_error: Rgba8,
    pub badge_bg: Rgba8,
}

impl RenderPerfThemeBridge {
    #[must_use]
    pub fn from_theme_id(theme_id: DawThemeId) -> Self {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        Self::from_tokens(tokens)
    }

    #[must_use]
    pub fn from_theme_kind(kind: ThemeKind) -> Self {
        Self::from_theme_id(DawThemeId::from_theme_kind(kind))
    }

    #[must_use]
    pub fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        let palette: StudioThemePalette = tokens.to_studio_palette();
        let chart_bg = match tokens.id {
            DawThemeId::HighContrast => tokens.surface.canvas,
            DawThemeId::Light => blend_rgba8(tokens.surface.card, palette.surface.sunken, 0.35),
            DawThemeId::Dark | DawThemeId::WarmAnalog => tokens.lcd.background,
        };
        let chart_grid = blend_rgba8(chart_bg, tokens.border.strong, 0.42);
        let chart_line_primary = match tokens.id {
            DawThemeId::HighContrast => tokens.accent.primary,
            DawThemeId::Light => tokens.accent.primary,
            DawThemeId::Dark | DawThemeId::WarmAnalog => tokens.lcd.primary_digits,
        };
        let chart_area_fill = chart_line_primary.with_alpha(match tokens.id {
            DawThemeId::HighContrast => 48,
            DawThemeId::Light => 44,
            DawThemeId::Dark | DawThemeId::WarmAnalog => 52,
        });
        let bar_track_bg = tokens.acoustic_meter.track_bg;
        let badge_bg = blend_rgba8(tokens.surface.card, tokens.surface.overlay, 0.5);

        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            recess_bg: palette.surface.sunken,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            control_border: tokens.border.control_border,
            divider: tokens.border.divider,
            focus_ring: tokens.border.focus_ring,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_disabled: tokens.text.disabled,
            text_on_accent: tokens.text.on_accent,
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            chart_bg,
            chart_grid,
            chart_line_primary,
            chart_area_fill,
            chart_target_ok: tokens.status.success,
            chart_target_warn: tokens.status.warning,
            bar_track_bg,
            bar_timeline: tokens.tracks[0].fill,
            bar_piano_roll: tokens.tracks[2].fill,
            bar_automation: tokens.tracks[4].fill,
            bar_meters: tokens.tracks[6].fill,
            bar_dynamic: tokens.accent.primary,
            status_ok: tokens.status.success,
            status_warn: tokens.status.warning,
            status_error: tokens.status.error,
            badge_bg,
        }
    }

    #[must_use]
    pub const fn draw(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderPerfThemeContrastAudit {
    pub theme_id: DawThemeId,
    pub ssot_passed: bool,
    pub text_on_panel_ratio: f64,
    pub text_on_card_ratio: f64,
    pub secondary_on_card_ratio: f64,
    pub chart_line_on_bg_ratio: f64,
    pub control_border_ratio: f64,
    pub all_passed: bool,
}

#[must_use]
pub fn audit_render_perf_theme_contrast(theme_id: DawThemeId) -> RenderPerfThemeContrastAudit {
    let tokens = StudioThemeTokens::for_theme(theme_id);
    let ssot_report = audit_theme_tokens(tokens);
    let bridge = RenderPerfThemeBridge::from_tokens(tokens);

    let min_body = theme_id.min_body_contrast_ratio();
    let min_ui = theme_id.min_ui_contrast_ratio();

    let text_on_panel_ratio = contrast_ratio(bridge.text_primary, bridge.panel_bg);
    let text_on_card_ratio = contrast_ratio(bridge.text_primary, bridge.card_bg);
    let secondary_on_card_ratio = contrast_ratio(bridge.text_secondary, bridge.card_bg);
    let chart_line_on_bg_ratio = contrast_ratio(bridge.chart_line_primary, bridge.chart_bg);
    let control_border_ratio = contrast_ratio(bridge.control_border, bridge.card_bg);

    let all_passed = ssot_report.all_passed()
        && text_on_panel_ratio >= min_body
        && text_on_card_ratio >= min_body
        && secondary_on_card_ratio >= min_ui
        && chart_line_on_bg_ratio >= min_ui
        && control_border_ratio >= min_ui;

    RenderPerfThemeContrastAudit {
        theme_id,
        ssot_passed: ssot_report.all_passed(),
        text_on_panel_ratio,
        text_on_card_ratio,
        secondary_on_card_ratio,
        chart_line_on_bg_ratio,
        control_border_ratio,
        all_passed,
    }
}
