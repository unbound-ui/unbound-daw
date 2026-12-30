use std::fmt;

pub const ROOM_IR_CALIBRATION_EXTRA_KEY: &str = "room_ir_calibration_v1";
pub const SUPPORTED_SCHEMA_VERSION: u32 = 1;
pub const MAX_MEASUREMENT_POINTS: usize = 16;
pub const MAX_RESPONSE_BINS: usize = 128;
pub const MAX_TARGET_CURVE_POINTS: usize = 32;
pub const MIN_CALIBRATION_HZ: f64 = 20.0;
pub const MAX_CALIBRATION_HZ: f64 = 20_000.0;
pub const MAX_CORRECTION_BOOST_DB: f64 = 9.0;
pub const MAX_CORRECTION_CUT_DB: f64 = -18.0;
pub const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_SAMPLE_RATE_HZ: u32 = 384_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SmoothingOctave {
    None,
    OneTwentyFourth,
    OneTwelfth,
    OneSixth,
    OneThird,
}

impl SmoothingOctave {
    pub fn as_id(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::OneTwentyFourth => "one_twenty_fourth",
            Self::OneTwelfth => "one_twelfth",
            Self::OneSixth => "one_sixth",
            Self::OneThird => "one_third",
        }
    }

    pub fn from_id(raw: &str) -> Option<Self> {
        match raw {
            "none" => Some(Self::None),
            "one_twenty_fourth" => Some(Self::OneTwentyFourth),
            "one_twelfth" => Some(Self::OneTwelfth),
            "one_sixth" => Some(Self::OneSixth),
            "one_third" => Some(Self::OneThird),
            _ => None,
        }
    }

    pub fn octave_fraction(self) -> f64 {
        match self {
            Self::None => 0.0,
            Self::OneTwentyFourth => 1.0 / 24.0,
            Self::OneTwelfth => 1.0 / 12.0,
            Self::OneSixth => 1.0 / 6.0,
            Self::OneThird => 1.0 / 3.0,
        }
    }

    pub fn display_label(self) -> &'static str {
        match self {
            Self::None => "无平滑",
            Self::OneTwentyFourth => "1/24 倍频程",
            Self::OneTwelfth => "1/12 倍频程",
            Self::OneSixth => "1/6 倍频程",
            Self::OneThird => "1/3 倍频程",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RoomTargetProfile {
    FlatReference,
    XCurve,
    WarmTilt,
    NearfieldStudio,
    Custom,
}

impl RoomTargetProfile {
    pub fn as_id(self) -> &'static str {
        match self {
            Self::FlatReference => "flat_reference",
            Self::XCurve => "x_curve",
            Self::WarmTilt => "warm_tilt",
            Self::NearfieldStudio => "nearfield_studio",
            Self::Custom => "custom",
        }
    }

    pub fn from_id(raw: &str) -> Option<Self> {
        match raw {
            "flat_reference" => Some(Self::FlatReference),
            "x_curve" => Some(Self::XCurve),
            "warm_tilt" => Some(Self::WarmTilt),
            "nearfield_studio" => Some(Self::NearfieldStudio),
            "custom" => Some(Self::Custom),
            _ => None,
        }
    }

    pub fn display_label(self) -> &'static str {
        match self {
            Self::FlatReference => "平直参考",
            Self::XCurve => "电影 X 曲线",
            Self::WarmTilt => "温暖倾斜",
            Self::NearfieldStudio => "近场监听",
            Self::Custom => "自定义目标",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FrequencyBin {
    pub freq_hz: f64,
    pub magnitude_db: f64,
    pub phase_rad: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MeasurementPoint {
    pub id: String,
    pub label: String,
    pub position_m: [f64; 3],
    pub weight: f64,
    pub impulse_delay_ms: f64,
    pub bins: Vec<FrequencyBin>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TargetCurvePoint {
    pub freq_hz: f64,
    pub target_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomIrCalibrationProfile {
    pub schema_version: u32,
    pub profile_id: String,
    pub display_name: String,
    pub sample_rate_hz: u32,
    pub smoothing: SmoothingOctave,
    pub target_profile: RoomTargetProfile,
    pub max_boost_db: f64,
    pub max_cut_db: f64,
    pub target_points: Vec<TargetCurvePoint>,
    pub measurements: Vec<MeasurementPoint>,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RoomIrCalibrationError {
    UnsupportedSchemaVersion(u32),
    EmptyProfileId,
    InvalidSampleRate(u32),
    TooManyMeasurements { actual: usize, max: usize },
    TooManyBins { actual: usize, max: usize },
    TooManyTargetPoints { actual: usize, max: usize },
    NonMonotonicFrequency(f64),
    FrequencyOutOfRange(f64),
    InvalidWeight(f64),
    NonFiniteValue,
    GainLimitOutOfRange,
    EmptyMeasurements,
    MismatchedFrequencyGrid,
    CodecError(String),
}

impl fmt::Display for RoomIrCalibrationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSchemaVersion(version) => {
                write!(f, "不支持的校准档案架构版本：{version}")
            }
            Self::EmptyProfileId => write!(f, "校准档案编号不能为空"),
            Self::InvalidSampleRate(rate) => write!(f, "采样率超出有效范围：{rate} Hz"),
            Self::TooManyMeasurements { actual, max } => {
                write!(f, "测点数量超出上限：当前 {actual} 个，最大允许 {max} 个")
            }
            Self::TooManyBins { actual, max } => {
                write!(f, "频点数量超出上限：当前 {actual} 个，最大允许 {max} 个")
            }
            Self::TooManyTargetPoints { actual, max } => {
                write!(
                    f,
                    "目标曲线控制点数量超出上限：当前 {actual} 个，最大允许 {max} 个"
                )
            }
            Self::NonMonotonicFrequency(freq) => {
                write!(f, "频率序列必须严格单调递增，发现异常频点：{freq} Hz")
            }
            Self::FrequencyOutOfRange(freq) => {
                write!(
                    f,
                    "频率超出校准范围 [{MIN_CALIBRATION_HZ}, {MAX_CALIBRATION_HZ}] Hz：{freq} Hz"
                )
            }
            Self::InvalidWeight(weight) => {
                write!(f, "测点权重必须为有限非负数：{weight}")
            }
            Self::NonFiniteValue => write!(f, "检测到非法数值（NaN 或无穷大）"),
            Self::GainLimitOutOfRange => {
                write!(
                    f,
                    "增益限制超出允许区间：衰减下限 [{MAX_CORRECTION_CUT_DB}, 0.0] dB，提升上限 [0.0, {MAX_CORRECTION_BOOST_DB}] dB"
                )
            }
            Self::EmptyMeasurements => write!(f, "缺少可用的房间测点响应数据"),
            Self::MismatchedFrequencyGrid => write!(f, "各测点的频率网格不一致，无法加权合成"),
            Self::CodecError(msg) => write!(f, "校准档案编解码失败：{msg}"),
        }
    }
}

impl std::error::Error for RoomIrCalibrationError {}

pub fn validate_frequency_hz(freq_hz: f64) -> Result<(), RoomIrCalibrationError> {
    if !freq_hz.is_finite() {
        return Err(RoomIrCalibrationError::NonFiniteValue);
    }
    if !(MIN_CALIBRATION_HZ..=MAX_CALIBRATION_HZ).contains(&freq_hz) {
        return Err(RoomIrCalibrationError::FrequencyOutOfRange(freq_hz));
    }
    Ok(())
}

pub fn validate_bins(bins: &[FrequencyBin]) -> Result<(), RoomIrCalibrationError> {
    if bins.len() > MAX_RESPONSE_BINS {
        return Err(RoomIrCalibrationError::TooManyBins {
            actual: bins.len(),
            max: MAX_RESPONSE_BINS,
        });
    }
    let mut prev_freq: Option<f64> = None;
    for bin in bins {
        validate_frequency_hz(bin.freq_hz)?;
        if !bin.magnitude_db.is_finite() || !bin.phase_rad.is_finite() {
            return Err(RoomIrCalibrationError::NonFiniteValue);
        }
        if let Some(prev) = prev_freq
            && bin.freq_hz <= prev
        {
            return Err(RoomIrCalibrationError::NonMonotonicFrequency(bin.freq_hz));
        }
        prev_freq = Some(bin.freq_hz);
    }
    Ok(())
}

pub fn validate_target_points(points: &[TargetCurvePoint]) -> Result<(), RoomIrCalibrationError> {
    if points.len() > MAX_TARGET_CURVE_POINTS {
        return Err(RoomIrCalibrationError::TooManyTargetPoints {
            actual: points.len(),
            max: MAX_TARGET_CURVE_POINTS,
        });
    }
    let mut prev_freq: Option<f64> = None;
    for point in points {
        validate_frequency_hz(point.freq_hz)?;
        if !point.target_db.is_finite() {
            return Err(RoomIrCalibrationError::NonFiniteValue);
        }
        if let Some(prev) = prev_freq
            && point.freq_hz <= prev
        {
            return Err(RoomIrCalibrationError::NonMonotonicFrequency(point.freq_hz));
        }
        prev_freq = Some(point.freq_hz);
    }
    Ok(())
}

pub fn validate_room_profile(
    profile: &RoomIrCalibrationProfile,
) -> Result<(), RoomIrCalibrationError> {
    if profile.schema_version != SUPPORTED_SCHEMA_VERSION {
        return Err(RoomIrCalibrationError::UnsupportedSchemaVersion(
            profile.schema_version,
        ));
    }
    if profile.profile_id.trim().is_empty() {
        return Err(RoomIrCalibrationError::EmptyProfileId);
    }
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&profile.sample_rate_hz) {
        return Err(RoomIrCalibrationError::InvalidSampleRate(
            profile.sample_rate_hz,
        ));
    }
    if !profile.max_boost_db.is_finite() || !profile.max_cut_db.is_finite() {
        return Err(RoomIrCalibrationError::NonFiniteValue);
    }
    if profile.max_boost_db < 0.0
        || profile.max_boost_db > MAX_CORRECTION_BOOST_DB
        || profile.max_cut_db > 0.0
        || profile.max_cut_db < MAX_CORRECTION_CUT_DB
    {
        return Err(RoomIrCalibrationError::GainLimitOutOfRange);
    }
    if profile.measurements.len() > MAX_MEASUREMENT_POINTS {
        return Err(RoomIrCalibrationError::TooManyMeasurements {
            actual: profile.measurements.len(),
            max: MAX_MEASUREMENT_POINTS,
        });
    }
    validate_target_points(&profile.target_points)?;
    for measurement in &profile.measurements {
        for coord in measurement.position_m {
            if !coord.is_finite() {
                return Err(RoomIrCalibrationError::NonFiniteValue);
            }
        }
        if !measurement.weight.is_finite() || measurement.weight < 0.0 {
            return Err(RoomIrCalibrationError::InvalidWeight(measurement.weight));
        }
        if !measurement.impulse_delay_ms.is_finite() {
            return Err(RoomIrCalibrationError::NonFiniteValue);
        }
        validate_bins(&measurement.bins)?;
    }
    Ok(())
}
