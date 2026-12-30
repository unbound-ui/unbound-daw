use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::palette::{Rgba8, StudioThemePalette};
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IrCanvasColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub header_bg: Rgba8,
    pub plot_bg: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub focus_ring: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_disabled: Rgba8,
    pub text_on_accent: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub selection_fill: Rgba8,
    pub selection_border: Rgba8,
    pub grid_major: Rgba8,
    pub grid_minor: Rgba8,
    pub lcd_bg: Rgba8,
    pub lcd_border: Rgba8,
    pub lcd_digits: Rgba8,
    pub waveform_left_fill: Rgba8,
    pub waveform_right_fill: Rgba8,
    pub waveform_peak_stroke: Rgba8,
    pub amp_envelope_line: Rgba8,
    pub amp_envelope_node: Rgba8,
    pub filter_envelope_line: Rgba8,
    pub filter_envelope_node: Rgba8,
    pub early_late_divider: Rgba8,
    pub early_zone_tint: Rgba8,
    pub pre_delay_tint: Rgba8,
    pub waterfall_low_energy: Rgba8,
    pub waterfall_mid_energy: Rgba8,
    pub waterfall_high_energy: Rgba8,
    pub waterfall_skirt_base: Rgba8,
    pub meter_track_bg: Rgba8,
    pub meter_segment_off: Rgba8,
    pub meter_green: Rgba8,
    pub meter_yellow: Rgba8,
    pub meter_red: Rgba8,
    pub meter_peak_hold: Rgba8,
    pub ducking_bar: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub status_error: Rgba8,
}

impl IrCanvasColors {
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
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            focus_ring: tokens.border.focus_ring,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_disabled: tokens.text.disabled,
            text_on_accent: tokens.text.on_accent,
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            selection_fill: tokens.accent.selection_fill,
            selection_border: tokens.accent.selection_border,
            grid_major: tokens.timeline.grid_bar,
            grid_minor: tokens.timeline.grid_beat,
            lcd_bg: tokens.lcd.background,
            lcd_border: tokens.lcd.border,
            lcd_digits: tokens.lcd.primary_digits,
            waveform_left_fill: tokens.waveform.fill,
            waveform_right_fill: tokens.tracks[3].accent_bar,
            waveform_peak_stroke: tokens.waveform.peak_stroke,
            amp_envelope_line: tokens.waveform.envelope_line,
            amp_envelope_node: tokens.waveform.envelope_node,
            filter_envelope_line: legacy.status.collab_diff,
            filter_envelope_node: tokens.tracks[7].accent_bar,
            early_late_divider: tokens.timeline.playhead,
            early_zone_tint: tokens.accent.selection_fill,
            pre_delay_tint: tokens.status.warning_soft,
            waterfall_low_energy: tokens.acoustic_meter.green,
            waterfall_mid_energy: tokens.acoustic_meter.yellow,
            waterfall_high_energy: tokens.acoustic_meter.red,
            waterfall_skirt_base: tokens.surface.panel,
            meter_track_bg: tokens.acoustic_meter.track_bg,
            meter_segment_off: tokens.acoustic_meter.segment_off,
            meter_green: tokens.acoustic_meter.green,
            meter_yellow: tokens.acoustic_meter.yellow,
            meter_red: tokens.acoustic_meter.red,
            meter_peak_hold: tokens.acoustic_meter.peak_hold,
            ducking_bar: tokens.status.warning,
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

    #[must_use]
    pub fn waterfall_ridge_color(&self, depth_norm: f32, peak_energy_norm: f32) -> Rgba8 {
        let energy = peak_energy_norm.clamp(0.0, 1.0);
        let energy_color = if energy < 0.5 {
            blend_rgba8(
                self.waterfall_low_energy,
                self.waterfall_mid_energy,
                energy * 2.0,
            )
        } else {
            blend_rgba8(
                self.waterfall_mid_energy,
                self.waterfall_high_energy,
                (energy - 0.5) * 2.0,
            )
        };
        let depth_fade = (1.0 - depth_norm.clamp(0.0, 1.0)) * 0.45;
        blend_rgba8(energy_color, self.accent_primary, depth_fade)
    }

    #[must_use]
    pub fn waterfall_skirt_color(&self, depth_norm: f32) -> Rgba8 {
        let depth = depth_norm.clamp(0.0, 1.0);
        let base = blend_rgba8(
            self.canvas_bg,
            self.waterfall_skirt_base,
            0.35 + depth * 0.45,
        );
        base.with_alpha(232)
    }
}

#[must_use]
pub fn blend_rgba8(a: Rgba8, b: Rgba8, t: f32) -> Rgba8 {
    let k = if t.is_finite() {
        t.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let inv = 1.0 - k;
    let r = (f32::from(a.r) * inv + f32::from(b.r) * k)
        .round()
        .clamp(0.0, 255.0) as u8;
    let g = (f32::from(a.g) * inv + f32::from(b.g) * k)
        .round()
        .clamp(0.0, 255.0) as u8;
    let bl = (f32::from(a.b) * inv + f32::from(b.b) * k)
        .round()
        .clamp(0.0, 255.0) as u8;
    let al = (f32::from(a.a) * inv + f32::from(b.a) * k)
        .round()
        .clamp(0.0, 255.0) as u8;
    Rgba8::new(r, g, bl, al)
}
