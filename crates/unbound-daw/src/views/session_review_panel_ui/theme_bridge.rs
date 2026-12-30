use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::palette::{Rgba8, StudioThemePalette};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionReviewColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_on_accent: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub status_success: Rgba8,
    pub status_success_soft: Rgba8,
    pub status_warning: Rgba8,
    pub status_warning_soft: Rgba8,
    pub status_error: Rgba8,
    pub status_error_soft: Rgba8,
    pub lcd_bg: Rgba8,
    pub lcd_border: Rgba8,
    pub lcd_digits: Rgba8,
    pub compare_accent: Rgba8,
    pub compare_soft: Rgba8,
}

impl SessionReviewColors {
    #[must_use]
    pub const fn for_theme(theme_id: DawThemeId) -> Self {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let legacy = StudioThemePalette::for_theme(theme_id.to_legacy_studio_theme_id());
        Self {
            theme_id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_on_accent: tokens.text.on_accent,
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            status_success: tokens.status.success,
            status_success_soft: tokens.status.success_soft,
            status_warning: tokens.status.warning,
            status_warning_soft: tokens.status.warning_soft,
            status_error: tokens.status.error,
            status_error_soft: tokens.status.error_soft,
            lcd_bg: tokens.lcd.background,
            lcd_border: tokens.lcd.border,
            lcd_digits: tokens.lcd.primary_digits,
            compare_accent: legacy.status.collab_diff,
            compare_soft: legacy.status.collab_diff_soft,
        }
    }

    #[must_use]
    pub const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }
}
