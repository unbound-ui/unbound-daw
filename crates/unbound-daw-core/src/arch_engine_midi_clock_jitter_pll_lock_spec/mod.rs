use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

fn fnv1a_init() -> u64 {
    0xcbf2_9ce4_8422_2325
}

fn fnv1a_feed_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    let prime: u64 = 0x0000_0100_0000_01b3;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(prime);
    }
    hash
}

fn fnv1a_feed_u64(hash: u64, value: u64) -> u64 {
    fnv1a_feed_bytes(hash, &value.to_le_bytes())
}

fn fnv1a_feed_f64(hash: u64, value: f64) -> u64 {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv1a_feed_bytes(hash, &normalized.to_bits().to_le_bytes())
}

#[derive(Debug, Clone, PartialEq)]
pub enum MidiClockPllError {
    InvalidSampleRate { value: u32 },
    InvalidPpqn { value: u32 },
    InvalidBpmRange { min_bpm: f64, max_bpm: f64 },
    InvalidLoopBandwidth { value_hz: f64 },
    InvalidDampingRatio { value: f64 },
    InvalidMedianWindow { size: usize },
    InvalidOutlierMultiplier { value: f64 },
    InvalidHoldoverTimeout { ticks: u32 },
    InvalidLockThreshold { value_ms: f64 },
    InvalidStableLockTicks { ticks: u32 },
    InvalidUnlockStrikeLimit { limit: u32 },
    InvalidSlewRate { bpm_per_sec: f64 },
    InvalidHistoryCapacity { capacity: usize },
    EmptySourceId,
    DuplicateSourceId { source_id: String },
    SourceNotFound { source_id: String },
    NoActiveSource,
    NonMonotonicTimestamp { previous: u64, current: u64 },
    ZeroBlockFrames,
    NonFiniteValue { field: String },
}

impl MidiClockPllError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidSampleRate { value } => {
                format!("采样率非法：{value} Hz，必须在 8000 至 384000 Hz 范围内")
            }
            Self::InvalidPpqn { value } => {
                format!("每四分音符脉冲数非法：{value}，仅支持 24/48/96/192/240/480/960")
            }
            Self::InvalidBpmRange { min_bpm, max_bpm } => {
                format!(
                    "BPM 范围非法：[{min_bpm:.2}, {max_bpm:.2}]，需满足 20.0 <= 最小 < 最大 <= 400.0"
                )
            }
            Self::InvalidLoopBandwidth { value_hz } => {
                format!("锁相环带宽非法：{value_hz:.4} Hz，必须在 0.05 至 8.0 Hz 范围内")
            }
            Self::InvalidDampingRatio { value } => {
                format!("锁相环阻尼比非法：{value:.4}，必须在 0.30 至 2.00 范围内")
            }
            Self::InvalidMedianWindow { size } => {
                format!("中值滤波窗口大小非法：{size}，必须为 1 至 15 之间的奇数")
            }
            Self::InvalidOutlierMultiplier { value } => {
                format!("离群脉冲门限倍率非法：{value:.4}，必须在 1.20 至 10.00 范围内")
            }
            Self::InvalidHoldoverTimeout { ticks } => {
                format!("失锁保持超时脉冲数非法：{ticks}，必须在 2 至 240 范围内")
            }
            Self::InvalidLockThreshold { value_ms } => {
                format!("锁定相位误差阈值非法：{value_ms:.4} 毫秒，必须在 0.10 至 25.00 范围内")
            }
            Self::InvalidStableLockTicks { ticks } => {
                format!("锁定确认稳定脉冲数非法：{ticks}，必须在 2 至 192 范围内")
            }
            Self::InvalidUnlockStrikeLimit { limit } => {
                format!("失锁连续超限次数非法：{limit}，必须在 1 至 64 范围内")
            }
            Self::InvalidSlewRate { bpm_per_sec } => {
                format!("BPM 斜坡限幅非法：{bpm_per_sec:.4} BPM/秒，必须在 0.50 至 200.00 范围内")
            }
            Self::InvalidHistoryCapacity { capacity } => {
                format!("历史记录容量非法：{capacity}，必须在 8 至 4096 范围内")
            }
            Self::EmptySourceId => "时钟源标识不能为空".to_string(),
            Self::DuplicateSourceId { source_id } => {
                format!("时钟源标识重复：{source_id}")
            }
            Self::SourceNotFound { source_id } => {
                format!("未找到指定的时钟源：{source_id}")
            }
            Self::NoActiveSource => "当前没有激活的 MIDI 时钟源".to_string(),
            Self::NonMonotonicTimestamp { previous, current } => {
                format!("时钟事件时间戳非单调递增：上一帧 {previous}，当前帧 {current}")
            }
            Self::ZeroBlockFrames => "音频块帧数必须大于 0".to_string(),
            Self::NonFiniteValue { field } => {
                format!("参数 {field} 包含非有限数值（NaN 或无穷大）")
            }
        }
    }
}

impl fmt::Display for MidiClockPllError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for MidiClockPllError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClockSourceKind {
    DinMidi5Pin,
    UsbMidi,
    BleMidi,
    RtpMidi,
    VirtualLoopback,
}

