use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::palette::{Rgba8, StudioThemePalette};
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrumTriggerWaveformColors {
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
    pub dry_waveform_fill: Rgba8,
    pub dry_waveform_stroke: Rgba8,
    pub dry_waveform_rms: Rgba8,
    pub replaced_transient_line: Rgba8,
    pub valid_hit_marker: Rgba8,
    pub threshold_line: Rgba8,
    pub hysteresis_fill: Rgba8,
    pub retrigger_guard_fill: Rgba8,
    pub retrigger_guard_border: Rgba8,
    pub suppressed_ghost: Rgba8,
    pub suppressed_ghost_soft: Rgba8,
    pub status_success: Rgba8,
    pub status_success_soft: Rgba8,
    pub status_warning: Rgba8,
    pub status_warning_soft: Rgba8,
    pub status_error: Rgba8,
    pub status_error_soft: Rgba8,
    pub meter_track_bg: Rgba8,
    pub meter_segment_off: Rgba8,
    pub meter_green: Rgba8,
    pub meter_yellow: Rgba8,
    pub meter_red: Rgba8,
    pub band_low: Rgba8,
    pub band_mid: Rgba8,
    pub band_high: Rgba8,
}

impl DrumTriggerWaveformColors {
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
            dry_waveform_fill: tokens.waveform.fill,
            dry_waveform_stroke: tokens.waveform.peak_stroke,
            dry_waveform_rms: tokens.waveform.rms_fill,
            replaced_transient_line: tokens.waveform.envelope_line,
            valid_hit_marker: tokens.accent.primary,
            threshold_line: tokens.timeline.playhead,
            hysteresis_fill: tokens.status.warning_soft,
            retrigger_guard_fill: tokens.timeline.loop_region_fill,
            retrigger_guard_border: tokens.accent.selection_border,
            suppressed_ghost: tokens.status.warning,
            suppressed_ghost_soft: tokens.status.warning_soft,
            status_success: tokens.status.success,
            status_success_soft: tokens.status.success_soft,
            status_warning: tokens.status.warning,
            status_warning_soft: tokens.status.warning_soft,
            status_error: tokens.status.error,
            status_error_soft: legacy.status.error_soft,
            meter_track_bg: tokens.acoustic_meter.track_bg,
            meter_segment_off: tokens.acoustic_meter.segment_off,
            meter_green: tokens.acoustic_meter.green,
            meter_yellow: tokens.acoustic_meter.yellow,
            meter_red: tokens.acoustic_meter.red,
            band_low: tokens.tracks[0].accent_bar,
            band_mid: tokens.tracks[3].accent_bar,
            band_high: tokens.tracks[5].accent_bar,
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

    #[must_use]
    pub fn correlation_color(&self, correlation: f32) -> Rgba8 {
        let clamped = if correlation.is_finite() {
            correlation.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        if clamped >= 0.5 {
            self.status_success
        } else if clamped >= 0.0 {
            self.status_warning
        } else {
            self.status_error
        }
    }

    #[must_use]
    pub fn meter_color(&self, level_norm: f32) -> Rgba8 {
        let clamped = if level_norm.is_finite() {
            level_norm.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if clamped < 0.62 {
            self.meter_green
        } else if clamped < 0.85 {
            self.meter_yellow
        } else {
            self.meter_red
        }
    }
}
