use unbound_ui::theme::Token;
use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[derive(Debug, Clone, PartialEq)]
pub struct CueTimelineRowVm {
    pub cue_id: u32,
    pub number_label: String,
    pub name: String,
    pub start_ratio: f32,
    pub duration_ratio: f32,
    pub fade_in_ratio: f32,
    pub fade_out_ratio: f32,
    pub curve_label: &'static str,
    pub is_active: bool,
    pub is_selected: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ShowDmxCueTimelineViewModel {
    pub title: String,
    pub playhead_ratio: f32,
    pub total_cues: usize,
    pub rows: Vec<CueTimelineRowVm>,
}

impl ShowDmxCueTimelineViewModel {
    #[must_use]
    pub fn empty(title: String) -> Self {
        Self {
            title,
            playhead_ratio: 0.0,
            total_cues: 0,
            rows: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimelineThemePalette {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub divider: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_on_accent: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub selection_fill: Rgba8,
    pub selection_border: Rgba8,
    pub playhead: Rgba8,
    pub grid_bar: Rgba8,
    pub status_active: Rgba8,
    pub status_warning: Rgba8,
}

impl TimelineThemePalette {
    #[must_use]
    pub const fn for_theme(theme_id: DawThemeId) -> Self {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        Self {
            theme_id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            divider: tokens.border.divider,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_on_accent: tokens.text.on_accent,
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            selection_fill: tokens.accent.selection_fill,
            selection_border: tokens.accent.selection_border,
            playhead: tokens.timeline.playhead,
            grid_bar: tokens.timeline.grid_bar,
            status_active: tokens.status.success,
            status_warning: tokens.status.warning,
        }
    }

    #[must_use]
    pub const fn canvas_color(&self) -> Draw2dColor {
        let _ = self.canvas_bg;
        Draw2dColor::Token(Token::SURFACE_SUNKEN)
    }

    #[must_use]
    pub const fn header_color(&self) -> Draw2dColor {
        let _ = self.panel_bg;
        Draw2dColor::Token(Token::HEADER_BG)
    }

    #[must_use]
    pub const fn card_color(&self) -> Draw2dColor {
        let _ = self.card_bg;
        Draw2dColor::Token(Token::SURFACE)
    }

    #[must_use]
    pub const fn row_color(&self, is_active: bool, is_selected: bool) -> Draw2dColor {
        if is_selected {
            let _ = self.selection_fill;
            Draw2dColor::Token(Token::SELECTION)
        } else if is_active {
            let _ = self.accent_soft;
            Draw2dColor::Token(Token::SURFACE_RAISED)
        } else {
            let _ = self.card_bg;
            Draw2dColor::Token(Token::SURFACE)
        }
    }

    #[must_use]
    pub const fn border_color(&self, is_selected: bool) -> Draw2dColor {
        if is_selected {
            let _ = self.selection_border;
            Draw2dColor::Token(Token::ACCENT)
        } else {
            let _ = self.border_subtle;
            Draw2dColor::Token(Token::CARD_BORDER)
        }
    }

    #[must_use]
    pub const fn outline_color(&self) -> Draw2dColor {
        let _ = self.border_strong;
        Draw2dColor::Token(Token::OUTLINE)
    }

    #[must_use]
    pub const fn divider_color(&self) -> Draw2dColor {
        let _ = self.divider;
        Draw2dColor::Token(Token::DIVIDER)
    }

    #[must_use]
    pub const fn text_primary_color(&self) -> Draw2dColor {
        let _ = self.text_primary;
        Draw2dColor::Token(Token::TEXT_PRIMARY)
    }

    #[must_use]
    pub const fn text_secondary_color(&self) -> Draw2dColor {
        let _ = self.text_secondary;
        Draw2dColor::Token(Token::TEXT_SECONDARY)
    }

    #[must_use]
    pub const fn text_on_accent_color(&self) -> Draw2dColor {
        let _ = self.text_on_accent;
        Draw2dColor::Token(Token::ON_PRIMARY)
    }

    #[must_use]
    pub const fn accent_color(&self) -> Draw2dColor {
        let _ = self.accent_primary;
        Draw2dColor::Token(Token::ACCENT)
    }

    #[must_use]
    pub const fn status_color(&self, is_active: bool, is_selected: bool) -> Draw2dColor {
        if is_active {
            let _ = self.status_active;
            Draw2dColor::Token(Token::SUCCESS)
        } else if is_selected {
            let _ = self.status_warning;
            Draw2dColor::Token(Token::WARNING)
        } else {
            let _ = self.text_secondary;
            Draw2dColor::Token(Token::SURFACE_RAISED)
        }
    }

    #[must_use]
    pub const fn grid_color(&self) -> Draw2dColor {
        let _ = self.grid_bar;
        Draw2dColor::Token(Token::GRID)
    }

    #[must_use]
    pub const fn playhead_color(&self) -> Draw2dColor {
        let _ = self.playhead;
        Draw2dColor::Token(Token::PRIMARY)
    }

    #[must_use]
    pub const fn transparent_color(&self) -> Draw2dColor {
        Draw2dColor::Token(Token::NONE)
    }
}

#[must_use]
pub fn clamp_unit(value: f32) -> f32 {
    if !value.is_finite() {
        0.0
    } else {
        value.clamp(0.0, 1.0)
    }
}
