use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens, tokens_for};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VocalAlignPalette {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub strip_bg: Rgba8,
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
    pub guide_waveform_fill: Rgba8,
    pub guide_waveform_stroke: Rgba8,
    pub dub_aligned_fill: Rgba8,
    pub dub_aligned_stroke: Rgba8,
    pub dub_raw_overlay: Rgba8,
    pub stretch_curve_line: Rgba8,
    pub pitch_curve_line: Rgba8,
    pub anchor_default: Rgba8,
    pub anchor_selected: Rgba8,
    pub anchor_locked: Rgba8,
    pub grid_line: Rgba8,
    pub heatmap_tiers: [Rgba8; 5],
    pub status_readonly_bg: Rgba8,
    pub status_readonly_text: Rgba8,
}

impl VocalAlignPalette {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            strip_bg: tokens.surface.panel,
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
            guide_waveform_fill: tokens.tracks[0].accent_bar,
            guide_waveform_stroke: tokens.waveform.peak_stroke,
            dub_aligned_fill: tokens.accent.primary,
            dub_aligned_stroke: tokens.waveform.envelope_line,
            dub_raw_overlay: tokens.text.secondary,
            stretch_curve_line: tokens.status.success,
            pitch_curve_line: tokens.tracks[4].accent_bar,
            anchor_default: tokens.timeline.playhead,
            anchor_selected: tokens.accent.primary,
            anchor_locked: tokens.status.warning,
            grid_line: tokens.timeline.grid_beat,
            heatmap_tiers: [
                tokens.acoustic_meter.green,
                tokens.status.success,
                tokens.acoustic_meter.yellow,
                tokens.status.warning,
                tokens.status.error,
            ],
            status_readonly_bg: tokens.status.warning_soft,
            status_readonly_text: tokens.status.warning,
        }
    }

    #[must_use]
    pub const fn for_theme(theme_id: DawThemeId) -> Self {
        Self::from_tokens(tokens_for(theme_id))
    }

    #[must_use]
    pub const fn for_studio_theme(theme_id: StudioThemeId) -> Self {
        Self::for_theme(DawThemeId::from_studio_theme_id(theme_id))
    }

    #[must_use]
    pub fn heatmap_color_for_offset_ms(&self, offset_ms: f32) -> Rgba8 {
        let abs_ms = if offset_ms.is_finite() {
            offset_ms.abs()
        } else {
            0.0
        };
        if abs_ms <= 2.0 {
            self.heatmap_tiers[0]
        } else if abs_ms <= 5.0 {
            self.heatmap_tiers[1]
        } else if abs_ms <= 15.0 {
            self.heatmap_tiers[2]
        } else if abs_ms <= 40.0 {
            self.heatmap_tiers[3]
        } else {
            self.heatmap_tiers[4]
        }
    }

    #[must_use]
    pub const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }

    #[must_use]
    pub const fn draw2d_alpha(color: Rgba8, alpha: u8) -> Draw2dColor {
        color.with_alpha(alpha).to_draw2d()
    }
}
