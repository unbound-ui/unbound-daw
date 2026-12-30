use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarkovLSystemColors {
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
    pub accent_soft: Rgba8,
    pub selection_fill: Rgba8,
    pub selection_border: Rgba8,
    pub lcd_bg: Rgba8,
    pub lcd_border: Rgba8,
    pub lcd_digits: Rgba8,
    pub meter_track: Rgba8,
    pub meter_off: Rgba8,
    pub meter_green: Rgba8,
    pub meter_yellow: Rgba8,
    pub meter_red: Rgba8,
    pub meter_peak: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub status_error: Rgba8,
    pub heat_low: Rgba8,
    pub heat_mid: Rgba8,
    pub heat_high: Rgba8,
    pub heat_peak: Rgba8,
    pub contour_bar: Rgba8,
    pub contour_cursor: Rgba8,
}

impl MarkovLSystemColors {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        let track_cool = tokens.track_swatch(3).fill;
        let track_warm = tokens.track_swatch(1).fill;
        let track_accent = tokens.track_swatch(5).accent_bar;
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
            accent_soft: tokens.accent.soft,
            selection_fill: tokens.accent.selection_fill,
            selection_border: tokens.accent.selection_border,
            lcd_bg: tokens.lcd.background,
            lcd_border: tokens.lcd.border,
            lcd_digits: tokens.lcd.primary_digits,
            meter_track: tokens.acoustic_meter.track_bg,
            meter_off: tokens.acoustic_meter.segment_off,
            meter_green: tokens.acoustic_meter.green,
            meter_yellow: tokens.acoustic_meter.yellow,
            meter_red: tokens.acoustic_meter.red,
            meter_peak: tokens.acoustic_meter.peak_hold,
            status_success: tokens.status.success,
            status_warning: tokens.status.warning,
            status_error: tokens.status.error,
            heat_low: tokens.surface.card,
            heat_mid: track_cool,
            heat_high: track_warm,
            heat_peak: tokens.accent.primary,
            contour_bar: track_accent,
            contour_cursor: tokens.acoustic_meter.peak_hold,
        }
    }

    #[must_use]
    pub const fn for_theme(theme_id: DawThemeId) -> Self {
        Self::from_tokens(StudioThemeTokens::for_theme(theme_id))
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
    pub fn heat_cell_fill(&self, weight: f32) -> Rgba8 {
        let clamped = if weight.is_finite() {
            weight.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if clamped < 0.06 {
            self.heat_low
        } else if clamped < 0.22 {
            self.overlay_bg
        } else if clamped < 0.45 {
            self.heat_mid
        } else if clamped < 0.72 {
            self.heat_high
        } else {
            self.heat_peak
        }
    }

    #[must_use]
    pub fn readable_text_on(&self, background: Rgba8) -> Rgba8 {
        let primary_ratio = contrast_ratio(self.text_primary, background);
        let on_accent_ratio = contrast_ratio(self.text_on_accent, background);
        let canvas_ratio = contrast_ratio(self.canvas_bg, background);
        if primary_ratio >= on_accent_ratio && primary_ratio >= canvas_ratio {
            self.text_primary
        } else if on_accent_ratio >= canvas_ratio {
            self.text_on_accent
        } else {
            self.canvas_bg
        }
    }
}
