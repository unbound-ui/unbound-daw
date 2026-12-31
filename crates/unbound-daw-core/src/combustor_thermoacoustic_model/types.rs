use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

pub const COMBUSTOR_MODEL_EXTRA_KEY: &str = "combustor_thermoacoustic_model_v1";
pub const COMBUSTOR_MODEL_SCHEMA_VERSION: u32 = 1;
pub const MAX_COMBUSTOR_MODES: usize = 32;
pub const MAX_COMBUSTOR_SENSORS: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CombustorArchitectureKind {
    AnnularAeroEngine,
    CanAnnularHeavyDuty,
    SiloIndustrialTurbine,
    AfterburnerAugmentor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AcousticModeFamily {
    LongitudinalAxial,
    AzimuthalSpinning,
    AzimuthalStanding,
    RadialTransverse,
    HelmholtzBulk,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ThermoacousticBandKind {
    LowFreqRumble,
    MidFreqHumming,
    HighFreqScreech,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum StabilityRegimeKind {
    DampedStable,
    MarginalRayleighDrift,
    PrecursorGrowth,
    LimitCycleLocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CombustorGasGeometry {
    pub architecture: CombustorArchitectureKind,
    pub axial_length_m: f64,
    pub mean_annulus_radius_m: f64,
    pub gas_temp_kelvin: f64,
    pub gamma_heat_ratio: f64,
    pub specific_gas_const_j_kg_k: f64,
    pub mean_chamber_pressure_mpa: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackedCombustorModeSpec {
    pub mode_id: u16,
    pub label_zh: String,
    pub family: AcousticModeFamily,
    pub band: ThermoacousticBandKind,
    pub axial_order: u8,
    pub azimuthal_order: u8,
    pub pressure_warn_kpa_rms: f64,
    pub pressure_trip_kpa_rms: f64,
    pub damping_ratio: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CombustorSensorChannel {
    pub sensor_id: u16,
    pub location_label_zh: String,
    pub azimuth_deg: f64,
    pub sample_rate_hz: u32,
    pub is_optical_heat_release: bool,
    pub sensitivity_kpa_per_v: f64,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AcousticEigenmodeSolution {
    pub mode_id: u16,
    pub gas_sound_speed_m_s: f64,
    pub eigenfrequency_hz: f64,
    pub band: ThermoacousticBandKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RayleighStabilityEvaluation {
    pub mode_id: u16,
    pub normalized_rayleigh_index: f64,
    pub phase_lag_deg: f64,
    pub rayleigh_driving_active: bool,
    pub net_growth_margin: f64,
    pub regime: StabilityRegimeKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CombustorThermoacousticModel {
    pub schema_version: u32,
    pub turbine_unit_code: String,
    pub unit_name_zh: String,
    pub geometry: CombustorGasGeometry,
    pub modes: BTreeMap<u16, TrackedCombustorModeSpec>,
    pub active_mode_ids: BTreeSet<u16>,
    pub sensors: BTreeMap<u16, CombustorSensorChannel>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CombustorModelError {
    #[error("燃机机组编号不能为空")]
    EmptyTurbineUnitCode,
    #[error("燃烧室几何尺寸或高温燃气物性参数非法")]
    InvalidGeometryOrGasState,
    #[error("声学模态配置参数或报警限值顺序非法")]
    InvalidModeSpecification,
    #[error("声学模态数量超出上限（最多 32 项）")]
    ModeCapacityExceeded,
    #[error("监测传感器数量超出上限（最多 32 路）")]
    SensorCapacityExceeded,
    #[error("传感器采样率或灵敏度标定参数非法")]
    InvalidSensorChannel,
    #[error("瑞利判据输入幅值或相位角参数非法")]
    InvalidRayleighObservation,
    #[error("热声模型校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("热声模型编解码失败：{0}")]
    CodecFailed(String),
}
