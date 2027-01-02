use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const BASE_SOUND_SPEED_MPS: f64 = 331.3;
const SOUND_SPEED_TEMP_COEFF: f64 = 0.606;
const MIN_SAMPLE_RATE_HZ: u32 = 44_100;
const MAX_SAMPLE_RATE_HZ: u32 = 192_000;
const MIN_TEMP_C: f64 = -10.0;
const MAX_TEMP_C: f64 = 50.0;
const MIN_TARGET_SPL_DB: f64 = 50.0;
const MAX_TARGET_SPL_DB: f64 = 105.0;
const MAX_LFE_OFFSET_DB: f64 = 12.0;
const MAX_DELAY_LIMIT_MS: f64 = 200.0;
const MAX_TRIM_LIMIT_DB: f64 = 24.0;
const MIN_ALLOWED_DISTANCE_M: f64 = 0.2;
const MAX_ALLOWED_DISTANCE_M: f64 = 30.0;

const CHANNELS_5_1: [SpeakerChannel; 6] = [
    SpeakerChannel::Left,
    SpeakerChannel::Right,
    SpeakerChannel::Center,
    SpeakerChannel::Lfe,
    SpeakerChannel::SurroundLeft,
    SpeakerChannel::SurroundRight,
];

const CHANNELS_7_1_4: [SpeakerChannel; 12] = [
    SpeakerChannel::Left,
    SpeakerChannel::Right,
    SpeakerChannel::Center,
    SpeakerChannel::Lfe,
    SpeakerChannel::SurroundLeft,
    SpeakerChannel::SurroundRight,
    SpeakerChannel::RearLeft,
    SpeakerChannel::RearRight,
    SpeakerChannel::TopFrontLeft,
    SpeakerChannel::TopFrontRight,
    SpeakerChannel::TopRearLeft,
    SpeakerChannel::TopRearRight,
];

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum SurroundLayout {
    Surround51,
    Atmos714,
}

