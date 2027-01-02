use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CheckpointTier {
    Ordinary,
    EditMilestone,
    SessionSave,
    PinnedSnapshot,
    RecoveryAnchor,
}

impl CheckpointTier {
    pub fn priority_rank(self) -> u8 {
        match self {
            Self::Ordinary => 0,
            Self::EditMilestone => 1,
            Self::SessionSave => 2,
            Self::PinnedSnapshot => 3,
            Self::RecoveryAnchor => 4,
        }
    }

    pub fn is_checkpoint(self) -> bool {
        !matches!(self, Self::Ordinary)
    }

    pub fn is_protected(self) -> bool {
        matches!(
            self,
            Self::SessionSave | Self::PinnedSnapshot | Self::RecoveryAnchor
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UndoCommandKind {
    ParameterTweak,
    ClipEdit,
    TrackTopology,
    RoutingChange,
    AutomationEdit,
    PluginState,
    AudioRegionImport,
    SnapshotCheckpoint,
}

impl UndoCommandKind {
    pub fn is_structural(self) -> bool {
        matches!(
            self,
            Self::TrackTopology
                | Self::RoutingChange
                | Self::AudioRegionImport
                | Self::SnapshotCheckpoint
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UndoEntrySpec {
    pub entry_id: u64,
    pub parent_id: Option<u64>,
    pub sequence: u64,
    pub timestamp_ms: u64,
    pub label: String,
    pub kind: UndoCommandKind,
    pub tier: CheckpointTier,
    pub estimated_bytes: u64,
    pub delta_bytes: u64,
    pub pinned: bool,
    pub active_cursor: bool,
    pub branch_id: u64,
}

impl UndoEntrySpec {
    pub fn effective_tier(&self) -> CheckpointTier {
        if self.pinned && self.tier.priority_rank() < CheckpointTier::PinnedSnapshot.priority_rank()
        {
            CheckpointTier::PinnedSnapshot
        } else {
            self.tier
        }
    }

    pub fn is_effective_checkpoint(&self) -> bool {
        self.effective_tier().is_checkpoint()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryBudgetPolicy {
    pub hard_budget_bytes: u64,
    pub soft_budget_bytes: u64,
    pub min_retained_recent: usize,
    pub min_retained_checkpoints: usize,
    pub protect_active_cursor_chain: bool,
    pub allow_evicting_saved_milestones: bool,
    pub allow_evicting_pinned: bool,
    pub max_entries: usize,
    pub checkpoint_spacing_ms: u64,
    pub max_delta_chain_depth: usize,
}

impl MemoryBudgetPolicy {
    pub fn standard() -> Self {
        Self {
            hard_budget_bytes: 256 * 1024 * 1024,
            soft_budget_bytes: 192 * 1024 * 1024,
            min_retained_recent: 16,
            min_retained_checkpoints: 4,
            protect_active_cursor_chain: true,
            allow_evicting_saved_milestones: false,
            allow_evicting_pinned: false,
            max_entries: 2048,
            checkpoint_spacing_ms: 120_000,
            max_delta_chain_depth: 32,
        }
    }

    pub fn validate(&self) -> Result<(), UndoBudgetError> {
        if self.hard_budget_bytes == 0 {
            return Err(UndoBudgetError::InvalidPolicy(
                "硬内存预算必须大于零".to_string(),
            ));
        }
        if self.soft_budget_bytes == 0 || self.soft_budget_bytes > self.hard_budget_bytes {
            return Err(UndoBudgetError::InvalidPolicy(
                "软内存预算必须大于零且不超过硬内存预算".to_string(),
            ));
        }
        if self.max_entries == 0 {
            return Err(UndoBudgetError::InvalidPolicy(
                "最大撤销条目上限必须大于零".to_string(),
            ));
        }
        if self.max_delta_chain_depth == 0 {
            return Err(UndoBudgetError::InvalidPolicy(
                "最大增量链深度必须大于零".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EvictionReason {
    SoftBudgetTrim,
    HardBudgetExceeded,
    EntryCountCapExceeded,
    SupersededByNewerCheckpoint,
    OrphanedDeltaChain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RetentionBlockReason {
    ActiveCursor,
    PinnedByUser,
    RecoveryAnchorProtected,
    SessionSaveProtected,
    RecentWindowProtected,
    MinimumCheckpointProtected,
    RequiredByDeltaChain,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvictionCandidateScore {
    pub entry_id: u64,
    pub tier_rank: u8,
    pub age_order: u64,
    pub estimated_bytes: u64,
    pub is_checkpoint: bool,
    pub evictable: bool,
    pub block_reason: Option<RetentionBlockReason>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvictionDecisionRecord {
    pub entry_id: u64,
    pub sequence: u64,
    pub freed_bytes: u64,
    pub reason: EvictionReason,
    pub tier: CheckpointTier,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UndoBudgetPressureLevel {
    Normal,
    SoftWarning,
    HardExceeded,
    CriticalUnreclaimable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UndoBudgetSnapshot {
    pub total_bytes: u64,
    pub checkpoint_bytes: u64,
    pub ordinary_bytes: u64,
    pub entry_count: usize,
    pub checkpoint_count: usize,
    pub pinned_count: usize,
    pub soft_utilization_ratio_bps: u32,
    pub hard_utilization_ratio_bps: u32,
    pub pressure: UndoBudgetPressureLevel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UndoEvictionPlan {
    pub before: UndoBudgetSnapshot,
    pub after: UndoBudgetSnapshot,
    pub evicted: Vec<EvictionDecisionRecord>,
    pub retained_ids: BTreeSet<u64>,
    pub retained_checkpoints: BTreeSet<u64>,
    pub freed_total_bytes: u64,
    pub budget_satisfied: bool,
    pub residual_over_budget_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UndoBudgetError {
    InvalidPolicy(String),
    EmptyEntryLabel(u64),
    DuplicateEntryId(u64),
    MissingParentEntry {
        entry_id: u64,
        parent_id: u64,
    },
    MissingEntry(u64),
    DeltaLargerThanEstimated {
        entry_id: u64,
        delta_bytes: u64,
        estimated_bytes: u64,
    },
    EntryProtected {
        entry_id: u64,
        reason: RetentionBlockReason,
    },
    ParentCycleDetected(u64),
    MultipleActiveCursors,
    InvalidSequenceOrder {
        entry_id: u64,
        sequence: u64,
        parent_sequence: u64,
    },
    BudgetOverflow,
}

impl fmt::Display for UndoBudgetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy(msg) => write!(f, "撤销内存预算策略无效：{msg}"),
            Self::EmptyEntryLabel(entry_id) => {
                write!(f, "撤销条目 {entry_id} 的标签不能为空")
            }
            Self::DuplicateEntryId(entry_id) => {
                write!(f, "检测到重复的撤销条目编号：{entry_id}")
            }
            Self::MissingParentEntry {
                entry_id,
                parent_id,
            } => write!(f, "撤销条目 {entry_id} 引用的父条目 {parent_id} 不存在"),
            Self::MissingEntry(entry_id) => {
                write!(f, "未找到指定的撤销条目：{entry_id}")
            }
            Self::DeltaLargerThanEstimated {
                entry_id,
                delta_bytes,
                estimated_bytes,
            } => write!(
                f,
                "撤销条目 {entry_id} 的增量字节数 {delta_bytes} 超过估算总字节数 {estimated_bytes}"
            ),
            Self::EntryProtected { entry_id, reason } => {
                write!(f, "撤销条目 {entry_id} 受保留策略保护：{reason:?}")
            }
            Self::ParentCycleDetected(entry_id) => {
                write!(f, "撤销历史父链在条目 {entry_id} 处存在环路")
            }
            Self::MultipleActiveCursors => {
                write!(f, "撤销历史中不允许同时存在多个活动游标")
            }
            Self::InvalidSequenceOrder {
                entry_id,
                sequence,
                parent_sequence,
            } => write!(
                f,
                "撤销条目 {entry_id} 的序号 {sequence} 小于父条目序号 {parent_sequence}"
            ),
            Self::BudgetOverflow => write!(f, "撤销内存预算汇总计算发生整数溢出"),
        }
    }
}

impl Error for UndoBudgetError {}

#[derive(Debug, Clone)]
pub struct UndoHistoryBudgetTracker {
    policy: MemoryBudgetPolicy,
    entries: BTreeMap<u64, UndoEntrySpec>,
    active_cursor_id: Option<u64>,
    eviction_log: Vec<EvictionDecisionRecord>,
}

impl UndoHistoryBudgetTracker {
    pub fn new(policy: MemoryBudgetPolicy) -> Result<Self, UndoBudgetError> {
        policy.validate()?;
        Ok(Self {
            policy,
            entries: BTreeMap::new(),
            active_cursor_id: None,
            eviction_log: Vec::new(),
        })
    }

    pub fn policy(&self) -> &MemoryBudgetPolicy {
        &self.policy
    }

    pub fn update_policy(&mut self, policy: MemoryBudgetPolicy) -> Result<(), UndoBudgetError> {
        policy.validate()?;
        self.policy = policy;
        Ok(())
    }

    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    pub fn entries(&self) -> &BTreeMap<u64, UndoEntrySpec> {
        &self.entries
    }

    pub fn active_cursor_id(&self) -> Option<u64> {
        self.active_cursor_id
    }

    pub fn eviction_log(&self) -> &[EvictionDecisionRecord] {
        &self.eviction_log
    }

    pub fn register_entry(&mut self, entry: UndoEntrySpec) -> Result<(), UndoBudgetError> {
        if entry.label.trim().is_empty() {
            return Err(UndoBudgetError::EmptyEntryLabel(entry.entry_id));
        }
        if self.entries.contains_key(&entry.entry_id) {
            return Err(UndoBudgetError::DuplicateEntryId(entry.entry_id));
        }
        if entry.delta_bytes > entry.estimated_bytes {
            return Err(UndoBudgetError::DeltaLargerThanEstimated {
                entry_id: entry.entry_id,
                delta_bytes: entry.delta_bytes,
                estimated_bytes: entry.estimated_bytes,
            });
        }
        if let Some(parent_id) = entry.parent_id {
            let parent =
                self.entries
                    .get(&parent_id)
                    .ok_or(UndoBudgetError::MissingParentEntry {
                        entry_id: entry.entry_id,
                        parent_id,
                    })?;
            if entry.sequence < parent.sequence {
                return Err(UndoBudgetError::InvalidSequenceOrder {
                    entry_id: entry.entry_id,
                    sequence: entry.sequence,
                    parent_sequence: parent.sequence,
                });
            }
        }
        if entry.active_cursor {
            if let Some(existing_id) = self.active_cursor_id {
                if let Some(existing) = self.entries.get_mut(&existing_id) {
                    existing.active_cursor = false;
                }
            }
            self.active_cursor_id = Some(entry.entry_id);
        }
        self.entries.insert(entry.entry_id, entry);
        Ok(())
    }

    pub fn set_active_cursor(&mut self, entry_id: u64) -> Result<(), UndoBudgetError> {
        if !self.entries.contains_key(&entry_id) {
            return Err(UndoBudgetError::MissingEntry(entry_id));
        }
        if let Some(prev_id) = self.active_cursor_id {
            if let Some(prev) = self.entries.get_mut(&prev_id) {
                prev.active_cursor = false;
            }
        }
        if let Some(target) = self.entries.get_mut(&entry_id) {
            target.active_cursor = true;
        }
        self.active_cursor_id = Some(entry_id);
        Ok(())
    }

    pub fn set_pinned(&mut self, entry_id: u64, pinned: bool) -> Result<(), UndoBudgetError> {
        let entry = self
            .entries
            .get_mut(&entry_id)
            .ok_or(UndoBudgetError::MissingEntry(entry_id))?;
        entry.pinned = pinned;
        Ok(())
    }

    pub fn promote_checkpoint(
        &mut self,
        entry_id: u64,
        tier: CheckpointTier,
    ) -> Result<(), UndoBudgetError> {
        let entry = self
            .entries
            .get_mut(&entry_id)
            .ok_or(UndoBudgetError::MissingEntry(entry_id))?;
        if tier.priority_rank() > entry.tier.priority_rank() {
            entry.tier = tier;
        }
        Ok(())
    }

    pub fn snapshot(&self) -> Result<UndoBudgetSnapshot, UndoBudgetError> {
        Self::snapshot_entries(&self.policy, self.entries.values())
    }

    fn snapshot_entries<'a>(
        policy: &MemoryBudgetPolicy,
        iter: impl Iterator<Item = &'a UndoEntrySpec>,
    ) -> Result<UndoBudgetSnapshot, UndoBudgetError> {
        let mut total_bytes: u64 = 0;
        let mut checkpoint_bytes: u64 = 0;
        let mut ordinary_bytes: u64 = 0;
        let mut entry_count: usize = 0;
        let mut checkpoint_count: usize = 0;
        let mut pinned_count: usize = 0;

        for entry in iter {
            total_bytes = total_bytes
                .checked_add(entry.estimated_bytes)
                .ok_or(UndoBudgetError::BudgetOverflow)?;
            if entry.is_effective_checkpoint() {
                checkpoint_bytes = checkpoint_bytes
                    .checked_add(entry.estimated_bytes)
                    .ok_or(UndoBudgetError::BudgetOverflow)?;
                checkpoint_count += 1;
            } else {
                ordinary_bytes = ordinary_bytes
                    .checked_add(entry.estimated_bytes)
                    .ok_or(UndoBudgetError::BudgetOverflow)?;
            }
            if entry.pinned {
                pinned_count += 1;
            }
            entry_count += 1;
        }

        let soft_bps = ratio_bps(total_bytes, policy.soft_budget_bytes);
        let hard_bps = ratio_bps(total_bytes, policy.hard_budget_bytes);
        let pressure = if total_bytes > policy.hard_budget_bytes {
            UndoBudgetPressureLevel::HardExceeded
        } else if total_bytes > policy.soft_budget_bytes || entry_count > policy.max_entries {
            UndoBudgetPressureLevel::SoftWarning
        } else {
            UndoBudgetPressureLevel::Normal
        };

        Ok(UndoBudgetSnapshot {
            total_bytes,
            checkpoint_bytes,
            ordinary_bytes,
            entry_count,
            checkpoint_count,
            pinned_count,
            soft_utilization_ratio_bps: soft_bps,
            hard_utilization_ratio_bps: hard_bps,
            pressure,
        })
    }

    pub fn compute_delta_chain_anchors(&self) -> BTreeSet<u64> {
        let mut anchors = BTreeSet::new();
        if !self.policy.protect_active_cursor_chain {
            return anchors;
        }
        let Some(mut cursor_id) = self.active_cursor_id else {
            return anchors;
        };
        let mut visited = BTreeSet::new();
        while visited.insert(cursor_id) {
            let Some(entry) = self.entries.get(&cursor_id) else {
                break;
            };
            if entry.is_effective_checkpoint() {
                anchors.insert(entry.entry_id);
                break;
            }
            anchors.insert(entry.entry_id);
            match entry.parent_id {
                Some(parent_id) => cursor_id = parent_id,
                None => break,
            }
        }
        anchors
    }

    fn recent_window_ids(&self) -> BTreeSet<u64> {
        let mut ordered: Vec<(u64, u64)> = self
            .entries
            .values()
            .map(|entry| (entry.sequence, entry.entry_id))
            .collect();
        ordered.sort_by(|a, b| b.cmp(a));
        ordered
            .into_iter()
            .take(self.policy.min_retained_recent)
            .map(|(_, entry_id)| entry_id)
            .collect()
    }

    fn protected_checkpoint_ids(&self) -> BTreeSet<u64> {
        let mut checkpoints: Vec<(u8, u64, u64)> = self
            .entries
            .values()
            .filter(|entry| entry.is_effective_checkpoint())
            .map(|entry| {
                (
                    entry.effective_tier().priority_rank(),
                    entry.sequence,
                    entry.entry_id,
                )
            })
            .collect();
        checkpoints.sort_by(|a, b| b.cmp(a));
        checkpoints
            .into_iter()
            .take(self.policy.min_retained_checkpoints)
            .map(|(_, _, entry_id)| entry_id)
            .collect()
    }

    pub fn classify_candidates(&self) -> Result<Vec<EvictionCandidateScore>, UndoBudgetError> {
        self.verify_invariants()?;
        let chain_anchors = self.compute_delta_chain_anchors();
        let recent_ids = self.recent_window_ids();
        let protected_checkpoints = self.protected_checkpoint_ids();

        let mut scores = Vec::with_capacity(self.entries.len());
        for entry in self.entries.values() {
            let eff_tier = entry.effective_tier();
            let block_reason =
                if entry.active_cursor || self.active_cursor_id == Some(entry.entry_id) {
                    Some(RetentionBlockReason::ActiveCursor)
                } else if matches!(eff_tier, CheckpointTier::RecoveryAnchor) {
                    Some(RetentionBlockReason::RecoveryAnchorProtected)
                } else if entry.pinned && !self.policy.allow_evicting_pinned {
                    Some(RetentionBlockReason::PinnedByUser)
                } else if matches!(eff_tier, CheckpointTier::SessionSave)
                    && !self.policy.allow_evicting_saved_milestones
                {
                    Some(RetentionBlockReason::SessionSaveProtected)
                } else if chain_anchors.contains(&entry.entry_id) {
                    Some(RetentionBlockReason::RequiredByDeltaChain)
                } else if recent_ids.contains(&entry.entry_id) {
                    Some(RetentionBlockReason::RecentWindowProtected)
                } else if protected_checkpoints.contains(&entry.entry_id) {
                    Some(RetentionBlockReason::MinimumCheckpointProtected)
                } else {
                    None
                };

            scores.push(EvictionCandidateScore {
                entry_id: entry.entry_id,
                tier_rank: eff_tier.priority_rank(),
                age_order: entry.sequence,
                estimated_bytes: entry.estimated_bytes,
                is_checkpoint: eff_tier.is_checkpoint(),
                evictable: block_reason.is_none(),
                block_reason,
            });
        }

        scores.sort_by(|a, b| {
            b.evictable
                .cmp(&a.evictable)
                .then_with(|| a.tier_rank.cmp(&b.tier_rank))
                .then_with(|| a.age_order.cmp(&b.age_order))
                .then_with(|| b.estimated_bytes.cmp(&a.estimated_bytes))
                .then_with(|| a.entry_id.cmp(&b.entry_id))
        });

        Ok(scores)
    }

    pub fn plan_eviction(&self) -> Result<UndoEvictionPlan, UndoBudgetError> {
        self.plan_eviction_internal(false)
    }

    fn plan_eviction_internal(&self, only_hard: bool) -> Result<UndoEvictionPlan, UndoBudgetError> {
        let before = self.snapshot()?;
        let over_hard = before.total_bytes > self.policy.hard_budget_bytes;
        let over_soft = before.total_bytes > self.policy.soft_budget_bytes;
        let over_count = before.entry_count > self.policy.max_entries;

        let needs_trim = if only_hard {
            over_hard || over_count
        } else {
            over_hard || over_soft || over_count
        };

        let mut retained_ids: BTreeSet<u64> = self.entries.keys().copied().collect();
        let mut evicted = Vec::new();
        let mut current_bytes = before.total_bytes;
        let mut current_count = before.entry_count;
        let mut freed_total_bytes: u64 = 0;

        if needs_trim {
            let candidates = self.classify_candidates()?;
            for cand in candidates {
                if !cand.evictable {
                    continue;
                }
                let still_over_bytes = if only_hard {
                    current_bytes > self.policy.hard_budget_bytes
                } else {
                    current_bytes > self.policy.soft_budget_bytes
                };
                let still_over_count = current_count > self.policy.max_entries;
                if !still_over_bytes && !still_over_count {
                    break;
                }

                let Some(entry) = self.entries.get(&cand.entry_id) else {
                    continue;
                };
                let reason = if current_bytes > self.policy.hard_budget_bytes {
                    EvictionReason::HardBudgetExceeded
                } else if still_over_count {
                    EvictionReason::EntryCountCapExceeded
                } else if entry.is_effective_checkpoint() {
                    EvictionReason::SupersededByNewerCheckpoint
                } else {
                    EvictionReason::SoftBudgetTrim
                };

                retained_ids.remove(&entry.entry_id);
                current_bytes = current_bytes.saturating_sub(entry.estimated_bytes);
                current_count = current_count.saturating_sub(1);
                freed_total_bytes = freed_total_bytes.saturating_add(entry.estimated_bytes);
                evicted.push(EvictionDecisionRecord {
                    entry_id: entry.entry_id,
                    sequence: entry.sequence,
                    freed_bytes: entry.estimated_bytes,
                    reason,
                    tier: entry.effective_tier(),
                });
            }
        }

        let mut after = Self::snapshot_entries(
            &self.policy,
            retained_ids.iter().filter_map(|id| self.entries.get(id)),
        )?;
        let budget_satisfied = after.total_bytes <= self.policy.hard_budget_bytes
            && after.entry_count <= self.policy.max_entries;
        let residual_over_budget_bytes = after
            .total_bytes
            .saturating_sub(self.policy.hard_budget_bytes);
        if !budget_satisfied && after.total_bytes > self.policy.hard_budget_bytes {
            after.pressure = UndoBudgetPressureLevel::CriticalUnreclaimable;
        }

        let retained_checkpoints = retained_ids
            .iter()
            .filter_map(|id| self.entries.get(id))
            .filter(|entry| entry.is_effective_checkpoint())
            .map(|entry| entry.entry_id)
            .collect();

        Ok(UndoEvictionPlan {
            before,
            after,
            evicted,
            retained_ids,
            retained_checkpoints,
            freed_total_bytes,
            budget_satisfied,
            residual_over_budget_bytes,
        })
    }

    pub fn apply_eviction(&mut self) -> Result<UndoEvictionPlan, UndoBudgetError> {
        self.apply_eviction_with_reason_filter(false)
    }

    pub fn apply_eviction_with_reason_filter(
        &mut self,
        only_hard: bool,
    ) -> Result<UndoEvictionPlan, UndoBudgetError> {
        let plan = self.plan_eviction_internal(only_hard)?;
        let evicted_set: BTreeSet<u64> = plan.evicted.iter().map(|rec| rec.entry_id).collect();

        for rec in &plan.evicted {
            self.entries.remove(&rec.entry_id);
            self.eviction_log.push(rec.clone());
        }

        for entry in self.entries.values_mut() {
            if let Some(parent_id) = entry.parent_id {
                if evicted_set.contains(&parent_id) {
                    entry.parent_id = None;
                }
            }
        }

        Ok(plan)
    }

    pub fn verify_invariants(&self) -> Result<(), UndoBudgetError> {
        let mut cursor_count = 0usize;
        for (&id, entry) in &self.entries {
            if id != entry.entry_id {
                return Err(UndoBudgetError::DuplicateEntryId(entry.entry_id));
            }
            if entry.label.trim().is_empty() {
                return Err(UndoBudgetError::EmptyEntryLabel(entry.entry_id));
            }
            if entry.delta_bytes > entry.estimated_bytes {
                return Err(UndoBudgetError::DeltaLargerThanEstimated {
                    entry_id: entry.entry_id,
                    delta_bytes: entry.delta_bytes,
                    estimated_bytes: entry.estimated_bytes,
                });
            }
            if entry.active_cursor {
                cursor_count += 1;
            }
            if let Some(parent_id) = entry.parent_id {
                if !self.entries.contains_key(&parent_id) {
                    return Err(UndoBudgetError::MissingParentEntry {
                        entry_id: entry.entry_id,
                        parent_id,
                    });
                }
            }
            let mut visited = BTreeSet::new();
            let mut current = entry.entry_id;
            visited.insert(current);
            while let Some(node) = self.entries.get(&current) {
                let Some(next_id) = node.parent_id else {
                    break;
                };
                if !visited.insert(next_id) {
                    return Err(UndoBudgetError::ParentCycleDetected(next_id));
                }
                current = next_id;
            }
        }
        if cursor_count > 1 {
            return Err(UndoBudgetError::MultipleActiveCursors);
        }
        Ok(())
    }

    pub fn recommend_periodic_checkpoint(
        &self,
        last_checkpoint_ms: Option<u64>,
        current_ms: u64,
        chain_depth: usize,
    ) -> bool {
        if chain_depth >= self.policy.max_delta_chain_depth {
            return true;
        }
        match last_checkpoint_ms {
            None => true,
            Some(last_ms) => {
                current_ms.saturating_sub(last_ms) >= self.policy.checkpoint_spacing_ms
            }
        }
    }
}

fn ratio_bps(numerator: u64, denominator: u64) -> u32 {
    if denominator == 0 {
        return 0;
    }
    let scaled = (u128::from(numerator) * 10_000u128) / u128::from(denominator);
    if scaled > u128::from(u32::MAX) {
        u32::MAX
    } else {
        scaled as u32
    }
}

#[cfg(test)]
mod tests;
