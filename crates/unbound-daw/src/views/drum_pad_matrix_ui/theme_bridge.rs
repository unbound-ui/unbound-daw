use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{
    DawThemeId, SSOT_TRACK_SWATCH_COUNT, StudioThemeTokens, TrackTokenSwatch,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrumPadMatrixColors {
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
    pub meter_bg: Rgba8,
    pub meter_segment_off: Rgba8,
    pub meter_green: Rgba8,
    pub meter_yellow: Rgba8,
    pub meter_red: Rgba8,
    pub meter_clip: Rgba8,
    pub meter_peak_hold: Rgba8,
    pub waveform_fill: Rgba8,
    pub waveform_peak_stroke: Rgba8,
    pub waveform_rms_fill: Rgba8,
    pub waveform_envelope_line: Rgba8,
    pub waveform_envelope_node: Rgba8,
    pub lcd_bg: Rgba8,
    pub lcd_border: Rgba8,
    pub lcd_digits: Rgba8,
    pub lcd_label: Rgba8,
    pub status_success: Rgba8,
    pub status_success_soft: Rgba8,
    pub status_warning: Rgba8,
    pub status_warning_soft: Rgba8,
    pub status_error: Rgba8,
    pub status_error_soft: Rgba8,
    pub playhead: Rgba8,
    pub tracks: [TrackTokenSwatch; SSOT_TRACK_SWATCH_COUNT],
}

impl DrumPadMatrixColors {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        Self {
            theme_id: tokens.id,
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
            meter_bg: tokens.acoustic_meter.track_bg,
            meter_segment_off: tokens.acoustic_meter.segment_off,
            meter_green: tokens.acoustic_meter.green,
            meter_yellow: tokens.acoustic_meter.yellow,
            meter_red: tokens.acoustic_meter.red,
            meter_clip: tokens.acoustic_meter.clip,
            meter_peak_hold: tokens.acoustic_meter.peak_hold,
            waveform_fill: tokens.waveform.fill,
            waveform_peak_stroke: tokens.waveform.peak_stroke,
            waveform_rms_fill: tokens.waveform.rms_fill,
            waveform_envelope_line: tokens.waveform.envelope_line,
            waveform_envelope_node: tokens.waveform.envelope_node,
            lcd_bg: tokens.lcd.background,
            lcd_border: tokens.lcd.border,
            lcd_digits: tokens.lcd.primary_digits,
            lcd_label: tokens.lcd.secondary_label,
            status_success: tokens.status.success,
            status_success_soft: tokens.status.success_soft,
            status_warning: tokens.status.warning,
            status_warning_soft: tokens.status.warning_soft,
            status_error: tokens.status.error,
            status_error_soft: tokens.status.error_soft,
            playhead: tokens.timeline.playhead,
            tracks: tokens.tracks,
        }
    }

    #[must_use]
    pub const fn for_theme(theme_id: DawThemeId) -> Self {
        Self::from_tokens(StudioThemeTokens::for_theme(theme_id))
    }

    #[must_use]
    pub const fn pad_swatch(&self, pad_index: u8) -> TrackTokenSwatch {
        self.tracks[(pad_index as usize) % SSOT_TRACK_SWATCH_COUNT]
    }

    #[must_use]
    pub const fn meter_level_color(&self, peak: f32) -> Rgba8 {
        if peak >= 0.96 {
            self.meter_clip
        } else if peak >= 0.82 {
            self.meter_red
        } else if peak >= 0.60 {
            self.meter_yellow
        } else {
            self.meter_green
        }
    }

    #[must_use]
    pub const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }
}
