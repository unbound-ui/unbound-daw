use serde::{Deserialize, Serialize};
use thiserror::Error;

pub mod console_topology;
pub mod persistence;
pub mod tape_formula;

#[cfg(test)]
mod tests;

pub use console_topology::{
    ConsoleTopology, ConsoleTopologyProfile, GROUP_LINK_SLOT_COUNT, GroupLinkConfig,
    GroupLinkDelta, GroupLinkSlot, MAX_GROUP_DRIVE_TRIM_DB, MIN_GROUP_DRIVE_TRIM_DB,
    TrackTapeConsoleOverride, assign_track_to_group, propagate_group_delta,
    remove_track_from_group,
};
pub use persistence::{
    TAPE_CONSOLE_STUDIO_EXTENSION_KEY, TAPE_CONSOLE_STUDIO_SCHEMA_VERSION,
    load_tape_console_from_project, save_tape_console_to_project,
};
pub use tape_formula::{
    BiasCalibration, DEFAULT_BIAS_TRIM_DB, DEFAULT_HEAD_GAP_UM, MAX_BIAS_TRIM_DB, MAX_HEAD_GAP_UM,
    MIN_BIAS_TRIM_DB, MIN_HEAD_GAP_UM, TapeEqStandard, TapeFormula, TapeFormulaPhysics,
    TapeSpeedIps,
};

