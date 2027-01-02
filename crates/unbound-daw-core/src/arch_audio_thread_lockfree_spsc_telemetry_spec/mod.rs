use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;
use std::sync::atomic::{AtomicUsize, Ordering};

const MIN_RING_CAPACITY: usize = 2;
const MAX_RING_CAPACITY: usize = 65_536;
const MIN_PERCENTILE_WINDOW: usize = 4;
const PERMILLE_SCALE: u16 = 1_000;
const ELEVATED_DSP_PERMILLE: u16 = 750;
const CRITICAL_DSP_PERMILLE: u16 = 900;
const ELEVATED_DECIMATION_STRIDE: u16 = 2;
const HIGH_PRESSURE_DECIMATION_STRIDE: u16 = 4;
const CRITICAL_DECIMATION_STRIDE: u16 = 8;
const RECOVERY_COOLDOWN_FRAMES: u16 = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TelemetrySpecError {
    InvalidRingCapacity {
        capacity: usize,
    },
    InvalidWatermarkThreshold {
        high_permille: u16,
        critical_permille: u16,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBufferFrames {
        buffer_frames: u32,
    },
    InvalidPercentileWindow {
        window_size: usize,
    },
    InvalidClockTolerance {
        max_drift_us: u64,
    },
    InvalidDrainBatchLimit {
        max_batch: usize,
    },
    NonMonotonicSequence {
        previous: u64,
        incoming: u64,
    },
    NonMonotonicTimestamp {
        previous_us: u64,
        incoming_us: u64,
    },
    ClockDriftExceeded {
        audio_us: u64,
        ui_us: u64,
        drift_us: u64,
        tolerance_us: u64,
    },
}

impl fmt::Display for TelemetrySpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRingCapacity { capacity } => write!(
                f,
                "环形队列容量 {capacity} 非法：必须为 {MIN_RING_CAPACITY} 至 {MAX_RING_CAPACITY} 之间的 2 的幂次"
            ),
            Self::InvalidWatermarkThreshold {
                high_permille,
                critical_permille,
            } => write!(
                f,
                "背压水位阈值非法（高水位 {high_permille}‰，临界水位 {critical_permille}‰）：必须满足 0 < 高水位 < 临界水位 <= {PERMILLE_SCALE}"
            ),
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "音频采样率 {sample_rate_hz} Hz 非法：必须大于 0")
            }
            Self::InvalidBufferFrames { buffer_frames } => {
                write!(f, "音频回调缓冲帧数 {buffer_frames} 非法：必须大于 0")
            }
            Self::InvalidPercentileWindow { window_size } => write!(
                f,
                "分位聚合窗口大小 {window_size} 非法：必须大于等于 {MIN_PERCENTILE_WINDOW}"
            ),
            Self::InvalidClockTolerance { max_drift_us } => {
                write!(f, "UI 时钟对齐容忍漂移 {max_drift_us} 微秒非法：必须大于 0")
            }
            Self::InvalidDrainBatchLimit { max_batch } => {
                write!(f, "UI 单次排空批量上限 {max_batch} 非法：必须大于 0")
            }
            Self::NonMonotonicSequence { previous, incoming } => write!(
                f,
                "遥测帧序列号未严格单调递增：上一帧 #{previous}，当前帧 #{incoming}"
            ),
            Self::NonMonotonicTimestamp {
                previous_us,
                incoming_us,
            } => write!(
                f,
                "音频遥测时间戳发生倒退：上一帧 {previous_us} 微秒，当前帧 {incoming_us} 微秒"
            ),
            Self::ClockDriftExceeded {
                audio_us,
                ui_us,
                drift_us,
                tolerance_us,
            } => write!(
                f,
                "UI 时钟与音频时钟对齐超差：音频 {audio_us} 微秒，UI {ui_us} 微秒，漂移 {drift_us} 微秒超过容忍上限 {tolerance_us} 微秒"
            ),
        }
    }
}

impl Error for TelemetrySpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpscTelemetryConfig {
    pub ring_capacity: usize,
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub high_watermark_permille: u16,
    pub critical_watermark_permille: u16,
    pub percentile_window_size: usize,
    pub max_ui_drain_batch: usize,
    pub clock_alignment_tolerance_us: u64,
}

impl Default for SpscTelemetryConfig {
    fn default() -> Self {
        Self {
            ring_capacity: 64,
            sample_rate_hz: 48_000,
            buffer_frames: 128,
            high_watermark_permille: 650,
            critical_watermark_permille: 875,
            percentile_window_size: 64,
            max_ui_drain_batch: 32,
            clock_alignment_tolerance_us: 20_000,
        }
    }
}

