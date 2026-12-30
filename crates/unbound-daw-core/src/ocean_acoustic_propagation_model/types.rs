use crate::ocean_acoustic_propagation_model::mackenzie::validate_environment;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

pub const OCEAN_PROPAGATION_EXTRA_KEY: &str = "ocean_acoustic_propagation_model_v1";
pub const OCEAN_PROPAGATION_SCHEMA_VERSION: u32 = 1;
pub const MAX_TRACK_TARGETS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SpreadingLaw {
    Spherical,
    Practical,
    Cylindrical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum TargetMotionKind {
    Closing,
    Opening,
    Stationary,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OceanEnvironmentSpec {
    pub temperature_c: f64,
    pub salinity_psu: f64,
    pub depth_m: f64,
    pub spreading_law: SpreadingLaw,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SonarTargetObservation {
    pub target_id: String,
    pub target_name: String,
    pub bearing_deg: f64,
    pub range_m: f64,
    pub source_level_db: f64,
    pub noise_level_db: f64,
    pub array_di_db: f64,
    pub detection_threshold_db: f64,
    pub rest_freq_hz: f64,
    pub observed_freq_hz: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TargetTrackEvaluation {
    pub target_id: String,
    pub sound_speed_m_s: f64,
    pub transmission_loss_db: f64,
    pub signal_excess_db: f64,
    pub radial_velocity_m_s: f64,
    pub motion_kind: TargetMotionKind,
    pub detected: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OceanAcousticPropagationModel {
    pub schema_version: u32,
    pub mission_name: String,
    pub environment: OceanEnvironmentSpec,
    pub observations: BTreeMap<String, SonarTargetObservation>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum OceanPropagationError {
    #[error("海水温度、盐度或水深超出 Mackenzie 公式适用范围")]
    EnvironmentOutOfRange,
    #[error("观测距离或频率参数必须为正有限值")]
    InvalidAcousticParameter,
    #[error("目标观测数量超出上限（最多 64 个）")]
    TargetCapacityExceeded,
    #[error("传播模型校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("传播模型编解码失败：{0}")]
    CodecFailed(String),
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

impl OceanAcousticPropagationModel {
    pub fn default_environment() -> OceanEnvironmentSpec {
        OceanEnvironmentSpec {
            temperature_c: 15.0,
            salinity_psu: 35.0,
            depth_m: 0.0,
            spreading_law: SpreadingLaw::Spherical,
        }
    }

    pub fn new(
        mission_name: impl Into<String>,
        environment: OceanEnvironmentSpec,
    ) -> Result<Self, OceanPropagationError> {
        validate_environment(&environment)?;
        let mut model = Self {
            schema_version: OCEAN_PROPAGATION_SCHEMA_VERSION,
            mission_name: mission_name.into(),
            environment,
            observations: BTreeMap::new(),
            checksum_fnv1a_64: 0,
        };
        let _ = model.recompute_checksum()?;
        Ok(model)
    }

    pub fn validate(&self) -> Result<(), OceanPropagationError> {
        if self.observations.len() > MAX_TRACK_TARGETS {
            return Err(OceanPropagationError::TargetCapacityExceeded);
        }
        validate_environment(&self.environment)?;
        for obs in self.observations.values() {
            if !obs.bearing_deg.is_finite()
                || !obs.range_m.is_finite()
                || obs.range_m <= 0.0
                || !obs.source_level_db.is_finite()
                || !obs.noise_level_db.is_finite()
                || !obs.array_di_db.is_finite()
                || !obs.detection_threshold_db.is_finite()
                || !obs.rest_freq_hz.is_finite()
                || obs.rest_freq_hz <= 0.0
                || !obs.observed_freq_hz.is_finite()
            {
                return Err(OceanPropagationError::InvalidAcousticParameter);
            }
        }
        Ok(())
    }

    pub fn recompute_checksum(&mut self) -> Result<u64, OceanPropagationError> {
        self.checksum_fnv1a_64 = 0;
        let bytes = serde_json::to_vec(self)
            .map_err(|err| OceanPropagationError::CodecFailed(err.to_string()))?;
        let digest = fnv1a_64(&bytes);
        self.checksum_fnv1a_64 = digest;
        Ok(digest)
    }

    pub fn verify_checksum(&self) -> Result<(), OceanPropagationError> {
        let mut copy = self.clone();
        let expected = copy.checksum_fnv1a_64;
        let actual = copy.recompute_checksum()?;
        if expected != actual {
            return Err(OceanPropagationError::ChecksumMismatch { expected, actual });
        }
        Ok(())
    }

    pub fn to_extra_field_json(&self) -> Result<String, OceanPropagationError> {
        self.validate()?;
        serde_json::to_string(self)
            .map_err(|err| OceanPropagationError::CodecFailed(err.to_string()))
    }

    pub fn from_extra_field_json(payload: &str) -> Result<Self, OceanPropagationError> {
        let model: Self = serde_json::from_str(payload)
            .map_err(|err| OceanPropagationError::CodecFailed(err.to_string()))?;
        model.validate()?;
        model.verify_checksum()?;
        Ok(model)
    }
}
