pub mod bank;
pub mod conflict;
pub mod layout;
pub mod mapping;
pub mod persistence;

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use bank::{BankWindow, DEFAULT_BANK_SIZE};
pub use conflict::{
    BindingConflict, ConflictKind, ConflictResolution, apply_conflict_resolution,
    detect_binding_conflicts, detect_binding_map_conflicts,
};
pub use layout::{
    DEFAULT_MCU_LCD_COLUMNS, DEFAULT_MCU_LCD_ROWS, DEFAULT_MCU_STRIP_COUNT, FaderResolution,
    SurfaceLayout, SurfaceStrip, TransportButton, VPotMode,
};
pub use mapping::{
    BindingTarget, MAX_MIDI_CC, MAX_MIDI_CHANNEL, MAX_MIDI_NOTE, MAX_NRPN_PARAM,
    MIN_STEPPED_CURVE_STEPS, MappingSource, ParameterBinding, ResponseCurve, TakeoverMode,
    normalize_f64,
};
pub use persistence::{
    ControlSurfaceEnvelope, build_envelope, compute_state_checksum_hex, compute_state_checksum_u64,
    decode_envelope_value, decode_preset_json, encode_preset_json,
    load_control_surface_from_project, save_control_surface_to_project,
};

pub const CONTROL_SURFACE_EXTENSION_KEY: &str = "control_surface_v1";
pub const CONTROL_SURFACE_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ControlSurfaceError {
    #[error("invalid control surface layout: {reason}")]
    InvalidLayout { reason: String },
    #[error("invalid bank window: {reason}")]
    InvalidBankWindow { reason: String },
    #[error("invalid mapping source: {reason}")]
    InvalidMappingSource { reason: String },
    #[error("invalid parameter binding: {reason}")]
    InvalidBinding { reason: String },
    #[error("binding id mismatch: key '{key}' does not match binding.id '{binding_id}'")]
    BindingKeyMismatch { key: String, binding_id: String },
    #[error("binding not found: '{binding_id}'")]
    BindingNotFound { binding_id: String },
    #[error("missing schema_version in control surface payload")]
    MissingSchemaVersion,
    #[error("unsupported control surface schema_version {found} (max supported: {max_supported})")]
    UnsupportedSchemaVersion { found: u32, max_supported: u32 },
    #[error("control surface checksum mismatch: expected {expected}, got {actual}")]
    ChecksumMismatch { expected: String, actual: String },
    #[error("control surface serialization failed: {message}")]
    Serialization { message: String },
    #[error("control surface deserialization failed: {message}")]
    Deserialization { message: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ControlSurfaceState {
    pub preset_name: String,
    pub layout: SurfaceLayout,
    pub bank: BankWindow,
    pub bindings: BTreeMap<String, ParameterBinding>,
}

impl Default for ControlSurfaceState {
    fn default() -> Self {
        Self::new_mcu_default("Default MCU 8ch")
    }
}

impl ControlSurfaceState {
    #[must_use]
    pub fn new_mcu_default(preset_name: impl Into<String>) -> Self {
        Self {
            preset_name: preset_name.into(),
            layout: SurfaceLayout::mcu_8_channel(),
            bank: BankWindow::standard_8ch(),
            bindings: BTreeMap::new(),
        }
    }

    pub fn upsert_binding(&mut self, binding: ParameterBinding) -> Result<(), ControlSurfaceError> {
        let normalized = binding.normalized();
        normalized.validate()?;
        self.bindings.insert(normalized.id.clone(), normalized);
        Ok(())
    }

    pub fn remove_binding(&mut self, binding_id: &str) -> Option<ParameterBinding> {
        self.bindings.remove(binding_id)
    }

    #[must_use]
    pub fn detect_conflicts(&self) -> Vec<BindingConflict> {
        detect_binding_map_conflicts(&self.bindings)
    }

    #[must_use]
    pub fn normalized(&self) -> Self {
        let bindings = self
            .bindings
            .iter()
            .map(|(k, v)| (k.clone(), v.normalized()))
            .collect();
        Self {
            preset_name: self.preset_name.clone(),
            layout: self.layout.clone(),
            bank: self.bank,
            bindings,
        }
    }

    pub fn validate(&self) -> Result<(), ControlSurfaceError> {
        if self.preset_name.trim().is_empty() {
            return Err(ControlSurfaceError::InvalidLayout {
                reason: "preset_name must not be empty".to_owned(),
            });
        }
        self.layout.validate()?;
        self.bank.validate()?;
        for (key, binding) in &self.bindings {
            if key != &binding.id {
                return Err(ControlSurfaceError::BindingKeyMismatch {
                    key: key.clone(),
                    binding_id: binding.id.clone(),
                });
            }
            binding.validate()?;
        }
        Ok(())
    }
}
