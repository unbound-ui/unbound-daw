use unbound_ui::theme::ThemeKind;
use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::contrast::{audit_theme_tokens, contrast_ratio};
use crate::views::studio_theme::palette::{Rgba8, StudioThemePalette};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[must_use]
pub fn blend_rgba8(a: Rgba8, b: Rgba8, t: f32) -> Rgba8 {
    let clamped = if t.is_finite() {
        t.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let inv = 1.0 - clamped;
    let mix = |c0: u8, c1: u8| -> u8 {
        (f32::from(c0) * inv + f32::from(c1) * clamped)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Rgba8::new(mix(a.r, b.r), mix(a.g, b.g), mix(a.b, b.b), mix(a.a, b.a))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopEditorThemeBridge {
    pub theme_id: DawThemeId,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub recess_bg: Rgba8,
    pub wave_bg: Rgba8,
    pub wave_grid: Rgba8,
    pub wave_zero_line: Rgba8,
    pub overview_bar_fill: Rgba8,
    pub overview_bar_peak: Rgba8,
    pub loop_outside_shade: Rgba8,
    pub loop_region_fill: Rgba8,
    pub loop_region_border: Rgba8,
    pub crossfade_band_fill: Rgba8,
    pub seam_pre_curve: Rgba8,
    pub seam_post_curve: Rgba8,
    pub seam_blended_curve: Rgba8,
    pub seam_center_line: Rgba8,
    pub env_curve_stroke: Rgba8,
    pub env_node_fill: Rgba8,
    pub control_bg: Rgba8,
    pub control_active_bg: Rgba8,
    pub control_border: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub divider: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_on_accent: Rgba8,
    pub accent_primary: Rgba8,
    pub status_ok: Rgba8,
    pub status_warn: Rgba8,
    pub status_error: Rgba8,
    pub progress_track_bg: Rgba8,
    pub progress_fill: Rgba8,
}

impl LoopEditorThemeBridge {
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
        let wave_bg = palette.surface.sunken;
        let wave_grid = blend_rgba8(wave_bg, tokens.border.subtle, 0.55);
        let wave_zero_line = blend_rgba8(wave_bg, tokens.border.strong, 0.65);

        let overview_bar_peak = tokens.accent.primary;
        let overview_bar_fill = overview_bar_peak.with_alpha(140);
        let loop_outside_shade = tokens.surface.canvas.with_alpha(96);
        let loop_region_fill = tokens.accent.primary.with_alpha(38);
        let crossfade_band_fill = tokens.status.warning.with_alpha(44);

        let seam_pre_curve = tokens.accent.primary;
        let seam_post_curve = tokens.status.warning;
        let seam_blended_curve = tokens.status.success;
        let seam_center_line = tokens.timeline.playhead;

        let env_curve_stroke = tokens.accent.primary;
        let env_node_fill = tokens.status.warning;
        let control_bg = blend_rgba8(tokens.surface.card, tokens.surface.overlay, 0.45);
        let progress_track_bg = tokens.acoustic_meter.track_bg;
        let progress_fill = tokens.accent.primary;

        Self {
            theme_id: tokens.id,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            recess_bg: palette.surface.sunken,
            wave_bg,
            wave_grid,
            wave_zero_line,
            overview_bar_fill,
            overview_bar_peak,
            loop_outside_shade,
            loop_region_fill,
            loop_region_border: tokens.accent.primary,
            crossfade_band_fill,
            seam_pre_curve,
            seam_post_curve,
            seam_blended_curve,
            seam_center_line,
            env_curve_stroke,
            env_node_fill,
            control_bg,
            control_active_bg: tokens.accent.primary,
            control_border: tokens.border.control_border,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            divider: tokens.border.divider,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_on_accent: tokens.text.on_accent,
            accent_primary: tokens.accent.primary,
            status_ok: tokens.status.success,
            status_warn: tokens.status.warning,
            status_error: tokens.status.error,
            progress_track_bg,
            progress_fill,
        }
    }

    #[must_use]
    pub const fn draw(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoopEditorThemeContrastAudit {
    pub theme_id: DawThemeId,
    pub ssot_passed: bool,
    pub text_on_panel_ratio: f64,
    pub text_on_card_ratio: f64,
    pub secondary_on_card_ratio: f64,
    pub pre_curve_on_wave_ratio: f64,
    pub post_curve_on_wave_ratio: f64,
    pub blended_curve_on_wave_ratio: f64,
    pub text_on_accent_ratio: f64,
    pub control_border_ratio: f64,
    pub all_passed: bool,
}

#[must_use]
pub fn audit_loop_editor_theme_contrast(theme_id: DawThemeId) -> LoopEditorThemeContrastAudit {
    let tokens = StudioThemeTokens::for_theme(theme_id);
    let ssot_report = audit_theme_tokens(tokens);
    let bridge = LoopEditorThemeBridge::from_tokens(tokens);

    let min_body = theme_id.min_body_contrast_ratio();
    let min_ui = theme_id.min_ui_contrast_ratio();

    let text_on_panel_ratio = contrast_ratio(bridge.text_primary, bridge.panel_bg);
    let text_on_card_ratio = contrast_ratio(bridge.text_primary, bridge.card_bg);
    let secondary_on_card_ratio = contrast_ratio(bridge.text_secondary, bridge.card_bg);
    let pre_curve_on_wave_ratio = contrast_ratio(bridge.seam_pre_curve, bridge.wave_bg);
    let post_curve_on_wave_ratio = contrast_ratio(bridge.seam_post_curve, bridge.wave_bg);
    let blended_curve_on_wave_ratio = contrast_ratio(bridge.seam_blended_curve, bridge.wave_bg);
    let text_on_accent_ratio = contrast_ratio(bridge.text_on_accent, bridge.control_active_bg);
    let control_border_ratio = contrast_ratio(bridge.control_border, bridge.card_bg);

    let all_passed = ssot_report.all_passed()
        && text_on_panel_ratio >= min_body
        && text_on_card_ratio >= min_body
        && secondary_on_card_ratio >= min_ui
        && pre_curve_on_wave_ratio >= min_ui
        && post_curve_on_wave_ratio >= min_ui
        && blended_curve_on_wave_ratio >= min_ui
        && text_on_accent_ratio >= min_body
        && control_border_ratio >= min_ui;

    LoopEditorThemeContrastAudit {
        theme_id,
        ssot_passed: ssot_report.all_passed(),
        text_on_panel_ratio,
        text_on_card_ratio,
        secondary_on_card_ratio,
        pre_curve_on_wave_ratio,
        post_curve_on_wave_ratio,
        blended_curve_on_wave_ratio,
        text_on_accent_ratio,
        control_border_ratio,
        all_passed,
    }
}
