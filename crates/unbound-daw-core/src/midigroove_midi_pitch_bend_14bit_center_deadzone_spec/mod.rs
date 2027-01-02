use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const PITCH_BEND_MIN: u16 = 0;
const PITCH_BEND_CENTER: u16 = 8192;
const PITCH_BEND_MAX: u16 = 16383;
const DATA_BYTE_MAX: u8 = 0x7F;
const MAX_DEADZONE_HALF_WIDTH: u16 = 4096;
const MAX_RANGE_SEMITONES: f64 = 96.0;
const MAX_MIDI_CHANNEL: u8 = 15;
const SEMITONES_PER_OCTAVE: f64 = 12.0;

#[derive(Debug, Clone, PartialEq)]
pub enum PitchBendError {
    RawOutOfRange(u16),
    DataByteOutOfRange { is_msb: bool, value: u8 },
    DeadzoneOutOfRange { deadzone: u16, limit: u16 },
    InvalidSemitoneRange { is_up: bool, semitones: f64 },
    InvalidSampleRate(f64),
    InvalidLinearRampSamples(u32),
    InvalidTimeConstantMs(f64),
    ChannelOutOfRange(u8),
    ChannelNotRegistered(u8),
}

impl fmt::Display for PitchBendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RawOutOfRange(value) => {
                write!(
                    f,
                    "14 位弯音轮原始值超出范围：{value}，有效范围为 {PITCH_BEND_MIN}..={PITCH_BEND_MAX}"
                )
            }
            Self::DataByteOutOfRange { is_msb, value } => {
                let label = if *is_msb { "高 7 位" } else { "低 7 位" };
                write!(
                    f,
                    "MIDI 弯音轮{label}数据字节非法：{value}，有效范围为 0..={DATA_BYTE_MAX}"
                )
            }
            Self::DeadzoneOutOfRange { deadzone, limit } => {
                write!(
                    f,
                    "弯音轮中心死区半宽超出上限：{deadzone}，允许最大值为 {limit}"
                )
            }
            Self::InvalidSemitoneRange { is_up, semitones } => {
                let direction = if *is_up { "上行" } else { "下行" };
                write!(
                    f,
                    "弯音轮{direction}音程配置非法：{semitones}，必须为有限数值且位于 (0, {MAX_RANGE_SEMITONES}] 半音区间"
                )
            }
            Self::InvalidSampleRate(sample_rate) => {
                write!(f, "采样率配置非法：{sample_rate}，必须为大于 0 的有限数值")
            }
            Self::InvalidLinearRampSamples(samples) => {
                write!(f, "线性平滑插值采样点数量非法：{samples}，必须大于 0")
            }
            Self::InvalidTimeConstantMs(ms) => {
                write!(f, "一阶平滑时间常数配置非法：{ms}，必须为大于 0 的有限数值")
            }
            Self::ChannelOutOfRange(channel) => {
                write!(
                    f,
                    "MIDI 通道编号超出范围：{channel}，有效范围为 0..={MAX_MIDI_CHANNEL}"
                )
            }
            Self::ChannelNotRegistered(channel) => {
                write!(f, "MIDI 通道 {channel} 尚未注册弯音轮状态")
            }
        }
    }
}

impl std::error::Error for PitchBendError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PitchBendRaw(u16);

impl PitchBendRaw {
    pub fn new(raw: u16) -> Result<Self, PitchBendError> {
        if raw > PITCH_BEND_MAX {
            return Err(PitchBendError::RawOutOfRange(raw));
        }
        Ok(Self(raw))
    }

    pub fn center() -> Self {
        Self(PITCH_BEND_CENTER)
    }

    pub fn minimum() -> Self {
        Self(PITCH_BEND_MIN)
    }

    pub fn maximum() -> Self {
        Self(PITCH_BEND_MAX)
    }

    pub fn from_bytes(lsb: u8, msb: u8) -> Result<Self, PitchBendError> {
        if lsb > DATA_BYTE_MAX {
            return Err(PitchBendError::DataByteOutOfRange {
                is_msb: false,
                value: lsb,
            });
        }
        if msb > DATA_BYTE_MAX {
            return Err(PitchBendError::DataByteOutOfRange {
                is_msb: true,
                value: msb,
            });
        }
        let combined = u16::from(lsb) | (u16::from(msb) << 7);
        Ok(Self(combined))
    }

