use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens, tokens_for};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExciterCanvasColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub overlay_bg: Rgba8,
    pub plot_bg: Rgba8,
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
    pub accent_hover: Rgba8,
    pub accent_soft: Rgba8,
    pub selection_fill: Rgba8,
    pub selection_border: Rgba8,
    pub grid_major: Rgba8,
    pub grid_minor: Rgba8,
    pub spectrum_pre: Rgba8,
    pub spectrum_post: Rgba8,
    pub transfer_linear: Rgba8,
    pub transfer_curve: Rgba8,
    pub transfer_bias: Rgba8,
    pub transfer_point: Rgba8,
    pub harmonic_fundamental: Rgba8,
    pub harmonic_even: Rgba8,
    pub harmonic_odd: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub status_danger: Rgba8,
    pub band_accents: [Rgba8; 4],
    pub band_fills: [Rgba8; 4],
    pub band_labels: [Rgba8; 4],
}

impl ExciterCanvasColors {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            overlay_bg: tokens.surface.overlay,
            plot_bg: tokens.acoustic_meter.track_bg,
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
            accent_hover: tokens.accent.hover,
            accent_soft: tokens.accent.soft,
            selection_fill: tokens.accent.selection_fill,
            selection_border: tokens.accent.selection_border,
            grid_major: tokens.timeline.grid_bar,
            grid_minor: tokens.timeline.grid_beat,
            spectrum_pre: tokens.text.secondary,
            spectrum_post: tokens.accent.primary,
            transfer_linear: tokens.text.secondary,
            transfer_curve: tokens.waveform.peak_stroke,
            transfer_bias: tokens.status.warning,
            transfer_point: tokens.accent.primary,
            harmonic_fundamental: tokens.status.success,
            harmonic_even: tokens.status.warning,
            harmonic_odd: tokens.accent.primary,
            status_success: tokens.status.success,
            status_warning: tokens.status.warning,
            status_danger: tokens.status.error,
            band_accents: [
                tokens.tracks[0].accent_bar,
                tokens.tracks[3].accent_bar,
                tokens.tracks[6].accent_bar,
                tokens.tracks[9].accent_bar,
            ],
            band_fills: [
                tokens.tracks[0].fill,
                tokens.tracks[3].fill,
                tokens.tracks[6].fill,
                tokens.tracks[9].fill,
            ],
            band_labels: [
                tokens.tracks[0].label_on_fill,
                tokens.tracks[3].label_on_fill,
                tokens.tracks[6].label_on_fill,
                tokens.tracks[9].label_on_fill,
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
    pub const fn band_accent(&self, band_index: usize) -> Rgba8 {
        self.band_accents[band_index % 4]
    }

    #[must_use]
    pub const fn band_fill(&self, band_index: usize) -> Rgba8 {
        self.band_fills[band_index % 4]
    }

    #[must_use]
    pub const fn band_label_on_fill(&self, band_index: usize) -> Rgba8 {
        self.band_labels[band_index % 4]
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
