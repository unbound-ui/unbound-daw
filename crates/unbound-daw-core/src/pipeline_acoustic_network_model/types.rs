use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

pub const PIPE_NETWORK_EXTRA_KEY: &str = "pipeline_acoustic_network_model_v1";
pub const PIPE_NETWORK_SCHEMA_VERSION: u32 = 1;
pub const MAX_PIPE_SEGMENTS: usize = 64;
pub const MAX_PIPE_SENSORS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PipeMaterialKind {
    CarbonSteel,
    DuctileIron,
    CastIron,
    HdpePolymer,
    PvcRigid,
    AsbestosCement,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ConveyedFluidKind {
    PotableWater,
    CrudeOil,
    RefinedFuel,
    DistrictHeatingWater,
    PressurizedNaturalGas,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PipeConstraintMode {
    BuriedAnchored,
    AboveGroundExpansionJoint,
    ThinWallUnconstrained,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PipeSegmentSpec {
    pub segment_id: u16,
    pub label_zh: String,
    pub material: PipeMaterialKind,
    pub fluid: ConveyedFluidKind,
    pub constraint: PipeConstraintMode,
    pub length_m: f64,
    pub inner_diameter_m: f64,
    pub wall_thickness_m: f64,
    pub elastic_modulus_pa: f64,
    pub fluid_bulk_modulus_pa: f64,
    pub fluid_free_wave_speed_m_s: f64,
    pub operating_pressure_mpa: f64,
    pub fluid_temp_c: f64,
    pub attenuation_db_per_100m: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PipeSensorNode {
    pub sensor_id: u16,
    pub station_label_zh: String,
    pub chainage_m: f64,
    pub sample_rate_hz: u32,
    pub clock_offset_us: f64,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DispersionWaveSpeedResult {
    pub segment_id: u16,
    pub free_fluid_speed_m_s: f64,
    pub effective_wave_speed_m_s: f64,
    pub shell_compliance_factor: f64,
    pub segment_travel_time_s: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LeakLocalizationSolution {
    pub upstream_sensor_id: u16,
    pub downstream_sensor_id: u16,
    pub span_length_m: f64,
    pub measured_tdoa_s: f64,
    pub effective_span_speed_m_s: f64,
    pub leak_distance_from_upstream_m: f64,
    pub leak_chainage_m: f64,
    pub uncertainty_half_width_m: f64,
    pub within_span: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PipelineAcousticNetworkModel {
    pub schema_version: u32,
    pub corridor_code: String,
    pub corridor_name_zh: String,
    pub segments: BTreeMap<u16, PipeSegmentSpec>,
    pub sensors: BTreeMap<u16, PipeSensorNode>,
    pub active_sensor_ids: BTreeSet<u16>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum PipeNetworkModelError {
    #[error("管网走廊编号不能为空")]
    EmptyCorridorCode,
    #[error("管段几何或弹性模量参数非法：必须为正有限数值")]
    InvalidSegmentParameter,
    #[error("管段数量超出上限（最多 64 段）")]
    SegmentCapacityExceeded,
    #[error("传感器节点数量超出上限（最多 64 处）")]
    SensorCapacityExceeded,
    #[error("传感器采样率或里程坐标非法")]
    InvalidSensorNode,
    #[error("指定测漏区间内有效管段为空或跨距非法")]
    InvalidLocalizationSpan,
    #[error("实测到达时间差或定位不确定度参数非法")]
    InvalidTdoaObservation,
    #[error("管网声学模型校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("管网声学模型编解码失败：{0}")]
    CodecFailed(String),
}
