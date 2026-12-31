use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

pub const MAGQUENCH_EXTRA_KEY: &str = "magquench_ae_model_v1";
pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_64_PRIME: u64 = 0x0100_0000_01b3;
pub const MAX_COIL_SECTORS: usize = 24;
pub const MAX_AE_SENSORS: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum QuenchSourceKind {
    ConductorStickSlip,
    EpoxyMicroCrack,
    HeliumFilmBoiling,
    MechanicalPreloadRelax,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum QuenchRiskLevel {
    NominalCold,
    TrainingWatch,
    PrecursorWarning,
    ImmediateDumpAlarm,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MagnetCoilSpec {
    pub coil_diameter_m: f64,
    pub nominal_current_a: f64,
    pub helium_temp_k: f64,
    pub acoustic_velocity_m_s: f64,
    pub felicity_warn_ratio: f64,
    pub boiling_floor_alarm_db: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CryoAeSensorNode {
    pub sensor_id: u16,
    pub sector_label_zh: String,
    pub azimuth_deg: f64,
    pub sample_rate_hz: u32,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct QuenchSectorAssessment {
    pub sector_id: u16,
    pub source_kind: QuenchSourceKind,
    pub ramp_current_a: f64,
    pub prev_max_current_a: f64,
    pub felicity_ratio: f64,
    pub boiling_floor_db: f64,
    pub risk_level: QuenchRiskLevel,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MagquenchAeModel {
    pub schema_version: u32,
    pub magnet_tag: String,
    pub coil_spec: MagnetCoilSpec,
    pub sensors: BTreeMap<u16, CryoAeSensorNode>,
    pub active_sensor_ids: BTreeSet<u16>,
    pub assessments: Vec<QuenchSectorAssessment>,
    pub checksum_fnv1a64: u64,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum MagquenchModelError {
    #[error("超导磁体编号不能为空")]
    EmptyMagnetTag,
    #[error("磁体几何、额定电流或低温声速参数非法")]
    InvalidCoilSpec,
    #[error("声发射测点数量超出上限（最多 32 路）")]
    SensorCapacityExceeded,
    #[error("失超观测指标包含非有限数值或越界参数")]
    InvalidObservation,
    #[error("失超模型校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("失超模型编解码失败：{0}")]
    CodecFailed(String),
}
