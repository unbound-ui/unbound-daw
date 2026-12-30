use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens, tokens_for};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WavetableGrainCanvasColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub plot_bg: Rgba8,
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
    pub terrain_ridge_far: Rgba8,
    pub terrain_ridge_mid: Rgba8,
    pub terrain_ridge_near: Rgba8,
    pub active_frame_stroke: Rgba8,
    pub formant_envelope: Rgba8,
    pub formant_handle: Rgba8,
    pub grain_forward: Rgba8,
    pub grain_reverse: Rgba8,
    pub spectrum_low: Rgba8,
    pub spectrum_mid: Rgba8,
    pub spectrum_high: Rgba8,
    pub harmonic_tilt_line: Rgba8,
}

impl WavetableGrainCanvasColors {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            plot_bg: tokens.surface.canvas,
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
            terrain_ridge_far: tokens.tracks[0].accent_bar,
            terrain_ridge_mid: tokens.tracks[3].accent_bar,
            terrain_ridge_near: tokens.tracks[6].accent_bar,
            active_frame_stroke: tokens.accent.primary,
            formant_envelope: tokens.timeline.playhead,
            formant_handle: tokens.accent.primary,
            grain_forward: tokens.status.success,
            grain_reverse: tokens.status.warning,
            spectrum_low: tokens.acoustic_meter.green,
            spectrum_mid: tokens.acoustic_meter.yellow,
            spectrum_high: tokens.acoustic_meter.red,
            harmonic_tilt_line: tokens.tracks[9].accent_bar,
        }
    }

    #[must_use]
    pub const fn for_theme(theme_id: DawThemeId) -> Self {
        Self::from_tokens(tokens_for(theme_id))
    }

    #[must_use]
    pub const fn for_studio_theme(theme_id: StudioThemeId) -> Self {
        Self::for_theme(DawThemeId::from_studio_theme_id(theme_id))
    }

    #[must_use]
    pub const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }

    #[must_use]
    pub const fn draw2d_alpha(color: Rgba8, alpha: u8) -> Draw2dColor {
        color.with_alpha(alpha).to_draw2d()
    }
}
