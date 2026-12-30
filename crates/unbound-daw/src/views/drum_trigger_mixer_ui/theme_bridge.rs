use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrumTriggerMixerColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub overlay_bg: Rgba8,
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
    pub lcd_bg: Rgba8,
    pub lcd_border: Rgba8,
    pub lcd_digits: Rgba8,
    pub meter_track: Rgba8,
    pub meter_off: Rgba8,
    pub meter_green: Rgba8,
    pub meter_yellow: Rgba8,
    pub meter_red: Rgba8,
    pub meter_clip: Rgba8,
    pub meter_peak: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub status_error: Rgba8,
    pub polarity_active: Rgba8,
    pub solo_active: Rgba8,
    pub mute_active: Rgba8,
    pub matrix_cell_filled: Rgba8,
    pub matrix_cell_active: Rgba8,
    pub matrix_cell_audition: Rgba8,
    pub slot_accent_0: Rgba8,
    pub slot_accent_1: Rgba8,
    pub slot_accent_2: Rgba8,
    pub slot_accent_3: Rgba8,
    pub slot_accent_4: Rgba8,
    pub slot_accent_5: Rgba8,
    pub slot_accent_6: Rgba8,
    pub slot_accent_7: Rgba8,
}

impl DrumTriggerMixerColors {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            overlay_bg: tokens.surface.overlay,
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
            lcd_bg: tokens.lcd.background,
            lcd_border: tokens.lcd.border,
            lcd_digits: tokens.lcd.primary_digits,
            meter_track: tokens.acoustic_meter.track_bg,
            meter_off: tokens.acoustic_meter.segment_off,
            meter_green: tokens.acoustic_meter.green,
            meter_yellow: tokens.acoustic_meter.yellow,
            meter_red: tokens.acoustic_meter.red,
            meter_clip: tokens.acoustic_meter.clip,
            meter_peak: tokens.acoustic_meter.peak_hold,
            status_success: tokens.status.success,
            status_warning: tokens.status.warning,
            status_error: tokens.status.error,
            polarity_active: tokens.status.warning,
            solo_active: tokens.acoustic_meter.yellow,
            mute_active: tokens.status.error,
            matrix_cell_filled: tokens.accent.soft,
            matrix_cell_active: tokens.accent.primary,
            matrix_cell_audition: tokens.status.success,
            slot_accent_0: tokens.tracks[0].accent_bar,
            slot_accent_1: tokens.tracks[1].accent_bar,
            slot_accent_2: tokens.tracks[2].accent_bar,
            slot_accent_3: tokens.tracks[3].accent_bar,
            slot_accent_4: tokens.tracks[4].accent_bar,
            slot_accent_5: tokens.tracks[5].accent_bar,
            slot_accent_6: tokens.tracks[6].accent_bar,
            slot_accent_7: tokens.tracks[7].accent_bar,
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
    pub const fn slot_accent(&self, slot_index: usize) -> Rgba8 {
        match slot_index % 8 {
            0 => self.slot_accent_0,
            1 => self.slot_accent_1,
            2 => self.slot_accent_2,
            3 => self.slot_accent_3,
            4 => self.slot_accent_4,
            5 => self.slot_accent_5,
            6 => self.slot_accent_6,
            _ => self.slot_accent_7,
        }
    }
}
