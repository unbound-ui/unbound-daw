use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const BPS_DENOMINATOR: u128 = 10_000;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UndoEntryId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UndoGroupId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BranchId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UndoPayloadKind {
    ParameterAutomation,
    MidiEventDelta,
    ClipArrangement,
    PluginStateChunk,
    AudioWaveformBuffer,
    RoutingTopology,
    ProjectMetadata,
}

impl UndoPayloadKind {
    pub fn base_retention_weight(self) -> u32 {
        match self {
            Self::ProjectMetadata => 90,
            Self::RoutingTopology => 85,
            Self::ClipArrangement => 75,
            Self::MidiEventDelta => 70,
            Self::ParameterAutomation => 60,
            Self::PluginStateChunk => 40,
            Self::AudioWaveformBuffer => 25,
        }
    }

    pub fn can_spill_to_disk(self) -> bool {
        matches!(
            self,
            Self::PluginStateChunk | Self::AudioWaveformBuffer | Self::ClipArrangement
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ParameterAutomation => "参数自动化增量",
            Self::MidiEventDelta => "MIDI事件增量",
            Self::ClipArrangement => "片段编排变更",
            Self::PluginStateChunk => "插件状态块",
            Self::AudioWaveformBuffer => "音频波形缓冲区",
            Self::RoutingTopology => "路由拓扑变更",
            Self::ProjectMetadata => "工程元数据变更",
        }
    }

