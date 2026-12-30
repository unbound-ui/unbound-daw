use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::palette::{Rgba8, StudioThemePalette};
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeadphoneCueColors {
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
    pub curve_direct: Rgba8,
    pub curve_crossfeed: Rgba8,
    pub curve_reference: Rgba8,
    pub grid_major: Rgba8,
    pub grid_minor: Rgba8,
    pub meter_bg: Rgba8,
    pub meter_green: Rgba8,
    pub meter_amber: Rgba8,
    pub meter_red: Rgba8,
    pub meter_peak: Rgba8,
    pub status_success: Rgba8,
    pub status_success_soft: Rgba8,
    pub status_warning: Rgba8,
    pub status_warning_soft: Rgba8,
    pub status_error: Rgba8,
    pub status_error_soft: Rgba8,
    pub status_talkback: Rgba8,
    pub status_talkback_soft: Rgba8,
    pub lcd_bg: Rgba8,
    pub lcd_border: Rgba8,
    pub lcd_digits: Rgba8,
    pub lcd_label: Rgba8,
    pub cue_accents: [Rgba8; 4],
}

impl HeadphoneCueColors {
    #[must_use]
    pub const fn for_theme(theme_id: DawThemeId) -> Self {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let legacy_palette = StudioThemePalette::for_theme(theme_id.to_legacy_studio_theme_id());
        let cue_accents = [
            tokens.tracks[0].accent_bar,
            tokens.tracks[2].accent_bar,
            tokens.tracks[4].accent_bar,
            tokens.tracks[6].accent_bar,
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
            curve_direct: tokens.lcd.primary_digits,
            curve_crossfeed: tokens.lcd.secondary_label,
            curve_reference: tokens.border.strong,
            grid_major: tokens.timeline.grid_bar,
            grid_minor: tokens.timeline.grid_beat,
            meter_bg: tokens.acoustic_meter.track_bg,
            meter_green: tokens.acoustic_meter.green,
            meter_amber: tokens.acoustic_meter.yellow,
            meter_red: tokens.acoustic_meter.red,
            meter_peak: tokens.acoustic_meter.peak_hold,
            status_success: tokens.status.success,
            status_success_soft: tokens.status.success_soft,
            status_warning: tokens.status.warning,
            status_warning_soft: tokens.status.warning_soft,
            status_error: tokens.status.error,
            status_error_soft: tokens.status.error_soft,
            status_talkback: legacy_palette.status.collab_diff,
            status_talkback_soft: legacy_palette.status.collab_diff_soft,
            lcd_bg: tokens.lcd.background,
            lcd_border: tokens.lcd.border,
            lcd_digits: tokens.lcd.primary_digits,
            lcd_label: tokens.lcd.secondary_label,
            cue_accents,
        }
    }

    #[must_use]
    pub const fn for_studio_theme(theme_id: StudioThemeId) -> Self {
        Self::for_theme(DawThemeId::from_studio_theme_id(theme_id))
    }

    #[must_use]
    pub const fn cue_accent(&self, cue_index: usize) -> Rgba8 {
        self.cue_accents[cue_index % 4]
    }

    #[must_use]
    pub const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }
}
