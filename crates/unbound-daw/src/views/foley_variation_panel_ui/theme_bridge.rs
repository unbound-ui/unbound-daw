use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::palette::{Rgba8, StudioThemePalette};
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FoleyVariationColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub overlay_bg: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub control_border: Rgba8,
    pub focus_ring: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_disabled: Rgba8,
    pub text_on_accent: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub accent_selection_fill: Rgba8,
    pub accent_selection_border: Rgba8,
    pub slider_track: Rgba8,
    pub slider_fill: Rgba8,
    pub slider_thumb: Rgba8,
    pub slider_disabled: Rgba8,
    pub seed_locked_accent: Rgba8,
    pub seed_locked_soft: Rgba8,
    pub status_pass: Rgba8,
    pub status_pass_soft: Rgba8,
    pub status_warn: Rgba8,
    pub status_warn_soft: Rgba8,
    pub status_fail: Rgba8,
    pub status_fail_soft: Rgba8,
    pub lcd_bg: Rgba8,
    pub lcd_border: Rgba8,
    pub lcd_digits: Rgba8,
    pub lcd_label: Rgba8,
    pub slider_accents: [Rgba8; 4],
}

impl FoleyVariationColors {
    #[must_use]
    pub const fn for_theme(theme_id: DawThemeId) -> Self {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let legacy_palette = StudioThemePalette::for_theme(theme_id.to_legacy_studio_theme_id());
        let slider_accents = [
            tokens.tracks[0].accent_bar,
            tokens.tracks[1].accent_bar,
            tokens.tracks[3].accent_bar,
            tokens.tracks[5].accent_bar,
        ];
        Self {
            theme_id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            overlay_bg: tokens.surface.overlay,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            control_border: tokens.border.control_border,
            focus_ring: tokens.border.focus_ring,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_disabled: tokens.text.disabled,
            text_on_accent: tokens.text.on_accent,
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            accent_selection_fill: tokens.accent.selection_fill,
            accent_selection_border: tokens.accent.selection_border,
            slider_track: tokens.acoustic_meter.track_bg,
            slider_fill: tokens.accent.primary,
            slider_thumb: tokens.text.primary,
            slider_disabled: tokens.border.strong,
            seed_locked_accent: legacy_palette.status.collab_diff,
            seed_locked_soft: legacy_palette.status.collab_diff_soft,
            status_pass: tokens.status.success,
            status_pass_soft: tokens.status.success_soft,
            status_warn: tokens.status.warning,
            status_warn_soft: tokens.status.warning_soft,
            status_fail: tokens.status.error,
            status_fail_soft: tokens.status.error_soft,
            lcd_bg: tokens.lcd.background,
            lcd_border: tokens.lcd.border,
            lcd_digits: tokens.lcd.primary_digits,
            lcd_label: tokens.lcd.secondary_label,
            slider_accents,
        }
    }

    #[must_use]
    pub const fn for_studio_theme(theme_id: StudioThemeId) -> Self {
        Self::for_theme(DawThemeId::from_studio_theme_id(theme_id))
    }

    #[must_use]
    pub const fn slider_accent(&self, slot: usize) -> Rgba8 {
        self.slider_accents[slot % 4]
    }

    #[must_use]
    pub const fn verdict_color(&self, verdict_code: u8) -> Rgba8 {
        match verdict_code {
            0 => self.status_pass,
            1 => self.status_warn,
            _ => self.status_fail,
        }
    }

    #[must_use]
    pub const fn verdict_soft_color(&self, verdict_code: u8) -> Rgba8 {
        match verdict_code {
            0 => self.status_pass_soft,
            1 => self.status_warn_soft,
            _ => self.status_fail_soft,
        }
    }

    #[must_use]
    pub const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }
}
