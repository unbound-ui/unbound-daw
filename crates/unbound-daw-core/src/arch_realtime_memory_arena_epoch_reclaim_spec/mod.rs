use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArenaError {
    InvalidConfig {
        reason: String,
    },
    ArenaNotFound {
        arena_id: u32,
    },
    ArenaAlreadyExists {
        arena_id: u32,
    },
    ArenaExhausted {
        arena_id: u32,
        capacity: usize,
    },
    InvalidSlotIndex {
        arena_id: u32,
        slot_index: usize,
        capacity: usize,
    },
    StaleHandle {
        arena_id: u32,
        slot_index: usize,
        expected_rev: u64,
        actual_rev: u64,
    },
    DoubleFree {
        arena_id: u32,
        slot_index: usize,
    },
    SlotNotAllocated {
        arena_id: u32,
        slot_index: usize,
    },
    PayloadTooLarge {
        size_bytes: usize,
        max_slot_bytes: usize,
    },
    AlignmentViolation {
        alignment: usize,
    },
    ReaderNotFound {
        reader_id: u32,
    },
    ReaderAlreadyRegistered {
        reader_id: u32,
    },
    ReaderAlreadyPinned {
        reader_id: u32,
    },
    ReaderNotPinned {
        reader_id: u32,
    },
    ReaderLimitExceeded {
        max_readers: usize,
    },
    RetireQueueFull {
        capacity: usize,
    },
    RetireHandleDuplicate {
        arena_id: u32,
        slot_index: usize,
        revision: u64,
    },
    InvalidEpochTransition {
        current_epoch: u64,
        requested_epoch: u64,
    },
    ZeroAllocViolation {
        thread_name: String,
        op_kind: String,
        bytes: usize,
    },
    InvalidPhaseTransition {
        from: String,
        to: String,
    },
    ThresholdOrderInvalid {
        reason: String,
    },
    AlertNotFound {
        alert_id: u64,
    },
    BudgetExceeded {
        callback_id: u64,
        elapsed_ns: u64,
        budget_ns: u64,
    },
    InternalInvariant {
        detail: String,
    },
}

impl fmt::Display for ArenaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ArenaError::InvalidConfig { reason } => {
                write!(f, "竞技场配置无效：{reason}")
            }
            ArenaError::ArenaNotFound { arena_id } => {
                write!(f, "未找到编号为 {arena_id} 的内存竞技场")
            }
            ArenaError::ArenaAlreadyExists { arena_id } => {
                write!(f, "编号为 {arena_id} 的内存竞技场已存在")
            }
            ArenaError::ArenaExhausted { arena_id, capacity } => {
                write!(f, "内存竞技场 {arena_id} 已耗尽，总槽位容量为 {capacity}")
            }
            ArenaError::InvalidSlotIndex {
                arena_id,
                slot_index,
                capacity,
            } => {
                write!(
                    f,
                    "竞技场 {arena_id} 的槽位索引 {slot_index} 越界，有效范围为 0..{capacity}"
                )
            }
            ArenaError::StaleHandle {
                arena_id,
                slot_index,
                expected_rev,
                actual_rev,
            } => {
                write!(
                    f,
                    "竞技场 {arena_id} 槽位 {slot_index} 句柄已失效，期望修订号 {expected_rev}，实际为 {actual_rev}"
                )
            }
            ArenaError::DoubleFree {
                arena_id,
                slot_index,
            } => {
                write!(f, "竞技场 {arena_id} 槽位 {slot_index} 发生重复释放")
            }
            ArenaError::SlotNotAllocated {
                arena_id,
                slot_index,
            } => {
                write!(
                    f,
                    "竞技场 {arena_id} 槽位 {slot_index} 当前未处于已分配状态"
                )
            }
            ArenaError::PayloadTooLarge {
                size_bytes,
                max_slot_bytes,
            } => {
                write!(
                    f,
                    "请求负载大小 {size_bytes} 字节超过单槽位上限 {max_slot_bytes} 字节"
                )
            }
            ArenaError::AlignmentViolation { alignment } => {
                write!(f, "内存对齐值 {alignment} 非法，必须为非零的二次幂")
            }
            ArenaError::ReaderNotFound { reader_id } => {
                write!(f, "未找到编号为 {reader_id} 的音频读取线程")
            }
            ArenaError::ReaderAlreadyRegistered { reader_id } => {
                write!(f, "编号为 {reader_id} 的音频读取线程已注册")
            }
            ArenaError::ReaderAlreadyPinned { reader_id } => {
                write!(f, "音频读取线程 {reader_id} 已经处于固定纪元状态")
            }
            ArenaError::ReaderNotPinned { reader_id } => {
                write!(f, "音频读取线程 {reader_id} 当前未处于固定纪元状态")
            }
            ArenaError::ReaderLimitExceeded { max_readers } => {
                write!(f, "已超过最大并发读取线程数量上限 {max_readers}")
            }
            ArenaError::RetireQueueFull { capacity } => {
                write!(f, "延迟退场回收队列已满，容量上限为 {capacity}")
            }
            ArenaError::RetireHandleDuplicate {
                arena_id,
                slot_index,
                revision,
            } => {
                write!(
                    f,
                    "句柄（竞技场 {arena_id}，槽位 {slot_index}，修订号 {revision}）已在退场队列中"
                )
            }
            ArenaError::InvalidEpochTransition {
                current_epoch,
                requested_epoch,
            } => {
                write!(
                    f,
                    "纪元推进非法：当前纪元为 {current_epoch}，目标纪元 {requested_epoch} 不得回退"
                )
            }
            ArenaError::ZeroAllocViolation {
                thread_name,
                op_kind,
                bytes,
            } => {
                write!(
                    f,
                    "零堆分配违规：线程 {thread_name} 在实时阶段执行了 {op_kind}（{bytes} 字节）"
                )
            }
            ArenaError::InvalidPhaseTransition { from, to } => {
                write!(f, "线程执行阶段切换非法：无法从 {from} 切换至 {to}")
            }
            ArenaError::ThresholdOrderInvalid { reason } => {
                write!(f, "背压阈值顺序非法：{reason}")
            }
            ArenaError::AlertNotFound { alert_id } => {
                write!(f, "未找到编号为 {alert_id} 的背压告警记录")
            }
            ArenaError::BudgetExceeded {
                callback_id,
                elapsed_ns,
                budget_ns,
            } => {
                write!(
                    f,
                    "音频回调 {callback_id} 超出时间预算：耗时 {elapsed_ns} 纳秒，预算 {budget_ns} 纳秒"
                )
            }
            ArenaError::InternalInvariant { detail } => {
                write!(f, "内部不变量校验失败：{detail}")
            }
        }
    }
}

impl std::error::Error for ArenaError {}

pub type ArenaResult<T> = Result<T, ArenaError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SizeClass {
    Tiny64,
    Small256,
    Medium1K,
    Large4K,
    Block16K,
    Jumbo64K,
}

impl SizeClass {
    pub fn slot_bytes(self) -> usize {
        match self {
            SizeClass::Tiny64 => 64,
            SizeClass::Small256 => 256,
            SizeClass::Medium1K => 1024,
            SizeClass::Large4K => 4096,
            SizeClass::Block16K => 16384,
            SizeClass::Jumbo64K => 65536,
        }
    }

    pub fn recommended_alignment(self) -> usize {
        match self {
            SizeClass::Tiny64 | SizeClass::Small256 => 64,
            SizeClass::Medium1K | SizeClass::Large4K => 64,
            SizeClass::Block16K | SizeClass::Jumbo64K => 128,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            SizeClass::Tiny64 => "超小槽位(64B)",
            SizeClass::Small256 => "小槽位(256B)",
            SizeClass::Medium1K => "中槽位(1KB)",
            SizeClass::Large4K => "大槽位(4KB)",
            SizeClass::Block16K => "块槽位(16KB)",
            SizeClass::Jumbo64K => "巨型槽位(64KB)",
        }
    }

    pub fn select_for_bytes(size_bytes: usize) -> Option<SizeClass> {
        if size_bytes <= 64 {
            Some(SizeClass::Tiny64)
        } else if size_bytes <= 256 {
            Some(SizeClass::Small256)
        } else if size_bytes <= 1024 {
            Some(SizeClass::Medium1K)
        } else if size_bytes <= 4096 {
            Some(SizeClass::Large4K)
        } else if size_bytes <= 16384 {
            Some(SizeClass::Block16K)
        } else if size_bytes <= 65536 {
            Some(SizeClass::Jumbo64K)
        } else {
            None
        }
    }

