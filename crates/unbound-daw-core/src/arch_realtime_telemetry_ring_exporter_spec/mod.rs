use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};

const NS_PER_SECOND: u64 = 1_000_000_000;
const NS_PER_MICROSECOND: f64 = 1_000.0;
const BPS_SCALE: u64 = 10_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_BUFFER_FRAMES: u32 = 16;
const MAX_BUFFER_FRAMES: u32 = 8_192;
const MIN_RING_CAPACITY: usize = 8;
const MAX_RING_CAPACITY: usize = 65_536;
const MIN_WINDOW_SIZE: usize = 4;
const MAX_WINDOW_SIZE: usize = 16_384;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TelemetryError {
    InvalidSampleRate { sample_rate_hz: u32 },
    InvalidBufferFrames { buffer_frames: u32 },
    InvalidRingCapacity { capacity: usize },
    InvalidWindowSize { window_size: usize },
    InvalidThrottleConfig { detail: String },
    InvalidAlertThresholds { detail: String },
    NonMonotonicSequence { previous: u64, current: u64 },
    NonMonotonicTimestamp { previous_ns: u64, current_ns: u64 },
    InvalidBatchLimit { max_events: usize },
    ZeroBudgetDuration,
}

impl TelemetryError {
    pub fn error_code(&self) -> u16 {
        match self {
            Self::InvalidSampleRate { .. } => 7001,
            Self::InvalidBufferFrames { .. } => 7002,
            Self::InvalidRingCapacity { .. } => 7003,
            Self::InvalidWindowSize { .. } => 7004,
            Self::InvalidThrottleConfig { .. } => 7005,
            Self::InvalidAlertThresholds { .. } => 7006,
            Self::NonMonotonicSequence { .. } => 7007,
            Self::NonMonotonicTimestamp { .. } => 7008,
            Self::InvalidBatchLimit { .. } => 7009,
            Self::ZeroBudgetDuration => 7010,
        }
    }
}

impl fmt::Display for TelemetryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => write!(
                f,
                "采样率配置无效：{} 赫兹，允许范围为 {} 至 {} 赫兹",
                sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
            ),
            Self::InvalidBufferFrames { buffer_frames } => write!(
                f,
                "音频缓冲帧数无效：{} 帧，允许范围为 {} 至 {} 帧",
                buffer_frames, MIN_BUFFER_FRAMES, MAX_BUFFER_FRAMES
            ),
            Self::InvalidRingCapacity { capacity } => write!(
                f,
                "环形遥测队列容量无效：{}，必须为 {} 至 {} 之间的二次幂",
                capacity, MIN_RING_CAPACITY, MAX_RING_CAPACITY
            ),
            Self::InvalidWindowSize { window_size } => write!(
                f,
                "滑动窗口样本容量无效：{}，允许范围为 {} 至 {}",
                window_size, MIN_WINDOW_SIZE, MAX_WINDOW_SIZE
            ),
            Self::InvalidThrottleConfig { detail } => {
                write!(f, "采样降频节流策略配置无效：{}", detail)
            }
            Self::InvalidAlertThresholds { detail } => {
                write!(f, "告警阈值分级配置无效：{}", detail)
            }
            Self::NonMonotonicSequence { previous, current } => write!(
                f,
                "回调序号未严格单调递增：上次序号为 {}，当前序号为 {}",
                previous, current
            ),
            Self::NonMonotonicTimestamp {
                previous_ns,
                current_ns,
            } => write!(
                f,
                "回调时间戳发生倒退：上次时间戳为 {} 纳秒，当前时间戳为 {} 纳秒",
                previous_ns, current_ns
            ),
            Self::InvalidBatchLimit { max_events } => {
                write!(f, "批量拉取事件上限无效：{}，必须大于零", max_events)
            }
            Self::ZeroBudgetDuration => write!(f, "计算所得音频回调周期预算为零纳秒，无法继续统计"),
        }
    }
}

impl std::error::Error for TelemetryError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioBudgetConfig {
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
}

