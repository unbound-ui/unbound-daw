use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

pub const BINAURAL_HRTF_PLANNER_KEY: &str = "binaural_hrtf_planner_v1";
pub const BINAURAL_HRTF_SCHEMA_VERSION: u16 = 1;
pub const MIN_HEAD_RADIUS_CM: f32 = 6.5;
pub const MAX_HEAD_RADIUS_CM: f32 = 11.5;
pub const MIN_EAR_TILT_DEG: f32 = -45.0;
pub const MAX_EAR_TILT_DEG: f32 = 45.0;
pub const MIN_CROSSFEED_TRIM_DB: f32 = -18.0;
pub const MAX_CROSSFEED_TRIM_DB: f32 = 18.0;
pub const MIN_SPEAKER_DELAY_MS: f32 = 0.0;
pub const MAX_SPEAKER_DELAY_MS: f32 = 50.0;
pub const MIN_SPEAKER_TRIM_GAIN_DB: f32 = -24.0;
pub const MAX_SPEAKER_TRIM_GAIN_DB: f32 = 12.0;
pub const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
pub const SPEED_OF_SOUND_M_PER_S: f32 = 343.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum BinauralDistanceMode {
    #[default]
    Off,
    Near,
    Mid,
    Far,
}

impl BinauralDistanceMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Near => "near",
            Self::Mid => "mid",
            Self::Far => "far",
        }
    }

    pub fn from_str_value(raw: &str) -> Result<Self, BinauralPlannerError> {
        match raw {
            "off" => Ok(Self::Off),
            "near" => Ok(Self::Near),
            "mid" => Ok(Self::Mid),
            "far" => Ok(Self::Far),
            _ => Err(BinauralPlannerError::CodecError(format!(
                "无效的距离衰减模式: {raw}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ListenerHeadPose {
    pub yaw_deg: f32,
    pub pitch_deg: f32,
    pub roll_deg: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnthropometricProfile {
    pub head_radius_cm: f32,
    pub ear_tilt_deg: f32,
    pub crossfeed_trim_db: f32,
}

impl Default for AnthropometricProfile {
    fn default() -> Self {
        Self {
            head_radius_cm: 8.75,
            ear_tilt_deg: 0.0,
            crossfeed_trim_db: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerCalibrationEntry {
    pub channel_id: String,
    pub trim_gain_db: f32,
    pub delay_ms: f32,
    pub invert_polarity: bool,
    pub muted: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BinauralHrtfPlan {
    pub schema_version: u16,
    pub sample_rate_hz: u32,
    pub head_tracking_enabled: bool,
    pub profile: AnthropometricProfile,
    pub object_distance_modes: BTreeMap<String, BinauralDistanceMode>,
    pub speaker_calibrations: BTreeMap<String, SpeakerCalibrationEntry>,
    pub target_loudness_lkfs: f32,
    pub true_peak_ceiling_dbtp: f32,
}

impl Default for BinauralHrtfPlan {
    fn default() -> Self {
        Self {
            schema_version: BINAURAL_HRTF_SCHEMA_VERSION,
            sample_rate_hz: 48_000,
            head_tracking_enabled: false,
            profile: AnthropometricProfile::default(),
            object_distance_modes: BTreeMap::new(),
            speaker_calibrations: BTreeMap::new(),
            target_loudness_lkfs: -18.0,
            true_peak_ceiling_dbtp: -1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BinauralCueSummary {
    pub relative_azimuth_deg: f32,
    pub relative_elevation_deg: f32,
    pub itd_samples: f32,
    pub ild_db: f32,
    pub distance_attenuation_db: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BinauralPlannerError {
    UnsupportedSchemaVersion(u16),
    InvalidSampleRate(u32),
    InvalidHeadRadius(String),
    NonFiniteParameter(String),
    CalibrationOutOfRange(String),
    CodecError(String),
}

impl fmt::Display for BinauralPlannerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSchemaVersion(version) => {
                write!(f, "不支持的双耳规划器数据结构版本: {version}")
            }
            Self::InvalidSampleRate(sample_rate) => {
                write!(
                    f,
                    "无效的采样率: {sample_rate} Hz（允许范围 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ}）"
                )
            }
            Self::InvalidHeadRadius(detail) => {
                write!(f, "头径参数超出合法范围: {detail}")
            }
            Self::NonFiniteParameter(name) => {
                write!(f, "参数包含非有限数值: {name}")
            }
            Self::CalibrationOutOfRange(detail) => {
                write!(f, "扬声器校准参数超出合法范围: {detail}")
            }
            Self::CodecError(detail) => {
                write!(f, "双耳规划 JSON 编解码失败: {detail}")
            }
        }
    }
}

impl Error for BinauralPlannerError {}