    pub fn to_bytes(self) -> (u8, u8) {
        let lsb = (self.0 & u16::from(DATA_BYTE_MAX)) as u8;
        let msb = ((self.0 >> 7) & u16::from(DATA_BYTE_MAX)) as u8;
        (lsb, msb)
    }

    pub fn value(self) -> u16 {
        self.0
    }

    pub fn signed_offset(self) -> i32 {
        i32::from(self.0) - i32::from(PITCH_BEND_CENTER)
    }

    pub fn is_center(self) -> bool {
        self.0 == PITCH_BEND_CENTER
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SmoothingMode {
    Immediate,
    Linear { ramp_samples: u32 },
    OnePole { time_constant_ms: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PitchBendConfig {
    center_deadzone: u16,
    down_semitones: f64,
    up_semitones: f64,
    smoothing_mode: SmoothingMode,
    sample_rate_hz: f64,
}

impl PitchBendConfig {
    pub fn new(
        center_deadzone: u16,
        down_semitones: f64,
        up_semitones: f64,
        smoothing_mode: SmoothingMode,
        sample_rate_hz: f64,
    ) -> Result<Self, PitchBendError> {
        let config = Self {
            center_deadzone,
            down_semitones,
            up_semitones,
            smoothing_mode,
            sample_rate_hz,
        };
        config.validate()?;
        Ok(config)
    }

    pub fn standard_two_semitones(sample_rate_hz: f64) -> Result<Self, PitchBendError> {
        Self::new(0, 2.0, 2.0, SmoothingMode::Immediate, sample_rate_hz)
    }

    pub fn asymmetric_with_deadzone(
        center_deadzone: u16,
        down_semitones: f64,
        up_semitones: f64,
        smoothing_mode: SmoothingMode,
        sample_rate_hz: f64,
    ) -> Result<Self, PitchBendError> {
        Self::new(
            center_deadzone,
            down_semitones,
            up_semitones,
            smoothing_mode,
            sample_rate_hz,
        )
    }

    pub fn validate(&self) -> Result<(), PitchBendError> {
        if self.center_deadzone > MAX_DEADZONE_HALF_WIDTH {
            return Err(PitchBendError::DeadzoneOutOfRange {
                deadzone: self.center_deadzone,
                limit: MAX_DEADZONE_HALF_WIDTH,
            });
        }
        if !self.down_semitones.is_finite()
            || self.down_semitones <= 0.0
            || self.down_semitones > MAX_RANGE_SEMITONES
        {
            return Err(PitchBendError::InvalidSemitoneRange {
                is_up: false,
                semitones: self.down_semitones,
            });
        }
        if !self.up_semitones.is_finite()
            || self.up_semitones <= 0.0
            || self.up_semitones > MAX_RANGE_SEMITONES
        {
            return Err(PitchBendError::InvalidSemitoneRange {
                is_up: true,
                semitones: self.up_semitones,
            });
        }
        if !self.sample_rate_hz.is_finite() || self.sample_rate_hz <= 0.0 {
            return Err(PitchBendError::InvalidSampleRate(self.sample_rate_hz));
        }
        match self.smoothing_mode {
            SmoothingMode::Immediate => Ok(()),
            SmoothingMode::Linear { ramp_samples } => {
                if ramp_samples == 0 {
                    return Err(PitchBendError::InvalidLinearRampSamples(ramp_samples));
                }
                Ok(())
            }
            SmoothingMode::OnePole { time_constant_ms } => {
                if !time_constant_ms.is_finite() || time_constant_ms <= 0.0 {
                    return Err(PitchBendError::InvalidTimeConstantMs(time_constant_ms));
                }
                Ok(())
            }
        }
    }

    pub fn center_deadzone(&self) -> u16 {
        self.center_deadzone
    }

    pub fn down_semitones(&self) -> f64 {
        self.down_semitones
    }

    pub fn up_semitones(&self) -> f64 {
        self.up_semitones
    }

    pub fn smoothing_mode(&self) -> SmoothingMode {
        self.smoothing_mode
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn map_raw(&self, raw: PitchBendRaw) -> PitchBendMapping {
        let offset = raw.signed_offset();
        let deadzone = i32::from(self.center_deadzone);
        if offset.abs() <= deadzone {
            return PitchBendMapping {
                raw,
                signed_offset: offset,
                in_deadzone: true,
                normalized: 0.0,
                semitones: 0.0,
                frequency_ratio: 1.0,
            };
        }

        let (normalized, semitones) = if offset > deadzone {
            let positive_span = f64::from(i32::from(PITCH_BEND_MAX - PITCH_BEND_CENTER) - deadzone);
            let norm = (f64::from(offset - deadzone) / positive_span).clamp(0.0, 1.0);
            (norm, norm * self.up_semitones)
        } else {
            let negative_span = f64::from(i32::from(PITCH_BEND_CENTER - PITCH_BEND_MIN) - deadzone);
            let norm = (f64::from(offset + deadzone) / negative_span).clamp(-1.0, 0.0);
            (norm, norm * self.down_semitones)
        };

        PitchBendMapping {
            raw,
            signed_offset: offset,
            in_deadzone: false,
            normalized,
            semitones,
            frequency_ratio: semitones_to_ratio(semitones),
        }
    }
}

pub fn semitones_to_ratio(semitones: f64) -> f64 {
    2.0_f64.powf(semitones / SEMITONES_PER_OCTAVE)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PitchBendMapping {
    pub raw: PitchBendRaw,
    pub signed_offset: i32,
    pub in_deadzone: bool,
    pub normalized: f64,
    pub semitones: f64,
    pub frequency_ratio: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PitchBendChannelSnapshot {
    pub channel: u8,
    pub target_raw: PitchBendRaw,
    pub current_semitones: f64,
    pub target_semitones: f64,
    pub current_ratio: f64,
    pub in_deadzone: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PitchBendSmoother {
    config: PitchBendConfig,
    target_mapping: PitchBendMapping,
    current_semitones: f64,
    linear_start_semitones: f64,
    linear_step_index: u32,
    one_pole_alpha: f64,
}

impl PitchBendSmoother {
    pub fn new(config: PitchBendConfig) -> Result<Self, PitchBendError> {
        config.validate()?;
        let one_pole_alpha = match config.smoothing_mode {
            SmoothingMode::OnePole { time_constant_ms } => {
                let tau_seconds = time_constant_ms / 1000.0;
                1.0 - (-1.0 / (tau_seconds * config.sample_rate_hz)).exp()
            }
            SmoothingMode::Immediate | SmoothingMode::Linear { .. } => 1.0,
        };
        let initial = config.map_raw(PitchBendRaw::center());
        Ok(Self {
            config,
            target_mapping: initial,
            current_semitones: 0.0,
            linear_start_semitones: 0.0,
            linear_step_index: 0,
            one_pole_alpha,
        })
    }

    pub fn config(&self) -> &PitchBendConfig {
        &self.config
    }

    pub fn target_mapping(&self) -> PitchBendMapping {
        self.target_mapping
    }

    pub fn current_semitones(&self) -> f64 {
        self.current_semitones
    }

    pub fn target_semitones(&self) -> f64 {
        self.target_mapping.semitones
    }

    pub fn set_target_raw(&mut self, raw: PitchBendRaw) -> PitchBendMapping {
        let mapped = self.config.map_raw(raw);
        self.target_mapping = mapped;
        match self.config.smoothing_mode {
            SmoothingMode::Immediate => {
                self.current_semitones = mapped.semitones;
                self.linear_start_semitones = mapped.semitones;
                self.linear_step_index = 0;
            }
            SmoothingMode::Linear { .. } => {
                self.linear_start_semitones = self.current_semitones;
                self.linear_step_index = 0;
            }
            SmoothingMode::OnePole { .. } => {}
        }
        mapped
    }

    pub fn set_target_bytes(
        &mut self,
        lsb: u8,
        msb: u8,
    ) -> Result<PitchBendMapping, PitchBendError> {
        let raw = PitchBendRaw::from_bytes(lsb, msb)?;
        Ok(self.set_target_raw(raw))
    }

    pub fn next_sample(&mut self) -> f64 {
        let target = self.target_mapping.semitones;
        match self.config.smoothing_mode {
            SmoothingMode::Immediate => {
                self.current_semitones = target;
            }
            SmoothingMode::Linear { ramp_samples } => {
                if self.linear_step_index < ramp_samples {
                    self.linear_step_index += 1;
                    let progress = f64::from(self.linear_step_index) / f64::from(ramp_samples);
                    self.current_semitones = self.linear_start_semitones
                        + (target - self.linear_start_semitones) * progress;
                } else {
                    self.current_semitones = target;
                }
            }
            SmoothingMode::OnePole { .. } => {
                self.current_semitones += (target - self.current_semitones) * self.one_pole_alpha;
            }
        }
        self.current_semitones
    }

    pub fn next_ratio(&mut self) -> f64 {
        semitones_to_ratio(self.next_sample())
    }

    pub fn fill_block(&mut self, out_semitones: &mut [f64]) {
        for slot in out_semitones.iter_mut() {
            *slot = self.next_sample();
        }
    }

    pub fn snap_to_target(&mut self) {
        self.current_semitones = self.target_mapping.semitones;
        self.linear_start_semitones = self.target_mapping.semitones;
        if let SmoothingMode::Linear { ramp_samples } = self.config.smoothing_mode {
            self.linear_step_index = ramp_samples;
        } else {
            self.linear_step_index = 0;
        }
    }

    pub fn reset(&mut self) {
        let center = self.config.map_raw(PitchBendRaw::center());
        self.target_mapping = center;
        self.current_semitones = 0.0;
        self.linear_start_semitones = 0.0;
        self.linear_step_index = 0;
    }

    pub fn is_settled(&self, epsilon: f64) -> bool {
        if !epsilon.is_finite() || epsilon < 0.0 {
            return false;
        }
        (self.target_mapping.semitones - self.current_semitones).abs() <= epsilon
    }
}

#[derive(Debug, Clone, Default)]
pub struct PitchBendBank {
    channels: BTreeMap<u8, PitchBendSmoother>,
}

impl PitchBendBank {
    pub fn new() -> Self {
        Self {
            channels: BTreeMap::new(),
        }
    }

    pub fn register_channel(
        &mut self,
        channel: u8,
        config: PitchBendConfig,
    ) -> Result<(), PitchBendError> {
        if channel > MAX_MIDI_CHANNEL {
            return Err(PitchBendError::ChannelOutOfRange(channel));
        }
        let smoother = PitchBendSmoother::new(config)?;
        self.channels.insert(channel, smoother);
        Ok(())
    }

    pub fn apply_message(
        &mut self,
        channel: u8,
        lsb: u8,
        msb: u8,
    ) -> Result<PitchBendMapping, PitchBendError> {
        if channel > MAX_MIDI_CHANNEL {
            return Err(PitchBendError::ChannelOutOfRange(channel));
        }
        let smoother = self
            .channels
            .get_mut(&channel)
            .ok_or(PitchBendError::ChannelNotRegistered(channel))?;
        smoother.set_target_bytes(lsb, msb)
    }

    pub fn advance_channel(&mut self, channel: u8, frames: usize) -> Result<f64, PitchBendError> {
        if channel > MAX_MIDI_CHANNEL {
            return Err(PitchBendError::ChannelOutOfRange(channel));
        }
        let smoother = self
            .channels
            .get_mut(&channel)
            .ok_or(PitchBendError::ChannelNotRegistered(channel))?;
        let mut last = smoother.current_semitones();
        for _ in 0..frames {
            last = smoother.next_sample();
        }
        Ok(last)
    }

    pub fn active_channels(&self) -> BTreeSet<u8> {
        self.channels.keys().copied().collect()
    }

    pub fn snapshot_all(&self) -> BTreeMap<u8, PitchBendChannelSnapshot> {
        let mut snapshots = BTreeMap::new();
        for (&channel, smoother) in &self.channels {
            let mapping = smoother.target_mapping();
            snapshots.insert(
                channel,
                PitchBendChannelSnapshot {
                    channel,
                    target_raw: mapping.raw,
                    current_semitones: smoother.current_semitones(),
                    target_semitones: mapping.semitones,
                    current_ratio: semitones_to_ratio(smoother.current_semitones()),
                    in_deadzone: mapping.in_deadzone,
                },
            );
        }
        snapshots
    }

    pub fn reset_all(&mut self) {
        for smoother in self.channels.values_mut() {
            smoother.reset();
        }
    }
}

#[cfg(test)]
mod tests;
