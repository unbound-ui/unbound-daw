use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens, tokens_for};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DelayCanvasColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub overlay_bg: Rgba8,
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
    pub grid_bar: Rgba8,
    pub grid_beat: Rgba8,
    pub grid_subdivision: Rgba8,
    pub envelope_line: Rgba8,
    pub envelope_node: Rgba8,
    pub filter_curve: Rgba8,
    pub filter_diffusion: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub status_danger: Rgba8,
    pub meter_track_bg: Rgba8,
    pub meter_segment_off: Rgba8,
    pub meter_green: Rgba8,
    pub meter_yellow: Rgba8,
    pub meter_red: Rgba8,
    pub lissajous_trace: Rgba8,
    pub lissajous_head: Rgba8,
    pub tap_accents: [Rgba8; 12],
    pub tap_fills: [Rgba8; 12],
    pub tap_labels: [Rgba8; 12],
}

impl DelayCanvasColors {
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
            grid_bar: tokens.timeline.grid_bar,
            grid_beat: tokens.timeline.grid_beat,
            grid_subdivision: tokens.timeline.grid_subdivision,
            envelope_line: tokens.waveform.envelope_line,
            envelope_node: tokens.waveform.envelope_node,
            filter_curve: tokens.waveform.peak_stroke,
            filter_diffusion: tokens.accent.primary,
            status_success: tokens.status.success,
            status_warning: tokens.status.warning,
            status_danger: tokens.status.error,
            meter_track_bg: tokens.acoustic_meter.track_bg,
            meter_segment_off: tokens.acoustic_meter.segment_off,
            meter_green: tokens.acoustic_meter.green,
            meter_yellow: tokens.acoustic_meter.yellow,
            meter_red: tokens.acoustic_meter.red,
            lissajous_trace: tokens.status.success,
            lissajous_head: tokens.accent.primary,
            tap_accents: [
                tokens.tracks[0].accent_bar,
                tokens.tracks[1].accent_bar,
                tokens.tracks[2].accent_bar,
                tokens.tracks[3].accent_bar,
                tokens.tracks[4].accent_bar,
                tokens.tracks[5].accent_bar,
                tokens.tracks[6].accent_bar,
                tokens.tracks[7].accent_bar,
                tokens.tracks[8].accent_bar,
                tokens.tracks[9].accent_bar,
                tokens.tracks[10].accent_bar,
                tokens.tracks[11].accent_bar,
            ],
            tap_fills: [
                tokens.tracks[0].fill,
                tokens.tracks[1].fill,
                tokens.tracks[2].fill,
                tokens.tracks[3].fill,
                tokens.tracks[4].fill,
                tokens.tracks[5].fill,
                tokens.tracks[6].fill,
                tokens.tracks[7].fill,
                tokens.tracks[8].fill,
                tokens.tracks[9].fill,
                tokens.tracks[10].fill,
                tokens.tracks[11].fill,
            ],
            tap_labels: [
                tokens.tracks[0].label_on_fill,
                tokens.tracks[1].label_on_fill,
                tokens.tracks[2].label_on_fill,
                tokens.tracks[3].label_on_fill,
                tokens.tracks[4].label_on_fill,
                tokens.tracks[5].label_on_fill,
                tokens.tracks[6].label_on_fill,
                tokens.tracks[7].label_on_fill,
                tokens.tracks[8].label_on_fill,
                tokens.tracks[9].label_on_fill,
                tokens.tracks[10].label_on_fill,
                tokens.tracks[11].label_on_fill,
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
    pub const fn tap_accent(&self, tap_index: usize) -> Rgba8 {
        self.tap_accents[tap_index % 12]
    }

    #[must_use]
    pub const fn tap_fill(&self, tap_index: usize) -> Rgba8 {
        self.tap_fills[tap_index % 12]
    }

    #[must_use]
    pub const fn tap_label_on_fill(&self, tap_index: usize) -> Rgba8 {
        self.tap_labels[tap_index % 12]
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
