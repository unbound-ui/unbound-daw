use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::palette::{Rgba8, StudioThemePalette};
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdaptiveGraphColors {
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
    pub playhead: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub status_warning_soft: Rgba8,
    pub status_error: Rgba8,
    pub status_error_soft: Rgba8,
    pub bridge_accent: Rgba8,
    pub source_lane_fill: Rgba8,
    pub dest_lane_fill: Rgba8,
    pub meter_track_bg: Rgba8,
    pub meter_segment_off: Rgba8,
    pub meter_green: Rgba8,
    pub meter_yellow: Rgba8,
    pub meter_red: Rgba8,
    pub meter_peak_hold: Rgba8,
    pub track_accents: [Rgba8; 8],
}

impl AdaptiveGraphColors {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        let legacy = StudioThemePalette::for_theme(tokens.id.to_legacy_studio_theme_id());
        let track_accents = [
            tokens.tracks[0].accent_bar,
            tokens.tracks[1].accent_bar,
            tokens.tracks[2].accent_bar,
            tokens.tracks[3].accent_bar,
            tokens.tracks[4].accent_bar,
            tokens.tracks[5].accent_bar,
            tokens.tracks[6].accent_bar,
            tokens.tracks[7].accent_bar,
        ];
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
            playhead: tokens.timeline.playhead,
            status_success: tokens.status.success,
            status_warning: tokens.status.warning,
            status_warning_soft: tokens.status.warning_soft,
            status_error: tokens.status.error,
            status_error_soft: legacy.status.error_soft,
            bridge_accent: legacy.status.collab_diff,
            source_lane_fill: tokens.tracks[1].accent_bar,
            dest_lane_fill: tokens.tracks[3].accent_bar,
            meter_track_bg: tokens.acoustic_meter.track_bg,
            meter_segment_off: tokens.acoustic_meter.segment_off,
            meter_green: tokens.acoustic_meter.green,
            meter_yellow: tokens.acoustic_meter.yellow,
            meter_red: tokens.acoustic_meter.red,
            meter_peak_hold: tokens.acoustic_meter.peak_hold,
            track_accents,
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
    pub const fn track_accent(&self, index: usize) -> Rgba8 {
        self.track_accents[index % 8]
    }

    #[must_use]
    pub fn card_shadow(&self) -> Rgba8 {
        match self.theme_id {
            DawThemeId::Light => blend_rgba8(self.canvas_bg, self.border_strong, 0.35),
            _ => blend_rgba8(self.canvas_bg, self.plot_bg, 0.5).with_alpha(160),
        }
    }

    #[must_use]
    pub fn soft_tint(&self, base: Rgba8, accent: Rgba8, ratio: f32) -> Rgba8 {
        blend_rgba8(base, accent, ratio)
    }

    #[must_use]
    pub fn meter_color(&self, level_norm: f32) -> Rgba8 {
        let clamped = if level_norm.is_finite() {
            level_norm.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if clamped < 0.65 {
            self.meter_green
        } else if clamped < 0.88 {
            self.meter_yellow
        } else {
            self.meter_red
        }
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
