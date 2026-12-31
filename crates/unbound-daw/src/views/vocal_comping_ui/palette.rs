use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::palette::{Rgba8, StudioThemePalette};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VocalCompingPalette {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub lane_even_bg: Rgba8,
    pub lane_odd_bg: Rgba8,
    pub comp_track_bg: Rgba8,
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
    pub crossfade_curve: Rgba8,
    pub crossfade_seam: Rgba8,
    pub breath_fill: Rgba8,
    pub breath_border: Rgba8,
    pub sibilance_fill: Rgba8,
    pub sibilance_border: Rgba8,
    pub bypassed_fill: Rgba8,
    pub waveform_inactive: Rgba8,
    pub waveform_active: Rgba8,
    pub status_ready: Rgba8,
    pub lane_accents: [Rgba8; 6],
}

impl VocalCompingPalette {
    #[must_use]
    pub const fn for_theme(theme_id: DawThemeId) -> Self {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let legacy = StudioThemePalette::for_theme(theme_id.to_legacy_studio_theme_id());
        let lane_accents = [
            tokens.tracks[0].accent_bar,
            tokens.tracks[1].accent_bar,
            tokens.tracks[2].accent_bar,
            tokens.tracks[3].accent_bar,
            tokens.tracks[4].accent_bar,
            tokens.tracks[5].accent_bar,
        ];
        Self {
            theme_id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            lane_even_bg: tokens.surface.panel,
            lane_odd_bg: tokens.surface.card,
            comp_track_bg: tokens.surface.overlay,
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
            crossfade_curve: tokens.status.success,
            crossfade_seam: tokens.border.focus_ring,
            breath_fill: tokens.status.info_soft,
            breath_border: tokens.status.info,
            sibilance_fill: tokens.status.warning_soft,
            sibilance_border: tokens.status.warning,
            bypassed_fill: legacy.surface.panel,
            waveform_inactive: tokens.text.disabled,
            waveform_active: tokens.accent.primary,
            status_ready: tokens.status.success,
            lane_accents,
        }
    }

    #[must_use]
    pub const fn lane_accent(&self, index: usize) -> Rgba8 {
        self.lane_accents[index % self.lane_accents.len()]
    }

    #[must_use]
    pub const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }
}
