use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens, tokens_for};

use super::state::DRUM_PIECE_COUNT;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AcousticDrumStageColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub overlay_bg: Rgba8,
    pub plot_bg: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_disabled: Rgba8,
    pub text_on_accent: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub border_control: Rgba8,
    pub border_divider: Rgba8,
    pub focus_ring: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_hover: Rgba8,
    pub accent_soft: Rgba8,
    pub selection_fill: Rgba8,
    pub selection_border: Rgba8,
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
    pub waveform_stroke: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub status_error: Rgba8,
    pub track_fills: [Rgba8; DRUM_PIECE_COUNT],
    pub track_accents: [Rgba8; DRUM_PIECE_COUNT],
    pub track_borders: [Rgba8; DRUM_PIECE_COUNT],
    pub track_labels: [Rgba8; DRUM_PIECE_COUNT],
}

impl AcousticDrumStageColors {
    #[must_use]
    pub fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        let mut track_fills = [tokens.surface.card; DRUM_PIECE_COUNT];
        let mut track_accents = [tokens.accent.primary; DRUM_PIECE_COUNT];
        let mut track_borders = [tokens.border.strong; DRUM_PIECE_COUNT];
        let mut track_labels = [tokens.text.primary; DRUM_PIECE_COUNT];
        let mut idx = 0usize;
        while idx < DRUM_PIECE_COUNT {
            let track = &tokens.tracks[idx];
            track_fills[idx] = track.fill;
            track_accents[idx] = track.accent_bar;
            track_borders[idx] = track.border;
            track_labels[idx] = track.label_on_fill;
            idx += 1;
        }
        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            overlay_bg: tokens.surface.overlay,
            plot_bg: tokens.acoustic_meter.track_bg,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_disabled: tokens.text.disabled,
            text_on_accent: tokens.text.on_accent,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            border_control: tokens.border.control_border,
            border_divider: tokens.border.divider,
            focus_ring: tokens.border.focus_ring,
            accent_primary: tokens.accent.primary,
            accent_hover: tokens.accent.hover,
            accent_soft: tokens.accent.soft,
            selection_fill: tokens.accent.selection_fill,
            selection_border: tokens.accent.selection_border,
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
            waveform_stroke: tokens.waveform.peak_stroke,
            status_success: tokens.status.success,
            status_warning: tokens.status.warning,
            status_error: tokens.status.error,
            track_fills,
            track_accents,
            track_borders,
            track_labels,
        }
    }

    #[must_use]
    pub fn for_theme(theme_id: DawThemeId) -> Self {
        let tokens = tokens_for(theme_id);
        Self::from_tokens(tokens)
    }

    #[must_use]
    pub const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }

    #[must_use]
    pub const fn draw2d_alpha(color: Rgba8, alpha: u8) -> Draw2dColor {
        color.with_alpha(alpha).to_draw2d()
    }

    #[must_use]
    pub fn best_readable_text_on(&self, bg: Rgba8) -> Rgba8 {
        let candidates = [
            self.text_primary,
            self.text_on_accent,
            self.canvas_bg,
            self.panel_bg,
        ];
        let mut best = candidates[0];
        let mut best_ratio = contrast_ratio(best, bg);
        let mut idx = 1usize;
        while idx < candidates.len() {
            let ratio = contrast_ratio(candidates[idx], bg);
            if ratio > best_ratio {
                best = candidates[idx];
                best_ratio = ratio;
            }
            idx += 1;
        }
        best
    }

    #[must_use]
    pub fn heat_color_for_energy(&self, energy: f32) -> Rgba8 {
        let safe = if energy.is_finite() {
            energy.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if safe < 0.08 {
            self.meter_track_bg
        } else if safe < 0.25 {
            self.meter_segment_off
        } else if safe < 0.55 {
            self.meter_green
        } else if safe < 0.78 {
            self.meter_yellow
        } else if safe < 0.92 {
            self.meter_red
        } else {
            self.meter_clip
        }
    }

    #[must_use]
    pub fn border_contrast_color(&self, bg: Rgba8) -> Rgba8 {
        let candidates = [
            self.border_strong,
            self.border_control,
            self.focus_ring,
            self.text_secondary,
        ];
        for candidate in candidates {
            if contrast_ratio(candidate, bg) >= 3.0 {
                return candidate;
            }
        }
        self.text_primary
    }

    #[must_use]
    pub fn audit_wcag_contrast(&self) -> bool {
        let body_min = self.theme_id.min_body_contrast_ratio();
        let ui_min = self.theme_id.min_ui_contrast_ratio().max(3.0);
        let panel_border = self.border_contrast_color(self.panel_bg);
        let card_border = self.border_contrast_color(self.card_bg);
        contrast_ratio(self.text_primary, self.panel_bg) >= body_min
            && contrast_ratio(self.text_primary, self.card_bg) >= body_min
            && contrast_ratio(self.text_primary, self.canvas_bg) >= body_min
            && contrast_ratio(self.text_primary, self.plot_bg) >= body_min
            && contrast_ratio(
                self.best_readable_text_on(self.accent_primary),
                self.accent_primary,
            ) >= body_min
            && contrast_ratio(panel_border, self.panel_bg) >= ui_min
            && contrast_ratio(card_border, self.card_bg) >= ui_min
    }
}
