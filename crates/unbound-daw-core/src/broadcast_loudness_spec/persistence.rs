use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::model::Project;

use super::evaluator::{
    LoudnessMeasurement, MAX_VALID_LUFS, MIN_VALID_LUFS, normalize_zero, round_thousandths,
};
use super::standards::LoudnessStandardId;
use super::{
    BROADCAST_LOUDNESS_QC_EXTENSION_KEY, BROADCAST_LOUDNESS_SCHEMA_VERSION_V1,
    BroadcastLoudnessError,
};

pub const DEFAULT_LIMITER_CEILING_DBTP: f64 = -1.0;
pub const MIN_LIMITER_CEILING_DBTP: f64 = -12.0;
pub const MAX_LIMITER_CEILING_DBTP: f64 = 0.0;

fn default_schema_version() -> u32 {
    BROADCAST_LOUDNESS_SCHEMA_VERSION_V1
}

fn default_comparison_standards() -> BTreeSet<LoudnessStandardId> {
    LoudnessStandardId::all().iter().copied().collect()
}

fn default_limiter_ceiling_dbtp() -> f64 {
    DEFAULT_LIMITER_CEILING_DBTP
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BroadcastLoudnessConfig {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub primary_standard: LoudnessStandardId,
    #[serde(default = "default_comparison_standards")]
    pub comparison_standards: BTreeSet<LoudnessStandardId>,
    #[serde(default = "default_limiter_ceiling_dbtp")]
    pub limiter_ceiling_dbtp: f64,
    #[serde(default)]
    pub norm_audition_enabled: bool,
    #[serde(default)]
    pub dialogue_gating_enabled: bool,
    #[serde(default)]
    pub custom_target_lufs: Option<f64>,
    #[serde(default)]
    pub last_measurement: Option<LoudnessMeasurement>,
    #[serde(default)]
    pub last_certificate_checksum_hex: Option<String>,
    #[serde(default)]
    pub extra_metadata: BTreeMap<String, String>,
}

impl Default for BroadcastLoudnessConfig {
    fn default() -> Self {
        Self {
            schema_version: BROADCAST_LOUDNESS_SCHEMA_VERSION_V1,
            primary_standard: LoudnessStandardId::EbuR128,
            comparison_standards: default_comparison_standards(),
            limiter_ceiling_dbtp: DEFAULT_LIMITER_CEILING_DBTP,
            norm_audition_enabled: false,
            dialogue_gating_enabled: false,
            custom_target_lufs: None,
            last_measurement: None,
            last_certificate_checksum_hex: None,
            extra_metadata: BTreeMap::new(),
        }
    }
}

impl BroadcastLoudnessConfig {
    pub fn validate(&self) -> Result<(), BroadcastLoudnessError> {
        if self.schema_version == 0 || self.schema_version > BROADCAST_LOUDNESS_SCHEMA_VERSION_V1 {
            return Err(BroadcastLoudnessError::UnsupportedSchemaVersion {
                version: self.schema_version,
            });
        }
        if !self.limiter_ceiling_dbtp.is_finite() {
            return Err(BroadcastLoudnessError::NonFiniteValue {
                field: "limiter_ceiling_dbtp",
            });
        }
        if !(MIN_LIMITER_CEILING_DBTP..=MAX_LIMITER_CEILING_DBTP)
            .contains(&self.limiter_ceiling_dbtp)
        {
            return Err(BroadcastLoudnessError::OutOfRange {
                field: "limiter_ceiling_dbtp",
                detail: format!(
                    "expected [{MIN_LIMITER_CEILING_DBTP}, {MAX_LIMITER_CEILING_DBTP}], got {}",
                    self.limiter_ceiling_dbtp
                ),
            });
        }
        if let Some(target) = self.custom_target_lufs {
            if !target.is_finite() {
                return Err(BroadcastLoudnessError::NonFiniteValue {
                    field: "custom_target_lufs",
                });
            }
            if !(MIN_VALID_LUFS..=MAX_VALID_LUFS).contains(&target) {
                return Err(BroadcastLoudnessError::OutOfRange {
                    field: "custom_target_lufs",
                    detail: format!("expected [{MIN_VALID_LUFS}, {MAX_VALID_LUFS}], got {target}"),
                });
            }
        }
        if let Some(measurement) = &self.last_measurement {
            measurement.validate()?;
        }
        Ok(())
    }

    pub fn sanitized(&self) -> Self {
        let ceiling = if self.limiter_ceiling_dbtp.is_finite() {
            round_thousandths(
                self.limiter_ceiling_dbtp
                    .clamp(MIN_LIMITER_CEILING_DBTP, MAX_LIMITER_CEILING_DBTP),
            )
        } else {
            DEFAULT_LIMITER_CEILING_DBTP
        };
        let custom_target_lufs = self.custom_target_lufs.and_then(|v| {
            if v.is_finite() {
                Some(normalize_zero(v.clamp(MIN_VALID_LUFS, MAX_VALID_LUFS)))
            } else {
                None
            }
        });
        let comparison_standards = if self.comparison_standards.is_empty() {
            default_comparison_standards()
        } else {
            self.comparison_standards.clone()
        };
        Self {
            schema_version: BROADCAST_LOUDNESS_SCHEMA_VERSION_V1,
            primary_standard: self.primary_standard,
            comparison_standards,
            limiter_ceiling_dbtp: ceiling,
            norm_audition_enabled: self.norm_audition_enabled,
            dialogue_gating_enabled: self.dialogue_gating_enabled,
            custom_target_lufs,
            last_measurement: self.last_measurement.map(|m| m.sanitized()),
            last_certificate_checksum_hex: self.last_certificate_checksum_hex.clone(),
            extra_metadata: self.extra_metadata.clone(),
        }
    }

    pub fn to_extra_field_value(&self) -> Result<serde_json::Value, BroadcastLoudnessError> {
        self.validate()?;
        serde_json::to_value(self).map_err(|err| BroadcastLoudnessError::SerializationFailed {
            message: err.to_string(),
        })
    }

    pub fn from_extra_field_value(
        value: &serde_json::Value,
    ) -> Result<Self, BroadcastLoudnessError> {
        let parsed: Self = serde_json::from_value(value.clone()).map_err(|err| {
            BroadcastLoudnessError::DeserializationFailed {
                message: err.to_string(),
            }
        })?;
        parsed.validate()?;
        Ok(parsed)
    }
}

pub fn save_broadcast_loudness_config(
    project: &mut Project,
    config: &BroadcastLoudnessConfig,
) -> Result<(), BroadcastLoudnessError> {
    let value = config.to_extra_field_value()?;
    project
        .extra_fields
        .insert(BROADCAST_LOUDNESS_QC_EXTENSION_KEY.to_owned(), value);
    Ok(())
}

pub fn load_broadcast_loudness_config(
    project: &Project,
) -> Result<Option<BroadcastLoudnessConfig>, BroadcastLoudnessError> {
    let Some(value) = project
        .extra_fields
        .get(BROADCAST_LOUDNESS_QC_EXTENSION_KEY)
    else {
        return Ok(None);
    };
    let parsed = BroadcastLoudnessConfig::from_extra_field_value(value)?;
    Ok(Some(parsed))
}

pub fn load_broadcast_loudness_config_or_default(
    project: &Project,
) -> Result<BroadcastLoudnessConfig, BroadcastLoudnessError> {
    Ok(load_broadcast_loudness_config(project)?.unwrap_or_default())
}

pub fn remove_broadcast_loudness_config(project: &mut Project) -> bool {
    project
        .extra_fields
        .remove(BROADCAST_LOUDNESS_QC_EXTENSION_KEY)
        .is_some()
}
