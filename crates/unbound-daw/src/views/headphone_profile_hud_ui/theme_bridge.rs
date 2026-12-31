use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeadphoneHudColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub divider: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_disabled: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub meter_track: Rgba8,
    pub meter_off: Rgba8,
    pub meter_green: Rgba8,
    pub meter_yellow: Rgba8,
    pub meter_red: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub status_error: Rgba8,
}

impl HeadphoneHudColors {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            divider: tokens.border.divider,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_disabled: tokens.text.disabled,
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            meter_track: tokens.acoustic_meter.track_bg,
            meter_off: tokens.acoustic_meter.segment_off,
            meter_green: tokens.acoustic_meter.green,
            meter_yellow: tokens.acoustic_meter.yellow,
            meter_red: tokens.acoustic_meter.red,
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
}
