use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RetentionTier {
    Minute,
    Hour,
    Day,
}

impl RetentionTier {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Minute => "分钟级",
            Self::Hour => "小时级",
            Self::Day => "日级",
        }
    }

    pub fn eviction_rank(self) -> u8 {
        match self {
            Self::Day => 0,
            Self::Hour => 1,
            Self::Minute => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuotaEvictionOrder {
    OldestFirst,
    LargestFirst,
    LowestTierThenOldest,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnapshotIntegrity {
    Valid,
    Corrupted { reason: String },
    MissingChecksum,
    ChecksumMismatch { expected: String, actual: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeepReason {
    MilestonePinned,
    TierSlot {
        tier: RetentionTier,
        bucket_index: u64,
    },
    SafetyFloorNewestValid,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EvictionReason {
    CorruptedIntegrity {
        reason: String,
    },
    MissingChecksum,
    ChecksumMismatch {
        expected: String,
        actual: String,
    },
    CorruptedPinnedEvicted {
        reason: String,
    },
    BucketSuperseded {
        tier: RetentionTier,
        bucket_index: u64,
    },
    RingCapacityExceeded,
    DiskQuotaExceeded {
        order: QuotaEvictionOrder,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrunerError {
    InvalidPolicy(String),
    InvalidSnapshot(String),
    DuplicateSnapshotId { id: u64 },
    SnapshotNotFound { id: u64 },
    ProjectMismatch { expected: String, actual: String },
    ArithmeticOverflow(String),
}

impl fmt::Display for PrunerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy(msg) => write!(f, "保留策略配置无效：{msg}"),
            Self::InvalidSnapshot(msg) => write!(f, "快照记录无效：{msg}"),
            Self::DuplicateSnapshotId { id } => write!(f, "快照编号重复：{id}"),
            Self::SnapshotNotFound { id } => write!(f, "未找到快照编号：{id}"),
            Self::ProjectMismatch { expected, actual } => {
                write!(f, "工程标识不匹配：期望 {expected}，实际 {actual}")
            }
            Self::ArithmeticOverflow(msg) => write!(f, "数值计算溢出：{msg}"),
        }
    }
}

impl std::error::Error for PrunerError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GfsRingPolicy {
    pub minute_slots: usize,
    pub hour_slots: usize,
    pub day_slots: usize,
    pub minute_window_secs: u64,
    pub hour_window_secs: u64,
    pub day_window_secs: u64,
    pub max_total_bytes: u64,
    pub max_snapshot_bytes: u64,
    pub min_keep_valid_unpinned: usize,
    pub allow_evict_corrupted_pinned: bool,
    pub quota_eviction_order: QuotaEvictionOrder,
}

impl Default for GfsRingPolicy {
    fn default() -> Self {
        Self {
            minute_slots: 12,
            hour_slots: 24,
            day_slots: 14,
            minute_window_secs: 300,
            hour_window_secs: 3600,
            day_window_secs: 86400,
            max_total_bytes: 512 * 1024 * 1024,
            max_snapshot_bytes: 256 * 1024 * 1024,
            min_keep_valid_unpinned: 1,
            allow_evict_corrupted_pinned: true,
            quota_eviction_order: QuotaEvictionOrder::OldestFirst,
        }
    }
}

impl GfsRingPolicy {
    pub fn slot_limit(&self, tier: RetentionTier) -> usize {
        match tier {
            RetentionTier::Minute => self.minute_slots,
            RetentionTier::Hour => self.hour_slots,
            RetentionTier::Day => self.day_slots,
        }
    }

    pub fn window_secs(&self, tier: RetentionTier) -> u64 {
        match tier {
            RetentionTier::Minute => self.minute_window_secs,
            RetentionTier::Hour => self.hour_window_secs,
            RetentionTier::Day => self.day_window_secs,
        }
    }

    pub fn validate(&self) -> Result<(), PrunerError> {
        if self.minute_slots == 0 && self.hour_slots == 0 && self.day_slots == 0 {
            return Err(PrunerError::InvalidPolicy(
                "分钟级、小时级与日级环形槽数量不能全部为 0".to_string(),
            ));
        }
        if self.minute_window_secs == 0 {
            return Err(PrunerError::InvalidPolicy(
                "分钟级时间窗口秒数必须大于 0".to_string(),
            ));
        }
        if self.hour_window_secs == 0 {
            return Err(PrunerError::InvalidPolicy(
                "小时级时间窗口秒数必须大于 0".to_string(),
            ));
        }
        if self.day_window_secs == 0 {
            return Err(PrunerError::InvalidPolicy(
                "日级时间窗口秒数必须大于 0".to_string(),
            ));
        }
        if self.hour_window_secs < self.minute_window_secs {
            return Err(PrunerError::InvalidPolicy(
                "小时级时间窗口不能小于分钟级时间窗口".to_string(),
            ));
        }
        if self.day_window_secs < self.hour_window_secs {
            return Err(PrunerError::InvalidPolicy(
                "日级时间窗口不能小于小时级时间窗口".to_string(),
            ));
        }
        if self.max_total_bytes == 0 {
            return Err(PrunerError::InvalidPolicy(
                "磁盘配额上限必须大于 0 字节".to_string(),
            ));
        }
        if self.max_snapshot_bytes == 0 {
            return Err(PrunerError::InvalidPolicy(
                "单份快照大小上限必须大于 0 字节".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotRecord {
    pub id: u64,
    pub project_id: String,
    pub label: String,
    pub created_at_secs: u64,
    pub size_bytes: u64,
    pub milestone_pinned: bool,
    pub milestone_tag: Option<String>,
    pub integrity: SnapshotIntegrity,
    pub declared_checksum: Option<String>,
    pub computed_checksum: Option<String>,
}

impl SnapshotRecord {
    pub fn validate(&self) -> Result<(), PrunerError> {
        if self.project_id.trim().is_empty() {
            return Err(PrunerError::InvalidSnapshot("工程标识不能为空".to_string()));
        }
        if self.label.trim().is_empty() {
            return Err(PrunerError::InvalidSnapshot("快照标签不能为空".to_string()));
        }
        if self.milestone_pinned {
            if let Some(tag) = &self.milestone_tag {
                if tag.trim().is_empty() {
                    return Err(PrunerError::InvalidSnapshot(
                        "里程碑钉选标签不能为空白字符串".to_string(),
                    ));
                }
            }
        }
        Ok(())
    }

    pub fn effective_integrity(&self) -> SnapshotIntegrity {
        match &self.integrity {
            SnapshotIntegrity::Valid => match (&self.declared_checksum, &self.computed_checksum) {
                (Some(expected), Some(actual)) if expected != actual => {
                    SnapshotIntegrity::ChecksumMismatch {
                        expected: expected.clone(),
                        actual: actual.clone(),
                    }
                }
                (Some(_), None) | (None, Some(_)) => SnapshotIntegrity::MissingChecksum,
                _ => SnapshotIntegrity::Valid,
            },
            other => other.clone(),
        }
    }

    pub fn is_healthy(&self) -> bool {
        matches!(self.effective_integrity(), SnapshotIntegrity::Valid)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RingSlotAssignment {
    pub tier: RetentionTier,
    pub bucket_index: u64,
    pub ring_index: usize,
    pub snapshot_id: u64,
    pub created_at_secs: u64,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptSnapshotSummary {
    pub snapshot_id: u64,
    pub created_at_secs: u64,
    pub size_bytes: u64,
    pub milestone_pinned: bool,
    pub assigned_tiers: BTreeSet<RetentionTier>,
    pub reasons: Vec<KeepReason>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvictedSnapshotRecord {
    pub snapshot_id: u64,
    pub created_at_secs: u64,
    pub size_bytes: u64,
    pub reason: EvictionReason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrunePlan {
    pub kept: BTreeMap<u64, KeptSnapshotSummary>,
    pub evicted: BTreeMap<u64, EvictedSnapshotRecord>,
    pub quarantined: BTreeSet<u64>,
    pub ring_slots: BTreeMap<RetentionTier, Vec<RingSlotAssignment>>,
    pub reclaimed_bytes: u64,
    pub retained_bytes: u64,
    pub pinned_retained_bytes: u64,
    pub quota_exceeded_by_pinned: bool,
    pub pinned_overage_bytes: u64,
    pub warning_message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutosaveRingLedger {
    project_id: String,
    policy: GfsRingPolicy,
    snapshots: BTreeMap<u64, SnapshotRecord>,
}

impl AutosaveRingLedger {
    pub fn new(project_id: String, policy: GfsRingPolicy) -> Result<Self, PrunerError> {
        if project_id.trim().is_empty() {
            return Err(PrunerError::InvalidSnapshot("工程标识不能为空".to_string()));
        }
        policy.validate()?;
        Ok(Self {
            project_id,
            policy,
            snapshots: BTreeMap::new(),
        })
    }

    pub fn project_id(&self) -> &str {
        &self.project_id
    }

    pub fn policy(&self) -> &GfsRingPolicy {
        &self.policy
    }

    pub fn set_policy(&mut self, policy: GfsRingPolicy) -> Result<(), PrunerError> {
        policy.validate()?;
        self.policy = policy;
        Ok(())
    }

    pub fn snapshots(&self) -> &BTreeMap<u64, SnapshotRecord> {
        &self.snapshots
    }

    pub fn register_snapshot(&mut self, record: SnapshotRecord) -> Result<(), PrunerError> {
        record.validate()?;
        if record.project_id != self.project_id {
            return Err(PrunerError::ProjectMismatch {
                expected: self.project_id.clone(),
                actual: record.project_id,
            });
        }
        if record.size_bytes > self.policy.max_snapshot_bytes {
            return Err(PrunerError::InvalidSnapshot(format!(
                "单份快照大小 {} 字节超过上限 {} 字节",
                record.size_bytes, self.policy.max_snapshot_bytes
            )));
        }
        if self.snapshots.contains_key(&record.id) {
            return Err(PrunerError::DuplicateSnapshotId { id: record.id });
        }
        self.snapshots.insert(record.id, record);
        Ok(())
    }

    pub fn pin_milestone(&mut self, id: u64, tag: String) -> Result<(), PrunerError> {
        if tag.trim().is_empty() {
            return Err(PrunerError::InvalidSnapshot(
                "里程碑钉选标签不能为空".to_string(),
            ));
        }
        let record = self
            .snapshots
            .get_mut(&id)
            .ok_or(PrunerError::SnapshotNotFound { id })?;
        record.milestone_pinned = true;
        record.milestone_tag = Some(tag);
        Ok(())
    }

    pub fn unpin_milestone(&mut self, id: u64) -> Result<(), PrunerError> {
        let record = self
            .snapshots
            .get_mut(&id)
            .ok_or(PrunerError::SnapshotNotFound { id })?;
        record.milestone_pinned = false;
        record.milestone_tag = None;
        Ok(())
    }

    pub fn mark_corrupted(&mut self, id: u64, reason: String) -> Result<(), PrunerError> {
        if reason.trim().is_empty() {
            return Err(PrunerError::InvalidSnapshot("损坏原因不能为空".to_string()));
        }
        let record = self
            .snapshots
            .get_mut(&id)
            .ok_or(PrunerError::SnapshotNotFound { id })?;
        record.integrity = SnapshotIntegrity::Corrupted { reason };
        Ok(())
    }

    pub fn total_bytes(&self) -> Result<u64, PrunerError> {
        sum_snapshot_bytes(self.snapshots.values())
    }

    pub fn latest_valid_snapshot(&self) -> Option<&SnapshotRecord> {
        self.snapshots
            .values()
            .filter(|rec| rec.is_healthy())
            .max_by_key(|rec| (rec.created_at_secs, rec.id))
    }

    pub fn plan(&self) -> Result<PrunePlan, PrunerError> {
        plan_prune(&self.policy, &self.snapshots)
    }

    pub fn apply_prune(&mut self) -> Result<PrunePlan, PrunerError> {
        let plan = self.plan()?;
        for id in plan.evicted.keys() {
            self.snapshots.remove(id);
        }
        Ok(plan)
    }

    pub fn ring_view(
        &self,
    ) -> Result<BTreeMap<RetentionTier, Vec<RingSlotAssignment>>, PrunerError> {
        Ok(self.plan()?.ring_slots)
    }
}

fn sum_snapshot_bytes<'a, I>(records: I) -> Result<u64, PrunerError>
where
    I: IntoIterator<Item = &'a SnapshotRecord>,
{
    let mut total: u64 = 0;
    for rec in records {
        total = total.checked_add(rec.size_bytes).ok_or_else(|| {
            PrunerError::ArithmeticOverflow("快照字节总数超出 u64 上限".to_string())
        })?;
    }
    Ok(total)
}

fn add_bytes(total: u64, delta: u64, label: &str) -> Result<u64, PrunerError> {
    total
        .checked_add(delta)
        .ok_or_else(|| PrunerError::ArithmeticOverflow(format!("{label}超出 u64 上限")))
}

fn tier_order() -> [RetentionTier; 3] {
    [
        RetentionTier::Minute,
        RetentionTier::Hour,
        RetentionTier::Day,
    ]
}

fn highest_tier_rank(tiers: &BTreeSet<RetentionTier>) -> u8 {
    tiers
        .iter()
        .map(|tier| tier.eviction_rank())
        .max()
        .unwrap_or(0)
}

fn eviction_sort_key(
    order: QuotaEvictionOrder,
    summary: &KeptSnapshotSummary,
) -> (u8, u64, u64, u64) {
    match order {
        QuotaEvictionOrder::OldestFirst => (0, summary.created_at_secs, summary.snapshot_id, 0),
        QuotaEvictionOrder::LargestFirst => (
            0,
            u64::MAX.saturating_sub(summary.size_bytes),
            summary.created_at_secs,
            summary.snapshot_id,
        ),
        QuotaEvictionOrder::LowestTierThenOldest => (
            highest_tier_rank(&summary.assigned_tiers),
            summary.created_at_secs,
            summary.snapshot_id,
            0,
        ),
    }
}

pub fn plan_prune(
    policy: &GfsRingPolicy,
    snapshots: &BTreeMap<u64, SnapshotRecord>,
) -> Result<PrunePlan, PrunerError> {
    policy.validate()?;
    for rec in snapshots.values() {
        rec.validate()?;
    }

    let mut evicted: BTreeMap<u64, EvictedSnapshotRecord> = BTreeMap::new();
    let mut quarantined: BTreeSet<u64> = BTreeSet::new();
    let mut healthy: BTreeMap<u64, &SnapshotRecord> = BTreeMap::new();

    for (id, rec) in snapshots {
        match rec.effective_integrity() {
            SnapshotIntegrity::Valid => {
                healthy.insert(*id, rec);
            }
            SnapshotIntegrity::Corrupted { reason } => {
                if rec.milestone_pinned && !policy.allow_evict_corrupted_pinned {
                    quarantined.insert(*id);
                } else {
                    let evict_reason = if rec.milestone_pinned {
                        EvictionReason::CorruptedPinnedEvicted { reason }
                    } else {
                        EvictionReason::CorruptedIntegrity { reason }
                    };
                    evicted.insert(
                        *id,
                        EvictedSnapshotRecord {
                            snapshot_id: *id,
                            created_at_secs: rec.created_at_secs,
                            size_bytes: rec.size_bytes,
                            reason: evict_reason,
                        },
                    );
                }
            }
            SnapshotIntegrity::MissingChecksum => {
                if rec.milestone_pinned && !policy.allow_evict_corrupted_pinned {
                    quarantined.insert(*id);
                } else {
                    let evict_reason = if rec.milestone_pinned {
                        EvictionReason::CorruptedPinnedEvicted {
                            reason: "缺少校验和".to_string(),
                        }
                    } else {
                        EvictionReason::MissingChecksum
                    };
                    evicted.insert(
                        *id,
                        EvictedSnapshotRecord {
                            snapshot_id: *id,
                            created_at_secs: rec.created_at_secs,
                            size_bytes: rec.size_bytes,
                            reason: evict_reason,
                        },
                    );
                }
            }
            SnapshotIntegrity::ChecksumMismatch { expected, actual } => {
                if rec.milestone_pinned && !policy.allow_evict_corrupted_pinned {
                    quarantined.insert(*id);
                } else {
                    let evict_reason = if rec.milestone_pinned {
                        EvictionReason::CorruptedPinnedEvicted {
                            reason: format!("校验和不匹配：期望 {expected}，实际 {actual}"),
                        }
                    } else {
                        EvictionReason::ChecksumMismatch { expected, actual }
                    };
                    evicted.insert(
                        *id,
                        EvictedSnapshotRecord {
                            snapshot_id: *id,
                            created_at_secs: rec.created_at_secs,
                            size_bytes: rec.size_bytes,
                            reason: evict_reason,
                        },
                    );
                }
            }
        }
    }

    let mut kept: BTreeMap<u64, KeptSnapshotSummary> = BTreeMap::new();
    let mut ring_slots: BTreeMap<RetentionTier, Vec<RingSlotAssignment>> = BTreeMap::new();
    let mut superseded_hint: BTreeMap<u64, (RetentionTier, u64)> = BTreeMap::new();

    for (id, rec) in &healthy {
        if rec.milestone_pinned {
            kept.insert(
                *id,
                KeptSnapshotSummary {
                    snapshot_id: *id,
                    created_at_secs: rec.created_at_secs,
                    size_bytes: rec.size_bytes,
                    milestone_pinned: true,
                    assigned_tiers: BTreeSet::new(),
                    reasons: vec![KeepReason::MilestonePinned],
                },
            );
        }
    }

    for tier in tier_order() {
        let slots = policy.slot_limit(tier);
        let window = policy.window_secs(tier);
        if slots == 0 {
            ring_slots.insert(tier, Vec::new());
            continue;
        }

        let mut buckets: BTreeMap<u64, &SnapshotRecord> = BTreeMap::new();
        for rec in healthy.values() {
            let bucket = rec.created_at_secs / window;
            match buckets.get(&bucket) {
                None => {
                    buckets.insert(bucket, rec);
                }
                Some(existing) => {
                    let existing_key = (existing.created_at_secs, existing.id);
                    let candidate_key = (rec.created_at_secs, rec.id);
                    if candidate_key > existing_key {
                        superseded_hint.entry(existing.id).or_insert((tier, bucket));
                        buckets.insert(bucket, rec);
                    } else {
                        superseded_hint.entry(rec.id).or_insert((tier, bucket));
                    }
                }
            }
        }

        let mut selected_buckets: Vec<(u64, &SnapshotRecord)> =
            buckets.into_iter().rev().take(slots).collect();
        selected_buckets.sort_by_key(|(bucket, _)| *bucket);

        let mut assignments = Vec::with_capacity(selected_buckets.len());
        for (bucket, rec) in selected_buckets {
            let ring_index = (bucket as usize) % slots;
            assignments.push(RingSlotAssignment {
                tier,
                bucket_index: bucket,
                ring_index,
                snapshot_id: rec.id,
                created_at_secs: rec.created_at_secs,
                size_bytes: rec.size_bytes,
            });
            let entry = kept.entry(rec.id).or_insert_with(|| KeptSnapshotSummary {
                snapshot_id: rec.id,
                created_at_secs: rec.created_at_secs,
                size_bytes: rec.size_bytes,
                milestone_pinned: rec.milestone_pinned,
                assigned_tiers: BTreeSet::new(),
                reasons: Vec::new(),
            });
            entry.assigned_tiers.insert(tier);
            entry.reasons.push(KeepReason::TierSlot {
                tier,
                bucket_index: bucket,
            });
        }
        ring_slots.insert(tier, assignments);
    }

    if policy.min_keep_valid_unpinned > 0 {
        let current_unpinned = kept.values().filter(|k| !k.milestone_pinned).count();
        if current_unpinned < policy.min_keep_valid_unpinned {
            let mut candidates: Vec<&SnapshotRecord> = healthy
                .values()
                .copied()
                .filter(|rec| !rec.milestone_pinned && !kept.contains_key(&rec.id))
                .collect();
            candidates.sort_by(|a, b| (b.created_at_secs, b.id).cmp(&(a.created_at_secs, a.id)));
            let need = policy
                .min_keep_valid_unpinned
                .saturating_sub(current_unpinned);
            for rec in candidates.into_iter().take(need) {
                kept.insert(
                    rec.id,
                    KeptSnapshotSummary {
                        snapshot_id: rec.id,
                        created_at_secs: rec.created_at_secs,
                        size_bytes: rec.size_bytes,
                        milestone_pinned: false,
                        assigned_tiers: BTreeSet::new(),
                        reasons: vec![KeepReason::SafetyFloorNewestValid],
                    },
                );
            }
        }
    }

    for (id, rec) in &healthy {
        if !kept.contains_key(id) {
            let reason = match superseded_hint.get(id) {
                Some((tier, bucket_index)) => EvictionReason::BucketSuperseded {
                    tier: *tier,
                    bucket_index: *bucket_index,
                },
                None => EvictionReason::RingCapacityExceeded,
            };
            evicted.insert(
                *id,
                EvictedSnapshotRecord {
                    snapshot_id: *id,
                    created_at_secs: rec.created_at_secs,
                    size_bytes: rec.size_bytes,
                    reason,
                },
            );
        }
    }

    let mut retained_bytes: u64 = 0;
    let mut pinned_retained_bytes: u64 = 0;
    for summary in kept.values() {
        retained_bytes = add_bytes(retained_bytes, summary.size_bytes, "保留快照总字节数")?;
        if summary.milestone_pinned {
            pinned_retained_bytes = add_bytes(
                pinned_retained_bytes,
                summary.size_bytes,
                "钉选快照总字节数",
            )?;
        }
    }

    if retained_bytes > policy.max_total_bytes {
        let mut evictable: Vec<(u8, u64, u64, u64, u64)> = kept
            .values()
            .filter(|summary| !summary.milestone_pinned)
            .map(|summary| {
                let (k0, k1, k2, k3) = eviction_sort_key(policy.quota_eviction_order, summary);
                (k0, k1, k2, k3, summary.snapshot_id)
            })
            .collect();
        evictable.sort();

        for (_, _, _, _, id) in evictable {
            if retained_bytes <= policy.max_total_bytes {
                break;
            }
            if let Some(removed) = kept.remove(&id) {
                retained_bytes = retained_bytes.saturating_sub(removed.size_bytes);
                evicted.insert(
                    id,
                    EvictedSnapshotRecord {
                        snapshot_id: id,
                        created_at_secs: removed.created_at_secs,
                        size_bytes: removed.size_bytes,
                        reason: EvictionReason::DiskQuotaExceeded {
                            order: policy.quota_eviction_order,
                        },
                    },
                );
                for slots in ring_slots.values_mut() {
                    slots.retain(|slot| slot.snapshot_id != id);
                }
            }
        }
    }

    let mut reclaimed_bytes: u64 = 0;
    for rec in evicted.values() {
        reclaimed_bytes = add_bytes(reclaimed_bytes, rec.size_bytes, "回收快照总字节数")?;
    }

    let quota_exceeded_by_pinned = pinned_retained_bytes > policy.max_total_bytes;
    let pinned_overage_bytes = pinned_retained_bytes.saturating_sub(policy.max_total_bytes);
    let warning_message = if quota_exceeded_by_pinned {
        Some(format!(
            "里程碑钉选快照总大小 {pinned_retained_bytes} 字节已超过磁盘配额 {} 字节（超出 {pinned_overage_bytes} 字节），请人工解钉或扩容",
            policy.max_total_bytes
        ))
    } else if !quarantined.is_empty() {
        Some(format!(
            "检测到 {} 份已钉选但损坏的隔离快照，需人工确认处理",
            quarantined.len()
        ))
    } else {
        None
    };

    Ok(PrunePlan {
        kept,
        evicted,
        quarantined,
        ring_slots,
        reclaimed_bytes,
        retained_bytes,
        pinned_retained_bytes,
        quota_exceeded_by_pinned,
        pinned_overage_bytes,
        warning_message,
    })
}

#[cfg(test)]
mod tests;
