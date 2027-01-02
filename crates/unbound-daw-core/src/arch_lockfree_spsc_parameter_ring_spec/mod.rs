use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_RING_CAPACITY: usize = 2;
const MAX_RING_CAPACITY: usize = 65_536;
const MIN_CACHE_LINE_BYTES: usize = 32;
const MAX_CACHE_LINE_BYTES: usize = 256;
const DEFAULT_CACHE_LINE_BYTES: usize = 64;
const MIN_SNAPSHOT_SLOTS: usize = 2;
const MAX_SNAPSHOT_SLOTS: usize = 64;
const SLOT_PAYLOAD_BYTES: usize = 64;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ErrorCategory {
    Configuration,
    Validation,
    Capacity,
    EpochMismatch,
    Ordering,
    Snapshot,
}

impl ErrorCategory {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Configuration => "配置错误",
            Self::Validation => "参数校验错误",
            Self::Capacity => "容量与背压错误",
            Self::EpochMismatch => "世代版本不匹配",
            Self::Ordering => "内存序或时序违规",
            Self::Snapshot => "实时快照队列错误",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum RingSpecError {
    InvalidCapacity {
        capacity: usize,
        min: usize,
        max: usize,
    },
    InvalidCacheLineSize {
        bytes: usize,
    },
    InvalidWatermark {
        low: usize,
        high: usize,
        capacity: usize,
    },
    InvalidMemoryOrderPolicy {
        operation: &'static str,
        required: &'static str,
        actual: MemoryOrder,
    },
    InvalidParameterId {
        param_id: ParameterId,
    },
    UnregisteredParameter {
        param_id: ParameterId,
    },
    DuplicateParameterRegistration {
        param_id: ParameterId,
    },
    InvalidParameterDescriptor {
        param_id: ParameterId,
        reason: &'static str,
    },
    NonFiniteParameterValue {
        param_id: ParameterId,
    },
    ParameterValueOutOfRange {
        param_id: ParameterId,
        value: f64,
        min: f64,
        max: f64,
    },
    OutOfOrderTimestamp {
        incoming_frame: u64,
        last_frame: u64,
    },
    FutureTimestampDriftExceeded {
        incoming_frame: u64,
        last_frame: u64,
        max_drift: u64,
    },
    EpochMismatch {
        expected_epoch: u64,
        actual_epoch: u64,
    },
    RingBufferFull {
        capacity: usize,
    },
    InvalidDrainLimit {
        limit: usize,
    },
    InvalidSnapshotSlotCount {
        slots: usize,
    },
    SnapshotChecksumMismatch {
        snapshot_seq: u64,
        expected: u64,
        actual: u64,
    },
}

impl RingSpecError {
    pub fn error_code(&self) -> u16 {
        match self {
            Self::InvalidCapacity { .. } => 2001,
            Self::InvalidCacheLineSize { .. } => 2002,
            Self::InvalidWatermark { .. } => 2003,
            Self::InvalidMemoryOrderPolicy { .. } => 2004,
            Self::InvalidParameterId { .. } => 2005,
            Self::UnregisteredParameter { .. } => 2006,
            Self::DuplicateParameterRegistration { .. } => 2007,
            Self::InvalidParameterDescriptor { .. } => 2008,
            Self::NonFiniteParameterValue { .. } => 2009,
            Self::ParameterValueOutOfRange { .. } => 2010,
            Self::OutOfOrderTimestamp { .. } => 2011,
            Self::FutureTimestampDriftExceeded { .. } => 2012,
            Self::EpochMismatch { .. } => 2013,
            Self::RingBufferFull { .. } => 2014,
            Self::InvalidDrainLimit { .. } => 2015,
            Self::InvalidSnapshotSlotCount { .. } => 2016,
            Self::SnapshotChecksumMismatch { .. } => 2017,
        }
    }

    pub fn category(&self) -> ErrorCategory {
        match self {
            Self::InvalidCapacity { .. }
            | Self::InvalidCacheLineSize { .. }
            | Self::InvalidWatermark { .. }
            | Self::InvalidSnapshotSlotCount { .. } => ErrorCategory::Configuration,
            Self::InvalidMemoryOrderPolicy { .. }
            | Self::OutOfOrderTimestamp { .. }
            | Self::FutureTimestampDriftExceeded { .. } => ErrorCategory::Ordering,
            Self::InvalidParameterId { .. }
            | Self::UnregisteredParameter { .. }
            | Self::DuplicateParameterRegistration { .. }
            | Self::InvalidParameterDescriptor { .. }
            | Self::NonFiniteParameterValue { .. }
            | Self::ParameterValueOutOfRange { .. }
            | Self::InvalidDrainLimit { .. } => ErrorCategory::Validation,
            Self::EpochMismatch { .. } => ErrorCategory::EpochMismatch,
            Self::RingBufferFull { .. } => ErrorCategory::Capacity,
            Self::SnapshotChecksumMismatch { .. } => ErrorCategory::Snapshot,
        }
    }

    pub fn is_recoverable(&self) -> bool {
        matches!(
            self,
            Self::RingBufferFull { .. }
                | Self::OutOfOrderTimestamp { .. }
                | Self::FutureTimestampDriftExceeded { .. }
                | Self::EpochMismatch { .. }
                | Self::NonFiniteParameterValue { .. }
                | Self::ParameterValueOutOfRange { .. }
        )
    }
}

impl fmt::Display for RingSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCapacity { capacity, min, max } => write!(
                f,
                "环形缓冲区容量无效：{}，必须为 {} 至 {} 之间的 2 的幂",
                capacity, min, max
            ),
            Self::InvalidCacheLineSize { bytes } => write!(
                f,
                "缓存行大小无效：{} 字节，必须为 32 至 256 字节之间的 2 的幂",
                bytes
            ),
            Self::InvalidWatermark {
                low,
                high,
                capacity,
            } => write!(
                f,
                "水位线阈值配置无效：低水位={}、高水位={}、容量={}，必须满足低水位 < 高水位 <= 容量",
                low, high, capacity
            ),
            Self::InvalidMemoryOrderPolicy {
                operation,
                required,
                actual,
            } => write!(
                f,
                "原子内存序策略不安全：操作“{}”要求至少为 {}，当前配置为 {}",
                operation,
                required,
                actual.label_zh()
            ),
            Self::InvalidParameterId { param_id } => write!(
                f,
                "参数标识无效：轨道={}、插槽={}、索引={}，轨道编号必须大于 0",
                param_id.track_id, param_id.plugin_slot, param_id.param_index
            ),
            Self::UnregisteredParameter { param_id } => write!(
                f,
                "参数未在注册表中声明：轨道={}、插槽={}、索引={}",
                param_id.track_id, param_id.plugin_slot, param_id.param_index
            ),
            Self::DuplicateParameterRegistration { param_id } => write!(
                f,
                "参数标识重复注册：轨道={}、插槽={}、索引={}",
                param_id.track_id, param_id.plugin_slot, param_id.param_index
            ),
            Self::InvalidParameterDescriptor { param_id, reason } => write!(
                f,
                "参数描述符无效（轨道={}、插槽={}、索引={}）：{}",
                param_id.track_id, param_id.plugin_slot, param_id.param_index, reason
            ),
            Self::NonFiniteParameterValue { param_id } => write!(
                f,
                "参数目标值非有限数（NaN 或无穷大）：轨道={}、插槽={}、索引={}",
                param_id.track_id, param_id.plugin_slot, param_id.param_index
            ),
            Self::ParameterValueOutOfRange {
                param_id,
                value,
                min,
                max,
            } => write!(
                f,
                "参数目标值越界（轨道={}、插槽={}、索引={}）：当前值={}，允许区间=[{}, {}]",
                param_id.track_id, param_id.plugin_slot, param_id.param_index, value, min, max
            ),
            Self::OutOfOrderTimestamp {
                incoming_frame,
                last_frame,
            } => write!(
                f,
                "参数事件时间戳乱序：输入采样帧={}，早于最近已接受采样帧={}",
                incoming_frame, last_frame
            ),
            Self::FutureTimestampDriftExceeded {
                incoming_frame,
                last_frame,
                max_drift,
            } => write!(
                f,
                "参数事件时间戳超前漂移超限：输入采样帧={}，基线采样帧={}，最大允许漂移={} 帧",
                incoming_frame, last_frame, max_drift
            ),
            Self::EpochMismatch {
                expected_epoch,
                actual_epoch,
            } => write!(
                f,
                "版本世代号不匹配：当前有效世代={}，收到世代={}",
                expected_epoch, actual_epoch
            ),
            Self::RingBufferFull { capacity } => {
                write!(
                    f,
                    "无锁环形缓冲区已满（容量={}），新参数变更被拒绝",
                    capacity
                )
            }
            Self::InvalidDrainLimit { limit } => {
                write!(f, "批量排水上限无效：{}，单次排水数量必须大于 0", limit)
            }
            Self::InvalidSnapshotSlotCount { slots } => write!(
                f,
                "实时快照队列槽位数无效：{}，必须为 2 至 64 之间的 2 的幂",
                slots
            ),
            Self::SnapshotChecksumMismatch {
                snapshot_seq,
                expected,
                actual,
            } => write!(
                f,
                "实时快照校验和不匹配（序号={}）：期望=0x{:016x}，实际=0x{:016x}",
                snapshot_seq, expected, actual
            ),
        }
    }
}

