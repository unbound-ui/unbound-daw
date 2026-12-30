use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::palette::{Rgba8, StudioThemePalette};
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TapeDeckColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub header_bg: Rgba8,
    pub plot_bg: Rgba8,
    pub lcd_bg: Rgba8,
    pub lcd_border: Rgba8,
    pub lcd_digits: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub control_border: Rgba8,
    pub focus_ring: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_disabled: Rgba8,
    pub text_on_accent: Rgba8,
    pub scale_text: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub selection_fill: Rgba8,
    pub selection_border: Rgba8,
    pub grid_major: Rgba8,
    pub grid_minor: Rgba8,
    pub reel_metal: Rgba8,
    pub reel_hub: Rgba8,
    pub reel_rim: Rgba8,
    pub tape_pack: Rgba8,
    pub tape_ribbon: Rgba8,
    pub head_block: Rgba8,
    pub head_erase: Rgba8,
    pub head_record: Rgba8,
    pub head_reproduce: Rgba8,
    pub vu_face: Rgba8,
    pub vu_needle: Rgba8,
    pub vu_danger: Rgba8,
    pub vu_safe: Rgba8,
    pub vu_warn: Rgba8,
    pub curve_active: Rgba8,
    pub curve_baseline: Rgba8,
    pub curve_marker: Rgba8,
    pub status_success: Rgba8,
    pub status_success_soft: Rgba8,
    pub status_warning: Rgba8,
    pub status_warning_soft: Rgba8,
    pub status_error: Rgba8,
    pub status_error_soft: Rgba8,
}

impl TapeDeckColors {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        let legacy = StudioThemePalette::for_theme(tokens.id.to_legacy_studio_theme_id());
        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            header_bg: tokens.surface.panel,
            plot_bg: tokens.surface.canvas,
            lcd_bg: tokens.lcd.background,
            lcd_border: tokens.lcd.border,
            lcd_digits: tokens.lcd.primary_digits,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            control_border: tokens.border.control_border,
            focus_ring: tokens.border.focus_ring,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_disabled: tokens.text.disabled,
            text_on_accent: tokens.text.on_accent,
            scale_text: tokens.acoustic_meter.scale_text,
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            selection_fill: tokens.accent.selection_fill,
            selection_border: tokens.accent.selection_border,
            grid_major: tokens.timeline.grid_bar,
            grid_minor: tokens.timeline.grid_beat,
            reel_metal: tokens.surface.card,
            reel_hub: tokens.border.strong,
            reel_rim: tokens.text.secondary,
            tape_pack: tokens.border.strong,
            tape_ribbon: tokens.accent.primary,
            head_block: tokens.surface.panel,
            head_erase: tokens.tracks[4].accent_bar,
            head_record: tokens.status.error,
            head_reproduce: tokens.status.success,
            vu_face: tokens.surface.card,
            vu_needle: tokens.text.primary,
            vu_danger: tokens.acoustic_meter.red,
            vu_safe: tokens.acoustic_meter.green,
            vu_warn: tokens.acoustic_meter.yellow,
            curve_active: tokens.accent.primary,
            curve_baseline: tokens.text.secondary,
            curve_marker: tokens.timeline.playhead,
            status_success: tokens.status.success,
            status_success_soft: tokens.status.success_soft,
            status_warning: tokens.status.warning,
            status_warning_soft: tokens.status.warning_soft,
            status_error: tokens.status.error,
            status_error_soft: legacy.status.error_soft,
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
