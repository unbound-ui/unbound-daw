use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};

#[cfg(test)]
mod tests;

const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MIN_UI_REFRESH_HZ: u32 = 15;
const MAX_UI_REFRESH_HZ: u32 = 480;
const MAX_CHANNELS: usize = 64;
const MIN_RING_CAPACITY: usize = 2;
const MAX_RING_CAPACITY: usize = 16_384;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MeterSpecError {
    NonFiniteValue { field: &'static str },
    InvalidSampleRate { hz: u32 },
    InvalidFrameRate { hz: u32 },
    InvalidDuration { field: &'static str, detail: String },
    InvalidThreshold { field: &'static str, detail: String },
    InvalidChannelCount { channels: usize },
    ChannelCountMismatch { configured: usize, actual: usize },
    InvalidCapacity { capacity: usize },
    InvalidBlockLength { detail: String },
    EmptyWindow,
    BufferOverflow { dropped_blocks: u64 },
}

impl fmt::Display for MeterSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteValue { field } => {
                write!(f, "字段 `{field}` 包含非有限数值（NaN 或无穷大）")
            }
            Self::InvalidSampleRate { hz } => {
                write!(
                    f,
                    "采样率 `{hz}` Hz 无效，必须大于 0 且不超过 {MAX_SAMPLE_RATE_HZ} Hz"
                )
            }
            Self::InvalidFrameRate { hz } => {
                write!(
                    f,
                    "UI 刷新率 `{hz}` Hz 无效，必须处于 {MIN_UI_REFRESH_HZ} Hz 至 {MAX_UI_REFRESH_HZ} Hz 之间"
                )
            }
            Self::InvalidDuration { field, detail } => {
                write!(f, "时长参数 `{field}` 无效：{detail}")
            }
            Self::InvalidThreshold { field, detail } => {
                write!(f, "阈值参数 `{field}` 无效：{detail}")
            }
            Self::InvalidChannelCount { channels } => {
                write!(
                    f,
                    "声道数 `{channels}` 无效，必须处于 1 至 {MAX_CHANNELS} 之间"
                )
            }
            Self::ChannelCountMismatch { configured, actual } => {
                write!(
                    f,
                    "输入声道数 `{actual}` 与配置声道数 `{configured}` 不一致"
                )
            }
            Self::InvalidCapacity { capacity } => {
                write!(
                    f,
                    "无锁环形队列容量 `{capacity}` 无效，必须为 {MIN_RING_CAPACITY} 至 {MAX_RING_CAPACITY} 之间的 2 的整数次幂"
                )
            }
            Self::InvalidBlockLength { detail } => {
                write!(f, "音频采样块长度无效：{detail}")
            }
            Self::EmptyWindow => {
                write!(f, "降采样聚合窗口为空，无法生成合并后的电平帧")
            }
            Self::BufferOverflow { dropped_blocks } => {
                write!(
                    f,
                    "无锁推送环形队列已满，累计丢弃 `{dropped_blocks}` 个音频采样块"
                )
            }
        }
    }
}

impl Error for MeterSpecError {}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MeterStandard {
    Iec60268Type1,
    Iec60268Type2a,
    Iec60268Type2b,
    VuIec6026817,
    KSystemK12,
    KSystemK14,
    KSystemK20,
    DigitalSamplePeak,
    ItuBs1770TruePeak,
}

impl MeterStandard {
    pub fn all() -> BTreeSet<Self> {
        let mut set = BTreeSet::new();
        set.insert(Self::Iec60268Type1);
        set.insert(Self::Iec60268Type2a);
        set.insert(Self::Iec60268Type2b);
        set.insert(Self::VuIec6026817);
        set.insert(Self::KSystemK12);
        set.insert(Self::KSystemK14);
        set.insert(Self::KSystemK20);
        set.insert(Self::DigitalSamplePeak);
        set.insert(Self::ItuBs1770TruePeak);
        set
    }

    pub fn uses_rms_primary(&self) -> bool {
        matches!(
            self,
            Self::VuIec6026817 | Self::KSystemK12 | Self::KSystemK14 | Self::KSystemK20
        )
    }

