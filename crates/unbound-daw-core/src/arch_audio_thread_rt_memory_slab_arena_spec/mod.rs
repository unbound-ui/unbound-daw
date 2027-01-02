use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

const BPS_DENOMINATOR: u64 = 10_000;
const BASE_ALLOC_WCET_NS: u64 = 85;
const FALLBACK_STEP_WCET_NS: u64 = 25;
const BASE_FREE_WCET_NS: u64 = 70;
const DEFERRED_ITEM_DRAIN_WCET_NS: u64 = 95;
const INITIAL_GENERATION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatermarkLevel {
    Normal,
    High,
    Critical,
    Exhausted,
}

impl fmt::Display for WatermarkLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Normal => write!(f, "正常水位"),
            Self::High => write!(f, "高水位预警"),
            Self::Critical => write!(f, "临界水位告警"),
            Self::Exhausted => write!(f, "池容量耗尽"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotState {
    Free,
    Allocated,
    PendingDeferredReclaim,
}

impl fmt::Display for SlotState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Free => write!(f, "空闲"),
            Self::Allocated => write!(f, "已分配"),
            Self::PendingDeferredReclaim => write!(f, "待延迟回收"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HealthVerdict {
    Healthy,
    Warning,
    Critical,
}

impl fmt::Display for HealthVerdict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Healthy => write!(f, "健康"),
            Self::Warning => write!(f, "预警"),
            Self::Critical => write!(f, "严重告警"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArenaError {
    EmptySizeClasses,
    DuplicateClassId {
        class_id: u16,
    },
    NonMonotonicBlockSize {
        class_id: u16,
        previous_bytes: usize,
        current_bytes: usize,
    },
    InvalidBlockSize {
        class_id: u16,
        block_size_bytes: usize,
        alignment_bytes: usize,
    },
    InvalidAlignment {
        class_id: u16,
        alignment_bytes: usize,
    },
    ZeroBlockCapacity {
        class_id: u16,
    },
    InvalidWatermarkThresholds {
        class_id: u16,
        high_bps: u16,
        critical_bps: u16,
    },
    InvalidPolicyParameter {
        detail: String,
    },
    ZeroAllocationRequest,
    RequestExceedsLargestClass {
        requested_bytes: usize,
        max_supported_bytes: usize,
    },
    ClassExhausted {
        class_id: u16,
        requested_bytes: usize,
    },
    UnknownClassId {
        class_id: u16,
    },
    InvalidSlotIndex {
        class_id: u16,
        slot_index: u32,
        capacity: usize,
    },
    GenerationMismatch {
        class_id: u16,
        slot_index: u32,
        expected: u32,
        actual: u32,
    },
    OwnerTagMismatch {
        class_id: u16,
        slot_index: u32,
        expected: u32,
        actual: u32,
    },
    DoubleFree {
        class_id: u16,
        slot_index: u32,
    },
    DuplicateDeferredReclaim {
        class_id: u16,
        slot_index: u32,
    },
    DeferredQueueFull {
        capacity: usize,
    },
    IntegrityViolation {
        detail: String,
    },
}

impl fmt::Display for ArenaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptySizeClasses => write!(f, "策略配置错误：至少需要定义一个尺寸档位"),
            Self::DuplicateClassId { class_id } => {
                write!(f, "策略配置错误：档位编号 {} 重复定义", class_id)
            }
            Self::NonMonotonicBlockSize {
                class_id,
                previous_bytes,
                current_bytes,
            } => write!(
                f,
                "策略配置错误：档位 {} 的块大小 {} 字节未严格大于上一档位 {} 字节",
                class_id, current_bytes, previous_bytes
            ),
            Self::InvalidBlockSize {
                class_id,
                block_size_bytes,
                alignment_bytes,
            } => write!(
                f,
                "策略配置错误：档位 {} 的块大小 {} 字节必须大于零且为对齐值 {} 字节的整数倍",
                class_id, block_size_bytes, alignment_bytes
            ),
            Self::InvalidAlignment {
                class_id,
                alignment_bytes,
            } => write!(
                f,
                "策略配置错误：档位 {} 的对齐值 {} 字节必须为不小于 8 的 2 的整数次幂",
                class_id, alignment_bytes
            ),
            Self::ZeroBlockCapacity { class_id } => {
                write!(f, "策略配置错误：档位 {} 的块容量必须大于零", class_id)
            }
            Self::InvalidWatermarkThresholds {
                class_id,
                high_bps,
                critical_bps,
            } => write!(
                f,
                "策略配置错误：档位 {} 的水位阈值非法（高水位 {} 万分比，临界水位 {} 万分比）",
                class_id, high_bps, critical_bps
            ),
            Self::InvalidPolicyParameter { detail } => {
                write!(f, "策略配置错误：{}", detail)
            }
            Self::ZeroAllocationRequest => write!(f, "分配失败：禁止在实时音频线程申请零字节块"),
            Self::RequestExceedsLargestClass {
                requested_bytes,
                max_supported_bytes,
            } => write!(
                f,
                "分配失败：请求大小 {} 字节超出最大档位上限 {} 字节",
                requested_bytes, max_supported_bytes
            ),
            Self::ClassExhausted {
                class_id,
                requested_bytes,
            } => write!(
                f,
                "分配失败：档位 {} 空闲块已耗尽，无法满足 {} 字节请求",
                class_id, requested_bytes
            ),
            Self::UnknownClassId { class_id } => {
                write!(f, "句柄非法：未找到编号为 {} 的内存档位", class_id)
            }
            Self::InvalidSlotIndex {
                class_id,
                slot_index,
                capacity,
            } => write!(
                f,
                "句柄非法：档位 {} 的槽位索引 {} 超出容量上限 {}",
                class_id, slot_index, capacity
            ),
            Self::GenerationMismatch {
                class_id,
                slot_index,
                expected,
                actual,
            } => write!(
                f,
                "代际校验失败：档位 {} 槽位 {} 存在陈旧句柄或 ABA 重放（期望代际 {}，实际 {}）",
                class_id, slot_index, expected, actual
            ),
            Self::OwnerTagMismatch {
                class_id,
                slot_index,
                expected,
                actual,
            } => write!(
                f,
                "归属校验失败：档位 {} 槽位 {} 的归属标签不匹配（期望 {}，实际 {}）",
                class_id, slot_index, expected, actual
            ),
            Self::DoubleFree {
                class_id,
                slot_index,
            } => write!(
                f,
                "重复释放拦截：档位 {} 槽位 {} 当前已处于空闲状态",
                class_id, slot_index
            ),
            Self::DuplicateDeferredReclaim {
                class_id,
                slot_index,
            } => write!(
                f,
                "重复延迟回收拦截：档位 {} 槽位 {} 已在延迟回收队列中等待回收",
                class_id, slot_index
            ),
            Self::DeferredQueueFull { capacity } => write!(
                f,
                "跨线程延迟回收失败：延迟回收队列已满（容量上限 {}）",
                capacity
            ),
            Self::IntegrityViolation { detail } => {
                write!(f, "内存池完整性校验失败：{}", detail)
            }
        }
    }
}

