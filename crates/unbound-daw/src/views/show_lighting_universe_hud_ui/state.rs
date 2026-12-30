use unbound_ui::theme::Token;
use unbound_ui::widgets::Draw2dColor;

use crate::views::show_lighting_universe_hud_ui::copy::{
    COPY_PROTOCOL_DEFAULT, COPY_SYNC_DRIFT_WARNING, COPY_SYNC_FREE_RUNNING, COPY_SYNC_LOCKED,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub const DMX_UNIVERSE_CHANNELS: usize = 512;
pub const HUD_GRID_COLS: usize = 32;
pub const HUD_GRID_ROWS: usize = 16;
pub const SHOW_LIGHTING_HUD_PRIMITIVE_BUDGET: usize = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncHealthBadge {
    Locked,
    DriftWarning,
    FreeRunning,
}

impl SyncHealthBadge {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Locked => COPY_SYNC_LOCKED,
            Self::DriftWarning => COPY_SYNC_DRIFT_WARNING,
            Self::FreeRunning => COPY_SYNC_FREE_RUNNING,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct UniverseHudViewModel {
    pub universe_id: u16,
    pub protocol_label: &'static str,
    pub fps_x10: u16,
    pub conflict_count: u16,
    pub sync_badge: SyncHealthBadge,
    pub channel_levels: [u8; DMX_UNIVERSE_CHANNELS],
    pub conflict_mask: [bool; DMX_UNIVERSE_CHANNELS],
}

impl Default for UniverseHudViewModel {
    fn default() -> Self {
        Self {
            universe_id: 0,
            protocol_label: COPY_PROTOCOL_DEFAULT,
            fps_x10: 440,
            conflict_count: 0,
            sync_badge: SyncHealthBadge::FreeRunning,
            channel_levels: [0; DMX_UNIVERSE_CHANNELS],
            conflict_mask: [false; DMX_UNIVERSE_CHANNELS],
        }
    }
}

impl UniverseHudViewModel {
    #[must_use]
    pub fn active_channel_count(&self) -> usize {
        self.channel_levels.iter().filter(|&&v| v > 0).count()
    }

    #[must_use]
    pub fn masked_conflict_count(&self) -> usize {
        self.conflict_mask.iter().filter(|&&c| c).count()
    }

    #[must_use]
    pub fn effective_conflict_count(&self) -> usize {
        let masked = self.masked_conflict_count();
        let reported = usize::from(self.conflict_count);
        if masked > reported { masked } else { reported }
    }

    #[must_use]
    pub fn peak_level(&self) -> u8 {
        let mut peak = 0u8;
        for &level in &self.channel_levels {
            if level > peak {
                peak = level;
            }
        }
        peak
    }

    #[must_use]
    pub fn format_fps(&self) -> String {
        let whole = self.fps_x10 / 10;
        let frac = self.fps_x10 % 10;
        format!("{whole}.{frac}")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UniverseHudPalette {
    pub theme_id: DawThemeId,
    pub panel_bg: Draw2dColor,
    pub header_bg: Draw2dColor,
    pub matrix_bg: Draw2dColor,
    pub cell_off: Draw2dColor,
    pub cell_low: Draw2dColor,
    pub cell_mid: Draw2dColor,
    pub cell_high: Draw2dColor,
    pub cell_peak: Draw2dColor,
    pub border_subtle: Draw2dColor,
    pub border_strong: Draw2dColor,
    pub text_primary: Draw2dColor,
    pub text_secondary: Draw2dColor,
    pub badge_bg: Draw2dColor,
    pub accent: Draw2dColor,
    pub status_locked: Draw2dColor,
    pub status_locked_soft: Draw2dColor,
    pub status_warning: Draw2dColor,
    pub status_warning_soft: Draw2dColor,
    pub status_error: Draw2dColor,
    pub status_error_soft: Draw2dColor,
    pub transparent: Draw2dColor,
}

impl UniverseHudPalette {
    #[must_use]
    pub const fn from_theme(theme_id: DawThemeId) -> Self {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        Self {
            theme_id: tokens.id,
            panel_bg: tokens.surface.panel.to_draw2d(),
            header_bg: tokens.surface.card.to_draw2d(),
            matrix_bg: tokens.lcd.background.to_draw2d(),
            cell_off: tokens.surface.canvas.to_draw2d(),
            cell_low: tokens.accent.soft.to_draw2d(),
            cell_mid: tokens.accent.primary.to_draw2d(),
            cell_high: tokens.status.warning.to_draw2d(),
            cell_peak: tokens.lcd.active_glow.to_draw2d(),
            border_subtle: tokens.border.subtle.to_draw2d(),
            border_strong: tokens.border.strong.to_draw2d(),
            text_primary: tokens.text.primary.to_draw2d(),
            text_secondary: tokens.text.secondary.to_draw2d(),
            badge_bg: tokens.surface.overlay.to_draw2d(),
            accent: tokens.accent.primary.to_draw2d(),
            status_locked: tokens.status.success.to_draw2d(),
            status_locked_soft: tokens.status.success_soft.to_draw2d(),
            status_warning: tokens.status.warning.to_draw2d(),
            status_warning_soft: tokens.status.warning_soft.to_draw2d(),
            status_error: tokens.status.error.to_draw2d(),
            status_error_soft: tokens.status.error_soft.to_draw2d(),
            transparent: Draw2dColor::Token(Token::NONE),
        }
    }

    #[must_use]
    pub const fn sync_colors(&self, badge: SyncHealthBadge) -> (Draw2dColor, Draw2dColor) {
        match badge {
            SyncHealthBadge::Locked => (self.status_locked_soft, self.status_locked),
            SyncHealthBadge::DriftWarning => (self.status_warning_soft, self.status_warning),
            SyncHealthBadge::FreeRunning => (self.badge_bg, self.text_secondary),
        }
    }

    #[must_use]
    pub const fn level_color(&self, level: u8, has_conflict: bool) -> Draw2dColor {
        if has_conflict {
            return self.status_error_soft;
        }
        if level == 0 {
            self.cell_off
        } else if level < 85 {
            self.cell_low
        } else if level < 170 {
            self.cell_mid
        } else if level < 235 {
            self.cell_high
        } else {
            self.cell_peak
        }
    }
}
