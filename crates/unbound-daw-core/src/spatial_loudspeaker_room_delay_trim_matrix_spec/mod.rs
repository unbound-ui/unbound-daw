use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpeakerChannelId {
    Left,
    Right,
    Center,
    Lfe,
    LeftSurround,
    RightSurround,
    LeftRear,
    RightRear,
    LeftTopFront,
    RightTopFront,
    LeftTopRear,
    RightTopRear,
    Custom(u16),
}

impl SpeakerChannelId {
    pub fn is_lfe(self) -> bool {
        matches!(self, Self::Lfe)
    }

    pub fn symmetric_partner(self) -> Option<Self> {
        match self {
            Self::Left => Some(Self::Right),
            Self::Right => Some(Self::Left),
            Self::LeftSurround => Some(Self::RightSurround),
            Self::RightSurround => Some(Self::LeftSurround),
            Self::LeftRear => Some(Self::RightRear),
            Self::RightRear => Some(Self::LeftRear),
            Self::LeftTopFront => Some(Self::RightTopFront),
            Self::RightTopFront => Some(Self::LeftTopFront),
            Self::LeftTopRear => Some(Self::RightTopRear),
            Self::RightTopRear => Some(Self::LeftTopRear),
            Self::Center | Self::Lfe | Self::Custom(_) => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Left => "左主音箱",
            Self::Right => "右主音箱",
            Self::Center => "中置音箱",
            Self::Lfe => "低音效果声道",
            Self::LeftSurround => "左环绕音箱",
            Self::RightSurround => "右环绕音箱",
            Self::LeftRear => "左后环绕音箱",
            Self::RightRear => "右后环绕音箱",
            Self::LeftTopFront => "左前顶部音箱",
            Self::RightTopFront => "右前顶部音箱",
            Self::LeftTopRear => "左后顶部音箱",
            Self::RightTopRear => "右后顶部音箱",
            Self::Custom(_) => "自定义声道",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PolarityState {
    Normal,
    Inverted,
}

impl PolarityState {
    pub fn is_inverted(self) -> bool {
        matches!(self, Self::Inverted)
    }

    pub fn multiplier(self) -> f64 {
        match self {
            Self::Normal => 1.0,
            Self::Inverted => -1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SplCalibrationTarget {
    Standard79Dbc,
    Theatrical85Dbc,
    CustomDbc(f64),
}

impl SplCalibrationTarget {
    pub fn target_dbc(self) -> Result<f64, RoomDelayTrimError> {
        match self {
            Self::Standard79Dbc => Ok(79.0),
            Self::Theatrical85Dbc => Ok(85.0),
            Self::CustomDbc(value) => {
                if !value.is_finite() || !(60.0..=105.0).contains(&value) {
                    return Err(RoomDelayTrimError::InvalidSplTarget(value));
                }
                Ok(value)
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum RoomDelayTrimError {
    InvalidTemperature(f64),
    InvalidHumidity(f64),
    InvalidSampleRate(u32),
    InvalidMaxDelaySamples(u32),
    InvalidMaxTrimDb(f64),
    InvalidSplTarget(f64),
    InvalidMeasuredSpl {
        channel: SpeakerChannelId,
        spl_dbc: f64,
    },
    InvalidSplTolerance(f64),
    InvalidLfeOffsetDb(f64),
    InvalidPosition {
        channel: SpeakerChannelId,
    },
    InvalidFrequency(f64),
    InvalidDistance(f64),
    InvalidAudioSample(f64),
    EmptyLayout,
    NoEnabledChannels,
    DuplicateChannel(SpeakerChannelId),
    DelayOverflow {
        channel: SpeakerChannelId,
        required_samples: u64,
        max_samples: u32,
    },
    TrimOutOfRange {
        channel: SpeakerChannelId,
        trim_db: f64,
        max_trim_db: f64,
    },
    PolarityInvertedForbidden {
        channels: BTreeSet<SpeakerChannelId>,
    },
    ChannelNotFound(SpeakerChannelId),
    ChannelDisabled(SpeakerChannelId),
    MatrixInvariantViolation(String),
}

impl fmt::Display for RoomDelayTrimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTemperature(v) => {
                write!(f, "环境温度超出合法范围（-20.0 至 60.0 摄氏度）：{v:.2}")
            }
            Self::InvalidHumidity(v) => {
                write!(f, "相对湿度超出合法范围（0.0 至 100.0%）：{v:.2}")
            }
            Self::InvalidSampleRate(sr) => {
                write!(f, "采样率必须大于 0 赫兹且不超过 384000 赫兹：{sr}")
            }
            Self::InvalidMaxDelaySamples(samples) => {
                write!(f, "最大延迟补偿样本数必须大于 0：{samples}")
            }
            Self::InvalidMaxTrimDb(v) => {
                write!(f, "最大声压微调幅度超出合法范围（0.0 至 36.0 dB）：{v:.2}")
            }
            Self::InvalidSplTarget(v) => {
                write!(
                    f,
                    "目标粉噪校准声压超出合法范围（60.0 至 105.0 dBC）：{v:.2}"
                )
            }
            Self::InvalidMeasuredSpl { channel, spl_dbc } => {
                write!(
                    f,
                    "声道 {} 的实测声压值非法（需为 30.0 至 130.0 dBC 之间的有限数）：{spl_dbc:.2}",
                    channel.label()
                )
            }
            Self::InvalidSplTolerance(v) => {
                write!(f, "声压校准容差超出合法范围（0.0 至 6.0 dB）：{v:.2}")
            }
            Self::InvalidLfeOffsetDb(v) => {
                write!(
                    f,
                    "低音效果声道偏置超出合法范围（-12.0 至 15.0 dB）：{v:.2}"
                )
            }
            Self::InvalidPosition { channel } => {
                write!(
                    f,
                    "声道 {} 的三维坐标必须为有限数且距离大于 0 米",
                    channel.label()
                )
            }
            Self::InvalidFrequency(v) => {
                write!(f, "计算波长所用频率必须为大于 0 的有限数：{v:.2}")
            }
            Self::InvalidDistance(v) => {
                write!(f, "声学距离必须为大于等于 0 的有限数：{v:.3}")
            }
            Self::InvalidAudioSample(v) => {
                write!(f, "输入音频样本必须为有限浮点数：{v}")
            }
            Self::EmptyLayout => write!(f, "监听音箱布局不能为空"),
            Self::NoEnabledChannels => write!(f, "监听音箱布局中至少需要一个启用声道"),
            Self::DuplicateChannel(channel) => {
                write!(f, "监听音箱布局存在重复声道：{}", channel.label())
            }
            Self::DelayOverflow {
                channel,
                required_samples,
                max_samples,
            } => {
                write!(
                    f,
                    "声道 {} 所需延迟补偿 {required_samples} 样本超出上限 {max_samples} 样本",
                    channel.label()
                )
            }
            Self::TrimOutOfRange {
                channel,
                trim_db,
                max_trim_db,
            } => {
                write!(
                    f,
                    "声道 {} 所需声压微调 {trim_db:.2} dB 超出允许绝对值上限 {max_trim_db:.2} dB",
                    channel.label()
                )
            }
            Self::PolarityInvertedForbidden { channels } => {
                write!(f, "策略禁止极性反相，检测到 {} 个反相声道", channels.len())
            }
            Self::ChannelNotFound(channel) => {
                write!(f, "补偿矩阵中未找到指定声道：{}", channel.label())
            }
            Self::ChannelDisabled(channel) => {
                write!(f, "指定声道当前处于禁用状态：{}", channel.label())
            }
            Self::MatrixInvariantViolation(detail) => {
                write!(f, "补偿矩阵不变量校验失败：{detail}")
            }
        }
    }
}

impl core::error::Error for RoomDelayTrimError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpeakerPosition {
    pub x_m: f64,
    pub y_m: f64,
    pub z_m: f64,
}

impl SpeakerPosition {
    pub fn new(x_m: f64, y_m: f64, z_m: f64) -> Self {
        Self { x_m, y_m, z_m }
    }

    pub fn is_valid(self) -> bool {
        self.x_m.is_finite()
            && self.y_m.is_finite()
            && self.z_m.is_finite()
            && self.distance_from_listener_m() > 0.0
    }

    pub fn distance_from_listener_m(self) -> f64 {
        (self.x_m * self.x_m + self.y_m * self.y_m + self.z_m * self.z_m).sqrt()
    }

    pub fn azimuth_deg(self) -> f64 {
        self.x_m.atan2(self.y_m).to_degrees()
    }

    pub fn elevation_deg(self) -> f64 {
        let horizontal = (self.x_m * self.x_m + self.y_m * self.y_m).sqrt();
        self.z_m.atan2(horizontal).to_degrees()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoomEnvironmentSpec {
    pub temperature_c: f64,
    pub relative_humidity_pct: f64,
    pub sample_rate_hz: u32,
    pub reference_spl_target: SplCalibrationTarget,
    pub max_delay_samples: u32,
    pub max_trim_db: f64,
}

impl RoomEnvironmentSpec {
    pub fn validate(&self) -> Result<(), RoomDelayTrimError> {
        if !self.temperature_c.is_finite() || !(-20.0..=60.0).contains(&self.temperature_c) {
            return Err(RoomDelayTrimError::InvalidTemperature(self.temperature_c));
        }
        if !self.relative_humidity_pct.is_finite()
            || !(0.0..=100.0).contains(&self.relative_humidity_pct)
        {
            return Err(RoomDelayTrimError::InvalidHumidity(
                self.relative_humidity_pct,
            ));
        }
        if self.sample_rate_hz == 0 || self.sample_rate_hz > 384_000 {
            return Err(RoomDelayTrimError::InvalidSampleRate(self.sample_rate_hz));
        }
        self.reference_spl_target.target_dbc()?;
        if self.max_delay_samples == 0 {
            return Err(RoomDelayTrimError::InvalidMaxDelaySamples(
                self.max_delay_samples,
            ));
        }
        if !self.max_trim_db.is_finite() || !(0.0..=36.0).contains(&self.max_trim_db) {
            return Err(RoomDelayTrimError::InvalidMaxTrimDb(self.max_trim_db));
        }
        Ok(())
    }

    pub fn speed_of_sound_mps(&self) -> Result<f64, RoomDelayTrimError> {
        self.validate()?;
        Ok(speed_of_sound_for_temp(self.temperature_c))
    }

    pub fn samples_per_meter(&self) -> Result<f64, RoomDelayTrimError> {
        let speed = self.speed_of_sound_mps()?;
        Ok(f64::from(self.sample_rate_hz) / speed)
    }

    pub fn propagation_time_ms(&self, distance_m: f64) -> Result<f64, RoomDelayTrimError> {
        if !distance_m.is_finite() || distance_m < 0.0 {
            return Err(RoomDelayTrimError::InvalidDistance(distance_m));
        }
        let speed = self.speed_of_sound_mps()?;
        Ok((distance_m / speed) * 1000.0)
    }

    pub fn wavelength_m(&self, frequency_hz: f64) -> Result<f64, RoomDelayTrimError> {
        if !frequency_hz.is_finite() || frequency_hz <= 0.0 {
            return Err(RoomDelayTrimError::InvalidFrequency(frequency_hz));
        }
        let speed = self.speed_of_sound_mps()?;
        Ok(speed / frequency_hz)
    }

    pub fn delay_drift_ms_for_temperature_shift(
        &self,
        distance_m: f64,
        target_temperature_c: f64,
    ) -> Result<f64, RoomDelayTrimError> {
        if !distance_m.is_finite() || distance_m < 0.0 {
            return Err(RoomDelayTrimError::InvalidDistance(distance_m));
        }
        if !target_temperature_c.is_finite() || !(-20.0..=60.0).contains(&target_temperature_c) {
            return Err(RoomDelayTrimError::InvalidTemperature(target_temperature_c));
        }
        let current_speed = self.speed_of_sound_mps()?;
        let target_speed = speed_of_sound_for_temp(target_temperature_c);
        Ok(distance_m * (1.0 / target_speed - 1.0 / current_speed) * 1000.0)
    }
}

fn speed_of_sound_for_temp(temperature_c: f64) -> f64 {
    331.3 * (1.0 + temperature_c / 273.15).sqrt()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CalibrationPolicy {
    pub lfe_band_offset_db: f64,
    pub align_lfe_delay: bool,
    pub spl_tolerance_db: f64,
    pub require_normal_polarity: bool,
}

impl Default for CalibrationPolicy {
    fn default() -> Self {
        Self {
            lfe_band_offset_db: 10.0,
            align_lfe_delay: true,
            spl_tolerance_db: 0.5,
            require_normal_polarity: false,
        }
    }
}

impl CalibrationPolicy {
    pub fn validate(&self) -> Result<(), RoomDelayTrimError> {
        if !self.lfe_band_offset_db.is_finite()
            || !(-12.0..=15.0).contains(&self.lfe_band_offset_db)
        {
            return Err(RoomDelayTrimError::InvalidLfeOffsetDb(
                self.lfe_band_offset_db,
            ));
        }
        if !self.spl_tolerance_db.is_finite() || !(0.0..=6.0).contains(&self.spl_tolerance_db) {
            return Err(RoomDelayTrimError::InvalidSplTolerance(
                self.spl_tolerance_db,
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SpeakerChannelSpec {
    pub channel: SpeakerChannelId,
    pub position: SpeakerPosition,
    pub measured_spl_dbc: f64,
    pub polarity: PolarityState,
    pub enabled: bool,
}

impl SpeakerChannelSpec {
    pub fn validate(&self) -> Result<(), RoomDelayTrimError> {
        if !self.position.is_valid() {
            return Err(RoomDelayTrimError::InvalidPosition {
                channel: self.channel,
            });
        }
        if !self.measured_spl_dbc.is_finite() || !(30.0..=130.0).contains(&self.measured_spl_dbc) {
            return Err(RoomDelayTrimError::InvalidMeasuredSpl {
                channel: self.channel,
                spl_dbc: self.measured_spl_dbc,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RoomLayoutSpec {
    pub environment: RoomEnvironmentSpec,
    pub policy: CalibrationPolicy,
    pub channels: Vec<SpeakerChannelSpec>,
}

impl RoomLayoutSpec {
    pub fn validate(&self) -> Result<(), RoomDelayTrimError> {
        self.environment.validate()?;
        self.policy.validate()?;
        if self.channels.is_empty() {
            return Err(RoomDelayTrimError::EmptyLayout);
        }
        let mut seen = BTreeSet::new();
        let mut enabled_count = 0usize;
        for spec in &self.channels {
            spec.validate()?;
            if !seen.insert(spec.channel) {
                return Err(RoomDelayTrimError::DuplicateChannel(spec.channel));
            }
            if spec.enabled {
                enabled_count += 1;
            }
        }
        if enabled_count == 0 {
            return Err(RoomDelayTrimError::NoEnabledChannels);
        }
        Ok(())
    }

    pub fn build_matrix(&self) -> Result<DelayTrimMatrixSpec, RoomDelayTrimError> {
        self.validate()?;
        let speed_of_sound_mps = self.environment.speed_of_sound_mps()?;
        let base_target_dbc = self.environment.reference_spl_target.target_dbc()?;
        let sample_rate = f64::from(self.environment.sample_rate_hz);

        let mut reference_distance_m = 0.0_f64;
        for spec in &self.channels {
            if !spec.enabled {
                continue;
            }
            if spec.channel.is_lfe() && !self.policy.align_lfe_delay {
                continue;
            }
            let d = spec.position.distance_from_listener_m();
            if d > reference_distance_m {
                reference_distance_m = d;
            }
        }

        if reference_distance_m == 0.0 {
            for spec in &self.channels {
                if spec.enabled {
                    let d = spec.position.distance_from_listener_m();
                    if d > reference_distance_m {
                        reference_distance_m = d;
                    }
                }
            }
        }

        let mut entries = BTreeMap::new();
        let mut inverted_channels = BTreeSet::new();
        let mut out_of_tolerance_channels = BTreeSet::new();
        let mut disabled_channels = BTreeSet::new();
        let mut max_delay_samples_used = 0_u32;
        let mut max_abs_trim_db = 0.0_f64;
        let mut total_active_channels = 0_usize;

        for spec in &self.channels {
            let distance_m = spec.position.distance_from_listener_m();
            let arrival_time_ms = (distance_m / speed_of_sound_mps) * 1000.0;
            let target_spl_dbc = if spec.channel.is_lfe() {
                base_target_dbc + self.policy.lfe_band_offset_db
            } else {
                base_target_dbc
            };

            if !spec.enabled {
                disabled_channels.insert(spec.channel);
                entries.insert(
                    spec.channel,
                    ChannelCompensationEntry {
                        channel: spec.channel,
                        distance_m,
                        arrival_time_ms,
                        delay_ms: 0.0,
                        delay_samples: 0,
                        fractional_sample: 0.0,
                        residual_error_ms: 0.0,
                        target_spl_dbc,
                        measured_spl_dbc: spec.measured_spl_dbc,
                        trim_db: 0.0,
                        linear_gain: 1.0,
                        within_spl_tolerance: true,
                        polarity: spec.polarity,
                        enabled: false,
                    },
                );
                continue;
            }

            total_active_channels += 1;

            let (delay_ms, delay_samples, fractional_sample, residual_error_ms) =
                if spec.channel.is_lfe() && !self.policy.align_lfe_delay {
                    (0.0, 0_u32, 0.0, 0.0)
                } else {
                    let delta_d = (reference_distance_m - distance_m).max(0.0);
                    let delay_s = delta_d / speed_of_sound_mps;
                    let delay_ms = delay_s * 1000.0;
                    let exact_samples = delay_s * sample_rate;
                    let rounded_u64 = exact_samples.round() as u64;
                    if rounded_u64 > u64::from(self.environment.max_delay_samples) {
                        return Err(RoomDelayTrimError::DelayOverflow {
                            channel: spec.channel,
                            required_samples: rounded_u64,
                            max_samples: self.environment.max_delay_samples,
                        });
                    }
                    let delay_samples = rounded_u64 as u32;
                    let fractional_sample = exact_samples - f64::from(delay_samples);
                    let residual_error_ms = (fractional_sample / sample_rate) * 1000.0;
                    (
                        delay_ms,
                        delay_samples,
                        fractional_sample,
                        residual_error_ms,
                    )
                };

            if delay_samples > max_delay_samples_used {
                max_delay_samples_used = delay_samples;
            }

            let trim_db = target_spl_dbc - spec.measured_spl_dbc;
            if trim_db.abs() > self.environment.max_trim_db + 1e-9 {
                return Err(RoomDelayTrimError::TrimOutOfRange {
                    channel: spec.channel,
                    trim_db,
                    max_trim_db: self.environment.max_trim_db,
                });
            }
            if trim_db.abs() > max_abs_trim_db {
                max_abs_trim_db = trim_db.abs();
            }

            let linear_gain = 10.0_f64.powf(trim_db / 20.0);
            let within_spl_tolerance = trim_db.abs() <= self.policy.spl_tolerance_db + 1e-9;
            if !within_spl_tolerance {
                out_of_tolerance_channels.insert(spec.channel);
            }

            if spec.polarity.is_inverted() {
                inverted_channels.insert(spec.channel);
            }

            entries.insert(
                spec.channel,
                ChannelCompensationEntry {
                    channel: spec.channel,
                    distance_m,
                    arrival_time_ms,
                    delay_ms,
                    delay_samples,
                    fractional_sample,
                    residual_error_ms,
                    target_spl_dbc,
                    measured_spl_dbc: spec.measured_spl_dbc,
                    trim_db,
                    linear_gain,
                    within_spl_tolerance,
                    polarity: spec.polarity,
                    enabled: true,
                },
            );
        }

        if self.policy.require_normal_polarity && !inverted_channels.is_empty() {
            return Err(RoomDelayTrimError::PolarityInvertedForbidden {
                channels: inverted_channels,
            });
        }

        let mut mismatched_pairs = Vec::new();
        let mut seen_pairs = BTreeSet::new();
        for (&ch, entry) in &entries {
            if !entry.enabled {
                continue;
            }
            if let Some(partner) = ch.symmetric_partner() {
                let pair = if ch < partner {
                    (ch, partner)
                } else {
                    (partner, ch)
                };
                if !seen_pairs.insert(pair) {
                    continue;
                }
                if let Some(partner_entry) = entries.get(&partner)
                    && partner_entry.enabled
                    && entry.polarity != partner_entry.polarity
                {
                    mismatched_pairs.push(pair);
                }
            }
        }

        let polarity_report = PolarityCheckReport {
            inverted_channels: inverted_channels.clone(),
            mismatched_pairs,
        };

        let matrix = DelayTrimMatrixSpec {
            temperature_c: self.environment.temperature_c,
            sample_rate_hz: self.environment.sample_rate_hz,
            speed_of_sound_mps,
            reference_distance_m,
            base_target_dbc,
            lfe_band_offset_db: self.policy.lfe_band_offset_db,
            spl_tolerance_db: self.policy.spl_tolerance_db,
            max_delay_samples_used,
            max_abs_trim_db,
            total_active_channels,
            entries,
            inverted_channels,
            out_of_tolerance_channels,
            disabled_channels,
            polarity_report,
        };

        matrix.verify_invariants()?;
        Ok(matrix)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PolarityCheckReport {
    pub inverted_channels: BTreeSet<SpeakerChannelId>,
    pub mismatched_pairs: Vec<(SpeakerChannelId, SpeakerChannelId)>,
}

impl PolarityCheckReport {
    pub fn has_issues(&self) -> bool {
        !self.inverted_channels.is_empty() || !self.mismatched_pairs.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChannelCompensationEntry {
    pub channel: SpeakerChannelId,
    pub distance_m: f64,
    pub arrival_time_ms: f64,
    pub delay_ms: f64,
    pub delay_samples: u32,
    pub fractional_sample: f64,
    pub residual_error_ms: f64,
    pub target_spl_dbc: f64,
    pub measured_spl_dbc: f64,
    pub trim_db: f64,
    pub linear_gain: f64,
    pub within_spl_tolerance: bool,
    pub polarity: PolarityState,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DelayTrimMatrixSpec {
    pub temperature_c: f64,
    pub sample_rate_hz: u32,
    pub speed_of_sound_mps: f64,
    pub reference_distance_m: f64,
    pub base_target_dbc: f64,
    pub lfe_band_offset_db: f64,
    pub spl_tolerance_db: f64,
    pub max_delay_samples_used: u32,
    pub max_abs_trim_db: f64,
    pub total_active_channels: usize,
    pub entries: BTreeMap<SpeakerChannelId, ChannelCompensationEntry>,
    pub inverted_channels: BTreeSet<SpeakerChannelId>,
    pub out_of_tolerance_channels: BTreeSet<SpeakerChannelId>,
    pub disabled_channels: BTreeSet<SpeakerChannelId>,
    pub polarity_report: PolarityCheckReport,
}

impl DelayTrimMatrixSpec {
    pub fn entry(&self, channel: SpeakerChannelId) -> Option<&ChannelCompensationEntry> {
        self.entries.get(&channel)
    }

    pub fn active_channels(&self) -> Vec<SpeakerChannelId> {
        self.entries
            .iter()
            .filter_map(|(&ch, entry)| if entry.enabled { Some(ch) } else { None })
            .collect()
    }

    pub fn inverted_channels(&self) -> &BTreeSet<SpeakerChannelId> {
        &self.inverted_channels
    }

    pub fn out_of_tolerance_channels(&self) -> &BTreeSet<SpeakerChannelId> {
        &self.out_of_tolerance_channels
    }

    pub fn apply_gain_and_polarity(
        &self,
        channel: SpeakerChannelId,
        sample: f64,
    ) -> Result<f64, RoomDelayTrimError> {
        if !sample.is_finite() {
            return Err(RoomDelayTrimError::InvalidAudioSample(sample));
        }
        let entry = self
            .entries
            .get(&channel)
            .ok_or(RoomDelayTrimError::ChannelNotFound(channel))?;
        if !entry.enabled {
            return Err(RoomDelayTrimError::ChannelDisabled(channel));
        }
        Ok(sample * entry.linear_gain * entry.polarity.multiplier())
    }

    pub fn recalculate_for_temperature(
        &self,
        layout: &RoomLayoutSpec,
        new_temperature_c: f64,
    ) -> Result<Self, RoomDelayTrimError> {
        let mut updated = layout.clone();
        updated.environment.temperature_c = new_temperature_c;
        updated.build_matrix()
    }

    pub fn verify_invariants(&self) -> Result<(), RoomDelayTrimError> {
        let active = self.entries.values().filter(|entry| entry.enabled).count();
        if active != self.total_active_channels {
            return Err(RoomDelayTrimError::MatrixInvariantViolation(
                "启用声道计数与矩阵条目不一致".to_string(),
            ));
        }
        for (&ch, entry) in &self.entries {
            if ch != entry.channel {
                return Err(RoomDelayTrimError::MatrixInvariantViolation(
                    "矩阵键与条目声道标识不一致".to_string(),
                ));
            }
            if !entry.linear_gain.is_finite() || entry.linear_gain <= 0.0 {
                return Err(RoomDelayTrimError::MatrixInvariantViolation(
                    "线性增益必须为大于 0 的有限数".to_string(),
                ));
            }
            if !entry.delay_ms.is_finite() || entry.delay_ms < 0.0 {
                return Err(RoomDelayTrimError::MatrixInvariantViolation(
                    "延迟毫秒数必须为非负有限数".to_string(),
                ));
            }
        }
        Ok(())
    }

    pub fn summary_report(&self) -> String {
        format!(
            "环境温度 {:.1}℃，声速 {:.2} 米/秒，采样率 {} 赫兹，参考距离 {:.3} 米，启用声道 {}，最大延迟 {} 样本，最大微调 {:.2} dB，反相声道 {}，超容差声道 {}",
            self.temperature_c,
            self.speed_of_sound_mps,
            self.sample_rate_hz,
            self.reference_distance_m,
            self.total_active_channels,
            self.max_delay_samples_used,
            self.max_abs_trim_db,
            self.inverted_channels.len(),
            self.out_of_tolerance_channels.len(),
        )
    }
}

#[cfg(test)]
mod tests;
