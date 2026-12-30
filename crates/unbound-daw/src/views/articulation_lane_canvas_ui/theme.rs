use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::palette::{Rgba8, StudioThemePalette};
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens, TrackTokenSwatch};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArticulationLaneColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub overlay_bg: Rgba8,
    pub header_bg: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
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
    pub grid_bar: Rgba8,
    pub grid_beat: Rgba8,
    pub grid_subdivision: Rgba8,
    pub playhead: Rgba8,
    pub lcd_bg: Rgba8,
    pub lcd_border: Rgba8,
    pub lcd_digits: Rgba8,
    pub cc1_line: Rgba8,
    pub cc1_fill: Rgba8,
    pub cc1_node: Rgba8,
    pub cc11_line: Rgba8,
    pub cc11_node: Rgba8,
    pub lookahead_ruler: Rgba8,
    pub lookahead_tick: Rgba8,
    pub clamp_warning: Rgba8,
    pub clamp_warning_soft: Rgba8,
    pub clamp_error: Rgba8,
    pub legato_bridge: Rgba8,
    pub status_success: Rgba8,
    pub status_success_soft: Rgba8,
    pub dynamic_band_even: Rgba8,
    pub dynamic_band_odd: Rgba8,
    pub group_swatches: [TrackTokenSwatch; 8],
}

impl ArticulationLaneColors {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        let legacy = StudioThemePalette::for_theme(tokens.id.to_legacy_studio_theme_id());
        let dynamic_band_even = tokens.surface.panel.with_alpha(90);
        let dynamic_band_odd = tokens.surface.card.with_alpha(120);
        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            overlay_bg: tokens.surface.overlay,
            header_bg: tokens.timeline.ruler_bg,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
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
            grid_bar: tokens.timeline.grid_bar,
            grid_beat: tokens.timeline.grid_beat,
            grid_subdivision: tokens.timeline.grid_subdivision,
            playhead: tokens.timeline.playhead,
            lcd_bg: tokens.lcd.background,
            lcd_border: tokens.lcd.border,
            lcd_digits: tokens.lcd.primary_digits,
            cc1_line: tokens.waveform.peak_stroke,
            cc1_fill: tokens.waveform.fill.with_alpha(64),
            cc1_node: tokens.waveform.midi_note_selected,
            cc11_line: tokens.waveform.envelope_line,
            cc11_node: tokens.waveform.envelope_node,
            lookahead_ruler: legacy.status.collab_diff,
            lookahead_tick: tokens.accent.hover,
            clamp_warning: tokens.status.warning,
            clamp_warning_soft: tokens.status.warning_soft,
            clamp_error: tokens.status.error,
            legato_bridge: tokens.status.success,
            status_success: tokens.status.success,
            status_success_soft: tokens.status.success_soft,
            dynamic_band_even,
            dynamic_band_odd,
            group_swatches: [
                tokens.tracks[0],
                tokens.tracks[1],
                tokens.tracks[2],
                tokens.tracks[5],
                tokens.tracks[7],
                tokens.tracks[8],
                tokens.tracks[9],
                tokens.tracks[10],
            ],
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
    pub const fn group_swatch(&self, color_index: usize) -> TrackTokenSwatch {
        self.group_swatches[color_index % 8]
    }
}
