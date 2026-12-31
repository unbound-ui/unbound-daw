use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

pub const BOREHOLE_LWD_EXTRA_KEY: &str = "borehole_lwd_sonic_model_v1";
pub const BOREHOLE_LWD_SCHEMA_VERSION: u32 = 1;
pub const MAX_LWD_RECEIVERS: usize = 16;
pub const MAX_DEPTH_STATIONS: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum WellboreFluidKind {
    WaterBasedMud,
    OilBasedMud,
    SyntheticBrine,
    GeothermalWater,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SonicExcitationMode {
    MonopoleCompressional,
    DipoleFlexuralShear,
    QuadrupoleLwdShear,
    StoneleyPermeability,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum FormationLithologyKind {
    Sandstone,
    Limestone,
    Dolomite,
    Shale,
    GraniteGeothermal,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BoreholeToolGeometry {
    pub borehole_diameter_mm: f64,
    pub collar_outer_diameter_mm: f64,
    pub tx_to_first_rx_m: f64,
    pub rx_spacing_m: f64,
    pub receiver_count: u8,
    pub mud_fluid: WellboreFluidKind,
    pub mud_density_g_cm3: f64,
    pub bottomhole_temp_c: f64,
    pub hydrostatic_pressure_mpa: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SonicDepthStation {
    pub station_id: u64,
    pub measured_depth_m: f64,
    pub true_vertical_depth_m: f64,
    pub caliper_mm: f64,
    pub excitation_mode: SonicExcitationMode,
    pub lithology: FormationLithologyKind,
    pub dt_compressional_us_m: f64,
    pub dt_shear_us_m: f64,
    pub stc_coherence: f64,
    pub mud_pulse_snr_db: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PetrophysicalDerivedResult {
    pub station_id: u64,
    pub vp_m_s: f64,
    pub vs_m_s: f64,
    pub vp_vs_ratio: f64,
    pub dynamic_poisson_ratio: f64,
    pub wyllie_porosity_frac: f64,
    pub borehole_washout_ratio: f64,
    pub mud_sound_speed_m_s: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BoreholeLwdSonicModel {
    pub schema_version: u32,
    pub well_code: String,
    pub well_name_zh: String,
    pub geometry: BoreholeToolGeometry,
    pub stations: BTreeMap<u64, SonicDepthStation>,
    pub active_receiver_indices: BTreeSet<u8>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum BoreholeLwdError {
    #[error("井号编码不能为空")]
    EmptyWellCode,
    #[error("井筒几何、泥浆密度或温压参数非法")]
    InvalidGeometryOrMudParam,
    #[error("接收器阵元数量超出上限（允许 2 至 16 道）")]
    InvalidReceiverCount,
    #[error("测井深度站记录数超出上限（最多 512 站）")]
    StationCapacityExceeded,
    #[error("纵横波慢度或相干系数非法：须满足正有限数且横波慢度严格大于纵波慢度")]
    InvalidSlownessReading,
    #[error("随钻声波测井模型校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("随钻声波测井模型编解码失败：{0}")]
    CodecFailed(String),
}
