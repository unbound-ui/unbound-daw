use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const SUB_ARRAY_PLANNER_EXT_KEY: &str = "sub_array_steering_planner_v1";
pub const SUB_ARRAY_SCHEMA_VERSION: u32 = 1;
pub const MAX_SUB_ELEMENTS: usize = 16;
pub const POLAR_ANGLE_BINS: usize = 72;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SubArrayTopology {
    BroadsideLine,
    ElectronicArc,
    EndFireLine,
    CardioidCsa,
    GradientCardioid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PolaritySign {
    Normal,
    Inverted,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubElementNode {
    pub element_id: u8,
    pub pos_x_m: f64,
    pub pos_y_m: f64,
    pub delay_ms: f64,
    pub gain_db: f64,
    pub polarity: PolaritySign,
    pub rear_facing: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubArrayPlanRequest {
    pub schema_version: u32,
    pub topology: SubArrayTopology,
    pub element_count: usize,
    pub spacing_m: f64,
    pub center_freq_hz: f64,
    pub arc_opening_deg: f64,
    pub temperature_c: f64,
    pub rear_rejection_target_db: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PolarBinResponse {
    pub azimuth_deg: f64,
    pub spl_rel_db: f64,
    pub phase_rad: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubArraySteeringPlan {
    pub schema_version: u32,
    pub topology: SubArrayTopology,
    pub center_freq_hz: f64,
    pub speed_of_sound_mps: f64,
    pub elements: Vec<SubElementNode>,
    pub polar_bins: Vec<PolarBinResponse>,
    pub front_to_back_ratio_db: f64,
    pub beamwidth_minus6db_deg: f64,
    pub stage_bleed_avg_db: f64,
    pub freq_fbr_curve_db: BTreeMap<u32, f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PersistedSubArrayEnvelope {
    pub schema_version: u32,
    pub payload_canonical_json: String,
    pub fnv1a_checksum: u64,
}

#[derive(Debug, Error, Clone, PartialEq)]
pub enum SubArrayPlannerError {
    #[error("超低音单元数量 {0} 对当前拓扑无效")]
    InvalidElementCount(usize),
    #[error("单元间距 {0} 米超出有效范围 0.25..=6.0 米")]
    InvalidSpacing(f64),
    #[error("中心频率 {0} 赫兹超出有效范围 25.0..=160.0 赫兹")]
    InvalidCenterFrequency(f64),
    #[error("电子弧形张角 {0} 度超出有效范围 0.0..=150.0 度")]
    InvalidArcOpening(f64),
    #[error("字段 {0} 包含非有限数值")]
    NonFiniteParameter(&'static str),
    #[error("架构版本不匹配：期望 {expected}，实际 {found}")]
    SchemaVersionMismatch { expected: u32, found: u32 },
    #[error("校验和不匹配：期望 {expected}，实际 {found}")]
    ChecksumMismatch { expected: u64, found: u64 },
    #[error("序列化失败：{0}")]
    Serialization(String),
}
