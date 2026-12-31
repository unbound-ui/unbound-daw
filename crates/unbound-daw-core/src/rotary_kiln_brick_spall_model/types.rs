use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

pub const KILN_BRICK_SPALL_EXTRA_KEY: &str = "rotary_kiln_brick_spall_model_v1";
pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_64_PRIME: u64 = 0x0100_0000_01b3;
pub const MAX_KILN_ZONES: usize = 16;
pub const MAX_KILN_SENSORS: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum KilnThermalZoneKind {
    CoolingZone,
    BurningZone,
    TransitionZone,
    PreheatingZone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum BrickSpallSeverity {
    IntactNominal,
    CoatingThinningWatch,
    BrickSpallWarning,
    RedSpotEmergency,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KilnGeometrySpec {
    pub kiln_length_m: f64,
    pub shell_diameter_m: f64,
    pub rotation_rpm: f64,
    pub nominal_brick_thickness_mm: f64,
    pub shell_warn_temp_c: f64,
    pub shell_critical_temp_c: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KilnAcousticSensorNode {
    pub sensor_id: u16,
    pub zone_label_zh: String,
    pub axial_pos_m: f64,
    pub zone_kind: KilnThermalZoneKind,
    pub sample_rate_hz: u32,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BrickSpallAssessment {
    pub zone_id: u16,
    pub circumferential_deg: f64,
    pub impact_rate_per_rev: f64,
    pub remaining_brick_ratio: f64,
    pub shell_temp_c: f64,
    pub severity: BrickSpallSeverity,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RotaryKilnBrickSpallModel {
    pub schema_version: u32,
    pub kiln_tag: String,
    pub geometry: KilnGeometrySpec,
    pub sensors: BTreeMap<u16, KilnAcousticSensorNode>,
    pub active_sensor_ids: BTreeSet<u16>,
    pub assessments: Vec<BrickSpallAssessment>,
    pub checksum_fnv1a64: u64,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum KilnSpallModelError {
    #[error("回转窑编号不能为空")]
    EmptyKilnTag,
    #[error("回转窑几何尺寸、转速或温度阈值非法")]
    InvalidGeometryOrThreshold,
    #[error("监测测点数量超出上限（最多 32 路）")]
    SensorCapacityExceeded,
    #[error("剥落观测指标包含非有限数值或越界参数")]
    InvalidSpallObservation,
    #[error("回转窑剥落模型校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("回转窑剥落模型编解码失败：{0}")]
    CodecFailed(String),
}
