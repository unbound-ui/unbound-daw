use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 14_695_981_039_346_656_037;
const FNV_PRIME: u64 = 1_099_511_628_211;
const SPEC_VERSION_TAG: &str = "ARCH_PROJECT_AUTOSAVE_DELTA_RING_RETENTION_SPEC_V1";
const BPS_SCALE: u32 = 10_000;
const BASE_KEYFRAME_COST_US_PER_KB: u64 = 12;
const DELTA_APPLY_COST_US_PER_KB: u64 = 28;
const DELTA_FIXED_OVERHEAD_US: u64 = 150;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutosaveRetentionError {
    InvalidConfig(String),
    DuplicateSlotId(u64),
    SlotNotFound(u64),
    InvalidBaseSlot {
        slot_id: u64,
        base_slot_id: u64,
    },
    BaseSlotMissing {
        slot_id: u64,
        base_slot_id: u64,
    },
    BaseSlotUnhealthy {
        slot_id: u64,
        base_slot_id: u64,
    },
    NonMonotonicTimestamp {
        slot_id: u64,
        timestamp_ms: u64,
        latest_ms: u64,
    },
    NonMonotonicSequence {
        slot_id: u64,
        sequence: u64,
        latest_sequence: u64,
    },
    DeltaTooLarge {
        slot_id: u64,
        delta_bytes: u64,
        max_delta_bytes: u64,
    },
    ChecksumMismatch {
        slot_id: u64,
        expected: u64,
        actual: u64,
    },
    QuotaExceededUnrecoverable {
        required_bytes: u64,
        quota_bytes: u64,
    },
    ChainDepthExceeded {
        slot_id: u64,
        depth: usize,
        max_depth: usize,
    },
    ChainCycleDetected {
        slot_id: u64,
    },
    PinnedSlotLimitExceeded {
        pinned: usize,
        max_pinned: usize,
    },
    NoRecoverableRollbackPoint,
    ManifestVerificationFailed(String),
}

impl fmt::Display for AutosaveRetentionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "自动保存环形保留配置无效：{}", msg),
            Self::DuplicateSlotId(id) => write!(f, "槽位编号重复：{}", id),
            Self::SlotNotFound(id) => write!(f, "未找到指定槽位：{}", id),
            Self::InvalidBaseSlot {
                slot_id,
                base_slot_id,
            } => write!(
                f,
                "槽位 {} 指定的基准槽位 {} 无效（不能指向自身或未来槽位）",
                slot_id, base_slot_id
            ),
            Self::BaseSlotMissing {
                slot_id,
                base_slot_id,
            } => write!(
                f,
                "增量槽位 {} 依赖的基准槽位 {} 不存在",
                slot_id, base_slot_id
            ),
            Self::BaseSlotUnhealthy {
                slot_id,
                base_slot_id,
            } => write!(
                f,
                "增量槽位 {} 依赖的基准槽位 {} 状态不健康，无法构建增量链",
                slot_id, base_slot_id
            ),
            Self::NonMonotonicTimestamp {
                slot_id,
                timestamp_ms,
                latest_ms,
            } => write!(
                f,
                "槽位 {} 时间戳 {} 毫秒早于当前最新时间戳 {} 毫秒",
                slot_id, timestamp_ms, latest_ms
            ),
            Self::NonMonotonicSequence {
                slot_id,
                sequence,
                latest_sequence,
            } => write!(
                f,
                "槽位 {} 序号 {} 未严格大于当前最新序号 {}",
                slot_id, sequence, latest_sequence
            ),
            Self::DeltaTooLarge {
                slot_id,
                delta_bytes,
                max_delta_bytes,
            } => write!(
                f,
                "增量槽位 {} 体积 {} 字节超过单次增量上限 {} 字节",
                slot_id, delta_bytes, max_delta_bytes
            ),
            Self::ChecksumMismatch {
                slot_id,
                expected,
                actual,
            } => write!(
                f,
                "槽位 {} 校验和不匹配：期望 0x{:016x}，实际 0x{:016x}",
                slot_id, expected, actual
            ),
            Self::QuotaExceededUnrecoverable {
                required_bytes,
                quota_bytes,
            } => write!(
                f,
                "磁盘配额不足且无可安全淘汰槽位：需要 {} 字节，可用上限 {} 字节",
                required_bytes, quota_bytes
            ),
            Self::ChainDepthExceeded {
                slot_id,
                depth,
                max_depth,
            } => write!(
                f,
                "槽位 {} 增量链深度 {} 超过最大允许深度 {}",
                slot_id, depth, max_depth
            ),
            Self::ChainCycleDetected { slot_id } => {
                write!(f, "检测到底层增量链环路，起始槽位：{}", slot_id)
            }
            Self::PinnedSlotLimitExceeded { pinned, max_pinned } => {
                write!(f, "固定保护槽位数量 {} 超过上限 {}", pinned, max_pinned)
            }
            Self::NoRecoverableRollbackPoint => {
                write!(f, "当前环形缓冲内没有可用于崩溃恢复的健康回滚点")
            }
            Self::ManifestVerificationFailed(msg) => {
                write!(f, "自动保存审计清单校验失败：{}", msg)
            }
        }
    }
}

impl Error for AutosaveRetentionError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SnapshotKind {
    FullKeyFrame,
    DeltaFrame,
    CheckpointFull,
}

impl SnapshotKind {
    pub fn is_full(self) -> bool {
        matches!(self, Self::FullKeyFrame | Self::CheckpointFull)
    }

    pub fn code_id(self) -> u8 {
        match self {
            Self::FullKeyFrame => 1,
            Self::DeltaFrame => 2,
            Self::CheckpointFull => 3,
        }
    }

