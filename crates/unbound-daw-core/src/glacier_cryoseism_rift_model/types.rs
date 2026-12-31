use serde::{Deserialize, Serialize};

pub const EXTRA_FIELD_KEY: &str = "glacier_cryoseism_rift_model_v1";
pub const MAX_GLACIER_STATIONS: usize = 32;
pub const MAX_CRYOSEISM_EVENTS: usize = 256;
pub const DEFAULT_ICE_P_WAVE_MPS: f64 = 3850.0;
pub const DEFAULT_ICE_S_WAVE_MPS: f64 = 1940.0;

pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
pub const FNV1A_64_PRIME: u64 = 0x00000100000001b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CryoseismMechanism {
    BasalStickSlip,
    SurfaceTensileCrevasse,
    EnglacialFracture,
    IceShelfRiftBending,
    SubmarineBubbleBurst,
}

impl CryoseismMechanism {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::BasalStickSlip => "基底粘滑冰震",
            Self::SurfaceTensileCrevasse => "表层张裂冰隙",
            Self::EnglacialFracture => "冰体内部破裂",
            Self::IceShelfRiftBending => "冰架裂隙弯曲",
            Self::SubmarineBubbleBurst => "水下气泡破裂",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GlacierZoneKind {
    ColdIceCore,
    TemperateWetIce,
    FirnLayer,
    ShelfFrontRift,
    BasalSubmarineCavity,
}

impl GlacierZoneKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ColdIceCore => "冷冰核心区",
            Self::TemperateWetIce => "温冰含水区",
            Self::FirnLayer => "粒雪覆盖层",
            Self::ShelfFrontRift => "冰架前缘裂隙带",
            Self::BasalSubmarineCavity => "基底水下空腔",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GlacierSensorStation {
    pub station_id: String,
    pub label_zh: String,
    pub east_m: f64,
    pub north_m: f64,
    pub depth_m: f64,
    pub zone: GlacierZoneKind,
    pub sample_rate_hz: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CryoseismArrivalPick {
    pub station_index: u8,
    pub arrival_time_s: f64,
    pub peak_amplitude_pa: f64,
    pub dominant_freq_hz: f64,
    pub snr_db: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CryoseismRiftEvent {
    pub event_id: u64,
    pub mechanism: CryoseismMechanism,
    pub east_m: f64,
    pub north_m: f64,
    pub depth_m: f64,
    pub moment_magnitude_mw: f64,
    pub seismic_moment_nm: f64,
    pub rms_residual_s: f64,
    pub energy_ratio_low_high: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GlacierVelocityModel {
    pub p_wave_mps: f64,
    pub s_wave_mps: f64,
    pub seawater_sound_mps: f64,
    pub bubble_gamma: f64,
    pub ambient_pressure_pa: f64,
    pub seawater_density_kg_m3: f64,
}

impl Default for GlacierVelocityModel {
    fn default() -> Self {
        Self {
            p_wave_mps: DEFAULT_ICE_P_WAVE_MPS,
            s_wave_mps: DEFAULT_ICE_S_WAVE_MPS,
            seawater_sound_mps: 1450.0,
            bubble_gamma: 1.4,
            ambient_pressure_pa: 101_325.0,
            seawater_density_kg_m3: 1027.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GlacierCryoseismRiftModel {
    pub schema_version: u16,
    pub site_name_zh: String,
    pub velocity_model: GlacierVelocityModel,
    pub stations: Vec<GlacierSensorStation>,
    pub events: Vec<CryoseismRiftEvent>,
    pub checksum_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RiftModelError {
    TooManyStations,
    TooManyEvents,
    InsufficientArrivals,
    InvalidCoordinate,
    InvalidSampleRate,
    ChecksumMismatch,
    SerdeFailed(String),
}

impl RiftModelError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::TooManyStations => "冰川监测台站数量超出上限（最多 32 个）",
            Self::TooManyEvents => "冰震事件数量超出上限（最多 256 条）",
            Self::InsufficientArrivals => "到时拾取台站不足，无法执行 TDOA 三维定位（至少 4 站）",
            Self::InvalidCoordinate => "台站或事件坐标包含非法数值（NaN 或无穷大）",
            Self::InvalidSampleRate => "台站采样率必须大于 0 Hz",
            Self::ChecksumMismatch => "冰裂冰震模型 FNV-1a 64 位校验和不匹配",
            Self::SerdeFailed(_) => "冰裂冰震模型序列化或反序列化失败",
        }
    }
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = FNV1A_64_OFFSET_BASIS;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}
