use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens, tokens_for};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawbarAcousticGroup {
    Bass,
    Octave,
    Fraction,
}

#[must_use]
pub const fn drawbar_group(index: usize) -> DrawbarAcousticGroup {
    match index {
        0 | 1 => DrawbarAcousticGroup::Bass,
        2 | 3 | 5 | 8 => DrawbarAcousticGroup::Octave,
        _ => DrawbarAcousticGroup::Fraction,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrganCanvasColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub overlay_bg: Rgba8,
    pub plot_bg: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub control_border: Rgba8,
    pub divider: Rgba8,
    pub focus_ring: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_disabled: Rgba8,
    pub text_on_accent: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_hover: Rgba8,
    pub accent_soft: Rgba8,
    pub selection_fill: Rgba8,
    pub selection_border: Rgba8,
    pub grid_major: Rgba8,
    pub grid_minor: Rgba8,
    pub bass_accent: Rgba8,
    pub bass_fill: Rgba8,
    pub octave_accent: Rgba8,
    pub octave_fill: Rgba8,
    pub fraction_accent: Rgba8,
    pub fraction_fill: Rgba8,
    pub horn_color: Rgba8,
    pub drum_color: Rgba8,
    pub mic_sector_color: Rgba8,
    pub transfer_curve: Rgba8,
    pub transfer_linear: Rgba8,
    pub hp_curve: Rgba8,
    pub lp_curve: Rgba8,
    pub meter_track: Rgba8,
    pub meter_green: Rgba8,
    pub meter_yellow: Rgba8,
    pub meter_red: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub status_danger: Rgba8,
}

impl OrganCanvasColors {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            overlay_bg: tokens.surface.overlay,
            plot_bg: tokens.acoustic_meter.track_bg,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            control_border: tokens.border.control_border,
            divider: tokens.border.divider,
            focus_ring: tokens.border.focus_ring,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_disabled: tokens.text.disabled,
            text_on_accent: tokens.text.on_accent,
            accent_primary: tokens.accent.primary,
            accent_hover: tokens.accent.hover,
            accent_soft: tokens.accent.soft,
            selection_fill: tokens.accent.selection_fill,
            selection_border: tokens.accent.selection_border,
            grid_major: tokens.timeline.grid_bar,
            grid_minor: tokens.timeline.grid_beat,
            bass_accent: tokens.tracks[1].accent_bar,
            bass_fill: tokens.tracks[1].fill,
            octave_accent: tokens.tracks[0].accent_bar,
            octave_fill: tokens.tracks[0].fill,
            fraction_accent: tokens.tracks[5].accent_bar,
            fraction_fill: tokens.tracks[5].fill,
            horn_color: tokens.status.warning,
            drum_color: tokens.accent.primary,
            mic_sector_color: tokens.tracks[6].accent_bar,
            transfer_curve: tokens.waveform.peak_stroke,
            transfer_linear: tokens.text.secondary,
            hp_curve: tokens.status.warning,
            lp_curve: tokens.accent.primary,
            meter_track: tokens.acoustic_meter.track_bg,
            meter_green: tokens.acoustic_meter.green,
            meter_yellow: tokens.acoustic_meter.yellow,
            meter_red: tokens.acoustic_meter.red,
            status_success: tokens.status.success,
            status_warning: tokens.status.warning,
            status_danger: tokens.status.error,
        }
    }

    #[must_use]
    pub const fn for_theme(theme_id: DawThemeId) -> Self {
        Self::from_tokens(tokens_for(theme_id))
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
    pub const fn drawbar_accent(&self, index: usize) -> Rgba8 {
        match drawbar_group(index) {
            DrawbarAcousticGroup::Bass => self.bass_accent,
            DrawbarAcousticGroup::Octave => self.octave_accent,
            DrawbarAcousticGroup::Fraction => self.fraction_accent,
        }
    }

    #[must_use]
    pub const fn drawbar_fill(&self, index: usize) -> Rgba8 {
        match drawbar_group(index) {
            DrawbarAcousticGroup::Bass => self.bass_fill,
            DrawbarAcousticGroup::Octave => self.octave_fill,
            DrawbarAcousticGroup::Fraction => self.fraction_fill,
        }
    }

    #[must_use]
    pub fn best_readable_text_on(&self, bg: Rgba8) -> Rgba8 {
        let candidates = [self.text_on_accent, self.text_primary, self.canvas_bg];
        let mut best = self.text_primary;
        let mut best_ratio = contrast_ratio(best, bg);
        for candidate in candidates {
            let ratio = contrast_ratio(candidate, bg);
            if ratio > best_ratio {
                best = candidate;
                best_ratio = ratio;
            }
        }
        best
    }
}
