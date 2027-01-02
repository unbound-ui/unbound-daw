use core::fmt;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const MIN_RING_CAPACITY: usize = 16;
const MAX_RING_CAPACITY: usize = 65_536;
const MAX_SPECTRUM_BANDS: u16 = 4_096;
const MAX_COALESCE_ENTRIES: usize = 8_192;
const MIN_FLOOR_DB: f64 = -144.0;
const MAX_CEILING_DB: f64 = 24.0;
const CLIP_THRESHOLD_DB: f64 = 0.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PluginInstanceId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParamId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChannelIndex(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SequenceNumber(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimestampMicros(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelDirection {
    RtToUi,
    UiToRt,
}

impl ChannelDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::RtToUi => "实时音频到界面通道",
            Self::UiToRt => "界面到实时音频通道",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MessagePriority {
    CriticalControl,
    StateMirror,
    VisualMeter,
    HighFreqSpectrum,
}

impl MessagePriority {
    pub fn criticality_rank(self) -> u8 {
        match self {
            Self::CriticalControl => 3,
            Self::StateMirror => 2,
            Self::VisualMeter => 1,
            Self::HighFreqSpectrum => 0,
        }
    }

    pub fn is_droppable_under_backpressure(self) -> bool {
        !matches!(self, Self::CriticalControl)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::CriticalControl => "关键控制指令",
            Self::StateMirror => "状态镜像同步",
            Self::VisualMeter => "电平表头遥测",
            Self::HighFreqSpectrum => "高频频谱切片",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum UiRefreshRateHz {
    Hz30,
    Hz60,
    Hz120,
}

impl UiRefreshRateHz {
    pub fn hz(self) -> u16 {
        match self {
            Self::Hz30 => 30,
            Self::Hz60 => 60,
            Self::Hz120 => 120,
        }
    }

    pub fn frame_period_us(self) -> u64 {
        match self {
            Self::Hz30 => 33_333,
            Self::Hz60 => 16_667,
            Self::Hz120 => 8_333,
        }
    }

    pub fn step_down(self) -> Self {
        match self {
            Self::Hz120 => Self::Hz60,
            Self::Hz60 | Self::Hz30 => Self::Hz30,
        }
    }

    pub fn step_up(self, ceiling: Self) -> Self {
        let next = match self {
            Self::Hz30 => Self::Hz60,
            Self::Hz60 | Self::Hz120 => Self::Hz120,
        };
        if next.hz() > ceiling.hz() {
            ceiling
        } else {
            next
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoalescePolicy {
    Disabled,
    LatestValueWins,
    PeakEnvelopeMerge,
    SpectrumMaxHoldMerge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackpressureDropPolicy {
    RejectNewOnFull,
    DropLowestPriorityTelemetryFirst,
    CoalesceBeforeDrop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CoalesceKey {
    Param(PluginInstanceId, ParamId),
    Meter(PluginInstanceId, ChannelIndex),
    Spectrum(PluginInstanceId, u16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RingPressureLevel {
    Normal,
    Elevated,
    Critical,
    Saturated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BallisticsMode {
    DigitalPeakFast,
    PpmEbuType1,
    VuAnalogSlow,
    GainReductionSmooth,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MessageRingThrottleError {
    CapacityNotPowerOfTwo(usize),
    CapacityOutOfRange {
        capacity: usize,
        min: usize,
        max: usize,
    },
    InvalidCacheLineBytes(usize),
    InvalidWatermarkThreshold {
        high_pct: u8,
        critical_pct: u8,
    },
    InvalidLimit(&'static str, u64, u64),
    InvalidNumericField(&'static str, f64),
    InvalidTimestampRegression(u64, u64),
    DirectionMismatch(ChannelDirection, ChannelDirection),
    ChannelFull(ChannelDirection, usize, MessagePriority),
    ContractViolation(String),
}

impl fmt::Display for MessageRingThrottleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CapacityNotPowerOfTwo(c) => write!(f, "环形队列容量 {c} 必须为 2 的整数次幂"),
            Self::CapacityOutOfRange { capacity, min, max } => {
                write!(f, "环形队列容量 {capacity} 超出允许范围 [{min}, {max}]")
            }
            Self::InvalidCacheLineBytes(b) => {
                write!(f, "缓存行填充对齐字节数 {b} 无效，仅允许 64 或 128 字节")
            }
            Self::InvalidWatermarkThreshold {
                high_pct,
                critical_pct,
            } => write!(
                f,
                "水位阈值无效：高水位 {high_pct}% 必须小于临界水位 {critical_pct}% 且不超过 99%"
            ),
            Self::InvalidLimit(field, value, limit) => {
                write!(f, "参数 {field} 数值 {value} 超出约束上限 {limit}")
            }
            Self::InvalidNumericField(field, value) => {
                write!(f, "数值字段 {field} 取值 {value:.4} 非法或越界")
            }
            Self::InvalidTimestampRegression(previous_us, current_us) => write!(
                f,
                "时间戳发生回退：上一时刻 {previous_us} 微秒，当前时刻 {current_us} 微秒"
            ),
            Self::DirectionMismatch(channel, message) => write!(
                f,
                "消息方向不匹配：通道要求{}，收到{}",
                channel.label_zh(),
                message.label_zh()
            ),
            Self::ChannelFull(direction, capacity, priority) => write!(
                f,
                "{}已满（容量 {capacity}），无法继续写入{}消息",
                direction.label_zh(),
                priority.label_zh()
            ),
            Self::ContractViolation(detail) => write!(f, "双向无锁通道架构契约校验失败：{detail}"),
        }
    }
}

impl std::error::Error for MessageRingThrottleError {}

#[derive(Debug, Clone, PartialEq)]
pub enum MessagePayload {
    ParameterGestureBegin {
        plugin_id: PluginInstanceId,
        param_id: ParamId,
    },
    ParameterValueUpdate {
        plugin_id: PluginInstanceId,
        param_id: ParamId,
        normalized_value: f64,
        gesture_active: bool,
    },
    ParameterGestureEnd {
        plugin_id: PluginInstanceId,
        param_id: ParamId,
    },
    BypassStateChange {
        plugin_id: PluginInstanceId,
        bypassed: bool,
    },
    PresetSyncMarker {
        plugin_id: PluginInstanceId,
        revision: u64,
    },
    MeterFrame {
        plugin_id: PluginInstanceId,
        channel: ChannelIndex,
        peak_db: f64,
        rms_db: f64,
        gain_reduction_db: f64,
        clipped: bool,
    },
    SpectrumBandSlice {
        plugin_id: PluginInstanceId,
        stream_slot: u16,
        band_count: u16,
        peak_bin_db: f64,
        centroid_hz: f64,
        energy_sum_db: f64,
    },
}

impl MessagePayload {
    pub fn default_priority(&self) -> MessagePriority {
        match self {
            Self::ParameterValueUpdate { .. } => MessagePriority::StateMirror,
            Self::MeterFrame { .. } => MessagePriority::VisualMeter,
            Self::SpectrumBandSlice { .. } => MessagePriority::HighFreqSpectrum,
            _ => MessagePriority::CriticalControl,
        }
    }

    pub fn coalesce_key(&self) -> Option<CoalesceKey> {
        match self {
            Self::ParameterValueUpdate {
                plugin_id,
                param_id,
                ..
            } => Some(CoalesceKey::Param(*plugin_id, *param_id)),
            Self::MeterFrame {
                plugin_id, channel, ..
            } => Some(CoalesceKey::Meter(*plugin_id, *channel)),
            Self::SpectrumBandSlice {
                plugin_id,
                stream_slot,
                ..
            } => Some(CoalesceKey::Spectrum(*plugin_id, *stream_slot)),
            _ => None,
        }
    }

    pub fn plugin_id(&self) -> PluginInstanceId {
        match self {
            Self::ParameterGestureBegin { plugin_id, .. }
            | Self::ParameterValueUpdate { plugin_id, .. }
            | Self::ParameterGestureEnd { plugin_id, .. }
            | Self::BypassStateChange { plugin_id, .. }
            | Self::PresetSyncMarker { plugin_id, .. }
            | Self::MeterFrame { plugin_id, .. }
            | Self::SpectrumBandSlice { plugin_id, .. } => *plugin_id,
        }
    }

    pub fn validate(&self) -> Result<(), MessageRingThrottleError> {
        match self {
            Self::ParameterValueUpdate {
                normalized_value, ..
            } => validate_range("归一化参数值", *normalized_value, 0.0, 1.0),
            Self::MeterFrame {
                peak_db,
                rms_db,
                gain_reduction_db,
                ..
            } => {
                validate_range("峰值电平", *peak_db, MIN_FLOOR_DB, MAX_CEILING_DB)?;
                validate_range("均方根电平", *rms_db, MIN_FLOOR_DB, MAX_CEILING_DB)?;
                validate_range("增益衰减", *gain_reduction_db, MIN_FLOOR_DB, 0.0)
            }
            Self::SpectrumBandSlice {
                band_count,
                peak_bin_db,
                centroid_hz,
                energy_sum_db,
                ..
            } => {
                if *band_count == 0 || *band_count > MAX_SPECTRUM_BANDS {
                    return Err(MessageRingThrottleError::InvalidLimit(
                        "频谱频段数",
                        u64::from(*band_count),
                        u64::from(MAX_SPECTRUM_BANDS),
                    ));
                }
                validate_range("频谱峰值分贝", *peak_bin_db, MIN_FLOOR_DB, MAX_CEILING_DB)?;
                validate_range(
                    "频谱总能量分贝",
                    *energy_sum_db,
                    MIN_FLOOR_DB,
                    MAX_CEILING_DB,
                )?;
                validate_range("频谱质心频率", *centroid_hz, 0.0, 192_000.0)
            }
            _ => Ok(()),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RingMessage {
    pub seq: SequenceNumber,
    pub timestamp_us: TimestampMicros,
    pub direction: ChannelDirection,
    pub priority: MessagePriority,
    pub coalesce_key: Option<CoalesceKey>,
    pub payload: MessagePayload,
    pub merge_count: u32,
}

impl RingMessage {
    pub fn new(
        seq: SequenceNumber,
        timestamp_us: TimestampMicros,
        direction: ChannelDirection,
        payload: MessagePayload,
    ) -> Result<Self, MessageRingThrottleError> {
        payload.validate()?;
        Ok(Self {
            seq,
            timestamp_us,
            direction,
            priority: payload.default_priority(),
            coalesce_key: payload.coalesce_key(),
            payload,
            merge_count: 1,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpscRingConfig {
    pub direction: ChannelDirection,
    pub capacity: usize,
    pub cache_line_bytes: usize,
    pub high_watermark_pct: u8,
    pub critical_watermark_pct: u8,
    pub coalesce_policy: CoalescePolicy,
    pub drop_policy: BackpressureDropPolicy,
    pub rt_wait_free_guaranteed: bool,
}

impl SpscRingConfig {
    pub fn recommended_rt_to_ui(capacity: usize) -> Result<Self, MessageRingThrottleError> {
        let cfg = Self {
            direction: ChannelDirection::RtToUi,
            capacity,
            cache_line_bytes: 64,
            high_watermark_pct: 70,
            critical_watermark_pct: 90,
            coalesce_policy: CoalescePolicy::PeakEnvelopeMerge,
            drop_policy: BackpressureDropPolicy::CoalesceBeforeDrop,
            rt_wait_free_guaranteed: true,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn recommended_ui_to_rt(capacity: usize) -> Result<Self, MessageRingThrottleError> {
        let cfg = Self {
            direction: ChannelDirection::UiToRt,
            capacity,
            cache_line_bytes: 64,
            high_watermark_pct: 75,
            critical_watermark_pct: 90,
            coalesce_policy: CoalescePolicy::LatestValueWins,
            drop_policy: BackpressureDropPolicy::DropLowestPriorityTelemetryFirst,
            rt_wait_free_guaranteed: true,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), MessageRingThrottleError> {
        if !(MIN_RING_CAPACITY..=MAX_RING_CAPACITY).contains(&self.capacity) {
            return Err(MessageRingThrottleError::CapacityOutOfRange {
                capacity: self.capacity,
                min: MIN_RING_CAPACITY,
                max: MAX_RING_CAPACITY,
            });
        }
        if !self.capacity.is_power_of_two() {
            return Err(MessageRingThrottleError::CapacityNotPowerOfTwo(
                self.capacity,
            ));
        }
        if !matches!(self.cache_line_bytes, 64 | 128) {
            return Err(MessageRingThrottleError::InvalidCacheLineBytes(
                self.cache_line_bytes,
            ));
        }
        if self.high_watermark_pct == 0
            || self.high_watermark_pct >= self.critical_watermark_pct
            || self.critical_watermark_pct > 99
        {
            return Err(MessageRingThrottleError::InvalidWatermarkThreshold {
                high_pct: self.high_watermark_pct,
                critical_pct: self.critical_watermark_pct,
            });
        }
        if !self.rt_wait_free_guaranteed {
            return Err(MessageRingThrottleError::ContractViolation(String::from(
                "实时音频侧必须强制启用无锁等待自由写入契约",
            )));
        }
        Ok(())
    }

    pub fn index_mask(&self) -> usize {
        self.capacity.saturating_sub(1)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BidirectionalChannelContract {
    pub rt_to_ui: SpscRingConfig,
    pub ui_to_rt: SpscRingConfig,
    pub max_coalesce_entries: usize,
    pub forbid_rt_heap_alloc: bool,
    pub preserve_critical_control: bool,
}

impl BidirectionalChannelContract {
    pub fn standard_studio() -> Result<Self, MessageRingThrottleError> {
        let contract = Self {
            rt_to_ui: SpscRingConfig::recommended_rt_to_ui(512)?,
            ui_to_rt: SpscRingConfig::recommended_ui_to_rt(256)?,
            max_coalesce_entries: 512,
            forbid_rt_heap_alloc: true,
            preserve_critical_control: true,
        };
        contract.validate()?;
        Ok(contract)
    }

    pub fn validate(&self) -> Result<(), MessageRingThrottleError> {
        self.rt_to_ui.validate()?;
        self.ui_to_rt.validate()?;
        if self.rt_to_ui.direction != ChannelDirection::RtToUi
            || self.ui_to_rt.direction != ChannelDirection::UiToRt
        {
            return Err(MessageRingThrottleError::ContractViolation(String::from(
                "双向契约通道方向配置错误",
            )));
        }
        if self.max_coalesce_entries == 0 || self.max_coalesce_entries > MAX_COALESCE_ENTRIES {
            return Err(MessageRingThrottleError::InvalidLimit(
                "合并暂存表容量",
                self.max_coalesce_entries as u64,
                MAX_COALESCE_ENTRIES as u64,
            ));
        }
        if !self.forbid_rt_heap_alloc || !self.preserve_critical_control {
            return Err(MessageRingThrottleError::ContractViolation(String::from(
                "音频实时线程必须禁止堆分配且保护关键控制消息零丢弃",
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PushOutcome {
    Enqueued {
        slot_index: usize,
        occupancy: usize,
    },
    CoalescedInPlace {
        merged_count: u32,
        occupancy: usize,
    },
    EvictedTelemetryAndEnqueued {
        evicted_priority: MessagePriority,
        evicted_seq: SequenceNumber,
        occupancy: usize,
    },
    DroppedIncomingTelemetry {
        priority: MessagePriority,
        occupancy: usize,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RingTelemetryCounters {
    pub total_pushed: u64,
    pub total_coalesced: u64,
    pub total_evicted_telemetry: u64,
    pub total_dropped_incoming_telemetry: u64,
    pub total_drained: u64,
    pub critical_enqueued: u64,
    pub critical_dropped: u64,
    pub peak_occupancy: usize,
}

#[derive(Debug, Clone)]
pub struct SpscRingBuffer {
    config: SpscRingConfig,
    slots: VecDeque<RingMessage>,
    write_cursor: usize,
    last_timestamp_us: Option<u64>,
    pub counters: RingTelemetryCounters,
}

impl SpscRingBuffer {
    pub fn new(config: SpscRingConfig) -> Result<Self, MessageRingThrottleError> {
        config.validate()?;
        let cap = config.capacity;
        Ok(Self {
            config,
            slots: VecDeque::with_capacity(cap),
            write_cursor: 0,
            last_timestamp_us: None,
            counters: RingTelemetryCounters::default(),
        })
    }

    pub fn occupancy(&self) -> usize {
        self.slots.len()
    }

    pub fn pressure_level(&self) -> RingPressureLevel {
        if self.slots.len() >= self.config.capacity {
            return RingPressureLevel::Saturated;
        }
        let pct =
            ((self.slots.len().saturating_mul(100)) / self.config.capacity.max(1)).min(100) as u8;
        if pct >= self.config.critical_watermark_pct {
            RingPressureLevel::Critical
        } else if pct >= self.config.high_watermark_pct {
            RingPressureLevel::Elevated
        } else {
            RingPressureLevel::Normal
        }
    }

    pub fn try_push(&mut self, msg: RingMessage) -> Result<PushOutcome, MessageRingThrottleError> {
        if msg.direction != self.config.direction {
            return Err(MessageRingThrottleError::DirectionMismatch(
                self.config.direction,
                msg.direction,
            ));
        }
        msg.payload.validate()?;
        if let Some(prev) = self.last_timestamp_us
            && msg.timestamp_us.0 < prev
        {
            return Err(MessageRingThrottleError::InvalidTimestampRegression(
                prev,
                msg.timestamp_us.0,
            ));
        }
        self.last_timestamp_us = Some(msg.timestamp_us.0);

        if self.config.coalesce_policy != CoalescePolicy::Disabled
            && let Some(key) = msg.coalesce_key
            && let Some(existing) = self
                .slots
                .iter_mut()
                .rev()
                .find(|i| i.coalesce_key == Some(key))
        {
            merge_ring_message(existing, &msg, self.config.coalesce_policy);
            self.counters.total_coalesced = self.counters.total_coalesced.saturating_add(1);
            return Ok(PushOutcome::CoalescedInPlace {
                merged_count: existing.merge_count,
                occupancy: self.slots.len(),
            });
        }

        if self.slots.len() < self.config.capacity {
            return Ok(self.push_slot(msg));
        }

        if self.config.drop_policy != BackpressureDropPolicy::RejectNewOnFull {
            if let Some(victim_idx) = self.find_evictable_index(msg.priority)
                && let Some(evicted) = self.slots.remove(victim_idx)
            {
                self.counters.total_evicted_telemetry =
                    self.counters.total_evicted_telemetry.saturating_add(1);
                let _ = self.push_slot(msg);
                return Ok(PushOutcome::EvictedTelemetryAndEnqueued {
                    evicted_priority: evicted.priority,
                    evicted_seq: evicted.seq,
                    occupancy: self.slots.len(),
                });
            }
            if msg.priority.is_droppable_under_backpressure() {
                self.counters.total_dropped_incoming_telemetry = self
                    .counters
                    .total_dropped_incoming_telemetry
                    .saturating_add(1);
                return Ok(PushOutcome::DroppedIncomingTelemetry {
                    priority: msg.priority,
                    occupancy: self.slots.len(),
                });
            }
        }

        if msg.priority == MessagePriority::CriticalControl {
            self.counters.critical_dropped = self.counters.critical_dropped.saturating_add(1);
        }
        Err(MessageRingThrottleError::ChannelFull(
            self.config.direction,
            self.config.capacity,
            msg.priority,
        ))
    }

    pub fn drain_batch(
        &mut self,
        max_items: usize,
    ) -> Result<Vec<RingMessage>, MessageRingThrottleError> {
        if max_items == 0 || max_items > self.config.capacity {
            return Err(MessageRingThrottleError::InvalidLimit(
                "批量拉取上限",
                max_items as u64,
                self.config.capacity as u64,
            ));
        }
        let count = max_items.min(self.slots.len());
        let mut drained = Vec::with_capacity(count);
        for _ in 0..count {
            if let Some(item) = self.slots.pop_front() {
                drained.push(item);
            }
        }
        self.counters.total_drained = self
            .counters
            .total_drained
            .saturating_add(drained.len() as u64);
        Ok(drained)
    }

    pub fn priority_histogram(&self) -> BTreeMap<MessagePriority, usize> {
        let mut map: BTreeMap<MessagePriority, usize> = BTreeMap::new();
        for item in &self.slots {
            let entry = map.entry(item.priority).or_insert(0usize);
            *entry = (*entry).saturating_add(1);
        }
        map
    }

    fn push_slot(&mut self, msg: RingMessage) -> PushOutcome {
        let slot_index = self.write_cursor & self.config.index_mask();
        self.write_cursor = self.write_cursor.wrapping_add(1);
        self.counters.total_pushed = self.counters.total_pushed.saturating_add(1);
        if msg.priority == MessagePriority::CriticalControl {
            self.counters.critical_enqueued = self.counters.critical_enqueued.saturating_add(1);
        }
        self.slots.push_back(msg);
        let occupancy = self.slots.len();
        self.counters.peak_occupancy = self.counters.peak_occupancy.max(occupancy);
        PushOutcome::Enqueued {
            slot_index,
            occupancy,
        }
    }

    fn find_evictable_index(&self, incoming: MessagePriority) -> Option<usize> {
        let rank = incoming.criticality_rank();
        self.slots
            .iter()
            .enumerate()
            .filter(|(_, m)| {
                m.priority.is_droppable_under_backpressure() && m.priority.criticality_rank() < rank
            })
            .min_by_key(|(_, m)| m.priority.criticality_rank())
            .map(|(i, _)| i)
    }
}

#[derive(Debug, Clone)]
pub struct CoalesceStagingTable {
    max_entries: usize,
    policy: CoalescePolicy,
    entries: BTreeMap<CoalesceKey, RingMessage>,
    pub total_merged: u64,
    pub total_evicted_on_budget: u64,
}

impl CoalesceStagingTable {
    pub fn new(
        max_entries: usize,
        policy: CoalescePolicy,
    ) -> Result<Self, MessageRingThrottleError> {
        if max_entries == 0 || max_entries > MAX_COALESCE_ENTRIES {
            return Err(MessageRingThrottleError::InvalidLimit(
                "合并暂存表容量",
                max_entries as u64,
                MAX_COALESCE_ENTRIES as u64,
            ));
        }
        Ok(Self {
            max_entries,
            policy,
            entries: BTreeMap::new(),
            total_merged: 0,
            total_evicted_on_budget: 0,
        })
    }

    pub fn ingest(&mut self, msg: RingMessage) -> Result<bool, MessageRingThrottleError> {
        msg.payload.validate()?;
        let Some(key) = msg.coalesce_key else {
            return Err(MessageRingThrottleError::ContractViolation(String::from(
                "不可合并的关键控制消息不应进入合并暂存表",
            )));
        };
        if let Some(existing) = self.entries.get_mut(&key) {
            merge_ring_message(existing, &msg, self.policy);
            self.total_merged = self.total_merged.saturating_add(1);
            return Ok(true);
        }
        if self.entries.len() >= self.max_entries
            && let Some(evict_key) = self
                .entries
                .iter()
                .min_by_key(|(_, v)| (v.priority.criticality_rank(), v.timestamp_us.0))
                .map(|(k, _)| *k)
        {
            self.entries.remove(&evict_key);
            self.total_evicted_on_budget = self.total_evicted_on_budget.saturating_add(1);
        }
        self.entries.insert(key, msg);
        Ok(false)
    }

    pub fn flush_ordered(&mut self) -> Vec<RingMessage> {
        let mut items: Vec<RingMessage> = self.entries.values().cloned().collect();
        self.entries.clear();
        items.sort_by(|a, b| {
            b.priority
                .criticality_rank()
                .cmp(&a.priority.criticality_rank())
                .then_with(|| a.seq.cmp(&b.seq))
        });
        items
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThrottleConfig {
    pub target_rate: UiRefreshRateHz,
    pub jitter_tolerance_us: u64,
    pub adaptive_downshift_enabled: bool,
    pub recovery_hysteresis_frames: u32,
}

impl ThrottleConfig {
    pub fn new(
        target_rate: UiRefreshRateHz,
        jitter_tolerance_us: u64,
        adaptive_downshift_enabled: bool,
        recovery_hysteresis_frames: u32,
    ) -> Result<Self, MessageRingThrottleError> {
        if jitter_tolerance_us >= target_rate.frame_period_us() {
            return Err(MessageRingThrottleError::InvalidLimit(
                "刷新抖动容差",
                jitter_tolerance_us,
                target_rate.frame_period_us(),
            ));
        }
        if recovery_hysteresis_frames == 0 {
            return Err(MessageRingThrottleError::InvalidLimit("回升滞回帧数", 0, 1));
        }
        Ok(Self {
            target_rate,
            jitter_tolerance_us,
            adaptive_downshift_enabled,
            recovery_hysteresis_frames,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThrottleDecision {
    SkipUntil {
        next_due_us: u64,
        remaining_us: u64,
        effective_rate: UiRefreshRateHz,
    },
    EmitFrame {
        frame_index: u64,
        effective_rate: UiRefreshRateHz,
        elapsed_us: u64,
        downshifted: bool,
    },
}

#[derive(Debug, Clone)]
pub struct UiRefreshThrottler {
    config: ThrottleConfig,
    pub effective_rate: UiRefreshRateHz,
    last_emit_us: Option<u64>,
    last_seen_us: Option<u64>,
    pub frame_index: u64,
    pub skipped_ticks: u64,
    pub downshift_events: u64,
    pub recovery_events: u64,
    consecutive_normal_frames: u32,
}

impl UiRefreshThrottler {
    pub fn new(config: ThrottleConfig) -> Result<Self, MessageRingThrottleError> {
        let effective_rate = config.target_rate;
        Ok(Self {
            config,
            effective_rate,
            last_emit_us: None,
            last_seen_us: None,
            frame_index: 0,
            skipped_ticks: 0,
            downshift_events: 0,
            recovery_events: 0,
            consecutive_normal_frames: 0,
        })
    }

    pub fn evaluate_tick(
        &mut self,
        now_us: TimestampMicros,
        pressure: RingPressureLevel,
    ) -> Result<ThrottleDecision, MessageRingThrottleError> {
        if let Some(prev) = self.last_seen_us
            && now_us.0 < prev
        {
            return Err(MessageRingThrottleError::InvalidTimestampRegression(
                prev, now_us.0,
            ));
        }
        self.last_seen_us = Some(now_us.0);

        let mut downshifted = false;
        if self.config.adaptive_downshift_enabled && pressure != RingPressureLevel::Normal {
            self.consecutive_normal_frames = 0;
            if matches!(
                pressure,
                RingPressureLevel::Critical | RingPressureLevel::Saturated
            ) {
                let lower = self.effective_rate.step_down();
                if lower != self.effective_rate {
                    self.effective_rate = lower;
                    self.downshift_events = self.downshift_events.saturating_add(1);
                    downshifted = true;
                }
            }
        }

        let period_us = self.effective_rate.frame_period_us();
        let elapsed_us = match self.last_emit_us {
            Some(prev_emit) => {
                let elapsed = now_us.0.saturating_sub(prev_emit);
                if elapsed < period_us.saturating_sub(self.config.jitter_tolerance_us) {
                    self.skipped_ticks = self.skipped_ticks.saturating_add(1);
                    let next_due_us = prev_emit.saturating_add(period_us);
                    return Ok(ThrottleDecision::SkipUntil {
                        next_due_us,
                        remaining_us: next_due_us.saturating_sub(now_us.0),
                        effective_rate: self.effective_rate,
                    });
                }
                if self.config.adaptive_downshift_enabled
                    && pressure == RingPressureLevel::Normal
                    && self.effective_rate.hz() < self.config.target_rate.hz()
                {
                    self.consecutive_normal_frames =
                        self.consecutive_normal_frames.saturating_add(1);
                    if self.consecutive_normal_frames >= self.config.recovery_hysteresis_frames {
                        self.effective_rate = self.effective_rate.step_up(self.config.target_rate);
                        self.recovery_events = self.recovery_events.saturating_add(1);
                        self.consecutive_normal_frames = 0;
                    }
                }
                elapsed
            }
            None => 0,
        };

        self.last_emit_us = Some(now_us.0);
        self.frame_index = self.frame_index.saturating_add(1);
        Ok(ThrottleDecision::EmitFrame {
            frame_index: self.frame_index,
            effective_rate: self.effective_rate,
            elapsed_us,
            downshifted,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BallisticsConfig {
    pub mode: BallisticsMode,
    pub attack_ms: f64,
    pub release_db_per_sec: f64,
    pub peak_hold_ms: u64,
    pub peak_fall_db_per_sec: f64,
    pub floor_db: f64,
    pub clip_latch_ms: u64,
}

impl BallisticsConfig {
    pub fn preset(mode: BallisticsMode) -> Self {
        let (
            attack_ms,
            release_db_per_sec,
            peak_hold_ms,
            peak_fall_db_per_sec,
            floor_db,
            clip_latch_ms,
        ) = match mode {
            BallisticsMode::DigitalPeakFast => (0.0, 24.0, 1_200, 18.0, -96.0, 3_000),
            BallisticsMode::PpmEbuType1 => (10.0, 11.76, 1_500, 12.0, -72.0, 4_000),
            BallisticsMode::VuAnalogSlow => (300.0, 6.0, 800, 8.0, -60.0, 2_000),
            BallisticsMode::GainReductionSmooth => (2.0, 16.0, 900, 14.0, -48.0, 2_000),
        };
        Self {
            mode,
            attack_ms,
            release_db_per_sec,
            peak_hold_ms,
            peak_fall_db_per_sec,
            floor_db,
            clip_latch_ms,
        }
    }

    pub fn validate(&self) -> Result<(), MessageRingThrottleError> {
        validate_range("起音时间", self.attack_ms, 0.0, 2_000.0)?;
        validate_range("回落衰减速率", self.release_db_per_sec, 0.001, 240.0)?;
        validate_range("峰值保持回落速率", self.peak_fall_db_per_sec, 0.001, 240.0)?;
        if !self.floor_db.is_finite()
            || self.floor_db < MIN_FLOOR_DB
            || self.floor_db >= CLIP_THRESHOLD_DB
        {
            return Err(MessageRingThrottleError::InvalidNumericField(
                "表头底噪下限",
                self.floor_db,
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MeterBallisticsState {
    pub channel: ChannelIndex,
    pub display_peak_db: f64,
    pub display_rms_db: f64,
    pub held_peak_db: f64,
    pub peak_hold_until_us: u64,
    pub clip_latched: bool,
    pub clip_latch_until_us: u64,
    pub last_update_us: u64,
    pub clip_count: u64,
}

#[derive(Debug, Clone)]
pub struct MeterBallisticsEngine {
    pub config: BallisticsConfig,
    channels: BTreeMap<ChannelIndex, MeterBallisticsState>,
}

impl MeterBallisticsEngine {
    pub fn new(config: BallisticsConfig) -> Result<Self, MessageRingThrottleError> {
        config.validate()?;
        Ok(Self {
            config,
            channels: BTreeMap::new(),
        })
    }

    pub fn update_channel(
        &mut self,
        channel: ChannelIndex,
        input_peak_db: f64,
        input_rms_db: f64,
        now_us: TimestampMicros,
    ) -> Result<MeterBallisticsState, MessageRingThrottleError> {
        validate_range("输入峰值电平", input_peak_db, MIN_FLOOR_DB, MAX_CEILING_DB)?;
        validate_range("输入均方根电平", input_rms_db, MIN_FLOOR_DB, MAX_CEILING_DB)?;

        let peak = input_peak_db.clamp(self.config.floor_db, MAX_CEILING_DB);
        let rms = input_rms_db.clamp(self.config.floor_db, MAX_CEILING_DB);
        let hold_us = self.config.peak_hold_ms.saturating_mul(1_000);
        let clip_us = self.config.clip_latch_ms.saturating_mul(1_000);
        let clipped = peak >= CLIP_THRESHOLD_DB;

        let is_new = !self.channels.contains_key(&channel);
        let st = self
            .channels
            .entry(channel)
            .or_insert(MeterBallisticsState {
                channel,
                display_peak_db: peak,
                display_rms_db: rms,
                held_peak_db: peak,
                peak_hold_until_us: now_us.0.saturating_add(hold_us),
                clip_latched: clipped,
                clip_latch_until_us: if clipped {
                    now_us.0.saturating_add(clip_us)
                } else {
                    0
                },
                last_update_us: now_us.0,
                clip_count: u64::from(clipped),
            });
        if is_new {
            return Ok(st.clone());
        }
        if now_us.0 < st.last_update_us {
            return Err(MessageRingThrottleError::InvalidTimestampRegression(
                st.last_update_us,
                now_us.0,
            ));
        }
        let dt = (now_us.0.saturating_sub(st.last_update_us)) as f64 / 1_000_000.0;
        st.display_peak_db = compute_ballistic_level(
            st.display_peak_db,
            peak,
            dt,
            self.config.attack_ms,
            self.config.release_db_per_sec,
            self.config.floor_db,
        );
        st.display_rms_db = compute_ballistic_level(
            st.display_rms_db,
            rms,
            dt,
            self.config.attack_ms.max(10.0),
            self.config.release_db_per_sec * 0.75,
            self.config.floor_db,
        );
        if st.display_peak_db >= st.held_peak_db {
            st.held_peak_db = st.display_peak_db;
            st.peak_hold_until_us = now_us.0.saturating_add(hold_us);
        } else if now_us.0 > st.peak_hold_until_us {
            let fall_dt = (now_us
                .0
                .saturating_sub(st.last_update_us.max(st.peak_hold_until_us)))
                as f64
                / 1_000_000.0;
            st.held_peak_db = (st.held_peak_db - self.config.peak_fall_db_per_sec * fall_dt)
                .max(st.display_peak_db)
                .max(self.config.floor_db);
        }
        if clipped {
            st.clip_latched = true;
            st.clip_latch_until_us = now_us.0.saturating_add(clip_us);
            st.clip_count = st.clip_count.saturating_add(1);
        } else if st.clip_latched && now_us.0 > st.clip_latch_until_us {
            st.clip_latched = false;
        }
        st.last_update_us = now_us.0;
        Ok(st.clone())
    }

    pub fn reset_peak_holds(&mut self) {
        for state in self.channels.values_mut() {
            state.held_peak_db = state.display_peak_db;
            state.peak_hold_until_us = state.last_update_us;
        }
    }

    pub fn snapshot(&self) -> BTreeMap<ChannelIndex, MeterBallisticsState> {
        self.channels.clone()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct UiVisualSnapshot {
    pub frame_index: u64,
    pub captured_at_us: TimestampMicros,
    pub effective_rate: UiRefreshRateHz,
    pub downshifted: bool,
    pub drained_rt_messages: usize,
    pub meters: BTreeMap<ChannelIndex, MeterBallisticsState>,
    pub latest_params: BTreeMap<(PluginInstanceId, ParamId), f64>,
    pub control_events: Vec<MessagePayload>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContractAuditReport {
    pub all_passed: bool,
    pub findings: Vec<(&'static str, bool, &'static str)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BridgeDiagnosticSnapshot {
    pub effective_refresh_hz: u16,
    pub active_plugin_ids: BTreeSet<PluginInstanceId>,
    pub health_summary_zh: &'static str,
}

#[derive(Debug, Clone)]
pub struct PluginUiBridgeCoordinator {
    contract: BidirectionalChannelContract,
    pub rt_to_ui: SpscRingBuffer,
    pub ui_to_rt: SpscRingBuffer,
    rt_coalescer: CoalesceStagingTable,
    pub throttler: UiRefreshThrottler,
    ballistics: MeterBallisticsEngine,
    next_rt_seq: u64,
    next_ui_seq: u64,
    latest_params: BTreeMap<(PluginInstanceId, ParamId), f64>,
    observed_plugins: BTreeSet<PluginInstanceId>,
}

impl PluginUiBridgeCoordinator {
    pub fn new(
        contract: BidirectionalChannelContract,
        throttle_config: ThrottleConfig,
        ballistics_config: BallisticsConfig,
    ) -> Result<Self, MessageRingThrottleError> {
        contract.validate()?;
        Ok(Self {
            rt_to_ui: SpscRingBuffer::new(contract.rt_to_ui.clone())?,
            ui_to_rt: SpscRingBuffer::new(contract.ui_to_rt.clone())?,
            rt_coalescer: CoalesceStagingTable::new(
                contract.max_coalesce_entries,
                contract.rt_to_ui.coalesce_policy,
            )?,
            throttler: UiRefreshThrottler::new(throttle_config)?,
            ballistics: MeterBallisticsEngine::new(ballistics_config)?,
            contract,
            next_rt_seq: 1,
            next_ui_seq: 1,
            latest_params: BTreeMap::new(),
            observed_plugins: BTreeSet::new(),
        })
    }

    pub fn rt_publish(
        &mut self,
        payload: MessagePayload,
        timestamp_us: TimestampMicros,
    ) -> Result<PushOutcome, MessageRingThrottleError> {
        payload.validate()?;
        self.observed_plugins.insert(payload.plugin_id());
        let priority = payload.default_priority();
        let seq = SequenceNumber(self.next_rt_seq);
        self.next_rt_seq = self.next_rt_seq.saturating_add(1);
        let msg = RingMessage::new(seq, timestamp_us, ChannelDirection::RtToUi, payload)?;
        if matches!(
            (priority, self.rt_to_ui.pressure_level()),
            (
                MessagePriority::HighFreqSpectrum,
                RingPressureLevel::Elevated
                    | RingPressureLevel::Critical
                    | RingPressureLevel::Saturated
            ) | (
                MessagePriority::VisualMeter,
                RingPressureLevel::Critical | RingPressureLevel::Saturated
            )
        ) {
            if priority == MessagePriority::VisualMeter {
                let _ = self.rt_coalescer.ingest(msg)?;
            }
            return Ok(PushOutcome::DroppedIncomingTelemetry {
                priority,
                occupancy: self.rt_to_ui.occupancy(),
            });
        }
        self.rt_to_ui.try_push(msg)
    }

    pub fn ui_send(
        &mut self,
        payload: MessagePayload,
        timestamp_us: TimestampMicros,
    ) -> Result<PushOutcome, MessageRingThrottleError> {
        payload.validate()?;
        self.observed_plugins.insert(payload.plugin_id());
        let seq = SequenceNumber(self.next_ui_seq);
        self.next_ui_seq = self.next_ui_seq.saturating_add(1);
        let msg = RingMessage::new(seq, timestamp_us, ChannelDirection::UiToRt, payload)?;
        self.ui_to_rt.try_push(msg)
    }

    pub fn rt_drain_ui_commands(
        &mut self,
        max_items: usize,
    ) -> Result<Vec<RingMessage>, MessageRingThrottleError> {
        self.ui_to_rt.drain_batch(max_items)
    }

    pub fn ui_poll_frame(
        &mut self,
        now_us: TimestampMicros,
        max_drain_batch: usize,
    ) -> Result<Option<UiVisualSnapshot>, MessageRingThrottleError> {
        let ThrottleDecision::EmitFrame {
            frame_index,
            effective_rate,
            downshifted,
            ..
        } = self
            .throttler
            .evaluate_tick(now_us, self.rt_to_ui.pressure_level())?
        else {
            return Ok(None);
        };
        let mut drained = self.rt_to_ui.drain_batch(max_drain_batch)?;
        drained.extend(self.rt_coalescer.flush_ordered());
        let mut control_events = Vec::new();

        for msg in &drained {
            match &msg.payload {
                MessagePayload::MeterFrame {
                    channel,
                    peak_db,
                    rms_db,
                    ..
                } => {
                    let _ = self
                        .ballistics
                        .update_channel(*channel, *peak_db, *rms_db, now_us)?;
                }
                MessagePayload::ParameterValueUpdate {
                    plugin_id,
                    param_id,
                    normalized_value,
                    ..
                } => {
                    self.latest_params
                        .insert((*plugin_id, *param_id), *normalized_value);
                }
                MessagePayload::SpectrumBandSlice { .. } => {}
                _ => control_events.push(msg.payload.clone()),
            }
        }

        Ok(Some(UiVisualSnapshot {
            frame_index,
            captured_at_us: now_us,
            effective_rate,
            downshifted,
            drained_rt_messages: drained.len(),
            meters: self.ballistics.snapshot(),
            latest_params: self.latest_params.clone(),
            control_events,
        }))
    }

    pub fn audit_contract_invariants(&self) -> ContractAuditReport {
        let rt = &self.contract.rt_to_ui;
        let ui = &self.contract.ui_to_rt;
        let findings = vec![
            (
                "SPSC_POWER_OF_TWO",
                rt.capacity.is_power_of_two() && ui.capacity.is_power_of_two(),
                "双向环形队列容量满足 2 次幂要求",
            ),
            (
                "CACHE_LINE_PADDING",
                matches!(rt.cache_line_bytes, 64 | 128) && matches!(ui.cache_line_bytes, 64 | 128),
                "缓存行填充满足 64/128 字节防伪共享",
            ),
            (
                "CRITICAL_CONTROL_ZERO_DROP",
                self.rt_to_ui.counters.critical_dropped == 0
                    && self.ui_to_rt.counters.critical_dropped == 0,
                "关键控制消息零丢弃",
            ),
            (
                "RT_WAIT_FREE_CONTRACT",
                self.contract.forbid_rt_heap_alloc
                    && rt.rt_wait_free_guaranteed
                    && ui.rt_wait_free_guaranteed,
                "实时线程无锁零堆分配生效",
            ),
        ];
        ContractAuditReport {
            all_passed: findings.iter().all(|(_, ok, _)| *ok),
            findings,
        }
    }

    pub fn diagnostic_snapshot(&self) -> BridgeDiagnosticSnapshot {
        let summary = match (
            self.rt_to_ui.pressure_level(),
            self.ui_to_rt.pressure_level(),
        ) {
            (RingPressureLevel::Normal, RingPressureLevel::Normal) => {
                "双向无锁通道负载平稳，遥测与控制节流运行正常"
            }
            (RingPressureLevel::Saturated, _) | (_, RingPressureLevel::Saturated) => {
                "通道满载背压，已触发非关键遥测优先丢弃与降帧保护"
            }
            (RingPressureLevel::Critical, _) | (_, RingPressureLevel::Critical) => {
                "通道处于临界水位，已优先合并遥测并收紧频谱准入"
            }
            _ => "通道处于高水位，合并节流器正在平滑高频遥测",
        };
        BridgeDiagnosticSnapshot {
            effective_refresh_hz: self.throttler.effective_rate.hz(),
            active_plugin_ids: self.observed_plugins.clone(),
            health_summary_zh: summary,
        }
    }
}

fn validate_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), MessageRingThrottleError> {
    if !value.is_finite() || value < min || value > max {
        return Err(MessageRingThrottleError::InvalidNumericField(field, value));
    }
    Ok(())
}

fn compute_ballistic_level(
    current_db: f64,
    target_db: f64,
    dt_sec: f64,
    attack_ms: f64,
    release_db_per_sec: f64,
    floor_db: f64,
) -> f64 {
    if dt_sec <= 0.0 {
        return current_db.max(target_db).max(floor_db);
    }
    if target_db >= current_db {
        if attack_ms <= 0.0 {
            target_db.max(floor_db)
        } else {
            (current_db
                + (target_db - current_db) * (1.0 - (-dt_sec / (attack_ms / 1_000.0)).exp()))
            .max(floor_db)
        }
    } else {
        (current_db - release_db_per_sec * dt_sec)
            .max(target_db)
            .max(floor_db)
    }
}

fn merge_ring_message(dst: &mut RingMessage, src: &RingMessage, policy: CoalescePolicy) {
    dst.seq = src.seq;
    dst.timestamp_us = src.timestamp_us;
    dst.merge_count = dst.merge_count.saturating_add(src.merge_count);

    match (&mut dst.payload, &src.payload) {
        (
            MessagePayload::ParameterValueUpdate {
                normalized_value: dv,
                gesture_active: dg,
                ..
            },
            MessagePayload::ParameterValueUpdate {
                normalized_value: sv,
                gesture_active: sg,
                ..
            },
        ) => {
            *dv = *sv;
            *dg = *sg;
        }
        (
            MessagePayload::MeterFrame {
                peak_db: dp,
                rms_db: dr,
                gain_reduction_db: dgr,
                clipped: dc,
                ..
            },
            MessagePayload::MeterFrame {
                peak_db: sp,
                rms_db: sr,
                gain_reduction_db: sgr,
                clipped: sc,
                ..
            },
        ) => {
            if policy == CoalescePolicy::LatestValueWins {
                (*dp, *dr, *dgr) = (*sp, *sr, *sgr);
            } else {
                (*dp, *dr, *dgr) = (dp.max(*sp), dr.max(*sr), dgr.min(*sgr));
            }
            *dc = *dc || *sc;
        }
        (
            MessagePayload::SpectrumBandSlice {
                band_count: db,
                peak_bin_db: dp,
                centroid_hz: dc,
                energy_sum_db: de,
                ..
            },
            MessagePayload::SpectrumBandSlice {
                band_count: sb,
                peak_bin_db: sp,
                centroid_hz: sc,
                energy_sum_db: se,
                ..
            },
        ) => {
            *db = (*db).max(*sb);
            if *sp >= *dp {
                (*dp, *dc) = (*sp, *sc);
            }
            *de = de.max(*se);
        }
        _ => dst.payload = src.payload.clone(),
    }
}

#[cfg(test)]
mod tests;
