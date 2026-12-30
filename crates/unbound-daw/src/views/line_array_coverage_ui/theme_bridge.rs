use unbound_ui::theme::Token;
use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineArrayCoverageColors {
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
    pub grid_major: Rgba8,
    pub grid_minor: Rgba8,
    pub curve_1khz: Rgba8,
    pub curve_8khz: Rgba8,
    pub polar_stroke: Rgba8,
    pub polar_rear: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub status_error: Rgba8,
    pub cabinet_fill: Rgba8,
    pub cabinet_accent: Rgba8,
}

impl LineArrayCoverageColors {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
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
            grid_major: tokens.timeline.grid_bar,
            grid_minor: tokens.timeline.grid_beat,
            curve_1khz: tokens.waveform.envelope_line,
            curve_8khz: tokens.waveform.peak_stroke,
            polar_stroke: tokens.accent.primary,
            polar_rear: tokens.status.warning,
            status_success: tokens.status.success,
            status_warning: tokens.status.warning,
            status_error: tokens.status.error,
            cabinet_fill: tokens.tracks[0].fill,
            cabinet_accent: tokens.tracks[0].accent_bar,
        }
    }

    #[must_use]
    pub const fn for_theme(theme_id: DawThemeId) -> Self {
        Self::from_tokens(StudioThemeTokens::for_theme(theme_id))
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
    pub const fn transparent() -> Draw2dColor {
        Draw2dColor::Token(Token::NONE)
    }

    #[must_use]
    pub fn spl_heat_color(&self, spl_db: f32) -> Rgba8 {
        let norm = if spl_db.is_finite() {
            ((spl_db - 76.0) / 36.0).clamp(0.0, 1.0)
        } else {
            0.0
        };
        if norm < 0.2 {
            self.meter_segment_off
        } else if norm < 0.45 {
            self.meter_green
        } else if norm < 0.72 {
            self.meter_yellow
        } else if norm < 0.9 {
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
