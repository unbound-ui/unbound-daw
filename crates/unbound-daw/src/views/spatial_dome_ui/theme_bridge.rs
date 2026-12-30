use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::palette::{Rgba8, StudioThemePalette};
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpatialDomeColors {
    pub theme_id: DawThemeId,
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
    pub accent_soft: Rgba8,
    pub selection_fill: Rgba8,
    pub selection_border: Rgba8,
    pub grid_major: Rgba8,
    pub grid_minor: Rgba8,
    pub dome_surface: Rgba8,
    pub listener_fill: Rgba8,
    pub anchor_fill: Rgba8,
    pub anchor_lfe: Rgba8,
    pub drop_line: Rgba8,
    pub trajectory_primary: Rgba8,
    pub trajectory_secondary: Rgba8,
    pub playhead: Rgba8,
    pub ruler_bg: Rgba8,
    pub ruler_text: Rgba8,
    pub lcd_bg: Rgba8,
    pub lcd_border: Rgba8,
    pub lcd_digits: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub status_error: Rgba8,
    pub track_swatches: [Rgba8; 12],
}

impl SpatialDomeColors {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        let legacy = StudioThemePalette::for_theme(tokens.id.to_legacy_studio_theme_id());
        let track_swatches = [
            tokens.tracks[0].accent_bar,
            tokens.tracks[1].accent_bar,
            tokens.tracks[2].accent_bar,
            tokens.tracks[3].accent_bar,
            tokens.tracks[4].accent_bar,
            tokens.tracks[5].accent_bar,
            tokens.tracks[6].accent_bar,
            tokens.tracks[7].accent_bar,
            tokens.tracks[8].accent_bar,
            tokens.tracks[9].accent_bar,
            tokens.tracks[10].accent_bar,
            tokens.tracks[11].accent_bar,
        ];
        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            overlay_bg: tokens.surface.overlay,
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
            dome_surface: tokens.surface.panel,
            listener_fill: tokens.accent.primary,
            anchor_fill: tokens.waveform.envelope_node,
            anchor_lfe: tokens.status.warning,
            drop_line: tokens.border.strong,
            trajectory_primary: tokens.waveform.envelope_line,
            trajectory_secondary: legacy.status.collab_diff,
            playhead: tokens.timeline.playhead,
            ruler_bg: tokens.timeline.ruler_bg,
            ruler_text: tokens.timeline.ruler_text,
            lcd_bg: tokens.lcd.background,
            lcd_border: tokens.lcd.border,
            lcd_digits: tokens.lcd.primary_digits,
            status_success: tokens.status.success,
            status_warning: tokens.status.warning,
            status_error: tokens.status.error,
            track_swatches,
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
    pub fn object_color(&self, color_slot: usize) -> Rgba8 {
        self.track_swatches[color_slot % self.track_swatches.len()]
    }

    #[must_use]
    pub fn elevation_tint(&self, elevation_deg: f64) -> Rgba8 {
        let t = if elevation_deg.is_finite() {
            ((elevation_deg + 90.0) / 180.0).clamp(0.0, 1.0) as f32
        } else {
            0.5
        };
        blend_rgba8(self.trajectory_secondary, self.accent_primary, t)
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