impl ClockSourceKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DinMidi5Pin => "DIN 五针 MIDI",
            Self::UsbMidi => "USB MIDI",
            Self::BleMidi => "蓝牙 BLE MIDI",
            Self::RtpMidi => "网络 RTP-MIDI",
            Self::VirtualLoopback => "虚拟回环 MIDI",
        }
    }

    pub fn typical_jitter_ms(self) -> f64 {
        match self {
            Self::DinMidi5Pin => 0.35,
            Self::UsbMidi => 1.00,
            Self::BleMidi => 4.50,
            Self::RtpMidi => 2.20,
            Self::VirtualLoopback => 0.05,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PllProfilePreset {
    StudioStrict,
    UsbAntiJitter,
    LiveStageFastLock,
    WirelessResilient,
}

impl PllProfilePreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StudioStrict => "录音室高精度",
            Self::UsbAntiJitter => "USB 抗抖动",
            Self::LiveStageFastLock => "现场快速锁定",
            Self::WirelessResilient => "无线抗丢包",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidiClockPllPolicy {
    pub sample_rate_hz: u32,
    pub ppqn: u32,
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub loop_bandwidth_hz: f64,
    pub damping_ratio: f64,
    pub median_window_size: usize,
    pub outlier_multiplier: f64,
    pub holdover_timeout_ticks: u32,
    pub lock_threshold_ms: f64,
    pub stable_lock_ticks: u32,
    pub unlock_strike_limit: u32,
    pub max_bpm_slew_per_sec: f64,
    pub history_capacity: usize,
}

impl MidiClockPllPolicy {
    pub fn for_preset(
        preset: PllProfilePreset,
        sample_rate_hz: u32,
    ) -> Result<Self, MidiClockPllError> {
        let policy = match preset {
            PllProfilePreset::StudioStrict => Self {
                sample_rate_hz,
                ppqn: 24,
                min_bpm: 30.0,
                max_bpm: 300.0,
                loop_bandwidth_hz: 0.45,
                damping_ratio: 0.90,
                median_window_size: 5,
                outlier_multiplier: 2.20,
                holdover_timeout_ticks: 16,
                lock_threshold_ms: 0.80,
                stable_lock_ticks: 12,
                unlock_strike_limit: 4,
                max_bpm_slew_per_sec: 12.0,
                history_capacity: 256,
            },
            PllProfilePreset::UsbAntiJitter => Self {
                sample_rate_hz,
                ppqn: 24,
                min_bpm: 30.0,
                max_bpm: 300.0,
                loop_bandwidth_hz: 0.30,
                damping_ratio: 1.00,
                median_window_size: 7,
                outlier_multiplier: 1.90,
                holdover_timeout_ticks: 24,
                lock_threshold_ms: 1.50,
                stable_lock_ticks: 16,
                unlock_strike_limit: 6,
                max_bpm_slew_per_sec: 8.0,
                history_capacity: 256,
            },
            PllProfilePreset::LiveStageFastLock => Self {
                sample_rate_hz,
                ppqn: 24,
                min_bpm: 40.0,
                max_bpm: 280.0,
                loop_bandwidth_hz: 1.20,
                damping_ratio: 0.78,
                median_window_size: 3,
                outlier_multiplier: 2.80,
                holdover_timeout_ticks: 12,
                lock_threshold_ms: 2.20,
                stable_lock_ticks: 8,
                unlock_strike_limit: 5,
                max_bpm_slew_per_sec: 35.0,
                history_capacity: 256,
            },
            PllProfilePreset::WirelessResilient => Self {
                sample_rate_hz,
                ppqn: 24,
                min_bpm: 30.0,
                max_bpm: 300.0,
                loop_bandwidth_hz: 0.22,
                damping_ratio: 1.15,
                median_window_size: 9,
                outlier_multiplier: 1.75,
                holdover_timeout_ticks: 48,
                lock_threshold_ms: 4.00,
                stable_lock_ticks: 20,
                unlock_strike_limit: 8,
                max_bpm_slew_per_sec: 6.0,
                history_capacity: 512,
            },
        };
        policy.validate()?;
        Ok(policy)
    }

    pub fn validate(&self) -> Result<(), MidiClockPllError> {
        if !(8_000..=384_000).contains(&self.sample_rate_hz) {
            return Err(MidiClockPllError::InvalidSampleRate {
                value: self.sample_rate_hz,
            });
        }
        let valid_ppqn = matches!(self.ppqn, 24 | 48 | 96 | 192 | 240 | 480 | 960);
        if !valid_ppqn {
            return Err(MidiClockPllError::InvalidPpqn { value: self.ppqn });
        }
        if !self.min_bpm.is_finite() {
            return Err(MidiClockPllError::NonFiniteValue {
                field: "min_bpm".to_string(),
            });
        }
        if !self.max_bpm.is_finite() {
            return Err(MidiClockPllError::NonFiniteValue {
                field: "max_bpm".to_string(),
            });
        }
        if !(self.min_bpm >= 20.0 && self.max_bpm <= 400.0 && self.min_bpm < self.max_bpm) {
            return Err(MidiClockPllError::InvalidBpmRange {
                min_bpm: self.min_bpm,
                max_bpm: self.max_bpm,
            });
        }
        if !self.loop_bandwidth_hz.is_finite() {
            return Err(MidiClockPllError::NonFiniteValue {
                field: "loop_bandwidth_hz".to_string(),
            });
        }
        if !(0.05..=8.0).contains(&self.loop_bandwidth_hz) {
            return Err(MidiClockPllError::InvalidLoopBandwidth {
                value_hz: self.loop_bandwidth_hz,
            });
        }
        if !self.damping_ratio.is_finite() {
            return Err(MidiClockPllError::NonFiniteValue {
                field: "damping_ratio".to_string(),
            });
        }
        if !(0.30..=2.00).contains(&self.damping_ratio) {
            return Err(MidiClockPllError::InvalidDampingRatio {
                value: self.damping_ratio,
            });
        }
        if self.median_window_size == 0
            || self.median_window_size > 15
            || self.median_window_size.is_multiple_of(2)
        {
            return Err(MidiClockPllError::InvalidMedianWindow {
                size: self.median_window_size,
            });
        }
        if !self.outlier_multiplier.is_finite() {
            return Err(MidiClockPllError::NonFiniteValue {
                field: "outlier_multiplier".to_string(),
            });
        }
        if !(1.20..=10.00).contains(&self.outlier_multiplier) {
            return Err(MidiClockPllError::InvalidOutlierMultiplier {
                value: self.outlier_multiplier,
            });
        }
        if !(2..=240).contains(&self.holdover_timeout_ticks) {
            return Err(MidiClockPllError::InvalidHoldoverTimeout {
                ticks: self.holdover_timeout_ticks,
            });
        }
        if !self.lock_threshold_ms.is_finite() {
            return Err(MidiClockPllError::NonFiniteValue {
                field: "lock_threshold_ms".to_string(),
            });
        }
        if !(0.10..=25.00).contains(&self.lock_threshold_ms) {
            return Err(MidiClockPllError::InvalidLockThreshold {
                value_ms: self.lock_threshold_ms,
            });
        }
        if !(2..=192).contains(&self.stable_lock_ticks) {
            return Err(MidiClockPllError::InvalidStableLockTicks {
                ticks: self.stable_lock_ticks,
            });
        }
        if !(1..=64).contains(&self.unlock_strike_limit) {
            return Err(MidiClockPllError::InvalidUnlockStrikeLimit {
                limit: self.unlock_strike_limit,
            });
        }
        if !self.max_bpm_slew_per_sec.is_finite() {
            return Err(MidiClockPllError::NonFiniteValue {
                field: "max_bpm_slew_per_sec".to_string(),
            });
        }
        if !(0.50..=200.00).contains(&self.max_bpm_slew_per_sec) {
            return Err(MidiClockPllError::InvalidSlewRate {
                bpm_per_sec: self.max_bpm_slew_per_sec,
            });
        }
        if !(8..=4096).contains(&self.history_capacity) {
            return Err(MidiClockPllError::InvalidHistoryCapacity {
                capacity: self.history_capacity,
            });
        }
        Ok(())
    }

    pub fn bpm_to_tick_samples(&self, bpm: f64) -> f64 {
        let ticks_per_sec = (bpm / 60.0) * f64::from(self.ppqn);
        f64::from(self.sample_rate_hz) / ticks_per_sec
    }

    pub fn tick_samples_to_bpm(&self, tick_samples: f64) -> f64 {
        let ticks_per_sec = f64::from(self.sample_rate_hz) / tick_samples;
        (ticks_per_sec * 60.0) / f64::from(self.ppqn)
    }

    pub fn samples_to_ms(&self, samples: f64) -> f64 {
        (samples * 1000.0) / f64::from(self.sample_rate_hz)
    }

    pub fn fingerprint(&self) -> u64 {
        let mut h = fnv1a_init();
        h = fnv1a_feed_u64(h, u64::from(self.sample_rate_hz));
        h = fnv1a_feed_u64(h, u64::from(self.ppqn));
        h = fnv1a_feed_f64(h, self.min_bpm);
        h = fnv1a_feed_f64(h, self.max_bpm);
        h = fnv1a_feed_f64(h, self.loop_bandwidth_hz);
        h = fnv1a_feed_f64(h, self.damping_ratio);
        h = fnv1a_feed_u64(h, self.median_window_size as u64);
        h = fnv1a_feed_f64(h, self.outlier_multiplier);
        h = fnv1a_feed_u64(h, u64::from(self.holdover_timeout_ticks));
        h = fnv1a_feed_f64(h, self.lock_threshold_ms);
        h = fnv1a_feed_u64(h, u64::from(self.stable_lock_ticks));
        h = fnv1a_feed_u64(h, u64::from(self.unlock_strike_limit));
        h = fnv1a_feed_f64(h, self.max_bpm_slew_per_sec);
        h = fnv1a_feed_u64(h, self.history_capacity as u64);
        h
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockMessageKind {
    TimingClock,
    Start,
    Continue,
    Stop,
    SongPositionPointer { midi_beats: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiClockEvent {
    pub sequence: u64,
    pub source_id: String,
    pub arrival_sample: u64,
    pub kind: ClockMessageKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PllLockState {
    FreeRunning,
    Acquiring,
    Locked,
    Holdover,
    Fault,
}

impl PllLockState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FreeRunning => "自由运行",
            Self::Acquiring => "捕获同步中",
            Self::Locked => "已锁定",
            Self::Holdover => "保持预测",
            Self::Fault => "故障",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TickDisposition {
    Accepted,
    Bootstrap,
    OutlierRejected,
    DuplicateSuppressed,
    TransportUpdated,
    IgnoredInactiveSource,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PllTickOutput {
    pub sequence: u64,
    pub source_id: String,
    pub disposition: TickDisposition,
    pub lock_state: PllLockState,
    pub transport_running: bool,
    pub estimated_bpm: f64,
    pub tick_index: u64,
    pub raw_interval_samples: Option<f64>,
    pub filtered_interval_samples: Option<f64>,
    pub phase_error_ms: f64,
    pub frequency_correction_ppm: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioBlockClockSnapshot {
    pub engine_sample: u64,
    pub block_frames: u64,
    pub lock_state: PllLockState,
    pub transport_running: bool,
    pub estimated_bpm: f64,
    pub continuous_tick_position: f64,
    pub missed_tick_estimate: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct JitterStats {
    pub sample_count: usize,
    pub median_interval_ms: f64,
    pub mad_ms: f64,
    pub rms_jitter_ms: f64,
    pub peak_jitter_ms: f64,
    pub rejected_outliers: u64,
    pub suppressed_duplicates: u64,
}

impl JitterStats {
    fn empty() -> Self {
        Self {
            sample_count: 0,
            median_interval_ms: 0.0,
            mad_ms: 0.0,
            rms_jitter_ms: 0.0,
            peak_jitter_ms: 0.0,
            rejected_outliers: 0,
            suppressed_duplicates: 0,
        }
    }
}

#[derive(Debug, Clone)]
struct MedianWindowFilter {
    capacity: usize,
    values: Vec<f64>,
    cursor: usize,
    filled: bool,
}

impl MedianWindowFilter {
    fn new(capacity: usize) -> Self {
        Self {
            capacity,
            values: Vec::with_capacity(capacity),
            cursor: 0,
            filled: false,
        }
    }

    fn reset(&mut self) {
        self.values.clear();
        self.cursor = 0;
        self.filled = false;
    }

    fn push(&mut self, value: f64) {
        if !self.filled {
            self.values.push(value);
            if self.values.len() == self.capacity {
                self.filled = true;
                self.cursor = 0;
            }
        } else {
            self.values[self.cursor] = value;
            self.cursor = (self.cursor + 1) % self.capacity;
        }
    }

    fn len(&self) -> usize {
        self.values.len()
    }

    fn median(&self) -> Option<f64> {
        if self.values.is_empty() {
            return None;
        }
        let mut sorted = self.values.clone();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let mid = sorted.len() / 2;
        if sorted.len().is_multiple_of(2) {
            Some(0.5 * (sorted[mid - 1] + sorted[mid]))
        } else {
            Some(sorted[mid])
        }
    }

    fn mad(&self, med: f64) -> f64 {
        if self.values.is_empty() {
            return 0.0;
        }
        let mut deviations: Vec<f64> = self.values.iter().map(|v| (*v - med).abs()).collect();
        deviations.sort_by(|a, b| a.total_cmp(b));
        let mid = deviations.len() / 2;
        if deviations.len().is_multiple_of(2) {
            0.5 * (deviations[mid - 1] + deviations[mid])
        } else {
            deviations[mid]
        }
    }
}

#[derive(Debug, Clone)]
pub struct ClockSourceInfo {
    pub source_id: String,
    pub kind: ClockSourceKind,
    pub priority: u16,
    pub received_events: u64,
    pub accepted_ticks: u64,
    pub rejected_outliers: u64,
    pub last_arrival_sample: Option<u64>,
}

#[derive(Debug, Clone)]
struct ClockSourceRuntime {
    info: ClockSourceInfo,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PllHealthReport {
    pub lock_state: PllLockState,
    pub active_source_id: Option<String>,
    pub estimated_bpm: f64,
    pub rms_jitter_ms: f64,
    pub peak_jitter_ms: f64,
    pub rejected_outliers: u64,
    pub suppressed_duplicates: u64,
    pub lock_acquisition_count: u64,
    pub holdover_entry_count: u64,
    pub health_score: u8,
    pub warnings: BTreeSet<String>,
}

#[derive(Debug, Clone)]
pub struct MidiClockPllEngine {
    policy: MidiClockPllPolicy,
    sources: BTreeMap<String, ClockSourceRuntime>,
    active_source_id: Option<String>,
    lock_state: PllLockState,
    transport_running: bool,
    estimated_bpm: f64,
    tick_period_samples: f64,
    predicted_next_tick_sample: Option<f64>,
    last_tick_arrival_sample: Option<u64>,
    last_event_sample: Option<u64>,
    engine_sample: u64,
    tick_index: u64,
    continuous_tick_position: f64,
    integrator_bpm_offset: f64,
    last_phase_error_ms: f64,
    last_correction_ppm: f64,
    consecutive_stable_ticks: u32,
    consecutive_unlock_strikes: u32,
    lock_acquisition_count: u64,
    holdover_entry_count: u64,
    rejected_outliers: u64,
    suppressed_duplicates: u64,
    jitter_sq_sum_ms: f64,
    jitter_sample_count: u64,
    peak_jitter_ms: f64,
    median_filter: MedianWindowFilter,
    history_intervals_ms: Vec<f64>,
}

impl MidiClockPllEngine {
    pub fn new(policy: MidiClockPllPolicy, initial_bpm: f64) -> Result<Self, MidiClockPllError> {
        policy.validate()?;
        if !initial_bpm.is_finite() {
            return Err(MidiClockPllError::NonFiniteValue {
                field: "initial_bpm".to_string(),
            });
        }
        let clamped_bpm = initial_bpm.clamp(policy.min_bpm, policy.max_bpm);
        let tick_period_samples = policy.bpm_to_tick_samples(clamped_bpm);
        let median_filter = MedianWindowFilter::new(policy.median_window_size);
        let history_capacity = policy.history_capacity;
        Ok(Self {
            policy,
            sources: BTreeMap::new(),
            active_source_id: None,
            lock_state: PllLockState::FreeRunning,
            transport_running: false,
            estimated_bpm: clamped_bpm,
            tick_period_samples,
            predicted_next_tick_sample: None,
            last_tick_arrival_sample: None,
            last_event_sample: None,
            engine_sample: 0,
            tick_index: 0,
            continuous_tick_position: 0.0,
            integrator_bpm_offset: 0.0,
            last_phase_error_ms: 0.0,
            last_correction_ppm: 0.0,
            consecutive_stable_ticks: 0,
            consecutive_unlock_strikes: 0,
            lock_acquisition_count: 0,
            holdover_entry_count: 0,
            rejected_outliers: 0,
            suppressed_duplicates: 0,
            jitter_sq_sum_ms: 0.0,
            jitter_sample_count: 0,
            peak_jitter_ms: 0.0,
            median_filter,
            history_intervals_ms: Vec::with_capacity(history_capacity),
        })
    }

    pub fn policy(&self) -> &MidiClockPllPolicy {
        &self.policy
    }

    pub fn lock_state(&self) -> PllLockState {
        self.lock_state
    }

    pub fn estimated_bpm(&self) -> f64 {
        self.estimated_bpm
    }

    pub fn transport_running(&self) -> bool {
        self.transport_running
    }

    pub fn active_source_id(&self) -> Option<&str> {
        self.active_source_id.as_deref()
    }

    pub fn register_source(
        &mut self,
        source_id: &str,
        kind: ClockSourceKind,
        priority: u16,
    ) -> Result<(), MidiClockPllError> {
        if source_id.trim().is_empty() {
            return Err(MidiClockPllError::EmptySourceId);
        }
        if self.sources.contains_key(source_id) {
            return Err(MidiClockPllError::DuplicateSourceId {
                source_id: source_id.to_string(),
            });
        }
        let runtime = ClockSourceRuntime {
            info: ClockSourceInfo {
                source_id: source_id.to_string(),
                kind,
                priority,
                received_events: 0,
                accepted_ticks: 0,
                rejected_outliers: 0,
                last_arrival_sample: None,
            },
        };
        self.sources.insert(source_id.to_string(), runtime);
        if self.active_source_id.is_none() {
            self.active_source_id = Some(source_id.to_string());
        }
        Ok(())
    }

    pub fn select_active_source(&mut self, source_id: &str) -> Result<(), MidiClockPllError> {
        if !self.sources.contains_key(source_id) {
            return Err(MidiClockPllError::SourceNotFound {
                source_id: source_id.to_string(),
            });
        }
        if self.active_source_id.as_deref() != Some(source_id) {
            self.active_source_id = Some(source_id.to_string());
            self.reset_tracking_for_source_switch();
        }
        Ok(())
    }

    pub fn remove_source(&mut self, source_id: &str) -> Result<ClockSourceInfo, MidiClockPllError> {
        let removed =
            self.sources
                .remove(source_id)
                .ok_or_else(|| MidiClockPllError::SourceNotFound {
                    source_id: source_id.to_string(),
                })?;
        if self.active_source_id.as_deref() == Some(source_id) {
            self.active_source_id = self
                .sources
                .values()
                .max_by(|a, b| {
                    a.info
                        .priority
                        .cmp(&b.info.priority)
                        .then_with(|| b.info.source_id.cmp(&a.info.source_id))
                })
                .map(|s| s.info.source_id.clone());
            self.reset_tracking_for_source_switch();
        }
        Ok(removed.info)
    }

    pub fn list_sources(&self) -> Vec<ClockSourceInfo> {
        self.sources.values().map(|s| s.info.clone()).collect()
    }

    fn reset_tracking_for_source_switch(&mut self) {
        self.lock_state = PllLockState::FreeRunning;
        self.predicted_next_tick_sample = None;
        self.last_tick_arrival_sample = None;
        self.integrator_bpm_offset = 0.0;
        self.consecutive_stable_ticks = 0;
        self.consecutive_unlock_strikes = 0;
        self.last_phase_error_ms = 0.0;
        self.last_correction_ppm = 0.0;
        self.median_filter.reset();
    }

    fn record_history_ms(&mut self, interval_ms: f64) {
        if self.history_intervals_ms.len() >= self.policy.history_capacity {
            self.history_intervals_ms.remove(0);
        }
        self.history_intervals_ms.push(interval_ms);
    }

    pub fn process_event(
        &mut self,
        event: MidiClockEvent,
    ) -> Result<PllTickOutput, MidiClockPllError> {
        let active_id = self
            .active_source_id
            .clone()
            .ok_or(MidiClockPllError::NoActiveSource)?;

        if !self.sources.contains_key(&event.source_id) {
            return Err(MidiClockPllError::SourceNotFound {
                source_id: event.source_id,
            });
        }

        if let Some(prev) = self.last_event_sample
            && event.arrival_sample < prev
        {
            return Err(MidiClockPllError::NonMonotonicTimestamp {
                previous: prev,
                current: event.arrival_sample,
            });
        }
        self.last_event_sample = Some(event.arrival_sample);
        if event.arrival_sample > self.engine_sample {
            self.engine_sample = event.arrival_sample;
        }

        if let Some(src) = self.sources.get_mut(&event.source_id) {
            src.info.received_events = src.info.received_events.saturating_add(1);
            src.info.last_arrival_sample = Some(event.arrival_sample);
        }

        if event.source_id != active_id {
            return Ok(PllTickOutput {
                sequence: event.sequence,
                source_id: event.source_id,
                disposition: TickDisposition::IgnoredInactiveSource,
                lock_state: self.lock_state,
                transport_running: self.transport_running,
                estimated_bpm: self.estimated_bpm,
                tick_index: self.tick_index,
                raw_interval_samples: None,
                filtered_interval_samples: None,
                phase_error_ms: self.last_phase_error_ms,
                frequency_correction_ppm: self.last_correction_ppm,
            });
        }

        match event.kind {
            ClockMessageKind::Start => {
                self.transport_running = true;
                self.tick_index = 0;
                self.continuous_tick_position = 0.0;
                self.predicted_next_tick_sample = None;
                self.last_tick_arrival_sample = None;
                self.consecutive_stable_ticks = 0;
                self.consecutive_unlock_strikes = 0;
                self.lock_state = PllLockState::Acquiring;
                Ok(PllTickOutput {
                    sequence: event.sequence,
                    source_id: event.source_id,
                    disposition: TickDisposition::TransportUpdated,
                    lock_state: self.lock_state,
                    transport_running: self.transport_running,
                    estimated_bpm: self.estimated_bpm,
                    tick_index: self.tick_index,
                    raw_interval_samples: None,
                    filtered_interval_samples: None,
                    phase_error_ms: 0.0,
                    frequency_correction_ppm: 0.0,
                })
            }
            ClockMessageKind::Continue => {
                self.transport_running = true;
                self.predicted_next_tick_sample = None;
                self.last_tick_arrival_sample = None;
                self.lock_state = PllLockState::Acquiring;
                Ok(PllTickOutput {
                    sequence: event.sequence,
                    source_id: event.source_id,
                    disposition: TickDisposition::TransportUpdated,
                    lock_state: self.lock_state,
                    transport_running: self.transport_running,
                    estimated_bpm: self.estimated_bpm,
                    tick_index: self.tick_index,
                    raw_interval_samples: None,
                    filtered_interval_samples: None,
                    phase_error_ms: self.last_phase_error_ms,
                    frequency_correction_ppm: self.last_correction_ppm,
                })
            }
            ClockMessageKind::Stop => {
                self.transport_running = false;
                self.predicted_next_tick_sample = None;
                self.consecutive_stable_ticks = 0;
                self.lock_state = PllLockState::Holdover;
                self.holdover_entry_count = self.holdover_entry_count.saturating_add(1);
                Ok(PllTickOutput {
                    sequence: event.sequence,
                    source_id: event.source_id,
                    disposition: TickDisposition::TransportUpdated,
                    lock_state: self.lock_state,
                    transport_running: self.transport_running,
                    estimated_bpm: self.estimated_bpm,
                    tick_index: self.tick_index,
                    raw_interval_samples: None,
                    filtered_interval_samples: None,
                    phase_error_ms: self.last_phase_error_ms,
                    frequency_correction_ppm: self.last_correction_ppm,
                })
            }
            ClockMessageKind::SongPositionPointer { midi_beats } => {
                let target_tick = u64::from(midi_beats).saturating_mul(6);
                self.tick_index = target_tick;
                self.continuous_tick_position = target_tick as f64;
                self.predicted_next_tick_sample = None;
                self.last_tick_arrival_sample = None;
                Ok(PllTickOutput {
                    sequence: event.sequence,
                    source_id: event.source_id,
                    disposition: TickDisposition::TransportUpdated,
                    lock_state: self.lock_state,
                    transport_running: self.transport_running,
                    estimated_bpm: self.estimated_bpm,
                    tick_index: self.tick_index,
                    raw_interval_samples: None,
                    filtered_interval_samples: None,
                    phase_error_ms: 0.0,
                    frequency_correction_ppm: 0.0,
                })
            }
            ClockMessageKind::TimingClock => self.process_timing_clock(event),
        }
    }

    fn process_timing_clock(
        &mut self,
        event: MidiClockEvent,
    ) -> Result<PllTickOutput, MidiClockPllError> {
        let arrival = event.arrival_sample;
        let Some(prev_tick) = self.last_tick_arrival_sample else {
            self.last_tick_arrival_sample = Some(arrival);
            self.predicted_next_tick_sample = Some(arrival as f64 + self.tick_period_samples);
            self.lock_state = PllLockState::Acquiring;
            self.tick_index = self.tick_index.saturating_add(1);
            self.continuous_tick_position = self.tick_index as f64;
            if let Some(src) = self.sources.get_mut(&event.source_id) {
                src.info.accepted_ticks = src.info.accepted_ticks.saturating_add(1);
            }
            return Ok(PllTickOutput {
                sequence: event.sequence,
                source_id: event.source_id,
                disposition: TickDisposition::Bootstrap,
                lock_state: self.lock_state,
                transport_running: self.transport_running,
                estimated_bpm: self.estimated_bpm,
                tick_index: self.tick_index,
                raw_interval_samples: None,
                filtered_interval_samples: Some(self.tick_period_samples),
                phase_error_ms: 0.0,
                frequency_correction_ppm: 0.0,
            });
        };

        let raw_interval = arrival.saturating_sub(prev_tick) as f64;
        let min_valid_interval = self.policy.bpm_to_tick_samples(self.policy.max_bpm);
        let max_valid_interval = self.policy.bpm_to_tick_samples(self.policy.min_bpm);

        if raw_interval < min_valid_interval * 0.35 {
            self.suppressed_duplicates = self.suppressed_duplicates.saturating_add(1);
            if let Some(src) = self.sources.get_mut(&event.source_id) {
                src.info.rejected_outliers = src.info.rejected_outliers.saturating_add(1);
            }
            return Ok(PllTickOutput {
                sequence: event.sequence,
                source_id: event.source_id,
                disposition: TickDisposition::DuplicateSuppressed,
                lock_state: self.lock_state,
                transport_running: self.transport_running,
                estimated_bpm: self.estimated_bpm,
                tick_index: self.tick_index,
                raw_interval_samples: Some(raw_interval),
                filtered_interval_samples: self.median_filter.median(),
                phase_error_ms: self.last_phase_error_ms,
                frequency_correction_ppm: self.last_correction_ppm,
            });
        }

        let reference_interval = self
            .median_filter
            .median()
            .unwrap_or(self.tick_period_samples);
        let ratio = if raw_interval > reference_interval {
            raw_interval / reference_interval
        } else {
            reference_interval / raw_interval.max(1.0)
        };

        let window_ready = self.median_filter.len() >= 3;
        let out_of_range =
            raw_interval > max_valid_interval * 1.15 || raw_interval < min_valid_interval * 0.85;
        let is_outlier = out_of_range || (window_ready && ratio > self.policy.outlier_multiplier);

        if is_outlier {
            self.rejected_outliers = self.rejected_outliers.saturating_add(1);
            self.consecutive_unlock_strikes = self.consecutive_unlock_strikes.saturating_add(1);
            if let Some(src) = self.sources.get_mut(&event.source_id) {
                src.info.rejected_outliers = src.info.rejected_outliers.saturating_add(1);
            }
            if self.consecutive_unlock_strikes >= self.policy.unlock_strike_limit
                && self.lock_state == PllLockState::Locked
            {
                self.lock_state = PllLockState::Holdover;
                self.holdover_entry_count = self.holdover_entry_count.saturating_add(1);
                self.consecutive_stable_ticks = 0;
            }
            if raw_interval > max_valid_interval * 1.15 {
                self.last_tick_arrival_sample = Some(arrival);
                self.predicted_next_tick_sample = Some(arrival as f64 + self.tick_period_samples);
            }
            return Ok(PllTickOutput {
                sequence: event.sequence,
                source_id: event.source_id,
                disposition: TickDisposition::OutlierRejected,
                lock_state: self.lock_state,
                transport_running: self.transport_running,
                estimated_bpm: self.estimated_bpm,
                tick_index: self.tick_index,
                raw_interval_samples: Some(raw_interval),
                filtered_interval_samples: Some(reference_interval),
                phase_error_ms: self.last_phase_error_ms,
                frequency_correction_ppm: self.last_correction_ppm,
            });
        }

        self.last_tick_arrival_sample = Some(arrival);
        self.median_filter.push(raw_interval);
        let filtered_interval = self.median_filter.median().unwrap_or(raw_interval);
        let filtered_ms = self.policy.samples_to_ms(filtered_interval);
        self.record_history_ms(filtered_ms);

        let predicted = self
            .predicted_next_tick_sample
            .unwrap_or(prev_tick as f64 + self.tick_period_samples);
        let phase_error_samples = arrival as f64 - predicted;
        let phase_error_ms = self.policy.samples_to_ms(phase_error_samples);
        let abs_phase_err_ms = phase_error_ms.abs();

        self.jitter_sq_sum_ms += abs_phase_err_ms * abs_phase_err_ms;
        self.jitter_sample_count = self.jitter_sample_count.saturating_add(1);
        if abs_phase_err_ms > self.peak_jitter_ms {
            self.peak_jitter_ms = abs_phase_err_ms;
        }

        let dt_sec = raw_interval / f64::from(self.policy.sample_rate_hz);
        let omega_n = 2.0 * core::f64::consts::PI * self.policy.loop_bandwidth_hz;
        let zeta = self.policy.damping_ratio;
        let norm_phase_err = (predicted - arrival as f64) / self.tick_period_samples.max(1.0);
        let kp = 2.0 * zeta * omega_n * dt_sec;
        let ki = omega_n * omega_n * dt_sec * dt_sec;

        let measured_bpm = self
            .policy
            .tick_samples_to_bpm(filtered_interval)
            .clamp(self.policy.min_bpm, self.policy.max_bpm);
        let freq_error_bpm = measured_bpm - self.estimated_bpm;
        self.integrator_bpm_offset = (self.integrator_bpm_offset
            + ki * norm_phase_err * self.estimated_bpm)
            .clamp(-self.policy.max_bpm * 0.25, self.policy.max_bpm * 0.25);

        let desired_bpm = self.estimated_bpm
            + freq_error_bpm * kp.clamp(0.02, 0.85)
            + norm_phase_err * kp.clamp(0.02, 0.50) * self.estimated_bpm * 0.15
            + self.integrator_bpm_offset * 0.10;
        let max_step = self.policy.max_bpm_slew_per_sec * dt_sec.max(0.001);
        let prev_bpm = self.estimated_bpm;
        let clamped_target = desired_bpm.clamp(self.policy.min_bpm, self.policy.max_bpm);
        let next_bpm = (prev_bpm + (clamped_target - prev_bpm).clamp(-max_step, max_step))
            .clamp(self.policy.min_bpm, self.policy.max_bpm);

        self.estimated_bpm = next_bpm;
        self.tick_period_samples = self.policy.bpm_to_tick_samples(next_bpm);
        self.last_correction_ppm = ((next_bpm - prev_bpm) / prev_bpm.max(1.0)) * 1_000_000.0;
        self.last_phase_error_ms = phase_error_ms;
        self.predicted_next_tick_sample = Some(arrival as f64 + self.tick_period_samples);

        self.tick_index = self.tick_index.saturating_add(1);
        self.continuous_tick_position = self.tick_index as f64;
        if let Some(src) = self.sources.get_mut(&event.source_id) {
            src.info.accepted_ticks = src.info.accepted_ticks.saturating_add(1);
        }

        if abs_phase_err_ms <= self.policy.lock_threshold_ms {
            self.consecutive_stable_ticks = self.consecutive_stable_ticks.saturating_add(1);
            self.consecutive_unlock_strikes = 0;
            if self.consecutive_stable_ticks >= self.policy.stable_lock_ticks
                && self.lock_state != PllLockState::Locked
            {
                self.lock_state = PllLockState::Locked;
                self.lock_acquisition_count = self.lock_acquisition_count.saturating_add(1);
            }
        } else {
            self.consecutive_stable_ticks = 0;
            self.consecutive_unlock_strikes = self.consecutive_unlock_strikes.saturating_add(1);
            if self.consecutive_unlock_strikes >= self.policy.unlock_strike_limit
                && self.lock_state == PllLockState::Locked
            {
                self.lock_state = PllLockState::Acquiring;
            }
        }

        Ok(PllTickOutput {
            sequence: event.sequence,
            source_id: event.source_id,
            disposition: TickDisposition::Accepted,
            lock_state: self.lock_state,
            transport_running: self.transport_running,
            estimated_bpm: self.estimated_bpm,
            tick_index: self.tick_index,
            raw_interval_samples: Some(raw_interval),
            filtered_interval_samples: Some(filtered_interval),
            phase_error_ms,
            frequency_correction_ppm: self.last_correction_ppm,
        })
    }

    pub fn advance_audio_block(
        &mut self,
        frames: u64,
    ) -> Result<AudioBlockClockSnapshot, MidiClockPllError> {
        if frames == 0 {
            return Err(MidiClockPllError::ZeroBlockFrames);
        }
        self.engine_sample = self.engine_sample.saturating_add(frames);
        let tick_delta = frames as f64 / self.tick_period_samples.max(1.0);
        if self.transport_running {
            self.continuous_tick_position += tick_delta;
        }

        let mut missed_tick_estimate = 0_u32;
        if let Some(last_tick) = self.last_tick_arrival_sample {
            let elapsed = self.engine_sample.saturating_sub(last_tick) as f64;
            let expected_ticks = elapsed / self.tick_period_samples.max(1.0);
            if expected_ticks > f64::from(self.policy.holdover_timeout_ticks) {
                missed_tick_estimate = expected_ticks.floor() as u32;
                if matches!(
                    self.lock_state,
                    PllLockState::Locked | PllLockState::Acquiring
                ) {
                    self.lock_state = PllLockState::Holdover;
                    self.holdover_entry_count = self.holdover_entry_count.saturating_add(1);
                    self.consecutive_stable_ticks = 0;
                }
            }
        }

        Ok(AudioBlockClockSnapshot {
            engine_sample: self.engine_sample,
            block_frames: frames,
            lock_state: self.lock_state,
            transport_running: self.transport_running,
            estimated_bpm: self.estimated_bpm,
            continuous_tick_position: self.continuous_tick_position,
            missed_tick_estimate,
        })
    }

    pub fn jitter_stats(&self) -> JitterStats {
        if self.jitter_sample_count == 0 {
            return JitterStats::empty();
        }
        let median_interval_samples = self
            .median_filter
            .median()
            .unwrap_or(self.tick_period_samples);
        let mad_samples = self.median_filter.mad(median_interval_samples);
        let rms_ms = (self.jitter_sq_sum_ms / self.jitter_sample_count as f64).sqrt();
        JitterStats {
            sample_count: self.history_intervals_ms.len(),
            median_interval_ms: self.policy.samples_to_ms(median_interval_samples),
            mad_ms: self.policy.samples_to_ms(mad_samples),
            rms_jitter_ms: rms_ms,
            peak_jitter_ms: self.peak_jitter_ms,
            rejected_outliers: self.rejected_outliers,
            suppressed_duplicates: self.suppressed_duplicates,
        }
    }

    pub fn audit_health(&self) -> PllHealthReport {
        let stats = self.jitter_stats();
        let mut warnings = BTreeSet::new();
        let mut score: i32 = 100;

        if self.active_source_id.is_none() {
            warnings.insert("无激活时钟源".to_string());
            score -= 50;
        }
        match self.lock_state {
            PllLockState::Locked => {}
            PllLockState::Acquiring => {
                warnings.insert("锁相环仍在捕获阶段".to_string());
                score -= 15;
            }
            PllLockState::Holdover => {
                warnings.insert("当前处于失锁保持预测状态".to_string());
                score -= 30;
            }
            PllLockState::FreeRunning => {
                warnings.insert("时钟尚未建立同步，自由运行中".to_string());
                score -= 25;
            }
            PllLockState::Fault => {
                warnings.insert("锁相环处于故障状态".to_string());
                score -= 60;
            }
        }
        if stats.rms_jitter_ms > self.policy.lock_threshold_ms {
            warnings.insert("均方根抖动超出锁定阈值".to_string());
            score -= 20;
        }
        if self.rejected_outliers > 0 {
            warnings.insert("检测到离群时钟脉冲并已抑制".to_string());
            score -= (self.rejected_outliers.min(15)) as i32;
        }
        if self.suppressed_duplicates > 0 {
            warnings.insert("检测到重复时钟脉冲并已过滤".to_string());
            score -= (self.suppressed_duplicates.min(10)) as i32;
        }

        PllHealthReport {
            lock_state: self.lock_state,
            active_source_id: self.active_source_id.clone(),
            estimated_bpm: self.estimated_bpm,
            rms_jitter_ms: stats.rms_jitter_ms,
            peak_jitter_ms: stats.peak_jitter_ms,
            rejected_outliers: self.rejected_outliers,
            suppressed_duplicates: self.suppressed_duplicates,
            lock_acquisition_count: self.lock_acquisition_count,
            holdover_entry_count: self.holdover_entry_count,
            health_score: score.clamp(0, 100) as u8,
            warnings,
        }
    }

    pub fn state_fingerprint(&self) -> u64 {
        let mut h = fnv1a_init();
        h = fnv1a_feed_u64(h, self.policy.fingerprint());
        h = fnv1a_feed_u64(h, self.tick_index);
        h = fnv1a_feed_u64(h, self.engine_sample);
        h = fnv1a_feed_u64(h, self.rejected_outliers);
        h = fnv1a_feed_u64(h, self.suppressed_duplicates);
        h = fnv1a_feed_u64(h, self.lock_acquisition_count);
        h = fnv1a_feed_u64(h, self.holdover_entry_count);
        h = fnv1a_feed_f64(h, self.estimated_bpm);
        h = fnv1a_feed_f64(h, self.last_phase_error_ms);
        if let Some(active) = &self.active_source_id {
            h = fnv1a_feed_bytes(h, active.as_bytes());
        }
        h
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StreamEvalSummary {
    pub processed_events: usize,
    pub accepted_ticks: u64,
    pub rejected_outliers: u64,
    pub suppressed_duplicates: u64,
    pub first_lock_sequence: Option<u64>,
    pub final_bpm: f64,
    pub rms_jitter_ms: f64,
    pub peak_jitter_ms: f64,
    pub final_lock_state: PllLockState,
    pub fingerprint: u64,
}

pub fn simulate_clock_stream(
    policy: MidiClockPllPolicy,
    source_kind: ClockSourceKind,
    initial_bpm: f64,
    events: Vec<MidiClockEvent>,
) -> Result<StreamEvalSummary, MidiClockPllError> {
    let mut engine = MidiClockPllEngine::new(policy, initial_bpm)?;
    let mut first_lock_sequence = None;
    let mut accepted_ticks = 0_u64;
    let processed_events = events.len();

    for event in events {
        if !engine.sources.contains_key(&event.source_id) {
            engine.register_source(&event.source_id, source_kind, 100)?;
        }
        let out = engine.process_event(event)?;
        if out.disposition == TickDisposition::Accepted
            || out.disposition == TickDisposition::Bootstrap
        {
            accepted_ticks = accepted_ticks.saturating_add(1);
        }
        if first_lock_sequence.is_none() && out.lock_state == PllLockState::Locked {
            first_lock_sequence = Some(out.sequence);
        }
    }

    let stats = engine.jitter_stats();
    Ok(StreamEvalSummary {
        processed_events,
        accepted_ticks,
        rejected_outliers: stats.rejected_outliers,
        suppressed_duplicates: stats.suppressed_duplicates,
        first_lock_sequence,
        final_bpm: engine.estimated_bpm(),
        rms_jitter_ms: stats.rms_jitter_ms,
        peak_jitter_ms: stats.peak_jitter_ms,
        final_lock_state: engine.lock_state(),
        fingerprint: engine.state_fingerprint(),
    })
}

#[cfg(test)]
mod tests;
