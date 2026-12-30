#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExtensionCardStatus {
    VerifiedEnabled,
    VerifiedDisabled,
    Quarantined,
    SignatureInvalid,
}

impl ExtensionCardStatus {
    #[must_use]
    pub const fn is_alert(self) -> bool {
        matches!(self, Self::Quarantined | Self::SignatureInvalid)
    }

    #[must_use]
    pub const fn is_signature_valid(self) -> bool {
        !matches!(self, Self::SignatureInvalid)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExtensionCardView {
    pub extension_id: String,
    pub display_name: String,
    pub version: String,
    pub status: ExtensionCardStatus,
    pub cert_score: u8,
    pub param_count: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExtensionPanelTab {
    Diagnostics,
    Extensions,
}

impl ExtensionPanelTab {
    #[must_use]
    pub const fn from_index(index: u8) -> Self {
        match index {
            0 => Self::Diagnostics,
            _ => Self::Extensions,
        }
    }

    #[must_use]
    pub const fn index(self) -> u8 {
        match self {
            Self::Diagnostics => 0,
            Self::Extensions => 1,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ExtensionPanelAction {
    SelectTab(u8),
    ToggleTelemetryConsent,
    RequestExportDiagnosticBundle,
    EnableExtension(String),
    DisableExtension(String),
    QuarantineExtension(String),
    ReverifyExtension(String),
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ExtensionSdkPanelViewModel {
    pub telemetry_consent_enabled: bool,
    pub last_bundle_id: Option<String>,
    pub scrubbed_total_count: u32,
    pub integrity_ok: bool,
    pub extensions: Vec<ExtensionCardView>,
    pub active_tab_index: u8,
}

impl ExtensionSdkPanelViewModel {
    #[must_use]
    pub const fn active_tab(&self) -> ExtensionPanelTab {
        ExtensionPanelTab::from_index(self.active_tab_index)
    }

    #[must_use]
    pub const fn can_export_diagnostics(&self) -> bool {
        self.telemetry_consent_enabled
    }

    #[must_use]
    pub fn verified_enabled_count(&self) -> usize {
        self.extensions
            .iter()
            .filter(|ext| ext.status == ExtensionCardStatus::VerifiedEnabled)
            .count()
    }

    #[must_use]
    pub fn quarantined_or_invalid_count(&self) -> usize {
        self.extensions
            .iter()
            .filter(|ext| ext.status.is_alert())
            .count()
    }

    #[must_use]
    pub fn average_cert_score(&self) -> Option<u8> {
        if self.extensions.is_empty() {
            return None;
        }
        let sum: u64 = self
            .extensions
            .iter()
            .map(|ext| u64::from(ext.cert_score.min(100)))
            .sum();
        let count = self.extensions.len() as u64;
        Some((sum / count) as u8)
    }

    #[must_use]
    pub fn has_alerts(&self) -> bool {
        let bundle_corrupt = self.last_bundle_id.is_some() && !self.integrity_ok;
        bundle_corrupt || self.quarantined_or_invalid_count() > 0
    }

    pub fn apply_action(&mut self, action: ExtensionPanelAction) -> bool {
        match action {
            ExtensionPanelAction::SelectTab(index) => {
                let normalized = ExtensionPanelTab::from_index(index).index();
                if self.active_tab_index == normalized {
                    false
                } else {
                    self.active_tab_index = normalized;
                    true
                }
            }
            ExtensionPanelAction::ToggleTelemetryConsent => {
                self.telemetry_consent_enabled = !self.telemetry_consent_enabled;
                true
            }
            ExtensionPanelAction::RequestExportDiagnosticBundle => self.can_export_diagnostics(),
            ExtensionPanelAction::EnableExtension(extension_id) => {
                let Some(ext) = self
                    .extensions
                    .iter_mut()
                    .find(|item| item.extension_id == extension_id)
                else {
                    return false;
                };
                if ext.status != ExtensionCardStatus::VerifiedDisabled {
                    return false;
                }
                ext.status = ExtensionCardStatus::VerifiedEnabled;
                true
            }
            ExtensionPanelAction::DisableExtension(extension_id) => {
                let Some(ext) = self
                    .extensions
                    .iter_mut()
                    .find(|item| item.extension_id == extension_id)
                else {
                    return false;
                };
                if ext.status != ExtensionCardStatus::VerifiedEnabled {
                    return false;
                }
                ext.status = ExtensionCardStatus::VerifiedDisabled;
                true
            }
            ExtensionPanelAction::QuarantineExtension(extension_id) => {
                let Some(ext) = self
                    .extensions
                    .iter_mut()
                    .find(|item| item.extension_id == extension_id)
                else {
                    return false;
                };
                if ext.status == ExtensionCardStatus::Quarantined
                    || ext.status == ExtensionCardStatus::SignatureInvalid
                {
                    return false;
                }
                ext.status = ExtensionCardStatus::Quarantined;
                true
            }
            ExtensionPanelAction::ReverifyExtension(extension_id) => {
                let Some(ext) = self
                    .extensions
                    .iter_mut()
                    .find(|item| item.extension_id == extension_id)
                else {
                    return false;
                };
                if ext.status != ExtensionCardStatus::Quarantined {
                    return false;
                }
                ext.status = ExtensionCardStatus::VerifiedDisabled;
                true
            }
        }
    }
}