impl AudioBudgetConfig {
    pub fn new(sample_rate_hz: u32, buffer_frames: u32) -> Result<Self, TelemetryError> {
        let cfg = Self {
            sample_rate_hz,
            buffer_frames,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), TelemetryError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(TelemetryError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.buffer_frames < MIN_BUFFER_FRAMES || self.buffer_frames > MAX_BUFFER_FRAMES {
            return Err(TelemetryError::InvalidBufferFrames {
                buffer_frames: self.buffer_frames,
            });
        }
        if self.period_budget_ns() == 0 {
            return Err(TelemetryError::ZeroBudgetDuration);
        }
        Ok(())
    }

    pub fn period_budget_ns(&self) -> u64 {
        if self.sample_rate_hz == 0 {
            return 0;
        }
        let numerator = (self.buffer_frames as u128) * (NS_PER_SECOND as u128);
        let denominator = self.sample_rate_hz as u128;
        (numerator / denominator) as u64
    }

    pub fn period_budget_us(&self) -> f64 {
        (self.period_budget_ns() as f64) / NS_PER_MICROSECOND
    }

    pub fn compute_load_bps(&self, duration_ns: u64) -> u32 {
        let budget = self.period_budget_ns();
        if budget == 0 {
            return u32::MAX;
        }
        let scaled = (duration_ns as u128)
            .saturating_mul(BPS_SCALE as u128)
            .saturating_add((budget as u128) / 2)
            / (budget as u128);
        if scaled > (u32::MAX as u128) {
            u32::MAX
        } else {
            scaled as u32
        }
    }

    pub fn compute_load_percent(&self, duration_ns: u64) -> f64 {
        (self.compute_load_bps(duration_ns) as f64) / 100.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum XRunKind {
    None,
    Underrun,
    Overrun,
    DeadlineMiss,
    DriverReset,
}

impl XRunKind {
    pub fn is_fault(self) -> bool {
        !matches!(self, Self::None)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "正常",
            Self::Underrun => "输出欠载",
            Self::Overrun => "输入过载",
            Self::DeadlineMiss => "回调超时",
            Self::DriverReset => "驱动重置",
        }
    }

    fn to_u8(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Underrun => 1,
            Self::Overrun => 2,
            Self::DeadlineMiss => 3,
            Self::DriverReset => 4,
        }
    }

    fn from_u8(raw: u8) -> Self {
        match raw {
            1 => Self::Underrun,
            2 => Self::Overrun,
            3 => Self::DeadlineMiss,
            4 => Self::DriverReset,
            _ => Self::None,
        }
    }

    fn index(self) -> usize {
        self.to_u8() as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CallbackTimingInput {
    pub sequence_id: u64,
    pub timestamp_ns: u64,
    pub duration_ns: u64,
    pub jitter_ns: i64,
    pub active_voices: u16,
    pub active_nodes: u16,
    pub reported_xrun: XRunKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CallbackSample {
    pub sequence_id: u64,
    pub timestamp_ns: u64,
    pub duration_ns: u64,
    pub budget_ns: u64,
    pub load_bps: u32,
    pub jitter_ns: i64,
    pub active_voices: u16,
    pub active_nodes: u16,
    pub xrun_kind: XRunKind,
}

impl CallbackSample {
    pub fn from_input(
        budget: &AudioBudgetConfig,
        input: CallbackTimingInput,
    ) -> Result<Self, TelemetryError> {
        budget.validate()?;
        let budget_ns = budget.period_budget_ns();
        let load_bps = budget.compute_load_bps(input.duration_ns);
        let xrun_kind = if input.reported_xrun.is_fault() {
            input.reported_xrun
        } else if input.duration_ns > budget_ns {
            XRunKind::DeadlineMiss
        } else {
            XRunKind::None
        };
        Ok(Self {
            sequence_id: input.sequence_id,
            timestamp_ns: input.timestamp_ns,
            duration_ns: input.duration_ns,
            budget_ns,
            load_bps,
            jitter_ns: input.jitter_ns,
            active_voices: input.active_voices,
            active_nodes: input.active_nodes,
            xrun_kind,
        })
    }

    pub fn duration_us(&self) -> f64 {
        (self.duration_ns as f64) / NS_PER_MICROSECOND
    }

    pub fn budget_us(&self) -> f64 {
        (self.budget_ns as f64) / NS_PER_MICROSECOND
    }

    pub fn load_percent(&self) -> f64 {
        (self.load_bps as f64) / 100.0
    }

    pub fn is_over_budget(&self) -> bool {
        self.duration_ns > self.budget_ns
    }

    fn zeroed() -> Self {
        Self {
            sequence_id: 0,
            timestamp_ns: 0,
            duration_ns: 0,
            budget_ns: 1,
            load_bps: 0,
            jitter_ns: 0,
            active_voices: 0,
            active_nodes: 0,
            xrun_kind: XRunKind::None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuantileSummary {
    pub sample_count: usize,
    pub min_duration_ns: u64,
    pub mean_duration_ns: u64,
    pub p50_duration_ns: u64,
    pub p95_duration_ns: u64,
    pub p99_duration_ns: u64,
    pub max_duration_ns: u64,
    pub mean_load_bps: u32,
    pub p50_load_bps: u32,
    pub p95_load_bps: u32,
    pub p99_load_bps: u32,
    pub max_load_bps: u32,
}

impl QuantileSummary {
    pub fn empty() -> Self {
        Self {
            sample_count: 0,
            min_duration_ns: 0,
            mean_duration_ns: 0,
            p50_duration_ns: 0,
            p95_duration_ns: 0,
            p99_duration_ns: 0,
            max_duration_ns: 0,
            mean_load_bps: 0,
            p50_load_bps: 0,
            p95_load_bps: 0,
            p99_load_bps: 0,
            max_load_bps: 0,
        }
    }

    pub fn p50_duration_us(&self) -> f64 {
        (self.p50_duration_ns as f64) / NS_PER_MICROSECOND
    }

    pub fn p95_duration_us(&self) -> f64 {
        (self.p95_duration_ns as f64) / NS_PER_MICROSECOND
    }

    pub fn p99_duration_us(&self) -> f64 {
        (self.p99_duration_ns as f64) / NS_PER_MICROSECOND
    }

    pub fn mean_duration_us(&self) -> f64 {
        (self.mean_duration_ns as f64) / NS_PER_MICROSECOND
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XRunWindowStats {
    pub total_xruns: u64,
    pub window_xruns: u64,
    pub consecutive_xruns: u64,
    pub max_consecutive_xruns: u64,
    pub last_xrun_seq: Option<u64>,
    pub last_xrun_timestamp_ns: Option<u64>,
    pub total_by_kind: BTreeMap<XRunKind, u64>,
    pub window_by_kind: BTreeMap<XRunKind, u64>,
}

#[derive(Debug, Clone)]
pub struct SlidingWindowTracker {
    capacity: usize,
    buffer: Vec<CallbackSample>,
    write_pos: usize,
    filled: usize,
    total_callbacks: u64,
    over_budget_callbacks: u64,
    max_abs_jitter_ns: u64,
    total_xruns: u64,
    consecutive_xruns: u64,
    max_consecutive_xruns: u64,
    last_xrun_seq: Option<u64>,
    last_xrun_timestamp_ns: Option<u64>,
    total_xruns_by_kind: [u64; 5],
    window_xruns_by_kind: [u64; 5],
}

impl SlidingWindowTracker {
    pub fn new(window_size: usize) -> Result<Self, TelemetryError> {
        if window_size < MIN_WINDOW_SIZE || window_size > MAX_WINDOW_SIZE {
            return Err(TelemetryError::InvalidWindowSize { window_size });
        }
        Ok(Self {
            capacity: window_size,
            buffer: vec![CallbackSample::zeroed(); window_size],
            write_pos: 0,
            filled: 0,
            total_callbacks: 0,
            over_budget_callbacks: 0,
            max_abs_jitter_ns: 0,
            total_xruns: 0,
            consecutive_xruns: 0,
            max_consecutive_xruns: 0,
            last_xrun_seq: None,
            last_xrun_timestamp_ns: None,
            total_xruns_by_kind: [0; 5],
            window_xruns_by_kind: [0; 5],
        })
    }

    pub fn window_capacity(&self) -> usize {
        self.capacity
    }

    pub fn sample_count(&self) -> usize {
        self.filled
    }

    pub fn total_callbacks(&self) -> u64 {
        self.total_callbacks
    }

    pub fn over_budget_callbacks(&self) -> u64 {
        self.over_budget_callbacks
    }

    pub fn max_abs_jitter_ns(&self) -> u64 {
        self.max_abs_jitter_ns
    }

    pub fn record(&mut self, sample: CallbackSample) {
        if self.filled == self.capacity {
            let evicted = self.buffer[self.write_pos];
            if evicted.xrun_kind.is_fault() {
                let idx = evicted.xrun_kind.index();
                self.window_xruns_by_kind[idx] = self.window_xruns_by_kind[idx].saturating_sub(1);
            }
        } else {
            self.filled += 1;
        }

        self.buffer[self.write_pos] = sample;
        self.write_pos = (self.write_pos + 1) % self.capacity;

        self.total_callbacks = self.total_callbacks.saturating_add(1);
        if sample.is_over_budget() {
            self.over_budget_callbacks = self.over_budget_callbacks.saturating_add(1);
        }

        let abs_jitter = sample.jitter_ns.unsigned_abs();
        if abs_jitter > self.max_abs_jitter_ns {
            self.max_abs_jitter_ns = abs_jitter;
        }

        if sample.xrun_kind.is_fault() {
            let idx = sample.xrun_kind.index();
            self.total_xruns = self.total_xruns.saturating_add(1);
            self.total_xruns_by_kind[idx] = self.total_xruns_by_kind[idx].saturating_add(1);
            self.window_xruns_by_kind[idx] = self.window_xruns_by_kind[idx].saturating_add(1);
            self.consecutive_xruns = self.consecutive_xruns.saturating_add(1);
            if self.consecutive_xruns > self.max_consecutive_xruns {
                self.max_consecutive_xruns = self.consecutive_xruns;
            }
            self.last_xrun_seq = Some(sample.sequence_id);
            self.last_xrun_timestamp_ns = Some(sample.timestamp_ns);
        } else {
            self.consecutive_xruns = 0;
        }
    }

    pub fn window_xrun_count(&self) -> u64 {
        self.window_xruns_by_kind[1]
            .saturating_add(self.window_xruns_by_kind[2])
            .saturating_add(self.window_xruns_by_kind[3])
            .saturating_add(self.window_xruns_by_kind[4])
    }

    pub fn compute_quantiles(&self) -> QuantileSummary {
        if self.filled == 0 {
            return QuantileSummary::empty();
        }
        let mut durations = Vec::with_capacity(self.filled);
        let mut loads = Vec::with_capacity(self.filled);
        let mut duration_sum: u128 = 0;
        let mut load_sum: u128 = 0;

        for slot in &self.buffer[..self.filled] {
            durations.push(slot.duration_ns);
            loads.push(slot.load_bps);
            duration_sum = duration_sum.saturating_add(slot.duration_ns as u128);
            load_sum = load_sum.saturating_add(slot.load_bps as u128);
        }

        durations.sort_unstable();
        loads.sort_unstable();

        let count = self.filled;
        let mean_duration_ns = (duration_sum / (count as u128)) as u64;
        let mean_load_bps = (load_sum / (count as u128)) as u32;

        QuantileSummary {
            sample_count: count,
            min_duration_ns: durations[0],
            mean_duration_ns,
            p50_duration_ns: nearest_rank_u64(&durations, 50),
            p95_duration_ns: nearest_rank_u64(&durations, 95),
            p99_duration_ns: nearest_rank_u64(&durations, 99),
            max_duration_ns: durations[count - 1],
            mean_load_bps,
            p50_load_bps: nearest_rank_u32(&loads, 50),
            p95_load_bps: nearest_rank_u32(&loads, 95),
            p99_load_bps: nearest_rank_u32(&loads, 99),
            max_load_bps: loads[count - 1],
        }
    }

    pub fn xrun_stats(&self) -> XRunWindowStats {
        let mut total_by_kind = BTreeMap::new();
        let mut window_by_kind = BTreeMap::new();
        let fault_kinds = [
            XRunKind::Underrun,
            XRunKind::Overrun,
            XRunKind::DeadlineMiss,
            XRunKind::DriverReset,
        ];
        for kind in fault_kinds {
            let idx = kind.index();
            if self.total_xruns_by_kind[idx] > 0 {
                total_by_kind.insert(kind, self.total_xruns_by_kind[idx]);
            }
            if self.window_xruns_by_kind[idx] > 0 {
                window_by_kind.insert(kind, self.window_xruns_by_kind[idx]);
            }
        }
        XRunWindowStats {
            total_xruns: self.total_xruns,
            window_xruns: self.window_xrun_count(),
            consecutive_xruns: self.consecutive_xruns,
            max_consecutive_xruns: self.max_consecutive_xruns,
            last_xrun_seq: self.last_xrun_seq,
            last_xrun_timestamp_ns: self.last_xrun_timestamp_ns,
            total_by_kind,
            window_by_kind,
        }
    }

    pub fn reset(&mut self) {
        self.write_pos = 0;
        self.filled = 0;
        self.total_callbacks = 0;
        self.over_budget_callbacks = 0;
        self.max_abs_jitter_ns = 0;
        self.total_xruns = 0;
        self.consecutive_xruns = 0;
        self.max_consecutive_xruns = 0;
        self.last_xrun_seq = None;
        self.last_xrun_timestamp_ns = None;
        self.total_xruns_by_kind = [0; 5];
        self.window_xruns_by_kind = [0; 5];
    }
}

fn nearest_rank_index(len: usize, percentile: usize) -> usize {
    if len <= 1 {
        return 0;
    }
    let numerator = len.saturating_mul(percentile);
    let rank = numerator.div_ceil(100);
    let clamped = rank.max(1).min(len);
    clamped - 1
}

fn nearest_rank_u64(sorted: &[u64], percentile: usize) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    sorted[nearest_rank_index(sorted.len(), percentile)]
}

fn nearest_rank_u32(sorted: &[u32], percentile: usize) -> u32 {
    if sorted.is_empty() {
        return 0;
    }
    sorted[nearest_rank_index(sorted.len(), percentile)]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlertLevel {
    Normal,
    Elevated,
    Warning,
    Critical,
}

impl AlertLevel {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Normal => "正常",
            Self::Elevated => "偏高",
            Self::Warning => "告警",
            Self::Critical => "严重",
        }
    }

    fn to_u8(self) -> u8 {
        match self {
            Self::Normal => 0,
            Self::Elevated => 1,
            Self::Warning => 2,
            Self::Critical => 3,
        }
    }

    fn from_u8(raw: u8) -> Self {
        match raw {
            1 => Self::Elevated,
            2 => Self::Warning,
            3 => Self::Critical,
            _ => Self::Normal,
        }
    }

    fn index(self) -> usize {
        self.to_u8() as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlertReason {
    InstantLoadElevated,
    InstantLoadWarning,
    InstantLoadCritical,
    WindowP95LoadWarning,
    WindowP99LoadCritical,
    WindowXRunWarning,
    WindowXRunCritical,
    RingDropRateWarning,
    RingDropRateCritical,
    SustainedOverBudget,
}

impl AlertReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::InstantLoadElevated => "单次回调负载偏高",
            Self::InstantLoadWarning => "单次回调负载达到告警阈值",
            Self::InstantLoadCritical => "单次回调负载达到严重阈值",
            Self::WindowP95LoadWarning => "滑动窗口九十五分位负载超限",
            Self::WindowP99LoadCritical => "滑动窗口九十九分位负载严重超限",
            Self::WindowXRunWarning => "滑动窗口内出现欠载或过载事件",
            Self::WindowXRunCritical => "滑动窗口内欠载或过载事件频发",
            Self::RingDropRateWarning => "遥测环形队列丢弃率偏高",
            Self::RingDropRateCritical => "遥测环形队列丢弃率严重超限",
            Self::SustainedOverBudget => "连续音频回调超出周期预算",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlertThresholds {
    pub elevated_load_bps: u32,
    pub warning_load_bps: u32,
    pub critical_load_bps: u32,
    pub warning_p95_load_bps: u32,
    pub critical_p99_load_bps: u32,
    pub warning_xrun_window_count: u64,
    pub critical_xrun_window_count: u64,
    pub warning_drop_rate_bps: u32,
    pub critical_drop_rate_bps: u32,
    pub hysteresis_bps: u32,
    pub deescalation_hold_callbacks: u64,
    pub sustained_over_budget_streak: u64,
}

impl AlertThresholds {
    pub fn default_realtime() -> Self {
        Self {
            elevated_load_bps: 6_000,
            warning_load_bps: 8_000,
            critical_load_bps: 9_500,
            warning_p95_load_bps: 8_500,
            critical_p99_load_bps: 10_000,
            warning_xrun_window_count: 1,
            critical_xrun_window_count: 3,
            warning_drop_rate_bps: 100,
            critical_drop_rate_bps: 500,
            hysteresis_bps: 300,
            deescalation_hold_callbacks: 4,
            sustained_over_budget_streak: 2,
        }
    }

    pub fn validate(&self) -> Result<(), TelemetryError> {
        if self.elevated_load_bps == 0 {
            return Err(TelemetryError::InvalidAlertThresholds {
                detail: String::from("偏高负载阈值必须大于零"),
            });
        }
        if self.elevated_load_bps >= self.warning_load_bps
            || self.warning_load_bps >= self.critical_load_bps
        {
            return Err(TelemetryError::InvalidAlertThresholds {
                detail: String::from("瞬时负载阈值必须满足偏高小于告警且告警小于严重"),
            });
        }
        if self.warning_p95_load_bps >= self.critical_p99_load_bps {
            return Err(TelemetryError::InvalidAlertThresholds {
                detail: String::from("窗口九十五分位告警阈值必须小于九十九分位严重阈值"),
            });
        }
        if self.warning_xrun_window_count == 0
            || self.warning_xrun_window_count >= self.critical_xrun_window_count
        {
            return Err(TelemetryError::InvalidAlertThresholds {
                detail: String::from("窗口欠载过载阈值必须大于零且告警值小于严重值"),
            });
        }
        if self.warning_drop_rate_bps == 0
            || self.warning_drop_rate_bps >= self.critical_drop_rate_bps
            || self.critical_drop_rate_bps > (BPS_SCALE as u32)
        {
            return Err(TelemetryError::InvalidAlertThresholds {
                detail: String::from("队列丢弃率阈值必须满足告警小于严重且不超过一万基点"),
            });
        }
        if self.hysteresis_bps >= self.elevated_load_bps {
            return Err(TelemetryError::InvalidAlertThresholds {
                detail: String::from("滞回带宽必须小于偏高负载阈值"),
            });
        }
        if self.deescalation_hold_callbacks == 0 {
            return Err(TelemetryError::InvalidAlertThresholds {
                detail: String::from("告警降级保持周期数必须大于零"),
            });
        }
        if self.sustained_over_budget_streak == 0 {
            return Err(TelemetryError::InvalidAlertThresholds {
                detail: String::from("连续超预算告警阈值必须大于零"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlertEvaluation {
    pub previous_level: AlertLevel,
    pub current_level: AlertLevel,
    pub transitioned: bool,
    pub reasons: BTreeSet<AlertReason>,
    pub deescalation_streak: u64,
    pub summary_zh: String,
}

#[derive(Debug, Clone)]
pub struct AlertStateMachine {
    thresholds: AlertThresholds,
    current_level: AlertLevel,
    deescalation_streak: u64,
    over_budget_streak: u64,
    transitions_total: u64,
    level_callbacks: [u64; 4],
    last_reasons: BTreeSet<AlertReason>,
}

impl AlertStateMachine {
    pub fn new(thresholds: AlertThresholds) -> Result<Self, TelemetryError> {
        thresholds.validate()?;
        Ok(Self {
            thresholds,
            current_level: AlertLevel::Normal,
            deescalation_streak: 0,
            over_budget_streak: 0,
            transitions_total: 0,
            level_callbacks: [0; 4],
            last_reasons: BTreeSet::new(),
        })
    }

    pub fn current_level(&self) -> AlertLevel {
        self.current_level
    }

    pub fn transitions_total(&self) -> u64 {
        self.transitions_total
    }

    pub fn level_callbacks_map(&self) -> BTreeMap<AlertLevel, u64> {
        let mut out = BTreeMap::new();
        let all = [
            AlertLevel::Normal,
            AlertLevel::Elevated,
            AlertLevel::Warning,
            AlertLevel::Critical,
        ];
        for level in all {
            out.insert(level, self.level_callbacks[level.index()]);
        }
        out
    }

    pub fn last_reasons(&self) -> BTreeSet<AlertReason> {
        self.last_reasons.clone()
    }

    pub fn evaluate(
        &mut self,
        sample: &CallbackSample,
        quantiles: &QuantileSummary,
        window_xruns: u64,
        drop_rate_bps: u32,
    ) -> AlertEvaluation {
        if sample.is_over_budget() {
            self.over_budget_streak = self.over_budget_streak.saturating_add(1);
        } else {
            self.over_budget_streak = 0;
        }

        let mut reasons = BTreeSet::new();
        let mut raw_level = AlertLevel::Normal;

        if sample.load_bps >= self.thresholds.critical_load_bps {
            raw_level = raw_level.max(AlertLevel::Critical);
            reasons.insert(AlertReason::InstantLoadCritical);
        } else if sample.load_bps >= self.thresholds.warning_load_bps {
            raw_level = raw_level.max(AlertLevel::Warning);
            reasons.insert(AlertReason::InstantLoadWarning);
        } else if sample.load_bps >= self.thresholds.elevated_load_bps {
            raw_level = raw_level.max(AlertLevel::Elevated);
            reasons.insert(AlertReason::InstantLoadElevated);
        }

        if quantiles.sample_count > 0 {
            if quantiles.p99_load_bps >= self.thresholds.critical_p99_load_bps {
                raw_level = raw_level.max(AlertLevel::Critical);
                reasons.insert(AlertReason::WindowP99LoadCritical);
            }
            if quantiles.p95_load_bps >= self.thresholds.warning_p95_load_bps {
                raw_level = raw_level.max(AlertLevel::Warning);
                reasons.insert(AlertReason::WindowP95LoadWarning);
            }
        }

        if window_xruns >= self.thresholds.critical_xrun_window_count {
            raw_level = raw_level.max(AlertLevel::Critical);
            reasons.insert(AlertReason::WindowXRunCritical);
        } else if window_xruns >= self.thresholds.warning_xrun_window_count {
            raw_level = raw_level.max(AlertLevel::Warning);
            reasons.insert(AlertReason::WindowXRunWarning);
        }

        if drop_rate_bps >= self.thresholds.critical_drop_rate_bps {
            raw_level = raw_level.max(AlertLevel::Critical);
            reasons.insert(AlertReason::RingDropRateCritical);
        } else if drop_rate_bps >= self.thresholds.warning_drop_rate_bps {
            raw_level = raw_level.max(AlertLevel::Warning);
            reasons.insert(AlertReason::RingDropRateWarning);
        }

        if self.over_budget_streak >= self.thresholds.sustained_over_budget_streak {
            raw_level = raw_level.max(AlertLevel::Critical);
            reasons.insert(AlertReason::SustainedOverBudget);
        }

        let previous_level = self.current_level;
        let next_level = if raw_level >= self.current_level {
            self.deescalation_streak = 0;
            raw_level
        } else {
            let can_step_down = self.below_hysteresis_floor(sample.load_bps, self.current_level);
            if can_step_down {
                self.deescalation_streak = self.deescalation_streak.saturating_add(1);
                if self.deescalation_streak >= self.thresholds.deescalation_hold_callbacks {
                    self.deescalation_streak = 0;
                    raw_level
                } else {
                    self.current_level
                }
            } else {
                self.deescalation_streak = 0;
                self.current_level
            }
        };

        let transitioned = next_level != previous_level;
        if transitioned {
            self.transitions_total = self.transitions_total.saturating_add(1);
        }
        self.current_level = next_level;
        self.level_callbacks[next_level.index()] =
            self.level_callbacks[next_level.index()].saturating_add(1);
        self.last_reasons = reasons.clone();

        let summary_zh = build_alert_summary_zh(next_level, &reasons);
        AlertEvaluation {
            previous_level,
            current_level: next_level,
            transitioned,
            reasons,
            deescalation_streak: self.deescalation_streak,
            summary_zh,
        }
    }

    pub fn reset(&mut self) {
        self.current_level = AlertLevel::Normal;
        self.deescalation_streak = 0;
        self.over_budget_streak = 0;
        self.transitions_total = 0;
        self.level_callbacks = [0; 4];
        self.last_reasons.clear();
    }

    fn below_hysteresis_floor(&self, load_bps: u32, active_level: AlertLevel) -> bool {
        let floor = match active_level {
            AlertLevel::Normal => 0,
            AlertLevel::Elevated => self
                .thresholds
                .elevated_load_bps
                .saturating_sub(self.thresholds.hysteresis_bps),
            AlertLevel::Warning => self
                .thresholds
                .warning_load_bps
                .saturating_sub(self.thresholds.hysteresis_bps),
            AlertLevel::Critical => self
                .thresholds
                .critical_load_bps
                .saturating_sub(self.thresholds.hysteresis_bps),
        };
        load_bps <= floor
    }
}

fn build_alert_summary_zh(level: AlertLevel, reasons: &BTreeSet<AlertReason>) -> String {
    if reasons.is_empty() {
        return format!("实时音频遥测状态：{}", level.label_zh());
    }
    let mut labels = Vec::with_capacity(reasons.len());
    for reason in reasons {
        labels.push(reason.label_zh());
    }
    format!(
        "实时音频遥测状态：{}（触发原因：{}）",
        level.label_zh(),
        labels.join("、")
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThrottleMode {
    Disabled,
    Stride {
        every_n_callbacks: u64,
    },
    MinIntervalNs {
        min_interval_ns: u64,
    },
    AdaptiveLoad {
        normal_stride: u64,
        elevated_load_bps: u32,
        elevated_stride: u64,
        critical_load_bps: u32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThrottleConfig {
    pub mode: ThrottleMode,
    pub bypass_on_xrun: bool,
    pub bypass_on_alert_change: bool,
    pub summary_after_skips: u64,
}

impl ThrottleConfig {
    pub fn disabled() -> Self {
        Self {
            mode: ThrottleMode::Disabled,
            bypass_on_xrun: true,
            bypass_on_alert_change: true,
            summary_after_skips: 0,
        }
    }

    pub fn validate(&self) -> Result<(), TelemetryError> {
        match self.mode {
            ThrottleMode::Disabled => Ok(()),
            ThrottleMode::Stride { every_n_callbacks } => {
                if every_n_callbacks == 0 {
                    return Err(TelemetryError::InvalidThrottleConfig {
                        detail: String::from("固定步长降频间隔必须大于零"),
                    });
                }
                Ok(())
            }
            ThrottleMode::MinIntervalNs { min_interval_ns } => {
                if min_interval_ns == 0 {
                    return Err(TelemetryError::InvalidThrottleConfig {
                        detail: String::from("最小时间间隔节流阈值必须大于零纳秒"),
                    });
                }
                Ok(())
            }
            ThrottleMode::AdaptiveLoad {
                normal_stride,
                elevated_load_bps,
                elevated_stride,
                critical_load_bps,
            } => {
                if normal_stride == 0 || elevated_stride == 0 {
                    return Err(TelemetryError::InvalidThrottleConfig {
                        detail: String::from("自适应降频步长必须大于零"),
                    });
                }
                if elevated_stride > normal_stride {
                    return Err(TelemetryError::InvalidThrottleConfig {
                        detail: String::from("高负载采样步长不得大于常规负载采样步长"),
                    });
                }
                if elevated_load_bps == 0 || elevated_load_bps >= critical_load_bps {
                    return Err(TelemetryError::InvalidThrottleConfig {
                        detail: String::from("自适应降频高负载阈值必须大于零且小于严重负载阈值"),
                    });
                }
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThrottleDecision {
    EmitDirect,
    EmitBypassed,
    EmitSummary,
    Skip,
}

#[derive(Debug, Clone)]
pub struct ThrottleController {
    config: ThrottleConfig,
    callbacks_since_emit: u64,
    last_emit_timestamp_ns: Option<u64>,
    skipped_since_emit: u64,
    peak_skipped_duration_ns: u64,
    peak_skipped_load_bps: u32,
    total_skipped: u64,
}

impl ThrottleController {
    pub fn new(config: ThrottleConfig) -> Result<Self, TelemetryError> {
        config.validate()?;
        Ok(Self {
            config,
            callbacks_since_emit: 0,
            last_emit_timestamp_ns: None,
            skipped_since_emit: 0,
            peak_skipped_duration_ns: 0,
            peak_skipped_load_bps: 0,
            total_skipped: 0,
        })
    }

    pub fn total_skipped(&self) -> u64 {
        self.total_skipped
    }

    pub fn peak_skipped_duration_ns(&self) -> u64 {
        self.peak_skipped_duration_ns
    }

    pub fn peak_skipped_load_bps(&self) -> u32 {
        self.peak_skipped_load_bps
    }

    pub fn decide(
        &mut self,
        sample: &CallbackSample,
        alert_transitioned: bool,
    ) -> ThrottleDecision {
        let bypass = (self.config.bypass_on_xrun && sample.xrun_kind.is_fault())
            || (self.config.bypass_on_alert_change && alert_transitioned);
        if bypass {
            self.mark_emitted(sample.timestamp_ns);
            return ThrottleDecision::EmitBypassed;
        }

        let allow = match self.config.mode {
            ThrottleMode::Disabled => true,
            ThrottleMode::Stride { every_n_callbacks } => {
                if self.last_emit_timestamp_ns.is_none() {
                    true
                } else {
                    self.callbacks_since_emit.saturating_add(1) >= every_n_callbacks
                }
            }
            ThrottleMode::MinIntervalNs { min_interval_ns } => match self.last_emit_timestamp_ns {
                None => true,
                Some(last_ts) => sample.timestamp_ns.saturating_sub(last_ts) >= min_interval_ns,
            },
            ThrottleMode::AdaptiveLoad {
                normal_stride,
                elevated_load_bps,
                elevated_stride,
                critical_load_bps,
            } => {
                if sample.load_bps >= critical_load_bps || self.last_emit_timestamp_ns.is_none() {
                    true
                } else {
                    let active_stride = if sample.load_bps >= elevated_load_bps {
                        elevated_stride
                    } else {
                        normal_stride
                    };
                    self.callbacks_since_emit.saturating_add(1) >= active_stride
                }
            }
        };

        if allow {
            let decision = if self.skipped_since_emit > 0
                && self.config.summary_after_skips > 0
                && self.skipped_since_emit >= self.config.summary_after_skips
            {
                ThrottleDecision::EmitSummary
            } else {
                ThrottleDecision::EmitDirect
            };
            self.mark_emitted(sample.timestamp_ns);
            decision
        } else {
            self.callbacks_since_emit = self.callbacks_since_emit.saturating_add(1);
            self.skipped_since_emit = self.skipped_since_emit.saturating_add(1);
            self.total_skipped = self.total_skipped.saturating_add(1);
            if sample.duration_ns > self.peak_skipped_duration_ns {
                self.peak_skipped_duration_ns = sample.duration_ns;
            }
            if sample.load_bps > self.peak_skipped_load_bps {
                self.peak_skipped_load_bps = sample.load_bps;
            }
            ThrottleDecision::Skip
        }
    }

    pub fn reset(&mut self) {
        self.callbacks_since_emit = 0;
        self.last_emit_timestamp_ns = None;
        self.skipped_since_emit = 0;
        self.peak_skipped_duration_ns = 0;
        self.peak_skipped_load_bps = 0;
        self.total_skipped = 0;
    }

    fn mark_emitted(&mut self, timestamp_ns: u64) {
        self.callbacks_since_emit = 0;
        self.last_emit_timestamp_ns = Some(timestamp_ns);
        self.skipped_since_emit = 0;
        self.peak_skipped_duration_ns = 0;
        self.peak_skipped_load_bps = 0;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TelemetryEventKind {
    CallbackTiming,
    XRunDetected,
    AlertTransition,
    ThrottleSummary,
    RingOverflowMarker,
}

impl TelemetryEventKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::CallbackTiming => "常规回调遥测",
            Self::XRunDetected => "欠载过载故障事件",
            Self::AlertTransition => "告警等级跃迁事件",
            Self::ThrottleSummary => "降频窗口聚合摘要",
            Self::RingOverflowMarker => "队列溢出恢复标记",
        }
    }

    fn to_u8(self) -> u8 {
        match self {
            Self::CallbackTiming => 0,
            Self::XRunDetected => 1,
            Self::AlertTransition => 2,
            Self::ThrottleSummary => 3,
            Self::RingOverflowMarker => 4,
        }
    }

    fn from_u8(raw: u8) -> Self {
        match raw {
            1 => Self::XRunDetected,
            2 => Self::AlertTransition,
            3 => Self::ThrottleSummary,
            4 => Self::RingOverflowMarker,
            _ => Self::CallbackTiming,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TelemetryEvent {
    pub event_seq: u64,
    pub callback_seq: u64,
    pub timestamp_ns: u64,
    pub kind: TelemetryEventKind,
    pub duration_ns: u64,
    pub budget_ns: u64,
    pub load_bps: u32,
    pub xrun_kind: XRunKind,
    pub alert_level: AlertLevel,
    pub dropped_before_this: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverflowPolicy {
    DropNewest,
    OverwriteOldest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PushOutcome {
    Enqueued {
        event_seq: u64,
    },
    EnqueuedAfterOverwrite {
        event_seq: u64,
        overwritten_total: u64,
    },
    DroppedQueueFull {
        dropped_total: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RingHealthMetrics {
    pub capacity: usize,
    pub pending_depth: usize,
    pub high_watermark: usize,
    pub occupancy_bps: u32,
    pub enqueued_total: u64,
    pub dropped_total: u64,
    pub overwritten_total: u64,
    pub drained_total: u64,
    pub drop_rate_bps: u32,
}

struct AtomicTelemetrySlot {
    event_seq: AtomicU64,
    callback_seq: AtomicU64,
    timestamp_ns: AtomicU64,
    duration_ns: AtomicU64,
    budget_ns: AtomicU64,
    dropped_before_this: AtomicU64,
    load_bps: AtomicU32,
    meta_packed: AtomicU32,
}

impl AtomicTelemetrySlot {
    fn empty() -> Self {
        Self {
            event_seq: AtomicU64::new(0),
            callback_seq: AtomicU64::new(0),
            timestamp_ns: AtomicU64::new(0),
            duration_ns: AtomicU64::new(0),
            budget_ns: AtomicU64::new(0),
            dropped_before_this: AtomicU64::new(0),
            load_bps: AtomicU32::new(0),
            meta_packed: AtomicU32::new(0),
        }
    }

    fn store_event(&self, event: &TelemetryEvent) {
        self.event_seq.store(event.event_seq, Ordering::Relaxed);
        self.callback_seq
            .store(event.callback_seq, Ordering::Relaxed);
        self.timestamp_ns
            .store(event.timestamp_ns, Ordering::Relaxed);
        self.duration_ns.store(event.duration_ns, Ordering::Relaxed);
        self.budget_ns.store(event.budget_ns, Ordering::Relaxed);
        self.dropped_before_this
            .store(event.dropped_before_this, Ordering::Relaxed);
        self.load_bps.store(event.load_bps, Ordering::Relaxed);
        let packed = (event.kind.to_u8() as u32)
            | ((event.xrun_kind.to_u8() as u32) << 8)
            | ((event.alert_level.to_u8() as u32) << 16);
        self.meta_packed.store(packed, Ordering::Relaxed);
    }

    fn load_event(&self) -> TelemetryEvent {
        let packed = self.meta_packed.load(Ordering::Relaxed);
        let kind = TelemetryEventKind::from_u8((packed & 0xff) as u8);
        let xrun_kind = XRunKind::from_u8(((packed >> 8) & 0xff) as u8);
        let alert_level = AlertLevel::from_u8(((packed >> 16) & 0xff) as u8);
        TelemetryEvent {
            event_seq: self.event_seq.load(Ordering::Relaxed),
            callback_seq: self.callback_seq.load(Ordering::Relaxed),
            timestamp_ns: self.timestamp_ns.load(Ordering::Relaxed),
            kind,
            duration_ns: self.duration_ns.load(Ordering::Relaxed),
            budget_ns: self.budget_ns.load(Ordering::Relaxed),
            load_bps: self.load_bps.load(Ordering::Relaxed),
            xrun_kind,
            alert_level,
            dropped_before_this: self.dropped_before_this.load(Ordering::Relaxed),
        }
    }
}

pub struct LockFreeTelemetryRing {
    capacity: usize,
    mask: usize,
    policy: OverflowPolicy,
    slots: Vec<AtomicTelemetrySlot>,
    head: AtomicUsize,
    tail: AtomicUsize,
    next_event_seq: AtomicU64,
    enqueued_total: AtomicU64,
    dropped_total: AtomicU64,
    overwritten_total: AtomicU64,
    drained_total: AtomicU64,
    high_watermark: AtomicUsize,
    last_export_dropped: AtomicU64,
}

impl LockFreeTelemetryRing {
    pub fn new(capacity: usize, policy: OverflowPolicy) -> Result<Self, TelemetryError> {
        if !(MIN_RING_CAPACITY..=MAX_RING_CAPACITY).contains(&capacity)
            || !capacity.is_power_of_two()
        {
            return Err(TelemetryError::InvalidRingCapacity { capacity });
        }
        let mut slots = Vec::with_capacity(capacity);
        for _ in 0..capacity {
            slots.push(AtomicTelemetrySlot::empty());
        }
        Ok(Self {
            capacity,
            mask: capacity - 1,
            policy,
            slots,
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
            next_event_seq: AtomicU64::new(1),
            enqueued_total: AtomicU64::new(0),
            dropped_total: AtomicU64::new(0),
            overwritten_total: AtomicU64::new(0),
            drained_total: AtomicU64::new(0),
            high_watermark: AtomicUsize::new(0),
            last_export_dropped: AtomicU64::new(0),
        })
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn overflow_policy(&self) -> OverflowPolicy {
        self.policy
    }

    pub fn pending_depth(&self) -> usize {
        let head = self.head.load(Ordering::Acquire);
        let tail = self.tail.load(Ordering::Acquire);
        tail.wrapping_sub(head).min(self.capacity)
    }

    pub fn try_push(&self, mut event: TelemetryEvent) -> PushOutcome {
        let tail = self.tail.load(Ordering::Relaxed);
        let head = self.head.load(Ordering::Acquire);
        let depth = tail.wrapping_sub(head);

        let mut overwritten = false;
        if depth >= self.capacity {
            match self.policy {
                OverflowPolicy::DropNewest => {
                    let dropped = self.dropped_total.fetch_add(1, Ordering::AcqRel) + 1;
                    return PushOutcome::DroppedQueueFull {
                        dropped_total: dropped,
                    };
                }
                OverflowPolicy::OverwriteOldest => {
                    let _ = self.head.compare_exchange(
                        head,
                        head.wrapping_add(1),
                        Ordering::AcqRel,
                        Ordering::Acquire,
                    );
                    self.overwritten_total.fetch_add(1, Ordering::AcqRel);
                    self.dropped_total.fetch_add(1, Ordering::AcqRel);
                    overwritten = true;
                }
            }
        }

        let seq = self.next_event_seq.fetch_add(1, Ordering::Relaxed);
        let dropped_before = self.dropped_total.load(Ordering::Acquire);
        event.event_seq = seq;
        event.dropped_before_this = dropped_before;

        let slot_index = tail & self.mask;
        self.slots[slot_index].store_event(&event);
        self.tail.store(tail.wrapping_add(1), Ordering::Release);
        self.enqueued_total.fetch_add(1, Ordering::Relaxed);

        let new_depth = self.pending_depth();
        self.update_high_watermark(new_depth);

        if overwritten {
            PushOutcome::EnqueuedAfterOverwrite {
                event_seq: seq,
                overwritten_total: self.overwritten_total.load(Ordering::Acquire),
            }
        } else {
            PushOutcome::Enqueued { event_seq: seq }
        }
    }

    pub fn drain_batch(
        &self,
        max_events: usize,
        out: &mut Vec<TelemetryEvent>,
    ) -> Result<(usize, u64), TelemetryError> {
        if max_events == 0 {
            return Err(TelemetryError::InvalidBatchLimit { max_events });
        }
        let mut drained = 0usize;
        while drained < max_events {
            let head = self.head.load(Ordering::Acquire);
            let tail = self.tail.load(Ordering::Acquire);
            if head == tail {
                break;
            }
            let event = self.slots[head & self.mask].load_event();
            if self
                .head
                .compare_exchange(
                    head,
                    head.wrapping_add(1),
                    Ordering::AcqRel,
                    Ordering::Acquire,
                )
                .is_ok()
            {
                out.push(event);
                drained += 1;
            }
        }
        if drained > 0 {
            self.drained_total
                .fetch_add(drained as u64, Ordering::Relaxed);
        }
        let current_dropped = self.dropped_total.load(Ordering::Acquire);
        let prev_dropped = self
            .last_export_dropped
            .swap(current_dropped, Ordering::AcqRel);
        let dropped_delta = current_dropped.saturating_sub(prev_dropped);
        Ok((drained, dropped_delta))
    }

    pub fn health_metrics(&self) -> RingHealthMetrics {
        let pending_depth = self.pending_depth();
        let high_watermark = self.high_watermark.load(Ordering::Acquire);
        let enqueued_total = self.enqueued_total.load(Ordering::Acquire);
        let dropped_total = self.dropped_total.load(Ordering::Acquire);
        let overwritten_total = self.overwritten_total.load(Ordering::Acquire);
        let drained_total = self.drained_total.load(Ordering::Acquire);

        let occupancy_bps = if self.capacity == 0 {
            0
        } else {
            (((pending_depth as u128) * (BPS_SCALE as u128)) / (self.capacity as u128)) as u32
        };

        let drop_rate_bps = self.drop_rate_bps();

        RingHealthMetrics {
            capacity: self.capacity,
            pending_depth,
            high_watermark,
            occupancy_bps,
            enqueued_total,
            dropped_total,
            overwritten_total,
            drained_total,
            drop_rate_bps,
        }
    }

    pub fn drop_rate_bps(&self) -> u32 {
        let enqueued = self.enqueued_total.load(Ordering::Acquire);
        let dropped = self.dropped_total.load(Ordering::Acquire);
        let total_attempts = match self.policy {
            OverflowPolicy::DropNewest => enqueued.saturating_add(dropped),
            OverflowPolicy::OverwriteOldest => enqueued,
        };
        if total_attempts == 0 {
            return 0;
        }
        let rate = ((dropped as u128) * (BPS_SCALE as u128)) / (total_attempts as u128);
        if rate > (BPS_SCALE as u128) {
            BPS_SCALE as u32
        } else {
            rate as u32
        }
    }

    pub fn reset(&self) {
        self.head.store(0, Ordering::Release);
        self.tail.store(0, Ordering::Release);
        self.next_event_seq.store(1, Ordering::Release);
        self.enqueued_total.store(0, Ordering::Release);
        self.dropped_total.store(0, Ordering::Release);
        self.overwritten_total.store(0, Ordering::Release);
        self.drained_total.store(0, Ordering::Release);
        self.high_watermark.store(0, Ordering::Release);
        self.last_export_dropped.store(0, Ordering::Release);
    }

    fn update_high_watermark(&self, depth: usize) {
        let mut current = self.high_watermark.load(Ordering::Relaxed);
        while depth > current {
            match self.high_watermark.compare_exchange_weak(
                current,
                depth,
                Ordering::AcqRel,
                Ordering::Relaxed,
            ) {
                Ok(_) => break,
                Err(observed) => current = observed,
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExporterConfig {
    pub budget: AudioBudgetConfig,
    pub ring_capacity: usize,
    pub window_size: usize,
    pub overflow_policy: OverflowPolicy,
    pub throttle: ThrottleConfig,
    pub alert_thresholds: AlertThresholds,
}

impl ExporterConfig {
    pub fn validate(&self) -> Result<(), TelemetryError> {
        self.budget.validate()?;
        if !(MIN_RING_CAPACITY..=MAX_RING_CAPACITY).contains(&self.ring_capacity)
            || !self.ring_capacity.is_power_of_two()
        {
            return Err(TelemetryError::InvalidRingCapacity {
                capacity: self.ring_capacity,
            });
        }
        if self.window_size < MIN_WINDOW_SIZE || self.window_size > MAX_WINDOW_SIZE {
            return Err(TelemetryError::InvalidWindowSize {
                window_size: self.window_size,
            });
        }
        self.throttle.validate()?;
        self.alert_thresholds.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordCallbackOutcome {
    pub sample: CallbackSample,
    pub throttle_decision: ThrottleDecision,
    pub push_outcome: Option<PushOutcome>,
    pub alert_evaluation: AlertEvaluation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelemetryExportSnapshot {
    pub events: Vec<TelemetryEvent>,
    pub drained_count: usize,
    pub dropped_since_last_export: u64,
    pub quantiles: QuantileSummary,
    pub xrun_stats: XRunWindowStats,
    pub ring_health: RingHealthMetrics,
    pub current_alert_level: AlertLevel,
    pub alert_reasons: BTreeSet<AlertReason>,
    pub alert_level_callbacks: BTreeMap<AlertLevel, u64>,
    pub alert_transitions_total: u64,
    pub throttled_skipped_total: u64,
    pub total_callbacks: u64,
    pub over_budget_callbacks: u64,
    pub max_abs_jitter_ns: u64,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelemetryHealthSummary {
    pub current_alert_level: AlertLevel,
    pub p95_load_bps: u32,
    pub p99_load_bps: u32,
    pub window_xruns: u64,
    pub ring_drop_rate_bps: u32,
    pub pending_ring_depth: usize,
    pub diagnostic_zh: String,
}

pub struct RealtimeTelemetryExporter {
    config: ExporterConfig,
    window: SlidingWindowTracker,
    ring: LockFreeTelemetryRing,
    alerts: AlertStateMachine,
    throttle: ThrottleController,
    last_sequence_id: Option<u64>,
    last_timestamp_ns: Option<u64>,
    overflow_marker_pending: bool,
}

impl RealtimeTelemetryExporter {
    pub fn new(config: ExporterConfig) -> Result<Self, TelemetryError> {
        config.validate()?;
        let window = SlidingWindowTracker::new(config.window_size)?;
        let ring = LockFreeTelemetryRing::new(config.ring_capacity, config.overflow_policy)?;
        let alerts = AlertStateMachine::new(config.alert_thresholds)?;
        let throttle = ThrottleController::new(config.throttle)?;
        Ok(Self {
            config,
            window,
            ring,
            alerts,
            throttle,
            last_sequence_id: None,
            last_timestamp_ns: None,
            overflow_marker_pending: false,
        })
    }

    pub fn config(&self) -> ExporterConfig {
        self.config
    }

    pub fn ring(&self) -> &LockFreeTelemetryRing {
        &self.ring
    }

    pub fn window(&self) -> &SlidingWindowTracker {
        &self.window
    }

    pub fn alerts(&self) -> &AlertStateMachine {
        &self.alerts
    }

    pub fn record_callback(
        &mut self,
        input: CallbackTimingInput,
    ) -> Result<RecordCallbackOutcome, TelemetryError> {
        if let Some(prev_seq) = self.last_sequence_id
            && input.sequence_id <= prev_seq
        {
            return Err(TelemetryError::NonMonotonicSequence {
                previous: prev_seq,
                current: input.sequence_id,
            });
        }
        if let Some(prev_ts) = self.last_timestamp_ns
            && input.timestamp_ns < prev_ts
        {
            return Err(TelemetryError::NonMonotonicTimestamp {
                previous_ns: prev_ts,
                current_ns: input.timestamp_ns,
            });
        }

        let sample = CallbackSample::from_input(&self.config.budget, input)?;
        self.last_sequence_id = Some(sample.sequence_id);
        self.last_timestamp_ns = Some(sample.timestamp_ns);

        self.window.record(sample);
        let quantiles = self.window.compute_quantiles();
        let window_xruns = self.window.window_xrun_count();
        let drop_rate_bps = self.ring.drop_rate_bps();
        let alert_evaluation =
            self.alerts
                .evaluate(&sample, &quantiles, window_xruns, drop_rate_bps);

        let peak_skipped_duration = self.throttle.peak_skipped_duration_ns();
        let peak_skipped_load = self.throttle.peak_skipped_load_bps();
        let throttle_decision = self.throttle.decide(&sample, alert_evaluation.transitioned);

        let push_outcome = match throttle_decision {
            ThrottleDecision::Skip => None,
            ThrottleDecision::EmitDirect
            | ThrottleDecision::EmitBypassed
            | ThrottleDecision::EmitSummary => {
                let event_kind = if self.overflow_marker_pending {
                    TelemetryEventKind::RingOverflowMarker
                } else if sample.xrun_kind.is_fault() {
                    TelemetryEventKind::XRunDetected
                } else if alert_evaluation.transitioned {
                    TelemetryEventKind::AlertTransition
                } else if matches!(throttle_decision, ThrottleDecision::EmitSummary) {
                    TelemetryEventKind::ThrottleSummary
                } else {
                    TelemetryEventKind::CallbackTiming
                };

                let (event_duration, event_load) =
                    if matches!(throttle_decision, ThrottleDecision::EmitSummary) {
                        (
                            sample.duration_ns.max(peak_skipped_duration),
                            sample.load_bps.max(peak_skipped_load),
                        )
                    } else {
                        (sample.duration_ns, sample.load_bps)
                    };

                let event = TelemetryEvent {
                    event_seq: 0,
                    callback_seq: sample.sequence_id,
                    timestamp_ns: sample.timestamp_ns,
                    kind: event_kind,
                    duration_ns: event_duration,
                    budget_ns: sample.budget_ns,
                    load_bps: event_load,
                    xrun_kind: sample.xrun_kind,
                    alert_level: alert_evaluation.current_level,
                    dropped_before_this: 0,
                };
                let outcome = self.ring.try_push(event);
                match outcome {
                    PushOutcome::DroppedQueueFull { .. } => {
                        self.overflow_marker_pending = true;
                    }
                    PushOutcome::Enqueued { .. } | PushOutcome::EnqueuedAfterOverwrite { .. } => {
                        self.overflow_marker_pending = false;
                    }
                }
                Some(outcome)
            }
        };

        Ok(RecordCallbackOutcome {
            sample,
            throttle_decision,
            push_outcome,
            alert_evaluation,
        })
    }

    pub fn export_snapshot(
        &self,
        max_events: usize,
    ) -> Result<TelemetryExportSnapshot, TelemetryError> {
        let mut events = Vec::with_capacity(max_events.min(self.config.ring_capacity));
        let (drained_count, dropped_since_last_export) =
            self.ring.drain_batch(max_events, &mut events)?;

        let quantiles = self.window.compute_quantiles();
        let xrun_stats = self.window.xrun_stats();
        let ring_health = self.ring.health_metrics();
        let current_alert_level = self.alerts.current_level();
        let alert_reasons = self.alerts.last_reasons();
        let alert_level_callbacks = self.alerts.level_callbacks_map();
        let alert_transitions_total = self.alerts.transitions_total();
        let throttled_skipped_total = self.throttle.total_skipped();
        let total_callbacks = self.window.total_callbacks();
        let over_budget_callbacks = self.window.over_budget_callbacks();
        let max_abs_jitter_ns = self.window.max_abs_jitter_ns();

        let fingerprint = compute_snapshot_fingerprint(
            &events,
            &quantiles,
            &xrun_stats,
            &ring_health,
            current_alert_level,
            alert_transitions_total,
            throttled_skipped_total,
            total_callbacks,
        );

        Ok(TelemetryExportSnapshot {
            events,
            drained_count,
            dropped_since_last_export,
            quantiles,
            xrun_stats,
            ring_health,
            current_alert_level,
            alert_reasons,
            alert_level_callbacks,
            alert_transitions_total,
            throttled_skipped_total,
            total_callbacks,
            over_budget_callbacks,
            max_abs_jitter_ns,
            fingerprint,
        })
    }

    pub fn health_summary(&self) -> TelemetryHealthSummary {
        let quantiles = self.window.compute_quantiles();
        let window_xruns = self.window.window_xrun_count();
        let ring_health = self.ring.health_metrics();
        let level = self.alerts.current_level();
        let diagnostic_zh = format!(
            "当前告警等级：{}；窗口九十五分位负载 {} 基点、九十九分位负载 {} 基点；窗口故障 {} 次；环形队列待消费 {} 条、丢弃率 {} 基点",
            level.label_zh(),
            quantiles.p95_load_bps,
            quantiles.p99_load_bps,
            window_xruns,
            ring_health.pending_depth,
            ring_health.drop_rate_bps
        );
        TelemetryHealthSummary {
            current_alert_level: level,
            p95_load_bps: quantiles.p95_load_bps,
            p99_load_bps: quantiles.p99_load_bps,
            window_xruns,
            ring_drop_rate_bps: ring_health.drop_rate_bps,
            pending_ring_depth: ring_health.pending_depth,
            diagnostic_zh,
        }
    }

    pub fn reset_statistics(&mut self) {
        self.window.reset();
        self.ring.reset();
        self.alerts.reset();
        self.throttle.reset();
        self.last_sequence_id = None;
        self.last_timestamp_ns = None;
        self.overflow_marker_pending = false;
    }
}

struct Fnv1aHasher {
    state: u64,
}

impl Fnv1aHasher {
    fn new() -> Self {
        Self {
            state: FNV1A_OFFSET_BASIS,
        }
    }

    fn write_u64(&mut self, value: u64) {
        for byte in value.to_le_bytes() {
            self.state ^= byte as u64;
            self.state = self.state.wrapping_mul(FNV1A_PRIME);
        }
    }

    fn write_u32(&mut self, value: u32) {
        for byte in value.to_le_bytes() {
            self.state ^= byte as u64;
            self.state = self.state.wrapping_mul(FNV1A_PRIME);
        }
    }

    fn finish(self) -> u64 {
        self.state
    }
}

#[allow(clippy::too_many_arguments)]
fn compute_snapshot_fingerprint(
    events: &[TelemetryEvent],
    quantiles: &QuantileSummary,
    xrun_stats: &XRunWindowStats,
    ring_health: &RingHealthMetrics,
    alert_level: AlertLevel,
    alert_transitions_total: u64,
    throttled_skipped_total: u64,
    total_callbacks: u64,
) -> u64 {
    let mut hasher = Fnv1aHasher::new();
    hasher.write_u64(total_callbacks);
    hasher.write_u64(quantiles.p50_duration_ns);
    hasher.write_u64(quantiles.p95_duration_ns);
    hasher.write_u64(quantiles.p99_duration_ns);
    hasher.write_u32(quantiles.p50_load_bps);
    hasher.write_u32(quantiles.p95_load_bps);
    hasher.write_u32(quantiles.p99_load_bps);
    hasher.write_u64(xrun_stats.total_xruns);
    hasher.write_u64(xrun_stats.window_xruns);
    hasher.write_u64(ring_health.enqueued_total);
    hasher.write_u64(ring_health.dropped_total);
    hasher.write_u64(ring_health.overwritten_total);
    hasher.write_u32(alert_level.to_u8() as u32);
    hasher.write_u64(alert_transitions_total);
    hasher.write_u64(throttled_skipped_total);
    hasher.write_u64(events.len() as u64);
    for ev in events {
        hasher.write_u64(ev.event_seq);
        hasher.write_u64(ev.callback_seq);
        hasher.write_u64(ev.duration_ns);
        hasher.write_u32(ev.load_bps);
        hasher.write_u32(ev.kind.to_u8() as u32);
        hasher.write_u32(ev.xrun_kind.to_u8() as u32);
        hasher.write_u32(ev.alert_level.to_u8() as u32);
    }
    hasher.finish()
}

#[cfg(test)]
mod tests;