    pub fn uses_true_peak_primary(&self) -> bool {
        matches!(self, Self::ItuBs1770TruePeak)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReleaseLaw {
    LinearDbPerSecond,
    ExponentialTimeConstant,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BallisticsProfile {
    pub standard: MeterStandard,
    pub attack_ms: f64,
    pub release_db_per_sec: f64,
    pub release_tau_ms: f64,
    pub release_law: ReleaseLaw,
    pub reference_dbfs: f64,
    pub floor_dbfs: f64,
    pub ceiling_dbfs: f64,
    pub integration_window_ms: f64,
}

impl BallisticsProfile {
    pub fn for_standard(standard: MeterStandard) -> Self {
        match standard {
            MeterStandard::Iec60268Type1 => Self {
                standard,
                attack_ms: 5.0,
                release_db_per_sec: 20.0 / 1.7,
                release_tau_ms: 1700.0,
                release_law: ReleaseLaw::LinearDbPerSecond,
                reference_dbfs: -9.0,
                floor_dbfs: -60.0,
                ceiling_dbfs: 6.0,
                integration_window_ms: 5.0,
            },
            MeterStandard::Iec60268Type2a => Self {
                standard,
                attack_ms: 10.0,
                release_db_per_sec: 24.0 / 2.8,
                release_tau_ms: 2800.0,
                release_law: ReleaseLaw::LinearDbPerSecond,
                reference_dbfs: -18.0,
                floor_dbfs: -60.0,
                ceiling_dbfs: 6.0,
                integration_window_ms: 10.0,
            },
            MeterStandard::Iec60268Type2b => Self {
                standard,
                attack_ms: 10.0,
                release_db_per_sec: 24.0 / 2.8,
                release_tau_ms: 2800.0,
                release_law: ReleaseLaw::LinearDbPerSecond,
                reference_dbfs: -18.0,
                floor_dbfs: -60.0,
                ceiling_dbfs: 6.0,
                integration_window_ms: 10.0,
            },
            MeterStandard::VuIec6026817 => Self {
                standard,
                attack_ms: 300.0,
                release_db_per_sec: 12.0,
                release_tau_ms: 300.0,
                release_law: ReleaseLaw::ExponentialTimeConstant,
                reference_dbfs: -18.0,
                floor_dbfs: -48.0,
                ceiling_dbfs: 3.0,
                integration_window_ms: 300.0,
            },
            MeterStandard::KSystemK12 => Self {
                standard,
                attack_ms: 600.0,
                release_db_per_sec: 20.0,
                release_tau_ms: 600.0,
                release_law: ReleaseLaw::ExponentialTimeConstant,
                reference_dbfs: -12.0,
                floor_dbfs: -72.0,
                ceiling_dbfs: 3.0,
                integration_window_ms: 600.0,
            },
            MeterStandard::KSystemK14 => Self {
                standard,
                attack_ms: 600.0,
                release_db_per_sec: 20.0,
                release_tau_ms: 600.0,
                release_law: ReleaseLaw::ExponentialTimeConstant,
                reference_dbfs: -14.0,
                floor_dbfs: -72.0,
                ceiling_dbfs: 3.0,
                integration_window_ms: 600.0,
            },
            MeterStandard::KSystemK20 => Self {
                standard,
                attack_ms: 600.0,
                release_db_per_sec: 20.0,
                release_tau_ms: 600.0,
                release_law: ReleaseLaw::ExponentialTimeConstant,
                reference_dbfs: -20.0,
                floor_dbfs: -84.0,
                ceiling_dbfs: 3.0,
                integration_window_ms: 600.0,
            },
            MeterStandard::DigitalSamplePeak => Self {
                standard,
                attack_ms: 0.0,
                release_db_per_sec: 24.0,
                release_tau_ms: 500.0,
                release_law: ReleaseLaw::LinearDbPerSecond,
                reference_dbfs: 0.0,
                floor_dbfs: -96.0,
                ceiling_dbfs: 6.0,
                integration_window_ms: 300.0,
            },
            MeterStandard::ItuBs1770TruePeak => Self {
                standard,
                attack_ms: 0.0,
                release_db_per_sec: 20.0,
                release_tau_ms: 500.0,
                release_law: ReleaseLaw::LinearDbPerSecond,
                reference_dbfs: 0.0,
                floor_dbfs: -96.0,
                ceiling_dbfs: 6.0,
                integration_window_ms: 400.0,
            },
        }
    }

    pub fn all_standard_profiles() -> BTreeMap<MeterStandard, Self> {
        let mut profiles = BTreeMap::new();
        for standard in MeterStandard::all() {
            profiles.insert(standard, Self::for_standard(standard));
        }
        profiles
    }

    pub fn validate(&self) -> Result<(), MeterSpecError> {
        ensure_finite("attack_ms", self.attack_ms)?;
        ensure_finite("release_db_per_sec", self.release_db_per_sec)?;
        ensure_finite("release_tau_ms", self.release_tau_ms)?;
        ensure_finite("reference_dbfs", self.reference_dbfs)?;
        ensure_finite("floor_dbfs", self.floor_dbfs)?;
        ensure_finite("ceiling_dbfs", self.ceiling_dbfs)?;
        ensure_finite("integration_window_ms", self.integration_window_ms)?;

        if self.attack_ms < 0.0 {
            return Err(MeterSpecError::InvalidDuration {
                field: "attack_ms",
                detail: String::from("上升时间不能为负数"),
            });
        }
        if self.release_db_per_sec <= 0.0 {
            return Err(MeterSpecError::InvalidThreshold {
                field: "release_db_per_sec",
                detail: String::from("回落速率必须大于 0 dB/s"),
            });
        }
        if self.release_tau_ms <= 0.0 {
            return Err(MeterSpecError::InvalidDuration {
                field: "release_tau_ms",
                detail: String::from("指数回落时间常数必须大于 0 ms"),
            });
        }
        if self.integration_window_ms < 0.0 {
            return Err(MeterSpecError::InvalidDuration {
                field: "integration_window_ms",
                detail: String::from("积分窗口时长不能为负数"),
            });
        }
        if self.floor_dbfs >= self.ceiling_dbfs {
            return Err(MeterSpecError::InvalidThreshold {
                field: "floor_dbfs",
                detail: String::from("表底电平必须严格低于表顶电平"),
            });
        }
        Ok(())
    }

    pub fn attack_coeff(&self, dt_sec: f64) -> Result<f64, MeterSpecError> {
        ensure_positive_dt("dt_sec", dt_sec)?;
        if self.attack_ms <= 0.0 {
            return Ok(1.0);
        }
        let tau_sec = self.attack_ms * 1.0e-3;
        Ok(1.0 - (-dt_sec / tau_sec).exp())
    }

    pub fn release_coeff(&self, dt_sec: f64) -> Result<f64, MeterSpecError> {
        ensure_positive_dt("dt_sec", dt_sec)?;
        let tau_sec = self.release_tau_ms * 1.0e-3;
        Ok(1.0 - (-dt_sec / tau_sec).exp())
    }

    pub fn to_calibrated_db(&self, dbfs: f64) -> Result<f64, MeterSpecError> {
        ensure_finite("dbfs", dbfs)?;
        Ok(dbfs - self.reference_dbfs)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PeakHoldConfig {
    pub hold_ms: f64,
    pub infinite_hold: bool,
    pub decay_db_per_sec: f64,
    pub floor_dbfs: f64,
}

impl PeakHoldConfig {
    pub fn default_broadcast() -> Self {
        Self {
            hold_ms: 1500.0,
            infinite_hold: false,
            decay_db_per_sec: 18.0,
            floor_dbfs: -60.0,
        }
    }

    pub fn default_mastering() -> Self {
        Self {
            hold_ms: 2500.0,
            infinite_hold: false,
            decay_db_per_sec: 12.0,
            floor_dbfs: -96.0,
        }
    }

    pub fn validate(&self) -> Result<(), MeterSpecError> {
        ensure_finite("hold_ms", self.hold_ms)?;
        ensure_finite("decay_db_per_sec", self.decay_db_per_sec)?;
        ensure_finite("floor_dbfs", self.floor_dbfs)?;
        if self.hold_ms < 0.0 {
            return Err(MeterSpecError::InvalidDuration {
                field: "hold_ms",
                detail: String::from("峰值保持时长不能为负数"),
            });
        }
        if self.decay_db_per_sec <= 0.0 {
            return Err(MeterSpecError::InvalidThreshold {
                field: "decay_db_per_sec",
                detail: String::from("峰值保持衰减速率必须大于 0 dB/s"),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClipLatchConfig {
    pub threshold_dbfs: f64,
    pub consecutive_samples_required: u32,
    pub auto_reset_ms: Option<f64>,
}

impl ClipLatchConfig {
    pub fn default_digital() -> Self {
        Self {
            threshold_dbfs: -0.1,
            consecutive_samples_required: 3,
            auto_reset_ms: None,
        }
    }

    pub fn default_true_peak() -> Self {
        Self {
            threshold_dbfs: -1.0,
            consecutive_samples_required: 1,
            auto_reset_ms: None,
        }
    }

    pub fn validate(&self) -> Result<(), MeterSpecError> {
        ensure_finite("threshold_dbfs", self.threshold_dbfs)?;
        if self.consecutive_samples_required == 0 {
            return Err(MeterSpecError::InvalidThreshold {
                field: "consecutive_samples_required",
                detail: String::from("触发削波锁存所需的连续采样点数必须至少为 1"),
            });
        }
        if let Some(auto_reset_ms) = self.auto_reset_ms {
            ensure_finite("auto_reset_ms", auto_reset_ms)?;
            if auto_reset_ms <= 0.0 {
                return Err(MeterSpecError::InvalidDuration {
                    field: "auto_reset_ms",
                    detail: String::from("削波自动复位时长必须大于 0 ms"),
                });
            }
        }
        Ok(())
    }

    pub fn threshold_linear(&self) -> Result<f64, MeterSpecError> {
        dbfs_to_linear(self.threshold_dbfs)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum UiRefreshRate {
    Hz60,
    Hz120,
    Custom(u32),
}

impl UiRefreshRate {
    pub fn hz(&self) -> Result<u32, MeterSpecError> {
        let value = match *self {
            Self::Hz60 => 60,
            Self::Hz120 => 120,
            Self::Custom(hz) => hz,
        };
        if !(MIN_UI_REFRESH_HZ..=MAX_UI_REFRESH_HZ).contains(&value) {
            return Err(MeterSpecError::InvalidFrameRate { hz: value });
        }
        Ok(value)
    }

    pub fn frame_interval_sec(&self) -> Result<f64, MeterSpecError> {
        let hz = self.hz()?;
        Ok(1.0 / (hz as f64))
    }

    pub fn frame_interval_ms(&self) -> Result<f64, MeterSpecError> {
        Ok(self.frame_interval_sec()? * 1000.0)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DecimationPolicy {
    pub audio_sample_rate_hz: u32,
    pub audio_block_frames: usize,
    pub ui_refresh_rate: UiRefreshRate,
    pub channel_count: usize,
    pub ring_capacity: usize,
    pub enable_true_peak_4x: bool,
}

impl DecimationPolicy {
    pub fn new(
        audio_sample_rate_hz: u32,
        audio_block_frames: usize,
        ui_refresh_rate: UiRefreshRate,
        channel_count: usize,
        ring_capacity: usize,
        enable_true_peak_4x: bool,
    ) -> Result<Self, MeterSpecError> {
        let policy = Self {
            audio_sample_rate_hz,
            audio_block_frames,
            ui_refresh_rate,
            channel_count,
            ring_capacity,
            enable_true_peak_4x,
        };
        policy.validate()?;
        Ok(policy)
    }

    pub fn validate(&self) -> Result<(), MeterSpecError> {
        if self.audio_sample_rate_hz == 0 || self.audio_sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(MeterSpecError::InvalidSampleRate {
                hz: self.audio_sample_rate_hz,
            });
        }
        if self.audio_block_frames == 0 {
            return Err(MeterSpecError::InvalidBlockLength {
                detail: String::from("音频回调块帧数必须大于 0"),
            });
        }
        let _ = self.ui_refresh_rate.hz()?;
        if self.channel_count == 0 || self.channel_count > MAX_CHANNELS {
            return Err(MeterSpecError::InvalidChannelCount {
                channels: self.channel_count,
            });
        }
        if self.ring_capacity < MIN_RING_CAPACITY
            || self.ring_capacity > MAX_RING_CAPACITY
            || !self.ring_capacity.is_power_of_two()
        {
            return Err(MeterSpecError::InvalidCapacity {
                capacity: self.ring_capacity,
            });
        }
        Ok(())
    }

    pub fn audio_callbacks_per_ui_frame(&self) -> Result<f64, MeterSpecError> {
        let ui_hz = self.ui_refresh_rate.hz()? as f64;
        let callbacks_per_sec =
            (self.audio_sample_rate_hz as f64) / (self.audio_block_frames as f64);
        Ok(callbacks_per_sec / ui_hz)
    }

    pub fn recommended_ring_capacity(&self) -> Result<usize, MeterSpecError> {
        let blocks_per_frame = self.audio_callbacks_per_ui_frame()?;
        let min_slots = (blocks_per_frame * 4.0).ceil() as usize;
        let clamped = min_slots.clamp(16, MAX_RING_CAPACITY);
        Ok(clamped.next_power_of_two().min(MAX_RING_CAPACITY))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AudioBlockChannelStat {
    pub max_peak_linear: f64,
    pub true_peak_linear: f64,
    pub sum_squares: f64,
    pub sample_count: u64,
    pub clipped_sample_count: u32,
    pub max_consecutive_clips: u32,
    pub leading_clips: u32,
    pub trailing_clips: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AudioBlockTelemetry {
    pub sequence: u64,
    pub sample_rate_hz: u32,
    pub frame_count: u64,
    pub channels: Vec<AudioBlockChannelStat>,
}

impl AudioBlockTelemetry {
    pub fn from_planar_block(
        sequence: u64,
        sample_rate_hz: u32,
        clip_threshold_linear: f64,
        enable_true_peak_4x: bool,
        planar_channels: &[&[f64]],
    ) -> Result<Self, MeterSpecError> {
        if sample_rate_hz == 0 || sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(MeterSpecError::InvalidSampleRate { hz: sample_rate_hz });
        }
        ensure_finite("clip_threshold_linear", clip_threshold_linear)?;
        if clip_threshold_linear <= 0.0 {
            return Err(MeterSpecError::InvalidThreshold {
                field: "clip_threshold_linear",
                detail: String::from("线性削波阈值必须大于 0"),
            });
        }
        if planar_channels.is_empty() || planar_channels.len() > MAX_CHANNELS {
            return Err(MeterSpecError::InvalidChannelCount {
                channels: planar_channels.len(),
            });
        }
        let frame_len = planar_channels[0].len();
        if frame_len == 0 {
            return Err(MeterSpecError::InvalidBlockLength {
                detail: String::from("平面音频块不能为空"),
            });
        }
        let mut stats = Vec::with_capacity(planar_channels.len());
        for channel in planar_channels {
            if channel.len() != frame_len {
                return Err(MeterSpecError::InvalidBlockLength {
                    detail: String::from("多声道平面音频块长度不一致"),
                });
            }
            stats.push(analyze_channel_samples(
                channel,
                clip_threshold_linear,
                enable_true_peak_4x,
            )?);
        }
        Ok(Self {
            sequence,
            sample_rate_hz,
            frame_count: frame_len as u64,
            channels: stats,
        })
    }

    pub fn from_interleaved_block(
        sequence: u64,
        sample_rate_hz: u32,
        channel_count: usize,
        clip_threshold_linear: f64,
        enable_true_peak_4x: bool,
        interleaved: &[f64],
    ) -> Result<Self, MeterSpecError> {
        if channel_count == 0 || channel_count > MAX_CHANNELS {
            return Err(MeterSpecError::InvalidChannelCount {
                channels: channel_count,
            });
        }
        if interleaved.is_empty() || !interleaved.len().is_multiple_of(channel_count) {
            return Err(MeterSpecError::InvalidBlockLength {
                detail: String::from("交错音频块长度必须为正数且能被声道数整除"),
            });
        }
        let frames = interleaved.len() / channel_count;
        let mut deinterleaved = vec![Vec::with_capacity(frames); channel_count];
        for frame in interleaved.chunks_exact(channel_count) {
            for (ch, sample) in frame.iter().enumerate() {
                deinterleaved[ch].push(*sample);
            }
        }
        let refs: Vec<&[f64]> = deinterleaved.iter().map(Vec::as_slice).collect();
        Self::from_planar_block(
            sequence,
            sample_rate_hz,
            clip_threshold_linear,
            enable_true_peak_4x,
            &refs,
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DecimatedChannelStat {
    pub max_peak_linear: f64,
    pub true_peak_linear: f64,
    pub rms_linear: f64,
    pub sum_squares: f64,
    pub total_samples: u64,
    pub clipped_sample_count: u32,
    pub max_consecutive_clips: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DecimatedMeterFrame {
    pub first_sequence: u64,
    pub last_sequence: u64,
    pub merged_blocks: usize,
    pub dropped_blocks_before_frame: u64,
    pub window_duration_sec: f64,
    pub channels: Vec<DecimatedChannelStat>,
}

struct AtomicChannelSlot {
    max_peak_bits: AtomicU64,
    true_peak_bits: AtomicU64,
    sum_squares_bits: AtomicU64,
    sample_count: AtomicU64,
    clipped_sample_count: AtomicU32,
    max_consecutive_clips: AtomicU32,
    leading_clips: AtomicU32,
    trailing_clips: AtomicU32,
}

impl AtomicChannelSlot {
    fn new() -> Self {
        Self {
            max_peak_bits: AtomicU64::new(0),
            true_peak_bits: AtomicU64::new(0),
            sum_squares_bits: AtomicU64::new(0),
            sample_count: AtomicU64::new(0),
            clipped_sample_count: AtomicU32::new(0),
            max_consecutive_clips: AtomicU32::new(0),
            leading_clips: AtomicU32::new(0),
            trailing_clips: AtomicU32::new(0),
        }
    }

    fn store(&self, stat: &AudioBlockChannelStat) {
        self.max_peak_bits
            .store(stat.max_peak_linear.to_bits(), Ordering::Relaxed);
        self.true_peak_bits
            .store(stat.true_peak_linear.to_bits(), Ordering::Relaxed);
        self.sum_squares_bits
            .store(stat.sum_squares.to_bits(), Ordering::Relaxed);
        self.sample_count
            .store(stat.sample_count, Ordering::Relaxed);
        self.clipped_sample_count
            .store(stat.clipped_sample_count, Ordering::Relaxed);
        self.max_consecutive_clips
            .store(stat.max_consecutive_clips, Ordering::Relaxed);
        self.leading_clips
            .store(stat.leading_clips, Ordering::Relaxed);
        self.trailing_clips
            .store(stat.trailing_clips, Ordering::Relaxed);
    }

    fn load(&self) -> AudioBlockChannelStat {
        AudioBlockChannelStat {
            max_peak_linear: f64::from_bits(self.max_peak_bits.load(Ordering::Relaxed)),
            true_peak_linear: f64::from_bits(self.true_peak_bits.load(Ordering::Relaxed)),
            sum_squares: f64::from_bits(self.sum_squares_bits.load(Ordering::Relaxed)),
            sample_count: self.sample_count.load(Ordering::Relaxed),
            clipped_sample_count: self.clipped_sample_count.load(Ordering::Relaxed),
            max_consecutive_clips: self.max_consecutive_clips.load(Ordering::Relaxed),
            leading_clips: self.leading_clips.load(Ordering::Relaxed),
            trailing_clips: self.trailing_clips.load(Ordering::Relaxed),
        }
    }
}

struct AtomicBlockSlot {
    sequence: AtomicU64,
    sample_rate_hz: AtomicU32,
    frame_count: AtomicU64,
    channels: Vec<AtomicChannelSlot>,
}

impl AtomicBlockSlot {
    fn new(channel_count: usize) -> Self {
        let mut channels = Vec::with_capacity(channel_count);
        for _ in 0..channel_count {
            channels.push(AtomicChannelSlot::new());
        }
        Self {
            sequence: AtomicU64::new(0),
            sample_rate_hz: AtomicU32::new(0),
            frame_count: AtomicU64::new(0),
            channels,
        }
    }

    fn store(&self, block: &AudioBlockTelemetry) {
        self.sequence.store(block.sequence, Ordering::Relaxed);
        self.sample_rate_hz
            .store(block.sample_rate_hz, Ordering::Relaxed);
        self.frame_count.store(block.frame_count, Ordering::Relaxed);
        for (slot, stat) in self.channels.iter().zip(block.channels.iter()) {
            slot.store(stat);
        }
    }

    fn load(&self) -> AudioBlockTelemetry {
        let channels = self.channels.iter().map(AtomicChannelSlot::load).collect();
        AudioBlockTelemetry {
            sequence: self.sequence.load(Ordering::Relaxed),
            sample_rate_hz: self.sample_rate_hz.load(Ordering::Relaxed),
            frame_count: self.frame_count.load(Ordering::Relaxed),
            channels,
        }
    }
}

pub struct LockFreeMeterDecimationQueue {
    slots: Vec<AtomicBlockSlot>,
    mask: usize,
    channel_count: usize,
    write_index: AtomicUsize,
    read_index: AtomicUsize,
    dropped_blocks: AtomicU64,
    reported_dropped_blocks: AtomicU64,
}

impl LockFreeMeterDecimationQueue {
    pub fn new(capacity: usize, channel_count: usize) -> Result<Self, MeterSpecError> {
        if capacity < MIN_RING_CAPACITY
            || capacity > MAX_RING_CAPACITY
            || !capacity.is_power_of_two()
        {
            return Err(MeterSpecError::InvalidCapacity { capacity });
        }
        if channel_count == 0 || channel_count > MAX_CHANNELS {
            return Err(MeterSpecError::InvalidChannelCount {
                channels: channel_count,
            });
        }
        let mut slots = Vec::with_capacity(capacity);
        for _ in 0..capacity {
            slots.push(AtomicBlockSlot::new(channel_count));
        }
        Ok(Self {
            slots,
            mask: capacity - 1,
            channel_count,
            write_index: AtomicUsize::new(0),
            read_index: AtomicUsize::new(0),
            dropped_blocks: AtomicU64::new(0),
            reported_dropped_blocks: AtomicU64::new(0),
        })
    }

    pub fn capacity(&self) -> usize {
        self.slots.len()
    }

    pub fn channel_count(&self) -> usize {
        self.channel_count
    }

    pub fn pending_blocks(&self) -> usize {
        let write = self.write_index.load(Ordering::Acquire);
        let read = self.read_index.load(Ordering::Acquire);
        write.wrapping_sub(read)
    }

    pub fn total_dropped_blocks(&self) -> u64 {
        self.dropped_blocks.load(Ordering::Acquire)
    }

    pub fn try_push_block(&self, block: &AudioBlockTelemetry) -> Result<bool, MeterSpecError> {
        if block.channels.len() != self.channel_count {
            return Err(MeterSpecError::ChannelCountMismatch {
                configured: self.channel_count,
                actual: block.channels.len(),
            });
        }
        if block.sample_rate_hz == 0 || block.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(MeterSpecError::InvalidSampleRate {
                hz: block.sample_rate_hz,
            });
        }
        if block.frame_count == 0 {
            return Err(MeterSpecError::InvalidBlockLength {
                detail: String::from("推送的音频采样块帧数不能为 0"),
            });
        }

        let write = self.write_index.load(Ordering::Relaxed);
        let read = self.read_index.load(Ordering::Acquire);
        if write.wrapping_sub(read) >= self.slots.len() {
            self.dropped_blocks.fetch_add(1, Ordering::Release);
            return Ok(false);
        }
        self.slots[write & self.mask].store(block);
        self.write_index
            .store(write.wrapping_add(1), Ordering::Release);
        Ok(true)
    }

    pub fn push_block_strict(&self, block: &AudioBlockTelemetry) -> Result<(), MeterSpecError> {
        if self.try_push_block(block)? {
            Ok(())
        } else {
            Err(MeterSpecError::BufferOverflow {
                dropped_blocks: self.total_dropped_blocks(),
            })
        }
    }

    pub fn drain_and_decimate(&self) -> Result<Option<DecimatedMeterFrame>, MeterSpecError> {
        let read = self.read_index.load(Ordering::Relaxed);
        let write = self.write_index.load(Ordering::Acquire);
        let available = write.wrapping_sub(read);
        if available == 0 {
            return Ok(None);
        }

        let mut blocks = Vec::with_capacity(available);
        for offset in 0..available {
            let slot_idx = read.wrapping_add(offset) & self.mask;
            blocks.push(self.slots[slot_idx].load());
        }
        self.read_index.store(write, Ordering::Release);

        let total_dropped = self.dropped_blocks.load(Ordering::Acquire);
        let prev_reported = self
            .reported_dropped_blocks
            .swap(total_dropped, Ordering::AcqRel);
        let dropped_delta = total_dropped.saturating_sub(prev_reported);

        let frame = coalesce_blocks(&blocks, dropped_delta)?;
        Ok(Some(frame))
    }
}

pub fn coalesce_blocks(
    blocks: &[AudioBlockTelemetry],
    dropped_blocks_before_frame: u64,
) -> Result<DecimatedMeterFrame, MeterSpecError> {
    if blocks.is_empty() {
        return Err(MeterSpecError::EmptyWindow);
    }
    let channel_count = blocks[0].channels.len();
    if channel_count == 0 || channel_count > MAX_CHANNELS {
        return Err(MeterSpecError::InvalidChannelCount {
            channels: channel_count,
        });
    }

    let mut max_peak = vec![0.0_f64; channel_count];
    let mut true_peak = vec![0.0_f64; channel_count];
    let mut sum_squares = vec![0.0_f64; channel_count];
    let mut total_samples = vec![0_u64; channel_count];
    let mut clipped_samples = vec![0_u32; channel_count];
    let mut max_consecutive = vec![0_u32; channel_count];
    let mut trailing_run = vec![0_u32; channel_count];
    let mut window_duration_sec = 0.0_f64;

    for block in blocks {
        if block.channels.len() != channel_count {
            return Err(MeterSpecError::ChannelCountMismatch {
                configured: channel_count,
                actual: block.channels.len(),
            });
        }
        if block.sample_rate_hz == 0 || block.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(MeterSpecError::InvalidSampleRate {
                hz: block.sample_rate_hz,
            });
        }
        if block.frame_count == 0 {
            return Err(MeterSpecError::InvalidBlockLength {
                detail: String::from("待合并音频采样块帧数不能为 0"),
            });
        }
        window_duration_sec += (block.frame_count as f64) / (block.sample_rate_hz as f64);

        for (ch, stat) in block.channels.iter().enumerate() {
            ensure_finite("max_peak_linear", stat.max_peak_linear)?;
            ensure_finite("true_peak_linear", stat.true_peak_linear)?;
            ensure_finite("sum_squares", stat.sum_squares)?;

            if stat.max_peak_linear > max_peak[ch] {
                max_peak[ch] = stat.max_peak_linear;
            }
            if stat.true_peak_linear > true_peak[ch] {
                true_peak[ch] = stat.true_peak_linear;
            }
            sum_squares[ch] += stat.sum_squares;
            total_samples[ch] = total_samples[ch].saturating_add(stat.sample_count);
            clipped_samples[ch] = clipped_samples[ch].saturating_add(stat.clipped_sample_count);

            let bridged = trailing_run[ch].saturating_add(stat.leading_clips);
            if bridged > max_consecutive[ch] {
                max_consecutive[ch] = bridged;
            }
            if stat.max_consecutive_clips > max_consecutive[ch] {
                max_consecutive[ch] = stat.max_consecutive_clips;
            }
            if (stat.trailing_clips as u64) == stat.sample_count {
                trailing_run[ch] = trailing_run[ch].saturating_add(stat.trailing_clips);
            } else {
                trailing_run[ch] = stat.trailing_clips;
            }
        }
    }

    let mut channels = Vec::with_capacity(channel_count);
    for ch in 0..channel_count {
        let rms_linear = if total_samples[ch] == 0 {
            0.0
        } else {
            (sum_squares[ch] / (total_samples[ch] as f64)).sqrt()
        };
        channels.push(DecimatedChannelStat {
            max_peak_linear: max_peak[ch],
            true_peak_linear: true_peak[ch],
            rms_linear,
            sum_squares: sum_squares[ch],
            total_samples: total_samples[ch],
            clipped_sample_count: clipped_samples[ch],
            max_consecutive_clips: max_consecutive[ch],
        });
    }

    Ok(DecimatedMeterFrame {
        first_sequence: blocks[0].sequence,
        last_sequence: blocks[blocks.len() - 1].sequence,
        merged_blocks: blocks.len(),
        dropped_blocks_before_frame,
        window_duration_sec,
        channels,
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChannelBallisticsState {
    pub display_dbfs: f64,
    pub rms_dbfs: f64,
    pub peak_hold_dbfs: f64,
    pub peak_hold_remaining_ms: f64,
    pub clip_latched: bool,
    pub clip_count_total: u64,
    pub clip_elapsed_since_last_ms: f64,
    pub max_clipped_dbfs: f64,
}

impl ChannelBallisticsState {
    pub fn new(floor_dbfs: f64) -> Self {
        Self {
            display_dbfs: floor_dbfs,
            rms_dbfs: floor_dbfs,
            peak_hold_dbfs: floor_dbfs,
            peak_hold_remaining_ms: 0.0,
            clip_latched: false,
            clip_count_total: 0,
            clip_elapsed_since_last_ms: 0.0,
            max_clipped_dbfs: floor_dbfs,
        }
    }

    pub fn reset_peak_hold(&mut self, floor_dbfs: f64) {
        self.peak_hold_dbfs = self.display_dbfs.max(floor_dbfs);
        self.peak_hold_remaining_ms = 0.0;
    }

    pub fn reset_clip_latch(&mut self) {
        self.clip_latched = false;
        self.clip_elapsed_since_last_ms = 0.0;
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct UiChannelMeterReading {
    pub channel_index: usize,
    pub instant_peak_dbfs: f64,
    pub true_peak_dbfs: f64,
    pub rms_dbfs: f64,
    pub display_dbfs: f64,
    pub calibrated_db: f64,
    pub peak_hold_dbfs: f64,
    pub clip_latched: bool,
    pub clip_count_total: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct UiMeterSnapshot {
    pub standard: MeterStandard,
    pub first_sequence: u64,
    pub last_sequence: u64,
    pub merged_blocks: usize,
    pub dropped_blocks: u64,
    pub window_duration_sec: f64,
    pub channels: Vec<UiChannelMeterReading>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MeterBallisticsProcessor {
    profile: BallisticsProfile,
    peak_hold: PeakHoldConfig,
    clip_latch: ClipLatchConfig,
    channels: Vec<ChannelBallisticsState>,
}

impl MeterBallisticsProcessor {
    pub fn new(
        profile: BallisticsProfile,
        peak_hold: PeakHoldConfig,
        clip_latch: ClipLatchConfig,
        channel_count: usize,
    ) -> Result<Self, MeterSpecError> {
        profile.validate()?;
        peak_hold.validate()?;
        clip_latch.validate()?;
        if channel_count == 0 || channel_count > MAX_CHANNELS {
            return Err(MeterSpecError::InvalidChannelCount {
                channels: channel_count,
            });
        }
        let channels = (0..channel_count)
            .map(|_| ChannelBallisticsState::new(profile.floor_dbfs))
            .collect();
        Ok(Self {
            profile,
            peak_hold,
            clip_latch,
            channels,
        })
    }

    pub fn profile(&self) -> &BallisticsProfile {
        &self.profile
    }

    pub fn channel_states(&self) -> &[ChannelBallisticsState] {
        &self.channels
    }

    pub fn reset_all_peak_holds(&mut self) {
        let floor = self.profile.floor_dbfs;
        for state in &mut self.channels {
            state.reset_peak_hold(floor);
        }
    }

    pub fn reset_all_clip_latches(&mut self) {
        for state in &mut self.channels {
            state.reset_clip_latch();
        }
    }

    pub fn step_frame(
        &mut self,
        frame: &DecimatedMeterFrame,
    ) -> Result<UiMeterSnapshot, MeterSpecError> {
        if frame.channels.len() != self.channels.len() {
            return Err(MeterSpecError::ChannelCountMismatch {
                configured: self.channels.len(),
                actual: frame.channels.len(),
            });
        }
        ensure_positive_dt("window_duration_sec", frame.window_duration_sec)?;

        let dt = frame.window_duration_sec;
        let dt_ms = dt * 1000.0;
        let floor = self.profile.floor_dbfs;
        let ceiling = self.profile.ceiling_dbfs;
        let attack_coeff = self.profile.attack_coeff(dt)?;
        let release_coeff = self.profile.release_coeff(dt)?;
        let rms_coeff = if self.profile.integration_window_ms <= 0.0 {
            1.0
        } else {
            1.0 - (-dt / (self.profile.integration_window_ms * 1.0e-3)).exp()
        };

        let mut readings = Vec::with_capacity(self.channels.len());
        for (idx, (state, stat)) in self
            .channels
            .iter_mut()
            .zip(frame.channels.iter())
            .enumerate()
        {
            let instant_peak_dbfs = linear_to_dbfs(stat.max_peak_linear, floor)?;
            let true_peak_dbfs = linear_to_dbfs(stat.true_peak_linear, floor)?;
            let raw_rms_dbfs = linear_to_dbfs(stat.rms_linear, floor)?;

            state.rms_dbfs = (state.rms_dbfs + rms_coeff * (raw_rms_dbfs - state.rms_dbfs))
                .clamp(floor, ceiling);

            let target_dbfs = if self.profile.standard.uses_true_peak_primary() {
                true_peak_dbfs
            } else if self.profile.standard.uses_rms_primary() {
                raw_rms_dbfs
            } else {
                instant_peak_dbfs
            };

            if target_dbfs >= state.display_dbfs {
                state.display_dbfs = (state.display_dbfs
                    + attack_coeff * (target_dbfs - state.display_dbfs))
                    .clamp(floor, ceiling);
            } else {
                let decayed = match self.profile.release_law {
                    ReleaseLaw::LinearDbPerSecond => {
                        (state.display_dbfs - self.profile.release_db_per_sec * dt).max(target_dbfs)
                    }
                    ReleaseLaw::ExponentialTimeConstant => {
                        state.display_dbfs + release_coeff * (target_dbfs - state.display_dbfs)
                    }
                };
                state.display_dbfs = decayed.clamp(floor, ceiling);
            }

            let hold_candidate = if self.profile.standard.uses_true_peak_primary() {
                true_peak_dbfs
            } else {
                instant_peak_dbfs
            };
            let hold_floor = self.peak_hold.floor_dbfs.max(floor);
            if hold_candidate >= state.peak_hold_dbfs {
                state.peak_hold_dbfs = hold_candidate.clamp(hold_floor, ceiling);
                state.peak_hold_remaining_ms = self.peak_hold.hold_ms;
            } else if !self.peak_hold.infinite_hold {
                if state.peak_hold_remaining_ms > dt_ms {
                    state.peak_hold_remaining_ms -= dt_ms;
                } else {
                    let decay_sec = (dt_ms - state.peak_hold_remaining_ms) * 1.0e-3;
                    state.peak_hold_remaining_ms = 0.0;
                    state.peak_hold_dbfs = (state.peak_hold_dbfs
                        - self.peak_hold.decay_db_per_sec * decay_sec)
                        .max(state.display_dbfs)
                        .max(hold_floor);
                }
            }

            let clip_triggered = stat.max_consecutive_clips
                >= self.clip_latch.consecutive_samples_required
                || (self.clip_latch.consecutive_samples_required == 1
                    && hold_candidate >= self.clip_latch.threshold_dbfs);
            if clip_triggered {
                state.clip_latched = true;
                state.clip_elapsed_since_last_ms = 0.0;
                let added = stat.clipped_sample_count.max(1) as u64;
                state.clip_count_total = state.clip_count_total.saturating_add(added);
                if hold_candidate > state.max_clipped_dbfs {
                    state.max_clipped_dbfs = hold_candidate;
                }
            } else if state.clip_latched {
                state.clip_elapsed_since_last_ms += dt_ms;
                if let Some(auto_reset_ms) = self.clip_latch.auto_reset_ms
                    && state.clip_elapsed_since_last_ms >= auto_reset_ms
                {
                    state.clip_latched = false;
                    state.clip_elapsed_since_last_ms = 0.0;
                }
            }

            let calibrated_db = self.profile.to_calibrated_db(state.display_dbfs)?;
            readings.push(UiChannelMeterReading {
                channel_index: idx,
                instant_peak_dbfs,
                true_peak_dbfs,
                rms_dbfs: state.rms_dbfs,
                display_dbfs: state.display_dbfs,
                calibrated_db,
                peak_hold_dbfs: state.peak_hold_dbfs,
                clip_latched: state.clip_latched,
                clip_count_total: state.clip_count_total,
            });
        }

        Ok(UiMeterSnapshot {
            standard: self.profile.standard,
            first_sequence: frame.first_sequence,
            last_sequence: frame.last_sequence,
            merged_blocks: frame.merged_blocks,
            dropped_blocks: frame.dropped_blocks_before_frame,
            window_duration_sec: frame.window_duration_sec,
            channels: readings,
        })
    }
}

pub struct MeterDecimationPipeline {
    policy: DecimationPolicy,
    queue: LockFreeMeterDecimationQueue,
    processor: MeterBallisticsProcessor,
    clip_threshold_linear: f64,
    next_sequence: u64,
}

impl MeterDecimationPipeline {
    pub fn new(
        policy: DecimationPolicy,
        profile: BallisticsProfile,
        peak_hold: PeakHoldConfig,
        clip_latch: ClipLatchConfig,
    ) -> Result<Self, MeterSpecError> {
        policy.validate()?;
        let clip_threshold_linear = clip_latch.threshold_linear()?;
        let queue = LockFreeMeterDecimationQueue::new(policy.ring_capacity, policy.channel_count)?;
        let processor =
            MeterBallisticsProcessor::new(profile, peak_hold, clip_latch, policy.channel_count)?;
        Ok(Self {
            policy,
            queue,
            processor,
            clip_threshold_linear,
            next_sequence: 0,
        })
    }

    pub fn policy(&self) -> &DecimationPolicy {
        &self.policy
    }

    pub fn queue(&self) -> &LockFreeMeterDecimationQueue {
        &self.queue
    }

    pub fn processor(&self) -> &MeterBallisticsProcessor {
        &self.processor
    }

    pub fn processor_mut(&mut self) -> &mut MeterBallisticsProcessor {
        &mut self.processor
    }

    pub fn push_planar_audio(
        &mut self,
        planar_channels: &[&[f64]],
    ) -> Result<bool, MeterSpecError> {
        let block = AudioBlockTelemetry::from_planar_block(
            self.next_sequence,
            self.policy.audio_sample_rate_hz,
            self.clip_threshold_linear,
            self.policy.enable_true_peak_4x,
            planar_channels,
        )?;
        self.next_sequence = self.next_sequence.wrapping_add(1);
        self.queue.try_push_block(&block)
    }

    pub fn poll_ui_snapshot(&mut self) -> Result<Option<UiMeterSnapshot>, MeterSpecError> {
        match self.queue.drain_and_decimate()? {
            Some(frame) => Ok(Some(self.processor.step_frame(&frame)?)),
            None => Ok(None),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MultiBusMeterFrameTable {
    snapshots: BTreeMap<String, UiMeterSnapshot>,
}

impl MultiBusMeterFrameTable {
    pub fn new() -> Self {
        Self {
            snapshots: BTreeMap::new(),
        }
    }

    pub fn update_bus(&mut self, bus_id: String, snapshot: UiMeterSnapshot) {
        self.snapshots.insert(bus_id, snapshot);
    }

    pub fn get_bus(&self, bus_id: &str) -> Option<&UiMeterSnapshot> {
        self.snapshots.get(bus_id)
    }

    pub fn clipped_buses(&self) -> BTreeSet<String> {
        let mut clipped = BTreeSet::new();
        for (bus_id, snapshot) in &self.snapshots {
            if snapshot.channels.iter().any(|ch| ch.clip_latched) {
                clipped.insert(bus_id.clone());
            }
        }
        clipped
    }

    pub fn bus_count(&self) -> usize {
        self.snapshots.len()
    }
}

pub fn linear_to_dbfs(linear: f64, floor_dbfs: f64) -> Result<f64, MeterSpecError> {
    ensure_finite("linear", linear)?;
    ensure_finite("floor_dbfs", floor_dbfs)?;
    if linear < 0.0 {
        return Err(MeterSpecError::InvalidThreshold {
            field: "linear",
            detail: String::from("线性幅度值不能为负数"),
        });
    }
    if linear == 0.0 {
        return Ok(floor_dbfs);
    }
    let db = 20.0 * linear.log10();
    Ok(if db < floor_dbfs { floor_dbfs } else { db })
}

pub fn dbfs_to_linear(dbfs: f64) -> Result<f64, MeterSpecError> {
    ensure_finite("dbfs", dbfs)?;
    Ok(10.0_f64.powf(dbfs / 20.0))
}

pub fn compute_true_peak_4x_linear(samples: &[f64]) -> Result<f64, MeterSpecError> {
    if samples.is_empty() {
        return Ok(0.0);
    }
    let mut max_abs = 0.0_f64;
    for &sample in samples {
        ensure_finite("sample", sample)?;
        let abs = sample.abs();
        if abs > max_abs {
            max_abs = abs;
        }
    }
    if samples.len() < 2 {
        return Ok(max_abs);
    }
    let last_idx = samples.len() - 1;
    let phases = [0.25_f64, 0.5_f64, 0.75_f64];
    for i in 0..last_idx {
        let y0 = if i == 0 { samples[0] } else { samples[i - 1] };
        let y1 = samples[i];
        let y2 = samples[i + 1];
        let y3 = if i + 2 <= last_idx {
            samples[i + 2]
        } else {
            samples[last_idx]
        };
        let a0 = -0.5 * y0 + 1.5 * y1 - 1.5 * y2 + 0.5 * y3;
        let a1 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
        let a2 = -0.5 * y0 + 0.5 * y2;
        let a3 = y1;
        for t in phases {
            let interpolated = (((a0 * t + a1) * t + a2) * t + a3).abs();
            if interpolated > max_abs {
                max_abs = interpolated;
            }
        }
    }
    Ok(max_abs)
}

fn analyze_channel_samples(
    samples: &[f64],
    clip_threshold_linear: f64,
    enable_true_peak_4x: bool,
) -> Result<AudioBlockChannelStat, MeterSpecError> {
    let mut max_peak_linear = 0.0_f64;
    let mut sum_squares = 0.0_f64;
    let mut clipped_sample_count = 0_u32;
    let mut max_consecutive_clips = 0_u32;
    let mut current_run = 0_u32;
    let mut leading_clips = 0_u32;
    let mut still_leading = true;

    for &sample in samples {
        ensure_finite("sample", sample)?;
        let abs = sample.abs();
        if abs > max_peak_linear {
            max_peak_linear = abs;
        }
        sum_squares += sample * sample;

        if abs >= clip_threshold_linear {
            clipped_sample_count = clipped_sample_count.saturating_add(1);
            current_run = current_run.saturating_add(1);
            if current_run > max_consecutive_clips {
                max_consecutive_clips = current_run;
            }
            if still_leading {
                leading_clips = leading_clips.saturating_add(1);
            }
        } else {
            current_run = 0;
            still_leading = false;
        }
    }

    let true_peak_linear = if enable_true_peak_4x {
        compute_true_peak_4x_linear(samples)?
    } else {
        max_peak_linear
    };

    Ok(AudioBlockChannelStat {
        max_peak_linear,
        true_peak_linear,
        sum_squares,
        sample_count: samples.len() as u64,
        clipped_sample_count,
        max_consecutive_clips,
        leading_clips,
        trailing_clips: current_run,
    })
}

fn ensure_finite(field: &'static str, value: f64) -> Result<(), MeterSpecError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(MeterSpecError::NonFiniteValue { field })
    }
}

fn ensure_positive_dt(field: &'static str, dt_sec: f64) -> Result<(), MeterSpecError> {
    ensure_finite(field, dt_sec)?;
    if dt_sec <= 0.0 {
        return Err(MeterSpecError::InvalidDuration {
            field,
            detail: String::from("时间步长必须大于 0 秒"),
        });
    }
    Ok(())
}
