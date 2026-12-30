use unbound_ui::widgets::Draw2dColor;

use crate::views::modular_macro_browser_ui::state::{
    CvSignalDomain, ModuleCategory, PresetDiffKind, PresetIntegrityStatus,
};
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModularMacroBrowserColors {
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
    pub meter_green: Rgba8,
    pub meter_yellow: Rgba8,
    pub meter_red: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub status_error: Rgba8,
    pub track_accents: [Rgba8; 8],
}

impl ModularMacroBrowserColors {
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
            meter_green: tokens.acoustic_meter.green,
            meter_yellow: tokens.acoustic_meter.yellow,
            meter_red: tokens.acoustic_meter.red,
            status_success: tokens.status.success,
            status_warning: tokens.status.warning,
            status_error: tokens.status.error,
            track_accents: [
                tokens.tracks[0].accent_bar,
                tokens.tracks[1].accent_bar,
                tokens.tracks[2].accent_bar,
                tokens.tracks[3].accent_bar,
                tokens.tracks[4].accent_bar,
                tokens.tracks[5].accent_bar,
                tokens.tracks[6].accent_bar,
                tokens.tracks[7].accent_bar,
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
    pub const fn category_accent(&self, category: ModuleCategory) -> Rgba8 {
        match category {
            ModuleCategory::All => self.accent_primary,
            ModuleCategory::Oscillator => self.track_accents[0],
            ModuleCategory::Filter => self.track_accents[1],
            ModuleCategory::EnvelopeLfo => self.track_accents[2],
            ModuleCategory::VcaSampleHold => self.track_accents[4],
            ModuleCategory::MixerUtility => self.track_accents[5],
        }
    }

    #[must_use]
    pub const fn signal_domain_accent(&self, domain: CvSignalDomain) -> Rgba8 {
        match domain {
            CvSignalDomain::Audio => self.track_accents[0],
            CvSignalDomain::CvUnipolar => self.track_accents[1],
            CvSignalDomain::CvBipolar => self.track_accents[3],
            CvSignalDomain::GateTrigger => self.track_accents[4],
            CvSignalDomain::Clock => self.track_accents[6],
        }
    }

    #[must_use]
    pub const fn integrity_accent(&self, status: PresetIntegrityStatus) -> Rgba8 {
        match status {
            PresetIntegrityStatus::Valid => self.status_success,
            PresetIntegrityStatus::Modified => self.status_warning,
            PresetIntegrityStatus::Corrupted => self.status_error,
        }
    }

    #[must_use]
    pub const fn diff_kind_accent(&self, kind: PresetDiffKind) -> Rgba8 {
        match kind {
            PresetDiffKind::Added => self.status_success,
            PresetDiffKind::Removed => self.status_error,
            PresetDiffKind::Modified => self.status_warning,
        }
    }

    #[must_use]
    pub const fn macro_accent(&self, slot_index: usize) -> Rgba8 {
        self.track_accents[slot_index % 8]
    }
}
