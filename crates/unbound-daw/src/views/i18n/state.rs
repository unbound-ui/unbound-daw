use unbound_ui::theme::ThemeKind;

use crate::views::i18n::engine::Translator;
use crate::views::i18n::glossary::GlossaryCategory;
use crate::views::i18n::keys::MessageKey;
use crate::views::i18n::locale::Locale;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AcousticPreviewPreset {
    #[default]
    StreamingMaster,
    BroadcastLoudness,
    ClubMaster,
    LowLatencyTracking,
}

impl AcousticPreviewPreset {
    pub const ALL: &'static [Self] = &[
        Self::StreamingMaster,
        Self::BroadcastLoudness,
        Self::ClubMaster,
        Self::LowLatencyTracking,
    ];

    pub const fn label_key(self) -> MessageKey {
        match self {
            Self::StreamingMaster => MessageKey::I18nPresetStreaming,
            Self::BroadcastLoudness => MessageKey::I18nPresetBroadcast,
            Self::ClubMaster => MessageKey::I18nPresetClub,
            Self::LowLatencyTracking => MessageKey::I18nPresetTracking,
        }
    }

    pub const fn metrics(self) -> AcousticPreviewMetrics {
        match self {
            Self::StreamingMaster => AcousticPreviewMetrics {
                lufs: -14.0,
                dbtp: -1.0,
                reference_hz: 440.0,
                sample_rate_hz: 48_000.0,
                input_ms: 5.33,
                output_ms: 5.33,
                bpm: 120.0,
                time_sig_num: 4,
                time_sig_den: 4,
                duration_ms: 214_580,
            },
            Self::BroadcastLoudness => AcousticPreviewMetrics {
                lufs: -23.0,
                dbtp: -1.0,
                reference_hz: 1_000.0,
                sample_rate_hz: 48_000.0,
                input_ms: 10.67,
                output_ms: 10.67,
                bpm: 96.0,
                time_sig_num: 3,
                time_sig_den: 4,
                duration_ms: 185_000,
            },
            Self::ClubMaster => AcousticPreviewMetrics {
                lufs: -9.0,
                dbtp: -0.3,
                reference_hz: 60.0,
                sample_rate_hz: 44_100.0,
                input_ms: 8.71,
                output_ms: 8.71,
                bpm: 128.5,
                time_sig_num: 4,
                time_sig_den: 4,
                duration_ms: 312_250,
            },
            Self::LowLatencyTracking => AcousticPreviewMetrics {
                lufs: -18.0,
                dbtp: -1.5,
                reference_hz: 440.0,
                sample_rate_hz: 96_000.0,
                input_ms: 1.33,
                output_ms: 1.33,
                bpm: 140.0,
                time_sig_num: 6,
                time_sig_den: 8,
                duration_ms: 94_120,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AcousticPreviewMetrics {
    pub lufs: f64,
    pub dbtp: f64,
    pub reference_hz: f64,
    pub sample_rate_hz: f64,
    pub input_ms: f64,
    pub output_ms: f64,
    pub bpm: f64,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum I18nAction {
    SetLocale(Locale),
    SetLocaleByIndex(usize),
    ToggleLocale,
    SelectCategory(Option<GlossaryCategory>),
    SelectPreset(AcousticPreviewPreset),
    SetTheme(ThemeKind),
    ToggleTheme,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct I18nState {
    pub locale: Locale,
    pub theme: ThemeKind,
    pub selected_category: Option<GlossaryCategory>,
    pub active_preset: AcousticPreviewPreset,
    pub switch_count: u64,
    pub status_message: String,
}

impl Default for I18nState {
    fn default() -> Self {
        let locale = Locale::default();
        Self {
            locale,
            theme: ThemeKind::Dark,
            selected_category: None,
            active_preset: AcousticPreviewPreset::default(),
            switch_count: 0,
            status_message: Translator::new(locale)
                .t(MessageKey::I18nStatusReady)
                .to_string(),
        }
    }
}

impl I18nState {
    pub fn with_locale_and_theme(locale: Locale, theme: ThemeKind) -> Self {
        Self {
            locale,
            theme,
            selected_category: None,
            active_preset: AcousticPreviewPreset::default(),
            switch_count: 0,
            status_message: Translator::new(locale)
                .t(MessageKey::I18nStatusReady)
                .to_string(),
        }
    }

    pub const fn translator(&self) -> Translator {
        Translator::new(self.locale)
    }

    pub const fn active_metrics(&self) -> AcousticPreviewMetrics {
        self.active_preset.metrics()
    }

    pub fn apply_action(&mut self, action: I18nAction) -> bool {
        match action {
            I18nAction::SetLocale(target) => {
                if self.locale == target {
                    return false;
                }
                self.locale = target;
                self.switch_count = self.switch_count.saturating_add(1);
                self.status_message = self
                    .translator()
                    .format(
                        MessageKey::I18nStatusLocaleSwitched,
                        &[("locale", target.native_name())],
                    )
                    .unwrap_or_else(|_| target.native_name().to_string());
                true
            }
            I18nAction::SetLocaleByIndex(idx) => {
                let Some(target) = Locale::from_index(idx) else {
                    return false;
                };
                self.apply_action(I18nAction::SetLocale(target))
            }
            I18nAction::ToggleLocale => {
                let next = self.locale.toggle();
                self.apply_action(I18nAction::SetLocale(next))
            }
            I18nAction::SelectCategory(category) => {
                if self.selected_category == category {
                    return false;
                }
                self.selected_category = category;
                true
            }
            I18nAction::SelectPreset(preset) => {
                if self.active_preset == preset {
                    return false;
                }
                self.active_preset = preset;
                let preset_label = self.translator().t(preset.label_key());
                self.status_message = self
                    .translator()
                    .format(
                        MessageKey::I18nStatusPresetChanged,
                        &[("preset", preset_label)],
                    )
                    .unwrap_or_else(|_| preset_label.to_string());
                true
            }
            I18nAction::SetTheme(theme) => {
                if self.theme == theme {
                    return false;
                }
                self.theme = theme;
                true
            }
            I18nAction::ToggleTheme => {
                self.theme = match self.theme {
                    ThemeKind::Dark => ThemeKind::Light,
                    ThemeKind::Light => ThemeKind::HighContrast,
                    ThemeKind::HighContrast => ThemeKind::Dark,
                };
                true
            }
        }
    }
}
