use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub const ARCHIVE_DELIVERY_UI_MAX_PRIMITIVES: usize = 950;
pub const MAX_VISIBLE_STEM_ROWS: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveryWizardStep {
    SelectStemsAndFormat,
    ConfigureEncryption,
    VerifyManifestAndSeal,
    CompletedReceipt,
}

impl DeliveryWizardStep {
    pub const ALL: [Self; 4] = [
        Self::SelectStemsAndFormat,
        Self::ConfigureEncryption,
        Self::VerifyManifestAndSeal,
        Self::CompletedReceipt,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::SelectStemsAndFormat => 0,
            Self::ConfigureEncryption => 1,
            Self::VerifyManifestAndSeal => 2,
            Self::CompletedReceipt => 3,
        }
    }

    #[must_use]
    pub const fn prev(self) -> Self {
        match self {
            Self::SelectStemsAndFormat => Self::SelectStemsAndFormat,
            Self::ConfigureEncryption => Self::SelectStemsAndFormat,
            Self::VerifyManifestAndSeal => Self::ConfigureEncryption,
            Self::CompletedReceipt => Self::VerifyManifestAndSeal,
        }
    }

    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::SelectStemsAndFormat => Self::ConfigureEncryption,
            Self::ConfigureEncryption => Self::VerifyManifestAndSeal,
            Self::VerifyManifestAndSeal => Self::CompletedReceipt,
            Self::CompletedReceipt => Self::CompletedReceipt,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PassphraseStrengthLevel {
    TooShort,
    Fair,
    Strong,
    CommercialGrade,
}

impl PassphraseStrengthLevel {
    #[must_use]
    pub const fn score_fraction(self) -> f32 {
        match self {
            Self::TooShort => 0.18,
            Self::Fair => 0.45,
            Self::Strong => 0.76,
            Self::CommercialGrade => 1.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StemSelectionRowSnapshot {
    pub stem_id: String,
    pub display_name: String,
    pub role_label_zh: String,
    pub selected: bool,
    pub integrated_lufs: f32,
    pub true_peak_dbtp: f32,
    pub sha256_short_hex: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArchiveDeliveryUiSnapshot {
    pub step: DeliveryWizardStep,
    pub project_title: String,
    pub client_code: String,
    pub encryption_enabled: bool,
    pub high_security_kdf: bool,
    pub passphrase_strength: PassphraseStrengthLevel,
    pub stems: Vec<StemSelectionRowSnapshot>,
    pub merkle_root_hex: String,
    pub progress_ratio: f32,
    pub status_message_zh: String,
    pub has_error: bool,
}

impl ArchiveDeliveryUiSnapshot {
    #[must_use]
    pub fn selected_stem_count(&self) -> usize {
        self.stems.iter().filter(|stem| stem.selected).count()
    }

    #[must_use]
    pub fn can_start_seal(&self) -> bool {
        if self.selected_stem_count() == 0 {
            return false;
        }
        if self.encryption_enabled && self.passphrase_strength == PassphraseStrengthLevel::TooShort
        {
            return false;
        }
        true
    }

    #[must_use]
    pub fn sanitized_progress(&self) -> f32 {
        if self.progress_ratio.is_finite() {
            self.progress_ratio.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArchiveDeliveryUiCommand {
    GoToStep(DeliveryWizardStep),
    ToggleStemSelection(String),
    ToggleEncryption(bool),
    ToggleHighSecurityKdf(bool),
    StartSealAndExport,
    VerifyExistingArchive,
    ResetWizard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArchiveDeliveryColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub border_subtle: Rgba8,
    pub control_border: Rgba8,
    pub divider: Rgba8,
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
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub status_error: Rgba8,
}

impl ArchiveDeliveryColors {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            border_subtle: tokens.border.subtle,
            control_border: tokens.border.control_border,
            divider: tokens.border.divider,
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
            status_success: tokens.status.success,
            status_warning: tokens.status.warning,
            status_error: tokens.status.error,
        }
    }

    #[must_use]
    pub const fn for_theme(theme_id: DawThemeId) -> Self {
        Self::from_tokens(StudioThemeTokens::for_theme(theme_id))
    }

    #[must_use]
    pub const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }
}
