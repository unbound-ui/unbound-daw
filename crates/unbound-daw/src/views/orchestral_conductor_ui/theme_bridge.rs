use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrchestralConductorColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub header_bg: Rgba8,
    pub row_alt_bg: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub focus_ring: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_on_accent: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub selection_fill: Rgba8,
    pub selection_border: Rgba8,
    pub lcd_bg: Rgba8,
    pub lcd_border: Rgba8,
    pub lcd_digits: Rgba8,
    pub curve_cc1: Rgba8,
    pub curve_cc11: Rgba8,
    pub curve_vibrato: Rgba8,
    pub curve_grid: Rgba8,
    pub fader_track: Rgba8,
    pub fader_fill: Rgba8,
    pub fader_handle: Rgba8,
    pub range_track: Rgba8,
    pub range_safe: Rgba8,
    pub range_active: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub status_error: Rgba8,
}

impl OrchestralConductorColors {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            header_bg: tokens.surface.panel,
            row_alt_bg: tokens.surface.overlay,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            focus_ring: tokens.border.focus_ring,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_on_accent: tokens.text.on_accent,
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            selection_fill: tokens.accent.selection_fill,
            selection_border: tokens.accent.selection_border,
            lcd_bg: tokens.lcd.background,
            lcd_border: tokens.lcd.border,
            lcd_digits: tokens.lcd.primary_digits,
            curve_cc1: tokens.accent.primary,
            curve_cc11: tokens.acoustic_meter.green,
            curve_vibrato: tokens.tracks[3].accent_bar,
            curve_grid: tokens.timeline.grid_beat,
            fader_track: tokens.acoustic_meter.track_bg,
            fader_fill: tokens.accent.primary,
            fader_handle: tokens.timeline.playhead,
            range_track: tokens.acoustic_meter.track_bg,
            range_safe: tokens.status.success.with_alpha(150),
            range_active: tokens.accent.primary,
            status_success: tokens.status.success,
            status_warning: tokens.status.warning,
            status_error: tokens.status.error,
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
    pub const fn zone_color(&self, zone_status: u8) -> Rgba8 {
        match zone_status {
            0 => self.status_success,
            1 => self.status_warning,
            _ => self.status_error,
        }
    }

    #[must_use]
    pub const fn severity_color(&self, severity: u8) -> Rgba8 {
        match severity {
            0 => self.accent_primary,
            1 => self.status_warning,
            _ => self.status_error,
        }
    }
}
