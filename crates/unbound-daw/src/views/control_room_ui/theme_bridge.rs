use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::palette::{Rgba8, StudioThemePalette};
use crate::views::studio_theme::preset::StudioThemeId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlRoomColors {
    pub theme_id: StudioThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub overlay_bg: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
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
    pub lcd_bg: Rgba8,
    pub lcd_border: Rgba8,
    pub lcd_digits: Rgba8,
    pub lcd_label: Rgba8,
    pub lcd_glow: Rgba8,
    pub meter_track: Rgba8,
    pub meter_off: Rgba8,
    pub meter_green: Rgba8,
    pub meter_amber: Rgba8,
    pub meter_red: Rgba8,
    pub meter_peak_hold: Rgba8,
    pub meter_scale_text: Rgba8,
    pub status_success: Rgba8,
    pub status_success_soft: Rgba8,
    pub status_warning: Rgba8,
    pub status_warning_soft: Rgba8,
    pub status_error: Rgba8,
    pub status_error_soft: Rgba8,
    pub status_info: Rgba8,
    pub status_info_soft: Rgba8,
    pub band_sub: Rgba8,
    pub band_low_mid: Rgba8,
    pub band_high_mid: Rgba8,
    pub band_air: Rgba8,
}

impl ControlRoomColors {
    pub const fn for_theme(theme_id: StudioThemeId) -> Self {
        let palette = StudioThemePalette::for_theme(theme_id);
        Self {
            theme_id,
            canvas_bg: palette.surface.sunken,
            panel_bg: palette.surface.base,
            card_bg: palette.surface.raised,
            overlay_bg: palette.surface.overlay,
            border_subtle: palette.border.subtle,
            border_strong: palette.border.strong,
            focus_ring: palette.border.focus_ring,
            text_primary: palette.text.primary,
            text_secondary: palette.text.secondary,
            text_disabled: palette.text.disabled,
            text_on_accent: palette.text.on_accent,
            accent_primary: palette.accent.primary,
            accent_hover: palette.accent.hover,
            accent_soft: palette.accent.soft,
            selection_fill: palette.accent.selection_fill,
            selection_border: palette.accent.selection_border,
            lcd_bg: palette.lcd.background,
            lcd_border: palette.lcd.border,
            lcd_digits: palette.lcd.primary_digits,
            lcd_label: palette.lcd.secondary_label,
            lcd_glow: palette.lcd.active_glow,
            meter_track: palette.meter.track_bg,
            meter_off: palette.meter.segment_off,
            meter_green: palette.meter.green,
            meter_amber: palette.meter.amber,
            meter_red: palette.meter.red,
            meter_peak_hold: palette.meter.peak_hold,
            meter_scale_text: palette.meter.scale_text,
            status_success: palette.status.success,
            status_success_soft: palette.status.success_soft,
            status_warning: palette.status.warning,
            status_warning_soft: palette.status.warning_soft,
            status_error: palette.status.error,
            status_error_soft: palette.status.error_soft,
            status_info: palette.status.collab_diff,
            status_info_soft: palette.status.collab_diff_soft,
            band_sub: palette.tracks[0].fill,
            band_low_mid: palette.tracks[1].fill,
            band_high_mid: palette.tracks[2].fill,
            band_air: palette.tracks[3].fill,
        }
    }

    pub const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }
}
