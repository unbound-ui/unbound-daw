use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens, tokens_for};
use crate::views::vocal_pitch_blob_canvas_ui::state::VOCAL_BLOB_CANVAS_VOICE_LAYERS;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VocalPitchBlobCanvasColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub plot_bg: Rgba8,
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
    pub white_key_bg: Rgba8,
    pub black_key_bg: Rgba8,
    pub scale_indicator: Rgba8,
    pub octave_line: Rgba8,
    pub beat_grid_line: Rgba8,
    pub blob_body_fill: Rgba8,
    pub blob_selected_fill: Rgba8,
    pub blob_locked_stroke: Rgba8,
    pub raw_pitch_curve: Rgba8,
    pub corrected_pitch_curve: Rgba8,
    pub sibilance_zone: Rgba8,
    pub breath_zone: Rgba8,
    pub handle_center: Rgba8,
    pub handle_drift: Rgba8,
    pub handle_vibrato: Rgba8,
    pub handle_formant: Rgba8,
    pub harmony_voices: [Rgba8; VOCAL_BLOB_CANVAS_VOICE_LAYERS],
}

impl VocalPitchBlobCanvasColors {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            plot_bg: tokens.surface.canvas,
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
            white_key_bg: tokens.surface.card,
            black_key_bg: tokens.surface.panel,
            scale_indicator: tokens.accent.primary,
            octave_line: tokens.border.strong,
            beat_grid_line: tokens.border.subtle,
            blob_body_fill: tokens.tracks[0].accent_bar,
            blob_selected_fill: tokens.accent.primary,
            blob_locked_stroke: tokens.status.warning,
            raw_pitch_curve: tokens.text.secondary,
            corrected_pitch_curve: tokens.accent.primary,
            sibilance_zone: tokens.status.warning,
            breath_zone: tokens.tracks[9].accent_bar,
            handle_center: tokens.accent.primary,
            handle_drift: tokens.status.success,
            handle_vibrato: tokens.status.warning,
            handle_formant: tokens.timeline.playhead,
            harmony_voices: [
                tokens.tracks[2].accent_bar,
                tokens.tracks[4].accent_bar,
                tokens.tracks[7].accent_bar,
                tokens.tracks[10].accent_bar,
            ],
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
    pub const fn voice_color(&self, voice_index: u8) -> Rgba8 {
        self.harmony_voices[(voice_index as usize) % VOCAL_BLOB_CANVAS_VOICE_LAYERS]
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
