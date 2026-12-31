use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const INITIAL_HASH_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const HASH_PRIME: u64 = 0x0000_0100_0000_01b3;
const DEFAULT_MAX_MEMORY_BYTES: usize = 64 * 1024 * 1024;
const DEFAULT_MAX_ENTRIES: usize = 4096;
const DEFAULT_HIGH_WATERMARK_PERCENT: u8 = 85;
const DEFAULT_LOW_WATERMARK_PERCENT: u8 = 70;
const DEFAULT_MAX_UNCOMMITTED_TAIL: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum JournalOpKind {
    EditParam,
    ClipMove,
    ClipSplit,
    TrackAdd,
    TrackRemove,
    BatchGroup,
    Checkpoint,
}

impl JournalOpKind {
    fn tag(self) -> u8 {
        match self {
            Self::EditParam => 1,
            Self::ClipMove => 2,
            Self::ClipSplit => 3,
            Self::TrackAdd => 4,
            Self::TrackRemove => 5,
            Self::BatchGroup => 6,
            Self::Checkpoint => 7,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryCommitState {
    Committed,
    Uncommitted,
    Truncated,
}

impl EntryCommitState {
    fn tag(self) -> u8 {
        match self {
            Self::Committed => 1,
            Self::Uncommitted => 2,
            Self::Truncated => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BranchStatus {
    Active,
    Pruned,
    Archived,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuditError {
    InvalidPolicy(String),
    EmptyJournal,
    SequenceRegression {
        seq: u64,
        previous: u64,
    },
    SequenceDuplicate {
        seq: u64,
    },
    SequenceGap {
        required: u64,
        actual: u64,
    },
    HashChainBroken {
        seq: u64,
        required: u64,
        actual: u64,
    },
    EntryHashMismatch {
        seq: u64,
        required: u64,
        actual: u64,
    },
    UnknownBranch {
        seq: u64,
        branch_id: u64,
    },
    MissingParent {
        seq: u64,
        parent_seq: u64,
    },
    PrunedAncestryLeak {
        seq: u64,
        branch_id: u64,
    },
    ActiveCursorInvalid {
        cursor_seq: u64,
    },
    MemoryQuotaExceeded {
        used_bytes: usize,
        max_bytes: usize,
    },
    EntryQuotaExceeded {
        entry_count: usize,
        max_entries: usize,
    },
    EvictionBoundaryViolation {
        seq: u64,
        reason: String,
    },
    IdempotencyConflict {
        key: u64,
        first_seq: u64,
        conflict_seq: u64,
    },
    CommittedAfterUncommitted {
        seq: u64,
    },
    DuplicateBranchId {
        branch_id: u64,
    },
    InvalidActiveBranch {
        branch_id: u64,
    },
}

impl fmt::Display for AuditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy(msg) => write!(f, "审计策略无效：{msg}"),
            Self::EmptyJournal => write!(f, "日志为空，无法执行完整性审计"),
            Self::SequenceRegression { seq, previous } => {
                write!(f, "事务序号发生回退：当前 {seq} 小于前序 {previous}")
            }
            Self::SequenceDuplicate { seq } => {
                write!(f, "事务序号重复：{seq}")
            }
            Self::SequenceGap { required, actual } => {
                write!(f, "事务序号存在断层：期望 {required}，实际 {actual}")
            }
            Self::HashChainBroken {
                seq,
                required,
                actual,
            } => {
                write!(
                    f,
                    "事务 {seq} 哈希链断裂：期望前驱哈希 {required:#018x}，实际 {actual:#018x}"
                )
            }
            Self::EntryHashMismatch {
                seq,
                required,
                actual,
            } => {
                write!(
                    f,
                    "事务 {seq} 摘要被篡改：期望 {required:#018x}，实际 {actual:#018x}"
                )
            }
            Self::UnknownBranch { seq, branch_id } => {
                write!(f, "事务 {seq} 引用了未知分支 {branch_id}")
            }
            Self::MissingParent { seq, parent_seq } => {
                write!(f, "事务 {seq} 的父事务 {parent_seq} 不存在或已被错误裁剪")
            }
            Self::PrunedAncestryLeak { seq, branch_id } => {
                write!(
                    f,
                    "事务 {seq} 所在分支 {branch_id} 或其祖先分支已被裁剪，破坏分支一致性"
                )
            }
            Self::ActiveCursorInvalid { cursor_seq } => {
                write!(f, "当前活动游标序号 {cursor_seq} 不在有效已提交记录集合内")
            }
            Self::MemoryQuotaExceeded {
                used_bytes,
                max_bytes,
            } => {
                write!(
                    f,
                    "日志内存占用 {used_bytes} 字节超过硬配额上限 {max_bytes} 字节"
                )
            }
            Self::EntryQuotaExceeded {
                entry_count,
                max_entries,
            } => {
                write!(f, "日志条目数 {entry_count} 超过硬配额上限 {max_entries}")
            }
            Self::EvictionBoundaryViolation { seq, reason } => {
                write!(f, "事务 {seq} 触发内存淘汰边界违例：{reason}")
            }
            Self::IdempotencyConflict {
                key,
                first_seq,
                conflict_seq,
            } => {
                write!(
                    f,
                    "幂等键 {key:#018x} 冲突：首次出现在事务 {first_seq}，事务 {conflict_seq} 载荷摘要不一致"
                )
            }
            Self::CommittedAfterUncommitted { seq } => {
                write!(
                    f,
                    "检测到异常提交序列：未提交尾部之后再次出现已提交事务 {seq}"
                )
            }
            Self::DuplicateBranchId { branch_id } => {
                write!(f, "分支元数据存在重复分支标识 {branch_id}")
            }
            Self::InvalidActiveBranch { branch_id } => {
                write!(f, "活动分支标识 {branch_id} 不存在或非活动状态")
            }
        }
    }
}

impl Error for AuditError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecoveryDisposition {
    Clean {
        head_seq: u64,
        head_hash: u64,
    },
    TruncateUncommittedTail {
        rollback_to_seq: u64,
        rollback_hash: u64,
        dropped_count: usize,
    },
    EvictAndTruncate {
        rollback_to_seq: u64,
        evict_prefix_count: usize,
        retained_bytes: usize,
    },
    Unrecoverable {
        fault_seq: u64,
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalAuditPolicy {
    pub max_memory_bytes: usize,
    pub max_entries: usize,
    pub high_watermark_percent: u8,
    pub low_watermark_percent: u8,
    pub allow_sequence_gaps: bool,
    pub max_uncommitted_tail: usize,
    pub anchor_hash: u64,
}

impl Default for JournalAuditPolicy {
    fn default() -> Self {
        Self {
            max_memory_bytes: DEFAULT_MAX_MEMORY_BYTES,
            max_entries: DEFAULT_MAX_ENTRIES,
            high_watermark_percent: DEFAULT_HIGH_WATERMARK_PERCENT,
            low_watermark_percent: DEFAULT_LOW_WATERMARK_PERCENT,
            allow_sequence_gaps: false,
            max_uncommitted_tail: DEFAULT_MAX_UNCOMMITTED_TAIL,
            anchor_hash: INITIAL_HASH_BASIS,
        }
    }
}

impl JournalAuditPolicy {
    pub fn validate(&self) -> Result<(), AuditError> {
        if self.max_memory_bytes == 0 {
            return Err(AuditError::InvalidPolicy(
                "最大内存配额必须大于 0 字节".to_string(),
            ));
        }
        if self.max_entries == 0 {
            return Err(AuditError::InvalidPolicy(
                "最大日志条目数必须大于 0".to_string(),
            ));
        }
        if self.high_watermark_percent == 0 || self.high_watermark_percent > 100 {
            return Err(AuditError::InvalidPolicy(
                "高水位百分比必须在 1 到 100 之间".to_string(),
            ));
        }
        if self.low_watermark_percent >= self.high_watermark_percent {
            return Err(AuditError::InvalidPolicy(
                "低水位百分比必须严格小于高水位百分比".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalBranchInfo {
    pub branch_id: u64,
    pub parent_branch_id: Option<u64>,
    pub fork_seq: u64,
    pub status: BranchStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalEntry {
    pub tx_seq: u64,
    pub parent_tx_seq: Option<u64>,
    pub branch_id: u64,
    pub op_kind: JournalOpKind,
    pub idempotency_key: u64,
    pub payload_bytes: usize,
    pub payload_hash: u64,
    pub prev_hash: u64,
    pub entry_hash: u64,
    pub commit_state: EntryCommitState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalSnapshot {
    pub branches: Vec<JournalBranchInfo>,
    pub entries: Vec<JournalEntry>,
    pub active_branch_id: u64,
    pub active_cursor_seq: u64,
    pub evicted_prefix_seq: Option<u64>,
    pub evicted_anchor_hash: u64,
    pub checkpoint_seq: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvictionPlan {
    pub drop_prefix_count: usize,
    pub new_evicted_prefix_seq: Option<u64>,
    pub new_evicted_anchor_hash: u64,
    pub retained_bytes: usize,
    pub retained_entries: usize,
    pub quota_pressure_triggered: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplaySummary {
    pub total_entries: usize,
    pub applied_count: usize,
    pub skipped_duplicate_count: usize,
    pub final_seq: u64,
    pub final_hash: u64,
    pub applied_seqs: Vec<u64>,
    pub skipped_seqs: Vec<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalAuditReport {
    pub verified_entries: usize,
    pub committed_bytes: usize,
    pub head_seq: u64,
    pub head_hash: u64,
    pub pruned_branch_count: usize,
    pub active_branch_count: usize,
    pub eviction_plan: EvictionPlan,
    pub replay_summary: ReplaySummary,
    pub recovery: RecoveryDisposition,
}

fn fnv1a_update_bytes(mut state: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        state ^= u64::from(b);
        state = state.wrapping_mul(HASH_PRIME);
    }
    state
}

fn fnv1a_update_u64(state: u64, value: u64) -> u64 {
    fnv1a_update_bytes(state, &value.to_le_bytes())
}

pub fn compute_entry_hash(
    prev_hash: u64,
    tx_seq: u64,
    parent_tx_seq: Option<u64>,
    branch_id: u64,
    op_kind: JournalOpKind,
    idempotency_key: u64,
    payload_bytes: usize,
    payload_hash: u64,
    commit_state: EntryCommitState,
) -> u64 {
    let mut state = INITIAL_HASH_BASIS;
    state = fnv1a_update_u64(state, prev_hash);
    state = fnv1a_update_u64(state, tx_seq);
    match parent_tx_seq {
        Some(parent) => {
            state = fnv1a_update_bytes(state, &[1]);
            state = fnv1a_update_u64(state, parent);
        }
        None => {
            state = fnv1a_update_bytes(state, &[0]);
        }
    }
    state = fnv1a_update_u64(state, branch_id);
    state = fnv1a_update_bytes(state, &[op_kind.tag()]);
    state = fnv1a_update_u64(state, idempotency_key);
    state = fnv1a_update_u64(state, payload_bytes as u64);
    state = fnv1a_update_u64(state, payload_hash);
    state = fnv1a_update_bytes(state, &[commit_state.tag()]);
    state
}

pub fn seal_entry(mut entry: JournalEntry, prev_hash: u64) -> JournalEntry {
    entry.prev_hash = prev_hash;
    entry.entry_hash = compute_entry_hash(
        prev_hash,
        entry.tx_seq,
        entry.parent_tx_seq,
        entry.branch_id,
        entry.op_kind,
        entry.idempotency_key,
        entry.payload_bytes,
        entry.payload_hash,
        entry.commit_state,
    );
    entry
}

pub fn verify_sequence_monotonicity(
    entries: &[JournalEntry],
    policy: &JournalAuditPolicy,
    evicted_prefix_seq: Option<u64>,
) -> Result<(), AuditError> {
    policy.validate()?;
    if entries.is_empty() {
        return Err(AuditError::EmptyJournal);
    }

    let mut previous_seq: Option<u64> = evicted_prefix_seq;
    for entry in entries {
        if let Some(prev) = previous_seq {
            if entry.tx_seq == prev {
                return Err(AuditError::SequenceDuplicate { seq: entry.tx_seq });
            }
            if entry.tx_seq < prev {
                return Err(AuditError::SequenceRegression {
                    seq: entry.tx_seq,
                    previous: prev,
                });
            }
            if !policy.allow_sequence_gaps && entry.tx_seq != prev.saturating_add(1) {
                return Err(AuditError::SequenceGap {
                    required: prev.saturating_add(1),
                    actual: entry.tx_seq,
                });
            }
        }
        previous_seq = Some(entry.tx_seq);
    }

    Ok(())
}

pub fn verify_hash_chain(
    entries: &[JournalEntry],
    start_anchor_hash: u64,
) -> Result<u64, AuditError> {
    if entries.is_empty() {
        return Err(AuditError::EmptyJournal);
    }

    let mut required_prev = start_anchor_hash;
    for entry in entries {
        if entry.prev_hash != required_prev {
            return Err(AuditError::HashChainBroken {
                seq: entry.tx_seq,
                required: required_prev,
                actual: entry.prev_hash,
            });
        }
        let recomputed = compute_entry_hash(
            entry.prev_hash,
            entry.tx_seq,
            entry.parent_tx_seq,
            entry.branch_id,
            entry.op_kind,
            entry.idempotency_key,
            entry.payload_bytes,
            entry.payload_hash,
            entry.commit_state,
        );
        if entry.entry_hash != recomputed {
            return Err(AuditError::EntryHashMismatch {
                seq: entry.tx_seq,
                required: recomputed,
                actual: entry.entry_hash,
            });
        }
        required_prev = entry.entry_hash;
    }

    Ok(required_prev)
}

pub fn verify_branch_pruning_consistency(
    snapshot: &JournalSnapshot,
) -> Result<(usize, usize), AuditError> {
    let mut branch_map: BTreeMap<u64, &JournalBranchInfo> = BTreeMap::new();
    let mut active_count = 0usize;
    let mut pruned_count = 0usize;

    for branch in &snapshot.branches {
        if branch_map.insert(branch.branch_id, branch).is_some() {
            return Err(AuditError::DuplicateBranchId {
                branch_id: branch.branch_id,
            });
        }
        match branch.status {
            BranchStatus::Active => active_count = active_count.saturating_add(1),
            BranchStatus::Pruned => pruned_count = pruned_count.saturating_add(1),
            BranchStatus::Archived => {}
        }
    }

    match branch_map.get(&snapshot.active_branch_id) {
        Some(branch) if branch.status == BranchStatus::Active => {}
        _ => {
            return Err(AuditError::InvalidActiveBranch {
                branch_id: snapshot.active_branch_id,
            });
        }
    }

    let mut active_ancestry: BTreeSet<u64> = BTreeSet::new();
    let mut walk = Some(snapshot.active_branch_id);
    while let Some(id) = walk {
        if !active_ancestry.insert(id) {
            break;
        }
        match branch_map.get(&id) {
            Some(branch) => {
                if branch.status == BranchStatus::Pruned {
                    return Err(AuditError::PrunedAncestryLeak {
                        seq: branch.fork_seq,
                        branch_id: id,
                    });
                }
                walk = branch.parent_branch_id;
            }
            None => {
                return Err(AuditError::UnknownBranch {
                    seq: 0,
                    branch_id: id,
                });
            }
        }
    }

    let mut seen_committed_seqs: BTreeSet<u64> = BTreeSet::new();
    for entry in &snapshot.entries {
        if !branch_map.contains_key(&entry.branch_id) {
            return Err(AuditError::UnknownBranch {
                seq: entry.tx_seq,
                branch_id: entry.branch_id,
            });
        }
        if entry.commit_state == EntryCommitState::Committed {
            if let Some(parent_seq) = entry.parent_tx_seq {
                let covered_by_eviction = snapshot
                    .evicted_prefix_seq
                    .is_some_and(|evicted| parent_seq <= evicted);
                if !covered_by_eviction && !seen_committed_seqs.contains(&parent_seq) {
                    return Err(AuditError::MissingParent {
                        seq: entry.tx_seq,
                        parent_seq,
                    });
                }
            }
            seen_committed_seqs.insert(entry.tx_seq);
        }
    }

    let cursor_covered_by_eviction = snapshot
        .evicted_prefix_seq
        .is_some_and(|evicted| snapshot.active_cursor_seq == evicted);
    if !cursor_covered_by_eviction && !seen_committed_seqs.contains(&snapshot.active_cursor_seq) {
        return Err(AuditError::ActiveCursorInvalid {
            cursor_seq: snapshot.active_cursor_seq,
        });
    }

    Ok((active_count, pruned_count))
}

pub fn plan_memory_quota_eviction(
    snapshot: &JournalSnapshot,
    policy: &JournalAuditPolicy,
) -> Result<EvictionPlan, AuditError> {
    policy.validate()?;

    let mut total_bytes = 0usize;
    for entry in &snapshot.entries {
        total_bytes = total_bytes.saturating_add(entry.payload_bytes);
    }

    let high_bytes = policy
        .max_memory_bytes
        .saturating_mul(usize::from(policy.high_watermark_percent))
        / 100;
    let low_bytes = policy
        .max_memory_bytes
        .saturating_mul(usize::from(policy.low_watermark_percent))
        / 100;
    let entry_pressure = snapshot.entries.len() > policy.max_entries;
    let byte_pressure = total_bytes >= high_bytes;
    let quota_pressure_triggered = entry_pressure || byte_pressure;

    if !quota_pressure_triggered {
        return Ok(EvictionPlan {
            drop_prefix_count: 0,
            new_evicted_prefix_seq: snapshot.evicted_prefix_seq,
            new_evicted_anchor_hash: snapshot.evicted_anchor_hash,
            retained_bytes: total_bytes,
            retained_entries: snapshot.entries.len(),
            quota_pressure_triggered: false,
        });
    }

    let mut drop_count = 0usize;
    let mut retained_bytes = total_bytes;
    let mut new_prefix_seq = snapshot.evicted_prefix_seq;
    let mut new_anchor_hash = snapshot.evicted_anchor_hash;

    for entry in &snapshot.entries {
        let within_low_bytes = retained_bytes <= low_bytes;
        let within_entries =
            snapshot.entries.len().saturating_sub(drop_count) <= policy.max_entries;
        if within_low_bytes && within_entries {
            break;
        }
        if entry.commit_state != EntryCommitState::Committed {
            return Err(AuditError::EvictionBoundaryViolation {
                seq: entry.tx_seq,
                reason: "严禁淘汰未提交或已截断的尾部事务".to_string(),
            });
        }
        if entry.tx_seq >= snapshot.active_cursor_seq {
            return Err(AuditError::EvictionBoundaryViolation {
                seq: entry.tx_seq,
                reason: "内存配额压力触及当前活动游标，无法继续安全淘汰".to_string(),
            });
        }
        if let Some(cp_seq) = snapshot.checkpoint_seq
            && entry.tx_seq >= cp_seq
        {
            return Err(AuditError::EvictionBoundaryViolation {
                seq: entry.tx_seq,
                reason: "内存配额压力触及最近检查点锚点，无法继续安全淘汰".to_string(),
            });
        }
        retained_bytes = retained_bytes.saturating_sub(entry.payload_bytes);
        new_prefix_seq = Some(entry.tx_seq);
        new_anchor_hash = entry.entry_hash;
        drop_count = drop_count.saturating_add(1);
    }

    let retained_entries = snapshot.entries.len().saturating_sub(drop_count);
    if retained_bytes > policy.max_memory_bytes {
        return Err(AuditError::MemoryQuotaExceeded {
            used_bytes: retained_bytes,
            max_bytes: policy.max_memory_bytes,
        });
    }
    if retained_entries > policy.max_entries {
        return Err(AuditError::EntryQuotaExceeded {
            entry_count: retained_entries,
            max_entries: policy.max_entries,
        });
    }

    Ok(EvictionPlan {
        drop_prefix_count: drop_count,
        new_evicted_prefix_seq: new_prefix_seq,
        new_evicted_anchor_hash: new_anchor_hash,
        retained_bytes,
        retained_entries,
        quota_pressure_triggered: true,
    })
}

pub fn audit_idempotent_replay(
    entries: &[JournalEntry],
    start_anchor_hash: u64,
) -> Result<ReplaySummary, AuditError> {
    if entries.is_empty() {
        return Err(AuditError::EmptyJournal);
    }

    let mut seen_keys: BTreeMap<u64, (u64, u64)> = BTreeMap::new();
    let mut applied_seqs = Vec::new();
    let mut skipped_seqs = Vec::new();
    let mut final_seq = 0u64;
    let mut final_hash = start_anchor_hash;

    for entry in entries {
        if entry.commit_state != EntryCommitState::Committed {
            continue;
        }
        if let Some(&(first_seq, first_payload_hash)) = seen_keys.get(&entry.idempotency_key) {
            if first_payload_hash != entry.payload_hash {
                return Err(AuditError::IdempotencyConflict {
                    key: entry.idempotency_key,
                    first_seq,
                    conflict_seq: entry.tx_seq,
                });
            }
            skipped_seqs.push(entry.tx_seq);
        } else {
            seen_keys.insert(entry.idempotency_key, (entry.tx_seq, entry.payload_hash));
            applied_seqs.push(entry.tx_seq);
            final_hash = fnv1a_update_u64(final_hash, entry.entry_hash);
        }
        final_seq = entry.tx_seq;
    }

    Ok(ReplaySummary {
        total_entries: applied_seqs.len().saturating_add(skipped_seqs.len()),
        applied_count: applied_seqs.len(),
        skipped_duplicate_count: skipped_seqs.len(),
        final_seq,
        final_hash,
        applied_seqs,
        skipped_seqs,
    })
}

pub fn evaluate_power_loss_recovery(
    snapshot: &JournalSnapshot,
    policy: &JournalAuditPolicy,
) -> Result<RecoveryDisposition, AuditError> {
    policy.validate()?;
    if snapshot.entries.is_empty() {
        return Err(AuditError::EmptyJournal);
    }

    let mut saw_non_committed = false;
    let mut last_committed_seq = match snapshot.evicted_prefix_seq {
        Some(seq) => seq,
        None => 0,
    };
    let mut last_committed_hash = snapshot.evicted_anchor_hash;
    let mut uncommitted_tail_count = 0usize;

    for entry in &snapshot.entries {
        match entry.commit_state {
            EntryCommitState::Committed => {
                if saw_non_committed {
                    return Ok(RecoveryDisposition::Unrecoverable {
                        fault_seq: entry.tx_seq,
                        reason: "未提交或截断事务之后出现已提交事务，无法线性回滚".to_string(),
                    });
                }
                last_committed_seq = entry.tx_seq;
                last_committed_hash = entry.entry_hash;
            }
            EntryCommitState::Uncommitted | EntryCommitState::Truncated => {
                saw_non_committed = true;
                uncommitted_tail_count = uncommitted_tail_count.saturating_add(1);
            }
        }
    }

    if uncommitted_tail_count == 0 {
        return Ok(RecoveryDisposition::Clean {
            head_seq: last_committed_seq,
            head_hash: last_committed_hash,
        });
    }

    if uncommitted_tail_count > policy.max_uncommitted_tail {
        return Ok(RecoveryDisposition::Unrecoverable {
            fault_seq: last_committed_seq.saturating_add(1),
            reason: format!(
                "异常断电尾部未提交事务数 {uncommitted_tail_count} 超过恢复阈值 {}",
                policy.max_uncommitted_tail
            ),
        });
    }

    let committed_bytes: usize = snapshot
        .entries
        .iter()
        .filter(|e| e.commit_state == EntryCommitState::Committed)
        .fold(0usize, |acc, e| acc.saturating_add(e.payload_bytes));
    if committed_bytes > policy.max_memory_bytes {
        let eviction = plan_memory_quota_eviction(snapshot, policy)?;
        return Ok(RecoveryDisposition::EvictAndTruncate {
            rollback_to_seq: last_committed_seq,
            evict_prefix_count: eviction.drop_prefix_count,
            retained_bytes: eviction.retained_bytes,
        });
    }

    Ok(RecoveryDisposition::TruncateUncommittedTail {
        rollback_to_seq: last_committed_seq,
        rollback_hash: last_committed_hash,
        dropped_count: uncommitted_tail_count,
    })
}

pub fn audit_journal_snapshot(
    snapshot: &JournalSnapshot,
    policy: &JournalAuditPolicy,
) -> Result<JournalAuditReport, AuditError> {
    policy.validate()?;
    verify_sequence_monotonicity(&snapshot.entries, policy, snapshot.evicted_prefix_seq)?;

    let mut saw_non_committed = false;
    let mut committed_bytes = 0usize;
    for entry in &snapshot.entries {
        if entry.commit_state == EntryCommitState::Committed {
            if saw_non_committed {
                return Err(AuditError::CommittedAfterUncommitted { seq: entry.tx_seq });
            }
            committed_bytes = committed_bytes.saturating_add(entry.payload_bytes);
        } else {
            saw_non_committed = true;
        }
    }

    let head_hash = verify_hash_chain(&snapshot.entries, snapshot.evicted_anchor_hash)?;
    let (active_branch_count, pruned_branch_count) = verify_branch_pruning_consistency(snapshot)?;
    let eviction_plan = plan_memory_quota_eviction(snapshot, policy)?;
    let replay_summary = audit_idempotent_replay(&snapshot.entries, snapshot.evicted_anchor_hash)?;
    let recovery = evaluate_power_loss_recovery(snapshot, policy)?;
    let head_seq = match snapshot.entries.last() {
        Some(entry) => entry.tx_seq,
        None => 0,
    };

    Ok(JournalAuditReport {
        verified_entries: snapshot.entries.len(),
        committed_bytes,
        head_seq,
        head_hash,
        pruned_branch_count,
        active_branch_count,
        eviction_plan,
        replay_summary,
        recovery,
    })
}
