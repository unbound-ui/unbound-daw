use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

pub const RF_SPECTRUM_SCHEMA_KEY: &str = "rf_spectrum_coord_model_v1";
pub const RF_SPECTRUM_SCHEMA_VERSION: u32 = 1;
pub const RF_STEP_KHZ: u32 = 25;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum RegulatoryRegion {
    ChinaSrrc,
    UsFcc,
    EuEtsi,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum RfDeviceClass {
    HandheldMic,
    BodypackLav,
    InEarMonitor,
    IntercomBeltpack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ImdOrder {
    TwoTxThirdOrder,
    ThreeTxThirdOrder,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrequencyBandKhz {
    pub id: String,
    pub start_khz: u32,
    pub end_khz: u32,
    pub tv_channel_width_khz: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TvExclusionRange {
    pub channel_number: u16,
    pub start_khz: u32,
    pub end_khz: u32,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpectrumScanPoint {
    pub freq_khz: u32,
    pub noise_floor_dbm: f32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoordinationRequest {
    pub channel_id: String,
    pub label: String,
    pub device_class: RfDeviceClass,
    pub band_id: String,
    pub min_carrier_spacing_khz: u32,
    pub imd_2tx_guard_khz: u32,
    pub imd_3tx_guard_khz: u32,
    pub priority: u8,
    pub locked_freq_khz: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssignedCarrier {
    pub channel_id: String,
    pub label: String,
    pub device_class: RfDeviceClass,
    pub freq_khz: u32,
    pub estimated_noise_dbm: f32,
    pub is_backup_spare: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImdCollision {
    pub order: ImdOrder,
    pub product_freq_khz: u32,
    pub victim_channel_id: String,
    pub victim_freq_khz: u32,
    pub source_channel_ids: Vec<String>,
    pub delta_khz: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RfSpectrumPlan {
    pub schema_version: u32,
    pub region: RegulatoryRegion,
    pub max_noise_threshold_dbm: f32,
    pub bands: BTreeMap<String, FrequencyBandKhz>,
    pub tv_exclusions: Vec<TvExclusionRange>,
    pub scan_points: Vec<SpectrumScanPoint>,
    pub requests: Vec<CoordinationRequest>,
    pub assigned: Vec<AssignedCarrier>,
    pub backup_spares: Vec<AssignedCarrier>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RfSpectrumError {
    #[error("频段范围无效：起始频率 {start_khz} 千赫不小于截止频率 {end_khz} 千赫")]
    InvalidBandRange { start_khz: u32, end_khz: u32 },
    #[error("未找到编号为 {band_id} 的射频频段定义")]
    UnknownBand { band_id: String },
    #[error("频道 {channel_id} 的锁定频率 {freq_khz} 千赫超出所属频段范围或位于电视避让带内")]
    LockedFrequencyBlocked { channel_id: String, freq_khz: u32 },
    #[error("频道 {channel_id} 无法在当前底噪门限与互调保护带下找到可用频点")]
    CoordinationInfeasible { channel_id: String },
    #[error("频谱扫描采样点包含非法数值，拒绝导入")]
    NonFiniteScanSample,
    #[error("频谱规划序列化数据校验失败：期望校验和 {expected}，实际校验和 {actual}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("频谱规划数据反序列化失败：{detail}")]
    DeserializeFailed { detail: String },
}
