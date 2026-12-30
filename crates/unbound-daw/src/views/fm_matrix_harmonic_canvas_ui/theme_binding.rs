use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens, tokens_for};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FmCanvasColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub overlay_bg: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub control_border: Rgba8,
    pub focus_ring: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_disabled: Rgba8,
    pub text_on_accent: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub selection_fill: Rgba8,
    pub selection_border: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub status_danger: Rgba8,
    pub meter_track_bg: Rgba8,
    pub meter_segment_off: Rgba8,
    pub meter_green: Rgba8,
    pub meter_yellow: Rgba8,
    pub meter_red: Rgba8,
    pub matrix_pos_fill: Rgba8,
    pub matrix_neg_fill: Rgba8,
    pub matrix_feedback_accent: Rgba8,
    pub carrier_accent: Rgba8,
    pub harmonic_bar_fill: Rgba8,
    pub harmonic_live_fill: Rgba8,
    pub formant_curve_stroke: Rgba8,
    pub prism_indicator: Rgba8,
    pub lissajous_trace: Rgba8,
    pub lissajous_head: Rgba8,
    pub operator_accents: [Rgba8; 8],
}

impl FmCanvasColors {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            overlay_bg: tokens.surface.overlay,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            control_border: tokens.border.control_border,
            focus_ring: tokens.border.focus_ring,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_disabled: tokens.text.disabled,
            text_on_accent: tokens.text.on_accent,
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            selection_fill: tokens.accent.selection_fill,
            selection_border: tokens.accent.selection_border,
            status_success: tokens.status.success,
            status_warning: tokens.status.warning,
            status_danger: tokens.status.error,
            meter_track_bg: tokens.acoustic_meter.track_bg,
            meter_segment_off: tokens.acoustic_meter.segment_off,
            meter_green: tokens.acoustic_meter.green,
            meter_yellow: tokens.acoustic_meter.yellow,
            meter_red: tokens.acoustic_meter.red,
            matrix_pos_fill: tokens.accent.primary,
            matrix_neg_fill: tokens.status.warning,
            matrix_feedback_accent: tokens.status.error,
            carrier_accent: tokens.status.success,
            harmonic_bar_fill: tokens.accent.primary,
            harmonic_live_fill: tokens.status.success,
            formant_curve_stroke: tokens.status.warning,
            prism_indicator: tokens.tracks[3].accent_bar,
            lissajous_trace: tokens.status.success,
            lissajous_head: tokens.accent.primary,
            operator_accents: [
                tokens.tracks[0].accent_bar,
                tokens.tracks[1].accent_bar,
                tokens.tracks[2].accent_bar,
                tokens.tracks[3].accent_bar,
                tokens.tracks[4].accent_bar,
                tokens.tracks[5].accent_bar,
                tokens.tracks[6].accent_bar,
                tokens.tracks[7].accent_bar,
            ],
        }
    }

    #[must_use]
    pub const fn for_theme(theme_id: DawThemeId) -> Self {
        Self::from_tokens(tokens_for(theme_id))
    }

    #[must_use]
    pub const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }

    #[must_use]
    pub const fn draw2d_alpha(color: Rgba8, alpha: u8) -> Draw2dColor {
        color.with_alpha(alpha).to_draw2d()
    }

    #[must_use]
    pub fn best_readable_text_on(&self, bg: Rgba8) -> Rgba8 {
        let candidates = [self.text_on_accent, self.text_primary, self.canvas_bg];
        let mut best = self.text_primary;
        let mut best_ratio = contrast_ratio(best, bg);
        for candidate in candidates {
            let ratio = contrast_ratio(candidate, bg);
            if ratio > best_ratio {
                best = candidate;
                best_ratio = ratio;
            }
        }
        best
    }
}
