use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotationCanvasPalette {
    pub theme_id: DawThemeId,
    pub paper_bg: Rgba8,
    pub header_bg: Rgba8,
    pub card_bg: Rgba8,
    pub ink_primary: Rgba8,
    pub ink_secondary: Rgba8,
    pub staff_line: Rgba8,
    pub barline: Rgba8,
    pub divider: Rgba8,
    pub playhead: Rgba8,
    pub selection_fill: Rgba8,
    pub selection_stroke: Rgba8,
    pub ghost_fill: Rgba8,
    pub tooltip_bg: Rgba8,
    pub tooltip_border: Rgba8,
    pub jianpu_accent: Rgba8,
}

impl NotationCanvasPalette {
    #[must_use]
    pub const fn from_theme(theme_id: DawThemeId) -> Self {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        Self {
            theme_id,
            paper_bg: tokens.surface.canvas,
            header_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            ink_primary: tokens.text.primary,
            ink_secondary: tokens.text.secondary,
            staff_line: tokens.border.control_border,
            barline: tokens.border.strong,
            divider: tokens.border.divider,
            playhead: tokens.timeline.playhead,
            selection_fill: tokens.accent.soft,
            selection_stroke: tokens.border.focus_ring,
            ghost_fill: tokens.accent.primary,
            tooltip_bg: tokens.surface.overlay,
            tooltip_border: tokens.border.focus_ring,
            jianpu_accent: tokens.accent.primary,
        }
    }

    #[must_use]
    pub fn ink_primary_contrast(self) -> f64 {
        contrast_ratio(self.ink_primary, self.paper_bg)
    }

    #[must_use]
    pub fn staff_line_contrast(self) -> f64 {
        contrast_ratio(self.staff_line, self.paper_bg)
    }

    #[must_use]
    pub fn playhead_contrast(self) -> f64 {
        contrast_ratio(self.playhead, self.paper_bg)
    }

    #[must_use]
    pub fn selection_stroke_contrast(self) -> f64 {
        contrast_ratio(self.selection_stroke, self.paper_bg)
    }

    #[must_use]
    pub fn tooltip_text_contrast(self) -> f64 {
        contrast_ratio(self.ink_primary, self.tooltip_bg)
    }

    #[must_use]
    pub fn meets_wcag_gates(self) -> bool {
        let min_text = self.theme_id.min_body_contrast_ratio();
        let min_ui = self.theme_id.min_ui_contrast_ratio();
        self.ink_primary_contrast() >= min_text
            && self.staff_line_contrast() >= min_ui
            && self.playhead_contrast() >= min_ui
            && self.selection_stroke_contrast() >= min_ui
            && self.tooltip_text_contrast() >= min_text
    }

    #[must_use]
    pub const fn draw(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }
}
