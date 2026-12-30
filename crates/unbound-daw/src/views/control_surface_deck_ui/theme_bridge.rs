use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::palette::{Rgba8, StudioThemePalette};
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{
    DawThemeId, SSOT_TRACK_SWATCH_COUNT, StudioThemeTokens, tokens_for,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackSwatchColors {
    pub fill: Rgba8,
    pub accent_bar: Rgba8,
    pub border: Rgba8,
    pub label_on_fill: Rgba8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlSurfaceColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub lcd_bg: Rgba8,
    pub lcd_cell_bg: Rgba8,
    pub lcd_text_primary: Rgba8,
    pub lcd_text_value: Rgba8,
    pub slot_track_bg: Rgba8,
    pub fader_cap_bg: Rgba8,
    pub fader_cap_border: Rgba8,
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
    pub status_success: Rgba8,
    pub status_success_soft: Rgba8,
    pub status_warning: Rgba8,
    pub status_warning_soft: Rgba8,
    pub status_error: Rgba8,
    pub status_error_soft: Rgba8,
    pub meter_bg: Rgba8,
    pub meter_green: Rgba8,
    pub meter_yellow: Rgba8,
    pub meter_red: Rgba8,
    pub led_inactive: Rgba8,
    pub track_swatches: [TrackSwatchColors; SSOT_TRACK_SWATCH_COUNT],
}

impl ControlSurfaceColors {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        let legacy = StudioThemePalette::for_theme(tokens.id.to_legacy_studio_theme_id());
        let swatches = [
            TrackSwatchColors {
                fill: tokens.tracks[0].fill,
                accent_bar: tokens.tracks[0].accent_bar,
                border: tokens.tracks[0].border,
                label_on_fill: tokens.tracks[0].label_on_fill,
            },
            TrackSwatchColors {
                fill: tokens.tracks[1].fill,
                accent_bar: tokens.tracks[1].accent_bar,
                border: tokens.tracks[1].border,
                label_on_fill: tokens.tracks[1].label_on_fill,
            },
            TrackSwatchColors {
                fill: tokens.tracks[2].fill,
                accent_bar: tokens.tracks[2].accent_bar,
                border: tokens.tracks[2].border,
                label_on_fill: tokens.tracks[2].label_on_fill,
            },
            TrackSwatchColors {
                fill: tokens.tracks[3].fill,
                accent_bar: tokens.tracks[3].accent_bar,
                border: tokens.tracks[3].border,
                label_on_fill: tokens.tracks[3].label_on_fill,
            },
            TrackSwatchColors {
                fill: tokens.tracks[4].fill,
                accent_bar: tokens.tracks[4].accent_bar,
                border: tokens.tracks[4].border,
                label_on_fill: tokens.tracks[4].label_on_fill,
            },
            TrackSwatchColors {
                fill: tokens.tracks[5].fill,
                accent_bar: tokens.tracks[5].accent_bar,
                border: tokens.tracks[5].border,
                label_on_fill: tokens.tracks[5].label_on_fill,
            },
            TrackSwatchColors {
                fill: tokens.tracks[6].fill,
                accent_bar: tokens.tracks[6].accent_bar,
                border: tokens.tracks[6].border,
                label_on_fill: tokens.tracks[6].label_on_fill,
            },
            TrackSwatchColors {
                fill: tokens.tracks[7].fill,
                accent_bar: tokens.tracks[7].accent_bar,
                border: tokens.tracks[7].border,
                label_on_fill: tokens.tracks[7].label_on_fill,
            },
            TrackSwatchColors {
                fill: tokens.tracks[8].fill,
                accent_bar: tokens.tracks[8].accent_bar,
                border: tokens.tracks[8].border,
                label_on_fill: tokens.tracks[8].label_on_fill,
            },
            TrackSwatchColors {
                fill: tokens.tracks[9].fill,
                accent_bar: tokens.tracks[9].accent_bar,
                border: tokens.tracks[9].border,
                label_on_fill: tokens.tracks[9].label_on_fill,
            },
            TrackSwatchColors {
                fill: tokens.tracks[10].fill,
                accent_bar: tokens.tracks[10].accent_bar,
                border: tokens.tracks[10].border,
                label_on_fill: tokens.tracks[10].label_on_fill,
            },
            TrackSwatchColors {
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
            lcd_bg: tokens.surface.canvas,
            lcd_cell_bg: tokens.surface.panel,
            lcd_text_primary: tokens.text.primary,
            lcd_text_value: tokens.accent.primary,
            slot_track_bg: tokens.acoustic_meter.track_bg,
            fader_cap_bg: tokens.surface.card,
            fader_cap_border: tokens.border.strong,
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
            status_success: tokens.status.success,
            status_success_soft: tokens.status.success_soft,
            status_warning: tokens.status.warning,
            status_warning_soft: tokens.status.warning_soft,
            status_error: tokens.status.error,
            status_error_soft: legacy.status.error_soft,
            meter_bg: tokens.acoustic_meter.track_bg,
            meter_green: tokens.acoustic_meter.green,
            meter_yellow: tokens.acoustic_meter.yellow,
            meter_red: tokens.acoustic_meter.red,
            led_inactive: tokens.border.subtle,
            track_swatches: swatches,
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
    pub const fn track_swatch(&self, index: usize) -> TrackSwatchColors {
        self.track_swatches[index % SSOT_TRACK_SWATCH_COUNT]
    }

    #[must_use]
    pub const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }
}
