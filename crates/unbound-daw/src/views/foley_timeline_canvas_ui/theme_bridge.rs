use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::palette::{Rgba8, StudioThemePalette};
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FoleyTimelineColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub lane_bg_even: Rgba8,
    pub lane_bg_odd: Rgba8,
    pub lane_selected_bg: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub focus_ring: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_disabled: Rgba8,
    pub text_on_accent: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub grid_major: Rgba8,
    pub grid_minor: Rgba8,
    pub sync_anchor: Rgba8,
    pub playhead: Rgba8,
    pub fade_ramp: Rgba8,
    pub fade_handle: Rgba8,
    pub composite_bg: Rgba8,
    pub composite_border: Rgba8,
    pub composite_wave: Rgba8,
    pub sub_sweep_curve: Rgba8,
    pub meter_bg: Rgba8,
    pub meter_safe: Rgba8,
    pub meter_warn: Rgba8,
    pub meter_hot: Rgba8,
    pub solo_active: Rgba8,
    pub mute_active: Rgba8,
    pub polarity_active: Rgba8,
    pub lock_active: Rgba8,
    pub layer_accents: [Rgba8; 4],
}

impl FoleyTimelineColors {
    #[must_use]
    pub const fn for_theme(theme_id: DawThemeId) -> Self {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let legacy = StudioThemePalette::for_theme(theme_id.to_legacy_studio_theme_id());
        let layer_accents = [
            tokens.tracks[0].accent_bar,
            tokens.tracks[3].accent_bar,
            tokens.tracks[6].accent_bar,
            tokens.tracks[9].accent_bar,
        ];
        Self {
            theme_id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            lane_bg_even: tokens.surface.panel,
            lane_bg_odd: tokens.surface.card,
            lane_selected_bg: tokens.accent.selection_fill,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            focus_ring: tokens.border.focus_ring,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_disabled: tokens.text.disabled,
            text_on_accent: tokens.text.on_accent,
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            grid_major: tokens.timeline.grid_bar,
            grid_minor: tokens.timeline.grid_beat,
            sync_anchor: tokens.status.warning,
            playhead: tokens.timeline.playhead,
            fade_ramp: tokens.accent.selection_border,
            fade_handle: tokens.lcd.primary_digits,
            composite_bg: tokens.lcd.background,
            composite_border: tokens.lcd.border,
            composite_wave: tokens.lcd.primary_digits,
            sub_sweep_curve: legacy.status.collab_diff,
            meter_bg: tokens.acoustic_meter.track_bg,
            meter_safe: tokens.acoustic_meter.green,
            meter_warn: tokens.acoustic_meter.yellow,
            meter_hot: tokens.acoustic_meter.red,
            solo_active: tokens.status.warning,
            mute_active: tokens.status.error,
            polarity_active: tokens.accent.primary,
            lock_active: tokens.status.success,
            layer_accents,
        }
    }

    #[must_use]
    pub const fn for_studio_theme(theme_id: StudioThemeId) -> Self {
        Self::for_theme(DawThemeId::from_studio_theme_id(theme_id))
    }

    #[must_use]
    pub const fn layer_accent(&self, layer_index: usize) -> Rgba8 {
        self.layer_accents[layer_index % 4]
    }

    #[must_use]
    pub const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }
}
