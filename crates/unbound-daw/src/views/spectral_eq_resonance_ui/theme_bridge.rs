use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{
    DawThemeId, SSOT_TRACK_SWATCH_COUNT, StudioThemeTokens, TrackTokenSwatch, tokens_for,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpectralEqResonanceTheme {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub overlay_bg: Rgba8,
    pub lcd_bg: Rgba8,
    pub lcd_border: Rgba8,
    pub lcd_digits: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_disabled: Rgba8,
    pub text_on_accent: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub control_border: Rgba8,
    pub divider: Rgba8,
    pub focus_ring: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub selection_fill: Rgba8,
    pub selection_border: Rgba8,
    pub grid_major: Rgba8,
    pub grid_minor: Rgba8,
    pub grid_zero_db: Rgba8,
    pub main_spectrum_fill: Rgba8,
    pub main_spectrum_peak: Rgba8,
    pub sidechain_curve: Rgba8,
    pub collision_hot: Rgba8,
    pub collision_soft: Rgba8,
    pub static_eq_curve: Rgba8,
    pub dynamic_eq_curve: Rgba8,
    pub resonance_curve: Rgba8,
    pub resonance_soft: Rgba8,
    pub weight_anchor: Rgba8,
    pub weight_anchor_soft: Rgba8,
    pub meter_track: Rgba8,
    pub node_swatches: [TrackTokenSwatch; SSOT_TRACK_SWATCH_COUNT],
}

impl SpectralEqResonanceTheme {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            overlay_bg: tokens.surface.overlay,
            lcd_bg: tokens.lcd.background,
            lcd_border: tokens.lcd.border,
            lcd_digits: tokens.lcd.primary_digits,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_disabled: tokens.text.disabled,
            text_on_accent: tokens.text.on_accent,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            control_border: tokens.border.control_border,
            divider: tokens.border.divider,
            focus_ring: tokens.border.focus_ring,
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            selection_fill: tokens.accent.selection_fill,
            selection_border: tokens.accent.selection_border,
            grid_major: tokens.timeline.grid_bar,
            grid_minor: tokens.timeline.grid_beat,
            grid_zero_db: tokens.border.strong,
            main_spectrum_fill: tokens.waveform.fill,
            main_spectrum_peak: tokens.waveform.peak_stroke,
            sidechain_curve: tokens.status.collab_diff,
            collision_hot: tokens.status.error,
            collision_soft: tokens.status.error_soft,
            static_eq_curve: tokens.waveform.envelope_line,
            dynamic_eq_curve: tokens.accent.primary,
            resonance_curve: tokens.status.success,
            resonance_soft: tokens.status.success_soft,
            weight_anchor: tokens.status.warning,
            weight_anchor_soft: tokens.status.warning_soft,
            meter_track: tokens.acoustic_meter.track_bg,
            node_swatches: tokens.tracks,
        }
    }

    #[must_use]
    pub const fn from_theme(theme_id: DawThemeId) -> Self {
        Self::from_tokens(tokens_for(theme_id))
    }

    #[must_use]
    pub const fn node_swatch(&self, node_id: u8) -> TrackTokenSwatch {
        let idx = (node_id.saturating_sub(1) as usize) % SSOT_TRACK_SWATCH_COUNT;
        self.node_swatches[idx]
    }

    #[must_use]
    pub const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }
}
