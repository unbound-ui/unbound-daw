use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_TEMPERATURE_C: f64 = 20.0;
const SPEED_AT_ZERO_C_MPS: f64 = 331.3;
const SPEED_TEMP_COEFF_MPS_PER_C: f64 = 0.606;
const MIN_VALID_TEMP_C: f64 = -40.0;
const MAX_VALID_TEMP_C: f64 = 60.0;
const LFE_IN_BAND_OFFSET_DB: f64 = 10.0;
const SMALL_ROOM_REF_DBC: f64 = 79.0;
const CINEMA_REF_DBC: f64 = 85.0;
const DEFAULT_MAX_TRIM_DB: f64 = 12.0;
const DEFAULT_LFE_TOLERANCE_DB: f64 = 0.5;
const DEFAULT_ANGLE_TOLERANCE_DEG: f64 = 5.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SurroundLayout {
    Layout51,
    Layout71,
    Layout714,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpeakerChannel {
    Left,
    Right,
    Center,
    Lfe,
    LeftSurround,
    RightSurround,
    LeftRearSurround,
    RightRearSurround,
    LeftTopFront,
    RightTopFront,
    LeftTopRear,
    RightTopRear,
}

impl SpeakerChannel {
    pub fn is_lfe(self) -> bool {
        matches!(self, Self::Lfe)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Left => "左前置",
            Self::Right => "右前置",
            Self::Center => "中置",
            Self::Lfe => "低频效果",
            Self::LeftSurround => "左环绕",
            Self::RightSurround => "右环绕",
            Self::LeftRearSurround => "左后环绕",
            Self::RightRearSurround => "右后环绕",
            Self::LeftTopFront => "左前顶置",
            Self::RightTopFront => "右前顶置",
            Self::LeftTopRear => "左后顶置",
            Self::RightTopRear => "右后顶置",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ReferenceSplStandard {
    SmallRoom79Dbc,
    ReferenceCinema85Dbc,
    Custom(f64),
}

impl ReferenceSplStandard {
    pub fn target_dbc(self) -> Result<f64, DelayTrimError> {
        let value = match self {
            Self::SmallRoom79Dbc => SMALL_ROOM_REF_DBC,
            Self::ReferenceCinema85Dbc => CINEMA_REF_DBC,
            Self::Custom(v) => v,
        };
        if !value.is_finite() || value <= 0.0 || value > 140.0 {
            return Err(DelayTrimError::InvalidReferenceSpl(value));
        }
        Ok(value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeakerPlacementSpec {
    pub channel: SpeakerChannel,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub nominal_tolerance_deg: f64,
    pub is_lfe: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeakerGeometry {
    pub channel: SpeakerChannel,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub distance_m: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelDelayResult {
    pub channel: SpeakerChannel,
    pub distance_m: f64,
    pub propagation_ms: f64,
    pub delay_ms: f64,
    pub delay_samples: f64,
    pub integer_samples: u64,
    pub fractional_sample: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DelayAlignmentReport {
    pub layout: SurroundLayout,
    pub temperature_c: f64,
    pub speed_of_sound_mps: f64,
    pub sample_rate_hz: f64,
    pub reference_distance_m: f64,
    pub channels: BTreeMap<SpeakerChannel, ChannelDelayResult>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelSplMeasurement {
    pub channel: SpeakerChannel,
    pub measured_dbc: f64,
    pub is_lfe_band_limited: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelTrimResult {
    pub channel: SpeakerChannel,
    pub target_dbc: f64,
    pub measured_dbc: f64,
    pub trim_gain_db: f64,
    pub trim_gain_linear: f64,
    pub within_trim_range: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LfeInBandCheckResult {
    pub nominal_in_band_gain_db: f64,
    pub measured_in_band_gain_db: f64,
    pub deviation_db: f64,
    pub tolerance_db: f64,
    pub compliant: bool,
    pub target_lfe_dbc: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SplCalibrationReport {
    pub layout: SurroundLayout,
    pub reference_spl_dbc: f64,
    pub max_trim_db: f64,
    pub channels: BTreeMap<SpeakerChannel, ChannelTrimResult>,
    pub lfe_check: Option<LfeInBandCheckResult>,
    pub all_within_range: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CalibrationConfig {
    pub layout: SurroundLayout,
    pub temperature_c: f64,
    pub sample_rate_hz: f64,
    pub reference_spl: ReferenceSplStandard,
    pub max_trim_db: f64,
    pub lfe_gain_tolerance_db: f64,
    pub angle_tolerance_deg: f64,
}

impl CalibrationConfig {
    pub fn default_for(
        layout: SurroundLayout,
        sample_rate_hz: f64,
        reference_spl: ReferenceSplStandard,
    ) -> Self {
        Self {
            layout,
            temperature_c: DEFAULT_TEMPERATURE_C,
            sample_rate_hz,
            reference_spl,
            max_trim_db: DEFAULT_MAX_TRIM_DB,
            lfe_gain_tolerance_db: DEFAULT_LFE_TOLERANCE_DB,
            angle_tolerance_deg: DEFAULT_ANGLE_TOLERANCE_DEG,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CalibrationPlan {
    pub layout: SurroundLayout,
    pub delay_report: DelayAlignmentReport,
    pub spl_report: SplCalibrationReport,
    pub angle_deviations_deg: BTreeMap<SpeakerChannel, f64>,
    pub angles_compliant: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DelayTrimError {
    EmptySpeakerSet,
    InvalidTemperatureC(f64),
    InvalidSampleRateHz(f64),
    InvalidDistanceM {
        channel: SpeakerChannel,
        distance_m: f64,
    },
    InvalidReferenceSpl(f64),
    InvalidMeasuredSpl {
        channel: SpeakerChannel,
        spl_dbc: f64,
    },
    InvalidAngleDeg {
        channel: SpeakerChannel,
        azimuth_deg: f64,
        elevation_deg: f64,
    },
    InvalidTrimLimitDb(f64),
    InvalidToleranceDb(f64),
    MissingRequiredChannel {
        layout: SurroundLayout,
        channel: SpeakerChannel,
    },
    UnsupportedChannelForLayout {
        layout: SurroundLayout,
        channel: SpeakerChannel,
    },
    DuplicateChannel(SpeakerChannel),
    InvalidLfeBandLimitFlag,
    InvalidRmsLevelDbfs(f64),
}

impl fmt::Display for DelayTrimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptySpeakerSet => write!(f, "扬声器集合不能为空"),
            Self::InvalidTemperatureC(t) => {
                write!(f, "环境温度超出合法范围（-40 至 60 摄氏度）：{t}")
            }
            Self::InvalidSampleRateHz(sr) => write!(f, "采样率必须为正有限数值：{sr}"),
            Self::InvalidDistanceM {
                channel,
                distance_m,
            } => write!(
                f,
                "通道「{}」的听音距离必须为正有限数值：{distance_m}",
                channel.label_zh()
            ),
            Self::InvalidReferenceSpl(v) => {
                write!(f, "参考声压级超出合法范围（0 至 140 dBC）：{v}")
            }
            Self::InvalidMeasuredSpl { channel, spl_dbc } => {
                write!(
                    f,
                    "通道「{}」的实测声压级无效：{spl_dbc}",
                    channel.label_zh()
                )
            }
            Self::InvalidAngleDeg {
                channel,
                azimuth_deg,
                elevation_deg,
            } => write!(
                f,
                "通道「{}」的角度参数无效：方位角 {azimuth_deg}，仰角 {elevation_deg}",
                channel.label_zh()
            ),
            Self::InvalidTrimLimitDb(v) => write!(f, "微调增益上限必须为正有限数值：{v}"),
            Self::InvalidToleranceDb(v) => write!(f, "容差值必须为非负有限数值：{v}"),
            Self::MissingRequiredChannel { layout, channel } => write!(
                f,
                "布局 {:?} 缺少必需通道「{}」",
                layout,
                channel.label_zh()
            ),
            Self::UnsupportedChannelForLayout { layout, channel } => {
                write!(f, "布局 {:?} 不包含通道「{}」", layout, channel.label_zh())
            }
            Self::DuplicateChannel(channel) => {
                write!(f, "检测到重复通道「{}」", channel.label_zh())
            }
            Self::InvalidLfeBandLimitFlag => write!(f, "低频效果通道必须启用带限粉红噪声测量"),
            Self::InvalidRmsLevelDbfs(v) => write!(f, "均方根电平 dBFS 必须为有限数值：{v}"),
        }
    }
}

impl Error for DelayTrimError {}

pub fn speed_of_sound_mps(temperature_c: f64) -> Result<f64, DelayTrimError> {
    if !temperature_c.is_finite()
        || temperature_c < MIN_VALID_TEMP_C
        || temperature_c > MAX_VALID_TEMP_C
    {
        return Err(DelayTrimError::InvalidTemperatureC(temperature_c));
    }
    Ok(SPEED_AT_ZERO_C_MPS + SPEED_TEMP_COEFF_MPS_PER_C * temperature_c)
}

pub fn standard_layout_specs(
    layout: SurroundLayout,
) -> BTreeMap<SpeakerChannel, SpeakerPlacementSpec> {
    let mut specs = BTreeMap::new();
    let entries: &[(SpeakerChannel, f64, f64, bool)] = match layout {
        SurroundLayout::Layout51 => &[
            (SpeakerChannel::Left, -30.0, 0.0, false),
            (SpeakerChannel::Right, 30.0, 0.0, false),
            (SpeakerChannel::Center, 0.0, 0.0, false),
            (SpeakerChannel::Lfe, 0.0, 0.0, true),
            (SpeakerChannel::LeftSurround, -110.0, 0.0, false),
            (SpeakerChannel::RightSurround, 110.0, 0.0, false),
        ],
        SurroundLayout::Layout71 => &[
            (SpeakerChannel::Left, -30.0, 0.0, false),
            (SpeakerChannel::Right, 30.0, 0.0, false),
            (SpeakerChannel::Center, 0.0, 0.0, false),
            (SpeakerChannel::Lfe, 0.0, 0.0, true),
            (SpeakerChannel::LeftSurround, -90.0, 0.0, false),
            (SpeakerChannel::RightSurround, 90.0, 0.0, false),
            (SpeakerChannel::LeftRearSurround, -140.0, 0.0, false),
            (SpeakerChannel::RightRearSurround, 140.0, 0.0, false),
        ],
        SurroundLayout::Layout714 => &[
            (SpeakerChannel::Left, -30.0, 0.0, false),
            (SpeakerChannel::Right, 30.0, 0.0, false),
            (SpeakerChannel::Center, 0.0, 0.0, false),
            (SpeakerChannel::Lfe, 0.0, 0.0, true),
            (SpeakerChannel::LeftSurround, -90.0, 0.0, false),
            (SpeakerChannel::RightSurround, 90.0, 0.0, false),
            (SpeakerChannel::LeftRearSurround, -140.0, 0.0, false),
            (SpeakerChannel::RightRearSurround, 140.0, 0.0, false),
            (SpeakerChannel::LeftTopFront, -45.0, 45.0, false),
            (SpeakerChannel::RightTopFront, 45.0, 45.0, false),
            (SpeakerChannel::LeftTopRear, -135.0, 45.0, false),
            (SpeakerChannel::RightTopRear, 135.0, 45.0, false),
        ],
    };
    for &(channel, azimuth_deg, elevation_deg, is_lfe) in entries {
        specs.insert(
            channel,
            SpeakerPlacementSpec {
                channel,
                azimuth_deg,
                elevation_deg,
                nominal_tolerance_deg: DEFAULT_ANGLE_TOLERANCE_DEG,
                is_lfe,
            },
        );
    }
    specs
}

pub fn required_channels(layout: SurroundLayout) -> BTreeSet<SpeakerChannel> {
    standard_layout_specs(layout).keys().copied().collect()
}

pub fn validate_geometry_set(
    layout: SurroundLayout,
    speakers: &[SpeakerGeometry],
) -> Result<BTreeMap<SpeakerChannel, SpeakerGeometry>, DelayTrimError> {
    if speakers.is_empty() {
        return Err(DelayTrimError::EmptySpeakerSet);
    }
    let required = required_channels(layout);
    let mut map = BTreeMap::new();
    for &speaker in speakers {
        if !required.contains(&speaker.channel) {
            return Err(DelayTrimError::UnsupportedChannelForLayout {
                layout,
                channel: speaker.channel,
            });
        }
        if map.contains_key(&speaker.channel) {
            return Err(DelayTrimError::DuplicateChannel(speaker.channel));
        }
        if !speaker.distance_m.is_finite() || speaker.distance_m <= 0.0 {
            return Err(DelayTrimError::InvalidDistanceM {
                channel: speaker.channel,
                distance_m: speaker.distance_m,
            });
        }
        if !speaker.azimuth_deg.is_finite()
            || !speaker.elevation_deg.is_finite()
            || speaker.azimuth_deg < -180.0
            || speaker.azimuth_deg > 180.0
            || speaker.elevation_deg < -90.0
            || speaker.elevation_deg > 90.0
        {
            return Err(DelayTrimError::InvalidAngleDeg {
                channel: speaker.channel,
                azimuth_deg: speaker.azimuth_deg,
                elevation_deg: speaker.elevation_deg,
            });
        }
        map.insert(speaker.channel, speaker);
    }
    for channel in required {
        if !map.contains_key(&channel) {
            return Err(DelayTrimError::MissingRequiredChannel { layout, channel });
        }
    }
    Ok(map)
}

pub fn compute_delay_alignment(
    layout: SurroundLayout,
    speakers: &[SpeakerGeometry],
    temperature_c: f64,
    sample_rate_hz: f64,
) -> Result<DelayAlignmentReport, DelayTrimError> {
    if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
        return Err(DelayTrimError::InvalidSampleRateHz(sample_rate_hz));
    }
    let speed = speed_of_sound_mps(temperature_c)?;
    let validated = validate_geometry_set(layout, speakers)?;
    let mut reference_distance_m = 0.0_f64;
    for geom in validated.values() {
        if geom.distance_m > reference_distance_m {
            reference_distance_m = geom.distance_m;
        }
    }
    let mut channels = BTreeMap::new();
    for (&channel, geom) in &validated {
        let propagation_s = geom.distance_m / speed;
        let delta_m = (reference_distance_m - geom.distance_m).max(0.0);
        let delay_s = delta_m / speed;
        let delay_ms = delay_s * 1000.0;
        let delay_samples = delay_s * sample_rate_hz;
        let floored = delay_samples.floor();
        let integer_samples = floored as u64;
        let fractional_sample = (delay_samples - floored).max(0.0);
        channels.insert(
            channel,
            ChannelDelayResult {
                channel,
                distance_m: geom.distance_m,
                propagation_ms: propagation_s * 1000.0,
                delay_ms,
                delay_samples,
                integer_samples,
                fractional_sample,
            },
        );
    }
    Ok(DelayAlignmentReport {
        layout,
        temperature_c,
        speed_of_sound_mps: speed,
        sample_rate_hz,
        reference_distance_m,
        channels,
    })
}

pub fn inverse_square_trim_db(
    distance_m: f64,
    reference_distance_m: f64,
) -> Result<f64, DelayTrimError> {
    if !distance_m.is_finite() || distance_m <= 0.0 {
        return Err(DelayTrimError::InvalidDistanceM {
            channel: SpeakerChannel::Center,
            distance_m,
        });
    }
    if !reference_distance_m.is_finite() || reference_distance_m <= 0.0 {
        return Err(DelayTrimError::InvalidDistanceM {
            channel: SpeakerChannel::Center,
            distance_m: reference_distance_m,
        });
    }
    Ok(20.0 * (distance_m / reference_distance_m).log10())
}

pub fn validate_lfe_in_band_gain(
    measured_lfe_dbc: f64,
    reference_spl_dbc: f64,
    tolerance_db: f64,
) -> Result<LfeInBandCheckResult, DelayTrimError> {
    if !reference_spl_dbc.is_finite() || reference_spl_dbc <= 0.0 || reference_spl_dbc > 140.0 {
        return Err(DelayTrimError::InvalidReferenceSpl(reference_spl_dbc));
    }
    if !measured_lfe_dbc.is_finite() || measured_lfe_dbc <= 0.0 || measured_lfe_dbc > 150.0 {
        return Err(DelayTrimError::InvalidMeasuredSpl {
            channel: SpeakerChannel::Lfe,
            spl_dbc: measured_lfe_dbc,
        });
    }
    if !tolerance_db.is_finite() || tolerance_db < 0.0 {
        return Err(DelayTrimError::InvalidToleranceDb(tolerance_db));
    }
    let measured_in_band_gain_db = measured_lfe_dbc - reference_spl_dbc;
    let deviation_db = measured_in_band_gain_db - LFE_IN_BAND_OFFSET_DB;
    let compliant = deviation_db.abs() <= tolerance_db;
    Ok(LfeInBandCheckResult {
        nominal_in_band_gain_db: LFE_IN_BAND_OFFSET_DB,
        measured_in_band_gain_db,
        deviation_db,
        tolerance_db,
        compliant,
        target_lfe_dbc: reference_spl_dbc + LFE_IN_BAND_OFFSET_DB,
    })
}

pub fn compute_spl_calibration(
    layout: SurroundLayout,
    measurements: &[ChannelSplMeasurement],
    reference: ReferenceSplStandard,
    max_trim_db: f64,
    lfe_tolerance_db: f64,
) -> Result<SplCalibrationReport, DelayTrimError> {
    if !max_trim_db.is_finite() || max_trim_db <= 0.0 {
        return Err(DelayTrimError::InvalidTrimLimitDb(max_trim_db));
    }
    if !lfe_tolerance_db.is_finite() || lfe_tolerance_db < 0.0 {
        return Err(DelayTrimError::InvalidToleranceDb(lfe_tolerance_db));
    }
    let reference_spl_dbc = reference.target_dbc()?;
    let required = required_channels(layout);
    let mut seen = BTreeSet::new();
    let mut channels = BTreeMap::new();
    let mut lfe_check = None;
    let mut all_within_range = true;

    for &m in measurements {
        if !required.contains(&m.channel) {
            return Err(DelayTrimError::UnsupportedChannelForLayout {
                layout,
                channel: m.channel,
            });
        }
        if !seen.insert(m.channel) {
            return Err(DelayTrimError::DuplicateChannel(m.channel));
        }
        if !m.measured_dbc.is_finite() || m.measured_dbc <= 0.0 || m.measured_dbc > 150.0 {
            return Err(DelayTrimError::InvalidMeasuredSpl {
                channel: m.channel,
                spl_dbc: m.measured_dbc,
            });
        }
        if m.channel.is_lfe() && !m.is_lfe_band_limited {
            return Err(DelayTrimError::InvalidLfeBandLimitFlag);
        }
        let target_dbc = if m.channel.is_lfe() {
            reference_spl_dbc + LFE_IN_BAND_OFFSET_DB
        } else {
            reference_spl_dbc
        };
        let trim_gain_db = target_dbc - m.measured_dbc;
        let trim_gain_linear = 10.0_f64.powf(trim_gain_db / 20.0);
        let within_trim_range = trim_gain_db.abs() <= max_trim_db;
        if !within_trim_range {
            all_within_range = false;
        }
        if m.channel.is_lfe() {
            lfe_check = Some(validate_lfe_in_band_gain(
                m.measured_dbc,
                reference_spl_dbc,
                lfe_tolerance_db,
            )?);
        }
        channels.insert(
            m.channel,
            ChannelTrimResult {
                channel: m.channel,
                target_dbc,
                measured_dbc: m.measured_dbc,
                trim_gain_db,
                trim_gain_linear,
                within_trim_range,
            },
        );
    }

    for channel in required {
        if !seen.contains(&channel) {
            return Err(DelayTrimError::MissingRequiredChannel { layout, channel });
        }
    }

    Ok(SplCalibrationReport {
        layout,
        reference_spl_dbc,
        max_trim_db,
        channels,
        lfe_check,
        all_within_range,
    })
}

fn circular_azimuth_diff_deg(a_deg: f64, b_deg: f64) -> f64 {
    let raw = ((a_deg - b_deg + 540.0) % 360.0) - 180.0;
    raw.abs()
}

pub fn evaluate_angle_compliance(
    layout: SurroundLayout,
    speakers: &[SpeakerGeometry],
    tolerance_deg: f64,
) -> Result<(BTreeMap<SpeakerChannel, f64>, bool), DelayTrimError> {
    if !tolerance_deg.is_finite() || tolerance_deg < 0.0 {
        return Err(DelayTrimError::InvalidToleranceDb(tolerance_deg));
    }
    let validated = validate_geometry_set(layout, speakers)?;
    let specs = standard_layout_specs(layout);
    let mut deviations = BTreeMap::new();
    let mut compliant = true;
    for (&channel, geom) in &validated {
        let Some(spec) = specs.get(&channel) else {
            return Err(DelayTrimError::UnsupportedChannelForLayout { layout, channel });
        };
        if spec.is_lfe {
            deviations.insert(channel, 0.0);
            continue;
        }
        let az_diff = circular_azimuth_diff_deg(geom.azimuth_deg, spec.azimuth_deg);
        let el_diff = (geom.elevation_deg - spec.elevation_deg).abs();
        let combined = (az_diff * az_diff + el_diff * el_diff).sqrt();
        if combined > tolerance_deg {
            compliant = false;
        }
        deviations.insert(channel, combined);
    }
    Ok((deviations, compliant))
}

pub fn pink_noise_reference_gain_db(
    measured_rms_dbfs: f64,
    target_rms_dbfs: f64,
) -> Result<f64, DelayTrimError> {
    if !measured_rms_dbfs.is_finite() {
        return Err(DelayTrimError::InvalidRmsLevelDbfs(measured_rms_dbfs));
    }
    if !target_rms_dbfs.is_finite() {
        return Err(DelayTrimError::InvalidRmsLevelDbfs(target_rms_dbfs));
    }
    Ok(target_rms_dbfs - measured_rms_dbfs)
}

pub fn build_calibration_plan(
    config: &CalibrationConfig,
    speakers: &[SpeakerGeometry],
    measurements: &[ChannelSplMeasurement],
) -> Result<CalibrationPlan, DelayTrimError> {
    let delay_report = compute_delay_alignment(
        config.layout,
        speakers,
        config.temperature_c,
        config.sample_rate_hz,
    )?;
    let spl_report = compute_spl_calibration(
        config.layout,
        measurements,
        config.reference_spl,
        config.max_trim_db,
        config.lfe_gain_tolerance_db,
    )?;
    let (angle_deviations_deg, angles_compliant) =
        evaluate_angle_compliance(config.layout, speakers, config.angle_tolerance_deg)?;
    Ok(CalibrationPlan {
        layout: config.layout,
        delay_report,
        spl_report,
        angle_deviations_deg,
        angles_compliant,
    })
}

#[cfg(test)]
mod tests;
