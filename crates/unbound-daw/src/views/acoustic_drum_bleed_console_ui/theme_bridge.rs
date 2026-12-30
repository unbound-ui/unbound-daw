use unbound_ui::widgets::Draw2dColor;

use crate::views::acoustic_drum_bleed_console_ui::state::{
    ACDRUM_CONSOLE_MATERIAL_COUNT, ACDRUM_CONSOLE_MIC_COUNT,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens, tokens_for};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AcousticDrumConsoleThemeColors {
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
    pub text_on_accent: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_hover: Rgba8,
    pub selection_fill: Rgba8,
    pub selection_border: Rgba8,
    pub lcd_bg: Rgba8,
    pub lcd_border: Rgba8,
    pub lcd_digits: Rgba8,
    pub lcd_label: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub status_danger: Rgba8,
    pub meter_track_bg: Rgba8,
    pub material_accents: [Rgba8; ACDRUM_CONSOLE_MATERIAL_COUNT],
    pub mic_accents: [Rgba8; ACDRUM_CONSOLE_MIC_COUNT],
}

impl AcousticDrumConsoleThemeColors {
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
            text_on_accent: tokens.text.on_accent,
            accent_primary: tokens.accent.primary,
            accent_hover: tokens.accent.hover,
            selection_fill: tokens.accent.selection_fill,
            selection_border: tokens.accent.selection_border,
            lcd_bg: tokens.lcd.background,
            lcd_border: tokens.lcd.border,
            lcd_digits: tokens.lcd.primary_digits,
            lcd_label: tokens.lcd.secondary_label,
            status_success: tokens.status.success,
            status_warning: tokens.status.warning,
            status_danger: tokens.status.error,
            meter_track_bg: tokens.acoustic_meter.track_bg,
            material_accents: [
                tokens.tracks[0].accent_bar,
                tokens.tracks[1].accent_bar,
                tokens.tracks[2].accent_bar,
                tokens.tracks[3].accent_bar,
                tokens.tracks[4].accent_bar,
            ],
            mic_accents: [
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

    #[must_use]
    pub fn knob_track_color(&self) -> Rgba8 {
        let candidates = [self.border_strong, self.control_border, self.text_secondary];
        let mut best = self.border_strong;
        let mut best_ratio = contrast_ratio(best, self.card_bg);
        for candidate in candidates {
            let ratio = contrast_ratio(candidate, self.card_bg);
            if ratio > best_ratio {
                best = candidate;
                best_ratio = ratio;
            }
        }
        best
    }

    #[must_use]
    pub fn high_contrast_border_on(&self, bg: Rgba8) -> Rgba8 {
        if contrast_ratio(self.control_border, bg) >= 3.0 {
            self.control_border
        } else if contrast_ratio(self.border_strong, bg) >= 3.0 {
            self.border_strong
        } else {
            self.focus_ring
        }
    }
}