impl SpscTelemetryConfig {
    pub fn validate(&self) -> Result<(), TelemetrySpecError> {
        if self.ring_capacity < MIN_RING_CAPACITY
            || self.ring_capacity > MAX_RING_CAPACITY
            || !self.ring_capacity.is_power_of_two()
        {
            return Err(TelemetrySpecError::InvalidRingCapacity {
                capacity: self.ring_capacity,
            });
        }
        if self.sample_rate_hz == 0 {
            return Err(TelemetrySpecError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.buffer_frames == 0 {
            return Err(TelemetrySpecError::InvalidBufferFrames {
                buffer_frames: self.buffer_frames,
            });
        }
        if self.high_watermark_permille == 0
            || self.high_watermark_permille >= self.critical_watermark_permille
            || self.critical_watermark_permille > PERMILLE_SCALE
        {
            return Err(TelemetrySpecError::InvalidWatermarkThreshold {
                high_permille: self.high_watermark_permille,
                critical_permille: self.critical_watermark_permille,
            });
        }
        if self.percentile_window_size < MIN_PERCENTILE_WINDOW {
            return Err(TelemetrySpecError::InvalidPercentileWindow {
                window_size: self.percentile_window_size,
            });
        }
        if self.max_ui_drain_batch == 0 {
            return Err(TelemetrySpecError::InvalidDrainBatchLimit {
                max_batch: self.max_ui_drain_batch,
            });
        }
        if self.clock_alignment_tolerance_us == 0 {
            return Err(TelemetrySpecError::InvalidClockTolerance {
                max_drift_us: self.clock_alignment_tolerance_us,
            });
        }
        Ok(())
    }

    pub fn callback_budget_us(&self) -> u64 {
        if self.sample_rate_hz == 0 {
            return 0;
        }
        let numerator = u128::from(self.buffer_frames) * 1_000_000u128;
        let budget = numerator / u128::from(self.sample_rate_hz);
        let clamped = match u64::try_from(budget) {
            Ok(v) => v,
            Err(_) => u64::MAX,
        };
        clamped.max(1)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BackpressureLevel {
    Normal,
    Elevated,
    Critical,
}

impl BackpressureLevel {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Normal => "正常",
            Self::Elevated => "高负载降采样",
            Self::Critical => "临界背压抽稀",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DropReason {
    RingOverflow,
    BackpressureDecimated,
    SequenceGapDetected,
}

impl DropReason {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::RingOverflow => "环形队列溢出丢帧",
            Self::BackpressureDecimated => "高负载背压抽稀降采样",
            Self::SequenceGapDetected => "消费端检测到序列号空洞",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioCallbackSample {
    pub audio_timestamp_us: u64,
    pub dsp_duration_us: u64,
    pub xrun_detected: bool,
    pub peak_level_milli_db: i32,
    pub active_voices: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioTelemetryFrame {
    pub sequence: u64,
    pub audio_timestamp_us: u64,
    pub dsp_duration_us: u64,
    pub callback_budget_us: u64,
    pub xrun_detected: bool,
    pub peak_level_milli_db: i32,
    pub active_voices: u16,
    pub decimation_stride: u16,
    pub backpressure_level: BackpressureLevel,
}

impl AudioTelemetryFrame {
    pub fn dsp_utilization_permille(&self) -> u16 {
        compute_permille_u64(self.dsp_duration_us, self.callback_budget_us)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RingPushOutcome {
    Enqueued {
        slot_index: usize,
        sequence: u64,
        fill_permille: u16,
        backpressure_level: BackpressureLevel,
    },
    DroppedOverflow {
        sequence: u64,
        fill_permille: u16,
    },
    DecimatedByBackpressure {
        sequence: u64,
        stride: u16,
        fill_permille: u16,
        backpressure_level: BackpressureLevel,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpscRingSnapshot {
    pub capacity: usize,
    pub index_mask: usize,
    pub write_cursor: usize,
    pub read_cursor: usize,
    pub occupancy: usize,
    pub free_slots: usize,
    pub fill_permille: u16,
    pub peak_occupancy: usize,
    pub is_empty: bool,
    pub is_full: bool,
}

#[derive(Debug)]
pub struct LockFreeSpscRingModel {
    capacity: usize,
    index_mask: usize,
    slots: Vec<Option<AudioTelemetryFrame>>,
    write_cursor: AtomicUsize,
    read_cursor: AtomicUsize,
    peak_occupancy: AtomicUsize,
}

impl LockFreeSpscRingModel {
    pub fn new(capacity: usize) -> Result<Self, TelemetrySpecError> {
        if capacity < MIN_RING_CAPACITY
            || capacity > MAX_RING_CAPACITY
            || !capacity.is_power_of_two()
        {
            return Err(TelemetrySpecError::InvalidRingCapacity { capacity });
        }
        Ok(Self {
            capacity,
            index_mask: capacity - 1,
            slots: vec![None; capacity],
            write_cursor: AtomicUsize::new(0),
            read_cursor: AtomicUsize::new(0),
            peak_occupancy: AtomicUsize::new(0),
        })
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn index_mask(&self) -> usize {
        self.index_mask
    }

    pub fn occupancy(&self) -> usize {
        let write = self.write_cursor.load(Ordering::Acquire);
        let read = self.read_cursor.load(Ordering::Acquire);
        write.wrapping_sub(read)
    }

    pub fn fill_permille(&self) -> u16 {
        compute_permille_usize(self.occupancy(), self.capacity)
    }

    pub fn try_push(&mut self, frame: AudioTelemetryFrame) -> Result<usize, AudioTelemetryFrame> {
        let write = self.write_cursor.load(Ordering::Relaxed);
        let read = self.read_cursor.load(Ordering::Acquire);
        let used = write.wrapping_sub(read);
        if used >= self.capacity {
            return Err(frame);
        }
        let slot_index = write & self.index_mask;
        self.slots[slot_index] = Some(frame);
        let next_write = write.wrapping_add(1);
        self.write_cursor.store(next_write, Ordering::Release);
        let new_used = used + 1;
        let current_peak = self.peak_occupancy.load(Ordering::Relaxed);
        if new_used > current_peak {
            self.peak_occupancy.store(new_used, Ordering::Relaxed);
        }
        Ok(slot_index)
    }

    pub fn try_pop(&mut self) -> Option<AudioTelemetryFrame> {
        let read = self.read_cursor.load(Ordering::Relaxed);
        let write = self.write_cursor.load(Ordering::Acquire);
        if read == write {
            return None;
        }
        let slot_index = read & self.index_mask;
        let frame = self.slots[slot_index].take();
        self.read_cursor
            .store(read.wrapping_add(1), Ordering::Release);
        frame
    }

    pub fn drain_up_to(&mut self, max_items: usize) -> Vec<AudioTelemetryFrame> {
        let mut drained = Vec::new();
        for _ in 0..max_items {
            if let Some(frame) = self.try_pop() {
                drained.push(frame);
            } else {
                break;
            }
        }
        drained
    }

    pub fn snapshot(&self) -> SpscRingSnapshot {
        let write_cursor = self.write_cursor.load(Ordering::Acquire);
        let read_cursor = self.read_cursor.load(Ordering::Acquire);
        let occupancy = write_cursor.wrapping_sub(read_cursor);
        let free_slots = self.capacity.saturating_sub(occupancy);
        let fill_permille = compute_permille_usize(occupancy, self.capacity);
        let peak_occupancy = self.peak_occupancy.load(Ordering::Relaxed);
        SpscRingSnapshot {
            capacity: self.capacity,
            index_mask: self.index_mask,
            write_cursor,
            read_cursor,
            occupancy,
            free_slots,
            fill_permille,
            peak_occupancy,
            is_empty: occupancy == 0,
            is_full: occupancy >= self.capacity,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameLossStats {
    pub total_produced: u64,
    pub total_enqueued: u64,
    pub total_consumed: u64,
    pub overflow_dropped: u64,
    pub backpressure_decimated: u64,
    pub underrun_xrun_count: u64,
    pub consumer_empty_polls: u64,
    pub detected_sequence_gaps: u64,
    pub drop_counts_by_reason: BTreeMap<DropReason, u64>,
}

impl Default for FrameLossStats {
    fn default() -> Self {
        let mut drop_counts_by_reason = BTreeMap::new();
        drop_counts_by_reason.insert(DropReason::RingOverflow, 0);
        drop_counts_by_reason.insert(DropReason::BackpressureDecimated, 0);
        drop_counts_by_reason.insert(DropReason::SequenceGapDetected, 0);
        Self {
            total_produced: 0,
            total_enqueued: 0,
            total_consumed: 0,
            overflow_dropped: 0,
            backpressure_decimated: 0,
            underrun_xrun_count: 0,
            consumer_empty_polls: 0,
            detected_sequence_gaps: 0,
            drop_counts_by_reason,
        }
    }
}

impl FrameLossStats {
    pub fn record_drop(&mut self, reason: DropReason, count: u64) {
        match reason {
            DropReason::RingOverflow => {
                self.overflow_dropped = self.overflow_dropped.saturating_add(count);
            }
            DropReason::BackpressureDecimated => {
                self.backpressure_decimated = self.backpressure_decimated.saturating_add(count);
            }
            DropReason::SequenceGapDetected => {
                self.detected_sequence_gaps = self.detected_sequence_gaps.saturating_add(count);
            }
        }
        let entry = self.drop_counts_by_reason.entry(reason).or_insert(0);
        *entry = entry.saturating_add(count);
    }

    pub fn effective_delivery_permille(&self) -> u16 {
        if self.total_produced == 0 {
            return PERMILLE_SCALE;
        }
        compute_permille_u64(self.total_enqueued, self.total_produced)
    }

    pub fn overflow_loss_permille(&self) -> u16 {
        if self.total_produced == 0 {
            return 0;
        }
        compute_permille_u64(self.overflow_dropped, self.total_produced)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecimationDecision {
    pub should_enqueue: bool,
    pub stride: u16,
    pub level: BackpressureLevel,
    pub bypassed_for_xrun: bool,
}

#[derive(Debug, Clone)]
pub struct AdaptiveDecimationController {
    high_watermark_permille: u16,
    critical_watermark_permille: u16,
    current_level: BackpressureLevel,
    calm_streak: u16,
    level_transitions: u64,
    observed_levels: BTreeSet<BackpressureLevel>,
}

impl AdaptiveDecimationController {
    pub fn new(high_watermark_permille: u16, critical_watermark_permille: u16) -> Self {
        let mut observed_levels = BTreeSet::new();
        observed_levels.insert(BackpressureLevel::Normal);
        Self {
            high_watermark_permille,
            critical_watermark_permille,
            current_level: BackpressureLevel::Normal,
            calm_streak: 0,
            level_transitions: 0,
            observed_levels,
        }
    }

    pub fn current_level(&self) -> BackpressureLevel {
        self.current_level
    }

    pub fn level_transitions(&self) -> u64 {
        self.level_transitions
    }

    pub fn observed_levels(&self) -> &BTreeSet<BackpressureLevel> {
        &self.observed_levels
    }

    pub fn evaluate(
        &mut self,
        sequence: u64,
        fill_permille: u16,
        dsp_utilization_permille: u16,
        xrun_detected: bool,
    ) -> DecimationDecision {
        let instant_level = if fill_permille >= self.critical_watermark_permille
            || dsp_utilization_permille >= CRITICAL_DSP_PERMILLE
        {
            BackpressureLevel::Critical
        } else if fill_permille >= self.high_watermark_permille
            || dsp_utilization_permille >= ELEVATED_DSP_PERMILLE
        {
            BackpressureLevel::Elevated
        } else {
            BackpressureLevel::Normal
        };

        if instant_level > self.current_level {
            self.current_level = instant_level;
            self.calm_streak = 0;
            self.level_transitions = self.level_transitions.saturating_add(1);
            self.observed_levels.insert(self.current_level);
        } else if instant_level < self.current_level {
            self.calm_streak = self.calm_streak.saturating_add(1);
            if self.calm_streak >= RECOVERY_COOLDOWN_FRAMES {
                self.current_level = match self.current_level {
                    BackpressureLevel::Critical => BackpressureLevel::Elevated,
                    BackpressureLevel::Elevated | BackpressureLevel::Normal => {
                        BackpressureLevel::Normal
                    }
                };
                self.calm_streak = 0;
                self.level_transitions = self.level_transitions.saturating_add(1);
                self.observed_levels.insert(self.current_level);
            }
        } else {
            self.calm_streak = 0;
        }

        let stride = match self.current_level {
            BackpressureLevel::Normal => 1,
            BackpressureLevel::Elevated => {
                if fill_permille >= self.high_watermark_permille
                    && dsp_utilization_permille >= ELEVATED_DSP_PERMILLE
                {
                    HIGH_PRESSURE_DECIMATION_STRIDE
                } else {
                    ELEVATED_DECIMATION_STRIDE
                }
            }
            BackpressureLevel::Critical => CRITICAL_DECIMATION_STRIDE,
        };

        if xrun_detected {
            return DecimationDecision {
                should_enqueue: true,
                stride,
                level: self.current_level,
                bypassed_for_xrun: stride > 1,
            };
        }

        let should_enqueue = stride <= 1 || sequence.saturating_sub(1) % u64::from(stride) == 0;
        DecimationDecision {
            should_enqueue,
            stride,
            level: self.current_level,
            bypassed_for_xrun: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DspLatencySummary {
    pub sample_count: usize,
    pub window_capacity: usize,
    pub budget_us: u64,
    pub min_us: u64,
    pub mean_us: u64,
    pub p50_us: u64,
    pub p95_us: u64,
    pub p99_us: u64,
    pub max_us: u64,
    pub over_budget_count: usize,
    pub p99_utilization_permille: u16,
    pub peak_utilization_permille: u16,
    pub bucket_histogram_us: BTreeMap<u64, u64>,
}

#[derive(Debug, Clone)]
pub struct DspPercentileWindow {
    capacity: usize,
    budget_us: u64,
    samples: VecDeque<u64>,
}

impl DspPercentileWindow {
    pub fn new(capacity: usize, budget_us: u64) -> Result<Self, TelemetrySpecError> {
        if capacity < MIN_PERCENTILE_WINDOW {
            return Err(TelemetrySpecError::InvalidPercentileWindow {
                window_size: capacity,
            });
        }
        Ok(Self {
            capacity,
            budget_us: budget_us.max(1),
            samples: VecDeque::with_capacity(capacity),
        })
    }

    pub fn push(&mut self, dsp_duration_us: u64) {
        if self.samples.len() >= self.capacity {
            self.samples.pop_front();
        }
        self.samples.push_back(dsp_duration_us);
    }

    pub fn len(&self) -> usize {
        self.samples.len()
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    pub fn summarize(&self) -> DspLatencySummary {
        let mut bucket_histogram_us = BTreeMap::new();
        if self.samples.is_empty() {
            return DspLatencySummary {
                sample_count: 0,
                window_capacity: self.capacity,
                budget_us: self.budget_us,
                min_us: 0,
                mean_us: 0,
                p50_us: 0,
                p95_us: 0,
                p99_us: 0,
                max_us: 0,
                over_budget_count: 0,
                p99_utilization_permille: 0,
                peak_utilization_permille: 0,
                bucket_histogram_us,
            };
        }

        let mut sorted: Vec<u64> = self.samples.iter().copied().collect();
        sorted.sort_unstable();

        let count = sorted.len();
        let sum: u128 = sorted.iter().map(|v| u128::from(*v)).sum();
        let mean_us = match u64::try_from(sum / count as u128) {
            Ok(v) => v,
            Err(_) => u64::MAX,
        };
        let min_us = sorted[0];
        let max_us = sorted[count - 1];
        let p50_us = nearest_rank_percentile(&sorted, 50);
        let p95_us = nearest_rank_percentile(&sorted, 95);
        let p99_us = nearest_rank_percentile(&sorted, 99);
        let over_budget_count = sorted.iter().filter(|v| **v > self.budget_us).count();

        for value in &sorted {
            let bucket = latency_bucket_upper_us(*value, self.budget_us);
            let entry = bucket_histogram_us.entry(bucket).or_insert(0);
            *entry = entry.saturating_add(1);
        }

        DspLatencySummary {
            sample_count: count,
            window_capacity: self.capacity,
            budget_us: self.budget_us,
            min_us,
            mean_us,
            p50_us,
            p95_us,
            p99_us,
            max_us,
            over_budget_count,
            p99_utilization_permille: compute_permille_u64(p99_us, self.budget_us),
            peak_utilization_permille: compute_permille_u64(max_us, self.budget_us),
            bucket_histogram_us,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockAlignmentStatus {
    Aligned,
    AudioAhead,
    UiAhead,
    DriftExceeded,
    NoReferenceFrame,
}

impl ClockAlignmentStatus {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Aligned => "时钟已对齐",
            Self::AudioAhead => "音频时钟微幅超前（容差内）",
            Self::UiAhead => "UI 时钟微幅超前（容差内）",
            Self::DriftExceeded => "时钟漂移超差",
            Self::NoReferenceFrame => "暂无参考遥测帧",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockAlignmentVerdict {
    pub status: ClockAlignmentStatus,
    pub audio_timestamp_us: Option<u64>,
    pub ui_monotonic_us: u64,
    pub signed_offset_us: i64,
    pub abs_drift_us: u64,
    pub tolerance_us: u64,
    pub is_aligned: bool,
    pub message: String,
}

pub fn verify_ui_clock_alignment(
    audio_timestamp_us: Option<u64>,
    ui_monotonic_us: u64,
    tolerance_us: u64,
) -> ClockAlignmentVerdict {
    let Some(audio_us) = audio_timestamp_us else {
        return ClockAlignmentVerdict {
            status: ClockAlignmentStatus::NoReferenceFrame,
            audio_timestamp_us: None,
            ui_monotonic_us,
            signed_offset_us: 0,
            abs_drift_us: 0,
            tolerance_us,
            is_aligned: true,
            message: String::from("当前排空批次无音频参考帧，跳过时钟漂移告警"),
        };
    };

    let (signed_offset_us, abs_drift_us) = if ui_monotonic_us >= audio_us {
        let diff = ui_monotonic_us - audio_us;
        let signed = match i64::try_from(diff) {
            Ok(v) => v,
            Err(_) => i64::MAX,
        };
        (signed, diff)
    } else {
        let diff = audio_us - ui_monotonic_us;
        let signed = match i64::try_from(diff) {
            Ok(v) => -v,
            Err(_) => i64::MIN,
        };
        (signed, diff)
    };

    if abs_drift_us > tolerance_us {
        return ClockAlignmentVerdict {
            status: ClockAlignmentStatus::DriftExceeded,
            audio_timestamp_us: Some(audio_us),
            ui_monotonic_us,
            signed_offset_us,
            abs_drift_us,
            tolerance_us,
            is_aligned: false,
            message: format!(
                "UI 消费时钟与音频时钟漂移 {abs_drift_us} 微秒，超过容忍阈值 {tolerance_us} 微秒"
            ),
        };
    }

    let status = if abs_drift_us == 0 {
        ClockAlignmentStatus::Aligned
    } else if signed_offset_us > 0 {
        ClockAlignmentStatus::UiAhead
    } else {
        ClockAlignmentStatus::AudioAhead
    };

    ClockAlignmentVerdict {
        status,
        audio_timestamp_us: Some(audio_us),
        ui_monotonic_us,
        signed_offset_us,
        abs_drift_us,
        tolerance_us,
        is_aligned: true,
        message: format!(
            "{}：偏移 {signed_offset_us} 微秒（容忍阈值 {tolerance_us} 微秒）",
            status.label_zh()
        ),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiDrainReport {
    pub drained_frames: Vec<AudioTelemetryFrame>,
    pub drained_count: usize,
    pub remaining_occupancy: usize,
    pub first_sequence: Option<u64>,
    pub last_sequence: Option<u64>,
    pub sequence_gaps_in_batch: u64,
    pub clock_alignment: ClockAlignmentVerdict,
    pub diagnostic_summary: String,
}

#[derive(Debug)]
pub struct TelemetryPipelineCoordinator {
    config: SpscTelemetryConfig,
    ring: LockFreeSpscRingModel,
    decimator: AdaptiveDecimationController,
    dsp_window: DspPercentileWindow,
    loss_stats: FrameLossStats,
    next_sequence: u64,
    last_audio_timestamp_us: Option<u64>,
    last_consumed_sequence: Option<u64>,
}

impl TelemetryPipelineCoordinator {
    pub fn new(config: SpscTelemetryConfig) -> Result<Self, TelemetrySpecError> {
        config.validate()?;
        let budget_us = config.callback_budget_us();
        let ring = LockFreeSpscRingModel::new(config.ring_capacity)?;
        let decimator = AdaptiveDecimationController::new(
            config.high_watermark_permille,
            config.critical_watermark_permille,
        );
        let dsp_window = DspPercentileWindow::new(config.percentile_window_size, budget_us)?;
        Ok(Self {
            config,
            ring,
            decimator,
            dsp_window,
            loss_stats: FrameLossStats::default(),
            next_sequence: 1,
            last_audio_timestamp_us: None,
            last_consumed_sequence: None,
        })
    }

    pub fn config(&self) -> SpscTelemetryConfig {
        self.config
    }

    pub fn ring_snapshot(&self) -> SpscRingSnapshot {
        self.ring.snapshot()
    }

    pub fn loss_stats(&self) -> &FrameLossStats {
        &self.loss_stats
    }

    pub fn dsp_latency_summary(&self) -> DspLatencySummary {
        self.dsp_window.summarize()
    }

    pub fn backpressure_level(&self) -> BackpressureLevel {
        self.decimator.current_level()
    }

    pub fn decimation_controller(&self) -> &AdaptiveDecimationController {
        &self.decimator
    }

    pub fn produce_audio_frame(
        &mut self,
        sample: AudioCallbackSample,
    ) -> Result<RingPushOutcome, TelemetrySpecError> {
        if let Some(prev_ts) = self.last_audio_timestamp_us {
            if sample.audio_timestamp_us < prev_ts {
                return Err(TelemetrySpecError::NonMonotonicTimestamp {
                    previous_us: prev_ts,
                    incoming_us: sample.audio_timestamp_us,
                });
            }
        }

        let sequence = self.next_sequence;
        let previous_seq = sequence.saturating_sub(1);
        if sequence <= previous_seq {
            return Err(TelemetrySpecError::NonMonotonicSequence {
                previous: previous_seq,
                incoming: sequence,
            });
        }

        self.next_sequence = sequence.saturating_add(1);
        self.last_audio_timestamp_us = Some(sample.audio_timestamp_us);
        self.loss_stats.total_produced = self.loss_stats.total_produced.saturating_add(1);
        if sample.xrun_detected {
            self.loss_stats.underrun_xrun_count =
                self.loss_stats.underrun_xrun_count.saturating_add(1);
        }

        let budget_us = self.config.callback_budget_us();
        self.dsp_window.push(sample.dsp_duration_us);

        let fill_permille = self.ring.fill_permille();
        let dsp_util = compute_permille_u64(sample.dsp_duration_us, budget_us);
        let decision =
            self.decimator
                .evaluate(sequence, fill_permille, dsp_util, sample.xrun_detected);

        if !decision.should_enqueue {
            self.loss_stats
                .record_drop(DropReason::BackpressureDecimated, 1);
            return Ok(RingPushOutcome::DecimatedByBackpressure {
                sequence,
                stride: decision.stride,
                fill_permille,
                backpressure_level: decision.level,
            });
        }

        let frame = AudioTelemetryFrame {
            sequence,
            audio_timestamp_us: sample.audio_timestamp_us,
            dsp_duration_us: sample.dsp_duration_us,
            callback_budget_us: budget_us,
            xrun_detected: sample.xrun_detected,
            peak_level_milli_db: sample.peak_level_milli_db,
            active_voices: sample.active_voices,
            decimation_stride: decision.stride,
            backpressure_level: decision.level,
        };

        match self.ring.try_push(frame) {
            Ok(slot_index) => {
                self.loss_stats.total_enqueued = self.loss_stats.total_enqueued.saturating_add(1);
                Ok(RingPushOutcome::Enqueued {
                    slot_index,
                    sequence,
                    fill_permille: self.ring.fill_permille(),
                    backpressure_level: decision.level,
                })
            }
            Err(_) => {
                self.loss_stats.record_drop(DropReason::RingOverflow, 1);
                Ok(RingPushOutcome::DroppedOverflow {
                    sequence,
                    fill_permille: self.ring.fill_permille(),
                })
            }
        }
    }

    pub fn consume_ui_batch(
        &mut self,
        ui_monotonic_us: u64,
        requested_max: Option<usize>,
    ) -> UiDrainReport {
        let requested = match requested_max {
            Some(v) => v,
            None => self.config.max_ui_drain_batch,
        };
        let limit = requested.min(self.config.max_ui_drain_batch);
        let drained_frames = self.ring.drain_up_to(limit);
        let drained_count = drained_frames.len();
        if drained_count == 0 {
            self.loss_stats.consumer_empty_polls =
                self.loss_stats.consumer_empty_polls.saturating_add(1);
        } else {
            self.loss_stats.total_consumed = self
                .loss_stats
                .total_consumed
                .saturating_add(drained_count as u64);
        }

        let mut sequence_gaps_in_batch = 0u64;
        for frame in &drained_frames {
            if let Some(prev_seq) = self.last_consumed_sequence {
                if frame.sequence > prev_seq + 1 {
                    let missed = frame.sequence - prev_seq - 1;
                    sequence_gaps_in_batch = sequence_gaps_in_batch.saturating_add(missed);
                }
            }
            self.last_consumed_sequence = Some(frame.sequence);
        }

        if sequence_gaps_in_batch > 0 {
            self.loss_stats
                .record_drop(DropReason::SequenceGapDetected, sequence_gaps_in_batch);
        }

        let first_sequence = drained_frames.first().map(|f| f.sequence);
        let last_sequence = drained_frames.last().map(|f| f.sequence);
        let latest_audio_ts = drained_frames.last().map(|f| f.audio_timestamp_us);
        let clock_alignment = verify_ui_clock_alignment(
            latest_audio_ts,
            ui_monotonic_us,
            self.config.clock_alignment_tolerance_us,
        );
        let remaining_occupancy = self.ring.occupancy();
        let diagnostic_summary = format!(
            "UI 批量排空完成：消费 {drained_count} 帧，队列剩余 {remaining_occupancy} 帧，批次空洞 {sequence_gaps_in_batch} 帧，{}",
            clock_alignment.message
        );

        UiDrainReport {
            drained_frames,
            drained_count,
            remaining_occupancy,
            first_sequence,
            last_sequence,
            sequence_gaps_in_batch,
            clock_alignment,
            diagnostic_summary,
        }
    }

    pub fn consume_ui_batch_strict(
        &mut self,
        ui_monotonic_us: u64,
        requested_max: Option<usize>,
    ) -> Result<UiDrainReport, TelemetrySpecError> {
        let report = self.consume_ui_batch(ui_monotonic_us, requested_max);
        if !report.clock_alignment.is_aligned {
            if let Some(audio_us) = report.clock_alignment.audio_timestamp_us {
                return Err(TelemetrySpecError::ClockDriftExceeded {
                    audio_us,
                    ui_us: report.clock_alignment.ui_monotonic_us,
                    drift_us: report.clock_alignment.abs_drift_us,
                    tolerance_us: report.clock_alignment.tolerance_us,
                });
            }
        }
        Ok(report)
    }

    pub fn diagnostic_report_zh(&self) -> String {
        let snap = self.ring.snapshot();
        let dsp = self.dsp_window.summarize();
        format!(
            "音频线程 SPSC 遥测状态：队列 {}/{}（{}‰，峰值 {}），背压档位={}，生产={}，入队={}，消费={}，溢出丢帧={}，降采样抽稀={}，欠载XRun={}，DSP P95={}us / P99={}us（预算 {}us）",
            snap.occupancy,
            snap.capacity,
            snap.fill_permille,
            snap.peak_occupancy,
            self.decimator.current_level().label_zh(),
            self.loss_stats.total_produced,
            self.loss_stats.total_enqueued,
            self.loss_stats.total_consumed,
            self.loss_stats.overflow_dropped,
            self.loss_stats.backpressure_decimated,
            self.loss_stats.underrun_xrun_count,
            dsp.p95_us,
            dsp.p99_us,
            dsp.budget_us
        )
    }
}

pub fn nearest_rank_percentile(sorted_values: &[u64], percentile: u8) -> u64 {
    if sorted_values.is_empty() {
        return 0;
    }
    let clamped = u64::from(percentile.min(100));
    if clamped == 0 {
        return sorted_values[0];
    }
    let n = sorted_values.len() as u64;
    let rank = (clamped * n).div_ceil(100);
    let idx = match usize::try_from(rank.saturating_sub(1)) {
        Ok(v) => v,
        Err(_) => 0,
    };
    sorted_values[idx.min(sorted_values.len() - 1)]
}

fn compute_permille_usize(part: usize, total: usize) -> u16 {
    if total == 0 {
        return 0;
    }
    let scaled = (part as u128 * u128::from(PERMILLE_SCALE)) / total as u128;
    match u16::try_from(scaled) {
        Ok(v) => v,
        Err(_) => u16::MAX,
    }
}

fn compute_permille_u64(part: u64, total: u64) -> u16 {
    if total == 0 {
        return 0;
    }
    let scaled = (u128::from(part) * u128::from(PERMILLE_SCALE)) / u128::from(total);
    match u16::try_from(scaled) {
        Ok(v) => v,
        Err(_) => u16::MAX,
    }
}

fn latency_bucket_upper_us(duration_us: u64, budget_us: u64) -> u64 {
    let quarter = (budget_us / 4).max(1);
    let half = (budget_us / 2).max(quarter + 1);
    let three_quarters = ((budget_us * 3) / 4).max(half + 1);
    if duration_us <= quarter {
        quarter
    } else if duration_us <= half {
        half
    } else if duration_us <= three_quarters {
        three_quarters
    } else if duration_us <= budget_us {
        budget_us
    } else {
        budget_us.saturating_mul(2)
    }
}

#[cfg(test)]
mod tests;
