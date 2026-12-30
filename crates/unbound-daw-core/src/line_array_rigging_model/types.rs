use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const LINE_ARRAY_RIGGING_EXT_KEY: &str = "line_array_rigging_model_v1";
pub const LINE_ARRAY_SCHEMA_VERSION: u32 = 1;
pub const MAX_ARRAY_CABINETS: usize = 24;
pub const MAX_AUDIENCE_PLANES: usize = 8;
pub const MAX_COVERAGE_PROBES: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CabinetFormatKind {
    LargeFormat12Inch,
    MediumFormat10Inch,
    CompactFormat8Inch,
    ConstantCurvature,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RiggingSuspensionMode {
    SinglePointPick,
    DualPointFrontRear,
    GroundStackBase,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CabinetSpec {
    pub cabinet_index: u8,
    pub format: CabinetFormatKind,
    pub splay_deg: f64,
    pub weight_kg: f64,
    pub height_m: f64,
    pub nominal_dispersion_v_deg: f64,
    pub max_spl_1m_db: f64,
    pub gain_trim_db: f64,
    pub hf_compensation_db: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudiencePlaneSpec {
    pub plane_id: String,
    pub start_x_m: f64,
    pub start_z_m: f64,
    pub end_x_m: f64,
    pub end_z_m: f64,
    pub ear_height_m: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AtmosphericCondition {
    pub temperature_c: f64,
    pub relative_humidity_pct: f64,
    pub pressure_kpa: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LineArrayRiggingDocument {
    pub schema_version: u32,
    pub venue_name: String,
    pub trim_height_m: f64,
    pub bumper_tilt_deg: f64,
    pub bumper_weight_kg: f64,
    pub max_rated_load_kg: f64,
    pub safety_factor_min: f64,
    pub suspension_mode: RiggingSuspensionMode,
    pub atmosphere: AtmosphericCondition,
    pub cabinets: Vec<CabinetSpec>,
    pub audience_planes: Vec<AudiencePlaneSpec>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CabinetWorldPose {
    pub cabinet_index: u8,
    pub pos_x_m: f64,
    pub pos_z_m: f64,
    pub cumulative_tilt_deg: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RiggingMechanicalReport {
    pub total_weight_kg: f64,
    pub front_motor_load_kg: f64,
    pub rear_motor_load_kg: f64,
    pub center_of_gravity_x_m: f64,
    pub center_of_gravity_z_m: f64,
    pub lowest_cabinet_trim_m: f64,
    pub achieved_safety_factor: f64,
    pub load_compliant: bool,
    pub poses: Vec<CabinetWorldPose>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CoverageProbeSample {
    pub distance_x_m: f64,
    pub ear_z_m: f64,
    pub spl_1khz_db: f64,
    pub spl_4khz_db: f64,
    pub spl_8khz_db: f64,
    pub air_loss_8khz_db: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CoverageSimulationReport {
    pub probes: Vec<CoverageProbeSample>,
    pub front_to_back_delta_1khz_db: f64,
    pub uniformity_std_dev_db: f64,
    pub peak_spl_db: f64,
    pub min_spl_db: f64,
    pub band_means_db: BTreeMap<u32, f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PersistedRiggingEnvelope {
    pub schema_version: u32,
    pub payload_canonical_json: String,
    pub fnv1a_checksum: u64,
}

#[derive(Debug, Error, Clone, PartialEq)]
pub enum LineArrayRiggingError {
    #[error("音箱数量 {0} 超出有效范围 1..=24")]
    InvalidCabinetCount(usize),
    #[error("箱间张角 {0} 超出机械允许范围 0.0..=15.0 度")]
    InvalidSplayAngle(f64),
    #[error("字段 {0} 包含非有限数值参数")]
    NonFiniteParameter(&'static str),
    #[error("观众席平面数量 {0} 超出有效范围 1..=8")]
    InvalidAudiencePlaneCount(usize),
    #[error("吊挂机械载荷超出安全工作极限")]
    RiggingOverload,
    #[error("数据结构版本不匹配：期望 {expected}，实际 {found}")]
    SchemaVersionMismatch { expected: u32, found: u32 },
    #[error("校验和不匹配：期望 {expected}，实际 {found}")]
    ChecksumMismatch { expected: u64, found: u64 },
    #[error("序列化或反序列化失败：{0}")]
    Serialization(String),
}
