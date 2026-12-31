use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LiveSetlistConsolePalette {
    pub theme_id: DawThemeId,
    pub canvas_bg: Draw2dColor,
    pub panel_bg: Draw2dColor,
    pub card_bg: Draw2dColor,
    pub overlay_bg: Draw2dColor,
    pub border_subtle: Draw2dColor,
    pub border_strong: Draw2dColor,
    pub border_control: Draw2dColor,
    pub divider: Draw2dColor,
    pub focus_ring: Draw2dColor,
    pub text_primary: Draw2dColor,
    pub text_secondary: Draw2dColor,
    pub text_disabled: Draw2dColor,
    pub text_on_accent: Draw2dColor,
    pub accent_primary: Draw2dColor,
    pub accent_hover: Draw2dColor,
    pub accent_soft: Draw2dColor,
    pub selection_fill: Draw2dColor,
    pub selection_border: Draw2dColor,
    pub status_success: Draw2dColor,
    pub status_success_soft: Draw2dColor,
    pub status_warning: Draw2dColor,
    pub status_warning_soft: Draw2dColor,
    pub status_error: Draw2dColor,
    pub status_error_soft: Draw2dColor,
    pub lcd_bg: Draw2dColor,
    pub lcd_border: Draw2dColor,
    pub lcd_digits: Draw2dColor,
    pub lcd_label: Draw2dColor,
    pub meter_track: Draw2dColor,
    pub meter_green: Draw2dColor,
    pub meter_yellow: Draw2dColor,
    pub meter_red: Draw2dColor,
}

impl LiveSetlistConsolePalette {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas.to_draw2d(),
            panel_bg: tokens.surface.panel.to_draw2d(),
            card_bg: tokens.surface.card.to_draw2d(),
            overlay_bg: tokens.surface.overlay.to_draw2d(),
            border_subtle: tokens.border.subtle.to_draw2d(),
            border_strong: tokens.border.strong.to_draw2d(),
            border_control: tokens.border.control_border.to_draw2d(),
            divider: tokens.border.divider.to_draw2d(),
            focus_ring: tokens.border.focus_ring.to_draw2d(),
            text_primary: tokens.text.primary.to_draw2d(),
            text_secondary: tokens.text.secondary.to_draw2d(),
            text_disabled: tokens.text.disabled.to_draw2d(),
            text_on_accent: tokens.text.on_accent.to_draw2d(),
            accent_primary: tokens.accent.primary.to_draw2d(),
            accent_hover: tokens.accent.hover.to_draw2d(),
            accent_soft: tokens.accent.soft.to_draw2d(),
            selection_fill: tokens.accent.selection_fill.to_draw2d(),
            selection_border: tokens.accent.selection_border.to_draw2d(),
            status_success: tokens.status.success.to_draw2d(),
            status_success_soft: tokens.status.success_soft.to_draw2d(),
            status_warning: tokens.status.warning.to_draw2d(),
            status_warning_soft: tokens.status.warning_soft.to_draw2d(),
            status_error: tokens.status.error.to_draw2d(),
            status_error_soft: tokens.status.error_soft.to_draw2d(),
            lcd_bg: tokens.lcd.background.to_draw2d(),
            lcd_border: tokens.lcd.border.to_draw2d(),
            lcd_digits: tokens.lcd.primary_digits.to_draw2d(),
            lcd_label: tokens.lcd.secondary_label.to_draw2d(),
            meter_track: tokens.acoustic_meter.track_bg.to_draw2d(),
            meter_green: tokens.acoustic_meter.green.to_draw2d(),
            meter_yellow: tokens.acoustic_meter.yellow.to_draw2d(),
            meter_red: tokens.acoustic_meter.red.to_draw2d(),
        }
    }

    #[must_use]
    pub const fn for_theme(theme_id: DawThemeId) -> Self {
        Self::from_tokens(StudioThemeTokens::for_theme(theme_id))
    }

    #[must_use]
    pub const fn is_high_contrast(&self) -> bool {
        self.theme_id.is_high_contrast()
    }
}