impl Error for RingSpecError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum MemoryOrder {
    Relaxed,
    Acquire,
    Release,
    AcqRel,
    SeqCst,
}

impl MemoryOrder {
    pub fn satisfies_acquire(&self) -> bool {
        matches!(self, Self::Acquire | Self::AcqRel | Self::SeqCst)
    }

    pub fn satisfies_release(&self) -> bool {
        matches!(self, Self::Release | Self::AcqRel | Self::SeqCst)
    }

    pub fn strength_rank(&self) -> u8 {
        match self {
            Self::Relaxed => 1,
            Self::Acquire | Self::Release => 2,
            Self::AcqRel => 3,
            Self::SeqCst => 4,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Relaxed => "宽松序(Relaxed)",
            Self::Acquire => "获取序(Acquire)",
            Self::Release => "释放序(Release)",
            Self::AcqRel => "获取释放序(AcqRel)",
            Self::SeqCst => "顺序一致序(SeqCst)",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MemoryOrderPolicy {
    pub producer_load_write: MemoryOrder,
    pub producer_load_read: MemoryOrder,
    pub producer_store_write: MemoryOrder,
    pub consumer_load_read: MemoryOrder,
    pub consumer_load_write: MemoryOrder,
    pub consumer_store_read: MemoryOrder,
}

impl MemoryOrderPolicy {
    pub fn spsc_standard() -> Self {
        Self {
            producer_load_write: MemoryOrder::Relaxed,
            producer_load_read: MemoryOrder::Acquire,
            producer_store_write: MemoryOrder::Release,
            consumer_load_read: MemoryOrder::Relaxed,
            consumer_load_write: MemoryOrder::Acquire,
            consumer_store_read: MemoryOrder::Release,
        }
    }

    pub fn validate(&self) -> Result<(), RingSpecError> {
        if !self.producer_load_read.satisfies_acquire() {
            return Err(RingSpecError::InvalidMemoryOrderPolicy {
                operation: "生产者读取消费游标",
                required: "Acquire",
                actual: self.producer_load_read,
            });
        }
        if !self.producer_store_write.satisfies_release() {
            return Err(RingSpecError::InvalidMemoryOrderPolicy {
                operation: "生产者提交写入游标",
                required: "Release",
                actual: self.producer_store_write,
            });
        }
        if !self.consumer_load_write.satisfies_acquire() {
            return Err(RingSpecError::InvalidMemoryOrderPolicy {
                operation: "消费者读取写入游标",
                required: "Acquire",
                actual: self.consumer_load_write,
            });
        }
        if !self.consumer_store_read.satisfies_release() {
            return Err(RingSpecError::InvalidMemoryOrderPolicy {
                operation: "消费者提交消费游标",
                required: "Release",
                actual: self.consumer_store_read,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum OrderingOperationKind {
    ProducerLoadWrite,
    ProducerLoadRead,
    ProducerStoreWrite,
    ConsumerLoadRead,
    ConsumerLoadWrite,
    ConsumerStoreRead,
    SnapshotPublish,
    SnapshotConsume,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OrderingAuditSummary {
    pub total_atomic_ops: u64,
    pub acquire_loads: u64,
    pub release_stores: u64,
    pub relaxed_loads: u64,
    pub happens_before_edges: u64,
}

impl OrderingAuditSummary {
    fn new() -> Self {
        Self {
            total_atomic_ops: 0,
            acquire_loads: 0,
            release_stores: 0,
            relaxed_loads: 0,
            happens_before_edges: 0,
        }
    }

    fn record(&mut self, kind: OrderingOperationKind, order: MemoryOrder) {
        self.total_atomic_ops = self.total_atomic_ops.saturating_add(1);
        match order {
            MemoryOrder::Relaxed => {
                self.relaxed_loads = self.relaxed_loads.saturating_add(1);
            }
            MemoryOrder::Acquire => {
                self.acquire_loads = self.acquire_loads.saturating_add(1);
            }
            MemoryOrder::Release => {
                self.release_stores = self.release_stores.saturating_add(1);
            }
            MemoryOrder::AcqRel | MemoryOrder::SeqCst => {
                self.acquire_loads = self.acquire_loads.saturating_add(1);
                self.release_stores = self.release_stores.saturating_add(1);
            }
        }
        if matches!(
            kind,
            OrderingOperationKind::ConsumerLoadWrite | OrderingOperationKind::SnapshotConsume
        ) && order.satisfies_acquire()
        {
            self.happens_before_edges = self.happens_before_edges.saturating_add(1);
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CacheLinePaddingSpec {
    pub cache_line_bytes: usize,
    pub producer_head_offset: usize,
    pub consumer_tail_offset: usize,
    pub epoch_meta_offset: usize,
    pub slot_array_offset: usize,
    pub slot_stride_bytes: usize,
    pub total_footprint_bytes: usize,
}

impl CacheLinePaddingSpec {
    pub fn compute(cache_line_bytes: usize, slot_count: usize) -> Result<Self, RingSpecError> {
        if !(MIN_CACHE_LINE_BYTES..=MAX_CACHE_LINE_BYTES).contains(&cache_line_bytes)
            || !cache_line_bytes.is_power_of_two()
        {
            return Err(RingSpecError::InvalidCacheLineSize {
                bytes: cache_line_bytes,
            });
        }
        let producer_head_offset = 0;
        let consumer_tail_offset = cache_line_bytes;
        let epoch_meta_offset = cache_line_bytes * 2;
        let slot_array_offset = cache_line_bytes * 3;
        let slot_stride_bytes = align_up(SLOT_PAYLOAD_BYTES, cache_line_bytes);
        let total_footprint_bytes =
            slot_array_offset.saturating_add(slot_stride_bytes.saturating_mul(slot_count));
        Ok(Self {
            cache_line_bytes,
            producer_head_offset,
            consumer_tail_offset,
            epoch_meta_offset,
            slot_array_offset,
            slot_stride_bytes,
            total_footprint_bytes,
        })
    }

    pub fn false_sharing_free(&self) -> bool {
        let producer_line = self.producer_head_offset / self.cache_line_bytes;
        let consumer_line = self.consumer_tail_offset / self.cache_line_bytes;
        let epoch_line = self.epoch_meta_offset / self.cache_line_bytes;
        let slots_line = self.slot_array_offset / self.cache_line_bytes;
        producer_line != consumer_line
            && producer_line != epoch_line
            && consumer_line != epoch_line
            && slots_line > epoch_line
            && self.slot_stride_bytes >= self.cache_line_bytes
    }
}

fn align_up(value: usize, align: usize) -> usize {
    let rem = value % align;
    if rem == 0 {
        value
    } else {
        value.saturating_add(align - rem)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct ParameterId {
    pub track_id: u32,
    pub plugin_slot: u16,
    pub param_index: u16,
}

impl ParameterId {
    pub fn new(track_id: u32, plugin_slot: u16, param_index: u16) -> Result<Self, RingSpecError> {
        let id = Self {
            track_id,
            plugin_slot,
            param_index,
        };
        id.validate()?;
        Ok(id)
    }

    pub fn validate(&self) -> Result<(), RingSpecError> {
        if self.track_id == 0 {
            return Err(RingSpecError::InvalidParameterId { param_id: *self });
        }
        Ok(())
    }

    pub fn composite_key(&self) -> u64 {
        ((self.track_id as u64) << 32)
            | ((self.plugin_slot as u64) << 16)
            | (self.param_index as u64)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum SmoothingCurve {
    StepImmediate,
    Linear,
    Exponential,
    SCurve,
}

impl SmoothingCurve {
    pub fn code(&self) -> u8 {
        match self {
            Self::StepImmediate => 0,
            Self::Linear => 1,
            Self::Exponential => 2,
            Self::SCurve => 3,
        }
    }

    pub fn evaluate_ratio(&self, progress: f64) -> f64 {
        let t = progress.clamp(0.0, 1.0);
        match self {
            Self::StepImmediate => {
                if t >= 1.0 {
                    1.0
                } else {
                    0.0
                }
            }
            Self::Linear => t,
            Self::Exponential => t * t,
            Self::SCurve => t * t * (3.0 - 2.0 * t),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParameterDescriptor {
    pub param_id: ParameterId,
    pub min_value: f64,
    pub max_value: f64,
    pub default_value: f64,
    pub quantize_step: Option<f64>,
    pub allow_smoothing: bool,
    pub is_critical: bool,
}

impl ParameterDescriptor {
    pub fn validate(&self) -> Result<(), RingSpecError> {
        self.param_id.validate()?;
        if !self.min_value.is_finite()
            || !self.max_value.is_finite()
            || !self.default_value.is_finite()
        {
            return Err(RingSpecError::InvalidParameterDescriptor {
                param_id: self.param_id,
                reason: "最小值、最大值与默认值必须为有限浮点数",
            });
        }
        if self.min_value >= self.max_value {
            return Err(RingSpecError::InvalidParameterDescriptor {
                param_id: self.param_id,
                reason: "最小值必须严格小于最大值",
            });
        }
        if self.default_value < self.min_value || self.default_value > self.max_value {
            return Err(RingSpecError::InvalidParameterDescriptor {
                param_id: self.param_id,
                reason: "默认值超出声明的合法范围",
            });
        }
        if let Some(step) = self.quantize_step {
            if !step.is_finite() || step <= 0.0 || step > (self.max_value - self.min_value) {
                return Err(RingSpecError::InvalidParameterDescriptor {
                    param_id: self.param_id,
                    reason: "量化步进必须为正有限数且不超过值域跨度",
                });
            }
        }
        Ok(())
    }

    pub fn validate_and_quantize(&self, raw_value: f64) -> Result<f64, RingSpecError> {
        if !raw_value.is_finite() {
            return Err(RingSpecError::NonFiniteParameterValue {
                param_id: self.param_id,
            });
        }
        if raw_value < self.min_value || raw_value > self.max_value {
            return Err(RingSpecError::ParameterValueOutOfRange {
                param_id: self.param_id,
                value: raw_value,
                min: self.min_value,
                max: self.max_value,
            });
        }
        if let Some(step) = self.quantize_step {
            let steps = ((raw_value - self.min_value) / step).round();
            let quantized = (self.min_value + steps * step).clamp(self.min_value, self.max_value);
            Ok(quantized)
        } else {
            Ok(raw_value)
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct ParameterRegistry {
    descriptors: BTreeMap<ParameterId, ParameterDescriptor>,
}

impl ParameterRegistry {
    pub fn new() -> Self {
        Self {
            descriptors: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, descriptor: ParameterDescriptor) -> Result<(), RingSpecError> {
        descriptor.validate()?;
        if self.descriptors.contains_key(&descriptor.param_id) {
            return Err(RingSpecError::DuplicateParameterRegistration {
                param_id: descriptor.param_id,
            });
        }
        self.descriptors.insert(descriptor.param_id, descriptor);
        Ok(())
    }

    pub fn get(&self, param_id: ParameterId) -> Option<&ParameterDescriptor> {
        self.descriptors.get(&param_id)
    }

    pub fn len(&self) -> usize {
        self.descriptors.len()
    }

    pub fn is_empty(&self) -> bool {
        self.descriptors.is_empty()
    }

    pub fn registered_ids(&self) -> BTreeSet<ParameterId> {
        self.descriptors.keys().copied().collect()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct ParameterTimestamp {
    pub sample_frame: u64,
    pub block_offset: u32,
    pub quantize_grid_frames: u32,
    pub smooth_frames: u32,
}

impl ParameterTimestamp {
    pub fn new(
        sample_frame: u64,
        block_offset: u32,
        quantize_grid_frames: u32,
        smooth_frames: u32,
    ) -> Self {
        Self {
            sample_frame,
            block_offset,
            quantize_grid_frames,
            smooth_frames,
        }
    }

    pub fn quantized_frame(&self) -> u64 {
        let exact = self.sample_frame.saturating_add(self.block_offset as u64);
        if self.quantize_grid_frames <= 1 {
            return exact;
        }
        let grid = self.quantize_grid_frames as u64;
        let rem = exact % grid;
        if rem == 0 {
            exact
        } else {
            exact.saturating_add(grid - rem)
        }
    }

    pub fn effective_end_frame(&self) -> u64 {
        self.quantized_frame()
            .saturating_add(self.smooth_frames as u64)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParameterChangeRequest {
    pub param_id: ParameterId,
    pub target_value: f64,
    pub timestamp: ParameterTimestamp,
    pub smoothing: SmoothingCurve,
    pub epoch: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParameterChangeEvent {
    pub param_id: ParameterId,
    pub target_value: f64,
    pub timestamp: ParameterTimestamp,
    pub smoothing: SmoothingCurve,
    pub epoch: u64,
    pub sequence: u64,
    pub coalesced_updates: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CoalesceFallback {
    Reject,
    DropOldest,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CoalesceTimestampRule {
    KeepEarliest,
    KeepLatest,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OverflowPolicy {
    RejectNew,
    DropOldest,
    CoalesceSameParam {
        fallback: CoalesceFallback,
        timestamp_rule: CoalesceTimestampRule,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TimestampOrderPolicy {
    StrictMonotonic,
    NonDecreasing,
    AllowOutOfOrder,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WatermarkConfig {
    pub low_watermark: usize,
    pub high_watermark: usize,
}

impl WatermarkConfig {
    pub fn for_capacity(capacity: usize) -> Self {
        let low = (capacity / 4).max(1);
        let high = ((capacity * 3) / 4).max(low + 1).min(capacity);
        Self {
            low_watermark: low,
            high_watermark: high,
        }
    }

    pub fn validate(&self, capacity: usize) -> Result<(), RingSpecError> {
        if self.low_watermark == 0
            || self.low_watermark >= self.high_watermark
            || self.high_watermark > capacity
        {
            return Err(RingSpecError::InvalidWatermark {
                low: self.low_watermark,
                high: self.high_watermark,
                capacity,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum WatermarkLevel {
    Normal,
    Elevated,
    HighPressure,
    Saturated,
}

impl WatermarkLevel {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Normal => "正常水位",
            Self::Elevated => "抬升水位",
            Self::HighPressure => "高背压预警",
            Self::Saturated => "队列饱和",
        }
    }

    pub fn code(&self) -> u8 {
        match self {
            Self::Normal => 0,
            Self::Elevated => 1,
            Self::HighPressure => 2,
            Self::Saturated => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SpscRingConfig {
    pub capacity: usize,
    pub cache_line_bytes: usize,
    pub memory_order_policy: MemoryOrderPolicy,
    pub overflow_policy: OverflowPolicy,
    pub eager_coalesce_on_push: bool,
    pub timestamp_order_policy: TimestampOrderPolicy,
    pub max_future_drift_frames: Option<u64>,
    pub watermark: WatermarkConfig,
    pub require_registered_params: bool,
}

impl SpscRingConfig {
    pub fn standard(capacity: usize) -> Self {
        Self {
            capacity,
            cache_line_bytes: DEFAULT_CACHE_LINE_BYTES,
            memory_order_policy: MemoryOrderPolicy::spsc_standard(),
            overflow_policy: OverflowPolicy::CoalesceSameParam {
                fallback: CoalesceFallback::DropOldest,
                timestamp_rule: CoalesceTimestampRule::KeepLatest,
            },
            eager_coalesce_on_push: false,
            timestamp_order_policy: TimestampOrderPolicy::NonDecreasing,
            max_future_drift_frames: None,
            watermark: WatermarkConfig::for_capacity(capacity.max(MIN_RING_CAPACITY)),
            require_registered_params: true,
        }
    }

    pub fn validate(&self) -> Result<CacheLinePaddingSpec, RingSpecError> {
        if !(MIN_RING_CAPACITY..=MAX_RING_CAPACITY).contains(&self.capacity)
            || !self.capacity.is_power_of_two()
        {
            return Err(RingSpecError::InvalidCapacity {
                capacity: self.capacity,
                min: MIN_RING_CAPACITY,
                max: MAX_RING_CAPACITY,
            });
        }
        self.watermark.validate(self.capacity)?;
        self.memory_order_policy.validate()?;
        CacheLinePaddingSpec::compute(self.cache_line_bytes, self.capacity)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PushOutcome {
    Enqueued {
        slot_index: usize,
        sequence: u64,
        watermark: WatermarkLevel,
    },
    CoalescedInPlace {
        slot_index: usize,
        sequence: u64,
        watermark: WatermarkLevel,
    },
    DroppedOldestAndEnqueued {
        slot_index: usize,
        dropped_param_id: ParameterId,
        dropped_sequence: u64,
        sequence: u64,
        watermark: WatermarkLevel,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct DrainBatchResult {
    pub events: Vec<ParameterChangeEvent>,
    pub skipped_stale_epoch_count: u64,
    pub remaining_len: usize,
    pub watermark_after: WatermarkLevel,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub struct OverflowTelemetry {
    pub enqueued_total: u64,
    pub drained_total: u64,
    pub rejected_full_count: u64,
    pub dropped_oldest_count: u64,
    pub critical_dropped_count: u64,
    pub coalesced_count: u64,
    pub out_of_order_rejected_count: u64,
    pub invalid_param_rejected_count: u64,
    pub stale_epoch_rejected_count: u64,
    pub stale_epoch_skipped_on_drain: u64,
    pub cursor_wrap_count: u64,
    pub peak_occupancy: usize,
    pub high_watermark_entries: u64,
    pub saturation_events: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RingDiagnosticReport {
    pub active_epoch: u64,
    pub capacity: usize,
    pub current_len: usize,
    pub fill_ratio_bps: u32,
    pub watermark: WatermarkLevel,
    pub false_sharing_free: bool,
    pub pending_param_counts: BTreeMap<ParameterId, usize>,
    pub telemetry: OverflowTelemetry,
    pub ordering: OrderingAuditSummary,
    pub state_fingerprint: u64,
    pub summary_zh: String,
}

#[derive(Clone, Debug)]
pub struct SpscParameterRing {
    config: SpscRingConfig,
    cache_layout: CacheLinePaddingSpec,
    registry: ParameterRegistry,
    slots: Vec<Option<ParameterChangeEvent>>,
    index_mask: u64,
    write_cursor: u64,
    read_cursor: u64,
    active_epoch: u64,
    next_sequence: u64,
    last_accepted_frame: Option<u64>,
    watermark_level: WatermarkLevel,
    telemetry: OverflowTelemetry,
    ordering_audit: OrderingAuditSummary,
}

impl SpscParameterRing {
    pub fn new(config: SpscRingConfig, registry: ParameterRegistry) -> Result<Self, RingSpecError> {
        Self::with_initial_cursors(config, registry, 0)
    }

    pub fn with_initial_cursors(
        config: SpscRingConfig,
        registry: ParameterRegistry,
        initial_cursor: u64,
    ) -> Result<Self, RingSpecError> {
        let cache_layout = config.validate()?;
        let slots = vec![None; config.capacity];
        let index_mask = (config.capacity as u64) - 1;
        Ok(Self {
            config,
            cache_layout,
            registry,
            slots,
            index_mask,
            write_cursor: initial_cursor,
            read_cursor: initial_cursor,
            active_epoch: 1,
            next_sequence: 1,
            last_accepted_frame: None,
            watermark_level: WatermarkLevel::Normal,
            telemetry: OverflowTelemetry::default(),
            ordering_audit: OrderingAuditSummary::new(),
        })
    }

    pub fn capacity(&self) -> usize {
        self.config.capacity
    }

    pub fn len(&self) -> usize {
        self.write_cursor.wrapping_sub(self.read_cursor) as usize
    }

    pub fn is_empty(&self) -> bool {
        self.write_cursor == self.read_cursor
    }

    pub fn is_full(&self) -> bool {
        self.len() >= self.config.capacity
    }

    pub fn available_slots(&self) -> usize {
        self.config.capacity.saturating_sub(self.len())
    }

    pub fn fill_ratio_bps(&self) -> u32 {
        let numer = (self.len() as u64).saturating_mul(10_000);
        (numer / (self.config.capacity as u64)) as u32
    }

    pub fn watermark_level(&self) -> WatermarkLevel {
        self.watermark_level
    }

    pub fn active_epoch(&self) -> u64 {
        self.active_epoch
    }

    pub fn write_cursor(&self) -> u64 {
        self.write_cursor
    }

    pub fn read_cursor(&self) -> u64 {
        self.read_cursor
    }

    pub fn telemetry(&self) -> OverflowTelemetry {
        self.telemetry
    }

    pub fn ordering_summary(&self) -> OrderingAuditSummary {
        self.ordering_audit
    }

    pub fn cache_layout(&self) -> CacheLinePaddingSpec {
        self.cache_layout
    }

    pub fn advance_epoch(&mut self) -> u64 {
        self.active_epoch = self.active_epoch.saturating_add(1);
        self.last_accepted_frame = None;
        self.active_epoch
    }

    pub fn push(&mut self, request: ParameterChangeRequest) -> Result<PushOutcome, RingSpecError> {
        if request.epoch != self.active_epoch {
            self.telemetry.stale_epoch_rejected_count =
                self.telemetry.stale_epoch_rejected_count.saturating_add(1);
            return Err(RingSpecError::EpochMismatch {
                expected_epoch: self.active_epoch,
                actual_epoch: request.epoch,
            });
        }

        if let Err(err) = request.param_id.validate() {
            self.telemetry.invalid_param_rejected_count = self
                .telemetry
                .invalid_param_rejected_count
                .saturating_add(1);
            return Err(err);
        }

        let normalized_value = match self.validate_request_value(&request) {
            Ok(val) => val,
            Err(err) => {
                self.telemetry.invalid_param_rejected_count = self
                    .telemetry
                    .invalid_param_rejected_count
                    .saturating_add(1);
                return Err(err);
            }
        };

        let effective_smoothing = self.resolve_smoothing(&request);
        let incoming_frame = request.timestamp.quantized_frame();
        if let Err(err) = self.validate_timestamp_order(incoming_frame) {
            self.telemetry.out_of_order_rejected_count =
                self.telemetry.out_of_order_rejected_count.saturating_add(1);
            return Err(err);
        }

        self.ordering_audit.record(
            OrderingOperationKind::ProducerLoadWrite,
            self.config.memory_order_policy.producer_load_write,
        );
        self.ordering_audit.record(
            OrderingOperationKind::ProducerLoadRead,
            self.config.memory_order_policy.producer_load_read,
        );

        let sequence = self.next_sequence;
        let candidate_event = ParameterChangeEvent {
            param_id: request.param_id,
            target_value: normalized_value,
            timestamp: request.timestamp,
            smoothing: effective_smoothing,
            epoch: request.epoch,
            sequence,
            coalesced_updates: 0,
        };

        if self.config.eager_coalesce_on_push {
            if let OverflowPolicy::CoalesceSameParam { timestamp_rule, .. } =
                self.config.overflow_policy
            {
                if let Some(slot_index) =
                    self.try_coalesce_existing(&candidate_event, timestamp_rule)
                {
                    self.next_sequence = self.next_sequence.saturating_add(1);
                    self.last_accepted_frame = Some(incoming_frame);
                    self.telemetry.coalesced_count =
                        self.telemetry.coalesced_count.saturating_add(1);
                    self.ordering_audit.record(
                        OrderingOperationKind::ProducerStoreWrite,
                        self.config.memory_order_policy.producer_store_write,
                    );
                    self.update_watermark();
                    return Ok(PushOutcome::CoalescedInPlace {
                        slot_index,
                        sequence,
                        watermark: self.watermark_level,
                    });
                }
            }
        }

        if self.is_full() {
            self.telemetry.saturation_events = self.telemetry.saturation_events.saturating_add(1);
            match self.config.overflow_policy {
                OverflowPolicy::RejectNew => {
                    self.telemetry.rejected_full_count =
                        self.telemetry.rejected_full_count.saturating_add(1);
                    self.update_watermark();
                    return Err(RingSpecError::RingBufferFull {
                        capacity: self.config.capacity,
                    });
                }
                OverflowPolicy::DropOldest => {
                    let (dropped_param_id, dropped_sequence) = self.evict_oldest_slot();
                    let slot_index = self.write_into_next_slot(candidate_event);
                    self.next_sequence = self.next_sequence.saturating_add(1);
                    self.last_accepted_frame = Some(incoming_frame);
                    self.telemetry.enqueued_total = self.telemetry.enqueued_total.saturating_add(1);
                    self.update_watermark();
                    return Ok(PushOutcome::DroppedOldestAndEnqueued {
                        slot_index,
                        dropped_param_id,
                        dropped_sequence,
                        sequence,
                        watermark: self.watermark_level,
                    });
                }
                OverflowPolicy::CoalesceSameParam {
                    fallback,
                    timestamp_rule,
                } => {
                    if let Some(slot_index) =
                        self.try_coalesce_existing(&candidate_event, timestamp_rule)
                    {
                        self.next_sequence = self.next_sequence.saturating_add(1);
                        self.last_accepted_frame = Some(incoming_frame);
                        self.telemetry.coalesced_count =
                            self.telemetry.coalesced_count.saturating_add(1);
                        self.ordering_audit.record(
                            OrderingOperationKind::ProducerStoreWrite,
                            self.config.memory_order_policy.producer_store_write,
                        );
                        self.update_watermark();
                        return Ok(PushOutcome::CoalescedInPlace {
                            slot_index,
                            sequence,
                            watermark: self.watermark_level,
                        });
                    }
                    match fallback {
                        CoalesceFallback::Reject => {
                            self.telemetry.rejected_full_count =
                                self.telemetry.rejected_full_count.saturating_add(1);
                            self.update_watermark();
                            return Err(RingSpecError::RingBufferFull {
                                capacity: self.config.capacity,
                            });
                        }
                        CoalesceFallback::DropOldest => {
                            let (dropped_param_id, dropped_sequence) = self.evict_oldest_slot();
                            let slot_index = self.write_into_next_slot(candidate_event);
                            self.next_sequence = self.next_sequence.saturating_add(1);
                            self.last_accepted_frame = Some(incoming_frame);
                            self.telemetry.enqueued_total =
                                self.telemetry.enqueued_total.saturating_add(1);
                            self.update_watermark();
                            return Ok(PushOutcome::DroppedOldestAndEnqueued {
                                slot_index,
                                dropped_param_id,
                                dropped_sequence,
                                sequence,
                                watermark: self.watermark_level,
                            });
                        }
                    }
                }
            }
        }

        let slot_index = self.write_into_next_slot(candidate_event);
        self.next_sequence = self.next_sequence.saturating_add(1);
        self.last_accepted_frame = Some(incoming_frame);
        self.telemetry.enqueued_total = self.telemetry.enqueued_total.saturating_add(1);
        self.update_watermark();
        Ok(PushOutcome::Enqueued {
            slot_index,
            sequence,
            watermark: self.watermark_level,
        })
    }

    pub fn pop_one(&mut self) -> Option<ParameterChangeEvent> {
        self.ordering_audit.record(
            OrderingOperationKind::ConsumerLoadRead,
            self.config.memory_order_policy.consumer_load_read,
        );
        self.ordering_audit.record(
            OrderingOperationKind::ConsumerLoadWrite,
            self.config.memory_order_policy.consumer_load_write,
        );

        while !self.is_empty() {
            let slot_index = self.slot_index_for(self.read_cursor);
            let event_opt = self.slots[slot_index].take();
            self.advance_read_cursor();
            self.ordering_audit.record(
                OrderingOperationKind::ConsumerStoreRead,
                self.config.memory_order_policy.consumer_store_read,
            );
            if let Some(event) = event_opt {
                if event.epoch != self.active_epoch {
                    self.telemetry.stale_epoch_skipped_on_drain = self
                        .telemetry
                        .stale_epoch_skipped_on_drain
                        .saturating_add(1);
                    continue;
                }
                self.telemetry.drained_total = self.telemetry.drained_total.saturating_add(1);
                self.update_watermark();
                return Some(event);
            }
        }
        self.update_watermark();
        None
    }

    pub fn drain_batch(&mut self, max_items: usize) -> Result<DrainBatchResult, RingSpecError> {
        if max_items == 0 {
            return Err(RingSpecError::InvalidDrainLimit { limit: max_items });
        }
        self.ordering_audit.record(
            OrderingOperationKind::ConsumerLoadRead,
            self.config.memory_order_policy.consumer_load_read,
        );
        self.ordering_audit.record(
            OrderingOperationKind::ConsumerLoadWrite,
            self.config.memory_order_policy.consumer_load_write,
        );

        let mut events = Vec::with_capacity(max_items.min(self.len()));
        let mut skipped_stale = 0u64;
        let mut advanced = false;

        while events.len() < max_items && !self.is_empty() {
            let slot_index = self.slot_index_for(self.read_cursor);
            let event_opt = self.slots[slot_index].take();
            self.advance_read_cursor();
            advanced = true;
            if let Some(event) = event_opt {
                if event.epoch != self.active_epoch {
                    skipped_stale = skipped_stale.saturating_add(1);
                    self.telemetry.stale_epoch_skipped_on_drain = self
                        .telemetry
                        .stale_epoch_skipped_on_drain
                        .saturating_add(1);
                } else {
                    self.telemetry.drained_total = self.telemetry.drained_total.saturating_add(1);
                    events.push(event);
                }
            }
        }

        if advanced {
            self.ordering_audit.record(
                OrderingOperationKind::ConsumerStoreRead,
                self.config.memory_order_policy.consumer_store_read,
            );
        }
        self.update_watermark();
        Ok(DrainBatchResult {
            events,
            skipped_stale_epoch_count: skipped_stale,
            remaining_len: self.len(),
            watermark_after: self.watermark_level,
        })
    }

    pub fn drain_up_to_frame(
        &mut self,
        block_end_frame: u64,
        max_items: usize,
    ) -> Result<DrainBatchResult, RingSpecError> {
        if max_items == 0 {
            return Err(RingSpecError::InvalidDrainLimit { limit: max_items });
        }
        self.ordering_audit.record(
            OrderingOperationKind::ConsumerLoadRead,
            self.config.memory_order_policy.consumer_load_read,
        );
        self.ordering_audit.record(
            OrderingOperationKind::ConsumerLoadWrite,
            self.config.memory_order_policy.consumer_load_write,
        );

        let mut events = Vec::new();
        let mut skipped_stale = 0u64;
        let mut advanced = false;

        while events.len() < max_items && !self.is_empty() {
            let slot_index = self.slot_index_for(self.read_cursor);
            let should_pop = match self.slots[slot_index] {
                Some(ev) => {
                    ev.epoch != self.active_epoch
                        || ev.timestamp.quantized_frame() <= block_end_frame
                }
                None => true,
            };
            if !should_pop {
                break;
            }
            let event_opt = self.slots[slot_index].take();
            self.advance_read_cursor();
            advanced = true;
            if let Some(event) = event_opt {
                if event.epoch != self.active_epoch {
                    skipped_stale = skipped_stale.saturating_add(1);
                    self.telemetry.stale_epoch_skipped_on_drain = self
                        .telemetry
                        .stale_epoch_skipped_on_drain
                        .saturating_add(1);
                } else {
                    self.telemetry.drained_total = self.telemetry.drained_total.saturating_add(1);
                    events.push(event);
                }
            }
        }

        if advanced {
            self.ordering_audit.record(
                OrderingOperationKind::ConsumerStoreRead,
                self.config.memory_order_policy.consumer_store_read,
            );
        }
        self.update_watermark();
        Ok(DrainBatchResult {
            events,
            skipped_stale_epoch_count: skipped_stale,
            remaining_len: self.len(),
            watermark_after: self.watermark_level,
        })
    }

    pub fn drain_all(&mut self) -> DrainBatchResult {
        let cap = self.config.capacity.max(1);
        match self.drain_batch(cap) {
            Ok(res) => res,
            Err(_) => DrainBatchResult {
                events: Vec::new(),
                skipped_stale_epoch_count: 0,
                remaining_len: self.len(),
                watermark_after: self.watermark_level,
            },
        }
    }

    pub fn purge_stale_epoch_events(&mut self) -> u64 {
        let mut purged = 0u64;
        while !self.is_empty() {
            let slot_index = self.slot_index_for(self.read_cursor);
            let is_stale = match self.slots[slot_index] {
                Some(ev) => ev.epoch != self.active_epoch,
                None => true,
            };
            if !is_stale {
                break;
            }
            if self.slots[slot_index].take().is_some() {
                purged = purged.saturating_add(1);
                self.telemetry.stale_epoch_skipped_on_drain = self
                    .telemetry
                    .stale_epoch_skipped_on_drain
                    .saturating_add(1);
            }
            self.advance_read_cursor();
        }
        if purged > 0 {
            self.ordering_audit.record(
                OrderingOperationKind::ConsumerStoreRead,
                self.config.memory_order_policy.consumer_store_read,
            );
        }
        self.update_watermark();
        purged
    }

    pub fn state_fingerprint(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv1a_u64(hash, self.active_epoch);
        hash = fnv1a_u64(hash, self.write_cursor);
        hash = fnv1a_u64(hash, self.read_cursor);
        hash = fnv1a_u64(hash, self.watermark_level.code() as u64);
        let count = self.len();
        for offset in 0..count {
            let cursor = self.read_cursor.wrapping_add(offset as u64);
            let idx = self.slot_index_for(cursor);
            if let Some(ev) = self.slots[idx] {
                hash = fnv1a_u64(hash, ev.param_id.composite_key());
                hash = fnv1a_u64(hash, ev.target_value.to_bits());
                hash = fnv1a_u64(hash, ev.timestamp.quantized_frame());
                hash = fnv1a_u64(hash, ev.sequence);
                hash = fnv1a_u64(hash, ev.epoch);
            }
        }
        hash
    }

    pub fn diagnostic_report(&self) -> RingDiagnosticReport {
        let mut pending_param_counts = BTreeMap::new();
        let count = self.len();
        for offset in 0..count {
            let cursor = self.read_cursor.wrapping_add(offset as u64);
            let idx = self.slot_index_for(cursor);
            if let Some(ev) = self.slots[idx] {
                *pending_param_counts.entry(ev.param_id).or_insert(0) += 1;
            }
        }
        let fill_ratio_bps = self.fill_ratio_bps();
        let false_sharing_free = self.cache_layout.false_sharing_free();
        let state_fingerprint = self.state_fingerprint();
        let summary_zh = format!(
            "无锁环形队列诊断：世代={}，占用={}/{}（{} bps，{}），累计入队={}，累计排水={}，合并={}，丢弃={}，拒绝={}，回绕={}，防伪共享={}",
            self.active_epoch,
            count,
            self.config.capacity,
            fill_ratio_bps,
            self.watermark_level.label_zh(),
            self.telemetry.enqueued_total,
            self.telemetry.drained_total,
            self.telemetry.coalesced_count,
            self.telemetry.dropped_oldest_count,
            self.telemetry.rejected_full_count,
            self.telemetry.cursor_wrap_count,
            if false_sharing_free {
                "已隔离"
            } else {
                "存在风险"
            }
        );
        RingDiagnosticReport {
            active_epoch: self.active_epoch,
            capacity: self.config.capacity,
            current_len: count,
            fill_ratio_bps,
            watermark: self.watermark_level,
            false_sharing_free,
            pending_param_counts,
            telemetry: self.telemetry,
            ordering: self.ordering_audit,
            state_fingerprint,
            summary_zh,
        }
    }

    fn slot_index_for(&self, cursor: u64) -> usize {
        (cursor & self.index_mask) as usize
    }

    fn advance_write_cursor(&mut self) {
        let next = self.write_cursor.wrapping_add(1);
        if next == 0 && self.write_cursor == u64::MAX {
            self.telemetry.cursor_wrap_count = self.telemetry.cursor_wrap_count.saturating_add(1);
        }
        self.write_cursor = next;
    }

    fn advance_read_cursor(&mut self) {
        let next = self.read_cursor.wrapping_add(1);
        if next == 0 && self.read_cursor == u64::MAX {
            self.telemetry.cursor_wrap_count = self.telemetry.cursor_wrap_count.saturating_add(1);
        }
        self.read_cursor = next;
    }

    fn write_into_next_slot(&mut self, event: ParameterChangeEvent) -> usize {
        let slot_index = self.slot_index_for(self.write_cursor);
        self.slots[slot_index] = Some(event);
        self.advance_write_cursor();
        self.ordering_audit.record(
            OrderingOperationKind::ProducerStoreWrite,
            self.config.memory_order_policy.producer_store_write,
        );
        slot_index
    }

    fn evict_oldest_slot(&mut self) -> (ParameterId, u64) {
        let oldest_idx = self.slot_index_for(self.read_cursor);
        let evicted = self.slots[oldest_idx].take();
        self.advance_read_cursor();
        self.telemetry.dropped_oldest_count = self.telemetry.dropped_oldest_count.saturating_add(1);
        match evicted {
            Some(ev) => {
                if let Some(desc) = self.registry.get(ev.param_id) {
                    if desc.is_critical {
                        self.telemetry.critical_dropped_count =
                            self.telemetry.critical_dropped_count.saturating_add(1);
                    }
                }
                (ev.param_id, ev.sequence)
            }
            None => (
                ParameterId {
                    track_id: 0,
                    plugin_slot: 0,
                    param_index: 0,
                },
                0,
            ),
        }
    }

    fn try_coalesce_existing(
        &mut self,
        incoming: &ParameterChangeEvent,
        timestamp_rule: CoalesceTimestampRule,
    ) -> Option<usize> {
        let count = self.len();
        let mut matched_slot = None;
        for offset in (0..count).rev() {
            let cursor = self.read_cursor.wrapping_add(offset as u64);
            let idx = self.slot_index_for(cursor);
            if let Some(existing) = self.slots[idx] {
                if existing.param_id == incoming.param_id && existing.epoch == incoming.epoch {
                    matched_slot = Some(idx);
                    break;
                }
            }
        }
        if let Some(idx) = matched_slot {
            if let Some(slot_event) = self.slots[idx].as_mut() {
                slot_event.target_value = incoming.target_value;
                slot_event.smoothing = incoming.smoothing;
                slot_event.sequence = incoming.sequence;
                slot_event.coalesced_updates = slot_event.coalesced_updates.saturating_add(1);
                if matches!(timestamp_rule, CoalesceTimestampRule::KeepLatest) {
                    slot_event.timestamp = incoming.timestamp;
                }
            }
            return Some(idx);
        }
        None
    }

    fn validate_request_value(
        &self,
        request: &ParameterChangeRequest,
    ) -> Result<f64, RingSpecError> {
        if !request.target_value.is_finite() {
            return Err(RingSpecError::NonFiniteParameterValue {
                param_id: request.param_id,
            });
        }
        if let Some(desc) = self.registry.get(request.param_id) {
            desc.validate_and_quantize(request.target_value)
        } else if self.config.require_registered_params {
            Err(RingSpecError::UnregisteredParameter {
                param_id: request.param_id,
            })
        } else {
            Ok(request.target_value)
        }
    }

    fn resolve_smoothing(&self, request: &ParameterChangeRequest) -> SmoothingCurve {
        if let Some(desc) = self.registry.get(request.param_id) {
            if !desc.allow_smoothing {
                return SmoothingCurve::StepImmediate;
            }
        }
        request.smoothing
    }

    fn validate_timestamp_order(&self, incoming_frame: u64) -> Result<(), RingSpecError> {
        if let Some(last_frame) = self.last_accepted_frame {
            match self.config.timestamp_order_policy {
                TimestampOrderPolicy::StrictMonotonic => {
                    if incoming_frame <= last_frame {
                        return Err(RingSpecError::OutOfOrderTimestamp {
                            incoming_frame,
                            last_frame,
                        });
                    }
                }
                TimestampOrderPolicy::NonDecreasing => {
                    if incoming_frame < last_frame {
                        return Err(RingSpecError::OutOfOrderTimestamp {
                            incoming_frame,
                            last_frame,
                        });
                    }
                }
                TimestampOrderPolicy::AllowOutOfOrder => {}
            }
            if let Some(max_drift) = self.config.max_future_drift_frames {
                if incoming_frame > last_frame
                    && incoming_frame.saturating_sub(last_frame) > max_drift
                {
                    return Err(RingSpecError::FutureTimestampDriftExceeded {
                        incoming_frame,
                        last_frame,
                        max_drift,
                    });
                }
            }
        }
        Ok(())
    }

    fn update_watermark(&mut self) {
        let occupancy = self.len();
        if occupancy > self.telemetry.peak_occupancy {
            self.telemetry.peak_occupancy = occupancy;
        }
        let prev = self.watermark_level;
        let next = if occupancy >= self.config.capacity {
            WatermarkLevel::Saturated
        } else if occupancy >= self.config.watermark.high_watermark {
            WatermarkLevel::HighPressure
        } else if occupancy < self.config.watermark.low_watermark {
            WatermarkLevel::Normal
        } else if matches!(
            prev,
            WatermarkLevel::HighPressure | WatermarkLevel::Saturated
        ) {
            WatermarkLevel::HighPressure
        } else {
            WatermarkLevel::Elevated
        };

        if matches!(
            next,
            WatermarkLevel::HighPressure | WatermarkLevel::Saturated
        ) && !matches!(
            prev,
            WatermarkLevel::HighPressure | WatermarkLevel::Saturated
        ) {
            self.telemetry.high_watermark_entries =
                self.telemetry.high_watermark_entries.saturating_add(1);
        }
        self.watermark_level = next;
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SnapshotSlotState {
    Empty,
    Published,
    Consumed,
    Superseded,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParameterRuntimeState {
    pub param_id: ParameterId,
    pub current_value: f64,
    pub target_value: f64,
    pub remaining_smooth_frames: u32,
    pub last_sequence: u64,
    pub last_applied_frame: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RealtimeSnapshot {
    pub snapshot_seq: u64,
    pub epoch: u64,
    pub audio_frame: u64,
    pub watermark: WatermarkLevel,
    pub fill_ratio_bps: u32,
    pub overflow_count: u64,
    pub parameters: BTreeMap<ParameterId, ParameterRuntimeState>,
    pub checksum: u64,
}

impl RealtimeSnapshot {
    pub fn compute_checksum(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv1a_u64(hash, self.snapshot_seq);
        hash = fnv1a_u64(hash, self.epoch);
        hash = fnv1a_u64(hash, self.audio_frame);
        hash = fnv1a_u64(hash, self.watermark.code() as u64);
        hash = fnv1a_u64(hash, self.fill_ratio_bps as u64);
        hash = fnv1a_u64(hash, self.overflow_count);
        for (param_id, state) in &self.parameters {
            hash = fnv1a_u64(hash, param_id.composite_key());
            hash = fnv1a_u64(hash, state.current_value.to_bits());
            hash = fnv1a_u64(hash, state.target_value.to_bits());
            hash = fnv1a_u64(hash, state.remaining_smooth_frames as u64);
            hash = fnv1a_u64(hash, state.last_sequence);
            hash = fnv1a_u64(hash, state.last_applied_frame);
        }
        hash
    }

    pub fn verify_checksum(&self) -> Result<(), RingSpecError> {
        let actual = self.compute_checksum();
        if actual != self.checksum {
            return Err(RingSpecError::SnapshotChecksumMismatch {
                snapshot_seq: self.snapshot_seq,
                expected: self.checksum,
                actual,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SnapshotQueueConfig {
    pub slot_count: usize,
    pub cache_line_bytes: usize,
    pub memory_order_policy: MemoryOrderPolicy,
}

impl SnapshotQueueConfig {
    pub fn standard(slot_count: usize) -> Self {
        Self {
            slot_count,
            cache_line_bytes: DEFAULT_CACHE_LINE_BYTES,
            memory_order_policy: MemoryOrderPolicy::spsc_standard(),
        }
    }

    pub fn validate(&self) -> Result<CacheLinePaddingSpec, RingSpecError> {
        if !(MIN_SNAPSHOT_SLOTS..=MAX_SNAPSHOT_SLOTS).contains(&self.slot_count)
            || !self.slot_count.is_power_of_two()
        {
            return Err(RingSpecError::InvalidSnapshotSlotCount {
                slots: self.slot_count,
            });
        }
        self.memory_order_policy.validate()?;
        CacheLinePaddingSpec::compute(self.cache_line_bytes, self.slot_count)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SnapshotPublishOutcome {
    pub slot_index: usize,
    pub snapshot_seq: u64,
    pub superseded_previous: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub struct SnapshotTelemetry {
    pub published_total: u64,
    pub consumed_total: u64,
    pub superseded_count: u64,
    pub stale_epoch_rejected: u64,
    pub cursor_wrap_count: u64,
}

#[derive(Clone, Debug)]
struct SnapshotSlot {
    state: SnapshotSlotState,
    payload: Option<RealtimeSnapshot>,
}

#[derive(Clone, Debug)]
pub struct RealtimeSnapshotQueue {
    config: SnapshotQueueConfig,
    cache_layout: CacheLinePaddingSpec,
    slots: Vec<SnapshotSlot>,
    index_mask: u64,
    write_cursor: u64,
    read_cursor: u64,
    active_epoch: u64,
    next_snapshot_seq: u64,
    telemetry: SnapshotTelemetry,
    ordering_audit: OrderingAuditSummary,
}

impl RealtimeSnapshotQueue {
    pub fn new(config: SnapshotQueueConfig) -> Result<Self, RingSpecError> {
        Self::with_initial_cursors(config, 0)
    }

    pub fn with_initial_cursors(
        config: SnapshotQueueConfig,
        initial_cursor: u64,
    ) -> Result<Self, RingSpecError> {
        let cache_layout = config.validate()?;
        let slots = (0..config.slot_count)
            .map(|_| SnapshotSlot {
                state: SnapshotSlotState::Empty,
                payload: None,
            })
            .collect();
        let index_mask = (config.slot_count as u64) - 1;
        Ok(Self {
            config,
            cache_layout,
            slots,
            index_mask,
            write_cursor: initial_cursor,
            read_cursor: initial_cursor,
            active_epoch: 1,
            next_snapshot_seq: 1,
            telemetry: SnapshotTelemetry::default(),
            ordering_audit: OrderingAuditSummary::new(),
        })
    }

    pub fn active_epoch(&self) -> u64 {
        self.active_epoch
    }

    pub fn advance_epoch(&mut self) -> u64 {
        self.active_epoch = self.active_epoch.saturating_add(1);
        self.active_epoch
    }

    pub fn pending_count(&self) -> usize {
        self.write_cursor.wrapping_sub(self.read_cursor) as usize
    }

    pub fn telemetry(&self) -> SnapshotTelemetry {
        self.telemetry
    }

    pub fn cache_layout(&self) -> CacheLinePaddingSpec {
        self.cache_layout
    }

    pub fn ordering_summary(&self) -> OrderingAuditSummary {
        self.ordering_audit
    }

    pub fn slot_state(&self, slot_index: usize) -> Option<SnapshotSlotState> {
        self.slots.get(slot_index).map(|s| s.state)
    }

    pub fn publish_snapshot(
        &mut self,
        epoch: u64,
        audio_frame: u64,
        watermark: WatermarkLevel,
        fill_ratio_bps: u32,
        overflow_count: u64,
        parameters: BTreeMap<ParameterId, ParameterRuntimeState>,
    ) -> Result<SnapshotPublishOutcome, RingSpecError> {
        if epoch != self.active_epoch {
            self.telemetry.stale_epoch_rejected =
                self.telemetry.stale_epoch_rejected.saturating_add(1);
            return Err(RingSpecError::EpochMismatch {
                expected_epoch: self.active_epoch,
                actual_epoch: epoch,
            });
        }

        let mut superseded_previous = false;
        if self.pending_count() >= self.config.slot_count {
            let old_idx = (self.read_cursor & self.index_mask) as usize;
            self.slots[old_idx].state = SnapshotSlotState::Superseded;
            self.slots[old_idx].payload = None;
            self.advance_read_cursor();
            self.telemetry.superseded_count = self.telemetry.superseded_count.saturating_add(1);
            superseded_previous = true;
        }

        let snapshot_seq = self.next_snapshot_seq;
        self.next_snapshot_seq = self.next_snapshot_seq.saturating_add(1);
        let mut snapshot = RealtimeSnapshot {
            snapshot_seq,
            epoch,
            audio_frame,
            watermark,
            fill_ratio_bps,
            overflow_count,
            parameters,
            checksum: 0,
        };
        snapshot.checksum = snapshot.compute_checksum();

        let slot_index = (self.write_cursor & self.index_mask) as usize;
        self.slots[slot_index].payload = Some(snapshot);
        self.slots[slot_index].state = SnapshotSlotState::Published;
        self.advance_write_cursor();
        self.telemetry.published_total = self.telemetry.published_total.saturating_add(1);
        self.ordering_audit.record(
            OrderingOperationKind::SnapshotPublish,
            self.config.memory_order_policy.producer_store_write,
        );

        Ok(SnapshotPublishOutcome {
            slot_index,
            snapshot_seq,
            superseded_previous,
        })
    }

    pub fn consume_latest_snapshot(&mut self) -> Result<Option<RealtimeSnapshot>, RingSpecError> {
        if self.pending_count() == 0 {
            return Ok(None);
        }
        let mut latest: Option<RealtimeSnapshot> = None;
        while self.pending_count() > 0 {
            let idx = (self.read_cursor & self.index_mask) as usize;
            let item = self.slots[idx].payload.take();
            let is_last = self.pending_count() == 1;
            self.slots[idx].state = if is_last {
                SnapshotSlotState::Consumed
            } else {
                SnapshotSlotState::Superseded
            };
            self.advance_read_cursor();
            if let Some(snap) = item {
                if snap.epoch != self.active_epoch {
                    self.telemetry.stale_epoch_rejected =
                        self.telemetry.stale_epoch_rejected.saturating_add(1);
                    continue;
                }
                if !is_last {
                    self.telemetry.superseded_count =
                        self.telemetry.superseded_count.saturating_add(1);
                }
                latest = Some(snap);
            }
        }
        self.ordering_audit.record(
            OrderingOperationKind::SnapshotConsume,
            self.config.memory_order_policy.consumer_load_write,
        );
        if let Some(ref snap) = latest {
            snap.verify_checksum()?;
            self.telemetry.consumed_total = self.telemetry.consumed_total.saturating_add(1);
        }
        Ok(latest)
    }

    pub fn drain_snapshots(
        &mut self,
        max_items: usize,
    ) -> Result<Vec<RealtimeSnapshot>, RingSpecError> {
        if max_items == 0 {
            return Err(RingSpecError::InvalidDrainLimit { limit: max_items });
        }
        let mut out = Vec::new();
        while out.len() < max_items && self.pending_count() > 0 {
            let idx = (self.read_cursor & self.index_mask) as usize;
            let item = self.slots[idx].payload.take();
            self.slots[idx].state = SnapshotSlotState::Consumed;
            self.advance_read_cursor();
            if let Some(snap) = item {
                if snap.epoch != self.active_epoch {
                    self.telemetry.stale_epoch_rejected =
                        self.telemetry.stale_epoch_rejected.saturating_add(1);
                    continue;
                }
                snap.verify_checksum()?;
                self.telemetry.consumed_total = self.telemetry.consumed_total.saturating_add(1);
                out.push(snap);
            }
        }
        if !out.is_empty() {
            self.ordering_audit.record(
                OrderingOperationKind::SnapshotConsume,
                self.config.memory_order_policy.consumer_load_write,
            );
        }
        Ok(out)
    }

    fn advance_write_cursor(&mut self) {
        let next = self.write_cursor.wrapping_add(1);
        if next == 0 && self.write_cursor == u64::MAX {
            self.telemetry.cursor_wrap_count = self.telemetry.cursor_wrap_count.saturating_add(1);
        }
        self.write_cursor = next;
    }

    fn advance_read_cursor(&mut self) {
        let next = self.read_cursor.wrapping_add(1);
        if next == 0 && self.read_cursor == u64::MAX {
            self.telemetry.cursor_wrap_count = self.telemetry.cursor_wrap_count.saturating_add(1);
        }
        self.read_cursor = next;
    }
}

#[derive(Clone, Debug)]
pub struct RealtimeParameterBridge {
    ring: SpscParameterRing,
    snapshots: RealtimeSnapshotQueue,
    runtime_states: BTreeMap<ParameterId, ParameterRuntimeState>,
}

impl RealtimeParameterBridge {
    pub fn new(
        ring_config: SpscRingConfig,
        snapshot_config: SnapshotQueueConfig,
        registry: ParameterRegistry,
    ) -> Result<Self, RingSpecError> {
        let mut runtime_states = BTreeMap::new();
        for param_id in registry.registered_ids() {
            if let Some(desc) = registry.get(param_id) {
                runtime_states.insert(
                    param_id,
                    ParameterRuntimeState {
                        param_id,
                        current_value: desc.default_value,
                        target_value: desc.default_value,
                        remaining_smooth_frames: 0,
                        last_sequence: 0,
                        last_applied_frame: 0,
                    },
                );
            }
        }
        let ring = SpscParameterRing::new(ring_config, registry)?;
        let snapshots = RealtimeSnapshotQueue::new(snapshot_config)?;
        Ok(Self {
            ring,
            snapshots,
            runtime_states,
        })
    }

    pub fn ring(&self) -> &SpscParameterRing {
        &self.ring
    }

    pub fn ring_mut(&mut self) -> &mut SpscParameterRing {
        &mut self.ring
    }

    pub fn snapshots(&self) -> &RealtimeSnapshotQueue {
        &self.snapshots
    }

    pub fn snapshots_mut(&mut self) -> &mut RealtimeSnapshotQueue {
        &mut self.snapshots
    }

    pub fn advance_epoch(&mut self) -> u64 {
        let ring_epoch = self.ring.advance_epoch();
        let snap_epoch = self.snapshots.advance_epoch();
        ring_epoch.max(snap_epoch)
    }

    pub fn process_audio_block(
        &mut self,
        block_start_frame: u64,
        block_frames: u32,
        max_drain: usize,
    ) -> Result<SnapshotPublishOutcome, RingSpecError> {
        let block_end_frame = block_start_frame.saturating_add(block_frames as u64);
        let drained = self.ring.drain_up_to_frame(block_end_frame, max_drain)?;
        for event in drained.events {
            let entry =
                self.runtime_states
                    .entry(event.param_id)
                    .or_insert(ParameterRuntimeState {
                        param_id: event.param_id,
                        current_value: event.target_value,
                        target_value: event.target_value,
                        remaining_smooth_frames: 0,
                        last_sequence: 0,
                        last_applied_frame: 0,
                    });
            let total_smooth = event.timestamp.smooth_frames;
            if total_smooth == 0 || matches!(event.smoothing, SmoothingCurve::StepImmediate) {
                entry.current_value = event.target_value;
                entry.target_value = event.target_value;
                entry.remaining_smooth_frames = 0;
            } else {
                let elapsed = block_end_frame.saturating_sub(event.timestamp.quantized_frame());
                let ratio = (elapsed as f64 / total_smooth as f64).clamp(0.0, 1.0);
                let shaped = event.smoothing.evaluate_ratio(ratio);
                entry.current_value =
                    entry.current_value + (event.target_value - entry.current_value) * shaped;
                entry.target_value = event.target_value;
                entry.remaining_smooth_frames =
                    total_smooth.saturating_sub(elapsed.min(u32::MAX as u64) as u32);
            }
            entry.last_sequence = event.sequence;
            entry.last_applied_frame = event.timestamp.quantized_frame();
        }

        let telemetry = self.ring.telemetry();
        let overflow_total = telemetry
            .rejected_full_count
            .saturating_add(telemetry.dropped_oldest_count);
        self.snapshots.publish_snapshot(
            self.ring.active_epoch(),
            block_end_frame,
            self.ring.watermark_level(),
            self.ring.fill_ratio_bps(),
            overflow_total,
            self.runtime_states.clone(),
        )
    }
}

fn fnv1a_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
