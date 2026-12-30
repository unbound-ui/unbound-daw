use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::palette::{Rgba8, StudioThemePalette};
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuitarTablatureStyle {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub header_bg: Rgba8,
    pub staff_bg: Rgba8,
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
    pub string_line_treble: Rgba8,
    pub string_line_bass: Rgba8,
    pub barline: Rgba8,
    pub playhead: Rgba8,
    pub bend_curve: Rgba8,
    pub legato_arc: Rgba8,
    pub palm_mute_line: Rgba8,
    pub strum_arrow: Rgba8,
    pub rhythm_stem: Rgba8,
    pub chord_dot: Rgba8,
    pub slider_track: Rgba8,
    pub slider_fill: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
}

impl GuitarTablatureStyle {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        let legacy = StudioThemePalette::for_theme(tokens.id.to_legacy_studio_theme_id());
        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            header_bg: tokens.surface.panel,
            staff_bg: tokens.surface.canvas,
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
            string_line_treble: tokens.timeline.grid_beat,
            string_line_bass: tokens.timeline.grid_bar,
            barline: tokens.border.strong,
            playhead: tokens.timeline.playhead,
            bend_curve: tokens.status.warning,
            legato_arc: tokens.tracks[3].accent_bar,
            palm_mute_line: legacy.status.collab_diff,
            strum_arrow: tokens.acoustic_meter.green,
            rhythm_stem: tokens.text.secondary,
            chord_dot: tokens.accent.primary,
            slider_track: tokens.acoustic_meter.track_bg,
            slider_fill: tokens.accent.primary,
            status_success: tokens.status.success,
            status_warning: tokens.status.warning,
        }
    }

    #[must_use]
    pub const fn from_theme(theme_id: DawThemeId) -> Self {
        Self::from_tokens(StudioThemeTokens::for_theme(theme_id))
    }

    #[must_use]
    pub const fn from_studio_theme(theme_id: StudioThemeId) -> Self {
        Self::from_theme(DawThemeId::from_studio_theme_id(theme_id))
    }

    #[must_use]
    pub const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }

    #[must_use]
    pub fn string_color(&self, string_index: u8, string_count: u8) -> Rgba8 {
        let denom = f32::from(string_count.saturating_sub(1).max(1));
        let t = (f32::from(string_index) / denom).clamp(0.0, 1.0);
        blend_rgba8(self.string_line_treble, self.string_line_bass, t)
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
