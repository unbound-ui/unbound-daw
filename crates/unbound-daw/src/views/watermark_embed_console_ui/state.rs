use unbound_ui::math::Rect;
use unbound_ui::theme::Token;
use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub type Draw2dRect = Rect;

pub const WATERMARK_SCHEME_COUNT: usize = 3;
pub const MIN_STRENGTH_DB: f32 = -48.0;
pub const MAX_STRENGTH_DB: f32 = -12.0;
pub const MIN_GUARD_INTERVAL_MS: u32 = 2_000;
pub const MAX_GUARD_INTERVAL_MS: u32 = 60_000;
pub const MIN_GUARD_LEVEL_DBFS: f32 = -40.0;
pub const MAX_GUARD_LEVEL_DBFS: f32 = -6.0;

#[must_use]
pub fn clamp_f32(value: f32, min_val: f32, max_val: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min_val, max_val)
    } else {
        min_val
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WatermarkEmbedConsoleState {
    pub scheme_index: usize,
    pub strength_db: f32,
    pub guard_enabled: bool,
    pub guard_interval_ms: u32,
    pub guard_level_dbfs: f32,
    pub isrc_input: String,
}

impl Default for WatermarkEmbedConsoleState {
    fn default() -> Self {
        Self {
            scheme_index: 2,
            strength_db: -28.0,
            guard_enabled: true,
            guard_interval_ms: 15_000,
            guard_level_dbfs: -18.0,
            isrc_input: "CN-A01-26-00001".to_string(),
        }
    }
}

impl WatermarkEmbedConsoleState {
    #[must_use]
    pub const fn normalized_scheme_index(&self) -> usize {
        self.scheme_index % WATERMARK_SCHEME_COUNT
    }

    #[must_use]
    pub fn clamped_strength_db(&self) -> f32 {
        clamp_f32(self.strength_db, MIN_STRENGTH_DB, MAX_STRENGTH_DB)
    }

    #[must_use]
    pub fn strength_ratio(&self) -> f32 {
        let clamped = self.clamped_strength_db();
        (clamped - MIN_STRENGTH_DB) / (MAX_STRENGTH_DB - MIN_STRENGTH_DB)
    }

    #[must_use]
    pub const fn clamped_guard_interval_ms(&self) -> u32 {
        if self.guard_interval_ms < MIN_GUARD_INTERVAL_MS {
            MIN_GUARD_INTERVAL_MS
        } else if self.guard_interval_ms > MAX_GUARD_INTERVAL_MS {
            MAX_GUARD_INTERVAL_MS
        } else {
            self.guard_interval_ms
        }
    }

    #[must_use]
    pub fn interval_ratio(&self) -> f32 {
        let clamped = self.clamped_guard_interval_ms() as f32;
        (clamped - MIN_GUARD_INTERVAL_MS as f32)
            / (MAX_GUARD_INTERVAL_MS - MIN_GUARD_INTERVAL_MS) as f32
    }

    #[must_use]
    pub fn clamped_guard_level_dbfs(&self) -> f32 {
        clamp_f32(
            self.guard_level_dbfs,
            MIN_GUARD_LEVEL_DBFS,
            MAX_GUARD_LEVEL_DBFS,
        )
    }

    #[must_use]
    pub fn guard_level_ratio(&self) -> f32 {
        let clamped = self.clamped_guard_level_dbfs();
        (clamped - MIN_GUARD_LEVEL_DBFS) / (MAX_GUARD_LEVEL_DBFS - MIN_GUARD_LEVEL_DBFS)
    }

    #[must_use]
    pub fn is_isrc_valid(&self) -> bool {
        let mut count = 0usize;
        let mut prefix_alpha = 0usize;
        for ch in self.isrc_input.chars() {
            if ch == '-' {
                continue;
            }
            if !ch.is_ascii_alphanumeric() {
                return false;
            }
            if count < 2 && ch.is_ascii_alphabetic() {
                prefix_alpha += 1;
            }
            count += 1;
        }
        count == 12 && prefix_alpha == 2
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WatermarkThemePalette {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub divider: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub status_danger: Rgba8,
}

impl WatermarkThemePalette {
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
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            status_success: tokens.status.success,
            status_warning: tokens.status.warning,
            status_danger: tokens.status.error,
        }
    }

    #[must_use]
    pub const fn transparent(&self) -> Draw2dColor {
        Draw2dColor::Token(Token::NONE)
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
    pub const fn raised_color(&self) -> Draw2dColor {
        let _ = self.accent_soft;
        Draw2dColor::Token(Token::SURFACE_RAISED)
    }

    #[must_use]
    pub const fn outline_color(&self) -> Draw2dColor {
        let _ = self.border_subtle;
        Draw2dColor::Token(Token::OUTLINE)
    }

    #[must_use]
    pub const fn outline_strong_color(&self) -> Draw2dColor {
        let _ = self.border_strong;
        Draw2dColor::Token(Token::OUTLINE_STRONG)
    }

    #[must_use]
    pub const fn divider_color(&self) -> Draw2dColor {
        let _ = self.divider;
        Draw2dColor::Token(Token::DIVIDER)
    }

    #[must_use]
    pub const fn text_primary_color(&self) -> Draw2dColor {
        let _ = self.text_primary;
        Draw2dColor::Token(Token::ON_SURFACE)
    }

    #[must_use]
    pub const fn text_secondary_color(&self) -> Draw2dColor {
        let _ = self.text_secondary;
        Draw2dColor::Token(Token::ON_SURFACE_MUTED)
    }

    #[must_use]
    pub const fn accent_color(&self) -> Draw2dColor {
        let _ = self.accent_primary;
        Draw2dColor::Token(Token::ACCENT)
    }

    #[must_use]
    pub const fn accent_soft_color(&self) -> Draw2dColor {
        let _ = self.accent_soft;
        Draw2dColor::Token(Token::ACCENT_SOFT)
    }

    #[must_use]
    pub const fn selection_color(&self) -> Draw2dColor {
        let _ = self.accent_soft;
        Draw2dColor::Token(Token::SELECTION)
    }

    #[must_use]
    pub const fn on_accent_color(&self) -> Draw2dColor {
        let _ = self.text_primary;
        Draw2dColor::Token(Token::ON_ACCENT)
    }

    #[must_use]
    pub const fn track_color(&self) -> Draw2dColor {
        let _ = self.border_subtle;
        Draw2dColor::Token(Token::CONTROL_TRACK)
    }

    #[must_use]
    pub const fn thumb_color(&self) -> Draw2dColor {
        let _ = self.text_primary;
        Draw2dColor::Token(Token::CONTROL_THUMB)
    }

    #[must_use]
    pub const fn success_color(&self) -> Draw2dColor {
        let _ = self.status_success;
        Draw2dColor::Token(Token::SUCCESS)
    }

    #[must_use]
    pub const fn success_soft_color(&self) -> Draw2dColor {
        let _ = self.status_success;
        Draw2dColor::Token(Token::SUCCESS_SOFT)
    }

    #[must_use]
    pub const fn warning_color(&self) -> Draw2dColor {
        let _ = self.status_warning;
        Draw2dColor::Token(Token::WARNING)
    }

    #[must_use]
    pub const fn warning_soft_color(&self) -> Draw2dColor {
        let _ = self.status_warning;
        Draw2dColor::Token(Token::WARNING_SOFT)
    }

    #[must_use]
    pub const fn danger_color(&self) -> Draw2dColor {
        let _ = self.status_danger;
        Draw2dColor::Token(Token::ERROR)
    }

    #[must_use]
    pub const fn danger_soft_color(&self) -> Draw2dColor {
        let _ = self.status_danger;
        Draw2dColor::Token(Token::ERROR_SOFT)
    }
}