    pub fn name_zh(self) -> &'static str {
        match self {
            Self::FullKeyFrame => "全量关键帧",
            Self::DeltaFrame => "增量帧",
            Self::CheckpointFull => "里程碑检查点",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SlotHealth {
    Verified,
    PendingVerify,
    Corrupted,
    Truncated,
    OrphanedBase,
}

impl SlotHealth {
    pub fn is_recoverable(self) -> bool {
        matches!(self, Self::Verified)
    }

    pub fn is_damaged(self) -> bool {
        matches!(self, Self::Corrupted | Self::Truncated | Self::OrphanedBase)
    }

    pub fn code_id(self) -> u8 {
        match self {
            Self::Verified => 1,
            Self::PendingVerify => 2,
            Self::Corrupted => 3,
            Self::Truncated => 4,
            Self::OrphanedBase => 5,
        }
    }

    pub fn name_zh(self) -> &'static str {
        match self {
            Self::Verified => "已校验健康",
            Self::PendingVerify => "待校验",
            Self::Corrupted => "已损坏",
            Self::Truncated => "写入截断",
            Self::OrphanedBase => "基准缺失",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EvictionReason {
    RingCapacityOverflow,
    DiskQuotaPressure,
    ChainDepthCompaction,
    CorruptedPurge,
    ManualPrune,
}

impl EvictionReason {
    pub fn code_id(self) -> u8 {
        match self {
            Self::RingCapacityOverflow => 1,
            Self::DiskQuotaPressure => 2,
            Self::ChainDepthCompaction => 3,
            Self::CorruptedPurge => 4,
            Self::ManualPrune => 5,
        }
    }

    pub fn name_zh(self) -> &'static str {
        match self {
            Self::RingCapacityOverflow => "环形槽位覆盖淘汰",
            Self::DiskQuotaPressure => "磁盘配额压力淘汰",
            Self::ChainDepthCompaction => "增量链深度压缩淘汰",
            Self::CorruptedPurge => "损坏槽位清理",
            Self::ManualPrune => "手动触发精简",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RollbackStrategy {
    LatestVerified,
    LowestRecoveryCost,
    PreferredCheckpoint,
    BeforeTimestamp(u64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutosaveRingConfig {
    pub ring_capacity: usize,
    pub max_disk_bytes: u64,
    pub soft_quota_ratio_bps: u32,
    pub max_delta_chain_depth: usize,
    pub max_pinned_slots: usize,
    pub keyframe_interval_ops: u32,
    pub require_full_frame_anchor: bool,
    pub protect_latest_verified: bool,
    pub min_free_bytes_reserve: u64,
    pub max_single_delta_bytes: u64,
}

impl AutosaveRingConfig {
    pub fn standard() -> Self {
        Self {
            ring_capacity: 16,
            max_disk_bytes: 512 * 1024 * 1024,
            soft_quota_ratio_bps: 8_500,
            max_delta_chain_depth: 8,
            max_pinned_slots: 4,
            keyframe_interval_ops: 50,
            require_full_frame_anchor: true,
            protect_latest_verified: true,
            min_free_bytes_reserve: 32 * 1024 * 1024,
            max_single_delta_bytes: 64 * 1024 * 1024,
        }
    }

    pub fn effective_hard_limit(&self) -> u64 {
        self.max_disk_bytes
            .saturating_sub(self.min_free_bytes_reserve)
    }

    pub fn effective_soft_limit(&self) -> u64 {
        let hard = self.effective_hard_limit() as u128;
        let ratio = self.soft_quota_ratio_bps as u128;
        ((hard * ratio) / (BPS_SCALE as u128)) as u64
    }

    pub fn validate(&self) -> Result<(), AutosaveRetentionError> {
        if self.ring_capacity < 2 || self.ring_capacity > 1_024 {
            return Err(AutosaveRetentionError::InvalidConfig(
                "环形槽位容量必须在 2 到 1024 之间".to_string(),
            ));
        }
        if self.max_disk_bytes == 0 {
            return Err(AutosaveRetentionError::InvalidConfig(
                "最大磁盘配额必须大于 0 字节".to_string(),
            ));
        }
        if self.min_free_bytes_reserve >= self.max_disk_bytes {
            return Err(AutosaveRetentionError::InvalidConfig(
                "预留安全空间必须严格小于最大磁盘配额".to_string(),
            ));
        }
        if self.soft_quota_ratio_bps == 0 || self.soft_quota_ratio_bps > BPS_SCALE {
            return Err(AutosaveRetentionError::InvalidConfig(
                "软配额比例必须在 1 到 10000 基点之间".to_string(),
            ));
        }
        if self.max_delta_chain_depth == 0 || self.max_delta_chain_depth > 64 {
            return Err(AutosaveRetentionError::InvalidConfig(
                "最大增量链深度必须在 1 到 64 之间".to_string(),
            ));
        }
        if self.max_pinned_slots >= self.ring_capacity {
            return Err(AutosaveRetentionError::InvalidConfig(
                "固定保护槽位上限必须严格小于环形槽位容量".to_string(),
            ));
        }
        if self.max_single_delta_bytes == 0 {
            return Err(AutosaveRetentionError::InvalidConfig(
                "单次增量体积上限必须大于 0 字节".to_string(),
            ));
        }
        if self.max_single_delta_bytes > self.effective_hard_limit() {
            return Err(AutosaveRetentionError::InvalidConfig(
                "单次增量体积上限不能超过有效硬配额".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RingSlotRecord {
    pub slot_id: u64,
    pub ring_index: usize,
    pub sequence: u64,
    pub timestamp_ms: u64,
    pub kind: SnapshotKind,
    pub base_slot_id: Option<u64>,
    pub payload_bytes: u64,
    pub logical_state_bytes: u64,
    pub edit_ops_count: u32,
    pub checksum_fnv64: u64,
    pub health: SlotHealth,
    pub pinned: bool,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotWriteRequest {
    pub slot_id: u64,
    pub sequence: u64,
    pub timestamp_ms: u64,
    pub kind: SnapshotKind,
    pub base_slot_id: Option<u64>,
    pub payload_bytes: u64,
    pub logical_state_bytes: u64,
    pub edit_ops_count: u32,
    pub checksum_fnv64: u64,
    pub health: SlotHealth,
    pub pinned: bool,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvictionRecord {
    pub slot_id: u64,
    pub sequence: u64,
    pub freed_bytes: u64,
    pub reason: EvictionReason,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotWriteOutcome {
    pub slot_id: u64,
    pub ring_index: usize,
    pub evictions: Vec<EvictionRecord>,
    pub promoted_hint: bool,
    pub quota: QuotaSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryChainPlan {
    pub target_slot_id: u64,
    pub anchor_slot_id: u64,
    pub ordered_slot_ids: Vec<u64>,
    pub delta_steps: usize,
    pub total_read_bytes: u64,
    pub estimated_replay_cost_us: u64,
    pub target_timestamp_ms: u64,
    pub target_sequence: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbackCandidate {
    pub slot_id: u64,
    pub sequence: u64,
    pub timestamp_ms: u64,
    pub kind: SnapshotKind,
    pub delta_depth: usize,
    pub total_read_bytes: u64,
    pub replay_cost_us: u64,
    pub data_loss_ops: u32,
    pub score_bps: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuotaSnapshot {
    pub used_bytes: u64,
    pub effective_limit_bytes: u64,
    pub hard_limit_bytes: u64,
    pub soft_limit_bytes: u64,
    pub utilization_bps: u32,
    pub under_soft_pressure: bool,
    pub over_hard_quota: bool,
    pub active_slots: usize,
    pub pinned_slots: usize,
    pub verified_slots: usize,
    pub corrupted_slots: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutosaveAuditManifest {
    pub spec_version: String,
    pub slot_count: usize,
    pub eviction_count: usize,
    pub used_bytes: u64,
    pub recommended_rollback_slot: Option<u64>,
    pub checksum_fnv64: u64,
    pub summary_zh: String,
}

#[derive(Debug, Clone)]
pub struct AutosaveDeltaRing {
    config: AutosaveRingConfig,
    slots: BTreeMap<u64, RingSlotRecord>,
    ring_table: Vec<Option<u64>>,
    pinned_ids: BTreeSet<u64>,
    evictions: Vec<EvictionRecord>,
    latest_sequence: Option<u64>,
    latest_timestamp_ms: Option<u64>,
    ops_since_last_full: u32,
}

impl AutosaveDeltaRing {
    pub fn new(config: AutosaveRingConfig) -> Result<Self, AutosaveRetentionError> {
        config.validate()?;
        let ring_table = vec![None; config.ring_capacity];
        Ok(Self {
            config,
            slots: BTreeMap::new(),
            ring_table,
            pinned_ids: BTreeSet::new(),
            evictions: Vec::new(),
            latest_sequence: None,
            latest_timestamp_ms: None,
            ops_since_last_full: 0,
        })
    }

    pub fn config(&self) -> &AutosaveRingConfig {
        &self.config
    }

    pub fn slot(&self, slot_id: u64) -> Option<&RingSlotRecord> {
        self.slots.get(&slot_id)
    }

    pub fn slots(&self) -> &BTreeMap<u64, RingSlotRecord> {
        &self.slots
    }

    pub fn evictions(&self) -> &[EvictionRecord] {
        &self.evictions
    }

    pub fn ring_table(&self) -> &[Option<u64>] {
        &self.ring_table
    }

    pub fn used_bytes(&self) -> u64 {
        self.slots
            .values()
            .fold(0u64, |acc, rec| acc.saturating_add(rec.payload_bytes))
    }

    pub fn should_promote_to_keyframe(&self, pending_ops: u32, current_chain_depth: usize) -> bool {
        if current_chain_depth >= self.config.max_delta_chain_depth {
            return true;
        }
        if self.config.keyframe_interval_ops > 0
            && self.ops_since_last_full.saturating_add(pending_ops)
                >= self.config.keyframe_interval_ops
        {
            return true;
        }
        false
    }

    pub fn record_slot(
        &mut self,
        request: SlotWriteRequest,
    ) -> Result<SlotWriteOutcome, AutosaveRetentionError> {
        self.validate_write_request(&request)?;

        let hard_limit = self.config.effective_hard_limit();
        if request.payload_bytes > hard_limit {
            return Err(AutosaveRetentionError::QuotaExceededUnrecoverable {
                required_bytes: request.payload_bytes,
                quota_bytes: hard_limit,
            });
        }

        let target_ring_index = (request.sequence as usize) % self.config.ring_capacity;
        let mut round_evictions = Vec::new();
        let mut promoted_hint = false;

        if let Some(existing_slot_id) = self.ring_table[target_ring_index] {
            if self.slots.contains_key(&existing_slot_id) {
                let protected = self.protected_slot_set();
                if protected.contains(&existing_slot_id) {
                    if let Some(alt_id) = self.pick_eviction_candidate(&protected, None) {
                        if let Some(ev) = self.remove_slot_internal(
                            alt_id,
                            EvictionReason::RingCapacityOverflow,
                            request.timestamp_ms,
                        ) {
                            round_evictions.push(ev);
                        }
                    } else {
                        return Err(AutosaveRetentionError::QuotaExceededUnrecoverable {
                            required_bytes: request.payload_bytes,
                            quota_bytes: hard_limit,
                        });
                    }
                } else if let Some(ev) = self.remove_slot_internal(
                    existing_slot_id,
                    EvictionReason::RingCapacityOverflow,
                    request.timestamp_ms,
                ) {
                    round_evictions.push(ev);
                }
            }
        }

        let required_base = request.base_slot_id;
        let projected_used = self.used_bytes().saturating_add(request.payload_bytes);
        if projected_used > hard_limit {
            let need_free = projected_used.saturating_sub(hard_limit);
            let mut freed = 0u64;
            let mut protected = self.protected_slot_set();
            if let Some(base_id) = required_base {
                protected.insert(base_id);
                if let Ok(chain) = self.build_recovery_chain(base_id) {
                    for sid in chain.ordered_slot_ids {
                        protected.insert(sid);
                    }
                }
            }
            while freed < need_free {
                if let Some(cand_id) = self.pick_eviction_candidate(&protected, required_base) {
                    if let Some(ev) = self.remove_slot_internal(
                        cand_id,
                        EvictionReason::DiskQuotaPressure,
                        request.timestamp_ms,
                    ) {
                        freed = freed.saturating_add(ev.freed_bytes);
                        round_evictions.push(ev);
                    } else {
                        break;
                    }
                } else {
                    break;
                }
            }
            if self.used_bytes().saturating_add(request.payload_bytes) > hard_limit {
                self.reconcile_orphaned_deltas();
                return Err(AutosaveRetentionError::QuotaExceededUnrecoverable {
                    required_bytes: self.used_bytes().saturating_add(request.payload_bytes),
                    quota_bytes: hard_limit,
                });
            }
        }

        if let Some(base_id) = required_base
            && !self.slots.contains_key(&base_id)
        {
            return Err(AutosaveRetentionError::BaseSlotMissing {
                slot_id: request.slot_id,
                base_slot_id: base_id,
            });
        }

        let assigned_index = if self.ring_table[target_ring_index].is_none() {
            target_ring_index
        } else {
            self.ring_table
                .iter()
                .position(Option::is_none)
                .unwrap_or(target_ring_index)
        };

        let record = RingSlotRecord {
            slot_id: request.slot_id,
            ring_index: assigned_index,
            sequence: request.sequence,
            timestamp_ms: request.timestamp_ms,
            kind: request.kind,
            base_slot_id: request.base_slot_id,
            payload_bytes: request.payload_bytes,
            logical_state_bytes: request.logical_state_bytes,
            edit_ops_count: request.edit_ops_count,
            checksum_fnv64: request.checksum_fnv64,
            health: request.health,
            pinned: request.pinned,
            label: request.label,
        };

        if record.pinned {
            self.pinned_ids.insert(record.slot_id);
        }
        self.ring_table[assigned_index] = Some(record.slot_id);
        self.latest_sequence = Some(record.sequence);
        self.latest_timestamp_ms = Some(record.timestamp_ms);

        let slot_id = record.slot_id;
        let is_full = record.kind.is_full();
        let edit_ops = record.edit_ops_count;
        self.slots.insert(slot_id, record);

        if is_full {
            self.ops_since_last_full = 0;
        } else {
            self.ops_since_last_full = self.ops_since_last_full.saturating_add(edit_ops);
            if let Ok(chain) = self.build_recovery_chain_raw(slot_id)
                && chain.delta_steps >= self.config.max_delta_chain_depth
            {
                promoted_hint = true;
            }
            if self.config.keyframe_interval_ops > 0
                && self.ops_since_last_full >= self.config.keyframe_interval_ops
            {
                promoted_hint = true;
            }
        }
        self.reconcile_orphaned_deltas();
        let quota = self.quota_snapshot();

        Ok(SlotWriteOutcome {
            slot_id,
            ring_index: assigned_index,
            evictions: round_evictions,
            promoted_hint,
            quota,
        })
    }

    pub fn mark_slot_health(
        &mut self,
        slot_id: u64,
        health: SlotHealth,
    ) -> Result<(), AutosaveRetentionError> {
        let slot = self
            .slots
            .get_mut(&slot_id)
            .ok_or(AutosaveRetentionError::SlotNotFound(slot_id))?;
        slot.health = health;
        self.reconcile_orphaned_deltas();
        Ok(())
    }

    pub fn verify_slot_payload(
        &mut self,
        slot_id: u64,
        payload: &[u8],
    ) -> Result<bool, AutosaveRetentionError> {
        let expected = self
            .slots
            .get(&slot_id)
            .ok_or(AutosaveRetentionError::SlotNotFound(slot_id))?
            .checksum_fnv64;
        let actual = compute_fnv1a64(payload);
        if actual != expected {
            if let Some(slot) = self.slots.get_mut(&slot_id) {
                slot.health = SlotHealth::Corrupted;
            }
            self.reconcile_orphaned_deltas();
            return Err(AutosaveRetentionError::ChecksumMismatch {
                slot_id,
                expected,
                actual,
            });
        }
        if let Some(slot) = self.slots.get_mut(&slot_id) {
            slot.health = SlotHealth::Verified;
        }
        self.reconcile_orphaned_deltas();
        Ok(true)
    }

    pub fn set_slot_pinned(
        &mut self,
        slot_id: u64,
        pinned: bool,
    ) -> Result<(), AutosaveRetentionError> {
        if !self.slots.contains_key(&slot_id) {
            return Err(AutosaveRetentionError::SlotNotFound(slot_id));
        }
        if pinned && !self.pinned_ids.contains(&slot_id) {
            let next_count = self.pinned_ids.len().saturating_add(1);
            if next_count > self.config.max_pinned_slots {
                return Err(AutosaveRetentionError::PinnedSlotLimitExceeded {
                    pinned: next_count,
                    max_pinned: self.config.max_pinned_slots,
                });
            }
            self.pinned_ids.insert(slot_id);
        } else if !pinned {
            self.pinned_ids.remove(&slot_id);
        }
        if let Some(slot) = self.slots.get_mut(&slot_id) {
            slot.pinned = pinned;
        }
        Ok(())
    }

    pub fn prune_to_soft_quota(&mut self, now_ms: u64) -> Vec<EvictionRecord> {
        let soft_limit = self.config.effective_soft_limit();
        let mut pruned = Vec::new();
        let protected = self.protected_slot_set();

        while self.used_bytes() > soft_limit {
            if let Some(cand_id) = self.pick_eviction_candidate(&protected, None) {
                if let Some(ev) =
                    self.remove_slot_internal(cand_id, EvictionReason::ManualPrune, now_ms)
                {
                    pruned.push(ev);
                } else {
                    break;
                }
            } else {
                break;
            }
        }
        self.reconcile_orphaned_deltas();
        pruned
    }

    pub fn build_recovery_chain(
        &self,
        slot_id: u64,
    ) -> Result<RecoveryChainPlan, AutosaveRetentionError> {
        let target = self
            .slots
            .get(&slot_id)
            .ok_or(AutosaveRetentionError::SlotNotFound(slot_id))?;
        if !target.health.is_recoverable() {
            return Err(AutosaveRetentionError::BaseSlotUnhealthy {
                slot_id,
                base_slot_id: slot_id,
            });
        }
        self.build_recovery_chain_raw(slot_id)
    }

    pub fn rank_rollback_candidates(&self, strategy: RollbackStrategy) -> Vec<RollbackCandidate> {
        let max_seq = self.latest_sequence.unwrap_or(0);
        let mut total_ops_by_seq: BTreeMap<u64, u32> = BTreeMap::new();
        let mut running_ops = 0u32;
        let mut seq_ordered: Vec<&RingSlotRecord> = self.slots.values().collect();
        seq_ordered.sort_by_key(|r| r.sequence);
        for rec in &seq_ordered {
            running_ops = running_ops.saturating_add(rec.edit_ops_count);
            total_ops_by_seq.insert(rec.sequence, running_ops);
        }

        let mut candidates = Vec::new();
        for rec in self.slots.values() {
            if !rec.health.is_recoverable() {
                continue;
            }
            if let RollbackStrategy::BeforeTimestamp(cutoff_ms) = strategy
                && rec.timestamp_ms > cutoff_ms
            {
                continue;
            }
            let Ok(chain) = self.build_recovery_chain(rec.slot_id) else {
                continue;
            };
            let rec_cum_ops = total_ops_by_seq.get(&rec.sequence).copied().unwrap_or(0);
            let data_loss_ops = running_ops.saturating_sub(rec_cum_ops);
            let score_bps = score_candidate(
                strategy,
                rec,
                max_seq,
                chain.delta_steps,
                chain.estimated_replay_cost_us,
                data_loss_ops,
            );
            candidates.push(RollbackCandidate {
                slot_id: rec.slot_id,
                sequence: rec.sequence,
                timestamp_ms: rec.timestamp_ms,
                kind: rec.kind,
                delta_depth: chain.delta_steps,
                total_read_bytes: chain.total_read_bytes,
                replay_cost_us: chain.estimated_replay_cost_us,
                data_loss_ops,
                score_bps,
            });
        }

        candidates.sort_by(|a, b| match strategy {
            RollbackStrategy::LatestVerified => b
                .sequence
                .cmp(&a.sequence)
                .then_with(|| a.delta_depth.cmp(&b.delta_depth)),
            RollbackStrategy::LowestRecoveryCost => a
                .replay_cost_us
                .cmp(&b.replay_cost_us)
                .then_with(|| a.total_read_bytes.cmp(&b.total_read_bytes))
                .then_with(|| b.sequence.cmp(&a.sequence)),
            RollbackStrategy::PreferredCheckpoint => {
                let a_cp = u8::from(a.kind == SnapshotKind::CheckpointFull);
                let b_cp = u8::from(b.kind == SnapshotKind::CheckpointFull);
                let a_full = u8::from(a.kind.is_full());
                let b_full = u8::from(b.kind.is_full());
                b_cp.cmp(&a_cp)
                    .then_with(|| b_full.cmp(&a_full))
                    .then_with(|| b.sequence.cmp(&a.sequence))
            }
            RollbackStrategy::BeforeTimestamp(_) => b
                .timestamp_ms
                .cmp(&a.timestamp_ms)
                .then_with(|| b.sequence.cmp(&a.sequence)),
        });

        candidates
    }

    pub fn select_rollback_point(
        &self,
        strategy: RollbackStrategy,
    ) -> Result<RecoveryChainPlan, AutosaveRetentionError> {
        let candidates = self.rank_rollback_candidates(strategy);
        let best = candidates
            .first()
            .ok_or(AutosaveRetentionError::NoRecoverableRollbackPoint)?;
        self.build_recovery_chain(best.slot_id)
    }

    pub fn quota_snapshot(&self) -> QuotaSnapshot {
        let used_bytes = self.used_bytes();
        let hard_limit_bytes = self.config.effective_hard_limit();
        let soft_limit_bytes = self.config.effective_soft_limit();
        let utilization_bps = if hard_limit_bytes == 0 {
            BPS_SCALE
        } else {
            (((used_bytes as u128) * (BPS_SCALE as u128)) / (hard_limit_bytes as u128))
                .min(u32::MAX as u128) as u32
        };
        let verified_slots = self
            .slots
            .values()
            .filter(|r| r.health.is_recoverable())
            .count();
        let corrupted_slots = self
            .slots
            .values()
            .filter(|r| r.health.is_damaged())
            .count();

        QuotaSnapshot {
            used_bytes,
            effective_limit_bytes: hard_limit_bytes,
            hard_limit_bytes,
            soft_limit_bytes,
            utilization_bps,
            under_soft_pressure: used_bytes > soft_limit_bytes,
            over_hard_quota: used_bytes > hard_limit_bytes,
            active_slots: self.slots.len(),
            pinned_slots: self.pinned_ids.len(),
            verified_slots,
            corrupted_slots,
        }
    }

    pub fn export_manifest(&self) -> AutosaveAuditManifest {
        let used_bytes = self.used_bytes();
        let recommended_rollback_slot = self
            .select_rollback_point(RollbackStrategy::LatestVerified)
            .ok()
            .map(|p| p.target_slot_id);
        let checksum_fnv64 = self.compute_manifest_checksum(recommended_rollback_slot);
        let summary_zh = match recommended_rollback_slot {
            Some(slot_id) => format!(
                "自动保存环形槽位 {} 个，已占用 {} 字节，累计淘汰 {} 次，推荐崩溃回滚槽位 {}",
                self.slots.len(),
                used_bytes,
                self.evictions.len(),
                slot_id
            ),
            None => format!(
                "自动保存环形槽位 {} 个，已占用 {} 字节，累计淘汰 {} 次，暂无可用健康回滚点",
                self.slots.len(),
                used_bytes,
                self.evictions.len()
            ),
        };

        AutosaveAuditManifest {
            spec_version: SPEC_VERSION_TAG.to_string(),
            slot_count: self.slots.len(),
            eviction_count: self.evictions.len(),
            used_bytes,
            recommended_rollback_slot,
            checksum_fnv64,
            summary_zh,
        }
    }

    pub fn verify_manifest(
        &self,
        manifest: &AutosaveAuditManifest,
    ) -> Result<(), AutosaveRetentionError> {
        if manifest.spec_version != SPEC_VERSION_TAG {
            return Err(AutosaveRetentionError::ManifestVerificationFailed(format!(
                "规范版本不匹配：期望 {}，实际 {}",
                SPEC_VERSION_TAG, manifest.spec_version
            )));
        }
        let expected_slot_count = self.slots.len();
        if manifest.slot_count != expected_slot_count {
            return Err(AutosaveRetentionError::ManifestVerificationFailed(format!(
                "槽位数量不一致：清单 {}，当前 {}",
                manifest.slot_count, expected_slot_count
            )));
        }
        let expected_used = self.used_bytes();
        if manifest.used_bytes != expected_used {
            return Err(AutosaveRetentionError::ManifestVerificationFailed(format!(
                "占用字节数不一致：清单 {}，当前 {}",
                manifest.used_bytes, expected_used
            )));
        }
        let expected_checksum = self.compute_manifest_checksum(manifest.recommended_rollback_slot);
        if manifest.checksum_fnv64 != expected_checksum {
            return Err(AutosaveRetentionError::ManifestVerificationFailed(format!(
                "清单校验和不匹配：期望 0x{:016x}，实际 0x{:016x}",
                expected_checksum, manifest.checksum_fnv64
            )));
        }
        Ok(())
    }

    fn validate_write_request(
        &self,
        request: &SlotWriteRequest,
    ) -> Result<(), AutosaveRetentionError> {
        if self.slots.contains_key(&request.slot_id) {
            return Err(AutosaveRetentionError::DuplicateSlotId(request.slot_id));
        }
        if let Some(latest_seq) = self.latest_sequence
            && request.sequence <= latest_seq
        {
            return Err(AutosaveRetentionError::NonMonotonicSequence {
                slot_id: request.slot_id,
                sequence: request.sequence,
                latest_sequence: latest_seq,
            });
        }
        if let Some(latest_ms) = self.latest_timestamp_ms
            && request.timestamp_ms < latest_ms
        {
            return Err(AutosaveRetentionError::NonMonotonicTimestamp {
                slot_id: request.slot_id,
                timestamp_ms: request.timestamp_ms,
                latest_ms,
            });
        }
        if request.pinned && self.pinned_ids.len().saturating_add(1) > self.config.max_pinned_slots
        {
            return Err(AutosaveRetentionError::PinnedSlotLimitExceeded {
                pinned: self.pinned_ids.len().saturating_add(1),
                max_pinned: self.config.max_pinned_slots,
            });
        }

        match request.kind {
            SnapshotKind::FullKeyFrame | SnapshotKind::CheckpointFull => {
                if let Some(base_id) = request.base_slot_id {
                    return Err(AutosaveRetentionError::InvalidBaseSlot {
                        slot_id: request.slot_id,
                        base_slot_id: base_id,
                    });
                }
            }
            SnapshotKind::DeltaFrame => {
                if request.payload_bytes > self.config.max_single_delta_bytes {
                    return Err(AutosaveRetentionError::DeltaTooLarge {
                        slot_id: request.slot_id,
                        delta_bytes: request.payload_bytes,
                        max_delta_bytes: self.config.max_single_delta_bytes,
                    });
                }
                let base_id =
                    request
                        .base_slot_id
                        .ok_or(AutosaveRetentionError::InvalidBaseSlot {
                            slot_id: request.slot_id,
                            base_slot_id: request.slot_id,
                        })?;
                if base_id == request.slot_id {
                    return Err(AutosaveRetentionError::InvalidBaseSlot {
                        slot_id: request.slot_id,
                        base_slot_id: base_id,
                    });
                }
                let base_slot =
                    self.slots
                        .get(&base_id)
                        .ok_or(AutosaveRetentionError::BaseSlotMissing {
                            slot_id: request.slot_id,
                            base_slot_id: base_id,
                        })?;
                if base_slot.sequence >= request.sequence {
                    return Err(AutosaveRetentionError::InvalidBaseSlot {
                        slot_id: request.slot_id,
                        base_slot_id: base_id,
                    });
                }
                if !base_slot.health.is_recoverable() {
                    return Err(AutosaveRetentionError::BaseSlotUnhealthy {
                        slot_id: request.slot_id,
                        base_slot_id: base_id,
                    });
                }
                let base_chain = self.build_recovery_chain_raw(base_id)?;
                let new_depth = base_chain.delta_steps.saturating_add(1);
                if new_depth > self.config.max_delta_chain_depth {
                    return Err(AutosaveRetentionError::ChainDepthExceeded {
                        slot_id: request.slot_id,
                        depth: new_depth,
                        max_depth: self.config.max_delta_chain_depth,
                    });
                }
            }
        }
        Ok(())
    }

    fn build_recovery_chain_raw(
        &self,
        slot_id: u64,
    ) -> Result<RecoveryChainPlan, AutosaveRetentionError> {
        let mut cursor = slot_id;
        let mut visited = BTreeSet::new();
        let mut rev_chain = Vec::new();

        loop {
            if !visited.insert(cursor) {
                return Err(AutosaveRetentionError::ChainCycleDetected { slot_id });
            }
            let rec = self
                .slots
                .get(&cursor)
                .ok_or(AutosaveRetentionError::BaseSlotMissing {
                    slot_id,
                    base_slot_id: cursor,
                })?;
            if rec.health.is_damaged() {
                return Err(AutosaveRetentionError::BaseSlotUnhealthy {
                    slot_id,
                    base_slot_id: cursor,
                });
            }
            rev_chain.push(rec.slot_id);
            if rec.kind.is_full() {
                break;
            }
            match rec.base_slot_id {
                Some(base_id) => cursor = base_id,
                None => {
                    if self.config.require_full_frame_anchor {
                        return Err(AutosaveRetentionError::BaseSlotMissing {
                            slot_id,
                            base_slot_id: cursor,
                        });
                    }
                    break;
                }
            }
        }

        rev_chain.reverse();
        let anchor_slot_id = rev_chain.first().copied().unwrap_or(slot_id);
        let delta_steps = rev_chain.len().saturating_sub(1);
        let mut total_read_bytes = 0u64;
        let mut replay_cost_us = 0u64;

        for (idx, sid) in rev_chain.iter().enumerate() {
            if let Some(rec) = self.slots.get(sid) {
                total_read_bytes = total_read_bytes.saturating_add(rec.payload_bytes);
                let kb = rec.payload_bytes.div_ceil(1_024);
                if idx == 0 && rec.kind.is_full() {
                    replay_cost_us = replay_cost_us
                        .saturating_add(kb.saturating_mul(BASE_KEYFRAME_COST_US_PER_KB));
                } else {
                    replay_cost_us = replay_cost_us
                        .saturating_add(DELTA_FIXED_OVERHEAD_US)
                        .saturating_add(kb.saturating_mul(DELTA_APPLY_COST_US_PER_KB));
                }
            }
        }

        let target = self
            .slots
            .get(&slot_id)
            .ok_or(AutosaveRetentionError::SlotNotFound(slot_id))?;

        Ok(RecoveryChainPlan {
            target_slot_id: slot_id,
            anchor_slot_id,
            ordered_slot_ids: rev_chain,
            delta_steps,
            total_read_bytes,
            estimated_replay_cost_us: replay_cost_us,
            target_timestamp_ms: target.timestamp_ms,
            target_sequence: target.sequence,
        })
    }

    fn protected_slot_set(&self) -> BTreeSet<u64> {
        let mut protected = BTreeSet::new();
        for &pid in &self.pinned_ids {
            protected.insert(pid);
            if let Ok(chain) = self.build_recovery_chain_raw(pid) {
                for sid in chain.ordered_slot_ids {
                    protected.insert(sid);
                }
            }
        }
        if self.config.protect_latest_verified {
            let latest_verified = self
                .slots
                .values()
                .filter(|r| r.health.is_recoverable())
                .max_by_key(|r| r.sequence)
                .map(|r| r.slot_id);
            if let Some(latest_id) = latest_verified {
                protected.insert(latest_id);
                if let Ok(chain) = self.build_recovery_chain_raw(latest_id) {
                    for sid in chain.ordered_slot_ids {
                        protected.insert(sid);
                    }
                }
            }
        }
        protected
    }

    fn pick_eviction_candidate(
        &self,
        protected: &BTreeSet<u64>,
        extra_protected_base: Option<u64>,
    ) -> Option<u64> {
        let mut damaged_unpinned: Vec<&RingSlotRecord> = self
            .slots
            .values()
            .filter(|r| {
                r.health.is_damaged()
                    && !self.pinned_ids.contains(&r.slot_id)
                    && Some(r.slot_id) != extra_protected_base
            })
            .collect();
        damaged_unpinned.sort_by_key(|r| r.sequence);
        if let Some(first) = damaged_unpinned.first() {
            return Some(first.slot_id);
        }

        let referenced_bases: BTreeSet<u64> =
            self.slots.values().filter_map(|r| r.base_slot_id).collect();

        let mut leaf_candidates: Vec<&RingSlotRecord> = self
            .slots
            .values()
            .filter(|r| {
                !protected.contains(&r.slot_id)
                    && Some(r.slot_id) != extra_protected_base
                    && !referenced_bases.contains(&r.slot_id)
            })
            .collect();
        leaf_candidates.sort_by(|a, b| {
            let a_full = u8::from(a.kind.is_full());
            let b_full = u8::from(b.kind.is_full());
            a.sequence
                .cmp(&b.sequence)
                .then_with(|| a_full.cmp(&b_full))
        });
        if let Some(first) = leaf_candidates.first() {
            return Some(first.slot_id);
        }

        let mut fallback_candidates: Vec<&RingSlotRecord> = self
            .slots
            .values()
            .filter(|r| !protected.contains(&r.slot_id) && Some(r.slot_id) != extra_protected_base)
            .collect();
        fallback_candidates.sort_by_key(|r| r.sequence);
        fallback_candidates.first().map(|r| r.slot_id)
    }

    fn remove_slot_internal(
        &mut self,
        slot_id: u64,
        reason: EvictionReason,
        timestamp_ms: u64,
    ) -> Option<EvictionRecord> {
        let removed = self.slots.remove(&slot_id)?;
        self.pinned_ids.remove(&slot_id);
        if removed.ring_index < self.ring_table.len()
            && self.ring_table[removed.ring_index] == Some(slot_id)
        {
            self.ring_table[removed.ring_index] = None;
        }
        let actual_reason = if removed.health.is_damaged() {
            EvictionReason::CorruptedPurge
        } else {
            reason
        };
        let ev = EvictionRecord {
            slot_id: removed.slot_id,
            sequence: removed.sequence,
            freed_bytes: removed.payload_bytes,
            reason: actual_reason,
            timestamp_ms,
        };
        self.evictions.push(ev.clone());
        Some(ev)
    }

    fn reconcile_orphaned_deltas(&mut self) {
        let ids: Vec<u64> = self.slots.keys().copied().collect();
        let mut changed = true;
        while changed {
            changed = false;
            for sid in &ids {
                let mark_orphan = if let Some(rec) = self.slots.get(sid) {
                    if rec.kind == SnapshotKind::DeltaFrame && rec.health.is_recoverable() {
                        match rec.base_slot_id {
                            Some(base_id) => match self.slots.get(&base_id) {
                                None => true,
                                Some(base) => base.health.is_damaged(),
                            },
                            None => self.config.require_full_frame_anchor,
                        }
                    } else {
                        false
                    }
                } else {
                    false
                };
                if mark_orphan && let Some(rec) = self.slots.get_mut(sid) {
                    rec.health = SlotHealth::OrphanedBase;
                    changed = true;
                }
            }
        }
    }

    fn compute_manifest_checksum(&self, recommended_rollback: Option<u64>) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv1a_update(hash, SPEC_VERSION_TAG.as_bytes());
        hash = fnv1a_update(hash, &(self.slots.len() as u64).to_le_bytes());
        hash = fnv1a_update(hash, &(self.evictions.len() as u64).to_le_bytes());
        hash = fnv1a_update(hash, &self.used_bytes().to_le_bytes());
        let rb = recommended_rollback.unwrap_or(0);
        hash = fnv1a_update(hash, &rb.to_le_bytes());
        for rec in self.slots.values() {
            hash = fnv1a_update(hash, &rec.slot_id.to_le_bytes());
            hash = fnv1a_update(hash, &rec.sequence.to_le_bytes());
            hash = fnv1a_update(hash, &rec.timestamp_ms.to_le_bytes());
            hash = fnv1a_update(
                hash,
                &[
                    rec.kind.code_id(),
                    rec.health.code_id(),
                    u8::from(rec.pinned),
                ],
            );
            hash = fnv1a_update(hash, &rec.payload_bytes.to_le_bytes());
            hash = fnv1a_update(hash, &rec.checksum_fnv64.to_le_bytes());
        }
        hash
    }
}

pub fn compute_fnv1a64(bytes: &[u8]) -> u64 {
    fnv1a_update(FNV_OFFSET_BASIS, bytes)
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn score_candidate(
    strategy: RollbackStrategy,
    rec: &RingSlotRecord,
    max_seq: u64,
    delta_depth: usize,
    replay_cost_us: u64,
    data_loss_ops: u32,
) -> u32 {
    let recency = if max_seq == 0 {
        BPS_SCALE
    } else {
        (((rec.sequence as u128) * (BPS_SCALE as u128)) / (max_seq as u128)).min(BPS_SCALE as u128)
            as u32
    };
    let cost_penalty = (replay_cost_us / 50).min(4_000) as u32;
    let depth_penalty = (delta_depth as u32).saturating_mul(300).min(3_000);
    let loss_penalty = data_loss_ops.saturating_mul(100).min(4_000);

    match strategy {
        RollbackStrategy::LatestVerified => recency.saturating_sub(depth_penalty / 2),
        RollbackStrategy::LowestRecoveryCost => BPS_SCALE
            .saturating_sub(cost_penalty)
            .saturating_sub(depth_penalty),
        RollbackStrategy::PreferredCheckpoint => {
            let bonus = match rec.kind {
                SnapshotKind::CheckpointFull => 2_000,
                SnapshotKind::FullKeyFrame => 1_000,
                SnapshotKind::DeltaFrame => 0,
            };
            (recency.saturating_add(bonus))
                .saturating_sub(depth_penalty)
                .min(BPS_SCALE)
        }
        RollbackStrategy::BeforeTimestamp(_) => recency.saturating_sub(loss_penalty / 2),
    }
}

#[cfg(test)]
mod tests;
