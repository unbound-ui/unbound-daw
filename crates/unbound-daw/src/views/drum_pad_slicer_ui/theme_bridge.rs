use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrumPadSlicerColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub overlay_bg: Rgba8,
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
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub selection_fill: Rgba8,
    pub selection_border: Rgba8,
    pub status_success: Rgba8,
    pub status_success_soft: Rgba8,
    pub status_warning: Rgba8,
    pub status_warning_soft: Rgba8,
    pub status_error: Rgba8,
    pub meter_track_bg: Rgba8,
    pub meter_segment_off: Rgba8,
    pub meter_green: Rgba8,
    pub meter_yellow: Rgba8,
    pub meter_red: Rgba8,
    pub meter_clip: Rgba8,
    pub meter_peak_hold: Rgba8,
    pub meter_scale_text: Rgba8,
    pub grid_bar: Rgba8,
    pub grid_beat: Rgba8,
    pub playhead: Rgba8,
    pub loop_region_fill: Rgba8,
    pub waveform_fill: Rgba8,
    pub waveform_peak_stroke: Rgba8,
    pub waveform_rms_fill: Rgba8,
    pub waveform_envelope_line: Rgba8,
    pub pad_accent_a: Rgba8,
    pub pad_accent_b: Rgba8,
    pub pad_accent_c: Rgba8,
    pub pad_accent_d: Rgba8,
}

impl DrumPadSlicerColors {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            overlay_bg: tokens.surface.overlay,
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
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            selection_fill: tokens.accent.selection_fill,
            selection_border: tokens.accent.selection_border,
            status_success: tokens.status.success,
            status_success_soft: tokens.status.success_soft,
            status_warning: tokens.status.warning,
            status_warning_soft: tokens.status.warning_soft,
            status_error: tokens.status.error,
            meter_track_bg: tokens.acoustic_meter.track_bg,
            meter_segment_off: tokens.acoustic_meter.segment_off,
            meter_green: tokens.acoustic_meter.green,
            meter_yellow: tokens.acoustic_meter.yellow,
            meter_red: tokens.acoustic_meter.red,
            meter_clip: tokens.acoustic_meter.clip,
            meter_peak_hold: tokens.acoustic_meter.peak_hold,
            meter_scale_text: tokens.acoustic_meter.scale_text,
            grid_bar: tokens.timeline.grid_bar,
            grid_beat: tokens.timeline.grid_beat,
            playhead: tokens.timeline.playhead,
            loop_region_fill: tokens.timeline.loop_region_fill,
            waveform_fill: tokens.waveform.fill,
            waveform_peak_stroke: tokens.waveform.peak_stroke,
            waveform_rms_fill: tokens.waveform.rms_fill,
            waveform_envelope_line: tokens.waveform.envelope_line,
            pad_accent_a: tokens.tracks[0].accent_bar,
            pad_accent_b: tokens.tracks[3].accent_bar,
            pad_accent_c: tokens.tracks[6].accent_bar,
            pad_accent_d: tokens.tracks[9].accent_bar,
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
    pub const fn meter_color_for_level(&self, level: f32) -> Rgba8 {
        if level >= 0.92 {
            self.meter_clip
        } else if level >= 0.78 {
            self.meter_red
        } else if level >= 0.52 {
            self.meter_yellow
        } else {
            self.meter_green
        }
    }

    #[must_use]
    pub const fn bank_accent(&self, bank_index: usize) -> Rgba8 {
        match bank_index {
            0 => self.pad_accent_a,
            1 => self.pad_accent_b,
            2 => self.pad_accent_c,
            _ => self.pad_accent_d,
        }
    }
}

fn srgb_channel_to_linear(channel: u8) -> f64 {
    let c = f64::from(channel) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

#[must_use]
pub fn relative_luminance(color: Rgba8) -> f64 {
    let r = srgb_channel_to_linear(color.r);
    let g = srgb_channel_to_linear(color.g);
    let b = srgb_channel_to_linear(color.b);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

#[must_use]
pub fn wcag_contrast_ratio(fg: Rgba8, bg: Rgba8) -> f64 {
    let l1 = relative_luminance(fg);
    let l2 = relative_luminance(bg);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}
