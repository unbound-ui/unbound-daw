use unbound_ui::widgets::Draw2dColor;

use crate::views::harmony_studio_ui::state::HarmonicFunction;
use crate::views::studio_theme::palette::{Rgba8, StudioThemePalette};
use crate::views::studio_theme::preset::StudioThemeId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HarmonyFunctionColors {
    pub fill: Rgba8,
    pub active_fill: Rgba8,
    pub border: Rgba8,
    pub accent: Rgba8,
    pub badge_bg: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HarmonyStudioColors {
    pub theme_id: StudioThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub overlay_bg: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub focus_ring: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_disabled: Rgba8,
    pub text_on_accent: Rgba8,
    pub tonic: HarmonyFunctionColors,
    pub subdominant: HarmonyFunctionColors,
    pub dominant: HarmonyFunctionColors,
    pub borrowed: HarmonyFunctionColors,
    pub secondary_dominant: HarmonyFunctionColors,
    pub circle_ring_outer: Rgba8,
    pub circle_ring_inner: Rgba8,
    pub circle_diatonic_fill: Rgba8,
    pub circle_selected_fill: Rgba8,
    pub circle_selected_border: Rgba8,
    pub voice_line_active: Rgba8,
    pub voice_line_common: Rgba8,
    pub voice_node_fill: Rgba8,
    pub lcd_bg: Rgba8,
    pub lcd_border: Rgba8,
    pub lcd_digits: Rgba8,
    pub lcd_label: Rgba8,
}

impl HarmonyStudioColors {
    pub const fn for_theme(theme_id: StudioThemeId) -> Self {
        let palette = StudioThemePalette::for_theme(theme_id);
        let tonic = HarmonyFunctionColors {
            fill: palette.accent.soft,
            active_fill: palette.accent.selection_fill,
            border: palette.accent.primary,
            accent: palette.accent.primary,
            badge_bg: palette.surface.overlay,
            text_primary: palette.text.primary,
            text_secondary: palette.text.secondary,
        };
        let subdominant = HarmonyFunctionColors {
            fill: palette.status.success_soft,
            active_fill: palette.surface.overlay,
            border: palette.status.success,
            accent: palette.status.success,
            badge_bg: palette.surface.overlay,
            text_primary: palette.text.primary,
            text_secondary: palette.text.secondary,
        };
        let dominant = HarmonyFunctionColors {
            fill: palette.status.warning_soft,
            active_fill: palette.surface.overlay,
            border: palette.status.warning,
            accent: palette.status.warning,
            badge_bg: palette.surface.overlay,
            text_primary: palette.text.primary,
            text_secondary: palette.text.secondary,
        };
        let borrowed = HarmonyFunctionColors {
            fill: palette.status.collab_diff_soft,
            active_fill: palette.surface.overlay,
            border: palette.status.collab_diff,
            accent: palette.status.collab_diff,
            badge_bg: palette.surface.overlay,
            text_primary: palette.text.primary,
            text_secondary: palette.text.secondary,
        };
        let secondary_dominant = HarmonyFunctionColors {
            fill: palette.status.collab_diff_soft,
            active_fill: palette.accent.selection_fill,
            border: palette.status.warning,
            accent: palette.status.collab_diff,
            badge_bg: palette.surface.overlay,
            text_primary: palette.text.primary,
            text_secondary: palette.text.secondary,
        };

        Self {
            theme_id,
            canvas_bg: palette.surface.sunken,
            panel_bg: palette.surface.base,
            card_bg: palette.surface.raised,
            overlay_bg: palette.surface.overlay,
            border_subtle: palette.border.subtle,
            border_strong: palette.border.strong,
            focus_ring: palette.border.focus_ring,
            text_primary: palette.text.primary,
            text_secondary: palette.text.secondary,
            text_disabled: palette.text.disabled,
            text_on_accent: palette.text.on_accent,
            tonic,
            subdominant,
            dominant,
            borrowed,
            secondary_dominant,
            circle_ring_outer: palette.surface.raised,
            circle_ring_inner: palette.surface.overlay,
            circle_diatonic_fill: palette.accent.selection_fill,
            circle_selected_fill: palette.accent.primary,
            circle_selected_border: palette.accent.selection_border,
            voice_line_active: palette.waveform.envelope_line,
            voice_line_common: palette.status.success,
            voice_node_fill: palette.waveform.envelope_node,
            lcd_bg: palette.lcd.background,
            lcd_border: palette.lcd.border,
            lcd_digits: palette.lcd.primary_digits,
            lcd_label: palette.lcd.secondary_label,
        }
    }

    pub const fn function_colors(&self, function: HarmonicFunction) -> HarmonyFunctionColors {
        match function {
            HarmonicFunction::Tonic => self.tonic,
            HarmonicFunction::Subdominant => self.subdominant,
            HarmonicFunction::Dominant => self.dominant,
            HarmonicFunction::Borrowed => self.borrowed,
            HarmonicFunction::SecondaryDominant => self.secondary_dominant,
        }
    }

    pub const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }
}