impl SurroundLayout {
    pub fn expected_speakers(self) -> &'static [SpeakerChannel] {
        match self {
            Self::Surround51 => &CHANNELS_5_1,
            Self::Atmos714 => &CHANNELS_7_1_4,
        }
    }

    pub fn channel_count(self) -> usize {
        self.expected_speakers().len()
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Surround51 => "5.1 环绕声",
            Self::Atmos714 => "7.1.4 沉浸声",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum SpeakerChannel {
    Left,
    Right,
    Center,
    Lfe,
    SurroundLeft,
    SurroundRight,
    RearLeft,
    RearRight,
    TopFrontLeft,
    TopFrontRight,
    TopRearLeft,
    TopRearRight,
}

impl SpeakerChannel {
    pub fn code(self) -> &'static str {
        match self {
            Self::Left => "L",
            Self::Right => "R",
            Self::Center => "C",
            Self::Lfe => "LFE",
            Self::SurroundLeft => "Ls",
            Self::SurroundRight => "Rs",
            Self::RearLeft => "Lrs",
            Self::RearRight => "Rrs",
            Self::TopFrontLeft => "Ltf",
            Self::TopFrontRight => "Rtf",
            Self::TopRearLeft => "Ltr",
            Self::TopRearRight => "Rtr",
        }
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Left => "左前置",
            Self::Right => "右前置",
            Self::Center => "中置",
            Self::Lfe => "低频效果",
            Self::SurroundLeft => "左环绕",
            Self::SurroundRight => "右环绕",
            Self::RearLeft => "左后环绕",
            Self::RearRight => "右后环绕",
            Self::TopFrontLeft => "左前上方",
            Self::TopFrontRight => "右前上方",
            Self::TopRearLeft => "左后上方",
            Self::TopRearRight => "右后上方",
        }
    }

    pub fn is_lfe(self) -> bool {
        matches!(self, Self::Lfe)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Position3d {
    pub x_m: f64,
    pub y_m: f64,
    pub z_m: f64,
}

impl Position3d {
    pub fn new(x_m: f64, y_m: f64, z_m: f64) -> Self {
        Self { x_m, y_m, z_m }
    }

    pub fn is_finite(self) -> bool {
        self.x_m.is_finite() && self.y_m.is_finite() && self.z_m.is_finite()
    }

    pub fn distance_to(self, other: Self) -> f64 {
        let dx = self.x_m - other.x_m;
        let dy = self.y_m - other.y_m;
        let dz = self.z_m - other.z_m;
        (dx * dx + dy * dy + dz * dz).sqrt()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpeakerMeasurement {
    pub channel: SpeakerChannel,
    pub distance_m: f64,
    pub measured_spl_db: f64,
    pub polarity_inverted: bool,
}

impl SpeakerMeasurement {
    pub fn new(
        channel: SpeakerChannel,
        distance_m: f64,
        measured_spl_db: f64,
        polarity_inverted: bool,
    ) -> Self {
        Self {
            channel,
            distance_m,
            measured_spl_db,
            polarity_inverted,
        }
    }

    pub fn from_position(
        channel: SpeakerChannel,
        listener: Position3d,
        speaker: Position3d,
        measured_spl_db: f64,
        polarity_inverted: bool,
    ) -> Result<Self, CalibrationError> {
        if !listener.is_finite() || !speaker.is_finite() {
            return Err(CalibrationError::NonFiniteCoordinate { channel });
        }
        Ok(Self {
            channel,
            distance_m: listener.distance_to(speaker),
            measured_spl_db,
            polarity_inverted,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CalibrationConfig {
    pub layout: SurroundLayout,
    pub sample_rate_hz: u32,
    pub temperature_c: f64,
    pub target_spl_db: f64,
    pub lfe_spl_offset_db: f64,
    pub max_delay_ms: f64,
    pub max_trim_db: f64,
    pub min_distance_m: f64,
    pub max_distance_m: f64,
    pub allow_sub_sample_delay: bool,
}

impl CalibrationConfig {
    pub fn default_5_1() -> Self {
        Self {
            layout: SurroundLayout::Surround51,
            sample_rate_hz: 48_000,
            temperature_c: 20.0,
            target_spl_db: 79.0,
            lfe_spl_offset_db: 10.0,
            max_delay_ms: 30.0,
            max_trim_db: 12.0,
            min_distance_m: 0.3,
            max_distance_m: 25.0,
            allow_sub_sample_delay: true,
        }
    }

    pub fn default_7_1_4() -> Self {
        Self {
            layout: SurroundLayout::Atmos714,
            sample_rate_hz: 48_000,
            temperature_c: 20.0,
            target_spl_db: 79.0,
            lfe_spl_offset_db: 10.0,
            max_delay_ms: 30.0,
            max_trim_db: 12.0,
            min_distance_m: 0.3,
            max_distance_m: 25.0,
            allow_sub_sample_delay: true,
        }
    }

    pub fn speed_of_sound_mps(&self) -> f64 {
        BASE_SOUND_SPEED_MPS + SOUND_SPEED_TEMP_COEFF * self.temperature_c
    }

    pub fn validate(&self) -> Result<(), CalibrationError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(CalibrationError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !self.temperature_c.is_finite()
            || self.temperature_c < MIN_TEMP_C
            || self.temperature_c > MAX_TEMP_C
        {
            return Err(CalibrationError::InvalidTemperature {
                temperature_c: self.temperature_c,
            });
        }
        if !self.target_spl_db.is_finite()
            || self.target_spl_db < MIN_TARGET_SPL_DB
            || self.target_spl_db > MAX_TARGET_SPL_DB
        {
            return Err(CalibrationError::InvalidTargetSpl {
                target_spl_db: self.target_spl_db,
            });
        }
        if !self.lfe_spl_offset_db.is_finite()
            || self.lfe_spl_offset_db < 0.0
            || self.lfe_spl_offset_db > MAX_LFE_OFFSET_DB
        {
            return Err(CalibrationError::InvalidLfeOffset {
                offset_db: self.lfe_spl_offset_db,
            });
        }
        if !self.max_delay_ms.is_finite()
            || self.max_delay_ms < 0.0
            || self.max_delay_ms > MAX_DELAY_LIMIT_MS
        {
            return Err(CalibrationError::InvalidDelayLimit {
                max_delay_ms: self.max_delay_ms,
            });
        }
        if !self.max_trim_db.is_finite()
            || self.max_trim_db < 0.0
            || self.max_trim_db > MAX_TRIM_LIMIT_DB
        {
            return Err(CalibrationError::InvalidTrimLimit {
                max_trim_db: self.max_trim_db,
            });
        }
        if !self.min_distance_m.is_finite()
            || !self.max_distance_m.is_finite()
            || self.min_distance_m < MIN_ALLOWED_DISTANCE_M
            || self.max_distance_m > MAX_ALLOWED_DISTANCE_M
            || self.min_distance_m >= self.max_distance_m
        {
            return Err(CalibrationError::InvalidDistanceBounds {
                min_m: self.min_distance_m,
                max_m: self.max_distance_m,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum CalibrationError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidTemperature {
        temperature_c: f64,
    },
    InvalidTargetSpl {
        target_spl_db: f64,
    },
    InvalidLfeOffset {
        offset_db: f64,
    },
    InvalidDelayLimit {
        max_delay_ms: f64,
    },
    InvalidTrimLimit {
        max_trim_db: f64,
    },
    InvalidDistanceBounds {
        min_m: f64,
        max_m: f64,
    },
    NonFiniteCoordinate {
        channel: SpeakerChannel,
    },
    DistanceOutOfRange {
        channel: SpeakerChannel,
        distance_m: f64,
        min_m: f64,
        max_m: f64,
    },
    NonFiniteSpl {
        channel: SpeakerChannel,
    },
    DuplicateChannel {
        channel: SpeakerChannel,
    },
    UnexpectedChannel {
        channel: SpeakerChannel,
        layout: SurroundLayout,
    },
    MissingChannels {
        missing: Vec<SpeakerChannel>,
    },
    DelayExceedsBudget {
        channel: SpeakerChannel,
        delay_ms: f64,
        max_delay_ms: f64,
    },
    TrimExceedsBudget {
        channel: SpeakerChannel,
        trim_db: f64,
        max_trim_db: f64,
    },
}

impl fmt::Display for CalibrationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => write!(
                f,
                "采样率无效：{sample_rate_hz} Hz，允许范围为 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz"
            ),
            Self::InvalidTemperature { temperature_c } => write!(
                f,
                "环境温度无效：{temperature_c:.2} ℃，允许范围为 {MIN_TEMP_C:.1}..={MAX_TEMP_C:.1} ℃"
            ),
            Self::InvalidTargetSpl { target_spl_db } => write!(
                f,
                "目标声压级无效：{target_spl_db:.2} dB SPL，允许范围为 {MIN_TARGET_SPL_DB:.1}..={MAX_TARGET_SPL_DB:.1} dB SPL"
            ),
            Self::InvalidLfeOffset { offset_db } => write!(
                f,
                "低频效果声道偏置无效：{offset_db:.2} dB，允许范围为 0.0..={MAX_LFE_OFFSET_DB:.1} dB"
            ),
            Self::InvalidDelayLimit { max_delay_ms } => write!(
                f,
                "最大延迟上限无效：{max_delay_ms:.2} ms，允许范围为 0.0..={MAX_DELAY_LIMIT_MS:.1} ms"
            ),
            Self::InvalidTrimLimit { max_trim_db } => write!(
                f,
                "最大增益微调上限无效：{max_trim_db:.2} dB，允许范围为 0.0..={MAX_TRIM_LIMIT_DB:.1} dB"
            ),
            Self::InvalidDistanceBounds { min_m, max_m } => write!(
                f,
                "听音距离范围无效：[{min_m:.2}, {max_m:.2}] m，需满足 {MIN_ALLOWED_DISTANCE_M:.1} <= min < max <= {MAX_ALLOWED_DISTANCE_M:.1}"
            ),
            Self::NonFiniteCoordinate { channel } => write!(
                f,
                "扬声器声道 {}（{}）包含非有限三维坐标",
                channel.code(),
                channel.display_name_zh()
            ),
            Self::DistanceOutOfRange {
                channel,
                distance_m,
                min_m,
                max_m,
            } => write!(
                f,
                "扬声器声道 {}（{}）距离 {distance_m:.3} m 超出允许范围 [{min_m:.2}, {max_m:.2}] m",
                channel.code(),
                channel.display_name_zh()
            ),
            Self::NonFiniteSpl { channel } => write!(
                f,
                "扬声器声道 {}（{}）实测声压级不是有限数值",
                channel.code(),
                channel.display_name_zh()
            ),
            Self::DuplicateChannel { channel } => write!(
                f,
                "测量数据中存在重复声道 {}（{}）",
                channel.code(),
                channel.display_name_zh()
            ),
            Self::UnexpectedChannel { channel, layout } => write!(
                f,
                "声道 {}（{}）不属于目标阵列 {}",
                channel.code(),
                channel.display_name_zh(),
                layout.display_name_zh()
            ),
            Self::MissingChannels { missing } => {
                let codes: Vec<&str> = missing.iter().map(|ch| ch.code()).collect();
                write!(f, "缺少必填扬声器声道测量数据：{}", codes.join("、"))
            }
            Self::DelayExceedsBudget {
                channel,
                delay_ms,
                max_delay_ms,
            } => write!(
                f,
                "扬声器声道 {}（{}）所需对齐延迟 {delay_ms:.3} ms 超过上限 {max_delay_ms:.2} ms",
                channel.code(),
                channel.display_name_zh()
            ),
            Self::TrimExceedsBudget {
                channel,
                trim_db,
                max_trim_db,
            } => write!(
                f,
                "扬声器声道 {}（{}）所需增益微调 {trim_db:+.2} dB 超过上限 ±{max_trim_db:.2} dB",
                channel.code(),
                channel.display_name_zh()
            ),
        }
    }
}

impl std::error::Error for CalibrationError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChannelCalibration {
    pub channel: SpeakerChannel,
    pub distance_m: f64,
    pub delta_distance_m: f64,
    pub delay_ms: f64,
    pub delay_samples_exact: f64,
    pub delay_samples_int: u32,
    pub fractional_sample: f64,
    pub target_spl_db: f64,
    pub measured_spl_db: f64,
    pub gain_trim_db: f64,
    pub linear_gain: f64,
    pub polarity_inverted: bool,
    pub is_reference_farthest: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CalibrationPlan {
    pub layout: SurroundLayout,
    pub sample_rate_hz: u32,
    pub speed_of_sound_mps: f64,
    pub reference_channel: SpeakerChannel,
    pub reference_distance_m: f64,
    pub max_applied_delay_ms: f64,
    pub max_abs_trim_db: f64,
    pub channels: BTreeMap<SpeakerChannel, ChannelCalibration>,
    pub inverted_channels: BTreeSet<SpeakerChannel>,
}

impl CalibrationPlan {
    pub fn arrival_time_ms(&self, channel: SpeakerChannel) -> Option<f64> {
        let entry = self.channels.get(&channel)?;
        let acoustic_ms = (entry.distance_m / self.speed_of_sound_mps) * 1000.0;
        Some(acoustic_ms + entry.delay_ms)
    }

    pub fn arrival_spread_ms(&self) -> f64 {
        let mut min_t = f64::INFINITY;
        let mut max_t = f64::NEG_INFINITY;
        for channel in self.channels.keys().copied() {
            if let Some(t) = self.arrival_time_ms(channel) {
                if t < min_t {
                    min_t = t;
                }
                if t > max_t {
                    max_t = t;
                }
            }
        }
        if min_t.is_finite() && max_t.is_finite() {
            (max_t - min_t).max(0.0)
        } else {
            0.0
        }
    }

    pub fn format_report_zh(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "阵列：{} | 采样率：{} Hz | 声速：{:.2} m/s | 参考最远声道：{}（{:.3} m）\n",
            self.layout.display_name_zh(),
            self.sample_rate_hz,
            self.speed_of_sound_mps,
            self.reference_channel.code(),
            self.reference_distance_m
        ));
        for entry in self.channels.values() {
            let phase_flag = if entry.polarity_inverted {
                "反相"
            } else {
                "同相"
            };
            out.push_str(&format!(
                "- {}（{}）：距离 {:.3} m | 延迟 {:.3} ms（{} + {:.3} 采样） | 目标 {:.1} dB | 实测 {:.1} dB | 微调 {:+.2} dB（{:.4}x） | {}\n",
                entry.channel.code(),
                entry.channel.display_name_zh(),
                entry.distance_m,
                entry.delay_ms,
                entry.delay_samples_int,
                entry.fractional_sample,
                entry.target_spl_db,
                entry.measured_spl_db,
                entry.gain_trim_db,
                entry.linear_gain,
                phase_flag
            ));
        }
        out
    }
}

pub fn inverse_square_spl_delta_db(reference_distance_m: f64, distance_m: f64) -> Option<f64> {
    if !reference_distance_m.is_finite()
        || !distance_m.is_finite()
        || reference_distance_m <= 0.0
        || distance_m <= 0.0
    {
        return None;
    }
    Some(20.0 * (reference_distance_m / distance_m).log10())
}

pub fn compute_calibration_plan(
    config: &CalibrationConfig,
    measurements: &[SpeakerMeasurement],
) -> Result<CalibrationPlan, CalibrationError> {
    config.validate()?;

    let expected_set: BTreeSet<SpeakerChannel> =
        config.layout.expected_speakers().iter().copied().collect();
    let mut seen: BTreeMap<SpeakerChannel, SpeakerMeasurement> = BTreeMap::new();

    for m in measurements {
        if !expected_set.contains(&m.channel) {
            return Err(CalibrationError::UnexpectedChannel {
                channel: m.channel,
                layout: config.layout,
            });
        }
        if seen.contains_key(&m.channel) {
            return Err(CalibrationError::DuplicateChannel { channel: m.channel });
        }
        if !m.distance_m.is_finite()
            || m.distance_m < config.min_distance_m
            || m.distance_m > config.max_distance_m
        {
            return Err(CalibrationError::DistanceOutOfRange {
                channel: m.channel,
                distance_m: m.distance_m,
                min_m: config.min_distance_m,
                max_m: config.max_distance_m,
            });
        }
        if !m.measured_spl_db.is_finite() {
            return Err(CalibrationError::NonFiniteSpl { channel: m.channel });
        }
        seen.insert(m.channel, *m);
    }

    let missing: Vec<SpeakerChannel> = expected_set
        .iter()
        .copied()
        .filter(|ch| !seen.contains_key(ch))
        .collect();
    if !missing.is_empty() {
        return Err(CalibrationError::MissingChannels { missing });
    }

    let mut reference_channel = SpeakerChannel::Left;
    let mut reference_distance_m = -1.0;
    for (channel, m) in &seen {
        if m.distance_m > reference_distance_m {
            reference_distance_m = m.distance_m;
            reference_channel = *channel;
        }
    }

    let speed_of_sound_mps = config.speed_of_sound_mps();
    let mut channels = BTreeMap::new();
    let mut inverted_channels = BTreeSet::new();
    let mut max_applied_delay_ms = 0.0_f64;
    let mut max_abs_trim_db = 0.0_f64;

    for (channel, m) in seen {
        let delta_distance_m = (reference_distance_m - m.distance_m).max(0.0);
        let delay_ms = (delta_distance_m / speed_of_sound_mps) * 1000.0;
        if delay_ms > config.max_delay_ms {
            return Err(CalibrationError::DelayExceedsBudget {
                channel,
                delay_ms,
                max_delay_ms: config.max_delay_ms,
            });
        }

        let delay_samples_exact = (delay_ms / 1000.0) * f64::from(config.sample_rate_hz);
        let (delay_samples_int, fractional_sample) = if config.allow_sub_sample_delay {
            let whole = delay_samples_exact.floor();
            let frac = (delay_samples_exact - whole).max(0.0);
            (whole as u32, frac)
        } else {
            (delay_samples_exact.round() as u32, 0.0)
        };

        let target_spl_db = if channel.is_lfe() {
            config.target_spl_db + config.lfe_spl_offset_db
        } else {
            config.target_spl_db
        };
        let gain_trim_db = target_spl_db - m.measured_spl_db;
        if gain_trim_db.abs() > config.max_trim_db {
            return Err(CalibrationError::TrimExceedsBudget {
                channel,
                trim_db: gain_trim_db,
                max_trim_db: config.max_trim_db,
            });
        }

        let linear_gain = 10_f64.powf(gain_trim_db / 20.0);
        if delay_ms > max_applied_delay_ms {
            max_applied_delay_ms = delay_ms;
        }
        if gain_trim_db.abs() > max_abs_trim_db {
            max_abs_trim_db = gain_trim_db.abs();
        }
        if m.polarity_inverted {
            inverted_channels.insert(channel);
        }

        channels.insert(
            channel,
            ChannelCalibration {
                channel,
                distance_m: m.distance_m,
                delta_distance_m,
                delay_ms,
                delay_samples_exact,
                delay_samples_int,
                fractional_sample,
                target_spl_db,
                measured_spl_db: m.measured_spl_db,
                gain_trim_db,
                linear_gain,
                polarity_inverted: m.polarity_inverted,
                is_reference_farthest: channel == reference_channel,
            },
        );
    }

    Ok(CalibrationPlan {
        layout: config.layout,
        sample_rate_hz: config.sample_rate_hz,
        speed_of_sound_mps,
        reference_channel,
        reference_distance_m,
        max_applied_delay_ms,
        max_abs_trim_db,
        channels,
        inverted_channels,
    })
}

#[cfg(test)]
mod tests;