impl Error for ArenaError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SizeClassConfig {
    pub class_id: u16,
    pub block_size_bytes: usize,
    pub block_capacity: usize,
    pub alignment_bytes: usize,
    pub high_watermark_bps: u16,
    pub critical_watermark_bps: u16,
    pub wcet_alloc_budget_ns: u64,
    pub wcet_free_budget_ns: u64,
    pub leak_age_cycles: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArenaPolicy {
    pub size_classes: Vec<SizeClassConfig>,
    pub deferred_queue_capacity: usize,
    pub max_deferred_drain_per_cycle: usize,
    pub max_fragmentation_bps: u16,
    pub total_wcet_budget_ns: u64,
    pub allow_oversize_class_fallback: bool,
    pub max_generation_before_wrap: u32,
}

impl ArenaPolicy {
    pub fn validate(&self) -> Result<(), ArenaError> {
        if self.size_classes.is_empty() {
            return Err(ArenaError::EmptySizeClasses);
        }
        if self.deferred_queue_capacity == 0 {
            return Err(ArenaError::InvalidPolicyParameter {
                detail: String::from("跨线程延迟回收队列容量必须大于零"),
            });
        }
        if self.max_deferred_drain_per_cycle == 0 {
            return Err(ArenaError::InvalidPolicyParameter {
                detail: String::from("单周期最大延迟回收批处理数量必须大于零"),
            });
        }
        if self.max_fragmentation_bps as u64 > BPS_DENOMINATOR {
            return Err(ArenaError::InvalidPolicyParameter {
                detail: String::from("最大允许碎片率不能超过 10000 万分比"),
            });
        }
        if self.total_wcet_budget_ns == 0 {
            return Err(ArenaError::InvalidPolicyParameter {
                detail: String::from("实时周期总最坏耗时预算必须大于零纳秒"),
            });
        }
        if self.max_generation_before_wrap < 2 {
            return Err(ArenaError::InvalidPolicyParameter {
                detail: String::from("代际号回绕上限不能小于 2"),
            });
        }

        let mut seen_ids = BTreeSet::new();
        let mut previous_size: usize = 0;

        for cfg in &self.size_classes {
            if !seen_ids.insert(cfg.class_id) {
                return Err(ArenaError::DuplicateClassId {
                    class_id: cfg.class_id,
                });
            }
            if cfg.alignment_bytes < 8 || !cfg.alignment_bytes.is_power_of_two() {
                return Err(ArenaError::InvalidAlignment {
                    class_id: cfg.class_id,
                    alignment_bytes: cfg.alignment_bytes,
                });
            }
            if cfg.block_size_bytes == 0 || cfg.block_size_bytes % cfg.alignment_bytes != 0 {
                return Err(ArenaError::InvalidBlockSize {
                    class_id: cfg.class_id,
                    block_size_bytes: cfg.block_size_bytes,
                    alignment_bytes: cfg.alignment_bytes,
                });
            }
            if cfg.block_size_bytes <= previous_size {
                return Err(ArenaError::NonMonotonicBlockSize {
                    class_id: cfg.class_id,
                    previous_bytes: previous_size,
                    current_bytes: cfg.block_size_bytes,
                });
            }
            previous_size = cfg.block_size_bytes;

            if cfg.block_capacity == 0 {
                return Err(ArenaError::ZeroBlockCapacity {
                    class_id: cfg.class_id,
                });
            }
            if cfg.high_watermark_bps == 0
                || cfg.high_watermark_bps > cfg.critical_watermark_bps
                || cfg.critical_watermark_bps as u64 > BPS_DENOMINATOR
            {
                return Err(ArenaError::InvalidWatermarkThresholds {
                    class_id: cfg.class_id,
                    high_bps: cfg.high_watermark_bps,
                    critical_bps: cfg.critical_watermark_bps,
                });
            }
            if cfg.wcet_alloc_budget_ns == 0 || cfg.wcet_free_budget_ns == 0 {
                return Err(ArenaError::InvalidPolicyParameter {
                    detail: format!(
                        "档位 {} 的分配与释放最坏耗时预算必须大于零纳秒",
                        cfg.class_id
                    ),
                });
            }
            if cfg.leak_age_cycles == 0 {
                return Err(ArenaError::InvalidPolicyParameter {
                    detail: format!("档位 {} 的泄漏审计存活周期阈值必须大于零", cfg.class_id),
                });
            }
        }

        Ok(())
    }
}

pub fn default_daw_audio_arena_policy() -> ArenaPolicy {
    ArenaPolicy {
        size_classes: vec![
            SizeClassConfig {
                class_id: 0,
                block_size_bytes: 64,
                block_capacity: 128,
                alignment_bytes: 64,
                high_watermark_bps: 7500,
                critical_watermark_bps: 9000,
                wcet_alloc_budget_ns: 250,
                wcet_free_budget_ns: 200,
                leak_age_cycles: 512,
            },
            SizeClassConfig {
                class_id: 1,
                block_size_bytes: 256,
                block_capacity: 64,
                alignment_bytes: 64,
                high_watermark_bps: 7500,
                critical_watermark_bps: 9000,
                wcet_alloc_budget_ns: 250,
                wcet_free_budget_ns: 200,
                leak_age_cycles: 512,
            },
            SizeClassConfig {
                class_id: 2,
                block_size_bytes: 1024,
                block_capacity: 32,
                alignment_bytes: 64,
                high_watermark_bps: 7500,
                critical_watermark_bps: 9000,
                wcet_alloc_budget_ns: 280,
                wcet_free_budget_ns: 220,
                leak_age_cycles: 512,
            },
            SizeClassConfig {
                class_id: 3,
                block_size_bytes: 4096,
                block_capacity: 16,
                alignment_bytes: 64,
                high_watermark_bps: 7500,
                critical_watermark_bps: 9000,
                wcet_alloc_budget_ns: 300,
                wcet_free_budget_ns: 240,
                leak_age_cycles: 512,
            },
            SizeClassConfig {
                class_id: 4,
                block_size_bytes: 16384,
                block_capacity: 8,
                alignment_bytes: 64,
                high_watermark_bps: 7500,
                critical_watermark_bps: 9000,
                wcet_alloc_budget_ns: 320,
                wcet_free_budget_ns: 260,
                leak_age_cycles: 512,
            },
        ],
        deferred_queue_capacity: 128,
        max_deferred_drain_per_cycle: 16,
        max_fragmentation_bps: 3500,
        total_wcet_budget_ns: 4000,
        allow_oversize_class_fallback: true,
        max_generation_before_wrap: 1_000_000,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct AllocationHandle {
    pub class_id: u16,
    pub slot_index: u32,
    pub generation: u32,
    pub owner_tag: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllocationReceipt {
    pub handle: AllocationHandle,
    pub assigned_class_id: u16,
    pub requested_bytes: usize,
    pub block_size_bytes: usize,
    pub internal_waste_bytes: usize,
    pub used_fallback_class: bool,
    pub estimated_wcet_ns: u64,
    pub watermark_level: WatermarkLevel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeallocationReceipt {
    pub class_id: u16,
    pub slot_index: u32,
    pub next_generation: u32,
    pub estimated_wcet_ns: u64,
    pub watermark_level: WatermarkLevel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeferredDrainReport {
    pub reclaimed_count: usize,
    pub remaining_pending_count: usize,
    pub truncated_by_cycle_budget: bool,
    pub estimated_wcet_ns: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeakSuspectRecord {
    pub handle: AllocationHandle,
    pub state: SlotState,
    pub requested_bytes: usize,
    pub block_size_bytes: usize,
    pub allocated_at_cycle: u64,
    pub age_cycles: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnerLeakSummary {
    pub owner_tag: u32,
    pub active_block_count: usize,
    pub active_block_bytes: usize,
    pub suspect_block_count: usize,
    pub suspect_block_bytes: usize,
    pub oldest_age_cycles: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeakAuditSnapshot {
    pub audit_cycle: u64,
    pub total_active_blocks: usize,
    pub total_pending_reclaim_blocks: usize,
    pub suspect_count: usize,
    pub suspect_block_bytes: usize,
    pub suspects: Vec<LeakSuspectRecord>,
    pub owner_summaries: BTreeMap<u32, OwnerLeakSummary>,
    pub class_watermarks: BTreeMap<u16, WatermarkLevel>,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassHealthMetrics {
    pub class_id: u16,
    pub block_size_bytes: usize,
    pub capacity: usize,
    pub free_count: usize,
    pub in_use_count: usize,
    pub pending_reclaim_count: usize,
    pub peak_in_use: usize,
    pub utilization_bps: u16,
    pub internal_fragmentation_bps: u16,
    pub watermark_level: WatermarkLevel,
    pub worst_alloc_wcet_ns: u64,
    pub worst_free_wcet_ns: u64,
    pub alloc_wcet_exceeded: bool,
    pub free_wcet_exceeded: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArenaHealthReport {
    pub current_cycle: u64,
    pub reset_epoch: u64,
    pub verdict: HealthVerdict,
    pub total_capacity_bytes: usize,
    pub total_committed_block_bytes: usize,
    pub total_requested_bytes: usize,
    pub overall_utilization_bps: u16,
    pub overall_fragmentation_bps: u16,
    pub worst_alloc_wcet_ns: u64,
    pub worst_free_wcet_ns: u64,
    pub worst_drain_wcet_ns: u64,
    pub estimated_cycle_wcet_ns: u64,
    pub wcet_budget_exceeded: bool,
    pub fallback_alloc_count: u64,
    pub alloc_failure_count: u64,
    pub generation_wrap_count: u64,
    pub class_metrics: Vec<ClassHealthMetrics>,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntegrityReport {
    pub total_classes: usize,
    pub total_slots: usize,
    pub total_free_slots: usize,
    pub total_in_use_slots: usize,
    pub total_pending_reclaim_slots: usize,
    pub deferred_queue_len: usize,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SlotRecord {
    state: SlotState,
    generation: u32,
    requested_bytes: usize,
    allocated_at_cycle: u64,
    owner_tag: u32,
    next_free_slot: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct DeferredReclaimEntry {
    handle: AllocationHandle,
    source_thread_id: u64,
    enqueued_at_cycle: u64,
}

#[derive(Debug, Clone)]
struct SlabPartition {
    config: SizeClassConfig,
    slots: Vec<SlotRecord>,
    free_head: Option<u32>,
    free_count: usize,
    in_use_count: usize,
    pending_reclaim_count: usize,
    peak_in_use: usize,
    total_alloc_ops: u64,
    total_free_ops: u64,
    alloc_failure_count: u64,
    worst_alloc_wcet_ns: u64,
    worst_free_wcet_ns: u64,
}

impl SlabPartition {
    fn new(config: SizeClassConfig) -> Self {
        let cap = config.block_capacity;
        let mut slots = Vec::with_capacity(cap);
        for idx in 0..cap {
            let next_free = if idx + 1 < cap {
                Some((idx + 1) as u32)
            } else {
                None
            };
            slots.push(SlotRecord {
                state: SlotState::Free,
                generation: INITIAL_GENERATION,
                requested_bytes: 0,
                allocated_at_cycle: 0,
                owner_tag: 0,
                next_free_slot: next_free,
            });
        }
        Self {
            config,
            slots,
            free_head: Some(0),
            free_count: cap,
            in_use_count: 0,
            pending_reclaim_count: 0,
            peak_in_use: 0,
            total_alloc_ops: 0,
            total_free_ops: 0,
            alloc_failure_count: 0,
            worst_alloc_wcet_ns: 0,
            worst_free_wcet_ns: 0,
        }
    }

    fn occupied_count(&self) -> usize {
        self.in_use_count + self.pending_reclaim_count
    }

    fn utilization_bps(&self) -> u16 {
        let cap = self.config.block_capacity as u64;
        if cap == 0 {
            return 0;
        }
        let occupied = self.occupied_count() as u64;
        ((occupied.saturating_mul(BPS_DENOMINATOR)) / cap) as u16
    }

    fn watermark_level(&self) -> WatermarkLevel {
        if self.free_count == 0 {
            return WatermarkLevel::Exhausted;
        }
        let util = self.utilization_bps();
        if util >= self.config.critical_watermark_bps {
            WatermarkLevel::Critical
        } else if util >= self.config.high_watermark_bps {
            WatermarkLevel::High
        } else {
            WatermarkLevel::Normal
        }
    }

    fn active_requested_bytes(&self) -> usize {
        let mut total = 0usize;
        for slot in &self.slots {
            if slot.state != SlotState::Free {
                total = total.saturating_add(slot.requested_bytes);
            }
        }
        total
    }

    fn internal_fragmentation_bps(&self) -> u16 {
        let occupied = self.occupied_count();
        if occupied == 0 {
            return 0;
        }
        let committed = (occupied as u64).saturating_mul(self.config.block_size_bytes as u64);
        if committed == 0 {
            return 0;
        }
        let requested = self.active_requested_bytes() as u64;
        let wasted = committed.saturating_sub(requested);
        ((wasted.saturating_mul(BPS_DENOMINATOR)) / committed) as u16
    }
}

#[derive(Debug, Clone)]
pub struct RtSlabArena {
    policy: ArenaPolicy,
    partitions: Vec<SlabPartition>,
    class_index_by_id: BTreeMap<u16, usize>,
    deferred_queue: VecDeque<DeferredReclaimEntry>,
    current_cycle: u64,
    reset_epoch: u64,
    fallback_alloc_count: u64,
    generation_wrap_count: u64,
    worst_drain_wcet_ns: u64,
}

impl RtSlabArena {
    pub fn new(policy: ArenaPolicy) -> Result<Self, ArenaError> {
        policy.validate()?;
        let mut partitions = Vec::with_capacity(policy.size_classes.len());
        let mut class_index_by_id = BTreeMap::new();
        for (idx, cfg) in policy.size_classes.iter().enumerate() {
            class_index_by_id.insert(cfg.class_id, idx);
            partitions.push(SlabPartition::new(cfg.clone()));
        }
        let queue_cap = policy.deferred_queue_capacity;
        Ok(Self {
            policy,
            partitions,
            class_index_by_id,
            deferred_queue: VecDeque::with_capacity(queue_cap),
            current_cycle: 0,
            reset_epoch: 0,
            fallback_alloc_count: 0,
            generation_wrap_count: 0,
            worst_drain_wcet_ns: 0,
        })
    }

    pub fn policy(&self) -> &ArenaPolicy {
        &self.policy
    }

    pub fn current_cycle(&self) -> u64 {
        self.current_cycle
    }

    pub fn reset_epoch(&self) -> u64 {
        self.reset_epoch
    }

    pub fn deferred_pending_len(&self) -> usize {
        self.deferred_queue.len()
    }

    pub fn advance_audio_cycle(&mut self, delta_cycles: u64) -> u64 {
        self.current_cycle = self.current_cycle.saturating_add(delta_cycles);
        self.current_cycle
    }

    pub fn allocate_rt(
        &mut self,
        requested_bytes: usize,
        owner_tag: u32,
    ) -> Result<AllocationReceipt, ArenaError> {
        if requested_bytes == 0 {
            return Err(ArenaError::ZeroAllocationRequest);
        }

        let primary_idx = match self
            .partitions
            .iter()
            .position(|p| p.config.block_size_bytes >= requested_bytes)
        {
            Some(idx) => idx,
            None => {
                let max_bytes = match self.partitions.last() {
                    Some(last) => last.config.block_size_bytes,
                    None => 0,
                };
                return Err(ArenaError::RequestExceedsLargestClass {
                    requested_bytes,
                    max_supported_bytes: max_bytes,
                });
            }
        };

        let mut target_idx = primary_idx;
        let mut fallback_steps: u64 = 0;

        if self.partitions[target_idx].free_head.is_none() {
            self.partitions[target_idx].alloc_failure_count = self.partitions[target_idx]
                .alloc_failure_count
                .saturating_add(1);
            if !self.policy.allow_oversize_class_fallback {
                return Err(ArenaError::ClassExhausted {
                    class_id: self.partitions[target_idx].config.class_id,
                    requested_bytes,
                });
            }
            let mut found = None;
            for candidate_idx in (primary_idx + 1)..self.partitions.len() {
                fallback_steps = fallback_steps.saturating_add(1);
                if self.partitions[candidate_idx].free_head.is_some() {
                    found = Some(candidate_idx);
                    break;
                }
            }
            match found {
                Some(idx) => {
                    target_idx = idx;
                    self.fallback_alloc_count = self.fallback_alloc_count.saturating_add(1);
                }
                None => {
                    return Err(ArenaError::ClassExhausted {
                        class_id: self.partitions[primary_idx].config.class_id,
                        requested_bytes,
                    });
                }
            }
        }

        let cycle = self.current_cycle;
        let partition = &mut self.partitions[target_idx];
        let slot_index = match partition.free_head {
            Some(idx) => idx,
            None => {
                return Err(ArenaError::ClassExhausted {
                    class_id: partition.config.class_id,
                    requested_bytes,
                });
            }
        };

        let slot = match partition.slots.get_mut(slot_index as usize) {
            Some(slot) => slot,
            None => {
                return Err(ArenaError::InvalidSlotIndex {
                    class_id: partition.config.class_id,
                    slot_index,
                    capacity: partition.config.block_capacity,
                });
            }
        };

        partition.free_head = slot.next_free_slot;
        slot.next_free_slot = None;
        slot.state = SlotState::Allocated;
        slot.requested_bytes = requested_bytes;
        slot.allocated_at_cycle = cycle;
        slot.owner_tag = owner_tag;

        let generation = slot.generation;
        let assigned_class_id = partition.config.class_id;
        let block_size_bytes = partition.config.block_size_bytes;

        partition.free_count = partition.free_count.saturating_sub(1);
        partition.in_use_count = partition.in_use_count.saturating_add(1);
        let occupied = partition.occupied_count();
        if occupied > partition.peak_in_use {
            partition.peak_in_use = occupied;
        }
        partition.total_alloc_ops = partition.total_alloc_ops.saturating_add(1);

        let estimated_wcet_ns =
            BASE_ALLOC_WCET_NS.saturating_add(fallback_steps.saturating_mul(FALLBACK_STEP_WCET_NS));
        if estimated_wcet_ns > partition.worst_alloc_wcet_ns {
            partition.worst_alloc_wcet_ns = estimated_wcet_ns;
        }

        let watermark_level = partition.watermark_level();

        Ok(AllocationReceipt {
            handle: AllocationHandle {
                class_id: assigned_class_id,
                slot_index,
                generation,
                owner_tag,
            },
            assigned_class_id,
            requested_bytes,
            block_size_bytes,
            internal_waste_bytes: block_size_bytes.saturating_sub(requested_bytes),
            used_fallback_class: fallback_steps > 0,
            estimated_wcet_ns,
            watermark_level,
        })
    }

    pub fn deallocate_rt(
        &mut self,
        handle: AllocationHandle,
    ) -> Result<DeallocationReceipt, ArenaError> {
        let partition_idx = self.resolve_partition_index(handle.class_id)?;
        let max_generation = self.policy.max_generation_before_wrap;
        let mut wrapped = false;

        let (next_generation, watermark_level) = {
            let partition = &mut self.partitions[partition_idx];
            let cap = partition.config.block_capacity;
            let slot = match partition.slots.get_mut(handle.slot_index as usize) {
                Some(s) => s,
                None => {
                    return Err(ArenaError::InvalidSlotIndex {
                        class_id: handle.class_id,
                        slot_index: handle.slot_index,
                        capacity: cap,
                    });
                }
            };

            if slot.generation != handle.generation {
                return Err(ArenaError::GenerationMismatch {
                    class_id: handle.class_id,
                    slot_index: handle.slot_index,
                    expected: slot.generation,
                    actual: handle.generation,
                });
            }

            match slot.state {
                SlotState::Free => {
                    return Err(ArenaError::DoubleFree {
                        class_id: handle.class_id,
                        slot_index: handle.slot_index,
                    });
                }
                SlotState::PendingDeferredReclaim => {
                    return Err(ArenaError::DuplicateDeferredReclaim {
                        class_id: handle.class_id,
                        slot_index: handle.slot_index,
                    });
                }
                SlotState::Allocated => {}
            }

            if slot.owner_tag != handle.owner_tag {
                return Err(ArenaError::OwnerTagMismatch {
                    class_id: handle.class_id,
                    slot_index: handle.slot_index,
                    expected: slot.owner_tag,
                    actual: handle.owner_tag,
                });
            }

            let next_value = if slot.generation >= max_generation {
                wrapped = true;
                INITIAL_GENERATION
            } else {
                slot.generation.saturating_add(1)
            };

            slot.state = SlotState::Free;
            slot.generation = next_value;
            slot.requested_bytes = 0;
            slot.allocated_at_cycle = 0;
            slot.owner_tag = 0;
            slot.next_free_slot = partition.free_head;

            partition.free_head = Some(handle.slot_index);
            partition.in_use_count = partition.in_use_count.saturating_sub(1);
            partition.free_count = partition.free_count.saturating_add(1);
            partition.total_free_ops = partition.total_free_ops.saturating_add(1);

            if BASE_FREE_WCET_NS > partition.worst_free_wcet_ns {
                partition.worst_free_wcet_ns = BASE_FREE_WCET_NS;
            }

            (next_value, partition.watermark_level())
        };

        if wrapped {
            self.generation_wrap_count = self.generation_wrap_count.saturating_add(1);
        }

        Ok(DeallocationReceipt {
            class_id: handle.class_id,
            slot_index: handle.slot_index,
            next_generation,
            estimated_wcet_ns: BASE_FREE_WCET_NS,
            watermark_level,
        })
    }

    pub fn enqueue_deferred_reclaim(
        &mut self,
        handle: AllocationHandle,
        source_thread_id: u64,
    ) -> Result<usize, ArenaError> {
        if self.deferred_queue.len() >= self.policy.deferred_queue_capacity {
            return Err(ArenaError::DeferredQueueFull {
                capacity: self.policy.deferred_queue_capacity,
            });
        }

        let partition_idx = self.resolve_partition_index(handle.class_id)?;
        let partition = &mut self.partitions[partition_idx];
        let cap = partition.config.block_capacity;
        let slot = match partition.slots.get_mut(handle.slot_index as usize) {
            Some(s) => s,
            None => {
                return Err(ArenaError::InvalidSlotIndex {
                    class_id: handle.class_id,
                    slot_index: handle.slot_index,
                    capacity: cap,
                });
            }
        };

        if slot.generation != handle.generation {
            return Err(ArenaError::GenerationMismatch {
                class_id: handle.class_id,
                slot_index: handle.slot_index,
                expected: slot.generation,
                actual: handle.generation,
            });
        }

        match slot.state {
            SlotState::Free => {
                return Err(ArenaError::DoubleFree {
                    class_id: handle.class_id,
                    slot_index: handle.slot_index,
                });
            }
            SlotState::PendingDeferredReclaim => {
                return Err(ArenaError::DuplicateDeferredReclaim {
                    class_id: handle.class_id,
                    slot_index: handle.slot_index,
                });
            }
            SlotState::Allocated => {}
        }

        if slot.owner_tag != handle.owner_tag {
            return Err(ArenaError::OwnerTagMismatch {
                class_id: handle.class_id,
                slot_index: handle.slot_index,
                expected: slot.owner_tag,
                actual: handle.owner_tag,
            });
        }

        slot.state = SlotState::PendingDeferredReclaim;
        partition.in_use_count = partition.in_use_count.saturating_sub(1);
        partition.pending_reclaim_count = partition.pending_reclaim_count.saturating_add(1);

        self.deferred_queue.push_back(DeferredReclaimEntry {
            handle,
            source_thread_id,
            enqueued_at_cycle: self.current_cycle,
        });

        Ok(self.deferred_queue.len())
    }

    pub fn drain_deferred_reclamations(
        &mut self,
        budget_override: Option<usize>,
    ) -> Result<DeferredDrainReport, ArenaError> {
        let cycle_limit = match budget_override {
            Some(limit) if limit < self.policy.max_deferred_drain_per_cycle => limit,
            _ => self.policy.max_deferred_drain_per_cycle,
        };

        let mut reclaimed_count = 0usize;
        let max_generation = self.policy.max_generation_before_wrap;

        while reclaimed_count < cycle_limit {
            let entry = match self.deferred_queue.pop_front() {
                Some(item) => item,
                None => break,
            };
            let _ = entry.source_thread_id;
            let _ = entry.enqueued_at_cycle;

            let partition_idx = self.resolve_partition_index(entry.handle.class_id)?;
            let mut wrapped = false;

            {
                let partition = &mut self.partitions[partition_idx];
                let cap = partition.config.block_capacity;
                let slot = match partition.slots.get_mut(entry.handle.slot_index as usize) {
                    Some(s) => s,
                    None => {
                        return Err(ArenaError::InvalidSlotIndex {
                            class_id: entry.handle.class_id,
                            slot_index: entry.handle.slot_index,
                            capacity: cap,
                        });
                    }
                };

                if slot.state != SlotState::PendingDeferredReclaim
                    || slot.generation != entry.handle.generation
                {
                    return Err(ArenaError::IntegrityViolation {
                        detail: format!(
                            "延迟回收条目与档位 {} 槽位 {} 状态不一致",
                            entry.handle.class_id, entry.handle.slot_index
                        ),
                    });
                }

                let next_value = if slot.generation >= max_generation {
                    wrapped = true;
                    INITIAL_GENERATION
                } else {
                    slot.generation.saturating_add(1)
                };

                slot.state = SlotState::Free;
                slot.generation = next_value;
                slot.requested_bytes = 0;
                slot.allocated_at_cycle = 0;
                slot.owner_tag = 0;
                slot.next_free_slot = partition.free_head;

                partition.free_head = Some(entry.handle.slot_index);
                partition.pending_reclaim_count = partition.pending_reclaim_count.saturating_sub(1);
                partition.free_count = partition.free_count.saturating_add(1);
                partition.total_free_ops = partition.total_free_ops.saturating_add(1);
            }

            if wrapped {
                self.generation_wrap_count = self.generation_wrap_count.saturating_add(1);
            }
            reclaimed_count = reclaimed_count.saturating_add(1);
        }

        let remaining_pending_count = self.deferred_queue.len();
        let estimated_wcet_ns =
            (reclaimed_count as u64).saturating_mul(DEFERRED_ITEM_DRAIN_WCET_NS);
        if estimated_wcet_ns > self.worst_drain_wcet_ns {
            self.worst_drain_wcet_ns = estimated_wcet_ns;
        }

        Ok(DeferredDrainReport {
            reclaimed_count,
            remaining_pending_count,
            truncated_by_cycle_budget: remaining_pending_count > 0
                && reclaimed_count == cycle_limit,
            estimated_wcet_ns,
        })
    }

    pub fn audit_leaks(&self, min_age_override: Option<u64>) -> LeakAuditSnapshot {
        let mut total_active_blocks = 0usize;
        let mut total_pending_reclaim_blocks = 0usize;
        let mut suspect_block_bytes = 0usize;
        let mut suspects = Vec::new();
        let mut owner_summaries: BTreeMap<u32, OwnerLeakSummary> = BTreeMap::new();
        let mut class_watermarks = BTreeMap::new();
        let mut diagnostics = Vec::new();

        for partition in &self.partitions {
            let class_id = partition.config.class_id;
            let watermark = partition.watermark_level();
            class_watermarks.insert(class_id, watermark);
            if watermark != WatermarkLevel::Normal {
                diagnostics.push(format!(
                    "档位 {}（{} 字节）处于{}，当前占用 {}/{}",
                    class_id,
                    partition.config.block_size_bytes,
                    watermark,
                    partition.occupied_count(),
                    partition.config.block_capacity
                ));
            }

            let age_threshold = match min_age_override {
                Some(override_cycles) => override_cycles,
                None => partition.config.leak_age_cycles,
            };

            for (idx, slot) in partition.slots.iter().enumerate() {
                if slot.state == SlotState::Free {
                    continue;
                }
                match slot.state {
                    SlotState::Allocated => {
                        total_active_blocks = total_active_blocks.saturating_add(1);
                    }
                    SlotState::PendingDeferredReclaim => {
                        total_pending_reclaim_blocks =
                            total_pending_reclaim_blocks.saturating_add(1);
                    }
                    SlotState::Free => {}
                }

                let age_cycles = self.current_cycle.saturating_sub(slot.allocated_at_cycle);
                let is_suspect = age_cycles >= age_threshold;

                let entry =
                    owner_summaries
                        .entry(slot.owner_tag)
                        .or_insert_with(|| OwnerLeakSummary {
                            owner_tag: slot.owner_tag,
                            active_block_count: 0,
                            active_block_bytes: 0,
                            suspect_block_count: 0,
                            suspect_block_bytes: 0,
                            oldest_age_cycles: 0,
                        });

                entry.active_block_count = entry.active_block_count.saturating_add(1);
                entry.active_block_bytes = entry
                    .active_block_bytes
                    .saturating_add(partition.config.block_size_bytes);
                if age_cycles > entry.oldest_age_cycles {
                    entry.oldest_age_cycles = age_cycles;
                }

                if is_suspect {
                    entry.suspect_block_count = entry.suspect_block_count.saturating_add(1);
                    entry.suspect_block_bytes = entry
                        .suspect_block_bytes
                        .saturating_add(partition.config.block_size_bytes);
                    suspect_block_bytes =
                        suspect_block_bytes.saturating_add(partition.config.block_size_bytes);
                    suspects.push(LeakSuspectRecord {
                        handle: AllocationHandle {
                            class_id,
                            slot_index: idx as u32,
                            generation: slot.generation,
                            owner_tag: slot.owner_tag,
                        },
                        state: slot.state,
                        requested_bytes: slot.requested_bytes,
                        block_size_bytes: partition.config.block_size_bytes,
                        allocated_at_cycle: slot.allocated_at_cycle,
                        age_cycles,
                    });
                }
            }
        }

        if !suspects.is_empty() {
            diagnostics.push(format!(
                "泄漏审计发现 {} 个超时未释放块，累计占用 {} 字节",
                suspects.len(),
                suspect_block_bytes
            ));
        } else if diagnostics.is_empty() {
            diagnostics.push(String::from("当前无泄漏嫌疑块且各档位水位正常"));
        }

        LeakAuditSnapshot {
            audit_cycle: self.current_cycle,
            total_active_blocks,
            total_pending_reclaim_blocks,
            suspect_count: suspects.len(),
            suspect_block_bytes,
            suspects,
            owner_summaries,
            class_watermarks,
            diagnostics,
        }
    }

    pub fn evaluate_health_and_wcet(&self) -> ArenaHealthReport {
        let mut total_capacity_bytes = 0usize;
        let mut total_committed_block_bytes = 0usize;
        let mut total_requested_bytes = 0usize;
        let mut worst_alloc_wcet_ns = 0u64;
        let mut worst_free_wcet_ns = 0u64;
        let mut alloc_failure_count = 0u64;
        let mut class_metrics = Vec::with_capacity(self.partitions.len());
        let mut diagnostics = Vec::new();
        let mut verdict = HealthVerdict::Healthy;

        for partition in &self.partitions {
            let class_cap_bytes = partition
                .config
                .block_capacity
                .saturating_mul(partition.config.block_size_bytes);
            let occupied = partition.occupied_count();
            let class_committed_bytes = occupied.saturating_mul(partition.config.block_size_bytes);
            let class_requested_bytes = partition.active_requested_bytes();

            total_capacity_bytes = total_capacity_bytes.saturating_add(class_cap_bytes);
            total_committed_block_bytes =
                total_committed_block_bytes.saturating_add(class_committed_bytes);
            total_requested_bytes = total_requested_bytes.saturating_add(class_requested_bytes);

            if partition.worst_alloc_wcet_ns > worst_alloc_wcet_ns {
                worst_alloc_wcet_ns = partition.worst_alloc_wcet_ns;
            }
            if partition.worst_free_wcet_ns > worst_free_wcet_ns {
                worst_free_wcet_ns = partition.worst_free_wcet_ns;
            }
            alloc_failure_count = alloc_failure_count.saturating_add(partition.alloc_failure_count);

            let watermark = partition.watermark_level();
            let util_bps = partition.utilization_bps();
            let frag_bps = partition.internal_fragmentation_bps();
            let alloc_exceeded =
                partition.worst_alloc_wcet_ns > partition.config.wcet_alloc_budget_ns;
            let free_exceeded = partition.worst_free_wcet_ns > partition.config.wcet_free_budget_ns;

            match watermark {
                WatermarkLevel::Exhausted | WatermarkLevel::Critical => {
                    verdict = HealthVerdict::Critical;
                    diagnostics.push(format!(
                        "档位 {} 水位严重告警：{}（占用率 {} 万分比）",
                        partition.config.class_id, watermark, util_bps
                    ));
                }
                WatermarkLevel::High => {
                    if verdict == HealthVerdict::Healthy {
                        verdict = HealthVerdict::Warning;
                    }
                    diagnostics.push(format!(
                        "档位 {} 触发高水位预警（占用率 {} 万分比）",
                        partition.config.class_id, util_bps
                    ));
                }
                WatermarkLevel::Normal => {}
            }

            if alloc_exceeded {
                verdict = HealthVerdict::Critical;
                diagnostics.push(format!(
                    "档位 {} 分配最坏耗时 {} 纳秒超出预算 {} 纳秒",
                    partition.config.class_id,
                    partition.worst_alloc_wcet_ns,
                    partition.config.wcet_alloc_budget_ns
                ));
            }
            if free_exceeded {
                verdict = HealthVerdict::Critical;
                diagnostics.push(format!(
                    "档位 {} 释放最坏耗时 {} 纳秒超出预算 {} 纳秒",
                    partition.config.class_id,
                    partition.worst_free_wcet_ns,
                    partition.config.wcet_free_budget_ns
                ));
            }

            class_metrics.push(ClassHealthMetrics {
                class_id: partition.config.class_id,
                block_size_bytes: partition.config.block_size_bytes,
                capacity: partition.config.block_capacity,
                free_count: partition.free_count,
                in_use_count: partition.in_use_count,
                pending_reclaim_count: partition.pending_reclaim_count,
                peak_in_use: partition.peak_in_use,
                utilization_bps: util_bps,
                internal_fragmentation_bps: frag_bps,
                watermark_level: watermark,
                worst_alloc_wcet_ns: partition.worst_alloc_wcet_ns,
                worst_free_wcet_ns: partition.worst_free_wcet_ns,
                alloc_wcet_exceeded: alloc_exceeded,
                free_wcet_exceeded: free_exceeded,
            });
        }

        let overall_utilization_bps = if total_capacity_bytes == 0 {
            0
        } else {
            (((total_committed_block_bytes as u64).saturating_mul(BPS_DENOMINATOR))
                / (total_capacity_bytes as u64)) as u16
        };

        let overall_fragmentation_bps = if total_committed_block_bytes == 0 {
            0
        } else {
            let wasted = total_committed_block_bytes.saturating_sub(total_requested_bytes) as u64;
            ((wasted.saturating_mul(BPS_DENOMINATOR)) / (total_committed_block_bytes as u64)) as u16
        };

        if overall_fragmentation_bps > self.policy.max_fragmentation_bps {
            if verdict == HealthVerdict::Healthy {
                verdict = HealthVerdict::Warning;
            }
            diagnostics.push(format!(
                "全局内部碎片率 {} 万分比高于阈值 {} 万分比，建议微调尺寸档位",
                overall_fragmentation_bps, self.policy.max_fragmentation_bps
            ));
        }

        let estimated_cycle_wcet_ns = worst_alloc_wcet_ns
            .saturating_add(worst_free_wcet_ns)
            .saturating_add(self.worst_drain_wcet_ns);
        let wcet_budget_exceeded = estimated_cycle_wcet_ns > self.policy.total_wcet_budget_ns;
        if wcet_budget_exceeded {
            verdict = HealthVerdict::Critical;
            diagnostics.push(format!(
                "单音频周期估算最坏总耗时 {} 纳秒超出总预算 {} 纳秒",
                estimated_cycle_wcet_ns, self.policy.total_wcet_budget_ns
            ));
        }

        if diagnostics.is_empty() {
            diagnostics.push(String::from(
                "内存池运行健康，碎片率与实时最坏耗时均处于预算内",
            ));
        }

        ArenaHealthReport {
            current_cycle: self.current_cycle,
            reset_epoch: self.reset_epoch,
            verdict,
            total_capacity_bytes,
            total_committed_block_bytes,
            total_requested_bytes,
            overall_utilization_bps,
            overall_fragmentation_bps,
            worst_alloc_wcet_ns,
            worst_free_wcet_ns,
            worst_drain_wcet_ns: self.worst_drain_wcet_ns,
            estimated_cycle_wcet_ns,
            wcet_budget_exceeded,
            fallback_alloc_count: self.fallback_alloc_count,
            alloc_failure_count,
            generation_wrap_count: self.generation_wrap_count,
            class_metrics,
            diagnostics,
        }
    }

    pub fn verify_integrity(&self) -> Result<IntegrityReport, ArenaError> {
        let mut total_slots = 0usize;
        let mut total_free_slots = 0usize;
        let mut total_in_use_slots = 0usize;
        let mut total_pending_reclaim_slots = 0usize;

        for partition in &self.partitions {
            let cap = partition.config.block_capacity;
            if partition.slots.len() != cap {
                return Err(ArenaError::IntegrityViolation {
                    detail: format!(
                        "档位 {} 槽位数组长度 {} 与配置容量 {} 不一致",
                        partition.config.class_id,
                        partition.slots.len(),
                        cap
                    ),
                });
            }

            let sum = partition
                .free_count
                .saturating_add(partition.in_use_count)
                .saturating_add(partition.pending_reclaim_count);
            if sum != cap {
                return Err(ArenaError::IntegrityViolation {
                    detail: format!(
                        "档位 {} 槽位计数不守恒（空闲 {} + 已用 {} + 待回收 {} != {}）",
                        partition.config.class_id,
                        partition.free_count,
                        partition.in_use_count,
                        partition.pending_reclaim_count,
                        cap
                    ),
                });
            }

            let mut visited_free = BTreeSet::new();
            let mut cursor = partition.free_head;
            while let Some(idx) = cursor {
                if !visited_free.insert(idx) {
                    return Err(ArenaError::IntegrityViolation {
                        detail: format!(
                            "档位 {} 空闲链表检测到环路或重复节点 {}",
                            partition.config.class_id, idx
                        ),
                    });
                }
                let slot = match partition.slots.get(idx as usize) {
                    Some(s) => s,
                    None => {
                        return Err(ArenaError::IntegrityViolation {
                            detail: format!(
                                "档位 {} 空闲链表包含越界索引 {}",
                                partition.config.class_id, idx
                            ),
                        });
                    }
                };
                if slot.state != SlotState::Free {
                    return Err(ArenaError::IntegrityViolation {
                        detail: format!(
                            "档位 {} 空闲链表节点 {} 的状态为{}而非空闲",
                            partition.config.class_id, idx, slot.state
                        ),
                    });
                }
                cursor = slot.next_free_slot;
            }

            if visited_free.len() != partition.free_count {
                return Err(ArenaError::IntegrityViolation {
                    detail: format!(
                        "档位 {} 空闲链表遍历节点数 {} 与记录空闲数 {} 不一致",
                        partition.config.class_id,
                        visited_free.len(),
                        partition.free_count
                    ),
                });
            }

            let mut counted_in_use = 0usize;
            let mut counted_pending = 0usize;
            for slot in &partition.slots {
                match slot.state {
                    SlotState::Free => {}
                    SlotState::Allocated => counted_in_use = counted_in_use.saturating_add(1),
                    SlotState::PendingDeferredReclaim => {
                        counted_pending = counted_pending.saturating_add(1)
                    }
                }
            }
            if counted_in_use != partition.in_use_count
                || counted_pending != partition.pending_reclaim_count
            {
                return Err(ArenaError::IntegrityViolation {
                    detail: format!(
                        "档位 {} 扫描状态计数与元数据不匹配",
                        partition.config.class_id
                    ),
                });
            }

            total_slots = total_slots.saturating_add(cap);
            total_free_slots = total_free_slots.saturating_add(partition.free_count);
            total_in_use_slots = total_in_use_slots.saturating_add(partition.in_use_count);
            total_pending_reclaim_slots =
                total_pending_reclaim_slots.saturating_add(partition.pending_reclaim_count);
        }

        if self.deferred_queue.len() != total_pending_reclaim_slots {
            return Err(ArenaError::IntegrityViolation {
                detail: format!(
                    "延迟回收队列长度 {} 与全池待回收槽位总数 {} 不一致",
                    self.deferred_queue.len(),
                    total_pending_reclaim_slots
                ),
            });
        }

        for entry in &self.deferred_queue {
            let partition_idx = self.resolve_partition_index(entry.handle.class_id)?;
            let partition = &self.partitions[partition_idx];
            let slot = match partition.slots.get(entry.handle.slot_index as usize) {
                Some(s) => s,
                None => {
                    return Err(ArenaError::IntegrityViolation {
                        detail: format!("延迟回收队列包含越界槽位索引 {}", entry.handle.slot_index),
                    });
                }
            };
            if slot.state != SlotState::PendingDeferredReclaim
                || slot.generation != entry.handle.generation
            {
                return Err(ArenaError::IntegrityViolation {
                    detail: format!(
                        "延迟回收队列中的句柄（档位 {} 槽位 {}）与槽位状态不匹配",
                        entry.handle.class_id, entry.handle.slot_index
                    ),
                });
            }
        }

        Ok(IntegrityReport {
            total_classes: self.partitions.len(),
            total_slots,
            total_free_slots,
            total_in_use_slots,
            total_pending_reclaim_slots,
            deferred_queue_len: self.deferred_queue.len(),
            summary: format!(
                "完整性校验通过：共 {} 个档位 {} 个槽位（空闲 {}，已用 {}，待延迟回收 {}）",
                self.partitions.len(),
                total_slots,
                total_free_slots,
                total_in_use_slots,
                total_pending_reclaim_slots
            ),
        })
    }

    pub fn deterministic_reset(&mut self) {
        let max_generation = self.policy.max_generation_before_wrap;
        for partition in &mut self.partitions {
            let cap = partition.config.block_capacity;
            for (idx, slot) in partition.slots.iter_mut().enumerate() {
                if slot.generation >= max_generation {
                    slot.generation = INITIAL_GENERATION;
                    self.generation_wrap_count = self.generation_wrap_count.saturating_add(1);
                } else {
                    slot.generation = slot.generation.saturating_add(1);
                }
                slot.state = SlotState::Free;
                slot.requested_bytes = 0;
                slot.allocated_at_cycle = 0;
                slot.owner_tag = 0;
                slot.next_free_slot = if idx + 1 < cap {
                    Some((idx + 1) as u32)
                } else {
                    None
                };
            }
            partition.free_head = if cap > 0 { Some(0) } else { None };
            partition.free_count = cap;
            partition.in_use_count = 0;
            partition.pending_reclaim_count = 0;
            partition.peak_in_use = 0;
            partition.worst_alloc_wcet_ns = 0;
            partition.worst_free_wcet_ns = 0;
        }
        self.deferred_queue.clear();
        self.worst_drain_wcet_ns = 0;
        self.reset_epoch = self.reset_epoch.saturating_add(1);
    }

    fn resolve_partition_index(&self, class_id: u16) -> Result<usize, ArenaError> {
        match self.class_index_by_id.get(&class_id) {
            Some(idx) => Ok(*idx),
            None => Err(ArenaError::UnknownClassId { class_id }),
        }
    }
}

#[cfg(test)]
mod tests;
