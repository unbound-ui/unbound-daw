use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

pub const CRYO_ARRAY_EXTRA_KEY: &str = "cryo_glacier_sensor_array_model_v1";
pub const CRYO_ARRAY_SCHEMA_VERSION: u32 = 1;
pub const MAX_CRYO_STATIONS: usize = 48;
pub const MAX_ICE_STRATA: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CryoSensorModality {
    IceSurfaceSeismometer,
    BoreholeGeophone,
    PermafrostAcousticEmissionProbe,
    SubglacialHydrophone,
    CalvingFrontInfrasoundMic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CryoMediumZone {
    ColdPolycrystallineIce,
    TemperateWetIce,
    CompactedFirnLayer,
    FrozenPermafrostActiveLayer,
    ThawingPermafrostSlumpZone,
    SubglacialMeltwaterConduit,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CryoStratumSpec {
    pub stratum_id: u16,
    pub label_zh: String,
    pub medium: CryoMediumZone,
    pub thickness_m: f64,
    pub temperature_c: f64,
    pub firn_porosity_fraction: f64,
    pub liquid_water_fraction: f64,
    pub quality_factor_q: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CryoStationNode {
    pub station_id: u16,
    pub station_name_zh: String,
    pub modality: CryoSensorModality,
    pub east_m: f64,
    pub north_m: f64,
    pub elevation_m: f64,
    pub sample_rate_hz: u32,
    pub borehole_depth_m: f64,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CryoWaveVelocityProfile {
    pub stratum_id: u16,
    pub p_wave_speed_m_s: f64,
    pub s_wave_speed_m_s: f64,
    pub vp_vs_ratio: f64,
    pub vertical_p_travel_time_s: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CryoEventDistanceEstimate {
    pub station_id: u16,
    pub p_s_differential_s: f64,
    pub effective_vp_m_s: f64,
    pub effective_vs_m_s: f64,
    pub hypocentral_distance_m: f64,
    pub distance_uncertainty_m: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CryoGlacierSensorArrayModel {
    pub schema_version: u32,
    pub glacier_sector_code: String,
    pub glacier_name_zh: String,
    pub strata: BTreeMap<u16, CryoStratumSpec>,
    pub stations: BTreeMap<u16, CryoStationNode>,
    pub active_station_ids: BTreeSet<u16>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CryoArrayModelError {
    #[error("冰川监测区编号不能为空")]
    EmptySectorCode,
    #[error("冰层或冻土介质物理参数非法")]
    InvalidStratumParameter,
    #[error("冰冻圈介质分层数量超出上限（最多 16 层）")]
    StratumCapacityExceeded,
    #[error("监测台站数量超出上限（最多 48 座）")]
    StationCapacityExceeded,
    #[error("监测台站采样率或三维坐标参数非法")]
    InvalidStationNode,
    #[error("纵横波到时差或测时抖动参数非法")]
    InvalidArrivalObservation,
    #[error("冰川传感器阵列模型校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("冰川传感器阵列模型编解码失败：{0}")]
    CodecFailed(String),
}
