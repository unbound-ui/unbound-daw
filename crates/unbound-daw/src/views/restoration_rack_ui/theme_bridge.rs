use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{
    DawThemeId, SSOT_TRACK_SWATCH_COUNT, StudioThemeTokens, TrackTokenSwatch, tokens_for,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RestorationRackTheme {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub card_active_bg: Rgba8,
    pub track_bg: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_muted: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_secondary: Rgba8,
    pub status_enabled: Rgba8,
    pub status_bypassed: Rgba8,
    pub status_warning: Rgba8,
    pub meter_low: Rgba8,
    pub meter_mid: Rgba8,
    pub meter_high: Rgba8,
    pub lcd_bg: Rgba8,
    pub lcd_digits: Rgba8,
    pub module_accents: [Rgba8; 4],
    pub profile_bar_low: Rgba8,
    pub profile_bar_high: Rgba8,
}

impl RestorationRackTheme {
    pub fn from_theme_id(theme_id: DawThemeId) -> Self {
        let tokens = tokens_for(theme_id);
        Self::from_tokens(tokens)
    }

    pub fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        let swatch =
            |idx: usize| -> TrackTokenSwatch { tokens.tracks[idx % SSOT_TRACK_SWATCH_COUNT] };
        let module_accents = [
            swatch(0).accent_bar,
            swatch(1).accent_bar,
            swatch(2).accent_bar,
            swatch(3).accent_bar,
        ];

        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            card_active_bg: tokens.surface.overlay,
            track_bg: tokens.surface.canvas,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_muted: tokens.text.disabled,
            accent_primary: tokens.accent.primary,
            accent_secondary: tokens.accent.hover,
            status_enabled: tokens.status.success,
            status_bypassed: tokens.text.disabled,
            status_warning: tokens.status.warning,
            meter_low: tokens.acoustic_meter.green,
            meter_mid: tokens.acoustic_meter.yellow,
            meter_high: tokens.acoustic_meter.red,
            lcd_bg: tokens.lcd.background,
            lcd_digits: tokens.lcd.primary_digits,
            module_accents,
            profile_bar_low: tokens.accent.primary.with_alpha(150),
            profile_bar_high: tokens.acoustic_meter.yellow.with_alpha(220),
        }
    }

    pub fn reduction_meter_color(&self, reduction_db: f32) -> Rgba8 {
        let abs_db = if reduction_db.is_finite() {
            reduction_db.abs()
        } else {
            0.0
        };
        if abs_db >= 14.0 {
            self.meter_high
        } else if abs_db >= 6.0 {
            self.meter_mid
        } else {
            self.meter_low
        }
    }

    pub fn noise_profile_color(&self, norm_level: f32) -> Rgba8 {
        let clamped = if norm_level.is_finite() {
            norm_level.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if clamped >= 0.72 {
            self.profile_bar_high
        } else {
            self.profile_bar_low
        }
    }

    pub fn module_accent(&self, module_index: u8) -> Rgba8 {
        self.module_accents[(module_index as usize) % self.module_accents.len()]
    }
}
