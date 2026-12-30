use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{
    DawThemeId, SSOT_TRACK_SWATCH_COUNT, StudioThemeTokens, tokens_for,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeckAccentSwatch {
    pub fill: Rgba8,
    pub accent_bar: Rgba8,
    pub border: Rgba8,
    pub label_on_fill: Rgba8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DjTurntableStyle {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub overlay_bg: Rgba8,
    pub lcd_bg: Rgba8,
    pub lcd_border: Rgba8,
    pub lcd_digits: Rgba8,
    pub lcd_secondary: Rgba8,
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
    pub accent_soft: Rgba8,
    pub selection_fill: Rgba8,
    pub selection_border: Rgba8,
    pub phase_lock: Rgba8,
    pub phase_lock_soft: Rgba8,
    pub phase_warn: Rgba8,
    pub phase_warn_soft: Rgba8,
    pub phase_alert: Rgba8,
    pub phase_alert_soft: Rgba8,
    pub slip_ghost: Rgba8,
    pub waveform_low: Rgba8,
    pub waveform_mid: Rgba8,
    pub waveform_high: Rgba8,
    pub waveform_rms: Rgba8,
    pub grid_bar: Rgba8,
    pub grid_beat: Rgba8,
    pub grid_subdivision: Rgba8,
    pub playhead: Rgba8,
    pub loop_fill: Rgba8,
    pub platter_outer: Rgba8,
    pub platter_disc: Rgba8,
    pub platter_groove: Rgba8,
    pub platter_needle: Rgba8,
    pub meter_track: Rgba8,
    pub swatches: [DeckAccentSwatch; SSOT_TRACK_SWATCH_COUNT],
}

impl DjTurntableStyle {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        let swatches = [
            DeckAccentSwatch {
                fill: tokens.tracks[0].fill,
                accent_bar: tokens.tracks[0].accent_bar,
                border: tokens.tracks[0].border,
                label_on_fill: tokens.tracks[0].label_on_fill,
            },
            DeckAccentSwatch {
                fill: tokens.tracks[1].fill,
                accent_bar: tokens.tracks[1].accent_bar,
                border: tokens.tracks[1].border,
                label_on_fill: tokens.tracks[1].label_on_fill,
            },
            DeckAccentSwatch {
                fill: tokens.tracks[2].fill,
                accent_bar: tokens.tracks[2].accent_bar,
                border: tokens.tracks[2].border,
                label_on_fill: tokens.tracks[2].label_on_fill,
            },
            DeckAccentSwatch {
                fill: tokens.tracks[3].fill,
                accent_bar: tokens.tracks[3].accent_bar,
                border: tokens.tracks[3].border,
                label_on_fill: tokens.tracks[3].label_on_fill,
            },
            DeckAccentSwatch {
                fill: tokens.tracks[4].fill,
                accent_bar: tokens.tracks[4].accent_bar,
                border: tokens.tracks[4].border,
                label_on_fill: tokens.tracks[4].label_on_fill,
            },
            DeckAccentSwatch {
                fill: tokens.tracks[5].fill,
                accent_bar: tokens.tracks[5].accent_bar,
                border: tokens.tracks[5].border,
                label_on_fill: tokens.tracks[5].label_on_fill,
            },
            DeckAccentSwatch {
                fill: tokens.tracks[6].fill,
                accent_bar: tokens.tracks[6].accent_bar,
                border: tokens.tracks[6].border,
                label_on_fill: tokens.tracks[6].label_on_fill,
            },
            DeckAccentSwatch {
                fill: tokens.tracks[7].fill,
                accent_bar: tokens.tracks[7].accent_bar,
                border: tokens.tracks[7].border,
                label_on_fill: tokens.tracks[7].label_on_fill,
            },
            DeckAccentSwatch {
                fill: tokens.tracks[8].fill,
                accent_bar: tokens.tracks[8].accent_bar,
                border: tokens.tracks[8].border,
                label_on_fill: tokens.tracks[8].label_on_fill,
            },
            DeckAccentSwatch {
                fill: tokens.tracks[9].fill,
                accent_bar: tokens.tracks[9].accent_bar,
                border: tokens.tracks[9].border,
                label_on_fill: tokens.tracks[9].label_on_fill,
            },
            DeckAccentSwatch {
                fill: tokens.tracks[10].fill,
                accent_bar: tokens.tracks[10].accent_bar,
                border: tokens.tracks[10].border,
                label_on_fill: tokens.tracks[10].label_on_fill,
            },
            DeckAccentSwatch {
                fill: tokens.tracks[11].fill,
                accent_bar: tokens.tracks[11].accent_bar,
                border: tokens.tracks[11].border,
                label_on_fill: tokens.tracks[11].label_on_fill,
            },
        ];

        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            overlay_bg: tokens.surface.overlay,
            lcd_bg: tokens.lcd.background,
            lcd_border: tokens.lcd.border,
            lcd_digits: tokens.lcd.primary_digits,
            lcd_secondary: tokens.lcd.secondary_label,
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
            accent_soft: tokens.accent.soft,
            selection_fill: tokens.accent.selection_fill,
            selection_border: tokens.accent.selection_border,
            phase_lock: tokens.status.success,
            phase_lock_soft: tokens.status.success_soft,
            phase_warn: tokens.status.warning,
            phase_warn_soft: tokens.status.warning_soft,
            phase_alert: tokens.status.error,
            phase_alert_soft: tokens.status.error_soft,
            slip_ghost: tokens.status.collab_diff,
            waveform_low: tokens.tracks[4].accent_bar,
            waveform_mid: tokens.waveform.fill,
            waveform_high: tokens.waveform.peak_stroke,
            waveform_rms: tokens.waveform.rms_fill,
            grid_bar: tokens.timeline.grid_bar,
            grid_beat: tokens.timeline.grid_beat,
            grid_subdivision: tokens.timeline.grid_subdivision,
            playhead: tokens.timeline.playhead,
            loop_fill: tokens.timeline.loop_region_fill,
            platter_outer: tokens.surface.overlay,
            platter_disc: tokens.acoustic_meter.track_bg,
            platter_groove: tokens.border.subtle,
            platter_needle: tokens.waveform.envelope_node,
            meter_track: tokens.acoustic_meter.track_bg,
            swatches,
        }
    }

    #[must_use]
    pub const fn from_theme(theme_id: DawThemeId) -> Self {
        Self::from_tokens(tokens_for(theme_id))
    }

    #[must_use]
    pub const fn deck_swatch(&self, deck_index: usize) -> DeckAccentSwatch {
        match deck_index {
            0 => self.swatches[0],
            1 => self.swatches[8],
            2 => self.swatches[1],
            _ => self.swatches[5],
        }
    }

    #[must_use]
    pub const fn hot_cue_swatch(&self, cue_index: usize) -> DeckAccentSwatch {
        self.swatches[cue_index % SSOT_TRACK_SWATCH_COUNT]
    }

    #[must_use]
    pub const fn phase_color(&self, abs_phase_error: f32) -> Rgba8 {
        if abs_phase_error <= 0.06 {
            self.phase_lock
        } else if abs_phase_error <= 0.18 {
            self.phase_warn
        } else {
            self.phase_alert
        }
    }

    #[must_use]
    pub const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }
}