    pub fn all_classes() -> [SizeClass; 6] {
        [
            SizeClass::Tiny64,
            SizeClass::Small256,
            SizeClass::Medium1K,
            SizeClass::Large4K,
            SizeClass::Block16K,
            SizeClass::Jumbo64K,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SlotState {
    Free,
    Allocated,
    PendingRetire,
    Quarantined,
}

impl SlotState {
    pub fn label_zh(self) -> &'static str {
        match self {
            SlotState::Free => "空闲",
            SlotState::Allocated => "已分配",
            SlotState::PendingRetire => "待回收",
            SlotState::Quarantined => "隔离观察",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SlotHandle {
    pub arena_id: u32,
    pub slot_index: usize,
    pub revision: u64,
    pub size_class: SizeClass,
}

impl SlotHandle {
    pub fn new(arena_id: u32, slot_index: usize, revision: u64, size_class: SizeClass) -> Self {
        Self {
            arena_id,
            slot_index,
            revision,
            size_class,
        }
    }

    pub fn key(self) -> (u32, usize, u64) {
        (self.arena_id, self.slot_index, self.revision)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotDescriptor {
    pub index: usize,
    pub state: SlotState,
    pub revision: u64,
    pub payload_bytes: usize,
    pub tag_id: u32,
    pub alloc_epoch: u64,
    pub retire_epoch: Option<u64>,
    pub last_reclaimed_epoch: Option<u64>,
    pub alloc_count: u64,
    pub owner_tag: String,
}

impl SlotDescriptor {
    fn new_free(index: usize) -> Self {
        Self {
            index,
            state: SlotState::Free,
            revision: 1,
            payload_bytes: 0,
            tag_id: 0,
            alloc_epoch: 0,
            retire_epoch: None,
            last_reclaimed_epoch: None,
            alloc_count: 0,
            owner_tag: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArenaConfig {
    pub arena_id: u32,
    pub name: String,
    pub size_class: SizeClass,
    pub slot_count: usize,
    pub alignment_bytes: usize,
    pub cache_line_pad_bytes: usize,
    pub guard_bytes: usize,
    pub enable_quarantine: bool,
}

impl ArenaConfig {
    pub fn validate(&self) -> ArenaResult<()> {
        if self.name.trim().is_empty() {
            return Err(ArenaError::InvalidConfig {
                reason: "竞技场名称不能为空".to_string(),
            });
        }
        if self.slot_count == 0 {
            return Err(ArenaError::InvalidConfig {
                reason: "槽位数量必须大于零".to_string(),
            });
        }
        if !self.alignment_bytes.is_power_of_two() || self.alignment_bytes == 0 {
            return Err(ArenaError::AlignmentViolation {
                alignment: self.alignment_bytes,
            });
        }
        if self.cache_line_pad_bytes > 0 && !self.cache_line_pad_bytes.is_power_of_two() {
            return Err(ArenaError::InvalidConfig {
                reason: "缓存行填充字节数必须为零或二次幂".to_string(),
            });
        }
        Ok(())
    }

    pub fn effective_stride_bytes(&self) -> usize {
        let raw = self
            .size_class
            .slot_bytes()
            .saturating_add(self.guard_bytes)
            .saturating_add(self.cache_line_pad_bytes);
        align_up(raw, self.alignment_bytes)
    }

    pub fn total_reserved_bytes(&self) -> usize {
        self.effective_stride_bytes()
            .saturating_mul(self.slot_count)
    }
}

fn align_up(value: usize, alignment: usize) -> usize {
    if alignment <= 1 {
        return value;
    }
    let mask = alignment - 1;
    (value.saturating_add(mask)) & !mask
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArenaMetrics {
    pub arena_id: u32,
    pub name: String,
    pub size_class: SizeClass,
    pub total_slots: usize,
    pub free_slots: usize,
    pub allocated_slots: usize,
    pub pending_retire_slots: usize,
    pub quarantined_slots: usize,
    pub high_water_slots: usize,
    pub peak_bytes_requested: usize,
    pub active_payload_bytes: usize,
    pub total_reserved_bytes: usize,
    pub internal_waste_bytes: usize,
    pub total_allocs: u64,
    pub total_retires: u64,
    pub total_reclaims: u64,
    pub total_failures: u64,
    pub utilization_ratio: f64,
    pub fragmentation_ratio: f64,
}

#[derive(Debug, Clone)]
pub struct FixedSlotArena {
    config: ArenaConfig,
    slots: Vec<SlotDescriptor>,
    free_stack: Vec<usize>,
    allocated_count: usize,
    pending_retire_count: usize,
    quarantined_count: usize,
    high_water_slots: usize,
    active_payload_bytes: usize,
    peak_bytes_requested: usize,
    total_allocs: u64,
    total_retires: u64,
    total_reclaims: u64,
    total_failures: u64,
}

impl FixedSlotArena {
    pub fn new(config: ArenaConfig) -> ArenaResult<Self> {
        config.validate()?;
        let mut slots = Vec::with_capacity(config.slot_count);
        let mut free_stack = Vec::with_capacity(config.slot_count);
        for idx in 0..config.slot_count {
            slots.push(SlotDescriptor::new_free(idx));
        }
        for idx in (0..config.slot_count).rev() {
            free_stack.push(idx);
        }
        Ok(Self {
            config,
            slots,
            free_stack,
            allocated_count: 0,
            pending_retire_count: 0,
            quarantined_count: 0,
            high_water_slots: 0,
            active_payload_bytes: 0,
            peak_bytes_requested: 0,
            total_allocs: 0,
            total_retires: 0,
            total_reclaims: 0,
            total_failures: 0,
        })
    }

    pub fn config(&self) -> &ArenaConfig {
        &self.config
    }

    pub fn arena_id(&self) -> u32 {
        self.config.arena_id
    }

    pub fn capacity(&self) -> usize {
        self.config.slot_count
    }

    pub fn free_count(&self) -> usize {
        self.free_stack.len()
    }

    pub fn occupied_count(&self) -> usize {
        self.allocated_count
            .saturating_add(self.pending_retire_count)
            .saturating_add(self.quarantined_count)
    }

    pub fn utilization_ratio(&self) -> f64 {
        if self.config.slot_count == 0 {
            return 0.0;
        }
        self.occupied_count() as f64 / self.config.slot_count as f64
    }

    pub fn allocate(
        &mut self,
        payload_bytes: usize,
        tag_id: u32,
        current_epoch: u64,
        owner_tag: &str,
    ) -> ArenaResult<SlotHandle> {
        let max_bytes = self.config.size_class.slot_bytes();
        if payload_bytes > max_bytes {
            self.total_failures = self.total_failures.saturating_add(1);
            return Err(ArenaError::PayloadTooLarge {
                size_bytes: payload_bytes,
                max_slot_bytes: max_bytes,
            });
        }
        let Some(slot_index) = self.free_stack.pop() else {
            self.total_failures = self.total_failures.saturating_add(1);
            return Err(ArenaError::ArenaExhausted {
                arena_id: self.config.arena_id,
                capacity: self.config.slot_count,
            });
        };
        let slot = match self.slots.get_mut(slot_index) {
            Some(s) => s,
            None => {
                self.total_failures = self.total_failures.saturating_add(1);
                return Err(ArenaError::InternalInvariant {
                    detail: format!("空闲栈弹出了越界槽位索引 {slot_index}"),
                });
            }
        };
        slot.state = SlotState::Allocated;
        slot.payload_bytes = payload_bytes;
        slot.tag_id = tag_id;
        slot.alloc_epoch = current_epoch;
        slot.retire_epoch = None;
        slot.alloc_count = slot.alloc_count.saturating_add(1);
        slot.owner_tag = owner_tag.to_string();
        let revision = slot.revision;

        self.allocated_count = self.allocated_count.saturating_add(1);
        self.active_payload_bytes = self.active_payload_bytes.saturating_add(payload_bytes);
        if self.active_payload_bytes > self.peak_bytes_requested {
            self.peak_bytes_requested = self.active_payload_bytes;
        }
        let occupied = self.occupied_count();
        if occupied > self.high_water_slots {
            self.high_water_slots = occupied;
        }
        self.total_allocs = self.total_allocs.saturating_add(1);

        Ok(SlotHandle::new(
            self.config.arena_id,
            slot_index,
            revision,
            self.config.size_class,
        ))
    }

    pub fn validate_handle(&self, handle: SlotHandle) -> ArenaResult<&SlotDescriptor> {
        if handle.arena_id != self.config.arena_id {
            return Err(ArenaError::ArenaNotFound {
                arena_id: handle.arena_id,
            });
        }
        let slot = self
            .slots
            .get(handle.slot_index)
            .ok_or(ArenaError::InvalidSlotIndex {
                arena_id: self.config.arena_id,
                slot_index: handle.slot_index,
                capacity: self.config.slot_count,
            })?;
        if slot.revision != handle.revision {
            return Err(ArenaError::StaleHandle {
                arena_id: self.config.arena_id,
                slot_index: handle.slot_index,
                expected_rev: handle.revision,
                actual_rev: slot.revision,
            });
        }
        Ok(slot)
    }

    pub fn mark_pending_retire(
        &mut self,
        handle: SlotHandle,
        retire_epoch: u64,
    ) -> ArenaResult<usize> {
        if handle.arena_id != self.config.arena_id {
            return Err(ArenaError::ArenaNotFound {
                arena_id: handle.arena_id,
            });
        }
        let slot = self
            .slots
            .get_mut(handle.slot_index)
            .ok_or(ArenaError::InvalidSlotIndex {
                arena_id: self.config.arena_id,
                slot_index: handle.slot_index,
                capacity: self.config.slot_count,
            })?;
        if slot.revision != handle.revision {
            self.total_failures = self.total_failures.saturating_add(1);
            return Err(ArenaError::StaleHandle {
                arena_id: self.config.arena_id,
                slot_index: handle.slot_index,
                expected_rev: handle.revision,
                actual_rev: slot.revision,
            });
        }
        match slot.state {
            SlotState::Free => {
                self.total_failures = self.total_failures.saturating_add(1);
                return Err(ArenaError::DoubleFree {
                    arena_id: self.config.arena_id,
                    slot_index: handle.slot_index,
                });
            }
            SlotState::PendingRetire | SlotState::Quarantined => {
                self.total_failures = self.total_failures.saturating_add(1);
                return Err(ArenaError::RetireHandleDuplicate {
                    arena_id: self.config.arena_id,
                    slot_index: handle.slot_index,
                    revision: handle.revision,
                });
            }
            SlotState::Allocated => {}
        }
        let payload = slot.payload_bytes;
        slot.state = SlotState::PendingRetire;
        slot.retire_epoch = Some(retire_epoch);
        self.allocated_count = self.allocated_count.saturating_sub(1);
        self.pending_retire_count = self.pending_retire_count.saturating_add(1);
        self.total_retires = self.total_retires.saturating_add(1);
        Ok(payload)
    }

    pub fn reclaim_slot(&mut self, handle: SlotHandle, reclaim_epoch: u64) -> ArenaResult<usize> {
        if handle.arena_id != self.config.arena_id {
            return Err(ArenaError::ArenaNotFound {
                arena_id: handle.arena_id,
            });
        }
        let slot = self
            .slots
            .get_mut(handle.slot_index)
            .ok_or(ArenaError::InvalidSlotIndex {
                arena_id: self.config.arena_id,
                slot_index: handle.slot_index,
                capacity: self.config.slot_count,
            })?;
        if slot.revision != handle.revision {
            self.total_failures = self.total_failures.saturating_add(1);
            return Err(ArenaError::StaleHandle {
                arena_id: self.config.arena_id,
                slot_index: handle.slot_index,
                expected_rev: handle.revision,
                actual_rev: slot.revision,
            });
        }
        match slot.state {
            SlotState::PendingRetire => {
                self.pending_retire_count = self.pending_retire_count.saturating_sub(1);
            }
            SlotState::Quarantined => {
                self.quarantined_count = self.quarantined_count.saturating_sub(1);
            }
            SlotState::Allocated => {
                self.total_failures = self.total_failures.saturating_add(1);
                return Err(ArenaError::SlotNotAllocated {
                    arena_id: self.config.arena_id,
                    slot_index: handle.slot_index,
                });
            }
            SlotState::Free => {
                self.total_failures = self.total_failures.saturating_add(1);
                return Err(ArenaError::DoubleFree {
                    arena_id: self.config.arena_id,
                    slot_index: handle.slot_index,
                });
            }
        }
        let reclaimed_bytes = slot.payload_bytes;
        slot.state = SlotState::Free;
        slot.revision = slot.revision.saturating_add(1);
        slot.payload_bytes = 0;
        slot.tag_id = 0;
        slot.retire_epoch = None;
        slot.last_reclaimed_epoch = Some(reclaim_epoch);
        slot.owner_tag.clear();
        self.active_payload_bytes = self.active_payload_bytes.saturating_sub(reclaimed_bytes);
        self.free_stack.push(handle.slot_index);
        self.total_reclaims = self.total_reclaims.saturating_add(1);
        Ok(reclaimed_bytes)
    }

    pub fn quarantine_slot(&mut self, handle: SlotHandle) -> ArenaResult<()> {
        if handle.arena_id != self.config.arena_id {
            return Err(ArenaError::ArenaNotFound {
                arena_id: handle.arena_id,
            });
        }
        let slot = self
            .slots
            .get_mut(handle.slot_index)
            .ok_or(ArenaError::InvalidSlotIndex {
                arena_id: self.config.arena_id,
                slot_index: handle.slot_index,
                capacity: self.config.slot_count,
            })?;
        if slot.revision != handle.revision {
            return Err(ArenaError::StaleHandle {
                arena_id: self.config.arena_id,
                slot_index: handle.slot_index,
                expected_rev: handle.revision,
                actual_rev: slot.revision,
            });
        }
        if slot.state != SlotState::PendingRetire {
            return Err(ArenaError::InvalidPhaseTransition {
                from: slot.state.label_zh().to_string(),
                to: SlotState::Quarantined.label_zh().to_string(),
            });
        }
        slot.state = SlotState::Quarantined;
        self.pending_retire_count = self.pending_retire_count.saturating_sub(1);
        self.quarantined_count = self.quarantined_count.saturating_add(1);
        Ok(())
    }

    pub fn slot_descriptor(&self, slot_index: usize) -> Option<&SlotDescriptor> {
        self.slots.get(slot_index)
    }

    pub fn metrics(&self) -> ArenaMetrics {
        let total_reserved = self.config.total_reserved_bytes();
        let active_stride_bytes = self
            .occupied_count()
            .saturating_mul(self.config.effective_stride_bytes());
        let internal_waste = active_stride_bytes.saturating_sub(self.active_payload_bytes);
        let fragmentation_ratio = if active_stride_bytes == 0 {
            0.0
        } else {
            internal_waste as f64 / active_stride_bytes as f64
        };
        ArenaMetrics {
            arena_id: self.config.arena_id,
            name: self.config.name.clone(),
            size_class: self.config.size_class,
            total_slots: self.config.slot_count,
            free_slots: self.free_stack.len(),
            allocated_slots: self.allocated_count,
            pending_retire_slots: self.pending_retire_count,
            quarantined_slots: self.quarantined_count,
            high_water_slots: self.high_water_slots,
            peak_bytes_requested: self.peak_bytes_requested,
            active_payload_bytes: self.active_payload_bytes,
            total_reserved_bytes: total_reserved,
            internal_waste_bytes: internal_waste,
            total_allocs: self.total_allocs,
            total_retires: self.total_retires,
            total_reclaims: self.total_reclaims,
            total_failures: self.total_failures,
            utilization_ratio: self.utilization_ratio(),
            fragmentation_ratio,
        }
    }

    pub fn audit_invariants(&self) -> ArenaResult<()> {
        let mut free_seen = 0usize;
        let mut alloc_seen = 0usize;
        let mut pending_seen = 0usize;
        let mut quarantined_seen = 0usize;
        for slot in &self.slots {
            match slot.state {
                SlotState::Free => free_seen = free_seen.saturating_add(1),
                SlotState::Allocated => alloc_seen = alloc_seen.saturating_add(1),
                SlotState::PendingRetire => pending_seen = pending_seen.saturating_add(1),
                SlotState::Quarantined => quarantined_seen = quarantined_seen.saturating_add(1),
            }
        }
        if free_seen != self.free_stack.len() {
            return Err(ArenaError::InternalInvariant {
                detail: format!(
                    "空闲槽位计数不一致：扫描得到 {free_seen}，空闲栈长度为 {}",
                    self.free_stack.len()
                ),
            });
        }
        if alloc_seen != self.allocated_count
            || pending_seen != self.pending_retire_count
            || quarantined_seen != self.quarantined_count
        {
            return Err(ArenaError::InternalInvariant {
                detail: "槽位状态分项计数与实际状态表不一致".to_string(),
            });
        }
        let mut unique = BTreeSet::new();
        for &idx in &self.free_stack {
            if !unique.insert(idx) {
                return Err(ArenaError::InternalInvariant {
                    detail: format!("空闲栈存在重复槽位索引 {idx}"),
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default)]
pub struct ArenaPool {
    arenas: BTreeMap<u32, FixedSlotArena>,
    class_index: BTreeMap<SizeClass, Vec<u32>>,
}

impl ArenaPool {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_arena(&mut self, config: ArenaConfig) -> ArenaResult<()> {
        if self.arenas.contains_key(&config.arena_id) {
            return Err(ArenaError::ArenaAlreadyExists {
                arena_id: config.arena_id,
            });
        }
        let size_class = config.size_class;
        let arena_id = config.arena_id;
        let arena = FixedSlotArena::new(config)?;
        self.arenas.insert(arena_id, arena);
        self.class_index
            .entry(size_class)
            .or_default()
            .push(arena_id);
        Ok(())
    }

    pub fn arena_count(&self) -> usize {
        self.arenas.len()
    }

    pub fn get_arena(&self, arena_id: u32) -> ArenaResult<&FixedSlotArena> {
        self.arenas
            .get(&arena_id)
            .ok_or(ArenaError::ArenaNotFound { arena_id })
    }

    pub fn get_arena_mut(&mut self, arena_id: u32) -> ArenaResult<&mut FixedSlotArena> {
        self.arenas
            .get_mut(&arena_id)
            .ok_or(ArenaError::ArenaNotFound { arena_id })
    }

    pub fn allocate_auto(
        &mut self,
        payload_bytes: usize,
        tag_id: u32,
        current_epoch: u64,
        owner_tag: &str,
    ) -> ArenaResult<SlotHandle> {
        let preferred =
            SizeClass::select_for_bytes(payload_bytes).ok_or(ArenaError::PayloadTooLarge {
                size_bytes: payload_bytes,
                max_slot_bytes: SizeClass::Jumbo64K.slot_bytes(),
            })?;
        let classes = SizeClass::all_classes();
        let mut started = false;
        let mut last_exhausted: Option<ArenaError> = None;
        for class in classes {
            if class == preferred {
                started = true;
            }
            if !started {
                continue;
            }
            if let Some(ids) = self.class_index.get(&class) {
                for &id in ids {
                    if let Some(arena) = self.arenas.get_mut(&id) {
                        match arena.allocate(payload_bytes, tag_id, current_epoch, owner_tag) {
                            Ok(handle) => return Ok(handle),
                            Err(err @ ArenaError::ArenaExhausted { .. }) => {
                                last_exhausted = Some(err);
                            }
                            Err(err) => return Err(err),
                        }
                    }
                }
            }
        }
        Err(last_exhausted.unwrap_or(ArenaError::PayloadTooLarge {
            size_bytes: payload_bytes,
            max_slot_bytes: preferred.slot_bytes(),
        }))
    }

    pub fn all_metrics(&self) -> Vec<ArenaMetrics> {
        self.arenas.values().map(FixedSlotArena::metrics).collect()
    }

    pub fn aggregate_utilization(&self) -> f64 {
        let mut total = 0usize;
        let mut occupied = 0usize;
        for arena in self.arenas.values() {
            total = total.saturating_add(arena.capacity());
            occupied = occupied.saturating_add(arena.occupied_count());
        }
        if total == 0 {
            return 0.0;
        }
        occupied as f64 / total as f64
    }

    pub fn total_reserved_bytes(&self) -> usize {
        self.arenas
            .values()
            .map(|a| a.config().total_reserved_bytes())
            .fold(0usize, usize::saturating_add)
    }

    pub fn audit_all(&self) -> ArenaResult<()> {
        for arena in self.arenas.values() {
            arena.audit_invariants()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ReaderRole {
    AudioCallback,
    AuxBusProcessor,
    MidiScheduler,
    MeterTap,
    SnapshotExporter,
}

impl ReaderRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            ReaderRole::AudioCallback => "主音频回调",
            ReaderRole::AuxBusProcessor => "辅助总线处理",
            ReaderRole::MidiScheduler => "MIDI调度器",
            ReaderRole::MeterTap => "电平表采样",
            ReaderRole::SnapshotExporter => "状态快照导出",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReaderRecord {
    pub reader_id: u32,
    pub name: String,
    pub role: ReaderRole,
    pub pinned_epoch: Option<u64>,
    pub enter_timestamp_ns: Option<u64>,
    pub last_exit_timestamp_ns: Option<u64>,
    pub callback_budget_ns: u64,
    pub total_pins: u64,
    pub max_hold_ns: u64,
    pub overrun_count: u64,
    pub last_callback_id: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StalledReaderInfo {
    pub reader_id: u32,
    pub name: String,
    pub pinned_epoch: u64,
    pub epoch_lag: u64,
    pub held_ns: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpochRegistryConfig {
    pub max_readers: usize,
    pub grace_period_epochs: u64,
    pub stall_epoch_lag_threshold: u64,
    pub stall_duration_ns_threshold: u64,
}

impl Default for EpochRegistryConfig {
    fn default() -> Self {
        Self {
            max_readers: 32,
            grace_period_epochs: 2,
            stall_epoch_lag_threshold: 16,
            stall_duration_ns_threshold: 5_000_000,
        }
    }
}

#[derive(Debug, Clone)]
pub struct EpochRegistry {
    config: EpochRegistryConfig,
    global_epoch: u64,
    readers: BTreeMap<u32, ReaderRecord>,
    epoch_advance_count: u64,
    total_callback_overruns: u64,
    next_callback_id: u64,
}

impl EpochRegistry {
    pub fn new(config: EpochRegistryConfig) -> ArenaResult<Self> {
        if config.max_readers == 0 {
            return Err(ArenaError::InvalidConfig {
                reason: "最大读取线程数必须大于零".to_string(),
            });
        }
        if config.grace_period_epochs == 0 {
            return Err(ArenaError::InvalidConfig {
                reason: "纪元宽限期必须至少为 1".to_string(),
            });
        }
        Ok(Self {
            config,
            global_epoch: 1,
            readers: BTreeMap::new(),
            epoch_advance_count: 0,
            total_callback_overruns: 0,
            next_callback_id: 1,
        })
    }

    pub fn global_epoch(&self) -> u64 {
        self.global_epoch
    }

    pub fn config(&self) -> &EpochRegistryConfig {
        &self.config
    }

    pub fn register_reader(
        &mut self,
        reader_id: u32,
        name: &str,
        role: ReaderRole,
        callback_budget_ns: u64,
    ) -> ArenaResult<()> {
        if self.readers.contains_key(&reader_id) {
            return Err(ArenaError::ReaderAlreadyRegistered { reader_id });
        }
        if self.readers.len() >= self.config.max_readers {
            return Err(ArenaError::ReaderLimitExceeded {
                max_readers: self.config.max_readers,
            });
        }
        if name.trim().is_empty() {
            return Err(ArenaError::InvalidConfig {
                reason: "读取线程名称不能为空".to_string(),
            });
        }
        self.readers.insert(
            reader_id,
            ReaderRecord {
                reader_id,
                name: name.to_string(),
                role,
                pinned_epoch: None,
                enter_timestamp_ns: None,
                last_exit_timestamp_ns: None,
                callback_budget_ns,
                total_pins: 0,
                max_hold_ns: 0,
                overrun_count: 0,
                last_callback_id: 0,
            },
        );
        Ok(())
    }

    pub fn unregister_reader(&mut self, reader_id: u32) -> ArenaResult<ReaderRecord> {
        let record = self
            .readers
            .get(&reader_id)
            .ok_or(ArenaError::ReaderNotFound { reader_id })?;
        if record.pinned_epoch.is_some() {
            return Err(ArenaError::ReaderAlreadyPinned { reader_id });
        }
        self.readers
            .remove(&reader_id)
            .ok_or(ArenaError::ReaderNotFound { reader_id })
    }

    pub fn enter_callback(&mut self, reader_id: u32, timestamp_ns: u64) -> ArenaResult<(u64, u64)> {
        let epoch = self.global_epoch;
        let callback_id = self.next_callback_id;
        let reader = self
            .readers
            .get_mut(&reader_id)
            .ok_or(ArenaError::ReaderNotFound { reader_id })?;
        if reader.pinned_epoch.is_some() {
            return Err(ArenaError::ReaderAlreadyPinned { reader_id });
        }
        reader.pinned_epoch = Some(epoch);
        reader.enter_timestamp_ns = Some(timestamp_ns);
        reader.total_pins = reader.total_pins.saturating_add(1);
        reader.last_callback_id = callback_id;
        self.next_callback_id = self.next_callback_id.saturating_add(1);
        Ok((callback_id, epoch))
    }

    pub fn exit_callback(&mut self, reader_id: u32, timestamp_ns: u64) -> ArenaResult<(u64, bool)> {
        let reader = self
            .readers
            .get_mut(&reader_id)
            .ok_or(ArenaError::ReaderNotFound { reader_id })?;
        if reader.pinned_epoch.is_none() {
            return Err(ArenaError::ReaderNotPinned { reader_id });
        }
        let held_ns = match reader.enter_timestamp_ns {
            Some(enter_ns) => timestamp_ns.saturating_sub(enter_ns),
            None => 0,
        };
        if held_ns > reader.max_hold_ns {
            reader.max_hold_ns = held_ns;
        }
        let overrun = reader.callback_budget_ns > 0 && held_ns > reader.callback_budget_ns;
        if overrun {
            reader.overrun_count = reader.overrun_count.saturating_add(1);
            self.total_callback_overruns = self.total_callback_overruns.saturating_add(1);
        }
        reader.pinned_epoch = None;
        reader.enter_timestamp_ns = None;
        reader.last_exit_timestamp_ns = Some(timestamp_ns);
        Ok((held_ns, overrun))
    }

    pub fn advance_epoch(&mut self) -> u64 {
        self.global_epoch = self.global_epoch.saturating_add(1);
        self.epoch_advance_count = self.epoch_advance_count.saturating_add(1);
        self.global_epoch
    }

    pub fn advance_epoch_to(&mut self, target_epoch: u64) -> ArenaResult<u64> {
        if target_epoch < self.global_epoch {
            return Err(ArenaError::InvalidEpochTransition {
                current_epoch: self.global_epoch,
                requested_epoch: target_epoch,
            });
        }
        let delta = target_epoch.saturating_sub(self.global_epoch);
        self.global_epoch = target_epoch;
        self.epoch_advance_count = self.epoch_advance_count.saturating_add(delta);
        Ok(self.global_epoch)
    }

    pub fn min_active_epoch(&self) -> Option<u64> {
        self.readers.values().filter_map(|r| r.pinned_epoch).min()
    }

    pub fn active_reader_count(&self) -> usize {
        self.readers
            .values()
            .filter(|r| r.pinned_epoch.is_some())
            .count()
    }

    pub fn safe_reclaim_watermark(&self) -> u64 {
        let grace_cap = self
            .global_epoch
            .saturating_sub(self.config.grace_period_epochs);
        match self.min_active_epoch() {
            Some(min_pinned) => {
                let reader_cap = min_pinned.saturating_sub(1);
                if reader_cap < grace_cap {
                    reader_cap
                } else {
                    grace_cap
                }
            }
            None => grace_cap,
        }
    }

    pub fn detect_stalled_readers(&self, now_ns: u64) -> Vec<StalledReaderInfo> {
        let mut stalled = Vec::new();
        for reader in self.readers.values() {
            if let Some(pinned) = reader.pinned_epoch {
                let epoch_lag = self.global_epoch.saturating_sub(pinned);
                let held_ns = reader
                    .enter_timestamp_ns
                    .map(|t| now_ns.saturating_sub(t))
                    .unwrap_or(0);
                if epoch_lag >= self.config.stall_epoch_lag_threshold
                    || held_ns >= self.config.stall_duration_ns_threshold
                {
                    stalled.push(StalledReaderInfo {
                        reader_id: reader.reader_id,
                        name: reader.name.clone(),
                        pinned_epoch: pinned,
                        epoch_lag,
                        held_ns,
                    });
                }
            }
        }
        stalled
    }

    pub fn reader_record(&self, reader_id: u32) -> Option<&ReaderRecord> {
        self.readers.get(&reader_id)
    }

    pub fn all_readers(&self) -> Vec<&ReaderRecord> {
        self.readers.values().collect()
    }

    pub fn total_callback_overruns(&self) -> u64 {
        self.total_callback_overruns
    }

    pub fn epoch_advance_count(&self) -> u64 {
        self.epoch_advance_count
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RetirePriority {
    Background,
    Normal,
    Urgent,
    Critical,
}

impl RetirePriority {
    pub fn label_zh(self) -> &'static str {
        match self {
            RetirePriority::Background => "后台回收",
            RetirePriority::Normal => "常规回收",
            RetirePriority::Urgent => "紧急回收",
            RetirePriority::Critical => "关键回收",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetiredItem {
    pub handle: SlotHandle,
    pub retire_epoch: u64,
    pub payload_bytes: usize,
    pub priority: RetirePriority,
    pub estimated_drop_cost_ns: u64,
    pub reason: String,
    pub enqueue_seq: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReclaimBatchSummary {
    pub safe_watermark: u64,
    pub items_reclaimed: usize,
    pub bytes_reclaimed: usize,
    pub drop_cost_ns_total: u64,
    pub remaining_pending: usize,
    pub max_latency_epochs: u64,
    pub p95_latency_epochs: u64,
    pub quarantined_items: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetireQueueConfig {
    pub max_pending_items: usize,
    pub default_batch_limit: usize,
    pub max_drop_cost_budget_ns: u64,
    pub latency_sample_cap: usize,
}

impl Default for RetireQueueConfig {
    fn default() -> Self {
        Self {
            max_pending_items: 4096,
            default_batch_limit: 128,
            max_drop_cost_budget_ns: 2_000_000,
            latency_sample_cap: 512,
        }
    }
}

#[derive(Debug, Clone)]
pub struct RetireQueue {
    config: RetireQueueConfig,
    items: Vec<RetiredItem>,
    seen_keys: BTreeSet<(u32, usize, u64)>,
    next_seq: u64,
    total_enqueued: u64,
    total_reclaimed: u64,
    total_bytes_reclaimed: u64,
    overflow_rejects: u64,
    latency_samples: Vec<u64>,
}

impl RetireQueue {
    pub fn new(config: RetireQueueConfig) -> ArenaResult<Self> {
        if config.max_pending_items == 0 {
            return Err(ArenaError::InvalidConfig {
                reason: "退场队列最大容量必须大于零".to_string(),
            });
        }
        if config.default_batch_limit == 0 {
            return Err(ArenaError::InvalidConfig {
                reason: "默认单批回收数量必须大于零".to_string(),
            });
        }
        Ok(Self {
            config,
            items: Vec::new(),
            seen_keys: BTreeSet::new(),
            next_seq: 1,
            total_enqueued: 0,
            total_reclaimed: 0,
            total_bytes_reclaimed: 0,
            overflow_rejects: 0,
            latency_samples: Vec::new(),
        })
    }

    pub fn config(&self) -> &RetireQueueConfig {
        &self.config
    }

    pub fn pending_count(&self) -> usize {
        self.items.len()
    }

    pub fn pending_bytes(&self) -> usize {
        self.items
            .iter()
            .map(|i| i.payload_bytes)
            .fold(0usize, usize::saturating_add)
    }

    pub fn utilization_ratio(&self) -> f64 {
        if self.config.max_pending_items == 0 {
            return 0.0;
        }
        self.items.len() as f64 / self.config.max_pending_items as f64
    }

    pub fn enqueue(
        &mut self,
        handle: SlotHandle,
        retire_epoch: u64,
        payload_bytes: usize,
        priority: RetirePriority,
        estimated_drop_cost_ns: u64,
        reason: &str,
    ) -> ArenaResult<u64> {
        if self.items.len() >= self.config.max_pending_items {
            self.overflow_rejects = self.overflow_rejects.saturating_add(1);
            return Err(ArenaError::RetireQueueFull {
                capacity: self.config.max_pending_items,
            });
        }
        let key = handle.key();
        if self.seen_keys.contains(&key) {
            return Err(ArenaError::RetireHandleDuplicate {
                arena_id: handle.arena_id,
                slot_index: handle.slot_index,
                revision: handle.revision,
            });
        }
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        self.seen_keys.insert(key);
        self.items.push(RetiredItem {
            handle,
            retire_epoch,
            payload_bytes,
            priority,
            estimated_drop_cost_ns,
            reason: reason.to_string(),
            enqueue_seq: seq,
        });
        self.total_enqueued = self.total_enqueued.saturating_add(1);
        Ok(seq)
    }

    pub fn drain_ready(
        &mut self,
        safe_watermark: u64,
        current_epoch: u64,
        batch_limit: Option<usize>,
    ) -> Vec<RetiredItem> {
        let limit = batch_limit.unwrap_or(self.config.default_batch_limit);
        let mut candidate_indices: Vec<usize> = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(idx, item)| {
                if item.retire_epoch <= safe_watermark {
                    Some(idx)
                } else {
                    None
                }
            })
            .collect();
        candidate_indices.sort_by(|&a, &b| {
            let ia = &self.items[a];
            let ib = &self.items[b];
            ib.priority
                .cmp(&ia.priority)
                .then_with(|| ia.retire_epoch.cmp(&ib.retire_epoch))
                .then_with(|| ia.enqueue_seq.cmp(&ib.enqueue_seq))
        });

        let mut picked = BTreeSet::new();
        let mut cost_acc = 0u64;
        for idx in candidate_indices {
            if picked.len() >= limit {
                break;
            }
            let item = &self.items[idx];
            if self.config.max_drop_cost_budget_ns > 0
                && !picked.is_empty()
                && cost_acc.saturating_add(item.estimated_drop_cost_ns)
                    > self.config.max_drop_cost_budget_ns
            {
                break;
            }
            cost_acc = cost_acc.saturating_add(item.estimated_drop_cost_ns);
            picked.insert(idx);
        }

        let mut drained = Vec::with_capacity(picked.len());
        let mut kept = Vec::with_capacity(self.items.len().saturating_sub(picked.len()));
        let old_items = std::mem::take(&mut self.items);
        for (idx, item) in old_items.into_iter().enumerate() {
            if picked.contains(&idx) {
                self.seen_keys.remove(&item.handle.key());
                let latency = current_epoch.saturating_sub(item.retire_epoch);
                self.record_latency(latency);
                self.total_reclaimed = self.total_reclaimed.saturating_add(1);
                self.total_bytes_reclaimed = self
                    .total_bytes_reclaimed
                    .saturating_add(item.payload_bytes as u64);
                drained.push(item);
            } else {
                kept.push(item);
            }
        }
        self.items = kept;
        drained
    }

    fn record_latency(&mut self, epochs: u64) {
        if self.config.latency_sample_cap == 0 {
            return;
        }
        if self.latency_samples.len() >= self.config.latency_sample_cap {
            self.latency_samples.remove(0);
        }
        self.latency_samples.push(epochs);
    }

    pub fn latency_percentile(&self, percentile: f64) -> u64 {
        if self.latency_samples.is_empty() {
            return 0;
        }
        let mut sorted = self.latency_samples.clone();
        sorted.sort_unstable();
        let clamped = percentile.clamp(0.0, 100.0) / 100.0;
        let idx = ((sorted.len() - 1) as f64 * clamped).round() as usize;
        sorted[idx.min(sorted.len() - 1)]
    }

    pub fn max_latency_epochs(&self) -> u64 {
        self.latency_samples.iter().copied().max().unwrap_or(0)
    }

    pub fn total_enqueued(&self) -> u64 {
        self.total_enqueued
    }

    pub fn total_reclaimed(&self) -> u64 {
        self.total_reclaimed
    }

    pub fn total_bytes_reclaimed(&self) -> u64 {
        self.total_bytes_reclaimed
    }

    pub fn overflow_rejects(&self) -> u64 {
        self.overflow_rejects
    }

    pub fn count_by_priority(&self) -> BTreeMap<RetirePriority, usize> {
        let mut map = BTreeMap::new();
        for item in &self.items {
            *map.entry(item.priority).or_insert(0) += 1;
        }
        map
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ThreadPhase {
    Init,
    RealtimeAudio,
    Maintenance,
    Shutdown,
}

impl ThreadPhase {
    pub fn label_zh(self) -> &'static str {
        match self {
            ThreadPhase::Init => "初始化阶段",
            ThreadPhase::RealtimeAudio => "实时音频阶段",
            ThreadPhase::Maintenance => "维护回收阶段",
            ThreadPhase::Shutdown => "关闭清理阶段",
        }
    }

    pub fn forbids_heap_alloc(self) -> bool {
        matches!(self, ThreadPhase::RealtimeAudio)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ForbiddenOpKind {
    HeapMalloc,
    HeapRealloc,
    HeapFree,
    MutexLock,
    FileIoSyscall,
    DynamicResize,
}

impl ForbiddenOpKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            ForbiddenOpKind::HeapMalloc => "堆内存分配",
            ForbiddenOpKind::HeapRealloc => "堆内存重分配",
            ForbiddenOpKind::HeapFree => "堆内存释放",
            ForbiddenOpKind::MutexLock => "阻塞互斥锁",
            ForbiddenOpKind::FileIoSyscall => "文件IO系统调用",
            ForbiddenOpKind::DynamicResize => "容器动态扩容",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllocViolationEvent {
    pub seq: u64,
    pub thread_name: String,
    pub callback_id: u64,
    pub epoch: u64,
    pub op_kind: ForbiddenOpKind,
    pub bytes: usize,
    pub site_label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllocCounterSnapshot {
    pub malloc_calls: u64,
    pub realloc_calls: u64,
    pub free_calls: u64,
    pub total_bytes_allocated: u64,
}

impl AllocCounterSnapshot {
    pub fn delta_from(&self, baseline: &Self) -> Self {
        Self {
            malloc_calls: self.malloc_calls.saturating_sub(baseline.malloc_calls),
            realloc_calls: self.realloc_calls.saturating_sub(baseline.realloc_calls),
            free_calls: self.free_calls.saturating_sub(baseline.free_calls),
            total_bytes_allocated: self
                .total_bytes_allocated
                .saturating_sub(baseline.total_bytes_allocated),
        }
    }

    pub fn is_zero_alloc(&self) -> bool {
        self.malloc_calls == 0 && self.realloc_calls == 0 && self.free_calls == 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZeroAllocComplianceReport {
    pub total_windows_checked: u64,
    pub compliant_windows: u64,
    pub violation_count: usize,
    pub violations_by_kind: BTreeMap<ForbiddenOpKind, usize>,
    pub strict_mode: bool,
    pub is_compliant: bool,
}

#[derive(Debug, Clone)]
pub struct ZeroAllocVerifier {
    strict_mode: bool,
    current_phase: ThreadPhase,
    window_baseline: Option<AllocCounterSnapshot>,
    active_window_callback_id: u64,
    total_windows_checked: u64,
    compliant_windows: u64,
    violations: Vec<AllocViolationEvent>,
    max_violation_history: usize,
    next_violation_seq: u64,
}

impl ZeroAllocVerifier {
    pub fn new(strict_mode: bool, max_violation_history: usize) -> Self {
        Self {
            strict_mode,
            current_phase: ThreadPhase::Init,
            window_baseline: None,
            active_window_callback_id: 0,
            total_windows_checked: 0,
            compliant_windows: 0,
            violations: Vec::new(),
            max_violation_history: max_violation_history.max(16),
            next_violation_seq: 1,
        }
    }

    pub fn current_phase(&self) -> ThreadPhase {
        self.current_phase
    }

    pub fn set_phase(&mut self, next: ThreadPhase) -> ArenaResult<()> {
        let valid = matches!(
            (self.current_phase, next),
            (ThreadPhase::Init, ThreadPhase::RealtimeAudio)
                | (ThreadPhase::Init, ThreadPhase::Maintenance)
                | (ThreadPhase::Init, ThreadPhase::Shutdown)
                | (ThreadPhase::RealtimeAudio, ThreadPhase::Maintenance)
                | (ThreadPhase::RealtimeAudio, ThreadPhase::Shutdown)
                | (ThreadPhase::Maintenance, ThreadPhase::RealtimeAudio)
                | (ThreadPhase::Maintenance, ThreadPhase::Shutdown)
                | (ThreadPhase::Shutdown, ThreadPhase::Init)
        ) || self.current_phase == next;
        if !valid {
            return Err(ArenaError::InvalidPhaseTransition {
                from: self.current_phase.label_zh().to_string(),
                to: next.label_zh().to_string(),
            });
        }
        self.current_phase = next;
        Ok(())
    }

    pub fn begin_window(&mut self, callback_id: u64, baseline: AllocCounterSnapshot) {
        self.window_baseline = Some(baseline);
        self.active_window_callback_id = callback_id;
    }

    pub fn end_window(
        &mut self,
        thread_name: &str,
        epoch: u64,
        end_snapshot: AllocCounterSnapshot,
    ) -> ArenaResult<AllocCounterSnapshot> {
        let baseline = self
            .window_baseline
            .take()
            .unwrap_or_else(|| end_snapshot.clone());
        let delta = end_snapshot.delta_from(&baseline);
        self.total_windows_checked = self.total_windows_checked.saturating_add(1);
        if delta.is_zero_alloc() {
            self.compliant_windows = self.compliant_windows.saturating_add(1);
            return Ok(delta);
        }
        if delta.malloc_calls > 0 {
            self.record_violation(
                thread_name,
                self.active_window_callback_id,
                epoch,
                ForbiddenOpKind::HeapMalloc,
                delta.total_bytes_allocated as usize,
                "窗口计数差值检测到malloc",
            )?;
        }
        if delta.realloc_calls > 0 {
            self.record_violation(
                thread_name,
                self.active_window_callback_id,
                epoch,
                ForbiddenOpKind::HeapRealloc,
                delta.total_bytes_allocated as usize,
                "窗口计数差值检测到realloc",
            )?;
        }
        if delta.free_calls > 0 {
            self.record_violation(
                thread_name,
                self.active_window_callback_id,
                epoch,
                ForbiddenOpKind::HeapFree,
                0,
                "窗口计数差值检测到free",
            )?;
        }
        Ok(delta)
    }

    pub fn record_violation(
        &mut self,
        thread_name: &str,
        callback_id: u64,
        epoch: u64,
        op_kind: ForbiddenOpKind,
        bytes: usize,
        site_label: &str,
    ) -> ArenaResult<()> {
        if !self.current_phase.forbids_heap_alloc() {
            return Ok(());
        }
        let seq = self.next_violation_seq;
        self.next_violation_seq = self.next_violation_seq.saturating_add(1);
        if self.violations.len() >= self.max_violation_history {
            self.violations.remove(0);
        }
        self.violations.push(AllocViolationEvent {
            seq,
            thread_name: thread_name.to_string(),
            callback_id,
            epoch,
            op_kind,
            bytes,
            site_label: site_label.to_string(),
        });
        if self.strict_mode {
            return Err(ArenaError::ZeroAllocViolation {
                thread_name: thread_name.to_string(),
                op_kind: op_kind.label_zh().to_string(),
                bytes,
            });
        }
        Ok(())
    }

    pub fn violations(&self) -> &[AllocViolationEvent] {
        &self.violations
    }

    pub fn clear_violations(&mut self) {
        self.violations.clear();
    }

    pub fn compliance_report(&self) -> ZeroAllocComplianceReport {
        let mut by_kind = BTreeMap::new();
        for ev in &self.violations {
            *by_kind.entry(ev.op_kind).or_insert(0) += 1;
        }
        ZeroAllocComplianceReport {
            total_windows_checked: self.total_windows_checked,
            compliant_windows: self.compliant_windows,
            violation_count: self.violations.len(),
            violations_by_kind: by_kind,
            strict_mode: self.strict_mode,
            is_compliant: self.violations.is_empty(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PressureLevel {
    Normal,
    Elevated,
    High,
    Critical,
    Exhausted,
}

impl PressureLevel {
    pub fn label_zh(self) -> &'static str {
        match self {
            PressureLevel::Normal => "正常",
            PressureLevel::Elevated => "轻微上升",
            PressureLevel::High => "高水位",
            PressureLevel::Critical => "临界告警",
            PressureLevel::Exhausted => "已耗尽",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BackpressureAction {
    None,
    AccelerateReclaim,
    ShedNonCritical,
    FreezeGrowth,
    EmergencyBypass,
}

impl BackpressureAction {
    pub fn label_zh(self) -> &'static str {
        match self {
            BackpressureAction::None => "无需干预",
            BackpressureAction::AccelerateReclaim => "加速批量回收",
            BackpressureAction::ShedNonCritical => "丢弃非关键分配",
            BackpressureAction::FreezeGrowth => "冻结非实时扩容",
            BackpressureAction::EmergencyBypass => "启用紧急旁路保护",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BackpressureThresholds {
    pub elevated_ratio: f64,
    pub high_ratio: f64,
    pub critical_ratio: f64,
    pub exhausted_ratio: f64,
    pub hysteresis_margin: f64,
    pub ewma_alpha: f64,
}

impl Default for BackpressureThresholds {
    fn default() -> Self {
        Self {
            elevated_ratio: 0.55,
            high_ratio: 0.75,
            critical_ratio: 0.90,
            exhausted_ratio: 0.99,
            hysteresis_margin: 0.05,
            ewma_alpha: 0.30,
        }
    }
}

impl BackpressureThresholds {
    pub fn validate(&self) -> ArenaResult<()> {
        if !(0.0 < self.elevated_ratio
            && self.elevated_ratio < self.high_ratio
            && self.high_ratio < self.critical_ratio
            && self.critical_ratio < self.exhausted_ratio
            && self.exhausted_ratio <= 1.0)
        {
            return Err(ArenaError::ThresholdOrderInvalid {
                reason: "必须满足 0 < elevated < high < critical < exhausted <= 1.0".to_string(),
            });
        }
        if self.hysteresis_margin < 0.0 || self.hysteresis_margin >= 0.25 {
            return Err(ArenaError::ThresholdOrderInvalid {
                reason: "迟滞回差必须位于 [0.0, 0.25) 区间".to_string(),
            });
        }
        if self.ewma_alpha <= 0.0 || self.ewma_alpha > 1.0 {
            return Err(ArenaError::ThresholdOrderInvalid {
                reason: "指数平滑系数必须位于 (0.0, 1.0] 区间".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BackpressureAlert {
    pub alert_id: u64,
    pub epoch: u64,
    pub level: PressureLevel,
    pub previous_level: PressureLevel,
    pub action: BackpressureAction,
    pub arena_utilization: f64,
    pub retire_queue_utilization: f64,
    pub eta_epochs_to_full: Option<f64>,
    pub message_zh: String,
    pub acknowledged: bool,
}

#[derive(Debug, Clone)]
pub struct BackpressureMonitor {
    thresholds: BackpressureThresholds,
    current_level: PressureLevel,
    ewma_utilization: f64,
    ewma_growth_per_epoch: f64,
    last_utilization: f64,
    last_sample_epoch: u64,
    has_sample: bool,
    alerts: Vec<BackpressureAlert>,
    max_alert_history: usize,
    next_alert_id: u64,
}

impl BackpressureMonitor {
    pub fn new(thresholds: BackpressureThresholds, max_alert_history: usize) -> ArenaResult<Self> {
        thresholds.validate()?;
        Ok(Self {
            thresholds,
            current_level: PressureLevel::Normal,
            ewma_utilization: 0.0,
            ewma_growth_per_epoch: 0.0,
            last_utilization: 0.0,
            last_sample_epoch: 0,
            has_sample: false,
            alerts: Vec::new(),
            max_alert_history: max_alert_history.max(16),
            next_alert_id: 1,
        })
    }

    pub fn current_level(&self) -> PressureLevel {
        self.current_level
    }

    pub fn ewma_utilization(&self) -> f64 {
        self.ewma_utilization
    }

    pub fn ewma_growth_per_epoch(&self) -> f64 {
        self.ewma_growth_per_epoch
    }

    pub fn recommended_action(level: PressureLevel) -> BackpressureAction {
        match level {
            PressureLevel::Normal => BackpressureAction::None,
            PressureLevel::Elevated => BackpressureAction::AccelerateReclaim,
            PressureLevel::High => BackpressureAction::ShedNonCritical,
            PressureLevel::Critical => BackpressureAction::FreezeGrowth,
            PressureLevel::Exhausted => BackpressureAction::EmergencyBypass,
        }
    }

    pub fn observe(
        &mut self,
        epoch: u64,
        arena_utilization: f64,
        retire_queue_utilization: f64,
    ) -> Option<BackpressureAlert> {
        let clamped_arena = arena_utilization.clamp(0.0, 1.0);
        let clamped_queue = retire_queue_utilization.clamp(0.0, 1.0);
        let effective = if clamped_arena > clamped_queue {
            clamped_arena
        } else {
            clamped_queue
        };
        let alpha = self.thresholds.ewma_alpha;
        if !self.has_sample {
            self.ewma_utilization = effective;
            self.last_utilization = effective;
            self.last_sample_epoch = epoch;
            self.has_sample = true;
        } else {
            let epoch_delta = epoch.saturating_sub(self.last_sample_epoch).max(1) as f64;
            let inst_growth = (effective - self.last_utilization) / epoch_delta;
            self.ewma_utilization = alpha * effective + (1.0 - alpha) * self.ewma_utilization;
            self.ewma_growth_per_epoch =
                alpha * inst_growth + (1.0 - alpha) * self.ewma_growth_per_epoch;
            self.last_utilization = effective;
            self.last_sample_epoch = epoch;
        }

        let next_level = self.evaluate_with_hysteresis(effective);
        if next_level == self.current_level {
            return None;
        }
        let prev = self.current_level;
        self.current_level = next_level;
        let action = Self::recommended_action(next_level);
        let eta = self.eta_epochs_to_full(effective);
        let alert_id = self.next_alert_id;
        self.next_alert_id = self.next_alert_id.saturating_add(1);
        let message_zh = format!(
            "容量压力等级由【{}】切换为【{}】，建议动作：{}（竞技场占用 {:.1}%，退场队列占用 {:.1}%）",
            prev.label_zh(),
            next_level.label_zh(),
            action.label_zh(),
            clamped_arena * 100.0,
            clamped_queue * 100.0
        );
        let alert = BackpressureAlert {
            alert_id,
            epoch,
            level: next_level,
            previous_level: prev,
            action,
            arena_utilization: clamped_arena,
            retire_queue_utilization: clamped_queue,
            eta_epochs_to_full: eta,
            message_zh,
            acknowledged: false,
        };
        if self.alerts.len() >= self.max_alert_history {
            self.alerts.remove(0);
        }
        self.alerts.push(alert.clone());
        Some(alert)
    }

    fn evaluate_with_hysteresis(&self, utilization: f64) -> PressureLevel {
        let t = &self.thresholds;
        let m = t.hysteresis_margin;
        let raw = if utilization >= t.exhausted_ratio {
            PressureLevel::Exhausted
        } else if utilization >= t.critical_ratio {
            PressureLevel::Critical
        } else if utilization >= t.high_ratio {
            PressureLevel::High
        } else if utilization >= t.elevated_ratio {
            PressureLevel::Elevated
        } else {
            PressureLevel::Normal
        };
        if raw >= self.current_level {
            return raw;
        }
        match self.current_level {
            PressureLevel::Exhausted if utilization >= (t.exhausted_ratio - m).max(0.0) => {
                PressureLevel::Exhausted
            }
            PressureLevel::Critical if utilization >= (t.critical_ratio - m).max(0.0) => {
                PressureLevel::Critical
            }
            PressureLevel::High if utilization >= (t.high_ratio - m).max(0.0) => {
                PressureLevel::High
            }
            PressureLevel::Elevated if utilization >= (t.elevated_ratio - m).max(0.0) => {
                PressureLevel::Elevated
            }
            _ => raw,
        }
    }

    pub fn eta_epochs_to_full(&self, current_utilization: f64) -> Option<f64> {
        if self.ewma_growth_per_epoch <= 1e-6 {
            return None;
        }
        let remaining = (1.0 - current_utilization.clamp(0.0, 1.0)).max(0.0);
        Some(remaining / self.ewma_growth_per_epoch)
    }

    pub fn acknowledge_alert(&mut self, alert_id: u64) -> ArenaResult<()> {
        let alert = self
            .alerts
            .iter_mut()
            .find(|a| a.alert_id == alert_id)
            .ok_or(ArenaError::AlertNotFound { alert_id })?;
        alert.acknowledged = true;
        Ok(())
    }

    pub fn unacknowledged_alerts(&self) -> Vec<&BackpressureAlert> {
        self.alerts.iter().filter(|a| !a.acknowledged).collect()
    }

    pub fn all_alerts(&self) -> &[BackpressureAlert] {
        &self.alerts
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiagnosticsSnapshot {
    pub global_epoch: u64,
    pub safe_reclaim_watermark: u64,
    pub active_readers: usize,
    pub stalled_readers: Vec<StalledReaderInfo>,
    pub total_reserved_bytes: usize,
    pub arena_utilization: f64,
    pub retire_pending_count: usize,
    pub retire_pending_bytes: usize,
    pub retire_queue_utilization: f64,
    pub retire_p95_latency_epochs: u64,
    pub pressure_level: PressureLevel,
    pub recommended_action: BackpressureAction,
    pub unacknowledged_alert_count: usize,
    pub zero_alloc_compliant: bool,
    pub zero_alloc_violation_count: usize,
}

impl DiagnosticsSnapshot {
    pub fn format_report_zh(&self) -> String {
        format!(
            "全局纪元: {} | 安全回收水位: {} | 活跃读取线程: {} | 停滞线程: {} | 预分配容量: {} B | 竞技场占用: {:.1}% | 待回收项: {} ({} B, {:.1}%) | 回收P95延迟: {} 纪元 | 压力等级: {} | 建议动作: {} | 未确认告警: {} | 零堆分配合规: {} (违规 {})",
            self.global_epoch,
            self.safe_reclaim_watermark,
            self.active_readers,
            self.stalled_readers.len(),
            self.total_reserved_bytes,
            self.arena_utilization * 100.0,
            self.retire_pending_count,
            self.retire_pending_bytes,
            self.retire_queue_utilization * 100.0,
            self.retire_p95_latency_epochs,
            self.pressure_level.label_zh(),
            self.recommended_action.label_zh(),
            self.unacknowledged_alert_count,
            if self.zero_alloc_compliant {
                "通过"
            } else {
                "违规"
            },
            self.zero_alloc_violation_count
        )
    }
}

#[derive(Debug, Clone)]
pub struct EngineConfig {
    pub epoch_config: EpochRegistryConfig,
    pub retire_config: RetireQueueConfig,
    pub backpressure_thresholds: BackpressureThresholds,
    pub strict_zero_alloc: bool,
    pub max_history: usize,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            epoch_config: EpochRegistryConfig::default(),
            retire_config: RetireQueueConfig::default(),
            backpressure_thresholds: BackpressureThresholds::default(),
            strict_zero_alloc: true,
            max_history: 256,
        }
    }
}

#[derive(Debug, Clone)]
pub struct RealtimeMemoryArenaEngine {
    pub pool: ArenaPool,
    pub epochs: EpochRegistry,
    pub retire_queue: RetireQueue,
    pub zero_alloc: ZeroAllocVerifier,
    pub monitor: BackpressureMonitor,
}

impl RealtimeMemoryArenaEngine {
    pub fn new(config: EngineConfig) -> ArenaResult<Self> {
        let epochs = EpochRegistry::new(config.epoch_config)?;
        let retire_queue = RetireQueue::new(config.retire_config)?;
        let zero_alloc = ZeroAllocVerifier::new(config.strict_zero_alloc, config.max_history);
        let monitor = BackpressureMonitor::new(config.backpressure_thresholds, config.max_history)?;
        Ok(Self {
            pool: ArenaPool::new(),
            epochs,
            retire_queue,
            zero_alloc,
            monitor,
        })
    }

    pub fn with_default_audio_arenas(config: EngineConfig) -> ArenaResult<Self> {
        let mut engine = Self::new(config)?;
        let specs = [
            (1u32, "超小控制消息池", SizeClass::Tiny64, 128usize, 64usize),
            (2u32, "小参数事件池", SizeClass::Small256, 64usize, 64usize),
            (3u32, "中DSP节点池", SizeClass::Medium1K, 32usize, 64usize),
            (4u32, "大音频块池", SizeClass::Large4K, 16usize, 64usize),
        ];
        for (id, name, class, count, align) in specs {
            engine.pool.register_arena(ArenaConfig {
                arena_id: id,
                name: name.to_string(),
                size_class: class,
                slot_count: count,
                alignment_bytes: align,
                cache_line_pad_bytes: 64,
                guard_bytes: 0,
                enable_quarantine: false,
            })?;
        }
        Ok(engine)
    }

    pub fn allocate_auto(
        &mut self,
        payload_bytes: usize,
        tag_id: u32,
        owner_tag: &str,
    ) -> ArenaResult<(SlotHandle, Option<BackpressureAlert>)> {
        let epoch = self.epochs.global_epoch();
        let handle = self
            .pool
            .allocate_auto(payload_bytes, tag_id, epoch, owner_tag)?;
        let alert = self.monitor.observe(
            epoch,
            self.pool.aggregate_utilization(),
            self.retire_queue.utilization_ratio(),
        );
        Ok((handle, alert))
    }

    pub fn retire_handle(
        &mut self,
        handle: SlotHandle,
        priority: RetirePriority,
        estimated_drop_cost_ns: u64,
        reason: &str,
    ) -> ArenaResult<(u64, Option<BackpressureAlert>)> {
        let epoch = self.epochs.global_epoch();
        let arena = self.pool.get_arena_mut(handle.arena_id)?;
        let payload_bytes = arena.mark_pending_retire(handle, epoch)?;
        let seq = match self.retire_queue.enqueue(
            handle,
            epoch,
            payload_bytes,
            priority,
            estimated_drop_cost_ns,
            reason,
        ) {
            Ok(s) => s,
            Err(err) => {
                let _ = arena.quarantine_slot(handle);
                return Err(err);
            }
        };
        let alert = self.monitor.observe(
            epoch,
            self.pool.aggregate_utilization(),
            self.retire_queue.utilization_ratio(),
        );
        Ok((seq, alert))
    }

    pub fn advance_and_reclaim(
        &mut self,
        batch_limit: Option<usize>,
    ) -> ArenaResult<(ReclaimBatchSummary, Option<BackpressureAlert>)> {
        let current_epoch = self.epochs.advance_epoch();
        let watermark = self.epochs.safe_reclaim_watermark();
        let drained = self
            .retire_queue
            .drain_ready(watermark, current_epoch, batch_limit);
        let mut bytes_reclaimed = 0usize;
        let mut drop_cost_ns_total = 0u64;
        let mut quarantined_items = 0usize;
        for item in &drained {
            let arena = self.pool.get_arena_mut(item.handle.arena_id)?;
            if arena.config().enable_quarantine {
                arena.quarantine_slot(item.handle)?;
                quarantined_items = quarantined_items.saturating_add(1);
            } else {
                let bytes = arena.reclaim_slot(item.handle, current_epoch)?;
                bytes_reclaimed = bytes_reclaimed.saturating_add(bytes);
            }
            drop_cost_ns_total = drop_cost_ns_total.saturating_add(item.estimated_drop_cost_ns);
        }
        let alert = self.monitor.observe(
            current_epoch,
            self.pool.aggregate_utilization(),
            self.retire_queue.utilization_ratio(),
        );
        let summary = ReclaimBatchSummary {
            safe_watermark: watermark,
            items_reclaimed: drained.len(),
            bytes_reclaimed,
            drop_cost_ns_total,
            remaining_pending: self.retire_queue.pending_count(),
            max_latency_epochs: self.retire_queue.max_latency_epochs(),
            p95_latency_epochs: self.retire_queue.latency_percentile(95.0),
            quarantined_items,
        };
        Ok((summary, alert))
    }

    pub fn diagnostics(&self, now_ns: u64) -> DiagnosticsSnapshot {
        let stalled = self.epochs.detect_stalled_readers(now_ns);
        let compliance = self.zero_alloc.compliance_report();
        let level = self.monitor.current_level();
        DiagnosticsSnapshot {
            global_epoch: self.epochs.global_epoch(),
            safe_reclaim_watermark: self.epochs.safe_reclaim_watermark(),
            active_readers: self.epochs.active_reader_count(),
            stalled_readers: stalled,
            total_reserved_bytes: self.pool.total_reserved_bytes(),
            arena_utilization: self.pool.aggregate_utilization(),
            retire_pending_count: self.retire_queue.pending_count(),
            retire_pending_bytes: self.retire_queue.pending_bytes(),
            retire_queue_utilization: self.retire_queue.utilization_ratio(),
            retire_p95_latency_epochs: self.retire_queue.latency_percentile(95.0),
            pressure_level: level,
            recommended_action: BackpressureMonitor::recommended_action(level),
            unacknowledged_alert_count: self.monitor.unacknowledged_alerts().len(),
            zero_alloc_compliant: compliance.is_compliant,
            zero_alloc_violation_count: compliance.violation_count,
        }
    }

    pub fn audit_all(&self) -> ArenaResult<()> {
        self.pool.audit_all()
    }
}

#[cfg(test)]
mod tests;
