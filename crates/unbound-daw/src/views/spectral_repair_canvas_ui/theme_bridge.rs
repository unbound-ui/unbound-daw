use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{
    DawThemeId, SSOT_TRACK_SWATCH_COUNT, StudioThemeTokens, TrackTokenSwatch, tokens_for,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpectralRepairCanvasTheme {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub card_active_bg: Rgba8,
    pub toolbar_bg: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub grid_line: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_muted: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_secondary: Rgba8,
    pub selection_fill: Rgba8,
    pub selection_stroke: Rgba8,
    pub harmonic_line: Rgba8,
    pub audition_fill: Rgba8,
    pub status_enabled: Rgba8,
    pub status_bypassed: Rgba8,
    pub status_warning: Rgba8,
    pub lcd_bg: Rgba8,
    pub lcd_digits: Rgba8,
    pub heat_low: Rgba8,
    pub heat_mid: Rgba8,
    pub heat_high: Rgba8,
    pub heat_peak: Rgba8,
    pub diff_warm: Rgba8,
    pub diff_hot: Rgba8,
}

impl SpectralRepairCanvasTheme {
    pub fn from_theme_id(theme_id: DawThemeId) -> Self {
        let tokens = tokens_for(theme_id);
        Self::from_tokens(tokens)
    }

    pub fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        let swatch =
            |idx: usize| -> TrackTokenSwatch { tokens.tracks[idx % SSOT_TRACK_SWATCH_COUNT] };
        let accent_primary = tokens.accent.primary;
        let accent_secondary = tokens.accent.hover;
        let diff_hot = tokens.acoustic_meter.red;
        let diff_warm = tokens.acoustic_meter.yellow;
        let heat_low = swatch(0).fill.with_alpha(115);
        let heat_mid = swatch(2).accent_bar.with_alpha(175);
        let heat_high = tokens.acoustic_meter.yellow.with_alpha(215);
        let heat_peak = tokens.acoustic_meter.red.with_alpha(238);

        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            card_active_bg: tokens.surface.overlay,
            toolbar_bg: tokens.surface.panel,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            grid_line: tokens.timeline.grid_beat,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_muted: tokens.text.disabled,
            accent_primary,
            accent_secondary,
            selection_fill: accent_primary.with_alpha(46),
            selection_stroke: accent_primary,
            harmonic_line: accent_secondary.with_alpha(220),
            audition_fill: tokens.accent.selection_fill.with_alpha(72),
            status_enabled: tokens.status.success,
            status_bypassed: tokens.text.disabled,
            status_warning: tokens.status.warning,
            lcd_bg: tokens.lcd.background,
            lcd_digits: tokens.lcd.primary_digits,
            heat_low,
            heat_mid,
            heat_high,
            heat_peak,
            diff_warm: diff_warm.with_alpha(200),
            diff_hot,
        }
    }

    pub fn heatmap_color(&self, norm_energy: f32) -> Rgba8 {
        let clamped = if norm_energy.is_finite() {
            norm_energy.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if clamped < 0.30 {
            self.heat_low.with_alpha(110)
        } else if clamped < 0.60 {
            self.heat_mid.with_alpha(165)
        } else if clamped < 0.85 {
            self.heat_high.with_alpha(210)
        } else {
            self.heat_peak.with_alpha(238)
        }
    }

    pub fn difference_color(&self, delta_db: f32) -> Rgba8 {
        let abs_delta = if delta_db.is_finite() {
            delta_db.abs()
        } else {
            0.0
        };
        if abs_delta >= 12.0 {
            self.diff_hot.with_alpha(232)
        } else {
            self.diff_warm.with_alpha(188)
        }
    }
}
