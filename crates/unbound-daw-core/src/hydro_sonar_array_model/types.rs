use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

pub const HYDRO_ARRAY_MODEL_EXTRA_KEY: &str = "hydro_sonar_array_model_v1";
pub const HYDRO_ARRAY_SCHEMA_VERSION: u32 = 1;
pub const MAX_HYDROPHONE_ELEMENTS: usize = 32;
pub const MAX_STEER_BEAMS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ArrayTopologyKind {
    UniformLinear,
    UniformCircular,
    PlanarGrid,
    TowedLine,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HydrophoneElementSpec {
    pub element_id: u16,
    pub pos_x_m: f64,
    pub pos_y_m: f64,
    pub pos_z_m: f64,
    pub sensitivity_db_re_1v_upa: f64,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BeamSteeringDelay {
    pub element_id: u16,
    pub relative_delay_s: f64,
    pub shading_weight: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BeamSteeringTable {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub sound_speed_m_s: f64,
    pub estimated_di_db: f64,
    pub element_delays: Vec<BeamSteeringDelay>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HydroSonarArrayModel {
    pub schema_version: u32,
    pub array_name: String,
    pub topology: ArrayTopologyKind,
    pub nominal_sound_speed_m_s: f64,
    pub elements: BTreeMap<u16, HydrophoneElementSpec>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum HydroArrayModelError {
    #[error("水听器阵元数量超出上限（最多 32 个）")]
    ElementCapacityExceeded,
    #[error("启用阵元数量不足，至少需要 2 个水听器")]
    InsufficientActiveElements,
    #[error("阵元坐标或灵敏度包含非有限数值：{0}")]
    NonFiniteParameter(String),
    #[error("海水声速参数无效：必须位于 1400 至 1600 米每秒之间")]
    InvalidSoundSpeed,
    #[error("阵列名称不能为空")]
    EmptyArrayName,
    #[error("波束方位角或俯仰角超出有效范围")]
    InvalidSteeringAngle,
    #[error("阵列模型校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("阵列模型编解码失败：{0}")]
    CodecFailed(String),
}
