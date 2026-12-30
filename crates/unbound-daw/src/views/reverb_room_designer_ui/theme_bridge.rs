use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::palette::{Rgba8, StudioThemePalette};
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomDesignerColors {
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
    pub source_fill: Rgba8,
    pub source_ring: Rgba8,
    pub listener_fill: Rgba8,
    pub listener_ring: Rgba8,
    pub direct_ray: Rgba8,
    pub reflection_ray: Rgba8,
    pub wall_highlight: Rgba8,
    pub bar_low: Rgba8,
    pub bar_mid: Rgba8,
    pub bar_high: Rgba8,
    pub slider_track: Rgba8,
    pub slider_fill: Rgba8,
    pub meter_track: Rgba8,
    pub meter_green: Rgba8,
    pub meter_yellow: Rgba8,
    pub meter_red: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub status_error: Rgba8,
}

impl RoomDesignerColors {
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
            source_fill: tokens.timeline.playhead,
            source_ring: tokens.status.warning,
            listener_fill: tokens.accent.primary,
            listener_ring: tokens.tracks[3].accent_bar,
            direct_ray: tokens.waveform.envelope_line,
            reflection_ray: legacy.status.collab_diff,
            wall_highlight: tokens.tracks[7].accent_bar,
            bar_low: tokens.acoustic_meter.green,
            bar_mid: tokens.acoustic_meter.yellow,
            bar_high: tokens.acoustic_meter.red,
            slider_track: tokens.acoustic_meter.track_bg,
            slider_fill: tokens.accent.primary,
            meter_track: tokens.acoustic_meter.track_bg,
            meter_green: tokens.acoustic_meter.green,
            meter_yellow: tokens.acoustic_meter.yellow,
            meter_red: tokens.acoustic_meter.red,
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
    pub fn absorption_bar_color(&self, alpha: f64) -> Rgba8 {
        let t = if alpha.is_finite() {
            alpha.clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        if t < 0.5 {
            blend_rgba8(self.bar_low, self.bar_mid, t * 2.0)
        } else {
            blend_rgba8(self.bar_mid, self.bar_high, (t - 0.5) * 2.0)
        }
    }

    #[must_use]
    pub fn rt60_bar_color(&self, rt60_s: f64) -> Rgba8 {
        let t = if rt60_s.is_finite() {
            (rt60_s / 4.5).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        blend_rgba8(self.accent_primary, self.wall_highlight, t)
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
