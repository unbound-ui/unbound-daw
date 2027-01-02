use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_RING_SLOTS: usize = 2;
const HARD_MAX_RING_SLOTS: usize = 1 << 24;
const MIN_SLOT_BYTES: usize = 8;
const MAX_SLOT_BYTES: usize = 4096;
const MIN_CACHE_LINE_BYTES: usize = 32;
const MAX_CACHE_LINE_BYTES: usize = 256;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MAX_BLOCK_FRAMES: u32 = 65_536;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapacityAlignMode {
    ExactPowerOfTwo,
    NextPowerOfTwo,
    NextPowerOfTwoClamped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndexingScheme {
    WrappingCounter,
    OneEmptySlot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WatermarkLevel {
    Normal,
    Elevated,
    High,
    Critical,
    Full,
}

impl WatermarkLevel {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Normal => "正常水位",
            Self::Elevated => "升高水位",
            Self::High => "高水位预警",
            Self::Critical => "临界溢流水位",
            Self::Full => "队列已满",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverflowPolicy {
    RejectNewest,
    DropOldest,
    CoalesceSameParam,
    ShedNonCritical,
    BlockProducerDenied,
}

impl OverflowPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::RejectNewest => "拒绝最新写入",
            Self::DropOldest => "丢弃最旧事件",
            Self::CoalesceSameParam => "同参数最新值合并",
            Self::ShedNonCritical => "临界水位丢弃非关键事件",
            Self::BlockProducerDenied => "实时线程禁止阻塞并拒绝写入",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ParamPriority {
    Low,
    Normal,
    High,
    Critical,
}

impl ParamPriority {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Low => "低优先级",
            Self::Normal => "普通优先级",
            Self::High => "高优先级",
            Self::Critical => "关键优先级",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimestampOrderPolicy {
    StrictIncreasing,
    NonDecreasing,
    AllowOutOfOrderWithinWindow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameOffsetClassification {
    Immediate,
    InBlock { offset_in_block: u32 },
    LateTolerated { late_frames: u64 },
    FutureQueued { frames_ahead: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PushOutcome {
    Enqueued {
        sequence: u64,
        watermark: WatermarkLevel,
    },
    Coalesced {
        param_id: u32,
        replaced_sequence: u64,
        watermark: WatermarkLevel,
    },
    DroppedOldestAndEnqueued {
        dropped_sequence: u64,
        enqueued_sequence: u64,
        watermark: WatermarkLevel,
    },
    RejectedNewest {
        sequence: u64,
        watermark: WatermarkLevel,
    },
    ShedLowPriority {
        sequence: u64,
        priority: ParamPriority,
        watermark: WatermarkLevel,
    },
    BlockingDenied {
        sequence: u64,
        watermark: WatermarkLevel,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParamRingSpecError {
    RequestedSlotsTooSmall {
        requested: usize,
        min_slots: usize,
    },
    MaxSlotsOutOfRange {
        max_slots: usize,
        min_slots: usize,
        hard_max: usize,
    },
    MaxSlotsNotPowerOfTwo {
        max_slots: usize,
    },
    RequestedSlotsNotPowerOfTwo {
        requested: usize,
    },
    AlignedSlotsExceedMax {
        aligned: usize,
        max_slots: usize,
    },
    InvalidSlotBytes {
        slot_bytes: usize,
    },
    InvalidCacheLineBytes {
        cache_line_bytes: usize,
    },
    ByteSizeOverflow,
    InvalidWatermarkOrder {
        low: usize,
        high: usize,
        critical: usize,
        usable_slots: usize,
    },
    InvalidWatermarkRatio {
        low: f64,
        high: f64,
        critical: f64,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBlockFrameCount {
        block_frame_count: u32,
    },
    FrameWindowOverflow,
    NonFiniteParamValue {
        sequence: u64,
        param_id: u32,
    },
    ParamValueOutOfRange {
        sequence: u64,
        param_id: u32,
        value: f64,
    },
    SequenceNotMonotonic {
        previous: u64,
        current: u64,
    },
    TimestampTooLate {
        sequence: u64,
        sample_frame: u64,
        min_allowed_frame: u64,
    },
    TimestampTooFarFuture {
        sequence: u64,
        sample_frame: u64,
        max_allowed_frame: u64,
    },
    TimestampOrderViolation {
        sequence: u64,
        previous_frame: u64,
        current_frame: u64,
    },
}

impl fmt::Display for ParamRingSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RequestedSlotsTooSmall {
                requested,
                min_slots,
            } => write!(
                f,
                "请求的无锁参数队列槽位数为 {}，小于最小允许值 {}",
                requested, min_slots
            ),
            Self::MaxSlotsOutOfRange {
                max_slots,
                min_slots,
                hard_max,
            } => write!(
                f,
                "队列最大槽位上限 {} 超出有效区间 [{}, {}]",
                max_slots, min_slots, hard_max
            ),
            Self::MaxSlotsNotPowerOfTwo { max_slots } => {
                write!(f, "队列最大槽位上限 {} 不是 2 的整数次幂", max_slots)
            }
            Self::RequestedSlotsNotPowerOfTwo { requested } => {
                write!(
                    f,
                    "严格对齐模式下请求槽位数 {} 不是 2 的整数次幂",
                    requested
                )
            }
            Self::AlignedSlotsExceedMax { aligned, max_slots } => write!(
                f,
                "2 的幂对齐后的槽位数 {} 超过允许上限 {}",
                aligned, max_slots
            ),
            Self::InvalidSlotBytes { slot_bytes } => write!(
                f,
                "单槽位字节数 {} 非法，必须位于 [8, 4096] 且为 8 字节对齐",
                slot_bytes
            ),
            Self::InvalidCacheLineBytes { cache_line_bytes } => write!(
                f,
                "缓存行字节数 {} 非法，必须为 [32, 256] 范围内的 2 的整数次幂",
                cache_line_bytes
            ),
            Self::ByteSizeOverflow => write!(f, "环形缓冲区字节尺寸计算发生算术溢出"),
            Self::InvalidWatermarkOrder {
                low,
                high,
                critical,
                usable_slots,
            } => write!(
                f,
                "水位线阈值不满足严格递增约束：低水位 {}、高水位 {}、临界水位 {}、可用槽位 {}",
                low, high, critical, usable_slots
            ),
            Self::InvalidWatermarkRatio {
                low,
                high,
                critical,
            } => write!(
                f,
                "水位线比例非法：低水位 {}、高水位 {}、临界水位 {} 必须为有限值且满足 0 < 低 < 高 < 临界 <= 1",
                low, high, critical
            ),
            Self::InvalidSampleRate { sample_rate_hz } => write!(
                f,
                "采样率 {} Hz 超出允许范围 [8000, 768000]",
                sample_rate_hz
            ),
            Self::InvalidBlockFrameCount { block_frame_count } => write!(
                f,
                "音频块帧数 {} 超出允许范围 [1, 65536]",
                block_frame_count
            ),
            Self::FrameWindowOverflow => write!(f, "音频块样本帧窗口起止计算发生整数溢出"),
            Self::NonFiniteParamValue { sequence, param_id } => write!(
                f,
                "序号 {} 的参数 {} 数值为非有限浮点值",
                sequence, param_id
            ),
            Self::ParamValueOutOfRange {
                sequence,
                param_id,
                value,
            } => write!(
                f,
                "序号 {} 的参数 {} 归一化数值 {} 超出 [0.0, 1.0] 区间",
                sequence, param_id, value
            ),
            Self::SequenceNotMonotonic { previous, current } => {
                write!(f, "事件序号未严格递增：前序 {}，当前 {}", previous, current)
            }
            Self::TimestampTooLate {
                sequence,
                sample_frame,
                min_allowed_frame,
            } => write!(
                f,
                "序号 {} 的样本帧戳 {} 过旧，早于最小允许帧 {}",
                sequence, sample_frame, min_allowed_frame
            ),
            Self::TimestampTooFarFuture {
                sequence,
                sample_frame,
                max_allowed_frame,
            } => write!(
                f,
                "序号 {} 的样本帧戳 {} 超前过多，晚于最大允许帧 {}",
                sequence, sample_frame, max_allowed_frame
            ),
            Self::TimestampOrderViolation {
                sequence,
                previous_frame,
                current_frame,
            } => write!(
                f,
                "序号 {} 的样本帧戳违反单调性约束：前序帧 {}，当前帧 {}",
                sequence, previous_frame, current_frame
            ),
        }
    }
}

impl Error for ParamRingSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RingCapacityConfig {
    pub requested_slots: usize,
    pub max_slots: usize,
    pub slot_bytes: usize,
    pub cache_line_bytes: usize,
    pub align_mode: CapacityAlignMode,
    pub indexing_scheme: IndexingScheme,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RingCapacityLayout {
    pub requested_slots: usize,
    pub aligned_slots: usize,
    pub usable_slots: usize,
    pub index_mask: usize,
    pub slot_bytes: usize,
    pub cache_line_bytes: usize,
    pub ring_buffer_bytes: usize,
    pub padded_total_bytes: usize,
    pub waste_slots: usize,
    pub utilization_ratio: f64,
}

impl RingCapacityLayout {
    pub fn slot_index(&self, sequence: u64) -> usize {
        (sequence as usize) & self.index_mask
    }
}

pub fn align_capacity_power_of_two(
    config: &RingCapacityConfig,
) -> Result<RingCapacityLayout, ParamRingSpecError> {
    if config.requested_slots < MIN_RING_SLOTS {
        return Err(ParamRingSpecError::RequestedSlotsTooSmall {
            requested: config.requested_slots,
            min_slots: MIN_RING_SLOTS,
        });
    }
    if config.max_slots < MIN_RING_SLOTS || config.max_slots > HARD_MAX_RING_SLOTS {
        return Err(ParamRingSpecError::MaxSlotsOutOfRange {
            max_slots: config.max_slots,
            min_slots: MIN_RING_SLOTS,
            hard_max: HARD_MAX_RING_SLOTS,
        });
    }
    if !config.max_slots.is_power_of_two() {
        return Err(ParamRingSpecError::MaxSlotsNotPowerOfTwo {
            max_slots: config.max_slots,
        });
    }
    if config.slot_bytes < MIN_SLOT_BYTES
        || config.slot_bytes > MAX_SLOT_BYTES
        || !config.slot_bytes.is_multiple_of(8)
    {
        return Err(ParamRingSpecError::InvalidSlotBytes {
            slot_bytes: config.slot_bytes,
        });
    }
    if config.cache_line_bytes < MIN_CACHE_LINE_BYTES
        || config.cache_line_bytes > MAX_CACHE_LINE_BYTES
        || !config.cache_line_bytes.is_power_of_two()
    {
        return Err(ParamRingSpecError::InvalidCacheLineBytes {
            cache_line_bytes: config.cache_line_bytes,
        });
    }

    let aligned_slots = match config.align_mode {
        CapacityAlignMode::ExactPowerOfTwo => {
            if !config.requested_slots.is_power_of_two() {
                return Err(ParamRingSpecError::RequestedSlotsNotPowerOfTwo {
                    requested: config.requested_slots,
                });
            }
            if config.requested_slots > config.max_slots {
                return Err(ParamRingSpecError::AlignedSlotsExceedMax {
                    aligned: config.requested_slots,
                    max_slots: config.max_slots,
                });
            }
            config.requested_slots
        }
        CapacityAlignMode::NextPowerOfTwo => {
            let next_pow2 = config
                .requested_slots
                .checked_next_power_of_two()
                .ok_or(ParamRingSpecError::ByteSizeOverflow)?;
            if next_pow2 > config.max_slots {
                return Err(ParamRingSpecError::AlignedSlotsExceedMax {
                    aligned: next_pow2,
                    max_slots: config.max_slots,
                });
            }
            next_pow2
        }
        CapacityAlignMode::NextPowerOfTwoClamped => {
            if config.requested_slots >= config.max_slots {
                config.max_slots
            } else {
                match config.requested_slots.checked_next_power_of_two() {
                    Some(v) if v <= config.max_slots => v,
                    _ => config.max_slots,
                }
            }
        }
    };

    let usable_slots = match config.indexing_scheme {
        IndexingScheme::WrappingCounter => aligned_slots,
        IndexingScheme::OneEmptySlot => aligned_slots - 1,
    };

    let ring_buffer_bytes = aligned_slots
        .checked_mul(config.slot_bytes)
        .ok_or(ParamRingSpecError::ByteSizeOverflow)?;
    let header_padding = config
        .cache_line_bytes
        .checked_mul(2)
        .ok_or(ParamRingSpecError::ByteSizeOverflow)?;
    let raw_total = ring_buffer_bytes
        .checked_add(header_padding)
        .ok_or(ParamRingSpecError::ByteSizeOverflow)?;
    let line_mask = config.cache_line_bytes - 1;
    let padded_total_bytes = raw_total
        .checked_add(line_mask)
        .ok_or(ParamRingSpecError::ByteSizeOverflow)?
        & !line_mask;

    let effective_requested = config.requested_slots.min(aligned_slots);
    let waste_slots = aligned_slots - effective_requested;
    let utilization_ratio = (effective_requested as f64) / (aligned_slots as f64);

    Ok(RingCapacityLayout {
        requested_slots: config.requested_slots,
        aligned_slots,
        usable_slots,
        index_mask: aligned_slots - 1,
        slot_bytes: config.slot_bytes,
        cache_line_bytes: config.cache_line_bytes,
        ring_buffer_bytes,
        padded_total_bytes,
        waste_slots,
        utilization_ratio,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WatermarkSpec {
    pub low_watermark_slots: usize,
    pub high_watermark_slots: usize,
    pub critical_watermark_slots: usize,
}

impl WatermarkSpec {
    pub fn validate(&self, usable_slots: usize) -> Result<(), ParamRingSpecError> {
        if self.low_watermark_slots == 0
            || self.low_watermark_slots >= self.high_watermark_slots
            || self.high_watermark_slots >= self.critical_watermark_slots
            || self.critical_watermark_slots > usable_slots
        {
            return Err(ParamRingSpecError::InvalidWatermarkOrder {
                low: self.low_watermark_slots,
                high: self.high_watermark_slots,
                critical: self.critical_watermark_slots,
                usable_slots,
            });
        }
        Ok(())
    }

    pub fn from_ratios(
        usable_slots: usize,
        low_ratio: f64,
        high_ratio: f64,
        critical_ratio: f64,
    ) -> Result<Self, ParamRingSpecError> {
        if !low_ratio.is_finite()
            || !high_ratio.is_finite()
            || !critical_ratio.is_finite()
            || low_ratio <= 0.0
            || low_ratio >= high_ratio
            || high_ratio >= critical_ratio
            || critical_ratio > 1.0
        {
            return Err(ParamRingSpecError::InvalidWatermarkRatio {
                low: low_ratio,
                high: high_ratio,
                critical: critical_ratio,
            });
        }
        let low = ((usable_slots as f64) * low_ratio).floor() as usize;
        let high = ((usable_slots as f64) * high_ratio).floor() as usize;
        let critical = ((usable_slots as f64) * critical_ratio).floor() as usize;
        let spec = Self {
            low_watermark_slots: low,
            high_watermark_slots: high,
            critical_watermark_slots: critical,
        };
        spec.validate(usable_slots)?;
        Ok(spec)
    }

    pub fn classify(&self, occupancy: usize, usable_slots: usize) -> WatermarkLevel {
        if occupancy >= usable_slots {
            WatermarkLevel::Full
        } else if occupancy >= self.critical_watermark_slots {
            WatermarkLevel::Critical
        } else if occupancy >= self.high_watermark_slots {
            WatermarkLevel::High
        } else if occupancy >= self.low_watermark_slots {
            WatermarkLevel::Elevated
        } else {
            WatermarkLevel::Normal
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SampleFrameWindow {
    pub block_start_frame: u64,
    pub block_frame_count: u32,
    pub sample_rate_hz: u32,
    pub max_late_frames: u64,
    pub max_lookahead_frames: u64,
    pub order_policy: TimestampOrderPolicy,
}

impl SampleFrameWindow {
    pub fn validate(&self) -> Result<u64, ParamRingSpecError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(ParamRingSpecError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.block_frame_count == 0 || self.block_frame_count > MAX_BLOCK_FRAMES {
            return Err(ParamRingSpecError::InvalidBlockFrameCount {
                block_frame_count: self.block_frame_count,
            });
        }
        let block_end = self
            .block_start_frame
            .checked_add(u64::from(self.block_frame_count))
            .ok_or(ParamRingSpecError::FrameWindowOverflow)?;
        let _max_allowed = block_end
            .checked_add(self.max_lookahead_frames)
            .ok_or(ParamRingSpecError::FrameWindowOverflow)?;
        Ok(block_end)
    }

    pub fn classify_frame(
        &self,
        sequence: u64,
        sample_frame: u64,
    ) -> Result<FrameOffsetClassification, ParamRingSpecError> {
        let block_end = self.validate()?;
        let min_allowed = self.block_start_frame.saturating_sub(self.max_late_frames);
        let max_allowed = block_end
            .checked_add(self.max_lookahead_frames)
            .ok_or(ParamRingSpecError::FrameWindowOverflow)?;

        if sample_frame < min_allowed {
            return Err(ParamRingSpecError::TimestampTooLate {
                sequence,
                sample_frame,
                min_allowed_frame: min_allowed,
            });
        }
        if sample_frame > max_allowed {
            return Err(ParamRingSpecError::TimestampTooFarFuture {
                sequence,
                sample_frame,
                max_allowed_frame: max_allowed,
            });
        }
        if sample_frame < self.block_start_frame {
            Ok(FrameOffsetClassification::LateTolerated {
                late_frames: self.block_start_frame - sample_frame,
            })
        } else if sample_frame == self.block_start_frame {
            Ok(FrameOffsetClassification::Immediate)
        } else if sample_frame < block_end {
            Ok(FrameOffsetClassification::InBlock {
                offset_in_block: (sample_frame - self.block_start_frame) as u32,
            })
        } else {
            Ok(FrameOffsetClassification::FutureQueued {
                frames_ahead: sample_frame - block_end,
            })
        }
    }

    pub fn block_duration_ms(&self) -> Result<f64, ParamRingSpecError> {
        let _ = self.validate()?;
        Ok((f64::from(self.block_frame_count) * 1000.0) / f64::from(self.sample_rate_hz))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParamEvent {
    pub sequence: u64,
    pub param_id: u32,
    pub sample_frame: u64,
    pub value_norm: f64,
    pub priority: ParamPriority,
}

impl ParamEvent {
    pub fn validate_value(&self) -> Result<(), ParamRingSpecError> {
        if !self.value_norm.is_finite() {
            return Err(ParamRingSpecError::NonFiniteParamValue {
                sequence: self.sequence,
                param_id: self.param_id,
            });
        }
        if !(0.0..=1.0).contains(&self.value_norm) {
            return Err(ParamRingSpecError::ParamValueOutOfRange {
                sequence: self.sequence,
                param_id: self.param_id,
                value: self.value_norm,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimestampValidationReport {
    pub total_events: usize,
    pub immediate_count: usize,
    pub in_block_count: usize,
    pub late_tolerated_count: usize,
    pub future_queued_count: usize,
    pub earliest_frame: Option<u64>,
    pub latest_frame: Option<u64>,
    pub min_inter_event_frames: Option<u64>,
    pub per_param_counts: BTreeMap<u32, usize>,
    pub latest_frame_by_param: BTreeMap<u32, u64>,
    pub touched_params: BTreeSet<u32>,
    pub priority_counts: BTreeMap<ParamPriority, usize>,
}

pub fn validate_event_batch(
    window: &SampleFrameWindow,
    events: &[ParamEvent],
) -> Result<TimestampValidationReport, ParamRingSpecError> {
    let _ = window.validate()?;

    let mut immediate_count = 0usize;
    let mut in_block_count = 0usize;
    let mut late_tolerated_count = 0usize;
    let mut future_queued_count = 0usize;
    let mut earliest_frame: Option<u64> = None;
    let mut latest_frame: Option<u64> = None;
    let mut min_inter_event_frames: Option<u64> = None;
    let mut per_param_counts: BTreeMap<u32, usize> = BTreeMap::new();
    let mut latest_frame_by_param: BTreeMap<u32, u64> = BTreeMap::new();
    let mut touched_params: BTreeSet<u32> = BTreeSet::new();
    let mut priority_counts: BTreeMap<ParamPriority, usize> = BTreeMap::new();

    let mut prev_sequence: Option<u64> = None;
    let mut prev_frame: Option<u64> = None;

    for event in events {
        event.validate_value()?;

        if let Some(prev_seq) = prev_sequence
            && event.sequence <= prev_seq
        {
            return Err(ParamRingSpecError::SequenceNotMonotonic {
                previous: prev_seq,
                current: event.sequence,
            });
        }
        prev_sequence = Some(event.sequence);

        let classification = window.classify_frame(event.sequence, event.sample_frame)?;
        match classification {
            FrameOffsetClassification::Immediate => immediate_count += 1,
            FrameOffsetClassification::InBlock { .. } => in_block_count += 1,
            FrameOffsetClassification::LateTolerated { .. } => late_tolerated_count += 1,
            FrameOffsetClassification::FutureQueued { .. } => future_queued_count += 1,
        }

        if let Some(pf) = prev_frame {
            match window.order_policy {
                TimestampOrderPolicy::StrictIncreasing => {
                    if event.sample_frame <= pf {
                        return Err(ParamRingSpecError::TimestampOrderViolation {
                            sequence: event.sequence,
                            previous_frame: pf,
                            current_frame: event.sample_frame,
                        });
                    }
                    let delta = event.sample_frame - pf;
                    min_inter_event_frames = Some(match min_inter_event_frames {
                        Some(curr) => curr.min(delta),
                        None => delta,
                    });
                }
                TimestampOrderPolicy::NonDecreasing => {
                    if event.sample_frame < pf {
                        return Err(ParamRingSpecError::TimestampOrderViolation {
                            sequence: event.sequence,
                            previous_frame: pf,
                            current_frame: event.sample_frame,
                        });
                    }
                    let delta = event.sample_frame - pf;
                    min_inter_event_frames = Some(match min_inter_event_frames {
                        Some(curr) => curr.min(delta),
                        None => delta,
                    });
                }
                TimestampOrderPolicy::AllowOutOfOrderWithinWindow => {
                    let delta = event.sample_frame.abs_diff(pf);
                    min_inter_event_frames = Some(match min_inter_event_frames {
                        Some(curr) => curr.min(delta),
                        None => delta,
                    });
                }
            }
        }
        prev_frame = Some(event.sample_frame);

        earliest_frame = Some(match earliest_frame {
            Some(curr) => curr.min(event.sample_frame),
            None => event.sample_frame,
        });
        latest_frame = Some(match latest_frame {
            Some(curr) => curr.max(event.sample_frame),
            None => event.sample_frame,
        });

        let param_entry = per_param_counts.entry(event.param_id).or_insert(0);
        *param_entry += 1;

        latest_frame_by_param
            .entry(event.param_id)
            .and_modify(|frame| {
                if event.sample_frame > *frame {
                    *frame = event.sample_frame;
                }
            })
            .or_insert(event.sample_frame);

        touched_params.insert(event.param_id);

        let prio_entry = priority_counts.entry(event.priority).or_insert(0);
        *prio_entry += 1;
    }

    Ok(TimestampValidationReport {
        total_events: events.len(),
        immediate_count,
        in_block_count,
        late_tolerated_count,
        future_queued_count,
        earliest_frame,
        latest_frame,
        min_inter_event_frames,
        per_param_counts,
        latest_frame_by_param,
        touched_params,
        priority_counts,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RingTelemetrySnapshot {
    pub occupancy: usize,
    pub usable_slots: usize,
    pub free_slots: usize,
    pub watermark: WatermarkLevel,
    pub pushed_count: u64,
    pub popped_count: u64,
    pub coalesced_count: u64,
    pub dropped_oldest_count: u64,
    pub rejected_count: u64,
    pub shed_count: u64,
    pub blocking_denied_count: u64,
    pub peak_occupancy: usize,
    pub high_watermark_hits: u64,
    pub critical_watermark_hits: u64,
}

#[derive(Debug, Clone)]
pub struct SpscParamRingSpecSim {
    layout: RingCapacityLayout,
    watermarks: WatermarkSpec,
    overflow_policy: OverflowPolicy,
    queue: Vec<ParamEvent>,
    last_sequence: Option<u64>,
    last_frame: Option<u64>,
    pushed_count: u64,
    popped_count: u64,
    coalesced_count: u64,
    dropped_oldest_count: u64,
    rejected_count: u64,
    shed_count: u64,
    blocking_denied_count: u64,
    peak_occupancy: usize,
    high_watermark_hits: u64,
    critical_watermark_hits: u64,
}

impl SpscParamRingSpecSim {
    pub fn new(
        capacity_config: &RingCapacityConfig,
        watermarks: WatermarkSpec,
        overflow_policy: OverflowPolicy,
    ) -> Result<Self, ParamRingSpecError> {
        let layout = align_capacity_power_of_two(capacity_config)?;
        watermarks.validate(layout.usable_slots)?;
        Ok(Self {
            layout,
            watermarks,
            overflow_policy,
            queue: Vec::with_capacity(layout.usable_slots),
            last_sequence: None,
            last_frame: None,
            pushed_count: 0,
            popped_count: 0,
            coalesced_count: 0,
            dropped_oldest_count: 0,
            rejected_count: 0,
            shed_count: 0,
            blocking_denied_count: 0,
            peak_occupancy: 0,
            high_watermark_hits: 0,
            critical_watermark_hits: 0,
        })
    }

    pub fn layout(&self) -> RingCapacityLayout {
        self.layout
    }

    pub fn overflow_policy(&self) -> OverflowPolicy {
        self.overflow_policy
    }

    pub fn occupancy(&self) -> usize {
        self.queue.len()
    }

    pub fn free_slots(&self) -> usize {
        self.layout.usable_slots.saturating_sub(self.queue.len())
    }

    pub fn watermark_level(&self) -> WatermarkLevel {
        self.watermarks
            .classify(self.queue.len(), self.layout.usable_slots)
    }

    pub fn push(
        &mut self,
        window: &SampleFrameWindow,
        event: ParamEvent,
    ) -> Result<PushOutcome, ParamRingSpecError> {
        event.validate_value()?;
        let _ = window.classify_frame(event.sequence, event.sample_frame)?;

        if let Some(prev_seq) = self.last_sequence
            && event.sequence <= prev_seq
        {
            return Err(ParamRingSpecError::SequenceNotMonotonic {
                previous: prev_seq,
                current: event.sequence,
            });
        }
        if let Some(prev_frame) = self.last_frame {
            match window.order_policy {
                TimestampOrderPolicy::StrictIncreasing if event.sample_frame <= prev_frame => {
                    return Err(ParamRingSpecError::TimestampOrderViolation {
                        sequence: event.sequence,
                        previous_frame: prev_frame,
                        current_frame: event.sample_frame,
                    });
                }
                TimestampOrderPolicy::NonDecreasing if event.sample_frame < prev_frame => {
                    return Err(ParamRingSpecError::TimestampOrderViolation {
                        sequence: event.sequence,
                        previous_frame: prev_frame,
                        current_frame: event.sample_frame,
                    });
                }
                _ => {}
            }
        }

        let current_level = self.watermark_level();

        if self.overflow_policy == OverflowPolicy::ShedNonCritical
            && (current_level == WatermarkLevel::Critical || current_level == WatermarkLevel::Full)
            && event.priority < ParamPriority::High
        {
            self.last_sequence = Some(event.sequence);
            self.last_frame = Some(event.sample_frame);
            self.shed_count += 1;
            return Ok(PushOutcome::ShedLowPriority {
                sequence: event.sequence,
                priority: event.priority,
                watermark: current_level,
            });
        }

        if self.queue.len() >= self.layout.usable_slots {
            match self.overflow_policy {
                OverflowPolicy::RejectNewest => {
                    self.last_sequence = Some(event.sequence);
                    self.last_frame = Some(event.sample_frame);
                    self.rejected_count += 1;
                    return Ok(PushOutcome::RejectedNewest {
                        sequence: event.sequence,
                        watermark: WatermarkLevel::Full,
                    });
                }
                OverflowPolicy::BlockProducerDenied => {
                    self.last_sequence = Some(event.sequence);
                    self.last_frame = Some(event.sample_frame);
                    self.blocking_denied_count += 1;
                    return Ok(PushOutcome::BlockingDenied {
                        sequence: event.sequence,
                        watermark: WatermarkLevel::Full,
                    });
                }
                OverflowPolicy::DropOldest => {
                    let dropped = self.queue.remove(0);
                    self.queue.push(event);
                    self.last_sequence = Some(event.sequence);
                    self.last_frame = Some(event.sample_frame);
                    self.dropped_oldest_count += 1;
                    self.pushed_count += 1;
                    let level = self.record_occupancy_stats();
                    return Ok(PushOutcome::DroppedOldestAndEnqueued {
                        dropped_sequence: dropped.sequence,
                        enqueued_sequence: event.sequence,
                        watermark: level,
                    });
                }
                OverflowPolicy::CoalesceSameParam => {
                    if let Some(pos) = self
                        .queue
                        .iter()
                        .rposition(|item| item.param_id == event.param_id)
                    {
                        let replaced_seq = self.queue[pos].sequence;
                        self.queue[pos] = event;
                        self.last_sequence = Some(event.sequence);
                        self.last_frame = Some(event.sample_frame);
                        self.coalesced_count += 1;
                        let level = self.record_occupancy_stats();
                        return Ok(PushOutcome::Coalesced {
                            param_id: event.param_id,
                            replaced_sequence: replaced_seq,
                            watermark: level,
                        });
                    }
                    self.last_sequence = Some(event.sequence);
                    self.last_frame = Some(event.sample_frame);
                    self.rejected_count += 1;
                    return Ok(PushOutcome::RejectedNewest {
                        sequence: event.sequence,
                        watermark: WatermarkLevel::Full,
                    });
                }
                OverflowPolicy::ShedNonCritical => {
                    if let Some(pos) = self
                        .queue
                        .iter()
                        .position(|item| item.priority < ParamPriority::High)
                    {
                        let dropped = self.queue.remove(pos);
                        self.queue.push(event);
                        self.last_sequence = Some(event.sequence);
                        self.last_frame = Some(event.sample_frame);
                        self.shed_count += 1;
                        self.pushed_count += 1;
                        let level = self.record_occupancy_stats();
                        return Ok(PushOutcome::DroppedOldestAndEnqueued {
                            dropped_sequence: dropped.sequence,
                            enqueued_sequence: event.sequence,
                            watermark: level,
                        });
                    }
                    self.last_sequence = Some(event.sequence);
                    self.last_frame = Some(event.sample_frame);
                    self.rejected_count += 1;
                    return Ok(PushOutcome::RejectedNewest {
                        sequence: event.sequence,
                        watermark: WatermarkLevel::Full,
                    });
                }
            }
        }

        self.queue.push(event);
        self.last_sequence = Some(event.sequence);
        self.last_frame = Some(event.sample_frame);
        self.pushed_count += 1;
        let level = self.record_occupancy_stats();
        Ok(PushOutcome::Enqueued {
            sequence: event.sequence,
            watermark: level,
        })
    }

    pub fn pop(&mut self) -> Option<ParamEvent> {
        if self.queue.is_empty() {
            return None;
        }
        let item = self.queue.remove(0);
        self.popped_count += 1;
        Some(item)
    }

    pub fn drain_for_block(
        &mut self,
        window: &SampleFrameWindow,
    ) -> Result<Vec<(u32, ParamEvent)>, ParamRingSpecError> {
        let block_end = window.validate()?;
        let mut drained = Vec::new();
        let mut remaining = Vec::new();

        for event in self.queue.drain(..) {
            if event.sample_frame < block_end {
                let offset = event.sample_frame.saturating_sub(window.block_start_frame) as u32;
                drained.push((offset, event));
                self.popped_count += 1;
            } else {
                remaining.push(event);
            }
        }

        self.queue = remaining;
        Ok(drained)
    }

    pub fn telemetry(&self) -> RingTelemetrySnapshot {
        RingTelemetrySnapshot {
            occupancy: self.queue.len(),
            usable_slots: self.layout.usable_slots,
            free_slots: self.free_slots(),
            watermark: self.watermark_level(),
            pushed_count: self.pushed_count,
            popped_count: self.popped_count,
            coalesced_count: self.coalesced_count,
            dropped_oldest_count: self.dropped_oldest_count,
            rejected_count: self.rejected_count,
            shed_count: self.shed_count,
            blocking_denied_count: self.blocking_denied_count,
            peak_occupancy: self.peak_occupancy,
            high_watermark_hits: self.high_watermark_hits,
            critical_watermark_hits: self.critical_watermark_hits,
        }
    }

    fn record_occupancy_stats(&mut self) -> WatermarkLevel {
        let occ = self.queue.len();
        if occ > self.peak_occupancy {
            self.peak_occupancy = occ;
        }
        let level = self.watermarks.classify(occ, self.layout.usable_slots);
        if level >= WatermarkLevel::High {
            self.high_watermark_hits += 1;
        }
        if level >= WatermarkLevel::Critical {
            self.critical_watermark_hits += 1;
        }
        level
    }
}

#[cfg(test)]
mod tests;
