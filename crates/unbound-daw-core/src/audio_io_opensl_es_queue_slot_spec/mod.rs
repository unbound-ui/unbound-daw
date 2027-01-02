use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 192_000;
const MIN_CHANNELS: u16 = 1;
const MAX_CHANNELS: u16 = 8;
const MIN_BURST_FRAMES: u32 = 16;
const MAX_BURST_FRAMES: u32 = 4_096;
const MAX_SLOT_FRAMES: u32 = 16_384;
const MIN_SLOT_COUNT: usize = 2;
const MAX_SLOT_COUNT: usize = 32;
const MIN_DEADLINE_BPS: u16 = 1_000;
const MAX_DEADLINE_BPS: u16 = 9_500;
const BPS_DENOMINATOR: u64 = 10_000;
const MICROS_PER_SECOND: u64 = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum QueueDirection {
    Playback,
    Capture,
    FullDuplex,
}

impl QueueDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Playback => "播放队列",
            Self::Capture => "采集队列",
            Self::FullDuplex => "全双工队列",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SampleFormat {
    Pcm16Le,
    Pcm24Packed,
    Pcm32Float,
}

impl SampleFormat {
    pub fn bytes_per_sample(self) -> u32 {
        match self {
            Self::Pcm16Le => 2,
            Self::Pcm24Packed => 3,
            Self::Pcm32Float => 4,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Pcm16Le => "16位小端整型",
            Self::Pcm24Packed => "24位紧凑整型",
            Self::Pcm32Float => "32位浮点",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PerformanceMode {
    LowLatency,
    Balanced,
    PowerSaving,
}

impl PerformanceMode {
    pub fn max_recommended_slots(self) -> usize {
        match self {
            Self::LowLatency => 8,
            Self::Balanced => 16,
            Self::PowerSaving => 32,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LowLatency => "低延迟",
            Self::Balanced => "均衡",
            Self::PowerSaving => "省电",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SlotState {
    Free,
    Filling,
    Queued,
    InFlight,
    Draining,
}

impl SlotState {
    pub fn is_active(self) -> bool {
        matches!(self, Self::Queued | Self::InFlight | Self::Draining)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Free => "空闲",
            Self::Filling => "填充中",
            Self::Queued => "已入队",
            Self::InFlight => "硬件消费中",
            Self::Draining => "排空中",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WatermarkZone {
    Underrun,
    Low,
    Nominal,
    High,
    Overrun,
}

impl WatermarkZone {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Underrun => "欠载",
            Self::Low => "低水线",
            Self::Nominal => "正常",
            Self::High => "高水线",
            Self::Overrun => "溢出",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CallbackVerdict {
    EnqueueMore,
    Hold,
    DrainNow,
    RecoverUnderrun,
    RecoverOverrun,
}

impl CallbackVerdict {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EnqueueMore => "补充入队",
            Self::Hold => "保持稳态",
            Self::DrainNow => "立即排空",
            Self::RecoverUnderrun => "欠载恢复",
            Self::RecoverOverrun => "溢出恢复",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueueSlotError {
    EmptyQueueName,
    EmptySupportedRates,
    SampleRateOutOfRange {
        rate_hz: u32,
    },
    UnsupportedSampleRate {
        rate_hz: u32,
    },
    ChannelCountOutOfRange {
        channels: u16,
    },
    NativeBurstOutOfRange {
        frames: u32,
    },
    SlotFramesOutOfRange {
        frames: u32,
    },
    SlotFramesNotAligned {
        frames: u32,
        burst: u32,
    },
    SlotCountOutOfRange {
        count: usize,
    },
    WatermarkOrderInvalid {
        low: usize,
        target: usize,
        high: usize,
        count: usize,
    },
    DeadlineRatioOutOfRange {
        bps: u16,
    },
    MaxLatencyZero,
    LatencyBudgetExceeded {
        target_us: u64,
        max_us: u64,
    },
    SnapshotSlotCountMismatch {
        expected_count: usize,
        actual_count: usize,
    },
    SlotIndexOutOfRange {
        index: usize,
        count: usize,
    },
    DuplicateSlotIndex {
        index: usize,
    },
    DuplicateSlotSequence {
        sequence: u64,
    },
    SlotValidFramesOutOfRange {
        index: usize,
        valid_frames: u32,
        capacity_frames: u32,
    },
    FreeSlotNotEmpty {
        index: usize,
        valid_frames: u32,
    },
    ActiveSlotEmpty {
        index: usize,
    },
    PartialSlotForbidden {
        index: usize,
        valid_frames: u32,
        capacity_frames: u32,
    },
    DuplicateQueueName {
        name: String,
    },
    QueueNotFound {
        name: String,
    },
    ArithmeticOverflow,
}

impl fmt::Display for QueueSlotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyQueueName => write!(f, "缓冲队列名称不能为空"),
            Self::EmptySupportedRates => write!(f, "支持的采样率集合不能为空"),
            Self::SampleRateOutOfRange { rate_hz } => {
                write!(
                    f,
                    "采样率 {rate_hz} Hz 超出有效范围 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz"
                )
            }
            Self::UnsupportedSampleRate { rate_hz } => {
                write!(f, "当前采样率 {rate_hz} Hz 不在设备支持列表中")
            }
            Self::ChannelCountOutOfRange { channels } => {
                write!(
                    f,
                    "声道数 {channels} 超出有效范围 {MIN_CHANNELS}..={MAX_CHANNELS}"
                )
            }
            Self::NativeBurstOutOfRange { frames } => {
                write!(
                    f,
                    "原生突发帧数 {frames} 超出有效范围 {MIN_BURST_FRAMES}..={MAX_BURST_FRAMES}"
                )
            }
            Self::SlotFramesOutOfRange { frames } => {
                write!(
                    f,
                    "单槽位帧数 {frames} 超出有效范围 {MIN_BURST_FRAMES}..={MAX_SLOT_FRAMES}"
                )
            }
            Self::SlotFramesNotAligned { frames, burst } => {
                write!(f, "单槽位帧数 {frames} 必须是原生突发帧数 {burst} 的整数倍")
            }
            Self::SlotCountOutOfRange { count } => {
                write!(
                    f,
                    "队列槽位数量 {count} 超出有效范围 {MIN_SLOT_COUNT}..={MAX_SLOT_COUNT}"
                )
            }
            Self::WatermarkOrderInvalid {
                low,
                target,
                high,
                count,
            } => {
                write!(
                    f,
                    "水线配置非法：低水线 {low}、目标 {target}、高水线 {high} 与槽位总数 {count} 不满足顺序约束"
                )
            }
            Self::DeadlineRatioOutOfRange { bps } => {
                write!(
                    f,
                    "回调截止比例 {bps} bps 超出有效范围 {MIN_DEADLINE_BPS}..={MAX_DEADLINE_BPS}"
                )
            }
            Self::MaxLatencyZero => write!(f, "最大总延迟预算必须大于 0 微秒"),
            Self::LatencyBudgetExceeded { target_us, max_us } => {
                write!(f, "目标缓冲延迟 {target_us} 微秒超过预算上限 {max_us} 微秒")
            }
            Self::SnapshotSlotCountMismatch {
                expected_count,
                actual_count,
            } => {
                write!(
                    f,
                    "快照槽位数量不匹配：应为 {expected_count}，实际为 {actual_count}"
                )
            }
            Self::SlotIndexOutOfRange { index, count } => {
                write!(f, "槽位索引 {index} 越界，有效范围为 0..{count}")
            }
            Self::DuplicateSlotIndex { index } => {
                write!(f, "快照中存在重复的槽位索引 {index}")
            }
            Self::DuplicateSlotSequence { sequence } => {
                write!(f, "快照中存在重复的非零槽位序号 {sequence}")
            }
            Self::SlotValidFramesOutOfRange {
                index,
                valid_frames,
                capacity_frames,
            } => {
                write!(
                    f,
                    "槽位 {index} 有效帧数 {valid_frames} 超过槽位容量 {capacity_frames}"
                )
            }
            Self::FreeSlotNotEmpty {
                index,
                valid_frames,
            } => {
                write!(
                    f,
                    "空闲槽位 {index} 不应包含有效数据（当前 {valid_frames} 帧）"
                )
            }
            Self::ActiveSlotEmpty { index } => {
                write!(f, "活跃槽位 {index} 的有效帧数必须大于 0")
            }
            Self::PartialSlotForbidden {
                index,
                valid_frames,
                capacity_frames,
            } => {
                write!(
                    f,
                    "当前配置禁止部分填充槽位：槽位 {index} 仅有 {valid_frames}/{capacity_frames} 帧"
                )
            }
            Self::DuplicateQueueName { name } => {
                write!(f, "缓冲队列配置名称重复：{name}")
            }
            Self::QueueNotFound { name } => {
                write!(f, "未找到指定的缓冲队列配置：{name}")
            }
            Self::ArithmeticOverflow => write!(f, "延迟或缓冲区容量计算发生整数溢出"),
        }
    }
}

impl core::error::Error for QueueSlotError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenSlQueueSpec {
    pub queue_name: String,
    pub direction: QueueDirection,
    pub performance_mode: PerformanceMode,
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub sample_format: SampleFormat,
    pub native_burst_frames: u32,
    pub frames_per_slot: u32,
    pub slot_count: usize,
    pub low_watermark_slots: usize,
    pub target_fill_slots: usize,
    pub high_watermark_slots: usize,
    pub max_total_latency_us: u32,
    pub callback_deadline_ratio_bps: u16,
    pub allow_partial_last_slot: bool,
    pub supported_sample_rates_hz: BTreeSet<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueueSlotEntry {
    pub slot_index: usize,
    pub state: SlotState,
    pub valid_frames: u32,
    pub sequence: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueSnapshot {
    pub slots: Vec<QueueSlotEntry>,
    pub total_callbacks: u64,
    pub underrun_events: u64,
    pub overrun_events: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatermarkEvaluation {
    pub queued_slots: usize,
    pub in_flight_slots: usize,
    pub free_slots: usize,
    pub active_slots: usize,
    pub zone: WatermarkZone,
    pub verdict: CallbackVerdict,
    pub recommended_enqueue_slots: usize,
    pub buffered_frames: u64,
    pub buffered_latency_us: u64,
    pub callback_budget_us: u64,
    pub note_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueAuditReport {
    pub queue_name: String,
    pub slot_bytes: u64,
    pub total_pool_bytes: u64,
    pub slot_duration_us: u64,
    pub total_capacity_us: u64,
    pub target_latency_us: u64,
    pub callback_deadline_us: u64,
    pub state_counts: BTreeMap<SlotState, usize>,
    pub zone: WatermarkZone,
    pub verdict: CallbackVerdict,
    pub warnings_zh: Vec<String>,
}

#[derive(Debug, Default, Clone)]
pub struct QueueSlotRegistry {
    specs: BTreeMap<String, OpenSlQueueSpec>,
}

impl QueueSlotRegistry {
    pub fn new() -> Self {
        Self {
            specs: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, spec: OpenSlQueueSpec) -> Result<(), QueueSlotError> {
        validate_queue_spec(&spec)?;
        let key = spec.queue_name.trim().to_string();
        if self.specs.contains_key(&key) {
            return Err(QueueSlotError::DuplicateQueueName { name: key });
        }
        self.specs.insert(key, spec);
        Ok(())
    }

    pub fn get(&self, name: &str) -> Option<&OpenSlQueueSpec> {
        self.specs.get(name.trim())
    }

    pub fn remove(&mut self, name: &str) -> Result<OpenSlQueueSpec, QueueSlotError> {
        let key = name.trim();
        self.specs
            .remove(key)
            .ok_or_else(|| QueueSlotError::QueueNotFound {
                name: key.to_string(),
            })
    }

    pub fn names(&self) -> Vec<String> {
        self.specs.keys().cloned().collect()
    }

    pub fn len(&self) -> usize {
        self.specs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.specs.is_empty()
    }
}

pub fn frames_to_micros(frames: u64, sample_rate_hz: u32) -> Result<u64, QueueSlotError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(QueueSlotError::SampleRateOutOfRange {
            rate_hz: sample_rate_hz,
        });
    }
    let scaled = frames
        .checked_mul(MICROS_PER_SECOND)
        .ok_or(QueueSlotError::ArithmeticOverflow)?;
    Ok(scaled / u64::from(sample_rate_hz))
}

pub fn slot_buffer_bytes(spec: &OpenSlQueueSpec) -> Result<u64, QueueSlotError> {
    let frame_bytes = u64::from(spec.channel_count)
        .checked_mul(u64::from(spec.sample_format.bytes_per_sample()))
        .ok_or(QueueSlotError::ArithmeticOverflow)?;
    u64::from(spec.frames_per_slot)
        .checked_mul(frame_bytes)
        .ok_or(QueueSlotError::ArithmeticOverflow)
}

pub fn validate_queue_spec(spec: &OpenSlQueueSpec) -> Result<(), QueueSlotError> {
    if spec.queue_name.trim().is_empty() {
        return Err(QueueSlotError::EmptyQueueName);
    }
    if spec.supported_sample_rates_hz.is_empty() {
        return Err(QueueSlotError::EmptySupportedRates);
    }
    for &rate in &spec.supported_sample_rates_hz {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&rate) {
            return Err(QueueSlotError::SampleRateOutOfRange { rate_hz: rate });
        }
    }
    if !spec
        .supported_sample_rates_hz
        .contains(&spec.sample_rate_hz)
    {
        return Err(QueueSlotError::UnsupportedSampleRate {
            rate_hz: spec.sample_rate_hz,
        });
    }
    if !(MIN_CHANNELS..=MAX_CHANNELS).contains(&spec.channel_count) {
        return Err(QueueSlotError::ChannelCountOutOfRange {
            channels: spec.channel_count,
        });
    }
    if !(MIN_BURST_FRAMES..=MAX_BURST_FRAMES).contains(&spec.native_burst_frames) {
        return Err(QueueSlotError::NativeBurstOutOfRange {
            frames: spec.native_burst_frames,
        });
    }
    if !(MIN_BURST_FRAMES..=MAX_SLOT_FRAMES).contains(&spec.frames_per_slot) {
        return Err(QueueSlotError::SlotFramesOutOfRange {
            frames: spec.frames_per_slot,
        });
    }
    if spec.frames_per_slot % spec.native_burst_frames != 0 {
        return Err(QueueSlotError::SlotFramesNotAligned {
            frames: spec.frames_per_slot,
            burst: spec.native_burst_frames,
        });
    }
    if !(MIN_SLOT_COUNT..=MAX_SLOT_COUNT).contains(&spec.slot_count) {
        return Err(QueueSlotError::SlotCountOutOfRange {
            count: spec.slot_count,
        });
    }
    let valid_order = spec.low_watermark_slots >= 1
        && spec.low_watermark_slots <= spec.target_fill_slots
        && spec.target_fill_slots <= spec.high_watermark_slots
        && spec.high_watermark_slots <= spec.slot_count
        && (spec.slot_count == 2 || spec.low_watermark_slots < spec.high_watermark_slots);
    if !valid_order {
        return Err(QueueSlotError::WatermarkOrderInvalid {
            low: spec.low_watermark_slots,
            target: spec.target_fill_slots,
            high: spec.high_watermark_slots,
            count: spec.slot_count,
        });
    }
    if !(MIN_DEADLINE_BPS..=MAX_DEADLINE_BPS).contains(&spec.callback_deadline_ratio_bps) {
        return Err(QueueSlotError::DeadlineRatioOutOfRange {
            bps: spec.callback_deadline_ratio_bps,
        });
    }
    if spec.max_total_latency_us == 0 {
        return Err(QueueSlotError::MaxLatencyZero);
    }
    let target_frames = u64::from(spec.frames_per_slot)
        .checked_mul(spec.target_fill_slots as u64)
        .ok_or(QueueSlotError::ArithmeticOverflow)?;
    let target_us = frames_to_micros(target_frames, spec.sample_rate_hz)?;
    let max_us = u64::from(spec.max_total_latency_us);
    if target_us > max_us {
        return Err(QueueSlotError::LatencyBudgetExceeded { target_us, max_us });
    }
    let _ = slot_buffer_bytes(spec)?
        .checked_mul(spec.slot_count as u64)
        .ok_or(QueueSlotError::ArithmeticOverflow)?;
    Ok(())
}

pub fn validate_snapshot(
    spec: &OpenSlQueueSpec,
    snapshot: &QueueSnapshot,
) -> Result<(), QueueSlotError> {
    validate_queue_spec(spec)?;
    if snapshot.slots.len() != spec.slot_count {
        return Err(QueueSlotError::SnapshotSlotCountMismatch {
            expected_count: spec.slot_count,
            actual_count: snapshot.slots.len(),
        });
    }
    let mut seen_indices = BTreeSet::new();
    let mut seen_sequences = BTreeSet::new();
    let mut partial_indices = Vec::new();
    for entry in &snapshot.slots {
        if entry.slot_index >= spec.slot_count {
            return Err(QueueSlotError::SlotIndexOutOfRange {
                index: entry.slot_index,
                count: spec.slot_count,
            });
        }
        if !seen_indices.insert(entry.slot_index) {
            return Err(QueueSlotError::DuplicateSlotIndex {
                index: entry.slot_index,
            });
        }
        if entry.sequence != 0 && !seen_sequences.insert(entry.sequence) {
            return Err(QueueSlotError::DuplicateSlotSequence {
                sequence: entry.sequence,
            });
        }
        if entry.valid_frames > spec.frames_per_slot {
            return Err(QueueSlotError::SlotValidFramesOutOfRange {
                index: entry.slot_index,
                valid_frames: entry.valid_frames,
                capacity_frames: spec.frames_per_slot,
            });
        }
        if entry.state == SlotState::Free && entry.valid_frames != 0 {
            return Err(QueueSlotError::FreeSlotNotEmpty {
                index: entry.slot_index,
                valid_frames: entry.valid_frames,
            });
        }
        if entry.state.is_active() && entry.valid_frames == 0 {
            return Err(QueueSlotError::ActiveSlotEmpty {
                index: entry.slot_index,
            });
        }
        if entry.state.is_active() && entry.valid_frames < spec.frames_per_slot {
            partial_indices.push((entry.slot_index, entry.valid_frames));
        }
    }
    if !spec.allow_partial_last_slot {
        if let Some((index, valid_frames)) = partial_indices.first().copied() {
            return Err(QueueSlotError::PartialSlotForbidden {
                index,
                valid_frames,
                capacity_frames: spec.frames_per_slot,
            });
        }
    } else if partial_indices.len() > 1 {
        let (index, valid_frames) = partial_indices[0];
        return Err(QueueSlotError::PartialSlotForbidden {
            index,
            valid_frames,
            capacity_frames: spec.frames_per_slot,
        });
    }
    Ok(())
}

pub fn evaluate_watermark(
    spec: &OpenSlQueueSpec,
    snapshot: &QueueSnapshot,
) -> Result<WatermarkEvaluation, QueueSlotError> {
    plan_callback_action(spec, snapshot, 0)
}

pub fn plan_callback_action(
    spec: &OpenSlQueueSpec,
    snapshot: &QueueSnapshot,
    callback_elapsed_us: u64,
) -> Result<WatermarkEvaluation, QueueSlotError> {
    validate_snapshot(spec, snapshot)?;
    let mut queued_slots = 0usize;
    let mut in_flight_slots = 0usize;
    let mut free_slots = 0usize;
    let mut draining_slots = 0usize;
    let mut buffered_frames = 0u64;

    for entry in &snapshot.slots {
        match entry.state {
            SlotState::Free => free_slots += 1,
            SlotState::Filling => {}
            SlotState::Queued => {
                queued_slots += 1;
                buffered_frames = buffered_frames
                    .checked_add(u64::from(entry.valid_frames))
                    .ok_or(QueueSlotError::ArithmeticOverflow)?;
            }
            SlotState::InFlight => {
                in_flight_slots += 1;
                buffered_frames = buffered_frames
                    .checked_add(u64::from(entry.valid_frames))
                    .ok_or(QueueSlotError::ArithmeticOverflow)?;
            }
            SlotState::Draining => {
                draining_slots += 1;
                buffered_frames = buffered_frames
                    .checked_add(u64::from(entry.valid_frames))
                    .ok_or(QueueSlotError::ArithmeticOverflow)?;
            }
        }
    }

    let active_slots = queued_slots + in_flight_slots + draining_slots;
    let slot_duration_us = frames_to_micros(u64::from(spec.frames_per_slot), spec.sample_rate_hz)?;
    let callback_budget_us = slot_duration_us
        .checked_mul(u64::from(spec.callback_deadline_ratio_bps))
        .ok_or(QueueSlotError::ArithmeticOverflow)?
        / BPS_DENOMINATOR;
    let buffered_latency_us = frames_to_micros(buffered_frames, spec.sample_rate_hz)?;

    let (zone, verdict, recommended_enqueue_slots, mut note_zh) = if active_slots == 0 {
        let need = spec.target_fill_slots.min(free_slots);
        (
            WatermarkZone::Underrun,
            CallbackVerdict::RecoverUnderrun,
            need,
            String::from("活跃槽位已归零，触发欠载恢复并优先预填至目标水线"),
        )
    } else if active_slots < spec.low_watermark_slots {
        let deficit = spec.target_fill_slots.saturating_sub(active_slots);
        (
            WatermarkZone::Low,
            CallbackVerdict::EnqueueMore,
            deficit.min(free_slots),
            String::from("当前水线低于下限阈值，回调应补充新槽位以防断流"),
        )
    } else if active_slots > spec.high_watermark_slots {
        if active_slots == spec.slot_count && free_slots == 0 {
            (
                WatermarkZone::Overrun,
                CallbackVerdict::RecoverOverrun,
                0,
                String::from("所有槽位已满且无空闲余量，触发溢出恢复策略"),
            )
        } else {
            (
                WatermarkZone::High,
                CallbackVerdict::DrainNow,
                0,
                String::from("当前水线高于上限阈值，应暂停入队并加速排空"),
            )
        }
    } else if active_slots == spec.high_watermark_slots {
        (
            WatermarkZone::High,
            CallbackVerdict::Hold,
            0,
            String::from("当前处于高水线边界，保持稳态消费即可"),
        )
    } else {
        let need = spec.target_fill_slots.saturating_sub(active_slots);
        let action = if need > 0 && free_slots > 0 {
            CallbackVerdict::EnqueueMore
        } else {
            CallbackVerdict::Hold
        };
        (
            WatermarkZone::Nominal,
            action,
            need.min(free_slots),
            String::from("队列水线处于健康区间，维持正常回调节奏"),
        )
    };

    if callback_elapsed_us > callback_budget_us {
        note_zh.push_str("；告警：本次回调耗时超过截止预算");
    }

    Ok(WatermarkEvaluation {
        queued_slots,
        in_flight_slots,
        free_slots,
        active_slots,
        zone,
        verdict,
        recommended_enqueue_slots,
        buffered_frames,
        buffered_latency_us,
        callback_budget_us,
        note_zh,
    })
}

pub fn audit_queue_snapshot(
    spec: &OpenSlQueueSpec,
    snapshot: &QueueSnapshot,
) -> Result<QueueAuditReport, QueueSlotError> {
    let evaluation = evaluate_watermark(spec, snapshot)?;
    let slot_bytes = slot_buffer_bytes(spec)?;
    let total_pool_bytes = slot_bytes
        .checked_mul(spec.slot_count as u64)
        .ok_or(QueueSlotError::ArithmeticOverflow)?;
    let slot_duration_us = frames_to_micros(u64::from(spec.frames_per_slot), spec.sample_rate_hz)?;
    let total_capacity_us = slot_duration_us
        .checked_mul(spec.slot_count as u64)
        .ok_or(QueueSlotError::ArithmeticOverflow)?;
    let target_latency_us = slot_duration_us
        .checked_mul(spec.target_fill_slots as u64)
        .ok_or(QueueSlotError::ArithmeticOverflow)?;

    let mut state_counts = BTreeMap::new();
    for entry in &snapshot.slots {
        *state_counts.entry(entry.state).or_insert(0) += 1;
    }

    let mut warnings_zh = Vec::new();
    if spec.slot_count > spec.performance_mode.max_recommended_slots() {
        warnings_zh.push(format!(
            "{}模式下推荐槽位数不超过 {} 个，当前为 {} 个",
            spec.performance_mode.label_zh(),
            spec.performance_mode.max_recommended_slots(),
            spec.slot_count
        ));
    }
    if snapshot.underrun_events > 0 {
        warnings_zh.push(format!("累计发生 {} 次欠载事件", snapshot.underrun_events));
    }
    if snapshot.overrun_events > 0 {
        warnings_zh.push(format!("累计发生 {} 次溢出事件", snapshot.overrun_events));
    }

    Ok(QueueAuditReport {
        queue_name: spec.queue_name.clone(),
        slot_bytes,
        total_pool_bytes,
        slot_duration_us,
        total_capacity_us,
        target_latency_us,
        callback_deadline_us: evaluation.callback_budget_us,
        state_counts,
        zone: evaluation.zone,
        verdict: evaluation.verdict,
        warnings_zh,
    })
}

#[cfg(test)]
mod tests;