    fn discriminant_byte(self) -> u8 {
        match self {
            Self::ParameterAutomation => 1,
            Self::MidiEventDelta => 2,
            Self::ClipArrangement => 3,
            Self::PluginStateChunk => 4,
            Self::AudioWaveformBuffer => 5,
            Self::RoutingTopology => 6,
            Self::ProjectMetadata => 7,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PayloadStorageTier {
    InMemoryHot,
    CompressedInMemory,
    SpilledToDisk,
}

impl PayloadStorageTier {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::InMemoryHot => "内存热态",
            Self::CompressedInMemory => "内存压缩态",
            Self::SpilledToDisk => "磁盘换出态",
        }
    }

    fn discriminant_byte(self) -> u8 {
        match self {
            Self::InMemoryHot => 1,
            Self::CompressedInMemory => 2,
            Self::SpilledToDisk => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ProtectionReason {
    ActiveCursor,
    RecentFloorWindow,
    SavedCheckpoint,
    UserPinned,
    OpenTransaction,
    RedoProtected,
    StructuralAnchor,
}

impl ProtectionReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ActiveCursor => "当前撤销游标保护",
            Self::RecentFloorWindow => "最近步数保底窗口保护",
            Self::SavedCheckpoint => "工程保存点保护",
            Self::UserPinned => "用户手动置顶保护",
            Self::OpenTransaction => "未提交事务保护",
            Self::RedoProtected => "重做栈保护",
            Self::StructuralAnchor => "结构关键帧锚点保护",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EvictionStrategy {
    FifoOldestFirst,
    InactiveBranchThenOldest,
    LargestHeavyPayloadFirst,
    WeightedCostBenefit,
    SpillBeforeDrop,
}

impl EvictionStrategy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FifoOldestFirst => "先进先出最旧优先",
            Self::InactiveBranchThenOldest => "非活跃分支优先再按最旧淘汰",
            Self::LargestHeavyPayloadFirst => "超大载荷优先回收",
            Self::WeightedCostBenefit => "加权收益评分淘汰",
            Self::SpillBeforeDrop => "先压缩换出后硬淘汰",
        }
    }

    fn discriminant_byte(self) -> u8 {
        match self {
            Self::FifoOldestFirst => 1,
            Self::InactiveBranchThenOldest => 2,
            Self::LargestHeavyPayloadFirst => 3,
            Self::WeightedCostBenefit => 4,
            Self::SpillBeforeDrop => 5,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WatermarkBand {
    Normal,
    Warning,
    HighEvicting,
    CriticalEmergency,
    CapExceededBlocked,
}

impl WatermarkBand {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Normal => "正常水位",
            Self::Warning => "预警水位",
            Self::HighEvicting => "高水位回收中",
            Self::CriticalEmergency => "临界应急回收",
            Self::CapExceededBlocked => "超上限且受保护阻塞",
        }
    }

    fn discriminant_byte(self) -> u8 {
        match self {
            Self::Normal => 1,
            Self::Warning => 2,
            Self::HighEvicting => 3,
            Self::CriticalEmergency => 4,
            Self::CapExceededBlocked => 5,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EvictionActionKind {
    CompressInMemory,
    SpillToDisk,
    HardDrop,
}

impl EvictionActionKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::CompressInMemory => "内存压缩降载",
            Self::SpillToDisk => "载荷换出至磁盘",
            Self::HardDrop => "硬淘汰释放",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UndoWatermarkError {
    InvalidHardCapBytes {
        hard_cap_bytes: u64,
    },
    InvalidWatermarkOrder {
        low_bps: u16,
        warning_bps: u16,
        high_bps: u16,
        critical_bps: u16,
    },
    InvalidCompressionRatioBps {
        compression_ratio_bps: u16,
    },
    InvalidMaxEntryCount,
    InvalidSingleEntryCap {
        max_single_entry_bytes: u64,
        hard_cap_bytes: u64,
    },
    InvalidMetadataStubBytes {
        metadata_stub_bytes: u64,
        max_single_entry_bytes: u64,
    },
    InvalidCategoryBudget {
        kind: UndoPayloadKind,
        budget_bytes: u64,
        hard_cap_bytes: u64,
    },
    InvalidEntryId,
    InvalidGroupId,
    DuplicateEntryId {
        entry_id: UndoEntryId,
    },
    EmptyEntryLabel {
        entry_id: UndoEntryId,
    },
    ZeroPayloadBytes {
        entry_id: UndoEntryId,
    },
    EntryExceedsSingleCap {
        entry_id: UndoEntryId,
        raw_bytes: u64,
        max_single_entry_bytes: u64,
    },
    EntryNotFound {
        entry_id: UndoEntryId,
    },
    TransactionAlreadyOpen {
        active_group: UndoGroupId,
    },
    NoOpenTransaction,
    UndoStackEmpty,
    RedoStackEmpty,
    EntryNotSpilled {
        entry_id: UndoEntryId,
    },
    RehydrateExceedsHardCap {
        entry_id: UndoEntryId,
        required_bytes: u64,
        hard_cap_bytes: u64,
    },
    CannotPinInactiveEntry {
        entry_id: UndoEntryId,
    },
}

impl UndoWatermarkError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidHardCapBytes { hard_cap_bytes } => {
                format!(
                    "撤销栈内存硬上限无效：当前值为 {} 字节，必须大于 0",
                    hard_cap_bytes
                )
            }
            Self::InvalidWatermarkOrder {
                low_bps,
                warning_bps,
                high_bps,
                critical_bps,
            } => format!(
                "水位阈值顺序无效：必须满足 0 < 低水位({}) < 预警({}) < 高水位({}) < 临界({}) <= 10000",
                low_bps, warning_bps, high_bps, critical_bps
            ),
            Self::InvalidCompressionRatioBps {
                compression_ratio_bps,
            } => format!(
                "内存压缩比基点无效：当前值为 {}，允许范围为 1000..=9500",
                compression_ratio_bps
            ),
            Self::InvalidMaxEntryCount => String::from("最大撤销条目数上限无效：必须大于 0"),
            Self::InvalidSingleEntryCap {
                max_single_entry_bytes,
                hard_cap_bytes,
            } => format!(
                "单条目内存上限无效：单条目上限 {} 字节必须大于 0 且不超过总硬上限 {} 字节",
                max_single_entry_bytes, hard_cap_bytes
            ),
            Self::InvalidMetadataStubBytes {
                metadata_stub_bytes,
                max_single_entry_bytes,
            } => format!(
                "磁盘换出元数据存根大小无效：存根 {} 字节必须大于 0 且小于单条目上限 {} 字节",
                metadata_stub_bytes, max_single_entry_bytes
            ),
            Self::InvalidCategoryBudget {
                kind,
                budget_bytes,
                hard_cap_bytes,
            } => format!(
                "分类预算无效：{} 预算 {} 字节必须大于 0 且不超过总硬上限 {} 字节",
                kind.label_zh(),
                budget_bytes,
                hard_cap_bytes
            ),
            Self::InvalidEntryId => String::from("撤销条目编号无效：编号必须大于 0"),
            Self::InvalidGroupId => String::from("事务分组编号无效：编号必须大于 0"),
            Self::DuplicateEntryId { entry_id } => {
                format!("撤销条目编号重复：条目 #{} 已存在", entry_id.0)
            }
            Self::EmptyEntryLabel { entry_id } => {
                format!("撤销条目 #{} 描述标签不能为空", entry_id.0)
            }
            Self::ZeroPayloadBytes { entry_id } => {
                format!("撤销条目 #{} 原始载荷大小必须大于 0 字节", entry_id.0)
            }
            Self::EntryExceedsSingleCap {
                entry_id,
                raw_bytes,
                max_single_entry_bytes,
            } => format!(
                "撤销条目 #{} 载荷 {} 字节超过单条目上限 {} 字节且不允许换出磁盘",
                entry_id.0, raw_bytes, max_single_entry_bytes
            ),
            Self::EntryNotFound { entry_id } => {
                format!("未找到指定的撤销条目：#{}", entry_id.0)
            }
            Self::TransactionAlreadyOpen { active_group } => {
                format!(
                    "当前已存在未提交的事务分组 #{}，不能重复开启",
                    active_group.0
                )
            }
            Self::NoOpenTransaction => String::from("当前没有正在进行的撤销事务，无法提交"),
            Self::UndoStackEmpty => String::from("撤销栈为空，无法继续执行撤销操作"),
            Self::RedoStackEmpty => String::from("重做栈为空，无法继续执行重做操作"),
            Self::EntryNotSpilled { entry_id } => {
                format!("撤销条目 #{} 当前未处于磁盘换出状态，无需回载", entry_id.0)
            }
            Self::RehydrateExceedsHardCap {
                entry_id,
                required_bytes,
                hard_cap_bytes,
            } => format!(
                "回载撤销条目 #{} 需要 {} 字节内存，淘汰受保护外条目后仍超过硬上限 {} 字节",
                entry_id.0, required_bytes, hard_cap_bytes
            ),
            Self::CannotPinInactiveEntry { entry_id } => {
                format!("撤销条目 #{} 属于已废弃分支，不允许置顶保护", entry_id.0)
            }
        }
    }
}

impl fmt::Display for UndoWatermarkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for UndoWatermarkError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UndoMemoryCapPolicy {
    pub hard_cap_bytes: u64,
    pub target_low_watermark_bps: u16,
    pub warning_watermark_bps: u16,
    pub high_watermark_bps: u16,
    pub critical_watermark_bps: u16,
    pub min_retained_undo_steps: usize,
    pub max_entry_count: usize,
    pub max_single_entry_bytes: u64,
    pub metadata_stub_bytes: u64,
    pub protect_savepoint: bool,
    pub protect_redo_stack: bool,
    pub allow_disk_spill: bool,
    pub allow_in_memory_compression: bool,
    pub compression_ratio_bps: u16,
    pub eviction_strategy: EvictionStrategy,
    pub hysteresis_cooldown_ticks: u64,
    pub category_budgets_bytes: BTreeMap<UndoPayloadKind, u64>,
}

impl UndoMemoryCapPolicy {
    pub fn desktop_default() -> Self {
        let mut category_budgets_bytes = BTreeMap::new();
        category_budgets_bytes.insert(UndoPayloadKind::AudioWaveformBuffer, 128 * 1024 * 1024);
        category_budgets_bytes.insert(UndoPayloadKind::PluginStateChunk, 96 * 1024 * 1024);
        Self {
            hard_cap_bytes: 256 * 1024 * 1024,
            target_low_watermark_bps: 6_500,
            warning_watermark_bps: 7_500,
            high_watermark_bps: 8_500,
            critical_watermark_bps: 9_500,
            min_retained_undo_steps: 8,
            max_entry_count: 2_048,
            max_single_entry_bytes: 64 * 1024 * 1024,
            metadata_stub_bytes: 256,
            protect_savepoint: true,
            protect_redo_stack: false,
            allow_disk_spill: true,
            allow_in_memory_compression: true,
            compression_ratio_bps: 4_500,
            eviction_strategy: EvictionStrategy::SpillBeforeDrop,
            hysteresis_cooldown_ticks: 0,
            category_budgets_bytes,
        }
    }

    pub fn validate(&self) -> Result<(), UndoWatermarkError> {
        if self.hard_cap_bytes == 0 {
            return Err(UndoWatermarkError::InvalidHardCapBytes {
                hard_cap_bytes: self.hard_cap_bytes,
            });
        }
        if self.target_low_watermark_bps == 0
            || self.target_low_watermark_bps >= self.warning_watermark_bps
            || self.warning_watermark_bps >= self.high_watermark_bps
            || self.high_watermark_bps >= self.critical_watermark_bps
            || self.critical_watermark_bps > 10_000
        {
            return Err(UndoWatermarkError::InvalidWatermarkOrder {
                low_bps: self.target_low_watermark_bps,
                warning_bps: self.warning_watermark_bps,
                high_bps: self.high_watermark_bps,
                critical_bps: self.critical_watermark_bps,
            });
        }
        if self.compression_ratio_bps < 1_000 || self.compression_ratio_bps > 9_500 {
            return Err(UndoWatermarkError::InvalidCompressionRatioBps {
                compression_ratio_bps: self.compression_ratio_bps,
            });
        }
        if self.max_entry_count == 0 {
            return Err(UndoWatermarkError::InvalidMaxEntryCount);
        }
        if self.max_single_entry_bytes == 0 || self.max_single_entry_bytes > self.hard_cap_bytes {
            return Err(UndoWatermarkError::InvalidSingleEntryCap {
                max_single_entry_bytes: self.max_single_entry_bytes,
                hard_cap_bytes: self.hard_cap_bytes,
            });
        }
        if self.metadata_stub_bytes == 0 || self.metadata_stub_bytes >= self.max_single_entry_bytes
        {
            return Err(UndoWatermarkError::InvalidMetadataStubBytes {
                metadata_stub_bytes: self.metadata_stub_bytes,
                max_single_entry_bytes: self.max_single_entry_bytes,
            });
        }
        for (&kind, &budget_bytes) in &self.category_budgets_bytes {
            if budget_bytes == 0 || budget_bytes > self.hard_cap_bytes {
                return Err(UndoWatermarkError::InvalidCategoryBudget {
                    kind,
                    budget_bytes,
                    hard_cap_bytes: self.hard_cap_bytes,
                });
            }
        }
        Ok(())
    }

    pub fn low_watermark_bytes(&self) -> u64 {
        scale_bps(self.hard_cap_bytes, self.target_low_watermark_bps)
    }

    pub fn warning_watermark_bytes(&self) -> u64 {
        scale_bps(self.hard_cap_bytes, self.warning_watermark_bps)
    }

    pub fn high_watermark_bytes(&self) -> u64 {
        scale_bps(self.hard_cap_bytes, self.high_watermark_bps)
    }

    pub fn critical_watermark_bytes(&self) -> u64 {
        scale_bps(self.hard_cap_bytes, self.critical_watermark_bps)
    }

    pub fn compressed_bytes_for(&self, raw_bytes: u64) -> u64 {
        let scaled = scale_bps(raw_bytes, self.compression_ratio_bps);
        scaled.max(self.metadata_stub_bytes).min(raw_bytes)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UndoEntryPushSpec {
    pub entry_id: UndoEntryId,
    pub label: String,
    pub kind: UndoPayloadKind,
    pub raw_payload_bytes: u64,
    pub branch_id: BranchId,
    pub structural_anchor: bool,
    pub compressible: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UndoEntryRecord {
    pub entry_id: UndoEntryId,
    pub label: String,
    pub kind: UndoPayloadKind,
    pub raw_payload_bytes: u64,
    pub resident_ram_bytes: u64,
    pub spilled_disk_bytes: u64,
    pub storage_tier: PayloadStorageTier,
    pub branch_id: BranchId,
    pub group_id: Option<UndoGroupId>,
    pub created_tick: u64,
    pub last_accessed_tick: u64,
    pub structural_anchor: bool,
    pub compressible: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WatermarkSnapshot {
    pub total_ram_bytes: u64,
    pub total_spilled_disk_bytes: u64,
    pub hard_cap_bytes: u64,
    pub low_watermark_bytes: u64,
    pub warning_watermark_bytes: u64,
    pub high_watermark_bytes: u64,
    pub critical_watermark_bytes: u64,
    pub utilization_bps: u16,
    pub entry_count: usize,
    pub active_undo_depth: usize,
    pub redo_depth: usize,
    pub inactive_branch_count: usize,
    pub band: WatermarkBand,
    pub over_budget_categories: BTreeSet<UndoPayloadKind>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedEvictionAction {
    pub entry_id: UndoEntryId,
    pub kind: UndoPayloadKind,
    pub action: EvictionActionKind,
    pub ram_before_bytes: u64,
    pub ram_after_bytes: u64,
    pub reclaimed_ram_bytes: u64,
    pub added_disk_bytes: u64,
    pub score: u64,
    pub reason_zh: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockedProtectedEntry {
    pub entry_id: UndoEntryId,
    pub resident_ram_bytes: u64,
    pub reasons: BTreeSet<ProtectionReason>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvictionPlan {
    pub triggered: bool,
    pub emergency_mode: bool,
    pub initial_ram_bytes: u64,
    pub target_ram_bytes: u64,
    pub projected_ram_bytes: u64,
    pub actions: Vec<PlannedEvictionAction>,
    pub blocked_entries: Vec<BlockedProtectedEntry>,
    pub shortfall_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvictionCycleReport {
    pub cycle_tick: u64,
    pub band_before: WatermarkBand,
    pub band_after: WatermarkBand,
    pub ram_before_bytes: u64,
    pub ram_after_bytes: u64,
    pub reclaimed_ram_bytes: u64,
    pub compressed_count: usize,
    pub spilled_count: usize,
    pub dropped_count: usize,
    pub blocked_by_protection: bool,
    pub skipped_due_to_cooldown: bool,
    pub actions: Vec<PlannedEvictionAction>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PushOutcome {
    pub entry_id: UndoEntryId,
    pub initial_storage_tier: PayloadStorageTier,
    pub archived_redo_count: usize,
    pub eviction_report: EvictionCycleReport,
    pub watermark: WatermarkSnapshot,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GovernorStats {
    pub total_pushed: u64,
    pub total_undo_steps: u64,
    pub total_redo_steps: u64,
    pub total_eviction_cycles: u64,
    pub total_compressed_entries: u64,
    pub total_spilled_entries: u64,
    pub total_dropped_entries: u64,
    pub total_rehydrated_entries: u64,
    pub total_reclaimed_ram_bytes: u64,
    pub peak_ram_bytes: u64,
    pub blocked_cycle_count: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntegrityAuditReport {
    pub passed: bool,
    pub violations_zh: Vec<String>,
    pub verified_entry_count: usize,
    pub verified_ram_bytes: u64,
    pub verified_disk_bytes: u64,
    pub state_fingerprint: u64,
}

#[derive(Clone, Debug)]
pub struct UndoStackMemoryGovernor {
    policy: UndoMemoryCapPolicy,
    entries: BTreeMap<UndoEntryId, UndoEntryRecord>,
    active_undo_order: Vec<UndoEntryId>,
    redo_stack: Vec<UndoEntryId>,
    inactive_branch_entries: BTreeSet<UndoEntryId>,
    savepoint_entry: Option<UndoEntryId>,
    open_transaction_group: Option<UndoGroupId>,
    pinned_entries: BTreeSet<UndoEntryId>,
    current_tick: u64,
    last_eviction_tick: Option<u64>,
    evicting_hysteresis_active: bool,
    total_ram_bytes: u64,
    total_spilled_disk_bytes: u64,
    category_ram_bytes: BTreeMap<UndoPayloadKind, u64>,
    eviction_history: Vec<EvictionCycleReport>,
    stats: GovernorStats,
}

impl UndoStackMemoryGovernor {
    pub fn new(policy: UndoMemoryCapPolicy) -> Result<Self, UndoWatermarkError> {
        policy.validate()?;
        Ok(Self {
            policy,
            entries: BTreeMap::new(),
            active_undo_order: Vec::new(),
            redo_stack: Vec::new(),
            inactive_branch_entries: BTreeSet::new(),
            savepoint_entry: None,
            open_transaction_group: None,
            pinned_entries: BTreeSet::new(),
            current_tick: 0,
            last_eviction_tick: None,
            evicting_hysteresis_active: false,
            total_ram_bytes: 0,
            total_spilled_disk_bytes: 0,
            category_ram_bytes: BTreeMap::new(),
            eviction_history: Vec::new(),
            stats: GovernorStats::default(),
        })
    }

    pub fn policy(&self) -> &UndoMemoryCapPolicy {
        &self.policy
    }

    pub fn stats(&self) -> &GovernorStats {
        &self.stats
    }

    pub fn eviction_history(&self) -> &[EvictionCycleReport] {
        &self.eviction_history
    }

    pub fn entry(&self, entry_id: UndoEntryId) -> Option<&UndoEntryRecord> {
        self.entries.get(&entry_id)
    }

    pub fn active_undo_order(&self) -> &[UndoEntryId] {
        &self.active_undo_order
    }

    pub fn redo_stack(&self) -> &[UndoEntryId] {
        &self.redo_stack
    }

    pub fn inactive_branch_entries(&self) -> &BTreeSet<UndoEntryId> {
        &self.inactive_branch_entries
    }

    pub fn savepoint_entry(&self) -> Option<UndoEntryId> {
        self.savepoint_entry
    }

    pub fn update_policy(
        &mut self,
        policy: UndoMemoryCapPolicy,
    ) -> Result<EvictionCycleReport, UndoWatermarkError> {
        policy.validate()?;
        self.policy = policy;
        self.current_tick = self.current_tick.saturating_add(1);
        Ok(self.execute_eviction_cycle(false))
    }

    pub fn begin_transaction(&mut self, group_id: UndoGroupId) -> Result<(), UndoWatermarkError> {
        if group_id.0 == 0 {
            return Err(UndoWatermarkError::InvalidGroupId);
        }
        if let Some(active_group) = self.open_transaction_group {
            return Err(UndoWatermarkError::TransactionAlreadyOpen { active_group });
        }
        self.open_transaction_group = Some(group_id);
        Ok(())
    }

    pub fn commit_transaction(&mut self) -> Result<EvictionCycleReport, UndoWatermarkError> {
        if self.open_transaction_group.is_none() {
            return Err(UndoWatermarkError::NoOpenTransaction);
        }
        self.open_transaction_group = None;
        self.current_tick = self.current_tick.saturating_add(1);
        Ok(self.execute_eviction_cycle(false))
    }

    pub fn mark_savepoint(&mut self, entry_id: UndoEntryId) -> Result<(), UndoWatermarkError> {
        if !self.entries.contains_key(&entry_id) {
            return Err(UndoWatermarkError::EntryNotFound { entry_id });
        }
        self.savepoint_entry = Some(entry_id);
        Ok(())
    }

    pub fn pin_entry(&mut self, entry_id: UndoEntryId) -> Result<(), UndoWatermarkError> {
        if !self.entries.contains_key(&entry_id) {
            return Err(UndoWatermarkError::EntryNotFound { entry_id });
        }
        if self.inactive_branch_entries.contains(&entry_id) {
            return Err(UndoWatermarkError::CannotPinInactiveEntry { entry_id });
        }
        self.pinned_entries.insert(entry_id);
        Ok(())
    }

    pub fn unpin_entry(&mut self, entry_id: UndoEntryId) -> Result<(), UndoWatermarkError> {
        if !self.entries.contains_key(&entry_id) {
            return Err(UndoWatermarkError::EntryNotFound { entry_id });
        }
        self.pinned_entries.remove(&entry_id);
        Ok(())
    }

    pub fn push_entry(
        &mut self,
        spec: UndoEntryPushSpec,
    ) -> Result<PushOutcome, UndoWatermarkError> {
        if spec.entry_id.0 == 0 {
            return Err(UndoWatermarkError::InvalidEntryId);
        }
        if self.entries.contains_key(&spec.entry_id) {
            return Err(UndoWatermarkError::DuplicateEntryId {
                entry_id: spec.entry_id,
            });
        }
        if spec.label.trim().is_empty() {
            return Err(UndoWatermarkError::EmptyEntryLabel {
                entry_id: spec.entry_id,
            });
        }
        if spec.raw_payload_bytes == 0 {
            return Err(UndoWatermarkError::ZeroPayloadBytes {
                entry_id: spec.entry_id,
            });
        }

        let (initial_storage_tier, resident_ram_bytes, spilled_disk_bytes) =
            if spec.raw_payload_bytes > self.policy.max_single_entry_bytes {
                if self.policy.allow_disk_spill && spec.kind.can_spill_to_disk() {
                    (
                        PayloadStorageTier::SpilledToDisk,
                        self.policy.metadata_stub_bytes,
                        spec.raw_payload_bytes,
                    )
                } else {
                    return Err(UndoWatermarkError::EntryExceedsSingleCap {
                        entry_id: spec.entry_id,
                        raw_bytes: spec.raw_payload_bytes,
                        max_single_entry_bytes: self.policy.max_single_entry_bytes,
                    });
                }
            } else {
                (PayloadStorageTier::InMemoryHot, spec.raw_payload_bytes, 0)
            };

        self.current_tick = self.current_tick.saturating_add(1);
        let tick = self.current_tick;

        let archived_redo_count = self.redo_stack.len();
        while let Some(redo_id) = self.redo_stack.pop() {
            self.pinned_entries.remove(&redo_id);
            self.inactive_branch_entries.insert(redo_id);
        }

        let record = UndoEntryRecord {
            entry_id: spec.entry_id,
            label: spec.label,
            kind: spec.kind,
            raw_payload_bytes: spec.raw_payload_bytes,
            resident_ram_bytes,
            spilled_disk_bytes,
            storage_tier: initial_storage_tier,
            branch_id: spec.branch_id,
            group_id: self.open_transaction_group,
            created_tick: tick,
            last_accessed_tick: tick,
            structural_anchor: spec.structural_anchor,
            compressible: spec.compressible,
        };

        self.add_accounting(
            record.kind,
            record.resident_ram_bytes,
            record.spilled_disk_bytes,
        );
        self.entries.insert(spec.entry_id, record);
        self.active_undo_order.push(spec.entry_id);
        self.stats.total_pushed = self.stats.total_pushed.saturating_add(1);
        if self.total_ram_bytes > self.stats.peak_ram_bytes {
            self.stats.peak_ram_bytes = self.total_ram_bytes;
        }

        let eviction_report = self.execute_eviction_cycle(false);
        let watermark = self.evaluate_watermark();
        Ok(PushOutcome {
            entry_id: spec.entry_id,
            initial_storage_tier,
            archived_redo_count,
            eviction_report,
            watermark,
        })
    }

    pub fn undo_step(&mut self) -> Result<UndoEntryId, UndoWatermarkError> {
        let Some(entry_id) = self.active_undo_order.pop() else {
            return Err(UndoWatermarkError::UndoStackEmpty);
        };
        self.current_tick = self.current_tick.saturating_add(1);
        if let Some(entry) = self.entries.get_mut(&entry_id) {
            entry.last_accessed_tick = self.current_tick;
        }
        self.redo_stack.push(entry_id);
        self.stats.total_undo_steps = self.stats.total_undo_steps.saturating_add(1);
        Ok(entry_id)
    }

    pub fn redo_step(&mut self) -> Result<UndoEntryId, UndoWatermarkError> {
        let Some(entry_id) = self.redo_stack.pop() else {
            return Err(UndoWatermarkError::RedoStackEmpty);
        };
        self.current_tick = self.current_tick.saturating_add(1);
        if let Some(entry) = self.entries.get_mut(&entry_id) {
            entry.last_accessed_tick = self.current_tick;
        }
        self.active_undo_order.push(entry_id);
        self.stats.total_redo_steps = self.stats.total_redo_steps.saturating_add(1);
        Ok(entry_id)
    }

    pub fn rehydrate_spilled_entry(
        &mut self,
        entry_id: UndoEntryId,
    ) -> Result<EvictionCycleReport, UndoWatermarkError> {
        let Some(existing) = self.entries.get(&entry_id) else {
            return Err(UndoWatermarkError::EntryNotFound { entry_id });
        };
        if existing.storage_tier != PayloadStorageTier::SpilledToDisk {
            return Err(UndoWatermarkError::EntryNotSpilled { entry_id });
        }
        let target_raw = existing.raw_payload_bytes;
        let old_ram = existing.resident_ram_bytes;
        let old_disk = existing.spilled_disk_bytes;
        let kind = existing.kind;
        if target_raw > self.policy.hard_cap_bytes {
            return Err(UndoWatermarkError::RehydrateExceedsHardCap {
                entry_id,
                required_bytes: target_raw,
                hard_cap_bytes: self.policy.hard_cap_bytes,
            });
        }

        self.current_tick = self.current_tick.saturating_add(1);
        let tick = self.current_tick;
        if let Some(entry) = self.entries.get_mut(&entry_id) {
            entry.storage_tier = PayloadStorageTier::InMemoryHot;
            entry.resident_ram_bytes = target_raw;
            entry.spilled_disk_bytes = 0;
            entry.last_accessed_tick = tick;
        }
        self.sub_accounting(kind, old_ram, old_disk);
        self.add_accounting(kind, target_raw, 0);
        self.stats.total_rehydrated_entries = self.stats.total_rehydrated_entries.saturating_add(1);
        if self.total_ram_bytes > self.stats.peak_ram_bytes {
            self.stats.peak_ram_bytes = self.total_ram_bytes;
        }

        let report = self.execute_eviction_cycle(false);
        if self.total_ram_bytes > self.policy.hard_cap_bytes {
            if let Some(entry) = self.entries.get_mut(&entry_id) {
                entry.storage_tier = PayloadStorageTier::SpilledToDisk;
                entry.resident_ram_bytes = old_ram;
                entry.spilled_disk_bytes = old_disk;
            }
            self.sub_accounting(kind, target_raw, 0);
            self.add_accounting(kind, old_ram, old_disk);
            return Err(UndoWatermarkError::RehydrateExceedsHardCap {
                entry_id,
                required_bytes: target_raw,
                hard_cap_bytes: self.policy.hard_cap_bytes,
            });
        }
        Ok(report)
    }

    pub fn entry_protections(&self, entry_id: UndoEntryId) -> BTreeSet<ProtectionReason> {
        let mut reasons = BTreeSet::new();
        if self.active_undo_order.last().copied() == Some(entry_id) {
            reasons.insert(ProtectionReason::ActiveCursor);
        }
        let active_len = self.active_undo_order.len();
        if self.policy.min_retained_undo_steps > 0 && active_len > 0 {
            let floor_start = active_len.saturating_sub(self.policy.min_retained_undo_steps);
            if self.active_undo_order[floor_start..].contains(&entry_id) {
                reasons.insert(ProtectionReason::RecentFloorWindow);
            }
        }
        if self.policy.protect_savepoint && self.savepoint_entry == Some(entry_id) {
            reasons.insert(ProtectionReason::SavedCheckpoint);
        }
        if self.pinned_entries.contains(&entry_id) {
            reasons.insert(ProtectionReason::UserPinned);
        }
        if let Some(entry) = self.entries.get(&entry_id) {
            if self.open_transaction_group.is_some()
                && entry.group_id == self.open_transaction_group
            {
                reasons.insert(ProtectionReason::OpenTransaction);
            }
            if entry.structural_anchor {
                reasons.insert(ProtectionReason::StructuralAnchor);
            }
        }
        if self.policy.protect_redo_stack && self.redo_stack.contains(&entry_id) {
            reasons.insert(ProtectionReason::RedoProtected);
        }
        reasons
    }

    pub fn over_budget_categories(&self) -> BTreeSet<UndoPayloadKind> {
        let mut result = BTreeSet::new();
        for (&kind, &budget) in &self.policy.category_budgets_bytes {
            let used = self.category_ram_bytes.get(&kind).copied().unwrap_or(0);
            if used > budget {
                result.insert(kind);
            }
        }
        result
    }

    pub fn evaluate_watermark(&self) -> WatermarkSnapshot {
        let low = self.policy.low_watermark_bytes();
        let warning = self.policy.warning_watermark_bytes();
        let high = self.policy.high_watermark_bytes();
        let critical = self.policy.critical_watermark_bytes();
        let cap = self.policy.hard_cap_bytes;

        let util_u128 = ((self.total_ram_bytes as u128)
            .saturating_mul(BPS_DENOMINATOR)
            .saturating_add(cap as u128 / 2))
            / (cap as u128).max(1);
        let utilization_bps = util_u128.min(u16::MAX as u128) as u16;

        let band = if self.total_ram_bytes > cap {
            WatermarkBand::CapExceededBlocked
        } else if self.total_ram_bytes >= critical {
            WatermarkBand::CriticalEmergency
        } else if self.total_ram_bytes >= high
            || (self.evicting_hysteresis_active && self.total_ram_bytes > low)
        {
            WatermarkBand::HighEvicting
        } else if self.total_ram_bytes >= warning {
            WatermarkBand::Warning
        } else {
            WatermarkBand::Normal
        };

        WatermarkSnapshot {
            total_ram_bytes: self.total_ram_bytes,
            total_spilled_disk_bytes: self.total_spilled_disk_bytes,
            hard_cap_bytes: cap,
            low_watermark_bytes: low,
            warning_watermark_bytes: warning,
            high_watermark_bytes: high,
            critical_watermark_bytes: critical,
            utilization_bps,
            entry_count: self.entries.len(),
            active_undo_depth: self.active_undo_order.len(),
            redo_depth: self.redo_stack.len(),
            inactive_branch_count: self.inactive_branch_entries.len(),
            band,
            over_budget_categories: self.over_budget_categories(),
        }
    }

    pub fn plan_eviction(&self, force_critical: bool) -> EvictionPlan {
        let low_target = self.policy.low_watermark_bytes();
        let high_trigger = self.policy.high_watermark_bytes();
        let critical_trigger = self.policy.critical_watermark_bytes();
        let over_categories = self.over_budget_categories();

        let count_exceeded = self.entries.len() > self.policy.max_entry_count;
        let ram_needs_eviction = self.total_ram_bytes >= high_trigger
            || (self.evicting_hysteresis_active && self.total_ram_bytes > low_target)
            || force_critical;
        let triggered = ram_needs_eviction || count_exceeded || !over_categories.is_empty();
        let emergency_mode = force_critical || self.total_ram_bytes >= critical_trigger;

        if !triggered {
            return EvictionPlan {
                triggered: false,
                emergency_mode: false,
                initial_ram_bytes: self.total_ram_bytes,
                target_ram_bytes: low_target,
                projected_ram_bytes: self.total_ram_bytes,
                actions: Vec::new(),
                blocked_entries: Vec::new(),
                shortfall_bytes: 0,
            };
        }

        let mut sim_ram = self.total_ram_bytes;
        let mut sim_count = self.entries.len();
        let mut sim_cat_ram = self.category_ram_bytes.clone();
        let mut sim_tiers: BTreeMap<UndoEntryId, (PayloadStorageTier, u64)> = self
            .entries
            .iter()
            .map(|(&id, rec)| (id, (rec.storage_tier, rec.resident_ram_bytes)))
            .collect();
        let mut dropped_ids = BTreeSet::new();
        let mut actions = Vec::new();
        let mut blocked_map: BTreeMap<UndoEntryId, BlockedProtectedEntry> = BTreeMap::new();

        let mut pass_budget_loop = 0usize;
        let max_passes = self.entries.len().saturating_mul(3).saturating_add(4);

        while pass_budget_loop < max_passes {
            pass_budget_loop = pass_budget_loop.saturating_add(1);
            let need_ram = (ram_needs_eviction && sim_ram > low_target)
                || sim_ram > self.policy.hard_cap_bytes;
            let need_count = sim_count > self.policy.max_entry_count;
            let active_over_cats = collect_over_budget_categories(&self.policy, &sim_cat_ram);
            if !need_ram && !need_count && active_over_cats.is_empty() {
                break;
            }

            let mut best_choice: Option<(u64, UndoEntryId, EvictionActionKind, u64, u64, String)> =
                None;

            for (&entry_id, record) in &self.entries {
                if dropped_ids.contains(&entry_id) {
                    continue;
                }
                let Some(&(tier, cur_ram)) = sim_tiers.get(&entry_id) else {
                    continue;
                };
                if !need_ram && !need_count && !active_over_cats.contains(&record.kind) {
                    continue;
                }

                let protections = self.entry_protections(entry_id);
                let hard_drop_blocked = is_hard_drop_blocked(&protections, emergency_mode);
                let degrade_blocked = is_degrade_blocked(&protections);

                let candidate_action = select_action_for_entry(
                    &self.policy,
                    record,
                    tier,
                    cur_ram,
                    need_count,
                    degrade_blocked,
                    hard_drop_blocked,
                );

                let Some((action_kind, ram_after, added_disk, reason_zh)) = candidate_action else {
                    if !protections.is_empty() {
                        blocked_map
                            .entry(entry_id)
                            .or_insert(BlockedProtectedEntry {
                                entry_id,
                                resident_ram_bytes: cur_ram,
                                reasons: protections,
                            });
                    }
                    continue;
                };

                let reclaimed = cur_ram.saturating_sub(ram_after);
                if reclaimed == 0 && action_kind != EvictionActionKind::HardDrop {
                    continue;
                }

                let score = self.compute_candidate_score(
                    record,
                    action_kind,
                    cur_ram,
                    reclaimed,
                    &active_over_cats,
                );

                let replace = match &best_choice {
                    None => true,
                    Some((best_score, best_id, _, _, _, _)) => {
                        score > *best_score || (score == *best_score && entry_id < *best_id)
                    }
                };
                if replace {
                    best_choice = Some((
                        score,
                        entry_id,
                        action_kind,
                        ram_after,
                        added_disk,
                        reason_zh,
                    ));
                }
            }

            let Some((score, entry_id, action_kind, ram_after, added_disk, reason_zh)) =
                best_choice
            else {
                break;
            };

            let Some(record) = self.entries.get(&entry_id) else {
                break;
            };
            let cur_ram = sim_tiers
                .get(&entry_id)
                .map(|(_, bytes)| *bytes)
                .unwrap_or(0);
            let reclaimed = cur_ram.saturating_sub(ram_after);

            sim_ram = sim_ram.saturating_sub(reclaimed);
            if let Some(cat_used) = sim_cat_ram.get_mut(&record.kind) {
                *cat_used = cat_used.saturating_sub(reclaimed);
            }

            match action_kind {
                EvictionActionKind::CompressInMemory => {
                    sim_tiers.insert(
                        entry_id,
                        (PayloadStorageTier::CompressedInMemory, ram_after),
                    );
                }
                EvictionActionKind::SpillToDisk => {
                    sim_tiers.insert(entry_id, (PayloadStorageTier::SpilledToDisk, ram_after));
                }
                EvictionActionKind::HardDrop => {
                    dropped_ids.insert(entry_id);
                    sim_count = sim_count.saturating_sub(1);
                }
            }

            actions.push(PlannedEvictionAction {
                entry_id,
                kind: record.kind,
                action: action_kind,
                ram_before_bytes: cur_ram,
                ram_after_bytes: ram_after,
                reclaimed_ram_bytes: reclaimed,
                added_disk_bytes: added_disk,
                score,
                reason_zh,
            });
        }

        let shortfall_bytes = if ram_needs_eviction {
            sim_ram.saturating_sub(low_target)
        } else {
            sim_ram.saturating_sub(self.policy.hard_cap_bytes)
        };

        EvictionPlan {
            triggered: true,
            emergency_mode,
            initial_ram_bytes: self.total_ram_bytes,
            target_ram_bytes: low_target,
            projected_ram_bytes: sim_ram,
            actions,
            blocked_entries: blocked_map.into_values().collect(),
            shortfall_bytes,
        }
    }

    pub fn execute_eviction_cycle(&mut self, force_critical: bool) -> EvictionCycleReport {
        let before = self.evaluate_watermark();
        let emergency = force_critical
            || self.total_ram_bytes >= self.policy.critical_watermark_bytes()
            || self.total_ram_bytes > self.policy.hard_cap_bytes;

        if !emergency
            && self.policy.hysteresis_cooldown_ticks > 0
            && let Some(last_tick) = self.last_eviction_tick
            && self.current_tick.saturating_sub(last_tick) < self.policy.hysteresis_cooldown_ticks
        {
            return EvictionCycleReport {
                cycle_tick: self.current_tick,
                band_before: before.band,
                band_after: before.band,
                ram_before_bytes: self.total_ram_bytes,
                ram_after_bytes: self.total_ram_bytes,
                reclaimed_ram_bytes: 0,
                compressed_count: 0,
                spilled_count: 0,
                dropped_count: 0,
                blocked_by_protection: false,
                skipped_due_to_cooldown: true,
                actions: Vec::new(),
            };
        }

        let plan = self.plan_eviction(force_critical);
        if !plan.triggered {
            if self.total_ram_bytes <= self.policy.low_watermark_bytes() {
                self.evicting_hysteresis_active = false;
            }
            return EvictionCycleReport {
                cycle_tick: self.current_tick,
                band_before: before.band,
                band_after: before.band,
                ram_before_bytes: self.total_ram_bytes,
                ram_after_bytes: self.total_ram_bytes,
                reclaimed_ram_bytes: 0,
                compressed_count: 0,
                spilled_count: 0,
                dropped_count: 0,
                blocked_by_protection: false,
                skipped_due_to_cooldown: false,
                actions: Vec::new(),
            };
        }

        self.evicting_hysteresis_active = true;
        let ram_before = self.total_ram_bytes;
        let mut compressed_count = 0usize;
        let mut spilled_count = 0usize;
        let mut dropped_count = 0usize;

        for action in &plan.actions {
            match action.action {
                EvictionActionKind::CompressInMemory => {
                    if let Some(entry) = self.entries.get_mut(&action.entry_id) {
                        let old_ram = entry.resident_ram_bytes;
                        let old_disk = entry.spilled_disk_bytes;
                        let kind = entry.kind;
                        entry.storage_tier = PayloadStorageTier::CompressedInMemory;
                        entry.resident_ram_bytes = action.ram_after_bytes;
                        self.sub_accounting(kind, old_ram, old_disk);
                        self.add_accounting(kind, action.ram_after_bytes, old_disk);
                        compressed_count = compressed_count.saturating_add(1);
                    }
                }
                EvictionActionKind::SpillToDisk => {
                    if let Some(entry) = self.entries.get_mut(&action.entry_id) {
                        let old_ram = entry.resident_ram_bytes;
                        let old_disk = entry.spilled_disk_bytes;
                        let kind = entry.kind;
                        let new_disk = entry.raw_payload_bytes;
                        entry.storage_tier = PayloadStorageTier::SpilledToDisk;
                        entry.resident_ram_bytes = action.ram_after_bytes;
                        entry.spilled_disk_bytes = new_disk;
                        self.sub_accounting(kind, old_ram, old_disk);
                        self.add_accounting(kind, action.ram_after_bytes, new_disk);
                        spilled_count = spilled_count.saturating_add(1);
                    }
                }
                EvictionActionKind::HardDrop => {
                    if let Some(removed) = self.entries.remove(&action.entry_id) {
                        self.sub_accounting(
                            removed.kind,
                            removed.resident_ram_bytes,
                            removed.spilled_disk_bytes,
                        );
                        self.active_undo_order.retain(|&id| id != action.entry_id);
                        self.redo_stack.retain(|&id| id != action.entry_id);
                        self.inactive_branch_entries.remove(&action.entry_id);
                        self.pinned_entries.remove(&action.entry_id);
                        if self.savepoint_entry == Some(action.entry_id) {
                            self.savepoint_entry = None;
                        }
                        dropped_count = dropped_count.saturating_add(1);
                    }
                }
            }
        }

        if self.total_ram_bytes <= self.policy.low_watermark_bytes() {
            self.evicting_hysteresis_active = false;
        }
        self.last_eviction_tick = Some(self.current_tick);

        let reclaimed_ram_bytes = ram_before.saturating_sub(self.total_ram_bytes);
        let blocked_by_protection = plan.shortfall_bytes > 0 && !plan.blocked_entries.is_empty();
        let after = self.evaluate_watermark();

        self.stats.total_eviction_cycles = self.stats.total_eviction_cycles.saturating_add(1);
        self.stats.total_compressed_entries = self
            .stats
            .total_compressed_entries
            .saturating_add(compressed_count as u64);
        self.stats.total_spilled_entries = self
            .stats
            .total_spilled_entries
            .saturating_add(spilled_count as u64);
        self.stats.total_dropped_entries = self
            .stats
            .total_dropped_entries
            .saturating_add(dropped_count as u64);
        self.stats.total_reclaimed_ram_bytes = self
            .stats
            .total_reclaimed_ram_bytes
            .saturating_add(reclaimed_ram_bytes);
        if blocked_by_protection {
            self.stats.blocked_cycle_count = self.stats.blocked_cycle_count.saturating_add(1);
        }

        let report = EvictionCycleReport {
            cycle_tick: self.current_tick,
            band_before: before.band,
            band_after: after.band,
            ram_before_bytes: ram_before,
            ram_after_bytes: self.total_ram_bytes,
            reclaimed_ram_bytes,
            compressed_count,
            spilled_count,
            dropped_count,
            blocked_by_protection,
            skipped_due_to_cooldown: false,
            actions: plan.actions,
        };
        self.eviction_history.push(report.clone());
        report
    }

    pub fn audit_invariants(&self) -> IntegrityAuditReport {
        let mut violations_zh = Vec::new();
        let mut sum_ram = 0u64;
        let mut sum_disk = 0u64;
        let mut recomputed_cat: BTreeMap<UndoPayloadKind, u64> = BTreeMap::new();

        for (&id, entry) in &self.entries {
            if id != entry.entry_id {
                violations_zh.push(format!(
                    "索引键 #{} 与记录内部编号 #{} 不一致",
                    id.0, entry.entry_id.0
                ));
            }
            sum_ram = sum_ram.saturating_add(entry.resident_ram_bytes);
            sum_disk = sum_disk.saturating_add(entry.spilled_disk_bytes);
            let cat_slot = recomputed_cat.entry(entry.kind).or_insert(0);
            *cat_slot = cat_slot.saturating_add(entry.resident_ram_bytes);
        }

        if sum_ram != self.total_ram_bytes {
            violations_zh.push(format!(
                "总内存账本不一致：账本记录 {} 字节，实际聚合 {} 字节",
                self.total_ram_bytes, sum_ram
            ));
        }
        if sum_disk != self.total_spilled_disk_bytes {
            violations_zh.push(format!(
                "磁盘换出账本不一致：账本记录 {} 字节，实际聚合 {} 字节",
                self.total_spilled_disk_bytes, sum_disk
            ));
        }

        for (&kind, &tracked) in &self.category_ram_bytes {
            let actual = recomputed_cat.get(&kind).copied().unwrap_or(0);
            if tracked != actual {
                violations_zh.push(format!(
                    "分类 {} 内存账本不一致：账本 {} 字节，实际 {} 字节",
                    kind.label_zh(),
                    tracked,
                    actual
                ));
            }
        }

        let mut seen_partition = BTreeSet::new();
        for &id in &self.active_undo_order {
            if !self.entries.contains_key(&id) {
                violations_zh.push(format!("活跃撤销栈存在悬空条目引用 #{}", id.0));
            }
            if !seen_partition.insert(id) {
                violations_zh.push(format!("条目 #{} 在分区集合中重复出现", id.0));
            }
        }
        for &id in &self.redo_stack {
            if !self.entries.contains_key(&id) {
                violations_zh.push(format!("重做栈存在悬空条目引用 #{}", id.0));
            }
            if !seen_partition.insert(id) {
                violations_zh.push(format!("条目 #{} 同时出现在多个分区集合中", id.0));
            }
        }
        for &id in &self.inactive_branch_entries {
            if !self.entries.contains_key(&id) {
                violations_zh.push(format!("非活跃分支集合存在悬空条目引用 #{}", id.0));
            }
            if !seen_partition.insert(id) {
                violations_zh.push(format!("条目 #{} 在非活跃分支与活跃栈中重复", id.0));
            }
        }
        if seen_partition.len() != self.entries.len() {
            violations_zh.push(format!(
                "条目分区覆盖不完整：分区总数 {}，实际条目总数 {}",
                seen_partition.len(),
                self.entries.len()
            ));
        }
        for &pin_id in &self.pinned_entries {
            if !self.entries.contains_key(&pin_id) {
                violations_zh.push(format!("置顶集合存在悬空条目引用 #{}", pin_id.0));
            }
        }
        if let Some(save_id) = self.savepoint_entry
            && !self.entries.contains_key(&save_id)
        {
            violations_zh.push(format!("保存点指向不存在的条目 #{}", save_id.0));
        }

        IntegrityAuditReport {
            passed: violations_zh.is_empty(),
            violations_zh,
            verified_entry_count: self.entries.len(),
            verified_ram_bytes: sum_ram,
            verified_disk_bytes: sum_disk,
            state_fingerprint: self.state_fingerprint(),
        }
    }

    pub fn state_fingerprint(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        h = fnv_u64(h, self.policy.hard_cap_bytes);
        h = fnv_u64(h, self.policy.target_low_watermark_bps as u64);
        h = fnv_u64(h, self.policy.warning_watermark_bps as u64);
        h = fnv_u64(h, self.policy.high_watermark_bps as u64);
        h = fnv_u64(h, self.policy.critical_watermark_bps as u64);
        h = fnv_u64(h, self.policy.eviction_strategy.discriminant_byte() as u64);
        h = fnv_u64(h, self.total_ram_bytes);
        h = fnv_u64(h, self.total_spilled_disk_bytes);
        h = fnv_u64(h, self.evaluate_watermark().band.discriminant_byte() as u64);

        for (&id, entry) in &self.entries {
            h = fnv_u64(h, id.0);
            h = fnv_u64(h, entry.kind.discriminant_byte() as u64);
            h = fnv_u64(h, entry.storage_tier.discriminant_byte() as u64);
            h = fnv_u64(h, entry.resident_ram_bytes);
            h = fnv_u64(h, entry.spilled_disk_bytes);
            h = fnv_u64(h, entry.branch_id.0);
        }
        for &id in &self.active_undo_order {
            h = fnv_u64(h, id.0);
        }
        for &id in &self.redo_stack {
            h = fnv_u64(h, id.0);
        }
        for &id in &self.inactive_branch_entries {
            h = fnv_u64(h, id.0);
        }
        h
    }

    pub fn render_summary_zh(&self) -> String {
        let snap = self.evaluate_watermark();
        format!(
            "撤销栈内存水位摘要：状态={}，常驻内存={}/{} 字节（{} bps），磁盘换出={} 字节，总条目={}（活跃撤销={}，重做={}，非活跃分支={}），淘汰策略={}，累计回收={} 字节，指纹=0x{:016x}",
            snap.band.label_zh(),
            snap.total_ram_bytes,
            snap.hard_cap_bytes,
            snap.utilization_bps,
            snap.total_spilled_disk_bytes,
            snap.entry_count,
            snap.active_undo_depth,
            snap.redo_depth,
            snap.inactive_branch_count,
            self.policy.eviction_strategy.label_zh(),
            self.stats.total_reclaimed_ram_bytes,
            self.state_fingerprint(),
        )
    }

    fn compute_candidate_score(
        &self,
        record: &UndoEntryRecord,
        action_kind: EvictionActionKind,
        current_ram: u64,
        reclaimed_ram: u64,
        over_budget_categories: &BTreeSet<UndoPayloadKind>,
    ) -> u64 {
        let is_inactive = self.inactive_branch_entries.contains(&record.entry_id);
        let is_redo = self.redo_stack.contains(&record.entry_id);
        let age = self.current_tick.saturating_sub(record.last_accessed_tick);
        let over_cat_bonus = if over_budget_categories.contains(&record.kind) {
            500_000u64
        } else {
            0u64
        };
        let non_destructive_bonus = match action_kind {
            EvictionActionKind::CompressInMemory => 300_000u64,
            EvictionActionKind::SpillToDisk => 200_000u64,
            EvictionActionKind::HardDrop => 0u64,
        };

        match self.policy.eviction_strategy {
            EvictionStrategy::FifoOldestFirst => {
                let order_score = u64::MAX / 4 - record.created_tick.min(u64::MAX / 4);
                order_score.saturating_add(over_cat_bonus)
            }
            EvictionStrategy::InactiveBranchThenOldest => {
                let branch_tier = if is_inactive {
                    2_000_000_000u64
                } else if is_redo {
                    1_000_000_000u64
                } else {
                    0u64
                };
                let age_score = age.saturating_mul(1_000);
                branch_tier
                    .saturating_add(age_score)
                    .saturating_add(over_cat_bonus)
            }
            EvictionStrategy::LargestHeavyPayloadFirst => {
                let branch_bonus = if is_inactive { 100_000u64 } else { 0u64 };
                reclaimed_ram
                    .saturating_mul(10)
                    .saturating_add(current_ram)
                    .saturating_add(branch_bonus)
                    .saturating_add(over_cat_bonus)
            }
            EvictionStrategy::WeightedCostBenefit => {
                let branch_bonus = if is_inactive {
                    1_000_000u64
                } else if is_redo {
                    400_000u64
                } else {
                    0u64
                };
                let weight = record.kind.base_retention_weight() as u64;
                let inverse_weight = 100u64.saturating_sub(weight);
                let size_kib = reclaimed_ram.saturating_div(1_024).max(1);
                branch_bonus
                    .saturating_add(over_cat_bonus)
                    .saturating_add(age.saturating_mul(500))
                    .saturating_add(size_kib.saturating_mul(inverse_weight))
            }
            EvictionStrategy::SpillBeforeDrop => {
                let branch_bonus = if is_inactive {
                    1_500_000u64
                } else if is_redo {
                    500_000u64
                } else {
                    0u64
                };
                let size_kib = reclaimed_ram.saturating_div(1_024).max(1);
                non_destructive_bonus
                    .saturating_add(branch_bonus)
                    .saturating_add(over_cat_bonus)
                    .saturating_add(size_kib.saturating_mul(10))
                    .saturating_add(age.saturating_mul(200))
            }
        }
    }

    fn add_accounting(&mut self, kind: UndoPayloadKind, ram_bytes: u64, disk_bytes: u64) {
        self.total_ram_bytes = self.total_ram_bytes.saturating_add(ram_bytes);
        self.total_spilled_disk_bytes = self.total_spilled_disk_bytes.saturating_add(disk_bytes);
        let slot = self.category_ram_bytes.entry(kind).or_insert(0);
        *slot = slot.saturating_add(ram_bytes);
    }

    fn sub_accounting(&mut self, kind: UndoPayloadKind, ram_bytes: u64, disk_bytes: u64) {
        self.total_ram_bytes = self.total_ram_bytes.saturating_sub(ram_bytes);
        self.total_spilled_disk_bytes = self.total_spilled_disk_bytes.saturating_sub(disk_bytes);
        if let Some(slot) = self.category_ram_bytes.get_mut(&kind) {
            *slot = slot.saturating_sub(ram_bytes);
            if *slot == 0 {
                self.category_ram_bytes.remove(&kind);
            }
        }
    }
}

fn is_hard_drop_blocked(protections: &BTreeSet<ProtectionReason>, emergency_mode: bool) -> bool {
    if protections.contains(&ProtectionReason::ActiveCursor)
        || protections.contains(&ProtectionReason::OpenTransaction)
        || protections.contains(&ProtectionReason::UserPinned)
        || protections.contains(&ProtectionReason::SavedCheckpoint)
        || protections.contains(&ProtectionReason::StructuralAnchor)
    {
        return true;
    }
    if !emergency_mode
        && (protections.contains(&ProtectionReason::RecentFloorWindow)
            || protections.contains(&ProtectionReason::RedoProtected))
    {
        return true;
    }
    false
}

fn is_degrade_blocked(protections: &BTreeSet<ProtectionReason>) -> bool {
    protections.contains(&ProtectionReason::ActiveCursor)
        || protections.contains(&ProtectionReason::OpenTransaction)
}

fn select_action_for_entry(
    policy: &UndoMemoryCapPolicy,
    record: &UndoEntryRecord,
    tier: PayloadStorageTier,
    current_ram: u64,
    need_count_reduction: bool,
    degrade_blocked: bool,
    hard_drop_blocked: bool,
) -> Option<(EvictionActionKind, u64, u64, String)> {
    if need_count_reduction {
        if !hard_drop_blocked {
            return Some((
                EvictionActionKind::HardDrop,
                0,
                0,
                String::from("超过最大条目数量上限，执行硬淘汰"),
            ));
        }
        return None;
    }

    let prefer_degrade = matches!(
        policy.eviction_strategy,
        EvictionStrategy::SpillBeforeDrop | EvictionStrategy::LargestHeavyPayloadFirst
    );

    if prefer_degrade && !degrade_blocked {
        if tier == PayloadStorageTier::InMemoryHot
            && policy.allow_in_memory_compression
            && record.compressible
        {
            let compressed = policy.compressed_bytes_for(record.raw_payload_bytes);
            if compressed < current_ram {
                return Some((
                    EvictionActionKind::CompressInMemory,
                    compressed,
                    0,
                    String::from("达到水位阈值，优先进行内存压缩降载"),
                ));
            }
        }
        if tier != PayloadStorageTier::SpilledToDisk
            && policy.allow_disk_spill
            && record.kind.can_spill_to_disk()
            && policy.metadata_stub_bytes < current_ram
        {
            return Some((
                EvictionActionKind::SpillToDisk,
                policy.metadata_stub_bytes,
                record.raw_payload_bytes,
                String::from("重型载荷换出至磁盘以保留撤销深度"),
            ));
        }
    }

    if !hard_drop_blocked {
        return Some((
            EvictionActionKind::HardDrop,
            0,
            0,
            String::from("达到水位回收条件，释放常驻撤销条目"),
        ));
    }

    if !prefer_degrade && !degrade_blocked {
        if tier == PayloadStorageTier::InMemoryHot
            && policy.allow_in_memory_compression
            && record.compressible
        {
            let compressed = policy.compressed_bytes_for(record.raw_payload_bytes);
            if compressed < current_ram {
                return Some((
                    EvictionActionKind::CompressInMemory,
                    compressed,
                    0,
                    String::from("受保护条目改用内存压缩降载"),
                ));
            }
        }
        if tier != PayloadStorageTier::SpilledToDisk
            && policy.allow_disk_spill
            && record.kind.can_spill_to_disk()
            && policy.metadata_stub_bytes < current_ram
        {
            return Some((
                EvictionActionKind::SpillToDisk,
                policy.metadata_stub_bytes,
                record.raw_payload_bytes,
                String::from("受保护重型条目改用磁盘换出降载"),
            ));
        }
    }

    None
}

fn collect_over_budget_categories(
    policy: &UndoMemoryCapPolicy,
    cat_ram: &BTreeMap<UndoPayloadKind, u64>,
) -> BTreeSet<UndoPayloadKind> {
    let mut over = BTreeSet::new();
    for (&kind, &budget) in &policy.category_budgets_bytes {
        let used = cat_ram.get(&kind).copied().unwrap_or(0);
        if used > budget {
            over.insert(kind);
        }
    }
    over
}

fn scale_bps(value: u64, bps: u16) -> u64 {
    ((value as u128).saturating_mul(bps as u128) / BPS_DENOMINATOR) as u64
}

fn fnv_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
