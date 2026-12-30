use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotationToolboxPalette {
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
    pub accent_hover: Rgba8,
    pub accent_soft: Rgba8,
    pub selection_fill: Rgba8,
    pub selection_border: Rgba8,
    pub root_badge_fill: Rgba8,
    pub root_badge_text: Rgba8,
    pub guitar_string: Rgba8,
    pub guitar_fret: Rgba8,
    pub guitar_nut: Rgba8,
    pub guitar_dot_fill: Rgba8,
    pub guitar_dot_text: Rgba8,
    pub guitar_barre_fill: Rgba8,
    pub guitar_open_stroke: Rgba8,
    pub guitar_mute_stroke: Rgba8,
    pub piano_white_key_fill: Rgba8,
    pub piano_white_key_border: Rgba8,
    pub piano_black_key_fill: Rgba8,
    pub piano_black_key_border: Rgba8,
    pub piano_active_key_fill: Rgba8,
    pub piano_active_key_border: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub preview_page_fill: Rgba8,
    pub preview_page_active_fill: Rgba8,
    pub preview_page_stroke: Rgba8,
}

impl NotationToolboxPalette {
    #[must_use]
    pub const fn from_theme(theme_id: DawThemeId) -> Self {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let piano_white_key_fill = match theme_id {
            DawThemeId::Light => tokens.surface.card,
            DawThemeId::Dark | DawThemeId::WarmAnalog | DawThemeId::HighContrast => {
                tokens.surface.overlay
            }
        };
        let piano_black_key_fill = match theme_id {
            DawThemeId::Light => tokens.lcd.background,
            DawThemeId::Dark | DawThemeId::WarmAnalog | DawThemeId::HighContrast => {
                tokens.surface.canvas
            }
        };

        Self {
            theme_id,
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
            accent_hover: tokens.accent.hover,
            accent_soft: tokens.accent.soft,
            selection_fill: tokens.accent.selection_fill,
            selection_border: tokens.accent.selection_border,
            root_badge_fill: tokens.status.warning,
            root_badge_text: tokens.text.on_accent,
            guitar_string: tokens.border.strong,
            guitar_fret: tokens.border.control_border,
            guitar_nut: tokens.text.primary,
            guitar_dot_fill: tokens.accent.primary,
            guitar_dot_text: tokens.text.on_accent,
            guitar_barre_fill: tokens.accent.primary,
            guitar_open_stroke: tokens.text.primary,
            guitar_mute_stroke: tokens.text.secondary,
            piano_white_key_fill,
            piano_white_key_border: tokens.border.control_border,
            piano_black_key_fill,
            piano_black_key_border: tokens.border.strong,
            piano_active_key_fill: tokens.accent.primary,
            piano_active_key_border: tokens.accent.selection_border,
            status_success: tokens.status.success,
            status_warning: tokens.status.warning,
            preview_page_fill: tokens.surface.overlay,
            preview_page_active_fill: tokens.accent.selection_fill,
            preview_page_stroke: tokens.border.control_border,
        }
    }

    #[must_use]
    pub const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }

    #[must_use]
    pub const fn draw2d_with_alpha(color: Rgba8, alpha: u8) -> Draw2dColor {
        color.with_alpha(alpha).to_draw2d()
    }
}