pub const MIN_STUDIO_DRIVE_DB: f32 = -12.0;
pub const MAX_STUDIO_DRIVE_DB: f32 = 24.0;
pub const DEFAULT_STUDIO_DRIVE_DB: f32 = 0.0;
pub const MIN_STUDIO_OUTPUT_TRIM_DB: f32 = -24.0;
pub const MAX_STUDIO_OUTPUT_TRIM_DB: f32 = 12.0;
pub const DEFAULT_STUDIO_OUTPUT_TRIM_DB: f32 = 0.0;
pub const MIN_UNIT_AMOUNT: f32 = 0.0;
pub const MAX_UNIT_AMOUNT: f32 = 1.0;
pub const DEFAULT_CROSSTALK_AMOUNT: f32 = 0.25;
pub const DEFAULT_WOW_FLUTTER_AMOUNT: f32 = 0.15;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum TapeConsoleModelError {
    #[error("unsupported tape console schema version: {found} (expected 1..={max_supported})")]
    UnsupportedSchemaVersion { found: u32, max_supported: u32 },
    #[error("invalid tape console group slot index: {index} (expected 0..{max_slots})")]
    InvalidGroupSlot { index: usize, max_slots: usize },
    #[error("invalid float field {field}")]
    NonFiniteFloat { field: &'static str },
    #[error("field {field} out of range")]
    OutOfRange { field: &'static str },
    #[error("missing schema_version in tape console payload")]
    MissingSchemaVersion,
    #[error("serialization error: {message}")]
    Serialization { message: String },
    #[error("deserialization error: {message}")]
    Deserialization { message: String },
}

pub(crate) fn sanitize_f32_clamped(value: f32, min: f32, max: f32, default: f32) -> f32 {
    if !value.is_finite() {
        return normalize_signed_zero(default.clamp(min, max));
    }
    normalize_signed_zero(value.clamp(min, max))
}

pub(crate) fn normalize_signed_zero(value: f32) -> f32 {
    if value == 0.0 { 0.0 } else { value }
}

pub(crate) fn validate_f32_range(
    field: &'static str,
    value: f32,
    min: f32,
    max: f32,
) -> Result<(), TapeConsoleModelError> {
    if !value.is_finite() {
        return Err(TapeConsoleModelError::NonFiniteFloat { field });
    }
    if value < min || value > max {
        return Err(TapeConsoleModelError::OutOfRange { field });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TapeConsoleStudioState {
    pub schema_version: u32,
    pub tape_formula: TapeFormula,
    pub tape_speed: TapeSpeedIps,
    pub bias_calibration: BiasCalibration,
    pub console_topology: ConsoleTopology,
    pub drive_db: f32,
    pub output_trim_db: f32,
    pub crosstalk_amount: f32,
    pub noise_enabled: bool,
    pub wow_flutter_amount: f32,
    pub bypass: bool,
    pub groups: [GroupLinkConfig; GROUP_LINK_SLOT_COUNT],
    #[serde(default)]
    pub track_overrides: std::collections::BTreeMap<u32, TrackTapeConsoleOverride>,
}

impl Default for TapeConsoleStudioState {
    fn default() -> Self {
        Self {
            schema_version: TAPE_CONSOLE_STUDIO_SCHEMA_VERSION,
            tape_formula: TapeFormula::default(),
            tape_speed: TapeSpeedIps::default(),
            bias_calibration: BiasCalibration::default(),
            console_topology: ConsoleTopology::default(),
            drive_db: DEFAULT_STUDIO_DRIVE_DB,
            output_trim_db: DEFAULT_STUDIO_OUTPUT_TRIM_DB,
            crosstalk_amount: DEFAULT_CROSSTALK_AMOUNT,
            noise_enabled: false,
            wow_flutter_amount: DEFAULT_WOW_FLUTTER_AMOUNT,
            bypass: false,
            groups: core::array::from_fn(GroupLinkConfig::default_for_slot),
            track_overrides: std::collections::BTreeMap::new(),
        }
    }
}

impl TapeConsoleStudioState {
    #[must_use]
    pub fn sanitized(&self) -> Self {
        let mut next = self.clone();
        next.sanitize_in_place();
        next
    }

    pub fn sanitize_in_place(&mut self) {
        if self.schema_version == 0 || self.schema_version > TAPE_CONSOLE_STUDIO_SCHEMA_VERSION {
            self.schema_version = TAPE_CONSOLE_STUDIO_SCHEMA_VERSION;
        }
        self.bias_calibration.sanitize_in_place();
        self.drive_db = sanitize_f32_clamped(
            self.drive_db,
            MIN_STUDIO_DRIVE_DB,
            MAX_STUDIO_DRIVE_DB,
            DEFAULT_STUDIO_DRIVE_DB,
        );
        self.output_trim_db = sanitize_f32_clamped(
            self.output_trim_db,
            MIN_STUDIO_OUTPUT_TRIM_DB,
            MAX_STUDIO_OUTPUT_TRIM_DB,
            DEFAULT_STUDIO_OUTPUT_TRIM_DB,
        );
        self.crosstalk_amount = sanitize_f32_clamped(
            self.crosstalk_amount,
            MIN_UNIT_AMOUNT,
            MAX_UNIT_AMOUNT,
            DEFAULT_CROSSTALK_AMOUNT,
        );
        self.wow_flutter_amount = sanitize_f32_clamped(
            self.wow_flutter_amount,
            MIN_UNIT_AMOUNT,
            MAX_UNIT_AMOUNT,
            DEFAULT_WOW_FLUTTER_AMOUNT,
        );
        for group in &mut self.groups {
            group.sanitize_in_place();
        }
        for override_cfg in self.track_overrides.values_mut() {
            override_cfg.sanitize_in_place();
        }
    }

    pub fn validate(&self) -> Result<(), TapeConsoleModelError> {
        if self.schema_version == 0 || self.schema_version > TAPE_CONSOLE_STUDIO_SCHEMA_VERSION {
            return Err(TapeConsoleModelError::UnsupportedSchemaVersion {
                found: self.schema_version,
                max_supported: TAPE_CONSOLE_STUDIO_SCHEMA_VERSION,
            });
        }
        self.bias_calibration.validate()?;
        validate_f32_range(
            "drive_db",
            self.drive_db,
            MIN_STUDIO_DRIVE_DB,
            MAX_STUDIO_DRIVE_DB,
        )?;
        validate_f32_range(
            "output_trim_db",
            self.output_trim_db,
            MIN_STUDIO_OUTPUT_TRIM_DB,
            MAX_STUDIO_OUTPUT_TRIM_DB,
        )?;
        validate_f32_range(
            "crosstalk_amount",
            self.crosstalk_amount,
            MIN_UNIT_AMOUNT,
            MAX_UNIT_AMOUNT,
        )?;
        validate_f32_range(
            "wow_flutter_amount",
            self.wow_flutter_amount,
            MIN_UNIT_AMOUNT,
            MAX_UNIT_AMOUNT,
        )?;
        for group in &self.groups {
            group.validate()?;
        }
        for override_cfg in self.track_overrides.values() {
            override_cfg.validate()?;
        }
        Ok(())
    }

    #[must_use]
    pub fn effective_high_freq_rolloff_hz(&self) -> f32 {
        self.tape_speed
            .effective_rolloff_hz(self.tape_formula, self.bias_calibration.head_gap_um)
    }

    #[must_use]
    pub fn effective_noise_floor_dbfs(&self) -> f32 {
        let base = self.tape_formula.physics().noise_floor_dbfs;
        let offset = self.tape_speed.noise_floor_offset_db();
        normalize_signed_zero(base + offset)
    }
}
