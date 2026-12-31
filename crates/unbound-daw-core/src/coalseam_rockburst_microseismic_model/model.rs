use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

pub const COALSEAM_MICROSEISMIC_EXTRA_KEY: &str = "coalseam_rockburst_microseismic_model_v1";
pub const COALSEAM_MODEL_SCHEMA_VERSION: u32 = 1;
pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_64_PRIME: u64 = 0x0100_0000_01b3;
pub const MAX_WORKFACE_GEOPHONES: usize = 32;
pub const MAX_MICROSEISMIC_EVENTS: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CoalStrataZone {
    ImmediateRoof,
    MainRoofKeyStratum,
    CoalSeamFront,
    GobGoafEdge,
    FloorHeaveZone,
}

impl CoalStrataZone {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ImmediateRoof => "直接顶",
            Self::MainRoofKeyStratum => "基本顶关键层",
            Self::CoalSeamFront => "煤壁前方应力集中区",
            Self::GobGoafEdge => "采空区边缘",
            Self::FloorHeaveZone => "底板底鼓带",
        }
    }

    pub(crate) fn tag_byte(self) -> u8 {
        match self {
            Self::ImmediateRoof => 0,
            Self::MainRoofKeyStratum => 1,
            Self::CoalSeamFront => 2,
            Self::GobGoafEdge => 3,
            Self::FloorHeaveZone => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum RockburstHazardGrade {
    NoneHazard,
    WeakHazard,
    ModerateHazard,
    StrongHazard,
}

impl RockburstHazardGrade {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NoneHazard => "无冲击危险",
            Self::WeakHazard => "弱冲击危险",
            Self::ModerateHazard => "中等冲击危险",
            Self::StrongHazard => "强冲击危险",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GeophoneChannelSpec {
    pub channel_id: u16,
    pub label_zh: String,
    pub zone: CoalStrataZone,
    pub east_m: f64,
    pub north_m: f64,
    pub depth_m: f64,
    pub sample_rate_hz: u32,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct StrataVelocityParams {
    pub p_wave_speed_m_s: f64,
    pub s_wave_speed_m_s: f64,
    pub quality_factor_q: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MicroseismicEventRecord {
    pub event_id: u64,
    pub timestamp_ms: u64,
    pub east_m: f64,
    pub north_m: f64,
    pub depth_m: f64,
    pub energy_joules: f64,
    pub local_magnitude_ml: f64,
    pub p_s_diff_s: f64,
    pub energy_index_ei: f64,
    pub zone: CoalStrataZone,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RockburstPrecursorAssessment {
    pub b_value: f64,
    pub total_energy_joules: f64,
    pub mean_energy_index: f64,
    pub event_rate_per_hour: f64,
    pub hazard_grade: RockburstHazardGrade,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CoalseamRockburstMicroseismicModel {
    pub schema_version: u32,
    pub mine_name_zh: String,
    pub workface_code: String,
    pub velocity: StrataVelocityParams,
    pub geophones: BTreeMap<u16, GeophoneChannelSpec>,
    pub active_channel_ids: BTreeSet<u16>,
    pub events: Vec<MicroseismicEventRecord>,
    pub checksum_fnv1a64: u64,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CoalseamModelError {
    #[error("工作面编号不能为空")]
    EmptyWorkfaceCode,
    #[error("煤岩波速参数非法")]
    InvalidVelocityParams,
    #[error("检波器通道数量超出上限")]
    GeophoneCapacityExceeded,
    #[error("微震事件数量超出上限")]
    EventCapacityExceeded,
    #[error("微震观测数值包含非有限数或越界值")]
    InvalidObservationMetric,
    #[error("冲击地压微震模型校验和不匹配")]
    ChecksumMismatch,
    #[error("冲击地压微震模型编解码失败")]
    CodecFailed,
}
