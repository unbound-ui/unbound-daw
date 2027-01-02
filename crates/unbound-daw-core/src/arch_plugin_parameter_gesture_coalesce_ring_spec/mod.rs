use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_RING_CAPACITY: usize = 256;
const MIN_RING_CAPACITY: usize = 1;
const MAX_RING_CAPACITY: usize = 65536;
const DEFAULT_MAX_ACTIVE_GESTURES: usize = 64;
const DEFAULT_MAX_TRACKED_PARAMETERS: usize = 1024;
const DEFAULT_DEBOUNCE_WINDOW_US: u64 = 4000;
const DEFAULT_MIN_VALUE_DELTA: f64 = 0.0005;
const DEFAULT_MAX_COALESCED_AGE_US: u64 = 16000;
const DEFAULT_GESTURE_TIMEOUT_US: u64 = 2_000_000;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct PluginInstanceId(pub u64);

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ParameterId(pub u32);

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ParameterKey {
    pub plugin_id: PluginInstanceId,
    pub parameter_id: ParameterId,
}

impl ParameterKey {
    pub fn new(plugin_id: u64, parameter_id: u32) -> Self {
        Self {
            plugin_id: PluginInstanceId(plugin_id),
            parameter_id: ParameterId(parameter_id),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct GestureId(pub u64);

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct EventSequence(pub u64);

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum GestureSource {
    MouseDrag,
    Touch,
    MidiController,
    AutomationRead,
    ControlSurface,
    Script,
    PresetRecall,
    KeyboardStep,
}

impl GestureSource {
    fn tag(self) -> u8 {
        match self {
            Self::MouseDrag => 1,
            Self::Touch => 2,
            Self::MidiController => 3,
            Self::AutomationRead => 4,
            Self::ControlSurface => 5,
            Self::Script => 6,
            Self::PresetRecall => 7,
            Self::KeyboardStep => 8,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum GesturePhase {
    Begin,
    Change,
    End,
    Cancel,
}

impl GesturePhase {
    pub fn is_boundary(self) -> bool {
        matches!(self, Self::Begin | Self::End | Self::Cancel)
    }

    fn tag(self) -> u8 {
        match self {
            Self::Begin => 1,
            Self::Change => 2,
            Self::End => 3,
            Self::Cancel => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum EventPriority {
    Low,
    Normal,
    High,
    Critical,
}

impl EventPriority {
    fn tag(self) -> u8 {
        match self {
            Self::Low => 1,
            Self::Normal => 2,
            Self::High => 3,
            Self::Critical => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RingOverflowPolicy {
    DropOldestCoalescable,
    CoalesceInPlace,
    RejectNew,
    FlushOldestToMakeRoom,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DebounceMode {
    None,
    LeadingEdge,
    TrailingEdge,
    LeadingAndTrailing,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DebounceSuppressReason {
    WithinDeadband,
    WithinWindowTrailingPending,
    DuplicateBoundary,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GestureLifecycleState {
    Active,
    Ending,
    Cancelled,
    TimedOut,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FlushReason {
    PeriodicDrain,
    DebounceWindowExpired,
    MaxAgeReached,
    GestureEnded,
    GestureCancelled,
    GestureTimedOut,
    SourceSwitched,
    ForcedFlush,
    OverflowRelief,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParameterEvent {
    pub sequence: EventSequence,
    pub key: ParameterKey,
    pub gesture_id: Option<GestureId>,
    pub phase: GesturePhase,
    pub source: GestureSource,
    pub normalized_value: f64,
    pub timestamp_us: u64,
    pub sample_offset: u32,
    pub block_index: u64,
    pub priority: EventPriority,
}

impl ParameterEvent {
    pub fn validate(&self) -> Result<(), GestureRingError> {
        if !self.normalized_value.is_finite() {
            return Err(GestureRingError::NonFiniteValue {
                value: self.normalized_value,
            });
        }
        if !(0.0..=1.0).contains(&self.normalized_value) {
            return Err(GestureRingError::ValueOutOfRange {
                value: self.normalized_value,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CoalescePolicy {
    pub debounce_window_us: u64,
    pub debounce_mode: DebounceMode,
    pub min_value_delta: f64,
    pub preserve_gesture_boundaries: bool,
    pub preserve_direction_reversal: bool,
    pub max_coalesced_age_us: u64,
    pub flush_on_source_switch: bool,
    pub overflow_policy: RingOverflowPolicy,
}

impl CoalescePolicy {
    pub fn validate(&self) -> Result<(), GestureRingError> {
        if !self.min_value_delta.is_finite() || self.min_value_delta < 0.0 {
            return Err(GestureRingError::InvalidConfig {
                detail: String::from("最小变化阈值必须为非负有限浮点数"),
            });
        }
        if self.min_value_delta > 1.0 {
            return Err(GestureRingError::InvalidConfig {
                detail: String::from("最小变化阈值不得超过 1.0"),
            });
        }
        if self.max_coalesced_age_us > 0 && self.max_coalesced_age_us < self.debounce_window_us {
            return Err(GestureRingError::InvalidConfig {
                detail: String::from("最大合并滞留时长不得小于防抖窗口时长"),
            });
        }
        Ok(())
    }
}

impl Default for CoalescePolicy {
    fn default() -> Self {
        Self {
            debounce_window_us: DEFAULT_DEBOUNCE_WINDOW_US,
            debounce_mode: DebounceMode::LeadingAndTrailing,
            min_value_delta: DEFAULT_MIN_VALUE_DELTA,
            preserve_gesture_boundaries: true,
            preserve_direction_reversal: true,
            max_coalesced_age_us: DEFAULT_MAX_COALESCED_AGE_US,
            flush_on_source_switch: true,
            overflow_policy: RingOverflowPolicy::DropOldestCoalescable,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RingQueueConfig {
    pub capacity: usize,
    pub max_active_gestures: usize,
    pub max_tracked_parameters: usize,
    pub gesture_timeout_us: u64,
    pub policy: CoalescePolicy,
}

impl RingQueueConfig {
    pub fn realtime_default() -> Self {
        Self {
            capacity: DEFAULT_RING_CAPACITY,
            max_active_gestures: DEFAULT_MAX_ACTIVE_GESTURES,
            max_tracked_parameters: DEFAULT_MAX_TRACKED_PARAMETERS,
            gesture_timeout_us: DEFAULT_GESTURE_TIMEOUT_US,
            policy: CoalescePolicy::default(),
        }
    }

    pub fn high_precision() -> Self {
        Self {
            capacity: 1024,
            max_active_gestures: 128,
            max_tracked_parameters: 4096,
            gesture_timeout_us: 5_000_000,
            policy: CoalescePolicy {
                debounce_window_us: 1000,
                debounce_mode: DebounceMode::LeadingAndTrailing,
                min_value_delta: 0.00005,
                preserve_gesture_boundaries: true,
                preserve_direction_reversal: true,
                max_coalesced_age_us: 8000,
                flush_on_source_switch: true,
                overflow_policy: RingOverflowPolicy::CoalesceInPlace,
            },
        }
    }

    pub fn low_latency_surface() -> Self {
        Self {
            capacity: 512,
            max_active_gestures: 32,
            max_tracked_parameters: 1024,
            gesture_timeout_us: 1_500_000,
            policy: CoalescePolicy {
                debounce_window_us: 2000,
                debounce_mode: DebounceMode::LeadingEdge,
                min_value_delta: 0.001,
                preserve_gesture_boundaries: true,
                preserve_direction_reversal: false,
                max_coalesced_age_us: 10000,
                flush_on_source_switch: true,
                overflow_policy: RingOverflowPolicy::FlushOldestToMakeRoom,
            },
        }
    }

    pub fn validate(&self) -> Result<(), GestureRingError> {
        if !(MIN_RING_CAPACITY..=MAX_RING_CAPACITY).contains(&self.capacity) {
            return Err(GestureRingError::InvalidCapacity {
                capacity: self.capacity,
            });
        }
        if self.max_active_gestures == 0 {
            return Err(GestureRingError::InvalidConfig {
                detail: String::from("最大并发活跃手势数必须大于 0"),
            });
        }
        if self.max_tracked_parameters == 0 {
            return Err(GestureRingError::InvalidConfig {
                detail: String::from("最大跟踪参数数量必须大于 0"),
            });
        }
        if self.gesture_timeout_us == 0 {
            return Err(GestureRingError::InvalidConfig {
                detail: String::from("手势超时时间必须大于 0"),
            });
        }
        self.policy.validate()
    }
}

impl Default for RingQueueConfig {
    fn default() -> Self {
        Self::realtime_default()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum GestureRingError {
    InvalidCapacity {
        capacity: usize,
    },
    InvalidConfig {
        detail: String,
    },
    NonFiniteValue {
        value: f64,
    },
    ValueOutOfRange {
        value: f64,
    },
    TimestampRegression {
        previous_us: u64,
        current_us: u64,
    },
    QueueFull {
        capacity: usize,
    },
    GestureNotFound {
        gesture_id: GestureId,
    },
    GestureAlreadyActive {
        key: ParameterKey,
        gesture_id: GestureId,
    },
    GestureMismatch {
        expected: GestureId,
        actual: GestureId,
    },
    MaxActiveGesturesExceeded {
        limit: usize,
    },
    MaxTrackedParametersExceeded {
        limit: usize,
    },
    InvariantViolation {
        detail: String,
    },
}

impl fmt::Display for GestureRingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCapacity { capacity } => {
                write!(
                    f,
                    "环形队列容量非法: {capacity}，允许范围为 {MIN_RING_CAPACITY}..={MAX_RING_CAPACITY}"
                )
            }
            Self::InvalidConfig { detail } => write!(f, "队列配置无效: {detail}"),
            Self::NonFiniteValue { value } => {
                write!(f, "参数归一化值非有限浮点数: {value}")
            }
            Self::ValueOutOfRange { value } => {
                write!(f, "参数归一化值超出范围 [0.0, 1.0]: {value}")
            }
            Self::TimestampRegression {
                previous_us,
                current_us,
            } => {
                write!(
                    f,
                    "事件时间戳回退: 上一时间戳 {previous_us}us，当前时间戳 {current_us}us"
                )
            }
            Self::QueueFull { capacity } => {
                write!(f, "环形队列已满（容量 {capacity}），无法继续写入新事件")
            }
            Self::GestureNotFound { gesture_id } => {
                write!(f, "未找到活跃手势: {}", gesture_id.0)
            }
            Self::GestureAlreadyActive { key, gesture_id } => {
                write!(
                    f,
                    "插件 {} 参数 {} 已存在活跃手势 {}",
                    key.plugin_id.0, key.parameter_id.0, gesture_id.0
                )
            }
            Self::GestureMismatch { expected, actual } => {
                write!(f, "手势标识不匹配: 预期 {}，实际 {}", expected.0, actual.0)
            }
            Self::MaxActiveGesturesExceeded { limit } => {
                write!(f, "并发活跃手势数量已达上限: {limit}")
            }
            Self::MaxTrackedParametersExceeded { limit } => {
                write!(f, "跟踪参数数量已达上限: {limit}")
            }
            Self::InvariantViolation { detail } => {
                write!(f, "环形队列内部不变量校验失败: {detail}")
            }
        }
    }
}

impl Error for GestureRingError {}

#[derive(Clone, Debug, PartialEq)]
pub struct RingSlot {
    pub event: ParameterEvent,
    pub coalesced_count: u64,
    pub first_timestamp_us: u64,
    pub last_timestamp_us: u64,
    pub min_value: f64,
    pub max_value: f64,
    pub direction: i8,
    pub pinned_boundary: bool,
    pub pending_debounce: bool,
}

impl RingSlot {
    fn from_event(event: ParameterEvent, direction: i8, pinned_boundary: bool) -> Self {
        let value = event.normalized_value;
        let ts = event.timestamp_us;
        Self {
            event,
            coalesced_count: 1,
            first_timestamp_us: ts,
            last_timestamp_us: ts,
            min_value: value,
            max_value: value,
            direction,
            pinned_boundary,
            pending_debounce: false,
        }
    }

    fn coalesce_from(&mut self, incoming: &ParameterEvent, next_direction: i8) {
        self.event.sequence = incoming.sequence;
        self.event.normalized_value = incoming.normalized_value;
        self.event.timestamp_us = incoming.timestamp_us;
        self.event.sample_offset = incoming.sample_offset;
        self.event.block_index = incoming.block_index;
        self.event.source = incoming.source;
        if incoming.priority > self.event.priority {
            self.event.priority = incoming.priority;
        }
        if incoming.gesture_id.is_some() {
            self.event.gesture_id = incoming.gesture_id;
        }
        self.coalesced_count = self.coalesced_count.saturating_add(1);
        self.last_timestamp_us = incoming.timestamp_us;
        if incoming.normalized_value < self.min_value {
            self.min_value = incoming.normalized_value;
        }
        if incoming.normalized_value > self.max_value {
            self.max_value = incoming.normalized_value;
        }
        if next_direction != 0 {
            self.direction = next_direction;
        }
    }

    fn to_flushed(&self, reason: FlushReason) -> FlushedEvent {
        FlushedEvent {
            event: self.event.clone(),
            coalesced_count: self.coalesced_count,
            first_timestamp_us: self.first_timestamp_us,
            last_timestamp_us: self.last_timestamp_us,
            min_value: self.min_value,
            max_value: self.max_value,
            preserved_boundary: self.pinned_boundary,
            flush_reason: reason,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FlushedEvent {
    pub event: ParameterEvent,
    pub coalesced_count: u64,
    pub first_timestamp_us: u64,
    pub last_timestamp_us: u64,
    pub min_value: f64,
    pub max_value: f64,
    pub preserved_boundary: bool,
    pub flush_reason: FlushReason,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DrainBatch {
    pub events: Vec<FlushedEvent>,
    pub remaining_in_ring: usize,
    pub remaining_trailing: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ActiveGestureState {
    pub gesture_id: GestureId,
    pub key: ParameterKey,
    pub source: GestureSource,
    pub start_timestamp_us: u64,
    pub last_timestamp_us: u64,
    pub initial_value: f64,
    pub last_emitted_value: f64,
    pub latest_value: f64,
    pub change_count: u64,
    pub coalesced_count: u64,
    pub direction: i8,
    pub state_kind: GestureLifecycleState,
}

#[derive(Clone, Debug, PartialEq)]
struct ParameterDebounceState {
    last_emitted_value: Option<f64>,
    last_emitted_ts_us: Option<u64>,
    last_direction: i8,
    last_source: Option<GestureSource>,
    pending_trailing: Option<RingSlot>,
    suppressed_count: u64,
}

impl ParameterDebounceState {
    fn new() -> Self {
        Self {
            last_emitted_value: None,
            last_emitted_ts_us: None,
            last_direction: 0,
            last_source: None,
            pending_trailing: None,
            suppressed_count: 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum EnqueueOutcome {
    Enqueued {
        slot_index: usize,
        sequence: EventSequence,
    },
    CoalescedIntoSlot {
        slot_index: usize,
        coalesced_count: u64,
    },
    SuppressedByDebounce {
        reason: DebounceSuppressReason,
    },
    DroppedOldestAndEnqueued {
        dropped_sequence: EventSequence,
        slot_index: usize,
    },
    FlushedOldestAndEnqueued {
        flushed_event: FlushedEvent,
        slot_index: usize,
    },
    RejectedOverflow,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RingQueueStats {
    pub total_enqueued: u64,
    pub total_coalesced: u64,
    pub total_suppressed_deadband: u64,
    pub total_suppressed_debounce: u64,
    pub total_dropped_overflow: u64,
    pub total_flushed_overflow: u64,
    pub total_rejected_overflow: u64,
    pub total_flushed: u64,
    pub total_boundaries_preserved: u64,
    pub total_reversals_preserved: u64,
    pub total_timeouts: u64,
    pub peak_occupancy: usize,
    pub current_occupancy: usize,
    pub active_gesture_count: usize,
    pub pending_trailing_count: usize,
    pub high_watermark_ratio: f64,
    pub coalesce_ratio: f64,
    pub last_timestamp_us: u64,
}

#[derive(Clone, Debug)]
pub struct ParameterGestureCoalesceRing {
    config: RingQueueConfig,
    slots: Vec<Option<RingSlot>>,
    head: usize,
    tail: usize,
    len: usize,
    coalescable_index: BTreeMap<ParameterKey, usize>,
    active_gestures: BTreeMap<ParameterKey, ActiveGestureState>,
    gesture_to_key: BTreeMap<GestureId, ParameterKey>,
    debounce_states: BTreeMap<ParameterKey, ParameterDebounceState>,
    dirty_parameters: BTreeSet<ParameterKey>,
    last_timestamp_us: u64,
    has_timestamp: bool,
    total_enqueued: u64,
    total_coalesced: u64,
    total_suppressed_deadband: u64,
    total_suppressed_debounce: u64,
    total_dropped_overflow: u64,
    total_flushed_overflow: u64,
    total_rejected_overflow: u64,
    total_flushed: u64,
    total_boundaries_preserved: u64,
    total_reversals_preserved: u64,
    total_timeouts: u64,
    peak_occupancy: usize,
}

impl ParameterGestureCoalesceRing {
    pub fn new(config: RingQueueConfig) -> Result<Self, GestureRingError> {
        config.validate()?;
        let cap = config.capacity;
        Ok(Self {
            config,
            slots: vec![None; cap],
            head: 0,
            tail: 0,
            len: 0,
            coalescable_index: BTreeMap::new(),
            active_gestures: BTreeMap::new(),
            gesture_to_key: BTreeMap::new(),
            debounce_states: BTreeMap::new(),
            dirty_parameters: BTreeSet::new(),
            last_timestamp_us: 0,
            has_timestamp: false,
            total_enqueued: 0,
            total_coalesced: 0,
            total_suppressed_deadband: 0,
            total_suppressed_debounce: 0,
            total_dropped_overflow: 0,
            total_flushed_overflow: 0,
            total_rejected_overflow: 0,
            total_flushed: 0,
            total_boundaries_preserved: 0,
            total_reversals_preserved: 0,
            total_timeouts: 0,
            peak_occupancy: 0,
        })
    }

    pub fn config(&self) -> &RingQueueConfig {
        &self.config
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn capacity(&self) -> usize {
        self.config.capacity
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn is_full(&self) -> bool {
        self.len == self.config.capacity
    }

    pub fn active_gesture_count(&self) -> usize {
        self.active_gestures.len()
    }

    pub fn active_gesture(&self, key: ParameterKey) -> Option<&ActiveGestureState> {
        self.active_gestures.get(&key)
    }

    pub fn active_gesture_by_id(&self, gesture_id: GestureId) -> Option<&ActiveGestureState> {
        let key = self.gesture_to_key.get(&gesture_id)?;
        self.active_gestures.get(key)
    }

    pub fn peek_oldest(&self) -> Option<&RingSlot> {
        if self.len == 0 {
            return None;
        }
        self.slots.get(self.head).and_then(|opt| opt.as_ref())
    }

    pub fn pending_trailing_count(&self) -> usize {
        self.debounce_states
            .values()
            .filter(|st| st.pending_trailing.is_some())
            .count()
    }

    pub fn stats(&self) -> RingQueueStats {
        let cap = self.config.capacity as f64;
        let high_watermark_ratio = if cap > 0.0 {
            (self.peak_occupancy as f64) / cap
        } else {
            0.0
        };
        let total_accepted = self.total_enqueued.saturating_add(self.total_coalesced);
        let coalesce_ratio = if total_accepted > 0 {
            (self.total_coalesced as f64) / (total_accepted as f64)
        } else {
            0.0
        };
        RingQueueStats {
            total_enqueued: self.total_enqueued,
            total_coalesced: self.total_coalesced,
            total_suppressed_deadband: self.total_suppressed_deadband,
            total_suppressed_debounce: self.total_suppressed_debounce,
            total_dropped_overflow: self.total_dropped_overflow,
            total_flushed_overflow: self.total_flushed_overflow,
            total_rejected_overflow: self.total_rejected_overflow,
            total_flushed: self.total_flushed,
            total_boundaries_preserved: self.total_boundaries_preserved,
            total_reversals_preserved: self.total_reversals_preserved,
            total_timeouts: self.total_timeouts,
            peak_occupancy: self.peak_occupancy,
            current_occupancy: self.len,
            active_gesture_count: self.active_gestures.len(),
            pending_trailing_count: self.pending_trailing_count(),
            high_watermark_ratio,
            coalesce_ratio,
            last_timestamp_us: self.last_timestamp_us,
        }
    }

    pub fn push_event(
        &mut self,
        event: ParameterEvent,
    ) -> Result<EnqueueOutcome, GestureRingError> {
        event.validate()?;
        if self.has_timestamp && event.timestamp_us < self.last_timestamp_us {
            return Err(GestureRingError::TimestampRegression {
                previous_us: self.last_timestamp_us,
                current_us: event.timestamp_us,
            });
        }
        if !self.debounce_states.contains_key(&event.key)
            && self.debounce_states.len() >= self.config.max_tracked_parameters
        {
            return Err(GestureRingError::MaxTrackedParametersExceeded {
                limit: self.config.max_tracked_parameters,
            });
        }

        let phase = event.phase;
        let key = event.key;
        self.validate_gesture_transition(&event)?;

        self.has_timestamp = true;
        self.last_timestamp_us = event.timestamp_us;

        let debounce = self
            .debounce_states
            .entry(key)
            .or_insert_with(ParameterDebounceState::new);

        let source_switched = self.config.policy.flush_on_source_switch
            && matches!(debounce.last_source, Some(prev) if prev != event.source);
        if source_switched && let Some(pending) = debounce.pending_trailing.take() {
            let _ = self.enqueue_slot_internal(pending, false);
            self.dirty_parameters.insert(key);
        }

        if phase.is_boundary() {
            return self.push_boundary_event(event);
        }

        self.push_change_event(event, source_switched)
    }

    pub fn begin_gesture(
        &mut self,
        sequence: EventSequence,
        key: ParameterKey,
        gesture_id: GestureId,
        source: GestureSource,
        value: f64,
        timestamp_us: u64,
    ) -> Result<EnqueueOutcome, GestureRingError> {
        let event = ParameterEvent {
            sequence,
            key,
            gesture_id: Some(gesture_id),
            phase: GesturePhase::Begin,
            source,
            normalized_value: value,
            timestamp_us,
            sample_offset: 0,
            block_index: 0,
            priority: EventPriority::High,
        };
        self.push_event(event)
    }

    pub fn update_gesture(
        &mut self,
        sequence: EventSequence,
        key: ParameterKey,
        gesture_id: GestureId,
        source: GestureSource,
        value: f64,
        timestamp_us: u64,
    ) -> Result<EnqueueOutcome, GestureRingError> {
        let event = ParameterEvent {
            sequence,
            key,
            gesture_id: Some(gesture_id),
            phase: GesturePhase::Change,
            source,
            normalized_value: value,
            timestamp_us,
            sample_offset: 0,
            block_index: 0,
            priority: EventPriority::Normal,
        };
        self.push_event(event)
    }

    pub fn end_gesture(
        &mut self,
        sequence: EventSequence,
        key: ParameterKey,
        gesture_id: GestureId,
        source: GestureSource,
        value: f64,
        timestamp_us: u64,
    ) -> Result<EnqueueOutcome, GestureRingError> {
        let event = ParameterEvent {
            sequence,
            key,
            gesture_id: Some(gesture_id),
            phase: GesturePhase::End,
            source,
            normalized_value: value,
            timestamp_us,
            sample_offset: 0,
            block_index: 0,
            priority: EventPriority::High,
        };
        self.push_event(event)
    }

    pub fn cancel_gesture(
        &mut self,
        sequence: EventSequence,
        key: ParameterKey,
        gesture_id: GestureId,
        source: GestureSource,
        value: f64,
        timestamp_us: u64,
    ) -> Result<EnqueueOutcome, GestureRingError> {
        let event = ParameterEvent {
            sequence,
            key,
            gesture_id: Some(gesture_id),
            phase: GesturePhase::Cancel,
            source,
            normalized_value: value,
            timestamp_us,
            sample_offset: 0,
            block_index: 0,
            priority: EventPriority::Critical,
        };
        self.push_event(event)
    }

    pub fn sweep_timeouts(&mut self, now_us: u64) -> Vec<FlushedEvent> {
        let timeout_us = self.config.gesture_timeout_us;
        let mut timed_out_keys = Vec::new();
        for (key, st) in &self.active_gestures {
            if st.state_kind == GestureLifecycleState::Active
                && now_us.saturating_sub(st.last_timestamp_us) >= timeout_us
            {
                timed_out_keys.push(*key);
            }
        }
        let mut emitted = Vec::new();
        for key in timed_out_keys {
            if let Some(mut st) = self.active_gestures.remove(&key) {
                self.gesture_to_key.remove(&st.gesture_id);
                st.state_kind = GestureLifecycleState::TimedOut;
                let event = ParameterEvent {
                    sequence: EventSequence(0),
                    key,
                    gesture_id: Some(st.gesture_id),
                    phase: GesturePhase::End,
                    source: st.source,
                    normalized_value: st.latest_value,
                    timestamp_us: now_us,
                    sample_offset: 0,
                    block_index: 0,
                    priority: EventPriority::High,
                };
                if let Some(debounce) = self.debounce_states.get_mut(&key) {
                    debounce.pending_trailing = None;
                    debounce.last_emitted_value = Some(st.latest_value);
                    debounce.last_emitted_ts_us = Some(now_us);
                }
                self.coalescable_index.remove(&key);
                self.dirty_parameters.remove(&key);
                let mut slot = RingSlot::from_event(event, 0, true);
                slot.coalesced_count = st.coalesced_count.max(1);
                slot.first_timestamp_us = st.start_timestamp_us;
                slot.last_timestamp_us = now_us;
                emitted.push(slot.to_flushed(FlushReason::GestureTimedOut));
                self.total_timeouts = self.total_timeouts.saturating_add(1);
                self.total_flushed = self.total_flushed.saturating_add(1);
                self.total_boundaries_preserved = self.total_boundaries_preserved.saturating_add(1);
            }
        }
        emitted
    }

    pub fn drain_ready(&mut self, now_us: u64, max_items: usize) -> DrainBatch {
        let mut events = Vec::new();
        let limit = if max_items == 0 {
            self.config.capacity
        } else {
            max_items
        };

        let window_us = self.config.policy.debounce_window_us;
        let max_age_us = self.config.policy.max_coalesced_age_us;
        let mut matured_keys = Vec::new();
        for (key, st) in &self.debounce_states {
            if let Some(slot) = &st.pending_trailing {
                let waited = now_us.saturating_sub(slot.last_timestamp_us);
                let age = now_us.saturating_sub(slot.first_timestamp_us);
                if waited >= window_us || (max_age_us > 0 && age >= max_age_us) {
                    let reason = if max_age_us > 0 && age >= max_age_us {
                        FlushReason::MaxAgeReached
                    } else {
                        FlushReason::DebounceWindowExpired
                    };
                    matured_keys.push((*key, reason));
                }
            }
        }

        for (key, reason) in matured_keys {
            if events.len() >= limit {
                break;
            }
            if let Some(debounce) = self.debounce_states.get_mut(&key)
                && let Some(slot) = debounce.pending_trailing.take()
            {
                debounce.last_emitted_value = Some(slot.event.normalized_value);
                debounce.last_emitted_ts_us = Some(now_us);
                debounce.last_source = Some(slot.event.source);
                if let Some(gesture) = self.active_gestures.get_mut(&key) {
                    gesture.last_emitted_value = slot.event.normalized_value;
                }
                events.push(slot.to_flushed(reason));
                self.total_flushed = self.total_flushed.saturating_add(1);
            }
        }

        while events.len() < limit && self.len > 0 {
            let should_pop = match self.peek_oldest() {
                Some(slot) => {
                    if slot.pinned_boundary {
                        true
                    } else if max_age_us > 0
                        && now_us.saturating_sub(slot.first_timestamp_us) >= max_age_us
                    {
                        true
                    } else {
                        !slot.pending_debounce
                    }
                }
                None => false,
            };
            if !should_pop {
                break;
            }
            if let Some(slot) = self.pop_front_internal() {
                let reason = match slot.event.phase {
                    GesturePhase::End => FlushReason::GestureEnded,
                    GesturePhase::Cancel => FlushReason::GestureCancelled,
                    _ if max_age_us > 0
                        && now_us.saturating_sub(slot.first_timestamp_us) >= max_age_us =>
                    {
                        FlushReason::MaxAgeReached
                    }
                    _ => FlushReason::PeriodicDrain,
                };
                if let Some(debounce) = self.debounce_states.get_mut(&slot.event.key) {
                    debounce.last_emitted_value = Some(slot.event.normalized_value);
                    debounce.last_emitted_ts_us = Some(slot.last_timestamp_us);
                    debounce.last_source = Some(slot.event.source);
                }
                events.push(slot.to_flushed(reason));
                self.total_flushed = self.total_flushed.saturating_add(1);
            }
        }

        DrainBatch {
            events,
            remaining_in_ring: self.len,
            remaining_trailing: self.pending_trailing_count(),
        }
    }

    pub fn flush_parameter(&mut self, key: ParameterKey, now_us: u64) -> Vec<FlushedEvent> {
        let mut events = Vec::new();
        let mut retained = Vec::with_capacity(self.len);
        while let Some(slot) = self.pop_front_internal() {
            if slot.event.key == key {
                events.push(slot.to_flushed(FlushReason::ForcedFlush));
                self.total_flushed = self.total_flushed.saturating_add(1);
            } else {
                retained.push(slot);
            }
        }
        self.head = 0;
        self.tail = 0;
        self.len = 0;
        self.coalescable_index.clear();
        for slot in retained {
            let is_coalescable = !slot.pinned_boundary;
            let idx = self.push_raw_slot(slot);
            if is_coalescable && let Some(Some(stored)) = self.slots.get(idx) {
                self.coalescable_index.insert(stored.event.key, idx);
            }
        }
        if let Some(debounce) = self.debounce_states.get_mut(&key)
            && let Some(slot) = debounce.pending_trailing.take()
        {
            debounce.last_emitted_value = Some(slot.event.normalized_value);
            debounce.last_emitted_ts_us = Some(now_us);
            debounce.last_source = Some(slot.event.source);
            events.push(slot.to_flushed(FlushReason::ForcedFlush));
            self.total_flushed = self.total_flushed.saturating_add(1);
        }
        self.dirty_parameters.remove(&key);
        events
    }

    pub fn flush_all(&mut self, now_us: u64) -> DrainBatch {
        let mut events = Vec::new();
        while let Some(slot) = self.pop_front_internal() {
            if let Some(debounce) = self.debounce_states.get_mut(&slot.event.key) {
                debounce.last_emitted_value = Some(slot.event.normalized_value);
                debounce.last_emitted_ts_us = Some(slot.last_timestamp_us);
                debounce.last_source = Some(slot.event.source);
            }
            events.push(slot.to_flushed(FlushReason::ForcedFlush));
            self.total_flushed = self.total_flushed.saturating_add(1);
        }
        let keys: Vec<ParameterKey> = self.debounce_states.keys().copied().collect();
        for key in keys {
            if let Some(debounce) = self.debounce_states.get_mut(&key)
                && let Some(slot) = debounce.pending_trailing.take()
            {
                debounce.last_emitted_value = Some(slot.event.normalized_value);
                debounce.last_emitted_ts_us = Some(now_us);
                debounce.last_source = Some(slot.event.source);
                events.push(slot.to_flushed(FlushReason::ForcedFlush));
                self.total_flushed = self.total_flushed.saturating_add(1);
            }
        }
        self.coalescable_index.clear();
        self.dirty_parameters.clear();
        DrainBatch {
            events,
            remaining_in_ring: 0,
            remaining_trailing: 0,
        }
    }

    pub fn reset(&mut self) {
        for slot in &mut self.slots {
            *slot = None;
        }
        self.head = 0;
        self.tail = 0;
        self.len = 0;
        self.coalescable_index.clear();
        self.active_gestures.clear();
        self.gesture_to_key.clear();
        self.debounce_states.clear();
        self.dirty_parameters.clear();
        self.last_timestamp_us = 0;
        self.has_timestamp = false;
        self.total_enqueued = 0;
        self.total_coalesced = 0;
        self.total_suppressed_deadband = 0;
        self.total_suppressed_debounce = 0;
        self.total_dropped_overflow = 0;
        self.total_flushed_overflow = 0;
        self.total_rejected_overflow = 0;
        self.total_flushed = 0;
        self.total_boundaries_preserved = 0;
        self.total_reversals_preserved = 0;
        self.total_timeouts = 0;
        self.peak_occupancy = 0;
    }

    pub fn audit_invariants(&self) -> Result<(), GestureRingError> {
        let cap = self.config.capacity;
        if self.slots.len() != cap {
            return Err(GestureRingError::InvariantViolation {
                detail: String::from("底层槽位数组长度与配置容量不一致"),
            });
        }
        if self.len > cap {
            return Err(GestureRingError::InvariantViolation {
                detail: String::from("当前元素数量超过队列容量"),
            });
        }
        if self.head >= cap || self.tail >= cap {
            return Err(GestureRingError::InvariantViolation {
                detail: String::from("读写指针超出队列容量边界"),
            });
        }
        let expected_tail = (self.head + self.len) % cap;
        if self.tail != expected_tail {
            return Err(GestureRingError::InvariantViolation {
                detail: String::from("尾指针与头指针加长度不一致"),
            });
        }
        let occupied = self.slots.iter().filter(|s| s.is_some()).count();
        if occupied != self.len {
            return Err(GestureRingError::InvariantViolation {
                detail: String::from("实际占用槽位数量与长度计数不一致"),
            });
        }
        if self.active_gestures.len() != self.gesture_to_key.len() {
            return Err(GestureRingError::InvariantViolation {
                detail: String::from("活跃手势映射与反向索引数量不一致"),
            });
        }
        for (key, idx) in &self.coalescable_index {
            match self.slots.get(*idx).and_then(|s| s.as_ref()) {
                Some(slot) if slot.event.key == *key && !slot.pinned_boundary => {}
                _ => {
                    return Err(GestureRingError::InvariantViolation {
                        detail: String::from("可合并索引指向了无效或已固定的槽位"),
                    });
                }
            }
        }
        Ok(())
    }

    pub fn state_fingerprint(&self) -> String {
        let mut h = FNV_OFFSET_BASIS;
        h = fnv_u64(h, self.config.capacity as u64);
        h = fnv_u64(h, self.len as u64);
        h = fnv_u64(h, self.total_enqueued);
        h = fnv_u64(h, self.total_coalesced);
        h = fnv_u64(h, self.total_suppressed_deadband);
        h = fnv_u64(h, self.total_suppressed_debounce);
        h = fnv_u64(h, self.total_flushed);
        let cap = self.config.capacity;
        for offset in 0..self.len {
            let idx = (self.head + offset) % cap;
            if let Some(Some(slot)) = self.slots.get(idx) {
                h = fnv_u64(h, slot.event.sequence.0);
                h = fnv_u64(h, slot.event.key.plugin_id.0);
                h = fnv_u64(h, slot.event.key.parameter_id.0 as u64);
                h = fnv_byte(h, slot.event.phase.tag());
                h = fnv_byte(h, slot.event.source.tag());
                h = fnv_byte(h, slot.event.priority.tag());
                h = fnv_u64(h, slot.event.normalized_value.to_bits());
                h = fnv_u64(h, slot.coalesced_count);
            }
        }
        for (key, st) in &self.active_gestures {
            h = fnv_u64(h, key.plugin_id.0);
            h = fnv_u64(h, key.parameter_id.0 as u64);
            h = fnv_u64(h, st.gesture_id.0);
            h = fnv_u64(h, st.latest_value.to_bits());
        }
        format!("pgcr-v1:{h:016x}")
    }

    fn validate_gesture_transition(&self, event: &ParameterEvent) -> Result<(), GestureRingError> {
        match event.phase {
            GesturePhase::Begin => {
                if let Some(existing) = self.active_gestures.get(&event.key) {
                    return Err(GestureRingError::GestureAlreadyActive {
                        key: event.key,
                        gesture_id: existing.gesture_id,
                    });
                }
                if self.active_gestures.len() >= self.config.max_active_gestures {
                    return Err(GestureRingError::MaxActiveGesturesExceeded {
                        limit: self.config.max_active_gestures,
                    });
                }
                if let Some(gid) = event.gesture_id
                    && let Some(bound_key) = self.gesture_to_key.get(&gid)
                {
                    return Err(GestureRingError::GestureAlreadyActive {
                        key: *bound_key,
                        gesture_id: gid,
                    });
                }
                Ok(())
            }
            GesturePhase::Change => {
                if let (Some(gid), Some(existing)) =
                    (event.gesture_id, self.active_gestures.get(&event.key))
                    && existing.gesture_id != gid
                {
                    return Err(GestureRingError::GestureMismatch {
                        expected: existing.gesture_id,
                        actual: gid,
                    });
                }
                Ok(())
            }
            GesturePhase::End | GesturePhase::Cancel => {
                let Some(gid) = event.gesture_id else {
                    return Ok(());
                };
                match self.active_gestures.get(&event.key) {
                    Some(existing) if existing.gesture_id != gid => {
                        Err(GestureRingError::GestureMismatch {
                            expected: existing.gesture_id,
                            actual: gid,
                        })
                    }
                    None if self.gesture_to_key.contains_key(&gid) => {
                        let Some(other_key) = self.gesture_to_key.get(&gid) else {
                            return Err(GestureRingError::GestureNotFound { gesture_id: gid });
                        };
                        Err(GestureRingError::GestureAlreadyActive {
                            key: *other_key,
                            gesture_id: gid,
                        })
                    }
                    None => Err(GestureRingError::GestureNotFound { gesture_id: gid }),
                    Some(_) => Ok(()),
                }
            }
        }
    }

    fn push_boundary_event(
        &mut self,
        event: ParameterEvent,
    ) -> Result<EnqueueOutcome, GestureRingError> {
        let key = event.key;
        let phase = event.phase;
        let seq = event.sequence;
        let value = event.normalized_value;
        let ts = event.timestamp_us;

        if matches!(phase, GesturePhase::End | GesturePhase::Cancel)
            && let Some(debounce) = self.debounce_states.get_mut(&key)
            && let Some(pending) = debounce.pending_trailing.take()
            && self.config.policy.preserve_gesture_boundaries
        {
            let _ = self.enqueue_slot_internal(pending, false);
        }

        let pinned = self.config.policy.preserve_gesture_boundaries;
        match phase {
            GesturePhase::Begin => {
                if let Some(gid) = event.gesture_id {
                    self.active_gestures.insert(
                        key,
                        ActiveGestureState {
                            gesture_id: gid,
                            key,
                            source: event.source,
                            start_timestamp_us: ts,
                            last_timestamp_us: ts,
                            initial_value: value,
                            last_emitted_value: value,
                            latest_value: value,
                            change_count: 0,
                            coalesced_count: 0,
                            direction: 0,
                            state_kind: GestureLifecycleState::Active,
                        },
                    );
                    self.gesture_to_key.insert(gid, key);
                }
            }
            GesturePhase::End | GesturePhase::Cancel => {
                if let Some(gid) = event.gesture_id {
                    self.active_gestures.remove(&key);
                    self.gesture_to_key.remove(&gid);
                }
                self.coalescable_index.remove(&key);
                self.dirty_parameters.remove(&key);
            }
            GesturePhase::Change => {}
        }

        if let Some(debounce) = self.debounce_states.get_mut(&key) {
            debounce.last_emitted_value = Some(value);
            debounce.last_emitted_ts_us = Some(ts);
            debounce.last_direction = 0;
            debounce.last_source = Some(event.source);
        }

        self.total_boundaries_preserved = self.total_boundaries_preserved.saturating_add(1);
        let slot = RingSlot::from_event(event, 0, pinned);
        let outcome = self.enqueue_slot_internal(slot, !pinned)?;
        if matches!(outcome, EnqueueOutcome::Enqueued { .. }) {
            return Ok(match outcome {
                EnqueueOutcome::Enqueued { slot_index, .. } => EnqueueOutcome::Enqueued {
                    slot_index,
                    sequence: seq,
                },
                other => other,
            });
        }
        Ok(outcome)
    }

    fn push_change_event(
        &mut self,
        event: ParameterEvent,
        source_switched: bool,
    ) -> Result<EnqueueOutcome, GestureRingError> {
        let key = event.key;
        let value = event.normalized_value;
        let ts = event.timestamp_us;

        let (prev_value, prev_ts, prev_dir) = match self.debounce_states.get(&key) {
            Some(st) => (
                st.last_emitted_value,
                st.last_emitted_ts_us,
                st.last_direction,
            ),
            None => (None, None, 0),
        };

        let delta = prev_value.map_or(f64::MAX, |p| (value - p).abs());
        let direction = compute_direction(prev_value, value, self.config.policy.min_value_delta);
        let is_reversal = prev_dir != 0 && direction != 0 && prev_dir != direction;

        if let Some(gesture) = self.active_gestures.get_mut(&key) {
            gesture.last_timestamp_us = ts;
            gesture.latest_value = value;
            gesture.change_count = gesture.change_count.saturating_add(1);
            if direction != 0 {
                gesture.direction = direction;
            }
        }

        if delta < self.config.policy.min_value_delta && !source_switched {
            self.total_suppressed_deadband = self.total_suppressed_deadband.saturating_add(1);
            if let Some(debounce) = self.debounce_states.get_mut(&key) {
                debounce.suppressed_count = debounce.suppressed_count.saturating_add(1);
            }
            return Ok(EnqueueOutcome::SuppressedByDebounce {
                reason: DebounceSuppressReason::WithinDeadband,
            });
        }

        if is_reversal && self.config.policy.preserve_direction_reversal {
            self.total_reversals_preserved = self.total_reversals_preserved.saturating_add(1);
            if let Some(debounce) = self.debounce_states.get_mut(&key)
                && let Some(pending) = debounce.pending_trailing.take()
            {
                let _ = self.enqueue_slot_internal(pending, true);
            }
            self.coalescable_index.remove(&key);
            if let Some(debounce) = self.debounce_states.get_mut(&key) {
                debounce.last_emitted_value = Some(value);
                debounce.last_emitted_ts_us = Some(ts);
                debounce.last_direction = direction;
                debounce.last_source = Some(event.source);
            }
            let slot = RingSlot::from_event(event, direction, false);
            return self.enqueue_slot_internal(slot, true);
        }

        if let Some(&slot_index) = self.coalescable_index.get(&key)
            && let Some(Some(existing)) = self.slots.get_mut(slot_index)
            && !existing.pinned_boundary
        {
            let age = ts.saturating_sub(existing.first_timestamp_us);
            let max_age = self.config.policy.max_coalesced_age_us;
            let allow_coalesce = !source_switched && (max_age == 0 || age < max_age);
            if allow_coalesce {
                existing.coalesce_from(&event, direction);
                let coalesced_count = existing.coalesced_count;
                self.total_coalesced = self.total_coalesced.saturating_add(1);
                if let Some(gesture) = self.active_gestures.get_mut(&key) {
                    gesture.coalesced_count = gesture.coalesced_count.saturating_add(1);
                }
                if let Some(debounce) = self.debounce_states.get_mut(&key) {
                    debounce.last_emitted_value = Some(value);
                    debounce.last_emitted_ts_us = Some(ts);
                    if direction != 0 {
                        debounce.last_direction = direction;
                    }
                    debounce.last_source = Some(event.source);
                }
                return Ok(EnqueueOutcome::CoalescedIntoSlot {
                    slot_index,
                    coalesced_count,
                });
            }
        }

        let window_us = self.config.policy.debounce_window_us;
        let within_window = window_us > 0
            && !source_switched
            && matches!(prev_ts, Some(p) if ts.saturating_sub(p) < window_us);

        match self.config.policy.debounce_mode {
            DebounceMode::None => {}
            DebounceMode::LeadingEdge => {
                if within_window {
                    self.total_suppressed_debounce =
                        self.total_suppressed_debounce.saturating_add(1);
                    if let Some(debounce) = self.debounce_states.get_mut(&key) {
                        debounce.suppressed_count = debounce.suppressed_count.saturating_add(1);
                    }
                    return Ok(EnqueueOutcome::SuppressedByDebounce {
                        reason: DebounceSuppressReason::WithinWindowTrailingPending,
                    });
                }
            }
            DebounceMode::TrailingEdge => {
                if let Some(debounce) = self.debounce_states.get_mut(&key) {
                    if let Some(pending) = debounce.pending_trailing.as_mut() {
                        pending.coalesce_from(&event, direction);
                        self.total_coalesced = self.total_coalesced.saturating_add(1);
                    } else {
                        let mut slot = RingSlot::from_event(event.clone(), direction, false);
                        slot.pending_debounce = true;
                        debounce.pending_trailing = Some(slot);
                        self.total_suppressed_debounce =
                            self.total_suppressed_debounce.saturating_add(1);
                    }
                    debounce.last_source = Some(event.source);
                    if direction != 0 {
                        debounce.last_direction = direction;
                    }
                    self.dirty_parameters.insert(key);
                }
                return Ok(EnqueueOutcome::SuppressedByDebounce {
                    reason: DebounceSuppressReason::WithinWindowTrailingPending,
                });
            }
            DebounceMode::LeadingAndTrailing => {
                if within_window {
                    if let Some(debounce) = self.debounce_states.get_mut(&key) {
                        if let Some(pending) = debounce.pending_trailing.as_mut() {
                            pending.coalesce_from(&event, direction);
                            self.total_coalesced = self.total_coalesced.saturating_add(1);
                        } else {
                            let mut slot = RingSlot::from_event(event.clone(), direction, false);
                            slot.pending_debounce = true;
                            debounce.pending_trailing = Some(slot);
                            self.total_suppressed_debounce =
                                self.total_suppressed_debounce.saturating_add(1);
                        }
                        debounce.last_source = Some(event.source);
                        if direction != 0 {
                            debounce.last_direction = direction;
                        }
                        self.dirty_parameters.insert(key);
                    }
                    return Ok(EnqueueOutcome::SuppressedByDebounce {
                        reason: DebounceSuppressReason::WithinWindowTrailingPending,
                    });
                }
            }
        }

        if let Some(debounce) = self.debounce_states.get_mut(&key) {
            debounce.last_emitted_value = Some(value);
            debounce.last_emitted_ts_us = Some(ts);
            if direction != 0 {
                debounce.last_direction = direction;
            }
            debounce.last_source = Some(event.source);
        }

        let slot = RingSlot::from_event(event, direction, false);
        self.enqueue_slot_internal(slot, true)
    }

    fn enqueue_slot_internal(
        &mut self,
        slot: RingSlot,
        index_as_coalescable: bool,
    ) -> Result<EnqueueOutcome, GestureRingError> {
        let key = slot.event.key;
        let seq = slot.event.sequence;

        if self.len < self.config.capacity {
            let idx = self.push_raw_slot(slot);
            if index_as_coalescable {
                self.coalescable_index.insert(key, idx);
            }
            self.total_enqueued = self.total_enqueued.saturating_add(1);
            return Ok(EnqueueOutcome::Enqueued {
                slot_index: idx,
                sequence: seq,
            });
        }

        match self.config.policy.overflow_policy {
            RingOverflowPolicy::RejectNew => {
                self.total_rejected_overflow = self.total_rejected_overflow.saturating_add(1);
                Ok(EnqueueOutcome::RejectedOverflow)
            }
            RingOverflowPolicy::CoalesceInPlace => {
                if let Some(&idx) = self.coalescable_index.get(&key)
                    && let Some(Some(existing)) = self.slots.get_mut(idx)
                {
                    existing.coalesce_from(&slot.event, slot.direction);
                    let coalesced_count = existing.coalesced_count;
                    self.total_coalesced = self.total_coalesced.saturating_add(1);
                    return Ok(EnqueueOutcome::CoalescedIntoSlot {
                        slot_index: idx,
                        coalesced_count,
                    });
                }
                if let Some(dropped_idx) = self.find_oldest_coalescable_slot() {
                    let dropped = self.remove_slot_at(dropped_idx);
                    let dropped_seq = dropped.map_or(EventSequence(0), |s| s.event.sequence);
                    self.total_dropped_overflow = self.total_dropped_overflow.saturating_add(1);
                    let idx = self.push_raw_slot(slot);
                    if index_as_coalescable {
                        self.coalescable_index.insert(key, idx);
                    }
                    self.total_enqueued = self.total_enqueued.saturating_add(1);
                    return Ok(EnqueueOutcome::DroppedOldestAndEnqueued {
                        dropped_sequence: dropped_seq,
                        slot_index: idx,
                    });
                }
                self.total_rejected_overflow = self.total_rejected_overflow.saturating_add(1);
                Ok(EnqueueOutcome::RejectedOverflow)
            }
            RingOverflowPolicy::DropOldestCoalescable => {
                if let Some(dropped_idx) = self.find_oldest_coalescable_slot() {
                    let dropped = self.remove_slot_at(dropped_idx);
                    let dropped_seq = dropped.map_or(EventSequence(0), |s| s.event.sequence);
                    self.total_dropped_overflow = self.total_dropped_overflow.saturating_add(1);
                    let idx = self.push_raw_slot(slot);
                    if index_as_coalescable {
                        self.coalescable_index.insert(key, idx);
                    }
                    self.total_enqueued = self.total_enqueued.saturating_add(1);
                    return Ok(EnqueueOutcome::DroppedOldestAndEnqueued {
                        dropped_sequence: dropped_seq,
                        slot_index: idx,
                    });
                }
                self.total_rejected_overflow = self.total_rejected_overflow.saturating_add(1);
                Ok(EnqueueOutcome::RejectedOverflow)
            }
            RingOverflowPolicy::FlushOldestToMakeRoom => {
                let Some(oldest) = self.pop_front_internal() else {
                    return Err(GestureRingError::QueueFull {
                        capacity: self.config.capacity,
                    });
                };
                let flushed_event = oldest.to_flushed(FlushReason::OverflowRelief);
                self.total_flushed_overflow = self.total_flushed_overflow.saturating_add(1);
                self.total_flushed = self.total_flushed.saturating_add(1);
                let idx = self.push_raw_slot(slot);
                if index_as_coalescable {
                    self.coalescable_index.insert(key, idx);
                }
                self.total_enqueued = self.total_enqueued.saturating_add(1);
                Ok(EnqueueOutcome::FlushedOldestAndEnqueued {
                    flushed_event,
                    slot_index: idx,
                })
            }
        }
    }

    fn push_raw_slot(&mut self, slot: RingSlot) -> usize {
        let cap = self.config.capacity;
        let idx = self.tail;
        if let Some(cell) = self.slots.get_mut(idx) {
            *cell = Some(slot);
        }
        self.tail = (self.tail + 1) % cap;
        self.len += 1;
        if self.len > self.peak_occupancy {
            self.peak_occupancy = self.len;
        }
        idx
    }

    fn pop_front_internal(&mut self) -> Option<RingSlot> {
        if self.len == 0 {
            return None;
        }
        let cap = self.config.capacity;
        let idx = self.head;
        let slot = self.slots.get_mut(idx).and_then(Option::take)?;
        self.head = (self.head + 1) % cap;
        self.len -= 1;
        if !slot.pinned_boundary && self.coalescable_index.get(&slot.event.key) == Some(&idx) {
            self.coalescable_index.remove(&slot.event.key);
        }
        Some(slot)
    }

    fn find_oldest_coalescable_slot(&self) -> Option<usize> {
        let cap = self.config.capacity;
        for offset in 0..self.len {
            let idx = (self.head + offset) % cap;
            if let Some(Some(slot)) = self.slots.get(idx)
                && !slot.pinned_boundary
            {
                return Some(idx);
            }
        }
        None
    }

    fn remove_slot_at(&mut self, target_idx: usize) -> Option<RingSlot> {
        let cap = self.config.capacity;
        let mut kept = Vec::with_capacity(self.len.saturating_sub(1));
        let mut removed = None;
        for offset in 0..self.len {
            let idx = (self.head + offset) % cap;
            if let Some(slot) = self.slots.get_mut(idx).and_then(Option::take) {
                if idx == target_idx {
                    removed = Some(slot);
                } else {
                    kept.push(slot);
                }
            }
        }
        self.head = 0;
        self.tail = 0;
        self.len = 0;
        self.coalescable_index.clear();
        for slot in kept {
            let is_coalescable = !slot.pinned_boundary;
            let idx = self.push_raw_slot(slot);
            if is_coalescable && let Some(Some(stored)) = self.slots.get(idx) {
                self.coalescable_index.insert(stored.event.key, idx);
            }
        }
        removed
    }
}

fn compute_direction(previous: Option<f64>, current: f64, epsilon: f64) -> i8 {
    let Some(prev) = previous else {
        return 0;
    };
    let diff = current - prev;
    if diff.abs() < epsilon {
        0
    } else if diff > 0.0 {
        1
    } else {
        -1
    }
}

fn fnv_byte(hash: u64, byte: u8) -> u64 {
    (hash ^ (byte as u64)).wrapping_mul(FNV_PRIME)
}

fn fnv_u64(hash: u64, value: u64) -> u64 {
    let mut h = hash;
    for byte in value.to_le_bytes() {
        h = fnv_byte(h, byte);
    }
    h
}

#[cfg(test)]
mod tests;
