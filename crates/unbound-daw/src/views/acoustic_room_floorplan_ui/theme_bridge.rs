use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AcousticFloorplanColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub plot_bg: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub control_border: Rgba8,
    pub focus_ring: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_on_accent: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_hover: Rgba8,
    pub accent_soft: Rgba8,
    pub selection_fill: Rgba8,
    pub selection_border: Rgba8,
    pub grid_major: Rgba8,
    pub grid_minor: Rgba8,
    pub lcd_bg: Rgba8,
    pub lcd_border: Rgba8,
    pub lcd_digits: Rgba8,
    pub source_marker: Rgba8,
    pub source_ring: Rgba8,
    pub listener_marker: Rgba8,
    pub listener_ring: Rgba8,
    pub direct_ray: Rgba8,
    pub first_order_ray: Rgba8,
    pub higher_order_ray: Rgba8,
    pub wall_high_absorption: Rgba8,
    pub wall_mid_absorption: Rgba8,
    pub wall_low_absorption: Rgba8,
    pub spectrum_near: Rgba8,
    pub spectrum_mid: Rgba8,
    pub spectrum_far: Rgba8,
    pub meter_track: Rgba8,
    pub meter_green: Rgba8,
    pub meter_yellow: Rgba8,
    pub meter_red: Rgba8,
    pub meter_peak: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub status_error: Rgba8,
}

impl AcousticFloorplanColors {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            plot_bg: tokens.surface.canvas,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            control_border: tokens.border.control_border,
            focus_ring: tokens.border.focus_ring,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_on_accent: tokens.text.on_accent,
            accent_primary: tokens.accent.primary,
            accent_hover: tokens.accent.hover,
            accent_soft: tokens.accent.soft,
            selection_fill: tokens.accent.selection_fill,
            selection_border: tokens.accent.selection_border,
            grid_major: tokens.timeline.grid_bar,
            grid_minor: tokens.timeline.grid_beat,
            lcd_bg: tokens.lcd.background,
            lcd_border: tokens.lcd.border,
            lcd_digits: tokens.lcd.primary_digits,
            source_marker: tokens.timeline.playhead,
            source_ring: tokens.border.focus_ring,
            listener_marker: tokens.waveform.peak_stroke,
            listener_ring: tokens.waveform.envelope_line,
            direct_ray: tokens.waveform.envelope_line,
            first_order_ray: tokens.waveform.peak_stroke,
            higher_order_ray: tokens.border.strong,
            wall_high_absorption: tokens.status.success,
            wall_mid_absorption: tokens.status.warning,
            wall_low_absorption: tokens.status.error,
            spectrum_near: tokens.waveform.envelope_line,
            spectrum_mid: tokens.waveform.peak_stroke,
            spectrum_far: tokens.border.focus_ring,
            meter_track: tokens.acoustic_meter.track_bg,
            meter_green: tokens.acoustic_meter.green,
            meter_yellow: tokens.acoustic_meter.yellow,
            meter_red: tokens.acoustic_meter.red,
            meter_peak: tokens.acoustic_meter.peak_hold,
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
    pub const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }

    #[must_use]
    pub const fn wall_color_for_absorption(&self, avg_alpha: f64) -> Rgba8 {
        if avg_alpha >= 0.55 {
            self.wall_high_absorption
        } else if avg_alpha >= 0.22 {
            self.wall_mid_absorption
        } else {
            self.wall_low_absorption
        }
    }

    #[must_use]
    pub const fn spectrum_color_for_depth(&self, slice_index: usize, slice_count: usize) -> Rgba8 {
        if slice_count <= 1 {
            return self.spectrum_near;
        }
        let third = slice_count / 3;
        if slice_index <= third {
            self.spectrum_near
        } else if slice_index <= third * 2 {
            self.spectrum_mid
        } else {
            self.spectrum_far
        }
    }

    #[must_use]
    pub const fn meter_color_for_db(&self, db: f32) -> Rgba8 {
        if db >= -6.0 {
            self.meter_red
        } else if db >= -18.0 {
            self.meter_yellow
        } else {
            self.meter_green
        }
    }
}
