use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const CINEMA_XCURVE_SCHEMA_KEY: &str = "cinema_bchain_xcurve_model_v1";
pub const CINEMA_XCURVE_SCHEMA_VERSION: u32 = 1;
pub const THIRD_OCTAVE_BAND_COUNT: usize = 31;
pub const THIRD_OCTAVE_CENTERS_HZ: [f64; THIRD_OCTAVE_BAND_COUNT] = [
    20.0, 25.0, 31.5, 40.0, 50.0, 63.0, 80.0, 100.0, 125.0, 160.0, 200.0, 250.0, 315.0, 400.0,
    500.0, 630.0, 800.0, 1000.0, 1250.0, 1600.0, 2000.0, 2500.0, 3150.0, 4000.0, 5000.0, 6300.0,
    8000.0, 10000.0, 12500.0, 16000.0, 20000.0,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CinemaCurveStandard {
    SmpteSt202Standard,
    Iso2969SmallRoom,
    DolbyAtmosHomeStage,
    FlatReferenceStudio,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ProjectionScreenKind {
    StandardPerforatedVinyl,
    MicroPerforatedVinyl,
    WovenAcousticFabric,
    DirectViewLedScreen,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CinemaAuditoriumGeometry {
    pub length_m: f64,
    pub width_m: f64,
    pub height_m: f64,
    pub seat_count: u16,
    pub screen_to_reference_m: f64,
    pub rt60_midband_s: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ThirdOctaveBandPoint {
    pub band_index: u8,
    pub center_hz: f64,
    pub target_db: f64,
    pub upper_tolerance_db: f64,
    pub lower_tolerance_db: f64,
    pub screen_loss_db: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BandDeviationAudit {
    pub band_index: u8,
    pub center_hz: f64,
    pub measured_db: f64,
    pub target_db: f64,
    pub error_db: f64,
    pub suggested_eq_db: f64,
    pub within_tolerance: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct XCurveComplianceReport {
    pub total_evaluated_bands: usize,
    pub compliant_bands: usize,
    pub max_abs_error_db: f64,
    pub rms_error_db: f64,
    pub overall_compliant: bool,
    pub band_audits: Vec<BandDeviationAudit>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CinemaBChainXCurvePlan {
    pub schema_version: u32,
    pub hall_name: String,
    pub standard: CinemaCurveStandard,
    pub screen_kind: ProjectionScreenKind,
    pub geometry: CinemaAuditoriumGeometry,
    pub max_eq_boost_db: f64,
    pub max_eq_cut_db: f64,
    pub measured_channel_bands_db: BTreeMap<String, [f64; THIRD_OCTAVE_BAND_COUNT]>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Error, Clone, PartialEq)]
pub enum CinemaXCurveError {
    #[error("影厅几何尺寸或混响时间参数非法：{field}")]
    InvalidGeometry { field: String },
    #[error("均衡增益限幅参数非法：提升或衰减上限必须为有限正数")]
    InvalidEqLimits,
    #[error("声道 {channel_id} 的 31 段实测频响数据包含非有限数值")]
    NonFiniteMeasurement { channel_id: String },
    #[error("未找到编号为 {channel_id} 的影院实测声道曲线")]
    UnknownChannel { channel_id: String },
    #[error("影院校准模型版本号不受支持：期望 {expected}，实际 {actual}")]
    UnsupportedSchemaVersion { expected: u32, actual: u32 },
    #[error("影院校准模型校验和不匹配：期望 {expected}，实际 {actual}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("影院校准模型序列化或反序列化失败：{detail}")]
    CodecFailed { detail: String },
}
