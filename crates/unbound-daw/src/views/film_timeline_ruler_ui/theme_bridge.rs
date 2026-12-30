use unbound_daw_core::film_hitpoint_solver::HitPointImportance;
use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::palette::{Rgba8, StudioThemePalette};
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FilmTimelineColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub header_bg: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub focus_ring: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_disabled: Rgba8,
    pub text_on_accent: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub selection_fill: Rgba8,
    pub selection_border: Rgba8,
    pub ruler_major_tick: Rgba8,
    pub ruler_minor_tick: Rgba8,
    pub playhead: Rgba8,
    pub lcd_bg: Rgba8,
    pub lcd_border: Rgba8,
    pub lcd_digits: Rgba8,
    pub hitpoint_critical: Rgba8,
    pub hitpoint_major: Rgba8,
    pub hitpoint_minor: Rgba8,
    pub hitpoint_locked: Rgba8,
    pub hitpoint_downbeat: Rgba8,
    pub streamer_track_bg: Rgba8,
    pub streamer_sweep_active: Rgba8,
    pub streamer_sweep_imminent: Rgba8,
    pub punch_flash: Rgba8,
    pub punch_idle: Rgba8,
    pub countdown_ring: Rgba8,
}

impl FilmTimelineColors {
    #[must_use]
    pub const fn for_theme(theme_id: DawThemeId) -> Self {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let legacy = StudioThemePalette::for_theme(theme_id.to_legacy_studio_theme_id());
        Self {
            theme_id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            header_bg: tokens.surface.panel,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            focus_ring: tokens.border.focus_ring,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_disabled: tokens.text.disabled,
            text_on_accent: tokens.text.on_accent,
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            selection_fill: tokens.accent.selection_fill,
            selection_border: tokens.accent.selection_border,
            ruler_major_tick: tokens.timeline.grid_bar,
            ruler_minor_tick: tokens.timeline.grid_beat,
            playhead: tokens.timeline.playhead,
            lcd_bg: tokens.lcd.background,
            lcd_border: tokens.lcd.border,
            lcd_digits: tokens.lcd.primary_digits,
            hitpoint_critical: tokens.status.error,
            hitpoint_major: tokens.status.warning,
            hitpoint_minor: tokens.accent.primary,
            hitpoint_locked: tokens.status.success,
            hitpoint_downbeat: legacy.status.collab_diff,
            streamer_track_bg: tokens.acoustic_meter.track_bg,
            streamer_sweep_active: tokens.accent.primary,
            streamer_sweep_imminent: tokens.status.warning,
            punch_flash: tokens.status.error,
            punch_idle: tokens.border.strong,
            countdown_ring: tokens.lcd.primary_digits,
        }
    }

    #[must_use]
    pub const fn for_studio_theme(theme_id: StudioThemeId) -> Self {
        Self::for_theme(DawThemeId::from_studio_theme_id(theme_id))
    }

    #[must_use]
    pub const fn importance_color(&self, importance: HitPointImportance) -> Rgba8 {
        match importance {
            HitPointImportance::Critical => self.hitpoint_critical,
            HitPointImportance::Major => self.hitpoint_major,
            HitPointImportance::Minor => self.hitpoint_minor,
        }
    }

    #[must_use]
    pub const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }
}
