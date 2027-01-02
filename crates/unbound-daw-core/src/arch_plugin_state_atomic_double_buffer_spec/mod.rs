use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

const SLOT_MASK: u64 = 0b11;
const STAGING_SHIFT: u32 = 2;
const BACK_SHIFT: u32 = 4;
const DIRTY_BIT: u64 = 1 << 6;
const READER_ACTIVE_BIT: u64 = 1 << 7;
const EPOCH_SHIFT: u32 = 8;
const MAX_PACKED_EPOCH: u64 = (1_u64 << 56) - 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SlotIndex {
    Slot0,
    Slot1,
    Slot2,
}

impl SlotIndex {
    pub fn as_u8(self) -> u8 {
        match self {
            Self::Slot0 => 0,
            Self::Slot1 => 1,
            Self::Slot2 => 2,
        }
    }

    pub fn as_usize(self) -> usize {
        self.as_u8() as usize
    }

    pub fn from_u8(raw: u8) -> Result<Self, BufferSpecError> {
        match raw {
            0 => Ok(Self::Slot0),
            1 => Ok(Self::Slot1),
            2 => Ok(Self::Slot2),
            _ => Err(BufferSpecError::InvalidSlotIndex { raw }),
        }
    }

    pub fn all() -> [Self; 3] {
        [Self::Slot0, Self::Slot1, Self::Slot2]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SlotRole {
    FrontAudioRead,
    StagingPublished,
    BackUiWrite,
}

impl SlotRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FrontAudioRead => "前台音频只读槽位",
            Self::StagingPublished => "中转待切换槽位",
            Self::BackUiWrite => "后台界面写入槽位",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BufferMode {
    TripleBufferWaitFree,
    DoubleBufferFallback,
}

impl BufferMode {
    pub fn slot_count(self) -> usize {
        match self {
            Self::TripleBufferWaitFree => 3,
            Self::DoubleBufferFallback => 2,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TripleBufferWaitFree => "三缓冲无等待模式",
            Self::DoubleBufferFallback => "双缓冲兼容降级模式",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BufferSpecError {
    InvalidSlotIndex {
        raw: u8,
    },
    SlotInvariantBroken {
        front: u8,
        staging: u8,
        back: u8,
    },
    EpochOverflow {
        current_epoch: u64,
    },
    InvalidSnapshot {
        reason: String,
    },
    InvalidConfig {
        reason: String,
    },
    ReclaimBackpressure {
        pending_entries: usize,
        max_entries: usize,
        pending_bytes: usize,
        max_bytes: usize,
    },
    AudioReadContention {
        slot: SlotIndex,
    },
    UiWriteContention {
        slot: SlotIndex,
    },
    EmptyFrontSlot {
        slot: SlotIndex,
    },
    AudioReaderAlreadyActive,
    AudioReaderNotActive,
    InternalLockPoisoned {
        component: String,
    },
}

impl fmt::Display for BufferSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSlotIndex { raw } => {
                write!(f, "非法缓冲槽位索引：{}，有效范围为 0..=2", raw)
            }
            Self::SlotInvariantBroken {
                front,
                staging,
                back,
            } => write!(
                f,
                "三缓冲槽位互斥不变量被破坏：前台={}、中转={}、后台={}",
                front, staging, back
            ),
            Self::EpochOverflow { current_epoch } => {
                write!(f, "代际版本号已达到上限：{}", current_epoch)
            }
            Self::InvalidSnapshot { reason } => {
                write!(f, "插件状态快照校验失败：{}", reason)
            }
            Self::InvalidConfig { reason } => {
                write!(f, "无锁双缓冲通道配置非法：{}", reason)
            }
            Self::ReclaimBackpressure {
                pending_entries,
                max_entries,
                pending_bytes,
                max_bytes,
            } => write!(
                f,
                "延迟回收队列触发背压保护：待回收条目 {}/{}，待回收字节 {}/{}",
                pending_entries, max_entries, pending_bytes, max_bytes
            ),
            Self::AudioReadContention { slot } => {
                write!(
                    f,
                    "音频线程读取槽位 {} 时检测到非预期锁竞争，违反无阻塞隔离规范",
                    slot.as_u8()
                )
            }
            Self::UiWriteContention { slot } => {
                write!(
                    f,
                    "界面线程写入槽位 {} 时检测到非预期锁竞争，违反单写者隔离规范",
                    slot.as_u8()
                )
            }
            Self::EmptyFrontSlot { slot } => {
                write!(f, "音频前台槽位 {} 缺少有效插件状态快照", slot.as_u8())
            }
            Self::AudioReaderAlreadyActive => {
                write!(f, "音频线程读临界区已处于激活状态，禁止重复进入")
            }
            Self::AudioReaderNotActive => {
                write!(f, "音频线程读临界区未激活，无法执行释放操作")
            }
            Self::InternalLockPoisoned { component } => {
                write!(f, "内部同步组件 {} 发生锁中毒异常", component)
            }
        }
    }
}

impl std::error::Error for BufferSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlWordSnapshot {
    pub front_slot: SlotIndex,
    pub staging_slot: SlotIndex,
    pub back_slot: SlotIndex,
    pub dirty: bool,
    pub reader_active: bool,
    pub publish_epoch: u64,
}

impl ControlWordSnapshot {
    pub fn verify_distinct_slots(self) -> Result<(), BufferSpecError> {
        let f = self.front_slot.as_u8();
        let s = self.staging_slot.as_u8();
        let b = self.back_slot.as_u8();
        if f == s || s == b || f == b {
            return Err(BufferSpecError::SlotInvariantBroken {
                front: f,
                staging: s,
                back: b,
            });
        }
        Ok(())
    }

    pub fn pack(self) -> Result<u64, BufferSpecError> {
        self.verify_distinct_slots()?;
        if self.publish_epoch > MAX_PACKED_EPOCH {
            return Err(BufferSpecError::EpochOverflow {
                current_epoch: self.publish_epoch,
            });
        }
        let mut word = u64::from(self.front_slot.as_u8())
            | (u64::from(self.staging_slot.as_u8()) << STAGING_SHIFT)
            | (u64::from(self.back_slot.as_u8()) << BACK_SHIFT)
            | (self.publish_epoch << EPOCH_SHIFT);
        if self.dirty {
            word |= DIRTY_BIT;
        }
        if self.reader_active {
            word |= READER_ACTIVE_BIT;
        }
        Ok(word)
    }

    pub fn unpack(raw: u64) -> Result<Self, BufferSpecError> {
        let front_slot = SlotIndex::from_u8((raw & SLOT_MASK) as u8)?;
        let staging_slot = SlotIndex::from_u8(((raw >> STAGING_SHIFT) & SLOT_MASK) as u8)?;
        let back_slot = SlotIndex::from_u8(((raw >> BACK_SHIFT) & SLOT_MASK) as u8)?;
        let snapshot = Self {
            front_slot,
            staging_slot,
            back_slot,
            dirty: (raw & DIRTY_BIT) != 0,
            reader_active: (raw & READER_ACTIVE_BIT) != 0,
            publish_epoch: raw >> EPOCH_SHIFT,
        };
        snapshot.verify_distinct_slots()?;
        Ok(snapshot)
    }

    pub fn role_of(self, slot: SlotIndex) -> SlotRole {
        if slot == self.front_slot {
            SlotRole::FrontAudioRead
        } else if slot == self.staging_slot {
            SlotRole::StagingPublished
        } else {
            SlotRole::BackUiWrite
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PublishTransition {
    pub previous_epoch: u64,
    pub published_epoch: u64,
    pub published_slot: SlotIndex,
    pub next_back_slot: SlotIndex,
    pub overwrote_unconsumed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioAcquireResult {
    pub active_slot: SlotIndex,
    pub previous_front_slot: SlotIndex,
    pub swapped: bool,
    pub observed_epoch: u64,
    pub cas_attempts: u32,
}

pub struct AtomicControlWord {
    state: AtomicU64,
}

impl AtomicControlWord {
    pub fn new() -> Self {
        let initial = ControlWordSnapshot {
            front_slot: SlotIndex::Slot0,
            staging_slot: SlotIndex::Slot1,
            back_slot: SlotIndex::Slot2,
            dirty: false,
            reader_active: false,
            publish_epoch: 0,
        };
        let packed = match initial.pack() {
            Ok(word) => word,
            Err(_) => 0b10_01_00,
        };
        Self {
            state: AtomicU64::new(packed),
        }
    }

    pub fn load_snapshot(&self) -> Result<ControlWordSnapshot, BufferSpecError> {
        ControlWordSnapshot::unpack(self.state.load(Ordering::Acquire))
    }

    pub fn publish_swap_back_and_staging(&self) -> Result<PublishTransition, BufferSpecError> {
        let mut current_raw = self.state.load(Ordering::Acquire);
        loop {
            let current = ControlWordSnapshot::unpack(current_raw)?;
            if current.publish_epoch >= MAX_PACKED_EPOCH {
                return Err(BufferSpecError::EpochOverflow {
                    current_epoch: current.publish_epoch,
                });
            }
            let next_epoch = current.publish_epoch + 1;
            let next = ControlWordSnapshot {
                front_slot: current.front_slot,
                staging_slot: current.back_slot,
                back_slot: current.staging_slot,
                dirty: true,
                reader_active: current.reader_active,
                publish_epoch: next_epoch,
            };
            let next_raw = next.pack()?;
            match self.state.compare_exchange_weak(
                current_raw,
                next_raw,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => {
                    return Ok(PublishTransition {
                        previous_epoch: current.publish_epoch,
                        published_epoch: next_epoch,
                        published_slot: current.back_slot,
                        next_back_slot: current.staging_slot,
                        overwrote_unconsumed: current.dirty,
                    });
                }
                Err(observed) => {
                    current_raw = observed;
                }
            }
        }
    }

    pub fn audio_wait_free_acquire(&self) -> Result<AudioAcquireResult, BufferSpecError> {
        let mut current_raw = self.state.load(Ordering::Acquire);
        let mut attempts: u32 = 0;
        loop {
            attempts = attempts.saturating_add(1);
            let current = ControlWordSnapshot::unpack(current_raw)?;
            if current.reader_active {
                return Err(BufferSpecError::AudioReaderAlreadyActive);
            }
            let (next_front, next_staging, swapped) = if current.dirty {
                (current.staging_slot, current.front_slot, true)
            } else {
                (current.front_slot, current.staging_slot, false)
            };
            let next = ControlWordSnapshot {
                front_slot: next_front,
                staging_slot: next_staging,
                back_slot: current.back_slot,
                dirty: false,
                reader_active: true,
                publish_epoch: current.publish_epoch,
            };
            let next_raw = next.pack()?;
            match self.state.compare_exchange_weak(
                current_raw,
                next_raw,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => {
                    return Ok(AudioAcquireResult {
                        active_slot: next_front,
                        previous_front_slot: current.front_slot,
                        swapped,
                        observed_epoch: current.publish_epoch,
                        cas_attempts: attempts,
                    });
                }
                Err(observed) => {
                    current_raw = observed;
                }
            }
        }
    }

    pub fn audio_release_read(&self) -> Result<ControlWordSnapshot, BufferSpecError> {
        let mut current_raw = self.state.load(Ordering::Acquire);
        loop {
            let current = ControlWordSnapshot::unpack(current_raw)?;
            if !current.reader_active {
                return Err(BufferSpecError::AudioReaderNotActive);
            }
            let next = ControlWordSnapshot {
                front_slot: current.front_slot,
                staging_slot: current.staging_slot,
                back_slot: current.back_slot,
                dirty: current.dirty,
                reader_active: false,
                publish_epoch: current.publish_epoch,
            };
            let next_raw = next.pack()?;
            match self.state.compare_exchange_weak(
                current_raw,
                next_raw,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => return Ok(next),
                Err(observed) => {
                    current_raw = observed;
                }
            }
        }
    }
}

impl Default for AtomicControlWord {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PluginParameterValue {
    FloatBits(u64),
    Integer(i64),
    Toggle(bool),
    ChoiceIndex(u32),
}

impl PluginParameterValue {
    pub fn from_f64(value: f64) -> Result<Self, BufferSpecError> {
        if !value.is_finite() {
            return Err(BufferSpecError::InvalidSnapshot {
                reason: "浮点参数值必须为有限实数，禁止传入 NaN 或无穷大".to_string(),
            });
        }
        let normalized = if value == 0.0 { 0.0 } else { value };
        Ok(Self::FloatBits(normalized.to_bits()))
    }

    pub fn as_f64(self) -> Option<f64> {
        match self {
            Self::FloatBits(bits) => Some(f64::from_bits(bits)),
            Self::Integer(_) | Self::Toggle(_) | Self::ChoiceIndex(_) => None,
        }
    }

    pub fn validate(self, param_id: u32) -> Result<(), BufferSpecError> {
        if let Self::FloatBits(bits) = self {
            let value = f64::from_bits(bits);
            if !value.is_finite() {
                return Err(BufferSpecError::InvalidSnapshot {
                    reason: format!("参数 {} 的浮点位模式非法（NaN 或无穷大）", param_id),
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnapshotValidationConfig {
    pub max_parameters: usize,
    pub max_heap_bytes: usize,
    pub max_preset_name_bytes: usize,
}

impl SnapshotValidationConfig {
    pub fn standard() -> Self {
        Self {
            max_parameters: 4096,
            max_heap_bytes: 512 * 1024,
            max_preset_name_bytes: 256,
        }
    }

    pub fn validate(&self) -> Result<(), BufferSpecError> {
        if self.max_parameters == 0 {
            return Err(BufferSpecError::InvalidConfig {
                reason: "最大参数数量上限必须大于 0".to_string(),
            });
        }
        if self.max_heap_bytes < 64 {
            return Err(BufferSpecError::InvalidConfig {
                reason: "单快照堆内存上限不得小于 64 字节".to_string(),
            });
        }
        if self.max_preset_name_bytes == 0 {
            return Err(BufferSpecError::InvalidConfig {
                reason: "预设名称最大字节数必须大于 0".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginStateSnapshot {
    pub plugin_id: String,
    pub revision_epoch: u64,
    pub preset_name: String,
    pub parameters: BTreeMap<u32, PluginParameterValue>,
    pub bypass: bool,
    pub estimated_heap_bytes: usize,
}

impl PluginStateSnapshot {
    pub fn new(
        plugin_id: impl Into<String>,
        preset_name: impl Into<String>,
        parameters: BTreeMap<u32, PluginParameterValue>,
        bypass: bool,
    ) -> Self {
        let mut snapshot = Self {
            plugin_id: plugin_id.into(),
            revision_epoch: 0,
            preset_name: preset_name.into(),
            parameters,
            bypass,
            estimated_heap_bytes: 0,
        };
        snapshot.estimated_heap_bytes = snapshot.recompute_heap_bytes();
        snapshot
    }

    pub fn recompute_heap_bytes(&self) -> usize {
        let base_overhead = 64_usize;
        let param_bytes = self.parameters.len().saturating_mul(24);
        base_overhead
            .saturating_add(self.plugin_id.len())
            .saturating_add(self.preset_name.len())
            .saturating_add(param_bytes)
    }

    pub fn validate(&self, config: &SnapshotValidationConfig) -> Result<(), BufferSpecError> {
        if self.plugin_id.trim().is_empty() {
            return Err(BufferSpecError::InvalidSnapshot {
                reason: "插件标识不能为空".to_string(),
            });
        }
        if self.preset_name.len() > config.max_preset_name_bytes {
            return Err(BufferSpecError::InvalidSnapshot {
                reason: format!(
                    "预设名称长度 {} 字节超出上限 {} 字节",
                    self.preset_name.len(),
                    config.max_preset_name_bytes
                ),
            });
        }
        if self.parameters.len() > config.max_parameters {
            return Err(BufferSpecError::InvalidSnapshot {
                reason: format!(
                    "参数数量 {} 超出上限 {}",
                    self.parameters.len(),
                    config.max_parameters
                ),
            });
        }
        for (&param_id, &value) in &self.parameters {
            value.validate(param_id)?;
        }
        let heap_bytes = self.recompute_heap_bytes();
        if heap_bytes > config.max_heap_bytes {
            return Err(BufferSpecError::InvalidSnapshot {
                reason: format!(
                    "快照估算堆内存 {} 字节超出上限 {} 字节",
                    heap_bytes, config.max_heap_bytes
                ),
            });
        }
        Ok(())
    }

    pub fn diff_parameter_ids(&self, other: &Self) -> BTreeSet<u32> {
        let mut changed = BTreeSet::new();
        for (&id, &val) in &self.parameters {
            if other.parameters.get(&id) != Some(&val) {
                changed.insert(id);
            }
        }
        for &id in other.parameters.keys() {
            if !self.parameters.contains_key(&id) {
                changed.insert(id);
            }
        }
        changed
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReclaimPolicy {
    pub max_pending_entries: usize,
    pub max_pending_bytes: usize,
    pub min_epoch_lag: u64,
    pub max_reclaim_per_tick: usize,
}

impl ReclaimPolicy {
    pub fn standard() -> Self {
        Self {
            max_pending_entries: 128,
            max_pending_bytes: 4 * 1024 * 1024,
            min_epoch_lag: 1,
            max_reclaim_per_tick: 16,
        }
    }

    pub fn validate(&self) -> Result<(), BufferSpecError> {
        if self.max_pending_entries == 0 {
            return Err(BufferSpecError::InvalidConfig {
                reason: "延迟回收队列最大条目数必须大于 0".to_string(),
            });
        }
        if self.max_pending_bytes < 64 {
            return Err(BufferSpecError::InvalidConfig {
                reason: "延迟回收队列最大字节上限不得小于 64 字节".to_string(),
            });
        }
        if self.max_reclaim_per_tick == 0 {
            return Err(BufferSpecError::InvalidConfig {
                reason: "单次界面帧回收配额必须大于 0".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReclaimEntry {
    pub snapshot: PluginStateSnapshot,
    pub retired_at_epoch: u64,
    pub source_slot: SlotIndex,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReclaimEnqueueOutcome {
    pub pending_entries: usize,
    pub pending_bytes: usize,
    pub near_capacity: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReclaimReport {
    pub reclaimed_count: usize,
    pub reclaimed_bytes: usize,
    pub remaining_entries: usize,
    pub remaining_bytes: usize,
    pub reclaimed_epochs: Vec<u64>,
    pub deferred_due_to_active_reader: usize,
    pub deferred_due_to_tick_budget: usize,
}

pub struct DeferredReclaimQueue {
    pending: VecDeque<ReclaimEntry>,
    pending_bytes: usize,
    policy: ReclaimPolicy,
    total_enqueued: u64,
    total_reclaimed: u64,
    total_reclaimed_bytes: u64,
    peak_pending_entries: usize,
    peak_pending_bytes: usize,
    backpressure_events: u64,
}

impl DeferredReclaimQueue {
    pub fn new(policy: ReclaimPolicy) -> Result<Self, BufferSpecError> {
        policy.validate()?;
        Ok(Self {
            pending: VecDeque::new(),
            pending_bytes: 0,
            policy,
            total_enqueued: 0,
            total_reclaimed: 0,
            total_reclaimed_bytes: 0,
            peak_pending_entries: 0,
            peak_pending_bytes: 0,
            backpressure_events: 0,
        })
    }

    pub fn can_accept(&self, additional_bytes: usize) -> Result<(), BufferSpecError> {
        let next_entries = self.pending.len().saturating_add(1);
        let next_bytes = self.pending_bytes.saturating_add(additional_bytes);
        if next_entries > self.policy.max_pending_entries
            || next_bytes > self.policy.max_pending_bytes
        {
            return Err(BufferSpecError::ReclaimBackpressure {
                pending_entries: self.pending.len(),
                max_entries: self.policy.max_pending_entries,
                pending_bytes: self.pending_bytes,
                max_bytes: self.policy.max_pending_bytes,
            });
        }
        Ok(())
    }

    pub fn record_backpressure(&mut self) {
        self.backpressure_events = self.backpressure_events.saturating_add(1);
    }

    pub fn enqueue_retired(
        &mut self,
        snapshot: PluginStateSnapshot,
        retired_at_epoch: u64,
        source_slot: SlotIndex,
    ) -> Result<ReclaimEnqueueOutcome, BufferSpecError> {
        let entry_bytes = snapshot.recompute_heap_bytes();
        if let Err(err) = self.can_accept(entry_bytes) {
            self.record_backpressure();
            return Err(err);
        }
        self.pending.push_back(ReclaimEntry {
            snapshot,
            retired_at_epoch,
            source_slot,
        });
        self.pending_bytes = self.pending_bytes.saturating_add(entry_bytes);
        self.total_enqueued = self.total_enqueued.saturating_add(1);
        if self.pending.len() > self.peak_pending_entries {
            self.peak_pending_entries = self.pending.len();
        }
        if self.pending_bytes > self.peak_pending_bytes {
            self.peak_pending_bytes = self.pending_bytes;
        }
        let near_entries = self.pending.len().saturating_mul(10)
            >= self.policy.max_pending_entries.saturating_mul(8);
        let near_bytes = self.pending_bytes.saturating_mul(10)
            >= self.policy.max_pending_bytes.saturating_mul(8);
        Ok(ReclaimEnqueueOutcome {
            pending_entries: self.pending.len(),
            pending_bytes: self.pending_bytes,
            near_capacity: near_entries || near_bytes,
        })
    }

    pub fn reclaim_eligible(
        &mut self,
        audio_safe_epoch: u64,
        reader_active: bool,
    ) -> ReclaimReport {
        let mut reclaimed_count = 0_usize;
        let mut reclaimed_bytes = 0_usize;
        let mut reclaimed_epochs = Vec::new();
        let mut deferred_due_to_active_reader = 0_usize;
        let mut deferred_due_to_tick_budget = 0_usize;
        let mut retained = VecDeque::with_capacity(self.pending.len());

        while let Some(entry) = self.pending.pop_front() {
            let required_epoch = entry
                .retired_at_epoch
                .saturating_add(self.policy.min_epoch_lag);
            let epoch_ready = audio_safe_epoch >= required_epoch;
            let active_blocked = self.policy.min_epoch_lag == 0 && reader_active;
            if epoch_ready && !active_blocked {
                if reclaimed_count < self.policy.max_reclaim_per_tick {
                    let bytes = entry.snapshot.recompute_heap_bytes();
                    self.pending_bytes = self.pending_bytes.saturating_sub(bytes);
                    self.total_reclaimed = self.total_reclaimed.saturating_add(1);
                    self.total_reclaimed_bytes =
                        self.total_reclaimed_bytes.saturating_add(bytes as u64);
                    reclaimed_count = reclaimed_count.saturating_add(1);
                    reclaimed_bytes = reclaimed_bytes.saturating_add(bytes);
                    reclaimed_epochs.push(entry.retired_at_epoch);
                    drop(entry);
                } else {
                    deferred_due_to_tick_budget = deferred_due_to_tick_budget.saturating_add(1);
                    retained.push_back(entry);
                }
            } else {
                if epoch_ready && active_blocked {
                    deferred_due_to_active_reader = deferred_due_to_active_reader.saturating_add(1);
                }
                retained.push_back(entry);
            }
        }

        self.pending = retained;

        ReclaimReport {
            reclaimed_count,
            reclaimed_bytes,
            remaining_entries: self.pending.len(),
            remaining_bytes: self.pending_bytes,
            reclaimed_epochs,
            deferred_due_to_active_reader,
            deferred_due_to_tick_budget,
        }
    }

    pub fn pending_entries(&self) -> usize {
        self.pending.len()
    }

    pub fn pending_bytes(&self) -> usize {
        self.pending_bytes
    }

    pub fn peak_pending_entries(&self) -> usize {
        self.peak_pending_entries
    }

    pub fn peak_pending_bytes(&self) -> usize {
        self.peak_pending_bytes
    }

    pub fn total_enqueued(&self) -> u64 {
        self.total_enqueued
    }

    pub fn total_reclaimed(&self) -> u64 {
        self.total_reclaimed
    }

    pub fn total_reclaimed_bytes(&self) -> u64 {
        self.total_reclaimed_bytes
    }

    pub fn backpressure_events(&self) -> u64 {
        self.backpressure_events
    }

    pub fn policy(&self) -> &ReclaimPolicy {
        &self.policy
    }

    pub fn audit_pending_by_slot(&self) -> BTreeMap<SlotIndex, usize> {
        let mut counts = BTreeMap::new();
        for slot in SlotIndex::all() {
            counts.insert(slot, 0);
        }
        for entry in &self.pending {
            let counter = counts.entry(entry.source_slot).or_insert(0_usize);
            *counter = (*counter).saturating_add(1);
        }
        counts
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConflictDropKind {
    OverwriteUnconsumedStaging,
    ReclaimBackpressureRejected,
    SnapshotValidationRejected,
}

impl ConflictDropKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::OverwriteUnconsumedStaging => "覆盖未消费中转快照",
            Self::ReclaimBackpressureRejected => "回收队列背压拒绝发布",
            Self::SnapshotValidationRejected => "快照校验失败拒绝发布",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictDropRecord {
    pub epoch: u64,
    pub kind: ConflictDropKind,
    pub slot: SlotIndex,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelHealthStatus {
    Healthy,
    ElevatedDropRate,
    BackpressureWarning,
    InvariantViolation,
}

impl ChannelHealthStatus {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Healthy => "健康运行",
            Self::ElevatedDropRate => "高频覆盖丢弃告警",
            Self::BackpressureWarning => "延迟回收背压告警",
            Self::InvariantViolation => "核心安全不变量违例",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditSummary {
    pub publish_attempts: u64,
    pub publish_committed: u64,
    pub overwrite_unconsumed_drops: u64,
    pub backpressure_rejected_publishes: u64,
    pub validation_rejected_publishes: u64,
    pub audio_acquires: u64,
    pub audio_swaps: u64,
    pub audio_noop_reads: u64,
    pub reclaim_cycles: u64,
    pub reclaim_dropped_objects: u64,
    pub reclaim_dropped_bytes: u64,
    pub pending_reclaim_entries: usize,
    pub pending_reclaim_bytes: usize,
    pub drop_rate_permille: u32,
    pub swap_hit_rate_permille: u32,
    pub health_status: ChannelHealthStatus,
}

impl AuditSummary {
    pub fn format_diagnostic_report(&self) -> String {
        format!(
            "通道健康状态={}；发布尝试={}，成功={}，覆盖未消费={}，背压拒绝={}，校验拒绝={}；音频读取={}，原子切换={}，零切换复用={}；延迟回收周期={}，已回收对象={}（{}字节），待回收={}（{}字节）；丢弃率={}‰，切换命中率={}‰",
            self.health_status.label_zh(),
            self.publish_attempts,
            self.publish_committed,
            self.overwrite_unconsumed_drops,
            self.backpressure_rejected_publishes,
            self.validation_rejected_publishes,
            self.audio_acquires,
            self.audio_swaps,
            self.audio_noop_reads,
            self.reclaim_cycles,
            self.reclaim_dropped_objects,
            self.reclaim_dropped_bytes,
            self.pending_reclaim_entries,
            self.pending_reclaim_bytes,
            self.drop_rate_permille,
            self.swap_hit_rate_permille
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpecViolationSeverity {
    Warning,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecViolation {
    pub code: String,
    pub severity: SpecViolationSeverity,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecConformanceReport {
    pub mode: BufferMode,
    pub passed: bool,
    pub violations: Vec<SpecViolation>,
    pub control_snapshot: ControlWordSnapshot,
    pub audio_observed_epoch: u64,
    pub audio_completed_epoch: u64,
    pub audit_summary: AuditSummary,
    pub recent_conflicts: Vec<ConflictDropRecord>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelConfig {
    pub mode: BufferMode,
    pub snapshot_validation: SnapshotValidationConfig,
    pub reclaim_policy: ReclaimPolicy,
    pub max_conflict_records: usize,
    pub warn_drop_rate_permille: u32,
}

impl ChannelConfig {
    pub fn standard() -> Self {
        Self {
            mode: BufferMode::TripleBufferWaitFree,
            snapshot_validation: SnapshotValidationConfig::standard(),
            reclaim_policy: ReclaimPolicy::standard(),
            max_conflict_records: 64,
            warn_drop_rate_permille: 250,
        }
    }

    pub fn validate(&self) -> Result<(), BufferSpecError> {
        self.snapshot_validation.validate()?;
        self.reclaim_policy.validate()?;
        if self.max_conflict_records == 0 {
            return Err(BufferSpecError::InvalidConfig {
                reason: "冲突审计记录环形缓冲区容量必须大于 0".to_string(),
            });
        }
        if self.warn_drop_rate_permille > 1000 {
            return Err(BufferSpecError::InvalidConfig {
                reason: "丢弃率告警阈值不得超过 1000‰".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PublishOutcome {
    pub published_epoch: u64,
    pub published_slot: SlotIndex,
    pub overwrote_unconsumed: bool,
    pub retired_snapshot_enqueued: bool,
    pub pending_reclaim_entries: usize,
}

struct AtomicAuditCounters {
    publish_attempts: AtomicU64,
    publish_committed: AtomicU64,
    overwrite_unconsumed_drops: AtomicU64,
    backpressure_rejected_publishes: AtomicU64,
    validation_rejected_publishes: AtomicU64,
    audio_acquires: AtomicU64,
    audio_swaps: AtomicU64,
    audio_noop_reads: AtomicU64,
    reclaim_cycles: AtomicU64,
}

impl AtomicAuditCounters {
    fn new() -> Self {
        Self {
            publish_attempts: AtomicU64::new(0),
            publish_committed: AtomicU64::new(0),
            overwrite_unconsumed_drops: AtomicU64::new(0),
            backpressure_rejected_publishes: AtomicU64::new(0),
            validation_rejected_publishes: AtomicU64::new(0),
            audio_acquires: AtomicU64::new(0),
            audio_swaps: AtomicU64::new(0),
            audio_noop_reads: AtomicU64::new(0),
            reclaim_cycles: AtomicU64::new(0),
        }
    }
}

pub struct PluginStateTripleBufferChannel {
    config: ChannelConfig,
    control: AtomicControlWord,
    slots: [Mutex<Option<PluginStateSnapshot>>; 3],
    audio_observed_epoch: AtomicU64,
    audio_completed_epoch: AtomicU64,
    audio_drop_guard_violations: AtomicU64,
    counters: AtomicAuditCounters,
    reclaim_queue: Mutex<DeferredReclaimQueue>,
    conflict_log: Mutex<VecDeque<ConflictDropRecord>>,
}

impl PluginStateTripleBufferChannel {
    pub fn new(
        mut initial_state: PluginStateSnapshot,
        config: ChannelConfig,
    ) -> Result<Self, BufferSpecError> {
        config.validate()?;
        initial_state.validate(&config.snapshot_validation)?;
        initial_state.revision_epoch = 0;
        initial_state.estimated_heap_bytes = initial_state.recompute_heap_bytes();
        let reclaim_queue = DeferredReclaimQueue::new(config.reclaim_policy)?;
        Ok(Self {
            config,
            control: AtomicControlWord::new(),
            slots: [
                Mutex::new(Some(initial_state)),
                Mutex::new(None),
                Mutex::new(None),
            ],
            audio_observed_epoch: AtomicU64::new(0),
            audio_completed_epoch: AtomicU64::new(0),
            audio_drop_guard_violations: AtomicU64::new(0),
            counters: AtomicAuditCounters::new(),
            reclaim_queue: Mutex::new(reclaim_queue),
            conflict_log: Mutex::new(VecDeque::with_capacity(config.max_conflict_records)),
        })
    }

    fn record_conflict(&self, record: ConflictDropRecord) -> Result<(), BufferSpecError> {
        let mut log =
            self.conflict_log
                .lock()
                .map_err(|_| BufferSpecError::InternalLockPoisoned {
                    component: "冲突审计日志".to_string(),
                })?;
        while log.len() >= self.config.max_conflict_records {
            log.pop_front();
        }
        log.push_back(record);
        Ok(())
    }

    pub fn ui_publish(
        &self,
        mut next_state: PluginStateSnapshot,
    ) -> Result<PublishOutcome, BufferSpecError> {
        self.counters
            .publish_attempts
            .fetch_add(1, Ordering::Relaxed);
        let before = self.control.load_snapshot()?;
        if let Err(err) = next_state.validate(&self.config.snapshot_validation) {
            self.counters
                .validation_rejected_publishes
                .fetch_add(1, Ordering::Relaxed);
            self.record_conflict(ConflictDropRecord {
                epoch: before.publish_epoch,
                kind: ConflictDropKind::SnapshotValidationRejected,
                slot: before.back_slot,
                detail: err.to_string(),
            })?;
            return Err(err);
        }

        let back_slot = before.back_slot;
        let next_epoch = before.publish_epoch.saturating_add(1);
        next_state.revision_epoch = next_epoch;
        next_state.estimated_heap_bytes = next_state.recompute_heap_bytes();

        let displaced_snapshot = {
            let mut slot_guard = self.slots[back_slot.as_usize()]
                .try_lock()
                .map_err(|_| BufferSpecError::UiWriteContention { slot: back_slot })?;
            if let Some(existing) = slot_guard.as_ref() {
                let existing_bytes = existing.recompute_heap_bytes();
                let mut queue = self.reclaim_queue.lock().map_err(|_| {
                    BufferSpecError::InternalLockPoisoned {
                        component: "延迟回收队列".to_string(),
                    }
                })?;
                if let Err(err) = queue.can_accept(existing_bytes) {
                    queue.record_backpressure();
                    drop(queue);
                    self.counters
                        .backpressure_rejected_publishes
                        .fetch_add(1, Ordering::Relaxed);
                    self.record_conflict(ConflictDropRecord {
                        epoch: before.publish_epoch,
                        kind: ConflictDropKind::ReclaimBackpressureRejected,
                        slot: back_slot,
                        detail: err.to_string(),
                    })?;
                    return Err(err);
                }
            }
            slot_guard.replace(next_state)
        };

        let mut retired_snapshot_enqueued = false;
        let pending_reclaim_entries = {
            let mut queue =
                self.reclaim_queue
                    .lock()
                    .map_err(|_| BufferSpecError::InternalLockPoisoned {
                        component: "延迟回收队列".to_string(),
                    })?;
            if let Some(old_snapshot) = displaced_snapshot {
                let outcome =
                    queue.enqueue_retired(old_snapshot, before.publish_epoch, back_slot)?;
                retired_snapshot_enqueued = true;
                outcome.pending_entries
            } else {
                queue.pending_entries()
            }
        };

        let transition = self.control.publish_swap_back_and_staging()?;
        self.counters
            .publish_committed
            .fetch_add(1, Ordering::Relaxed);
        if transition.overwrote_unconsumed {
            self.counters
                .overwrite_unconsumed_drops
                .fetch_add(1, Ordering::Relaxed);
            self.record_conflict(ConflictDropRecord {
                epoch: transition.published_epoch,
                kind: ConflictDropKind::OverwriteUnconsumedStaging,
                slot: transition.next_back_slot,
                detail: format!(
                    "代际 {} 发布覆盖了音频线程尚未消费的中转槽位 {}",
                    transition.published_epoch,
                    transition.next_back_slot.as_u8()
                ),
            })?;
        }

        Ok(PublishOutcome {
            published_epoch: transition.published_epoch,
            published_slot: transition.published_slot,
            overwrote_unconsumed: transition.overwrote_unconsumed,
            retired_snapshot_enqueued,
            pending_reclaim_entries,
        })
    }

    pub fn audio_read_snapshot<R, F>(
        &self,
        reader: F,
    ) -> Result<(AudioAcquireResult, R), BufferSpecError>
    where
        F: FnOnce(&PluginStateSnapshot, u64) -> R,
    {
        let acquire = self.control.audio_wait_free_acquire()?;
        self.counters.audio_acquires.fetch_add(1, Ordering::Relaxed);
        if acquire.swapped {
            self.counters.audio_swaps.fetch_add(1, Ordering::Relaxed);
        } else {
            self.counters
                .audio_noop_reads
                .fetch_add(1, Ordering::Relaxed);
        }
        self.audio_observed_epoch
            .fetch_max(acquire.observed_epoch, Ordering::AcqRel);

        let read_result = {
            let slot_guard = match self.slots[acquire.active_slot.as_usize()].try_lock() {
                Ok(guard) => guard,
                Err(_) => {
                    self.audio_drop_guard_violations
                        .fetch_add(1, Ordering::Relaxed);
                    let _ = self.control.audio_release_read();
                    return Err(BufferSpecError::AudioReadContention {
                        slot: acquire.active_slot,
                    });
                }
            };
            match slot_guard.as_ref() {
                Some(snapshot) => Ok(reader(snapshot, acquire.observed_epoch)),
                None => Err(BufferSpecError::EmptyFrontSlot {
                    slot: acquire.active_slot,
                }),
            }
        };

        self.control.audio_release_read()?;
        self.audio_completed_epoch
            .fetch_max(acquire.observed_epoch, Ordering::Release);

        match read_result {
            Ok(output) => Ok((acquire, output)),
            Err(err) => Err(err),
        }
    }

    pub fn ui_reclaim_retired(&self) -> Result<ReclaimReport, BufferSpecError> {
        let control_snap = self.control.load_snapshot()?;
        let safe_epoch = self.audio_completed_epoch.load(Ordering::Acquire);
        self.counters.reclaim_cycles.fetch_add(1, Ordering::Relaxed);
        let mut queue =
            self.reclaim_queue
                .lock()
                .map_err(|_| BufferSpecError::InternalLockPoisoned {
                    component: "延迟回收队列".to_string(),
                })?;
        Ok(queue.reclaim_eligible(safe_epoch, control_snap.reader_active))
    }

    pub fn control_snapshot(&self) -> Result<ControlWordSnapshot, BufferSpecError> {
        self.control.load_snapshot()
    }

    pub fn audio_observed_epoch(&self) -> u64 {
        self.audio_observed_epoch.load(Ordering::Acquire)
    }

    pub fn audio_completed_epoch(&self) -> u64 {
        self.audio_completed_epoch.load(Ordering::Acquire)
    }

    pub fn audit_pending_by_slot(&self) -> Result<BTreeMap<SlotIndex, usize>, BufferSpecError> {
        let queue =
            self.reclaim_queue
                .lock()
                .map_err(|_| BufferSpecError::InternalLockPoisoned {
                    component: "延迟回收队列".to_string(),
                })?;
        Ok(queue.audit_pending_by_slot())
    }

    pub fn recent_conflict_records(&self) -> Result<Vec<ConflictDropRecord>, BufferSpecError> {
        let log = self
            .conflict_log
            .lock()
            .map_err(|_| BufferSpecError::InternalLockPoisoned {
                component: "冲突审计日志".to_string(),
            })?;
        Ok(log.iter().cloned().collect())
    }

    pub fn audit_summary(&self) -> Result<AuditSummary, BufferSpecError> {
        let publish_attempts = self.counters.publish_attempts.load(Ordering::Relaxed);
        let publish_committed = self.counters.publish_committed.load(Ordering::Relaxed);
        let overwrite_unconsumed_drops = self
            .counters
            .overwrite_unconsumed_drops
            .load(Ordering::Relaxed);
        let backpressure_rejected_publishes = self
            .counters
            .backpressure_rejected_publishes
            .load(Ordering::Relaxed);
        let validation_rejected_publishes = self
            .counters
            .validation_rejected_publishes
            .load(Ordering::Relaxed);
        let audio_acquires = self.counters.audio_acquires.load(Ordering::Relaxed);
        let audio_swaps = self.counters.audio_swaps.load(Ordering::Relaxed);
        let audio_noop_reads = self.counters.audio_noop_reads.load(Ordering::Relaxed);
        let reclaim_cycles = self.counters.reclaim_cycles.load(Ordering::Relaxed);
        let guard_violations = self.audio_drop_guard_violations.load(Ordering::Relaxed);

        let (
            reclaim_dropped_objects,
            reclaim_dropped_bytes,
            pending_reclaim_entries,
            pending_reclaim_bytes,
        ) = {
            let queue =
                self.reclaim_queue
                    .lock()
                    .map_err(|_| BufferSpecError::InternalLockPoisoned {
                        component: "延迟回收队列".to_string(),
                    })?;
            (
                queue.total_reclaimed(),
                queue.total_reclaimed_bytes(),
                queue.pending_entries(),
                queue.pending_bytes(),
            )
        };

        let total_drops = overwrite_unconsumed_drops
            .saturating_add(backpressure_rejected_publishes)
            .saturating_add(validation_rejected_publishes);
        let drop_rate_permille = if publish_attempts == 0 {
            0
        } else {
            ((total_drops.saturating_mul(1000)) / publish_attempts).min(1000) as u32
        };
        let swap_hit_rate_permille = if audio_acquires == 0 {
            0
        } else {
            ((audio_swaps.saturating_mul(1000)) / audio_acquires).min(1000) as u32
        };

        let health_status = if guard_violations > 0 {
            ChannelHealthStatus::InvariantViolation
        } else if backpressure_rejected_publishes > 0 {
            ChannelHealthStatus::BackpressureWarning
        } else if drop_rate_permille > self.config.warn_drop_rate_permille {
            ChannelHealthStatus::ElevatedDropRate
        } else {
            ChannelHealthStatus::Healthy
        };

        Ok(AuditSummary {
            publish_attempts,
            publish_committed,
            overwrite_unconsumed_drops,
            backpressure_rejected_publishes,
            validation_rejected_publishes,
            audio_acquires,
            audio_swaps,
            audio_noop_reads,
            reclaim_cycles,
            reclaim_dropped_objects,
            reclaim_dropped_bytes,
            pending_reclaim_entries,
            pending_reclaim_bytes,
            drop_rate_permille,
            swap_hit_rate_permille,
            health_status,
        })
    }

    pub fn audit_conformance(&self) -> Result<SpecConformanceReport, BufferSpecError> {
        let control_snapshot = self.control.load_snapshot()?;
        let audio_observed_epoch = self.audio_observed_epoch();
        let audio_completed_epoch = self.audio_completed_epoch();
        let audit_summary = self.audit_summary()?;
        let recent_conflicts = self.recent_conflict_records()?;
        let guard_violations = self.audio_drop_guard_violations.load(Ordering::Relaxed);
        let mut violations = Vec::new();

        if let Err(err) = control_snapshot.verify_distinct_slots() {
            violations.push(SpecViolation {
                code: "W61-SLOT-MUTEX".to_string(),
                severity: SpecViolationSeverity::Critical,
                message: err.to_string(),
            });
        }
        if guard_violations > 0 {
            violations.push(SpecViolation {
                code: "W61-AUDIO-WAITFREE".to_string(),
                severity: SpecViolationSeverity::Critical,
                message: format!(
                    "音频线程检测到 {} 次非预期锁竞争或析构违例",
                    guard_violations
                ),
            });
        }
        if audio_completed_epoch > audio_observed_epoch
            || audio_observed_epoch > control_snapshot.publish_epoch
        {
            violations.push(SpecViolation {
                code: "W61-EPOCH-MONO".to_string(),
                severity: SpecViolationSeverity::Critical,
                message: format!(
                    "代际单调性异常：已完成={}，已观测={}，已发布={}",
                    audio_completed_epoch, audio_observed_epoch, control_snapshot.publish_epoch
                ),
            });
        }
        if audit_summary.backpressure_rejected_publishes > 0 {
            violations.push(SpecViolation {
                code: "W61-RECLAIM-BACKPRESSURE".to_string(),
                severity: SpecViolationSeverity::Warning,
                message: format!(
                    "延迟回收队列累计触发 {} 次背压拒绝，请检查界面帧回收频率",
                    audit_summary.backpressure_rejected_publishes
                ),
            });
        }
        if audit_summary.drop_rate_permille > self.config.warn_drop_rate_permille {
            violations.push(SpecViolation {
                code: "W61-DROP-RATE".to_string(),
                severity: SpecViolationSeverity::Warning,
                message: format!(
                    "发布丢弃率 {}‰ 高于告警阈值 {}‰",
                    audit_summary.drop_rate_permille, self.config.warn_drop_rate_permille
                ),
            });
        }

        let has_critical = violations
            .iter()
            .any(|v| v.severity == SpecViolationSeverity::Critical);

        Ok(SpecConformanceReport {
            mode: self.config.mode,
            passed: !has_critical,
            violations,
            control_snapshot,
            audio_observed_epoch,
            audio_completed_epoch,
            audit_summary,
            recent_conflicts,
        })
    }
}

#[cfg(test)]
mod tests;
