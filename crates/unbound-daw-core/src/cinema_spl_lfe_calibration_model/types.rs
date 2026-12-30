use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const CINEMA_SPL_LFE_SCHEMA_KEY: &str = "cinema_spl_lfe_calibration_model_v1";
pub const CINEMA_SPL_LFE_SCHEMA_VERSION: u32 = 1;
pub const MAX_CINEMA_CHANNELS: usize = 12;
pub const MAX_MEASUREMENT_SEATS: usize = 16;
pub const REFERENCE_SCREEN_SPL_DBC: f64 = 85.0;
pub const REFERENCE_SURROUND_ARRAY_SPL_DBC: f64 = 82.0;
pub const REFERENCE_LFE_INBAND_OFFSET_DB: f64 = 10.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CinemaSpeakerLayout {
    Surround51,
    Surround71,
    Atmos714,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CinemaChannelRole {
    LeftScreen,
    CenterScreen,
    RightScreen,
    LfeSubwoofer,
    LeftSurround,
    RightSurround,
    LeftRearSurround,
    RightRearSurround,
    LeftTopFront,
    RightTopFront,
    LeftTopRear,
    RightTopRear,
}

impl CinemaChannelRole {
    pub(crate) fn label_zh(self) -> &'static str {
        match self {
            Self::LeftScreen => "银幕左声道",
            Self::CenterScreen => "银幕中置声道",
            Self::RightScreen => "银幕右声道",
            Self::LfeSubwoofer => "超低音效果声道",
            Self::LeftSurround => "左环绕声道",
            Self::RightSurround => "右环绕声道",
            Self::LeftRearSurround => "左后环绕声道",
            Self::RightRearSurround => "右后环绕声道",
            Self::LeftTopFront => "左前顶置声道",
            Self::RightTopFront => "右前顶置声道",
            Self::LeftTopRear => "左后顶置声道",
            Self::RightTopRear => "右后顶置声道",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CinemaChannelCalibrationSpec {
    pub role: CinemaChannelRole,
    pub distance_to_ref_m: f64,
    pub target_spl_dbc: f64,
    pub measured_spl_dbc: f64,
    pub current_trim_db: f64,
    pub haas_extra_delay_ms: f64,
    pub lfe_inband_offset_db: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SeatSplProbeReading {
    pub seat_id: String,
    pub row_label: String,
    pub channel_spl_dbc: BTreeMap<CinemaChannelRole, f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ChannelCalibrationSolution {
    pub role: CinemaChannelRole,
    pub spl_error_db: f64,
    pub recommended_trim_db: f64,
    pub geometric_delay_ms: f64,
    pub total_delay_ms: f64,
    pub spl_compliant: bool,
    pub lfe_inband_compliant: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CinemaSplCertificationSummary {
    pub layout: CinemaSpeakerLayout,
    pub total_channels: usize,
    pub compliant_channels: usize,
    pub max_spl_deviation_db: f64,
    pub seat_to_seat_spread_db: f64,
    pub lfe_inband_passed: bool,
    pub certified_pass: bool,
    pub solutions: BTreeMap<CinemaChannelRole, ChannelCalibrationSolution>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CinemaSplLfeCalibrationPlan {
    pub schema_version: u32,
    pub theater_name: String,
    pub hall_number: String,
    pub layout: CinemaSpeakerLayout,
    pub room_temp_celsius: f64,
    pub spl_tolerance_db: f64,
    pub lfe_offset_tolerance_db: f64,
    pub channels: BTreeMap<CinemaChannelRole, CinemaChannelCalibrationSpec>,
    pub seat_probes: Vec<SeatSplProbeReading>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Error, Clone, PartialEq)]
pub enum CinemaSplCalibrationError {
    #[error("影厅温度超出有效声速计算范围（0.0 至 45.0 摄氏度）")]
    InvalidTemperature,
    #[error("声压容差或低频增益容差非法，必须为有限正数")]
    InvalidTolerance,
    #[error("声道数量超过上限（最多 {MAX_CINEMA_CHANNELS} 路）或缺少必要银幕主声道")]
    InvalidChannelSet,
    #[error("座位测点数量超过上限（最多 {MAX_MEASUREMENT_SEATS} 个）")]
    TooManySeatProbes,
    #[error("声道校准参数包含非有限数值或非法距离")]
    NonFiniteChannelParam,
    #[error("声压校准模型版本号不受支持：期望 {expected}，实际 {actual}")]
    UnsupportedSchemaVersion { expected: u32, actual: u32 },
    #[error("声压校准模型校验和不匹配：期望 {expected}，实际 {actual}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("声压校准模型序列化或反序列化失败：{detail}")]
    CodecFailed { detail: String },
}
