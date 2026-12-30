use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::palette::{Rgba8, StudioThemePalette};
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RtpcPanelColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub header_bg: Rgba8,
    pub row_alt_bg: Rgba8,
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
    pub lcd_bg: Rgba8,
    pub lcd_border: Rgba8,
    pub lcd_digits: Rgba8,
    pub fader_track: Rgba8,
    pub fader_fill: Rgba8,
    pub fader_target_cursor: Rgba8,
    pub fader_smooth_cursor: Rgba8,
    pub curve_line: Rgba8,
    pub curve_grid: Rgba8,
    pub state_active_bg: Rgba8,
    pub state_active_border: Rgba8,
    pub switch_active_bg: Rgba8,
    pub switch_active_border: Rgba8,
    pub stinger_queued: Rgba8,
    pub stinger_playing: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub status_error: Rgba8,
    pub bridge_badge: Rgba8,
}

impl RtpcPanelColors {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        let legacy = StudioThemePalette::for_theme(tokens.id.to_legacy_studio_theme_id());
        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            header_bg: tokens.surface.panel,
            row_alt_bg: tokens.surface.overlay,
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
            lcd_bg: tokens.lcd.background,
            lcd_border: tokens.lcd.border,
            lcd_digits: tokens.lcd.primary_digits,
            fader_track: tokens.acoustic_meter.track_bg,
            fader_fill: tokens.accent.primary,
            fader_target_cursor: tokens.timeline.playhead,
            fader_smooth_cursor: tokens.acoustic_meter.green,
            curve_line: tokens.waveform.envelope_line,
            curve_grid: tokens.timeline.grid_beat,
            state_active_bg: tokens.accent.selection_fill,
            state_active_border: tokens.accent.selection_border,
            switch_active_bg: tokens.accent.soft,
            switch_active_border: tokens.tracks[3].accent_bar,
            stinger_queued: tokens.status.warning,
            stinger_playing: tokens.status.success,
            status_success: tokens.status.success,
            status_warning: tokens.status.warning,
            status_error: tokens.status.error,
            bridge_badge: legacy.status.collab_diff,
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
